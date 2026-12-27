//! Building blocks that all form sections share.

use dioxus::prelude::*;
use dioxus::web::WebEventExt;
use gloo_timers::future::TimeoutFuture;
use relmo_core::i18n::Piece;
use relmo_core::list::Rows;
use relmo_core::validation::Mistake;
use wasm_bindgen::JsCast;

use crate::browser;
use crate::form::Form;
use crate::help::HelpButton;
use crate::i18n::I18n;
use crate::icons::{Glyph, Icon};

pub const BUTTON: &str = "button";
pub const BUTTON_PRIMARY: &str = "button button-primary";
pub const BUTTON_DANGER: &str = "button button-danger";
pub const ICON_BUTTON: &str = "icon-button";

/// Milliseconds that good news stays on the screen.
const NOTICE_TIME: u32 = 10_000;
/// The same for a removed entry, because somebody has to notice the mistake first.
const UNDO_TIME: u32 = 30_000;

/// Things that happen after the page has been redrawn: moving the focus and telling
/// what changed.
#[derive(Clone, Copy, PartialEq)]
pub struct Assistant {
    focus: Signal<Option<String>>,
    message: Signal<String>,
    notice: Signal<Option<Notice>>,
    undo: Signal<Option<Undo>>,
}

/// Takes back the last change.
type Undo = Box<dyn FnOnce()>;

/// A message about something that has just finished.
#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    pub is_error: bool,
    pub text: String,
    /// The generation of the form, and the only one in which this can be taken back.
    undo: Option<(Signal<u32>, u32)>,
    number: u32,
}

impl Assistant {
    pub fn provide() -> Self {
        let mut focus = use_signal(|| None::<String>);
        let message = use_signal(String::new);
        let notice = use_signal(|| None);
        let undo = use_signal(|| None);
        use_effect(move || {
            let Some(id) = focus() else { return };
            if let Some(element) = browser::html_element(&id) {
                let _ = element.focus();
            }
            focus.set(None);
        });
        use_context_provider(|| Self {
            focus,
            message,
            notice,
            undo,
        })
    }

    /// Moves the focus to an element that may only exist after redrawing.
    pub fn focus(&mut self, id: impl Into<String>) {
        self.focus.set(Some(id.into()));
    }

    /// Tells screen readers what everybody else can see.
    pub fn announce(&mut self, message: String) {
        self.message.set(message);
    }

    pub fn message(&self) -> String {
        self.message.read().clone()
    }

    /// Shows good news for a while, bad news until somebody closes it.
    pub fn notify(&mut self, is_error: bool, text: impl Into<String>) {
        self.undo.set(None);
        let time = (!is_error).then_some(NOTICE_TIME);
        self.show(is_error, text.into(), None, time);
    }

    /// Removes an entry of a list and offers to bring it back. The field `focus` gets the
    /// focus then.
    pub fn remove_entry<T: 'static>(
        mut self,
        form: Form,
        mut rows: Signal<Rows<T>>,
        id: u32,
        text: String,
        focus: String,
    ) {
        let Some((index, entry)) = rows.write().take(id) else {
            return;
        };
        self.undo.set(Some(Box::new(move || {
            rows.write().put_back(index, entry);
            self.focus(focus);
        })));
        let generation = form.generation;
        let undo = Some((generation, *generation.peek()));
        self.show(false, text, undo, Some(UNDO_TIME));
    }

    fn show(
        &mut self,
        is_error: bool,
        text: String,
        undo: Option<(Signal<u32>, u32)>,
        time: Option<u32>,
    ) {
        let last = self.notice.peek().as_ref().map(|notice| notice.number);
        let number = last.unwrap_or_default().wrapping_add(1);
        self.notice.set(Some(Notice {
            is_error,
            text,
            undo,
            number,
        }));
        let Some(time) = time else { return };
        let mut notice = self.notice;
        dioxus::core::spawn_forever(async move {
            TimeoutFuture::new(time).await;
            let is_same = (notice.peek().as_ref()).is_some_and(|notice| notice.number == number);
            if is_same {
                notice.set(None);
            }
        });
    }
}

