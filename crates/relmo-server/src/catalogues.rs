//! Large lists: research organisations, funders, time zones and the vocabulary of the
//! multi-scale laboratories. ERNIE has the organisations, the others come from elsewhere.
//!
//! An administrator updates them through the API. The files keep ELMO's names and
//! format. All but the organisations are also delivered to the browser.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::fs;
use std::io::{BufReader, Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, RwLock};
use std::time::{Duration, SystemTime};

use relmo_core::thesaurus::msl_vocabulary;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::ernie::{self, Access};
use crate::settings::Secret;
use crate::storage;
use crate::upstream::{Client, Services, encode};

/// Time for a download. The list of all organisations has more than 30 MB.
const TIMEOUT: Duration = Duration::from_secs(300);

/// How often to look whether a list is missing or too old.
const LOOK_AGAIN: Duration = Duration::from_secs(60 * 60);

/// The largest page that Crossref delivers.
const FUNDERS_PER_REQUEST: usize = 1000;
const CROSSREF_PAUSE: Duration = Duration::from_secs(1);
const CROSSREF_RETRIES: u32 = 3;
const CROSSREF_RETRY_PAUSE: Duration = Duration::from_secs(5);

/// The unpacked list of organisations has some 300 MB. More than this is not our file.
const LARGEST_DUMP: u64 = 2_000_000_000;

/// The MSL vocabulary is looked for in the versions 1.x up to this one, the latest first.
const LATEST_MSL_VERSION: u8 = 20;
const MSL_VOCABULARY: &str = "thesauri/msl-vocabularies.json";

/// Organisations with many institutes, subsidiaries and partners in ROR, those with the most
/// first. tools/ror/prominent.py writes this list.
const PROMINENT: &str = include_str!("prominent.txt");

/// What RELMO wants to know about its copy of the MSL vocabulary.
pub struct MslVocabulary {
    pub last_updated: String,
    /// For example `1.4`
    pub version: String,
}

impl MslVocabulary {
    fn read(directory: &Path) -> Option<Self> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct File {
            last_updated: String,
            data: Vec<Root>,
        }
        #[derive(Deserialize)]
        struct Root {
            id: String,
        }
        let file = fs::read(directory.join(MSL_VOCABULARY)).ok()?;
        let file: File = serde_json::from_slice(&file).ok()?;
        let mut versions = file.data.iter().filter_map(|root| msl_vocabulary(&root.id));
        Some(Self {
            version: versions.next()?.1.to_owned(),
            last_updated: file.last_updated,
        })
    }

    /// The version as numbers, because 1.10 comes after 1.9.
    fn order(&self) -> Vec<u32> {
        let numbers = self.version.split('.');
        numbers.map(|number| number.parse().unwrap_or(0)).collect()
    }
}

/// A research organisation from ROR.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Organisation {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub other: Vec<String>,
}

/// Lowercase names for the search. Making them for every request takes too long.
struct Searchable {
    organisation: Organisation,
    name: String,
    other: Vec<String>,
    /// The place in the list of prominent organisations. All others share the last one.
    prominence: usize,
}

#[derive(Serialize)]
pub struct Timezone {
    value: String,
    label: String,
}

pub struct Catalogues {
    /// Updated lists.
    directory: PathBuf,
    client: Client,
    ernie: Option<Access>,
    services: Services,
    timezone_key: Option<Secret>,
    organisations: RwLock<Arc<Vec<Searchable>>>,
    /// When the file was changed that `organisations` comes from.
    organisations_time: Mutex<Option<SystemTime>>,
}

impl From<Organisation> for Searchable {
    fn from(organisation: Organisation) -> Self {
        let other = organisation.other.iter().map(|name| name.to_lowercase());
        let id = organisation.id.rsplit('/').next().unwrap_or_default();
        Self {
            name: organisation.name.to_lowercase(),
            other: other.collect(),
            prominence: prominence(id),
            organisation,
        }
    }
}

impl Searchable {
    /// ROR writes the country behind the names of companies: `Daimler (Germany)`. Others have
    /// their abbreviation there.
    fn is_company(&self) -> bool {
        let addition = self
            .name
            .strip_suffix(')')
            .and_then(|name| name.rsplit_once(" ("));
        addition.is_some_and(|(_, addition)| !self.other.iter().any(|name| name == addition))
    }
}

