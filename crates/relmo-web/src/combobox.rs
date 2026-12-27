//! A text field that suggests entries of a list, and tags for what was chosen.

use dioxus::prelude::*;
use web_sys::{ScrollIntoViewOptions, ScrollLogicalPosition};

use crate::browser;
use crate::form::Form;
use crate::i18n::I18n;
use crate::icons::{Glyph, Icon};
use crate::ui::{ErrorText, described_by};

/// A line in the list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Suggestion {
    pub text: String,
    /// Smaller text below.
    pub detail: String,
    /// Whether it was chosen before. `None` where that does not matter.
    pub is_chosen: Option<bool>,
    /// The heading that this line belongs to. Lines of the same group follow one another.
    pub group: String,
}

/// The text in a search field that only takes entries of its list. Whoever leaves something
/// else behind has to hear that the dataset does not contain it.
#[derive(Clone, Copy, PartialEq)]
pub struct SearchText {
    form: Form,
    id: CopyValue<String>,
    was_left: Signal<bool>,
    /// Whether this text has led to an entry already.
    was_used: Signal<bool>,
}

pub fn use_search_text(id: &str) -> SearchText {
    let form = use_context::<Form>();
    let id = id.to_owned();
    let text = SearchText {
        form,
        id: use_hook(|| CopyValue::new(id)),
        was_left: use_signal(|| false),
        was_used: use_signal(|| false),
    };
    // A field that is gone cannot be emptied any more.
    use_drop(move || {
        let id = text.id.peek().clone();
        let mut searches = form.searches;
        if searches.peek().contains_key(&id) {
            searches.write().remove(&id);
        }
    });
    text
}

impl SearchText {
    pub fn read(self) -> String {
        let searches = self.form.searches.read();
        searches.get(&*self.id.peek()).cloned().unwrap_or_default()
    }

    pub fn write(mut self, text: String) {
        let id = self.id.peek().clone();
        self.was_left.set(false);
        self.was_used.set(false);
        if text.is_empty() {
            self.form.searches.write().remove(&id);
        } else {
            self.form.searches.write().insert(id, text);
        }
    }

    /// Call this after an entry was chosen, if the text stays for the next one.
    pub fn has_led_to_entry(mut self) {
        self.was_used.set(true);
    }

    pub async fn leave(mut self) {
        browser::pointer_released().await;
        // The field may be gone by now.
        if self.was_used.try_peek().is_ok_and(|was_used| *was_used) {
            self.write(String::new());
        } else if let Ok(mut was_left) = self.was_left.try_write() {
            *was_left = true;
        }
    }

    /// Whether it is time to say that nothing has come of this text.
    pub fn is_pending(self) -> bool {
        !self.read().trim().is_empty() && ((self.was_left)() || (self.form.is_checked)())
    }

    pub fn described_by(self) -> Option<String> {
        described_by(&self.id.peek(), self.is_pending(), false)
    }
}

/// What the list of a search field says as long as the text is too short. Nobody can know
/// otherwise why there is no result.
pub fn too_short(i18n: I18n, text: &str, shortest: usize) -> Option<String> {
    let length = text.trim().chars().count();
    let count = [("count", &*shortest.to_string())];
    (0 < length && length < shortest).then(|| i18n.fill("relmo.list.tooShort", &count))
}