#[component]
pub fn Notices() -> Element {
    let i18n = use_context::<I18n>();
    let assistant = use_context::<Assistant>();
    let mut notice = assistant.notice;
    let mut undo = assistant.undo;
    let can_undo = |undo: Option<(Signal<u32>, u32)>| undo.is_some_and(|(now, then)| now() == then);
    rsx! {
        div { class: "sr-only", role: "status", "aria-live": "polite", {assistant.message()} }
        div { class: "toast-area", role: "status", "aria-live": "polite",
            if let Some(Notice { is_error, text, undo: way_back, number }) = notice() {
                div { key: "{number}", class: "toast", "data-error": "{is_error}",
                    Glyph { icon: if is_error { Icon::Warning } else { Icon::Check }, class: "size-5 mt-2.5" }
                    p { class: "flex-1 py-2 break-words min-w-0", "{text}" }
                    if can_undo(way_back) {
                        button {
                            id: "undo",
                            r#type: "button",
                            class: "button self-center",
                            onclick: move |_| {
                                notice.set(None);
                                let undo = undo.take();
                                if let Some(undo) = undo {
                                    undo();
                                }
                            },
                            {i18n.t("relmo.undo")}
                        }
                    }
                    button {
                        r#type: "button",
                        class: ICON_BUTTON,
                        "aria-label": i18n.t("relmo.close"),
                        onclick: move |_| notice.set(None),
                        Glyph { icon: Icon::Close }
                    }
                }
            }
        }
    }
}

/// An area of the form with its heading.
#[component]
pub fn Section(
    id: &'static str,
    title: String,
    #[props(default)] help: Option<&'static str>,
    meta: Option<Element>,
    /// Buttons that add something to the section.
    actions: Option<Element>,
    /// Whether there is nothing to show yet. The section is a single line then.
    #[props(default)]
    is_empty: bool,
    children: Element,
) -> Element {
    rsx! {
        section { class: "section", "aria-labelledby": "{id}-title", id,
            header { class: "section-header",
                div { class: "section-heading",
                    // The overview moves the focus here.
                    h2 { id: "{id}-title", class: "section-title", tabindex: "-1", "{title}" }
                    {meta}
                }
                if let Some(actions) = actions {
                    div { class: "section-actions", {actions} }
                }
                if let Some(section) = help {
                    HelpButton { section, about: title }
                }
            }
            if !is_empty {
                div { class: "section-body", {children} }
            }
        }
    }
}

/// A button and what it opens. That closes on Escape, on a click elsewhere and when the focus
/// leaves it. The content has the id of the button with "-list" at the end.
#[component]
pub fn Popup(
    /// The id of the button.
    id: &'static str,
    class: &'static str,
    button_class: &'static str,
    open: Signal<bool>,
    /// What is on the button.
    button: Element,
    children: Element,
) -> Element {
    let mut open = open;
    let mut assistant = use_context::<Assistant>();
    rsx! {
        div {
            id: "{id}-area",
            class,
            onkeydown: move |event| {
                if event.key() == Key::Escape && open() {
                    event.stop_propagation();
                    open.set(false);
                    assistant.focus(id);
                }
            },
            onfocusout: move |event| {
                let area = browser::element(&format!("{id}-area"));
                let next = event.as_web_event().related_target().and_then(|it| it.dyn_into::<web_sys::Node>().ok());
                // Without a new target the window lost the focus or an empty spot was clicked.
                if let (Some(area), Some(next)) = (area, next)
                    && open()
                    && !area.contains(Some(&next))
                {
                    open.set(false);
                }
            },
            button {
                id,
                r#type: "button",
                class: button_class,
                "aria-expanded": "{open}",
                "aria-controls": "{id}-list",
                onclick: move |_| open.toggle(),
                {button}
            }
            if open() {
                div { class: "menu-backdrop", onclick: move |_| open.set(false) }
            }
            {children}
        }
    }
}

