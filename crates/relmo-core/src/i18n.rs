//! Translations. The files are those of ELMO: nested JSON objects whose keys are
//! joined with a dot, for example `authors.addPerson`.

use std::collections::HashMap;

use serde_json::Value;

/// Language used when a translation or a whole language is missing.
pub const FALLBACK: &str = "en";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Catalog {
    entries: HashMap<String, String>,
}

impl Catalog {
    pub fn parse(json: &str) -> Result<Self, serde_json::Error> {
        let mut entries = HashMap::new();
        flatten(String::new(), &serde_json::from_str(json)?, &mut entries);
        Ok(Self { entries })
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries.get(key).map(String::as_str)
    }

    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }
}

fn flatten(prefix: String, value: &Value, entries: &mut HashMap<String, String>) {
    match value {
        Value::Object(object) => {
            for (key, value) in object {
                let path = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                };
                flatten(path, value, entries);
            }
        }
        Value::String(text) => {
            entries.insert(prefix, text.clone());
        }
        _ => {}
    }
}

/// Replaces `{name}` in a translation.
pub fn fill(template: &str, values: &[(&str, &str)]) -> String {
    values
        .iter()
        .fold(template.to_owned(), |text, (name, value)| {
            text.replace(&format!("{{{name}}}"), value)
        })
}

/// Some of ELMO's translations contain markup. RELMO shows them as plain text.
pub fn plain(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut in_tag = false;
    for character in text.chars() {
        match character {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => plain.push(character),
            _ => {}
        }
    }
    plain
}

/// Picks the first available language from the reader's preferences.
///
/// `preferences` are codes such as `de-AT`; only the part before the hyphen counts.
pub fn negotiate<'a>(
    preferences: impl IntoIterator<Item = &'a str>,
    available: &[String],
) -> String {
    preferences
        .into_iter()
        .map(|code| code.split(['-', '_']).next().unwrap_or(code).to_lowercase())
        .find(|code| available.contains(code))
        .or_else(|| available.iter().find(|code| *code == FALLBACK).cloned())
        .or_else(|| available.first().cloned())
        .unwrap_or_else(|| FALLBACK.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_keys_are_joined() {
        let catalog = Catalog::parse(r#"{"a":{"b":{"c":"text"}},"n":1}"#).unwrap();
        assert_eq!(catalog.get("a.b.c"), Some("text"));
        assert_eq!(catalog.get("n"), None);
    }

    #[test]
    fn placeholders_and_markup() {
        assert_eq!(
            fill(
                "{name}: {position}/{count}",
                &[("name", "A"), ("position", "1"), ("count", "2")]
            ),
            "A: 1/2"
        );
        assert_eq!(
            plain("auf <a href='https://orcid.org'>orcid.org</a>."),
            "auf orcid.org."
        );
    }

    #[test]
    fn language_follows_the_browser() {
        let available: Vec<String> = ["de", "en", "fr"].map(String::from).to_vec();
        assert_eq!(negotiate(["fr-CA", "en"], &available), "fr");
        assert_eq!(negotiate(["pl", "de-AT"], &available), "de");
        assert_eq!(negotiate(["pl"], &available), "en");
        assert_eq!(negotiate(["pl"], &["de".to_owned()]), "de");
    }

    /// Every language has to offer every text, or readers would see English in between.
    #[test]
    fn shipped_languages_have_the_same_keys() {
        let read = |json: &str| {
            let catalog = Catalog::parse(json).unwrap();
            let mut keys: Vec<String> = catalog
                .keys()
                .filter(|key| key.starts_with("relmo."))
                .map(str::to_owned)
                .collect();
            keys.sort();
            keys
        };
        let en = read(include_str!("../../../lang/en.json"));
        assert!(!en.is_empty());
        assert_eq!(en, read(include_str!("../../../lang/de.json")));
        assert_eq!(en, read(include_str!("../../../lang/fr.json")));
    }
}
