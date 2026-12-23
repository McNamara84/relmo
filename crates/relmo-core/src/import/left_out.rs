//! What a file says, but the form has no field for. It would otherwise disappear without
//! a word when the dataset is saved again.

use std::collections::BTreeMap;

use crate::dataset::Dataset;
use crate::export::PUBLISHER;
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
    Dates => "relmo.leftOut.dates",
    Sizes => "relmo.leftOut.sizes",
    Formats => "relmo.leftOut.formats",
    Licenses => "relmo.leftOut.licenses",
    Descriptions => "relmo.leftOut.descriptions",
    /// Identifiers of persons other than an ORCID, and all of institutions.
    NameIdentifiers => "relmo.leftOut.nameIdentifiers",
    /// Identifiers of affiliations other than those from ROR.
    AffiliationIdentifiers => "relmo.leftOut.affiliationIdentifiers",
    /// The keyword itself becomes a free keyword.
    KeywordSchemes => "relmo.leftOut.keywordSchemes",
    /// Polygons, and everything but the first shape of a place.
    Shapes => "relmo.leftOut.shapes",
    /// Works that are described without an identifier.
    RelatedItems => "relmo.leftOut.relatedItems",
    RelatedWorkTypes => "relmo.leftOut.relatedWorkTypes",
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
    for title in entries("titles", "title") {
        let kind = title.get("titleType");
        if !kind.is_empty() && TitleType::parse(kind).is_none() {
            add(Detail::TitleTypes, with_note(title.content(), kind));
        }
    }

    let mut known_dates = Vec::new();
    for date in entries("dates", "date") {
        let kind = date.get("dateType");
        let text = date.content();
        let is_known = match kind {
            "Coverage" | "Collected" => true,
            // The form has one field for each of them.
            "Created" | "Available" => !known_dates.contains(&kind),
            // The server writes the day of the submission itself.
            "Submitted" => true,
            // DataCite repeats the year of the publication here.
            "Issued" => text == dataset.year,
            _ => false,
        };
        known_dates.push(kind);
        if !is_known {
            let note = [kind, date.get("dateInformation")].join(" ");
            add(Detail::Dates, with_note(text, note.trim()));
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
        }
    }

    let people = entries("creators", "creator").chain(entries("contributors", "contributor"));
    for entry in people {
        for id in entry.all("nameIdentifier") {
            let scheme = id.get("nameIdentifierScheme");
            // An ORCID only makes sense for a person.
            if !super::is_orcid(id) && scheme != "labid" {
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
    }

    (found.into_iter())
        .map(|(detail, values)| LeftOut { detail, values })
        .collect()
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
    use crate::import::read;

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
                "(Updated)",
                "(Valid)",
                "(Withdrawn)",
                "(Other ExampleDateInformation)"
            ]
        );
        assert_eq!(values(Detail::Sizes), ["1 MB", "90 pages"]);
        assert_eq!(values(Detail::Formats), ["application/xml", "text/plain"]);
        assert_eq!(
            values(Detail::NameIdentifiers),
            [
                "https://ror.org/04wxnsj81 (ROR)",
                "https://ror.org/03yrm5c26 (ROR)"
            ]
        );
        assert_eq!(values(Detail::KeywordSchemes).len(), 2);
        assert_eq!(
            values(Detail::Shapes),
            ["Vancouver, British Columbia, Canada"]
        );
        assert_eq!(values(Detail::RelatedItems), ["Example RelatedItem Title"]);
        assert_eq!(values(Detail::RelatedWorkTypes).len(), 30);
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
                (Detail::Dates, "2021-01-01 (Created)"),
                (Detail::Licenses, "https://example.org/license"),
                (Detail::AffiliationIdentifiers, "grid.23731.34 (GRID)"),
                (Detail::Shapes, ""),
            ]
        );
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
