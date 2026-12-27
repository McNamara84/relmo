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
use relmo_core::gravity::{DataSource, GravityModel};
use relmo_core::list::Rows;
use relmo_core::validation::{self, Issue, Mistake, Place, Rules};
use relmo_core::vocabulary::{ResourceType, TitleType};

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
    /// What the gravity field model was calculated from.
    pub sources: Signal<Rows<DataSource>>,
    pub related_works: Signal<Rows<RelatedWork>>,
    pub funding: Signal<Rows<Funding>>,
    /// Text in the search fields for affiliations that nobody has confirmed yet.
    pub open_inputs: Signal<BTreeMap<(Group, u32), String>>,
    /// Text in the search fields that only take entries of a list, by the id of the field.
    pub searches: Signal<BTreeMap<String, String>>,
    /// The ids of the cards that show all their fields.
    pub opened: Signal<HashSet<String>>,
    /// The id of the description that shows its text. The others are closed.
    pub open_description: Signal<Option<String>>,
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

/// The id of the only description that is required.
const ABSTRACT: &str = "description-Abstract";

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
            sources: Signal::default(),
            related_works: Signal::default(),
            funding: Signal::default(),
            open_inputs: Signal::default(),
            searches: Signal::default(),
            opened: Signal::default(),
            open_description: Signal::default(),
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
        // Everything that ICGEM collects is a dataset.
        let is_gem = self.variant == Variant::Gem;
        self.fill(Dataset {
            language: LANGUAGE.to_owned(),
            resource_type: is_gem.then_some(ResourceType::Dataset),
            free_keywords: free_keywords.map(|it| (*it).to_owned()).collect(),
            ..Dataset::default()
        });
        self.is_new.set(true);
    }

    /// Puts a dataset in place of everything that was entered.
    pub fn fill(&mut self, mut dataset: Dataset) {
        if self.variant == Variant::Gem {
            dataset.gravity.get_or_insert_default();
        }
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
            } else if !coverage.zone.is_empty() {
                // The offsets count, because they belong to the times in the file.
                let mut known = coverage.clone();
                set_zone(&mut known, coverage.zone.clone());
                if known != *coverage {
                    coverage.zone.clear();
                }
            }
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
        let sources = dataset.gravity.as_mut().map(|it| take(&mut it.sources));
        self.sources.write().replace(sources.unwrap_or_default());
        self.related_works
            .write()
            .replace(take(&mut dataset.related_works));
        self.funding.write().replace(take(&mut dataset.funding));
        self.general.set(dataset);

        self.open_inputs.write().clear();
        self.searches.write().clear();
        self.opened.write().clear();
        self.show(ABSTRACT);
        self.doi_state.set(DoiState::New);
        self.is_new.set(false);
        self.is_checked.set(false);
        *self.generation.write() += 1;
    }

    /// Everything as it was typed. Reads all fields, so whoever calls this while drawing
    /// is drawn again after every change.
    pub fn dataset(&self) -> Dataset {
        let authors = self.authors.read().values();
        let general = self.general.read().clone();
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
            gravity: general.gravity.map(|model| GravityModel {
                sources: self.sources.read().values(),
                ..model
            }),
            ..general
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

    /// Makes sure that a field is on the page before it gets the focus.
    pub fn show(&mut self, field: &str) {
        // Everything else is open already when somebody hears about a mistake in it.
        if field == ABSTRACT {
            self.open_description.set(Some(ABSTRACT.to_owned()));
        }
    }

    pub fn open(&mut self, prefix: &str, id: u32) {
        self.opened.write().insert(format!("{prefix}-{id}"));
    }

    /// Everything that prevents the submission.
    pub fn issues(&self, institutions_as_contact: bool) -> Vec<Issue> {
        let rules = Rules {
            institutions_as_contact,
            ..self.rules()
        };
        validation::issues(&self.dataset(), rules)
    }

    fn rules(&self) -> Rules {
        Rules {
            // Models of the gravity field may have been published anywhere.
            own_doi: self.variant != Variant::Gem,
            ..Rules::default()
        }
    }

    /// The mistakes in the fields that belong to no list.
    pub fn general_mistakes(&self) -> Vec<Mistake> {
        self.mistakes_in(&self.general.read())
    }

    /// The mistakes in a part of the dataset that belong to no list.
    pub fn mistakes_in(&self, dataset: &Dataset) -> Vec<Mistake> {
        let issues = validation::issues(dataset, self.rules()).into_iter();
        let issues = issues.filter(|issue| issue.place == Place::Dataset);
        issues.map(|issue| issue.mistake).collect()
    }

    /// The model of the gravity field without its sources.
    pub fn model(&self) -> GravityModel {
        self.general.read().gravity.clone().unwrap_or_default()
    }

    pub fn edit_model(&mut self, change: impl FnOnce(&mut GravityModel)) {
        change(self.general.write().gravity.get_or_insert_default());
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
            // Without a type, nobody can choose a license.
            Place::Dataset
                if issue.mistake == Mistake::License
                    && self.general.peek().resource_type.is_none() =>
            {
                "resource-type".to_owned()
            }
            Place::Dataset => part.to_owned(),
            Place::Author(index) => in_card("author", self.authors.peek().id_at(index)),
            Place::DataSource(index) => in_card("source", self.sources.peek().id_at(index)),
            Place::Contributor(index) => {
                in_card("contributor", self.contributors.peek().id_at(index))
            }
            Place::Coverage(index) => in_card("coverage", self.coverages.peek().id_at(index)),
            Place::RelatedWork(index) => in_card("related", self.related_works.peek().id_at(index)),
            Place::Funding(index) => in_card("funding", self.funding.peek().id_at(index)),
        }
    }

    /// Text in a search field belongs to the dataset or it does not. As long as nobody has
    /// said so, this shows the field and returns `true`.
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
            let searches = self.searches.peek();
            let Some((id, text)) = searches.iter().find(|(_, text)| !text.trim().is_empty()) else {
                return false;
            };
            assistant.focus(id.clone());
            assistant.notify(
                true,
                i18n.fill("relmo.list.pending", &[("text", text.trim())]),
            );
            return true;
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
        Mistake::InstitutionRor => "ror",
        Mistake::Roles => "roles",
        Mistake::ModelType => "model-type",
        Mistake::Representation => "model-representation",
        Mistake::FileFormat => "model-file-format",
        Mistake::ModelName => "model-name",
        Mistake::LayerApproach => "model-layers",
        Mistake::ModellingDomain => "model-domain",
        Mistake::Density => "model-density",
        Mistake::CrustDensity => "model-crust",
        Mistake::MantleDensity => "model-mantle",
        Mistake::TemporalStart => "model-start",
        Mistake::TemporalEnd | Mistake::TemporalEndBeforeStart => "model-end",
        Mistake::Resolution => "model-days",
        Mistake::TideSystem => "model-tide-system",
        Mistake::Degree => "model-degree",
        Mistake::Errors => "model-errors",
        Mistake::ErrorHandling => "model-error-handling",
        Mistake::Radius => "model-radius",
        Mistake::SemimajorAxis => "model-semimajor-axis",
        Mistake::EllipsoidParameter => "model-parameter",
        Mistake::EllipsoidValue
        | Mistake::SemiminorAxis
        | Mistake::Flattening
        | Mistake::InverseFlattening => "model-parameter-value",
        Mistake::GravityConstant => "model-gravity-constant",
        Mistake::SourceTerrain => "type",
        Mistake::SourceSatellites => "satellites",
        Mistake::SourceDetail => "detail",
        Mistake::CompensationDepth => "depth",
        Mistake::SourceModelName => "name",
        Mistake::SourceIdentifier => "identifier",
        Mistake::SourceIdentifierType => "identifier-type",
        Mistake::Email => "email",
        Mistake::Website => "website",
        Mistake::Abstract => ABSTRACT,
        Mistake::DateCreated => "date-created",
        Mistake::EmbargoUntil | Mistake::EmbargoBeforeCreated => "embargo-until",
        Mistake::LatitudeMin => "lat-min",
        Mistake::LatitudeMax | Mistake::LatitudeOrder => "lat-max",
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
        Place::DataSource(index) => Some(("dataSources.title", index)),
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
        Mistake::InstitutionRor => "relmo.institution.ror",
        Mistake::Roles => "general.roleLabel",
        Mistake::ModelType => "relmo.gravity.type",
        Mistake::Representation => "relmo.gravity.representation",
        Mistake::FileFormat => "relmo.gravity.fileFormat",
        Mistake::ModelName => "relmo.gravity.name",
        Mistake::LayerApproach => "relmo.gravity.layers",
        Mistake::ModellingDomain => "relmo.gravity.domain",
        Mistake::Density => "relmo.gravity.density",
        Mistake::CrustDensity => "relmo.gravity.crust",
        Mistake::MantleDensity => "relmo.gravity.mantle",
        Mistake::TemporalStart => "relmo.coverage.dateStart",
        Mistake::TemporalEnd | Mistake::TemporalEndBeforeStart => "relmo.coverage.dateEnd",
        Mistake::Resolution => "relmo.gravity.resolutionDays",
        Mistake::TideSystem => "technical.tideSystem",
        Mistake::Degree => "technical.degree",
        Mistake::Errors => "technical.errors",
        Mistake::ErrorHandling => "technical.errorHandling",
        Mistake::Radius => "relmo.gravity.radius",
        Mistake::SemimajorAxis => "technical.referenceEllipsoid",
        Mistake::EllipsoidParameter => "technical.secondVariable",
        Mistake::EllipsoidValue
        | Mistake::SemiminorAxis
        | Mistake::Flattening
        | Mistake::InverseFlattening => "relmo.gravity.ellipsoidValue",
        Mistake::GravityConstant => "technical.earthGravityConstant",
        Mistake::SourceTerrain => "dataSources.type",
        Mistake::SourceSatellites => "relmo.gravity.satellites",
        Mistake::SourceDetail => "dataSources.details",
        Mistake::CompensationDepth => "dataSources.compensationDepth",
        Mistake::SourceModelName => "dataSources.modelName",
        Mistake::SourceIdentifier => "dataSources.identifier",
        Mistake::SourceIdentifierType => "dataSources.identifierType",
        Mistake::Email => "contactPersons.email",
        Mistake::Website => "contactPersons.website",
        Mistake::Abstract => "descriptions.abstract",
        Mistake::DateCreated => "dates.created",
        Mistake::EmbargoUntil | Mistake::EmbargoBeforeCreated => "dates.embargoUntil",
        Mistake::LatitudeMin => "relmo.map.latMin",
        Mistake::LatitudeMax | Mistake::LatitudeOrder => "relmo.map.latMax",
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
