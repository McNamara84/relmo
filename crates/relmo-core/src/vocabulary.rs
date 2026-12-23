//! Controlled lists of the DataCite Metadata Schema 4.7.
//!
//! A test compares them with the official schema files.

use serde::{Deserialize, Serialize};

/// A list of names. Files contain them as they are written here.
macro_rules! vocabulary {
    ($(#[$meta:meta])* $name:ident {
        $($(#[$note:meta])* $variant:ident = $value:literal,)*
    }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        #[derive(serde::Serialize, serde::Deserialize)]
        pub enum $name {
            $($(#[$note])* #[serde(rename = $value)] $variant,)*
        }

        impl $name {
            pub const ALL: &[Self] = &[$(Self::$variant,)*];

            /// The value as the files contain it.
            pub fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $value,)*
                }
            }

            /// Finds a value and ignores upper and lower case as well as spaces,
            /// because older files contain "Is Cited By" and "Computational Notebook".
            pub fn parse(value: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|entry| $crate::vocabulary::same_name(entry.as_str(), value))
            }

            /// The value in separate words, for example "Data Collector".
            pub fn label(self) -> String {
                $crate::vocabulary::separate_words(self.as_str())
            }
        }
    };
}
pub(crate) use vocabulary;

vocabulary! {
    /// `resourceTypeGeneral`
    ResourceType {
        Audiovisual = "Audiovisual",
        Award = "Award",
        Book = "Book",
        BookChapter = "BookChapter",
        Collection = "Collection",
        ComputationalNotebook = "ComputationalNotebook",
        ConferencePaper = "ConferencePaper",
        ConferenceProceeding = "ConferenceProceeding",
        DataPaper = "DataPaper",
        Dataset = "Dataset",
        Dissertation = "Dissertation",
        Event = "Event",
        Image = "Image",
        Instrument = "Instrument",
        InteractiveResource = "InteractiveResource",
        Journal = "Journal",
        JournalArticle = "JournalArticle",
        Model = "Model",
        OutputManagementPlan = "OutputManagementPlan",
        PeerReview = "PeerReview",
        PhysicalObject = "PhysicalObject",
        Poster = "Poster",
        Preprint = "Preprint",
        Presentation = "Presentation",
        Project = "Project",
        Report = "Report",
        Service = "Service",
        Software = "Software",
        Sound = "Sound",
        Standard = "Standard",
        StudyRegistration = "StudyRegistration",
        Text = "Text",
        Workflow = "Workflow",
        Other = "Other",
    }
}

vocabulary! {
    /// `titleType`. DataCite has no value for the main title, it leaves the attribute out.
    TitleType {
        MainTitle = "MainTitle",
        AlternativeTitle = "AlternativeTitle",
        Subtitle = "Subtitle",
        TranslatedTitle = "TranslatedTitle",
        Other = "Other",
    }
}

vocabulary! {
    /// `contributorType`, called role in the form.
    Role {
        ContactPerson = "ContactPerson",
        DataCollector = "DataCollector",
        DataCurator = "DataCurator",
        DataManager = "DataManager",
        Distributor = "Distributor",
        Editor = "Editor",
        HostingInstitution = "HostingInstitution",
        Other = "Other",
        Producer = "Producer",
        ProjectLeader = "ProjectLeader",
        ProjectManager = "ProjectManager",
        ProjectMember = "ProjectMember",
        RegistrationAgency = "RegistrationAgency",
        RegistrationAuthority = "RegistrationAuthority",
        RelatedPerson = "RelatedPerson",
        ResearchGroup = "ResearchGroup",
        RightsHolder = "RightsHolder",
        Researcher = "Researcher",
        Sponsor = "Sponsor",
        Supervisor = "Supervisor",
        Translator = "Translator",
        WorkPackageLeader = "WorkPackageLeader",
    }
}

vocabulary! {
    /// `descriptionType`
    DescriptionType {
        Abstract = "Abstract",
        Methods = "Methods",
        TechnicalInfo = "TechnicalInfo",
        SeriesInformation = "SeriesInformation",
        TableOfContents = "TableOfContents",
        Other = "Other",
    }
}

