//! Reads the files that ELMO, RELMO, ICGEM and DataCite write, and DataCite's records of
//! a DOI.
//!
//! The result is a normalized dataset, and a list of everything that the form has no
//! field for.

mod icgem;
mod left_out;
mod record;
mod time;

use std::fmt;

use serde_json::Value;

use crate::coverage::Coverage;
use crate::dataset::{
    Affiliation, Author, Contributor, Dataset, Description, Funding, Institution, Instrument,
    Keyword, Laboratory, License, Party, Person, Reachability, RelatedWork, Title,
};
use crate::export::{DOI_PLACEHOLDER, TIME_ZONES};
use crate::gravity::{self, FileFormat, GravityModel};
use crate::ror;
use crate::vocabulary::{
    DescriptionType, FunderIdType, IdentifierType, KeywordThesaurus, RelationType, ResourceType,
    Role, TitleType,
};
use crate::xml::Element;

const ICGEM: &str = "http://icgem.gfz.de/schema";

#[derive(Clone, Debug, PartialEq)]
pub enum ImportError {
    /// Neither XML nor JSON from this place on.
    Syntax { line: usize, column: usize },
    /// A readable file without DataCite metadata.
    NoMetadata,
}

impl fmt::Display for ImportError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax { line, column } => {
                write!(out, "the file is damaged at line {line}, column {column}")
            }
            Self::NoMetadata => out.write_str("the file contains no DataCite metadata"),
        }
    }
}

impl std::error::Error for ImportError {}

impl From<roxmltree::Error> for ImportError {
    fn from(error: roxmltree::Error) -> Self {
        let place = error.pos();
        Self::Syntax {
            line: place.row as usize,
            column: place.col as usize,
        }
    }
}

impl From<serde_json::Error> for ImportError {
    fn from(error: serde_json::Error) -> Self {
        Self::Syntax {
            line: error.line(),
            column: error.column(),
        }
    }
}

/// What was read from a file or a record.
#[derive(Clone, Debug, PartialEq)]
pub struct Import {
    pub dataset: Dataset,
    pub left_out: Vec<LeftOut>,
}

impl Import {
    /// Fits anything into the edition for models of the gravity field.
    pub fn for_gravity_models(mut self) -> Self {
        let dataset = &mut self.dataset;
        let model = dataset.gravity.get_or_insert_with(GravityModel::new);
        // Without a description of the model, its format is among those of DataCite.
        if let Some(formats) = (self.left_out.iter_mut()).find(|it| it.detail == Detail::Formats) {
            formats.values.retain(|value| {
                let format = FileFormat::parse(value.trim());
                let is_new = format.is_some() && model.file_format.is_none();
                if is_new {
                    model.file_format = format;
                }
                !is_new
            });
        }
        (self.left_out).retain(|it| it.detail != Detail::Formats || !it.values.is_empty());

        let only = ResourceType::Dataset;
        if let Some(kind) = dataset.resource_type.replace(only).filter(|it| *it != only) {
            self.left_out.push(LeftOut {
                detail: Detail::OnlyDatasets,
                values: vec![left_out::changed(&kind.label(), &only.label())],
            });
            self.left_out.sort_by_key(|it| it.detail);
        }
        self
    }
}

pub use left_out::{Detail, LeftOut};
pub use record::from_record;

/// Reads XML or JSON-LD, whichever the text is.
pub fn read(text: &str) -> Result<Import, ImportError> {
    let text = text.trim_start_matches('\u{FEFF}').trim_start();
    if text.starts_with('{') {
        read_jsonld(text)
    } else {
        read_xml(text)
    }
}

