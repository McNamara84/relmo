//! Keywords from a thesaurus: the chosen ones as tags, the tree in a dialog.

use std::collections::HashSet;
use std::rc::Rc;

use dioxus::prelude::*;
use relmo_core::thesaurus::{Matches, Row, Thesaurus};
use web_sys::{ScrollIntoViewOptions, ScrollLogicalPosition};

use crate::browser;
use crate::i18n::{I18n, fetch_text};
use crate::icons::{Glyph, Icon};
use crate::ui::{Assistant, BUTTON, BUTTON_PRIMARY, Dialog, ICON_BUTTON, Section};

const VOCABULARY: &str = "data/thesauri/msl-vocabularies.json";
/// A single letter matches nearly everything and would only slow the tree down.
const SHORTEST_SEARCH: usize = 2;
/// Rows that Page Up and Page Down pass.
const PAGE: usize = 10;

#[derive(Clone, Debug, PartialEq)]
struct Keyword {
    /// Address of the concept.
    id: String,
    text: String,
    path: String,
}

#[component]
pub fn Keywords() -> Element {
    let i18n = use_context::<I18n>();
    let mut assistant = use_context::<Assistant>();
    let selected = use_signal(Vec::<Keyword>::new);
    let mut open = use_signal(|| false);

    rsx! {
        Section { id: "keywords", title: i18n.t("keywords.mslKeywords"),
            if selected.read().is_empty() {
                p { class: "empty", {i18n.t("relmo.empty.keywords")} }
            } else {
                Tags { selected, focus_after: "keywords-open" }
            }
            button {
                id: "keywords-open",
                r#type: "button",
                class: "{BUTTON} mt-4",
                "aria-haspopup": "dialog",
                onclick: move |_| open.set(true),
                Glyph { icon: Icon::Tree }
                {i18n.t("keywords.thesaurus.button")}
            }
        }
        if open() {
            TreeDialog {
                selected,
                onclose: move |_| {
                    open.set(false);
                    assistant.focus("keywords-open");
                },
            }
        }
    }
}

/// Chosen keywords with their place in the thesaurus.
#[component]
fn Tags(selected: Signal<Vec<Keyword>>, focus_after: &'static str) -> Element {
    let i18n = use_context::<I18n>();
    let mut assistant = use_context::<Assistant>();
    let mut selected = selected;
    let keywords = selected.read().clone();
    rsx! {
        ul { class: "flex flex-wrap gap-2", role: "list",
            for keyword in keywords {
                li { key: "{keyword.id}", class: "tag", title: "{keyword.path}",
                    span { class: "min-w-0 break-words",
                        if let Some((parents, _)) = keyword.path.rsplit_once(" > ") {
                            span { class: "tag-path", {format!("{} › ", parents.replace(" > ", " › "))} }
                        }
                        span { "{keyword.text}" }
                    }
                    button {
                        r#type: "button",
                        class: "tag-remove",
                        "aria-label": i18n.fill("relmo.tree.remove", &[("name", &keyword.text)]),
                        onclick: move |_| {
                            selected.write().retain(|other| other.id != keyword.id);
                            assistant.focus(focus_after);
                        },
                        Glyph { icon: Icon::Close, class: "size-4" }
                    }
                }
            }
        }
    }
}

#[component]
fn TreeDialog(selected: Signal<Vec<Keyword>>, onclose: EventHandler<()>) -> Element {
    let i18n = use_context::<I18n>();
    let mut thesaurus = use_resource(|| async {
        let text = fetch_text(VOCABULARY).await?;
        Thesaurus::parse(&text)
            .map(Rc::new)
            .map_err(|error| error.to_string())
    });
    let count = selected.read().len().to_string();
    let loaded = thesaurus.read().clone();

    rsx! {
        Dialog {
            id: "keywords-dialog",
            title: i18n.t("relmo.tree.title"),
            class: "dialog-tall",
            onclose,
            footer: rsx! {
                span { class: "mr-auto text-sm text-muted", role: "status",
                    {i18n.fill("relmo.tree.selectedCount", &[("count", &count)])}
                }
                button { r#type: "button", class: BUTTON_PRIMARY, onclick: move |_| onclose.call(()),
                    {i18n.t("relmo.tree.done")}
                }
            },
            match loaded {
                None => rsx! {
                    p { class: "empty", role: "status", {i18n.t("relmo.loading")} }
                },
                Some(Err(_)) => rsx! {
                    div { class: "notice notice-danger", role: "alert",
                        p { {i18n.t("relmo.tree.failed")} }
                        button { r#type: "button", class: "{BUTTON} mt-3", onclick: move |_| thesaurus.restart(),
                            {i18n.t("relmo.tree.retry")}
                        }
                    }
                },
                Some(Ok(thesaurus)) => rsx! {
                    Browser { thesaurus: Shared(thesaurus), selected }
                },
            }
        }
    }
}

