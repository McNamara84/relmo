//! Settings that the server hands to the browser.

use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// The edition of the form. One application serves all four.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Variant {
    #[default]
    Standard,
    Msl,
    Igsn,
    Gem,
}

impl FromStr for Variant {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "" | "standard" => Ok(Self::Standard),
            "msl" => Ok(Self::Msl),
            "igsn" => Ok(Self::Igsn),
            "gem" => Ok(Self::Gem),
            other => Err(format!(
                "unknown variant \"{other}\", expected standard, msl, igsn or gem"
            )),
        }
    }
}

/// Everything the browser needs to know before it can draw the form.
///
/// The server writes this into the page, so nothing secret belongs here. The
/// Google Maps key is public by design and has to be restricted by referrer.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ClientConfig {
    pub variant: Variant,
    pub instance_title: String,
    pub version: String,
    /// Language codes with a file in `lang/`, sorted.
    pub languages: Vec<String>,
    pub maps_api_key: Option<String>,
    pub maps_map_id: Option<String>,
    /// Whether an institution can be the contact of a dataset.
    pub institutions_as_contact: bool,
    /// Whether funders are identified by ROR instead of the Crossref Funder ID.
    pub funders_from_ror: bool,
    /// Where researchers can send a file that is not complete.
    pub submission_address: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variant_is_read_from_configuration() {
        assert_eq!("MSL".parse(), Ok(Variant::Msl));
        assert_eq!("".parse(), Ok(Variant::Standard));
        assert!("elmo".parse::<Variant>().is_err());
    }
}
