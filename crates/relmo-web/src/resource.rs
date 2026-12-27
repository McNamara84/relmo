//! Resource information: the DOI to start from, general facts and the titles.

use dioxus::prelude::*;
use relmo_core::config::Variant;
use relmo_core::dataset::{Dataset, Party, Title};
use relmo_core::identifier::bare_doi;
use relmo_core::import::{self, Import};
use relmo_core::validation::{self, Mistake};
use relmo_core::vocabulary::{ResourceType, TitleType};

use crate::api;
use crate::doi::{self, DoiState};
use crate::form::Form;
use crate::i18n::I18n;
use crate::icons::{Glyph, Icon};
use crate::laboratories::KnownLaboratories;
use crate::left_out::LeftOutList;
use crate::lists::{Lists, entries};
use crate::ui::{
    Assistant, BUTTON, BUTTON_PRIMARY, Dialog, ICON_BUTTON, Input, Section, Select, TextField,
    message,
};

/// As in ELMO. Files may contain more titles.
const MOST_TITLES: usize = 2;
/// Authors that the preview of a DOI names.
const PREVIEWED_AUTHORS: usize = 3;

#[component]
pub fn ResourceInformation() -> Element {
    let i18n = use_context::<I18n>();
    let form = use_context::<Form>();
    let lists = use_context::<Lists>();
    let mut general = form.general;
    let dataset = general.read().clone();
    let mistakes = form.general_mistakes();
    let is_gem = form.variant == Variant::Gem;
    let wrong_version = doi::wrong_version(form)
        .map(|next| i18n.fill("resourceInfo.doiVersionMismatch", &[("version", &next)]));

    let mut kinds: Vec<_> = (entries(lists.resource_types).iter())
        .map(|row| row.kind)
        .filter(|kind| !is_gem || *kind == ResourceType::Dataset)
        .collect();
    // A file may contain a type that ERNIE does not offer.
    if let Some(kind) = dataset.resource_type
        && !kinds.contains(&kind)
    {
        kinds.push(kind);
    }
    kinds.sort_by_key(|kind| kind.label());
    let kinds = kinds
        .iter()
        .map(|kind| (kind.as_str().to_owned(), kind.label()));

    let mut languages: Vec<_> = (entries(lists.languages).iter())
        .filter(|language| !is_gem || language.code == "en")
        .map(|language| (language.code.clone(), language.name.clone()))
        .collect();
    let has_language = languages.iter().any(|(code, _)| *code == dataset.language);
    if !dataset.language.is_empty() && !has_language {
        languages.push((dataset.language.clone(), dataset.language.clone()));
    }

    rsx! {
        Section { id: "resource", title: i18n.t("resourceInfo.title"), help: "help-resourceinformation-fg",
            p { class: "mb-4 text-muted", {i18n.t("resourceInfo.introduction")} }
            SourceDoi {}
            div { class: "mt-4 grid gap-4 sm:grid-cols-2 lg:grid-cols-6",
                SubmissionDoi { mistakes: mistakes.clone() }
                TextField {
                    id: "year",
                    class: "lg:col-span-2",
                    kind: Input::Digits,
                    label: i18n.t("resourceInfo.publicationYear"),
                    help: "help-resourceinformation-publicationyear",
                    value: dataset.year,
                    required: true,
                    placeholder: i18n.t("resourceInfo.yearPlaceholder"),
                    error: message(i18n, &mistakes, &[Mistake::Year]),
                    oninput: move |year| general.write().year = year,
                }
                Select {
                    id: "resource-type",
                    class: "lg:col-span-2",
                    label: i18n.t("resourceInfo.resourceType"),
                    help: "help-resourceinformation-resourcetype",
                    value: dataset.resource_type.map_or("", ResourceType::as_str),
                    options: kinds.collect::<Vec<_>>(),
                    placeholder: i18n.t("general.choose"),
                    required: true,
                    error: message(i18n, &mistakes, &[Mistake::ResourceType]),
                    onchange: move |kind: String| general.write().resource_type = ResourceType::parse(&kind),
                }
                TextField {
                    id: "version",
                    class: "lg:col-span-3",
                    label: i18n.t("resourceInfo.version"),
                    help: "help-resourceinformation-version",
                    value: dataset.version,
                    hint: i18n.t("resourceInfo.versionHint"),
                    error: message(i18n, &mistakes, &[Mistake::Version]),
                    finding: wrong_version,
                    oninput: move |version| general.write().version = version,
                    onleave: move |()| {
                        let version = general.peek().version.trim().to_owned();
                        general.write().version = version;
                    },
                }
                Select {
                    id: "language",
                    class: "lg:col-span-3",
                    label: i18n.t("resourceInfo.datasetLanguage"),
                    value: dataset.language,
                    options: languages,
                    placeholder: i18n.t("general.choose"),
                    required: true,
                    error: message(i18n, &mistakes, &[Mistake::Language]),
                    onchange: move |language| general.write().language = language,
                }
            }
            Titles {}
        }
    }
}