/// How many entries a list has, next to its heading.
#[component]
pub fn Entries(count: usize) -> Element {
    let i18n = use_context::<I18n>();
    let entries = i18n.count(count, "authors.entrySingular", "authors.entryPlural");
    rsx! {
        span { class: "badge", "{entries}" }
    }
}

/// From this length on, a list has its buttons at the end as well. Otherwise the way back to
/// the heading would be long.
pub const LONG_LIST: usize = 3;

/// Adds an entry to a list. The plus sign and the name of the entry say enough next to the
/// heading.
#[component]
pub fn AddButton(
    #[props(default)] id: Option<&'static str>,
    #[props(default = Icon::Plus)] icon: Icon,
    /// What it adds.
    text: String,
    /// The same as a request, for screen readers.
    label: String,
    #[props(default)] described_by: Option<String>,
    onclick: EventHandler<()>,
) -> Element {
    rsx! {
        button {
            id,
            r#type: "button",
            class: BUTTON,
            "aria-label": "{label}",
            "aria-describedby": described_by,
            title: "{label}",
            onclick: move |_| onclick.call(()),
            Glyph { icon }
            "{text}"
        }
    }
}

/// Text from a language file that may contain links and bold words.
#[component]
pub fn Rich(text: String) -> Element {
    let i18n = use_context::<I18n>();
    rsx! {
        for piece in relmo_core::i18n::pieces(&text) {
            match piece {
                Piece::Text(text) => rsx! { "{text}" },
                Piece::Strong(text) => rsx! { strong { "{text}" } },
                Piece::Break => rsx! { br {} },
                Piece::Link { address, text } => rsx! { ExternalLink { address: known_address(address), text, i18n } },
            }
        }
    }
}

/// The pages of ELMO have other addresses here.
fn known_address(address: String) -> String {
    match address.as_str() {
        "doc/help.php" => "guide".to_owned(),
        "doc/privacy-policy.html" => "privacy".to_owned(),
        _ => address,
    }
}

/// A link that leaves the form alone by opening somewhere else.
#[component]
pub fn ExternalLink(address: String, text: String, i18n: I18n) -> Element {
    if address.starts_with("mailto:") {
        return rsx! {
            a { class: "link", href: address, "{text}" }
        };
    }
    rsx! {
        a { class: "link", href: address, target: "_blank", rel: "noopener noreferrer",
            "{text}"
            span { class: "sr-only", {format!(" ({})", i18n.t("relmo.opensNewTab"))} }
        }
    }
}

/// The message for the first of these mistakes that was made.
pub fn message(i18n: I18n, mistakes: &[Mistake], of_field: &[Mistake]) -> Option<String> {
    mistakes
        .iter()
        .find(|mistake| of_field.contains(mistake))
        .map(|mistake| i18n.t(mistake.message_key()))
}

/// Label, hint and message around an input. The input names them with [`described_by`].
#[component]
pub fn Field(
    id: String,
    label: String,
    #[props(default)] is_label_hidden: bool,
    #[props(default)] class: &'static str,
    #[props(default)] required: bool,
    #[props(default)] hint: Option<String>,
    #[props(default)] error: Option<String>,
    #[props(default)] help: Option<&'static str>,
    /// More below the field than a hint, for example what changes on its own.
    #[props(default)]
    notes: Option<Element>,
    /// A button at the end of the line with the label.
    #[props(default)]
    aside: Option<Element>,
    /// A single element, because it shares its row with the fields next to it.
    children: Element,
) -> Element {
    let i18n = use_context::<I18n>();
    let head = match &aside {
        _ if is_label_hidden => "sr-only",
        Some(_) => "field-head flex-wrap",
        None => "field-head",
    };
    rsx! {
        div { class: "field {class}",
            div { class: head,
                label { r#for: "{id}", class: "field-label",
                    "{label}"
                    if required {
                        // Never alone in a line.
                        span { class: "field-required", title: i18n.t("relmo.required"), "aria-hidden": "true", "\u{a0}*" }
                    }
                }
                if let Some(section) = help {
                    HelpButton { section, about: label }
                }
                {aside}
            }
            {children}
            div { class: "field-notes",
                if let Some(error) = error {
                    ErrorText { id: id.clone(), text: error }
                }
                if let Some(hint) = &hint {
                    p { id: "{id}-hint", class: "field-hint", "{hint}" }
                }
                {notes}
            }
        }
    }
}

