//! The bar at the bottom: clearing, loading, saving and submitting the dataset.

use dioxus::prelude::*;
use relmo_core::config::{ClientConfig, Variant};
use relmo_core::dataset::Laboratory;
use relmo_core::export::{self, Context};
use relmo_core::import::{self, Import, ImportError, LeftOut};
use relmo_core::submission::{Event, EventKind};

use crate::drafts::{DraftNews, DraftStatus, Drafts};
use crate::feedback::FeedbackDialog;
use crate::files::FileField;
use crate::form::Form;
use crate::i18n::I18n;
use crate::icons::{Glyph, Icon};
use crate::laboratories::KnownLaboratories;
use crate::left_out::LeftOutList;
use crate::submit::SubmitButton;
use crate::ui::{
    Assistant, BUTTON, BUTTON_DANGER, BUTTON_PRIMARY, Busy, Dialog, ExternalLink, Popup, TextField,
};
use crate::{api, browser, doi};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Format {
    Xml,
    JsonLd,
}

impl Format {
    fn extension(self) -> &'static str {
        match self {
            Self::Xml => "xml",
            Self::JsonLd => "jsonld",
        }
    }

    fn media_type(self) -> &'static str {
        match self {
            Self::Xml => "application/xml",
            Self::JsonLd => "application/ld+json",
        }
    }

    fn button(self) -> &'static str {
        match self {
            Self::Xml => "action-save-xml",
            Self::JsonLd => "action-save-jsonld",
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Open {
    Nothing,
    Clear,
    Load,
    Save(Format),
    Feedback,
}

#[component]
pub fn ActionBar(config: ClientConfig) -> Element {
    let i18n = use_context::<I18n>();
    let mut form = use_context::<Form>();
    let drafts = use_context::<Drafts>();
    let mut assistant = use_context::<Assistant>();
    let mut open = use_signal(|| Open::Nothing);
    let mut more_open = use_signal(|| false);
    let mut show = move |dialog| {
        more_open.set(false);
        open.set(dialog);
    };
    let mut close = move |button: &'static str| {
        open.set(Open::Nothing);
        // On phones, most buttons are in the menu, which is closed by now.
        let is_there = browser::is_visible(button);
        assistant.focus(if is_there { button } else { "action-more" });
    };
    let mut ask_for_name = move |format| {
        more_open.set(false);
        if !form.has_open_input(i18n, assistant) {
            open.set(Open::Save(format));
        }
    };

    let more = i18n.t("relmo.more");

    rsx! {
        div { class: "action-bar", role: "region", "aria-label": i18n.t("relmo.actions"),
            div { class: "page-width action-bar-content",
                DraftNews {}
                SubmitButton { config: config.clone() }
                button {
                    id: Format::Xml.button(),
                    r#type: "button",
                    class: BUTTON,
                    title: i18n.t("buttons.saveAsTooltip"),
                    "aria-label": i18n.t("buttons.saveAs"),
                    "aria-haspopup": "dialog",
                    onclick: move |_| ask_for_name(Format::Xml),
                    Glyph { icon: Icon::Save }
                    span { class: "md:hidden", {i18n.t("modals.save.save")} }
                    span { class: "max-md:hidden", {i18n.t("buttons.saveAs")} }
                }
                // On phones, the rest is in a menu. Everywhere else, it is in the same row.
                Popup {
                    id: "action-more",
                    class: "action-more",
                    button_class: "button action-more-button",
                    open: more_open,
                    button: rsx! {
                        "{more}"
                        Glyph { icon: Icon::ChevronUp }
                    },
                    div { id: "action-more-list", class: "action-more-list", "data-open": "{more_open}",
                        button {
                            id: Format::JsonLd.button(),
                            r#type: "button",
                            class: BUTTON,
                            title: i18n.t("buttons.saveAsJsonLdTooltip"),
                            "aria-haspopup": "dialog",
                            onclick: move |_| ask_for_name(Format::JsonLd),
                            Glyph { icon: Icon::Save }
                            {i18n.t("buttons.saveAsJsonLd")}
                        }
                        button {
                            id: "action-load",
                            r#type: "button",
                            class: BUTTON,
                            title: i18n.t("buttons.loadTooltip"),
                            "aria-haspopup": "dialog",
                            onclick: move |_| show(Open::Load),
                            Glyph { icon: Icon::Upload }
                            {i18n.t("buttons.load")}
                        }
                        button {
                            id: "action-feedback",
                            r#type: "button",
                            class: BUTTON,
                            title: i18n.t("modals.feedback.buttonTooltip"),
                            "aria-haspopup": "dialog",
                            onclick: move |_| show(Open::Feedback),
                            Glyph { icon: Icon::Feedback }
                            {i18n.t("modals.feedback.button")}
                        }
                        div { class: "action-end",
                            DraftStatus {}
                            // It deletes everything, so it is far away from the others.
                            button {
                                id: "action-clear",
                                r#type: "button",
                                class: BUTTON_DANGER,
                                title: i18n.t("buttons.clearTooltip"),
                                "aria-haspopup": "dialog",
                                onclick: move |_| show(Open::Clear),
                                Glyph { icon: Icon::Eraser }
                                {i18n.t("buttons.clear")}
                            }
                        }
                    }
                }
            }
        }
        match open() {
            Open::Nothing => rsx! {},
            Open::Clear => rsx! {
                ClearDialog {
                    onclose: move |()| close("action-clear"),
                    onclear: move |()| {
                        form.clear();
                        drafts.delete();
                        close("form");
                        browser::scroll_to_top();
                    },
                }
            },
            Open::Load => rsx! {
                LoadDialog { config, onclose: move |button: &'static str| close(button) }
            },
            Open::Save(format) => rsx! {
                SaveDialog {
                    format,
                    onclose: move |()| close(format.button()),
                    onsave: move |name: String| {
                        close(format.button());
                        spawn(save(form, drafts, i18n, assistant, format, name));
                    },
                }
            },
            Open::Feedback => rsx! {
                FeedbackDialog { onclose: move |()| close("action-feedback") }
            },
        }
    }
}

#[component]
fn ClearDialog(onclose: EventHandler<()>, onclear: EventHandler<()>) -> Element {
    let i18n = use_context::<I18n>();
    rsx! {
        Dialog {
            id: "clear",
            title: i18n.t("confirmations.clear.title"),
            onclose,
            footer: rsx! {
                button { r#type: "button", class: BUTTON, onclick: move |_| onclose.call(()), {i18n.t("confirmations.clear.cancel")} }
                button { r#type: "button", class: BUTTON_DANGER, onclick: move |_| onclear.call(()), {i18n.t("confirmations.clear.confirm")} }
            },
            p { {i18n.t("confirmations.clear.message")} }
        }
    }
}

/* ------------------------------------------------------------------ Saving ---- */

#[component]
fn SaveDialog(format: Format, onclose: EventHandler<()>, onsave: EventHandler<String>) -> Element {
    let i18n = use_context::<I18n>();
    let form = use_context::<Form>();
    let mut name = use_signal(|| format!("dataset_{}", browser::timestamp()));
    let mut is_missing = use_signal(|| false);
    use_effect(|| browser::select("save-name"));

    let save = move || {
        let name = name.peek().trim().to_owned();
        if name.is_empty() {
            is_missing.set(true);
            browser::select("save-name");
        } else {
            onsave.call(name);
        }
    };
    let title = match format {
        Format::Xml => "modals.save.saveAs",
        Format::JsonLd => "modals.save.saveAsJsonLd",
    };
    rsx! {
        Dialog {
            id: "save",
            title: i18n.t(title),
            onclose,
            footer: rsx! {
                button { r#type: "button", class: BUTTON, onclick: move |_| onclose.call(()), {i18n.t("general.cancel")} }
                button {
                    r#type: "button",
                    class: BUTTON_PRIMARY,
                    onclick: {
                        let mut save = save;
                        move |_| save()
                    },
                    {i18n.t("modals.save.save")}
                }
            },
            if format == Format::JsonLd && form.variant == Variant::Gem {
                p { class: "notice notice-warning mb-4", {i18n.t("relmo.gravity.jsonLdHint")} }
            }
            TextField {
                id: "save-name",
                label: i18n.t("modals.save.filename"),
                value: name(),
                hint: format!(".{}", format.extension()),
                error: is_missing().then(|| i18n.t("alerts.filenameError")),
                oninput: move |text| {
                    name.set(text);
                    is_missing.set(false);
                },
                onenter: {
                    let mut save = save;
                    move |()| save()
                },
            }
        }
    }
}

/// Writes the file. As in ELMO, nothing has to be complete for that.
async fn save(
    form: Form,
    drafts: Drafts,
    i18n: I18n,
    mut assistant: Assistant,
    format: Format,
    name: String,
) {
    drafts.flush().await;
    let context = match api::start().await {
        Ok(start) => start.export,
        // While the server is away, a file is all the more important.
        Err(_) => Context::new(browser::today()),
    };
    let dataset = form.dataset();
    let (text, message) = match format {
        Format::Xml if dataset.gravity.is_some() => {
            (export::icgem(&dataset, &context), "alerts.savingSuccess")
        }
        Format::Xml => (export::envelope(&dataset, &context), "alerts.savingSuccess"),
        Format::JsonLd => (
            export::jsonld(&dataset, &context),
            "alerts.savingSuccessJsonLd",
        ),
    };
    let extension = format!(".{}", format.extension());
    let name = name.strip_suffix(&extension).unwrap_or(&name);
    browser::download(&format!("{name}{extension}"), format.media_type(), &text);
    drafts.mark_file();
    let heading = i18n.t("alerts.savingSuccessHeading");
    assistant.notify(false, format!("{heading} {}", i18n.t(message)));
    api::log(Event {
        kind: EventKind::Save,
        status: format.extension().to_owned(),
        seconds: Some(browser::seconds_since_start()),
    })
    .await;
}

/* ----------------------------------------------------------------- Loading ---- */

#[derive(Clone, Debug, PartialEq)]
enum Loading {
    Waiting,
    Running,
    Failed(String),
    /// The form is filled, but it has no fields for some details of the file.
    LeftOut(Vec<LeftOut>, Vec<Laboratory>),
    /// The file belongs to another edition of the form.
    GravityModel,
}

/// `onclose` gets the id of the element that comes next.
#[component]
fn LoadDialog(config: ClientConfig, onclose: EventHandler<&'static str>) -> Element {
    let i18n = use_context::<I18n>();
    let mut form = use_context::<Form>();
    let mut assistant = use_context::<Assistant>();
    let known = use_context::<KnownLaboratories>();
    let mut state = use_signal(|| Loading::Waiting);
    let cancel = move || onclose.call("action-load");
    let is_gem = config.variant == Variant::Gem;

    let mut fail = move |key: &str| state.set(Loading::Failed(i18n.t(key)));
    let load = move |file: web_sys::File| async move {
        let name = file.name();
        let endings = [".xml", ".jsonld", ".json"];
        if !endings.iter().any(|it| name.to_lowercase().ends_with(it)) {
            fail("modals.upload.invalidFileType");
            return;
        }
        state.set(Loading::Running);
        let Some(text) = browser::text_of(&file).await else {
            fail("modals.upload.errorReading");
            return;
        };
        match import::read(&text) {
            Ok(import) if import.dataset.gravity.is_some() && !is_gem => {
                state.set(Loading::GravityModel);
            }
            Ok(import) => {
                let Import { dataset, left_out } = if is_gem {
                    import.for_gravity_models()
                } else {
                    import
                };
                let laboratories = dataset.laboratories.clone();
                known.load_for(&laboratories).await;
                form.fill(dataset);
                let success = i18n.t("modals.upload.successToast");
                assistant.notify(false, format!("{name} {success}"));
                if left_out.is_empty() && !known.has_doubts(&laboratories) {
                    onclose.call("form");
                } else {
                    state.set(Loading::LeftOut(left_out, laboratories));
                }
                browser::scroll_to_top();
                // This dialog and everything that it started are gone by then.
                dioxus::core::spawn_forever(async move {
                    doi::check(form).await;
                });
            }
            Err(error) => {
                state.set(Loading::Failed(match error {
                    ImportError::NoMetadata => i18n.t("relmo.load.noMetadata"),
                    ImportError::Syntax { line, column } => i18n.fill(
                        "relmo.load.damaged",
                        &[("line", &line.to_string()), ("column", &column.to_string())],
                    ),
                }));
            }
        }
    };
    if let Loading::LeftOut(left_out, laboratories) = state() {
        return rsx! {
            Dialog {
                id: "load-left-out",
                title: i18n.t("relmo.leftOut.title"),
                onclose: move |()| onclose.call("form"),
                footer: rsx! {
                    button { r#type: "button", class: BUTTON_PRIMARY, onclick: move |_| onclose.call("form"), {i18n.t("relmo.leftOut.close")} }
                },
                LeftOutList { left_out, laboratories }
            }
        };
    }
    if *state.read() == Loading::GravityModel {
        return rsx! {
            Dialog {
                id: "gravity-model",
                title: i18n.t("modals.icgemWrongApp.title"),
                onclose: move |()| cancel(),
                footer: rsx! {
                    button { r#type: "button", class: BUTTON_PRIMARY, onclick: move |_| cancel(), {i18n.t("modals.icgemWrongApp.close")} }
                },
                p { class: "whitespace-pre-line", {i18n.t("modals.icgemWrongApp.body")} }
                if let Some(address) = config.gem_url {
                    p { class: "mt-4",
                        ExternalLink { address, text: i18n.t("modals.icgemWrongApp.open"), i18n }
                    }
                }
            }
        };
    }
    rsx! {
        Dialog {
            id: "load",
            title: i18n.t("modals.upload.modalTitle"),
            onclose: move |()| cancel(),
            footer: rsx! {
                button { r#type: "button", class: BUTTON, onclick: move |_| cancel(), {i18n.t("general.cancel")} }
            },
            FileField {
                id: "load-file",
                label: i18n.t("modals.upload.title"),
                accept: ".xml,.jsonld,.json",
                error: match state() {
                    Loading::Failed(text) => Some(text),
                    _ => None,
                },
                onchoose: load,
            }
            if *state.read() == Loading::Running {
                div { class: "mt-3",
                    Busy { text: i18n.t("modals.upload.loading") }
                }
            }
        }
    }
}
