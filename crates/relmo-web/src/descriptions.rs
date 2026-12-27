//! Descriptions of the dataset, one text for each kind. Models of the gravity field have
//! some more kinds, but not all of the usual ones.

use dioxus::prelude::*;
use relmo_core::config::Variant;
use relmo_core::dataset::{Dataset, Description};
use relmo_core::gravity::Texts;
use relmo_core::validation::Mistake;
use relmo_core::vocabulary::DescriptionType;

use crate::form::Form;
use crate::help::HelpButton;
use crate::i18n::I18n;
use crate::icons::{Glyph, Icon};
use crate::lists::{Lists, entries};
use crate::ui::{Section, TextArea, message};

/// Name, example text and help section of a kind.
fn texts(kind: DescriptionType) -> [&'static str; 3] {
    match kind {
        DescriptionType::Abstract => [
            "descriptions.abstract",
            "descriptions.abstractPlaceholder",
            "help-description-abstract",
        ],
        DescriptionType::Methods => [
            "descriptions.methods",
            "descriptions.methodsPlaceholder",
            "help-description-methods",
        ],
        DescriptionType::TechnicalInfo => [
            "descriptions.technicalInfo",
            "descriptions.technicalinfoPlaceholder",
            "help-description-technicalinfo",
        ],
        DescriptionType::SeriesInformation => [
            "descriptions.seriesInformation",
            "descriptions.seriesInformationPlaceholder",
            "help-description-seriesinformation",
        ],
        DescriptionType::TableOfContents => [
            "descriptions.tableOfContents",
            "descriptions.tableOfContentsPlaceholder",
            "help-description-tableofcontents",
        ],
        DescriptionType::Other => [
            "descriptions.other",
            "descriptions.otherPlaceholder",
            "help-description-other",
        ],
    }
}

type Field = fn(&mut Texts) -> &mut String;

/// The descriptions of a model: the end of the id, the key of the name, and its text.
const OF_MODEL: [(&str, &str, Field); 4] = [
    ("model", "relmo.gravity.texts.model", |texts| {
        &mut texts.model
    }),
    ("input-data", "relmo.gravity.texts.inputData", |texts| {
        &mut texts.input_data
    }),
    ("processing", "relmo.gravity.texts.processing", |texts| {
        &mut texts.processing
    }),
    ("features", "relmo.gravity.texts.features", |texts| {
        &mut texts.features
    }),
];

/// The kinds that people can fill in besides those of a model.
pub fn offered(variant: Variant, lists: Lists) -> Vec<DescriptionType> {
    if variant == Variant::Gem {
        vec![DescriptionType::Other]
    } else {
        entries(lists.description_types).to_vec()
    }
}

#[component]
pub fn Descriptions() -> Element {
    let i18n = use_context::<I18n>();
    let mut form = use_context::<Form>();
    let lists = use_context::<Lists>();
    let descriptions = form.descriptions.read();
    let is_gem = form.variant == Variant::Gem;
    let mistakes = form.mistakes_in(&Dataset {
        descriptions: descriptions.clone(),
        ..Dataset::default()
    });

    // The abstract is always there. Files may contain kinds that ERNIE does not offer.
    let mut kinds = Vec::new();
    let used = descriptions.iter().map(|description| description.kind);
    for kind in offered(form.variant, lists).into_iter().chain(used) {
        if kind != DescriptionType::Abstract && !kinds.contains(&kind) {
            kinds.push(kind);
        }
    }
    let mut texts = form.model().texts;
    let of_model = OF_MODEL.map(|(id, name, field)| (id, name, field, field(&mut texts).clone()));

    rsx! {
        Section { id: "descriptions", title: i18n.t("descriptions.title"), help: "help-descriptions-fg",
            div { class: "flex flex-col gap-1.5",
                Usual { kind: DescriptionType::Abstract, error: message(i18n, &mistakes, &[Mistake::Abstract]) }
                for (id , name , field , text) in of_model.into_iter().filter(|_| is_gem) {
                    Text {
                        key: "{id}",
                        id: "description-{id}",
                        name: i18n.t(name),
                        placeholder: i18n.t(&format!("{name}Placeholder")),
                        help: "help-description-model",
                        text,
                        oninput: move |text| form.edit_model(|model| *field(&mut model.texts) = text),
                    }
                }
                for kind in kinds {
                    Usual { key: "{kind.as_str()}", kind }
                }
            }
        }
    }
}

/// A kind of description that DataCite knows.
#[component]
fn Usual(kind: DescriptionType, #[props(default)] error: Option<String>) -> Element {
    let i18n = use_context::<I18n>();
    let form = use_context::<Form>();
    let mut descriptions = form.descriptions;
    let [name, placeholder, help] = texts(kind);
    let text = (descriptions.read().iter())
        .find(|it| it.kind == kind)
        .map(|it| it.text.clone())
        .unwrap_or_default();
    rsx! {
        Text {
            id: "description-{kind.as_str()}",
            name: i18n.t(name),
            placeholder: i18n.t(placeholder),
            help,
            text,
            is_required: kind == DescriptionType::Abstract,
            error,
            oninput: move |text| {
                let mut descriptions = descriptions.write();
                match descriptions.iter_mut().find(|it| it.kind == kind) {
                    Some(description) => description.text = text,
                    None => descriptions.push(Description { kind, text }),
                }
            },
        }
    }
}

/// A text that shows its field once somebody opens it. Those that are required are open.
#[component]
fn Text(
    id: String,
    name: String,
    placeholder: String,
    help: &'static str,
    text: String,
    #[props(default)] is_required: bool,
    #[props(default)] error: Option<String>,
    oninput: EventHandler<String>,
) -> Element {
    let i18n = use_context::<I18n>();
    let form = use_context::<Form>();
    let mut is_open = use_signal(|| is_required);
    // Pointing out what is missing has to show the field.
    let is_open_now = is_open() || (is_required && (form.is_checked)());
    let arrow = if is_open_now {
        "size-5 rotate-90"
    } else {
        "size-5"
    };

    rsx! {
        div { class: "card",
            div { class: "card-header",
                h3 { class: "flex-1 min-w-0",
                    button {
                        r#type: "button",
                        class: "flex items-center gap-2 w-full min-h-(--size) text-left font-semibold",
                        "aria-expanded": "{is_open_now}",
                        "aria-controls": "{id}-area",
                        onclick: move |_| is_open.set(!is_open_now),
                        Glyph {
                            icon: Icon::ChevronRight,
                            class: arrow,
                        }
                        span {
                            "{name}"
                            if is_required {
                                span { class: "field-required", title: i18n.t("relmo.required"), "aria-hidden": "true", " *" }
                            }
                        }
                        if !text.trim().is_empty() {
                            span { class: "text-brand",
                                Glyph { icon: Icon::Check, class: "size-4" }
                                span { class: "sr-only", {i18n.t("relmo.filled")} }
                            }
                        }
                    }
                }
                HelpButton { section: help, about: name.clone() }
            }
            div { id: "{id}-area", class: "px-3 pb-3", hidden: !is_open_now,
                if is_open_now {
                    TextArea {
                        id: "{id}",
                        label: name,
                        is_label_hidden: true,
                        value: text,
                        required: is_required,
                        rows: 5,
                        placeholder,
                        error,
                        oninput,
                    }
                }
            }
        }
    }
}
