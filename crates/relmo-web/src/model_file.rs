//! Fills in the characteristics of a model from the header of its file.

use dioxus::prelude::*;
use relmo_core::gravity::LARGEST_HEADER;

use crate::browser;
use crate::files::FileField;
use crate::form::Form;
use crate::i18n::I18n;
use crate::icons::{Glyph, Icon};
use crate::ui::{Assistant, BUTTON, BUTTON_PRIMARY, Dialog, TextArea};

const OPEN: &str = "model-file-open";

/// The button that opens the dialog, and the dialog.
#[component]
pub fn ModelFile() -> Element {
    let i18n = use_context::<I18n>();
    let mut assistant = use_context::<Assistant>();
    let mut is_open = use_signal(|| false);
    rsx! {
        button {
            id: OPEN,
            r#type: "button",
            class: BUTTON,
            "aria-haspopup": "dialog",
            onclick: move |_| is_open.set(true),
            Glyph { icon: Icon::Upload }
            {i18n.t("modals.gfcUpload.uploadButton")}
        }
        if is_open() {
            HeaderDialog {
                onclose: move |()| {
                    is_open.set(false);
                    assistant.focus(OPEN);
                },
            }
        }
    }
}

#[component]
fn HeaderDialog(onclose: EventHandler<()>) -> Element {
    let i18n = use_context::<I18n>();
    let mut form = use_context::<Form>();
    let mut assistant = use_context::<Assistant>();
    let mut file = use_signal(|| None::<web_sys::File>);
    let mut pasted = use_signal(String::new);
    let mut error = use_signal(|| None::<&str>);

    let fill = move || async move {
        let chosen = file.peek().clone();
        let text = match chosen {
            // The coefficients behind the header can have hundreds of megabytes.
            Some(file) => match file.slice_with_i32_and_i32(0, LARGEST_HEADER as i32) {
                Ok(start) => browser::text_of(&start).await,
                Err(_) => None,
            },
            None => Some(pasted.peek().clone()),
        };
        let Some(text) = text else {
            error.set(Some("modals.upload.errorReading"));
            return;
        };
        if text.trim().is_empty() {
            error.set(Some("modals.gfcUpload.errorNoInput"));
            return;
        }
        let mut was_filled = false;
        form.edit_model(|model| was_filled = model.fill_from_header(&text));
        if was_filled {
            assistant.notify(false, i18n.t("relmo.gravity.header.filled"));
            onclose.call(());
        } else {
            error.set(Some("relmo.gravity.header.nothing"));
        }
    };
    let choose = move |chosen: web_sys::File| {
        if chosen.name().to_lowercase().ends_with(".gfc") {
            file.set(Some(chosen));
            error.set(None);
        } else {
            file.set(None);
            error.set(Some("modals.gfcUpload.errorNoInput"));
        }
    };

    rsx! {
        Dialog {
            id: "model-file",
            title: i18n.t("modals.gfcUpload.modalTitle"),
            onclose,
            footer: rsx! {
                button { r#type: "button", class: BUTTON, onclick: move |_| onclose.call(()), {i18n.t("general.cancel")} }
                button { id: "model-file-fill", r#type: "button", class: BUTTON_PRIMARY, onclick: move |_| fill(),
                    {i18n.t("modals.gfcUpload.fillMetadata")}
                }
            },
            div { class: "flex flex-col gap-4",
                FileField {
                    id: "model-file-input",
                    label: i18n.t("modals.gfcUpload.dropZone"),
                    accept: ".gfc",
                    error: error().map(|key| i18n.t(key)),
                    onchoose: choose,
                    onremove: move |()| {
                        file.set(None);
                        error.set(None);
                    },
                }
                TextArea {
                    id: "model-file-header",
                    label: i18n.t("modals.gfcUpload.pasteHeaderLabel"),
                    value: pasted(),
                    placeholder: i18n.t("modals.gfcUpload.pasteHeaderPlaceholder"),
                    rows: 6,
                    oninput: move |text| {
                        pasted.set(text);
                        error.set(None);
                    },
                }
            }
        }
    }
}
