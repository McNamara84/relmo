//! The guide: which parts belong to this edition, and the page that shows all of it.

use std::rc::Rc;

use dioxus::prelude::*;
use relmo_core::config::{ClientConfig, Part, Variant};
use relmo_core::dataset::Dataset;
use relmo_core::vocabulary::{DescriptionType, KeywordThesaurus};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::wasm_bindgen;
use web_sys::{Document, DomParser, Element as Node, SupportedType};

use crate::api::{self, Answer};
use crate::browser;
use crate::descriptions;
use crate::i18n::I18n;
use crate::icons::{Glyph, Icon};
use crate::lists::{Lists, entries};
use crate::ui::{Assistant, BUTTON, Busy, ICON_BUTTON};

#[wasm_bindgen(module = "/js/guide.js")]
extern "C" {
    fn find(id: &str, query: &str) -> usize;
    #[wasm_bindgen(js_name = goTo)]
    fn go_to(index: usize);
}

/// The two texts that have a page of their own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Text {
    Guide,
    Privacy,
}

impl Text {
    /// The text for the last part of the address.
    pub fn of_view(view: &str) -> Option<Self> {
        match view {
            "guide" => Some(Self::Guide),
            "privacy" => Some(Self::Privacy),
            _ => None,
        }
    }

    /// The file in this language and the language that it is really in.
    fn file(self, language: &str) -> (&'static str, &'static str) {
        match (self, language) {
            (Self::Guide, "de") => ("help/guide.de.html", "de"),
            (Self::Guide, "fr") => ("help/guide.fr.html", "fr"),
            (Self::Guide, _) => ("help/guide.html", "en"),
            (Self::Privacy, "de") => ("help/privacy.de.html", "de"),
            (Self::Privacy, "fr") => ("help/privacy.fr.html", "fr"),
            (Self::Privacy, _) => ("help/privacy.html", "en"),
        }
    }

    pub async fn fetch(self, language: &str) -> Answer<Translation> {
        let (file, language) = self.file(language);
        Ok(Translation {
            language,
            html: api::fetch_text(file).await?.into(),
        })
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Guide => "buttons.elmoGuide",
            Self::Privacy => "buttons.PrivacyPolicy",
        }
    }

    fn view(self) -> &'static str {
        match self {
            Self::Guide => "guide",
            Self::Privacy => "privacy",
        }
    }
}

/// A text in one of its languages.
#[derive(Clone, Debug, PartialEq)]
pub struct Translation {
    pub language: &'static str,
    pub html: Rc<str>,
}

/// Reads a text, leaves out what the form does not have and fills in the lists of ERNIE.
pub fn prepare(
    html: &str,
    config: &ClientConfig,
    parts: &[Part],
    lists: Lists,
) -> Option<Document> {
    let page = DomParser::new()
        .ok()?
        .parse_from_string(html, SupportedType::TextHtml)
        .ok()?;
    for part in all(&page, "[data-only]") {
        let is_ours = match part.get_attribute("data-only").as_deref() {
            Some("gem") => config.variant == Variant::Gem,
            Some("not-gem") => config.variant != Variant::Gem,
            Some("msl") => config.variant == Variant::Msl,
            Some("institution-contact") => config.institutions_as_contact,
            Some(name) => Part::parse(name).is_none_or(|part| parts.contains(&part)),
            None => true,
        };
        if !is_ours {
            part.remove();
        }
    }
    let thesauri = entries(lists.thesauri);
    for part in all(&page, "[data-thesaurus]") {
        let thesaurus = match part.get_attribute("data-thesaurus").as_deref() {
            Some("science_keywords") => KeywordThesaurus::Science,
            Some("platforms") => KeywordThesaurus::Platforms,
            Some("instruments") => KeywordThesaurus::Instruments,
            Some("chronostratigraphy") => KeywordThesaurus::Chronostratigraphy,
            Some("gemet") => KeywordThesaurus::Gemet,
            _ => continue,
        };
        // Before the list is there, it is better to show too much.
        let is_missing =
            !thesauri.is_empty() && !thesauri.iter().any(|row| row.thesaurus == thesaurus);
        if is_missing || config.variant.hides(thesaurus) {
            part.remove();
        }
    }
    let descriptions = descriptions::offered(config.variant, lists);
    for part in all(&page, "[data-description-slug]") {
        let slug = part.get_attribute("data-description-slug");
        let kind = slug.and_then(|slug| DescriptionType::parse(&slug));
        if !descriptions.is_empty() && !kind.is_some_and(|kind| descriptions.contains(&kind)) {
            part.remove();
        }
    }
    for place in all(&page, "[data-list]") {
        let rows: Vec<(String, String)> = match place.get_attribute("data-list").as_deref() {
            Some("resource-types") => (entries(lists.resource_types).iter())
                .map(|row| (row.kind.label(), row.description.clone()))
                .collect(),
            Some("relations") => (entries(lists.relations).iter())
                .map(|row| (row.kind.label(), row.description.clone()))
                .collect(),
            Some("identifier-types") => (entries(lists.identifier_types).iter())
                .map(|row| (row.kind.as_str().to_owned(), row.description.clone()))
                .collect(),
            _ => continue,
        };
        define(&page, &place, rows);
    }
    Some(page)
}