/// Reads a DataCite file, or an envelope that holds DataCite and either ISO or the
/// description of a gravity model for ICGEM.
fn read_xml(text: &str) -> Result<Import, ImportError> {
    let document = roxmltree::Document::parse(text)?;
    let elements = || document.descendants().filter(roxmltree::Node::is_element);
    let first = |name: &str| elements().find(|node| node.tag_name().name() == name);

    let product = first("globalGravityProduct")
        .filter(|node| node.tag_name().namespace() == Some(ICGEM))
        .map(Element::from);
    let resource = elements()
        .find(|node| {
            let namespace = node.tag_name().namespace().unwrap_or_default();
            node.tag_name().name() == "resource"
                && (namespace.is_empty()
                    || namespace.starts_with("http://datacite.org/schema/kernel-4"))
        })
        .map(Element::from)
        // A model can come without the metadata for DataCite.
        .or_else(|| product.is_some().then(|| Element::new("resource")))
        .ok_or(ImportError::NoMetadata)?;
    let iso = first("MD_Metadata").map(Element::from);
    Ok(import(&resource, iso.as_ref(), product.as_ref()))
}

/// Turns the JSON back into the elements that it was made from.
fn read_jsonld(text: &str) -> Result<Import, ImportError> {
    let json: Value = serde_json::from_str(text)?;
    // Some tools put the metadata into another object.
    let entries = json.get("resource").unwrap_or(&json);
    let mut resource = element("resource", entries);
    resource.children.retain(
        |node| !matches!(node, crate::xml::Node::Element(child) if child.name.starts_with('@')),
    );
    if resource.child_content("identifier").is_empty() {
        let id = entries
            .get("@id")
            .or(json.get("@id"))
            .and_then(Value::as_str);
        if let Some(id) = id.filter(|id| id.contains("doi.org/")) {
            resource = resource.child(Element::with_text("identifier", id));
        }
    }
    let is_datacite = ["identifier", "creators", "titles"]
        .iter()
        .any(|name| resource.first(name).is_some());
    if !is_datacite {
        return Err(ImportError::NoMetadata);
    }
    Ok(import(&resource, None, None))
}

fn element(name: &str, value: &Value) -> Element {
    let mut element = Element::new(name.to_owned());
    let text = |value: &Value| match value {
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        Value::Bool(value) => value.to_string(),
        _ => String::new(),
    };
    let Value::Object(entries) = value else {
        return element.text(text(value));
    };
    for (name, value) in entries {
        match (name.as_str(), value) {
            ("attrs", Value::Object(attributes)) => {
                for (name, value) in attributes {
                    element = element.attribute(name.clone(), text(value));
                }
            }
            ("value", value) => element = element.text(text(value)),
            (name, Value::Array(values)) => {
                element = element.children(values.iter().map(|value| self::element(name, value)));
            }
            (name, value) => element = element.child(self::element(name, value)),
        }
    }
    element
}

/// `iso` and `product` are the other parts of the file.
fn import(resource: &Element, iso: Option<&Element>, product: Option<&Element>) -> Import {
    let dataset = dataset(resource, iso, product);
    let mut left_out = left_out::find(resource, &dataset);
    left_out.extend(product.and_then(|product| left_out::find_in_model(product, &dataset)));
    left_out.sort_by_key(|entry| entry.detail);
    Import { dataset, left_out }
}