/// Compares by identity, because comparing thousands of concepts on every key
/// press would be noticeable.
#[derive(Clone)]
struct Shared(Rc<Thesaurus>);

impl PartialEq for Shared {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// Search field, tree and the chosen keywords.
#[component]
fn Browser(thesaurus: Shared, selected: Signal<Vec<Keyword>>) -> Element {
    let i18n = use_context::<I18n>();
    let mut assistant = use_context::<Assistant>();
    let mut query = use_signal(String::new);
    // While searching everything is open at first, so both views remember their own changes.
    let opened = use_signal(HashSet::<usize>::new);
    let mut closed_in_search = use_signal(HashSet::<usize>::new);

    let source = thesaurus.clone();
    let matches = use_memo(move || {
        let query = query.read();
        if query.trim().chars().count() < SHORTEST_SEARCH {
            return None;
        }
        source.0.search(&query)
    });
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
                thesaurus,
                matches,
                toggled: if hits.is_some() { closed_in_search } else { opened },
                selected,
            }
            if !selected.read().is_empty() {
                div { class: "tree-selection",
                    h3 { class: "mb-2 text-sm font-semibold", {i18n.t("relmo.tree.selected")} }
                    Tags { selected, focus_after: "tree" }
                }
            }
        }
    }
}

/// The tree itself. It holds the focus and names the active row, so that rows can
/// come and go without the focus getting lost.
#[component]
fn Tree(
    thesaurus: Shared,
    matches: ReadSignal<Option<Matches>>,
    toggled: Signal<HashSet<usize>>,
    selected: Signal<Vec<Keyword>>,
) -> Element {
    let i18n = use_context::<I18n>();
    let mut toggled = toggled;
    let mut selected = selected;
    let mut active = use_signal(|| 0_usize);

    let rows = thesaurus.0.rows(&toggled.read(), matches.read().as_ref());
    let chosen: HashSet<String> = selected
        .read()
        .iter()
        .map(|keyword| keyword.id.clone())
        .collect();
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
    let source = thesaurus.0.clone();
    let select = move |node: usize| {
        if !source.is_selectable(node) {
            return;
        }
        let id = source.node(node).id.clone();
        let mut selected = selected.write();
        match selected.iter().position(|keyword| keyword.id == id) {
            Some(index) => {
                selected.remove(index);
            }
            None => selected.push(Keyword {
                id,
                text: source.node(node).text.clone(),
                path: source.path(node),
            }),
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

    let onkeydown = {
        let rows = rows.clone();
        let source = thesaurus.0.clone();
        let mut select = select.clone();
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
                Key::Enter if row.has_children && !source.is_selectable(row.node) => {
                    toggle(row.node);
                }
                Key::Enter => select(row.node),
                Key::Character(text) if text == " " => select(row.node),
                _ => return,
            }
            event.prevent_default();
        }
    };

    rsx! {
        div {
            id: "tree",
            class: "tree",
            role: "tree",
            tabindex: "0",
            "aria-label": i18n.t("relmo.tree.title"),
            "aria-activedescendant": rows.get(active_row).map(|row| row_id(row.node)),
            onkeydown,
            for (index , row) in rows.iter().copied().enumerate() {
                TreeRow {
                    key: "{row.node}",
                    row,
                    text: thesaurus.0.node(row.node).text.clone(),
                    description: thesaurus.0.node(row.node).description.clone(),
                    active: index == active_row,
                    hit: matches.read().as_ref().is_some_and(|matches| matches.contains(row.node)),
                    checked: thesaurus.0.is_selectable(row.node).then(|| chosen.contains(&thesaurus.0.node(row.node).id)),
                    ontoggle: move |()| {
                        active.set(row.node);
                        toggle(row.node);
                    },
                    onselect: {
                        let mut select = select.clone();
                        move |()| {
                            active.set(row.node);
                            select(row.node);
                        }
                    },
                }
            }
        }
    }
}

fn row_id(node: usize) -> String {
    format!("tree-row-{node}")
}

/// As in ELMO, a click on a concept with children opens it. The box selects it,
/// and so does a click with Ctrl or Cmd.
#[component]
fn TreeRow(
    row: Row,
    text: String,
    description: String,
    active: bool,
    hit: bool,
    /// `None` if the concept only groups others.
    checked: Option<bool>,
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
            "aria-checked": checked.map(|checked| checked.to_string()),
            onclick: move |event| {
                let modifiers = event.modifiers();
                let wants_selection = modifiers.ctrl() || modifiers.meta();
                if row.has_children && !wants_selection {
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
            if let Some(checked) = checked {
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
