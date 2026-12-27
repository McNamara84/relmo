//! ISO 19115 in the encoding of ISO 19139.
//!
//! DataCite has no place for the email addresses of contacts, so files need this
//! part to be complete.

use super::Context;
use crate::coverage::Coverage;
use crate::dataset::{Affiliation, Author, Dataset, Keyword, Party, Reachability, Title};
use crate::thesaurus::msl_vocabulary;
use crate::vocabulary::{DescriptionType, KeywordThesaurus, RelationType, TitleType};
use crate::xml::Element;

const CODE_LISTS: &str = "http://www.isotc211.org/2005/resources/Codelist/gmxCodelists.xml";
const OLD_CODE_LISTS: &str = "http://www.isotc211.org/2005/resources/codeList.xml";
/// The database that defines names such as `Europe/Berlin`.
pub(crate) const TIME_ZONES: &str = "https://www.iana.org/time-zones";
const REPOSITORY: &str = "GFZ Helmholtz Centre for Geosciences";

/// Expects a normalized dataset. Leaves out what the dataset does not contain.
pub fn metadata(dataset: &Dataset, context: &Context) -> Element {
    // Without a DOI, there is neither an identifier nor a page to download the data from.
    let doi = Some(dataset.doi.as_str()).filter(|doi| !doi.is_empty());
    Element::new("MD_Metadata")
        .attribute("xmlns", "http://www.isotc211.org/2005/gmd")
        .attribute("xmlns:gco", "http://www.isotc211.org/2005/gco")
        .attribute("xmlns:gml", "http://www.opengis.net/gml")
        .attribute("xmlns:xlink", "http://www.w3.org/1999/xlink")
        .attribute("xmlns:xsi", "http://www.w3.org/2001/XMLSchema-instance")
        .attribute(
            "xsi:schemaLocation",
            "http://www.isotc211.org/2005/gmd http://www.isotc211.org/2005/gmd/gmd.xsd",
        )
        .children(doi.map(|doi| string("fileIdentifier", &format!("doi:{doi}"))))
        .children((!dataset.language.is_empty()).then(|| {
            Element::new("language").child(
                Element::with_text("LanguageCode", &dataset.language)
                    .attribute("codeList", "http://www.loc.gov/standards/iso639-1/")
                    .attribute("codeListValue", &dataset.language),
            )
        }))
        .child(character_set())
        .child(nest(["hierarchyLevel"], scope_code().text("dataset")))
        .child(repository(context))
        .child(date("dateStamp", &context.today))
        .child(nest(
            [
                "referenceSystemInfo",
                "MD_ReferenceSystem",
                "referenceSystemIdentifier",
                "RS_Identifier",
            ],
            string("code", "urn:ogc:def:crs:EPSG:4326"),
        ))
        .child(nest(
            ["identificationInfo"],
            identification(dataset, context),
        ))
        .children(doi.map(distribution))
        .child(nest(
            [
                "dataQualityInfo",
                "DQ_DataQuality",
                "scope",
                "DQ_Scope",
                "level",
            ],
            scope_code(),
        ))
}