fn all(page: &Document, selector: &str) -> Vec<Node> {
    let Ok(found) = page.query_selector_all(selector) else {
        return Vec::new();
    };
    (0..found.length())
        .filter_map(|index| found.get(index)?.dyn_into().ok())
        .collect()
}

/// Writes names with their definitions as text, because ERNIE may send any character.
fn define(page: &Document, place: &Node, rows: Vec<(String, String)>) {
    let add = |parent: &Node, name: &str, text: &str| {
        let element = page.create_element(name).ok()?;
        element.set_text_content(Some(text));
        parent.append_child(&element).ok()?;
        Some(element)
    };
    let Some(list) = add(place, "dl", "") else {
        return;
    };
    // ERNIE only has them in English.
    let _ = list.set_attribute("lang", "en");
    for (name, description) in rows {
        add(&list, "dt", &name);
        add(
            &list,
            "dd",
            if description.is_empty() {
                "–"
            } else {
                &description
            },
        );
    }
}

/// The ids and names of the main sections.
fn contents(page: &Document) -> Vec<(String, String)> {
    all(page, "h2")
        .into_iter()
        .filter_map(|heading| {
            let section = heading.closest("[id]").ok()??;
            Some((section.id(), heading.text_content()?.trim().to_owned()))
        })
        .collect()
}