vocabulary! {
    /// `relationType`
    RelationType {
        IsCitedBy = "IsCitedBy",
        Cites = "Cites",
        IsSupplementTo = "IsSupplementTo",
        IsSupplementedBy = "IsSupplementedBy",
        IsContinuedBy = "IsContinuedBy",
        Continues = "Continues",
        IsNewVersionOf = "IsNewVersionOf",
        IsPreviousVersionOf = "IsPreviousVersionOf",
        IsPartOf = "IsPartOf",
        HasPart = "HasPart",
        IsPublishedIn = "IsPublishedIn",
        IsReferencedBy = "IsReferencedBy",
        References = "References",
        IsDocumentedBy = "IsDocumentedBy",
        Documents = "Documents",
        IsCompiledBy = "IsCompiledBy",
        Compiles = "Compiles",
        IsVariantFormOf = "IsVariantFormOf",
        IsOriginalFormOf = "IsOriginalFormOf",
        IsIdenticalTo = "IsIdenticalTo",
        HasMetadata = "HasMetadata",
        IsMetadataFor = "IsMetadataFor",
        Reviews = "Reviews",
        IsReviewedBy = "IsReviewedBy",
        IsDerivedFrom = "IsDerivedFrom",
        IsSourceOf = "IsSourceOf",
        Describes = "Describes",
        IsDescribedBy = "IsDescribedBy",
        HasVersion = "HasVersion",
        IsVersionOf = "IsVersionOf",
        Requires = "Requires",
        IsRequiredBy = "IsRequiredBy",
        Obsoletes = "Obsoletes",
        IsObsoletedBy = "IsObsoletedBy",
        Collects = "Collects",
        IsCollectedBy = "IsCollectedBy",
        HasTranslation = "HasTranslation",
        IsTranslationOf = "IsTranslationOf",
        Other = "Other",
    }
}

vocabulary! {
    /// `relatedIdentifierType`
    IdentifierType {
        Ark = "ARK",
        ArXiv = "arXiv",
        Bibcode = "bibcode",
        Cstr = "CSTR",
        Doi = "DOI",
        Ean13 = "EAN13",
        Eissn = "EISSN",
        Handle = "Handle",
        Igsn = "IGSN",
        Isbn = "ISBN",
        Issn = "ISSN",
        Istc = "ISTC",
        Lissn = "LISSN",
        Lsid = "LSID",
        Pmid = "PMID",
        Purl = "PURL",
        Raid = "RAiD",
        Rrid = "RRID",
        Swhid = "SWHID",
        Upc = "UPC",
        Url = "URL",
        Urn = "URN",
        W3id = "w3id",
    }
}

vocabulary! {
    /// `funderIdentifierType`
    FunderIdType {
        Isni = "ISNI",
        Grid = "GRID",
        Ror = "ROR",
        CrossrefFunderId = "Crossref Funder ID",
        Other = "Other",
    }
}

/// The thesauri that ELMO offers for keywords, in the order of the form's export.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum KeywordThesaurus {
    /// GCMD Science Keywords
    Science,
    /// EPOS multi-scale laboratories
    Msl,
    /// GCMD Platforms
    Platforms,
    /// GCMD Instruments
    Instruments,
    /// International Chronostratigraphic Chart
    Chronostratigraphy,
    Gemet,
}

impl KeywordThesaurus {
    pub const ALL: &[Self] = &[
        Self::Science,
        Self::Msl,
        Self::Platforms,
        Self::Instruments,
        Self::Chronostratigraphy,
        Self::Gemet,
    ];

