//! The sections of the form and what is still open in them.

use crate::config::Part;
use crate::dataset::{Contributor, Dataset, Party, Reachability};
use crate::gravity::{DataSource, ModelType, Temporal};
use crate::validation::{Issue, Mistake, Place};
use crate::vocabulary::KeywordThesaurus;

/// A section of the form.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Area {
    Resource,
    Authors,
    Model,
    /// What only one type of model has.
    ModelDetails,
    Characteristics,
    DataSources,
    Contributors,
    Laboratories,
    Descriptions,
    MslKeywords,
    Thesauri,
    FreeKeywords,
    Dates,
    Coverage,
    Instruments,
    RelatedWork,
    Funding,
    Rights,
}

/// How far somebody has got with a section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    /// Something required is still missing.
    Open,
    /// Something that was entered is wrong.
    Wrong,
    /// Nothing is missing, and there is something in it.
    Complete,
    /// It may stay empty, and it is.
    Unused,
}

impl Area {
    /// In the order of ELMO.
    const ALL: [Self; 18] = [
        Self::Resource,
        Self::Authors,
        Self::Model,
        Self::ModelDetails,
        Self::Characteristics,
        Self::DataSources,
        Self::Contributors,
        Self::Laboratories,
        Self::Descriptions,
        Self::MslKeywords,
        Self::Thesauri,
        Self::FreeKeywords,
        Self::Dates,
        Self::Coverage,
        Self::Instruments,
        Self::RelatedWork,
        Self::Funding,
        Self::Rights,
    ];

    /// The sections of a form with these parts. `model` is the type of the gravity field model.
    pub fn shown(parts: &[Part], model: Option<ModelType>) -> Vec<Self> {
        let is_shown = |area: &Self| match area.part() {
            Some(part) if !parts.contains(&part) => false,
            _ if *area == Self::ModelDetails => !matches!(model, None | Some(ModelType::Simulated)),
            _ => true,
        };
        Self::ALL.into_iter().filter(is_shown).collect()
    }

    /// The part of the form that it belongs to, if not every form has it.
    fn part(self) -> Option<Part> {
        match self {
            Self::Model | Self::ModelDetails | Self::Characteristics | Self::DataSources => {
                Some(Part::GravityModel)
            }
            Self::Laboratories => Some(Part::Laboratories),
            Self::MslKeywords => Some(Part::MslKeywords),
            Self::Coverage => Some(Part::Coverage),
            Self::Instruments => Some(Part::Instruments),
            _ => None,
        }
    }

