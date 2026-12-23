//! A thesaurus as a tree that can be searched, in a dialog.

use std::collections::HashSet;
use std::rc::Rc;

use dioxus::prelude::*;
use relmo_core::thesaurus::{Matches, Row, Thesaurus};
use web_sys::{ScrollIntoViewOptions, ScrollLogicalPosition};

use crate::browser;
use crate::combobox::Tags;
use crate::form::Form;
use crate::i18n::I18n;
use crate::icons::{Glyph, Icon};
use crate::keywords::{Basket, Loaded, tag};
use crate::ui::{Assistant, BUTTON, BUTTON_PRIMARY, Busy, Dialog, ICON_BUTTON};

/// A single letter matches nearly everything and would only slow the tree down.
const SHORTEST_SEARCH: usize = 2;
/// Rows that Page Up and Page Down pass.
const PAGE: usize = 10;

/// The tree of a thesaurus in a window of its own.
#[component]
pub fn TreeDialog(
    basket: Basket,
    name: String,
    loaded: ReadSignal<Loaded>,
    onretry: EventHandler<()>,
    onclose: EventHandler<()>,
) -> Element {
    let i18n = use_context::<I18n>();
    let form = use_context::<Form>();
    let count = basket.read(form).len();

    rsx! {
        Dialog {
            id: "keywords-dialog",
            title: name,
            class: "dialog-tall",
            onclose,
            footer: rsx! {
                span { class: "mr-auto text-sm text-muted", role: "status",
                    {i18n.fill("relmo.tree.selectedCount", &[("count", &count.to_string())])}
                }
                button { r#type: "button", class: BUTTON_PRIMARY, onclick: move |_| onclose.call(()),
                    {i18n.t("relmo.tree.done")}
                }
            },
            match &*loaded.read() {
                None => rsx! {
                    Busy { text: i18n.t("relmo.loading") }
                },
                Some(Err(_)) => rsx! {
                    div { class: "notice notice-danger", role: "alert",
                        p { {i18n.t("keywords.thesaurus.unavailable")} }
                        button { r#type: "button", class: "{BUTTON} mt-3", onclick: move |_| onretry.call(()),
                            {i18n.t("relmo.tree.retry")}
                        }
                    }
                },
                Some(Ok(source)) => rsx! {
                    Browser { source: source.clone(), basket }
                },
            }
        }
    }
}

/// Compares by identity, because comparing thousands of concepts on every key
/// press would be noticeable.
#[derive(Clone)]
pub struct Shared(pub Rc<Thesaurus>);

