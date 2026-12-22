//! Authors: an ordered list of cards for persons and institutions.

use std::collections::HashSet;

use dioxus::prelude::*;
use dioxus::web::WebEventExt;
use relmo_core::authors::AuthorList;
use relmo_core::dataset::{Affiliation, Author, Party, Person};
use relmo_core::orcid;
use relmo_core::validation::Mistake;

use crate::browser;
use crate::i18n::I18n;
use crate::icons::{Glyph, Icon};
use crate::ui::{Assistant, BUTTON, ICON_BUTTON, Input, Section, TextField};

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
    fn begin(list: &AuthorList, id: u32, page_y: f64) -> Option<Self> {
        let scroll = browser::window().scroll_y().unwrap_or_default();
        let boxes: Vec<_> = list
            .entries()
            .iter()
            .filter_map(|author| browser::element(&card_id(author.id)))
            .map(|card| card.get_bounding_client_rect())
            .collect();
        let from = list.position(id)?;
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

fn card_id(id: u32) -> String {
    format!("author-{id}")
}

/// Shared by the section and its cards.
#[derive(Clone, Copy, PartialEq)]
struct Editor {
    list: Signal<AuthorList>,
    open: Signal<HashSet<u32>>,
    drag: Signal<Option<Drag>>,
    assistant: Assistant,
    i18n: I18n,
}

impl Editor {
    fn name(&self, author: &Author) -> String {
        let name = author.party.display_name();
        if name.is_empty() {
            self.i18n.t("relmo.entry.unnamed")
        } else {
            name
        }
    }

    fn add(mut self, person: bool) {
        let id = if person {
            self.list.write().add_person()
        } else {
            self.list.write().add_institution()
        };
        self.open.write().insert(id);
        let position = self.list.read().len().to_string();
        self.assistant.announce(
            self.i18n
                .fill("relmo.entry.added", &[("position", &position)]),
        );
        self.assistant.focus(if person {
            format!("author-{id}-last-name")
        } else {
            format!("author-{id}-name")
        });
    }

    fn remove(mut self, id: u32) {
        let position = self.list.read().position(id).unwrap_or_default();
        let Some(author) = self.list.write().remove(id) else {
            return;
        };
        self.open.write().remove(&id);
        let name = self.name(&author);
        self.assistant
            .announce(self.i18n.fill("relmo.entry.removed", &[("name", &name)]));
        // The focus would otherwise fall back to the top of the page.
        let next = {
            let list = self.list.read();
            let index = position.min(list.len().saturating_sub(1));
            list.entries()
                .get(index)
                .map(|author| format!("author-{}-toggle", author.id))
        };
        self.assistant
            .focus(next.unwrap_or_else(|| "authors-add-person".to_owned()));
    }

    fn add_affiliation(mut self, id: u32, name: &str) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        if let Some(author) = self.list.write().get_mut(id)
            && !author.affiliations.iter().any(|other| other.name == name)
        {
            author.affiliations.push(Affiliation {
                name: name.to_owned(),
                ror: String::new(),
            });
        }
    }

    /// Moves a card and keeps the focus on the control that was used.
    fn move_to(mut self, id: u32, index: usize, focus: &str) {
        let before = self.list.read().position(id);
        let Some(position) = self.list.write().move_to(id, index) else {
            return;
        };
        if before == Some(position) {
            return;
        }
        let count = self.list.read().len();
        let name = self.list.read().get(id).map(|author| self.name(author));
        self.assistant.announce(self.i18n.fill(
            "relmo.entry.moved",
            &[
                ("name", &name.unwrap_or_default()),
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
        self.assistant.focus(format!("author-{id}-{part}"));
    }

    fn move_by(self, id: u32, up: bool, focus: &str) {
        let Some(position) = self.list.read().position(id) else {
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
pub fn Authors() -> Element {
    let i18n = use_context::<I18n>();
    let assistant = use_context::<Assistant>();
    let list = use_signal(AuthorList::default);
    let open = use_signal(HashSet::new);
    let drag = use_signal(|| None);
    let editor = use_context_provider(|| Editor {
        list,
        open,
        drag,
        assistant,
        i18n,
    });

    let count = list.read().len();
    let contacts = list.read().contacts();
    let label = i18n.t(if count == 1 {
        "authors.entrySingular"
    } else {
        "authors.entryPlural"
    });

    rsx! {
        Section {
            id: "authors",
            title: i18n.t("authors.stackTitle"),
            meta: rsx! {
                span { class: "badge", "{count} {label}" }
                if contacts == 0 {
                    span { class: "badge badge-warning",
                        Glyph { icon: Icon::Warning, class: "size-4" }
                        {i18n.t("authors.contactRequired")}
                    }
                }
            },
            if count == 0 {
                p { class: "empty", {i18n.t("relmo.empty.authors")} }
            } else {
                ol { class: "flex flex-col gap-3", role: "list",
                    for (index , author) in list.read().entries().iter().cloned().enumerate() {
                        AuthorCard { key: "{author.id}", id: author.id, index, count, author: author.value }
                    }
                }
            }
            div { class: "mt-4 flex flex-wrap gap-2",
                button { id: "authors-add-person", r#type: "button", class: BUTTON, onclick: move |_| editor.add(true),
                    Glyph { icon: Icon::AddPerson }
                    {i18n.t("authors.addPerson")}
                }
                button { r#type: "button", class: BUTTON, onclick: move |_| editor.add(false),
                    Glyph { icon: Icon::Institution }
                    {i18n.t("authors.addInstitution")}
                }
            }
        }
    }
}

#[component]
fn AuthorCard(id: u32, index: usize, count: usize, author: Author) -> Element {
    let mut editor = use_context::<Editor>();
    let i18n = editor.i18n;
    let is_open = editor.open.read().contains(&id);
    let name = editor.name(&author);
    let is_person = author.party.is_person();
    let arrow = if is_open {
        "size-5 rotate-180"
    } else {
        "size-5"
    };
    let (style, moving) = match editor.drag.read().as_ref() {
        Some(drag) => (
            format!("transform: translateY({}px)", drag.shift(index)),
            if drag.id == id { "self" } else { "aside" },
        ),
        // An empty style would leave the last position in place.
        None => ("transform: none".to_owned(), "no"),
    };

    rsx! {
        li { id: card_id(id), class: "card", style, "data-moving": moving, "aria-label": "{name}", role: "listitem",
            div { class: "card-header",
                DragHandle { id, name: name.clone() }
                span { class: "avatar", "aria-hidden": "true",
                    if author.initials().is_empty() {
                        Glyph { icon: if is_person { Icon::Person } else { Icon::Institution } }
                    } else {
                        {author.initials()}
                    }
                }
                Summary { author: author.clone(), name: name.clone(), is_open }
                div { class: "card-actions",
                    button {
                        id: "author-{id}-up",
                        r#type: "button",
                        class: ICON_BUTTON,
                        disabled: index == 0,
                        "aria-label": "{i18n.t(\"authors.moveEntryUp\")}: {name}",
                        title: i18n.t("authors.moveEntryUp"),
                        onclick: move |_| editor.move_by(id, true, "up"),
                        Glyph { icon: Icon::ArrowUp }
                    }
                    button {
                        id: "author-{id}-down",
                        r#type: "button",
                        class: ICON_BUTTON,
                        disabled: index + 1 == count,
                        "aria-label": "{i18n.t(\"authors.moveEntryDown\")}: {name}",
                        title: i18n.t("authors.moveEntryDown"),
                        onclick: move |_| editor.move_by(id, false, "down"),
                        Glyph { icon: Icon::ArrowDown }
                    }
                    button {
                        id: "author-{id}-toggle",
                        r#type: "button",
                        class: ICON_BUTTON,
                        "aria-expanded": "{is_open}",
                        "aria-controls": "author-{id}-details",
                        "aria-label": "{i18n.t(\"authors.editEntry\")}: {name}",
                        title: i18n.t(if is_open { "authors.collapseEntry" } else { "authors.editEntry" }),
                        onclick: move |_| {
                            let mut open = editor.open.write();
                            if !open.remove(&id) {
                                open.insert(id);
                            }
                        },
                        Glyph { icon: Icon::ChevronDown, class: arrow }
                    }
                    button {
                        r#type: "button",
                        class: "{ICON_BUTTON} icon-button-danger",
                        "aria-label": "{i18n.t(\"authors.removeEntry\")}: {name}",
                        title: i18n.t("authors.removeEntry"),
                        onclick: move |_| editor.remove(id),
                        Glyph { icon: Icon::Trash }
                    }
                }
            }
            div { id: "author-{id}-details", hidden: !is_open,
                if is_open {
                    div { class: "card-details",
                        TypeSwitch { id, author: author.clone() }
                        match author.party.clone() {
                            Party::Person(person) => rsx! {
                                PersonFields { id, person, author: author.clone() }
                            },
                            Party::Institution { name } => rsx! {
                                TextField {
                                    id: "author-{id}-name",
                                    label: i18n.t("authorsInstitutions.name"),
                                    value: name,
                                    required: true,
                                    error: message(i18n, &author.mistakes(), &[Mistake::InstitutionName]),
                                    oninput: move |value| {
                                        if let Some(author) = editor.list.write().get_mut(id) {
                                            author.party = Party::Institution { name: value };
                                        }
                                    },
                                }
                            },
                        }
                        Affiliations { id, affiliations: author.affiliations }
                    }
                }
            }
        }
    }
}

/// Name, kind and the most important facts, visible while the card is closed.
#[component]
fn Summary(author: Author, name: String, is_open: bool) -> Element {
    let i18n = use_context::<I18n>();
    let orcid = match &author.party {
        Party::Person(person) if !person.orcid.is_empty() => Some(person.orcid.clone()),
        _ => None,
    };
    let affiliations: Vec<_> = (author.affiliations.iter())
        .map(|affiliation| affiliation.name.as_str())
        .collect();
    let affiliations = affiliations.join(" · ");
    rsx! {
        div { class: "min-w-0 flex-1",
            div { class: "flex flex-wrap items-center gap-x-2 gap-y-1",
                span { class: "font-semibold break-words min-w-0", "{name}" }
                span { class: "badge",
                    {i18n.t(if author.party.is_person() { "authors.person" } else { "authors.institution" })}
                }
                if author.is_contact {
                    span { class: "badge badge-brand",
                        Glyph { icon: Icon::Mail, class: "size-4" }
                        {i18n.t("authors.contactPersonBadge")}
                    }
                }
                if !is_open && !author.mistakes().is_empty() {
                    span { class: "badge badge-danger",
                        Glyph { icon: Icon::Warning, class: "size-4" }
                        {i18n.t("relmo.entry.incomplete")}
                    }
                }
            }
            if !is_open && (orcid.is_some() || !affiliations.is_empty()) {
                p { class: "mt-0.5 text-sm text-muted break-words",
                    if let Some(orcid) = orcid.clone() {
                        span { "ORCID {orcid}" }
                    }
                    if orcid.is_some() && !affiliations.is_empty() {
                        span { " · " }
                    }
                    "{affiliations}"
                }
            }
        }
    }
}

/// Drag with mouse, pen or finger, or press the arrow keys.
#[component]
fn DragHandle(id: u32, name: String) -> Element {
    let editor = use_context::<Editor>();
    let i18n = editor.i18n;
    let mut drag = editor.drag;
    let mut finish = move |commit: bool| {
        let Some(done) = drag.write().take() else {
            return;
        };
        if commit && done.from != done.to {
            editor.move_to(done.id, done.to, "handle");
        }
    };

    rsx! {
        button {
            id: "author-{id}-handle",
            r#type: "button",
            class: "drag-handle",
            "aria-label": "{i18n.t(\"authors.dragHandle\")}: {name}",
            title: i18n.t("relmo.entry.dragHint"),
            onpointerdown: move |event| {
                let event = event.as_web_event();
                if event.button() != 0 {
                    return;
                }
                // Dioxus listens at the root, so the event does not name the handle.
                if let Some(handle) = browser::element(&format!("author-{id}-handle")) {
                    let _ = handle.set_pointer_capture(event.pointer_id());
                }
                let begun = Drag::begin(&editor.list.read(), id, page_y(&event));
                drag.set(begun);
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
                    Key::ArrowUp => editor.move_by(id, true, "handle"),
                    Key::ArrowDown => editor.move_by(id, false, "handle"),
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

/// Person or institution. Locked as soon as switching would lose something.
#[component]
fn TypeSwitch(id: u32, author: Author) -> Element {
    let mut editor = use_context::<Editor>();
    let i18n = editor.i18n;
    let is_person = author.party.is_person();
    let locked = !author.can_switch_type();

    rsx! {
        fieldset { class: "sm:col-span-2",
            legend { class: "field-label", {i18n.t("authors.typeSwitcherLabel")} }
            div { class: "segments",
                for (value , icon , key) in [
                    (true, Icon::Person, "authors.person"),
                    (false, Icon::Institution, "authors.institution"),
                ] {
                    label { key: "{key}", class: "segment",
                        input {
                            r#type: "radio",
                            class: "sr-only",
                            name: "author-{id}-type",
                            checked: is_person == value,
                            disabled: locked && is_person != value,
                            "aria-describedby": if locked { "author-{id}-type-hint" },
                            onchange: move |_| {
                                if is_person != value {
                                    editor.list.write().switch_type(id);
                                }
                            },
                        }
                        Glyph { icon }
                        {i18n.t(key)}
                    }
                }
            }
            if locked {
                p { id: "author-{id}-type-hint", class: "field-hint", {i18n.t("authors.typeSwitchLocked")} }
            }
        }
    }
}

#[component]
fn PersonFields(id: u32, person: Person, author: Author) -> Element {
    let mut editor = use_context::<Editor>();
    let i18n = editor.i18n;
    let mut edit = move |change: fn(&mut Person, String), value: String| {
        editor
            .list
            .write()
            .edit_person(id, |person| change(person, value));
    };
    let edit_author = move |change: fn(&mut Author, String), value: String| {
        let mut list = editor.list;
        if let Some(author) = list.write().get_mut(id) {
            change(author, value);
        }
    };
    let mistakes = author.mistakes();

    rsx! {
        TextField {
            id: "author-{id}-last-name",
            label: i18n.t("general.lastName"),
            value: person.last_name,
            required: true,
            error: message(i18n, &mistakes, &[Mistake::LastName]),
            oninput: move |value| edit(|person, value| person.last_name = value, value),
        }
        TextField {
            id: "author-{id}-first-name",
            label: i18n.t("general.firstName"),
            value: person.first_name,
            error: message(i18n, &mistakes, &[Mistake::FirstName]),
            oninput: move |value| edit(|person, value| person.first_name = value, value),
        }
        TextField {
            id: "author-{id}-orcid",
            label: i18n.t("general.orcid"),
            value: person.orcid,
            placeholder: "0000-0000-0000-0000",
            error: message(i18n, &mistakes, &[Mistake::OrcidFormat, Mistake::OrcidChecksum]),
            oninput: move |value: String| edit(|person, value| person.orcid = orcid::format(&value), value),
        }
        label { class: "check self-end",
            input {
                r#type: "checkbox",
                checked: author.is_contact,
                onchange: move |event| {
                    let checked = event.checked();
                    if let Some(author) = editor.list.write().get_mut(id) {
                        author.is_contact = checked;
                    }
                },
            }
            {i18n.t("authors.contactPersonLabel")}
        }
        if author.is_contact {
            TextField {
                id: "author-{id}-email",
                kind: Input::Email,
                label: i18n.t("contactPersons.email"),
                value: author.reachability.email,
                required: true,
                error: message(i18n, &mistakes, &[Mistake::Email]),
                oninput: move |value| edit_author(|author, value| author.reachability.email = value, value),
            }
            TextField {
                id: "author-{id}-website",
                kind: Input::Url,
                label: i18n.t("contactPersons.website"),
                value: author.reachability.website,
                error: message(i18n, &mistakes, &[Mistake::Website]),
                oninput: move |value| edit_author(|author, value| author.reachability.website = value, value),
            }
        }
    }
}

fn message(i18n: I18n, mistakes: &[Mistake], of_field: &[Mistake]) -> Option<String> {
    mistakes
        .iter()
        .find(|mistake| of_field.contains(mistake))
        .map(|mistake| i18n.t(mistake.message_key()))
}

#[component]
fn Affiliations(id: u32, affiliations: Vec<Affiliation>) -> Element {
    let mut editor = use_context::<Editor>();
    let i18n = editor.i18n;
    let mut draft = use_signal(String::new);
    let input_id = format!("author-{id}-affiliation");
    let mut add = move || {
        editor.add_affiliation(id, &draft.peek());
        draft.set(String::new());
    };

    rsx! {
        div { class: "field sm:col-span-2",
            label { r#for: "{input_id}", class: "field-label", {i18n.t("authors.affiliations")} }
            if !affiliations.is_empty() {
                ul { class: "mb-2 flex flex-wrap gap-2", role: "list",
                    for (index , Affiliation { name , .. }) in affiliations.into_iter().enumerate() {
                        li { key: "{name}", class: "tag",
                            span { class: "break-words min-w-0", "{name}" }
                            button {
                                r#type: "button",
                                class: "tag-remove",
                                "aria-label": "{i18n.t(\"authors.affiliationRemove\")}: {name}",
                                onclick: {
                                    let input_id = input_id.clone();
                                    move |_| {
                                        if let Some(author) = editor.list.write().get_mut(id) {
                                            author.affiliations.remove(index);
                                        }
                                        editor.assistant.focus(input_id.clone());
                                    }
                                },
                                Glyph { icon: Icon::Close, class: "size-4" }
                            }
                        }
                    }
                }
            }
            div { class: "flex gap-2",
                input {
                    id: "{input_id}",
                    class: "input flex-1",
                    r#type: "text",
                    value: "{draft}",
                    autocomplete: "off",
                    placeholder: i18n.t("relmo.affiliation.placeholder"),
                    "aria-describedby": "{input_id}-hint",
                    oninput: move |event| draft.set(event.value()),
                    // Leaving the field keeps the text, even if the same click closes the card.
                    onblur: move |_| {
                        let name = draft.peek().clone();
                        dioxus::core::spawn_forever(async move {
                            browser::pointer_released().await;
                            editor.add_affiliation(id, &name);
                            if let Ok(mut draft) = draft.try_write()
                                && *draft == name
                            {
                                draft.clear();
                            }
                        });
                    },
                    onkeydown: move |event| {
                        if event.key() == Key::Enter {
                            event.prevent_default();
                            add();
                        }
                    },
                }
                button {
                    r#type: "button",
                    class: BUTTON,
                    "aria-label": i18n.t("authors.affiliationAdd"),
                    onclick: move |_| add(),
                    Glyph { icon: Icon::Plus }
                }
            }
            p { id: "{input_id}-hint", class: "field-hint", {i18n.t("relmo.affiliation.hint")} }
        }
    }
}
