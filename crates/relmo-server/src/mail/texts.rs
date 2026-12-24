//! The mails of ELMO. The curators at GFZ get theirs in German, researchers in English.

use relmo_core::submission::FEEDBACK_QUESTIONS;

use crate::page::escape;

/// What the curators have to know about a submission.
pub struct Summary<'a> {
    pub id: u64,
    pub weeks: Option<u8>,
    pub data_url: &'a str,
    pub title: &'a str,
    pub first_author: &'a str,
    /// The first contact, who gets the answers.
    pub contact: &'a str,
    /// The addresses of all contacts.
    pub contacts: Vec<&'a str>,
    /// For example `22.12.2026 10:00:00`.
    pub submitted_at: &'a str,
    pub has_data_description: bool,
    /// The DOI of a published dataset that gets a new version.
    pub published_doi: Option<&'a str>,
}

/// What ICGEM has to know about a model, besides the [`Summary`].
pub struct Model<'a> {
    /// `None` if the curators of GFZ have to reserve one.
    pub doi: Option<&'a str>,
    /// Where ICGEM puts the model into its database.
    pub upload_url: &'a str,
}

pub struct Text {
    pub subject: String,
    pub text: String,
    pub html: String,
}

fn priority(weeks: Option<u8>) -> &'static str {
    match weeks {
        Some(2) => "high",
        Some(4) => "normal",
        Some(6) => "low",
        _ => "undefined",
    }
}

/// Names and titles must not start new lines, neither in the subject nor in the text.
fn one_line(text: &str) -> String {
    let words = text.split(|it: char| it.is_whitespace() || it.is_control());
    let words: Vec<_> = words.filter(|word| !word.is_empty()).collect();
    words.join(" ")
}

impl Summary<'_> {
    fn contacts(&self) -> String {
        match self.contacts.join(", ") {
            contacts if contacts.is_empty() => "not provided".to_owned(),
            contacts => contacts,
        }
    }
}

/// `icgem` is the address that has to hear about the DOI of a model.
pub fn for_curators(summary: &Summary, icgem: Option<&String>) -> Text {
    let Summary {
        id, submitted_at, ..
    } = summary;
    let priority = priority(summary.weeks);
    let weeks = summary
        .weeks
        .map_or("not specified".to_owned(), |weeks| format!("{weeks} weeks"));
    let contacts = summary.contacts();
    let description = if summary.has_data_description {
        " und die Datenbeschreibung"
    } else {
        ""
    };
    let (address, link) = if summary.data_url.is_empty() {
        ("not provided".to_owned(), "nicht angegeben".to_owned())
    } else {
        let url = escape(summary.data_url);
        (
            summary.data_url.to_owned(),
            format!(r#"<a href="{url}">{url}</a>"#),
        )
    };

    let first_author = one_line(summary.first_author);
    let contact = one_line(summary.contact);
    let mut text = format!("Erstautor: {first_author}\nKontaktperson: {contact}\n\n");
    let mut html = format!(
        "<p><strong>Erstautor:</strong> {}<br><strong>Kontaktperson:</strong> {}</p>\n",
        escape(&first_author),
        escape(&contact)
    );
    if let Some(doi) = summary.published_doi {
        let notice = format!(
            "Manuelle Kuration: bestehende GFZ-DOI {doi} und neue Hauptversion prüfen. RELMO hat den DataCite-Eintrag nicht aktualisiert."
        );
        text.push_str(&format!("{notice}\n\n"));
        html.push_str(&format!("<p><strong>{}</strong></p>\n", escape(&notice)));
    }
    text.push_str(&format!(
        "\
Neue Metadaten-Einreichung von RELMO

Hallo! Ich bin RELMO und eine neue Metadaten-Einreichung wurde mit folgenden Details übermittelt:

Nummer der Einreichung in RELMO: {id}
Priorität: {weeks} ({priority})
URL zu den Daten: {address}
Contact email addresses provided by the author(s): {contacts}
Eingereicht am: {submitted_at}

Ich habe die Metadaten{description} an diese E-Mail angehängt.

Und jetzt an die Arbeit! Die Dringlichkeit dieses Datensatzes ist {priority}! Aber ich habe bereits den größten Teil der Arbeit für Sie erledigt ;-)

Diese E-Mail wurde automatisch von RELMO generiert.
"
    ));
    let contacts = escape(&contacts);
    html.push_str(&format!(
        "\
<h2>Neue Metadaten-Einreichung von RELMO</h2>
<p>Hallo! Ich bin RELMO und eine neue Metadaten-Einreichung wurde mit folgenden Details übermittelt:</p>
<ul>
<li><strong>Nummer der Einreichung in RELMO:</strong> {id}</li>
<li><strong>Priorität:</strong> {weeks} ({priority})</li>
<li><strong>URL zu den Daten:</strong> {link}</li>
<li><strong>Contact email addresses provided by the author(s):</strong> {contacts}</li>
<li><strong>Eingereicht am:</strong> {submitted_at}</li>
</ul>
<p>Ich habe die Metadaten{description} an diese E-Mail angehängt.</p>
<p>Und jetzt an die Arbeit! Die Dringlichkeit dieses Datensatzes ist <strong>{priority}</strong>! Aber ich habe bereits den größten Teil der Arbeit für Sie erledigt ;-)</p>
<hr>
<p><small>Diese E-Mail wurde automatisch von RELMO generiert.</small></p>
"
    ));
    if let Some(icgem) = icgem {
        let origin = "These metadata originate from RELMO-GEM, the edition of RELMO used to describe global gravity field models for ICGEM. The author(s) did not supply a DOI.";
        let request = format!("Once the DOI is reserved, please communicate it to {icgem}");
        let reason = "so the model can be uploaded to the ICGEM database.";
        text.push_str(&format!("\n{origin}\n{request} {reason}\n"));
        let request = escape(&request);
        html.push_str(&format!(
            "<hr>\n<p>{origin}</p>\n<p><strong>{request}</strong> {reason}</p>\n"
        ));
    }
    Text {
        subject: one_line(&format!("{id} {contact} {}", summary.title)),
        text,
        html,
    }
}

