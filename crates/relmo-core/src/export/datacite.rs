//! DataCite Metadata Schema 4.7.

use super::{Context, PUBLISHER};
use crate::coverage::Coverage;
use crate::dataset::{Affiliation, Author, Dataset, Funding, Keyword, Laboratory, License, Party};
use crate::ror;
use crate::vocabulary::{FunderIdType, RelationType, Role, TitleType};
use crate::xml::Element;

/// Expects a normalized dataset.
pub fn resource(dataset: &Dataset, context: &Context) -> Element {
    Element::new("resource")
        .attribute("xmlns", "http://datacite.org/schema/kernel-4")
        .attribute("xmlns:xsi", "http://www.w3.org/2001/XMLSchema-instance")
        .attribute(
            "xsi:schemaLocation",
            "http://datacite.org/schema/kernel-4 https://schema.datacite.org/meta/kernel-4.7/metadata.xsd",
        )
        .child(Element::with_text("identifier", &dataset.doi).attribute("identifierType", "DOI"))
        .child(Element::new("creators").children(dataset.authors.iter().map(creator)))
        .child(titles(dataset))
        .child(Element::with_text("publisher", PUBLISHER).attribute("xml:lang", "en"))
        .child(Element::with_text("publicationYear", &dataset.year))
        .child(resource_type(dataset))
        .child(subjects(dataset))
        .child(contributors(dataset))
        .child(dates(dataset, context))
        .child(Element::with_text("language", &dataset.language))
        .children(related_identifiers(dataset))
        .children(optional("version", &dataset.version))
        .children(dataset.license.as_ref().map(rights))
        .child(descriptions(dataset))
        .child(Element::new("geoLocations").children(dataset.coverages.iter().map(geo_location)))
        .children(funding_references(&dataset.funding))
        .children(formats(dataset))
}

/// The element, unless there is nothing to say.
pub(super) fn optional(name: &'static str, text: &str) -> Option<Element> {
    (!text.is_empty()).then(|| Element::with_text(name, text))
}

