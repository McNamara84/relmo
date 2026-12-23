//! Recognises a license in the list of those that are allowed. Files only contain a part of
//! it, or spell it in another way.

use crate::dataset::License;

const SPDX: &str = "https://spdx.org/licenses";

/// How SPDX spells licenses that other addresses than its own can stand for.
const KNOWN: [&str; 7] = [
    "MIT",
    "Apache-2.0",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "ISC",
    "MPL-2.0",
    "EUPL-1.2",
];

impl License {
    /// Which of the allowed licenses this one is. If several fit, nobody can tell.
    pub fn find_in(&self, allowed: &[Self]) -> Option<usize> {
        if let Some(exact) = allowed.iter().position(|it| it == self) {
            return Some(exact);
        }
        let find = |license: &Self| {
            let mut same = (allowed.iter().enumerate()).filter(|(_, it)| license.is_same(it));
            same.next().map(|first| (first.0, same.next().is_none()))
        };
        // The list may still contain a name that SPDX has replaced, so this comes first.
        let found = find(self).or_else(|| find(&self.with_current_identifier()?));
        found.and_then(|(index, is_only_one)| is_only_one.then_some(index))
    }

    /// Adds the identifier if there is nothing but a well-known address. Everybody can then
    /// tell which license it is, even without a list to look it up in.
    pub(crate) fn with_known_identifier(mut self) -> Self {
        if !self.identifier.trim().is_empty() || self.has_own_list() {
            return self;
        }
        let Some(folded) = identifier_of(&self.uri) else {
            return self;
        };
        let page = self.uri.trim().split(['?', '#']).next().unwrap_or_default();
        let page = page.trim_end_matches('/').trim_end_matches(".html");
        let is_same = |known: &&&str| fold(known) == fold(&folded);
        let identifier = if bare(page).starts_with("spdx.org/") {
            page.rsplit('/').next().map(str::to_owned)
        } else if folded.starts_with("cc") {
            Some(folded.to_uppercase())
        } else {
            KNOWN.iter().find(is_same).map(|known| (*known).to_owned())
        };
        if let Some(identifier) = identifier {
            self.identifier = identifier;
            self.scheme = "SPDX".to_owned();
            self.scheme_uri = format!("{SPDX}/");
        }
        self
    }

    /// `CC BY 4.0`, `cc-by-4.0` and the address of the legal code are all the same.
    fn is_same(&self, allowed: &Self) -> bool {
        let identifier = self.identifier.trim();
        let uri = self.uri.trim();
        let is_same_uri = same_address(uri, &allowed.uri)
            || allowed.is_spdx()
                && identifier_of(uri).is_some_and(|id| fold(&id) == fold(&allowed.identifier));
        if !identifier.is_empty() {
            if self.has_own_list() || !allowed.is_spdx() {
                // Upper and lower case only make no difference in the list of SPDX.
                return identifier == allowed.identifier
                    && self.scheme_uri.trim() == allowed.scheme_uri
                    && (uri.is_empty() || is_same_uri);
            }
            if fold(identifier) == fold(&allowed.identifier) {
                return true;
            }
            if self.is_spdx() {
                return false;
            }
        }
        if !uri.is_empty() {
            return is_same_uri;
        }
        let name = fold(&self.name);
        !name.is_empty()
            && [&allowed.name, &allowed.identifier]
                .map(|text| fold(text))
                .contains(&name)
    }

    /// SPDX has replaced `GPL-3.0` by `GPL-3.0-only`, and `GPL-3.0+` by `GPL-3.0-or-later`.
    /// The other licenses of GNU changed with it.
    fn with_current_identifier(&self) -> Option<Self> {
        if self.has_own_list() {
            return None;
        }
        let identifier = self.identifier.trim();
        let (family, version) = identifier.split_once('-')?;
        let is_gnu =
            (["GPL", "LGPL", "AGPL", "GFDL"].iter()).any(|name| name.eq_ignore_ascii_case(family));
        let (version, ending) = match version.strip_suffix('+') {
            Some(version) => (version, "or-later"),
            None => (version, "only"),
        };
        let is_version = |text: &str| {
            text.starts_with(|first: char| first.is_ascii_digit())
                && (text.chars()).all(|character| character.is_ascii_digit() || character == '.')
        };
        (is_gnu && is_version(version)).then(|| Self {
            identifier: format!("{family}-{version}-{ending}"),
            ..self.clone()
        })
    }

    /// Whether the identifier comes from a list other than that of SPDX.
    fn has_own_list(&self) -> bool {
        !self.scheme_uri.trim().is_empty() && !self.is_spdx()
    }

    /// Whether the identifier comes from the list of SPDX.
    pub fn is_spdx(&self) -> bool {
        self.scheme_uri.trim().trim_end_matches('/') == SPDX
    }
}

