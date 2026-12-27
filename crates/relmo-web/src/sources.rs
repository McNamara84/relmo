//! What a model of the gravity field was calculated from.

use dioxus::prelude::*;
use relmo_core::gravity::{DataSource, ModelType, SourceDetail, SourceType};
use relmo_core::validation::Mistake;
use relmo_core::vocabulary::IdentifierType;

use crate::form::Form;
use crate::gravity::choices;
use crate::i18n::I18n;
use crate::icons::{Glyph, Icon};
use crate::keywords::{Basket, PLATFORMS_ADDRESS, ThesaurusField};
use crate::lists::{Lists, entries};
use crate::related_work::{has_format, type_choices, use_detection};
use crate::ui::{
    AddButton, Assistant, Entries, ICON_BUTTON, LONG_LIST, Section, Select, TextArea, TextField,
    message,
};

/// The name of a type in the form. ELMO calls models "reference models" there.
fn type_name(kind: SourceType) -> String {
    match kind {
        SourceType::Model => "Reference Model".to_owned(),
        kind => kind.as_str().to_owned(),
    }
}

#[component]
pub fn DataSources() -> Element {
    let i18n = use_context::<I18n>();
    let form = use_context::<Form>();
    let mut assistant = use_context::<Assistant>();
    let mut sources = form.sources;
    let count = sources.read().len();
    let add = move |()| {
        let id = sources.write().push(DataSource::default());
        assistant.focus(format!("source-{id}-type"));
    };
    let button = |id: Option<&'static str>| {
        rsx! {
            AddButton {
                id,
                text: i18n.t("relmo.add.dataSource"),
                label: i18n.t("dataSources.addEntry"),
                onclick: add,
            }
        }
    };
    rsx! {
        Section {
            id: "sources",
            title: i18n.t("dataSources.title"),
            help: "help-datasources-fg",
            meta: rsx! {
                Entries { count }
            },
            actions: button(Some("source-add")),
            is_empty: count == 0,
            ol { class: "flex flex-col gap-2", role: "list",
                for (index , source) in sources.read().iter().cloned().enumerate() {
                    SourceCard {
                        key: "{source.id}",
                        id: source.id,
                        position: index + 1,
                        source: source.value,
                    }
                }
            }
            if count >= LONG_LIST {
                div { class: "list-end", {button(None)} }
            }
        }
    }
}

#[component]
fn SourceCard(id: u32, position: usize, source: DataSource) -> Element {
    let i18n = use_context::<I18n>();
    let form = use_context::<Form>();
    let mut assistant = use_context::<Assistant>();
    let mut sources = form.sources;
    let number = [("position", &*position.to_string())];
    let title = i18n.fill("relmo.gravity.source", &number);
    let remove = i18n.fill("relmo.gravity.removeSource", &number);
    let removed = i18n.fill("relmo.entry.removed", &[("name", &title)]);
    let mut edit = move |change: &dyn Fn(&mut DataSource)| {
        if let Some(source) = sources.write().get_mut(id) {
            change(source);
        }
    };
    let of_model = form.model().kind;
    let mistakes = source.mistakes(of_model);
    let error = |mistake| message(i18n, &mistakes, &[mistake]);

    // Only topographic models are calculated from the terrain.
    let is_topographic = of_model == Some(ModelType::Topographic);
    let types = (SourceType::ALL.iter())
        .filter(|it| **it != SourceType::Terrain || is_topographic || source.kind == **it)
        .map(|it| (it.as_str().to_owned(), type_name(*it)));

    let is_satellite = source.kind == SourceType::Satellite;

    rsx! {
        li { class: "card", role: "listitem", "aria-label": "{title}",
            div { class: "card-header",
                span { class: "avatar", "aria-hidden": "true", "{position}" }
                span { class: "flex-1 font-semibold", "{title}" }
                button {
                    r#type: "button",
                    class: "{ICON_BUTTON} icon-button-danger",
                    "aria-label": "{remove}",
                    title: "{remove}",
                    onclick: move |_| {
                        let kind = format!("source-{id}-type");
                        assistant.remove_entry(form, sources, id, removed.clone(), kind);
                        assistant.focus("source-add");
                    },
                    Glyph { icon: Icon::Trash }
                }
            }
            div { class: "card-details",
                div { class: "fields",
                    Select {
                        id: "source-{id}-type",
                        class: "md:col-span-4 lg:col-span-3",
                        label: i18n.t("dataSources.type"),
                        help: "help-datasource-type",
                        value: source.kind.as_str(),
                        options: types.collect::<Vec<_>>(),
                        required: true,
                        // The type of the model has changed after this one was chosen.
                        finding: error(Mistake::SourceTerrain),
                        onchange: move |name: String| {
                            let kind = SourceType::parse(&name).unwrap_or_default();
                            edit(&|source| {
                                source.kind = kind;
                                source.detail = None;
                            });
                        },
                    }
                    if is_satellite {
                        ThesaurusField {
                            class: "lg:col-span-9",
                            basket: Basket::Satellites(id),
                            name: i18n.t("relmo.gravity.satellites"),
                            address: PLATFORMS_ADDRESS,
                            placeholder: i18n.t("dataSources.satelliteNameEntry"),
                            error: error(Mistake::SourceSatellites),
                        }
                    } else {
                        Select {
                            id: "source-{id}-detail",
                            class: "md:col-span-4",
                            label: i18n.t("dataSources.details"),
                            help: "help-datasource-details",
                            value: source.detail.map_or("", SourceDetail::as_str),
                            options: choices(source.kind.details().iter().map(|it| it.as_str())),
                            placeholder: i18n.t("general.choose"),
                            required: true,
                            error: error(Mistake::SourceDetail),
                            onchange: move |name: String| edit(&|source| source.detail = SourceDetail::parse(&name)),
                        }
                    }
                    if source.detail == Some(SourceDetail::Isostasy) {
                        TextField {
                            id: "source-{id}-depth",
                            class: "lg:col-span-5",
                            label: i18n.t("dataSources.compensationDepth"),
                            value: source.compensation_depth.clone(),
                            error: error(Mistake::CompensationDepth),
                            oninput: move |depth: String| edit(&|source| source.compensation_depth.clone_from(&depth)),
                        }
                    }
                    if source.kind == SourceType::Model {
                        ModelFields { id, source: source.clone() }
                    }
                    TextArea {
                        id: "source-{id}-description",
                        label: i18n.t("dataSources.description"),
                        value: source.description.clone(),
                        rows: 2,
                        oninput: move |text: String| edit(&|source| source.description.clone_from(&text)),
                    }
                }
            }
        }
    }
}

