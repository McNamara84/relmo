//! What a file says, but the form has no field for, or shows in another way. It would
//! otherwise disappear or change without a word when the dataset is saved again.

use std::collections::BTreeMap;

use super::time;
use crate::dataset::Dataset;
use crate::export::{self, PUBLISHER};
use crate::gravity;
use crate::ror;
use crate::vocabulary::{KeywordThesaurus, RelationType, ResourceType, TitleType, same_name};
use crate::xml::Element;

macro_rules! details {
    ($($(#[$meta:meta])* $name:ident => $key:literal,)*) => {
        /// A kind of detail that the form has no field for.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
        pub enum Detail {
            $($(#[$meta])* $name,)*
        }

        impl Detail {
            pub const ALL: &[Self] = &[$(Self::$name,)*];

            /// Key of the name in the language files.
            pub fn message_key(self) -> &'static str {
                match self {
                    $(Self::$name => $key,)*
                }
            }
        }
    };
}

details! {
    Publisher => "relmo.leftOut.publisher",
    AlternateIdentifiers => "relmo.leftOut.alternateIdentifiers",
    /// The type in own words, next to the one from the list.
    ResourceType => "relmo.leftOut.resourceType",
    TitleTypes => "relmo.leftOut.titleTypes",
    /// Languages of titles and descriptions
    Languages => "relmo.leftOut.languages",
    Dates => "relmo.leftOut.dates",
    Sizes => "relmo.leftOut.sizes",
    Formats => "relmo.leftOut.formats",
    Licenses => "relmo.leftOut.licenses",
    Descriptions => "relmo.leftOut.descriptions",
    /// Identifiers of persons other than an ORCID, and of institutions other than a ROR ID.
    NameIdentifiers => "relmo.leftOut.nameIdentifiers",
    /// Identifiers of affiliations other than those from ROR.
    AffiliationIdentifiers => "relmo.leftOut.affiliationIdentifiers",
    ClassificationCodes => "relmo.leftOut.classificationCodes",
    /// Polygons, and everything but the first shape of a place.
    Shapes => "relmo.leftOut.shapes",
    /// Works that are described without an identifier.
    RelatedItems => "relmo.leftOut.relatedItems",
    RelatedWorkTypes => "relmo.leftOut.relatedWorkTypes",
    /// What DataCite can say about a relation besides its type.
    RelationDetails => "relmo.leftOut.relationDetails",
    /// Everything about a model that ICGEM's schema allows, but the form does not.
    GravityModel => "relmo.leftOut.gravityModel",
    /// What `dateInformation` says about a date that the form has.
    DateNotes => "relmo.leftOut.dateNotes",
    Version => "relmo.leftOut.version",
    /// Models of the gravity field are always datasets.
    OnlyDatasets => "relmo.leftOut.onlyDatasets",
    /// Years and months that have become whole days
    ChangedDates => "relmo.leftOut.changedDates",
    /// Periods in which data were collected. They become part of the coverage.
    CollectionPeriods => "relmo.leftOut.collectionPeriods",
    /// The keyword itself becomes a free keyword.
    KeywordSchemes => "relmo.leftOut.keywordSchemes",
}

impl Detail {
    /// Whether the form has it in another way, so nothing is missing.
    pub fn is_changed(self) -> bool {
        self >= Self::Version
    }
}

/// One kind with everything of it that is in the file.
#[derive(Clone, Debug, PartialEq)]
pub struct LeftOut {
    pub detail: Detail,
    pub values: Vec<String>,
}

/// Compares the file with the dataset that was made from it.
pub(super) fn find(resource: &Element, dataset: &Dataset) -> Vec<LeftOut> {
    let mut found: BTreeMap<Detail, Vec<String>> = BTreeMap::new();
    let mut add = |detail: Detail, value: String| {
        // Places and items can be there without a name.
        let is_enough = [Detail::Shapes, Detail::RelatedItems].contains(&detail);
        if value.trim().is_empty() && !is_enough {
            return;
        }
        let values = found.entry(detail).or_default();
        if !value.trim().is_empty() && !values.contains(&value) {
            values.push(value);
        }
    };
    let entries = |list: &'static str, entry: &'static str| {
        (resource.all(list)).flat_map(move |element| element.all(entry))
    };

    let publisher = resource.child_content("publisher");
    if publisher != PUBLISHER {
        add(Detail::Publisher, publisher);
    }
    for entry in entries("alternateIdentifiers", "alternateIdentifier") {
        let value = with_note(entry.content(), entry.get("alternateIdentifierType"));
        add(Detail::AlternateIdentifiers, value);
    }
    if let Some(kind) = resource.first("resourceType") {
        let text = kind.content();
        let general = kind.get("resourceTypeGeneral");
        if ResourceType::parse(general).is_none() {
            add(Detail::ResourceType, general.to_owned());
        }
        if !same_name(general, &text) {
            add(Detail::ResourceType, text);
        }
    }
    let version = resource.child_content("version");
    if version != dataset.version {
        add(Detail::Version, changed(&version, &dataset.version));
    }
    // Files always say that the main title and the descriptions are in English.
    let is_english = |language: &str| language.is_empty() || language.starts_with("en");
    for title in entries("titles", "title") {
        let kind = title.get("titleType");
        if !kind.is_empty() && TitleType::parse(kind).is_none() {
            add(Detail::TitleTypes, with_note(title.content(), kind));
        }
        let language = title.get("lang");
        if !language.is_empty() && !(kind.is_empty() && is_english(language)) {
            add(Detail::Languages, with_note(title.content(), language));
        }
    }

    let mut known_dates = Vec::new();
    for date in entries("dates", "date") {
        let kind = date.get("dateType");
        let text = date.content();
        let information = date.get("dateInformation");
        // How the form shows it, if it does at all.
        let shown = match kind {
            "Coverage" | "Collected" => time::changed_period(&text).unwrap_or_else(|| text.clone()),
            // The form has one field for each of them.
            "Created" | "Available" if !known_dates.contains(&kind) => {
                time::day(&text).unwrap_or_default()
            }
            // DataCite repeats the year of the publication here.
            "Issued" if text == dataset.year => text.clone(),
            _ => String::new(),
        };
        known_dates.push(kind);
        if shown.is_empty() {
            let note = [kind, information].join(" ");
            add(Detail::Dates, with_note(text, note.trim()));
            continue;
        }
        if !information.is_empty() {
            add(Detail::DateNotes, with_note(information.to_owned(), kind));
        }
        if shown != text {
            let before = with_note(text, kind);
            add(Detail::ChangedDates, changed(&before, &shown));
        }
        if kind == "Collected" {
            add(Detail::CollectionPeriods, shown);
        }
    }
    for size in entries("sizes", "size") {
        add(Detail::Sizes, size.content());
    }
    if dataset.gravity.is_none() {
        for format in entries("formats", "format") {
            add(Detail::Formats, format.content());
        }
    }
    for license in entries("rightsList", "rights").skip(1) {
        let names = [
            license.content(),
            license.get("rightsIdentifier").to_owned(),
            license.get("rightsURI").to_owned(),
        ];
        let name = names.into_iter().find(|name| !name.is_empty());
        add(Detail::Licenses, name.unwrap_or_default());
    }
    for description in entries("descriptions", "description") {
        let kind = description.get("descriptionType");
        if super::description_type(kind).is_none() {
            let start: String = description.content().chars().take(80).collect();
            add(Detail::Descriptions, with_note(start, kind));
        } else if !is_english(description.get("lang")) {
            add(
                Detail::Languages,
                with_note(kind.to_owned(), description.get("lang")),
            );
        }
    }

    let creators = entries("creators", "creator").map(|entry| (entry, "creatorName"));
    let contributors = entries("contributors", "contributor");
    let contributors = contributors.map(|entry| (entry, "contributorName"));
    for (entry, name) in creators.chain(contributors) {
        let is_institution =
            super::laboratory(entry).is_none() && !super::party(entry, name).is_person();
        let own_ror = super::own_ror(entry).filter(|_| is_institution);
        for id in entry.all("nameIdentifier") {
            let scheme = id.get("nameIdentifierScheme");
            let is_own_ror = own_ror.as_ref() == Some(&ror::format(&id.content()));
            // An ORCID only makes sense for a person.
            if !super::is_orcid(id) && scheme != "labid" && !is_own_ror {
                add(Detail::NameIdentifiers, with_note(id.content(), scheme));
            }
        }
        for affiliation in entry.all("affiliation") {
            let id = affiliation.get("affiliationIdentifier");
            if !id.is_empty() && !super::is_ror(affiliation) {
                let scheme = affiliation.get("affiliationIdentifierScheme");
                add(
                    Detail::AffiliationIdentifiers,
                    with_note(id.to_owned(), scheme),
                );
            }
        }
    }
    for subject in entries("subjects", "subject") {
        let scheme = subject.get("subjectScheme");
        let scheme_uri = subject.get("schemeURI");
        let note = if scheme.is_empty() {
            scheme_uri
        } else {
            scheme
        };
        if !note.is_empty() && KeywordThesaurus::recognise(scheme, scheme_uri).is_none() {
            add(Detail::KeywordSchemes, with_note(subject.content(), note));
        }
        let code = subject.get("classificationCode");
        if !code.is_empty() {
            add(
                Detail::ClassificationCodes,
                with_note(subject.content(), code),
            );
        }
    }
    for place in entries("geoLocations", "geoLocation") {
        let is_shape = |name: &str| {
            ["geoLocationBox", "geoLocationPoint", "geoLocationPolygon"].contains(&name)
        };
        let mut shapes = place.elements().filter(|shape| is_shape(&shape.name));
        // The rectangle wins, see `coverage`.
        let kept = place
            .first("geoLocationBox")
            .or(place.first("geoLocationPoint"));
        if shapes.any(|shape| kept.is_none_or(|kept| !std::ptr::eq(kept, shape))) {
            let name = place.child_content("geoLocationPlace");
            add(Detail::Shapes, name);
        }
    }
    for item in entries("relatedItems", "relatedItem") {
        let title = (item.descendants("title").first()).map(|title| title.content());
        add(Detail::RelatedItems, title.unwrap_or_default());
    }
    for work in entries("relatedIdentifiers", "relatedIdentifier") {
        let kind = work.get("resourceTypeGeneral");
        let is_instrument =
            RelationType::parse(work.get("relationType")) == Some(RelationType::IsCollectedBy);
        if !kind.is_empty() && !is_instrument {
            add(Detail::RelatedWorkTypes, with_note(work.content(), kind));
        }
        let details = [
            work.get("relationTypeInformation"),
            work.get("relatedMetadataScheme"),
            work.get("schemeURI"),
            work.get("schemeType"),
        ];
        let details: Vec<_> = (details.into_iter())
            .filter(|detail| !detail.is_empty())
            .collect();
        if !details.is_empty() {
            let note = details.join(", ");
            add(Detail::RelationDetails, with_note(work.content(), &note));
        }
    }

    (found.into_iter())
        .map(|(detail, values)| LeftOut { detail, values })
        .collect()
}

/// Compares the description of a model with the one that a new file would contain.
pub(super) fn find_in_model(product: &Element, dataset: &Dataset) -> Option<LeftOut> {
    let fold = |text: &str| match gravity::value(text) {
        Some(number) => number.to_string(),
        None => text
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase(),
    };
    let written = export::product(dataset);
    let written = texts(&written);
    let is_written = |name: &str, text: &str| {
        // The name that ELMO gives it.
        let name = match name {
            "reciprocalFlattening" => "inverseFlattening",
            name => name,
        };
        let mut same = written.iter().filter(|(known, _)| *known == name);
        same.any(|(_, known)| fold(known) == fold(text))
    };
    // The part for DataCite says the same, and that is where the form takes it from.
    let is_repeated = |part: &str, name: &str| match part {
        "contact" | "contacts" => name != "contactInstructions",
        _ => name == "publicationYear",
    };
    let mut values = Vec::new();
    let parts = product.elements();
    for (part, (name, text)) in
        parts.flat_map(|part| texts(part).into_iter().map(|text| (&*part.name, text)))
    {
        if is_repeated(part, name) || is_written(name, &text) {
            continue;
        }
        let start: String = text.chars().take(80).collect();
        let value = with_note(start, name);
        if !values.contains(&value) {
            values.push(value);
        }
    }
    let detail = Detail::GravityModel;
    (!values.is_empty()).then_some(LeftOut { detail, values })
}

/// All texts in an element, each with the name of the element that it stands in.
fn texts(element: &Element) -> Vec<(&str, String)> {
    let mut found: Vec<_> = element.elements().flat_map(texts).collect();
    if found.is_empty() {
        let name = match element.get("section") {
            "" => &element.name,
            section => section,
        };
        let text = element.content();
        if !text.is_empty() {
            found.push((name, text));
        }
    }
    found
}

pub(super) fn changed(before: &str, after: &str) -> String {
    format!("{before} → {after}")
}

fn with_note(text: String, note: &str) -> String {
    if note.is_empty() {
        text
    } else {
        format!("{text} ({note})")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::import::{Import, read};

    #[test]
    fn the_example_of_datacite_has_much_more_than_the_form() {
        let example = include_str!("../../tests/schemas/datacite-4.7/example.xml");
        let left_out = read(example).unwrap().left_out;
        let values = |detail| {
            let found = left_out.iter().find(|entry| entry.detail == detail);
            found.map_or(&[][..], |entry| &entry.values)
        };
        assert_eq!(values(Detail::Publisher), ["Example Publisher"]);
        assert_eq!(
            values(Detail::AlternateIdentifiers),
            ["12345 (Local accession number)"]
        );
        assert_eq!(values(Detail::ResourceType), ["Example ResourceType"]);
        let dates: Vec<_> = (values(Detail::Dates).iter())
            .map(|date| date.trim_start_matches("2024-01-01 "))
            .collect();
        assert_eq!(
            dates,
            [
                "(Accepted)",
                "(Copyrighted)",
                "(Issued)",
                "(Submitted)",
                "(Updated)",
                "(Valid)",
                "(Withdrawn)",
                "(Other ExampleDateInformation)"
            ]
        );
        assert_eq!(values(Detail::Sizes), ["1 MB", "90 pages"]);
        assert_eq!(values(Detail::Formats), ["application/xml", "text/plain"]);
        assert_eq!(values(Detail::KeywordSchemes).len(), 2);
        assert_eq!(
            values(Detail::Shapes),
            ["Vancouver, British Columbia, Canada"]
        );
        assert_eq!(values(Detail::RelatedItems), ["Example RelatedItem Title"]);
        assert_eq!(values(Detail::RelatedWorkTypes).len(), 30);
        assert_eq!(values(Detail::CollectionPeriods), ["2024-01-01/2024-12-31"]);
        // The form has everything else.
        for detail in [
            Detail::TitleTypes,
            Detail::Licenses,
            Detail::Descriptions,
            Detail::AffiliationIdentifiers,
        ] {
            assert_eq!(values(detail), [""; 0], "{detail:?}");
        }
    }

    #[test]
    fn the_first_of_several_entries_stays() {
        let left_out = read(
            r#"<resource>
                <dates>
                    <date dateType="Created">2020-01-01</date>
                    <date dateType="Created">2021-01-01</date>
                    <date dateType="Submitted">2021-02-01</date>
                </dates>
                <rightsList>
                    <rights>CC BY 4.0</rights>
                    <rights rightsURI="https://example.org/license"/>
                </rightsList>
                <geoLocations>
                    <geoLocation><geoLocationPolygon/></geoLocation>
                </geoLocations>
                <creators><creator>
                    <creatorName>GFZ</creatorName>
                    <affiliation affiliationIdentifier="grid.23731.34"
                        affiliationIdentifierScheme="GRID">GFZ</affiliation>
                </creator></creators>
            </resource>"#,
        )
        .unwrap()
        .left_out;
        let found: Vec<_> = (left_out.iter())
            .map(|entry| (entry.detail, entry.values.join(", ")))
            .collect();
        let found: Vec<_> = (found.iter())
            .map(|(detail, values)| (*detail, values.as_str()))
            .collect();
        assert_eq!(
            found,
            [
                (
                    Detail::Dates,
                    "2021-01-01 (Created), 2021-02-01 (Submitted)"
                ),
                (Detail::Licenses, "https://example.org/license"),
                (Detail::AffiliationIdentifiers, "grid.23731.34 (GRID)"),
                (Detail::Shapes, ""),
            ]
        );
    }

    #[test]
    fn what_the_form_shows_differently_is_named_too() {
        let Import { dataset, left_out } = read(
            r#"<resource>
                <publisher>GFZ Data Services</publisher>
                <version>1</version>
                <titles>
                    <title xml:lang="en">Salt</title>
                    <title xml:lang="de" titleType="TranslatedTitle">Salz</title>
                </titles>
                <dates>
                    <date dateType="Created">2020-05</date>
                    <date dateType="Available">2021-05-01T12:00:00Z</date>
                    <date dateType="Collected">2019/2021</date>
                    <date dateType="Coverage" dateInformation="wet season">2020-01-01/2020-02-01</date>
                </dates>
                <descriptions>
                    <description descriptionType="Abstract" xml:lang="de">Text</description>
                </descriptions>
                <subjects>
                    <subject subjectScheme="Own list" classificationCode="4.2">salt</subject>
                </subjects>
                <relatedIdentifiers>
                    <relatedIdentifier relatedIdentifierType="DOI" relationType="Other"
                        relationTypeInformation="is a friend of">10.1000/1</relatedIdentifier>
                </relatedIdentifiers>
            </resource>"#,
        )
        .unwrap();
        // A date field would look empty with a month in it.
        assert_eq!(dataset.date_created, "");
        assert_eq!(dataset.embargo_until, "2021-05-01");
        assert_eq!(dataset.coverages[0].date_start, "2019-01-01");
        assert_eq!(dataset.coverages[0].date_end, "2021-12-31");

        let found = left_out.iter().map(|entry| {
            let values = entry.values.join(", ");
            (entry.detail, entry.detail.is_changed(), values)
        });
        let expected = [
            (Detail::Languages, false, "Salz (de), Abstract (de)"),
            (Detail::Dates, false, "2020-05 (Created)"),
            (Detail::ClassificationCodes, false, "salt (4.2)"),
            (Detail::RelationDetails, false, "10.1000/1 (is a friend of)"),
            (Detail::DateNotes, false, "wet season (Coverage)"),
            (Detail::Version, true, "1 → 1.0"),
            (
                Detail::ChangedDates,
                true,
                "2021-05-01T12:00:00Z (Available) → 2021-05-01, \
                 2019/2021 (Collected) → 2019-01-01/2021-12-31",
            ),
            (Detail::CollectionPeriods, true, "2019-01-01/2021-12-31"),
            (Detail::KeywordSchemes, true, "salt (Own list)"),
        ];
        let expected =
            expected.map(|(detail, is_changed, values)| (detail, is_changed, values.to_owned()));
        assert_eq!(found.collect::<Vec<_>>(), expected);
    }

    #[test]
    fn every_name_exists() {
        for language in ["de", "en", "fr"] {
            let path = format!("{}/../../lang/{language}.json", env!("CARGO_MANIFEST_DIR"));
            let texts: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
            for detail in Detail::ALL {
                let key = detail.message_key();
                let text = texts.pointer(&format!("/{}", key.replace('.', "/")));
                assert!(
                    text.is_some_and(serde_json::Value::is_string),
                    "{language}: {key}"
                );
            }
        }
    }
}
