//! Lists that the server gets from ERNIE.
//!
//! Every list is kept in memory and as a file in the format of ELMO's cache. The file
//! lets RELMO work while ERNIE is down, and instances can share the directory.

pub mod licenses;

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use jiff::Timestamp;
use relmo_core::config::Variant;
use serde::de::{DeserializeOwned, IgnoredAny};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use tokio::sync::Mutex;

use crate::storage;
use crate::upstream::Client;

/// Age at which a list is fetched again, as in ELMO.
pub const MAX_AGE: Duration = Duration::from_secs(24 * 60 * 60);

const TIMEOUT: Duration = Duration::from_secs(10);

/// After a failure ERNIE is left alone for this long, so that visitors do not all wait
/// for the timeout while it is down.
const RETRY_AFTER: Duration = Duration::from_secs(60);

/// Where ERNIE is and how to get in.
#[derive(Clone)]
pub struct Access {
    pub url: String,
    pub key: String,
}

impl std::fmt::Debug for Access {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Settings can end up in the log, the key must not.
        formatter
            .debug_struct("Access")
            .field("url", &self.url)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum List {
    ResourceTypes,
    TitleTypes,
    DescriptionTypes,
    Languages,
    PersonRoles,
    InstitutionRoles,
    RelationTypes,
    IdentifierTypes,
    Instruments,
    MslLaboratories,
    ScienceKeywords,
    Platforms,
    InstrumentKeywords,
    Chronostratigraphy,
    Gemet,
    ThesauriAvailability,
}

impl List {
    /// In the order of ELMO's cache status.
    pub const ALL: [Self; 16] = [
        Self::ResourceTypes,
        Self::TitleTypes,
        Self::DescriptionTypes,
        Self::Languages,
        Self::PersonRoles,
        Self::InstitutionRoles,
        Self::RelationTypes,
        Self::IdentifierTypes,
        Self::Instruments,
        Self::MslLaboratories,
        Self::ScienceKeywords,
        Self::Platforms,
        Self::InstrumentKeywords,
        Self::Chronostratigraphy,
        Self::Gemet,
        Self::ThesauriAvailability,
    ];

    /// Name in the cache status, address at ERNIE and name of the file.
    fn names(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::ResourceTypes => (
                "resourceTypes",
                "resource-types/elmo",
                "ernie_resource_types",
            ),
            Self::TitleTypes => ("titleTypes", "title-types/elmo", "ernie_title_types"),
            Self::DescriptionTypes => (
                "descriptionTypes",
                "description-types/elmo",
                "ernie_description_types",
            ),
            Self::Languages => ("languages", "languages/elmo", "ernie_languages"),
            Self::PersonRoles => (
                "contributorPersonRoles",
                "roles/contributor-persons/elmo",
                "ernie_contributor_person_roles",
            ),
            Self::InstitutionRoles => (
                "contributorInstitutionRoles",
                "roles/contributor-institutions/elmo",
                "ernie_contributor_institution_roles",
            ),
            Self::RelationTypes => (
                "relationTypes",
                "relation-types/elmo",
                "ernie_relation_types",
            ),
            Self::IdentifierTypes => (
                "identifierTypes",
                "identifier-types/elmo",
                "ernie_identifier_types",
            ),
            Self::Instruments => (
                "pid4instInstruments",
                "vocabularies/pid4inst-instruments",
                "ernie_pid4inst",
            ),
            Self::MslLaboratories => ("mslLabs", "vocabularies/msl-laboratories", "ernie_msl_labs"),
            Self::ScienceKeywords => (
                "gcmdScienceKeywords",
                "vocabularies/gcmd-science-keywords",
                "ernie_gcmd_science_keywords",
            ),
            Self::Platforms => (
                "gcmdPlatforms",
                "vocabularies/gcmd-platforms",
                "ernie_gcmd_platforms",
            ),
            Self::InstrumentKeywords => (
                "gcmdInstruments",
                "vocabularies/gcmd-instruments",
                "ernie_gcmd_instruments",
            ),
            Self::Chronostratigraphy => (
                "chronostratTimescale",
                "vocabularies/chronostrat-timescale",
                "ernie_chronostrat_timescale",
            ),
            Self::Gemet => ("gemet", "vocabularies/gemet", "ernie_gemet"),
            Self::ThesauriAvailability => (
                "thesauriAvailability",
                "vocabularies/thesauri-availability",
                "ernie_thesauri_availability",
            ),
        }
    }

