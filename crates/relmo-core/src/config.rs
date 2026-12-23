//! Settings that the server hands to the browser.

use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::dataset::Dataset;
use crate::vocabulary::KeywordThesaurus;

/// The edition of the form. One application serves all three.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Variant {
    #[default]
    Standard,
    Msl,
    Gem,
}

/// Everything among the science keywords that has to do with gravity.
const GRAVITY_BRANCHES: [&str; 6] = [
    // Earth science services > Models > Spherical harmonic models
    "https://gcmd.earthdata.nasa.gov/kms/concept/8fb5ea8a-96ba-47cf-91cd-c7b64fbcd54a",
    // Earth science services > Models > Mass concentration (mascon) models
    "https://gcmd.earthdata.nasa.gov/kms/concept/97576e51-28b5-4ae0-af33-fbb00fd5996b",
    // Earth science services > Models > Earth science reanalyses/assimilation models
    "https://gcmd.earthdata.nasa.gov/kms/concept/b8615aad-d2eb-45a3-98a7-4adac5bdf5a5",
    // Earth science > Solid Earth > Geodetics
    "https://gcmd.earthdata.nasa.gov/kms/concept/5498572c-aaed-4c08-8aad-8b297057e9c9",
    // Earth science > Solid Earth > Gravity/gravitational field
    "https://gcmd.earthdata.nasa.gov/kms/concept/221386f6-ef9b-4990-82b3-f990b0fe39fa",
    // Earth science > Oceans > Marine geophysics > Marine gravity field
    "https://gcmd.earthdata.nasa.gov/kms/concept/ad09b215-e837-4d9f-acbc-2b45e5b81825",
];

impl FromStr for Variant {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "" | "standard" => Ok(Self::Standard),
            "msl" => Ok(Self::Msl),
            "gem" => Ok(Self::Gem),
            other => Err(format!(
                "unknown variant \"{other}\", expected standard, msl or gem"
            )),
        }
    }
}

impl Variant {
    /// Whether the form of this edition has this section.
    pub fn has(self, part: Part) -> bool {
        match part {
            Part::Laboratories | Part::MslKeywords => self == Self::Msl,
            Part::Coverage | Part::Instruments => self != Self::Gem,
            Part::GravityModel => self == Self::Gem,
        }
    }

    /// The thesauri that this edition does not offer.
    pub fn hides(self, thesaurus: KeywordThesaurus) -> bool {
        use KeywordThesaurus::{Chronostratigraphy, Gemet};
        self == Self::Gem && matches!(thesaurus, Chronostratigraphy | Gemet)
    }

    /// The branches of a thesaurus that this edition offers, or nothing for all of them.
    pub fn branches(self, thesaurus: KeywordThesaurus) -> &'static [&'static str] {
        match (self, thesaurus) {
            (Self::Gem, KeywordThesaurus::Science) => &GRAVITY_BRANCHES,
            _ => &[],
        }
    }

    /// Keywords that a new dataset has from the start, so that the catalogue of the
    /// multi-scale laboratories finds it.
    pub fn free_keywords(self) -> &'static [&'static str] {
        match self {
            Self::Msl => &["EPOS", "multi-scale laboratories"],
            Self::Standard | Self::Gem => &[],
        }
    }

    /// Adds these keywords to a new dataset that starts as the copy of another one.
    pub fn add_free_keywords(self, dataset: &mut Dataset) {
        for keyword in self.free_keywords() {
            let keywords = &mut dataset.free_keywords;
            if !keywords.iter().any(|it| it.eq_ignore_ascii_case(keyword)) {
                keywords.push((*keyword).to_owned());
            }
        }
    }
}

/// A section of the form that some editions leave out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Laboratories,
    MslKeywords,
    Coverage,
    Instruments,
    /// The model with its characteristics and the data that it was calculated from.
    GravityModel,
}

impl Part {
    pub const ALL: [Self; 5] = [
        Self::Laboratories,
        Self::MslKeywords,
        Self::Coverage,
        Self::Instruments,
        Self::GravityModel,
    ];

    /// Its name in the guide.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Laboratories => "laboratories",
            Self::MslKeywords => "msl-keywords",
            Self::Coverage => "coverage",
            Self::Instruments => "instruments",
            Self::GravityModel => "gravity-model",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|part| part.as_str() == name)
    }

    /// Whether the dataset contains something that only this section shows.
    fn is_used(self, dataset: &Dataset) -> bool {
        let mut keywords = dataset.keywords.iter();
        match self {
            Self::Laboratories => !dataset.laboratories.is_empty(),
            Self::MslKeywords => keywords.any(|it| it.thesaurus == KeywordThesaurus::Msl),
            Self::Coverage => !dataset.coverages.is_empty(),
            Self::Instruments => !dataset.instruments.is_empty(),
            Self::GravityModel => dataset.gravity.is_some(),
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
    /// The edition for models of the gravity field, for files that belong there.
    pub gem_url: Option<String>,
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
        use Part::*;
        assert_eq!(parts(Variant::Standard), [Coverage, Instruments]);
        assert_eq!(
            parts(Variant::Msl),
            [Laboratories, MslKeywords, Coverage, Instruments]
        );
        assert_eq!(parts(Variant::Gem), [GravityModel]);
        for part in Part::ALL {
            assert_eq!(Part::parse(part.as_str()), Some(part));
        }
    }

    #[test]
    fn a_copy_gets_the_keywords_of_the_edition() {
        let mut dataset = Dataset {
            free_keywords: vec!["salt".to_owned(), "Epos".to_owned()],
            ..Dataset::default()
        };
        Variant::Standard.add_free_keywords(&mut dataset);
        assert_eq!(dataset.free_keywords.len(), 2);
        for _ in 0..2 {
            Variant::Msl.add_free_keywords(&mut dataset);
            let expected = ["salt", "Epos", "multi-scale laboratories"];
            assert_eq!(dataset.free_keywords, expected);
        }
    }

    #[test]
    fn a_dataset_brings_the_sections_that_it_needs() {
        let dataset = Dataset {
            laboratories: vec![Default::default()],
            ..Default::default()
        };
        let parts = Part::needed(Variant::Gem, &dataset);
        assert_eq!(parts, [Part::Laboratories, Part::GravityModel]);

        for (thesaurus, is_msl) in [("msl", true), ("gemet", false)] {
            let keyword = format!(r#"{{"thesaurus": "{thesaurus}", "text": "Material"}}"#);
            let dataset = Dataset {
                keywords: vec![serde_json::from_str(&keyword).unwrap()],
                ..Default::default()
            };
            let parts = Part::needed(Variant::Standard, &dataset);
            assert_eq!(parts.contains(&Part::MslKeywords), is_msl, "{thesaurus}");
        }
    }
}
