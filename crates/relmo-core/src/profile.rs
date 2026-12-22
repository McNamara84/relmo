//! Reads what ORCID's public API says about people.

use serde_json::Value;

use crate::dataset::{Affiliation, Person};

/// The name and the current affiliations of a person.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Profile {
    /// Without the ORCID.
    pub person: Person,
    pub affiliations: Vec<Affiliation>,
}

/// Someone whose name fits to a search.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub person: Person,
    pub institutions: Vec<String>,
}

/// Reads a record. `today` as `YYYY-MM-DD` decides which affiliations are over.
///
/// Only affiliations with a ROR ID count. The others are free text that ORCID could not
/// recognise.
pub fn read(record: &Value, today: &str) -> Profile {
    let name = &record["person"]["name"];
    let mut profile = Profile {
        person: Person {
            last_name: text(&name["family-name"]["value"]),
            first_name: text(&name["given-names"]["value"]),
            orcid: String::new(),
        },
        affiliations: Vec::new(),
    };
    let activities = &record["activities-summary"];
    let kinds = [
        ("employments", "employment-summary"),
        ("educations", "education-summary"),
    ];
    for (list, summary) in kinds {
        let groups = activities[list]["affiliation-group"].as_array();
        for group in groups.into_iter().flatten() {
            let summary = &group["summaries"][0][summary];
            let found = affiliation(summary).filter(|_| is_current(summary, today));
            if let Some(found) = found.filter(|found| !profile.affiliations.contains(found)) {
                profile.affiliations.push(found);
            }
        }
    }
    profile
}

fn affiliation(summary: &Value) -> Option<Affiliation> {
    let organisation = &summary["organization"];
    let known = &organisation["disambiguated-organization"];
    if known["disambiguation-source"] != "ROR" {
        return None;
    }
    let id = text(&known["disambiguated-organization-identifier"]);
    let affiliation = Affiliation {
        name: text(&organisation["name"]),
        ror: id.rsplit('/').next().unwrap_or_default().to_owned(),
    };
    (!affiliation.name.is_empty() && !affiliation.ror.is_empty()).then_some(affiliation)
}

/// A year or a month alone stands for its last day.
fn is_current(summary: &Value, today: &str) -> bool {
    let end = &summary["end-date"];
    let part = |name: &str| text(&end[name]["value"]).parse::<u16>().ok();
    let Some(year) = part("year") else {
        return true;
    };
    let month = part("month").unwrap_or(12);
    let day = part("day").unwrap_or(31);
    format!("{year:04}-{month:02}-{day:02}").as_str() >= today
}

/// The query for people with these names, as ORCID's search understands it.
pub fn query(first_name: &str, last_name: &str) -> Option<String> {
    let term = |field: &str, name: &str| {
        let mut term = format!("{field}:");
        for character in name.trim().chars() {
            if r#"+-&|!(){}[]^"~*?:\/"#.contains(character) {
                term.push('\\');
            }
            term.push(character);
        }
        (!name.trim().is_empty()).then_some(term)
    };
    let terms: Vec<_> = [
        term("given-names", first_name),
        term("family-name", last_name),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!terms.is_empty()).then(|| terms.join(" AND "))
}

pub fn read_hits(answer: &Value) -> Vec<Hit> {
    let hit = |result: &Value| Hit {
        person: Person {
            last_name: text(&result["family-names"]),
            first_name: text(&result["given-names"]),
            orcid: text(&result["orcid-id"]),
        },
        institutions: (result["institution-name"].as_array().into_iter().flatten())
            .map(text)
            .collect(),
    };
    let results = answer["expanded-result"].as_array();
    results.into_iter().flatten().map(hit).collect()
}

fn text(value: &Value) -> String {
    match value {
        Value::Number(number) => number.to_string(),
        value => value.as_str().unwrap_or_default().trim().to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn job(name: &str, ror: &str, end: Value) -> Value {
        json!({ "summaries": [{ "employment-summary": {
            "end-date": end,
            "organization": {
                "name": name,
                "disambiguated-organization": {
                    "disambiguated-organization-identifier": ror,
                    "disambiguation-source": if ror.is_empty() { "GRID" } else { "ROR" },
                },
            },
        }}]})
    }

    #[test]
    fn a_record_has_a_name_and_current_affiliations() {
        let year = |year: &str| json!({ "year": { "value": year }, "month": null, "day": null });
        let record = json!({
            "person": { "name": {
                "given-names": { "value": "Erika" },
                "family-name": { "value": "Muster" },
            }},
            "activities-summary": {
                "employments": { "affiliation-group": [
                    job("GFZ", "https://ror.org/04z8jg394", Value::Null),
                    job("GFZ", "04z8jg394", year("2026")),
                    job("Past", "https://ror.org/000000001", year("2025")),
                    job("Without ROR", "", Value::Null),
                ]},
                "educations": { "affiliation-group": [{ "summaries": [{ "education-summary": {
                    "end-date": { "year": { "value": "2026" }, "month": { "value": "02" } },
                    "organization": {
                        "name": "Uni",
                        "disambiguated-organization": {
                            "disambiguated-organization-identifier": "https://ror.org/03bnmw459",
                            "disambiguation-source": "ROR",
                        },
                    },
                }}]}]},
            },
        });
        let names = |today: &str| {
            let affiliations = read(&record, today).affiliations;
            affiliations
                .into_iter()
                .map(|affiliation| affiliation.name)
                .collect::<Vec<_>>()
        };
        assert_eq!(names("2026-02-28"), ["GFZ", "Uni"]);
        assert_eq!(names("2026-03-01"), ["GFZ"]);
        let profile = read(&record, "2026-03-01");
        assert_eq!(profile.person.display_name(), "Muster, Erika");
        assert_eq!(profile.affiliations[0].ror, "04z8jg394");
        assert_eq!(read(&Value::Null, ""), Profile::default());
    }

    #[test]
    fn names_are_searched_as_they_are() {
        assert_eq!(query(" ", ""), None);
        assert_eq!(
            query("Jean-Luc", "O'Neil (jr)").unwrap(),
            r"given-names:Jean\-Luc AND family-name:O'Neil \(jr\)"
        );
        let hits = read_hits(&json!({ "expanded-result": [{
            "orcid-id": "0000-0002-1825-0097",
            "given-names": "Josiah",
            "family-names": "Carberry",
            "institution-name": ["Brown University", "Wesleyan University"],
        }]}));
        assert_eq!(hits[0].person.orcid, "0000-0002-1825-0097");
        assert_eq!(hits[0].institutions.len(), 2);
        assert_eq!(read_hits(&json!({ "expanded-result": null })), []);
    }
}