fn dataset(resource: &Element, iso: Option<&Element>, product: Option<&Element>) -> Dataset {
    let entries = |list: &'static str, entry: &'static str| {
        resource
            .all(list)
            .flat_map(move |element| element.all(entry))
    };
    let resource_type = resource.first("resourceType").or_else(|| {
        // The order of DataCite's own JSON
        resource
            .first("types")
            .and_then(|types| types.first("resourceType"))
    });
    let date = |kind: &str| {
        let mut dates = entries("dates", "date").filter(|date| date.get("dateType") == kind);
        let first = dates.next().map(Element::content);
        // The field would look empty with anything but a whole day in it.
        first.and_then(|text| time::day(&text)).unwrap_or_default()
    };

    let mut dataset = Dataset {
        doi: resource.child_content("identifier"),
        year: resource.child_content("publicationYear"),
        resource_type: resource_type
            .and_then(|element| ResourceType::parse(element.get("resourceTypeGeneral"))),
        version: resource.child_content("version"),
        language: resource.child_content("language").to_lowercase(),
        titles: entries("titles", "title").map(title).collect(),
        license: entries("rightsList", "rights").next().map(license),
        authors: entries("creators", "creator").filter_map(author).collect(),
        date_created: date("Created"),
        embargo_until: date("Available"),
        descriptions: entries("descriptions", "description")
            .filter_map(description)
            .collect(),
        funding: entries("fundingReferences", "fundingReference")
            .map(funding)
            .collect(),
        ..Dataset::default()
    };

    // Files name the authors who are contacts first. If they are contributors as well, they
    // must not move to the front with that.
    let mut author_contacts: Vec<Contributor> = Vec::new();
    for entry in entries("contributors", "contributor") {
        if let Some(laboratory) = laboratory(entry) {
            dataset.laboratories.push(laboratory);
            continue;
        }
        let entry = contributor(entry);
        let is_author = (dataset.authors.iter()).any(|author| author.covers(&entry));
        let is_known = (author_contacts.iter()).any(|known| known.party.is_same(&entry.party));
        if entry.is_contact() && is_author && !is_known {
            author_contacts.push(entry);
        } else {
            add_contributor(&mut dataset.contributors, entry);
        }
    }
    dataset.contributors.splice(..0, author_contacts);
    let contacts = iso.map(|iso| iso.descendants("pointOfContact"));
    let contacts = contacts.unwrap_or_default().into_iter().map(iso_contact);
    let contacts = contacts.chain(product.map(icgem::contacts).unwrap_or_default());
    for (party, reachability) in contacts {
        add_contact(&mut dataset.contributors, party, reachability);
    }
    if let Some(reachability) = product.and_then(icgem::nameless_contact) {
        add_nameless_contact(&mut dataset.contributors, reachability);
    }
    drop_repetitions(&mut dataset.contributors);

    for subject in entries("subjects", "subject") {
        match keyword(subject) {
            Some(keyword) => dataset.keywords.push(keyword),
            None => dataset.free_keywords.push(subject.content()),
        }
    }

    let places: Vec<_> = entries("geoLocations", "geoLocation").collect();
    let periods = entries("dates", "date")
        .filter(|date| ["Coverage", "Collected"].contains(&date.get("dateType")))
        .map(Element::content);
    dataset.coverages = coverages(&places, periods.collect(), iso);

    for identifier in entries("relatedIdentifiers", "relatedIdentifier") {
        let kind = IdentifierType::parse(identifier.get("relatedIdentifierType"));
        let relation = RelationType::parse(identifier.get("relationType"));
        let identifier = identifier.content();
        if relation == Some(RelationType::IsCollectedBy) {
            dataset.instruments.push(Instrument {
                pid: identifier,
                pid_type: kind.unwrap_or(IdentifierType::Handle),
            });
        } else {
            dataset.related_works.push(RelatedWork {
                identifier,
                identifier_type: kind,
                relation,
            });
        }
    }

    if let Some(product) = product {
        icgem::add(&mut dataset, product);
    }
    if dataset.doi == DOI_PLACEHOLDER {
        dataset.doi.clear();
    }
    gravity::from_datacite(dataset.normalized())
}

fn title(element: &Element) -> Title {
    let kind = element.get("titleType");
    Title {
        kind: match TitleType::parse(kind) {
            Some(kind) => kind,
            None if kind.is_empty() => TitleType::MainTitle,
            None => TitleType::Other,
        },
        text: element.content(),
    }
}

fn license(element: &Element) -> License {
    let license = License {
        name: element.content(),
        identifier: element.get("rightsIdentifier").to_owned(),
        uri: element.get("rightsURI").to_owned(),
        scheme: element.get("rightsIdentifierScheme").to_owned(),
        scheme_uri: element.get("schemeURI").to_owned(),
    };
    license.with_known_identifier()
}

fn description(element: &Element) -> Option<Description> {
    let kind = description_type(element.get("descriptionType"))?;
    let text = element.content();
    Some(Description { kind, text })
}

