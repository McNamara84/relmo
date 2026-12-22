//! Recognises what kind of identifier a text is.
//!
//! The formats come from ERNIE as regular expressions, which the browser checks. The
//! rules here decide what follows from them, because some formats overlap and a DOI
//! does not say whether it belongs to a publication, a sample or a project.

use crate::vocabulary::IdentifierType;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Recognised {
    /// No format, or more than one that would be possible.
    Unknown,
    Known(IdentifierType),
    /// Only the registry of this DOI knows whether it is a DOI, an IGSN or a RAiD.
    Registered(String),
}

/// The type that an identifier names itself, for example `PMID:12082125`.
fn named_type(value: &str) -> Option<IdentifierType> {
    let value = value.to_ascii_lowercase();
    let (name, rest) = value.split_once(':')?;
    match name {
        "pmid" => Some(IdentifierType::Pmid),
        "rrid" => Some(IdentifierType::Rrid),
        "swh" => Some(IdentifierType::Swhid),
        "urn" => match rest.split(':').next() {
            Some("lsid") => Some(IdentifierType::Lsid),
            // These have a type of their own, which has other ways to write them.
            Some("isbn" | "issn" | "istc" | "igsn") => None,
            _ => Some(IdentifierType::Urn),
        },
        _ => None,
    }
}

/// How files contain an identifier. PubMed only consists of numbers, although everybody
/// writes `PMID:` in front of them.
pub fn bare(value: &str, kind: IdentifierType) -> &str {
    let value = value.trim();
    let prefix = value.get(.."PMID:".len());
    if kind == IdentifierType::Pmid && prefix.is_some_and(|it| it.eq_ignore_ascii_case("PMID:")) {
        return value["PMID:".len()..].trim_start();
    }
    value
}

/// Decides between the types whose format fits to the whole text.
pub fn recognise(value: &str, fitting: &[IdentifierType]) -> Recognised {
    use IdentifierType::{ArXiv, Doi, Ean13, Handle, Igsn, Isbn, Raid, Rrid, Url};

    let value = value.trim();
    if let Some(kind) = named_type(value) {
        return if fitting.contains(&kind) {
            Recognised::Known(kind)
        } else {
            Recognised::Unknown
        };
    }
    if let Some(doi) = bare_doi(value) {
        let is_offered = fitting.iter().any(|kind| [Doi, Igsn, Raid].contains(kind));
        return if is_offered {
            Recognised::Registered(doi)
        } else {
            Recognised::Unknown
        };
    }
    let address = Address::parse(value);
    let mut candidates: Vec<_> = (fitting.iter().copied())
        .filter(|kind| has_check_digit(value, *kind))
        // Any number would be a handle.
        .filter(|kind| *kind != Handle || !is_number(value))
        // The pattern accepts any two words with a colon between them. Without their name,
        // these look like `SCR_014641`.
        .filter(|kind| *kind != Rrid || value.contains('_'))
        .collect();
    // A wrong address of one of these is not just any address.
    let namespace = address.as_ref().and_then(|address| match address.host {
        "arxiv.org" | "www.arxiv.org" => ["abs", "pdf", "html", "src"]
            .contains(&address.path.split('/').next().unwrap_or_default())
            .then_some(ArXiv),
        "raid.org" => (!address.path.is_empty()).then_some(Raid),
        "doi.org" | "dx.doi.org" => Some(Doi),
        _ => None,
    });
    if let Some(kind) = namespace {
        let is_plain = address.is_some_and(|address| address.is_plain);
        let fits = kind != Doi && is_plain && candidates.contains(&kind);
        return if fits {
            Recognised::Known(kind)
        } else {
            Recognised::Unknown
        };
    }
    // The number below the bars of a book is both, even if only one of them is offered.
    let is_book_number = has_ean_digit(value)
        && (value.starts_with("978") || (value.starts_with("979") && !value.starts_with("9790")));
    if is_book_number && candidates.iter().any(|kind| [Isbn, Ean13].contains(kind)) {
        return Recognised::Unknown;
    }
    if candidates.iter().any(|kind| *kind != Url) {
        candidates.retain(|kind| *kind != Url);
    }
    candidates.dedup();
    match candidates.as_slice() {
        [Doi] => Recognised::Unknown,
        [kind] => Recognised::Known(*kind),
        _ => Recognised::Unknown,
    }
}

