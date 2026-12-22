//! The metadata as the form holds it, shared by all sections.

use std::collections::{BTreeMap, HashSet};
use std::mem::take;

use dioxus::prelude::*;
use relmo_core::config::{Part, Variant};
use relmo_core::coverage::Coverage;
use relmo_core::dataset::{
    Author, Contributor, Dataset, Description, Funding, Instrument, Keyword, Laboratory,
    RelatedWork, Title,
};
use relmo_core::list::Rows;
use relmo_core::validation::{self, Issue, Mistake, Place, Rules};
use relmo_core::vocabulary::TitleType;

use crate::api::{Draft, OpenInput};
use crate::browser;
use crate::doi::DoiState;
use crate::i18n::I18n;
use crate::ui::Assistant;

/// New datasets are nearly always in English.
const LANGUAGE: &str = "en";

/// The two lists of people.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    Authors,
    Contributors,
}

impl Group {
    /// The start of the ids of its cards.
    pub fn prefix(self) -> &'static str {
        match self {
            Self::Authors => "author",
            Self::Contributors => "contributor",
        }
    }

    /// Where its texts are in the language files.
    pub fn texts(self) -> &'static str {
        match self {
            Self::Authors => "authors",
            Self::Contributors => "contributors",
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct Form {
    pub variant: Variant,
    /// The sections of the form that not every edition has.
    pub parts: Signal<Vec<Part>>,
    /// Every value that stands for itself. The lists in here stay empty.
    pub general: Signal<Dataset>,
    /// The main title comes first and is always there.
    pub titles: Signal<Rows<Title>>,
    pub authors: Signal<Rows<Contributor>>,
    pub contributors: Signal<Rows<Contributor>>,
    pub laboratories: Signal<Vec<Laboratory>>,
    pub descriptions: Signal<Vec<Description>>,
    pub keywords: Signal<Vec<Keyword>>,
    pub free_keywords: Signal<Vec<String>>,
    pub coverages: Signal<Rows<Coverage>>,
    pub instruments: Signal<Vec<Instrument>>,
    pub related_works: Signal<Rows<RelatedWork>>,
    pub funding: Signal<Rows<Funding>>,
    /// Text in the search fields for affiliations that nobody has confirmed yet.
    pub open_inputs: Signal<BTreeMap<(Group, u32), String>>,
    /// The ids of the cards that show all their fields.
    pub opened: Signal<HashSet<String>>,
    /// What the registry says about the DOI of the submission.
    pub doi_state: Signal<DoiState>,
    /// Whether the form started empty and not with a file, a draft or a published dataset.
    pub is_new: Signal<bool>,
    /// Whether to point out everything that is missing, not only what was already filled in.
    pub is_checked: Signal<bool>,
    /// Grows whenever other data replace everything. Fields use it to forget that somebody
    /// has been there.
    pub generation: Signal<u32>,
}

impl Form {
    /// Sets up the context. Call once, in the root component.
    pub fn provide(variant: Variant) -> Self {
        let mut form = use_context_provider(|| Self {
            variant,
            parts: Signal::default(),
            general: Signal::default(),
            titles: Signal::default(),
            authors: Signal::default(),
            contributors: Signal::default(),
            laboratories: Signal::default(),
            descriptions: Signal::default(),
            keywords: Signal::default(),
            free_keywords: Signal::default(),
            coverages: Signal::default(),
            instruments: Signal::default(),
            related_works: Signal::default(),
            funding: Signal::default(),
            open_inputs: Signal::default(),
            opened: Signal::default(),
            doi_state: Signal::default(),
            is_new: Signal::default(),
            is_checked: Signal::default(),
            generation: Signal::default(),
        });
        use_hook(|| form.clear());
        form
    }

    pub fn people(self, group: Group) -> Signal<Rows<Contributor>> {
        match group {
            Group::Authors => self.authors,
            Group::Contributors => self.contributors,
        }
    }

    pub fn clear(&mut self) {
        let free_keywords = self.variant.free_keywords().iter();
        self.fill(Dataset {
            language: LANGUAGE.to_owned(),
            free_keywords: free_keywords.map(|it| (*it).to_owned()).collect(),
            ..Dataset::default()
        });
        self.is_new.set(true);
    }

    /// Puts a dataset in place of everything that was entered.
    pub fn fill(&mut self, mut dataset: Dataset) {
        self.parts.set(Part::needed(self.variant, &dataset));
        let is_main = |title: &Title| title.kind == TitleType::MainTitle;
        // All other titles keep their order.
        dataset.titles.sort_by_key(|title| !is_main(title));
        if !dataset.titles.first().is_some_and(is_main) {
            let text = String::new();
            let kind = TitleType::MainTitle;
            dataset.titles.insert(0, Title { kind, text });
        }
        for coverage in &mut dataset.coverages {
            if coverage.timezone.is_empty() {
                set_zone(coverage, browser::local_time_zone());
            }
        }
        // As in ELMO, the first entries of these two are there without a click.
        if dataset.coverages.is_empty() {
            dataset.coverages.push(new_coverage(None));
        }
        if dataset.funding.is_empty() {
            dataset.funding.push(Funding::default());
        }

        let authors = take(&mut dataset.authors).into_iter();
        self.titles.write().replace(take(&mut dataset.titles));
        self.authors.write().replace(authors.map(Contributor::from));
        self.contributors
            .write()
            .replace(take(&mut dataset.contributors));
        self.laboratories.set(take(&mut dataset.laboratories));
        self.descriptions.set(take(&mut dataset.descriptions));
        self.keywords.set(take(&mut dataset.keywords));
        self.free_keywords.set(take(&mut dataset.free_keywords));
        self.coverages.write().replace(take(&mut dataset.coverages));
        self.instruments.set(take(&mut dataset.instruments));
        self.related_works
            .write()
            .replace(take(&mut dataset.related_works));
        self.funding.write().replace(take(&mut dataset.funding));
        self.general.set(dataset);

        self.open_inputs.write().clear();
        self.opened.write().clear();
        self.doi_state.set(DoiState::New);
        self.is_new.set(false);
        self.is_checked.set(false);
        *self.generation.write() += 1;
    }

    /// Everything as it was typed. Reads all fields, so whoever calls this while drawing
    /// is drawn again after every change.
    pub fn dataset(&self) -> Dataset {
        let authors = self.authors.read().values();
        Dataset {
            titles: self.titles.read().values(),
            authors: authors.into_iter().map(Author::from).collect(),
            contributors: self.contributors.read().values(),
            laboratories: self.laboratories.read().clone(),
            descriptions: self.descriptions.read().clone(),
            keywords: self.keywords.read().clone(),
            free_keywords: self.free_keywords.read().clone(),
            coverages: self.coverages.read().values(),
            related_works: self.related_works.read().values(),
            instruments: self.instruments.read().clone(),
            funding: self.funding.read().values(),
            ..self.general.read().clone()
        }
    }

    pub fn draft(&self) -> Draft {
        let inputs = self.open_inputs.read();
        let inputs = inputs.iter().filter_map(|((group, id), text)| {
            Some(OpenInput {
                is_author: *group == Group::Authors,
                position: self.people(*group).read().position(*id)?,
                text: text.clone(),
            })
        });
        Draft {
            dataset: self.dataset(),
            inputs: inputs.collect(),
        }
    }

    pub fn restore(&mut self, draft: Draft) {
        self.fill(draft.dataset);
        for input in draft.inputs {
            let group = if input.is_author {
                Group::Authors
            } else {
                Group::Contributors
            };
            let id = self.people(group).peek().id_at(input.position);
            if let Some(id) = id {
                self.open(group.prefix(), id);
                self.open_inputs.write().insert((group, id), input.text);
            }
        }
    }

    pub fn open(&mut self, prefix: &str, id: u32) {
        self.opened.write().insert(format!("{prefix}-{id}"));
    }

    /// Everything that prevents the submission.
    pub fn issues(&self, institutions_as_contact: bool) -> Vec<Issue> {
        let rules = Rules {
            institutions_as_contact,
            ..Rules::default()
        };
        validation::issues(&self.dataset(), rules)
    }

    /// The id of the field with this mistake.
    pub fn field(&self, issue: &Issue) -> String {
        let part = part(issue.mistake);
        let in_card = |prefix: &str, id: Option<u32>| {
            let id = id.unwrap_or_default();
            format!("{prefix}-{id}-{part}")
        };
        match issue.place {
            Place::Dataset if issue.mistake == Mistake::MainTitle => {
                in_card("title", self.titles.peek().id_at(0))
            }
            Place::Dataset => part.to_owned(),
            Place::Author(index) => in_card("author", self.authors.peek().id_at(index)),
            Place::Contributor(index) => {
                in_card("contributor", self.contributors.peek().id_at(index))
            }
            Place::Coverage(index) => in_card("coverage", self.coverages.peek().id_at(index)),
            Place::RelatedWork(index) => in_card("related", self.related_works.peek().id_at(index)),
            Place::Funding(index) => in_card("funding", self.funding.peek().id_at(index)),
        }
    }

    /// Text in a search field for affiliations belongs to the dataset or it does not. As
    /// long as nobody has said so, this shows the field and returns `true`.
    pub fn has_open_input(&mut self, i18n: I18n, mut assistant: Assistant) -> bool {
        let open = self
            .open_inputs
            .peek()
            .iter()
            .find_map(|((group, id), text)| {
                let is_there = self.people(*group).peek().position(*id).is_some();
                (is_there && !text.trim().is_empty()).then_some((*group, *id))
            });
        let Some((group, id)) = open else {
            return false;
        };
        self.open(group.prefix(), id);
        assistant.focus(format!("{}-{id}-affiliation", group.prefix()));
        assistant.notify(true, i18n.t("affiliations.pending"));
        true
    }

    /// Shows all mistakes, also those in cards that are closed.
    pub fn point_out(&mut self, issues: &[Issue]) {
        self.is_checked.set(true);
        for issue in issues {
            let (prefix, id) = match issue.place {
                Place::Author(index) => ("author", self.authors.peek().id_at(index)),
                Place::Contributor(index) => ("contributor", self.contributors.peek().id_at(index)),
                Place::RelatedWork(index) => ("related", self.related_works.peek().id_at(index)),
                _ => continue,
            };
            if let Some(id) = id {
                self.open(prefix, id);
            }
        }
    }
}

/// An empty entry in the time zone of the last one, or of this computer.
pub fn new_coverage(last: Option<&Coverage>) -> Coverage {
    let zone = last.map(|last| last.zone.clone());
    let zone = zone.filter(|zone| !zone.is_empty());
    let mut coverage = Coverage::default();
    set_zone(&mut coverage, zone.unwrap_or_else(browser::local_time_zone));
    coverage
}

/// Chooses a time zone and works out which offset it has at the start and at the end.
pub fn set_zone(coverage: &mut Coverage, zone: String) {
    let start = browser::offset_of(&zone, &coverage.date_start, &coverage.time_start);
    let end = browser::offset_of(&zone, &coverage.date_end, &coverage.time_end);
    coverage.timezone_end = if coverage.date_end.is_empty() || end == start {
        String::new()
    } else {
        end
    };
    coverage.timezone = start;
    coverage.zone = zone;
}

/// The end of the id of the field that a mistake is about.
fn part(mistake: Mistake) -> &'static str {
    match mistake {
        Mistake::Doi | Mistake::DoiPrefix => "doi",
        Mistake::Year => "year",
        Mistake::ResourceType => "resource-type",
        Mistake::Version => "version",
        Mistake::Language => "language",
        Mistake::MainTitle => "text",
        Mistake::License => "license",
        Mistake::AuthorMissing | Mistake::ContactMissing => "authors-add-person",
        Mistake::LastName => "last-name",
        Mistake::FirstName => "first-name",
        Mistake::OrcidFormat | Mistake::OrcidChecksum => "orcid",
        Mistake::InstitutionName => "name",
        Mistake::Roles => "roles",
        Mistake::Email => "email",
        Mistake::Website => "website",
        Mistake::Abstract => "description-Abstract",
        Mistake::DateCreated => "date-created",
        Mistake::EmbargoUntil | Mistake::EmbargoBeforeCreated => "embargo-until",
        Mistake::LatitudeMin => "lat-min",
        Mistake::LatitudeMax => "lat-max",
        Mistake::LongitudeMin => "lng-min",
        Mistake::LongitudeMax => "lng-max",
        Mistake::DateStart => "date-start",
        Mistake::TimeStart => "time-start",
        Mistake::DateEnd | Mistake::EndDateBeforeStart => "date-end",
        Mistake::TimeEnd | Mistake::EndTimeBeforeStart => "time-end",
        Mistake::Timezone => "zone",
        Mistake::Relation => "relation",
        Mistake::RelatedIdentifier => "identifier",
        Mistake::RelatedIdentifierType => "type",
        Mistake::Funder => "funder",
        Mistake::AwardUri => "uri",
    }
}

