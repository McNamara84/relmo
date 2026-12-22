//! Spatial coverage: coordinates typed by hand or chosen on Google Maps.

use dioxus::prelude::*;
use relmo_core::config::ClientConfig;
use relmo_core::coverage::{Coverage, parse_latitude, parse_longitude};
use relmo_core::list::Keyed;

use crate::i18n::I18n;
use crate::icons::{Glyph, Icon};
use crate::map_dialog::MapDialog;
use crate::ui::{Assistant, BUTTON, ICON_BUTTON, Input, Section, TextField};

#[component]
pub fn Coverages(config: ClientConfig) -> Element {
    let i18n = use_context::<I18n>();
    let mut assistant = use_context::<Assistant>();
    // As in ELMO, the form starts with one empty entry.
    let mut entries = use_signal(|| vec![Keyed::<Coverage>::default()]);
    let mut next_id = use_signal(|| 1_u32);
    let mut on_map = use_signal(|| None::<u32>);

    let add = move |_| {
        let id = next_id();
        next_id += 1;
        entries.write().push(Keyed {
            id,
            value: Coverage::default(),
        });
        assistant.focus(format!("coverage-{id}-lat-min"));
    };

    rsx! {
        Section { id: "coverage", title: i18n.t("coverage.title"),
            if entries.read().is_empty() {
                p { class: "empty", {i18n.t("relmo.empty.coverage")} }
            }
            ol { class: "flex flex-col gap-3", role: "list",
                for (index , entry) in entries.read().iter().cloned().enumerate() {
                    CoverageCard {
                        key: "{entry.id}",
                        position: index + 1,
                        onchange: move |changed: Keyed<Coverage>| {
                            if let Some(entry) = entries.write().iter_mut().find(|it| it.id == changed.id) {
                                *entry = changed;
                            }
                        },
                        onmap: move |id| on_map.set(Some(id)),
                        onremove: move |id| {
                            entries.write().retain(|entry| entry.id != id);
                            assistant.focus("coverage-add");
                        },
                        entry,
                    }
                }
            }
            button { id: "coverage-add", r#type: "button", class: "{BUTTON} mt-4", onclick: add,
                Glyph { icon: Icon::Plus }
                {i18n.t("relmo.map.add")}
            }
        }
        if let Some(id) = on_map() {
            MapDialog {
                config,
                entries: entries.read().clone(),
                current: id,
                onaccept: move |shape| {
                    if let Some(entry) = entries.write().iter_mut().find(|it| it.id == id) {
                        entry.set_shape(shape);
                    }
                    on_map.set(None);
                    assistant.focus(format!("coverage-{id}-map"));
                },
                oncancel: move |_| {
                    on_map.set(None);
                    assistant.focus(format!("coverage-{id}-map"));
                },
            }
        }
    }
}

#[component]
fn CoverageCard(
    entry: Keyed<Coverage>,
    position: usize,
    onchange: EventHandler<Keyed<Coverage>>,
    onmap: EventHandler<u32>,
    onremove: EventHandler<u32>,
) -> Element {
    let i18n = use_context::<I18n>();
    let id = entry.id;
    let number = position.to_string();
    let title = i18n.fill("relmo.map.entry", &[("position", &number)]);
    let latitude_error = |value: &str| {
        let wrong = !value.trim().is_empty() && parse_latitude(value).is_none();
        wrong.then(|| i18n.t("coverage.latitudeInvalid"))
    };
    let longitude_error = |value: &str| {
        let wrong = !value.trim().is_empty() && parse_longitude(value).is_none();
        wrong.then(|| i18n.t("coverage.longitudeInvalid"))
    };
    let base = entry.clone();
    let change = move |edit: fn(&mut Coverage, String), value: String| {
        let mut entry = base.clone();
        edit(&mut entry, value);
        onchange.call(entry);
    };

    rsx! {
        li { class: "card", role: "listitem", "aria-label": "{title}",
            div { class: "card-header",
                span { class: "avatar", "aria-hidden": "true", "{position}" }
                span { class: "flex-1 font-semibold", "{title}" }
                button {
                    r#type: "button",
                    class: "{ICON_BUTTON} icon-button-danger",
                    "aria-label": i18n.fill("relmo.map.remove", &[("position", &number)]),
                    title: i18n.fill("relmo.map.remove", &[("position", &number)]),
                    onclick: move |_| onremove.call(id),
                    Glyph { icon: Icon::Trash }
                }
            }
            div { class: "card-details",
                div { class: "sm:col-span-2",
                    button {
                        id: "coverage-{id}-map",
                        r#type: "button",
                        class: BUTTON,
                        "aria-haspopup": "dialog",
                        onclick: move |_| onmap.call(id),
                        Glyph { icon: Icon::Map }
                        {i18n.t("relmo.map.open")}
                    }
                }
                TextField {
                    id: "coverage-{id}-lat-min",
                    kind: Input::Degrees,
                    label: i18n.t("relmo.map.latMin"),
                    error: latitude_error(&entry.lat_min),
                    value: entry.lat_min.clone(),
                    oninput: { let change = change.clone(); move |value| change(|entry, value| entry.lat_min = value, value) },
                }
                TextField {
                    id: "coverage-{id}-lat-max",
                    kind: Input::Degrees,
                    label: i18n.t("relmo.map.latMax"),
                    error: latitude_error(&entry.lat_max),
                    value: entry.lat_max.clone(),
                    oninput: { let change = change.clone(); move |value| change(|entry, value| entry.lat_max = value, value) },
                }
                TextField {
                    id: "coverage-{id}-lng-min",
                    kind: Input::Degrees,
                    label: i18n.t("relmo.map.lngMin"),
                    error: longitude_error(&entry.lng_min),
                    value: entry.lng_min.clone(),
                    oninput: { let change = change.clone(); move |value| change(|entry, value| entry.lng_min = value, value) },
                }
                TextField {
                    id: "coverage-{id}-lng-max",
                    kind: Input::Degrees,
                    label: i18n.t("relmo.map.lngMax"),
                    error: longitude_error(&entry.lng_max),
                    value: entry.lng_max.clone(),
                    oninput: { let change = change.clone(); move |value| change(|entry, value| entry.lng_max = value, value) },
                }
                div { class: "field sm:col-span-2",
                    label { r#for: "coverage-{id}-description", class: "field-label", {i18n.t("coverage.description")} }
                    textarea {
                        id: "coverage-{id}-description",
                        class: "input min-h-20",
                        rows: "2",
                        value: "{entry.description}",
                        placeholder: i18n.t("coverage.descriptionPlaceholder"),
                        oninput: move |event| change(|entry, value| entry.description = value, event.value()),
                    }
                }
            }
        }
    }
}