/// ISBN, ISSN and EAN contain a digit that is calculated from the others.
pub fn has_check_digit(value: &str, kind: IdentifierType) -> bool {
    match kind {
        IdentifierType::Issn | IdentifierType::Eissn | IdentifierType::Lissn => {
            has_issn_digit(value.trim())
        }
        IdentifierType::Isbn => has_isbn_digit(value.trim()),
        IdentifierType::Ean13 => has_ean_digit(value.trim()),
        _ => true,
    }
}

fn is_number(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit())
}

fn has_ean_digit(value: &str) -> bool {
    if value.len() != 13 || !is_number(value) {
        return false;
    }
    let sum: u32 = (value.bytes().enumerate())
        .map(|(index, digit)| u32::from(digit - b'0') * if index % 2 == 0 { 1 } else { 3 })
        .sum();
    sum.is_multiple_of(10)
}

fn has_issn_digit(value: &str) -> bool {
    let digits = |character: char| character.is_ascii_digit() || matches!(character, 'x' | 'X');
    // A word such as "ISSN" may stand in front of the number.
    let number = value.trim_start_matches(|character: char| !character.is_ascii_digit());
    let number: Vec<char> = number.chars().filter(|it| digits(*it)).collect();
    let [body @ .., last] = number.as_slice() else {
        return false;
    };
    if body.len() != 7 {
        return false;
    }
    let sum: u32 = (body.iter().zip((2..=8).rev()))
        .map(|(digit, weight)| digit.to_digit(10).unwrap_or(0) * weight)
        .sum();
    (sum + last.to_digit(10).unwrap_or(10)).is_multiple_of(11)
}

fn has_isbn_digit(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    let rest = lower.strip_prefix("urn:").unwrap_or(&lower);
    let rest = match rest.strip_prefix("isbn") {
        Some(rest) => {
            let rest = rest.strip_prefix("-10").unwrap_or(rest);
            let rest = rest.strip_prefix("-13").unwrap_or(rest);
            rest.strip_prefix(':').unwrap_or(rest).trim_start()
        }
        None => &lower,
    };
    let number: String = rest.chars().filter(|c| !matches!(c, '-' | ' ')).collect();
    let (body, last) = number.split_at_checked(9).unwrap_or_default();
    if !is_number(body) || last.len() != 1 {
        return has_ean_digit(&number);
    }
    let last = match last.as_bytes()[0] {
        b'x' => 10,
        digit @ b'0'..=b'9' => u32::from(digit - b'0'),
        _ => return false,
    };
    let sum: u32 = (body.bytes().zip((2..=10).rev()))
        .map(|(digit, weight)| u32::from(digit - b'0') * weight)
        .sum();
    (sum + last).is_multiple_of(11)
}

/// The DOI of a text such as `doi:10.1000/1` or `https://doi.org/10.1000%2F1`.
pub fn bare_doi(value: &str) -> Option<String> {
    let value = value.trim();
    let value = match value.get(..4) {
        Some(prefix) if prefix.eq_ignore_ascii_case("doi:") => value[4..].trim(),
        _ => value,
    };
    let doi = match Address::parse(value) {
        Some(address) if ["doi.org", "dx.doi.org"].contains(&address.host) => {
            if !address.is_plain || address.path.contains(['?', '#']) {
                return None;
            }
            decoded(address.path)?
        }
        _ => value.to_owned(),
    };
    let is_doi = doi.starts_with("10.") && doi.contains('/') && !doi.contains(char::is_whitespace);
    is_doi.then_some(doi)
}

/// Resolves `%2F` and the like. `None` if the result would not be text.
fn decoded(text: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let [first, others @ ..] = rest {
        rest = others;
        if *first == b'%' {
            let code = std::str::from_utf8(rest.get(..2)?).ok()?;
            bytes.push(u8::from_str_radix(code, 16).ok()?);
            rest = &rest[2..];
        } else {
            bytes.push(*first);
        }
    }
    String::from_utf8(bytes).ok()
}

/// The parts of a web address that matter here.
struct Address<'a> {
    host: &'a str,
    /// Without the slash at the start.
    path: &'a str,
    /// Neither a user name nor a port.
    is_plain: bool,
}