/// The keys of the words that name the field with this mistake, and its list if it is in one.
pub fn names(issue: &Issue) -> (Option<(&'static str, usize)>, &'static str) {
    let list = match issue.place {
        Place::Dataset => None,
        Place::Author(index) => Some(("authors.title", index)),
        Place::Contributor(index) => Some(("contributors.title", index)),
        Place::Coverage(index) => Some(("coverage.title", index)),
        Place::RelatedWork(index) => Some(("relatedWork.title", index)),
        Place::Funding(index) => Some(("funding.title", index)),
    };
    let field = match issue.mistake {
        Mistake::Doi | Mistake::DoiPrefix => "resourceInfo.doi",
        Mistake::Year => "resourceInfo.publicationYear",
        Mistake::ResourceType => "resourceInfo.resourceType",
        Mistake::Version => "resourceInfo.version",
        Mistake::Language => "resourceInfo.datasetLanguage",
        Mistake::MainTitle => "resourceInfo.resourceTitle",
        Mistake::License => "rights.licenseTitle",
        Mistake::AuthorMissing => "authors.title",
        Mistake::ContactMissing => "authors.contactPersonLabel",
        Mistake::LastName => "general.lastName",
        Mistake::FirstName => "general.firstName",
        Mistake::OrcidFormat | Mistake::OrcidChecksum => "general.orcid",
        Mistake::InstitutionName => "authors.institution",
        Mistake::Roles => "general.roleLabel",
        Mistake::Email => "contactPersons.email",
        Mistake::Website => "contactPersons.website",
        Mistake::Abstract => "descriptions.abstract",
        Mistake::DateCreated => "dates.created",
        Mistake::EmbargoUntil | Mistake::EmbargoBeforeCreated => "dates.embargoUntil",
        Mistake::LatitudeMin => "relmo.map.latMin",
        Mistake::LatitudeMax => "relmo.map.latMax",
        Mistake::LongitudeMin => "relmo.map.lngMin",
        Mistake::LongitudeMax => "relmo.map.lngMax",
        Mistake::DateStart => "relmo.coverage.dateStart",
        Mistake::TimeStart => "relmo.coverage.timeStart",
        Mistake::DateEnd | Mistake::EndDateBeforeStart => "relmo.coverage.dateEnd",
        Mistake::TimeEnd | Mistake::EndTimeBeforeStart => "relmo.coverage.timeEnd",
        Mistake::Timezone => "coverage.timezone",
        Mistake::Relation => "relatedWork.relation",
        Mistake::RelatedIdentifier => "relatedWork.identifier",
        Mistake::RelatedIdentifierType => "relatedWork.identifierType",
        Mistake::Funder => "funding.funder",
        Mistake::AwardUri => "funding.awardURI",
    };
    (list, field)
}
