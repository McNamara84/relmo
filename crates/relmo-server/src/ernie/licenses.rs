//! Which licenses are allowed for which resource type.
//!
//! These answers are permissions, so they are checked more strictly than other lists: a
//! wrong row rejects the whole answer, and a newer catalogue takes back what an older
//! list for a single resource type still allows.

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use tokio::sync::Mutex;

use super::{Access, MAX_AGE, Profile, RETRY_AFTER, TIMEOUT, rfc3339};
use crate::storage;
use crate::upstream::Client;

/// Time for refreshing all lists together.
const REFRESH_BUDGET: Duration = Duration::from_secs(20);

const SPDX: &str = "https://spdx.org/licenses/";

/// Resource types in ERNIE's addresses.
const RESOURCE_TYPES: [&str; 34] = [
    "audiovisual",
    "award",
    "book",
    "book-chapter",
    "collection",
    "computational-notebook",
    "conference-paper",
    "conference-proceeding",
    "data-paper",
    "dataset",
    "dissertation",
    "event",
    "image",
    "instrument",
    "interactive-resource",
    "journal",
    "journal-article",
    "model",
    "output-management-plan",
    "peer-review",
    "physical-object",
    "poster",
    "preprint",
    "presentation",
    "project",
    "report",
    "service",
    "software",
    "sound",
    "standard",
    "study-registration",
    "text",
    "workflow",
    "other",
];

/// Everything that is allowed, or what is allowed for one resource type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Scope(Option<&'static str>);

impl Scope {
    pub const ALL: Self = Self(None);
    pub const SOFTWARE: Self = Self(Some("software"));

    /// Finds the resource type by its name, for example "Data Paper" or "DataPaper".
    pub fn of_resource_type(name: &str) -> Option<Self> {
        let plain = |name: &str| name.replace([' ', '-'], "").to_lowercase();
        RESOURCE_TYPES
            .into_iter()
            .find(|slug| plain(slug) == plain(name.trim()))
            .map(|slug| Self(Some(slug)))
    }

    pub fn as_str(self) -> &'static str {
        self.0.unwrap_or("all")
    }

    fn every() -> impl Iterator<Item = Self> {
        std::iter::once(Self::ALL).chain(RESOURCE_TYPES.into_iter().map(|slug| Self(Some(slug))))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct License {
    pub id: i64,
    pub identifier: String,
    pub name: String,
    pub uri: Option<String>,
    pub scheme_uri: Option<String>,
}

impl License {
    /// SPDX identifiers are the same in upper and lower case, others are not.
    pub fn identity(&self) -> (String, Option<&str>) {
        identity(&self.identifier, self.scheme_uri.as_deref())
    }

    pub fn scheme_name(&self) -> Option<&'static str> {
        is_spdx(self.scheme_uri.as_deref()).then_some("SPDX")
    }
}

fn identity<'a>(identifier: &str, scheme: Option<&'a str>) -> (String, Option<&'a str>) {
    if is_spdx(scheme) {
        (identifier.to_lowercase(), Some(SPDX))
    } else {
        (identifier.to_owned(), scheme)
    }
}

fn is_spdx(scheme: Option<&str>) -> bool {
    scheme.is_some_and(|scheme| scheme == SPDX || scheme == SPDX.trim_end_matches('/'))
}

/// Whether the license that a dataset names is the allowed one.
pub fn is_same(chosen: &relmo_core::dataset::License, allowed: &License) -> bool {
    let uri = Some(chosen.uri.trim()).filter(|uri| !uri.is_empty());
    let scheme = Some(chosen.scheme_uri.trim()).filter(|scheme| !scheme.is_empty());
    if chosen.identifier.trim().is_empty() {
        return uri.is_some() && uri == allowed.uri.as_deref();
    }
    identity(chosen.identifier.trim(), scheme) == allowed.identity()
        && (uri.is_none() || uri == allowed.uri.as_deref())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Availability {
    Available,
    /// ERNIE allows nothing.
    Empty,
    /// Nobody knows what is allowed.
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Source {
    Ernie,
    Cache,
    StaleCache,
}

/// What is allowed at the moment and how we know.
#[derive(Clone, Debug)]
pub struct Grants {
    pub licenses: Vec<License>,
    pub availability: Availability,
    pub source: Option<Source>,
    pub last_updated: Option<String>,
    pub profile: &'static str,
    pub scope: &'static str,
    pub error: Option<String>,
}

/// The file format of ELMO's cache.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    version: u8,
    origin: String,
    profile: String,
    scope: String,
    /// Seconds since 1970.
    fetched_at: f64,
    last_updated: String,
    data: Vec<License>,
}

impl Snapshot {
    fn is_valid(&self) -> bool {
        now() - self.fetched_at < MAX_AGE.as_secs_f64()
    }
}

#[derive(Default)]
struct Slot {
    /// Only used if the file cannot be written.
    unwritten: Option<Snapshot>,
    error: Option<String>,
    failed_at: Option<Instant>,
}

/// State of a list for administrators.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    profile: &'static str,
    scope: &'static str,
    exists: bool,
    valid: bool,
    last_updated: Option<String>,
    item_count: usize,
    ttl: u64,
    state: &'static str,
    error: Option<String>,
}

