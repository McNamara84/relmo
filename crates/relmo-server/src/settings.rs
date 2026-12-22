//! Configuration through environment variables, as in ELMO's compose files.

use std::net::SocketAddr;
use std::path::PathBuf;

use relmo_core::config::Variant;

use crate::base_path::BasePath;

const DEFAULT_TITLE: &str = "RELMO – GFZ Metadata Editor";

#[derive(Clone, Debug)]
pub struct Settings {
    pub listen: SocketAddr,
    /// Path of this instance. `None` means that the proxy names it in `X-Forwarded-Prefix`.
    pub base_path: Option<BasePath>,
    pub variant: Variant,
    pub instance_title: String,
    pub maps_api_key: Option<String>,
    pub maps_map_id: Option<String>,
    /// Output of `npm run build`.
    pub web_dir: PathBuf,
    pub lang_dir: PathBuf,
    pub data_dir: PathBuf,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            listen: SocketAddr::from(([127, 0, 0, 1], 8080)),
            base_path: None,
            variant: Variant::default(),
            instance_title: DEFAULT_TITLE.to_owned(),
            maps_api_key: None,
            maps_map_id: None,
            web_dir: PathBuf::from("dist"),
            lang_dir: PathBuf::from("lang"),
            data_dir: PathBuf::from("data"),
        }
    }
}

impl Settings {
    pub fn from_env(read: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let value = |name: &str| {
            read(name)
                .map(|value| value.trim().to_owned())
                .filter(|value| !value.is_empty())
        };
        let default = Self::default();
        let directory = |name: &str, default: PathBuf| value(name).map_or(default, PathBuf::from);

        Ok(Self {
            listen: match value("RELMO_LISTEN") {
                Some(address) => address
                    .parse()
                    .map_err(|_| format!("RELMO_LISTEN: \"{address}\" is not an address:port"))?,
                None => default.listen,
            },
            base_path: value("RELMO_BASE_PATH")
                .map(|path| {
                    path.parse()
                        .map_err(|error| format!("RELMO_BASE_PATH: {error}"))
                })
                .transpose()?,
            variant: value("RELMO_VARIANT")
                .unwrap_or_default()
                .parse()
                .map_err(|error| format!("RELMO_VARIANT: {error}"))?,
            instance_title: value("INSTANCE_TITLE").unwrap_or(default.instance_title),
            maps_api_key: value("GOOGLE_MAPS_API_KEY"),
            maps_map_id: value("GOOGLE_MAPS_MAP_ID"),
            web_dir: directory("RELMO_WEB_DIR", default.web_dir),
            lang_dir: directory("RELMO_LANG_DIR", default.lang_dir),
            data_dir: directory("RELMO_DATA_DIR", default.data_dir),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn from(pairs: &[(&str, &str)]) -> Result<Settings, String> {
        Settings::from_env(|name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
        })
    }

    #[test]
    fn everything_has_a_default() {
        let settings = from(&[("GOOGLE_MAPS_API_KEY", "  ")]).unwrap();
        assert_eq!(settings.variant, Variant::Standard);
        assert_eq!(settings.maps_api_key, None);
        assert_eq!(settings.base_path, None);
    }

    #[test]
    fn wrong_values_stop_the_start() {
        for (name, value) in [
            ("RELMO_LISTEN", "8080"),
            ("RELMO_VARIANT", "elmo"),
            ("RELMO_BASE_PATH", "https://gfz.de/relmo"),
        ] {
            let error = from(&[(name, value)]).unwrap_err();
            assert!(error.starts_with(name), "{error}");
        }
    }
}
