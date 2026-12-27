//! Who paid for the research, with the numbers of the grants.

use std::rc::Rc;

use dioxus::prelude::*;
use relmo_core::config::ClientConfig;
use relmo_core::dataset::Funding;
use relmo_core::validation::Mistake;
use relmo_core::vocabulary::FunderIdType;
use relmo_core::{ror, search};
use serde::Deserialize;

use crate::affiliations::{Search, use_ror};
use crate::api::{self, Failure};
use crate::combobox::{Combobox, Suggestion, too_short};
use crate::form::Form;
use crate::i18n::I18n;
use crate::icons::{Glyph, Icon};
use crate::ui::{
    AddButton, Assistant, Entries, Field, ICON_BUTTON, Input, LONG_LIST, Section, TextField,
    described_by, message, use_visit,
};

const SHORTEST_SEARCH: usize = 2;
const MOST_SUGGESTIONS: usize = 30;

/// An organisation that can be chosen.
#[derive(Clone, Debug, PartialEq)]
struct Funder {
    name: String,
    id: String,
    id_type: FunderIdType,
}

/// The Crossref Funder Registry with more than 40,000 names. Loaded on first use.
#[derive(Clone, Copy, PartialEq)]
struct Registry {
    is_wanted: Signal<bool>,
    rows: Resource<Option<Result<Rc<Vec<Row>>, Failure>>>,
}

#[derive(Deserialize)]
struct Row {
    name: String,
    #[serde(rename = "crossRefId")]
    id: String,
    #[serde(skip)]
    folded: String,
}

impl Registry {
    fn provide() {
        let is_wanted = use_signal(|| false);
        let rows = use_resource(move || async move {
            if !is_wanted() {
                return None;
            }
            let rows = api::fetch::<Vec<Row>>("data/funders.json").await;
            Some(rows.map(|mut rows| {
                for row in &mut rows {
                    row.folded = row.name.to_lowercase();
                }
                Rc::new(rows)
            }))
        });
        use_context_provider(|| Self { is_wanted, rows });
    }
}

#[component]
pub fn FundingReferences(config: ClientConfig) -> Element {
    Registry::provide();
    let i18n = use_context::<I18n>();
    let form = use_context::<Form>();
    let mut assistant = use_context::<Assistant>();
    let mut funding = form.funding;
    let count = funding.read().len();
    let add = move |()| {
        let id = funding.write().push(Funding::default());
        assistant.focus(format!("funding-{id}-funder"));
    };
    let button = |id: Option<&'static str>| {
        rsx! {
            AddButton {
                id,
                text: i18n.t("relmo.add.funding"),
                label: i18n.t("relmo.funding.add"),
                onclick: add,
            }
        }
    };
    rsx! {
        Section {
            id: "funding",
            title: i18n.t("funding.title"),
            help: "help-fundingreference-fg",
            meta: rsx! {
                Entries { count }
            },
            actions: button(Some("funding-add")),
            is_empty: count == 0,
            ol { class: "flex flex-col gap-2", role: "list",
                for (index , entry) in funding.read().iter().cloned().enumerate() {
                    FundingCard {
                        key: "{entry.id}",
                        id: entry.id,
                        position: index + 1,
                        entry: entry.value,
                        from_ror: config.funders_from_ror,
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
fn FundingCard(id: u32, position: usize, entry: Funding, from_ror: bool) -> Element {
    let i18n = use_context::<I18n>();
    let form = use_context::<Form>();
    let mut assistant = use_context::<Assistant>();
    let mut funding = form.funding;
    let mistakes = entry.mistakes();
    let number = position.to_string();
    let title = i18n.fill("relmo.funding.entry", &[("position", &number)]);
    let remove = i18n.fill("relmo.funding.remove", &[("position", &number)]);
    let removed = i18n.fill("relmo.entry.removed", &[("name", &title)]);
    let mut edit = move |change: fn(&mut Funding, String), value: String| {
        if let Some(entry) = funding.write().get_mut(id) {
            change(entry, value);
        }
    };
    let has_award = ![&entry.award_number, &entry.award_title, &entry.award_uri]
        .iter()
        .all(|value| value.trim().is_empty());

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
                        let funder = format!("funding-{id}-funder");
                        assistant.remove_entry(form, funding, id, removed.clone(), funder);
                        assistant.focus("funding-add");
                    },
                    Glyph { icon: Icon::Trash }
                }
            }
            div { class: "card-details",
                div { class: "fields",
                    if from_ror {
                        RorFunder { id, entry: entry.clone(), is_required: has_award, error: message(i18n, &mistakes, &[Mistake::Funder]) }
                    } else {
                        CrossrefFunder { id, entry: entry.clone(), is_required: has_award, error: message(i18n, &mistakes, &[Mistake::Funder]) }
                    }
                    TextField {
                        id: "funding-{id}-number",
                        class: "md:col-span-3",
                        label: i18n.t("funding.grantNumber"),
                        help: "help-fundingreference-grantnumber",
                        value: entry.award_number,
                        oninput: move |value| edit(|entry, value| entry.award_number = value, value),
                    }
                    TextField {
                        id: "funding-{id}-title",
                        class: "md:col-span-4 lg:col-span-6",
                        label: i18n.t("funding.grantName"),
                        help: "help-fundingreference-grantname",
                        value: entry.award_title,
                        oninput: move |value| edit(|entry, value| entry.award_title = value, value),
                    }
                    TextField {
                        id: "funding-{id}-uri",
                        class: "md:col-span-4 lg:col-span-6",
                        kind: Input::Url,
                        label: i18n.t("funding.awardURI"),
                        help: "help-fundingreference-awarduri",
                        value: entry.award_uri,
                        error: message(i18n, &mistakes, &[Mistake::AwardUri]),
                        oninput: move |value| edit(|entry, value| entry.award_uri = value, value),
                    }
                }
            }
        }
    }
}

