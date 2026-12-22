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
    local_ok && is_host(domain)
}

/// Accepts an address with or without `http://` or `https://`.
pub fn is_website(value: &str) -> bool {
    let rest = value
        .strip_prefix("https://")
        .or_else(|| value.strip_prefix("http://"))
        .unwrap_or(value);
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    is_host(host) && !path.chars().any(char::is_whitespace)
}

/// Browsers send line breaks as `\r\n`. Files use `\n`.
pub fn unix_lines(value: &str) -> String {
    value.replace("\r\n", "\n").replace('\r', "\n")
}

fn is_host(host: &str) -> bool {
    let labels: Vec<&str> = host.split('.').collect();
    let Some(top_level) = labels.last() else {
        return false;
    };
    labels.len() >= 2
        && top_level.len() >= 2
        && top_level.chars().all(|c| c.is_ascii_alphabetic())
        && labels.iter().all(|label| {
            !label.is_empty()
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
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
        ] {
            assert!(!is_email(value), "{value}");
        }
    }

    #[test]
    fn websites() {
        assert!(is_website("https://www.gfz.de/en/staff"));
        assert!(is_website("gfz.de"));
        assert!(!is_website("https://gfz"));
        assert!(!is_website("ftp://gfz.de"));
        assert!(!is_website("gfz.de/with space"));
    }
}
