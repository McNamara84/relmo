//! Descriptions of the dataset, one text for each kind.

use dioxus::prelude::*;
use relmo_core::dataset::{Dataset, Description};
use relmo_core::validation::Mistake;
use relmo_core::vocabulary::DescriptionType;

use crate::form::Form;
use crate::help::HelpButton;
use crate::i18n::I18n;
use crate::icons::{Glyph, Icon};
use crate::lists::{Lists, entries};
use crate::resource::general_mistakes;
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

#[component]
pub fn Descriptions() -> Element {
    let i18n = use_context::<I18n>();
    let form = use_context::<Form>();
    let lists = use_context::<Lists>();
    let descriptions = form.descriptions.read();
    let mistakes = general_mistakes(&Dataset {
        descriptions: descriptions.clone(),
        ..Dataset::default()
    });

    // The abstract is always there. Files may contain kinds that ERNIE does not offer.
    let mut kinds = vec![DescriptionType::Abstract];
    let offered = entries(lists.description_types);
    let used = descriptions.iter().map(|description| &description.kind);
    for kind in offered.iter().chain(used) {
        if !kinds.contains(kind) {
            kinds.push(*kind);
        }
    }

    rsx! {
        Section { id: "descriptions", title: i18n.t("descriptions.title"), help: "help-descriptions-fg",
            div { class: "flex flex-col gap-3",
                for kind in kinds {
                    Text {
                        key: "{kind.as_str()}",
                        kind,
                        text: descriptions.iter().find(|it| it.kind == kind).map(|it| it.text.clone()).unwrap_or_default(),
                        error: message(i18n, &mistakes, &[Mistake::Abstract]).filter(|_| kind == DescriptionType::Abstract),
                    }
                }
            }
        }
    }
}

#[component]
fn Text(kind: DescriptionType, text: String, error: Option<String>) -> Element {
    let i18n = use_context::<I18n>();
    let form = use_context::<Form>();
    let mut descriptions = form.descriptions;
    let is_abstract = kind == DescriptionType::Abstract;
    let mut is_open = use_signal(|| is_abstract);
    let [name, placeholder, help] = texts(kind);
    let name = i18n.t(name);
    let id = format!("description-{}", kind.as_str());
    // Pointing out what is missing has to show the field.
    let is_open_now = is_open() || (is_abstract && (form.is_checked)());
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
                        class: "flex items-center gap-2 w-full text-left font-semibold",
                        "aria-expanded": "{is_open_now}",
                        "aria-controls": "{id}-area",
                        onclick: move |_| is_open.set(!is_open_now),
                        Glyph {
                            icon: Icon::ChevronRight,
                            class: arrow,
                        }
                        span {
                            "{name}"
                            if is_abstract {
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
            div { id: "{id}-area", class: "p-4 pt-0", hidden: !is_open_now,
                if is_open_now {
                    TextArea {
                        id: "{id}",
                        label: name,
                        is_label_hidden: true,
                        value: text,
                        required: is_abstract,
                        rows: 5,
                        placeholder: i18n.t(placeholder),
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
        }
    }
}