pub struct Licenses {
    access: Access,
    profile: Profile,
    cache_dir: PathBuf,
    client: Client,
    /// The scopes that somebody has asked for.
    slots: std::sync::Mutex<HashMap<Scope, std::sync::Arc<Mutex<Slot>>>>,
}

impl Licenses {
    pub(super) fn new(
        access: Access,
        profile: Profile,
        cache_dir: PathBuf,
        client: Client,
    ) -> Self {
        Self {
            access,
            profile,
            cache_dir,
            client,
            slots: std::sync::Mutex::default(),
        }
    }

    pub async fn get(&self, scope: Scope) -> Grants {
        self.load(scope, false, TIMEOUT).await
    }

    pub(super) async fn refresh(&self) -> Vec<(String, bool)> {
        let start = Instant::now();
        let mut results = Vec::new();
        for scope in self.known_scopes() {
            let budget = REFRESH_BUDGET.saturating_sub(start.elapsed()).min(TIMEOUT);
            let grants = self.load(scope, true, budget).await;
            let is_fresh = grants.source == Some(Source::Ernie) && grants.error.is_none();
            results.push((format!("licenses:{}", scope.as_str()), is_fresh));
        }
        results
    }

    pub async fn status(&self) -> Vec<(String, Status)> {
        let mut states = Vec::new();
        for scope in self.known_scopes() {
            let slot = self.slot(scope);
            let slot = slot.lock().await;
            let snapshot = self.read(scope, &slot);
            let is_valid = snapshot.as_ref().is_some_and(Snapshot::is_valid);
            let status = Status {
                profile: self.profile.as_str(),
                scope: scope.as_str(),
                exists: self.path(scope).is_file(),
                valid: is_valid,
                item_count: snapshot.as_ref().map_or(0, |snapshot| snapshot.data.len()),
                ttl: MAX_AGE.as_secs(),
                state: match (&snapshot, is_valid) {
                    (None, _) => "unavailable",
                    (_, true) => "fresh",
                    (_, false) => "stale",
                },
                error: slot.error.clone().or_else(|| {
                    snapshot
                        .is_none()
                        .then(|| "No valid license snapshot.".to_owned())
                }),
                last_updated: snapshot.map(|snapshot| snapshot.last_updated),
            };
            states.push((format!("licenses:{}", scope.as_str()), status));
        }
        states
    }

    async fn load(&self, scope: Scope, force: bool, timeout: Duration) -> Grants {
        let slot = self.slot(scope);
        let mut slot = slot.lock().await;
        let mut snapshot = self.read(scope, &slot);
        let mut source = Source::Cache;
        if force || !snapshot.as_ref().is_some_and(Snapshot::is_valid) {
            let is_resting = slot
                .failed_at
                .is_some_and(|failed| failed.elapsed() < RETRY_AFTER);
            source = Source::StaleCache;
            if force || !is_resting {
                match self.fetch(scope, timeout).await {
                    Ok(fresh) => {
                        source = Source::Ernie;
                        slot.failed_at = None;
                        slot.error = storage::write_json(&self.path(scope), &fresh)
                            .err()
                            .map(|error| format!("Could not write the license cache: {error}"));
                        slot.unwritten = slot.error.is_some().then(|| fresh.clone());
                        snapshot = Some(fresh);
                    }
                    Err(error) => {
                        tracing::warn!("ERNIE: no licenses for {}: {error}", scope.as_str());
                        slot.failed_at = Some(Instant::now());
                        slot.error = Some(error);
                    }
                }
            }
        }
        let error = slot.error.clone();
        drop(slot);
        self.grants(scope, snapshot, source, error).await
    }

