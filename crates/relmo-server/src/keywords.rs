//! Free keywords that somebody has already used. The form suggests them.

use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::storage;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Keyword {
    pub keyword: String,
    /// Whether a curator has checked it. Nobody but curators changes this in the file.
    pub curated: bool,
}

pub struct Keywords {
    file: PathBuf,
    writing: Mutex<()>,
}

impl Keywords {
    pub fn new(file: PathBuf) -> Self {
        Self {
            file,
            writing: Mutex::default(),
        }
    }

    /// All keywords in alphabetical order.
    pub fn all(&self) -> Vec<Keyword> {
        let content = match fs::read(&self.file) {
            Ok(content) => content,
            Err(_) => return Vec::new(),
        };
        let mut keywords: Vec<Keyword> = serde_json::from_slice(&content)
            .inspect_err(|error| tracing::error!("{}: {error}", self.file.display()))
            .unwrap_or_default();
        keywords.sort_by_cached_key(|keyword| keyword.keyword.to_lowercase());
        keywords
    }

    /// Remembers the keywords of a submission that are not known yet.
    pub fn add(&self, new: &[String]) {
        let _guard = self.writing.lock().expect("nothing panics here");
        let mut keywords = self.all();
        let known = keywords.len();
        if known == 0 && self.file.exists() {
            // Nobody can say what is in the file, so it is better left alone.
            return;
        }
        for keyword in new.iter().map(|keyword| keyword.trim()) {
            let is_known = |known: &Keyword| known.keyword.to_lowercase() == keyword.to_lowercase();
            if !keyword.is_empty() && !keywords.iter().any(is_known) {
                keywords.push(Keyword {
                    keyword: keyword.to_owned(),
                    curated: false,
                });
            }
        }
        if keywords.len() > known
            && let Err(error) = storage::write_json(&self.file, &keywords)
        {
            tracing::error!("cannot write {}: {error}", self.file.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_keywords_wait_for_a_curator() {
        let file = std::env::temp_dir().join(format!("relmo-{}.json", storage::random_id()));
        let keywords = Keywords::new(file.clone());
        let add = |new: &[&str]| {
            keywords.add(&new.iter().map(|&new| new.to_owned()).collect::<Vec<_>>());
        };
        add(&["Tide", "  ", "ice", "tide "]);
        let mut all = keywords.all();
        assert_eq!(
            all.iter()
                .map(|entry| entry.keyword.as_str())
                .collect::<Vec<_>>(),
            ["ice", "Tide"]
        );
        all[1].curated = true;
        storage::write_json(&file, &all).unwrap();
        add(&["TIDE"]);
        assert_eq!(keywords.all(), all);

        fs::write(&file, "broken").unwrap();
        add(&["new"]);
        assert_eq!(fs::read_to_string(&file).unwrap(), "broken");
        fs::remove_file(file).unwrap();
    }
}