/// What is wrong with the field that has this id.
#[component]
pub fn ErrorText(id: String, text: String) -> Element {
    rsx! {
        p { id: "{id}-error", class: "field-error",
            Glyph { icon: Icon::Warning, class: "size-4 mt-0.5" }
            span { "{text}" }
        }
    }
}

/// The ids for `aria-describedby`.
pub fn described_by(id: &str, has_error: bool, has_hint: bool) -> Option<String> {
    let ids = [
        has_error.then(|| format!("{id}-error")),
        has_hint.then(|| format!("{id}-hint")),
    ];
    let ids: Vec<_> = ids.into_iter().flatten().collect();
    (!ids.is_empty()).then(|| ids.join(" "))
}

/// Remembers whether a field was left. Before that, nobody wants to hear about mistakes.
#[derive(Clone, Copy, PartialEq)]
pub struct Visit {
    /// The generation of the form in which somebody left the field.
    left: Signal<Option<u32>>,
    form: Form,
}

pub fn use_visit() -> Visit {
    Visit {
        left: use_signal(|| None),
        form: use_context(),
    }
}

impl Visit {
    /// The message, if it is time for it.
    pub fn show(self, error: Option<String>) -> Option<String> {
        let was_left = (self.left)() == Some((self.form.generation)());
        error.filter(|_| was_left || (self.form.is_checked)())
    }

