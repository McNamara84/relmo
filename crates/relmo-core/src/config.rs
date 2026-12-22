//! Settings that the server hands to the browser.

use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::dataset::Dataset;
use crate::vocabulary::KeywordThesaurus;

/// The edition of the form. One application serves all four.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Variant {
    #[default]
    Standard,
    Msl,
    Igsn,
    Gem,
}

impl FromStr for Variant {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "" | "standard" => Ok(Self::Standard),
            "msl" => Ok(Self::Msl),
            "igsn" => Ok(Self::Igsn),
            "gem" => Ok(Self::Gem),
            other => Err(format!(
                "unknown variant \"{other}\", expected standard, msl, igsn or gem"
            )),
        }
    }
}

impl Variant {
    /// Whether the form of this edition has this section.
    pub fn has(self, part: Part) -> bool {
        match part {
            Part::Laboratories | Part::MslKeywords => self == Self::Msl,
            Part::Thesauri | Part::FreeKeywords | Part::Coverage | Part::RelatedWork => {
                self != Self::Igsn
            }
        }
    }

    /// Keywords that a new dataset has from the start, so that the catalogue of the
    /// multi-scale laboratories finds it.
    pub fn free_keywords(self) -> &'static [&'static str] {
        match self {
            Self::Msl => &["EPOS", "multi-scale laboratories"],
            Self::Standard | Self::Igsn | Self::Gem => &[],
        }
    }
}

/// A section of the form that some editions leave out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Laboratories,
    MslKeywords,
    Thesauri,
    FreeKeywords,
    Coverage,
    RelatedWork,
}

impl Part {
    pub const ALL: [Self; 6] = [
        Self::Laboratories,
        Self::MslKeywords,
        Self::Thesauri,
        Self::FreeKeywords,
        Self::Coverage,
        Self::RelatedWork,
    ];

    /// Its name in the guide.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Laboratories => "laboratories",
            Self::MslKeywords => "msl-keywords",
            Self::Thesauri => "thesauri",
            Self::FreeKeywords => "free-keywords",
            Self::Coverage => "coverage",
            Self::RelatedWork => "related-work",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|part| part.as_str() == name)
    }

    /// Whether the dataset contains something that only this section shows.
    fn is_used(self, dataset: &Dataset) -> bool {
        let has_keyword = |is_msl: bool| {
            let mut keywords = dataset.keywords.iter();
            keywords.any(|it| (it.thesaurus == KeywordThesaurus::Msl) == is_msl)
        };
        match self {
            Self::Laboratories => !dataset.laboratories.is_empty(),
            Self::MslKeywords => has_keyword(true),
            Self::Thesauri => has_keyword(false),
            Self::FreeKeywords => !dataset.free_keywords.is_empty(),
            Self::Coverage => !dataset.coverages.is_empty(),
            Self::RelatedWork => !dataset.related_works.is_empty(),
        }
    }

    /// The sections that the form needs for a dataset. A file from another edition may
    /// contain more than this one asks for, and nobody should submit what they cannot see.
    pub fn needed(variant: Variant, dataset: &Dataset) -> Vec<Self> {
        let is_needed = |part: &Self| variant.has(*part) || part.is_used(dataset);
        Self::ALL.into_iter().filter(is_needed).collect()
    }
}

/// Everything the browser needs to know before it can draw the form.
///
/// The server writes this into the page, so nothing secret belongs here. The
/// Google Maps key is public by design and has to be restricted by referrer.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ClientConfig {
    pub variant: Variant,
    pub instance_title: String,
    pub version: String,
    /// Language codes with a file in `lang/`, sorted.
    pub languages: Vec<String>,
    pub maps_api_key: Option<String>,
    pub maps_map_id: Option<String>,
    /// Whether an institution can be the contact of a dataset.
    pub institutions_as_contact: bool,
    /// Whether funders are identified by ROR instead of the Crossref Funder ID.
    pub funders_from_ror: bool,
    /// Where researchers can send a file that is not complete.
    pub submission_address: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variant_is_read_from_configuration() {
        assert_eq!("MSL".parse(), Ok(Variant::Msl));
        assert_eq!("".parse(), Ok(Variant::Standard));
        assert!("elmo".parse::<Variant>().is_err());
    }
    #[test]
    fn editions_differ_in_their_sections() {
        let new = Dataset::default();
        let parts = |variant| Part::needed(variant, &new);
        let [_, _, common @ ..] = Part::ALL;
        assert_eq!(parts(Variant::Standard), common);
        assert_eq!(parts(Variant::Msl), Part::ALL);
        assert_eq!(parts(Variant::Igsn), []);
        for part in Part::ALL {
            assert_eq!(Part::parse(part.as_str()), Some(part));
        }
    }

    #[test]
    fn a_dataset_brings_the_sections_that_it_needs() {
        let mut dataset = Dataset {
            laboratories: vec![Default::default()],
            free_keywords: vec!["ice".to_owned()],
            ..Default::default()
        };
        let parts = Part::needed(Variant::Igsn, &dataset);
        assert_eq!(parts, [Part::Laboratories, Part::FreeKeywords]);

        let keyword = r#"{"thesaurus": "msl", "text": "Material"}"#;
        dataset.keywords = vec![serde_json::from_str(keyword).unwrap()];
        let parts = Part::needed(Variant::Igsn, &dataset);
        assert!(parts.contains(&Part::MslKeywords) && !parts.contains(&Part::Thesauri));
    }
}
