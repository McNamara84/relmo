//! Help for single fields, shown in a dialog, and the switch that hides it.
//!
//! The texts are parts of the guide, found by their id.

use dioxus::prelude::*;
use relmo_core::config::{ClientConfig, Part};

use crate::api::Failure;
use crate::browser;
use crate::form::Form;
use crate::guide::{Text, Translation, prepare};
use crate::i18n::I18n;
use crate::icons::{Glyph, Icon};
use crate::lists::Lists;
use crate::ui::{Assistant, BUTTON, BUTTON_PRIMARY, Busy, Dialog};

const STORAGE_KEY: &str = "help";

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
pub fn HelpDialog(config: ClientConfig) -> Element {
    let i18n = use_context::<I18n>();
    let help = use_context::<Help>();
    let mut assistant = use_context::<Assistant>();
    let mut current = help.question;
    // Stays when the dialog closes, so the guide is only loaded once.
    let mut guide = use_signal(|| None::<Result<Translation, Failure>>);
    let mut loaded_for = use_signal(String::new);
    let load = move || async move {
        let language = i18n.language();
        guide.set(None);
        loaded_for.set(language.clone());
        guide.set(Some(Text::Guide.fetch(&language).await));
    };
    use_effect(move || {
        let is_there =
            matches!(&*guide.peek(), Some(Ok(_))) && *loaded_for.peek() == i18n.language();
        if current.read().is_some() && !is_there {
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
                    Extract { section, guide: guide.clone(), config }
                },
            }
        }
    }
}

#[component]
fn Extract(section: &'static str, guide: Translation, config: ClientConfig) -> Element {
    let i18n = use_context::<I18n>();
    let lists = use_context::<Lists>();
    let form = use_context::<Form>();
    match extract(&guide.html, section, &config, &form.parts.read(), lists) {
        Some(html) => rsx! {
            div { class: "guide", lang: guide.language, dangerous_inner_html: html }
        },
        None => rsx! {
            p { {i18n.t("relmo.help.none")} }
        },
    }
}

/// The content of one element. Links to other sections open the whole guide.
fn extract(
    guide: &str,
    section: &str,
    config: &ClientConfig,
    parts: &[Part],
    lists: Lists,
) -> Option<String> {
    let page = prepare(guide, config, parts, lists)?;
    let html = page.get_element_by_id(section)?.inner_html();
    let html = html.replace("href=\"guide#", "target=\"_blank\" href=\"guide#");
    (!html.trim().is_empty()).then_some(html)
}