trait OptionalAttribute {
    fn optional_attribute(self, name: &'static str, value: &str) -> Self;
}

impl OptionalAttribute for Element {
    fn optional_attribute(self, name: &'static str, value: &str) -> Self {
        if value.is_empty() {
            self
        } else {
            self.attribute(name, value)
        }
    }
}

fn creator(author: &Author) -> Element {
    Element::new("creator")
        .children(name(&author.party, "creatorName"))
        .children((author.affiliations.iter()).map(|entry| affiliation(entry, "https://ror.org/")))
}

/// Name and ORCID of a person, or the name of an institution.
fn name(party: &Party, element: &'static str) -> Vec<Element> {
    let (display_name, name_type) = match party {
        Party::Person(person) if person.display_name().is_empty() => {
            (person.orcid.clone(), "Personal")
        }
        Party::Person(person) => (person.display_name(), "Personal"),
        Party::Institution(institution) => (institution.name.clone(), "Organizational"),
    };
    let mut elements =
        vec![Element::with_text(element, display_name).attribute("nameType", name_type)];
    let identifier = |id: &str, scheme: &str, uri: &str| {
        Element::with_text("nameIdentifier", id)
            .attribute("nameIdentifierScheme", scheme)
            .attribute("schemeURI", uri)
    };
    match party {
        Party::Person(person) => {
            elements.extend(optional("givenName", &person.first_name));
            elements.extend(optional("familyName", &person.last_name));
            if !person.orcid.is_empty() {
                elements.push(identifier(&person.orcid, "ORCID", "https://orcid.org/"));
            }
        }
        // As in DataCite's examples and in ERNIE
        Party::Institution(institution) => {
            if !institution.ror.is_empty() {
                let address = ror::address(&institution.ror);
                elements.push(identifier(&address, "ROR", "https://ror.org"));
            }
        }
    }
    elements
}

/// ELMO writes the address of ROR without the last slash for everyone but the creators.
const CONTRIBUTOR_ROR: &str = "https://ror.org";

fn contributor_affiliations(affiliations: &[Affiliation]) -> impl Iterator<Item = Element> {
    (affiliations.iter()).map(|entry| affiliation(entry, CONTRIBUTOR_ROR))
}

fn affiliation(affiliation: &Affiliation, scheme_uri: &str) -> Element {
    let element = Element::with_text("affiliation", &affiliation.name);
    if affiliation.ror.is_empty() {
        return element;
    }
    element
        .attribute("affiliationIdentifierScheme", "ROR")
        .attribute("schemeURI", scheme_uri)
        .attribute("affiliationIdentifier", ror::address(&affiliation.ror))
}

fn titles(dataset: &Dataset) -> Element {
    Element::new("titles").children(dataset.titles.iter().map(|title| {
        let element = Element::with_text("title", &title.text);
        match title.kind {
            TitleType::MainTitle => element.attribute("xml:lang", "en"),
            kind => element.attribute("titleType", kind.as_str()),
        }
    }))
}

fn resource_type(dataset: &Dataset) -> Element {
    let (general, label) = match dataset.resource_type {
        Some(resource_type) => (resource_type.as_str(), resource_type.label()),
        None => ("", String::new()),
    };
    Element::with_text("resourceType", label).attribute("resourceTypeGeneral", general)
}

fn subjects(dataset: &Dataset) -> Element {
    let from_thesaurus = |keyword: &Keyword| {
        Element::with_text("subject", &keyword.text)
            .optional_attribute("subjectScheme", &keyword.scheme)
            .optional_attribute("schemeURI", &keyword.scheme_uri)
            .optional_attribute("valueURI", &keyword.id)
            .optional_attribute("xml:lang", &keyword.language)
    };
    let free = |keyword: &String| Element::with_text("subject", keyword);
    Element::new("subjects")
        .children(dataset.keywords.iter().map(from_thesaurus))
        .children(dataset.free_keywords.iter().map(free))
}

fn contributors(dataset: &Dataset) -> Element {
    let contacts = dataset.authors.iter().filter(|author| author.is_contact);
    Element::new("contributors")
        .children(contacts.map(|author| {
            Element::new("contributor")
                .attribute("contributorType", Role::ContactPerson.as_str())
                .children(name(&author.party, "contributorName"))
                .children(contributor_affiliations(&author.affiliations))
        }))
        .children(dataset.contributors.iter().flat_map(|contributor| {
            let entry = |role: &str| {
                Element::new("contributor")
                    .optional_attribute("contributorType", role)
                    .children(name(&contributor.party, "contributorName"))
                    .children(contributor_affiliations(&contributor.affiliations))
            };
            // Only a file that is not finished lacks the role. It must not get lost there,
            // and nobody should find another one in the form later.
            let without_role = contributor.roles.is_empty().then(|| entry(""));
            // DataCite wants one entry per role.
            let roles = contributor.roles.iter().map(|role| entry(role.as_str()));
            roles.chain(without_role).collect::<Vec<_>>()
        }))
        .children(dataset.laboratories.iter().map(laboratory))
}

fn laboratory(laboratory: &Laboratory) -> Element {
    let institution = Affiliation {
        name: laboratory.affiliation.clone(),
        ror: laboratory.ror.clone(),
    };
    Element::new("contributor")
        .attribute("contributorType", Role::HostingInstitution.as_str())
        .child(
            Element::with_text("contributorName", &laboratory.name)
                .attribute("nameType", "Organizational"),
        )
        .children(
            optional("nameIdentifier", &laboratory.id)
                .map(|id| id.attribute("nameIdentifierScheme", "labid")),
        )
        .children(
            (!institution.name.is_empty()).then(|| affiliation(&institution, CONTRIBUTOR_ROR)),
        )
}

fn dates(dataset: &Dataset, context: &Context) -> Element {
    let date = |kind: &'static str, text: &str| {
        optional("date", text).map(|date| date.attribute("dateType", kind))
    };
    let periods = dataset.coverages.iter().filter_map(Coverage::period);
    Element::new("dates")
        .children(date("Available", &dataset.embargo_until))
        .children(periods.filter_map(|period| date("Coverage", &period)))
        .children(date("Created", &dataset.date_created))
        .children((context.submitted.as_deref()).and_then(|day| date("Submitted", day)))
}