/// Tells ICGEM about a new model and whether it can go into the database already.
pub fn for_icgem(summary: &Summary, model: &Model) -> Text {
    let or_missing = |value: &str| match value {
        "" => "not provided".to_owned(),
        value => value.to_owned(),
    };
    let facts = [
        ("RELMO submission number", summary.id.to_string()),
        ("Model title", or_missing(summary.title)),
        ("DOI", or_missing(model.doi.unwrap_or_default())),
        ("Priority", priority(summary.weeks).to_owned()),
        ("URL to primary data", or_missing(summary.data_url)),
        (
            "Contact addresses provided by the author(s)",
            summary.contacts(),
        ),
        ("Submitted at", summary.submitted_at.to_owned()),
        (
            "GFZ Data Services email sent",
            model.doi.is_none().to_string(),
        ),
    ];
    let next = match model.doi {
        Some(doi) => format!(
            "The author(s) already provided the DOI {doi}. The upload to the ICGEM database can start straight away at"
        ),
        None => "Please wait for the DOI generated by GFZ Data Services before uploading the model to the ICGEM database at".to_owned(),
    };
    let attached = if summary.has_data_description && model.doi.is_some() {
        "The ICGEM metadata file and the data description are attached."
    } else {
        "The ICGEM metadata file is attached."
    };
    let title = "New gravity field model registration from RELMO-GEM";
    let end = "This email was generated automatically by RELMO-GEM.";

    let lines = facts
        .iter()
        .map(|(name, value)| format!("{name}: {value}\n"));
    let items = facts.iter().map(|(name, value)| {
        let value = escape(value);
        format!("<li><strong>{name}:</strong> {value}</li>\n")
    });
    let url = model.upload_url;
    let link = escape(url);
    Text {
        subject: format!("RELMO-GEM model registration (number: {})", summary.id),
        text: format!(
            "\
{title}

{}
Next step: {next} {url}.

{attached}

{end}
",
            lines.collect::<String>()
        ),
        html: format!(
            "\
<h2>{title}</h2>
<ul>
{}</ul>
<p><strong>Next step:</strong> {} <a href=\"{link}\">{link}</a>.</p>
<p>{attached}</p>
<hr>
<p><small>{end}</small></p>
",
            items.collect::<String>(),
            escape(&next)
        ),
    }
}