fn description_type(kind: &str) -> Option<DescriptionType> {
    match kind {
        // Older versions of ELMO
        "TechnicalInformation" => Some(DescriptionType::TechnicalInfo),
        kind => DescriptionType::parse(kind),
    }
}

fn funding(element: &Element) -> Funding {
    let id = element.first("funderIdentifier");
    let award = element.first("awardNumber");
    Funding {
        funder: element.child_content("funderName"),
        funder_id: element.child_content("funderIdentifier"),
        funder_id_type: id.and_then(|id| FunderIdType::parse(id.get("funderIdentifierType"))),
        award_number: element.child_content("awardNumber"),
        award_title: element.child_content("awardTitle"),
        award_uri: award.map_or("", |award| award.get("awardURI")).to_owned(),
    }
}

fn author(element: &Element) -> Option<Author> {
    let mut author = Author::new(party(element, "creatorName"));
    author.affiliations = affiliations(element);
    (!author.is_empty()).then_some(author)
}

/// A person if the file says so or names the parts of the name, otherwise an institution.
fn party(element: &Element, name: &str) -> Party {
    let display_name = element.child_content(name);
    let name_type = element.first(name).map_or("", |name| name.get("nameType"));
    let mut person = Person {
        last_name: element.child_content("familyName"),
        first_name: element.child_content("givenName"),
        orcid: orcid(element),
    };
    let has_parts = !person.last_name.is_empty() || !person.first_name.is_empty();
    if !has_parts && name_type != "Personal" {
        return Party::Institution(Institution {
            name: display_name,
            ror: own_ror(element).unwrap_or_default(),
        });
    }
    // Someone without a name is shown with the ORCID.
    if !has_parts && display_name != person.orcid {
        (person.last_name, person.first_name) = split_name(&display_name);
    }
    Party::Person(person)
}

/// "Muster, Erika" as last name and first name.
fn split_name(name: &str) -> (String, String) {
    let (last, first) = name.split_once(',').unwrap_or((name, ""));
    (last.trim().to_owned(), first.trim().to_owned())
}

fn orcid(element: &Element) -> String {
    element
        .all("nameIdentifier")
        .find(|identifier| is_orcid(identifier))
        .map(|identifier| crate::orcid::format(&identifier.content()))
        .unwrap_or_default()
}

fn is_orcid(identifier: &Element) -> bool {
    let scheme = identifier.get("nameIdentifierScheme");
    scheme.eq_ignore_ascii_case("ORCID") || identifier.get("schemeURI").contains("orcid.org")
}

/// The ROR ID of an institution itself, not of its affiliation.
fn own_ror(element: &Element) -> Option<String> {
    let mut identifiers = element.all("nameIdentifier");
    let identifier = identifiers.find(|identifier| {
        let scheme = identifier.get("nameIdentifierScheme");
        scheme.eq_ignore_ascii_case("ROR") || identifier.content().contains("ror.org/")
    })?;
    Some(ror::format(&identifier.content()))
}

fn affiliations(element: &Element) -> Vec<Affiliation> {
    let entries = element
        .elements()
        .filter(|child| ["affiliation", "personAffiliation"].contains(&child.name.as_ref()));
    entries.map(affiliation).collect()
}

fn affiliation(element: &Element) -> Affiliation {
    let id = element.get("affiliationIdentifier");
    Affiliation {
        name: element.content(),
        ror: if is_ror(element) { id } else { "" }.to_owned(),
    }
}

fn is_ror(affiliation: &Element) -> bool {
    let scheme = affiliation.get("affiliationIdentifierScheme");
    let id = affiliation.get("affiliationIdentifier");
    scheme.eq_ignore_ascii_case("ROR") || id.contains("ror.org/")
}

/// Laboratories of the multi-scale network are contributors with an identifier of their own.
fn laboratory(element: &Element) -> Option<Laboratory> {
    let id = element
        .all("nameIdentifier")
        .find(|id| id.get("nameIdentifierScheme") == "labid")?;
    let affiliation = affiliations(element).into_iter().next().unwrap_or_default();
    Some(Laboratory {
        id: id.content(),
        name: element.child_content("contributorName"),
        affiliation: affiliation.name,
        ror: affiliation.ror,
    })
}