#[component]
pub fn TextPage(text: Text, config: ClientConfig) -> Element {
    let i18n = use_context::<I18n>();
    let lists = use_context::<Lists>();
    let mut loaded = use_resource(move || async move { text.fetch(&i18n.language()).await });
    let instance_title = config.instance_title.clone();
    let is_wide = use_hook(|| browser::matches("(min-width: 60rem)"));
    use_effect(move || {
        let title = i18n.t(text.title());
        browser::document().set_title(&format!("{title} – {instance_title}"));
    });
    let page = use_memo(move || {
        let loaded = loaded.read();
        let Ok(Translation { language, html }) = loaded.as_ref()? else {
            return None;
        };
        let parts = Part::needed(config.variant, &Dataset::default());
        let page = prepare(html, &config, &parts, lists)?;
        let body = page.body()?.inner_html();
        Some((*language, contents(&page), body))
    });
    // The browser looked for the place in the address before the text was there.
    use_effect(move || {
        if page.read().is_some() {
            let place = browser::window().location().hash().unwrap_or_default();
            if let Some(element) = browser::element(place.trim_start_matches('#')) {
                element.scroll_into_view();
            }
        }
    });

    rsx! {
        main { id: "form", class: "page-width page-main", tabindex: "-1",
            match (&*page.read(), &*loaded.read()) {
                (Some((language, contents, body)), _) => rsx! {
                    div { class: "guide-page",
                        nav { class: "guide-contents", "aria-label": i18n.t("relmo.guide.contents"),
                            if text == Text::Guide {
                                // The places that it found are gone with the old text.
                                Search { key: "{language}" }
                            }
                            details { open: is_wide,
                                summary { {i18n.t("relmo.guide.contents")} }
                                ul { lang: *language,
                                    for (id , name) in contents {
                                        li { key: "{id}",
                                            a { class: "link", href: "{text.view()}#{id}", "{name}" }
                                        }
                                    }
                                }
                            }
                        }
                        div {
                            if text == Text::Privacy && *language != "en" {
                                p { class: "notice mb-4", {i18n.t("relmo.guide.translation")} }
                            }
                            article { id: "guide", class: "guide section guide-text", lang: *language, dangerous_inner_html: "{body}" }
                        }
                    }
                },
                (None, Some(Err(_))) => rsx! {
                    div { class: "notice notice-danger", role: "alert",
                        p { {i18n.t("relmo.help.failed")} }
                        button { r#type: "button", class: "{BUTTON} mt-3", onclick: move |_| loaded.restart(), {i18n.t("relmo.tree.retry")} }
                    }
                },
                _ => rsx! {
                    Busy { text: i18n.t("relmo.loading") }
                },
            }
        }
    }
}

/// Searches the guide on this page.
#[component]
fn Search() -> Element {
    let i18n = use_context::<I18n>();
    let mut assistant = use_context::<Assistant>();
    let mut count = use_signal(|| None::<usize>);
    let mut current = use_signal(|| None::<usize>);
    let mut step = move |by: isize| {
        let Some(count) = count().filter(|count| *count > 0) else {
            return;
        };
        let next = match current() {
            None => 0,
            Some(current) => (current + count).wrapping_add_signed(by) % count,
        };
        current.set(Some(next));
        go_to(next);
        let position = i18n.fill(
            "relmo.guide.position",
            &[
                ("position", &(next + 1).to_string()),
                ("count", &count.to_string()),
            ],
        );
        assistant.announce(position);
    };
    rsx! {
        div { role: "search",
            label { r#for: "guide-search", class: "field-label", {i18n.t("relmo.guide.search")} }
            div { class: "flex",
                input {
                    id: "guide-search",
                    class: "input flex-1",
                    r#type: "search",
                    autocomplete: "off",
                    oninput: move |event| {
                        let query = event.value();
                        current.set(None);
                        count.set((query.trim().len() > 1).then(|| find("guide", &query)));
                    },
                    onkeydown: move |event| {
                        if event.key() == Key::Enter {
                            event.prevent_default();
                            step(if event.modifiers().shift() { -1 } else { 1 });
                        }
                    },
                }
                if count().is_some_and(|count| count > 0) {
                    button {
                        r#type: "button",
                        class: ICON_BUTTON,
                        "aria-label": i18n.t("relmo.guide.previous"),
                        title: i18n.t("relmo.guide.previous"),
                        onclick: move |_| step(-1),
                        Glyph { icon: Icon::ArrowUp }
                    }
                    button {
                        r#type: "button",
                        class: ICON_BUTTON,
                        "aria-label": i18n.t("relmo.guide.next"),
                        title: i18n.t("relmo.guide.next"),
                        onclick: move |_| step(1),
                        Glyph { icon: Icon::ArrowDown }
                    }
                }
            }
            p { class: "field-hint", role: "status",
                match (count(), current()) {
                    (None, _) => String::new(),
                    (Some(0), _) => i18n.t("relmo.guide.nothing"),
                    (Some(count), None) => i18n.fill("relmo.guide.found", &[("count", &count.to_string())]),
                    (Some(count), Some(current)) => i18n.fill(
                        "relmo.guide.position",
                        &[("position", &(current + 1).to_string()), ("count", &count.to_string())],
                    ),
                }
            }
        }
    }
}
