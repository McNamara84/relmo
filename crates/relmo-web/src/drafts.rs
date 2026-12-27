//! Saves what was typed on the server, so that nobody loses it.

use std::rc::Rc;

use dioxus::core::{Runtime, Task};
use dioxus::prelude::*;
use gloo_timers::future::TimeoutFuture;
use relmo_core::config::Variant;
use wasm_bindgen::prelude::Closure;

use crate::api::{self, Draft, Found};
use crate::form::Form;
use crate::i18n::I18n;
use crate::ui::{Assistant, BUTTON_DANGER, BUTTON_PRIMARY, Dialog};
use crate::{browser, doi, rights};

/// Milliseconds without a change before a draft is saved.
const PAUSE: u32 = 3_000;
/// Whoever types without a pause does not wait longer than these milliseconds.
const LONGEST_WAIT: f64 = 10_000.0;
/// Milliseconds before the next attempt if the server cannot be reached.
const RETRY: u32 = 30_000;
/// Milliseconds between two looks at whether the last request is finished.
const PATIENCE: u32 = 100;

/// Where the browser remembers the number of the draft. All editions run on the same host
/// and therefore share the storage, but not the drafts.
fn storage_key(variant: Variant) -> &'static str {
    match variant {
        Variant::Standard => "draft",
        Variant::Msl => "draft-msl",
        Variant::Gem => "draft-gem",
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
enum Status {
    #[default]
    Ready,
    Waiting,
    Saving,
    /// The moment, and whether somebody has saved a file since.
    Saved {
        at: String,
        is_file: bool,
    },
    Failed(String),
    Deleted,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Drafts {
    form: Form,
    status: Signal<Status>,
    id: Signal<Option<String>>,
    /// What the server has already. At first this is the empty form, which nobody needs
    /// as a draft.
    saved: Signal<Draft>,
    timer: Signal<Option<Task>>,
    /// When the oldest change was made that is not saved yet, in milliseconds since 1970.
    waits_since: Signal<Option<f64>>,
    is_saving: Signal<bool>,
    /// Whether the browser has its number and we know about earlier drafts. A draft that is
    /// saved before could belong to another number.
    has_looked: Signal<bool>,
    /// A draft from an earlier visit, as long as nobody has decided about it.
    offer: Signal<Option<Found>>,
}

impl Drafts {
    /// Sets up the context after [`Form::provide`] and watches the form from then on.
    pub fn provide() -> Self {
        let form = use_context::<Form>();
        let drafts = use_context_provider(|| Self {
            form,
            status: Signal::default(),
            id: Signal::default(),
            saved: Signal::new(form.draft()),
            timer: Signal::default(),
            waits_since: Signal::default(),
            is_saving: Signal::default(),
            has_looked: Signal::default(),
            offer: Signal::default(),
        });
        use_effect(move || drafts.compare(&form.draft()));
        // The browser waits for none of these, so they must not begin with a task.
        let hide = use_callback(move |()| drafts.save_at_once());
        let leave = use_callback(move |()| {
            drafts.save_at_once();
            drafts.has_changes()
        });
        use_hook(|| {
            let runtime = Runtime::current();
            let hide = Closure::new({
                let runtime = Rc::clone(&runtime);
                move || runtime.in_scope(ScopeId::ROOT, || hide.call(()))
            });
            let leave = Closure::new(move || runtime.in_scope(ScopeId::ROOT, || leave.call(())));
            browser::watch_leaving(&hide, &leave);
            // The page needs them as long as it is there.
            hide.forget();
            leave.forget();
        });
        drafts
    }

    /// Whether something in the form would be lost without the page.
    fn has_changes(self) -> bool {
        self.offer.peek().is_none() && self.form.draft() != *self.saved.peek()
    }

    fn key(self) -> &'static str {
        storage_key(self.form.variant)
    }

    /// Looks for a draft from an earlier visit.
    pub async fn look(mut self) {
        let id = browser::load(self.key());
        match api::find_draft(id.as_deref()).await {
            Err(failure) => self.status.set(Status::Failed(failure.to_string())),
            Ok(None) => browser::store(self.key(), None),
            Ok(Some(found)) => match &found.draft {
                Some(draft) if *draft == self.form.draft() => {
                    self.saved.set(draft.clone());
                    self.keep(found.id, found.updated_at);
                }
                Some(_) => {
                    self.stop_timer();
                    self.offer.set(Some(found));
                }
                // Another version of RELMO wrote it. The next draft gets a new number.
                None => browser::store(self.key(), None),
            },
        }
        self.has_looked.set(true);
    }

    /// Whether the only news is the license that the form has chosen on its own. That alone
    /// is no draft.
    fn only_has_default(self, draft: &Draft) -> bool {
        let license = draft.dataset.license.as_ref();
        let saved = self.saved.peek();
        let is_default = *self.form.is_new.peek()
            && saved.dataset.license.is_none()
            && license.is_some_and(rights::is_default);
        is_default && {
            let mut before = draft.clone();
            before.dataset.license = None;
            before == *saved
        }
    }

    /// Starts the time until the next save if there is something new.
    fn compare(mut self, draft: &Draft) {
        if self.offer.peek().is_some() {
            return;
        }
        self.stop_timer();
        if self.only_has_default(draft) {
            self.saved.set(draft.clone());
        }
        if *draft == *self.saved.peek() {
            self.waits_since.set(None);
            return;
        }
        self.status.set(Status::Waiting);
        let now = browser::now();
        let since = self.waits_since.peek().unwrap_or(now);
        self.waits_since.set(Some(since));
        let rest = (since + LONGEST_WAIT - now).max(0.0);
        self.save_in(PAUSE.min(rest as u32));
    }

    fn save_in(mut self, pause: u32) {
        self.stop_timer();
        let task = spawn(async move {
            TimeoutFuture::new(pause).await;
            // From here on nobody may cancel it.
            self.timer.set(None);
            self.save().await;
        });
        self.timer.set(Some(task));
    }

    /// Saves what is new without waiting for anything, because the page may be gone soon.
    fn save_at_once(self) {
        if !self.has_changes() || *self.is_saving.peek() {
            return;
        }
        self.stop_timer();
        if let Some(rest) = self.send() {
            dioxus::core::spawn_forever(rest);
        }
    }

    fn stop_timer(mut self) {
        let timer = self.timer.peek().to_owned();
        if let Some(timer) = timer {
            timer.cancel();
            self.timer.set(None);
        }
    }

    async fn wait(self) {
        while *self.is_saving.peek() || !*self.has_looked.peek() {
            TimeoutFuture::new(PATIENCE).await;
        }
    }

    async fn save(self) {
        self.wait().await;
        if let Some(rest) = self.send() {
            rest.await;
        }
    }

    /// Sends the draft if there is something new. The rest is waiting for the answer.
    fn send(mut self) -> Option<impl Future<Output = ()> + use<>> {
        let draft = self.form.draft();
        if draft == *self.saved.peek() {
            return None;
        }
        self.waits_since.set(None);
        self.is_saving.set(true);
        // While the server cannot be reached, every attempt would be news.
        if !matches!(&*self.status.peek(), Status::Failed(_)) {
            self.status.set(Status::Saving);
        }
        let answer = api::save_draft(self.id.peek().as_deref(), draft.clone());
        Some(async move {
            let result = answer.await;
            self.is_saving.set(false);
            match result {
                Ok(saved) => {
                    self.saved.set(draft);
                    self.keep(saved.id, saved.updated_at);
                }
                Err(failure) => {
                    self.status.set(Status::Failed(failure.to_string()));
                    if self.timer.peek().is_none() {
                        self.save_in(RETRY);
                    }
                }
            }
        })
    }

    fn keep(mut self, id: String, at: String) {
        browser::store(self.key(), Some(&id));
        self.id.set(Some(id));
        // Somebody may have typed something in the meantime.
        if self.timer.peek().is_none() {
            let is_file = false;
            self.status.set(Status::Saved { at, is_file });
        }
    }

    /// Saves now what would be saved in a moment.
    pub async fn flush(self) {
        if self.timer.peek().is_some() {
            self.stop_timer();
            self.save().await;
        } else {
            self.wait().await;
        }
    }

    /// Tells the drafts that there is a file with the same content.
    pub fn mark_file(mut self) {
        if let Status::Saved { is_file, .. } = &mut *self.status.write() {
            *is_file = true;
        }
    }

    /// Deletes the draft. What the form contains now needs no new one until it changes.
    pub fn delete(mut self) {
        self.stop_timer();
        self.saved.set(self.form.draft());
        spawn(async move {
            self.wait().await;
            let id = self.id.peek().clone();
            let Some(id) = id else {
                self.status.set(Status::Ready);
                return;
            };
            match api::delete_draft(&id).await {
                Ok(()) | Err(api::Failure::Status(404)) => {
                    self.id.set(None);
                    browser::store(self.key(), None);
                    self.status.set(Status::Deleted);
                }
                // The next draft replaces it.
                Err(failure) => self.status.set(Status::Failed(failure.to_string())),
            }
        });
    }

    fn restore(mut self) {
        let Some(found) = self.offer.take() else {
            return;
        };
        self.form.restore(found.draft.unwrap_or_default());
        self.saved.set(self.form.draft());
        self.keep(found.id, found.updated_at);
        spawn(async move {
            doi::check(self.form).await;
        });
    }

    fn discard(mut self) {
        let Some(found) = self.offer.take() else {
            return;
        };
        let untouched = self.saved.peek().clone();
        self.id.set(Some(found.id));
        self.delete();
        // Something may have been typed before the question came.
        self.saved.set(untouched);
        self.compare(&self.form.draft());
    }
}

/// Asks what to do with the draft from an earlier visit.
#[component]
pub fn RestoreDialog() -> Element {
    let i18n = use_context::<I18n>();
    let drafts = use_context::<Drafts>();
    let mut assistant = use_context::<Assistant>();
    let Some(found) = (drafts.offer)() else {
        return rsx! {};
    };
    let moment = browser::formatted(&found.updated_at, &i18n.language(), true);
    let question = if moment.is_empty() {
        i18n.t("autosave.restore.foundWithoutTimestamp")
    } else {
        let key = "autosave.restore.foundWithTimestamp";
        i18n.fill(key, &[("timestamp", &moment)])
    };
    rsx! {
        Dialog {
            id: "restore",
            title: i18n.t("autosave.restore.title"),
            footer: rsx! {
                button {
                    r#type: "button",
                    class: BUTTON_DANGER,
                    onclick: move |_| {
                        drafts.discard();
                        assistant.focus("form");
                    },
                    {i18n.t("autosave.restore.actions.discard")}
                }
                button {
                    r#type: "button",
                    class: BUTTON_PRIMARY,
                    // Otherwise the browser would choose the button that discards the draft.
                    autofocus: true,
                    onclick: move |_| {
                        drafts.restore();
                        assistant.focus("form");
                    },
                    {i18n.t("autosave.restore.actions.restore")}
                }
            },
            p { "{question}" }
        }
    }
}

impl Status {
    /// What the bar at the bottom says about it, and in which colour.
    fn describe(&self, i18n: I18n) -> (String, &'static str) {
        let text = |name: &str| i18n.t(&format!("autosave.status.{name}"));
        match self {
            Self::Ready => (text("idle"), "idle"),
            Self::Waiting => (text("pending"), "idle"),
            Self::Saving => (text("saving"), "idle"),
            Self::Saved { at, is_file } => {
                let time = browser::formatted(at, &i18n.language(), false);
                let key = match is_file {
                    true => "autosave.status.manualWithTime",
                    false => "autosave.status.syncedWithTime",
                };
                (i18n.fill(key, &[("time", &time)]), "good")
            }
            Self::Failed(detail) => (
                i18n.fill("autosave.status.error", &[("detail", detail)]),
                "bad",
            ),
            Self::Deleted => (text("cleared"), "idle"),
        }
    }

    /// While somebody types, a screen reader should not hear about every key press.
    fn is_news(&self) -> bool {
        matches!(self, Self::Saved { .. } | Self::Failed(_) | Self::Deleted)
    }
}

/// Says when the last draft was saved.
#[component]
pub fn DraftStatus() -> Element {
    let i18n = use_context::<I18n>();
    let drafts = use_context::<Drafts>();
    let status = drafts.status.read();
    let (text, tone) = status.describe(i18n);
    rsx! {
        p { id: "draft-status", class: "draft-status", "data-tone": tone, "aria-hidden": status.is_news().then_some("true"), "{text}" }
    }
}

/// Tells screen readers about the drafts, and everybody if they cannot be saved. On phones,
/// the rest is only in the menu.
#[component]
pub fn DraftNews() -> Element {
    let i18n = use_context::<I18n>();
    let drafts = use_context::<Drafts>();
    let status = drafts.status.read();
    let (text, tone) = status.describe(i18n);
    rsx! {
        p { class: "sr-only", role: "status",
            if status.is_news() {
                "{text}"
            }
        }
        if let Status::Failed(_) = &*status {
            p { class: "draft-status basis-full md:hidden", "data-tone": tone, "aria-hidden": "true", "{text}" }
        }
    }
}
