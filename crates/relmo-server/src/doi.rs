//! What DataCite and Crossref know about a DOI.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{Map, Value};

use crate::upstream::{Client, Services, encode};

const LOOKUP_TIMEOUT: Duration = Duration::from_secs(10);

/// Time for all requests that find out the type of an identifier.
const DETECTION_BUDGET: Duration = Duration::from_secs(5);

const REMEMBER_DETECTED: Duration = Duration::from_secs(6 * 60 * 60);
const REMEMBER_UNKNOWN: Duration = Duration::from_secs(60);
const REMEMBERED_DOIS: usize = 1024;

/// The part of DataCite's record that the form can be filled with.
const ATTRIBUTES: [&str; 20] = [
    "doi",
    "titles",
    "creators",
    "contributors",
    "publicationYear",
    "types",
    "language",
    "version",
    "descriptions",
    "dates",
    "geoLocations",
    "subjects",
    "fundingReferences",
    "relatedIdentifiers",
    "rightsList",
    "formats",
    "sizes",
    // The form has no fields for these, but it says so.
    "publisher",
    "alternateIdentifiers",
    "relatedItems",
];

#[derive(Debug, PartialEq)]
pub enum LookupError {
    InvalidDoi,
    /// DataCite did not give a usable answer.
    Upstream(String),
}

/// What a DOI identifies. DOIs, IGSNs and RAiDs look the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Detection {
    identifier_type: Option<&'static str>,
    status: &'static str,
    source: Option<&'static str>,
}

impl Detection {
    const UNKNOWN: Self = Self::without_type("unknown");
    pub const INVALID: Self = Self::without_type("invalid");
    pub const UNAVAILABLE: Self = Self::without_type("unavailable");

    const fn without_type(status: &'static str) -> Self {
        Self {
            identifier_type: None,
            status,
            source: None,
        }
    }