    async fn grants(
        &self,
        scope: Scope,
        snapshot: Option<Snapshot>,
        source: Source,
        error: Option<String>,
    ) -> Grants {
        let availability = match &snapshot {
            None => Availability::Unavailable,
            Some(snapshot) if snapshot.data.is_empty() => Availability::Empty,
            Some(_) => Availability::Available,
        };
        let mut grants = Grants {
            licenses: Vec::new(),
            availability,
            source: snapshot.is_some().then_some(source),
            last_updated: None,
            profile: self.profile.as_str(),
            scope: scope.as_str(),
            error,
        };
        let Some(snapshot) = snapshot else {
            return grants;
        };
        grants.licenses = snapshot.data;
        grants.last_updated = Some(snapshot.last_updated);
        if scope != Scope::ALL {
            let slot = self.slot(Scope::ALL);
            let catalogue = self.read(Scope::ALL, &*slot.lock().await);
            if let Some(catalogue) =
                catalogue.filter(|catalogue| catalogue.fetched_at >= snapshot.fetched_at)
            {
                grants
                    .licenses
                    .retain(|license| catalogue.data.contains(license));
                if grants.licenses.is_empty() {
                    grants.availability = Availability::Empty;
                }
            }
        }
        grants
    }

    async fn fetch(&self, scope: Scope, timeout: Duration) -> Result<Snapshot, String> {
        if timeout.is_zero() {
            return Err("License refresh time budget exhausted.".to_owned());
        }
        let mut address = format!(
            "{}/api/v1/licenses/{}",
            self.access.url,
            self.profile.as_str()
        );
        if scope != Scope::ALL {
            address = format!("{address}/{}", scope.as_str());
        }
        let fetched_at = now();
        let answer = self
            .client
            .get_with_key(&address, &self.access.key, timeout)
            .await
            .ok()
            .filter(|answer| answer.status == 200)
            .ok_or("ERNIE license request failed.")?;
        Ok(Snapshot {
            version: 1,
            origin: self.access.url.clone(),
            profile: self.profile.as_str().to_owned(),
            scope: scope.as_str().to_owned(),
            fetched_at,
            last_updated: rfc3339(Timestamp::now()),
            data: decode(&answer.body)?,
        })
    }

    fn read(&self, scope: Scope, slot: &Slot) -> Option<Snapshot> {
        if slot.unwritten.is_some() {
            return slot.unwritten.clone();
        }
        let content = fs::read(self.path(scope)).ok()?;
        let snapshot: Snapshot = serde_json::from_slice(&content).ok()?;
        let is_ours = snapshot.version == 1
            && snapshot.origin == self.access.url
            && snapshot.profile == self.profile.as_str()
            && snapshot.scope == scope.as_str()
            && snapshot.fetched_at <= now() + 1.0;
        is_ours.then_some(snapshot)
    }

    fn path(&self, scope: Scope) -> PathBuf {
        let origin = storage::hex(&Sha256::digest(self.access.url.as_bytes()));
        self.cache_dir.join(format!(
            "ernie_licenses_{origin}_{}_{}.json",
            self.profile.as_str(),
            scope.as_str()
        ))
    }

    fn slot(&self, scope: Scope) -> std::sync::Arc<Mutex<Slot>> {
        self.lock_slots().entry(scope).or_default().clone()
    }

    fn known_scopes(&self) -> Vec<Scope> {
        let asked = self.lock_slots();
        Scope::every()
            .filter(|scope| {
                *scope == Scope::ALL || asked.contains_key(scope) || self.path(*scope).is_file()
            })
            .collect()
    }

    fn lock_slots(&self) -> std::sync::MutexGuard<'_, HashMap<Scope, std::sync::Arc<Mutex<Slot>>>> {
        self.slots.lock().expect("nothing panics with this lock")
    }
}

fn now() -> f64 {
    Timestamp::now().as_duration().as_secs_f64()
}

/// Checks ERNIE's answer. The messages are those of ELMO.
fn decode(json: &[u8]) -> Result<Vec<License>, String> {
    let rows: Value = serde_json::from_slice(json).map_err(|_| "Invalid ERNIE license JSON.")?;
    let Value::Array(rows) = rows else {
        return Err("ERNIE licenses must be a JSON list.".to_owned());
    };
    let mut licenses: Vec<License> = Vec::with_capacity(rows.len());
    for (index, row) in rows.iter().enumerate() {
        let license = decode_row(row)
            .map_err(|problem| format!("Invalid ERNIE license {problem} at index {index}."))?;
        if let Some(known) = licenses.iter().find(|known| known.id == license.id) {
            if *known != license {
                return Err(format!("Conflicting ERNIE license ID at index {index}."));
            }
            continue;
        }
        if licenses
            .iter()
            .any(|known| known.identity() == license.identity())
        {
            return Err(format!(
                "Conflicting ERNIE license identifier at index {index}."
            ));
        }
        licenses.push(license);
    }
    Ok(licenses)
}