/// Tells a contact that the submission has arrived.
pub fn for_contact(name: &str, title: &str) -> Text {
    let name = if name.is_empty() { "researcher" } else { name };
    let (titled, titled_html) = if title.is_empty() {
        (String::new(), String::new())
    } else {
        (
            format!(" titled \"{title}\""),
            format!(" titled \"<strong>{}</strong>\"", escape(title)),
        )
    };
    let next = "The data curators will now review your submission. If further information is needed, they will contact you.";
    Text {
        subject: "Confirmation of your data submission to RELMO".to_owned(),
        text: format!(
            "\
Dear {name},

Thank you for your data submission to RELMO.
Your data entry{titled} has been received successfully.
{next}

Best regards
RELMO
"
        ),
        html: format!(
            "\
<p>Dear {},</p>
<p>Thank you for your data submission to RELMO.</p>
<p>Your data entry{titled_html} has been received successfully.</p>
<p>{next}</p>
<p>Best regards<br>RELMO</p>
",
            escape(name)
        ),
    }
}

/// The questions of ELMO's feedback form.
const QUESTIONS: [&str; FEEDBACK_QUESTIONS] = [
    "Welche Funktionen des neuen Metadaten-Editors finden Sie besonders hilfreich?",
    "Gibt es eine bestimmte Design- oder Benutzeroberflächen-Änderung, die Ihnen gefällt?",
    "Was finden Sie positiv an der Benutzerfreundlichkeit des neuen Editors?",
    "Welche Funktionen des neuen Editors finden Sie schwer zu bedienen?",
    "Gibt es Aspekte der Benutzeroberfläche, die Sie verwirrend oder störend finden?",
    "Vermissen Sie bestimmte Funktionen im neuen Metadaten-Editor?",
    "Gibt es eine spezielle Verbesserung, die Sie gerne sehen würden?",
];

/// Subject and text of a feedback.
pub fn feedback(
    answers: &[String; FEEDBACK_QUESTIONS],
    edition: &str,
    instance: &str,
    sent_at: &str,
) -> (String, String) {
    let answers: String = (QUESTIONS.iter().zip(answers).enumerate())
        .map(|(index, (question, answer))| {
            format!("{}. {question}\n{}\n\n", index + 1, answer.trim())
        })
        .collect();
    (
        format!("Neues RELMO Feedback - {sent_at} [{edition}]"),
        format!(
            "\
Neues Feedback über RELMO erhalten:

RELMO-Version: {edition}
---

{answers}---
Eingereicht am: {sent_at}
Von: {instance}
"
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_from_the_form_becomes_markup() {
        let summary = Summary {
            id: 7,
            weeks: Some(2),
            data_url: "https://x.example/\"><script>",
            title: "<b>GOCO",
            first_author: "<i>Eva\r\nMüller",
            contact: "Jane\nBcc: <b>",
            contacts: vec!["<b>@example.org"],
            submitted_at: "22.12.2026 10:00:00",
            has_data_description: true,
            published_doi: Some("10.5880/<i>"),
        };
        let text = for_curators(&summary, None);
        assert_eq!(text.subject, "7 Jane Bcc: <b> <b>GOCO");
        let start = "Erstautor: <i>Eva Müller\nKontaktperson: Jane Bcc: <b>\n\nManuelle Kuration";
        assert!(text.text.starts_with(start), "{}", text.text);
        for markup in ["<script>", "<b>", "<i>"] {
            assert!(!text.html.contains(markup), "{markup}");
        }
        assert!(text.text.contains("2 weeks (high)"));
        assert!(text.text.contains("Metadaten und die Datenbeschreibung"));

        let model = Model {
            doi: Some("10.5880/<i>"),
            upload_url: "https://icgem.example/?a=1&b=2",
        };
        let icgem = for_icgem(&summary, &model);
        for markup in ["<script>", "<b>", "<i>", "&b=2"] {
            assert!(!icgem.html.contains(markup), "{markup}");
        }
        assert!(icgem.text.contains("at https://icgem.example/?a=1&b=2."));

        let text = for_contact("<b>", "A & B");
        assert!(text.html.contains("Dear &lt;b&gt;,"));
        assert!(text.html.contains("<strong>A &amp; B</strong>"));
        assert!(text.text.contains("titled \"A & B\""));
        assert!(for_contact("", "").text.starts_with("Dear researcher,"));
    }
}
