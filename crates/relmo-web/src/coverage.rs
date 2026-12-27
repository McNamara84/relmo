//! Spatial and temporal coverage: coordinates typed by hand or chosen on Google Maps, a
//! description and a period.

use dioxus::prelude::*;
use relmo_core::config::ClientConfig;
use relmo_core::coverage::Coverage;
use relmo_core::validation::Mistake;

use crate::browser;
use crate::form::{Form, new_coverage, set_zone};
use crate::help::HelpButton;
use crate::i18n::I18n;
use crate::icons::{Glyph, Icon};
use crate::map_dialog::MapDialog;
use crate::ui::{
    AddButton, Assistant, BUTTON, Entries, ICON_BUTTON, Input, LONG_LIST, Section, Select,
    TextArea, TextField, message,
};

#[component]
pub fn Coverages(config: ClientConfig) -> Element {
    let i18n = use_context::<I18n>();
    let form = use_context::<Form>();
    let mut assistant = use_context::<Assistant>();
    let mut entries = form.coverages;
    let mut on_map = use_signal(|| None::<u32>);

    let add = move |()| {
        let last = entries
            .peek()
            .iter()
            .last()
            .map(|entry| entry.value.clone());
        let id = entries.write().push(new_coverage(last.as_ref()));
        assistant.focus(format!("coverage-{id}-lat-min"));
    };
    let mut close = move |id: u32| {
        on_map.set(None);
        assistant.focus(format!("coverage-{id}-map"));
    };

    let count = entries.read().len();
    let button = |id: Option<&'static str>| {
        rsx! {
            AddButton {
                id,
                text: i18n.t("relmo.add.coverage"),
                label: i18n.t("relmo.map.add"),
                onclick: add,
            }
        }
    };

    rsx! {
        Section {
            id: "coverage",
            title: i18n.t("coverage.title"),
            help: "help-stc-fg",
            meta: rsx! {
                Entries { count }
            },
            actions: button(Some("coverage-add")),
            is_empty: count == 0,
            ol { class: "flex flex-col gap-2", role: "list",
                for (index , entry) in entries.read().iter().cloned().enumerate() {
                    CoverageCard {
                        key: "{entry.id}",
                        id: entry.id,
                        position: index + 1,
                        entry: entry.value,
                        onmap: move |()| on_map.set(Some(entry.id)),
                        onremove: move |text| {
                            let map = format!("coverage-{}-map", entry.id);
                            assistant.remove_entry(form, entries, entry.id, text, map);
                            assistant.focus("coverage-add");
                        },
                    }
                }
            }
            if count >= LONG_LIST {
                div { class: "list-end", {button(None)} }
            }
        }
        if let Some(id) = on_map() {
            MapDialog {
                config,
                entries: entries.read().iter().cloned().collect::<Vec<_>>(),
                current: id,
                onaccept: move |shape| {
                    if let Some(entry) = entries.write().get_mut(id) {
                        entry.set_shape(shape);
                    }
                    close(id);
                },
                oncancel: move |_| close(id),
            }
        }
    }
}

