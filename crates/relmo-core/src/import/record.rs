//! Reads the record of a DOI as DataCite's REST API delivers it.
//!
//! The record says the same as an XML file, only in other words. So it is turned into
//! the elements of such a file.

use serde_json::Value;

use super::dataset;
use crate::dataset::Dataset;
use crate::xml::{Element, Node};

/// Turns the `attributes` of a DOI into a dataset.
pub fn from_record(attributes: &Value) -> Dataset {
    let mut resource = Element::new("resource")
        .child(part(attributes, "doi", "identifier", &[]))
        .children(["publicationYear", "version", "language"].map(|name| text(attributes, name)))
        .child(part(
            &attributes["types"],
            "resourceType",
            "resourceType",
            &["resourceTypeGeneral"],
        ));
    let mut add = |list: &'static str, entry: fn(&Value) -> Element| {
        let entries = attributes[list].as_array().into_iter().flatten();
        let list = Element::new(list).children(entries.map(entry));
        resource.children.push(Node::Element(list));
    };
    add("creators", |entry| person(entry, "creator", "creatorName"));
    add("contributors", |entry| {
        person(entry, "contributor", "contributorName")
            .attribute("contributorType", content(&entry["contributorType"]))
    });
    add("titles", |entry| {
        part(entry, "title", "title", &["titleType"])
    });
    add("descriptions", |entry| {
        part(entry, "description", "description", &["descriptionType"])
    });
    add("dates", date);
    add("subjects", |entry| {
        let mut entry = entry.clone();
        entry["subject"] = without_entities(&content(&entry["subject"])).into();
        let attributes = ["subjectScheme", "schemeUri", "valueUri", "lang"];
        part(&entry, "subject", "subject", &attributes)
    });
    add("geoLocations", place);
    add("relatedIdentifiers", |entry| {
        let attributes = ["relatedIdentifierType", "relationType"];
        part(entry, "relatedIdentifier", "relatedIdentifier", &attributes)
    });
    add("fundingReferences", |entry| {
        let id_type = ["funderIdentifierType"];
        Element::new("fundingReference")
            .children(["funderName", "awardTitle"].map(|name| text(entry, name)))
            .child(part(
                entry,
                "funderIdentifier",
                "funderIdentifier",
                &id_type,
            ))
            .child(part(entry, "awardNumber", "awardNumber", &["awardUri"]))
    });
    add("rightsList", |entry| {
        let attributes = [
            "rightsUri",
            "rightsIdentifier",
            "rightsIdentifierScheme",
            "schemeUri",
        ];
        part(entry, "rights", "rights", &attributes)
    });
    dataset(&resource, None, None)
}

/// An element with the text of one value. Other values become its attributes. The JSON
/// writes `Uri` where the XML file has `URI`.
fn part(entry: &Value, key: &str, name: &'static str, attributes: &[&'static str]) -> Element {
    let element = Element::with_text(name, content(&entry[key]));
    attributes.iter().fold(element, |element, key| {
        element.attribute(key.replace("Uri", "URI"), content(&entry[*key]))
    })
}

fn text(entry: &Value, name: &'static str) -> Element {
    part(entry, name, name, &[])
}

fn person(entry: &Value, name: &'static str, name_element: &'static str) -> Element {
    // One value may stand without a list around it.
    let list = |name: &str| match &entry[name] {
        Value::Null => Vec::new(),
        Value::Array(values) => values.clone(),
        value => vec![value.clone()],
    };
    let affiliation = |entry: &Value| {
        if entry.is_string() {
            return Element::with_text("affiliation", content(entry));
        }
        let attributes = ["affiliationIdentifier", "affiliationIdentifierScheme"];
        part(entry, "name", "affiliation", &attributes)
    };
    let identifier = |entry: &Value| {
        let attributes = ["nameIdentifierScheme", "schemeUri"];
        part(entry, "nameIdentifier", "nameIdentifier", &attributes)
    };
    Element::new(name)
        .child(part(entry, "name", name_element, &["nameType"]))
        .children(["givenName", "familyName"].map(|name| text(entry, name)))
        .children(list("nameIdentifiers").iter().map(identifier))
        .children(list("affiliation").iter().map(affiliation))
}

