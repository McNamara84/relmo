//! Writes the files that ELMO offers for download: one XML file with DataCite and
//! ISO 19115 side by side, and DataCite as JSON-LD. Models of a gravity field have a
//! file with DataCite and the format of ICGEM instead.

mod datacite;
mod icgem;
mod iso;
mod jsonld;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::dataset::Dataset;
use crate::gravity;
use crate::vocabulary::KeywordThesaurus;

pub(crate) use icgem::{DOI_PLACEHOLDER, product};
pub(crate) use iso::TIME_ZONES;

/// What the files name as the publisher.
pub(crate) const PUBLISHER: &str = "GFZ Data Services";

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
    /// The version of the vocabularies of the multi-scale laboratories that was last updated
    /// then. Keywords from a file may come from another one.
    #[serde(default)]
    pub msl_version: Option<String>,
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
            msl_version: None,
        }
    }
}

/// The XML download: an envelope with the DataCite and the ISO version.
pub fn envelope(dataset: &Dataset, context: &Context) -> String {
    let dataset = public(dataset);
    let datacite = datacite::resource(&dataset, context);
    let iso = iso::metadata(&dataset, context);
    format!("{XML_DECLARATION}<envelope>\n{datacite}{iso}</envelope>\n")
}

/// The XML download for models of a gravity field: an envelope with the DataCite and
/// the ICGEM version.
pub fn icgem(dataset: &Dataset, context: &Context) -> String {
    let envelope = icgem::envelope(public(dataset), &dataset.normalized(), context);
    format!("{XML_DECLARATION}{envelope}")
}

/// Only the DataCite version.
pub fn datacite(dataset: &Dataset, context: &Context) -> String {
    let resource = datacite::resource(&public(dataset), context);
    format!("{XML_DECLARATION}{resource}")
}

/// Only the ISO version.
pub fn iso(dataset: &Dataset, context: &Context) -> String {
    let metadata = iso::metadata(&public(dataset), context);
    format!("{XML_DECLARATION}{metadata}")
}

/// The JSON-LD download.
pub fn jsonld(dataset: &Dataset, context: &Context) -> String {
    let resource = datacite::resource(&public(dataset), context);
    jsonld::document(&resource, &context.jsonld_context)
}

/// The dataset as catalogues show it.
fn public(dataset: &Dataset) -> Dataset {
    gravity::for_datacite(dataset.normalized())
}