fn contributor(element: &Element) -> Contributor {
    let role = Role::parse(element.get("contributorType"));
    Contributor {
        party: party(element, "contributorName"),
        affiliations: affiliations(element),
        roles: role.into_iter().collect(),
        reachability: Reachability::default(),
    }
}

/// DataCite repeats a contributor for every role. The form shows one entry with all roles.
fn add_contributor(contributors: &mut Vec<Contributor>, contributor: Contributor) {
    if contributor.is_empty() {
        return;
    }
    let Contributor {
        party,
        affiliations,
        roles,
        reachability,
    } = contributor;
    let known = (contributors.iter_mut())
        // The same role twice stands for two contacts with different addresses.
        .find(|entry| {
            let is_same = entry.party.is_same(&party)
                || (entry.party.is_equally_empty(&party) && entry.affiliations == affiliations);
            is_same && !roles.iter().any(|role| entry.roles.contains(role))
        });
    if let Some(known) = known {
        known.party.complete(party);
        known.roles.extend(roles);
        for affiliation in affiliations {
            if !known.affiliations.contains(&affiliation) {
                known.affiliations.push(affiliation);
            }
        }
    } else {
        contributors.push(Contributor {
            party,
            affiliations,
            roles,
            reachability,
        });
    }
}

fn iso_contact(element: &Element) -> (Party, Reachability) {
    let text = |name: &str| {
        let found = element.descendants(name).into_iter().next();
        found.map(Element::content).unwrap_or_default()
    };
    let individual = text("individualName");
    let organisation = text("organisationName");
    let is_person = !element.descendants("individualName").is_empty();
    let party = if !is_person {
        Party::Institution(Institution {
            name: organisation,
            ..Institution::default()
        })
    } else if crate::orcid::validate(&individual).is_ok() {
        Party::Person(Person {
            orcid: individual,
            ..Person::default()
        })
    } else {
        let (last_name, first_name) = split_name(&individual);
        Party::Person(Person {
            last_name,
            first_name,
            orcid: String::new(),
        })
    };
    let reachability = Reachability {
        email: text("electronicMailAddress"),
        website: text("URL"),
    };
    (party, reachability)
}

/// Adds an address from ISO or ICGEM. DataCite has no place for it.
fn add_contact(contributors: &mut Vec<Contributor>, party: Party, reachability: Reachability) {
    if party.is_empty() && reachability == Reachability::default() {
        return;
    }
    let is_same = |other: &Party| other.is_same(&party) || other.is_equally_empty(&party);
    let mut same = (contributors.iter_mut())
        .filter(|entry| entry.is_contact() && is_same(&entry.party))
        .collect::<Vec<_>>();
    // ISO repeats a person for every affiliation.
    if same.iter().any(|entry| entry.reachability == reachability) {
        return;
    }
    let open = (same.iter_mut()).find(|entry| entry.reachability == Reachability::default());
    if let Some(open) = open {
        open.reachability = reachability;
    } else {
        contributors.push(Contributor {
            party,
            affiliations: Vec::new(),
            roles: vec![Role::ContactPerson],
            reachability,
        });
    }
}

/// Adds an address that comes without a name. It most likely belongs to the contact person
/// that DataCite names.
fn add_nameless_contact(contributors: &mut Vec<Contributor>, reachability: Reachability) {
    let is_open =
        |entry: &Contributor| entry.is_contact() && entry.reachability == Reachability::default();
    if let Some(open) = contributors.iter_mut().find(|entry| is_open(entry)) {
        open.reachability = reachability;
    } else {
        contributors.push(Contributor {
            party: Party::Person(Person::default()),
            affiliations: Vec::new(),
            roles: vec![Role::ContactPerson],
            reachability,
        });
    }
}