fn prominence(id: &str) -> usize {
    static PLACES: LazyLock<HashMap<&str, usize>> = LazyLock::new(|| {
        let ids = PROMINENT.lines().filter(|line| !line.starts_with('#'));
        ids.enumerate().map(|(place, id)| (id, place)).collect()
    });
    PLACES.get(id).copied().unwrap_or(usize::MAX)
}

/// The best hits come first. Whoever types `KIT` means the organisations that are called
/// this, not those with a "kit" in the name.
fn search(organisations: &[Searchable], query: &str, limit: usize) -> Vec<Organisation> {
    /// The last of the ranks that need an order of their own.
    const BEGINNING: usize = 3;
    let query = query.trim().to_lowercase();
    if query.chars().count() < 2 {
        return Vec::new();
    }
    let rank = |entry: &Searchable| {
        if entry.name == query {
            return Some(0);
        }
        if entry.other.contains(&query) {
            return Some(1);
        }
        if let Some(rest) = entry.name.strip_prefix(&query) {
            let is_whole_word = !rest.starts_with(char::is_alphanumeric);
            return Some(if is_whole_word { 2 } else { BEGINNING });
        }
        if entry.name.contains(&query) {
            return Some(4);
        }
        let is_in_other = entry.other.iter().any(|name| name.contains(&query));
        is_in_other.then_some(5)
    };
    let mut hits: [Vec<&Searchable>; 6] = Default::default();
    for entry in organisations {
        if let Some(rank) = rank(entry)
            && (rank <= BEGINNING || hits[rank].len() < limit)
        {
            hits[rank].push(entry);
        }
    }
    // Eleven organisations are called KIT. Most people look for one with many institutes or
    // with names in many languages, and hardly anybody for a company.
    for same_name in &mut hits[..=1] {
        same_name.sort_by_key(|entry| {
            let names = Reverse(entry.other.len());
            (entry.prominence, entry.is_company(), names)
        });
    }
    for beginning in &mut hits[2..=BEGINNING] {
        beginning.sort_by_key(|entry| entry.prominence);
    }
    let hits = hits.into_iter().flatten().take(limit);
    hits.map(|entry| entry.organisation.clone()).collect()
}

impl Catalogues {
    pub fn new(
        directory: PathBuf,
        client: Client,
        ernie: Option<Access>,
        services: Services,
        timezone_key: Option<Secret>,
    ) -> Self {
        let catalogues = Self {
            directory,
            client,
            ernie,
            services,
            timezone_key,
            organisations: RwLock::default(),
            organisations_time: Mutex::default(),
        };
        catalogues.read_changes();
        catalogues
    }

    /// Updated lists for the browser. The organisations are too large for it.
    pub fn public_directory(&self) -> PathBuf {
        self.directory.join("data")
    }

    /// The MSL vocabulary that this server delivers. An updated one has priority over the
    /// one that comes with RELMO.
    pub fn msl_vocabulary(&self, data_dir: &Path) -> Option<MslVocabulary> {
        MslVocabulary::read(&self.public_directory()).or_else(|| MslVocabulary::read(data_dir))
    }

    /// Removes an updated MSL vocabulary as soon as RELMO brings a later version along.
    pub fn remove_outdated_vocabulary(&self, data_dir: &Path) {
        let (Some(updated), Some(own)) = (
            MslVocabulary::read(&self.public_directory()),
            MslVocabulary::read(data_dir),
        ) else {
            return;
        };
        if updated.order() < own.order() {
            match fs::remove_file(self.public_directory().join(MSL_VOCABULARY)) {
                Ok(()) => tracing::info!(
                    "using the MSL vocabulary {} instead of {}",
                    own.version,
                    updated.version
                ),
                Err(error) => tracing::error!("the old MSL vocabulary stays: {error}"),
            }
        }
    }

    /// Takes over the list that another instance has fetched.
    pub fn read_changes(&self) {
        let changed = storage::modified(&self.organisations_file());
        let mut known = self.organisations_time.lock().expect("nothing panics here");
        if changed.is_none() || changed == *known {
            return;
        }
        match read_organisations(&self.organisations_file()) {
            Ok(organisations) => self.use_organisations(organisations),
            Err(error) => tracing::error!("{error}"),
        }
        *known = changed;
    }

