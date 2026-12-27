//! The metadata format of ICGEM: DataCite and the description of the model side by side.
//!
//! The schema is at <https://github.com/Daetha/ICGEMxsd>.

use super::Context;
use super::datacite::{self, optional};
use crate::dataset::{Dataset, Party, Reachability};
use crate::gravity::{DataSource, Density, GravityModel, ModelType, SourceType};
use crate::vocabulary::DescriptionType;
use crate::xml::{Element, Node};

/// Stands in for the DOI until there is one, because the schema of DataCite does not accept
/// an empty one.
pub(crate) const DOI_PLACEHOLDER: &str = "10.5072/placeholder";

/// `public` is the version of the dataset for DataCite.
///
/// Expects normalized datasets.
pub fn envelope(mut public: Dataset, dataset: &Dataset, context: &Context) -> Element {
    if public.doi.is_empty() {
        public.doi = DOI_PLACEHOLDER.to_owned();
    }
    let mut resource = datacite::resource(&public, context);
    // Namespaces and schemas belong to the envelope here.
    resource.attributes.clear();
    Element::new("grav:envelope")
        .attribute("xmlns:grav", "http://icgem.gfz.de/schema")
        .attribute("xmlns:dace", "http://datacite.org/schema/kernel-4")
        .attribute("xmlns:xsi", "http://www.w3.org/2001/XMLSchema-instance")
        .attribute(
            "xsi:schemaLocation",
            "http://icgem.gfz.de/schema http://icgem.gfz.de/schema/icgemSchemaBase.xsd",
        )
        .child(with_prefix(resource, "dace"))
        .child(with_prefix(product(dataset), "grav"))
}

/// The part that describes the model, without prefixes.
///
/// Expects a normalized dataset.
pub(crate) fn product(dataset: &Dataset) -> Element {
    Element::new("globalGravityProduct")
        .children(contacts(dataset))
        .children(dataset.gravity.as_ref().map(|it| model(it, dataset)))
        .children((dataset.gravity.iter()).flat_map(|it| it.sources.iter().flat_map(sources)))
        .children(descriptions(dataset))
}

fn with_prefix(mut element: Element, prefix: &str) -> Element {
    element.name = format!("{prefix}:{}", element.name).into();
    let children = element.children.into_iter().map(|node| match node {
        Node::Element(child) => Node::Element(with_prefix(child, prefix)),
        text => text,
    });
    element.children = children.collect();
    element
}

/// Everybody who can be asked about the model and has an email address.
fn contacts(dataset: &Dataset) -> Option<Element> {
    let authors = (dataset.authors.iter())
        .filter(|author| author.is_contact)
        .map(|author| contact(&author.party, "", &author.reachability));
    let contributors = (dataset.contributors.iter())
        .filter(|contributor| contributor.is_contact())
        .map(|contributor| {
            let affiliations = &contributor.affiliations;
            let ror = affiliations.iter().map(|affiliation| &affiliation.ror);
            let ror = ror.into_iter().find(|ror| !ror.is_empty());
            let ror = ror.map_or("", String::as_str);
            contact(&contributor.party, ror, &contributor.reachability)
        });
    let contacts: Vec<_> = authors.chain(contributors).flatten().collect();
    (!contacts.is_empty()).then(|| Element::new("contacts").children(contacts))
}

/// `ror` is the identifier of the first affiliation. It stands for an institution that has
/// none of its own. A person has an ORCID.
fn contact(party: &Party, ror: &str, reachability: &Reachability) -> Option<Element> {
    if reachability.email.is_empty() {
        return None;
    }
    let (name_type, id, id_type) = match party {
        Party::Person(person) => ("Personal", person.orcid.as_str(), "ORCID"),
        Party::Institution(institution) => {
            let own = institution.ror.as_str();
            let ror = if own.is_empty() { ror } else { own };
            ("Organizational", ror, "ROR")
        }
    };
    let name = match party.display_name() {
        name if name.is_empty() => id.to_owned(),
        name => name,
    };
    Some(
        Element::new("contact")
            .child(Element::with_text("nameType", name_type))
            .child(Element::with_text("name", name))
            .children(optional("identifier", id))
            .children((!id.is_empty()).then(|| Element::with_text("identifierType", id_type)))
            .child(Element::with_text("address", &reachability.email))
            .children(optional("onlineResource", &reachability.website)),
    )
}

fn model(model: &GravityModel, dataset: &Dataset) -> Element {
    let name = |value: Option<&'static str>| value.unwrap_or_default();
    Element::new("harmonicCoefficientsModel")
        .children(optional("modelName", &model.name))
        .children(optional("publicationYear", &dataset.year))
        .children(optional(
            "modelType",
            name(model.kind.map(|it| it.as_str())),
        ))
        .children(optional(
            "mathematicalRepresentation",
            name(model.representation.map(|it| it.as_str())),
        ))
        .children(optional("celestialBody", model.celestial_body.as_str()))
        .children(optional(
            "fileFormat",
            name(model.file_format.map(|it| it.as_str())),
        ))
        .children(optional(
            "tideSystem",
            name(model.tide_system.map(|it| it.as_str())),
        ))
        .children(optional("degreeOrderMax", &model.degree))
        .children(optional("radius", &model.radius))
        .children(optional("earthGravityConstant", &model.gravity_constant))
        .children(optional("errors", name(model.errors.map(|it| it.as_str()))))
        .children(optional("errorHandling", &model.error_handling))
        .children(match model.kind {
            Some(ModelType::Temporal) => Some(temporal(model)),
            Some(ModelType::Topographic) => Some(topography(model)),
            _ => (model.time_variable_coefficients.as_ref()).map(|text| {
                Element::new("staticModelProperties")
                    .child(Element::with_text("infoTimeVariableCoefficients", text))
            }),
        })
        .children(model.is_ellipsoidal().then(|| ellipsoid(model)))
}

