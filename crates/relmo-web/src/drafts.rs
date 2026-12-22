//! Saves what was typed on the server, so that nobody loses it.

use dioxus::core::Task;
use dioxus::prelude::*;
use gloo_timers::future::TimeoutFuture;
use relmo_core::config::Variant;

use crate::api::{self, Draft, Found};
use crate::form::Form;
use crate::i18n::I18n;
use crate::ui::{Assistant, BUTTON_DANGER, BUTTON_PRIMARY, Dialog};
use crate::{browser, doi};

/// Milliseconds without a change before a draft is saved.
const PAUSE: u32 = 15_000;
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
    is_saving: Signal<bool>,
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
            is_saving: Signal::default(),
            offer: Signal::default(),
        });
        use_effect(move || drafts.compare(&form.draft()));
        drafts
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
    }

    /// Starts the time until the next save if there is something new.
    fn compare(mut self, draft: &Draft) {
        if self.offer.peek().is_some() {
            return;
        }
        self.stop_timer();
        if *draft == *self.saved.peek() {
            return;
        }
        self.status.set(Status::Waiting);
        let task = spawn(async move {
            TimeoutFuture::new(PAUSE).await;
            // From here on nobody may cancel it.
            self.timer.set(None);
            self.save().await;
        });
        self.timer.set(Some(task));
    }

    fn stop_timer(mut self) {
        let timer = self.timer.peek().to_owned();
        if let Some(timer) = timer {
            timer.cancel();
            self.timer.set(None);
        }
    }

    async fn wait(self) {
        while *self.is_saving.peek() {
            TimeoutFuture::new(PATIENCE).await;
        }
    }

    async fn save(mut self) {
        self.wait().await;
        let draft = self.form.draft();
        if draft == *self.saved.peek() {
            return;
        }
        self.is_saving.set(true);
        self.status.set(Status::Saving);
        let id = self.id.peek().clone();
        let result = api::save_draft(id.as_deref(), draft.clone()).await;
        self.is_saving.set(false);
        match result {
            Ok(saved) => {
                self.saved.set(draft);
                self.keep(saved.id, saved.updated_at);
            }
            Err(failure) => self.status.set(Status::Failed(failure.to_string())),
        }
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

/// Says when the last draft was saved.
#[component]
pub fn DraftStatus() -> Element {
    let i18n = use_context::<I18n>();
    let drafts = use_context::<Drafts>();
    let text = |name: &str| i18n.t(&format!("autosave.status.{name}"));
    let status = drafts.status.read();
    let text = match &*status {
        Status::Ready => text("idle"),
        Status::Waiting => text("pending"),
        Status::Saving => text("saving"),
        Status::Saved { at, is_file } => {
            let time = browser::formatted(at, &i18n.language(), false);
            let key = match is_file {
                true => "autosave.status.manualWithTime",
                false => "autosave.status.syncedWithTime",
            };
            i18n.fill(key, &[("time", &time)])
        }
        Status::Failed(detail) => i18n.fill("autosave.status.error", &[("detail", detail)]),
        Status::Deleted => text("cleared"),
    };
    let tone = match &*status {
        Status::Saved { .. } => "good",
        Status::Failed(_) => "bad",
        _ => "idle",
    };
    // While somebody types, a screen reader should not hear about every key press.
    let is_news = matches!(
        &*status,
        Status::Saved { .. } | Status::Failed(_) | Status::Deleted
    );
    rsx! {
        p { id: "draft-status", class: "draft-status", "data-tone": tone, "aria-hidden": is_news.then_some("true"), "{text}" }
        p { class: "sr-only", role: "status",
            if is_news {
                "{text}"
            }
        }
    }
}
