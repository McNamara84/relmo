//! Sends the dataset to the curators, once everything in the form is right.

use dioxus::prelude::*;
use relmo_core::config::{ClientConfig, Variant};
use relmo_core::submission::{
    Accepted, Event, EventKind, LARGEST_DESCRIPTION, Proof, Reason, Refused, Submission,
};
use relmo_core::validation::{Issue, Mistake, Place};

use crate::doi::{self, DoiState};
use crate::drafts::Drafts;
use crate::files::FileField;
use crate::form::{self, Form};
use crate::i18n::I18n;
use crate::icons::{Glyph, Icon};
use crate::lists::Lists;
use crate::related_work::format_issues;
use crate::rights::Rights;
use crate::ui::{
    Assistant, BUTTON, BUTTON_PRIMARY, Busy, Dialog, Input, Rich, Select, TextField, Trap,
};
use crate::{api, browser};

/// Weeks until the publication is needed and what ELMO calls it.
const URGENCIES: [(&str, &str); 3] = [
    ("2", "modals.submit.high"),
    ("4", "modals.submit.normal"),
    ("6", "modals.submit.low"),
];

#[derive(Clone, Debug, PartialEq)]
enum Step {
    /// The form is not being submitted.
    Editing,
    /// The registry looks for the DOI.
    Checking,
    Incomplete(Vec<Issue>, Option<DoiProblem>),
    /// The questions that belong to the submission and not to the dataset.
    Asking,
    Done(Accepted),
}

/// What the registry has against the DOI or the version.
#[derive(Clone, Debug, PartialEq)]
struct DoiProblem {
    /// The id of the field.
    field: &'static str,
    /// Key of the field's name.
    name: &'static str,
    text: String,
}

/// Everything that prevents the submission, except for what the registry has against the DOI.
pub fn issues(
    form: Form,
    lists: Lists,
    rights: Rights,
    institutions_as_contact: bool,
) -> Vec<Issue> {
    let mut issues = form.issues(institutions_as_contact);
    issues.extend(format_issues(form, lists));
    let missing_license = Issue {
        place: Place::Dataset,
        mistake: Mistake::License,
    };
    if !rights.is_allowed() && !issues.contains(&missing_license) {
        issues.push(missing_license);
    }
    issues
}

#[component]
pub fn SubmitButton(config: ClientConfig) -> Element {
    let i18n = use_context::<I18n>();
    let mut form = use_context::<Form>();
    let lists = use_context::<Lists>();
    let rights = use_context::<Rights>();
    let drafts = use_context::<Drafts>();
    let mut assistant = use_context::<Assistant>();
    let mut step = use_signal(|| Step::Editing);
    let mut close = move |next: &str| {
        step.set(Step::Editing);
        form.show(next);
        assistant.focus(next);
    };
    let institutions_as_contact = config.institutions_as_contact;

    let check = move || async move {
        if form.has_open_input(i18n, assistant) {
            return;
        }
        step.set(Step::Checking);
        let problem = check_doi(form, i18n).await;
        let issues = issues(form, lists, rights, institutions_as_contact);
        if issues.is_empty() && problem.is_none() {
            step.set(Step::Asking);
        } else {
            form.point_out(&issues);
            step.set(Step::Incomplete(issues, problem));
        }
    };

    rsx! {
        button {
            id: "action-submit",
            r#type: "button",
            class: BUTTON_PRIMARY,
            title: i18n.t("buttons.submitTooltip"),
            "aria-haspopup": "dialog",
            // A disabled button would lose the focus.
            "aria-disabled": if step() == Step::Checking { "true" },
            onclick: move |_| async move {
                if step() == Step::Editing {
                    check().await;
                }
            },
            if step() == Step::Checking {
                Glyph { icon: Icon::Loader, class: "size-5 animate-spin" }
            } else {
                Glyph { icon: Icon::Send }
            }
            {i18n.t("buttons.submit")}
        }
        match step() {
            Step::Editing | Step::Checking => rsx! {},
            Step::Incomplete(issues, problem) => rsx! {
                IncompleteDialog {
                    issues,
                    problem,
                    address: config.submission_address.clone(),
                    onclose: move |field: String| close(&field),
                }
            },
            Step::Asking => rsx! {
                SubmitDialog {
                    variant: config.variant,
                    onclose: move |()| close("action-submit"),
                    ondone: move |accepted| {
                        // As in ELMO, the form keeps its content.
                        drafts.delete();
                        step.set(Step::Done(accepted));
                    },
                    onrefuse: move |refused: Refused| match refused.reason {
                        Reason::Dataset => {
                            form.point_out(&refused.issues);
                            step.set(Step::Incomplete(refused.issues, None));
                        }
                        reason => {
                            if reason == Reason::LicenseNotAllowed {
                                rights.reload();
                            }
                            assistant.notify(true, explain(i18n, &reason, &refused.message));
                            close(field_of(&reason).unwrap_or("action-submit"));
                        }
                    },
                }
            },
            Step::Done(accepted) => rsx! {
                DoneDialog { accepted, onclose: move |()| close("action-submit") }
            },
        }
    }
}