fn temporal(model: &GravityModel) -> Element {
    let temporal = &model.temporal;
    let or = |date: &String, missing: &str| match date.as_str() {
        "" => missing.to_owned(),
        date => date.to_owned(),
    };
    let has_period = !(temporal.start.is_empty() && temporal.end.is_empty());
    let period = format!(
        "{}/{}",
        or(&temporal.start, "unknown"),
        or(&temporal.end, "open")
    );
    Element::new("temporalModelProperties")
        .children(has_period.then(|| Element::with_text("temporalCoverage", period)))
        .children(optional("generatingInstitution", &temporal.institution))
        .children(optional("release", &temporal.release))
        .children(
            optional("temporalResolution", &temporal.resolution)
                .map(|days| days.attribute("uom", "d")),
        )
}

fn topography(model: &GravityModel) -> Element {
    let topography = &model.topography;
    let densities = topography.densities();
    // Details without a type are not finished. They are only in files, not in submissions.
    let densities = (densities.into_iter())
        .filter(|(_, density)| **density != Density::default())
        .map(|(domain, density)| {
            Element::new("densityInformation")
                .child(Element::with_text("densityInformationDomain", domain))
                .children(
                    (density.kind)
                        .map(|kind| Element::with_text("densityInformationType", kind.as_str())),
                )
                .children(optional("densityInformationDescription", &density.details))
        });
    Element::new("topographicModelProperties")
        .children((topography.layers).map(|it| Element::with_text("layerApproach", it.as_str())))
        .children(
            (topography.domain).map(|it| Element::with_text("forwardModellingDomain", it.as_str())),
        )
        .children(
            (topography.approximation).map(|it| Element::with_text("approximation", it.as_str())),
        )
        .children(densities)
}

fn ellipsoid(model: &GravityModel) -> Element {
    let ellipsoid = &model.ellipsoid;
    let parameter = ellipsoid.parameter;
    Element::new("ellipsoidalParameters")
        .children(optional("semimajorAxisA", &ellipsoid.semimajor_axis))
        .children(parameter.and_then(|it| optional(it.as_str(), &ellipsoid.value)))
}

/// One entry, or one for each satellite.
fn sources(source: &DataSource) -> Vec<Element> {
    let entry = || {
        Element::new("inputDataSource")
            .attribute("type", source.kind.as_str())
            .child(Element::with_text("description", &source.description))
    };
    let detail = source.detail.map(|detail| detail.as_str());
    let detail = |name: &'static str| detail.map(|detail| Element::with_text(name, detail));
    match source.kind {
        // The schema asks for a name, even if it is not known.
        SourceType::Satellite if source.satellites.is_empty() => {
            vec![entry().child(Element::new("satelliteValueName"))]
        }
        SourceType::Satellite => {
            let satellites = source.satellites.iter().map(|satellite| {
                entry()
                    .child(Element::with_text("satelliteValueName", &satellite.text))
                    .children(optional("satelliteValueUri", &satellite.id))
                    .children(optional("satelliteSchemeName", &satellite.scheme))
                    .children(optional("satelliteSchemeUri", &satellite.scheme_uri))
            });
            satellites.collect()
        }
        SourceType::Ground => vec![entry().children(detail("groundDetail"))],
        SourceType::Altimetry => vec![entry().children(detail("altimetryDetail"))],
        SourceType::Terrain => vec![
            entry().children(detail("elevationTerrainDetail")).children(
                optional("compensationDepth", &source.compensation_depth)
                    .map(|depth| depth.attribute("uom", "m")),
            ),
        ],
        SourceType::Model => vec![
            entry()
                .children(detail("modelDetail"))
                .children(optional("identifier", &source.identifier))
                .children(
                    source
                        .identifier_type
                        .map(|it| Element::with_text("identifierType", it.as_str())),
                )
                .children(optional("name", &source.model_name)),
        ],
    }
}

fn descriptions(dataset: &Dataset) -> Option<Element> {
    let common = |name, kind| (name, dataset.description(kind).unwrap_or_default());
    let texts = dataset
        .gravity
        .iter()
        .flat_map(|model| model.texts.sections());
    let descriptions: Vec<_> = texts
        .map(|(name, text)| (name, text.as_str()))
        .chain([
            common("Abstract", DescriptionType::Abstract),
            common("Other", DescriptionType::Other),
        ])
        .filter_map(|(name, text)| {
            optional("description", text).map(|it| it.attribute("section", name))
        })
        .collect();
    (!descriptions.is_empty()).then(|| Element::new("descriptions").children(descriptions))
}
