//! Building blocks that all form sections share.

use dioxus::prelude::*;
use dioxus::web::WebEventExt;
use wasm_bindgen::JsCast;

use crate::browser;
use crate::i18n::I18n;
use crate::icons::{Glyph, Icon};

pub const BUTTON: &str = "button";
pub const BUTTON_PRIMARY: &str = "button button-primary";
pub const ICON_BUTTON: &str = "icon-button";

/// Things that happen after the page has been redrawn: moving the focus and
/// telling screen readers what changed.
#[derive(Clone, Copy, PartialEq)]
pub struct Assistant {
    focus: Signal<Option<String>>,
    message: Signal<String>,
}

impl Assistant {
    pub fn provide() -> Self {
        let mut focus = use_signal(|| None::<String>);
        let message = use_signal(String::new);
        use_effect(move || {
            let Some(id) = focus() else { return };
            if let Some(element) = browser::html_element(&id) {
                let _ = element.focus();
            }
            focus.set(None);
        });
        use_context_provider(|| Self { focus, message })
    }

    /// Moves the focus to an element that may only exist after redrawing.
    pub fn focus(&mut self, id: impl Into<String>) {
        self.focus.set(Some(id.into()));
    }

    pub fn announce(&mut self, message: String) {
        self.message.set(message);
    }

    pub fn message(&self) -> String {
        self.message.read().clone()
    }
}

/// An area of the form with its heading.
#[component]
pub fn Section(
    id: &'static str,
    title: String,
    meta: Option<Element>,
    children: Element,
) -> Element {
    rsx! {
        section { class: "section", "aria-labelledby": "{id}-title", id,
            header { class: "section-header",
                h2 { id: "{id}-title", class: "section-title", "{title}" }
                {meta}
            }
            div { class: "section-body", {children} }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Input {
    #[default]
    Text,
    Email,
    Url,
    /// Digits, sign and point. Phones have no matching keypad with a minus sign.
    Degrees,
}

/// A text field with label and message. The message appears once the field was left.
#[component]
pub fn TextField(
    id: String,
    label: String,
    value: String,
    oninput: EventHandler<String>,
    #[props(default)] kind: Input,
    #[props(default)] error: Option<String>,
    #[props(default)] required: bool,
    #[props(default)] placeholder: Option<String>,
    #[props(default)] autocomplete: Option<&'static str>,
) -> Element {
    let i18n = use_context::<I18n>();
    let mut left = use_signal(|| false);
    // The owner may reject or reformat what was typed. If its value stays the same,
    // only this makes the field show it again.
    let mut inputs = use_signal(|| 0_u32);
    let _ = inputs();
    let error = error.filter(|_| left());
    let (input_type, input_mode) = match kind {
        Input::Text | Input::Degrees => ("text", "text"),
        Input::Email => ("email", "email"),
        Input::Url => ("url", "url"),
    };
    let required_label = i18n.t("relmo.required");

    rsx! {
        div { class: "field",
            label { r#for: "{id}", class: "field-label",
                "{label}"
                if required {
                    span { class: "field-required", title: "{required_label}", "aria-hidden": "true", " *" }
                }
            }
            input {
                id: "{id}",
                class: "input",
                r#type: input_type,
                inputmode: input_mode,
                value: "{value}",
                placeholder,
                autocomplete: autocomplete.unwrap_or("off"),
                "aria-required": if required { "true" },
                "aria-invalid": if error.is_some() { "true" },
                "aria-describedby": if error.is_some() { "{id}-error" },
                oninput: move |event| {
                    oninput.call(event.value());
                    inputs += 1;
                },
                onblur: move |_| async move {
                    browser::pointer_released().await;
                    left.set(true);
                },
            }
            if let Some(error) = &error {
                p { id: "{id}-error", class: "field-error",
                    Glyph { icon: Icon::Warning, class: "size-4 mt-0.5" }
                    span { "{error}" }
                }
            }
        }
    }
}

/// A modal window on the browser's own `<dialog>`, which keeps the focus inside.
#[component]
pub fn Dialog(
    id: &'static str,
    title: String,
    onclose: EventHandler<()>,
    #[props(default)] class: &'static str,
    children: Element,
    footer: Element,
) -> Element {
    let i18n = use_context::<I18n>();
    rsx! {
        dialog {
            id,
            class: "dialog {class}",
            "aria-labelledby": "{id}-title",
            onmounted: move |event| {
                let element = event.as_web_event();
                if let Ok(dialog) = element.dyn_into::<web_sys::HtmlDialogElement>() {
                    let _ = dialog.show_modal();
                }
            },
            // Escape on a keyboard or "back" on a phone.
            oncancel: move |event| {
                event.prevent_default();
                onclose.call(());
            },
            header { class: "dialog-header",
                h2 { id: "{id}-title", class: "text-lg font-semibold", "{title}" }
                button {
                    r#type: "button",
                    class: ICON_BUTTON,
                    "aria-label": i18n.t("relmo.close"),
                    onclick: move |_| onclose.call(()),
                    Glyph { icon: Icon::Close }
                }
            }
            div { class: "dialog-body", {children} }
            footer { class: "dialog-footer", {footer} }
        }
    }
}