    /// Its id in the page.
    pub fn id(self) -> &'static str {
        match self {
            Self::Resource => "resource",
            Self::Authors => "authors",
            Self::Model => "model",
            Self::ModelDetails => "model-details",
            Self::Characteristics => "characteristics",
            Self::DataSources => "sources",
            Self::Contributors => "contributors",
            Self::Laboratories => "laboratories",
            Self::Descriptions => "descriptions",
            Self::MslKeywords => "msl-keywords",
            Self::Thesauri => "thesauri",
            Self::FreeKeywords => "free-keywords",
            Self::Dates => "dates",
            Self::Coverage => "coverage",
            Self::Instruments => "instruments",
            Self::RelatedWork => "related",
            Self::Funding => "funding",
            Self::Rights => "rights",
        }
    }

    /// The section with the field that an issue is about.
    pub fn of(issue: &Issue) -> Self {
        use Mistake as M;
        match (issue.place, issue.mistake) {
            (Place::Author(_), _) => Self::Authors,
            (Place::DataSource(_), _) => Self::DataSources,
            (Place::Contributor(_), _) => Self::Contributors,
            (Place::Coverage(_), _) => Self::Coverage,
            (Place::RelatedWork(_), _) => Self::RelatedWork,
            (Place::Funding(_), _) => Self::Funding,
            (Place::Dataset, M::AuthorMissing | M::ContactMissing) => Self::Authors,
            (Place::Dataset, M::ModelType | M::Representation | M::FileFormat | M::ModelName) => {
                Self::Model
            }
            (
                Place::Dataset,
                M::LayerApproach
                | M::ModellingDomain
                | M::Density
                | M::CrustDensity
                | M::MantleDensity
                | M::TemporalStart
                | M::TemporalEnd
                | M::TemporalEndBeforeStart
                | M::Resolution,
            ) => Self::ModelDetails,
            (
                Place::Dataset,
                M::TideSystem
                | M::Degree
                | M::Errors
                | M::ErrorHandling
                | M::Radius
                | M::SemimajorAxis
                | M::EllipsoidParameter
                | M::EllipsoidValue
                | M::SemiminorAxis
                | M::Flattening
                | M::InverseFlattening
                | M::GravityConstant,
            ) => Self::Characteristics,
            (Place::Dataset, M::Abstract) => Self::Descriptions,
            (Place::Dataset, M::DateCreated | M::EmbargoUntil | M::EmbargoBeforeCreated) => {
                Self::Dates
            }
            (Place::Dataset, M::License) => Self::Rights,
            (Place::Dataset, _) => Self::Resource,
        }
    }

    /// `issues` are those of the whole dataset. `is_busy` says whether somebody is just
    /// typing in the field with an issue. What is there so far is not wrong yet.
    pub fn progress(
        self,
        dataset: &Dataset,
        issues: &[Issue],
        is_busy: impl Fn(&Issue) -> bool,
    ) -> Progress {
        let mut is_open = false;
        for issue in issues.iter().filter(|issue| Self::of(issue) == self) {
            match Finding::of(dataset, issue) {
                Finding::Missing => is_open = true,
                _ if !is_busy(issue) => return Progress::Wrong,
                finding => is_open |= finding == Finding::NotRight,
            }
        }
        if is_open {
            Progress::Open
        } else if self.is_used(dataset) {
            Progress::Complete
        } else {
            Progress::Unused
        }
    }

    /// Whether it contains something that ends up in the files.
    fn is_used(self, dataset: &Dataset) -> bool {
        let model = dataset.gravity.as_ref();
        let has_keywords = |is_msl: bool| {
            let mut keywords = dataset.keywords.iter();
            keywords.any(|it| (it.thesaurus == KeywordThesaurus::Msl) == is_msl)
        };
        match self {
            // They have required fields.
            Self::Resource
            | Self::Authors
            | Self::Model
            | Self::Characteristics
            | Self::Descriptions
            | Self::Rights => true,
            Self::ModelDetails => model.is_some_and(|model| match model.kind {
                Some(ModelType::Topographic) => true,
                Some(ModelType::Temporal) => model.temporal != Temporal::default(),
                _ => model.time_variable_coefficients.is_some(),
            }),
            Self::DataSources => model
                .is_some_and(|model| model.sources.iter().any(|it| *it != DataSource::default())),
            Self::Contributors => !dataset.contributors.iter().all(Contributor::is_empty),
            Self::Laboratories => !dataset.laboratories.is_empty(),
            Self::MslKeywords => has_keywords(true),
            Self::Thesauri => has_keywords(false),
            Self::FreeKeywords => !dataset.free_keywords.is_empty(),
            Self::Dates => {
                !dataset.date_created.trim().is_empty() || !dataset.embargo_until.trim().is_empty()
            }
            Self::Coverage => !dataset.coverages.iter().all(|it| it.is_empty()),
            Self::Instruments => !dataset.instruments.is_empty(),
            Self::RelatedWork => (dataset.related_works.iter()).any(|it| *it != Default::default()),
            Self::Funding => dataset.funding.iter().any(|it| *it != Default::default()),
        }
    }
}

/// What is the matter with a field.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Finding {
    /// It is required, but empty.
    Missing,
    /// It is required, and what it contains cannot stay.
    NotRight,
    /// It could be empty, but what it contains cannot stay.
    Unfit,
}

