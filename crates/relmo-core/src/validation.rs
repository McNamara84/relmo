//! What a dataset needs before it can be submitted. Saving a draft checks nothing.

use serde::{Deserialize, Serialize};

use crate::coverage::{self, Coverage};
use crate::dataset::{
    Author, Contributor, Dataset, Funding, Party, Person, Reachability, RelatedWork,
};
use crate::orcid::{self, OrcidError};
use crate::text;
use crate::vocabulary::{DescriptionType, Role, TitleType};

/// The DOIs of GFZ Data Services start with this.
const DOI_PREFIX: &str = "10.5880/";

/// What the instance shows and allows. Fields that are not shown cannot be required.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub license: bool,
    /// Whether a contributing institution can be the only contact.
    pub institutions_as_contact: bool,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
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
    Roles => "general.pleaseChoose",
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
            has_doi_format && !doi.is_empty() && !doi.starts_with(DOI_PREFIX),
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
            Party::Institution { name } => {
                found([(name.trim().is_empty(), Mistake::InstitutionName)])
            }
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
        if self.party.is_empty()
            && self.affiliations.is_empty()
            && self.roles.is_empty()
            && self.reachability == Reachability::default()
        {
            return Vec::new();
        }
        let mut mistakes = match &self.party {
            Party::Person(person) => {
                let mut mistakes = person_mistakes(person);
                // Unlike authors, contributors need both names.
                if person.first_name.trim().is_empty() {
                    mistakes.push(Mistake::FirstName);
                }
                mistakes
            }
            Party::Institution { name } => {
                found([(name.trim().is_empty(), Mistake::InstitutionName)])
            }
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

impl Funding {
    pub fn mistakes(&self) -> Vec<Mistake> {
        let has_award = [&self.award_number, &self.award_title, &self.award_uri]
            .iter()
            .any(|value| !value.trim().is_empty());
        let award_uri = self.award_uri.trim();
        found([
            (has_award && self.funder.trim().is_empty(), Mistake::Funder),
            (
                !award_uri.is_empty() && !text::is_website(award_uri),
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

impl Moment {
    /// `YYYY-MM-DD` between 1900 and 2100.
    fn date(value: &str) -> Self {
        Self::parse(value, |value| {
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
            ((1900..=2100).contains(&year) && (1..=days).contains(&day))
                .then_some([year, month, day])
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
            .push(Author::new(Party::Institution { name: " ".into() }));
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
            ]
        );
    }

    #[test]
    fn a_contributor_can_be_the_contact() {
        let mut dataset = complete();
        dataset.authors[0].is_contact = false;
        assert_eq!(mistakes(&dataset), [Mistake::ContactMissing]);
        let gfz = Party::Institution { name: "GFZ".into() };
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
        assert_eq!(entry.mistakes(), [Mistake::FirstName, Mistake::Roles]);
        let entry = contributor(person("Doe", "Jane"), &[Role::Editor]);
        assert_eq!(entry.mistakes(), []);
        let institution = |name: &str| Party::Institution { name: name.into() };
        let entry = contributor(institution(""), &[Role::Sponsor]);
        assert_eq!(entry.mistakes(), [Mistake::InstitutionName]);
        assert_eq!(contributor(institution(""), &[]).mistakes(), []);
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
        funding.award_uri = "https://gepris.dfg.de/1".into();
        assert_eq!(funding.mistakes(), []);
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
