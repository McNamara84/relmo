//! Choosing a file by click, with the keyboard or by dropping it.

use dioxus::prelude::*;
use dioxus::web::WebEventExt;
use wasm_bindgen::JsCast;

use crate::browser;
use crate::i18n::I18n;
use crate::icons::{Glyph, Icon};
use crate::ui::described_by;

#[component]
pub fn FileField(
    id: &'static str,
    label: String,
    accept: &'static str,
    #[props(default)] error: Option<String>,
    onchoose: EventHandler<web_sys::File>,
) -> Element {
    let i18n = use_context::<I18n>();
    let mut is_above = use_signal(|| false);
    let mut name = use_signal(String::new);
    let mut choose = move |files: Option<web_sys::FileList>| {
        if let Some(file) = files.and_then(|files| files.get(0)) {
            name.set(file.name());
            onchoose.call(file);
        }
    };
    rsx! {
        div { class: "field",
            label {
                class: "dropzone",
                "data-above": "{is_above}",
                r#for: id,
                ondragover: move |event| {
                    event.prevent_default();
                    is_above.set(true);
                },
                ondragleave: move |_| is_above.set(false),
                ondrop: move |event| {
                    event.prevent_default();
                    is_above.set(false);
                    let data = event.as_web_event().data_transfer();
                    choose(data.and_then(|data| data.files()));
                },
                Glyph { icon: Icon::Upload, class: "size-6" }
                span { class: "font-semibold", "{label}" }
                span { class: "text-sm text-muted",
                    if name.read().is_empty() {
                        {i18n.t("relmo.file.hint")}
                    } else {
                        "{name}"
                    }
                }
                input {
                    id,
                    class: "sr-only",
                    r#type: "file",
                    accept,
                    "aria-invalid": if error.is_some() { "true" },
                    "aria-describedby": described_by(id, error.is_some(), false),
                    onchange: move |_| {
                        let input = browser::element(id);
                        let input = input.and_then(|it| it.dyn_into::<web_sys::HtmlInputElement>().ok());
                        let Some(input) = input else { return };
                        choose(input.files());
                        // Otherwise the same file could not be chosen again.
                        input.set_value("");
                    },
                }
            }
            if let Some(error) = &error {
                p { id: "{id}-error", class: "field-error", role: "alert",
                    Glyph { icon: Icon::Warning, class: "size-4 mt-0.5" }
                    span { "{error}" }
                }
            }
        }
    }
}
