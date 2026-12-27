//! The list of all sections, which shows what is still missing and leads to each of them.
//!
//! In a wide window it stands next to the form. Everywhere else it is a menu below the
//! header.

use dioxus::core::Runtime;
use dioxus::prelude::*;
use relmo_core::gravity::ModelType;
use relmo_core::overview::{Area, Progress};
use wasm_bindgen::prelude::Closure;

use crate::browser;
use crate::doi::DoiState;
use crate::form::{Form, Group};
use crate::i18n::I18n;
use crate::icons::{Glyph, Icon};
use crate::lists::Lists;
use crate::rights::Rights;
use crate::submit;
use crate::ui::Popup;

/// The key of the heading of a section.
fn title(area: Area, model: Option<ModelType>) -> &'static str {
    match area {
        Area::Resource => "resourceInfo.title",
        Area::Authors => "authors.stackTitle",
        Area::Model => "relmo.gravity.definition",
        Area::ModelDetails => match model {
            Some(ModelType::Temporal) => "relmo.gravity.temporal",
            Some(ModelType::Topographic) => "relmo.gravity.topographic",
            _ => "relmo.gravity.static",
        },
        Area::Characteristics => "relmo.gravity.characteristics",
        Area::DataSources => "dataSources.title",
        Area::Contributors => "contributors.title",
        Area::Laboratories => "laboratory.title",
        Area::Descriptions => "descriptions.title",
        Area::MslKeywords => "keywords.mslKeywords",
        Area::Thesauri => "keywords.thesaurus.name",
        Area::FreeKeywords => "keywords.free.title",
        Area::Dates => "dates.title",
        Area::Coverage => "coverage.title",
        Area::Instruments => "usedInstruments.title",
        Area::RelatedWork => "relatedWork.title",
        Area::Funding => "funding.title",
        Area::Rights => "rights.title",
    }
}

/// The key of what a state means, if there is a sign for it.
fn meaning(progress: Progress) -> Option<&'static str> {
    match progress {
        Progress::Open => Some("relmo.overview.open"),
        Progress::Complete => Some("relmo.overview.complete"),
        Progress::Wrong => Some("relmo.overview.wrong"),
        Progress::Unused => None,
    }
}

#[component]
fn Sign(progress: Progress) -> Element {
    let sign = match progress {
        Progress::Open => "*",
        Progress::Complete => "✓",
        Progress::Wrong => "!",
        Progress::Unused => "",
    };
    rsx! {
        span { class: "overview-sign", "data-progress": "{progress:?}", "aria-hidden": "true", "{sign}" }
    }
}

/// The section with a field that searches a list.
fn area_of_search(field: &str) -> Area {
    let starts = [
        ("laboratory", Area::Laboratories),
        ("msl-keyword", Area::MslKeywords),
        ("instrument", Area::Instruments),
        ("source-", Area::DataSources),
    ];
    let found = starts.iter().find(|(start, _)| field.starts_with(start));
    found.map_or(Area::Thesauri, |(_, area)| *area)
}

/// How far each of the sections is. Reads everything in the form.
fn progress(
    areas: &[Area],
    form: Form,
    lists: Lists,
    rights: Rights,
    institutions_as_contact: bool,
    busy: Option<&str>,
) -> Vec<Progress> {
    let dataset = form.dataset();
    let issues = submit::issues(form, lists, rights, institutions_as_contact);
    let is_busy = |field: &str| busy == Some(field);

    let mut wrong = Vec::new();
    if matches!(&*form.doi_state.read(), DoiState::Blocked(_)) {
        wrong.push(Area::Resource);
    }
    // Text that has not become an entry yet.
    let inputs = form.open_inputs.read();
    for ((group, id), text) in inputs.iter() {
        let field = format!("{}-{id}-affiliation", group.prefix());
        if !text.trim().is_empty() && !is_busy(&field) {
            wrong.push(match group {
                Group::Authors => Area::Authors,
                Group::Contributors => Area::Contributors,
            });
        }
    }
    let searches = form.searches.read();
    for (field, text) in searches.iter() {
        if !text.trim().is_empty() && !is_busy(field) {
            wrong.push(area_of_search(field));
        }
    }

    let of_area = |area: &Area| {
        if wrong.contains(area) {
            return Progress::Wrong;
        }
        area.progress(&dataset, &issues, |issue| is_busy(&form.field(issue)))
    };
    areas.iter().map(of_area).collect()
}