    /// Fetches missing lists now and whenever one disappears, and the organisations from
    /// ERNIE once a day. Never ends.
    pub async fn keep_current(&self, data_dir: &Path) {
        loop {
            self.fetch_missing(data_dir).await;
            tokio::time::sleep(LOOK_AGAIN).await;
            let changed = storage::modified(&self.organisations_file());
            let age = changed.and_then(|changed| changed.elapsed().ok());
            if age.is_some_and(|age| age > ernie::MAX_AGE)
                && let Some(Err(error)) = self.organisations_from_ernie().await
            {
                tracing::warn!("the list of organisations stays as it is: {error}");
            }
        }
    }

    /// Fetches the lists that are neither in the cache nor in `data_dir`.
    async fn fetch_missing(&self, data_dir: &Path) {
        let is_missing = |name: &str| {
            !self.public_directory().join(name).is_file() && !data_dir.join(name).is_file()
        };
        let mut results = Vec::new();
        // Files of the first version have no names, because ROR had changed its format.
        let has_organisations = !self
            .organisations
            .read()
            .expect("nothing panics here")
            .is_empty();
        if !has_organisations {
            results.push(("organisations", self.update_organisations().await.map(drop)));
        }
        if is_missing("funders.json") {
            results.push(("funders", self.update_funders().await.map(drop)));
        }
        if is_missing("timezones.json") && self.timezone_key.is_some() {
            results.push(("time zones", self.update_timezones().await.map(drop)));
        }
        for (name, result) in results {
            match result {
                Ok(()) => tracing::info!("fetched the missing list of {name}"),
                Err(error) => tracing::warn!("there is no list of {name}: {error}"),
            }
        }
    }

    fn organisations_file(&self) -> PathBuf {
        self.directory.join("affiliations.json")
    }

    fn use_organisations(&self, organisations: Vec<Organisation>) {
        let searchable = organisations
            .into_iter()
            .filter(|organisation| !organisation.name.is_empty())
            .map(Searchable::from)
            .collect();
        *self.organisations.write().expect("nothing panics here") = Arc::new(searchable);
    }

    /// Finds organisations by name or by another name such as an abbreviation.
    pub fn search(&self, query: &str, limit: usize) -> Vec<Organisation> {
        let organisations = self
            .organisations
            .read()
            .expect("nothing panics here")
            .clone();
        search(&organisations, query, limit)
    }

    /// Fetches all organisations from ERNIE, or from ROR if ERNIE does not have them.
    pub async fn update_organisations(&self) -> Result<usize, String> {
        match self.organisations_from_ernie().await {
            Some(Ok(count)) => return Ok(count),
            Some(Err(error)) => tracing::warn!("asking ROR for the organisations: {error}"),
            None => {}
        }
        self.organisations_from_ror().await
    }

    fn replace_organisations(&self, organisations: Vec<Organisation>) -> Result<usize, String> {
        let count = organisations.len();
        save(&self.organisations_file(), &organisations)?;
        self.use_organisations(organisations);
        Ok(count)
    }

    /// `None` if this installation has no ERNIE.
    async fn organisations_from_ernie(&self) -> Option<Result<usize, String>> {
        let access = self.ernie.as_ref()?;
        let fetch = async || {
            let address = format!("{}/api/v1/ror-affiliations/elmo", access.url);
            let answer = (self.client)
                .get_with_key(&address, &access.key, TIMEOUT)
                .await
                .map_err(|error| error.message)?;
            if answer.status != 200 {
                return Err(format!("status {}", answer.status));
            }
            let organisations =
                off_the_runtime(move || organisations_of_ernie(&answer.body)).await??;
            self.replace_organisations(organisations)
        };
        let result = fetch().await;
        Some(result.map_err(|error| format!("ERNIE has no organisations: {error}")))
    }

    /// Fetches all organisations from ROR's latest data dump.
    async fn organisations_from_ror(&self) -> Result<usize, String> {
        #[derive(Deserialize)]
        struct Records {
            hits: Hits,
        }
        #[derive(Deserialize)]
        struct Hits {
            hits: Vec<Record>,
        }
        #[derive(Deserialize)]
        struct Record {
            files: Vec<File>,
        }
        #[derive(Deserialize)]
        struct File {
            links: Links,
        }
        #[derive(Deserialize)]
        struct Links {
            #[serde(rename = "self")]
            itself: String,
        }

        let address = format!(
            "{}/api/communities/ror-data/records?q=&sort=newest",
            self.services.zenodo
        );
        let records = self
            .download(&address)
            .await
            .ok_or("Failed to fetch ROR data dump metadata from Zenodo")?;
        let file = serde_json::from_slice::<Records>(&records)
            .ok()
            .and_then(|records| records.hits.hits.into_iter().next())
            .and_then(|record| record.files.into_iter().next())
            .ok_or("Invalid metadata structure from Zenodo")?;
        let archive = self
            .download(&file.links.itself)
            .await
            .ok_or("Failed to download ROR data dump")?;

        let organisations = off_the_runtime(move || organisations_from_dump(&archive)).await??;
        self.replace_organisations(organisations)
    }

