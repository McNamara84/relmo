//! What a dataset needs before it can be submitted. Saving a draft checks nothing.

use serde::{Deserialize, Serialize};

use crate::coverage::{self, Coverage};
use crate::dataset::{
    Author, Contributor, Dataset, Funding, Institution, Party, Person, Reachability, RelatedWork,
};
use crate::gravity::{
    self, DataSource, Ellipsoid, EllipsoidParameter, Errors, GravityModel, ModelType, SourceDetail,
    SourceType, is_positive,
};
use crate::identifier::bare_doi;
use crate::orcid::{self, OrcidError};
use crate::vocabulary::{DescriptionType, Role, TitleType};
use crate::{ror, text};

/// The DOIs of GFZ Data Services start with this.
const DOI_PREFIX: &str = "10.5880/";

/// What the instance shows and allows. Fields that are not shown cannot be required.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    /// Whether the DOI has to belong to GFZ Data Services.
    pub own_doi: bool,
    pub license: bool,
    /// Whether a contributing institution can be the only contact.
    pub institutions_as_contact: bool,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            own_doi: true,
            license: true,
            institutions_as_contact: true,
        }
    }
}

/// Something that prevents the submission.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Issue {
    pub place: Place,
    pub mistake: Mistake,
}

/// The part of the dataset with the mistake. The numbers are positions in the lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Place {
    Dataset,
    Author(usize),
    /// Something that the model was calculated from.
    DataSource(usize),
    Contributor(usize),
    Coverage(usize),
    RelatedWork(usize),
    Funding(usize),
}

