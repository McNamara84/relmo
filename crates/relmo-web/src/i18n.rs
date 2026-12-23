//! Translations in the user interface.

use dioxus::prelude::*;
use relmo_core::i18n::{self, Catalog, FALLBACK};

use crate::{api, browser};

const STORAGE_KEY: &str = "language";

/// Handle to the current language. Reading a text redraws the component when the
/// language changes.
#[derive(Clone, Copy, PartialEq)]
pub struct I18n {
    /// `None` follows the browser.
    choice: Signal<Option<String>>,
    texts: Signal<Texts>,
}

#[derive(Clone, Default, PartialEq)]
struct Texts {
    language: String,
    catalog: Catalog,
    fallback: Catalog,
}

impl I18n {
    /// Sets up the context and loads the files. Call once, in the root component.
    pub fn provide(available: Vec<String>) -> (Self, Resource<Result<(), String>>) {
        let choice = use_signal(|| browser::load(STORAGE_KEY).filter(|it| available.contains(it)));
        let mut texts = use_signal(Texts::default);
        let i18n = use_context_provider(|| Self { choice, texts });

        let loading = use_resource(move || {
            let language = choice().unwrap_or_else(|| {
                let preferred = browser::languages();
                i18n::negotiate(preferred.iter().map(String::as_str), &available)
            });
            async move {
                let catalog = fetch(&language).await?;
                let fallback = match language == FALLBACK {
                    true => Catalog::default(),
                    // A missing fallback only matters where a text is missing.
                    false => fetch(FALLBACK).await.unwrap_or_default(),
                };
                if let Some(root) = browser::document().document_element() {
                    let _ = root.set_attribute("lang", &language);
                }
                texts.set(Texts {
                    language,
                    catalog,
                    fallback,
                });
                Ok(())
            }
        });
        (i18n, loading)
    }

    pub fn is_ready(&self) -> bool {
        !self.texts.read().language.is_empty()
    }

    pub fn language(&self) -> String {
        self.texts.read().language.clone()
    }

    pub fn choice(&self) -> Option<String> {
        self.choice.read().clone()
    }

    pub fn choose(&mut self, language: Option<String>) {
        browser::store(STORAGE_KEY, language.as_deref());
        self.choice.set(language);
    }

    /// The text for a key such as `authors.addPerson`, without markup.
    pub fn t(&self, key: &str) -> String {
        i18n::plain(&self.rich(key))
    }

    /// The text with its markup, for `Rich`.
    pub fn rich(&self, key: &str) -> String {
        let texts = self.texts.read();
        let text = texts.catalog.get(key).or_else(|| texts.fallback.get(key));
        text.unwrap_or(key).to_owned()
    }

    /// Whether the language files know this key.
    pub fn has(&self, key: &str) -> bool {
        self.texts.read().fallback.get(key).is_some()
            || self.texts.read().catalog.get(key).is_some()
    }

    /// A number and what it counts, for example `2 entries`.
    pub fn count(&self, count: usize, singular: &str, plural: &str) -> String {
        let is_singular = i18n::is_singular(&self.texts.read().language, count);
        format!(
            "{count} {}",
            self.t(if is_singular { singular } else { plural })
        )
    }

    /// Like [`Self::t`], with values for `{placeholders}`.
    pub fn fill(&self, key: &str, values: &[(&str, &str)]) -> String {
        i18n::fill(&self.t(key), values)
    }
}

async fn fetch(language: &str) -> Result<Catalog, String> {
    let text = api::fetch_text(&format!("lang/{language}.json"))
        .await
        .map_err(|error| error.to_string())?;
    Catalog::parse(&text).map_err(|error| error.to_string())
}

/// The name of a language in that language.
pub fn language_name(code: &str) -> String {
    match code {
        "de" => "Deutsch".to_owned(),
        "en" => "English".to_owned(),
        "fr" => "Français".to_owned(),
        other => other.to_uppercase(),
    }
}