/// Another model that served as a reference.
#[component]
fn ModelFields(id: u32, source: DataSource) -> Element {
    let i18n = use_context::<I18n>();
    let form = use_context::<Form>();
    let lists = use_context::<Lists>();
    let mut sources = form.sources;
    let mut edit = move |change: &dyn Fn(&mut DataSource)| {
        if let Some(source) = sources.write().get_mut(id) {
            change(source);
        }
    };
    let detection = use_detection(move |kind| edit(&|source| source.identifier_type = kind));

    let kinds = entries(lists.identifier_types);
    let mut mistakes = source.mistakes(form.model().kind);
    let has_identifier = !source.identifier.trim().is_empty();
    if let Some(kind) = source.identifier_type.filter(|_| has_identifier)
        && !has_format(&source.identifier, kind, &kinds)
    {
        mistakes.push(Mistake::SourceIdentifier);
    }
    let error = |mistake| message(i18n, &mistakes, &[mistake]);

    rsx! {
        TextField {
            id: "source-{id}-name",
            class: "lg:col-span-5",
            label: i18n.t("dataSources.modelName"),
            value: source.model_name,
            required: true,
            error: error(Mistake::SourceModelName),
            oninput: move |name: String| edit(&|source| source.model_name.clone_from(&name)),
        }
        TextField {
            id: "source-{id}-identifier",
            class: "md:col-span-5 lg:col-span-9",
            label: i18n.t("dataSources.identifier"),
            help: "help-datasources-identifier",
            value: source.identifier,
            error: error(Mistake::SourceIdentifier),
            oninput: move |identifier: String| {
                edit(&|source| {
                    source.identifier.clone_from(&identifier);
                    source.identifier_type = None;
                });
                detection.start(&identifier);
            },
        }
        Select {
            id: "source-{id}-identifier-type",
            class: "md:col-span-3",
            label: i18n.t("dataSources.identifierType"),
            help: "help-datasources-identifiertype",
            value: source.identifier_type.map_or("", IdentifierType::as_str),
            options: type_choices(&kinds, source.identifier_type),
            placeholder: i18n.t("general.choose"),
            required: has_identifier,
            error: error(Mistake::SourceIdentifierType).filter(|_| !detection.is_running()),
            notes: rsx! {
                p { class: "field-hint", role: "status", {detection.status(i18n)} }
            },
            onchange: move |name: String| {
                detection.stop();
                edit(&|source| source.identifier_type = IdentifierType::parse(&name));
            },
        }
    }
}