    const fn detected(identifier_type: &'static str, source: &'static str) -> Self {
        Self {
            identifier_type: Some(identifier_type),
            status: "detected",
            source: Some(source),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum DetectionError {
    InvalidDoi,
    Timeout,
    Unavailable,
}

pub struct Registry {
    client: Client,
    services: Services,
    detections: Mutex<HashMap<String, (Instant, Detection)>>,
}

impl Registry {
    pub fn new(client: Client, services: Services) -> Self {
        Self {
            client,
            services,
            detections: Mutex::default(),
        }
    }

    /// The public metadata of a DOI, or `None` if DataCite does not know it.
    pub async fn lookup(&self, doi: &str) -> Result<Option<Map<String, Value>>, LookupError> {
        let doi = doi.trim();
        if !is_doi(doi) {
            return Err(LookupError::InvalidDoi);
        }
        let failed = |message: &str| LookupError::Upstream(message.to_owned());
        let address = format!(
            "{}/dois/{}?affiliation=true",
            self.services.datacite,
            encode(doi)
        );
        let answer = self
            .client
            .get(&address, LOOKUP_TIMEOUT)
            .await
            .map_err(|error| {
                tracing::warn!("DataCite does not answer: {}", error.message);
                failed("Failed to reach DataCite API")
            })?;
        if answer.status == 404 {
            return Ok(None);
        }
        if !answer.status.is_success() {
            let status = answer.status.as_u16();
            return Err(failed(&format!("DataCite API returned status {status}")));
        }
        let record: Value = answer.json().unwrap_or_default();
        let attributes = record["data"]["attributes"]
            .as_object()
            .ok_or_else(|| failed("Unexpected DataCite API response"))?;
        Ok(Some(
            ATTRIBUTES
                .into_iter()
                .filter_map(|name| Some((name.to_owned(), attributes.get(name)?.clone())))
                .collect(),
        ))
    }

    /// Asks the registries what kind of identifier this is.
    pub async fn detect(&self, doi: &str) -> Result<Detection, DetectionError> {
        let doi = doi.trim().to_lowercase();
        if doi.len() > 2048 || !is_doi(&doi) || doi.contains(char::is_whitespace) {
            return Err(DetectionError::InvalidDoi);
        }
        if let Some(known) = self.remembered(&doi) {
            return Ok(known);
        }
        let deadline = Instant::now() + DETECTION_BUDGET;
        let detection = self.ask(&doi, deadline).await?;
        self.remember(doi, detection);
        Ok(detection)
    }

    async fn ask(&self, doi: &str, deadline: Instant) -> Result<Detection, DetectionError> {
        let Services {
            datacite, crossref, ..
        } = &self.services;
        let is_this_doi = |value: &Value| {
            value
                .as_str()
                .is_some_and(|value| value.eq_ignore_ascii_case(doi))
        };

        let address = format!("{datacite}/dois/{}", encode(doi));
        let Some(record) = self.record(&address, deadline).await? else {
            // Crossref is only asked if DataCite is sure that it does not know the DOI.
            let address = format!("{crossref}/works/{}", encode(doi));
            let work = self.record(&address, deadline).await?;
            return Ok(match work {
                Some(work) if is_this_doi(&work["message"]["DOI"]) => {
                    Detection::detected("DOI", "crossref")
                }
                _ => Detection::UNKNOWN,
            });
        };

        let client = record["data"]["relationships"]["client"]["data"]["id"].as_str();
        let client = client.filter(|id| {
            !id.is_empty()
                && id
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
        });
        let Some(client_id) = client.filter(|_| is_this_doi(&record["data"]["attributes"]["doi"]))
        else {
            return Ok(Detection::UNKNOWN);
        };
        let address = format!("{datacite}/clients/{}", encode(client_id));
        let client = self
            .record(&address, deadline)
            .await?
            .filter(|client| {
                client["data"]["id"]
                    .as_str()
                    .is_some_and(|id| id.eq_ignore_ascii_case(client_id))
            })
            .unwrap_or_default();
        // Prefixes and resource types overlap, the kind of the client decides.
        let identifier_type = match client["data"]["attributes"]["clientType"].as_str() {
            Some("igsnCatalog") => "IGSN",
            Some("raidRegistry") => "RAiD",
            Some("repository" | "periodical") => "DOI",
            _ => return Ok(Detection::UNKNOWN),
        };
        Ok(Detection::detected(identifier_type, "datacite"))
    }

    /// `None` if the registry says that it does not have the record.
    async fn record(
        &self,
        address: &str,
        deadline: Instant,
    ) -> Result<Option<Value>, DetectionError> {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(DetectionError::Timeout);
        }
        let answer = self.client.get(address, left).await.map_err(|error| {
            if error.is_timeout {
                DetectionError::Timeout
            } else {
                DetectionError::Unavailable
            }
        })?;
        match answer.status.as_u16() {
            404 => Ok(None),
            200 => answer
                .json::<Value>()
                .filter(|record| record.is_object())
                .map(Some)
                .ok_or(DetectionError::Unavailable),
            _ => Err(DetectionError::Unavailable),
        }
    }

    fn remembered(&self, doi: &str) -> Option<Detection> {
        let mut detections = self.detections.lock().expect("nothing panics here");
        detections.retain(|_, (expires, _)| *expires > Instant::now());
        detections.get(doi).map(|(_, detection)| *detection)
    }

    fn remember(&self, doi: String, detection: Detection) {
        let time = if detection == Detection::UNKNOWN {
            REMEMBER_UNKNOWN
        } else {
            REMEMBER_DETECTED
        };
        let mut detections = self.detections.lock().expect("nothing panics here");
        if detections.len() >= REMEMBERED_DOIS {
            let first = detections.iter().min_by_key(|(_, (expires, _))| *expires);
            if let Some(doi) = first.map(|(doi, _)| doi.clone()) {
                detections.remove(&doi);
            }
        }
        detections.insert(doi, (Instant::now() + time, detection));
    }
}

/// `10.`, four to nine digits, a slash and something behind it.
fn is_doi(value: &str) -> bool {
    value
        .strip_prefix("10.")
        .and_then(|rest| rest.split_once('/'))
        .is_some_and(|(prefix, suffix)| {
            (4..=9).contains(&prefix.len())
                && prefix.bytes().all(|byte| byte.is_ascii_digit())
                && !suffix.is_empty()
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_form_of_a_doi_is_checked() {
        for doi in ["10.5880/x", "10.123456789/a/b"] {
            assert!(is_doi(doi), "{doi}");
        }
        for doi in [
            "",
            "10.5880",
            "10.5880/",
            "10.588/x",
            "10.1234567890/x",
            "11.5880/x",
            "10.58a0/x",
        ] {
            assert!(!is_doi(doi), "{doi}");
        }
    }

    #[test]
    fn only_so_many_answers_are_remembered() {
        let registry = Registry::new(Client::new().unwrap(), Services::default());
        for number in 0..=REMEMBERED_DOIS {
            let doi = format!("10.5880/{number}");
            registry.remember(doi, Detection::detected("DOI", "datacite"));
        }
        assert_eq!(registry.detections.lock().unwrap().len(), REMEMBERED_DOIS);
        assert_eq!(registry.remembered("10.5880/0"), None);
        assert!(registry.remembered("10.5880/1").is_some());
    }
}
