//! Laboratories of the EPOS multi-scale laboratories network that the data come from.

use std::rc::Rc;

use dioxus::prelude::*;
use relmo_core::dataset::Laboratory;
use relmo_core::search;

use crate::browser;
use crate::combobox::{Combobox, Suggestion};
use crate::form::Form;
use crate::help::HelpButton;
use crate::i18n::I18n;
use crate::icons::{Glyph, Icon};
use crate::lists::{LaboratoryRow, laboratories};
use crate::ui::{Assistant, ICON_BUTTON, Section};

const ID: &str = "laboratory";

/// The affiliation, unless the name contains it already.
fn affiliation(laboratory: &Laboratory) -> &str {
    if laboratory.name.contains(&laboratory.affiliation) {
        ""
    } else {
        &laboratory.affiliation
    }
}

#[component]
pub fn Laboratories() -> Element {
    let i18n = use_context::<I18n>();
    let form = use_context::<Form>();
    let mut assistant = use_context::<Assistant>();
    let mut chosen = form.laboratories;
    let mut query = use_signal(String::new);
    let rows = use_resource(laboratories);

    // A file knows a laboratory by its number, the list has its current name.
    use_effect(move || {
        let Some(rows) = &*rows.read() else {
            return;
        };
        let mut all = chosen.read().clone();
        for laboratory in &mut all {
            let known = rows.iter().find(|row| row.laboratory.id == laboratory.id);
            if let Some(known) = known {
                laboratory.update(&known.laboratory);
            }
        }
        if all != *chosen.peek() {
            chosen.set(all);
        }
    });
    let folded = use_memo(move || {
        let folded = |row: &LaboratoryRow| {
            let details = format!("{} {}", row.laboratory.affiliation, row.domain);
            [&row.laboratory.name, &details].map(|text| browser::folded(text))
        };
        let rows = rows.read();
        let rows = rows.iter().flat_map(|rows| rows.iter());
        rows.map(folded).collect::<Vec<_>>()
    });

    let list = rows.read().as_ref().map(Rc::clone);
    let mut found = {
        let folded = folded.read();
        let pairs = (folded.iter()).map(|[name, details]| (name.as_str(), details.as_str()));
        search::best(pairs, &browser::folded(&query.read()), usize::MAX).places
    };
    // Each domain is there once, so the order of the list counts more than how well it fits.
    found.sort_unstable();
    let status = match &list {
        None => Some(i18n.t("relmo.loading")),
        Some(_) => found.is_empty().then(|| i18n.t("relmo.list.none")),
    };
    let rows = list.unwrap_or_default();
    let suggestions = found.iter().map(|index| {
        let LaboratoryRow { laboratory, domain } = &rows[*index];
        Suggestion {
            text: laboratory.name.clone(),
            detail: affiliation(laboratory).to_owned(),
            is_chosen: Some(chosen.read().iter().any(|it| it.id == laboratory.id)),
            group: if domain.is_empty() {
                i18n.t("relmo.laboratories.otherDomains")
            } else {
                domain.clone()
            },
        }
    });
    let label = i18n.t("laboratory.name");

    rsx! {
        Section { id: "laboratories", title: i18n.t("laboratory.title"), help: "help-originatinglaboratory-fg",
            div { class: "field",
                div { class: "field-head",
                    label { r#for: ID, class: "field-label", "{label}" }
                    HelpButton { section: "help-originatinglaboratory-name", about: label.clone() }
                }
                Combobox {
                    id: ID,
                    label,
                    has_label: true,
                    value: "{query}",
                    suggestions: suggestions.collect::<Vec<_>>(),
                    status,
                    is_menu: true,
                    placeholder: i18n.t("relmo.laboratories.placeholder"),
                    oninput: move |text| query.set(text),
                    onchoose: move |index: usize| {
                        let laboratory = &rows[found[index]].laboratory;
                        let mut chosen = chosen.write();
                        match chosen.iter().position(|it| it.id == laboratory.id) {
                            Some(place) => {
                                chosen.remove(place);
                            }
                            None => chosen.push(laboratory.clone()),
                        }
                    },
                }
            }
            if !chosen.read().is_empty() {
                ul { class: "mt-3 flex flex-col gap-2", role: "list",
                    for (index , laboratory) in chosen.read().iter().enumerate() {
                        li { key: "{laboratory.id}", class: "affiliation",
                            span { class: "min-w-0 flex-1 break-words",
                                "{laboratory.name}"
                                if !affiliation(laboratory).is_empty() {
                                    span { class: "block text-sm text-muted", {affiliation(laboratory)} }
                                }
                            }
                            button {
                                r#type: "button",
                                class: "{ICON_BUTTON} icon-button-danger",
                                "aria-label": i18n.fill("relmo.tree.remove", &[("name", &laboratory.name)]),
                                onclick: move |_| {
                                    chosen.write().remove(index);
                                    assistant.focus(ID);
                                },
                                Glyph { icon: Icon::Trash }
                            }
                        }
                    }
                }
            }
        }
    }
}