/// Published files name the contact person a second time at the end. An entry that says
/// nothing new would only be one more card to fill in.
fn drop_repetitions(contributors: &mut Vec<Contributor>) {
    let mut kept: Vec<Contributor> = Vec::new();
    for entry in contributors.drain(..) {
        let known = kept.iter_mut().find(|known| {
            // Without a name, nobody knows whether it is a repetition.
            known.party.is_same(&entry.party)
                && entry.roles.iter().all(|role| known.roles.contains(role))
                && (entry.affiliations.iter())
                    .all(|affiliation| known.affiliations.contains(affiliation))
                && (entry.reachability == Reachability::default()
                    || entry.reachability == known.reachability)
        });
        if let Some(known) = known {
            known.party.complete(entry.party);
        } else {
            kept.push(entry);
        }
    }
    *contributors = kept;
}

fn keyword(element: &Element) -> Option<Keyword> {
    let scheme = element.get("subjectScheme");
    let scheme_uri = element.get("schemeURI");
    Some(Keyword {
        thesaurus: KeywordThesaurus::recognise(scheme, scheme_uri)?,
        text: element.content(),
        id: element.get("valueURI").to_owned(),
        scheme: scheme.to_owned(),
        scheme_uri: scheme_uri.to_owned(),
        language: element.get("lang").to_owned(),
    })
}

/// DataCite lists places and periods apart from each other. Usually the first period
/// belongs to the first place and so on, but entries without a period break this order.
/// ISO keeps both together, so it decides if it is there.
fn coverages(
    places: &[&Element],
    mut periods: Vec<String>,
    iso: Option<&Element>,
) -> Vec<Coverage> {
    let extents = iso
        .map(|iso| iso.descendants("EX_Extent"))
        .unwrap_or_default();
    let mut zones = Vec::new();
    if extents.len() == places.len() && !extents.is_empty() {
        let position = |extent: &Element, name: &str| {
            let found = extent.descendants(name).into_iter().next();
            found.map(Element::content).unwrap_or_default()
        };
        periods = extents
            .iter()
            .map(|extent| {
                let start = position(extent, "beginPosition");
                let end = position(extent, "endPosition");
                format!("{start}/{end}")
            })
            .collect();
        zones = extents.into_iter().map(time_zone).collect();
    }
    let empty = Element::new("geoLocation");
    let count = places.len().max(periods.len());
    (0..count)
        .map(|index| {
            let place = places.get(index).copied().unwrap_or(&empty);
            let period = periods.get(index).map_or("", String::as_str);
            Coverage {
                zone: zones.get(index).cloned().unwrap_or_default(),
                ..coverage(place, period)
            }
        })
        .collect()
}

/// The name of the time zone, next to the offsets that the times contain anyway.
fn time_zone(extent: &Element) -> String {
    let periods = extent.descendants("TimePeriod");
    let mut names = periods.iter().flat_map(|period| period.all("name"));
    let zone = names.find(|name| name.get("codeSpace") == TIME_ZONES);
    zone.map(Element::content).unwrap_or_default()
}

