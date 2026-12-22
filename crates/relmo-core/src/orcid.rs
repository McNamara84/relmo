//! ORCID identifiers: formatting while typing and the ISO 7064 check digit.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrcidError {
    /// Not in the form `0000-0000-0000-000X`.
    Format,
    /// The form is right, but the last character does not match the others.
    Checksum,
}

/// Turns typed or pasted text, including an orcid.org address, into the
/// hyphenated form. Incomplete input stays incomplete, so this can run on every
/// key press.
pub fn format(input: &str) -> String {
    let input = input.trim();
    let candidate = match input.to_ascii_lowercase().find("orcid.org/") {
        Some(at) => input[at + "orcid.org/".len()..]
            .split(['/', '?', '#'])
            .next()
            .unwrap_or_default(),
        None => input,
    };

    let mut characters = String::with_capacity(16);
    for character in candidate.chars() {
        if characters.len() == 16 {
            break;
        }
        match character {
            '0'..='9' => characters.push(character),
            // The check character ten is written as X and can only come last.
            'x' | 'X' if characters.len() == 15 => characters.push('X'),
            _ => {}
        }
    }

    let mut formatted = String::with_capacity(19);
    for (index, character) in characters.chars().enumerate() {
        if index > 0 && index % 4 == 0 {
            formatted.push('-');
        }
        formatted.push(character);
    }
    formatted
}

/// Checks the hyphenated form and the check digit.
pub fn validate(orcid: &str) -> Result<(), OrcidError> {
    let bytes = orcid.as_bytes();
    if bytes.len() != 19 {
        return Err(OrcidError::Format);
    }

    let mut total = 0_u32;
    let mut position = 0;
    for (index, &byte) in bytes.iter().enumerate() {
        if matches!(index, 4 | 9 | 14) {
            if byte != b'-' {
                return Err(OrcidError::Format);
            }
            continue;
        }
        let last = position == 15;
        let value = match byte {
            b'0'..=b'9' => u32::from(byte - b'0'),
            b'X' if last => 10,
            _ => return Err(OrcidError::Format),
        };
        if last {
            let expected = (12 - total % 11) % 11;
            return if expected == value {
                Ok(())
            } else {
                Err(OrcidError::Checksum)
            };
        }
        total = (total + value) * 2;
        position += 1;
    }
    Err(OrcidError::Format)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_while_typing() {
        assert_eq!(format("0000"), "0000");
        assert_eq!(format("00000"), "0000-0");
        assert_eq!(format("0000000218250097"), "0000-0002-1825-0097");
        assert_eq!(format("0000-0002-1825-00971234"), "0000-0002-1825-0097");
    }

    #[test]
    fn accepts_a_pasted_address() {
        assert_eq!(
            format("https://orcid.org/0000-0002-1694-233x?lang=de"),
            "0000-0002-1694-233X"
        );
    }

    #[test]
    fn ignores_an_x_before_the_last_position() {
        assert_eq!(format("X000x"), "000");
    }

    #[test]
    fn checks_the_check_digit() {
        assert_eq!(validate("0000-0002-1825-0097"), Ok(()));
        assert_eq!(validate("0000-0002-1694-233X"), Ok(()));
        assert_eq!(validate("0000-0002-1825-0098"), Err(OrcidError::Checksum));
        assert_eq!(validate("0000-0002-1694-2330"), Err(OrcidError::Checksum));
    }

    #[test]
    fn rejects_other_shapes() {
        for value in [
            "",
            "0000-0002-1825",
            "0000000218250097",
            "0000-0002-1825-009é",
            "X000-0002-1825-0097",
        ] {
            assert_eq!(validate(value), Err(OrcidError::Format), "{value}");
        }
    }
}