    /// Recognises the thesaurus of a keyword in a file. `None` stands for a free keyword.
    pub fn recognise(scheme: &str, scheme_uri: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|thesaurus| match thesaurus {
            Self::Science => {
                scheme_uri
                    == "https://gcmd.earthdata.nasa.gov/kms/concepts/concept_scheme/sciencekeywords"
                    || scheme == "NASA/GCMD Earth Science Keywords"
            }
            // ERNIE gives the address of all vocabularies, which older ones have, too.
            Self::Msl => {
                scheme_uri.starts_with("https://epos-msl.uu.nl/voc/")
                    || scheme == "EPOS MSL vocabulary"
            }
            Self::Platforms => {
                scheme_uri
                    == "https://gcmd.earthdata.nasa.gov/kms/concepts/concept_scheme/platforms"
                    || [
                        "NASA/GCMD Platforms",
                        "GCMD Platforms",
                        "NASA/GCMD Earth Platforms Keywords",
                    ]
                    .contains(&scheme)
            }
            Self::Instruments => {
                scheme_uri
                    == "https://gcmd.earthdata.nasa.gov/kms/concepts/concept_scheme/instruments"
                    || ["NASA/GCMD Instruments", "GCMD Instruments"].contains(&scheme)
            }
            Self::Chronostratigraphy => {
                scheme_uri == "http://resource.geosciml.org/vocabulary/timescale/gts2020"
                    || [
                        "International Chronostratigraphic Chart",
                        "Chronostratigraphic Chart",
                    ]
                    .contains(&scheme)
            }
            Self::Gemet => {
                [
                    "http://www.eionet.europa.eu/gemet/gemetThesaurus",
                    "http://www.eionet.europa.eu/gemet/concept/",
                ]
                .contains(&scheme_uri)
                    || scheme.starts_with("GEMET")
            }
        })
    }
}

pub(crate) fn same_name(known: &str, value: &str) -> bool {
    let folded = |text: &str| -> String {
        text.chars()
            .filter(|character| !character.is_whitespace())
            .flat_map(char::to_lowercase)
            .collect()
    };
    folded(known) == folded(value)
}

pub(crate) fn separate_words(value: &str) -> String {
    let mut words = String::with_capacity(value.len() + 4);
    let mut after_small_letter = false;
    for character in value.chars() {
        if character.is_uppercase() && after_small_letter {
            words.push(' ');
        }
        after_small_letter = character.is_lowercase();
        words.push(character);
    }
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_have_spaces() {
        assert_eq!(
            ResourceType::ComputationalNotebook.label(),
            "Computational Notebook"
        );
        assert_eq!(Role::WorkPackageLeader.label(), "Work Package Leader");
        assert_eq!(ResourceType::Dataset.label(), "Dataset");
    }

    #[test]
    fn values_are_found_in_older_spellings() {
        assert_eq!(
            RelationType::parse("Is Cited By"),
            Some(RelationType::IsCitedBy)
        );
        assert_eq!(IdentifierType::parse("doi"), Some(IdentifierType::Doi));
        assert_eq!(
            FunderIdType::parse("Crossref Funder ID"),
            Some(FunderIdType::CrossrefFunderId)
        );
        assert_eq!(ResourceType::parse(""), None);
    }

    #[test]
    fn thesauri_are_recognised_by_address_or_name() {
        let recognise = KeywordThesaurus::recognise;
        assert_eq!(
            recognise("", "https://epos-msl.uu.nl/voc/materials/1.2/"),
            Some(KeywordThesaurus::Msl)
        );
        assert_eq!(
            recognise("EPOS MSL vocabulary", "https://epos-msl.uu.nl/voc"),
            Some(KeywordThesaurus::Msl)
        );
        assert_eq!(
            recognise("EPOS WP16 Analogue Material", "https://epos-msl.uu.nl/voc"),
            None
        );
        assert_eq!(
            recognise("GCMD Platforms", ""),
            Some(KeywordThesaurus::Platforms)
        );
        assert_eq!(
            recognise("GEMET - GEneral Multilingual Environmental Thesaurus", ""),
            Some(KeywordThesaurus::Gemet)
        );
        assert_eq!(
            recognise("CGI Simple Lithology", "http://resource.geosciml.org/x"),
            None
        );
        assert_eq!(recognise("", ""), None);
    }
}