/// Only letters, digits and `+`, which makes a difference between two versions of the GPL.
fn fold(text: &str) -> String {
    text.chars()
        .filter(|character| character.is_alphanumeric() || *character == '+')
        .flat_map(char::to_lowercase)
        .collect()
}

/// Whether two addresses lead to the same license.
fn same_address(one: &str, two: &str) -> bool {
    !one.trim().is_empty() && bare(one) == bare(two)
}

/// The address in small letters, without `https://www.` and the page with the legal code.
fn bare(address: &str) -> String {
    let address = address.trim().to_lowercase();
    let address = address
        .split_once("://")
        .map_or(&*address, |(_, rest)| rest);
    let address = address.split(['?', '#']).next().unwrap_or_default();
    let address = address.trim_start_matches("www.").trim_end_matches('/');
    // For example `legalcode.en`
    let is_text = |page: &str| {
        let name = page.split('.').next().unwrap_or_default();
        ["legalcode", "deed"].contains(&name)
    };
    match address.rsplit_once('/') {
        Some((license, page)) if is_text(page) => license.to_owned(),
        _ => address.to_owned(),
    }
}

/// The identifier at SPDX that belongs to an address. SPDX itself gives other addresses, so
/// comparing them is not enough.
fn identifier_of(address: &str) -> Option<String> {
    let address = bare(address);
    let (host, path) = address.split_once('/')?;
    let parts: Vec<_> = path.split('/').collect();
    match (host, &parts[..]) {
        ("creativecommons.org", ["licenses", code, version]) => {
            Some(format!("cc-{code}-{version}"))
        }
        ("creativecommons.org", ["licenses", code, version, country]) => {
            Some(format!("cc-{code}-{version}-{country}"))
        }
        ("creativecommons.org", ["publicdomain", "zero", version]) => {
            Some(format!("cc0-{version}"))
        }
        ("creativecommons.org", ["publicdomain", "mark", version]) => {
            Some(format!("cc-pdm-{version}"))
        }
        ("spdx.org", ["licenses", page]) => Some(page.trim_end_matches(".html").to_owned()),
        // The page about the GPL does not say whether later versions are meant.
        ("opensource.org", ["license" | "licenses", page]) if !page.contains("gpl") => {
            Some((*page).to_owned())
        }
        ("apache.org", ["licenses", page]) if page.starts_with("license-2.0") => {
            Some("apache-2.0".to_owned())
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_allowed_license_is_recognised() {
        let license = |identifier: &str, uri: &str, scheme: &str| License {
            identifier: identifier.to_owned(),
            uri: uri.to_owned(),
            scheme_uri: scheme.to_owned(),
            ..License::default()
        };
        let by = "https://creativecommons.org/licenses/by/4.0/";
        let legal_code = "https://creativecommons.org/licenses/by/4.0/legalcode";
        let spdx = "https://spdx.org/licenses/";
        let allowed = license("CC-BY-4.0", by, spdx);
        for (is_same, identifier, uri, scheme) in [
            (true, "cc-by-4.0", "", "https://spdx.org/licenses"),
            (true, "", by, ""),
            (true, "CC-BY-4.0", by, ""),
            (true, "CC BY 4.0", "", ""),
            // As in the record of 10.5880/GFZ.1.4.2020.001
            (true, "cc-by-4.0", legal_code, spdx),
            (true, "", legal_code, ""),
            (
                true,
                "",
                "http://www.creativecommons.org/licenses/by/4.0/deed.de",
                "",
            ),
            (false, "CC-BY-SA-4.0", by, spdx),
            (false, "CC-BY-4.0", by, "https://example.org/licenses"),
            (
                false,
                "",
                "https://creativecommons.org/licenses/by-sa/4.0/",
                "",
            ),
            (true, "", "https://spdx.org/licenses/CC-BY-4.0", ""),
            (false, "", "", ""),
        ] {
            let chosen = license(identifier, uri, scheme);
            assert_eq!(chosen.is_same(&allowed), is_same, "{chosen:?}");
        }
        for (is_same, name) in [
            (true, "CC BY 4.0"),
            (true, "Creative Commons Attribution 4.0 International"),
            (false, "Creative Commons Attribution 3.0"),
        ] {
            let chosen = License {
                name: name.to_owned(),
                ..License::default()
            };
            let allowed = License {
                name: "Creative Commons Attribution 4.0 International".to_owned(),
                ..allowed.clone()
            };
            assert_eq!(chosen.is_same(&allowed), is_same, "{name}");
        }
        let own = license("Own-1", "", "https://example.org/licenses");
        assert!(own.is_same(&own));
        assert!(!license("own-1", "", &own.scheme_uri).is_same(&own));
    }

    #[test]
    fn addresses_and_replaced_names_are_recognised() {
        // As in ERNIE's list
        let allowed = |identifier: &str| License {
            identifier: identifier.to_owned(),
            uri: format!("{SPDX}/{identifier}.html"),
            scheme: "SPDX".to_owned(),
            scheme_uri: format!("{SPDX}/"),
            ..License::default()
        };
        let list = [
            "CC-BY-4.0",
            "CC-BY-3.0",
            "CC-BY-3.0-DE",
            "CC-BY-SA-4.0",
            "CC0-1.0",
            "Apache-2.0",
            "MIT",
            "GPL-3.0-only",
            "GPL-3.0-or-later",
            "LGPL-2.1-or-later",
        ]
        .map(allowed);
        let find = |chosen: License| {
            let index = chosen.find_in(&list)?;
            Some(list[index].identifier.as_str())
        };
        for (uri, expected) in [
            (
                "https://creativecommons.org/licenses/by/4.0/",
                Some("CC-BY-4.0"),
            ),
            (
                "http://creativecommons.org/licenses/by/4.0/legalcode.de",
                Some("CC-BY-4.0"),
            ),
            (
                "https://creativecommons.org/licenses/by/3.0/de/deed.en",
                Some("CC-BY-3.0-DE"),
            ),
            (
                "https://creativecommons.org/licenses/by-sa/4.0?ref=chooser",
                Some("CC-BY-SA-4.0"),
            ),
            (
                "https://creativecommons.org/publicdomain/zero/1.0/",
                Some("CC0-1.0"),
            ),
            ("https://spdx.org/licenses/MIT.html", Some("MIT")),
            ("https://spdx.org/licenses/MIT", Some("MIT")),
            ("https://opensource.org/licenses/MIT", Some("MIT")),
            (
                "https://www.apache.org/licenses/LICENSE-2.0.txt",
                Some("Apache-2.0"),
            ),
            ("https://creativecommons.org/licenses/by/2.0/", None),
            ("https://opensource.org/license/GPL-3.0", None),
            ("https://example.org/licenses/by/4.0/", None),
        ] {
            let chosen = License {
                uri: uri.to_owned(),
                ..License::default()
            };
            assert_eq!(find(chosen), expected, "{uri}");
        }
        for (uri, expected) in [
            (
                "http://creativecommons.org/licenses/by-nc/4.0/deed.de",
                "CC-BY-NC-4.0",
            ),
            (
                "https://creativecommons.org/publicdomain/zero/1.0",
                "CC0-1.0",
            ),
            (
                "https://spdx.org/licenses/GPL-3.0-or-later.html#text",
                "GPL-3.0-or-later",
            ),
            ("https://opensource.org/license/mit/", "MIT"),
            (
                "https://opensource.org/license/bsd-3-clause",
                "BSD-3-Clause",
            ),
            (
                "http://www.apache.org/licenses/LICENSE-2.0.html",
                "Apache-2.0",
            ),
            ("https://opensource.org/license/afl-3-0-php", ""),
            // Nobody knows whether later versions are meant.
            ("https://www.gnu.org/licenses/gpl-3.0.html", ""),
            ("https://example.org/licenses/by/4.0/", ""),
            ("", ""),
        ] {
            let chosen = License {
                name: "Some name".to_owned(),
                uri: uri.to_owned(),
                ..License::default()
            };
            let known = chosen.clone().with_known_identifier();
            assert_eq!(known.identifier, expected, "{uri}");
            assert_eq!(known.is_spdx(), !expected.is_empty(), "{uri}");
            assert_eq!((known.name, known.uri), (chosen.name, chosen.uri));
        }
        for (identifier, expected) in [
            // As in the record of 10.5880/GFZ.2.4.2016.001
            ("gpl-3.0+", Some("GPL-3.0-or-later")),
            ("GPL-3.0", Some("GPL-3.0-only")),
            ("GPL-3.0-or-later", Some("GPL-3.0-or-later")),
            ("lgpl-2.1+", Some("LGPL-2.1-or-later")),
            ("GPL-2.0+", None),
            ("GPL-3.0-with-GCC-exception", None),
            ("MIT+", None),
        ] {
            let chosen = License {
                identifier: identifier.to_owned(),
                scheme_uri: format!("{SPDX}/"),
                ..License::default()
            };
            assert_eq!(find(chosen), expected, "{identifier}");
        }

        // As long as the old name is in the list, it is the right one.
        let list = ["GPL-3.0-or-later", "GPL-3.0+"].map(allowed);
        assert_eq!(allowed("gpl-3.0+").find_in(&list), Some(1));
        // The same license twice
        let list = ["MIT", "MIT"].map(|identifier| License {
            name: "MIT License".to_owned(),
            ..allowed(identifier)
        });
        assert_eq!(allowed("mit").find_in(&list), None);
    }
}