/// Puts an element into a chain of others, the first one being the outermost.
fn nest<const N: usize>(names: [&'static str; N], inner: Element) -> Element {
    names
        .into_iter()
        .rev()
        .fold(inner, |element, name| Element::new(name).child(element))
}

fn string(name: &'static str, text: &str) -> Element {
    Element::new(name).child(Element::with_text("gco:CharacterString", text))
}

fn optional_string(name: &'static str, text: &str) -> Option<Element> {
    (!text.is_empty()).then(|| string(name, text))
}

fn date(name: &'static str, text: &str) -> Element {
    Element::new(name).child(Element::with_text("gco:Date", text))
}

/// A required element without content, and the reason for that.
fn nil(name: &'static str, reason: &str) -> Element {
    Element::new(name).attribute("gco:nilReason", reason)
}

/// ISO requires this element, but a draft may lack the text.
fn required_string(name: &'static str, text: Option<&str>) -> Element {
    match text {
        Some(text) if !text.is_empty() => string(name, text),
        _ => nil(name, "missing"),
    }
}

/// An entry of a code list without a text.
fn code(name: &'static str, lists: &str, value: &str) -> Element {
    Element::new(name)
        .attribute("codeList", format!("{lists}#{name}"))
        .attribute("codeListValue", value)
}

fn character_set() -> Element {
    nest(
        ["characterSet"],
        code("MD_CharacterSetCode", OLD_CODE_LISTS, "utf8"),
    )
}

fn scope_code() -> Element {
    code("MD_ScopeCode", CODE_LISTS, "dataset")
}

fn role(value: &'static str) -> Element {
    nest(["role"], code("CI_RoleCode", CODE_LISTS, value).text(value))
}

fn purpose() -> Element {
    nest(
        ["function"],
        code("CI_OnLineFunctionCode", CODE_LISTS, "information").text("information"),
    )
}

fn linkage(address: &str) -> Element {
    nest(["linkage"], Element::with_text("URL", address))
}

fn typed_date(text: Option<&str>, kind: &'static str) -> Element {
    let Some(text) = text.filter(|text| !text.is_empty()) else {
        return nil("date", "missing");
    };
    let day = Element::new("CI_Date")
        // Some thesauri also give the time, which has no place here.
        .child(date("date", text.get(..10).unwrap_or(text)))
        .child(nest(
            ["dateType"],
            code("CI_DateTypeCode", CODE_LISTS, kind).text(kind),
        ));
    nest(["date"], day)
}

fn repository(context: &Context) -> Element {
    let page = Element::new("CI_OnlineResource")
        .child(linkage("https://www.gfz.de/"))
        .child(string("name", REPOSITORY))
        .child(string("description", REPOSITORY))
        .child(purpose());
    let contact = Element::new("CI_Contact")
        .child(email(&context.repository_email))
        .child(nest(["onlineResource"], page));
    let party = Element::new("CI_ResponsibleParty")
        .child(string("organisationName", REPOSITORY))
        .child(nest(["contactInfo"], contact))
        .child(role("pointOfContact"));
    nest(["contact"], party)
}

fn email(address: &str) -> Element {
    nest(
        ["address", "CI_Address"],
        string("electronicMailAddress", address),
    )
}

fn identification(dataset: &Dataset, context: &Context) -> Element {
    let license = dataset.license.as_ref().map(|license| {
        let constraints = nest(["MD_Constraints"], string("useLimitation", &license.name));
        let mut element = Element::new("resourceConstraints");
        if !license.uri.is_empty() {
            element = element.attribute("xlink:href", &license.uri);
        }
        element.child(constraints)
    });
    let license_name = dataset
        .license
        .as_ref()
        .map(|license| license.name.as_str());
    let access = Element::new("MD_LegalConstraints")
        .child(nest(
            ["accessConstraints"],
            code("MD_RestrictionCode", OLD_CODE_LISTS, "otherRestrictions"),
        ))
        .children(license_name.and_then(|name| optional_string("otherConstraints", name)));
    let classification = code("MD_ClassificationCode", OLD_CODE_LISTS, "unclassified");

    Element::new("MD_DataIdentification")
        .child(nest(["citation"], citation(dataset)))
        .child(required_string(
            "abstract",
            dataset.description(DescriptionType::Abstract),
        ))
        .children(contacts(dataset))
        .children(keywords(dataset, context))
        .children(license)
        .child(nest(["resourceConstraints"], access))
        .child(nest(
            [
                "resourceConstraints",
                "MD_SecurityConstraints",
                "classification",
            ],
            classification,
        ))
        .children(related_works(dataset))
        .child(required_string("language", Some(&dataset.language)))
        .child(character_set())
        .child(nest(
            ["topicCategory"],
            Element::with_text("MD_TopicCategoryCode", "geoscientificInformation"),
        ))
        .children(dataset.coverages.iter().zip(1..).map(extent))
}

fn citation(dataset: &Dataset) -> Element {
    let is_main = |title: &Title| title.kind == TitleType::MainTitle;
    let first = dataset.titles.iter().position(is_main);
    let main_title = first.map(|index| &dataset.titles[index]);
    // A file from elsewhere can have several main titles, ISO has room for one.
    let others = (dataset.titles.iter().enumerate())
        .filter(|(index, title)| Some(*index) != first && title.kind != TitleType::Other)
        .map(|(_, title)| title);
    Element::new("CI_Citation")
        .child(required_string(
            "title",
            main_title.map(|title| title.text.as_str()),
        ))
        .children(others.map(|title| string("alternateTitle", &title.text)))
        .child(typed_date(Some(&dataset.date_created), "creation"))
        .children(dataset.authors.iter().flat_map(cited_author))
}

/// ISO allows one organisation per entry, so a person appears once per affiliation.
fn cited_author(author: &Author) -> Vec<Element> {
    let party = |organisation: Option<&str>| {
        let mut element = Element::new("citedResponsibleParty");
        if let Some(person) = author
            .party
            .person()
            .filter(|person| !person.orcid.is_empty())
        {
            element = element.attribute("xlink:href", format!("http://orcid.org/{}", person.orcid));
        }
        element.child(
            Element::new("CI_ResponsibleParty")
                .children(names(&author.party, organisation))
                .child(role("author")),
        )
    };
    if !author.party.is_person() || author.affiliations.is_empty() {
        return vec![party(None)];
    }
    let affiliations = author.affiliations.iter();
    affiliations.map(|entry| party(Some(&entry.name))).collect()
}

fn names(party: &Party, affiliation: Option<&str>) -> Vec<Element> {
    match party {
        Party::Institution(institution) => vec![string("organisationName", &institution.name)],
        Party::Person(person) => {
            let display_name = person.display_name();
            let name = if display_name.is_empty() {
                &person.orcid
            } else {
                &display_name
            };
            let organisation = affiliation.map(|name| string("organisationName", name));
            let mut names = vec![string("individualName", name)];
            names.extend(organisation);
            names
        }
    }
}

struct Contact<'a> {
    party: &'a Party,
    affiliations: &'a [Affiliation],
    reachability: &'a Reachability,
}

