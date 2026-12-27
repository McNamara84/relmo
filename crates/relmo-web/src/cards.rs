//! Cards that can be sorted, opened and removed: people and related works.

use dioxus::prelude::*;
use dioxus::web::WebEventExt;
use relmo_core::list::Rows;

use crate::browser;
use crate::form::Form;
use crate::i18n::I18n;
use crate::icons::{Glyph, Icon};
use crate::ui::{Assistant, ICON_BUTTON};

/// Space between two cards in pixels, `gap-3` in the style sheet.
const GAP: f64 = 12.0;
/// Closer to the edge of the window than this, dragging scrolls the page.
const SCROLL_EDGE: f64 = 80.0;

/// A card on its way to a new place. Positions are measured from the top of the page.
#[derive(Clone, Debug, PartialEq)]
struct Drag {
    id: u32,
    from: usize,
    to: usize,
    start: f64,
    offset: f64,
    height: f64,
    centres: Vec<f64>,
}

impl Drag {
    fn begin(cards: Cards, id: u32, page_y: f64) -> Option<Self> {
        let scroll = browser::window().scroll_y().unwrap_or_default();
        let ids = cards.ids.call(());
        let boxes: Vec<_> = ids
            .iter()
            .filter_map(|id| browser::element(&cards.part(*id, "")))
            .map(|card| card.get_bounding_client_rect())
            .collect();
        let from = ids.iter().position(|other| *other == id)?;
        Some(Self {
            id,
            from,
            to: from,
            start: page_y,
            offset: 0.0,
            height: boxes.get(from)?.height(),
            centres: boxes
                .iter()
                .map(|card| card.top() + scroll + card.height() / 2.0)
                .collect(),
        })
    }

    fn move_to(&mut self, page_y: f64) {
        self.offset = page_y - self.start;
        // The leading edge decides, so that a tall card can still pass a small one.
        let half = self.height / 2.0;
        let centre = self.centres[self.from] + self.offset;
        self.to = self
            .centres
            .iter()
            .enumerate()
            .filter(|&(index, &other)| match index.cmp(&self.from) {
                std::cmp::Ordering::Less => centre - half > other,
                std::cmp::Ordering::Equal => false,
                std::cmp::Ordering::Greater => centre + half > other,
            })
            .count();
    }

    /// How far a card moves aside, or follows the pointer.
    fn shift(&self, index: usize) -> f64 {
        let step = self.height + GAP;
        if index == self.from {
            self.offset
        } else if index > self.from && index <= self.to {
            -step
        } else if index < self.from && index >= self.to {
            step
        } else {
            0.0
        }
    }
}

/// What the cards of one list share.
#[derive(Clone, Copy, PartialEq)]
pub struct Cards {
    /// The start of the ids of all elements that belong to a card.
    prefix: &'static str,
    /// The group in the language files with the names of the buttons.
    texts: &'static str,
    /// The button that adds an entry. It gets the focus when the last entry is gone.
    add_button: &'static str,
    ids: Callback<(), Vec<u32>>,
    name: Callback<u32, String>,
    reorder: Callback<(u32, usize), Option<usize>>,
    /// Gets the text that says so.
    delete: Callback<(u32, String)>,
    drag: Signal<Option<Drag>>,
    form: Form,
    assistant: Assistant,
    i18n: I18n,
}

/// Connects cards with their list. `name` is what a card is called, empty if it has no
/// name yet.
pub fn use_cards<T: 'static>(
    rows: Signal<Rows<T>>,
    prefix: &'static str,
    texts: &'static str,
    add_button: &'static str,
    name: fn(&T) -> String,
) -> Cards {
    let mut rows = rows;
    let i18n = use_context::<I18n>();
    let form = use_context::<Form>();
    let assistant = use_context::<Assistant>();
    Cards {
        prefix,
        texts,
        add_button,
        ids: use_callback(move |()| rows.peek().iter().map(|row| row.id).collect()),
        name: use_callback(move |id| {
            let name = rows.peek().get(id).map(name);
            let name = name.filter(|name| !name.is_empty());
            name.unwrap_or_else(|| i18n.t("relmo.entry.unnamed"))
        }),
        reorder: use_callback(move |(id, index)| rows.write().move_to(id, index)),
        delete: use_callback(move |(id, text)| {
            let toggle = format!("{prefix}-{id}-toggle");
            assistant.remove_entry(form, rows, id, text, toggle);
        }),
        drag: use_signal(|| None),
        form,
        assistant,
        i18n,
    }
}