    pub fn key(self) -> &'static str {
        self.names().0
    }
}

/// The lists that ERNIE prepares for an edition. Only MSL has its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    Elmo,
    ElmoMsl,
}

impl Profile {
    pub fn of(variant: Variant) -> Self {
        match variant {
            Variant::Msl => Self::ElmoMsl,
            Variant::Standard | Variant::Gem => Self::Elmo,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Elmo => "elmo",
            Self::ElmoMsl => "elmo-msl",
        }
    }
}

/// A list as ERNIE sent it.
#[derive(Debug)]
pub struct Snapshot {
    /// When this instance has fetched it.
    last_updated: Timestamp,
    data: Box<RawValue>,
    items: usize,
    /// When the vocabulary itself was updated, if ERNIE says so.
    state: Option<String>,
}

impl Snapshot {
    /// `None` if there is nothing in it.
    fn new(list: List, data: Box<RawValue>, last_updated: Timestamp) -> Option<Self> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Vocabulary {
            last_updated: String,
        }
        let items = count(list, data.get()).filter(|_| !is_empty(data.get()))?;
        let vocabulary = serde_json::from_str::<Vocabulary>(data.get());
        Some(Self {
            last_updated,
            items,
            state: vocabulary.ok().map(|vocabulary| vocabulary.last_updated),
            data,
        })
    }

    /// The unchanged JSON text.
    pub fn json(&self) -> &str {
        self.data.get()
    }

    pub fn last_updated(&self) -> Timestamp {
        self.last_updated
    }

    fn is_valid(&self) -> bool {
        age(self.last_updated) < MAX_AGE
    }
}

/// The file format of ELMO's cache.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CacheFile<Data> {
    last_updated: Timestamp,
    ttl: u64,
    source: String,
    data: Data,
}

#[derive(Default)]
struct Slot {
    snapshot: Option<Arc<Snapshot>>,
    /// When the file was changed that `snapshot` comes from.
    file_time: Option<SystemTime>,
    failed_at: Option<Instant>,
}

/// State of a list for administrators.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    exists: bool,
    valid: bool,
    last_updated: Option<String>,
    age: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    age_formatted: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ttl: Option<u64>,
    item_count: usize,
}

pub struct Ernie {
    access: Access,
    profile: Profile,
    cache_dir: PathBuf,
    client: Client,
    slots: [Mutex<Slot>; List::ALL.len()],
    pub licenses: licenses::Licenses,
}

impl Ernie {
    pub fn new(access: Access, variant: Variant, cache_dir: PathBuf, client: Client) -> Self {
        let profile = Profile::of(variant);
        Self {
            licenses: licenses::Licenses::new(
                access.clone(),
                profile,
                cache_dir.clone(),
                client.clone(),
            ),
            access,
            profile,
            cache_dir,
            client,
            slots: std::array::from_fn(|_| Mutex::default()),
        }
    }

    /// The list from the cache, from ERNIE or, if ERNIE fails, an outdated one.
    pub async fn get(&self, list: List) -> Option<Arc<Snapshot>> {
        // Whoever comes while the list is being fetched waits here and then finds it.
        let mut slot = self.slots[list as usize].lock().await;
        self.read_file(list, &mut slot);
        let is_valid = slot
            .snapshot
            .as_ref()
            .is_some_and(|snapshot| snapshot.is_valid());
        let is_resting = slot
            .failed_at
            .is_some_and(|failed| failed.elapsed() < RETRY_AFTER);
        if !is_valid && !is_resting {
            self.fetch(list, &mut slot).await;
        }
        slot.snapshot.clone()
    }

    /// When the list was fetched that is there right now. Does not fetch anything.
    pub async fn last_updated(&self, list: List) -> Option<Timestamp> {
        let mut slot = self.slots[list as usize].lock().await;
        self.read_file(list, &mut slot);
        slot.snapshot.as_ref().map(|snapshot| snapshot.last_updated)
    }

    /// The state of the vocabulary that is there right now. Does not fetch anything.
    pub async fn state(&self, list: List) -> Option<String> {
        let mut slot = self.slots[list as usize].lock().await;
        self.read_file(list, &mut slot);
        let snapshot = slot.snapshot.as_deref()?;
        let state = snapshot.state.clone();
        Some(state.unwrap_or_else(|| rfc3339(snapshot.last_updated)))
    }

