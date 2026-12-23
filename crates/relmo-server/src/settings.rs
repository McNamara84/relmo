//! Configuration through environment variables, as in ELMO's compose files.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::str::FromStr;
use std::time::Duration;

use lettre::Address;
use relmo_core::config::Variant;
use relmo_core::export;

use crate::base_path::BasePath;
use crate::ernie::Access;
use crate::mail::{Delivery, Security, Smtp};
use crate::session::Limits;
use crate::upstream::Services;

const DEFAULT_TITLE: &str = "RELMO – GFZ Metadata Editor";

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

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
    /// Drafts, submissions and everything else that belongs to this instance only.
    pub storage_dir: PathBuf,
    /// Lists of other services. Several instances can share them.
    pub cache_dir: PathBuf,
    pub drafts_dir: PathBuf,
    /// `None` keeps drafts forever.
    pub draft_max_age: Option<Duration>,
    /// Without ERNIE the lists of ELMO's installation are used.
    pub ernie: Option<Access>,
    pub services: Services,
    /// Opens the export and the updates. `None` closes them for everybody.
    pub api_key: Option<Secret>,
    pub timezone_key: Option<Secret>,
    pub mail: Delivery,
    /// Where submissions go. `None` refuses them.
    pub submission_address: Option<Address>,
    pub feedback_address: Option<Address>,
    pub icgem: Icgem,
    /// Where the other editions send somebody with a file for ICGEM.
    pub gem_url: Option<String>,
    /// The contact in the files and in messages to researchers.
    pub repository_email: String,
    pub jsonld_context: String,
    /// Whether an institution can be the contact of a dataset.
    pub institutions_as_contact: bool,
    /// Whether the form finds funders in ROR instead of Crossref's registry.
    pub funders_from_ror: bool,
    pub limits: Limits,
    /// Whether to delete old files while the server runs.
    pub housekeeping: bool,
    /// Whether to fetch missing lists at the start.
    pub fetch_lists: bool,
}

/// Only for the edition for models of the gravity field.
#[derive(Clone, Debug)]
pub struct Icgem {
    /// Who gets every model with the file for ICGEM.
    pub address: Address,
    /// Where they put the model into their database.
    pub upload_url: String,
    /// Whether researchers get a mail that thanks them. All other editions send one.
    pub confirms_submissions: bool,
}

impl Default for Icgem {
    fn default() -> Self {
        Self {
            address: Address::new("icgem", "gfz.de").expect("this is an address"),
            upload_url: "https://icgem.gfz.de/upload".to_owned(),
            confirms_submissions: true,
        }
    }
}

/// A value that stays out of the log.
#[derive(Clone)]
pub struct Secret(pub String);

impl std::fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("(secret)")
    }
}

impl Default for Settings {
    fn default() -> Self {
        let context = export::Context::new("");
        let storage_dir = PathBuf::from("storage");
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
            cache_dir: storage_dir.join("cache"),
            drafts_dir: storage_dir.join("drafts"),
            storage_dir,
            draft_max_age: Some(DAY * 30),
            ernie: None,
            services: Services::default(),
            api_key: None,
            timezone_key: None,
            mail: Delivery::default(),
            submission_address: None,
            feedback_address: None,
            icgem: Icgem::default(),
            gem_url: None,
            repository_email: context.repository_email,
            jsonld_context: context.jsonld_context,
            institutions_as_contact: false,
            funders_from_ror: false,
            limits: Limits::default(),
            housekeeping: false,
            fetch_lists: false,
        }
    }
}