#[component]
fn CoverageCard(
    id: u32,
    position: usize,
    entry: Coverage,
    onmap: EventHandler<()>,
    /// Gets the text that says so.
    onremove: EventHandler<String>,
) -> Element {
    let i18n = use_context::<I18n>();
    let form = use_context::<Form>();
    let mut entries = form.coverages;
    let number = position.to_string();
    let title = i18n.fill("relmo.map.entry", &[("position", &number)]);
    let remove = i18n.fill("relmo.map.remove", &[("position", &number)]);
    let removed = i18n.fill("relmo.entry.removed", &[("name", &title)]);
    let mistakes = entry.mistakes();
    let error = |of_field: &[Mistake]| message(i18n, &mistakes, of_field);

    let mut edit = move |change: fn(&mut Coverage, String), value: String| {
        if let Some(entry) = entries.write().get_mut(id) {
            change(entry, value);
        }
    };
    // The offset of a time zone depends on the day.
    let mut edit_period = move |change: fn(&mut Coverage, String), value: String| {
        if let Some(entry) = entries.write().get_mut(id) {
            change(entry, value);
            if !entry.zone.is_empty() {
                set_zone(entry, entry.zone.clone());
            }
        }
    };

    rsx! {
        li { class: "card", role: "listitem", "aria-label": "{title}",
            div { class: "card-header",
                span { class: "avatar", "aria-hidden": "true", "{position}" }
                span { class: "flex-1 font-semibold", "{title}" }
                div { class: "card-actions flex-wrap items-center gap-1",
                    button {
                        id: "coverage-{id}-map",
                        r#type: "button",
                        class: BUTTON,
                        "aria-haspopup": "dialog",
                        onclick: move |_| onmap.call(()),
                        Glyph { icon: Icon::Map }
                        {i18n.t("relmo.map.open")}
                    }
                    HelpButton { section: "help-stc-fg-map", about: i18n.t("coverage.map") }
                    button {
                        r#type: "button",
                        class: "{ICON_BUTTON} icon-button-danger ml-auto",
                        "aria-label": "{remove}",
                        title: "{remove}",
                        onclick: move |_| onremove.call(removed.clone()),
                        Glyph { icon: Icon::Trash }
                    }
                }
            }
            div { class: "card-details",
                div { class: "fields",
                    TextField {
                        id: "coverage-{id}-lat-min",
                        class: "xs:col-span-2 lg:col-span-3",
                        kind: Input::Degrees,
                        label: i18n.t("relmo.map.latMin"),
                        help: "help-tsc-geographicalcoverage",
                        error: error(&[Mistake::LatitudeMin]),
                        value: entry.lat_min.clone(),
                        oninput: move |value| edit(|entry, value| entry.lat_min = value, value),
                    }
                    TextField {
                        id: "coverage-{id}-lat-max",
                        class: "xs:col-span-2 lg:col-span-3",
                        kind: Input::Degrees,
                        label: i18n.t("relmo.map.latMax"),
                        help: "help-tsc-geographicalcoverage",
                        error: error(&[Mistake::LatitudeMax, Mistake::LatitudeOrder]),
                        value: entry.lat_max.clone(),
                        oninput: move |value| edit(|entry, value| entry.lat_max = value, value),
                    }
                    TextField {
                        id: "coverage-{id}-lng-min",
                        class: "xs:col-span-2 lg:col-span-3",
                        kind: Input::Degrees,
                        label: i18n.t("relmo.map.lngMin"),
                        help: "help-tsc-geographicalcoverage",
                        error: error(&[Mistake::LongitudeMin]),
                        value: entry.lng_min.clone(),
                        oninput: move |value| edit(|entry, value| entry.lng_min = value, value),
                    }
                    TextField {
                        id: "coverage-{id}-lng-max",
                        class: "xs:col-span-2 lg:col-span-3",
                        kind: Input::Degrees,
                        label: i18n.t("relmo.map.lngMax"),
                        help: "help-tsc-geographicalcoverage",
                        error: error(&[Mistake::LongitudeMax]),
                        value: entry.lng_max.clone(),
                        oninput: move |value| edit(|entry, value| entry.lng_max = value, value),
                    }
                    TextArea {
                        id: "coverage-{id}-description",
                        label: i18n.t("coverage.description"),
                        help: "help-tsc-description",
                        value: entry.description.clone(),
                        placeholder: i18n.t("coverage.descriptionPlaceholder"),
                        rows: 2,
                        oninput: move |value| edit(|entry, value| entry.description = value, value),
                    }
                    TextField {
                        id: "coverage-{id}-date-start",
                        class: "xs:col-span-2",
                        kind: Input::Date,
                        label: i18n.t("relmo.coverage.dateStart"),
                        help: "help-tsc-temporalcoverage",
                        error: error(&[Mistake::DateStart]),
                        value: entry.date_start.clone(),
                        oninput: move |value| edit_period(|entry, value| entry.date_start = value, value),
                    }
                    TextField {
                        id: "coverage-{id}-time-start",
                        class: "xs:col-span-2",
                        kind: Input::Time,
                        label: i18n.t("relmo.coverage.timeStart"),
                        help: "help-tsc-temporalcoverage",
                        error: error(&[Mistake::TimeStart]),
                        value: entry.time_start.clone(),
                        oninput: move |value| edit_period(|entry, value| entry.time_start = value, value),
                    }
                    TextField {
                        id: "coverage-{id}-date-end",
                        class: "xs:col-span-2",
                        kind: Input::Date,
                        label: i18n.t("relmo.coverage.dateEnd"),
                        help: "help-tsc-temporalcoverage",
                        error: error(&[Mistake::DateEnd, Mistake::EndDateBeforeStart]),
                        value: entry.date_end.clone(),
                        oninput: move |value| edit_period(|entry, value| entry.date_end = value, value),
                    }
                    TextField {
                        id: "coverage-{id}-time-end",
                        class: "xs:col-span-2",
                        kind: Input::Time,
                        label: i18n.t("relmo.coverage.timeEnd"),
                        help: "help-tsc-temporalcoverage",
                        error: error(&[Mistake::TimeEnd, Mistake::EndTimeBeforeStart]),
                        value: entry.time_end.clone(),
                        oninput: move |value| edit_period(|entry, value| entry.time_end = value, value),
                    }
                    Zone {
                        id: "coverage-{id}-zone",
                        zone: entry.zone.clone(),
                        offset: entry.timezone.clone(),
                        offset_end: entry.timezone_end.clone(),
                        date: entry.date_start.clone(),
                        time: entry.time_start.clone(),
                        error: error(&[Mistake::Timezone]),
                        onchange: move |value: String| {
                            if let Some(entry) = entries.write().get_mut(id) {
                                if value.contains(':') {
                                    entry.zone = String::new();
                                    entry.timezone = value;
                                    entry.timezone_end = String::new();
                                } else {
                                    set_zone(entry, value);
                                }
                            }
                        },
                    }
                }
            }
        }
    }
}

/// The time zones of the world with the offsets that they have at the start.
#[component]
fn Zone(
    id: String,
    /// Empty if a file only contains the offset.
    zone: String,
    offset: String,
    offset_end: String,
    date: String,
    time: String,
    error: Option<String>,
    onchange: EventHandler<String>,
) -> Element {
    let i18n = use_context::<I18n>();
    let zones = use_hook(browser::time_zones);
    let mut options: Vec<_> = (zones.iter())
        .map(|zone| {
            let offset = browser::offset_of(zone, &date, &time);
            (
                zone.clone(),
                format!("{} (UTC{offset})", zone.replace('_', " ")),
            )
        })
        .collect();
    let value = if zone.is_empty() { offset } else { zone };
    if !value.is_empty() && !options.iter().any(|(zone, _)| *zone == value) {
        options.insert(0, (value.clone(), format!("UTC{value}")));
    }
    let hint = (!offset_end.is_empty())
        .then(|| i18n.fill("relmo.coverage.zoneEnd", &[("offset", &offset_end)]));
    rsx! {
        Select {
            id,
            class: "lg:col-span-4",
            label: i18n.t("coverage.timezone"),
            help: "help-tsc-timezone",
            value,
            options,
            placeholder: i18n.t("general.choose"),
            hint,
            error,
            onchange,
        }
    }
}
