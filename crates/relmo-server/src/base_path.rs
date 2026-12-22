//! The path under which an instance is reachable, for example `/relmo-msl/`.
//!
//! One build has to work under every path. The page therefore contains only
//! relative addresses and a `<base>` element that is filled in per request.

use std::fmt;
use std::str::FromStr;

/// Always starts and ends with a slash.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BasePath(String);

impl BasePath {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Removes the base path from a request path. `None` if the path is outside.
    pub fn strip<'a>(&self, path: &'a str) -> Option<&'a str> {
        // Keeps the last slash of the base path as the first one of the rest.
        path.strip_prefix(&self.0[..self.0.len() - 1])
            .filter(|rest| rest.starts_with('/'))
    }

    /// `true` for `/relmo`, which has to redirect to `/relmo/`.
    pub fn lacks_slash(&self, path: &str) -> bool {
        self.0.len() > 1 && path == &self.0[..self.0.len() - 1]
    }
}

impl Default for BasePath {
    fn default() -> Self {
        Self("/".to_owned())
    }
}

impl fmt::Display for BasePath {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl FromStr for BasePath {
    type Err = String;

    /// Reads configuration and proxy headers, so it accepts only plain path segments.
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let trimmed = value.trim().trim_end_matches('/');
        if trimmed.is_empty() {
            return Ok(Self::default());
        }
        let segments = trimmed
            .strip_prefix('/')
            .ok_or_else(|| format!("\"{value}\" has to start with a slash"))?;
        let is_plain = |segment: &str| {
            !segment.is_empty()
                && segment != "."
                && segment != ".."
                && segment
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte))
        };
        if segments.split('/').all(is_plain) {
            Ok(Self(format!("{trimmed}/")))
        } else {
            Err(format!("\"{value}\" is not a plain path such as /relmo"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(value: &str) -> BasePath {
        value.parse().unwrap()
    }

    #[test]
    fn slashes_are_normalised() {
        assert_eq!(path("/relmo").as_str(), "/relmo/");
        assert_eq!(path("/relmo-msl/").as_str(), "/relmo-msl/");
        assert_eq!(path("/a/relmo").as_str(), "/a/relmo/");
        assert_eq!(path("/").as_str(), "/");
        assert_eq!(path("").as_str(), "/");
    }

    #[test]
    fn foreign_addresses_and_markup_are_refused() {
        for value in [
            "relmo",
            "//evil.example",
            "/relmo//x",
            "/../x",
            "/relmo\"><script>",
            "https://evil.example",
            "/a b",
            "/a%2f",
        ] {
            assert!(value.parse::<BasePath>().is_err(), "{value}");
        }
    }

    #[test]
    fn only_whole_segments_are_stripped() {
        let relmo = path("/relmo");
        assert_eq!(relmo.strip("/relmo/"), Some("/"));
        assert_eq!(relmo.strip("/relmo/lang/de.json"), Some("/lang/de.json"));
        assert_eq!(relmo.strip("/relmo-msl/"), None);
        assert_eq!(relmo.strip("/relmo"), None);
        assert!(relmo.lacks_slash("/relmo"));
        assert_eq!(path("/").strip("/lang/de.json"), Some("/lang/de.json"));
        assert!(!path("/").lacks_slash("/"));
    }
}