/// Says below a search field that its text is not part of the dataset.
#[component]
pub fn PendingSearch(
    text: SearchText,
    /// Key of what to say.
    #[props(default = "relmo.list.pending")]
    message: &'static str,
) -> Element {
    let i18n = use_context::<I18n>();
    if !text.is_pending() {
        return rsx! {};
    }
    let id = text.id.peek().clone();
    rsx! {
        ErrorText { id, text: i18n.fill(message, &[("text", text.read().trim())]) }
    }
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
    /// How many entries fit, if that may be more than the list shows.
    #[props(default)]
    total: usize,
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
    let numbers = [("shown", count.to_string()), ("total", total.to_string())];
    let numbers = numbers
        .each_ref()
        .map(|(name, number)| (*name, number.as_str()));
    let more = (count > 0 && total > count).then(|| i18n.fill("relmo.list.more", &numbers));
    // Several of them can be chosen, where they show whether they are.
    let has_choices = suggestions.iter().any(|it| it.is_chosen.is_some());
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

    // The lines of a group with their positions in the whole list.
    let lines: Vec<_> = suggestions.into_iter().enumerate().collect();
    let groups = lines.chunk_by(|(_, one), (_, other)| one.group == other.group);
    let groups: Vec<_> = groups.map(<[_]>::to_vec).collect();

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
                div {
                    id: "{id}-list",
                    role: "listbox",
                    // The arrow keys scroll the list from the input. Without this, some browsers
                    // also stop here with Tab, which closes the list below the focus.
                    tabindex: "-1",
                    "aria-label": "{label}",
                    "aria-multiselectable": if has_choices { "true" },
                    for lines in groups {
                        LineGroup { key: "{lines[0].1.group}", name: lines[0].1.group.clone(),
                            for (index , suggestion) in lines {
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
                    }
                }
                for text in status.iter().chain(&more) {
                    p { class: "px-3 py-2 text-sm text-muted", "{text}" }
                }
            }
            p { class: "sr-only", role: "status",
                if is_open {
                    match (&status, count) {
                        (Some(status), 0) => status.clone(),
                        _ if more.is_some() => more.unwrap_or_default(),
                        (_, 1) => i18n.t("relmo.tree.resultOne"),
                        (_, count) => i18n.fill("relmo.tree.results", &[("count", &count.to_string())]),
                    }
                }
            }
        }
    }
}

/// Lines below a common heading, or without one if the group has no name.
#[component]
fn LineGroup(name: String, children: Element) -> Element {
    let has_name = !name.is_empty();
    rsx! {
        ul {
            role: if has_name { "group" } else { "none" },
            "aria-label": has_name.then(|| name.clone()),
            if has_name {
                li { class: "combobox-group", role: "none", "aria-hidden": "true", "{name}" }
            }
            {children}
        }
    }
}

/// Something that was chosen or typed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tag {
    /// Tells tags with the same text apart.
    pub key: String,
    /// The way to the entry in its list. Tags with the same one stand together.
    pub path: String,
    pub text: String,
}

/// Everything that was chosen, with the way to it only once for all that have the same.
#[component]
pub fn Tags(tags: Vec<Tag>, onremove: EventHandler<usize>) -> Element {
    let mut groups: Vec<(String, Vec<(usize, Tag)>)> = Vec::new();
    for (index, tag) in tags.into_iter().enumerate() {
        match groups.iter_mut().find(|(path, _)| *path == tag.path) {
            Some((_, group)) => group.push((index, tag)),
            None => groups.push((tag.path.clone(), vec![(index, tag)])),
        }
    }
    rsx! {
        for (path , tags) in groups {
            div { key: "{path}", class: "tag-group",
                if !path.is_empty() {
                    // Names the list.
                    span { class: "tag-path", "aria-hidden": "true", "{path}" }
                }
                ul { class: "tags", role: "list", "aria-label": (!path.is_empty()).then(|| path.clone()),
                    for (index , tag) in tags {
                        TagItem { key: "{tag.key}", tag, onremove: move |()| onremove.call(index) }
                    }
                }
            }
        }
    }
}

#[component]
fn TagItem(tag: Tag, onremove: EventHandler<()>) -> Element {
    let i18n = use_context::<I18n>();
    let Tag { path, text, .. } = tag;
    // Some words are in more than one place.
    let title = (!path.is_empty()).then(|| format!("{path} › {text}"));
    rsx! {
        li { class: "tag", title,
            span { class: "min-w-0 break-words", "{text}" }
            button {
                r#type: "button",
                class: "tag-remove",
                "aria-label": i18n.fill("relmo.tree.remove", &[("name", &text)]),
                onclick: move |_| onremove.call(()),
                Glyph { icon: Icon::Close, class: "size-4" }
            }
        }
    }
}