/// Makes sure that a DOI can be used.
async fn check_doi(mut form: Form, i18n: I18n) -> Option<DoiProblem> {
    match doi::check(form).await {
        DoiState::Blocked(key) => Some(DoiProblem {
            field: "doi",
            name: "resourceInfo.doi",
            text: i18n.t(key),
        }),
        DoiState::Published { next } => {
            let version = form.general.peek().version.trim().to_owned();
            if version.is_empty() {
                form.general.write().version = next;
            } else if version != next {
                let text = i18n.fill("resourceInfo.doiVersionMismatch", &[("version", &next)]);
                return Some(DoiProblem {
                    field: "version",
                    name: "resourceInfo.version",
                    text,
                });
            }
            None
        }
        DoiState::New | DoiState::Checking => None,
    }
}

/// The field that has to be changed before the server accepts the dataset.
fn field_of(reason: &Reason) -> Option<&'static str> {
    match reason {
        Reason::UnknownDoi | Reason::UncheckedDoi | Reason::UnclearVersion => Some("doi"),
        Reason::WrongVersion { .. } => Some("version"),
        Reason::LicenseNotAllowed => Some("license"),
        _ => None,
    }
}

fn explain(i18n: I18n, reason: &Reason, message: &str) -> String {
    let key = match reason {
        Reason::Request | Reason::Dataset => {
            return format!("{} ({message})", i18n.t("alerts.submitError"));
        }
        Reason::WrongVersion { expected } => {
            return i18n.fill("resourceInfo.doiVersionMismatch", &[("version", expected)]);
        }
        Reason::MailFailed { id, contact } => {
            let id = id.map(|id| id.to_string()).unwrap_or_default();
            return i18n.fill(
                "relmo.submit.mailFailed",
                &[("id", &id), ("contact", contact)],
            );
        }
        Reason::Token => "relmo.submit.token",
        Reason::TooManyRequests => "modals.feedback.errorRateLimit",
        Reason::TooFast => "modals.feedback.errorTooFast",
        Reason::UnknownDoi => "resourceInfo.doiNotFoundBlocked",
        Reason::UncheckedDoi => "resourceInfo.doiLookupBlocked",
        Reason::UnclearVersion => "resourceInfo.doiVersionBlocked",
        Reason::LicenseNotAllowed => "rights.availability.retained",
        Reason::LicensesUnavailable => "rights.availability.unavailable",
        Reason::DataUrl => "relmo.submit.urlInvalid",
        Reason::DescriptionType => "relmo.submit.fileType",
        Reason::DescriptionSize => "relmo.submit.fileSize",
        Reason::DescriptionEmpty => "relmo.submit.fileEmpty",
        Reason::NotSaved => "relmo.submit.notSaved",
    };
    i18n.t(key)
}