/// The DOI of a dataset that already exists, to change it instead of publishing a new one.
#[component]
fn SubmissionDoi(mistakes: Vec<Mistake>) -> Element {
    let i18n = use_context::<I18n>();
    let form = use_context::<Form>();
    let mut assistant = use_context::<Assistant>();
    let mut general = form.general;
    let mut is_editable = use_signal(|| false);
    let mut checked = use_signal(String::new);

    let doi = general.read().doi.clone();
    let error = message(i18n, &mistakes, &[Mistake::Doi, Mistake::DoiPrefix]);
    let is_locked = doi.is_empty() && !is_editable();
    let mut state = form.doi_state;
    let mut blocked = None;
    let (tone, status) = match &*state.read() {
        _ if error.is_some() => ("", String::new()),
        DoiState::New if doi.is_empty() => ("notice", i18n.t("resourceInfo.newDoiNotice")),
        DoiState::New => ("", String::new()),
        DoiState::Checking => ("notice", i18n.t("resourceInfo.verifyingDoi")),
        DoiState::Blocked(key) => {
            blocked = Some(i18n.t(key));
            // The field shows it, but nobody would hear it there.
            ("sr-only", i18n.t(key))
        }
        DoiState::Published { .. } => (
            "notice notice-warning",
            i18n.t("resourceInfo.existingDoiCuration"),
        ),
    };

    rsx! {
        div { class: "lg:col-span-2",
            TextField {
                id: "doi",
                label: i18n.t("resourceInfo.doi"),
                help: "help-resourceinformation-doi",
                value: doi.clone(),
                readonly: is_locked,
                error,
                finding: blocked,
                oninput: move |value: String| {
                    // What is known about the DOI is not true for another one.
                    state.set(DoiState::New);
                    checked.set(String::new());
                    let mut general = general.write();
                    // Nobody has to remove the address in front of the DOI.
                    general.doi = bare_doi(&value).unwrap_or(value);
                },
                onleave: move |()| async move {
                    let doi = general.peek().doi.clone();
                    if *checked.peek() != doi {
                        checked.set(doi);
                        doi::check_and_fill(form).await;
                    }
                },
                if is_locked {
                    button {
                        r#type: "button",
                        class: BUTTON,
                        "aria-label": i18n.t("resourceInfo.editDoi"),
                        title: i18n.t("resourceInfo.editDoi"),
                        onclick: move |_| {
                            is_editable.set(true);
                            assistant.focus("doi");
                        },
                        Glyph { icon: Icon::Pencil }
                    }
                }
            }
            div { role: "status",
                if !status.is_empty() {
                    p { class: "{tone} mt-2 text-sm", "{status}" }
                }
            }
        }
    }
}