fn coverage(place: &Element, period: &str) -> Coverage {
    let mut coverage = Coverage {
        description: place.child_content("geoLocationPlace"),
        ..Coverage::default()
    };
    if let Some(area) = place.first("geoLocationBox") {
        coverage.lat_min = area.child_content("southBoundLatitude");
        coverage.lat_max = area.child_content("northBoundLatitude");
        coverage.lng_min = area.child_content("westBoundLongitude");
        coverage.lng_max = area.child_content("eastBoundLongitude");
    } else if let Some(point) = place.first("geoLocationPoint") {
        coverage.lat_min = point.child_content("pointLatitude");
        coverage.lng_min = point.child_content("pointLongitude");
    }

    let [start, end] = time::period(period);
    coverage.date_start = start.date;
    coverage.time_start = start.time;
    coverage.date_end = end.date;
    coverage.time_end = end.time;
    if start.zone.is_empty() {
        coverage.timezone = end.zone;
    } else {
        coverage.timezone = start.zone;
        coverage.timezone_end = end.zone;
    }
    coverage
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_resource(content: &str) -> Dataset {
        read(&format!(
            r#"<resource xmlns="http://datacite.org/schema/kernel-4">{content}</resource>"#
        ))
        .unwrap()
        .dataset
    }

    #[test]
    fn other_files_are_refused() {
        for text in ["", "Hello", "<resource>", "{\"titles\": "] {
            assert!(
                matches!(read(text), Err(ImportError::Syntax { .. })),
                "{text}"
            );
        }
        for text in [
            "<html/>",
            "{\"name\": \"relmo\"}",
            "<resource xmlns='http://datacite.org/schema/kernel-3'/>",
        ] {
            assert_eq!(read(text), Err(ImportError::NoMetadata), "{text}");
        }
    }

    #[test]
    fn json_may_be_wrapped() {
        let dataset = read(
            r#"{"@id": "https://doi.org/10.5880/x", "resource": {
                "titles": {"title": {"value": "One"}}, "publicationYear": {"value": 2026}
            }}"#,
        )
        .unwrap()
        .dataset;
        assert_eq!(dataset.doi, "10.5880/x");
        assert_eq!(dataset.year, "2026");
        assert_eq!(dataset.titles[0].text, "One");
    }

    #[test]
    fn names_are_complete_without_their_parts() {
        let dataset = read_resource(
            r#"<creators>
                <creator><creatorName nameType="Personal">Doe, Jane</creatorName></creator>
                <creator><creatorName>GFZ Data Services</creatorName></creator>
            </creators>"#,
        );
        let person = dataset.authors[0].party.person().unwrap();
        assert_eq!((&*person.last_name, &*person.first_name), ("Doe", "Jane"));
        let institution = &dataset.authors[1].party;
        assert!(!institution.is_person());
        assert_eq!(institution.display_name(), "GFZ Data Services");
    }

    #[test]
    fn an_author_who_is_a_contact_keeps_the_place_among_the_contributors() {
        let person = |last_name: &str| {
            Party::Person(Person {
                last_name: last_name.to_owned(),
                first_name: "Jo".to_owned(),
                orcid: String::new(),
            })
        };
        let contributor = |last_name: &str, roles: &[Role], email: &str| Contributor {
            party: person(last_name),
            affiliations: Vec::new(),
            roles: roles.to_vec(),
            reachability: Reachability {
                email: email.to_owned(),
                website: String::new(),
            },
        };
        let mut author = Author::new(person("Celik"));
        author.is_contact = true;
        author.reachability.email = "jo@example.org".to_owned();
        let berg = contributor("Berg", &[Role::Editor], "");
        for contributors in [
            vec![berg.clone(), contributor("Celik", &[Role::Editor], "")],
            // The second address belongs to the second entry.
            vec![
                berg.clone(),
                contributor(
                    "Celik",
                    &[Role::ContactPerson, Role::Editor],
                    "celik@example.org",
                ),
                contributor("Aydin", &[Role::ContactPerson], "aydin@example.org"),
            ],
            vec![
                contributor("Celik", &[Role::ContactPerson], "celik@example.org"),
                berg,
            ],
        ] {
            let dataset = Dataset {
                authors: vec![author.clone()],
                contributors,
                ..Dataset::default()
            };
            let context = crate::export::Context::new("2026-12-24");
            let loaded = read(&crate::export::envelope(&dataset, &context)).unwrap();
            assert_eq!(loaded.dataset.authors, dataset.authors);
            assert_eq!(loaded.dataset.contributors, dataset.contributors);
        }
    }

    #[test]
    fn an_institution_keeps_its_own_ror_id() {
        let loaded = read(
            r#"<resource xmlns="http://datacite.org/schema/kernel-4"><creators>
                <creator>
                    <creatorName nameType="Organizational">GFZ Data Services</creatorName>
                    <nameIdentifier nameIdentifierScheme="ISNI">0000000121832885</nameIdentifier>
                    <nameIdentifier nameIdentifierScheme="ROR"
                        schemeURI="https://ror.org">https://ror.org/04z8jg394</nameIdentifier>
                    <nameIdentifier nameIdentifierScheme="ROR">04z8jg394</nameIdentifier>
                    <nameIdentifier nameIdentifierScheme="ROR">02feahw73</nameIdentifier>
                </creator>
                <creator>
                    <creatorName nameType="Personal">Doe, Jane</creatorName>
                    <nameIdentifier nameIdentifierScheme="ROR">00f7hpc57</nameIdentifier>
                </creator>
            </creators></resource>"#,
        )
        .unwrap();
        let expected = Party::Institution(Institution {
            name: "GFZ Data Services".to_owned(),
            ror: "04z8jg394".to_owned(),
        });
        assert_eq!(loaded.dataset.authors[0].party, expected);
        let left_out: Vec<_> = (loaded.left_out.iter())
            .map(|entry| (entry.detail, &*entry.values))
            .collect();
        let expected = [
            "0000000121832885 (ISNI)",
            "02feahw73 (ROR)",
            "00f7hpc57 (ROR)",
        ];
        let expected = expected.map(str::to_owned);
        assert_eq!(left_out, [(Detail::NameIdentifiers, &expected[..])]);
    }

    #[test]
    fn repeated_institutions_share_their_ror_id() {
        let contributor = |role: &str, ror: &str| {
            format!(
                r#"<contributor contributorType="{role}">
                    <contributorName nameType="Organizational">GFZ</contributorName>{ror}
                </contributor>"#
            )
        };
        let id = |id: &str| {
            format!(r#"<nameIdentifier nameIdentifierScheme="ROR">{id}</nameIdentifier>"#)
        };
        let dataset = read_resource(&format!(
            "<contributors>{}{}{}</contributors>",
            contributor("Distributor", ""),
            contributor("Sponsor", &id("https://ror.org/04z8jg394")),
            // Another institution with the same name
            contributor("DataManager", &id("02feahw73")),
        ));
        let found: Vec<_> = (dataset.contributors.iter())
            .map(|entry| (entry.party.identifier(), &*entry.roles))
            .collect();
        assert_eq!(
            found,
            [
                ("04z8jg394", &[Role::Distributor, Role::Sponsor][..]),
                ("02feahw73", &[Role::DataManager][..])
            ]
        );
    }

    #[test]
    fn only_ror_identifies_an_affiliation() {
        let dataset = read_resource(
            r#"<creators><creator>
                <creatorName nameType="Personal">Doe, Jane</creatorName>
                <affiliation affiliationIdentifier="https://ror.org/04z8jg394"
                    affiliationIdentifierScheme="ROR">GFZ</affiliation>
                <affiliation affiliationIdentifier="grid.23731.34"
                    affiliationIdentifierScheme="GRID">GFZ</affiliation>
                <affiliation affiliationIdentifier="https://isni.org/isni/0000000121832885"
                    affiliationIdentifierScheme="ISNI">DataCite</affiliation>
            </creator></creators>"#,
        );
        let affiliations = &dataset.authors[0].affiliations;
        let found: Vec<_> = affiliations.iter().map(|a| (&*a.name, &*a.ror)).collect();
        assert_eq!(found, [("GFZ", "04z8jg394"), ("GFZ", ""), ("DataCite", "")]);
    }

    #[test]
    fn older_spellings_are_understood() {
        let dataset = read_resource(
            r#"<descriptions>
                <description descriptionType="TechnicalInformation">one<br/>two</description>
            </descriptions>
            <relatedIdentifiers>
                <relatedIdentifier relatedIdentifierType="DOI" relationType="Is Cited By"
                    >https://doi.org/10.1000/1</relatedIdentifier>
            </relatedIdentifiers>"#,
        );
        assert_eq!(
            dataset.description(DescriptionType::TechnicalInfo),
            Some("one\ntwo")
        );
        assert_eq!(dataset.related_works[0].identifier, "10.1000/1");
        assert_eq!(
            dataset.related_works[0].relation,
            Some(RelationType::IsCitedBy)
        );
    }
}