impl Finding {
    fn of(dataset: &Dataset, issue: &Issue) -> Self {
        use Mistake as M;
        let is_unfit = matches!(
            issue.mistake,
            M::Doi
                | M::DoiPrefix
                | M::Version
                | M::FirstName
                | M::OrcidFormat
                | M::OrcidChecksum
                | M::InstitutionRor
                | M::Website
                | M::TemporalStart
                | M::TemporalEnd
                | M::TemporalEndBeforeStart
                | M::Resolution
                | M::SourceTerrain
                | M::CompensationDepth
                | M::SourceIdentifier
                | M::DateCreated
                | M::EmbargoUntil
                | M::EmbargoBeforeCreated
                | M::LatitudeOrder
                | M::EndDateBeforeStart
                | M::EndTimeBeforeStart
                | M::AwardUri
        );
        if is_unfit {
            Self::Unfit
        } else if required_text(dataset, issue).trim().is_empty() {
            Self::Missing
        } else {
            Self::NotRight
        }
    }
}

/// What somebody typed into a required field with an issue. This is empty for lists, because
/// nobody can choose anything wrong there.
fn required_text<'a>(dataset: &'a Dataset, issue: &Issue) -> &'a str {
    let of_person = |party: &'a Party, reachability: &'a Reachability| match (issue.mistake, party)
    {
        (Mistake::LastName, Party::Person(person)) => &person.last_name,
        (Mistake::Email, _) => &reachability.email,
        _ => "",
    };
    let found = match issue.place {
        Place::Dataset if issue.mistake == Mistake::Year => Some(dataset.year.as_str()),
        Place::Dataset => dataset.gravity.as_ref().map(|model| match issue.mistake {
            Mistake::ModelName => model.name.as_str(),
            Mistake::Degree => &model.degree,
            Mistake::ErrorHandling => &model.error_handling,
            Mistake::Radius => &model.radius,
            Mistake::SemimajorAxis => &model.ellipsoid.semimajor_axis,
            Mistake::EllipsoidValue
            | Mistake::SemiminorAxis
            | Mistake::Flattening
            | Mistake::InverseFlattening => &model.ellipsoid.value,
            Mistake::GravityConstant => &model.gravity_constant,
            _ => "",
        }),
        Place::Author(index) => {
            (dataset.authors.get(index)).map(|it| of_person(&it.party, &it.reachability))
        }
        Place::Contributor(index) => {
            (dataset.contributors.get(index)).map(|it| of_person(&it.party, &it.reachability))
        }
        Place::Coverage(index) => (dataset.coverages.get(index)).map(|it| match issue.mistake {
            Mistake::LatitudeMin => it.lat_min.as_str(),
            Mistake::LatitudeMax => &it.lat_max,
            Mistake::LongitudeMin => &it.lng_min,
            Mistake::LongitudeMax => &it.lng_max,
            Mistake::DateStart => &it.date_start,
            Mistake::DateEnd => &it.date_end,
            Mistake::TimeStart => &it.time_start,
            Mistake::TimeEnd => &it.time_end,
            _ => "",
        }),
        Place::RelatedWork(index) if issue.mistake == Mistake::RelatedIdentifier => dataset
            .related_works
            .get(index)
            .map(|it| it.identifier.as_str()),
        _ => None,
    };
    found.unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dataset::{Author, Funding, Person, RelatedWork};
    use crate::validation::{self, Rules};

    fn progress(area: Area, dataset: &Dataset) -> Progress {
        let issues = validation::issues(dataset, Rules::default());
        area.progress(dataset, &issues, |_| false)
    }

    #[test]
    fn sections_depend_on_the_form() {
        let ids = |parts: &[Part], model| {
            let areas = Area::shown(parts, model).into_iter();
            areas.map(Area::id).collect::<Vec<_>>().join(" ")
        };
        assert_eq!(
            ids(&[Part::Coverage, Part::Instruments], None),
            "resource authors contributors descriptions thesauri free-keywords dates coverage \
             instruments related funding rights"
        );
        assert_eq!(
            ids(&[Part::GravityModel], Some(ModelType::Simulated)),
            "resource authors model characteristics sources contributors descriptions thesauri \
             free-keywords dates related funding rights"
        );
        assert!(ids(&[Part::GravityModel], Some(ModelType::Static)).contains(" model-details "));
        assert!(!ids(&[Part::GravityModel], None).contains("model-details"));
    }

    #[test]
    fn an_empty_form() {
        let dataset = Dataset {
            gravity: Some(Default::default()),
            ..Dataset::default()
        };
        let areas = Area::shown(&Part::ALL, None);
        let with = |expected: Progress| -> Vec<_> {
            let areas = areas.iter().copied();
            areas
                .filter(|area| progress(*area, &dataset) == expected)
                .map(Area::id)
                .collect()
        };
        assert_eq!(
            with(Progress::Open),
            [
                "resource",
                "authors",
                "model",
                "characteristics",
                "descriptions",
                "rights"
            ]
        );
        assert_eq!(with(Progress::Unused).len(), areas.len() - 6);
    }

    #[test]
    fn entries_without_content_do_not_count() {
        let mut dataset = Dataset::default();
        dataset.funding.push(Funding::default());
        dataset.related_works.push(RelatedWork::default());
        dataset.coverages.push(crate::coverage::Coverage {
            timezone: "+01:00".into(),
            zone: "Europe/Berlin".into(),
            ..Default::default()
        });
        for area in [Area::Funding, Area::RelatedWork, Area::Coverage] {
            assert_eq!(progress(area, &dataset), Progress::Unused, "{area:?}");
        }
        dataset.funding[0].award_number = "42".into();
        assert_eq!(progress(Area::Funding, &dataset), Progress::Open);
        dataset.funding[0].funder = "DFG".into();
        assert_eq!(progress(Area::Funding, &dataset), Progress::Complete);
        dataset.funding[0].award_uri = "no address".into();
        assert_eq!(progress(Area::Funding, &dataset), Progress::Wrong);
    }

    #[test]
    fn missing_is_not_the_same_as_wrong() {
        let mut dataset = Dataset::default();
        dataset.authors.push(Author {
            party: Party::Person(Person::default()),
            is_contact: true,
            ..Author::from(Contributor::new(Party::Person(Person::default())))
        });
        assert_eq!(progress(Area::Authors, &dataset), Progress::Open);
        dataset.authors[0].reachability.email = "wrong".into();
        assert_eq!(progress(Area::Authors, &dataset), Progress::Wrong);
        dataset.authors[0].reachability.email = "erika@example.org".into();
        assert_eq!(progress(Area::Authors, &dataset), Progress::Open);
        if let Party::Person(person) = &mut dataset.authors[0].party {
            person.last_name = "Muster".into();
        }
        assert_eq!(progress(Area::Authors, &dataset), Progress::Complete);
    }

    #[test]
    fn nobody_is_wrong_while_typing() {
        let mut dataset = Dataset {
            year: "20".into(),
            ..Dataset::default()
        };
        let while_typing = |dataset: &Dataset, field: Mistake| {
            let issues = validation::issues(dataset, Rules::default());
            Area::Resource.progress(dataset, &issues, |issue| issue.mistake == field)
        };
        assert_eq!(progress(Area::Resource, &dataset), Progress::Wrong);
        assert_eq!(while_typing(&dataset, Mistake::Year), Progress::Open);
        assert_eq!(while_typing(&dataset, Mistake::Version), Progress::Wrong);

        dataset.date_created = "2026-13".into();
        let issues = validation::issues(&dataset, Rules::default());
        let dates = |is_busy: bool| Area::Dates.progress(&dataset, &issues, |_| is_busy);
        assert_eq!(dates(false), Progress::Wrong);
        assert_eq!(dates(true), Progress::Complete);
    }
}