fn related_identifiers(dataset: &Dataset) -> Option<Element> {
    let related = |identifier: &str, kind: &'static str, relation: &'static str| {
        Element::with_text("relatedIdentifier", identifier)
            .optional_attribute("relatedIdentifierType", kind)
            .optional_attribute("relationType", relation)
    };
    let works = dataset.related_works.iter().map(|work| {
        let kind = work.identifier_type.map_or("", |kind| kind.as_str());
        let relation = work.relation.map_or("", |relation| relation.as_str());
        related(&work.identifier, kind, relation)
    });
    let instruments = dataset.instruments.iter().map(|instrument| {
        related(
            &instrument.pid,
            instrument.pid_type.as_str(),
            RelationType::IsCollectedBy.as_str(),
        )
    });
    let identifiers: Vec<_> = works.chain(instruments).collect();
    (!identifiers.is_empty()).then(|| Element::new("relatedIdentifiers").children(identifiers))
}

fn formats(dataset: &Dataset) -> Option<Element> {
    let format = dataset.gravity.as_ref()?.file_format?;
    Some(Element::new("formats").child(Element::with_text("format", format.as_str())))
}

fn rights(license: &License) -> Element {
    Element::new("rightsList").child(
        Element::with_text("rights", &license.name)
            .optional_attribute("rightsURI", &license.uri)
            .optional_attribute("rightsIdentifier", &license.identifier)
            .optional_attribute("rightsIdentifierScheme", &license.scheme)
            .optional_attribute("schemeURI", &license.scheme_uri),
    )
}

fn descriptions(dataset: &Dataset) -> Element {
    Element::new("descriptions").children(dataset.descriptions.iter().map(|description| {
        Element::with_text("description", &description.text)
            .attribute("descriptionType", description.kind.as_str())
            .attribute("xml:lang", "en")
    }))
}

fn geo_location(coverage: &Coverage) -> Element {
    let coordinates = |parts: [(&'static str, &String); 2]| {
        parts.map(|(name, value)| Element::with_text(name, value))
    };
    let area = if !coverage.has_coordinates() {
        None
    } else if coverage.is_point() {
        Some(Element::new("geoLocationPoint").children(coordinates([
            ("pointLongitude", &coverage.lng_min),
            ("pointLatitude", &coverage.lat_min),
        ])))
    } else {
        let east_west = coordinates([
            ("westBoundLongitude", &coverage.lng_min),
            ("eastBoundLongitude", &coverage.lng_max),
        ]);
        let north_south = coordinates([
            ("southBoundLatitude", &coverage.lat_min),
            ("northBoundLatitude", &coverage.lat_max),
        ]);
        Some(
            Element::new("geoLocationBox")
                .children(east_west)
                .children(north_south),
        )
    };
    Element::new("geoLocation")
        .children(optional("geoLocationPlace", &coverage.description))
        .children(area)
}

fn funding_references(funding: &[Funding]) -> Option<Element> {
    let reference = |funding: &Funding| {
        let award_number = (!funding.award_number.is_empty() || !funding.award_uri.is_empty())
            .then(|| {
                Element::with_text("awardNumber", &funding.award_number)
                    .optional_attribute("awardURI", &funding.award_uri)
            });
        Element::new("fundingReference")
            .child(Element::with_text("funderName", &funding.funder))
            .children(funder_identifier(funding))
            .children(award_number)
            .children(optional("awardTitle", &funding.award_title))
    };
    (!funding.is_empty())
        .then(|| Element::new("fundingReferences").children(funding.iter().map(reference)))
}

fn funder_identifier(funding: &Funding) -> Option<Element> {
    let kind = funding.funder_id_type?;
    let id = &funding.funder_id;
    let (scheme_uri, id) = match kind {
        FunderIdType::Ror => ("https://ror.org/", id.clone()),
        FunderIdType::CrossrefFunderId if id.bytes().all(|byte| byte.is_ascii_digit()) => (
            "https://www.crossref.org/services/funder-registry/",
            format!("https://doi.org/10.13039/{id}"),
        ),
        _ => ("", id.clone()),
    };
    Some(
        Element::with_text("funderIdentifier", id)
            .optional_attribute("schemeURI", scheme_uri)
            .attribute("funderIdentifierType", kind.as_str()),
    )
}
