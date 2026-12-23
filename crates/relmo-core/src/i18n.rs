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

/// Whether a language uses the singular for this number. In French, zero belongs to it.
pub fn is_singular(language: &str, count: usize) -> bool {
    count == 1 || (count == 0 && language == "fr")
}

/// Replaces `{name}` in a translation.
pub fn fill(template: &str, values: &[(&str, &str)]) -> String {
    values
        .iter()
        .fold(template.to_owned(), |text, (name, value)| {
            text.replace(&format!("{{{name}}}"), value)
        })
}

/// A part of a text from a language file. Some of ELMO's translations contain markup.
#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
    Text(String),
    Strong(String),
    Link { address: String, text: String },
    Break,
}

/// Takes a text with links, bold words and line breaks apart. Other markup is ignored, so
/// a language file cannot bring anything else into the page.
pub fn pieces(text: &str) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let mut rest = text;
    // What the text between two tags becomes.
    let mut link = None;
    let mut is_strong = false;
    while !rest.is_empty() {
        let (content, tag, after) = match rest.split_once('<') {
            Some((content, tail)) => match tail.split_once('>') {
                Some((tag, after)) => (content, tag, after),
                None => (rest, "", ""),
            },
            None => (rest, "", ""),
        };
        if !content.is_empty() {
            let text = content.to_owned();
            pieces.push(match &link {
                Some(address) => Piece::Link {
                    address: String::clone(address),
                    text,
                },
                None if is_strong => Piece::Strong(text),
                None => Piece::Text(text),
            });
        }
        match tag.split([' ', '/']).next().unwrap_or_default() {
            "a" => link = Some(attribute(tag, "href")),
            "strong" | "b" => is_strong = true,
            "br" => pieces.push(Piece::Break),
            "" if tag == "/a" => link = None,
            "" if tag == "/strong" || tag == "/b" => is_strong = false,
            _ => {}
        }
        rest = after;
    }
    pieces
}

fn attribute(tag: &str, name: &str) -> String {
    let value = tag.split_once(&format!("{name}=")).map(|(_, rest)| rest);
    let quoted = value.and_then(|value| {
        let quote = value
            .chars()
            .next()
            .filter(|quote| "'\"".contains(*quote))?;
        value[1..].split(quote).next()
    });
    quoted.unwrap_or_default().to_owned()
}

/// The text without its markup.
pub fn plain(text: &str) -> String {
    let texts = pieces(text).into_iter().map(|piece| match piece {
        Piece::Text(text) | Piece::Strong(text) | Piece::Link { text, .. } => text,
        Piece::Break => " ".to_owned(),
    });
    texts.collect()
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
    fn zero_is_singular_in_french() {
        let singular = |language| [0, 1, 2].map(|count| is_singular(language, count));
        assert_eq!(singular("fr"), [true, true, false]);
        assert_eq!(singular("de"), [false, true, false]);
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
        assert_eq!(plain("5 < 6"), "5 < 6");
        assert_eq!(
            pieces(
                "Press <strong>Save</strong><br>or <i>see</i> <a class='x' href='doc/help.php'>help</a>"
            ),
            [
                Piece::Text("Press ".into()),
                Piece::Strong("Save".into()),
                Piece::Break,
                Piece::Text("or ".into()),
                Piece::Text("see".into()),
                Piece::Text(" ".into()),
                Piece::Link {
                    address: "doc/help.php".into(),
                    text: "help".into(),
                },
            ]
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
