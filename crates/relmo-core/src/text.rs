//! Rules for single text values. They follow the patterns of ELMO's form.

/// Characters that ELMO does not allow in the name of a person.
const NOT_IN_NAMES: &str = "§$?!&%=_*+<>";

pub fn is_person_name(value: &str) -> bool {
    !value
        .chars()
        .any(|character| character.is_ascii_digit() || NOT_IN_NAMES.contains(character))
}

/// Accepts `name@host.tld`. Unlike ELMO, top-level domains may be longer than
/// four letters, because addresses such as `name@institute.science` exist.
pub fn is_email(value: &str) -> bool {
    let Some((local, domain)) = value.split_once('@') else {
        return false;
    };
    let local_ok = !local.is_empty()
        && !local.starts_with('.')
        && !local.ends_with('.')
        && local
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._%+-'".contains(c));
    local_ok && domain.is_ascii() && is_host(domain)
}

/// Accepts an address with or without `http://` or `https://`.
pub fn is_website(value: &str) -> bool {
    let rest = value
        .strip_prefix("https://")
        .or_else(|| value.strip_prefix("http://"))
        .unwrap_or(value);
    let (host, path) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    let (host, port) = host.split_once(':').unwrap_or((host, "443"));
    is_host(host) && port.parse::<u16>().is_ok() && !path.chars().any(char::is_whitespace)
}

/// Files need the complete address, but hardly anybody types `https://`.
pub fn with_scheme(value: &str) -> String {
    if value.contains("://") || !is_website(value) {
        value.to_owned()
    } else {
        format!("https://{value}")
    }
}

/// Turns the HTML of a landing page into plain text. Anything else in angle brackets
/// stays, because `a < b` is no markup.
pub fn without_markup(value: &str) -> String {
    const INLINE: [&str; 15] = [
        "a", "b", "em", "font", "i", "mark", "q", "small", "span", "strong", "sub", "sup", "tt",
        "u", "code",
    ];
    const BLOCKS: [&str; 12] = [
        "blockquote",
        "div",
        "h1",
        "h2",
        "h3",
        "h4",
        "li",
        "ol",
        "p",
        "pre",
        "ul",
        "hr",
    ];
    const SPACES: [char; 2] = [' ', '\t'];
    let mut text = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(start) = rest.find('<') {
        let (before, tag) = rest.split_at(start);
        text.push_str(before);
        let name = tag[1..].trim_start_matches('/');
        let name: String = (name.chars())
            .take_while(char::is_ascii_alphanumeric)
            .collect::<String>()
            .to_ascii_lowercase();
        let end = tag
            .find('>')
            .filter(|_| name == "br" || INLINE.contains(&&*name) || BLOCKS.contains(&&*name));
        let Some(end) = end else {
            text.push('<');
            rest = &tag[1..];
            continue;
        };
        rest = &tag[end + 1..];
        if INLINE.contains(&&*name) {
            continue;
        }
        // Next to a line break, HTML shows no spaces.
        text.truncate(text.trim_end_matches(SPACES).len());
        rest = rest.trim_start_matches(SPACES);
        if name == "br" {
            // The HTML may have a line break after it, which means nothing there.
            if let Some(next) = rest.strip_prefix("\r\n").or(rest.strip_prefix('\n')) {
                rest = next.trim_start_matches(SPACES);
            }
            text.push('\n');
        } else if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
    }
    text.push_str(rest);
    without_entities(&text)
}

pub fn without_entities(text: &str) -> String {
    [
        ("&nbsp;", "\u{a0}"),
        ("&gt;", ">"),
        ("&lt;", "<"),
        ("&quot;", "\""),
        ("&#39;", "'"),
        ("&amp;", "&"),
    ]
    .iter()
    .fold(text.to_owned(), |text, (entity, character)| {
        text.replace(entity, character)
    })
}

/// Browsers send line breaks as `\r\n`. Files use `\n`.
pub fn unix_lines(value: &str) -> String {
    value.replace("\r\n", "\n").replace('\r', "\n")
}

/// The letters may come from any script, as in `müller.example`.
fn is_host(host: &str) -> bool {
    let labels: Vec<&str> = host.split('.').collect();
    let Some(top_level) = labels.last() else {
        return false;
    };
    labels.len() >= 2
        && top_level.chars().count() >= 2
        && (top_level.chars().all(char::is_alphabetic) || top_level.starts_with("xn--"))
        && labels.iter().all(|label| {
            !label.is_empty()
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label.chars().all(|c| c.is_alphanumeric() || c == '-')
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_allow_letters_of_any_script() {
        assert!(is_person_name("Müller-Łukasiewicz"));
        assert!(is_person_name("O'Neil"));
        assert!(!is_person_name("Muster2"));
        assert!(!is_person_name("Muster_mann"));
    }

    #[test]
    fn email_addresses() {
        assert!(is_email("erika.muster@gfz.de"));
        assert!(is_email("erika@institute.science"));
        for value in [
            "",
            "erika",
            "erika@gfz",
            "@gfz.de",
            "e rika@gfz.de",
            "a@b@gfz.de",
            // Mail servers need another spelling of these.
            "erika@müller.de",
        ] {
            assert!(!is_email(value), "{value}");
        }
    }

    #[test]
    fn websites() {
        assert!(is_website("https://www.gfz.de/en/staff"));
        assert!(is_website("gfz.de"));
        assert!(is_website("https://www.müller-institut.example/über"));
        assert!(is_website("https://xn--mller-kva.example:8080?page=1"));
        assert!(!is_website("https://gfz"));
        assert!(!is_website("ftp://gfz.de"));
        assert!(!is_website("gfz.de/with space"));
        assert!(!is_website("gfz.de:port"));
        for (typed, complete) in [
            ("gfz.de/en", "https://gfz.de/en"),
            ("http://gfz.de", "http://gfz.de"),
            ("nowhere", "nowhere"),
            ("", ""),
        ] {
            assert_eq!(with_scheme(typed), complete);
        }
    }

    #[test]
    fn markup_becomes_plain_text() {
        for (html, text) in [
            ("one<br>two<BR />\nthree", "one\ntwo\nthree"),
            ("<p>One</p><p>Two</p>", "One\nTwo\n"),
            // This is how the descriptions of GFZ Data Services separate paragraphs.
            (
                "One. <br><br> Two <i>x</i> y. <br> \n Three",
                "One.\n\nTwo x y.\nThree",
            ),
            ("H<sub>2</sub>O at &gt; 5 &deg;C", "H2O at > 5 &deg;C"),
            ("a <a href=\"https://gfz.de\">link</a>", "a link"),
            (
                "a < b and c > d, <unknown> 5 <",
                "a < b and c > d, <unknown> 5 <",
            ),
        ] {
            assert_eq!(without_markup(html), text);
        }
    }
}