fn date(entry: &Value) -> Element {
    let date = Element::new("date").attribute("dateType", content(&entry["dateType"]));
    let moment = content(&entry["date"]);
    // The form has only the day for these two.
    let is_day = ["Created", "Available"].contains(&date.get("dateType"));
    match moment.get(.."YYYY-MM-DD".len()).filter(|_| is_day) {
        Some(day) => date.text(day),
        None => date.text(moment),
    }
}

fn place(entry: &Value) -> Element {
    let area = |name: &'static str, coordinates: &[&'static str]| {
        // Older records contain a text here that does not say in which order.
        let area = entry[name].as_object().map(|_| &entry[name])?;
        let coordinates = coordinates.iter().map(|coordinate| text(area, coordinate));
        Some(Element::new(name).children(coordinates))
    };
    let rectangle = [
        "westBoundLongitude",
        "eastBoundLongitude",
        "southBoundLatitude",
        "northBoundLatitude",
    ];
    Element::new("geoLocation")
        .child(text(entry, "geoLocationPlace"))
        .children(area("geoLocationBox", &rectangle))
        .children(area(
            "geoLocationPoint",
            &["pointLongitude", "pointLatitude"],
        ))
}

fn content(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        _ => String::new(),
    }
}

/// Many published keywords contain `&gt;` between the steps of their path.
fn without_entities(text: &str) -> String {
    [
        ("&gt;", ">"),
        ("&lt;", "<"),
        ("&quot;", "\""),
        ("&#39;", "'"),
        ("&amp;", "&"),
    ]
    .iter()
    .fold(text.to_owned(), |text, (entity, character)| {
        text.replace(entity, character)
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::dataset::{Affiliation, Funding, Party, Person};
    use crate::vocabulary::{
        FunderIdType, IdentifierType, KeywordThesaurus, RelationType, ResourceType, Role, TitleType,
    };

    #[test]
    fn a_record_fills_the_whole_form() {
        let dataset = from_record(&json!({
            "doi": "10.5880/gfz.1.2.2026.001",
            "publicationYear": 2026,
            "version": "1.0",
            "language": "en",
            "types": { "resourceTypeGeneral": "Dataset", "resourceType": "Dataset" },
            "titles": [
                { "title": "Main", "lang": "en" },
                { "title": "Other", "titleType": "AlternativeTitle" },
            ],
            "creators": [
                {
                    "name": "Müller, Eva",
                    "nameType": "Personal",
                    "givenName": "Eva",
                    "familyName": "Müller",
                    "affiliation": [{
                        "name": "GFZ",
                        "affiliationIdentifier": "https://ror.org/04z8jg394",
                        "affiliationIdentifierScheme": "ROR",
                    }],
                    "nameIdentifiers": [
                        { "nameIdentifier": "123", "nameIdentifierScheme": "ISNI" },
                        {
                            "nameIdentifier": "https://orcid.org/0000-0002-1825-0097",
                            "nameIdentifierScheme": "ORCID",
                        },
                    ],
                },
                { "name": "Noether, Emmy", "nameType": "Personal", "affiliation": "Göttingen" },
                { "name": "GFZ Potsdam" },
            ],
            "contributors": [
                {
                    "name": "Müller, Eva",
                    "nameType": "Personal",
                    "givenName": "Eva",
                    "familyName": "Müller",
                    "contributorType": "ContactPerson",
                },
                { "name": "Lab", "nameType": "Organizational", "contributorType": "Sponsor" },
                { "name": "Lab", "nameType": "Organizational", "contributorType": "Producer" },
            ],
            "dates": [
                { "date": "2026-01-02T00:00:00Z", "dateType": "Created" },
                { "date": "2026-01-01/2026-01-31", "dateType": "Collected" },
            ],
            "descriptions": [{ "description": "Text", "descriptionType": "Abstract" }],
            "subjects": [
                {
                    "subject": "EARTH SCIENCE &gt; OCEANS",
                    "subjectScheme": "NASA/GCMD Earth Science Keywords",
                },
                { "subject": "salt &amp; water" },
            ],
            "geoLocations": [{
                "geoLocationPlace": "Potsdam",
                "geoLocationPoint": { "pointLatitude": "52.4", "pointLongitude": 13.1 },
            }],
            "relatedIdentifiers": [
                {
                    "relatedIdentifier": "10.1000/1",
                    "relatedIdentifierType": "DOI",
                    "relationType": "Cites",
                },
                {
                    "relatedIdentifier": "21.T11998/1",
                    "relatedIdentifierType": "Handle",
                    "relationType": "IsCollectedBy",
                },
            ],
            "fundingReferences": [{
                "funderName": "DFG",
                "funderIdentifier": "https://doi.org/10.13039/501100001659",
                "funderIdentifierType": "Crossref Funder ID",
                "awardNumber": "1",
                "awardUri": "https://gepris.dfg.de/1",
            }],
            "rightsList": [{
                "rights": "CC BY 4.0",
                "rightsIdentifier": "cc-by-4.0",
                "rightsUri": "https://creativecommons.org/licenses/by/4.0/",
                "schemeUri": "https://spdx.org/licenses/",
            }],
        }));

        assert_eq!(dataset.doi, "10.5880/gfz.1.2.2026.001");
        assert_eq!([&dataset.year, &dataset.version], ["2026", "1.0"]);
        assert_eq!(dataset.resource_type, Some(ResourceType::Dataset));
        assert_eq!(dataset.titles[1].kind, TitleType::AlternativeTitle);

        let [eva, emmy, gfz] = dataset.authors.as_slice() else {
            panic!("{:?}", dataset.authors);
        };
        assert_eq!(eva.party.person().unwrap().orcid, "0000-0002-1825-0097");
        assert!(eva.is_contact);
        assert_eq!(eva.affiliations[0].ror, "04z8jg394");
        assert_eq!(
            emmy.party,
            Party::Person(Person {
                last_name: "Noether".into(),
                first_name: "Emmy".into(),
                orcid: String::new(),
            })
        );
        assert_eq!(
            emmy.affiliations,
            [Affiliation {
                name: "Göttingen".into(),
                ror: String::new(),
            }]
        );
        assert!(!gfz.party.is_person());
        assert_eq!(dataset.contributors.len(), 1);
        assert_eq!(
            dataset.contributors[0].roles,
            [Role::Sponsor, Role::Producer]
        );

        assert_eq!(dataset.date_created, "2026-01-02");
        assert_eq!(dataset.descriptions[0].text, "Text");
        assert_eq!(dataset.keywords[0].thesaurus, KeywordThesaurus::Science);
        assert_eq!(dataset.keywords[0].text, "EARTH SCIENCE > OCEANS");
        assert_eq!(dataset.free_keywords, ["salt & water"]);
        let coverage = &dataset.coverages[0];
        assert_eq!([&coverage.lat_min, &coverage.lng_min], ["52.4", "13.1"]);
        assert_eq!(coverage.date_end, "2026-01-31");
        assert_eq!(dataset.related_works[0].relation, Some(RelationType::Cites));
        assert_eq!(dataset.instruments[0].pid_type, IdentifierType::Handle);
        assert_eq!(
            dataset.funding[0],
            Funding {
                funder: "DFG".into(),
                funder_id: "501100001659".into(),
                funder_id_type: Some(FunderIdType::CrossrefFunderId),
                award_number: "1".into(),
                award_title: String::new(),
                award_uri: "https://gepris.dfg.de/1".into(),
            }
        );
        assert_eq!(dataset.license.unwrap().identifier, "cc-by-4.0");
    }

    #[test]
    fn an_empty_record_is_an_empty_dataset() {
        assert_eq!(from_record(&json!({})), Dataset::default());
    }
}
