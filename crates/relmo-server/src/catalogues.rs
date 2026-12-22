//! Large lists that do not come from ERNIE: research organisations, funders, time
//! zones and the vocabulary of the multi-scale laboratories.
//!
//! An administrator updates them through the API. The files keep ELMO's names and
//! format. All but the organisations are also delivered to the browser.

use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::settings::Secret;
use crate::storage;
use crate::upstream::{Client, Services, encode};

/// Time for a download. The list of all organisations has more than 30 MB.
const TIMEOUT: Duration = Duration::from_secs(300);

/// The largest page that Crossref delivers.
const FUNDERS_PER_REQUEST: usize = 1000;
const CROSSREF_PAUSE: Duration = Duration::from_secs(1);
const CROSSREF_RETRIES: u32 = 3;
const CROSSREF_RETRY_PAUSE: Duration = Duration::from_secs(5);

/// The unpacked list of organisations has 200 MB. More than this is not our file.
const LARGEST_CSV: u64 = 1_000_000_000;

/// The MSL vocabulary is looked for in these versions, the known one first.
const MSL_VERSIONS: [u8; 11] = [3, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1];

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
    services: Services,
    timezone_key: Option<Secret>,
    organisations: RwLock<Arc<Vec<Searchable>>>,
    /// When the file was changed that `organisations` comes from.
    organisations_time: Mutex<Option<SystemTime>>,
}

impl Catalogues {
    pub fn new(
        directory: PathBuf,
        client: Client,
        services: Services,
        timezone_key: Option<Secret>,
    ) -> Self {
        let catalogues = Self {
            directory,
            client,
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

    /// Fetches the lists that are neither in the cache nor in `data_dir`.
    pub async fn fetch_missing(&self, data_dir: &Path) {
        let is_missing = |name: &str| {
            !self.public_directory().join(name).is_file() && !data_dir.join(name).is_file()
        };
        let mut results = Vec::new();
        if !self.organisations_file().is_file() {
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
            .map(|organisation| Searchable {
                name: organisation.name.to_lowercase(),
                other: organisation
                    .other
                    .iter()
                    .map(|name| name.to_lowercase())
                    .collect(),
                organisation,
            })
            .collect();
        *self.organisations.write().expect("nothing panics here") = Arc::new(searchable);
    }

    /// Finds organisations by name: exact hits, then beginnings, then parts of the name,
    /// then other names.
    pub fn search(&self, query: &str, limit: usize) -> Vec<Organisation> {
        let query = query.trim().to_lowercase();
        if query.chars().count() < 2 {
            return Vec::new();
        }
        let organisations = self
            .organisations
            .read()
            .expect("nothing panics here")
            .clone();
        let mut hits: [Vec<&Organisation>; 4] = Default::default();
        let mut found = 0;
        for entry in organisations.iter() {
            let rank = if entry.name == query {
                0
            } else if entry.name.starts_with(&query) {
                1
            } else if entry.name.contains(&query) {
                2
            } else if entry.other.iter().any(|name| name.contains(&query)) {
                3
            } else {
                continue;
            };
            hits[rank].push(&entry.organisation);
            found += 1;
            // ELMO stops here as well, so both find the same.
            if found >= limit * 3 {
                break;
            }
        }
        hits.into_iter().flatten().take(limit).cloned().collect()
    }

    /// Fetches all organisations from ROR's latest data dump.
    pub async fn update_organisations(&self) -> Result<usize, String> {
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
        let count = organisations.len();
        save(&self.organisations_file(), &organisations)?;
        self.use_organisations(organisations);
        Ok(count)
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
        for version in MSL_VERSIONS {
            let address = format!(
                "{}/1.{version}/editor_1-{version}.json",
                self.services.msl_vocabularies
            );
            let Some(content) = self.download(&address).await else {
                continue;
            };
            let terms: Vec<Value> = serde_json::from_slice(&content)
                .map_err(|error| format!("Failed to parse vocabulary data: {error}"))?;
            let terms: Vec<_> = terms.iter().map(msl_term).collect();
            let now = jiff::ZonedDateTime::now()
                .strftime("%Y-%m-%d %H:%M:%S")
                .to_string();
            self.publish(
                "thesauri/msl-vocabularies.json",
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

/// Reads the CSV file in the archive that ROR publishes at Zenodo.
fn organisations_from_dump(archive: &[u8]) -> Result<Vec<Organisation>, String> {
    let mut archive = zip::ZipArchive::new(Cursor::new(archive))
        .map_err(|error| format!("Failed to open ZIP file: {error}"))?;
    let name = archive
        .file_names()
        .flatten()
        .find(|name| name.ends_with("-ror-data.csv"))
        .map(String::from)
        .ok_or("CSV file not found in ZIP archive")?;
    let file = archive
        .by_name(&name)
        .map_err(|error| format!("Failed to open CSV file: {error}"))?;
    organisations_from_csv(file.take(LARGEST_CSV))
        .map_err(|error| format!("Failed to read CSV file: {error}"))
}

fn organisations_from_csv(content: impl Read) -> Result<Vec<Organisation>, csv::Error> {
    let mut reader = csv::ReaderBuilder::new()
        .flexible(true)
        .from_reader(content);
    let headers = reader.headers()?.clone();
    let position = |column: &str| headers.iter().position(|header| header == column);
    let columns = ["id", "name", "aliases", "labels", "acronyms"].map(position);

    let mut organisations = Vec::new();
    for row in reader.records() {
        let row = row?;
        let [id, name, aliases, labels, acronyms] = columns.map(|column| {
            column
                .and_then(|column| row.get(column))
                .unwrap_or_default()
        });
        let mut other: Vec<String> = Vec::new();
        for name in list(aliases)
            .chain(list(labels).map(without_language))
            .chain(list(acronyms))
        {
            if !name.is_empty() && !other.iter().any(|known| known == name) {
                other.push(name.to_owned());
            }
        }
        organisations.push(Organisation {
            id: id.to_owned(),
            name: name.to_owned(),
            other,
        });
    }
    Ok(organisations)
}

fn list(cell: &str) -> impl Iterator<Item = &str> {
    cell.split(['|', ';']).map(str::trim)
}

/// "de: Universität Potsdam" and "Universität Potsdam (de)" become "Universität Potsdam".
fn without_language(label: &str) -> &str {
    let is_code =
        |code: &str| code.len() == 2 && code.bytes().all(|byte| byte.is_ascii_alphabetic());
    let label = match label.split_once(':') {
        Some((code, name)) if is_code(code) => name.trim_start(),
        _ => label,
    };
    label
        .strip_suffix(')')
        .and_then(|label| label.rsplit_once('('))
        .filter(|(_, code)| is_code(code))
        .map_or(label, |(name, _)| name.trim_end())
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
    use super::*;

    #[test]
    fn labels_lose_their_language() {
        assert_eq!(
            without_language("de: Universität Potsdam"),
            "Universität Potsdam"
        );
        assert_eq!(
            without_language("Universität Potsdam (de)"),
            "Universität Potsdam"
        );
        assert_eq!(without_language("Institute (GFZ)"), "Institute (GFZ)");
        assert_eq!(without_language("CERN: Geneva"), "CERN: Geneva");
        assert_eq!(without_language(""), "");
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