    /// Whether there is anything to show for this list. Only asks ERNIE if there is nothing yet.
    pub async fn has(&self, list: List) -> bool {
        self.last_updated(list).await.is_some() || self.get(list).await.is_some()
    }

    /// The list in a type of our own. `None` if there is no list or if it looks different.
    pub async fn read<T: DeserializeOwned>(&self, list: List) -> Option<T> {
        let snapshot = self.get(list).await?;
        serde_json::from_str(snapshot.json())
            .inspect_err(|error| {
                tracing::error!("ERNIE: {} has an unknown format: {error}", list.key());
            })
            .ok()
    }

    /// Fetches everything again. Tells for every list whether that worked.
    pub async fn refresh(&self) -> Vec<(String, bool)> {
        let mut results = Vec::new();
        for list in List::ALL {
            let mut slot = self.slots[list as usize].lock().await;
            results.push((list.key().to_owned(), self.fetch(list, &mut slot).await));
        }
        results.extend(self.licenses.refresh().await);
        results
    }

    pub async fn status(&self) -> Vec<(String, Status)> {
        let mut states = Vec::new();
        for list in List::ALL {
            let mut slot = self.slots[list as usize].lock().await;
            self.read_file(list, &mut slot);
            states.push((list.key().to_owned(), status(slot.snapshot.as_deref())));
        }
        states
    }

    async fn fetch(&self, list: List, slot: &mut Slot) -> bool {
        match self.request(list).await {
            Ok(snapshot) => {
                let file = CacheFile {
                    last_updated: snapshot.last_updated,
                    ttl: MAX_AGE.as_secs(),
                    source: "ernie".to_owned(),
                    data: &snapshot.data,
                };
                let path = self.path(list);
                match storage::write_json(&path, &file) {
                    Ok(()) => slot.file_time = storage::modified(&path),
                    // The list in memory is enough until the next start.
                    Err(error) => tracing::error!("cannot write {}: {error}", path.display()),
                }
                slot.snapshot = Some(Arc::new(snapshot));
                slot.failed_at = None;
                true
            }
            Err(error) => {
                tracing::warn!("ERNIE: no {}: {error}", list.key());
                slot.failed_at = Some(Instant::now());
                false
            }
        }
    }

    async fn request(&self, list: List) -> Result<Snapshot, String> {
        let address = format!("{}/api/v1/{}", self.access.url, self.endpoint(list));
        let answer = self
            .client
            .get_with_key(&address, &self.access.key, TIMEOUT)
            .await
            .map_err(|error| error.message)?;
        if answer.status != 200 {
            return Err(format!("status {}", answer.status));
        }
        let data: Box<RawValue> = serde_json::from_slice(&answer.body)
            .map_err(|error| format!("the answer is not JSON: {error}"))?;
        Snapshot::new(list, data, Timestamp::now()).ok_or_else(|| "the answer is empty".to_owned())
    }

    /// Takes over what another instance or an earlier run has written.
    fn read_file(&self, list: List, slot: &mut Slot) {
        let path = self.path(list);
        let file_time = storage::modified(&path);
        if file_time.is_none() || file_time == slot.file_time {
            return;
        }
        slot.file_time = file_time;
        let content = fs::read(&path).map_err(|error| error.to_string());
        let file = content.and_then(|content| {
            serde_json::from_slice::<CacheFile<Box<RawValue>>>(&content)
                .map_err(|error| error.to_string())
        });
        match file {
            Ok(file) => {
                if let Some(snapshot) = Snapshot::new(list, file.data, file.last_updated) {
                    slot.snapshot = Some(Arc::new(snapshot));
                }
            }
            Err(error) => tracing::warn!("{} is damaged: {error}", path.display()),
        }
    }

    fn endpoint(&self, list: List) -> String {
        let endpoint = list.names().1;
        match (list, self.profile) {
            (List::ResourceTypes, Profile::ElmoMsl) => format!("{endpoint}-msl"),
            _ => endpoint.to_owned(),
        }
    }

    fn path(&self, list: List) -> PathBuf {
        let name = list.names().2;
        self.cache_dir.join(match (list, self.profile) {
            (List::ResourceTypes, Profile::ElmoMsl) => format!("{name}_elmo_msl.json"),
            _ => format!("{name}.json"),
        })
    }
}