    /// Fetches the funders from Crossref page by page.
    pub async fn update_funders(&self) -> Result<usize, String> {
        #[derive(Deserialize)]
        struct Page {
            message: Message,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "kebab-case")]
        struct Message {
            total_results: usize,
            items: Vec<Item>,
        }
        #[derive(Deserialize)]
        struct Item {
            id: String,
            name: String,
        }
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Funder {
            cross_ref_id: String,
            name: String,
        }

        let mut funders = Vec::new();
        let mut offset = 0;
        loop {
            let page = self.funders_from(offset).await?;
            let Page { message } = serde_json::from_slice(&page)
                .map_err(|_| "Invalid response format from CrossRef API")?;
            let is_last = message.items.is_empty();
            funders.extend(message.items.into_iter().map(|item| Funder {
                cross_ref_id: item.id,
                name: item.name,
            }));
            offset += FUNDERS_PER_REQUEST;
            if is_last || funders.len() >= message.total_results {
                break;
            }
            tokio::time::sleep(CROSSREF_PAUSE).await;
        }
        self.publish("funders.json", &funders)?;
        Ok(funders.len())
    }

    async fn funders_from(&self, offset: usize) -> Result<Vec<u8>, String> {
        let address = format!(
            "{}/funders?offset={offset}&rows={FUNDERS_PER_REQUEST}",
            self.services.crossref
        );
        for _ in 0..CROSSREF_RETRIES {
            let answer = self
                .client
                .get(&address, TIMEOUT)
                .await
                .map_err(|error| format!("Failed to fetch CrossRef API: {}", error.message))?;
            match answer.status.as_u16() {
                200 => return Ok(answer.body),
                429 => tokio::time::sleep(CROSSREF_RETRY_PAUSE).await,
                status => return Err(format!("Failed to fetch CrossRef API: status {status}")),
            }
        }
        Err("Maximum retry attempts reached".to_owned())
    }

    /// Fetches the time zones with their current distance to UTC.
    pub async fn update_timezones(&self) -> Result<Vec<Timezone>, String> {
        #[derive(Deserialize)]
        struct Answer {
            status: String,
            #[serde(default)]
            message: String,
            #[serde(default)]
            zones: Vec<Zone>,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Zone {
            zone_name: String,
            gmt_offset: i64,
        }

        let address = format!(
            "{}/v2.1/list-time-zone?key={}&format=json",
            self.services.timezonedb,
            encode(self.timezone_key.as_ref().map_or("", |key| &key.0))
        );
        let answer = self
            .download(&address)
            .await
            .and_then(|answer| serde_json::from_slice::<Answer>(&answer).ok())
            .ok_or("Error fetching data from TimeZoneDB API.")?;
        if answer.status != "OK" {
            return Err(format!("Error occurred: {}", answer.message));
        }
        let timezones: Vec<_> = answer
            .zones
            .into_iter()
            .map(|zone| Timezone {
                label: timezone_label(&zone.zone_name, zone.gmt_offset),
                value: zone.zone_name,
            })
            .collect();
        self.publish("timezones.json", &timezones)?;
        Ok(timezones)
    }

    /// Fetches the vocabulary of the multi-scale laboratories and returns its version.
    pub async fn update_msl_vocabulary(&self) -> Result<String, String> {
        for version in (1..=LATEST_MSL_VERSION).rev() {
            let address = format!(
                "{}/1.{version}/editor_1-{version}.json",
                self.services.msl_vocabularies
            );
            let content = match self.client.get(&address, TIMEOUT).await {
                Ok(answer) if answer.status == 200 => answer.body,
                Ok(answer) if answer.status == 404 => continue,
                // An older version would be no update.
                Ok(answer) => {
                    tracing::warn!("a download failed with status {}", answer.status);
                    break;
                }
                Err(error) => {
                    tracing::warn!("a download failed: {}", error.message);
                    break;
                }
            };
            let terms: Vec<Value> = serde_json::from_slice(&content)
                .map_err(|error| format!("Failed to parse vocabulary data: {error}"))?;
            let terms: Vec<_> = terms.iter().map(msl_term).collect();
            let now = jiff::ZonedDateTime::now()
                .strftime("%Y-%m-%d %H:%M:%S")
                .to_string();
            self.publish(
                MSL_VOCABULARY,
                &json!({ "lastUpdated": now, "data": terms }),
            )?;
            return Ok(format!("1.{version}"));
        }
        Err("No vocabulary version found".to_owned())
    }

    async fn download(&self, address: &str) -> Option<Vec<u8>> {
        match self.client.get(address, TIMEOUT).await {
            Ok(answer) if answer.status == 200 => Some(answer.body),
            Ok(answer) => {
                tracing::warn!("a download failed with status {}", answer.status);
                None
            }
            Err(error) => {
                tracing::warn!("a download failed: {}", error.message);
                None
            }
        }
    }

    fn publish(&self, name: &str, content: &impl Serialize) -> Result<(), String> {
        save(&self.public_directory().join(name), content)
    }
}

