//! Laboratories of the EPOS multi-scale laboratories network that the data come from.

use std::rc::Rc;

use dioxus::prelude::*;
use gloo_timers::future::TimeoutFuture;
use relmo_core::config::Part;
use relmo_core::dataset::Laboratory;
use relmo_core::search;

use crate::browser;
use crate::combobox::{Combobox, PendingSearch, Suggestion, use_search_text};
use crate::form::Form;
use crate::help::HelpButton;
use crate::i18n::I18n;
use crate::icons::{Glyph, Icon};
use crate::lists::{LaboratoryRow, laboratories};
use crate::ui::{Assistant, BUTTON, ICON_BUTTON, Section, described_by};

const ID: &str = "laboratory";

/// Milliseconds between two looks at whether the list is there, and how often to look.
const PATIENCE: u32 = 50;
const LOOKS: u32 = 100;

/// The current list. Only loaded where a dataset has laboratories.
#[derive(Clone, Copy, PartialEq)]
pub struct KnownLaboratories {
    list: Resource<Rc<Vec<LaboratoryRow>>>,
    is_asked: Signal<bool>,
}

/// What the current list says against a laboratory from a file.
#[derive(Clone, Debug, PartialEq)]
pub enum Doubt {
    Unknown,
    /// The number belongs to this laboratory.
    Other(Laboratory),
}

impl Doubt {
    pub fn text(&self, i18n: I18n) -> String {
        match self {
            Self::Unknown => i18n.t("relmo.laboratories.unknown"),
            Self::Other(known) => {
                i18n.fill("relmo.laboratories.other", &[("name", &known.full_name())])
            }
        }
    }
}

impl KnownLaboratories {
    /// Sets up the context, after the form.
    pub fn provide() -> Self {
        let form = use_context::<Form>();
        let is_asked = use_signal(|| false);
        let is_wanted =
            use_memo(move || is_asked() || form.parts.read().contains(&Part::Laboratories));
        let list = use_resource(move || async move {
            if !is_wanted() {
                // A change starts this again.
                std::future::pending::<()>().await;
            }
            laboratories().await
        });
        use_context_provider(|| Self { list, is_asked })
    }

    /// Loads the list for laboratories that are not in the form yet, so that a dialog can
    /// say what is wrong with them. A server that does not answer holds nobody up.
    pub async fn load_for(mut self, laboratories: &[Laboratory]) {
        if laboratories.is_empty() {
            return;
        }
        self.is_asked.set(true);
        for _ in 0..LOOKS {
            if self.list.peek().is_some() {
                return;
            }
            TimeoutFuture::new(PATIENCE).await;
        }
    }

    fn find(self, laboratory: &Laboratory) -> Option<Laboratory> {
        let rows = self.list.read();
        let mut rows = rows.iter().flat_map(|rows| rows.iter());
        let known = rows.find(|row| row.laboratory.id == laboratory.id)?;
        Some(known.laboratory.clone())
    }

    /// `None` if everything is fine, or as long as there is no list to compare with.
    pub fn doubt(self, laboratory: &Laboratory) -> Option<Doubt> {
        self.list.read().as_ref().filter(|rows| !rows.is_empty())?;
        match self.find(laboratory) {
            None => Some(Doubt::Unknown),
            Some(known) => (!laboratory.is_same(&known)).then_some(Doubt::Other(known)),
        }
    }