/// Lists what is missing. `onclose` gets the id of the field that comes next.
#[component]
fn IncompleteDialog(
    issues: Vec<Issue>,
    problem: Option<DoiProblem>,
    address: Option<String>,
    onclose: EventHandler<String>,
) -> Element {
    let i18n = use_context::<I18n>();
    let form = use_context::<Form>();
    let name = |issue: &Issue| match form::names(issue) {
        (Some((list, index)), field) => {
            format!("{} {}: {}", i18n.t(list), index + 1, i18n.t(field))
        }
        (None, field) => i18n.t(field),
    };
    // These fields come before all others.
    let line = |it: DoiProblem| {
        (
            it.field.to_owned(),
            format!("{}: {}", i18n.t(it.name), it.text),
        )
    };
    let mut lines: Vec<(String, String)> = problem.map(line).into_iter().collect();
    for issue in &issues {
        let line = (form.field(issue), name(issue));
        // Several mistakes can belong to the same field.
        if !lines.contains(&line) {
            lines.push(line);
        }
    }
    let first = lines.first().map(|(field, _)| field.clone());
    let close = move || onclose.call(first.clone().unwrap_or_default());
    rsx! {
        Dialog {
            id: "incomplete",
            title: i18n.t("modals.validationFailed.title"),
            onclose: {
                let close = close.clone();
                move |()| close()
            },
            footer: rsx! {
                button { r#type: "button", class: BUTTON_PRIMARY, onclick: move |_| close(), {i18n.t("modals.validationFailed.close")} }
            },
            div { class: "flex flex-col gap-3",
                p { {i18n.t("modals.validationFailed.greeting")} }
                p { {i18n.t("modals.validationFailed.body")} }
                ul { class: "list-disc pl-6",
                    for (field , name) in lines {
                        li { key: "{field} {name}",
                            button {
                                r#type: "button",
                                class: "link min-h-7 text-left",
                                onclick: move |_| onclose.call(field.clone()),
                                "{name}"
                            }
                        }
                    }
                }
                if let Some(address) = address {
                    p {
                        Rich { text: i18n.rich("modals.validationFailed.saveHint").replace("{email}", &address) }
                    }
                }
                p { {i18n.t("modals.validationFailed.fixHint")} }
                p {
                    Rich { text: i18n.rich("modals.validationFailed.guideHint") }
                }
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Sending {
    No,
    Running,
    Refused(Reason, String),
}

#[component]
fn SubmitDialog(
    variant: Variant,
    onclose: EventHandler<()>,
    ondone: EventHandler<Accepted>,
    /// The server found something that has to be changed in the form.
    onrefuse: EventHandler<Refused>,
) -> Element {
    let i18n = use_context::<I18n>();
    let form = use_context::<Form>();
    let drafts = use_context::<Drafts>();
    let mut weeks = use_signal(String::new);
    let mut data_url = use_signal(String::new);
    let mut description = use_signal(|| None::<web_sys::File>);
    let mut has_agreed = use_signal(|| false);
    let trap = use_signal(String::new);
    let mut state = use_signal(|| Sending::No);
    // The server measures from here how long somebody needed.
    use_future(|| async {
        let _ = api::start().await;
    });

    let send = move || async move {
        state.set(Sending::Running);
        drafts.flush().await;
        // The same token as before, unless the server was started again in between.
        let token = api::start().await.map(|start| start.token);
        let submission = Submission {
            proof: Proof {
                token: token.unwrap_or_default(),
                trap: trap.peek().clone(),
            },
            dataset: form.dataset(),
            weeks: weeks.peek().parse().ok(),
            data_url: data_url.peek().trim().to_owned(),
        };
        let file = description.peek().clone();
        let result = api::submit(&submission, file.as_ref()).await;
        let status = match &result {
            Ok(_) => "success".to_owned(),
            Err(refused) => format!("{:?}", refused.reason),
        };
        dioxus::core::spawn_forever(api::log(Event {
            kind: EventKind::Submit,
            status,
            seconds: Some(browser::seconds_since_start()),
        }));
        match result {
            Ok(accepted) => ondone.call(accepted),
            Err(refused)
                if refused.reason == Reason::Dataset || field_of(&refused.reason).is_some() =>
            {
                onrefuse.call(refused);
            }
            Err(refused) => state.set(Sending::Refused(refused.reason, refused.message)),
        }
    };
    let choose = move |file: web_sys::File| {
        let name = file.name().to_lowercase();
        let has_type = [".pdf", ".doc", ".docx"]
            .iter()
            .any(|it| name.ends_with(it));
        let problem = if !has_type {
            Some(Reason::DescriptionType)
        } else if file.size() > LARGEST_DESCRIPTION as f64 {
            Some(Reason::DescriptionSize)
        } else if file.size() == 0.0 {
            Some(Reason::DescriptionEmpty)
        } else {
            None
        };
        description.set(problem.is_none().then_some(file));
        state.set(match problem {
            Some(reason) => Sending::Refused(reason, String::new()),
            None => Sending::No,
        });
    };

    let is_running = *state.read() == Sending::Running;
    let cancel = move || {
        // Nobody can take back what is already on its way.
        if *state.peek() != Sending::Running {
            onclose.call(());
        }
    };
    let (mut url_error, mut file_error, mut error) = (None, None, None);
    if let Sending::Refused(reason, message) = &*state.read() {
        let text = Some(explain(i18n, reason, message));
        match reason {
            Reason::DataUrl => url_error = text,
            Reason::DescriptionType | Reason::DescriptionSize | Reason::DescriptionEmpty => {
                file_error = text;
            }
            _ => error = text,
        }
    }
    rsx! {
        Dialog {
            id: "submit",
            title: i18n.t("modals.submit.title"),
            onclose: move |()| cancel(),
            footer: rsx! {
                button { r#type: "button", class: BUTTON, disabled: is_running, onclick: move |_| cancel(), {i18n.t("general.cancel")} }
                button {
                    r#type: "button",
                    class: BUTTON_PRIMARY,
                    disabled: !has_agreed() || is_running,
                    onclick: move |_| send(),
                    Glyph { icon: Icon::Send }
                    {i18n.t("buttons.submit")}
                }
            },
            div { class: "flex flex-col gap-4",
                Select {
                    id: "submit-urgency",
                    label: i18n.t("modals.submit.urgency"),
                    value: weeks(),
                    options: URGENCIES.map(|(weeks, key)| {
                        let name = i18n.fill("relmo.submit.weeks", &[("name", &i18n.t(key)), ("weeks", weeks)]);
                        (weeks.to_owned(), name)
                    }).to_vec(),
                    placeholder: i18n.t("modals.submit.urgencyNotice"),
                    onchange: move |value| weeks.set(value),
                }
                TextField {
                    id: "submit-url",
                    kind: Input::Url,
                    label: i18n.t("modals.submit.url"),
                    value: data_url(),
                    placeholder: "https://…",
                    error: url_error,
                    oninput: move |value| {
                        data_url.set(value);
                        if matches!(&*state.peek(), Sending::Refused(Reason::DataUrl, _)) {
                            state.set(Sending::No);
                        }
                    },
                }
                // Models of the gravity field are described in the form itself.
                if variant != Variant::Gem {
                    div {
                        p { class: "mb-1 font-semibold",
                            Rich { text: i18n.rich("modals.submit.dataDescription") }
                        }
                        FileField {
                            id: "submit-description",
                            label: i18n.t("relmo.submit.file"),
                            accept: ".pdf,.doc,.docx",
                            error: file_error,
                            onchoose: choose,
                            onremove: move |()| {
                                description.set(None);
                                state.set(Sending::No);
                            },
                        }
                    }
                }
                label { class: "check items-start",
                    input {
                        id: "submit-privacy",
                        class: "mt-0.5 flex-none",
                        r#type: "checkbox",
                        required: true,
                        checked: has_agreed(),
                        onchange: move |event| has_agreed.set(event.checked()),
                    }
                    span { class: "min-w-0",
                        Rich { text: i18n.rich("modals.submit.privacypolice") }
                    }
                }
                Trap { value: trap }
                div { role: "status",
                    if is_running {
                        Busy { text: i18n.t("alerts.processingInfo") }
                    }
                    if let Some(error) = error {
                        p { class: "notice notice-danger", "{error}" }
                    }
                }
            }
        }
    }
}

#[component]
fn DoneDialog(accepted: Accepted, onclose: EventHandler<()>) -> Element {
    let i18n = use_context::<I18n>();
    rsx! {
        Dialog {
            id: "submitted",
            title: i18n.t("alerts.successHeading"),
            onclose,
            footer: rsx! {
                button { r#type: "button", class: BUTTON_PRIMARY, onclick: move |_| onclose.call(()), {i18n.t("relmo.close")} }
            },
            div { class: "flex flex-col gap-3",
                p { {i18n.t("alerts.successMessage")} }
                p { {i18n.fill("relmo.submit.number", &[("id", &accepted.id.to_string())])} }
                if !accepted.unconfirmed.is_empty() {
                    p { class: "notice notice-warning",
                        {i18n.fill("relmo.submit.unconfirmed", &[("addresses", &accepted.unconfirmed.join(", "))])}
                    }
                }
                if accepted.simulated {
                    p { class: "notice notice-warning", {i18n.t("relmo.submit.simulated")} }
                }
            }
        }
    }
}