impl Settings {
    pub fn from_env(read: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let environment = Environment(&read);
        let default = Self::default();
        let path =
            |name: &str, default: PathBuf| environment.text(name).map_or(default, PathBuf::from);
        let storage_dir = path("RELMO_STORAGE_DIR", default.storage_dir);
        let url = |name: &str| {
            let url = environment.text(name)?;
            Some(url.trim_end_matches('/').to_owned())
        };
        let ernie = match (url("ERNIE_URL"), environment.text("ERNIE_API_KEY")) {
            (Some(url), Some(key)) => Some(Access { url, key }),
            (None, None) => None,
            _ => return Err("ERNIE_URL and ERNIE_API_KEY only work together".to_owned()),
        };

        Ok(Self {
            listen: environment
                .parse("RELMO_LISTEN", "an address:port")?
                .unwrap_or(default.listen),
            base_path: environment.parse("RELMO_BASE_PATH", "a plain path such as /relmo")?,
            variant: environment.variant()?,
            instance_title: environment
                .text("INSTANCE_TITLE")
                .unwrap_or(default.instance_title),
            maps_api_key: environment.text("GOOGLE_MAPS_API_KEY"),
            maps_map_id: environment.text("GOOGLE_MAPS_MAP_ID"),
            web_dir: path("RELMO_WEB_DIR", default.web_dir),
            lang_dir: path("RELMO_LANG_DIR", default.lang_dir),
            data_dir: path("RELMO_DATA_DIR", default.data_dir),
            cache_dir: path("RELMO_CACHE_DIR", storage_dir.join("cache")),
            drafts_dir: path("ELMO_DRAFT_STORAGE", storage_dir.join("drafts")),
            storage_dir,
            draft_max_age: match environment.parse::<i64>("ELMO_DRAFT_RETENTION_DAYS", DAYS)? {
                Some(days) => u32::try_from(days)
                    .ok()
                    .filter(|days| *days > 0)
                    .map(|days| DAY * days),
                None => default.draft_max_age,
            },
            ernie,
            services: default.services,
            api_key: environment.text("ELMO_API_KEY").map(Secret),
            timezone_key: environment.text("TIMEZONE_API_KEY").map(Secret),
            mail: environment.mail()?,
            submission_address: environment.parse("XML_SUBMIT_ADDRESS", EMAIL)?,
            feedback_address: environment.parse("FEEDBACK_ADDRESS", EMAIL)?,
            icgem: Icgem {
                address: environment
                    .parse("ICGEM_SUBMIT_ADDRESS", EMAIL)?
                    .unwrap_or(default.icgem.address),
                upload_url: environment
                    .text("ICGEM_UPLOAD_URL")
                    .unwrap_or(default.icgem.upload_url),
                confirms_submissions: environment
                    .switch("SEND_RESEARCHER_CONFIRMATION_EMAIL")
                    .unwrap_or(default.icgem.confirms_submissions),
            },
            gem_url: environment.address("RELMO_GEM_URL")?,
            repository_email: environment
                .parse::<Address>("CONTACT_ADDRESS_REPOSITORY", EMAIL)?
                .map_or(default.repository_email, |address| address.to_string()),
            jsonld_context: url("DATACITE_JSONLD_CONTEXT_URL").unwrap_or(default.jsonld_context),
            institutions_as_contact: environment
                .switch("SHOW_CONTACT_INSTITUTION")
                .unwrap_or(default.institutions_as_contact),
            funders_from_ror: match environment.text("FUNDER_PID").as_deref() {
                None | Some("CFID") => false,
                Some("ROR") => true,
                Some(other) => return Err(format!("FUNDER_PID: \"{other}\" is not CFID or ROR")),
            },
            limits: environment.limits(default.limits)?,
            housekeeping: true,
            fetch_lists: environment.switch("RELMO_FETCH_LISTS").unwrap_or(true),
        })
    }
}

const DAYS: &str = "a number of days";
const EMAIL: &str = "an email address";

struct Environment<'a>(&'a dyn Fn(&str) -> Option<String>);