    pub fn has_doubts(self, laboratories: &[Laboratory]) -> bool {
        laboratories.iter().any(|it| self.doubt(it).is_some())
    }
}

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
    let known = use_context::<KnownLaboratories>();
    let mut chosen = form.laboratories;
    let query = use_search_text(ID);

    // A file knows a laboratory by its number, the list has the current details. A number
    // that belongs to another laboratory is a mistake that only a person can correct.
    use_effect(move || {
        let mut all = chosen.read().clone();
        for laboratory in &mut all {
            if let Some(known) = known.find(laboratory).filter(|it| laboratory.is_same(it)) {
                laboratory.update(&known);
            }
        }
        if all != *chosen.peek() {
            chosen.set(all);
        }
    });
    let folded = use_memo(move || {
        let folded = |row: &LaboratoryRow| {
            let LaboratoryRow {
                laboratory,
                domain,
                country,
            } = row;
            let details = format!("{} {country} {domain}", laboratory.affiliation);
            [&laboratory.name, &details].map(|text| browser::folded(text))
        };
        let rows = known.list.read();
        let rows = rows.iter().flat_map(|rows| rows.iter());
        rows.map(folded).collect::<Vec<_>>()
    });

    let list = known.list.read().as_ref().map(Rc::clone);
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
        let LaboratoryRow {
            laboratory,
            domain,
            country,
        } = &rows[*index];
        let details = [affiliation(laboratory), country];
        let details = details.into_iter().filter(|detail| !detail.is_empty());
        Suggestion {
            text: laboratory.name.clone(),
            detail: details.collect::<Vec<_>>().join(", "),
            is_chosen: Some(chosen.read().iter().any(|it| it.is_same(laboratory))),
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
                    value: query.read(),
                    suggestions: suggestions.collect::<Vec<_>>(),
                    status,
                    is_menu: true,
                    is_invalid: query.is_pending(),
                    described_by: described_by(ID, query.is_pending(), true),
                    placeholder: i18n.t("relmo.laboratories.placeholder"),
                    oninput: move |text| query.write(text),
                    onleave: move |()| query.leave(),
                    onchoose: move |index: usize| {
                        let laboratory = &rows[found[index]].laboratory;
                        let mut chosen = chosen.write();
                        match chosen.iter().position(|it| it.id == laboratory.id) {
                            Some(place) if chosen[place].is_same(laboratory) => {
                                chosen.remove(place);
                            }
                            // A file has given the number to another laboratory.
                            Some(place) => chosen[place] = laboratory.clone(),
                            None => chosen.push(laboratory.clone()),
                        }
                        query.has_led_to_entry();
                    },
                }
                PendingSearch { text: query, message: "relmo.laboratories.pending" }
                p { id: "{ID}-hint", class: "field-hint", {i18n.t("relmo.laboratories.hint")} }
            }
            if !chosen.read().is_empty() {
                ul { class: "mt-3 flex flex-col gap-2", role: "list",
                    for (index , laboratory) in chosen.read().iter().cloned().enumerate() {
                        Line { key: "{index}-{laboratory.id}", index, laboratory }
                    }
                }
            }
        }
    }
}

/// A chosen laboratory, and what is wrong with it.
#[component]
fn Line(index: usize, laboratory: Laboratory) -> Element {
    let i18n = use_context::<I18n>();
    let known = use_context::<KnownLaboratories>();
    let mut chosen = use_context::<Form>().laboratories;
    let mut assistant = use_context::<Assistant>();
    let doubt = known.doubt(&laboratory);
    let id = format!("{ID}-{index}");
    let known = match &doubt {
        Some(Doubt::Other(known)) => Some(known.clone()),
        Some(Doubt::Unknown) | None => None,
    };
    rsx! {
        li { class: "affiliation",
            span { class: "min-w-0 flex-1 break-words",
                "{laboratory.name}"
                if !affiliation(&laboratory).is_empty() {
                    span { class: "block text-sm text-muted", {affiliation(&laboratory)} }
                }
            }
            button {
                id: "{id}-remove",
                r#type: "button",
                class: "{ICON_BUTTON} icon-button-danger",
                "aria-label": i18n.fill("relmo.tree.remove", &[("name", &laboratory.name)]),
                "aria-describedby": described_by(&id, doubt.is_some(), false),
                onclick: move |_| {
                    chosen.write().remove(index);
                    assistant.focus(ID);
                },
                Glyph { icon: Icon::Trash }
            }
            if let Some(doubt) = &doubt {
                div { class: "basis-full pb-2",
                    p { id: "{id}-error", class: "field-error",
                        Glyph { icon: Icon::Warning, class: "size-4 mt-0.5" }
                        span { {doubt.text(i18n)} }
                    }
                    if let Some(known) = known {
                        button {
                            r#type: "button",
                            class: "{BUTTON} mt-2",
                            onclick: move |_| {
                                chosen.write()[index] = known.clone();
                                assistant.focus(format!("{ID}-{index}-remove"));
                            },
                            {i18n.fill("relmo.laboratories.takeOver", &[("name", &known.name)])}
                        }
                    }
                }
            }
        }
    }
}
