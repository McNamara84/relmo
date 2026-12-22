//! Help for single fields, shown in a dialog, and the switch that hides it.
//!
//! The texts are parts of the guide, found by their id.

use std::rc::Rc;

use dioxus::prelude::*;
use web_sys::{DomParser, SupportedType};

use crate::api::{self, Failure};
use crate::browser;
use crate::i18n::I18n;
use crate::icons::{Glyph, Icon};
use crate::lists::{Lists, entries};
use crate::ui::{Assistant, BUTTON, BUTTON_PRIMARY, Busy, Dialog};

const GUIDE: &str = "help/guide.html";
const STORAGE_KEY: &str = "help";
/// The section whose definitions come from ERNIE.
const RESOURCE_TYPES: &str = "help-resourceinformation-resourcetype";

/// A part of the guide that somebody asked for.
#[derive(Clone, Debug, PartialEq)]
struct Question {
    section: &'static str,
    about: String,
    /// The button that gets the focus back.
    asked_by: String,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Help {
    is_on: Signal<bool>,
    question: Signal<Option<Question>>,
}

impl Help {
    pub fn provide() -> Self {
        let is_on = use_signal(|| browser::load(STORAGE_KEY).as_deref() != Some("off"));
        let question = use_signal(|| None);
        use_context_provider(|| Self { is_on, question })
    }

    pub fn is_on(self) -> bool {
        (self.is_on)()
    }

    pub fn switch(mut self, is_on: bool) {
        browser::store(STORAGE_KEY, (!is_on).then_some("off"));
        self.is_on.set(is_on);
    }
}

#[component]
pub fn HelpButton(section: &'static str, about: String) -> Element {
    let i18n = use_context::<I18n>();
    let help = use_context::<Help>();
    let mut question = help.question;
    // The same section can belong to the fields of several people.
    let id = use_hook(|| {
        static LAST: GlobalSignal<u32> = Signal::global(|| 0);
        *LAST.write() += 1;
        format!("help-button-{}", LAST.peek())
    });
    if !help.is_on() {
        return rsx! {};
    }
    let label = format!("{}: {about}", i18n.t("header.help"));
    rsx! {
        button {
            id: "{id}",
            r#type: "button",
            class: "help-button",
            "aria-label": "{label}",
            title: "{label}",
            "aria-haspopup": "dialog",
            onclick: move |_| {
                question.set(Some(Question {
                    section,
                    about: about.clone(),
                    asked_by: id.clone(),
                }));
            },
            Glyph { icon: Icon::Help, class: "size-4" }
        }
    }
}

/// The dialog for all help buttons.
#[component]
pub fn HelpDialog() -> Element {
    let i18n = use_context::<I18n>();
    let help = use_context::<Help>();
    let mut assistant = use_context::<Assistant>();
    let mut current = help.question;
    // Stays when the dialog closes, so the guide is only loaded once.
    let mut guide = use_signal(|| None::<Result<Rc<str>, Failure>>);
    let load = move || async move {
        guide.set(None);
        let loaded = api::fetch_text(GUIDE).await.map(Rc::from);
        guide.set(Some(loaded));
    };
    use_effect(move || {
        let is_missing = !matches!(&*guide.peek(), Some(Ok(_)));
        if current.read().is_some() && is_missing {
            spawn(load());
        }
    });

    let Some(Question {
        section,
        about,
        asked_by,
    }) = current()
    else {
        return rsx! {};
    };
    let mut close = move || {
        current.set(None);
        assistant.focus(asked_by.clone());
    };
    rsx! {
        Dialog {
            id: "help",
            title: format!("{}: {about}", i18n.t("header.help")),
            onclose: {
                let mut close = close.clone();
                move |()| close()
            },
            footer: rsx! {
                button { r#type: "button", class: BUTTON_PRIMARY, onclick: move |_| close(), {i18n.t("relmo.close")} }
            },
            match &*guide.read() {
                None => rsx! {
                    Busy { text: i18n.t("relmo.loading") }
                },
                Some(Err(_)) => rsx! {
                    div { class: "notice notice-danger", role: "alert",
                        p { {i18n.t("relmo.help.failed")} }
                        button { r#type: "button", class: "{BUTTON} mt-3", onclick: move |_| load(), {i18n.t("relmo.tree.retry")} }
                    }
                },
                Some(Ok(guide)) => rsx! {
                    Extract { section, guide: guide.to_string() }
                },
            }
        }
    }
}

#[component]
fn Extract(section: &'static str, guide: String) -> Element {
    let i18n = use_context::<I18n>();
    let lists = use_context::<Lists>();
    if section == RESOURCE_TYPES {
        return rsx! {
            dl { class: "guide", lang: "en",
                for row in entries(lists.resource_types).iter() {
                    dt { "{row.kind.label()}" }
                    dd { "{row.description}" }
                }
            }
        };
    }
    match extract(&guide, section) {
        Some(html) => rsx! {
            div { class: "guide", lang: "en", dangerous_inner_html: html }
        },
        None => rsx! {
            p { {i18n.t("relmo.help.none")} }
        },
    }
}

/// The content of one element. Links to other sections open the whole guide.
fn extract(guide: &str, section: &str) -> Option<String> {
    let parser = DomParser::new().ok()?;
    let page = parser
        .parse_from_string(guide, SupportedType::TextHtml)
        .ok()?;
    let html = page.get_element_by_id(section)?.inner_html();
    let html = html.replace("href=\"guide#", "target=\"_blank\" href=\"guide#");
    (!html.trim().is_empty()).then_some(html)
}