impl Environment<'_> {
    fn text(&self, name: &str) -> Option<String> {
        (self.0)(name)
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty())
    }

    fn parse<T: FromStr>(&self, name: &str, expected: &str) -> Result<Option<T>, String> {
        self.text(name)
            .map(|value| {
                value
                    .parse()
                    .map_err(|_| format!("{name}: \"{value}\" is not {expected}"))
            })
            .transpose()
    }

    /// Something that a link can lead to, on this host or on another one.
    fn address(&self, name: &str) -> Result<Option<String>, String> {
        let address = self.text(name);
        let is_link = |it: &String| {
            ["/", "https://", "http://"]
                .iter()
                .any(|start| it.starts_with(start))
        };
        match address {
            Some(other) if !is_link(&other) => Err(format!(
                "{name}: \"{other}\" is neither a path nor a web address"
            )),
            address => Ok(address),
        }
    }

    /// The same words count as "yes" as in ELMO.
    fn switch(&self, name: &str) -> Option<bool> {
        self.text(name)
            .map(|value| ["1", "true", "on", "yes"].contains(&value.to_ascii_lowercase().as_str()))
    }

    /// ELMO's switches still work, so its compose files can be taken over.
    fn variant(&self) -> Result<Variant, String> {
        let variant = self.parse("RELMO_VARIANT", "standard, msl or gem")?;
        let is_on = |name| self.switch(name).unwrap_or_default();
        Ok(variant.unwrap_or_else(|| {
            if is_on("SHOW_MSL_MODE") {
                Variant::Msl
            } else if is_on("SHOW_GGMS_PROPERTIES") {
                Variant::Gem
            } else {
                Variant::Standard
            }
        }))
    }

    fn mail(&self) -> Result<Delivery, String> {
        if self.switch("SIMULATE_EMAIL") == Some(true) {
            return Ok(Delivery::Simulated);
        }
        let Some(host) = self.text("SMTP_HOST") else {
            return Ok(Delivery::Unknown);
        };
        let needed = |name: &str| {
            self.text(name)
                .ok_or(format!("{name} is needed to send mail"))
        };
        let security = match self.text("SMTP_SECURE").unwrap_or_default().as_str() {
            secure if secure.eq_ignore_ascii_case("tls") => Security::StartTls,
            secure if secure.eq_ignore_ascii_case("ssl") => Security::Tls,
            "" => Security::None,
            other => return Err(format!("SMTP_SECURE: \"{other}\" is not tls or ssl")),
        };
        let login = match self.switch("SMTP_AUTH") {
            Some(true) => Some((needed("SMTP_USER")?, needed("SMTP_PASSWORD")?)),
            _ => None,
        };
        Ok(Delivery::Smtp(Smtp {
            host,
            port: self.parse("SMTP_PORT", "a port")?.unwrap_or(465),
            security,
            login,
            sender: self
                .parse("SMTP_SENDER", EMAIL)?
                .ok_or("SMTP_SENDER is needed to send mail")?,
        }))
    }

    fn limits(&self, default: Limits) -> Result<Limits, String> {
        let seconds = |name: &str, default: Duration| {
            self.parse(name, "a number of seconds")
                .map(|seconds| seconds.map_or(default, Duration::from_secs))
        };
        let number = |name: &str, default: usize| {
            self.parse(name, "a number")
                .map(|number| number.unwrap_or(default))
        };
        Ok(Limits {
            submissions: number("SUBMIT_RATE_LIMIT", default.submissions)?,
            feedbacks: number("FEEDBACK_MAX_SUBMISSIONS", default.feedbacks)?,
            window: seconds("RATE_LIMIT_TIME_WINDOW", default.window)?,
            time_for_submission: seconds(
                "SUBMIT_MIN_INTERACTION_SECONDS",
                default.time_for_submission,
            )?,
            time_for_feedback: seconds(
                "FEEDBACK_MIN_INTERACTION_SECONDS",
                default.time_for_feedback,
            )?,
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
            ("ERNIE_URL", "https://ernie.example"),
            ("SMTP_SENDER", "nobody"),
            ("SMTP_SECURE", "yes"),
            ("FUNDER_PID", "DOI"),
            ("XML_SUBMIT_ADDRESS", "nobody"),
            ("ICGEM_SUBMIT_ADDRESS", "nobody"),
            ("RELMO_GEM_URL", "relmo-gem"),
            ("SUBMIT_RATE_LIMIT", "many"),
        ] {
            let others = [
                ("SMTP_HOST", "mail.example"),
                ("SMTP_SENDER", "relmo@gfz.de"),
            ];
            let error = from(&[(name, value), others[0], others[1]]).unwrap_err();
            assert!(error.starts_with(name), "{error}");
        }
    }

    #[test]
    fn the_settings_of_elmo_work() {
        let settings = from(&[
            ("SHOW_MSL_MODE", "true"),
            ("ERNIE_URL", "https://ernie.example/"),
            ("ERNIE_API_KEY", "secret-1"),
            ("ELMO_API_KEY", "secret-2"),
            ("ELMO_DRAFT_RETENTION_DAYS", "0"),
            ("SMTP_HOST", "mail.example"),
            ("SMTP_PORT", "587"),
            ("SMTP_SECURE", "tls"),
            ("SMTP_AUTH", "true"),
            ("SMTP_USER", "relmo"),
            ("SMTP_PASSWORD", "secret-3"),
            ("SMTP_SENDER", "relmo@gfz.de"),
        ])
        .unwrap();
        assert_eq!(settings.variant, Variant::Msl);
        assert_eq!(settings.draft_max_age, None);
        assert_eq!(
            settings.ernie.as_ref().unwrap().url,
            "https://ernie.example"
        );
        let Delivery::Smtp(smtp) = &settings.mail else {
            panic!("no SMTP server");
        };
        assert_eq!((smtp.port, smtp.security), (587, Security::StartTls));
        assert!(!format!("{settings:?}").contains("secret-"));
    }
}