fn decode_row(row: &Value) -> Result<License, &'static str> {
    let row = row.as_object().ok_or("object")?;
    let text = |field: &'static str| {
        let value = row.get(field).and_then(Value::as_str);
        value
            .filter(|value| !value.trim().is_empty())
            .map(str::to_owned)
            .ok_or(field)
    };
    let uri = |field: &'static str| match row.get(field) {
        Some(Value::Null) => Ok(None),
        Some(Value::String(uri)) if is_absolute_uri(uri) => Ok(Some(uri.clone())),
        _ => Err(field),
    };
    Ok(License {
        id: row
            .get("id")
            .and_then(Value::as_i64)
            .filter(|id| *id > 0)
            .ok_or("ID")?,
        identifier: text("identifier")?,
        name: text("name")?,
        uri: uri("uri")?,
        scheme_uri: uri("scheme_uri")?,
    })
}

fn is_absolute_uri(value: &str) -> bool {
    let has_wrong_character = value.chars().any(|character| {
        character <= ' ' || character == '\x7f' || "<>\"{}|\\^`".contains(character)
    });
    let has_wrong_escape = value.split('%').skip(1).any(|rest| {
        !(rest.len() >= 2 && rest.bytes().take(2).all(|byte| byte.is_ascii_hexdigit()))
    });
    if has_wrong_character || has_wrong_escape {
        return false;
    }
    match reqwest::Url::parse(value) {
        Ok(url) if ["http", "https", "ftp", "ftps"].contains(&url.scheme()) => {
            // The parser also accepts "https:/gfz.de" and "https:///gfz.de".
            let host = value.split_once("://").map(|(_, host)| host);
            value.is_ascii() && host.is_some_and(|host| !host.starts_with('/'))
        }
        Ok(_) => true,
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BY: &str = r#"{"id": 1, "identifier": "CC-BY-4.0", "name": "CC BY", "uri": "https://creativecommons.org/licenses/by/4.0/", "scheme_uri": "https://spdx.org/licenses/"}"#;

    fn message(rows: &str) -> String {
        decode(rows.as_bytes()).unwrap_err()
    }

    #[test]
    fn a_wrong_row_rejects_the_answer() {
        assert_eq!(decode(format!("[{BY}, {BY}]").as_bytes()).unwrap().len(), 1);
        assert_eq!(message("{}"), "ERNIE licenses must be a JSON list.");
        let without = |from: &str, to: &str| message(&format!("[{BY}, {}]", BY.replace(from, to)));
        assert_eq!(
            without(r#""id": 1"#, r#""id": "1""#),
            "Invalid ERNIE license ID at index 1."
        );
        assert_eq!(
            without(r#""CC BY""#, r#""  ""#),
            "Invalid ERNIE license name at index 1."
        );
        assert_eq!(
            without(r#""uri""#, r#""url""#),
            "Invalid ERNIE license uri at index 1."
        );
        assert_eq!(
            without(r#""CC BY""#, r#""Other""#),
            "Conflicting ERNIE license ID at index 1."
        );
        assert_eq!(
            without(
                r#""id": 1, "identifier": "CC"#,
                r#""id": 2, "identifier": "cc"#
            ),
            "Conflicting ERNIE license identifier at index 1."
        );
    }

    #[test]
    fn only_complete_addresses_count() {
        for uri in [
            "https://gfz.de/a%20b",
            "urn:nbn:de:kobv:b103-1",
            "ftp://gfz.de",
        ] {
            assert!(is_absolute_uri(uri), "{uri}");
        }
        for uri in [
            "gfz.de",
            "https:///x",
            "https:gfz.de",
            "https://gfz.de/a b",
            "https://gfz.de/%2",
            "",
        ] {
            assert!(!is_absolute_uri(uri), "{uri}");
        }
    }

    #[test]
    fn resource_types_are_found_by_name() {
        let find = |name| Scope::of_resource_type(name).map(Scope::as_str);
        assert_eq!(find("Data Paper"), Some("data-paper"));
        assert_eq!(find("DataPaper"), Some("data-paper"));
        assert_eq!(find("Sample"), None);
    }

    #[test]
    fn a_chosen_license_is_recognised() {
        let allowed = &decode(format!("[{BY}]").as_bytes()).unwrap()[0];
        let chosen = |identifier: &str, uri: &str, scheme: &str| relmo_core::dataset::License {
            identifier: identifier.to_owned(),
            uri: uri.to_owned(),
            scheme_uri: scheme.to_owned(),
            ..Default::default()
        };
        let by = "https://creativecommons.org/licenses/by/4.0/";
        assert!(is_same(
            &chosen("cc-by-4.0", "", "https://spdx.org/licenses"),
            allowed
        ));
        assert!(is_same(&chosen("", by, ""), allowed));
        assert!(!is_same(&chosen("CC-BY-4.0", by, ""), allowed));
        assert!(!is_same(
            &chosen("CC-BY-4.0", "https://other.example/", SPDX),
            allowed
        ));
        assert!(!is_same(&chosen("", "", ""), allowed));
    }
}