/// Persons with affiliations first, then the other persons, then the institutions, as in ELMO.
fn contacts(dataset: &Dataset) -> Vec<Element> {
    let authors = dataset.authors.iter().filter(|author| author.is_contact);
    let contributors = (dataset.contributors.iter()).filter(|entry| entry.is_contact());
    let mut contacts: Vec<_> = authors
        .map(|author| Contact {
            party: &author.party,
            affiliations: &author.affiliations,
            reachability: &author.reachability,
        })
        .chain(contributors.map(|contributor| Contact {
            party: &contributor.party,
            affiliations: if contributor.party.is_person() {
                &contributor.affiliations
            } else {
                &[]
            },
            reachability: &contributor.reachability,
        }))
        .collect();
    contacts.sort_by_key(|contact| (!contact.party.is_person(), contact.affiliations.is_empty()));
    contacts.iter().flat_map(point_of_contact).collect()
}

fn point_of_contact(contact: &Contact) -> Vec<Element> {
    let Reachability {
        email: address,
        website,
    } = contact.reachability;
    let party = |affiliation: Option<&str>| {
        let page = (!website.is_empty()).then(|| {
            let page = Element::new("CI_OnlineResource")
                .child(linkage(website))
                // ELMO only states the purpose for persons with an affiliation.
                .children(affiliation.map(|_| purpose()));
            nest(["onlineResource"], page)
        });
        let mut party =
            Element::new("CI_ResponsibleParty").children(names(contact.party, affiliation));
        if !address.is_empty() || page.is_some() {
            let info = Element::new("CI_Contact")
                .children((!address.is_empty()).then(|| email(address)))
                .children(page);
            party = party.child(nest(["contactInfo"], info));
        }
        nest(["pointOfContact"], party.child(role("pointOfContact")))
    };
    if contact.affiliations.is_empty() {
        return vec![party(None)];
    }
    let affiliations = contact.affiliations.iter();
    affiliations.map(|entry| party(Some(&entry.name))).collect()
}

/// One group for each thesaurus and one for the free keywords. The multi-scale laboratories
/// have several vocabularies, and each of them has several versions.
fn keywords(dataset: &Dataset, context: &Context) -> Vec<Element> {
    let mut groups: Vec<((KeywordThesaurus, &str), Vec<&Keyword>)> = Vec::new();
    for keyword in &dataset.keywords {
        let vocabulary = msl_vocabulary(&keyword.id).or(msl_vocabulary(&keyword.scheme_uri));
        let address = vocabulary.map_or("", |(address, _)| address);
        let group = (keyword.thesaurus, address);
        match groups.iter_mut().find(|(known, _)| *known == group) {
            Some((_, keywords)) => keywords.push(keyword),
            None => groups.push((group, vec![keyword])),
        }
    }
    let from_thesauri = groups.into_iter().map(|((thesaurus, address), keywords)| {
        let version = msl_vocabulary(address).map(|(_, version)| version);
        let updated = (context.thesaurus_updates.get(&thesaurus))
            .filter(|_| version.is_none() || version == context.msl_version.as_deref());
        let identifier = Element::new("MD_Identifier").children(optional_string("code", address));
        let citation = Element::new("CI_Citation")
            .child(string("title", thesaurus_title(thesaurus)))
            .child(typed_date(updated.map(String::as_str), "lastUpdate"))
            .children(version.map(|version| string("edition", version)))
            .children(version.map(|_| nest(["identifier"], identifier)));
        Element::new("MD_Keywords")
            .children((keywords.iter()).map(|keyword| string("keyword", &keyword.text)))
            .child(nest(["thesaurusName"], citation))
    });
    let free = &dataset.free_keywords;
    let free = (!free.is_empty()).then(|| {
        Element::new("MD_Keywords").children(free.iter().map(|text| string("keyword", text)))
    });
    (from_thesauri.chain(free))
        .map(|group| nest(["descriptiveKeywords"], group))
        .collect()
}