impl Cards {
    fn part(self, id: u32, part: &str) -> String {
        let hyphen = if part.is_empty() { "" } else { "-" };
        format!("{}-{id}{hyphen}{part}", self.prefix)
    }

    fn text(self, key: &str) -> String {
        let own = format!("{}.{key}", self.texts);
        // ELMO cannot move related works by button, so its language files lack the texts.
        if self.i18n.has(&own) {
            self.i18n.t(&own)
        } else {
            self.i18n.t(&format!("relmo.entry.{key}"))
        }
    }

    pub fn is_open(self, id: u32) -> bool {
        self.form.opened.read().contains(&self.part(id, ""))
    }

    fn toggle(mut self, id: u32) {
        let card = self.part(id, "");
        let mut opened = self.form.opened.write();
        if !opened.remove(&card) {
            opened.insert(card);
        }
    }

    /// Opens an entry that was just added and moves the focus into it.
    pub fn begin(mut self, id: u32, field: &str) {
        self.form.open(self.prefix, id);
        let position = self.ids.call(()).len().to_string();
        let message = (self.i18n).fill("relmo.entry.added", &[("position", &position)]);
        self.assistant.announce(message);
        self.assistant.focus(self.part(id, field));
    }

    fn remove(mut self, id: u32) {
        let name = self.name.call(id);
        let position = self.position(id).unwrap_or_default();
        let text = self.i18n.fill("relmo.entry.removed", &[("name", &name)]);
        self.delete.call((id, text));
        // The focus would otherwise fall back to the top of the page.
        let ids = self.ids.call(());
        let next = ids.get(position).or(ids.last());
        self.assistant.focus(match next {
            Some(next) => self.part(*next, "toggle"),
            None => self.add_button.to_owned(),
        });
    }

    fn position(self, id: u32) -> Option<usize> {
        self.ids.call(()).iter().position(|other| *other == id)
    }

    /// Moves a card and keeps the focus on the control that was used.
    fn move_to(mut self, id: u32, index: usize, focus: &str) {
        let before = self.position(id);
        let Some(position) = self.reorder.call((id, index)) else {
            return;
        };
        if before == Some(position) {
            return;
        }
        let count = self.ids.call(()).len();
        self.assistant.announce(self.i18n.fill(
            "relmo.entry.moved",
            &[
                ("name", &self.name.call(id)),
                ("position", &(position + 1).to_string()),
                ("count", &count.to_string()),
            ],
        ));
        // At the end of the list the used button is disabled and cannot keep the focus.
        let part = match focus {
            "up" if position == 0 => "down",
            "down" if position + 1 == count => "up",
            other => other,
        };
        self.assistant.focus(self.part(id, part));
    }

    fn move_by(self, id: u32, up: bool, focus: &str) {
        let Some(position) = self.position(id) else {
            return;
        };
        if up && position > 0 {
            self.move_to(id, position - 1, focus);
        } else if !up {
            self.move_to(id, position + 1, focus);
        }
    }
}

