//! Sends mails through the SMTP server of the institution.

pub mod texts;

use std::fmt;
use std::time::Duration;

use lettre::message::header::{ContentTransferEncoding, ContentType};
use lettre::message::{Attachment, Body, Mailbox, Message, MultiPart, SinglePart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Tls, TlsParameters};
use lettre::{Address, AsyncSmtpTransport, AsyncTransport, Tokio1Executor};

const TIMEOUT: Duration = Duration::from_secs(30);

/// How the connection to the server is encrypted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Security {
    None,
    /// Starts without encryption and changes to it before anything is sent.
    StartTls,
    Tls,
}

#[derive(Clone)]
pub struct Smtp {
    pub host: String,
    pub port: u16,
    pub security: Security,
    /// User name and password.
    pub login: Option<(String, String)>,
    pub sender: Address,
}

impl fmt::Debug for Smtp {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Settings can end up in the log, the password must not.
        formatter
            .debug_struct("Smtp")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("security", &self.security)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Debug, Default)]
pub enum Delivery {
    /// Nobody told us how to send mail.
    #[default]
    Unknown,
    /// Only write to the log that there would have been a mail.
    Simulated,
    Smtp(Smtp),
}

pub struct Mail {
    /// `None` if the settings do not name anybody.
    pub to: Option<Mailbox>,
    /// The name next to the address of the sender.
    pub from: &'static str,
    /// Who gets the answer. `None` if that is the sender.
    pub reply_to: Option<Mailbox>,
    pub subject: String,
    pub text: String,
    pub html: Option<String>,
    pub files: Vec<File>,
}

#[derive(Clone, Debug)]
pub struct File {
    /// Only plain characters.
    pub name: String,
    pub content_type: &'static str,
    pub content: Vec<u8>,
}

pub struct Mailer {
    delivery: Delivery,
    transport: Option<AsyncSmtpTransport<Tokio1Executor>>,
}

impl Mailer {
    pub fn new(delivery: Delivery) -> Result<Self, String> {
        let transport = match &delivery {
            Delivery::Smtp(smtp) => Some(transport(smtp)?),
            Delivery::Unknown => {
                tracing::warn!("no SMTP_HOST, so submissions and feedback will fail");
                None
            }
            Delivery::Simulated => {
                tracing::warn!("SIMULATE_EMAIL is set, so no mail leaves this server");
                None
            }
        };
        Ok(Self {
            delivery,
            transport,
        })
    }

    pub fn is_simulated(&self) -> bool {
        matches!(self.delivery, Delivery::Simulated)
    }

    pub async fn send(&self, mail: Mail) -> Result<(), String> {
        let (smtp, transport) = match (&self.delivery, &self.transport) {
            (Delivery::Smtp(smtp), Some(transport)) => (smtp, transport),
            (Delivery::Simulated, _) => {
                tracing::info!(
                    from = mail.from,
                    files = mail.files.len(),
                    "simulated a mail"
                );
                return Ok(());
            }
            _ => return Err("this server cannot send mail".to_owned()),
        };
        let Some(to) = mail.to.clone() else {
            return Err("the settings do not say to whom this goes".to_owned());
        };
        // The subject can contain a name, which does not belong into the log.
        let from = mail.from;
        let message = message(mail, to, &smtp.sender).map_err(|error| error.to_string())?;
        transport
            .send(message)
            .await
            .map_err(|error| error.to_string())?;
        tracing::info!(from, "sent a mail");
        Ok(())
    }
}

fn transport(smtp: &Smtp) -> Result<AsyncSmtpTransport<Tokio1Executor>, String> {
    let certificates = || {
        TlsParameters::new(smtp.host.clone())
            .map_err(|error| format!("cannot set up encryption for mail: {error}"))
    };
    let tls = match smtp.security {
        Security::None => Tls::None,
        Security::StartTls => Tls::Required(certificates()?),
        Security::Tls => Tls::Wrapper(certificates()?),
    };
    // "dangerous" only means that the encryption is up to us.
    let mut builder = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&smtp.host)
        .port(smtp.port)
        .tls(tls)
        .timeout(Some(TIMEOUT));
    if let Some((user, password)) = &smtp.login {
        builder = builder.credentials(Credentials::new(user.clone(), password.clone()));
    }
    Ok(builder.build())
}

fn message(mail: Mail, to: Mailbox, sender: &Address) -> Result<Message, lettre::error::Error> {
    let reply_to = mail
        .reply_to
        .unwrap_or_else(|| Mailbox::new(Some("RELMO".to_owned()), sender.clone()));
    let builder = Message::builder()
        .from(Mailbox::new(Some(mail.from.to_owned()), sender.clone()))
        .reply_to(reply_to)
        .to(to)
        .subject(mail.subject);
    let text = SinglePart::plain(mail.text);
    if mail.files.is_empty() && mail.html.is_none() {
        return builder.singlepart(text);
    }
    let mut body = MultiPart::mixed().build();
    body = match mail.html {
        Some(html) => body.multipart(
            MultiPart::alternative()
                .singlepart(text)
                .singlepart(SinglePart::html(html)),
        ),
        None => body.singlepart(text),
    };
    for file in mail.files {
        // Long names are split up in "Content-Disposition", which not every program can
        // read. This is the older place for a name.
        let content_type = format!("{}; name=\"{}\"", file.content_type, file.name);
        let content_type = ContentType::parse(&content_type).unwrap_or(ContentType::TEXT_PLAIN);
        // Otherwise a file without umlauts keeps its bare line feeds, which some mail
        // servers refuse, or gets other line ends than it had.
        let content = Body::new_with_encoding(file.content, ContentTransferEncoding::Base64)
            .expect("everything can be written in Base64");
        body = body.singlepart(Attachment::new(file.name).body(content, content_type));
    }
    builder.multipart(body)
}
