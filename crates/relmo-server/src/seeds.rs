//! The lists that ELMO's installation wrote into its database, with the same numbers.
//!
//! They are used without ERNIE. With ERNIE they still say which number an entry has,
//! so an entry keeps the number that it has in ELMO.

use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

pub static SEEDS: LazyLock<Seeds> = LazyLock::new(|| {
    serde_json::from_str(include_str!("seeds.json")).expect("seeds.json fits to its types")
});

/// Entries that ELMO's installation did not know get their number in ERNIE plus this.
/// ELMO counted on, so there such a number depended on the order of events.
const FIRST_OWN_NUMBER: i64 = 1000;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Seeds {
    pub resource_types: Vec<Seed>,
    pub title_types: Vec<Seed>,
    pub languages: Vec<Seed>,
    pub roles: Vec<Seed>,
    pub relations: Vec<Seed>,
    pub identifier_types: Vec<IdentifierType>,
    pub icgem_formats: Vec<Seed>,
    pub model_types: Vec<Seed>,
    pub mathematical_representations: Vec<Seed>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Seed {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    /// Only languages have a code.
    #[serde(default, skip_serializing)]
    pub code: String,
    /// Only for roles: 0 for persons, 1 for institutions, 2 for both.
    #[serde(default, skip_serializing)]
    pub for_institutions: i64,
}

#[derive(Clone, Deserialize)]
pub struct IdentifierType {
    pub name: String,
    pub description: Option<String>,
    pub pattern: String,
    pub active: bool,
}

/// The number that the API gives an entry of ERNIE.
pub fn number(seeds: &[Seed], name: &str, ernie_id: i64) -> i64 {
    seeds
        .iter()
        .find(|seed| seed.name.eq_ignore_ascii_case(name))
        .map_or(FIRST_OWN_NUMBER + ernie_id, |seed| seed.id)
}

pub fn description<'a>(seeds: &'a [Seed], name: &str) -> Option<&'a str> {
    let seed = (seeds.iter()).find(|seed| seed.name.eq_ignore_ascii_case(name))?;
    seed.description.as_deref()
}

/// The other direction: the name of an entry with this number.
pub fn name_of<'a>(
    seeds: &'a [Seed],
    entries: impl IntoIterator<Item = (i64, &'a str)>,
    number: i64,
) -> Option<&'a str> {
    let seed = seeds.iter().find(|seed| seed.id == number);
    seed.map(|seed| seed.name.as_str()).or_else(|| {
        entries
            .into_iter()
            .find(|(id, _)| FIRST_OWN_NUMBER + id == number)
            .map(|(_, name)| name)
    })
}

/// The entries in the order that ELMO's database gave them.
pub fn sorted(seeds: &[Seed]) -> Vec<&Seed> {
    let mut sorted: Vec<_> = seeds.iter().collect();
    sorted.sort_by_key(|seed| seed.name.to_lowercase());
    sorted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_can_be_turned_back_into_names() {
        let types = &SEEDS.resource_types;
        assert_eq!(number(types, "dataset", 1009), 5);
        assert_eq!(number(types, "Poster", 22), 1022);
        assert_eq!(name_of(types, [(22, "Poster")], 5), Some("Dataset"));
        assert_eq!(name_of(types, [(22, "Poster")], 1022), Some("Poster"));
        assert_eq!(name_of(types, [(22, "Poster")], 22), None);
    }
}
