//! Identifiers of the Research Organization Registry: formatting while typing and the
//! check digits.

/// The letters and digits of an ID, by their value. Letters that look like others are missing.
const ALPHABET: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";

/// Turns typed or pasted text, including a ror.org address, into the ID without the address.
/// Text that is no ID stays, so this can run on every key press.
pub fn format(input: &str) -> String {
    const HOST: &str = "ror.org/";
    let input = input.trim().to_ascii_lowercase();
    match input.find(HOST) {
        Some(at) => {
            let mut rest = input[at + HOST.len()..].split(['/', '?', '#']);
            rest.next().unwrap_or_default().to_owned()
        }
        None => input,
    }
}

/// The form in which ROR wants its IDs to be shown.
pub fn address(id: &str) -> String {
    format!("https://ror.org/{id}")
}

/// Checks the form of an ID without the address, and its check digits after ISO 7064.
pub fn is_valid(id: &str) -> bool {
    let Some((number, check)) = id.split_at_checked(7) else {
        return false;
    };
    let number = number.bytes().try_fold(0_u64, |number, byte| {
        let value = ALPHABET.iter().position(|letter| *letter == byte)?;
        Some(number * 32 + value as u64)
    });
    id.starts_with('0')
        && number.is_some_and(|number| check == format!("{:02}", 98 - number * 100 % 97))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_a_pasted_address() {
        for text in [
            "04z8jg394",
            " 04Z8JG394 ",
            "https://ror.org/04z8jg394",
            "http://ror.org/04z8jg394/",
            "ror.org/04z8jg394?lang=de",
        ] {
            assert_eq!(format(text), "04z8jg394", "{text}");
        }
        assert_eq!(format("https://ror.org/"), "");
        assert_eq!(format("grid.23731.34"), "grid.23731.34");
        assert_eq!(address("04z8jg394"), "https://ror.org/04z8jg394");
    }

    #[test]
    fn checks_the_form_and_the_check_digits() {
        for id in ["04z8jg394", "02feahw73", "04wxnsj81"] {
            assert!(is_valid(id), "{id}");
        }
        for id in [
            "",
            "04z8jg395",
            "04z8jg39",
            "04z8jg3940",
            "14z8jg394",
            "04z8ig394",
            "04Z8JG394",
            "äöüäöü394",
        ] {
            assert!(!is_valid(id), "{id}");
        }
    }
}