fn save(file: &Path, content: &impl Serialize) -> Result<(), String> {
    let content = serde_json::to_vec(content).map_err(|error| error.to_string())?;
    storage::write(file, &content)
        .map_err(|error| format!("Failed to save {}: {error}", file.display()))
}

async fn off_the_runtime<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| error.to_string())
}

fn read_organisations(file: &Path) -> Result<Vec<Organisation>, String> {
    let content = fs::read(file).map_err(|error| format!("{}: {error}", file.display()))?;
    serde_json::from_slice(&content).map_err(|error| format!("{}: {error}", file.display()))
}

/// Reads ERNIE's list. Older files are the list itself, newer ones have it as `data`.
fn organisations_of_ernie(content: &[u8]) -> Result<Vec<Organisation>, String> {
    #[derive(Deserialize)]
    struct Snapshot {
        data: Vec<Entry>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Entry {
        ror_id: String,
        pref_label: String,
        #[serde(default)]
        other_label: Vec<String>,
    }

    let entries = if content.trim_ascii_start().starts_with(b"[") {
        serde_json::from_slice(content)
    } else {
        serde_json::from_slice::<Snapshot>(content).map(|snapshot| snapshot.data)
    };
    let entries = entries.map_err(|error| format!("unknown format: {error}"))?;
    let organisation = |entry: Entry| Organisation {
        // The first of the other names is the name itself.
        other: (entry.other_label.into_iter())
            .filter(|name| *name != entry.pref_label)
            .collect(),
        id: entry.ror_id,
        name: entry.pref_label,
    };
    if entries.is_empty() {
        return Err("the list is empty".to_owned());
    }
    Ok(entries.into_iter().map(organisation).collect())
}

/// Reads the JSON file in the archive that ROR publishes at Zenodo. Next to it is a CSV file
/// that is only there "for convenience" and changes its columns.
fn organisations_from_dump(archive: &[u8]) -> Result<Vec<Organisation>, String> {
    let mut archive = zip::ZipArchive::new(Cursor::new(archive))
        .map_err(|error| format!("Failed to open ZIP file: {error}"))?;
    let name = archive
        .file_names()
        .flatten()
        .find(|name| name.ends_with("ror-data.json"))
        .map(String::from)
        .ok_or("JSON file not found in ZIP archive")?;
    let file = archive
        .by_name(&name)
        .map_err(|error| format!("Failed to open JSON file: {error}"))?;
    let organisations = organisations_from_json(BufReader::new(file.take(LARGEST_DUMP)))
        .map_err(|error| format!("Failed to read JSON file: {error}"))?;
    if organisations.is_empty() {
        return Err("The JSON file contains no organisations".to_owned());
    }
    Ok(organisations)
}

/// Reads version 2 of the format, see <https://ror.readme.io/v2/docs/data-structure>.
fn organisations_from_json(content: impl Read) -> serde_json::Result<Vec<Organisation>> {
    #[derive(Deserialize)]
    struct Record {
        id: String,
        names: Vec<Name>,
        #[serde(default)]
        status: String,
    }
    #[derive(Deserialize)]
    struct Name {
        value: String,
        types: Vec<String>,
    }

    let records: Vec<Record> = serde_json::from_reader(content)?;
    let organisation = |record: Record| {
        let is = |name: &Name, wanted: &str| name.types.iter().any(|kind| kind == wanted);
        let name = record.names.iter().find(|name| is(name, "ror_display"))?;
        let mut other: Vec<String> = Vec::new();
        for kind in ["alias", "label", "acronym"] {
            for known in record.names.iter().filter(|known| is(known, kind)) {
                if known.value != name.value && !other.contains(&known.value) {
                    other.push(known.value.clone());
                }
            }
        }
        Some(Organisation {
            name: name.value.clone(),
            id: record.id,
            other,
        })
    };
    // ROR withdraws entries that were a mistake.
    let valid = (records.into_iter()).filter(|record| record.status != "withdrawn");
    Ok(valid.filter_map(organisation).collect())
}

/// For example "UTC+01:00 (Europe/Berlin)".
fn timezone_label(name: &str, seconds: i64) -> String {
    let sign = if seconds < 0 { '-' } else { '+' };
    let minutes = seconds.abs() / 60;
    format!("UTC{sign}{:02}:{:02} ({name})", minutes / 60, minutes % 60)
}

/// Brings a term into the form of the other thesauri. The synonyms become its description.
fn msl_term(term: &Value) -> Value {
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    let synonyms: Vec<_> = term["synonyms"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let children = term["children"].as_array().into_iter().flatten();
    json!({
        "id": text(&term["extra"]["uri"]),
        "text": text(&term["text"]),
        "language": "en",
        "scheme": text(&term["extra"]["vocab_uri"]),
        "schemeURI": text(&term["extra"]["vocab_uri"]),
        "description": synonyms.join(", "),
        "children": children.map(msl_term).collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    #[test]
    fn abbreviations_come_first() {
        let organisation = |(name, other): (&str, &[&str])| {
            Searchable::from(Organisation {
                id: String::new(),
                name: name.to_owned(),
                other: other.iter().map(|&name| name.to_owned()).collect(),
            })
        };
        let list: [(&str, &[&str]); 8] = [
            ("Test Kitchen Berlin", &[]),
            ("Kitami Institute of Technology", &["Kitami Kogyo Daigaku"]),
            ("Library of Berlin", &["Kitab"]),
            ("KIT Consulting (Slovenia)", &[]),
            ("Kentucky imaging Technologies", &["KIT"]),
            ("Kanazawa Institute of Technology", &["KIT", "Kinko"]),
            (
                "Karlsruhe Institute of Technology",
                &["KIT", "Karlsruher Institut für Technologie", "FZK"],
            ),
            ("Kit", &[]),
        ];
        let list = list.map(organisation);
        let names = |query: &str, limit: usize| {
            let found = search(&list, query, limit).into_iter();
            found.map(|entry| entry.name).collect::<Vec<_>>()
        };
        let expected = [
            "Kit",
            "Karlsruhe Institute of Technology",
            "Kanazawa Institute of Technology",
            "Kentucky imaging Technologies",
            "KIT Consulting (Slovenia)",
            "Kitami Institute of Technology",
            "Test Kitchen Berlin",
            "Library of Berlin",
        ];
        assert_eq!(names(" kit ", 20), expected);
        assert_eq!(names("KIT", 2), expected[..2]);
        assert_eq!(names("k", 20), [""; 0]);
    }

    #[test]
    fn well_known_organisations_come_first() {
        let organisation = |(id, name, other): (&str, &str, &[&str])| {
            Searchable::from(Organisation {
                id: format!("https://ror.org/{id}"),
                name: name.to_owned(),
                other: other.iter().map(|&name| name.to_owned()).collect(),
            })
        };
        let list: [(&str, &str, &[&str]); 9] = [
            (
                "1",
                "Dongfeng Motor Group (China)",
                &["DFG", "Dongfeng", "东风"],
            ),
            ("2", "Fish & Game", &["DFG"]),
            (
                "018mejw64",
                "Deutsche Forschungsgemeinschaft",
                &["DFG", "German Research Foundation"],
            ),
            (
                "3",
                "Canadian Nautical Research Society",
                &["CNRS", "SCRN", "Nautical"],
            ),
            (
                "02feahw73",
                "Centre National de la Recherche Scientifique",
                &["CNRS"],
            ),
            ("4", "ETH Bioinformatics", &[]),
            (
                "05a28rw58",
                "ETH Zurich",
                &["Swiss Federal Institute of Technology"],
            ),
            ("5", "Docklands Light Railway", &["DLR"]),
            (
                "6",
                "Zentrum für Luft- und Raumfahrt (DLR)",
                &["DLR", "Aerospace Center"],
            ),
        ];
        let list = list.map(organisation);
        for (query, expected) in [
            ("DFG", vec!["018mejw64", "2", "1"]),
            ("cnrs", vec!["02feahw73", "3"]),
            ("ETH", vec!["05a28rw58", "4"]),
            ("eth z", vec!["05a28rw58"]),
            ("DLR", vec!["6", "5"]),
        ] {
            let found = search(&list, query, 20).into_iter();
            let found = found.map(|it| it.id.replace("https://ror.org/", ""));
            assert_eq!(found.collect::<Vec<_>>(), expected, "{query}");
        }
        assert_eq!(prominence("02feahw73"), 0);
    }

    #[test]
    fn organisations_come_from_ernie() {
        let list = json!([{
            "prefLabel": "GFZ Helmholtz Centre for Geosciences",
            "rorId": "https://ror.org/04z8jg394",
            "otherLabel": ["GFZ Helmholtz Centre for Geosciences", "GFZ"],
        }]);
        let snapshot =
            json!({ "lastUpdated": "2026-12-22T00:00:00+00:00", "total": 1, "data": list });
        for answer in [list, snapshot] {
            assert_eq!(
                organisations_of_ernie(answer.to_string().as_bytes()).unwrap(),
                [Organisation {
                    id: "https://ror.org/04z8jg394".into(),
                    name: "GFZ Helmholtz Centre for Geosciences".into(),
                    other: vec!["GFZ".into()],
                }]
            );
        }
        for answer in ["[]", r#"{"error": "ROR is disabled"}"#, "<html>"] {
            assert!(organisations_of_ernie(answer.as_bytes()).is_err());
        }
    }

    #[test]
    fn organisations_come_from_the_dump_of_ror() {
        let records = json!([
            {
                "id": "https://ror.org/04z8jg394",
                "names": [
                    { "lang": null, "types": ["acronym"], "value": "GFZ" },
                    { "lang": "en", "types": ["alias"], "value": "GFZ Potsdam" },
                    { "lang": "en", "types": ["ror_display", "label"], "value": "GFZ Helmholtz Centre for Geosciences" },
                    { "lang": "de", "types": ["label"], "value": "GFZ Helmholtz-Zentrum für Geoforschung" },
                ],
                "status": "active",
                "locations": [{ "geonames_id": 2852458 }],
            },
            {
                "id": "https://ror.org/000000000",
                "names": [{ "types": ["ror_display"], "value": "A mistake" }],
                "status": "withdrawn",
            },
        ]);
        let dump = |name: &str, content: &str| {
            let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
            for (name, content) in [("v2.16-2026-11-19-ror-data.csv", "id\n"), (name, content)] {
                let options = zip::write::SimpleFileOptions::default();
                archive.start_file(name, options).unwrap();
                archive.write_all(content.as_bytes()).unwrap();
            }
            organisations_from_dump(&archive.finish().unwrap().into_inner())
        };
        let name = "v2.16-2026-11-19-ror-data.json";
        assert_eq!(
            dump(name, &records.to_string()).unwrap(),
            [Organisation {
                id: "https://ror.org/04z8jg394".into(),
                name: "GFZ Helmholtz Centre for Geosciences".into(),
                other: [
                    "GFZ Potsdam",
                    "GFZ Helmholtz-Zentrum für Geoforschung",
                    "GFZ"
                ]
                .map(String::from)
                .into(),
            }]
        );
        assert!(dump(name, "[]").is_err());
        assert!(dump("readme.txt", "").is_err());
    }

    #[test]
    fn time_zones_west_of_greenwich_are_right() {
        assert_eq!(
            timezone_label("Europe/Berlin", 3600),
            "UTC+01:00 (Europe/Berlin)"
        );
        assert_eq!(
            timezone_label("Asia/Kathmandu", 20700),
            "UTC+05:45 (Asia/Kathmandu)"
        );
        // ELMO makes -04:30 of this.
        assert_eq!(
            timezone_label("America/St_Johns", -12600),
            "UTC-03:30 (America/St_Johns)"
        );
    }
}