#[component]
pub fn Card(
    cards: Cards,
    id: u32,
    index: usize,
    count: usize,
    name: String,
    /// What is visible while the card is closed.
    summary: Element,
    /// The fields.
    children: Element,
) -> Element {
    let is_open = cards.is_open(id);
    let arrow = if is_open {
        "size-5 rotate-180"
    } else {
        "size-5"
    };
    let (style, moving) = match cards.drag.read().as_ref() {
        Some(drag) => (
            format!("transform: translateY({}px)", drag.shift(index)),
            if drag.id == id { "self" } else { "aside" },
        ),
        // An empty style would leave the last position in place.
        None => ("transform: none".to_owned(), "no"),
    };
    let up = cards.text("moveEntryUp");
    let down = cards.text("moveEntryDown");
    let edit = cards.text("editEntry");
    let remove = cards.text("removeEntry");

    rsx! {
        li {
            id: cards.part(id, ""),
            class: "card",
            style,
            "data-moving": moving,
            "aria-label": "{name}",
            role: "listitem",
            div { class: "card-header",
                DragHandle { cards, id, name: name.clone() }
                {summary}
                div { class: "card-actions",
                    button {
                        id: cards.part(id, "up"),
                        r#type: "button",
                        class: ICON_BUTTON,
                        disabled: index == 0,
                        "aria-label": "{up}: {name}",
                        title: "{up}",
                        onclick: move |_| cards.move_by(id, true, "up"),
                        Glyph { icon: Icon::ArrowUp }
                    }
                    button {
                        id: cards.part(id, "down"),
                        r#type: "button",
                        class: ICON_BUTTON,
                        disabled: index + 1 == count,
                        "aria-label": "{down}: {name}",
                        title: "{down}",
                        onclick: move |_| cards.move_by(id, false, "down"),
                        Glyph { icon: Icon::ArrowDown }
                    }
                    button {
                        id: cards.part(id, "toggle"),
                        r#type: "button",
                        class: ICON_BUTTON,
                        "aria-expanded": "{is_open}",
                        "aria-controls": cards.part(id, "details"),
                        "aria-label": "{edit}: {name}",
                        title: if is_open { cards.text("collapseEntry") } else { edit },
                        onclick: move |_| cards.toggle(id),
                        Glyph { icon: Icon::ChevronDown, class: arrow }
                    }
                    button {
                        r#type: "button",
                        class: "{ICON_BUTTON} icon-button-danger",
                        "aria-label": "{remove}: {name}",
                        title: "{remove}",
                        onclick: move |_| cards.remove(id),
                        Glyph { icon: Icon::Trash }
                    }
                }
            }
            div { id: cards.part(id, "details"), hidden: !is_open,
                if is_open {
                    div { class: "card-details",
                        div { class: "fields", {children} }
                    }
                }
            }
        }
    }
}

/// Drag with mouse, pen or finger, or press the arrow keys.
#[component]
fn DragHandle(cards: Cards, id: u32, name: String) -> Element {
    let mut drag = cards.drag;
    let mut finish = move |commit: bool| {
        let Some(done) = drag.write().take() else {
            return;
        };
        if commit && done.from != done.to {
            cards.move_to(done.id, done.to, "handle");
        }
    };

    rsx! {
        button {
            id: cards.part(id, "handle"),
            r#type: "button",
            class: "drag-handle",
            "aria-label": format!("{}: {name}", cards.text("dragHandle")),
            title: cards.i18n.t("relmo.entry.dragHint"),
            onpointerdown: move |event| {
                let event = event.as_web_event();
                if event.button() != 0 {
                    return;
                }
                // Dioxus listens at the root, so the event does not name the handle.
                if let Some(handle) = browser::element(&cards.part(id, "handle")) {
                    let _ = handle.set_pointer_capture(event.pointer_id());
                }
                drag.set(Drag::begin(cards, id, page_y(&event)));
            },
            onpointermove: move |event| {
                if drag.read().is_none() {
                    return;
                }
                let event = event.as_web_event();
                scroll_near_edge(f64::from(event.client_y()));
                if let Some(drag) = drag.write().as_mut() {
                    drag.move_to(page_y(&event));
                }
            },
            onpointerup: move |_| finish(true),
            onpointercancel: move |_| finish(false),
            onkeydown: move |event| {
                match event.key() {
                    Key::ArrowUp => cards.move_by(id, true, "handle"),
                    Key::ArrowDown => cards.move_by(id, false, "handle"),
                    Key::Escape if drag.read().is_some() => finish(false),
                    _ => return,
                }
                event.prevent_default();
            },
            Glyph { icon: Icon::GripVertical }
        }
    }
}

fn page_y(event: &web_sys::PointerEvent) -> f64 {
    f64::from(event.client_y()) + browser::window().scroll_y().unwrap_or_default()
}

fn scroll_near_edge(client_y: f64) {
    let window = browser::window();
    let height = window
        .inner_height()
        .ok()
        .and_then(|height| height.as_f64())
        .unwrap_or_default();
    let step = if client_y < SCROLL_EDGE {
        -16.0
    } else if client_y > height - SCROLL_EDGE {
        16.0
    } else {
        return;
    };
    window.scroll_by_with_x_and_y(0.0, step);
}