#[component]
pub fn Overview(
    areas: Memo<Vec<Area>>,
    institutions_as_contact: bool,
    /// The id of the field that somebody is just working on.
    busy: Signal<Option<String>>,
) -> Element {
    let i18n = use_context::<I18n>();
    let form = use_context::<Form>();
    let lists = use_context::<Lists>();
    let rights = use_context::<Rights>();
    let mut open = use_signal(|| false);
    let mut current = use_signal(|| Area::Resource.id().to_owned());
    // The id of the section that somebody has just chosen.
    let mut wanted = use_signal(|| None::<&'static str>);
    let states = use_memo(move || {
        progress(
            &areas.read(),
            form,
            lists,
            rights,
            institutions_as_contact,
            busy.read().as_deref(),
        )
    });
    // The sections have to be on the page already.
    use_effect(move || {
        let runtime = Runtime::current();
        let report = Closure::new(move |id: String| {
            runtime.in_scope(ScopeId::ROOT, || current.set(id));
        });
        browser::watch_sections(&report);
        // The page needs it as long as it is there.
        report.forget();
    });

    // The page scrolls to the right place only after the menu has closed.
    use_effect(move || {
        if let Some(id) = wanted() {
            browser::show_section(id);
            wanted.set(None);
        }
    });
    // In a low window, not every entry of the list is visible.
    use_effect(move || {
        let _ = (current.read(), open());
        browser::reveal_current();
    });

    let areas = areas.read();
    let model = form.model().kind;
    let current = current.read();
    let position = areas.iter().position(|area| area.id() == *current);
    let position = position.unwrap_or_default();
    let place = i18n.fill(
        "relmo.overview.position",
        &[
            ("position", &(position + 1).to_string()),
            ("count", &areas.len().to_string()),
        ],
    );
    let heading = i18n.t("relmo.overview.title");
    let states = states.read();
    let entries = areas.iter().zip(states.iter()).enumerate();
    let entries = entries.map(|(index, (area, progress))| {
        let name = i18n.t(title(*area, model));
        let is_current = (index == position).then_some("location");
        (area.id(), name, *progress, is_current)
    });
    let legend = [Progress::Open, Progress::Complete, Progress::Wrong];

    rsx! {
        nav { class: "overview", "aria-label": "{heading}",
            Popup {
                id: "overview",
                class: "overview-menu",
                button_class: "overview-toggle",
                open,
                button: rsx! {
                    span { class: "sr-only", "{heading}: " }
                    span { class: "overview-name", {i18n.t(title(areas[position], model))} }
                    span { class: "overview-position", "{place}" }
                    Glyph { icon: Icon::ChevronDown, class: "size-5 flex-none" }
                },
                div {
                    id: "overview-list",
                    class: "overview-list",
                    "data-open": "{open}",
                    // Firefox would stop at the list itself before the first section, because
                    // it scrolls.
                    tabindex: "-1",
                    p { class: "overview-title", "aria-hidden": "true", "{heading}" }
                    ol {
                        for (id , name , progress , is_current) in entries {
                            li { key: "{id}",
                                a {
                                    class: "overview-link",
                                    href: "#{id}",
                                    "aria-current": is_current,
                                    onclick: move |event| {
                                        // The base element would turn "#id" into a different address.
                                        event.prevent_default();
                                        open.set(false);
                                        wanted.set(Some(id));
                                    },
                                    Sign { progress }
                                    span { class: "min-w-0", "{name}" }
                                    if let Some(meaning) = meaning(progress) {
                                        span { class: "sr-only", {format!(" ({})", i18n.t(meaning))} }
                                    }
                                }
                            }
                        }
                    }
                    // Screen readers hear the meaning with each of the sections.
                    ul { class: "overview-legend", "aria-hidden": "true",
                        for progress in legend {
                            li { key: "{progress:?}",
                                Sign { progress }
                                if let Some(meaning) = meaning(progress) {
                                    {i18n.t(meaning)}
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
