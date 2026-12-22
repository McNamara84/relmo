//! What the curators of ICGEM add to every model.

use relmo_core::dataset::{Affiliation, Contributor, Dataset, Keyword, Party, Person};
use relmo_core::vocabulary::{KeywordThesaurus, Role};

/// Last name, first name, ORCID and role of those who take care of the models, as in ELMO.
const CURATORS: [(&str, &str, &str, Role); 2] = [
    ("Ince", "E. Sinem", "0000-0002-3393-1392", Role::DataCurator),
    ("Reißland", "Sven", "0000-0001-6293-5336", Role::DataManager),
];
const AFFILIATION: (&str, &str) = (
    "GFZ Helmholtz Centre for Geosciences, Potsdam, Germany",
    "04z8jg394",
);

/// Path and address of the keywords that fit to every model.
const KEYWORDS: [(&str, &str); 2] = [
    (
        "EARTH SCIENCE > SOLID EARTH > GEODETICS > GEOID CHARACTERISTICS",
        "https://gcmd.earthdata.nasa.gov/kms/concept/6bbbf7b0-434b-4dbc-9fe8-e5e31fe99614",
    ),
    (
        "EARTH SCIENCE > SOLID EARTH > GRAVITY/GRAVITATIONAL FIELD > GRAVITATIONAL FIELD",
        "https://gcmd.earthdata.nasa.gov/kms/concept/56b4cbe5-e5f7-4e61-8c48-bbb858b505e6",
    ),
];

/// The dataset with the curators and the common keywords, unless it names them already.
pub fn curated(mut dataset: Dataset) -> Dataset {
    for (last_name, first_name, orcid, role) in CURATORS {
        let mut contributors = dataset.contributors.iter();
        let is_named = contributors.any(|contributor| {
            let person = contributor.party.person();
            contributor.roles.contains(&role)
                && person.is_some_and(|it| it.last_name == last_name && it.first_name == first_name)
        });
        if !is_named {
            dataset.contributors.push(Contributor {
                party: Party::Person(Person {
                    last_name: last_name.to_owned(),
                    first_name: first_name.to_owned(),
                    orcid: orcid.to_owned(),
                }),
                affiliations: vec![Affiliation {
                    name: AFFILIATION.0.to_owned(),
                    ror: AFFILIATION.1.to_owned(),
                }],
                roles: vec![role],
                reachability: Default::default(),
            });
        }
    }
    for (text, id) in KEYWORDS {
        if !dataset.keywords.iter().any(|keyword| keyword.id == id) {
            dataset.keywords.push(Keyword {
                thesaurus: KeywordThesaurus::Science,
                text: text.to_owned(),
                id: id.to_owned(),
                scheme: "NASA/GCMD Earth Science Keywords".to_owned(),
                scheme_uri:
                    "https://gcmd.earthdata.nasa.gov/kms/concepts/concept_scheme/sciencekeywords"
                        .to_owned(),
                language: "en".to_owned(),
            });
        }
    }
    dataset
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_is_named_twice() {
        let once = curated(Dataset::default());
        assert_eq!((once.contributors.len(), once.keywords.len()), (2, 2));
        assert_eq!(curated(once.clone()), once);
    }
}
