//! Everything that requests share.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use lettre::Address;
use relmo_core::config::Variant;
use relmo_core::export;
use relmo_core::vocabulary::KeywordThesaurus;

use crate::catalogues::Catalogues;
use crate::doi::Registry;
use crate::drafts::Drafts;
use crate::ernie::licenses::{Availability, Grants, Scope};
use crate::ernie::{Ernie, List, Profile, rfc3339};
use crate::keywords::Keywords;
use crate::mail::Mailer;
use crate::session::Visitors;
use crate::settings::{Icgem, Secret, Settings};
use crate::storage;
use crate::submissions::Submissions;
use crate::upstream::Client;

pub struct Server {
    pub variant: Variant,
    pub instance_title: String,
    pub api_key: Option<Secret>,
    pub ernie: Option<Ernie>,
    pub registry: Registry,
    pub catalogues: Catalogues,
    pub drafts: Drafts,
    pub submissions: Submissions,
    pub keywords: Keywords,
    pub visitors: Visitors,
    pub mailer: Mailer,
    pub submission_address: Option<Address>,
    pub feedback_address: Option<Address>,
    pub icgem: Icgem,
    pub repository_email: String,
    pub institutions_as_contact: bool,
    /// Feedback that could not be sent.
    pub feedback_dir: PathBuf,
    jsonld_context: String,
    pub data_dir: PathBuf,
}

impl Server {
    pub fn new(settings: &Settings) -> Result<Self, String> {
        let client = Client::new()?;
        let Settings {
            storage_dir,
            cache_dir,
            drafts_dir,
            ..
        } = settings;
        for directory in [storage_dir, cache_dir, drafts_dir] {
            storage::prepare(directory)?;
        }
        Ok(Self {
            variant: settings.variant,
            instance_title: settings.instance_title.clone(),
            api_key: settings.api_key.clone(),
            ernie: settings.ernie.clone().map(|access| {
                Ernie::new(access, settings.variant, cache_dir.clone(), client.clone())
            }),
            registry: Registry::new(client.clone(), settings.services.clone()),
            catalogues: Catalogues::new(
                cache_dir.clone(),
                client,
                settings.ernie.clone(),
                settings.services.clone(),
                settings.timezone_key.clone(),
            ),
            drafts: Drafts::new(drafts_dir.clone(), settings.draft_max_age),
            submissions: Submissions::new(storage_dir.join("submissions")),
            keywords: Keywords::new(storage_dir.join("keywords.json")),
            visitors: Visitors::new(settings.limits.clone()),
            mailer: Mailer::new(settings.mail.clone())?,
            submission_address: settings.submission_address.clone(),
            feedback_address: settings.feedback_address.clone(),
            icgem: settings.icgem.clone(),
            repository_email: settings.repository_email.clone(),
            institutions_as_contact: settings.institutions_as_contact,
            feedback_dir: storage_dir.join("feedback"),
            jsonld_context: settings.jsonld_context.clone(),
            data_dir: settings.data_dir.clone(),
        })
    }

    pub async fn licenses(&self, scope: Scope) -> Grants {
        match &self.ernie {
            Some(ernie) => ernie.licenses.get(scope).await,
            None => Grants {
                licenses: Vec::new(),
                availability: Availability::Unavailable,
                source: None,
                last_updated: None,
                profile: Profile::of(self.variant).as_str(),
                scope: scope.as_str(),
                error: Some("ERNIE is not configured.".to_owned()),
            },
        }
    }

    /// What files contain besides the dataset. `today` has the form `YYYY-MM-DD`.
    pub async fn context(&self, today: &str) -> export::Context {
        let lists = [
            (KeywordThesaurus::Science, List::ScienceKeywords),
            (KeywordThesaurus::Platforms, List::Platforms),
            (KeywordThesaurus::Instruments, List::InstrumentKeywords),
            (
                KeywordThesaurus::Chronostratigraphy,
                List::Chronostratigraphy,
            ),
            (KeywordThesaurus::Gemet, List::Gemet),
        ];
        let mut thesaurus_updates = BTreeMap::new();
        if let Some(ernie) = &self.ernie {
            for (thesaurus, list) in lists {
                if let Some(updated) = ernie.last_updated(list).await {
                    thesaurus_updates.insert(thesaurus, rfc3339(updated));
                }
            }
        }
        if let Some(updated) = self.msl_vocabulary_updated() {
            thesaurus_updates.insert(KeywordThesaurus::Msl, updated);
        }
        export::Context {
            repository_email: self.repository_email.clone(),
            jsonld_context: self.jsonld_context.clone(),
            thesaurus_updates,
            ..export::Context::new(today)
        }
    }

    /// An updated vocabulary has priority over the one that comes with RELMO.
    fn msl_vocabulary_updated(&self) -> Option<String> {
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Vocabulary {
            last_updated: String,
        }
        [&self.catalogues.public_directory(), &self.data_dir]
            .into_iter()
            .find_map(|directory| {
                let file = fs::read(directory.join("thesauri/msl-vocabularies.json")).ok()?;
                let vocabulary: Vocabulary = serde_json::from_slice(&file).ok()?;
                Some(vocabulary.last_updated)
            })
    }
}