    pub async fn leave(mut self) {
        browser::pointer_released().await;
        // The field may be gone by now.
        if let Ok(mut left) = self.left.try_write() {
            *left = Some(*self.form.generation.peek());
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Input {
    #[default]
    Text,
    Email,
    Url,
    /// Digits, sign and point. Phones have no matching keypad with a minus sign.
    Degrees,
    /// A whole number.
    Digits,
    Date,
    Time,
}

/// A text field with label and message. The message appears once the field was left.
#[component]
pub fn TextField(
    id: String,
    label: String,
    value: String,
    oninput: EventHandler<String>,
    #[props(default)] kind: Input,
    #[props(default)] class: &'static str,
    #[props(default)] error: Option<String>,
    /// An error that does not come from typing, so it appears at once.
    #[props(default)]
    finding: Option<String>,
    #[props(default)] hint: Option<String>,
    #[props(default)] help: Option<&'static str>,
    #[props(default)] required: bool,
    #[props(default)] readonly: bool,
    #[props(default)] placeholder: Option<String>,
    #[props(default)] autocomplete: Option<&'static str>,
    /// Called after leaving, as soon as things may move.
    #[props(default)]
    onleave: Option<EventHandler<()>>,
    #[props(default)] onenter: Option<EventHandler<()>>,
    #[props(default)] notes: Option<Element>,
    /// A button at the end of the field.
    children: Element,
) -> Element {
    let visit = use_visit();
    // The owner may reject or reformat what was typed. If its value stays the same,
    // only this makes the field show it again.
    let mut inputs = use_signal(|| 0_u32);
    let _ = inputs();
    let error = visit.show(error).or(finding);
    let (input_type, input_mode) = match kind {
        Input::Text | Input::Degrees => ("text", "text"),
        Input::Digits => ("text", "numeric"),
        Input::Email => ("email", "email"),
        Input::Url => ("url", "url"),
        Input::Date => ("date", "text"),
        Input::Time => ("time", "text"),
    };

    rsx! {
        Field {
            id: "{id}",
            label,
            class,
            required,
            hint: hint.clone(),
            error: error.clone(),
            help,
            notes,
            div { class: "flex gap-2",
                input {
                    id: "{id}",
                    class: "input flex-1",
                    r#type: input_type,
                    inputmode: input_mode,
                    value: "{value}",
                    placeholder,
                    readonly,
                    autocomplete: autocomplete.unwrap_or("off"),
                    min: (kind == Input::Date).then_some("1900-01-01"),
                    max: (kind == Input::Date).then_some("2100-12-31"),
                    "aria-required": if required { "true" },
                    "aria-invalid": if error.is_some() { "true" },
                    "aria-describedby": described_by(&id, error.is_some(), hint.is_some()),
                    oninput: move |event| {
                        oninput.call(event.value());
                        inputs += 1;
                    },
                    onblur: move |_| async move {
                        visit.leave().await;
                        if let Some(onleave) = onleave {
                            onleave.call(());
                        }
                    },
                    onkeydown: move |event| {
                        if let Some(onenter) = onenter
                            && event.key() == Key::Enter
                        {
                            event.prevent_default();
                            onenter.call(());
                        }
                    },
                }
                {children}
            }
        }
    }
}

/// A text field for a single line that may be long. It shows all of it.
#[component]
pub fn LongField(
    id: String,
    label: String,
    value: String,
    oninput: EventHandler<String>,
    #[props(default)] class: &'static str,
    #[props(default)] error: Option<String>,
    #[props(default)] hint: Option<String>,
    #[props(default)] help: Option<&'static str>,
    #[props(default)] required: bool,
    #[props(default)] aside: Option<Element>,
) -> Element {
    let visit = use_visit();
    let error = visit.show(error);
    rsx! {
        Field {
            id: "{id}",
            label,
            class,
            required,
            hint: hint.clone(),
            error: error.clone(),
            help,
            aside,
            div { class: "growing", "data-text": "{value}",
                textarea {
                    id: "{id}",
                    class: "input",
                    rows: "1",
                    value: "{value}",
                    autocomplete: "off",
                    "aria-required": if required { "true" },
                    "aria-invalid": if error.is_some() { "true" },
                    "aria-describedby": described_by(&id, error.is_some(), hint.is_some()),
                    // Pasted text may have more than one line.
                    oninput: move |event| oninput.call(event.value().replace(['\r', '\n'], " ")),
                    onblur: move |_| visit.leave(),
                    onkeydown: move |event| {
                        if event.key() == Key::Enter {
                            event.prevent_default();
                        }
                    },
                }
            }
        }
    }
}

/// A larger text field for several lines.
#[component]
pub fn TextArea(
    id: String,
    label: String,
    value: String,
    oninput: EventHandler<String>,
    #[props(default)] class: &'static str,
    #[props(default)] error: Option<String>,
    #[props(default)] required: bool,
    #[props(default)] placeholder: Option<String>,
    /// For places where the heading already says the same.
    #[props(default)]
    is_label_hidden: bool,
    #[props(default)] help: Option<&'static str>,
    #[props(default = 3)] rows: u8,
) -> Element {
    let visit = use_visit();
    let error = visit.show(error);
    rsx! {
        Field { id: "{id}", label, is_label_hidden, class, required, error: error.clone(), help,
            textarea {
                id: "{id}",
                class: "input",
                rows: "{rows}",
                // The field grows with its text, so the attribute alone does not count.
                style: "--rows: {rows}",
                value: "{value}",
                placeholder,
                "aria-required": if required { "true" },
                "aria-invalid": if error.is_some() { "true" },
                "aria-describedby": described_by(&id, error.is_some(), false),
                oninput: move |event| oninput.call(event.value()),
                onblur: move |_| visit.leave(),
            }
        }
    }
}

/// One line of a [`Select`]: what it stands for and how it is called.
pub type Choice = (String, String);

/// A list to choose one entry from.
#[component]
pub fn Select(
    id: String,
    label: String,
    /// Empty as long as nothing is chosen.
    value: String,
    options: Vec<Choice>,
    /// The line for nothing. Without it, something is always chosen.
    #[props(default)]
    placeholder: Option<String>,
    onchange: EventHandler<String>,
    #[props(default)] class: &'static str,
    #[props(default)] error: Option<String>,
    /// An error that comes from another field, so it appears at once.
    #[props(default)]
    finding: Option<String>,
    #[props(default)] hint: Option<String>,
    #[props(default)] help: Option<&'static str>,
    #[props(default)] required: bool,
    #[props(default)] disabled: bool,
    #[props(default)] notes: Option<Element>,
    /// A button at the end of the field.
    children: Element,
) -> Element {
    let visit = use_visit();
    let error = visit.show(error).or(finding);
    let has_value = options.iter().any(|(option, _)| *option == value);
    rsx! {
        Field {
            id: "{id}",
            label,
            class,
            required,
            hint: hint.clone(),
            error: error.clone(),
            help,
            notes,
            div { class: "flex gap-2",
                select {
                    id: "{id}",
                    class: "input flex-1",
                    disabled,
                    "aria-required": if required { "true" },
                    "aria-invalid": if error.is_some() { "true" },
                    "aria-describedby": described_by(&id, error.is_some(), hint.is_some()),
                    onchange: move |event| onchange.call(event.value()),
                    onblur: move |_| visit.leave(),
                    if let Some(placeholder) = placeholder {
                        option { value: "", selected: !has_value, "{placeholder}" }
                    }
                    for (option , name) in options {
                        option { key: "{option}", value: "{option}", selected: option == value, "{name}" }
                    }
                }
                {children}
            }
        }
    }
}

/// A box to tick, with its label behind it.
#[component]
pub fn Check(
    id: String,
    label: String,
    checked: bool,
    #[props(default)] class: &'static str,
    onchange: EventHandler<bool>,
) -> Element {
    rsx! {
        label { class: "check {class}",
            input {
                id,
                r#type: "checkbox",
                checked,
                onchange: move |event| onchange.call(event.checked()),
            }
            "{label}"
        }
    }
}

/// A modal window on the browser's own `<dialog>`, which keeps the focus inside.
#[component]
pub fn Dialog(
    id: &'static str,
    title: String,
    /// Without it, only the buttons in the footer close the dialog.
    #[props(default)]
    onclose: Option<EventHandler<()>>,
    #[props(default)] class: &'static str,
    children: Element,
    footer: Element,
) -> Element {
    let i18n = use_context::<I18n>();
    rsx! {
        dialog {
            id,
            class: "dialog {class}",
            "aria-labelledby": "{id}-title",
            onmounted: move |event| browser::open_dialog(&event.as_web_event()),
            // Escape on a keyboard or "back" on a phone.
            oncancel: move |event| {
                event.prevent_default();
                if let Some(onclose) = onclose {
                    onclose.call(());
                }
            },
            div { class: "dialog-header",
                h2 { id: "{id}-title", class: "text-lg font-semibold", "{title}" }
                if let Some(onclose) = onclose {
                    button {
                        r#type: "button",
                        class: ICON_BUTTON,
                        "aria-label": i18n.t("relmo.close"),
                        onclick: move |_| onclose.call(()),
                        Glyph { icon: Icon::Close }
                    }
                }
            }
            div { class: "dialog-body", {children} }
            div { class: "dialog-footer", {footer} }
        }
    }
}

/// A field that people do not notice, but bots fill in. The server refuses what comes
/// with it.
#[component]
pub fn Trap(value: Signal<String>) -> Element {
    let mut value = value;
    rsx! {
        div { class: "trap", "aria-hidden": "true",
            input {
                r#type: "text",
                name: "please-fill-in-this-field",
                tabindex: "-1",
                autocomplete: "off",
                value: "{value}",
                oninput: move |event| value.set(event.value()),
            }
        }
    }
}

/// Text with a turning circle, for things that take a moment.
#[component]
pub fn Busy(text: String) -> Element {
    rsx! {
        p { class: "flex items-center gap-2 text-muted", role: "status",
            Glyph { icon: Icon::Loader, class: "size-5 animate-spin" }
            "{text}"
        }
    }
}