#[component]
fn CrossrefFunder(id: u32, entry: Funding, is_required: bool, error: Option<String>) -> Element {
    let i18n = use_context::<I18n>();
    let registry = use_context::<Registry>();
    let mut is_wanted = registry.is_wanted;
    let name = entry.funder.trim().to_lowercase();
    let is_searching = name.chars().count() >= SHORTEST_SEARCH && entry.funder_id.is_empty();
    let mut total = 0;
    let (funders, status) = match &*registry.rows.read() {
        _ if entry.funder_id.is_empty() && !is_searching => {
            (Vec::new(), too_short(i18n, &name, SHORTEST_SEARCH))
        }
        _ if !is_searching => (Vec::new(), None),
        None | Some(None) => (Vec::new(), Some(i18n.t("affiliations.loading"))),
        Some(Some(Err(_))) => (Vec::new(), Some(i18n.t("relmo.funding.failed"))),
        Some(Some(Ok(rows))) => {
            let entries = rows.iter().map(|row| (row.folded.as_str(), ""));
            let found = search::best(entries, &name, MOST_SUGGESTIONS);
            let funder = |index: usize| Funder {
                name: rows[index].name.clone(),
                id: rows[index].id.clone(),
                id_type: FunderIdType::CrossrefFunderId,
            };
            let status = found.is_empty().then(|| i18n.t("relmo.funding.none"));
            total = found.total;
            (found.places.into_iter().map(funder).collect(), status)
        }
    };
    rsx! {
        FunderField {
            id,
            entry,
            is_required,
            error,
            funders,
            total,
            status,
            onfocus: move |()| is_wanted.set(true),
        }
    }
}

#[component]
fn RorFunder(id: u32, entry: Funding, is_required: bool, error: Option<String>) -> Element {
    let i18n = use_context::<I18n>();
    let form = use_context::<Form>();
    let search = use_ror(move || {
        let funding = form.funding.read();
        let entry = funding.get(id).filter(|entry| entry.funder_id.is_empty());
        entry.map(|entry| entry.funder.clone()).unwrap_or_default()
    });
    let search = search.read();
    let funder = |found: &relmo_core::dataset::Affiliation| Funder {
        name: found.name.clone(),
        id: ror::address(&found.ror),
        id_type: FunderIdType::Ror,
    };
    rsx! {
        FunderField {
            id,
            entry,
            is_required,
            error,
            funders: search.found().iter().map(funder).collect::<Vec<_>>(),
            status: match &*search {
                Search::Found(found) if found.is_empty() => Some(i18n.t("relmo.funding.none")),
                Search::Failed(_) => Some(i18n.t("relmo.funding.none")),
                search => search.status(i18n),
            },
        }
    }
}

#[component]
fn FunderField(
    id: u32,
    entry: Funding,
    is_required: bool,
    error: Option<String>,
    funders: Vec<Funder>,
    /// How many there are in all, if the list is long.
    #[props(default)]
    total: usize,
    status: Option<String>,
    #[props(default)] onfocus: Option<EventHandler<()>>,
) -> Element {
    let i18n = use_context::<I18n>();
    let form = use_context::<Form>();
    let mut funding = form.funding;
    let visit = use_visit();
    let error = visit.show(error);
    let field = format!("funding-{id}-funder");
    let detail = |kind: FunderIdType, id: &str| match kind {
        FunderIdType::Ror => id.to_owned(),
        kind => format!("{} {id}", kind.as_str()),
    };
    let hint = (entry.funder_id_type)
        .filter(|_| !entry.funder_id.is_empty())
        .map(|kind| detail(kind, &entry.funder_id));
    let suggestions = funders.iter().map(|funder| Suggestion {
        text: funder.name.clone(),
        detail: detail(funder.id_type, &funder.id),
        is_chosen: None,
        ..Suggestion::default()
    });
    rsx! {
        Field {
            id: "{field}",
            class: "md:col-span-5 lg:col-span-9",
            label: i18n.t("funding.funder"),
            help: "help-fundingreference-funder",
            required: is_required,
            error: error.clone(),
            hint: hint.clone(),
            Combobox {
                id: "{field}",
                label: i18n.t("funding.funder"),
                has_label: true,
                value: entry.funder,
                suggestions: suggestions.collect::<Vec<_>>(),
                total,
                status,
                described_by: described_by(&field, error.is_some(), hint.is_some()),
                is_invalid: error.is_some(),
                is_required,
                onfocus: move |()| {
                    if let Some(onfocus) = onfocus {
                        onfocus.call(());
                    }
                },
                oninput: move |name| {
                    if let Some(entry) = funding.write().get_mut(id) {
                        entry.funder = name;
                        // The number belongs to the old name.
                        entry.funder_id.clear();
                        entry.funder_id_type = None;
                    }
                },
                onchoose: move |index: usize| {
                    let funder = funders[index].clone();
                    if let Some(entry) = funding.write().get_mut(id) {
                        entry.funder = funder.name;
                        entry.funder_id = funder.id;
                        entry.funder_id_type = Some(funder.id_type);
                    }
                },
                onleave: move |()| visit.leave(),
            }
        }
    }
}
