//! The metadata of one dataset: what the form edits and what the files contain.

use std::collections::HashSet;
use std::hash::Hash;

use serde::{Deserialize, Serialize};

use crate::coverage::Coverage;
use crate::gravity::GravityModel;
use crate::vocabulary::{
    DescriptionType, FunderIdType, IdentifierType, KeywordThesaurus, RelationType, ResourceType,
    Role, TitleType,
};
use crate::{identifier, orcid, text};

/// Text stays as it was typed, even if it is wrong or not finished. `None` in a
/// list of choices means that nothing is selected yet.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Dataset {
    /// Without the address of the resolver, for example `10.5880/gfz.2026.001`.
    pub doi: String,
    pub year: String,
    pub resource_type: Option<ResourceType>,
    pub version: String,
    /// Two-letter code.
    pub language: String,
    pub titles: Vec<Title>,
    pub license: Option<License>,
    pub authors: Vec<Author>,
    pub contributors: Vec<Contributor>,
    pub laboratories: Vec<Laboratory>,
    pub descriptions: Vec<Description>,
    pub keywords: Vec<Keyword>,
    pub free_keywords: Vec<String>,
    pub date_created: String,
    pub embargo_until: String,
    pub coverages: Vec<Coverage>,
    pub related_works: Vec<RelatedWork>,
    pub instruments: Vec<Instrument>,
    pub funding: Vec<Funding>,
    /// Only for models of a gravity field.
    pub gravity: Option<GravityModel>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Title {
    #[serde(rename = "type")]
    pub kind: TitleType,
    pub text: String,
}

