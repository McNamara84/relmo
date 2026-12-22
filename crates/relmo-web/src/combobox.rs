//! A text field that suggests entries of a list, and tags for what was chosen.

use dioxus::prelude::*;
use web_sys::{ScrollIntoViewOptions, ScrollLogicalPosition};

use crate::browser;
use crate::i18n::I18n;
use crate::icons::{Glyph, Icon};

/// A line in the list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Suggestion {
    pub text: String,
    /// Smaller text below.
    pub detail: String,
    /// Whether it was chosen before. `None` where that does not matter.
    pub is_chosen: Option<bool>,
}

/// An input with a list of suggestions, after the pattern of the WAI-ARIA Authoring
/// Practices: the focus stays in the input, the arrow keys move through the list.
#[component]
pub fn Combobox(
    id: String,
    /// Names the list, and the input if it has no label of its own.
    label: String,
    #[props(default)] has_label: bool,
    value: String,
    suggestions: Vec<Suggestion>,
    /// What to tell instead of or below the suggestions.
    #[props(default)]
    status: Option<String>,
    oninput: EventHandler<String>,
    onchoose: EventHandler<usize>,
    /// Enter without a chosen line.
    #[props(default)]
    onenter: Option<EventHandler<()>>,
    #[props(default)] onfocus: Option<EventHandler<()>>,
    #[props(default)] onleave: Option<EventHandler<()>>,
    /// Whether the list opens without any text and stays open after choosing.
    #[props(default)]
    is_menu: bool,
    #[props(default)] placeholder: Option<String>,
    #[props(default)] described_by: Option<String>,
    #[props(default)] is_invalid: bool,
    #[props(default)] is_required: bool,
) -> Element {
    let i18n = use_context::<I18n>();
    let mut open = use_signal(|| false);
    let mut active = use_signal(|| None::<usize>);
    let count = suggestions.len();
    let active_line = active().filter(|index| *index < count);
    let is_open = open() && (count > 0 || status.is_some());
    let line_id = {
        let id = id.clone();
        move |index: usize| format!("{id}-option-{index}")
    };

    let mut choose = move |index: usize| {
        onchoose.call(index);
        if !is_menu {
            open.set(false);
        }
        if !is_menu {
            active.set(None);
        }
    };
    let mut activate = {
        let line_id = line_id.clone();
        move |index: usize| {
            active.set(Some(index));
            if let Some(line) = browser::element(&line_id(index)) {
                let options = ScrollIntoViewOptions::new();
                options.set_block(ScrollLogicalPosition::Nearest);
                line.scroll_into_view_with_scroll_into_view_options(&options);
            }
        }
    };
    let onkeydown = move |event: KeyboardEvent| {
        match event.key() {
            Key::ArrowDown | Key::ArrowUp if !is_open => {
                open.set(true);
                active.set(None);
            }
            Key::ArrowDown if count > 0 => activate(match active_line {
                Some(index) if index + 1 < count => index + 1,
                _ => 0,
            }),
            Key::ArrowUp if count > 0 => activate(match active_line {
                Some(index) if index > 0 => index - 1,
                _ => count - 1,
            }),
            Key::Enter => match active_line.filter(|_| is_open) {
                Some(index) => choose(index),
                None => {
                    if let Some(onenter) = onenter {
                        onenter.call(());
                        open.set(false);
                    }
                }
            },
            Key::Escape if is_open => {
                open.set(false);
                active.set(None);
            }
            _ => return,
        }
        // Escape would also close the dialog around this.
        event.prevent_default();
    };

    rsx! {
        div { class: "combobox",
            input {
                id: "{id}",
                class: "input",
                r#type: "text",
                role: "combobox",
                value: "{value}",
                placeholder,
                autocomplete: "off",
                spellcheck: "false",
                "aria-label": (!has_label).then(|| label.clone()),
                "aria-autocomplete": "list",
                "aria-expanded": "{is_open}",
                "aria-controls": "{id}-list",
                "aria-activedescendant": active_line.filter(|_| is_open).map(&line_id),
                "aria-describedby": described_by,
                "aria-invalid": if is_invalid { "true" },
                "aria-required": if is_required { "true" },
                oninput: move |event| {
                    oninput.call(event.value());
                    active.set(None);
                    open.set(true);
                },
                onclick: move |_| {
                    if is_menu {
                        open.set(true);
                    }
                },
                onfocus: move |_| {
                    if let Some(onfocus) = onfocus {
                        onfocus.call(());
                    }
                },
                onblur: move |_| {
                    open.set(false);
                    active.set(None);
                    if let Some(onleave) = onleave {
                        onleave.call(());
                    }
                },
                onkeydown,
            }
            div {
                class: "combobox-list",
                hidden: !is_open,
                // Otherwise the input would lose the focus and close the list.
                onmousedown: move |event| event.prevent_default(),
                ul { id: "{id}-list", role: "listbox", "aria-label": "{label}",
                    for (index , suggestion) in suggestions.into_iter().enumerate() {
                        li {
                            key: "{index}",
                            id: line_id(index),
                            class: "combobox-line",
                            role: "option",
                            "aria-selected": suggestion.is_chosen.unwrap_or(active_line == Some(index)).to_string(),
                            "data-active": (active_line == Some(index)).to_string(),
                            onclick: move |_| choose(index),
                            if let Some(is_chosen) = suggestion.is_chosen {
                                span { class: "tree-box", "data-checked": "{is_chosen}",
                                    if is_chosen {
                                        Glyph { icon: Icon::Check, class: "size-4" }
                                    }
                                }
                            }
                            span { class: "min-w-0 break-words",
                                "{suggestion.text}"
                                if !suggestion.detail.is_empty() {
                                    span { class: "block text-sm text-muted", "{suggestion.detail}" }
                                }
                            }
                        }
                    }
                }
                if let Some(status) = &status {
                    p { class: "px-3 py-2 text-sm text-muted", "{status}" }
                }
            }
            p { class: "sr-only", role: "status",
                if is_open {
                    match (&status, count) {
                        (Some(status), 0) => status.clone(),
                        (_, 1) => i18n.t("relmo.tree.resultOne"),
                        (_, count) => i18n.fill("relmo.tree.results", &[("count", &count.to_string())]),
                    }
                }
            }
        }
    }
}

/// Something that was chosen or typed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tag {
    /// Tells tags with the same text apart.
    pub key: String,
    /// Where the entry stands in its list, in front of the text.
    pub path: String,
    pub text: String,
}

#[component]
pub fn Tags(tags: Vec<Tag>, onremove: EventHandler<usize>) -> Element {
    let i18n = use_context::<I18n>();
    if tags.is_empty() {
        return rsx! {};
    }
    rsx! {
        ul { class: "flex flex-wrap gap-2", role: "list",
            for (index , tag) in tags.into_iter().enumerate() {
                li { key: "{tag.key}", class: "tag",
                    span { class: "min-w-0 break-words",
                        if !tag.path.is_empty() {
                            span { class: "tag-path", "{tag.path} " }
                        }
                        span { "{tag.text}" }
                    }
                    button {
                        r#type: "button",
                        class: "tag-remove",
                        "aria-label": i18n.fill("relmo.tree.remove", &[("name", &tag.text)]),
                        onclick: move |_| onremove.call(index),
                        Glyph { icon: Icon::Close, class: "size-4" }
                    }
                }
            }
        }
    }
}