impl<'a> Address<'a> {
    fn parse(value: &'a str) -> Option<Self> {
        if value.contains(char::is_whitespace) {
            return None;
        }
        let (scheme, rest) = value.split_once("://")?;
        if !["http", "https"].contains(&scheme.to_ascii_lowercase().as_str()) {
            return None;
        }
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let (authority, path) = rest.split_at(end);
        let host = authority.rsplit('@').next().unwrap_or_default();
        let host = host.split(':').next().unwrap_or_default();
        Some(Self {
            host,
            path: path.strip_prefix('/').unwrap_or(path),
            is_plain: host == authority,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use IdentifierType::*;

    #[test]
    fn one_format_is_a_result() {
        for (value, fitting, kind) in [
            ("ark:/12345/x", &[Ark][..], Ark),
            ("https://www.gfz.de/data", &[Url], Url),
            // Every address fits to the format of URL.
            ("https://w3id.org/x", &[Url, W3id], W3id),
            ("https://arxiv.org/abs/2101.00001", &[ArXiv, Url], ArXiv),
            ("https://raid.org/10.1/raid.1", &[Raid, Url], Raid),
            ("978-3-16-148410-0", &[Isbn], Isbn),
            ("0-306-40615-2", &[Isbn], Isbn),
            ("ISBN: 080442957X", &[Isbn], Isbn),
            ("4006381333931", &[Ean13, Handle], Ean13),
            ("21.T11998/0000", &[Handle], Handle),
            ("PMID:12082125", &[Pmid, Rrid], Pmid),
            ("urn:nbn:de:101:1-201102033592", &[Rrid, Urn], Urn),
            ("urn:lsid:ubio.org:namebank:11815", &[Lsid, Urn], Lsid),
            (
                "swh:1:cnt:94a9ed024d3859793618152ea559a168bbcbb5e2",
                &[Rrid, Swhid],
                Swhid,
            ),
            ("RRID:SCR_014641", &[Rrid], Rrid),
            ("SCR_014641", &[Rrid], Rrid),
            ("1562-6865", &[Issn], Issn),
        ] {
            assert_eq!(
                recognise(value, fitting),
                Recognised::Known(kind),
                "{value}"
            );
        }
    }

    #[test]
    fn doubt_is_no_result() {
        for (value, fitting) in [
            ("", &[][..]),
            ("something", &[]),
            ("12345678", &[Pmid, Handle, Upc]),
            // Just a number
            ("12345", &[Handle]),
            // Book or barcode
            ("9783161484100", &[Isbn]),
            // Wrong check digits
            ("978-3-16-148410-1", &[Isbn]),
            ("4006381333932", &[Ean13]),
            ("1562-6866", &[Issn]),
            // ERNIE's pattern for RRID accepts this.
            ("something:else", &[Rrid]),
            // ERNIE does not offer the type.
            ("PMID:12082125", &[Rrid]),
            // Addresses of known services that their own format does not accept
            ("https://arxiv.org/abs/x", &[Url]),
            ("https://user@arxiv.org/abs/2101.00001", &[ArXiv, Url]),
            ("https://doi.org/nothing", &[Url]),
            ("https://doi.org:80/10.1000/1", &[Doi, Url]),
            ("10.1000/1", &[Handle]),
        ] {
            assert_eq!(recognise(value, fitting), Recognised::Unknown, "{value}");
        }
    }

    #[test]
    fn check_digits() {
        for (value, kind, is_right) in [
            ("0077-5606", Issn, true),
            ("ISSN 2434-561X", Eissn, true),
            ("2434-561x", Lissn, true),
            ("0077-5607", Issn, false),
            ("0077-560", Issn, false),
            ("anything", Url, true),
        ] {
            assert_eq!(has_check_digit(value, kind), is_right, "{value}");
        }
    }

    #[test]
    fn a_doi_is_looked_up() {
        for value in [
            "10.1000/1",
            " doi: 10.1000/1",
            "https://doi.org/10.1000%2F1",
            "HTTP://dx.doi.org/10.1000/1",
        ] {
            let expected = Recognised::Registered("10.1000/1".into());
            assert_eq!(recognise(value, &[Doi]), expected, "{value}");
        }
        // Only the address is encoded, a plain DOI may contain these characters.
        assert_eq!(bare_doi("10.1000/a%2Fb").as_deref(), Some("10.1000/a%2Fb"));
        assert_eq!(bare_doi("https://doi.org/10.1000/a%"), None);
        assert_eq!(bare_doi("https://doi.org/10.1000/a?b"), None);
        assert_eq!(bare_doi("10.1000/a b"), None);
    }
}
