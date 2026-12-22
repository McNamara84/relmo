//! Seven questions about the form itself.

use dioxus::prelude::*;
use relmo_core::submission::{FEEDBACK_QUESTIONS, Feedback, Proof, Reason, Refused};

use crate::api;
use crate::i18n::I18n;
use crate::ui::{BUTTON, BUTTON_PRIMARY, Busy, Dialog, TextArea, Trap};

#[derive(Clone, Debug, PartialEq)]
enum State {
    Writing,
    Sending,
    Sent,
    Failed(String),
}

#[component]
pub fn FeedbackDialog(onclose: EventHandler<()>) -> Element {
    let i18n = use_context::<I18n>();
    let mut answers = use_signal(<[String; FEEDBACK_QUESTIONS]>::default);
    let trap = use_signal(String::new);
    let mut state = use_signal(|| State::Writing);
    // The server measures from here how long somebody needed.
    use_future(|| async {
        let _ = api::start().await;
    });

    let send = move || async move {
        state.set(State::Sending);
        let token = api::start().await.map(|start| start.token);
        let feedback = Feedback {
            proof: Proof {
                token: token.unwrap_or_default(),
                trap: trap.peek().clone(),
            },
            answers: answers.peek().clone(),
        };
        state.set(match api::send_feedback(&feedback).await {
            Ok(()) => State::Sent,
            Err(refused) => State::Failed(explain(i18n, refused)),
        });
    };
    let is_empty = answers.read().iter().all(|answer| answer.trim().is_empty());
    let is_sending = *state.read() == State::Sending;
    let is_sent = *state.read() == State::Sent;

    rsx! {
        Dialog {
            id: "feedback",
            title: i18n.t("modals.feedback.label"),
            onclose,
            footer: rsx! {
                if is_sent {
                    button { r#type: "button", class: BUTTON_PRIMARY, onclick: move |_| onclose.call(()), {i18n.t("relmo.close")} }
                } else {
                    button { r#type: "button", class: BUTTON, onclick: move |_| onclose.call(()), {i18n.t("general.cancel")} }
                    button {
                        r#type: "button",
                        class: BUTTON_PRIMARY,
                        disabled: is_empty || is_sending,
                        onclick: move |_| send(),
                        {i18n.t("modals.feedback.sendButton")}
                    }
                }
            },
            div { role: "status",
                match &*state.read() {
                    State::Sent => rsx! {
                        p { class: "notice font-semibold", {i18n.t("modals.feedback.thankYouMessage")} }
                    },
                    State::Sending => rsx! {
                        Busy { text: i18n.t("modals.feedback.sending") }
                    },
                    State::Failed(message) => rsx! {
                        p { class: "notice notice-danger mb-4", "{message}" }
                    },
                    State::Writing => rsx! {},
                }
            }
            if !is_sent {
                div { class: "flex flex-col gap-4",
                    for index in 0..FEEDBACK_QUESTIONS {
                        TextArea {
                            key: "{index}",
                            id: "feedback-{index}",
                            label: i18n.t(&format!("modals.feedback.question{}", index + 1)),
                            value: answers.read()[index].clone(),
                            rows: 2,
                            oninput: move |text| answers.write()[index] = text,
                        }
                    }
                    Trap { value: trap }
                }
            }
        }
    }
}

fn explain(i18n: I18n, refused: Refused) -> String {
    match refused.reason {
        Reason::TooManyRequests => i18n.t("modals.feedback.errorRateLimit"),
        Reason::TooFast => i18n.t("modals.feedback.errorTooFast"),
        Reason::Token => i18n.t("modals.feedback.errorInvalid"),
        Reason::MailFailed { contact, .. } => {
            i18n.fill("relmo.feedback.mailFailed", &[("contact", &contact)])
        }
        _ => format!("{}{}", i18n.t("modals.feedback.error"), refused.message),
    }
}
