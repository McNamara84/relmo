//! Writes the files that ELMO offers for download: one XML file with DataCite and
//! ISO 19115 side by side, and DataCite as JSON-LD.

mod datacite;
mod iso;
mod jsonld;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::dataset::Dataset;
use crate::vocabulary::KeywordThesaurus;

const XML_DECLARATION: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n";

/// What the files contain besides the dataset. It depends on the installation and the day.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Context {
    /// The day of the export as `YYYY-MM-DD`.
    pub today: String,
    /// The day of the submission. Only the file for the curators contains it.
    #[serde(default)]
    pub submitted: Option<String>,
    /// Where the repository can be reached.
    pub repository_email: String,
    /// Tells readers of JSON-LD what the names in the file mean.
    pub jsonld_context: String,
    /// When each thesaurus was last updated.
    pub thesaurus_updates: BTreeMap<KeywordThesaurus, String>,
}

impl Context {
    pub fn new(today: impl Into<String>) -> Self {
        Self {
            today: today.into(),
            submitted: None,
            repository_email: "datapub@gfz.de".to_owned(),
            jsonld_context:
                "https://schema.stage.datacite.org/linked-data/context/fullcontext.jsonld"
                    .to_owned(),
            thesaurus_updates: BTreeMap::new(),
        }
    }
}

/// The XML download: an envelope with the DataCite and the ISO version.
pub fn envelope(dataset: &Dataset, context: &Context) -> String {
    let dataset = dataset.normalized();
    let datacite = datacite::resource(&dataset, context);
    let iso = iso::metadata(&dataset, context);
    format!("{XML_DECLARATION}<envelope>\n{datacite}{iso}</envelope>\n")
}

/// Only the DataCite version.
pub fn datacite(dataset: &Dataset, context: &Context) -> String {
    let resource = datacite::resource(&dataset.normalized(), context);
    format!("{XML_DECLARATION}{resource}")
}

/// Only the ISO version.
pub fn iso(dataset: &Dataset, context: &Context) -> String {
    let metadata = iso::metadata(&dataset.normalized(), context);
    format!("{XML_DECLARATION}{metadata}")
}

/// The JSON-LD download.
pub fn jsonld(dataset: &Dataset, context: &Context) -> String {
    let resource = datacite::resource(&dataset.normalized(), context);
    jsonld::document(&resource, &context.jsonld_context)
}