macro_rules! mistakes {
    ($($(#[$meta:meta])* $name:ident => $key:literal,)*) => {
        /// A field that is missing or wrong.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "camelCase")]
        pub enum Mistake {
            $($(#[$meta])* $name,)*
        }

        impl Mistake {
            pub const ALL: &[Self] = &[$(Self::$name,)*];

            /// Key of the message in the language files. Nearly all come from ELMO.
            pub fn message_key(self) -> &'static str {
                match self {
                    $(Self::$name => $key,)*
                }
            }
        }
    };
}

mistakes! {
    Doi => "resourceInfo.invalidSubmissionDoi",
    /// A DOI that does not belong to GFZ Data Services.
    DoiPrefix => "resourceInfo.externalDoiBlocked",
    Year => "resourceInfo.publicationYearInvalid",
    ResourceType => "general.pleaseChoose",
    Version => "resourceInfo.versionInvalid",
    Language => "general.pleaseChoose",
    MainTitle => "resourceInfo.resourceTitleInvalid",
    License => "general.pleaseChoose",
    AuthorMissing => "authors.validationError",
    ContactMissing => "contactPersons.contactPersonError",
    LastName => "general.lastNameInvalid",
    FirstName => "general.firstNameInvalid",
    OrcidFormat => "general.orcidInvalid",
    OrcidChecksum => "general.orcidChecksumInvalid",
    InstitutionName => "authors.InstitutionsNameInvalid",
    InstitutionRor => "relmo.institution.rorInvalid",
    Roles => "general.pleaseChoose",
    ModelType => "general.pleaseChoose",
    Representation => "general.pleaseChoose",
    FileFormat => "general.pleaseChoose",
    ModelName => "relmo.gravity.nameInvalid",
    LayerApproach => "general.pleaseChoose",
    ModellingDomain => "general.pleaseChoose",
    Density => "general.pleaseChoose",
    CrustDensity => "general.pleaseChoose",
    MantleDensity => "general.pleaseChoose",
    TemporalStart => "dates.dateInvalid",
    TemporalEnd => "dates.dateInvalid",
    TemporalEndBeforeStart => "coverage.endDateError",
    Resolution => "relmo.gravity.resolutionInvalid",
    TideSystem => "technical.tideSystemInvalid",
    Degree => "technical.degreeInvalid",
    Errors => "technical.errorsInvalid",
    ErrorHandling => "relmo.gravity.errorHandlingInvalid",
    Radius => "relmo.gravity.numberInvalid",
    SemimajorAxis => "relmo.gravity.numberInvalid",
    EllipsoidParameter => "technical.secondVariableInvalid",
    EllipsoidValue => "relmo.gravity.numberInvalid",
    SemiminorAxis => "relmo.gravity.semiminorAxisInvalid",
    Flattening => "relmo.gravity.flatteningInvalid",
    InverseFlattening => "relmo.gravity.inverseFlatteningInvalid",
    GravityConstant => "relmo.gravity.numberInvalid",
    /// The terrain is only a source of topographic models.
    SourceTerrain => "relmo.gravity.terrainInvalid",
    SourceSatellites => "relmo.gravity.satellitesInvalid",
    SourceDetail => "general.pleaseChoose",
    CompensationDepth => "relmo.gravity.numberInvalid",
    SourceModelName => "dataSources.modelNameInvalid",
    /// Only the browser finds this one, like [`Self::RelatedIdentifier`] in a wrong format.
    SourceIdentifier => "dataSources.identifierInvalid",
    SourceIdentifierType => "general.pleaseChoose",
    Email => "contactPersons.emailInvalid",
    Website => "contactPersons.websiteInvalid",
    Abstract => "descriptions.abstractInvalid",
    DateCreated => "dates.dateInvalid",
    EmbargoUntil => "dates.dateInvalid",
    EmbargoBeforeCreated => "dates.embargoDateError",
    LatitudeMin => "coverage.latitudeInvalid",
    LatitudeMax => "coverage.latitudeInvalid",
    LongitudeMin => "coverage.longitudeInvalid",
    LongitudeMax => "coverage.longitudeInvalid",
    /// The southern edge lies north of the northern one. West may be greater than east, if
    /// the rectangle crosses the date line.
    LatitudeOrder => "relmo.coverage.latitudeOrder",
    DateStart => "coverage.dateTimeInvalid",
    DateEnd => "coverage.dateTimeInvalid",
    TimeStart => "relmo.coverage.timeInvalid",
    TimeEnd => "relmo.coverage.timeInvalid",
    Timezone => "coverage.timezoneInvalid",
    EndDateBeforeStart => "coverage.endDateError",
    EndTimeBeforeStart => "coverage.endTimeError",
    Relation => "general.pleaseChoose",
    RelatedIdentifier => "relatedWork.identifierInvalid",
    RelatedIdentifierType => "general.pleaseChoose",
    Funder => "funding.funderInvalid",
    AwardUri => "funding.awardURIInvalid",
}

/// Everything that is wrong or missing, in the order of the form.
pub fn issues(dataset: &Dataset, rules: Rules) -> Vec<Issue> {
    let mut issues = Vec::new();
    let mut add = |place: Place, mistakes: Vec<Mistake>| {
        issues.extend((mistakes.into_iter()).map(|mistake| Issue { place, mistake }));
    };

    add(Place::Dataset, resource(dataset, rules));
    for (index, author) in dataset.authors.iter().enumerate() {
        add(Place::Author(index), author.mistakes());
    }
    add(Place::Dataset, people(dataset, rules));
    if let Some(model) = &dataset.gravity {
        add(Place::Dataset, model.mistakes());
        for (index, source) in model.sources.iter().enumerate() {
            add(Place::DataSource(index), source.mistakes(model.kind));
        }
    }
    for (index, contributor) in dataset.contributors.iter().enumerate() {
        add(Place::Contributor(index), contributor.mistakes());
    }
    add(Place::Dataset, texts_and_dates(dataset));
    for (index, coverage) in dataset.coverages.iter().enumerate() {
        add(Place::Coverage(index), coverage.mistakes());
    }
    for (index, work) in dataset.related_works.iter().enumerate() {
        add(Place::RelatedWork(index), work.mistakes());
    }
    for (index, funding) in dataset.funding.iter().enumerate() {
        add(Place::Funding(index), funding.mistakes());
    }
    issues
}

/// Collects the mistakes whose condition is true.
fn found<const N: usize>(checks: [(bool, Mistake); N]) -> Vec<Mistake> {
    (checks.into_iter())
        .filter_map(|(is_wrong, mistake)| is_wrong.then_some(mistake))
        .collect()
}

fn resource(dataset: &Dataset, rules: Rules) -> Vec<Mistake> {
    let doi = dataset.doi.trim();
    let year = dataset.year.trim();
    let version = dataset.version.trim();
    let has_doi_format = doi.is_empty() || is_doi(doi);
    let has_main_title = (dataset.titles.iter())
        .any(|title| title.kind == TitleType::MainTitle && !title.text.trim().is_empty());
    found([
        (!has_doi_format, Mistake::Doi),
        (
            rules.own_doi && has_doi_format && !doi.is_empty() && !doi.starts_with(DOI_PREFIX),
            Mistake::DoiPrefix,
        ),
        (
            digits(year, 4).is_none_or(|year| !(1901..=2155).contains(&year)),
            Mistake::Year,
        ),
        (dataset.resource_type.is_none(), Mistake::ResourceType),
        (
            !version.is_empty() && !is_version(version),
            Mistake::Version,
        ),
        (dataset.language.trim().is_empty(), Mistake::Language),
        (!has_main_title, Mistake::MainTitle),
        (rules.license && dataset.license.is_none(), Mistake::License),
    ])
}

fn people(dataset: &Dataset, rules: Rules) -> Vec<Mistake> {
    let has_contact = dataset.authors.iter().any(|author| author.is_contact)
        || (dataset.contributors.iter()).any(|contributor| {
            contributor.is_contact()
                && (contributor.party.is_person() || rules.institutions_as_contact)
        });
    found([
        (dataset.authors.is_empty(), Mistake::AuthorMissing),
        (!has_contact, Mistake::ContactMissing),
    ])
}

fn texts_and_dates(dataset: &Dataset) -> Vec<Mistake> {
    let has_abstract = (dataset.descriptions.iter())
        .any(|entry| entry.kind == DescriptionType::Abstract && !entry.text.trim().is_empty());
    let created = Moment::date(&dataset.date_created);
    let embargo = Moment::date(&dataset.embargo_until);
    found([
        (!has_abstract, Mistake::Abstract),
        (created == Moment::Wrong, Mistake::DateCreated),
        (embargo == Moment::Wrong, Mistake::EmbargoUntil),
        (embargo.is_before(&created), Mistake::EmbargoBeforeCreated),
    ])
}

impl Author {
    pub fn mistakes(&self) -> Vec<Mistake> {
        let mut mistakes = match &self.party {
            Party::Person(person) => person_mistakes(person),
            Party::Institution(institution) => institution_mistakes(institution),
        };
        if self.party.is_person() && self.is_contact {
            mistakes.extend(self.reachability.mistakes());
        }
        mistakes
    }
}

impl Contributor {
    /// An entry without any content does no harm, because it is not saved.
    pub fn mistakes(&self) -> Vec<Mistake> {
        if self.is_empty() {
            return Vec::new();
        }
        let mut mistakes = match &self.party {
            Party::Person(person) => person_mistakes(person),
            Party::Institution(institution) => institution_mistakes(institution),
        };
        if self.roles.is_empty() {
            mistakes.push(Mistake::Roles);
        }
        if self.roles.contains(&Role::ContactPerson) {
            mistakes.extend(self.reachability.mistakes());
        }
        mistakes
    }
}

fn institution_mistakes(institution: &Institution) -> Vec<Mistake> {
    let ror = institution.ror.trim();
    let is_wrong = !ror.is_empty() && !ror::is_valid(ror);
    found([
        (institution.name.trim().is_empty(), Mistake::InstitutionName),
        (is_wrong, Mistake::InstitutionRor),
    ])
}

fn person_mistakes(person: &Person) -> Vec<Mistake> {
    let last_name = person.last_name.trim();
    let orcid = person.orcid.trim();
    let error = if orcid.is_empty() {
        None
    } else {
        orcid::validate(orcid).err()
    };
    found([
        (
            last_name.is_empty() || !text::is_person_name(last_name),
            Mistake::LastName,
        ),
        (
            !text::is_person_name(&person.first_name),
            Mistake::FirstName,
        ),
        (error == Some(OrcidError::Format), Mistake::OrcidFormat),
        (error == Some(OrcidError::Checksum), Mistake::OrcidChecksum),
    ])
}

impl Reachability {
    fn mistakes(&self) -> Vec<Mistake> {
        let website = self.website.trim();
        found([
            (!text::is_email(self.email.trim()), Mistake::Email),
            (
                !website.is_empty() && !text::is_website(website),
                Mistake::Website,
            ),
        ])
    }
}

impl Coverage {
    pub fn mistakes(&self) -> Vec<Mistake> {
        let mut mistakes = self.place_mistakes();
        mistakes.extend(self.period_mistakes());
        mistakes
    }

    /// Two minimum values make a point, all four values a rectangle.
    fn place_mistakes(&self) -> Vec<Mistake> {
        let is_filled = |value: &str| !value.trim().is_empty();
        let has_max = is_filled(&self.lat_max) || is_filled(&self.lng_max);
        let has_any = has_max || is_filled(&self.lat_min) || is_filled(&self.lng_min);
        let is_wrong = |value: &str, is_required: bool, parse: fn(&str) -> Option<f64>| {
            (is_required || is_filled(value)) && parse(value).is_none()
        };
        let (latitude, longitude) = (coverage::parse_latitude, coverage::parse_longitude);
        found([
            (
                is_wrong(&self.lat_min, has_any, latitude),
                Mistake::LatitudeMin,
            ),
            (
                is_wrong(&self.lng_min, has_any, longitude),
                Mistake::LongitudeMin,
            ),
            (
                is_wrong(&self.lat_max, has_max, latitude),
                Mistake::LatitudeMax,
            ),
            (
                is_wrong(&self.lng_max, has_max, longitude),
                Mistake::LongitudeMax,
            ),
            (
                latitude(&self.lat_min) > latitude(&self.lat_max)
                    && has_max
                    && is_filled(&self.lat_max),
                Mistake::LatitudeOrder,
            ),
        ])
    }

    /// Dates may stand alone, but a time needs everything else.
    fn period_mistakes(&self) -> Vec<Mistake> {
        let (date_start, date_end) = (Moment::date(&self.date_start), Moment::date(&self.date_end));
        let (time_start, time_end) = (Moment::time(&self.time_start), Moment::time(&self.time_end));
        let has_time = time_start != Moment::Missing || time_end != Moment::Missing;
        let is_wrong =
            |moment: &Moment| *moment == Moment::Wrong || (has_time && *moment == Moment::Missing);
        found([
            (is_wrong(&date_start), Mistake::DateStart),
            (is_wrong(&time_start), Mistake::TimeStart),
            (is_wrong(&date_end), Mistake::DateEnd),
            (is_wrong(&time_end), Mistake::TimeEnd),
            (
                has_time
                    && !(is_offset(self.timezone.trim())
                        && (self.timezone_end.is_empty() || is_offset(self.timezone_end.trim()))),
                Mistake::Timezone,
            ),
            (date_end.is_before(&date_start), Mistake::EndDateBeforeStart),
            (
                date_end == date_start && time_end.is_before(&time_start),
                Mistake::EndTimeBeforeStart,
            ),
        ])
    }
}

impl RelatedWork {
    pub fn mistakes(&self) -> Vec<Mistake> {
        if *self == Self::default() {
            return Vec::new();
        }
        found([
            (self.relation.is_none(), Mistake::Relation),
            (
                self.identifier.trim().is_empty(),
                Mistake::RelatedIdentifier,
            ),
            (
                self.identifier_type.is_none(),
                Mistake::RelatedIdentifierType,
            ),
        ])
    }
}

impl GravityModel {
    /// The longest text about the errors.
    pub const LONGEST_ERROR_HANDLING: usize = 512;

    /// Without the sources, which have mistakes of their own.
    pub fn mistakes(&self) -> Vec<Mistake> {
        let name = self.name.trim();
        let mut mistakes = found([
            (self.kind.is_none(), Mistake::ModelType),
            (self.representation.is_none(), Mistake::Representation),
            (self.file_format.is_none(), Mistake::FileFormat),
            (
                name.is_empty() || name.contains(char::is_whitespace),
                Mistake::ModelName,
            ),
        ]);
        match self.kind {
            Some(ModelType::Temporal) => mistakes.extend(self.temporal_mistakes()),
            Some(ModelType::Topographic) => mistakes.extend(self.topography_mistakes()),
            _ => {}
        }
        mistakes.extend(self.property_mistakes());
        mistakes
    }

    fn temporal_mistakes(&self) -> Vec<Mistake> {
        let start = Moment::date(&self.temporal.start);
        let end = Moment::date(&self.temporal.end);
        let resolution = self.temporal.resolution.trim();
        found([
            (start == Moment::Wrong, Mistake::TemporalStart),
            (end == Moment::Wrong, Mistake::TemporalEnd),
            (end.is_before(&start), Mistake::TemporalEndBeforeStart),
            (
                !resolution.is_empty() && !(is_count(resolution) && is_positive(resolution)),
                Mistake::Resolution,
            ),
        ])
    }

    fn topography_mistakes(&self) -> Vec<Mistake> {
        let topography = &self.topography;
        // ICGEM needs the type to every detail.
        let is_incomplete = |domain: &str| {
            let mut densities = topography.densities().into_iter();
            densities.any(|(name, density)| {
                name == domain && density.kind.is_none() && !density.details.trim().is_empty()
            })
        };
        found([
            (topography.layers.is_none(), Mistake::LayerApproach),
            (topography.domain.is_none(), Mistake::ModellingDomain),
            (is_incomplete("Whole"), Mistake::Density),
            (is_incomplete("Crust"), Mistake::CrustDensity),
            (is_incomplete("Mantle"), Mistake::MantleDensity),
        ])
    }

    fn property_mistakes(&self) -> Vec<Mistake> {
        let error_handling = self.error_handling.trim();
        let ellipsoid = &self.ellipsoid;
        let is_ellipsoidal = self.is_ellipsoidal();
        let mut mistakes = found([
            (self.tide_system.is_none(), Mistake::TideSystem),
            (!is_count(self.degree.trim()), Mistake::Degree),
            (self.errors.is_none(), Mistake::Errors),
            (
                self.errors == Some(Errors::Calibrated)
                    && (error_handling.is_empty()
                        || error_handling.chars().count() > Self::LONGEST_ERROR_HANDLING),
                Mistake::ErrorHandling,
            ),
            (
                !is_ellipsoidal && !is_positive(&self.radius),
                Mistake::Radius,
            ),
            (
                is_ellipsoidal && !is_positive(&ellipsoid.semimajor_axis),
                Mistake::SemimajorAxis,
            ),
            (
                is_ellipsoidal && ellipsoid.parameter.is_none(),
                Mistake::EllipsoidParameter,
            ),
            (
                !is_positive(&self.gravity_constant),
                Mistake::GravityConstant,
            ),
        ]);
        if is_ellipsoidal {
            mistakes.extend(ellipsoid.mistake_in_value());
        }
        mistakes
    }
}

impl Ellipsoid {
    /// What the second value can be depends on what it stands for.
    fn mistake_in_value(&self) -> Option<Mistake> {
        let Some(value) = gravity::value(&self.value) else {
            return Some(Mistake::EllipsoidValue);
        };
        match self.parameter {
            Some(EllipsoidParameter::Flattening) => {
                (!(0.0..1.0).contains(&value)).then_some(Mistake::Flattening)
            }
            Some(EllipsoidParameter::InverseFlattening) => {
                (!(value > 1.0 && value.is_finite())).then_some(Mistake::InverseFlattening)
            }
            _ if !is_positive(&self.value) => Some(Mistake::EllipsoidValue),
            Some(EllipsoidParameter::SemiminorAxis) => gravity::value(&self.semimajor_axis)
                .is_some_and(|semimajor_axis| value > semimajor_axis)
                .then_some(Mistake::SemiminorAxis),
            None => None,
        }
    }
}

impl DataSource {
    /// `of_model` is the type of the model that was calculated from this source.
    pub fn mistakes(&self, of_model: Option<ModelType>) -> Vec<Mistake> {
        let is_satellite = self.kind == SourceType::Satellite;
        let is_model = self.kind == SourceType::Model;
        let has_detail = (self.detail).is_some_and(|detail| self.kind.details().contains(&detail));
        let depth = self.compensation_depth.trim();
        found([
            (
                self.kind == SourceType::Terrain
                    && of_model.is_some_and(|kind| kind != ModelType::Topographic),
                Mistake::SourceTerrain,
            ),
            (
                // A source that nobody has touched is not in the files at all.
                is_satellite && self.satellites.is_empty() && *self != Self::default(),
                Mistake::SourceSatellites,
            ),
            (!is_satellite && !has_detail, Mistake::SourceDetail),
            (
                self.detail == Some(SourceDetail::Isostasy)
                    && !depth.is_empty()
                    && !is_positive(depth),
                Mistake::CompensationDepth,
            ),
            (
                is_model && self.model_name.trim().is_empty(),
                Mistake::SourceModelName,
            ),
            (
                is_model && !self.identifier.trim().is_empty() && self.identifier_type.is_none(),
                Mistake::SourceIdentifierType,
            ),
        ])
    }
}

impl Funding {
    pub fn mistakes(&self) -> Vec<Mistake> {
        let has_award = [&self.award_number, &self.award_title, &self.award_uri]
            .iter()
            .any(|value| !value.trim().is_empty());
        let award_uri = self.award_uri.trim();
        found([
            (has_award && self.funder.trim().is_empty(), Mistake::Funder),
            (
                !(award_uri.is_empty()
                    || text::is_website(award_uri)
                    || bare_doi(award_uri).is_some()),
                Mistake::AwardUri,
            ),
        ])
    }
}

/// A date or a time as numbers, the largest unit first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Moment {
    Missing,
    Wrong,
    Known([u32; 3]),
}

/// `YYYY-MM-DD`
fn day(value: &str) -> Option<[u32; 3]> {
    let mut parts = value.splitn(3, '-');
    let year = digits(parts.next()?, 4)?;
    let month = digits(parts.next()?, 2)?;
    let day = digits(parts.next()?, 2)?;
    let is_leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        2 if is_leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => return None,
    };
    (year > 0 && (1..=days).contains(&day)).then_some([year, month, day])
}

/// Whether a date field can show this.
pub(crate) fn is_day(value: &str) -> bool {
    day(value).is_some()
}

/// Whether a time field can show this.
pub(crate) fn is_time(value: &str) -> bool {
    matches!(Moment::time(value), Moment::Known(_))
}

impl Moment {
    /// A day between 1900 and 2100.
    fn date(value: &str) -> Self {
        Self::parse(value, |value| {
            day(value).filter(|[year, ..]| (1900..=2100).contains(year))
        })
    }

    /// `HH:MM` or `HH:MM:SS`
    fn time(value: &str) -> Self {
        Self::parse(value, |value| {
            let mut parts = value.splitn(3, ':');
            let hours = digits(parts.next()?, 2)?;
            let minutes = digits(parts.next()?, 2)?;
            let seconds = parts.next().map_or(Some(0), |part| digits(part, 2))?;
            (hours < 24 && minutes < 60 && seconds < 60).then_some([hours, minutes, seconds])
        })
    }

    fn parse(value: &str, parse: impl FnOnce(&str) -> Option<[u32; 3]>) -> Self {
        let value = value.trim();
        if value.is_empty() {
            return Self::Missing;
        }
        parse(value).map_or(Self::Wrong, Self::Known)
    }

    fn is_before(&self, other: &Self) -> bool {
        matches!((self, other), (Self::Known(one), Self::Known(two)) if one < two)
    }
}

/// A whole number without a sign.
fn is_count(value: &str) -> bool {
    !value.is_empty() && value.len() < 10 && value.bytes().all(|byte| byte.is_ascii_digit())
}

/// A number with exactly this many digits.
fn digits(value: &str, length: usize) -> Option<u32> {
    let is_number = value.len() == length && value.bytes().all(|byte| byte.is_ascii_digit());
    is_number.then(|| value.parse().ok()).flatten()
}

/// `10.` with four to nine digits, a slash and any text without spaces.
pub fn is_doi(value: &str) -> bool {
    let parts = (value.strip_prefix("10.")).and_then(|value| value.split_once('/'));
    parts.is_some_and(|(prefix, suffix)| {
        (4..=9).contains(&prefix.len())
            && prefix.bytes().all(|byte| byte.is_ascii_digit())
            && !suffix.is_empty()
            && !suffix.contains(char::is_whitespace)
    })
}

/// `major.minor`
fn is_version(value: &str) -> bool {
    let is_number = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    (value.split_once('.')).is_some_and(|(major, minor)| is_number(major) && is_number(minor))
}

/// The version of a new edition of a published dataset: the next major version.
///
/// `None` if the published version does not have the form `major.minor`.
pub fn next_version(published: &str) -> Option<String> {
    let published = published.trim();
    if published.is_empty() {
        return Some("1.0".to_owned());
    }
    let (major, _) = published
        .split_once('.')
        .filter(|_| is_version(published))?;
    let next = major.parse::<u32>().ok()?.checked_add(1)?;
    Some(format!("{next}.0"))
}

/// An offset from UTC such as `+01:00`.
fn is_offset(value: &str) -> bool {
    let time = value.strip_prefix(['+', '-']).unwrap_or_default();
    time.len() == "HH:MM".len() && matches!(Moment::time(time), Moment::Known(_))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dataset::{Description, License, Title};
    use crate::vocabulary::{IdentifierType, RelationType, ResourceType};

    fn person(last_name: &str, first_name: &str) -> Party {
        Party::Person(Person {
            last_name: last_name.into(),
            first_name: first_name.into(),
            ..Person::default()
        })
    }

    fn institution(name: &str, ror: &str) -> Party {
        Party::Institution(Institution {
            name: name.into(),
            ror: ror.into(),
        })
    }

    fn contributor(party: Party, roles: &[Role]) -> Contributor {
        Contributor {
            party,
            affiliations: Vec::new(),
            roles: roles.to_vec(),
            reachability: Reachability::default(),
        }
    }

    /// Everything that is required and nothing else.
    fn complete() -> Dataset {
        let mut author = Author::new(person("Muster", ""));
        author.is_contact = true;
        author.reachability.email = "erika@gfz.de".into();
        Dataset {
            year: "2026".into(),
            resource_type: Some(ResourceType::Dataset),
            language: "en".into(),
            titles: vec![Title {
                kind: TitleType::MainTitle,
                text: "Seismic data".into(),
            }],
            license: Some(License::default()),
            authors: vec![author],
            descriptions: vec![Description {
                kind: DescriptionType::Abstract,
                text: "What it is about".into(),
            }],
            ..Dataset::default()
        }
    }

    fn mistakes(dataset: &Dataset) -> Vec<Mistake> {
        let issues = issues(dataset, Rules::default()).into_iter();
        issues.map(|issue| issue.mistake).collect()
    }

    fn mistakes_after(change: impl FnOnce(&mut Dataset)) -> Vec<Mistake> {
        let mut dataset = complete();
        change(&mut dataset);
        mistakes(&dataset)
    }

    #[test]
    fn required_fields() {
        assert_eq!(mistakes(&complete()), []);
        assert_eq!(
            mistakes(&Dataset::default()),
            [
                Mistake::Year,
                Mistake::ResourceType,
                Mistake::Language,
                Mistake::MainTitle,
                Mistake::License,
                Mistake::AuthorMissing,
                Mistake::ContactMissing,
                Mistake::Abstract,
            ]
        );
        let without_license = Dataset {
            license: None,
            ..complete()
        };
        let rules = Rules {
            license: false,
            ..Rules::default()
        };
        assert_eq!(issues(&without_license, rules), []);
    }

    /// Everything that a static model needs.
    fn model() -> GravityModel {
        use crate::gravity::{FileFormat, Representation, TideSystem};
        GravityModel {
            kind: Some(ModelType::Static),
            representation: Some(Representation::Spherical),
            file_format: Some(FileFormat::Icgem1),
            name: "GOCO06s".into(),
            tide_system: Some(TideSystem::ZeroTide),
            degree: "300".into(),
            errors: Some(Errors::Formal),
            radius: "6378136.3".into(),
            gravity_constant: "0.3986004415E+15".into(),
            ..GravityModel::default()
        }
    }

    fn model_after(change: impl FnOnce(&mut GravityModel)) -> Vec<Mistake> {
        let mut model = model();
        change(&mut model);
        mistakes_after(|dataset| dataset.gravity = Some(model))
    }

    #[test]
    fn models_need_their_characteristics() {
        assert_eq!(model_after(|_| {}), []);
        assert_eq!(
            model_after(|model| *model = GravityModel::default()),
            [
                Mistake::ModelType,
                Mistake::Representation,
                Mistake::FileFormat,
                Mistake::ModelName,
                Mistake::TideSystem,
                Mistake::Degree,
                Mistake::Errors,
                Mistake::Radius,
                Mistake::GravityConstant,
            ]
        );
        let name = model_after(|model| model.name = "GOCO 06s".into());
        assert_eq!(name, [Mistake::ModelName]);
        for degree in ["-1", "2.5", "many"] {
            let degree = model_after(|model| model.degree = degree.into());
            assert_eq!(degree, [Mistake::Degree]);
        }
        let ellipsoidal = model_after(|model| {
            model.representation = Some(crate::gravity::Representation::Ellipsoidal);
            model.radius.clear();
        });
        let expected = [
            Mistake::SemimajorAxis,
            Mistake::EllipsoidParameter,
            Mistake::EllipsoidValue,
        ];
        assert_eq!(ellipsoidal, expected);
    }

    #[test]
    fn numbers_of_a_model_are_possible() {
        for number in ["0", "0.000", "0E+15", "-6378136.3", "1e999", ""] {
            let found = model_after(|model| model.radius = number.into());
            assert_eq!(found, [Mistake::Radius], "{number}");
            let found = model_after(|model| model.gravity_constant = number.into());
            assert_eq!(found, [Mistake::GravityConstant], "{number}");
        }

        use EllipsoidParameter::{Flattening, InverseFlattening, SemiminorAxis};
        let axis = "6378137.0";
        for (axis, parameter, value, expected) in [
            (axis, SemiminorAxis, "6356752.3142", None),
            (axis, SemiminorAxis, "6378137", None),
            (
                axis,
                SemiminorAxis,
                "6378137.1",
                Some(Mistake::SemiminorAxis),
            ),
            (axis, SemiminorAxis, "0", Some(Mistake::EllipsoidValue)),
            (axis, SemiminorAxis, "b", Some(Mistake::EllipsoidValue)),
            (axis, Flattening, "3.35281066474D-03", None),
            (axis, Flattening, "0", None),
            (axis, Flattening, "1", Some(Mistake::Flattening)),
            (axis, Flattening, "5", Some(Mistake::Flattening)),
            (axis, InverseFlattening, "298.257223563", None),
            (
                axis,
                InverseFlattening,
                "0",
                Some(Mistake::InverseFlattening),
            ),
            (
                axis,
                InverseFlattening,
                "1",
                Some(Mistake::InverseFlattening),
            ),
            (
                "0",
                InverseFlattening,
                "298.25",
                Some(Mistake::SemimajorAxis),
            ),
        ] {
            let found = model_after(|model| {
                model.representation = Some(crate::gravity::Representation::Ellipsoidal);
                model.ellipsoid.semimajor_axis = axis.into();
                model.ellipsoid.parameter = Some(parameter);
                model.ellipsoid.value = value.into();
            });
            assert_eq!(
                found,
                Vec::from_iter(expected),
                "{axis}, {parameter:?} {value}"
            );
        }
    }

    #[test]
    fn errors_are_explained_when_they_were_calibrated() {
        for (text, expected) in [
            (String::new(), vec![Mistake::ErrorHandling]),
            ("ä".repeat(512), vec![]),
            ("ä".repeat(513), vec![Mistake::ErrorHandling]),
        ] {
            let found = model_after(|model| {
                model.errors = Some(Errors::Calibrated);
                model.error_handling = text;
            });
            assert_eq!(found, expected);
        }
    }

    #[test]
    fn types_of_models_have_their_own_fields() {
        let temporal = model_after(|model| {
            model.kind = Some(ModelType::Temporal);
            model.temporal.start = "2020-02-01".into();
            model.temporal.end = "2020-01-31".into();
            model.temporal.resolution = "a month".into();
        });
        let expected = [Mistake::TemporalEndBeforeStart, Mistake::Resolution];
        assert_eq!(temporal, expected);
        for (days, expected) in [
            ("0", vec![Mistake::Resolution]),
            ("30", vec![]),
            ("", vec![]),
        ] {
            let found = model_after(|model| {
                model.kind = Some(ModelType::Temporal);
                model.temporal.resolution = days.into();
            });
            assert_eq!(found, expected, "{days}");
        }

        let topographic = |is_separate| {
            model_after(|model| {
                model.kind = Some(ModelType::Topographic);
                model.topography.is_separate = is_separate;
                model.topography.density.details = "2670".into();
                model.topography.crust.details = "2900".into();
            })
        };
        let missing = [Mistake::LayerApproach, Mistake::ModellingDomain];
        let with = |mistake| [&missing[..], &[mistake]].concat();
        assert_eq!(topographic(false), with(Mistake::Density));
        assert_eq!(topographic(true), with(Mistake::CrustDensity));
    }

    #[test]
    fn sources_of_a_model() {
        let source = |kind| DataSource {
            kind,
            ..DataSource::default()
        };
        let of_model = DataSource {
            detail: Some(SourceDetail::GlobalModel),
            identifier: "10.5880/icgem.2018.003".into(),
            ..source(SourceType::Model)
        };
        let isostasy = DataSource {
            detail: Some(SourceDetail::Isostasy),
            compensation_depth: "deep".into(),
            ..source(SourceType::Terrain)
        };
        let shallow = DataSource {
            compensation_depth: "0".into(),
            ..isostasy.clone()
        };
        let nameless = DataSource {
            description: "GPS tracking".into(),
            ..source(SourceType::Satellite)
        };
        let found: Vec<_> = [
            source(SourceType::Satellite),
            nameless,
            source(SourceType::Ground),
            of_model,
            isostasy.clone(),
            shallow,
        ]
        .iter()
        .map(|source| source.mistakes(Some(ModelType::Topographic)))
        .collect();
        let expected = [
            vec![],
            vec![Mistake::SourceSatellites],
            vec![Mistake::SourceDetail],
            vec![Mistake::SourceModelName, Mistake::SourceIdentifierType],
            vec![Mistake::CompensationDepth],
            vec![Mistake::CompensationDepth],
        ];
        assert_eq!(found, expected);

        // The type of the model may still be missing.
        let terrain = DataSource {
            compensation_depth: String::new(),
            ..isostasy
        };
        assert_eq!(terrain.mistakes(None), []);
        let of_static = terrain.mistakes(Some(ModelType::Static));
        assert_eq!(of_static, [Mistake::SourceTerrain]);

        let mut dataset = complete();
        let mut model = model();
        model.sources = vec![DataSource::default(), source(SourceType::Altimetry)];
        dataset.gravity = Some(model);
        let issues = issues(&dataset, Rules::default());
        assert_eq!(issues[0].place, Place::DataSource(1));
    }

    #[test]
    fn numbers_of_the_dataset() {
        for (doi, expected) in [
            ("10.5880/GFZ.2026.001", vec![]),
            ("10.1594/PANGAEA.1", vec![Mistake::DoiPrefix]),
            ("10.5880/", vec![Mistake::Doi]),
            ("10.588/x", vec![Mistake::Doi]),
            ("https://doi.org/10.5880/x", vec![Mistake::Doi]),
        ] {
            assert_eq!(mistakes_after(|it| it.doi = doi.into()), expected, "{doi}");
        }
        for (year, is_right) in [
            ("1901", true),
            ("2155", true),
            ("1900", false),
            ("26", false),
        ] {
            let found = mistakes_after(|it| it.year = year.into());
            assert_eq!(found.is_empty(), is_right, "{year}");
        }
        for (version, is_right) in [
            ("1.4", true),
            ("12.3", true),
            ("1", false),
            ("1.2.3", false),
        ] {
            let found = mistakes_after(|it| it.version = version.into());
            assert_eq!(found.is_empty(), is_right, "{version}");
        }
    }

    #[test]
    fn authors_and_their_contact() {
        let mut dataset = complete();
        dataset.authors[0].reachability.website = "gfz".into();
        dataset.authors[0].reachability.email = String::new();
        let mut wrong = Author::new(person("", "Er1ka"));
        let Party::Person(person) = &mut wrong.party else {
            unreachable!()
        };
        person.orcid = "0000-0002-1825-0098".into();
        dataset.authors.push(wrong);
        dataset
            .authors
            .push(Author::new(institution(" ", "04z8jg395")));
        let place = |index, mistake| Issue {
            place: Place::Author(index),
            mistake,
        };
        assert_eq!(
            issues(&dataset, Rules::default()),
            [
                place(0, Mistake::Email),
                place(0, Mistake::Website),
                place(1, Mistake::LastName),
                place(1, Mistake::FirstName),
                place(1, Mistake::OrcidChecksum),
                place(2, Mistake::InstitutionName),
                place(2, Mistake::InstitutionRor),
            ]
        );
    }

    #[test]
    fn a_contributor_can_be_the_contact() {
        let mut dataset = complete();
        dataset.authors[0].is_contact = false;
        assert_eq!(mistakes(&dataset), [Mistake::ContactMissing]);
        let gfz = institution("GFZ", "04z8jg394");
        dataset
            .contributors
            .push(contributor(gfz, &[Role::ContactPerson]));
        assert_eq!(mistakes(&dataset), [Mistake::Email]);
        dataset.contributors[0].reachability.email = "data@gfz.de".into();
        assert_eq!(mistakes(&dataset), []);

        let rules = Rules {
            institutions_as_contact: false,
            ..Rules::default()
        };
        assert_eq!(issues(&dataset, rules)[0].mistake, Mistake::ContactMissing);
    }

    #[test]
    fn contributors_need_names_and_a_role() {
        let entry = contributor(person("Doe", ""), &[]);
        assert_eq!(entry.mistakes(), [Mistake::Roles]);
        let entry = contributor(person("Doe", "Jane"), &[Role::Editor]);
        assert_eq!(entry.mistakes(), []);
        let entry = contributor(institution("", ""), &[Role::Sponsor]);
        assert_eq!(entry.mistakes(), [Mistake::InstitutionName]);
        assert_eq!(contributor(institution("", ""), &[]).mistakes(), []);
        // With an ID, the entry is no longer empty.
        let entry = contributor(institution("", "04z8jg394"), &[]);
        assert_eq!(entry.mistakes(), [Mistake::InstitutionName, Mistake::Roles]);
    }

    #[test]
    fn embargo_and_creation() {
        let check = |created: &str, embargo: &str| {
            mistakes_after(|dataset| {
                dataset.date_created = created.into();
                dataset.embargo_until = embargo.into();
            })
        };
        assert_eq!(check("2024-02-29", "2024-02-29"), []);
        assert_eq!(check("", "2026-01-01"), []);
        assert_eq!(
            check("2026-01-02", "2026-01-01"),
            [Mistake::EmbargoBeforeCreated]
        );
        assert_eq!(
            check("2025-02-29", "2101-01-01"),
            [Mistake::DateCreated, Mistake::EmbargoUntil]
        );
        assert_eq!(check("1.2.2026", ""), [Mistake::DateCreated]);
    }

    #[test]
    fn places_need_two_or_four_values() {
        let check = |values: [&str; 4]| {
            let [lat_min, lng_min, lat_max, lng_max] = values.map(str::to_owned);
            Coverage {
                lat_min,
                lng_min,
                lat_max,
                lng_max,
                ..Coverage::default()
            }
            .mistakes()
        };
        assert_eq!(check(["", "", "", ""]), []);
        assert_eq!(check(["52", "13", "", ""]), []);
        assert_eq!(check(["52", "13", "53", "14"]), []);
        assert_eq!(check(["52,5", "13,5", "", ""]), []);
        assert_eq!(check(["50", "13", "40", "14"]), [Mistake::LatitudeOrder]);
        // Across the date line
        assert_eq!(check(["-10", "170", "10", "-170"]), []);
        assert_eq!(check(["52", "", "", ""]), [Mistake::LongitudeMin]);
        assert_eq!(check(["52", "13", "53", ""]), [Mistake::LongitudeMax]);
        assert_eq!(
            check(["", "", "", "14"]),
            [
                Mistake::LatitudeMin,
                Mistake::LongitudeMin,
                Mistake::LatitudeMax
            ]
        );
        assert_eq!(
            check(["91", "181", "", ""]),
            [Mistake::LatitudeMin, Mistake::LongitudeMin]
        );
    }

    #[test]
    fn a_time_needs_the_whole_period() {
        let check = |values: [&str; 5]| {
            let [date_start, time_start, date_end, time_end, timezone] = values.map(str::to_owned);
            Coverage {
                date_start,
                time_start,
                date_end,
                time_end,
                timezone,
                ..Coverage::default()
            }
            .mistakes()
        };
        assert_eq!(check(["2026-01-01", "", "", "", ""]), []);
        assert_eq!(check(["", "", "2026-01-01", "", "+01:00"]), []);
        assert_eq!(
            check(["2026-01-01", "08:00", "2026-01-01", "08:00", "+01:00"]),
            []
        );
        assert_eq!(
            check(["2026-01-01", "08:00", "", "", ""]),
            [Mistake::DateEnd, Mistake::TimeEnd, Mistake::Timezone]
        );
        assert_eq!(
            check(["2026-01-02", "", "2026-01-01", "", ""]),
            [Mistake::EndDateBeforeStart]
        );
        assert_eq!(
            check(["2026-01-01", "08:00", "2026-01-01", "07:59:59", "+01:00"]),
            [Mistake::EndTimeBeforeStart]
        );
        assert_eq!(
            check(["2026-01-01", "24:00", "2026-01-02", "07:59", "UTC"]),
            [Mistake::TimeStart, Mistake::Timezone]
        );
    }

    #[test]
    fn works_and_funding_are_complete_or_empty() {
        let mut work = RelatedWork::default();
        assert_eq!(work.mistakes(), []);
        work.relation = Some(RelationType::Cites);
        assert_eq!(
            work.mistakes(),
            [Mistake::RelatedIdentifier, Mistake::RelatedIdentifierType]
        );
        work.identifier = "10.1000/1".into();
        work.identifier_type = Some(IdentifierType::Doi);
        assert_eq!(work.mistakes(), []);

        let mut funding = Funding::default();
        assert_eq!(funding.mistakes(), []);
        funding.award_uri = "nowhere".into();
        assert_eq!(funding.mistakes(), [Mistake::Funder, Mistake::AwardUri]);
        funding.funder = "DFG".into();
        for uri in [
            "https://gepris.dfg.de/1",
            "gepris.dfg.de/1",
            "10.5880/x",
            "doi:10.5880/x",
        ] {
            funding.award_uri = uri.into();
            assert_eq!(funding.mistakes(), [], "{uri}");
        }
    }

    #[test]
    fn every_message_exists() {
        for language in ["de", "en", "fr"] {
            let path = format!("{}/../../lang/{language}.json", env!("CARGO_MANIFEST_DIR"));
            let texts: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
            for mistake in Mistake::ALL {
                let key = mistake.message_key();
                let text = texts.pointer(&format!("/{}", key.replace('.', "/")));
                assert!(
                    text.is_some_and(serde_json::Value::is_string),
                    "{language}: {key}"
                );
            }
        }
    }

    #[test]
    fn a_new_edition_gets_the_next_major_version() {
        for (published, next) in [
            ("", Some("1.0")),
            ("1.0", Some("2.0")),
            (" 9.12 ", Some("10.0")),
            ("2", None),
            ("v1.0", None),
            ("1.0.1", None),
            ("4294967295.0", None),
        ] {
            assert_eq!(next_version(published).as_deref(), next, "{published}");
        }
    }
}