/// DataCite calls this rights.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct License {
    pub name: String,
    /// For example `CC-BY-4.0`.
    pub identifier: String,
    pub uri: String,
    /// Name of the list that defines the identifier, for example `SPDX`.
    pub scheme: String,
    pub scheme_uri: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Person {
    pub last_name: String,
    pub first_name: String,
    pub orcid: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Party {
    Person(Person),
    Institution { name: String },
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Affiliation {
    pub name: String,
    /// Identifier in the Research Organization Registry without the address.
    pub ror: String,
}

/// How to reach a contact. Only used for authors and contributors who are one.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reachability {
    pub email: String,
    pub website: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Author {
    #[serde(flatten)]
    pub party: Party,
    #[serde(default)]
    pub affiliations: Vec<Affiliation>,
    /// Only persons can be contacts here. Institutions become one as contributors.
    #[serde(default)]
    pub is_contact: bool,
    #[serde(flatten)]
    pub reachability: Reachability,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Contributor {
    #[serde(flatten)]
    pub party: Party,
    #[serde(default)]
    pub affiliations: Vec<Affiliation>,
    #[serde(default)]
    pub roles: Vec<Role>,
    #[serde(flatten)]
    pub reachability: Reachability,
}

/// A laboratory of the EPOS multi-scale laboratories network.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Laboratory {
    pub id: String,
    pub name: String,
    pub affiliation: String,
    pub ror: String,
}

impl Laboratory {
    /// Takes over what a list knows about this laboratory. What the list leaves out stays.
    pub fn update(&mut self, known: &Self) {
        for (own, known) in [
            (&mut self.name, &known.name),
            (&mut self.affiliation, &known.affiliation),
            (&mut self.ror, &known.ror),
        ] {
            if !known.is_empty() {
                own.clone_from(known);
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Description {
    #[serde(rename = "type")]
    pub kind: DescriptionType,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Keyword {
    pub thesaurus: KeywordThesaurus,
    /// The path to the concept, for example `Material > sedimentary rock`.
    pub text: String,
    /// Address of the concept.
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub scheme: String,
    #[serde(default)]
    pub scheme_uri: String,
    #[serde(default)]
    pub language: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RelatedWork {
    pub identifier: String,
    pub identifier_type: Option<IdentifierType>,
    pub relation: Option<RelationType>,
}

/// An instrument from the B2INST registry. Files show it as the relation `IsCollectedBy`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Instrument {
    pub pid: String,
    #[serde(default = "handle")]
    pub pid_type: IdentifierType,
}

fn handle() -> IdentifierType {
    IdentifierType::Handle
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Funding {
    pub funder: String,
    pub funder_id: String,
    pub funder_id_type: Option<FunderIdType>,
    pub award_number: String,
    pub award_title: String,
    pub award_uri: String,
}

impl Person {
    /// "Muster, Erika", or the part that is known.
    pub fn display_name(&self) -> String {
        let parts = [self.last_name.trim(), self.first_name.trim()];
        let name = parts.map(str::to_owned).into_iter();
        let name: Vec<_> = name.filter(|part| !part.is_empty()).collect();
        name.join(", ")
    }
}

impl Party {
    pub fn person(&self) -> Option<&Person> {
        match self {
            Self::Person(person) => Some(person),
            Self::Institution { .. } => None,
        }
    }

    pub fn is_person(&self) -> bool {
        self.person().is_some()
    }

    /// "Muster, Erika" for persons, the name for institutions, empty when nothing is entered.
    pub fn display_name(&self) -> String {
        match self {
            Self::Person(person) => person.display_name(),
            Self::Institution { name } => name.trim().to_owned(),
        }
    }

    fn normalize(&mut self) {
        match self {
            Self::Person(person) => {
                trim(&mut person.last_name);
                trim(&mut person.first_name);
                person.orcid = orcid::format(&person.orcid);
            }
            Self::Institution { name } => trim(name),
        }
    }

    /// Whether both stand for the same person or institution. The ORCID decides if both have one.
    pub(crate) fn is_same(&self, other: &Self) -> bool {
        if let (Self::Person(one), Self::Person(two)) = (self, other)
            && !one.orcid.is_empty()
            && !two.orcid.is_empty()
        {
            return one.orcid == two.orcid;
        }
        let name = self.display_name().to_lowercase();
        self.is_person() == other.is_person()
            && !name.is_empty()
            && name == other.display_name().to_lowercase()
    }

    /// Nothing that would identify anyone.
    pub(crate) fn is_empty(&self) -> bool {
        self.display_name().is_empty() && self.person().is_none_or(|person| person.orcid.is_empty())
    }

    /// Whether both stand for a person, or both for an institution, that has no name yet.
    pub(crate) fn is_equally_empty(&self, other: &Self) -> bool {
        self.is_person() == other.is_person() && self.is_empty() && other.is_empty()
    }
}

impl Author {
    pub fn new(party: Party) -> Self {
        Self {
            party,
            affiliations: Vec::new(),
            is_contact: false,
            reachability: Reachability::default(),
        }
    }

    /// Whether nobody has filled in anything.
    pub(crate) fn is_empty(&self) -> bool {
        self.party.is_empty()
            && self.affiliations.is_empty()
            && self.reachability == Reachability::default()
    }
}

impl Contributor {
    pub fn is_contact(&self) -> bool {
        self.roles.contains(&Role::ContactPerson)
    }

    /// Whether nobody has filled in anything.
    pub(crate) fn is_empty(&self) -> bool {
        self.party.is_empty()
            && self.affiliations.is_empty()
            && self.roles.is_empty()
            && self.reachability == Reachability::default()
    }
}

impl License {
    /// Whether this is the allowed license. Files only contain a part of it, or spell it in
    /// another way: `CC BY 4.0`, `cc-by-4.0` or the address of the legal code.
    pub fn is_same(&self, allowed: &Self) -> bool {
        let identifier = self.identifier.trim();
        let uri = self.uri.trim();
        let is_same_uri = same_address(uri, &allowed.uri);
        if !identifier.is_empty() {
            if self.has_own_list() || !allowed.is_spdx() {
                // Upper and lower case only make no difference in the list of SPDX.
                return identifier == allowed.identifier
                    && self.scheme_uri.trim() == allowed.scheme_uri
                    && (uri.is_empty() || is_same_uri);
            }
            if fold(identifier) == fold(&allowed.identifier) {
                return true;
            }
            if self.is_spdx() {
                return false;
            }
        }
        if !uri.is_empty() {
            return is_same_uri;
        }
        let name = fold(&self.name);
        !name.is_empty()
            && [&allowed.name, &allowed.identifier]
                .map(|text| fold(text))
                .contains(&name)
    }

    /// Whether the identifier comes from a list other than that of SPDX.
    fn has_own_list(&self) -> bool {
        !self.scheme_uri.trim().is_empty() && !self.is_spdx()
    }

    /// Whether the identifier comes from the list of SPDX.
    pub fn is_spdx(&self) -> bool {
        self.scheme_uri.trim().trim_end_matches('/') == "https://spdx.org/licenses"
    }
}

/// Only letters, digits and `+`, which makes a difference between two versions of the GPL.
fn fold(text: &str) -> String {
    text.chars()
        .filter(|character| character.is_alphanumeric() || *character == '+')
        .flat_map(char::to_lowercase)
        .collect()
}

/// Whether two addresses lead to the same license, although one may use `http` or point to
/// the legal code.
fn same_address(one: &str, two: &str) -> bool {
    let bare = |address: &str| {
        let address = address.trim().to_lowercase();
        let address = address
            .split_once("://")
            .map_or(&*address, |(_, rest)| rest);
        let address = address.trim_start_matches("www.").trim_end_matches('/');
        let page = address.rsplit_once('/');
        // For example `legalcode.en`
        let is_text = |page: &str| {
            let name = page.split('.').next().unwrap_or_default();
            ["legalcode", "deed"].contains(&name)
        };
        match page {
            Some((license, page)) if is_text(page) => license.to_owned(),
            _ => address.to_owned(),
        }
    };
    !one.trim().is_empty() && bare(one) == bare(two)
}

impl Affiliation {
    fn normalize(&mut self) {
        trim(&mut self.name);
        self.ror = strip_prefixes(&self.ror, &["https://ror.org/", "http://ror.org/"]);
        if self.name.is_empty() && !self.ror.is_empty() {
            self.name = format!("https://ror.org/{}", self.ror);
        }
    }
}

impl Keyword {
    pub(crate) fn normalize(&mut self) {
        for field in [
            &mut self.text,
            &mut self.id,
            &mut self.scheme,
            &mut self.scheme_uri,
            &mut self.language,
        ] {
            trim(field);
        }
        if self.thesaurus == KeywordThesaurus::Msl {
            // The data files of the vocabulary repeat the address here.
            self.scheme = "EPOS MSL vocabulary".to_owned();
        }
    }
}

impl RelatedWork {
    pub(crate) fn normalize(&mut self) {
        trim(&mut self.identifier);
        match self.identifier_type {
            Some(IdentifierType::Doi) => self.identifier = strip_doi_prefix(&self.identifier),
            Some(kind) => self.identifier = identifier::bare(&self.identifier, kind).to_owned(),
            None => {}
        }
    }
}

impl Funding {
    fn normalize(&mut self) {
        for field in [
            &mut self.funder,
            &mut self.funder_id,
            &mut self.award_number,
            &mut self.award_title,
            &mut self.award_uri,
        ] {
            trim(field);
        }
        self.award_uri = match identifier::bare_doi(&self.award_uri) {
            Some(doi) if !self.award_uri.contains("://") => format!("https://doi.org/{doi}"),
            _ => text::with_scheme(&self.award_uri),
        };
        let crossref_id = strip_doi_prefix(&self.funder_id);
        let crossref_id = crossref_id
            .strip_prefix("10.13039/")
            .unwrap_or(&crossref_id);
        let is_crossref =
            !crossref_id.is_empty() && crossref_id.bytes().all(|b| b.is_ascii_digit());
        self.funder_id_type = match self.funder_id_type {
            _ if self.funder_id.is_empty() => None,
            // Browsers and older files leave the type out.
            None if self.funder_id.contains("ror.org/") => Some(FunderIdType::Ror),
            None if is_crossref => Some(FunderIdType::CrossrefFunderId),
            None => Some(FunderIdType::Other),
            known => known,
        };
        if self.funder_id_type == Some(FunderIdType::CrossrefFunderId) && is_crossref {
            self.funder_id = repair_crossref_id(crossref_id);
        }
    }
}

impl Dataset {
    pub fn description(&self, kind: DescriptionType) -> Option<&str> {
        self.descriptions
            .iter()
            .find(|description| description.kind == kind)
            .map(|description| description.text.as_str())
    }

    /// The dataset as it is saved: without surrounding space, empty and repeated
    /// entries, and with identifiers and orders in the one form that files contain.
    pub fn normalized(&self) -> Self {
        let mut dataset = self.clone();
        dataset.normalize();
        dataset
    }

    fn normalize(&mut self) {
        self.doi = strip_doi_prefix(&self.doi);
        for field in [
            &mut self.year,
            &mut self.version,
            &mut self.language,
            &mut self.date_created,
            &mut self.embargo_until,
        ] {
            trim(field);
        }
        if !self.version.is_empty() && self.version.bytes().all(|byte| byte.is_ascii_digit()) {
            self.version.push_str(".0");
        }

        self.titles
            .iter_mut()
            .for_each(|title| trim(&mut title.text));
        self.titles.retain(|title| !title.text.is_empty());
        remove_repeated(&mut self.titles, Title::clone);

        self.normalize_license();
        self.normalize_people();

        self.laboratories.iter_mut().for_each(|laboratory| {
            trim(&mut laboratory.id);
            trim(&mut laboratory.name);
            let mut affiliation = Affiliation {
                name: std::mem::take(&mut laboratory.affiliation),
                ror: std::mem::take(&mut laboratory.ror),
            };
            affiliation.normalize();
            laboratory.affiliation = affiliation.name;
            laboratory.ror = affiliation.ror;
        });
        self.laboratories
            .retain(|laboratory| !laboratory.name.is_empty());

        for description in &mut self.descriptions {
            description.text = text::unix_lines(description.text.trim());
        }
        self.descriptions
            .retain(|description| !description.text.is_empty());
        self.descriptions
            .sort_by_key(|description| description.kind);
        // The form has one field for each type.
        self.descriptions.dedup_by(|next, first| {
            let is_same_kind = next.kind == first.kind;
            if is_same_kind {
                first.text = format!("{}\n\n{}", first.text, next.text);
            }
            is_same_kind
        });

        self.normalize_keywords();

        self.coverages.iter_mut().for_each(Coverage::normalize);
        self.coverages.retain(|coverage| !coverage.is_empty());
        // Files hold places and dates in two separate lists that belong together entry by
        // entry. Entries without a date would shift the dates of all entries after them.
        self.coverages.sort_by_key(|coverage| !coverage.has_date());

        self.normalize_related_works();

        self.funding.iter_mut().for_each(Funding::normalize);
        self.funding
            .retain(|funding| *funding != Funding::default());
        remove_repeated(&mut self.funding, Funding::clone);

        if let Some(gravity) = &mut self.gravity {
            gravity.normalize();
        }
    }

    fn normalize_license(&mut self) {
        if let Some(license) = &mut self.license {
            for field in [
                &mut license.name,
                &mut license.identifier,
                &mut license.uri,
                &mut license.scheme,
                &mut license.scheme_uri,
            ] {
                trim(field);
            }
            if license.scheme.is_empty()
                && license.scheme_uri.starts_with("https://spdx.org/licenses")
            {
                license.scheme = "SPDX".to_owned();
            }
            if license.name.is_empty() && license.identifier.is_empty() && license.uri.is_empty() {
                self.license = None;
            }
        }
    }

    fn normalize_people(&mut self) {
        for author in &mut self.authors {
            author.party.normalize();
            normalize_affiliations(&mut author.affiliations);
            author.is_contact &= author.party.is_person();
            author.reachability.normalize(author.is_contact);
        }
        self.authors.retain(|author| !author.is_empty());

        for contributor in &mut self.contributors {
            contributor.party.normalize();
            normalize_affiliations(&mut contributor.affiliations);
            remove_repeated(&mut contributor.roles, Role::clone);
            let is_contact = contributor.is_contact();
            contributor.reachability.normalize(is_contact);
        }
        self.contributors
            .retain(|contributor| !contributor.is_empty());
        for contributor in &mut self.contributors {
            if contributor.roles.is_empty() {
                contributor.roles.push(Role::Other);
            }
        }
        self.merge_contacts();
    }

    /// Someone who is a contact as author and as contributor is one contact, not two.
    /// The entry of the author wins, unless the contributor's entry says something else.
    fn merge_contacts(&mut self) {
        let adds_orcid = |known: &Party, other: &Party| {
            let has_orcid = |party: &Party| {
                party
                    .person()
                    .is_some_and(|person| !person.orcid.is_empty())
            };
            has_orcid(other) && !has_orcid(known)
        };
        let authors = &mut self.authors;
        self.contributors.retain_mut(|contributor| {
            if !contributor.is_contact() {
                return true;
            }
            let Reachability { email, website } = &contributor.reachability;
            let known = authors.iter_mut().find(|author| {
                let known = &author.reachability;
                author.party.is_person()
                    && (author.party.is_same(&contributor.party)
                        || (author.party.is_equally_empty(&contributor.party)
                            && author.affiliations == contributor.affiliations))
                    && !adds_orcid(&author.party, &contributor.party)
                    && (contributor.affiliations.iter())
                        .all(|affiliation| author.affiliations.contains(affiliation))
                    && (email.is_empty()
                        || known.email.is_empty()
                        || known.email.eq_ignore_ascii_case(email))
            });
            let Some(author) = known else { return true };
            author.is_contact = true;
            if author.reachability.email.is_empty() {
                author.reachability.email.clone_from(email);
            }
            if author.reachability.website.is_empty() {
                author.reachability.website.clone_from(website);
            }
            contributor.reachability = Reachability::default();
            contributor
                .roles
                .retain(|role| *role != Role::ContactPerson);
            !contributor.roles.is_empty()
        });
    }

    fn normalize_keywords(&mut self) {
        self.keywords.iter_mut().for_each(Keyword::normalize);
        self.keywords.retain(|keyword| !keyword.text.is_empty());
        self.keywords.sort_by_key(|keyword| keyword.thesaurus);
        remove_repeated(&mut self.keywords, Keyword::clone);

        self.free_keywords.iter_mut().for_each(trim);
        self.free_keywords.retain(|keyword| !keyword.is_empty());
        remove_repeated(&mut self.free_keywords, |keyword| keyword.to_lowercase());
    }

    fn normalize_related_works(&mut self) {
        self.related_works
            .iter_mut()
            .for_each(RelatedWork::normalize);
        self.related_works
            .retain(|work| *work != RelatedWork::default());
        remove_repeated(&mut self.related_works, RelatedWork::clone);

        let is_instrument = |work: &RelatedWork| work.relation == Some(RelationType::IsCollectedBy);
        let (instruments, works) = std::mem::take(&mut self.related_works)
            .into_iter()
            .partition::<Vec<_>, _>(is_instrument);
        self.related_works = works;
        self.instruments
            .extend(instruments.into_iter().map(|work| Instrument {
                pid: work.identifier,
                pid_type: work.identifier_type.unwrap_or_else(handle),
            }));
        self.instruments
            .iter_mut()
            .for_each(|instrument| trim(&mut instrument.pid));
        self.instruments
            .retain(|instrument| !instrument.pid.is_empty());
        remove_repeated(&mut self.instruments, Instrument::clone);
    }
}

impl Reachability {
    fn normalize(&mut self, is_contact: bool) {
        if is_contact {
            trim(&mut self.email);
            self.website = text::with_scheme(self.website.trim());
        } else {
            *self = Self::default();
        }
    }
}

fn normalize_affiliations(affiliations: &mut Vec<Affiliation>) {
    affiliations.iter_mut().for_each(Affiliation::normalize);
    affiliations.retain(|affiliation| !affiliation.name.is_empty());
}

/// Restores identifiers that ELMO has shortened to their last ten digits.
///
/// Crossref only uses `100` with six more digits and `501100` with six more. ELMO turns
/// `501100001659` into `1100001659`. When such a file is loaded and saved again,
/// `100000001` becomes `9100000001`, because the 9 of `10.13039/` slips in. No real
/// identifier has ten digits, so both can be undone.
fn repair_crossref_id(id: &str) -> String {
    match id.strip_prefix('9') {
        Some(rest) if rest.len() == 9 && rest.starts_with("100") => rest.to_owned(),
        _ if id.len() == 10 && id.starts_with("1100") => format!("50{id}"),
        _ => id.to_owned(),
    }
}

pub(crate) fn trim(text: &mut String) {
    let trimmed = text.trim();
    if trimmed.len() != text.len() {
        *text = trimmed.to_owned();
    }
}

fn strip_doi_prefix(text: &str) -> String {
    strip_prefixes(
        text,
        &[
            "https://doi.org/",
            "http://doi.org/",
            "https://dx.doi.org/",
            "http://dx.doi.org/",
            "doi:",
        ],
    )
}

/// Removes the first of the prefixes that matches, in upper or lower case.
fn strip_prefixes(text: &str, prefixes: &[&str]) -> String {
    let text = text.trim();
    let rest = prefixes.iter().find_map(|prefix| {
        text.get(..prefix.len())
            .filter(|start| start.eq_ignore_ascii_case(prefix))
            .map(|start| &text[start.len()..])
    });
    rest.unwrap_or(text).trim().to_owned()
}

/// Keeps the first of several entries with the same key.
fn remove_repeated<T, K: Hash + Eq>(entries: &mut Vec<T>, key: impl Fn(&T) -> K) {
    let mut seen = HashSet::new();
    entries.retain(|entry| seen.insert(key(entry)));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(last_name: &str, orcid: &str) -> Party {
        Party::Person(Person {
            last_name: last_name.into(),
            first_name: "Erika".into(),
            orcid: orcid.into(),
        })
    }

    fn contributor(party: Party, roles: &[Role], email: &str) -> Contributor {
        Contributor {
            party,
            affiliations: Vec::new(),
            roles: roles.to_vec(),
            reachability: Reachability {
                email: email.into(),
                website: String::new(),
            },
        }
    }

    #[test]
    fn an_allowed_license_is_recognised() {
        let license = |identifier: &str, uri: &str, scheme: &str| License {
            identifier: identifier.to_owned(),
            uri: uri.to_owned(),
            scheme_uri: scheme.to_owned(),
            ..License::default()
        };
        let by = "https://creativecommons.org/licenses/by/4.0/";
        let legal_code = "https://creativecommons.org/licenses/by/4.0/legalcode";
        let spdx = "https://spdx.org/licenses/";
        let allowed = license("CC-BY-4.0", by, spdx);
        for (is_same, identifier, uri, scheme) in [
            (true, "cc-by-4.0", "", "https://spdx.org/licenses"),
            (true, "", by, ""),
            (true, "CC-BY-4.0", by, ""),
            (true, "CC BY 4.0", "", ""),
            // As in the record of 10.5880/GFZ.1.4.2020.001
            (true, "cc-by-4.0", legal_code, spdx),
            (true, "", legal_code, ""),
            (
                true,
                "",
                "http://www.creativecommons.org/licenses/by/4.0/deed.de",
                "",
            ),
            (false, "CC-BY-SA-4.0", by, spdx),
            (false, "CC-BY-4.0", by, "https://example.org/licenses"),
            (
                false,
                "",
                "https://creativecommons.org/licenses/by-sa/4.0/",
                "",
            ),
            (false, "", "", ""),
        ] {
            let chosen = license(identifier, uri, scheme);
            assert_eq!(chosen.is_same(&allowed), is_same, "{chosen:?}");
        }
        for (is_same, name) in [
            (true, "CC BY 4.0"),
            (true, "Creative Commons Attribution 4.0 International"),
            (false, "Creative Commons Attribution 3.0"),
        ] {
            let chosen = License {
                name: name.to_owned(),
                ..License::default()
            };
            let allowed = License {
                name: "Creative Commons Attribution 4.0 International".to_owned(),
                ..allowed.clone()
            };
            assert_eq!(chosen.is_same(&allowed), is_same, "{name}");
        }
        let own = license("Own-1", "", "https://example.org/licenses");
        assert!(own.is_same(&own));
        assert!(!license("own-1", "", &own.scheme_uri).is_same(&own));
    }

    #[test]
    fn json_is_flat_and_readable() {
        let json = r#"{"type":"person","lastName":"Muster","firstName":"Erika","orcid":"",
            "affiliations":[{"name":"GFZ","ror":"04z8jg394"}],
            "isContact":true,"email":"erika@example.org","website":""}"#;
        let author: Author = serde_json::from_str(json).unwrap();
        assert_eq!(author.party, person("Muster", ""));
        assert!(author.is_contact);
        assert_eq!(author.reachability.email, "erika@example.org");
        let expected: serde_json::Value = serde_json::from_str(json).unwrap();
        assert_eq!(serde_json::to_value(&author).unwrap(), expected);
    }

    #[test]
    fn funder_ids_are_complete() {
        for (given, id) in [
            ("501100001659", "501100001659"),
            ("https://doi.org/10.13039/501100001659", "501100001659"),
            ("10.13039/100000001", "100000001"),
            ("http://dx.doi.org/10.13039/1100001659", "501100001659"),
            ("https://doi.org/10.13039/9100000001", "100000001"),
        ] {
            let mut funding = Funding {
                funder_id: given.into(),
                ..Funding::default()
            };
            funding.normalize();
            assert_eq!(funding.funder_id, id, "{given}");
            assert_eq!(funding.funder_id_type, Some(FunderIdType::CrossrefFunderId));
        }
    }

    #[test]
    fn other_funder_ids_stay_as_they_are() {
        for (id, kind) in [
            ("https://ror.org/0281dp749", FunderIdType::Ror),
            ("grid.4242.7", FunderIdType::Other),
        ] {
            let mut funding = Funding {
                funder_id: id.into(),
                ..Funding::default()
            };
            funding.normalize();
            assert_eq!(funding.funder_id, id);
            assert_eq!(funding.funder_id_type, Some(kind));
        }
    }

    #[test]
    fn one_person_is_one_contact() {
        let mut dataset = Dataset {
            authors: vec![Author::new(person("Muster", "0000-0002-1825-0097"))],
            contributors: vec![
                contributor(
                    person("muster", ""),
                    &[Role::ContactPerson],
                    "erika@example.org",
                ),
                contributor(
                    person("Muster", ""),
                    &[Role::ContactPerson],
                    "other@example.org",
                ),
                contributor(
                    person("Muster", ""),
                    &[Role::Editor, Role::ContactPerson],
                    "ERIKA@example.org",
                ),
            ],
            ..Dataset::default()
        }
        .normalized();
        let author = dataset.authors.remove(0);
        assert!(author.is_contact);
        assert_eq!(author.reachability.email, "erika@example.org");
        assert_eq!(
            dataset.contributors,
            [
                contributor(
                    person("Muster", ""),
                    &[Role::ContactPerson],
                    "other@example.org"
                ),
                contributor(person("Muster", ""), &[Role::Editor], ""),
            ]
        );
    }

    #[test]
    fn entries_with_a_date_come_first() {
        let place = |description: &str, date_start: &str| Coverage {
            description: description.into(),
            date_start: date_start.into(),
            ..Coverage::default()
        };
        let dataset = Dataset {
            coverages: vec![
                place("a", ""),
                place("b", "2026"),
                place("", ""),
                place("c", "2025"),
            ],
            ..Dataset::default()
        }
        .normalized();
        let order: Vec<_> = (dataset.coverages.iter())
            .map(|coverage| coverage.description.as_str())
            .collect();
        assert_eq!(order, ["b", "c", "a"]);
    }

    #[test]
    fn repeated_and_empty_entries_disappear() {
        let dataset = Dataset {
            doi: " https://doi.org/10.5880/test ".into(),
            version: "2".into(),
            free_keywords: ["Rock", " rock ", "", "Water"].map(String::from).into(),
            descriptions: ["One", " ", "Two\r\nlines"]
                .map(|text| Description {
                    kind: DescriptionType::Abstract,
                    text: text.into(),
                })
                .into(),
            funding: vec![Funding::default()],
            ..Dataset::default()
        }
        .normalized();
        assert_eq!(dataset.doi, "10.5880/test");
        assert_eq!(dataset.version, "2.0");
        assert_eq!(dataset.free_keywords, ["Rock", "Water"]);
        assert_eq!(
            dataset.description(DescriptionType::Abstract),
            Some("One\n\nTwo\nlines")
        );
        assert!(dataset.funding.is_empty());
    }
}