impl PartialEq for Shared {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// Search field, tree and the chosen keywords.
#[component]
fn Browser(source: Shared, basket: Basket) -> Element {
    let i18n = use_context::<I18n>();
    let form = use_context::<Form>();
    let mut assistant = use_context::<Assistant>();
    let mut query = use_signal(String::new);
    // While searching everything is open at first, so both views remember their own changes.
    let opened = use_signal(HashSet::<usize>::new);
    let mut closed_in_search = use_signal(HashSet::<usize>::new);

    let selected = use_memo(move || basket.read(form));

    let searched = source.clone();
    let matches = use_memo(move || {
        let query = query.read();
        if query.trim().chars().count() < SHORTEST_SEARCH {
            return None;
        }
        searched.0.search(&query)
    });
    let searched_source = source.clone();
    let chosen = {
        let source = source.clone();
        use_memo(move || {
            let selected = selected.read();
            let nodes = selected.iter().filter_map(|it| source.0.find(it));
            nodes.collect::<HashSet<_>>()
        })
    };
    let hits = matches.read().as_ref().map(Matches::len);

    rsx! {
        div { class: "flex flex-col gap-3 min-h-0 h-full",
            div { class: "relative",
                Glyph { icon: Icon::Search, class: "size-5 absolute left-3 top-1/2 -translate-y-1/2 text-muted pointer-events-none" }
                input {
                    id: "tree-search",
                    class: "input pl-10 pr-11",
                    r#type: "text",
                    // The tree loads after the dialog has opened, so "autofocus" comes too late.
                    onmounted: move |_| assistant.focus("tree-search"),
                    autocomplete: "off",
                    spellcheck: "false",
                    "aria-label": i18n.t("relmo.tree.search"),
                    placeholder: i18n.t("relmo.tree.search"),
                    value: "{query}",
                    oninput: move |event| {
                        query.set(event.value());
                        closed_in_search.write().clear();
                    },
                    onkeydown: move |event| {
                        if event.key() == Key::ArrowDown {
                            event.prevent_default();
                            assistant.focus("tree");
                        }
                    },
                }
                if !query.read().is_empty() {
                    button {
                        r#type: "button",
                        class: "{ICON_BUTTON} absolute right-1 top-1/2 -translate-y-1/2",
                        "aria-label": i18n.t("relmo.tree.clearSearch"),
                        onclick: move |_| {
                            query.set(String::new());
                            assistant.focus("tree-search");
                        },
                        Glyph { icon: Icon::Close }
                    }
                }
            }
            p { class: "text-sm text-muted", role: "status",
                match hits {
                    None => i18n.t("relmo.tree.keys"),
                    Some(0) => i18n.t("relmo.tree.none"),
                    Some(1) => i18n.t("relmo.tree.resultOne"),
                    Some(count) => i18n.fill("relmo.tree.results", &[("count", &count.to_string())]),
                }
            }
            Tree {
                source,
                matches,
                toggled: if hits.is_some() { closed_in_search } else { opened },
                chosen,
                onselect: move |node: usize| {
                    basket.toggle(form, &searched_source.0, node);
                },
            }
            if !selected.read().is_empty() {
                div { class: "tree-selection",
                    h3 { class: "mb-2 text-sm font-semibold", {i18n.t("relmo.tree.selected")} }
                    Tags {
                        tags: selected.read().iter().map(tag).collect::<Vec<_>>(),
                        onremove: move |index: usize| {
                            let removed = selected.peek()[index].clone();
                            basket.remove(form, &removed);
                            assistant.focus("tree");
                        },
                    }
                }
            }
        }
    }
}

/// The tree itself. It holds the focus and names the active row, so that rows can
/// come and go without the focus getting lost.
#[component]
fn Tree(
    source: Shared,
    matches: ReadSignal<Option<Matches>>,
    toggled: Signal<HashSet<usize>>,
    /// The chosen concepts.
    chosen: ReadSignal<HashSet<usize>>,
    onselect: EventHandler<usize>,
) -> Element {
    let i18n = use_context::<I18n>();
    let mut toggled = toggled;
    let mut active = use_signal(|| 0_usize);

    let rows = source.0.rows(&toggled.read(), matches.read().as_ref());
    // After a search the active row may be gone.
    let active_row = rows
        .iter()
        .position(|row| row.node == active())
        .unwrap_or_default();

    let mut toggle = move |node: usize| {
        let mut toggled = toggled.write();
        if !toggled.remove(&node) {
            toggled.insert(node);
        }
    };
    let mut activate = move |node: usize| {
        active.set(node);
        if let Some(row) = browser::element(&row_id(node)) {
            let options = ScrollIntoViewOptions::new();
            options.set_block(ScrollLogicalPosition::Nearest);
            row.scroll_into_view_with_scroll_into_view_options(&options);
        }
    };

    // Whatever a file brought along can still be removed.
    let can_choose = {
        let source = source.0.clone();
        move |node: usize| !source.is_heading(node) || chosen.read().contains(&node)
    };
    let onkeydown = {
        let rows = rows.clone();
        let source = source.0.clone();
        let mut select = {
            let can_choose = can_choose.clone();
            move |row: Row| {
                if can_choose(row.node) {
                    onselect.call(row.node);
                } else {
                    toggle(row.node);
                }
            }
        };
        move |event: KeyboardEvent| {
            let Some(row) = rows.get(active_row).copied() else {
                return;
            };
            let last = rows.len() - 1;
            match event.key() {
                Key::ArrowDown => activate(rows[(active_row + 1).min(last)].node),
                Key::ArrowUp => activate(rows[active_row.saturating_sub(1)].node),
                Key::PageDown => activate(rows[(active_row + PAGE).min(last)].node),
                Key::PageUp => activate(rows[active_row.saturating_sub(PAGE)].node),
                Key::Home => activate(rows[0].node),
                Key::End => activate(rows[last].node),
                Key::ArrowRight if row.has_children && !row.expanded => toggle(row.node),
                Key::ArrowRight if row.has_children => activate(rows[active_row + 1].node),
                Key::ArrowLeft if row.expanded => toggle(row.node),
                Key::ArrowLeft => {
                    if let Some(parent) = source.node(row.node).parent {
                        activate(parent);
                    }
                }
                Key::Enter => select(row),
                Key::Character(text) if text == " " => select(row),
                _ => return,
            }
            event.prevent_default();
        }
    };

    // The multi-scale laboratories have two kinds of vocabularies.
    let end = source.0.general_end();
    let split = rows.partition_point(|row| end.is_none_or(|end| row.node < end));
    let groups = [
        ("relmo.tree.general", 0, &rows[..split]),
        ("relmo.tree.domains", split, &rows[split..]),
    ];

    rsx! {
        div {
            id: "tree",
            class: "tree",
            role: "tree",
            tabindex: "0",
            "aria-label": i18n.t("keywords.thesaurus.title"),
            "aria-activedescendant": rows.get(active_row).map(|row| row_id(row.node)),
            onkeydown,
            for (name , start , rows) in groups {
                if !rows.is_empty() {
                    div {
                        key: "{name}",
                        role: if end.is_some() { "group" } else { "none" },
                        "aria-label": end.map(|_| i18n.t(name)),
                        if end.is_some() {
                            p { class: "tree-heading", "aria-hidden": "true", {i18n.t(name)} }
                        }
                        for (index , row) in rows.iter().copied().enumerate() {
                            TreeRow {
                                key: "{row.node}",
                                row,
                                text: source.0.node(row.node).text.clone(),
                                description: source.0.node(row.node).description.clone(),
                                active: start + index == active_row,
                                hit: matches.read().as_ref().is_some_and(|matches| matches.contains(row.node)),
                                checked: chosen.read().contains(&row.node),
                                can_choose: can_choose(row.node),
                                ontoggle: move |()| {
                                    active.set(row.node);
                                    toggle(row.node);
                                },
                                onselect: move |()| {
                                    active.set(row.node);
                                    onselect.call(row.node);
                                },
                            }
                        }
                    }
                }
            }
        }
    }
}

fn row_id(node: usize) -> String {
    format!("tree-row-{node}")
}

/// As in ELMO, a click on a concept with children opens it. The box selects it,
/// and so does a click with Ctrl or Cmd. The names of vocabularies have no box.
#[component]
fn TreeRow(
    row: Row,
    text: String,
    description: String,
    active: bool,
    hit: bool,
    checked: bool,
    /// Whether it is a concept and not just the name of a vocabulary.
    can_choose: bool,
    ontoggle: EventHandler<()>,
    onselect: EventHandler<()>,
) -> Element {
    let arrow = if row.expanded {
        "size-4 rotate-90"
    } else {
        "size-4"
    };
    rsx! {
        div {
            id: row_id(row.node),
            class: "tree-row",
            role: "treeitem",
            style: "--level: {row.level}",
            title: Some(description).filter(|text| !text.is_empty()),
            "data-active": "{active}",
            "data-hit": "{hit}",
            "aria-level": "{row.level}",
            "aria-posinset": "{row.position}",
            "aria-setsize": "{row.siblings}",
            "aria-expanded": row.has_children.then(|| row.expanded.to_string()),
            "aria-checked": can_choose.then(|| checked.to_string()),
            onclick: move |event| {
                let modifiers = event.modifiers();
                let wants_selection = can_choose && (modifiers.ctrl() || modifiers.meta());
                if !can_choose || (row.has_children && !wants_selection) {
                    ontoggle.call(());
                } else {
                    onselect.call(());
                }
            },
            span { class: "tree-arrow",
                if row.has_children {
                    Glyph { icon: Icon::ChevronRight, class: arrow }
                }
            }
            if can_choose {
                span {
                    class: "tree-box",
                    "data-checked": "{checked}",
                    onclick: move |event| {
                        event.stop_propagation();
                        onselect.call(());
                    },
                    if checked {
                        Glyph { icon: Icon::Check, class: "size-4" }
                    }
                }
            }
            span { class: "tree-text", "{text}" }
        }
    }
}