fn thesaurus_title(thesaurus: KeywordThesaurus) -> &'static str {
    match thesaurus {
        KeywordThesaurus::Science => "NASA/GCMD Earth Science Keywords",
        KeywordThesaurus::Platforms => "NASA/GCMD Earth Platforms Keywords",
        KeywordThesaurus::Instruments => "NASA/GCMD Instruments",
        KeywordThesaurus::Msl => "EPOS MSL vocabulary",
        KeywordThesaurus::Chronostratigraphy => "International Chronostratigraphic Chart",
        KeywordThesaurus::Gemet => "GEMET - GEneral Multilingual Environmental Thesaurus",
    }
}

fn related_works(dataset: &Dataset) -> Vec<Element> {
    let related = |identifier: &str, kind: &str, relation: RelationType| {
        let identifier = Element::new("RS_Identifier")
            .child(string("code", identifier))
            .children(optional_string("codeSpace", kind));
        let association = Element::with_text("DS_AssociationTypeCode", relation.as_str())
            .attribute("codeList", "http://datacite.org/schema/kernel-4")
            .attribute("codeListValue", relation.as_str());
        let information = Element::new("MD_AggregateInformation")
            .child(nest(["aggregateDataSetIdentifier"], identifier))
            .child(nest(["associationType"], association));
        nest(["aggregationInfo"], information)
    };
    let works = dataset.related_works.iter().filter_map(|work| {
        let kind = work.identifier_type.map_or("", |kind| kind.as_str());
        let relation = work.relation.filter(|_| !work.identifier.is_empty())?;
        Some(related(&work.identifier, kind, relation))
    });
    let instruments = dataset.instruments.iter().map(|instrument| {
        let kind = instrument.pid_type.as_str();
        related(&instrument.pid, kind, RelationType::IsCollectedBy)
    });
    works.chain(instruments).collect()
}

fn extent((coverage, number): (&Coverage, usize)) -> Element {
    let bound =
        |name: &'static str, value: &str| nest([name], Element::with_text("gco:Decimal", value));
    // A point becomes a box without an extent.
    let or =
        |value: &str, fallback: &str| if value.is_empty() { fallback } else { value }.to_owned();
    let bounds = coverage.shape().map(|_| {
        let area = Element::new("EX_GeographicBoundingBox")
            .child(bound("westBoundLongitude", &coverage.lng_min))
            .child(bound(
                "eastBoundLongitude",
                &or(&coverage.lng_max, &coverage.lng_min),
            ))
            .child(bound("southBoundLatitude", &coverage.lat_min))
            .child(bound(
                "northBoundLatitude",
                &or(&coverage.lat_max, &coverage.lat_min),
            ));
        nest(["geographicElement"], area)
    });
    let period = coverage.period().map(|_| {
        let position = |name: &'static str, text: String| {
            let element = Element::new(name);
            if text.is_empty() {
                element.attribute("indeterminatePosition", "unknown")
            } else {
                element.text(text)
            }
        };
        let zone = (!coverage.zone.is_empty()).then(|| {
            Element::with_text("gml:name", &coverage.zone).attribute("codeSpace", TIME_ZONES)
        });
        let period = Element::new("gml:TimePeriod")
            .attribute("gml:id", format!("timePeriod-{number}"))
            .children(zone)
            .child(position("gml:beginPosition", coverage.start()))
            .child(position("gml:endPosition", coverage.end()));
        nest(["temporalElement", "EX_TemporalExtent", "extent"], period)
    });
    let extent = Element::new("EX_Extent")
        .children(optional_string("description", &coverage.description))
        .children(bounds)
        .children(period);
    nest(["extent"], extent)
}

fn distribution(doi: &str) -> Element {
    let page = Element::new("CI_OnlineResource")
        .child(linkage(&format!("http://doi.org/{doi}")))
        .child(string("protocol", "WWW:LINK-1.0-http--link"))
        .child(string("name", "Download"))
        .child(string("description", "Download"))
        .child(purpose());
    nest(
        [
            "distributionInfo",
            "MD_Distribution",
            "transferOptions",
            "MD_DigitalTransferOptions",
            "onLine",
        ],
        page,
    )
}