fn status(snapshot: Option<&Snapshot>) -> Status {
    let Some(snapshot) = snapshot else {
        return Status {
            exists: false,
            valid: false,
            last_updated: None,
            age: None,
            age_formatted: None,
            ttl: None,
            item_count: 0,
        };
    };
    let age = age(snapshot.last_updated).as_secs();
    Status {
        exists: true,
        valid: snapshot.is_valid(),
        last_updated: Some(rfc3339(snapshot.last_updated)),
        age: Some(age),
        age_formatted: Some((age > 0).then(|| format_age(age))),
        ttl: Some(MAX_AGE.as_secs()),
        item_count: snapshot.items,
    }
}

/// Number of entries. `None` if the text is neither a list nor an object.
fn count(list: List, json: &str) -> Option<usize> {
    #[derive(Deserialize)]
    struct Vocabulary {
        data: Vec<IgnoredAny>,
    }
    if list == List::MslLaboratories
        && let Ok(vocabulary) = serde_json::from_str::<Vocabulary>(json)
    {
        return Some(vocabulary.data.len());
    }
    serde_json::from_str::<Vec<IgnoredAny>>(json)
        .map(|entries| entries.len())
        .or_else(|_| {
            serde_json::from_str::<HashMap<String, IgnoredAny>>(json).map(|entries| entries.len())
        })
        .ok()
}

fn is_empty(json: &str) -> bool {
    let inside = json
        .trim()
        .strip_prefix(['[', '{'])
        .and_then(|rest| rest.strip_suffix([']', '}']));
    inside.is_none_or(|inside| inside.trim().is_empty())
}

fn age(time: Timestamp) -> Duration {
    Timestamp::now()
        .duration_since(time)
        .try_into()
        .unwrap_or_default()
}

/// Date and time like PHP's `date('c')`.
pub fn rfc3339(time: Timestamp) -> String {
    time.strftime("%Y-%m-%dT%H:%M:%S+00:00").to_string()
}

fn format_age(seconds: u64) -> String {
    let count = |number: u64, unit: &str| {
        let plural = if number > 1 { "s" } else { "" };
        format!("{number} {unit}{plural}")
    };
    match seconds {
        0..60 => format!("{seconds} seconds"),
        60..3600 => count(seconds / 60, "minute"),
        _ => format!(
            "{} {}",
            count(seconds / 3600, "hour"),
            count(seconds % 3600 / 60, "minute")
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ages_read_like_in_elmo() {
        assert_eq!(format_age(1), "1 seconds");
        assert_eq!(format_age(60), "1 minute");
        assert_eq!(format_age(150), "2 minutes");
        assert_eq!(format_age(3600), "1 hour 0 minute");
        assert_eq!(format_age(90_000), "25 hours 0 minute");
        assert_eq!(format_age(7320), "2 hours 2 minutes");
    }

    #[test]
    fn entries_are_counted_at_the_top() {
        assert_eq!(count(List::Gemet, "[1, [2, 3]]"), Some(2));
        assert_eq!(
            count(List::Gemet, r#"{"data": [1, 2, 3], "total": 3}"#),
            Some(2)
        );
        assert_eq!(
            count(List::MslLaboratories, r#"{"data": [1, 2, 3], "total": 3}"#),
            Some(3)
        );
        assert_eq!(count(List::Gemet, "\"text\""), None);
        for empty in ["[]", " { } ", "null", "\"text\""] {
            assert!(is_empty(empty), "{empty}");
        }
        assert!(!is_empty("[0]"));
    }

    #[test]
    fn a_vocabulary_knows_its_own_state() {
        let snapshot = |json: &str| {
            let data = RawValue::from_string(json.to_owned()).unwrap();
            Snapshot::new(List::Chronostratigraphy, data, Timestamp::now())
        };
        let state = |json: &str| snapshot(json).unwrap().state;
        let vocabulary = r#"{"lastUpdated": "2026-05-13T08:00:00+00:00", "data": [{}]}"#;
        assert_eq!(state(vocabulary).unwrap(), "2026-05-13T08:00:00+00:00");
        assert_eq!(state(r#"{"data": [{}]}"#), None);
        assert_eq!(state("[1]"), None);
        assert!(snapshot("{}").is_none());
    }

    #[test]
    fn the_key_stays_out_of_the_log() {
        let access = Access {
            url: "https://ernie.example".to_owned(),
            key: "secret".to_owned(),
        };
        assert!(!format!("{access:?}").contains("secret"));
    }
}
