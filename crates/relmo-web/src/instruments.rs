//! Instruments from the B2INST registry that collected the data.

use dioxus::prelude::*;
use relmo_core::dataset::Instrument;
use relmo_core::search;

use crate::browser;
use crate::combobox::{Combobox, PendingSearch, Suggestion, Tag, Tags, use_search_text};
use crate::form::Form;
use crate::i18n::I18n;
use crate::lists::{InstrumentRow, Lists, entries};
use crate::ui::{Assistant, Section};

const ID: &str = "instrument";
const MOST_SUGGESTIONS: usize = 50;

fn types(row: &InstrumentRow) -> String {
    row.types.join(", ")
}

/// Stays invisible until there is something to choose.
#[component]
pub fn Instruments() -> Element {
    let i18n = use_context::<I18n>();
    let form = use_context::<Form>();
    let lists = use_context::<Lists>();
    let mut assistant = use_context::<Assistant>();
    let mut instruments = form.instruments;
    let query = use_search_text(ID);

    let folded = use_memo(move || {
        let rows = entries(lists.instruments);
        let folded = |row: &InstrumentRow| [&row.name, &types(row)].map(|it| browser::folded(it));
        rows.iter().map(folded).collect::<Vec<_>>()
    });
    let rows = entries(lists.instruments);
    if rows.is_empty() && instruments.read().is_empty() {
        return rsx! {};
    }

    let found = {
        let folded = folded.read();
        let pairs = (folded.iter()).map(|[name, types]| (name.as_str(), types.as_str()));
        search::best(pairs, &browser::folded(&query.read()), MOST_SUGGESTIONS)
    };
    let is_chosen = |row: &InstrumentRow| instruments.read().iter().any(|it| it.pid == row.pid);
    let status = found.is_empty().then(|| i18n.t("relmo.list.none"));
    let total = found.total;
    let found = found.places;
    let suggestions = found.iter().map(|index| Suggestion {
        text: rows[*index].name.clone(),
        detail: types(&rows[*index]),
        is_chosen: Some(is_chosen(&rows[*index])),
        ..Suggestion::default()
    });
    let tags = instruments.read();
    let tags = tags.iter().map(|instrument| {
        let row = rows.iter().find(|row| row.pid == instrument.pid);
        Tag {
            key: instrument.pid.clone(),
            path: String::new(),
            // A file may name an instrument that the registry no longer lists.
            text: row.map_or_else(|| instrument.pid.clone(), |row| row.name.clone()),
        }
    });
    let tags: Vec<_> = tags.collect();
    let title = i18n.t("usedInstruments.title");

    rsx! {
        Section { id: "instruments", title: title.clone(), help: "help-usedinstruments-fg",
            Combobox {
                id: ID,
                label: title,
                value: query.read(),
                suggestions: suggestions.collect::<Vec<_>>(),
                total,
                status,
                is_menu: true,
                placeholder: i18n.t("usedInstruments.placeholder"),
                is_invalid: query.is_pending(),
                described_by: query.described_by(),
                oninput: move |text| query.write(text),
                onleave: move |()| query.leave(),
                onchoose: {
                    let rows = rows.clone();
                    move |index: usize| {
                        let row = &rows[found[index]];
                        let mut instruments = instruments.write();
                        match instruments.iter().position(|it| it.pid == row.pid) {
                            Some(place) => {
                                instruments.remove(place);
                            }
                            None => instruments.push(Instrument {
                                pid: row.pid.clone(),
                                pid_type: row.pid_type,
                            }),
                        }
                        query.has_led_to_entry();
                    }
                },
            }
            PendingSearch { text: query }
            div { class: "mt-3",
                Tags {
                    tags,
                    onremove: move |index: usize| {
                        instruments.write().remove(index);
                        assistant.focus(ID);
                    },
                }
            }
        }
    }
}