#[component]
fn Titles() -> Element {
    let i18n = use_context::<I18n>();
    let form = use_context::<Form>();
    let lists = use_context::<Lists>();
    let mut assistant = use_context::<Assistant>();
    let mut titles = form.titles;
    let rows = titles.read().clone();
    let is_missing = rows
        .iter()
        .next()
        .is_none_or(|main| main.text.trim().is_empty());
    // Nobody should wonder where the name in the file comes from.
    let title_in_file = rows.iter().next().and_then(|main| {
        let model = form.general.read().gravity.clone()?;
        let title = main.text.trim();
        let full = model.title(title);
        let is_longer = !title.is_empty() && !model.name.trim().is_empty() && full != title;
        is_longer.then(|| i18n.fill("relmo.gravity.titleInFiles", &[("title", &full)]))
    });

    let add = move |_| {
        let id = titles.write().push(Title {
            kind: TitleType::AlternativeTitle,
            text: String::new(),
        });
        assistant.focus(format!("title-{id}-text"));
    };
    let kinds = move |current: TitleType| {
        let mut kinds = entries(lists.title_types).to_vec();
        kinds.retain(|kind| *kind != TitleType::MainTitle);
        if !kinds.contains(&current) {
            kinds.push(current);
        }
        let choice = |kind: &TitleType| (kind.as_str().to_owned(), kind.label());
        kinds.iter().map(choice).collect::<Vec<_>>()
    };

    rsx! {
        div { class: "mt-4 flex flex-col gap-4",
            for (index , row) in rows.iter().cloned().enumerate() {
                if index == 0 {
                    TextField {
                        key: "{row.id}",
                        id: "title-{row.id}-text",
                        label: i18n.t("resourceInfo.resourceTitle"),
                        help: "help-resourceinformation-title",
                        value: row.value.text,
                        required: true,
                        hint: title_in_file.clone(),
                        error: is_missing.then(|| i18n.t("resourceInfo.resourceTitleInvalid")),
                        oninput: move |text| {
                            if let Some(title) = titles.write().get_mut(row.id) {
                                title.text = text;
                            }
                        },
                    }
                } else {
                    div { key: "{row.id}", class: "grid gap-4 sm:grid-cols-[2fr_1fr]",
                        TextField {
                            id: "title-{row.id}-text",
                            label: i18n.t("relmo.title.further"),
                            value: row.value.text.clone(),
                            oninput: move |text| {
                                if let Some(title) = titles.write().get_mut(row.id) {
                                    title.text = text;
                                }
                            },
                        }
                        div { class: "flex items-end gap-2",
                            Select {
                                id: "title-{row.id}-type",
                                class: "flex-1",
                                label: i18n.t("resourceInfo.titleType"),
                                help: "help-resourceinformation-titletype",
                                value: row.value.kind.as_str(),
                                options: kinds(row.value.kind),
                                onchange: move |kind: String| {
                                    if let (Some(title), Some(kind)) = (titles.write().get_mut(row.id), TitleType::parse(&kind)) {
                                        title.kind = kind;
                                    }
                                },
                            }
                            button {
                                r#type: "button",
                                class: "{ICON_BUTTON} icon-button-danger mb-0.5",
                                "aria-label": i18n.t("relmo.title.remove"),
                                title: i18n.t("relmo.title.remove"),
                                onclick: move |_| {
                                    let name = match row.value.text.trim() {
                                        "" => i18n.t("relmo.title.further"),
                                        text => text.to_owned(),
                                    };
                                    let text = i18n.fill("relmo.entry.removed", &[("name", &name)]);
                                    let field = format!("title-{}-text", row.id);
                                    assistant.remove_entry(form, titles, row.id, text, field);
                                    assistant.focus("title-add");
                                },
                                Glyph { icon: Icon::Trash }
                            }
                        }
                    }
                }
            }
            if rows.len() < MOST_TITLES {
                div {
                    button { id: "title-add", r#type: "button", class: BUTTON, onclick: add,
                        Glyph { icon: Icon::Plus }
                        {i18n.t("relmo.title.add")}
                    }
                }
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Source {
    Idle,
    Running,
    /// Key of the text that says what went wrong.
    Failed(&'static str),
    Found(Box<Import>),
}

/// Fills the form with the metadata of a published dataset.
#[component]
fn SourceDoi() -> Element {
    let i18n = use_context::<I18n>();
    let mut form = use_context::<Form>();
    let mut assistant = use_context::<Assistant>();
    let mut doi = use_signal(String::new);
    let mut state = use_signal(|| Source::Idle);
    let known = use_context::<KnownLaboratories>();
    // The generation of the form that the dataset with this DOI has filled.
    let mut filled = use_signal(|| *form.generation.peek());

    // The DOI has nothing to do with what fills the form later.
    use_effect(move || {
        if (form.generation)() != *filled.peek() {
            filled.set(*form.generation.peek());
            doi.set(String::new());
            state.set(Source::Idle);
        }
    });

    let mut look_up = move || {
        let typed = doi.peek().trim().to_owned();
        let found = bare_doi(&typed).filter(|doi| validation::is_doi(doi));
        let Some(wanted) = found else {
            state.set(Source::Failed("resourceInfo.sourceDoiInvalid"));
            return;
        };
        doi.set(wanted.clone());
        state.set(Source::Running);
        spawn(async move {
            let result = match api::doi_record(&wanted).await {
                Ok(Some(record)) => {
                    let import = import::from_record(&record);
                    known.load_for(&import.dataset.laboratories).await;
                    Source::Found(Box::new(match form.variant {
                        Variant::Gem => import.for_gravity_models(),
                        _ => import,
                    }))
                }
                Ok(None) => Source::Failed("resourceInfo.sourceDoiNotFound"),
                Err(_) => Source::Failed("resourceInfo.sourceDoiLookupFailed"),
            };
            state.set(result);
        });
    };
    let mut close = move || {
        state.set(Source::Idle);
        assistant.focus("source-doi");
    };
    let status = match &*state.read() {
        Source::Running => Some(i18n.t("doiPrefill.loading")),
        Source::Failed(key) => Some(i18n.t(key)),
        Source::Idle | Source::Found(_) => None,
    };
    let has_failed = matches!(&*state.read(), Source::Failed(_));

    rsx! {
        div { class: "field",
            label { r#for: "source-doi", class: "field-label", {i18n.t("resourceInfo.sourceDoi")} }
            div { class: "flex gap-2",
                input {
                    id: "source-doi",
                    class: "input flex-1",
                    r#type: "text",
                    autocomplete: "off",
                    placeholder: "10.5880/…",
                    value: "{doi}",
                    "aria-invalid": if has_failed { "true" },
                    "aria-describedby": "source-doi-status",
                    oninput: move |event| {
                        doi.set(event.value());
                        state.set(Source::Idle);
                    },
                    onkeydown: move |event| {
                        if event.key() == Key::Enter {
                            event.prevent_default();
                            look_up();
                        }
                    },
                }
                button {
                    id: "source-doi-button",
                    r#type: "button",
                    class: BUTTON,
                    "aria-label": i18n.t("resourceInfo.prefillFromDoi"),
                    title: i18n.t("resourceInfo.prefillFromDoi"),
                    onclick: move |_| look_up(),
                    Glyph { icon: Icon::Search }
                }
            }
            p {
                id: "source-doi-status",
                role: "status",
                class: if has_failed { "field-error" } else { "field-hint" },
                {status.unwrap_or_default()}
            }
        }
        if let Source::Found(import) = state() {
            Dialog {
                id: "prefill",
                title: i18n.t("doiPrefill.modalTitle"),
                onclose: move |()| close(),
                footer: rsx! {
                    button { r#type: "button", class: BUTTON, onclick: move |_| close(), {i18n.t("doiPrefill.cancel")} }
                    button {
                        r#type: "button",
                        class: BUTTON_PRIMARY,
                        onclick: {
                            let dataset = import.dataset.clone();
                            move |_| {
                                let mut dataset = dataset.clone();
                                // The new dataset is another one, so it gets its own DOI.
                                dataset.doi.clear();
                                if dataset.language.is_empty() {
                                    dataset.language = "en".to_owned();
                                }
                                form.variant.add_free_keywords(&mut dataset);
                                let has_version = !dataset.version.is_empty();
                                form.fill(dataset);
                                filled.set(*form.generation.peek());
                                if has_version {
                                    assistant.notify(false, i18n.t("doiPrefill.versionHint"));
                                }
                                close();
                            }
                        },
                        {i18n.t("doiPrefill.confirm")}
                    }
                },
                p { {i18n.t("doiPrefill.modalMessage")} }
                Preview { dataset: import.dataset.clone() }
                if !import.left_out.is_empty() || known.has_doubts(&import.dataset.laboratories) {
                    div { class: "notice notice-warning mt-6",
                        h3 { class: "mb-2 font-semibold", {i18n.t("relmo.leftOut.title")} }
                        LeftOutList {
                            left_out: import.left_out.clone(),
                            laboratories: import.dataset.laboratories.clone(),
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn Preview(dataset: Dataset) -> Element {
    let i18n = use_context::<I18n>();
    let names: Vec<_> = (dataset.authors.iter().take(PREVIEWED_AUTHORS))
        .map(|author| match &author.party {
            Party::Person(person) => format!("{} {}", person.first_name, person.last_name),
            Party::Institution(institution) => institution.name.clone(),
        })
        .collect();
    let others = dataset.authors.len().saturating_sub(PREVIEWED_AUTHORS);
    let mut authors = names.join(", ");
    if others > 0 {
        authors.push_str(&format!(" (+{others})"));
    }
    let title = dataset.titles.first().map(|title| title.text.clone());
    let license = dataset.license.map(|license| match license.name {
        name if name.is_empty() => license.identifier,
        name => name,
    });
    let facts = [
        ("doiPrefill.previewTitle", title.unwrap_or_default()),
        ("doiPrefill.previewAuthors", authors),
        (
            "doiPrefill.previewType",
            dataset
                .resource_type
                .map(ResourceType::label)
                .unwrap_or_default(),
        ),
        ("doiPrefill.previewYear", dataset.year),
        ("doiPrefill.previewLicense", license.unwrap_or_default()),
    ];
    rsx! {
        dl { class: "facts",
            for (key , fact) in facts {
                if !fact.trim().is_empty() {
                    dt { {i18n.t(key)} }
                    dd { "{fact}" }
                }
            }
        }
    }
}
