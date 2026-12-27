//! Reads the part of a file that describes a model for ICGEM.

use super::split_name;
use crate::dataset::{Dataset, Description, Institution, Keyword, Party, Person, Reachability};
use crate::gravity::{
    Approximation, CelestialBody, DataSource, Density, DensityType, Ellipsoid, EllipsoidParameter,
    Errors, FileFormat, GravityModel, LayerApproach, ModelType, ModellingDomain, Representation,
    SourceDetail, SourceType, Temporal, TideSystem, Topography,
};
use crate::vocabulary::{DescriptionType, IdentifierType, KeywordThesaurus};
use crate::xml::Element;

pub fn contacts(product: &Element) -> Vec<(Party, Reachability)> {
    let contacts = product.first("contacts");
    let contacts = contacts.into_iter().flat_map(|it| it.all("contact"));
    contacts
        .map(|contact| (party(contact), reachability(contact)))
        .collect()
}

/// Until October 2026, the schema had only one contact, and no name for it.
pub fn nameless_contact(product: &Element) -> Option<Reachability> {
    let reachability = reachability(product.first("contact")?);
    (reachability != Reachability::default()).then_some(reachability)
}

fn reachability(contact: &Element) -> Reachability {
    Reachability {
        email: contact.child_content("address"),
        website: contact.child_content("onlineResource"),
    }
}

fn party(contact: &Element) -> Party {
    let name = contact.child_content("name");
    if contact.child_content("nameType") != "Personal" {
        // The identifier may be the one of an affiliation. DataCite says whose it is.
        return Party::Institution(Institution {
            name,
            ..Institution::default()
        });
    }
    let is_orcid = (contact.child_content("identifierType")).eq_ignore_ascii_case("ORCID");
    let orcid = contact.child_content("identifier");
    let orcid = if is_orcid { orcid } else { String::new() };
    // Someone without a name is shown with the ORCID.
    let (last_name, first_name) = if name == orcid {
        Default::default()
    } else {
        split_name(&name)
    };
    Party::Person(Person {
        last_name,
        first_name,
        orcid,
    })
}

/// Adds the model to what the DataCite part of the file says.
pub fn add(dataset: &mut Dataset, product: &Element) {
    let mut model = (product.first("harmonicCoefficientsModel"))
        .map(model)
        .unwrap_or_default();
    model.sources = product.all("inputDataSource").map(source).collect();
    if let Some(descriptions) = product.first("descriptions") {
        // The abstract for DataCite repeats all of these texts.
        (dataset.descriptions).retain(|entry| entry.kind != DescriptionType::Abstract);
        for description in descriptions.all("description") {
            let name = description.get("section");
            let text = description.content();
            if let Some(section) = model.texts.section_mut(name) {
                *section = text;
            } else if let Some(kind) = DescriptionType::parse(name) {
                dataset.descriptions.retain(|entry| entry.kind != kind);
                dataset.descriptions.push(Description { kind, text });
            }
        }
    }
    dataset.gravity = Some(model);
}

fn model(element: &Element) -> GravityModel {
    let text = |name: &str| element.child_content(name);
    let static_model = element.first("staticModelProperties");
    GravityModel {
        kind: ModelType::parse(&text("modelType")),
        representation: Representation::parse(&text("mathematicalRepresentation")),
        file_format: FileFormat::parse(&text("fileFormat")),
        celestial_body: CelestialBody::parse(&text("celestialBody")).unwrap_or_default(),
        name: text("modelName"),
        time_variable_coefficients: static_model
            .map(|it| it.child_content("infoTimeVariableCoefficients")),
        temporal: (element.first("temporalModelProperties"))
            .map(temporal)
            .unwrap_or_default(),
        topography: (element.first("topographicModelProperties"))
            .map(topography)
            .unwrap_or_default(),
        tide_system: TideSystem::parse(&text("tideSystem")),
        degree: text("degreeOrderMax"),
        errors: Errors::parse(&text("errors")),
        error_handling: text("errorHandling"),
        radius: text("radius"),
        ellipsoid: (element.first("ellipsoidalParameters"))
            .map(ellipsoid)
            .unwrap_or_default(),
        gravity_constant: text("earthGravityConstant"),
        ..GravityModel::default()
    }
}

fn temporal(element: &Element) -> Temporal {
    let period = element.child_content("temporalCoverage");
    let (start, end) = period.split_once('/').unwrap_or((&period, ""));
    // An open end has a word instead of a date.
    let date = |text: &str| {
        let is_date = text
            .trim()
            .starts_with(|first: char| first.is_ascii_digit());
        if is_date { text } else { "" }.to_owned()
    };
    Temporal {
        start: date(start),
        end: date(end),
        resolution: element.child_content("temporalResolution"),
        institution: element.child_content("generatingInstitution"),
        release: element.child_content("release"),
    }
}

fn topography(element: &Element) -> Topography {
    let density = |domain: &str| {
        let mut densities = element.all("densityInformation");
        densities
            .find(|it| it.child_content("densityInformationDomain") == domain)
            .map(|it| Density {
                kind: DensityType::parse(&it.child_content("densityInformationType")),
                details: it.child_content("densityInformationDescription"),
            })
    };
    let (crust, mantle) = (density("Crust"), density("Mantle"));
    Topography {
        layers: LayerApproach::parse(&element.child_content("layerApproach")),
        domain: ModellingDomain::parse(&element.child_content("forwardModellingDomain")),
        approximation: Approximation::parse(&element.child_content("approximation")),
        is_separate: crust.is_some() || mantle.is_some(),
        density: density("Whole").unwrap_or_default(),
        crust: crust.unwrap_or_default(),
        mantle: mantle.unwrap_or_default(),
    }
}

fn ellipsoid(element: &Element) -> Ellipsoid {
    let parameter = element.elements().find_map(|child| {
        // The name that ELMO gives it.
        let kind = if child.name == "reciprocalFlattening" {
            EllipsoidParameter::InverseFlattening
        } else {
            EllipsoidParameter::parse(&child.name)?
        };
        Some((kind, child.content()))
    });
    let (parameter, value) = parameter.unzip();
    Ellipsoid {
        semimajor_axis: element.child_content("semimajorAxisA"),
        parameter,
        value: value.unwrap_or_default(),
    }
}

fn source(element: &Element) -> DataSource {
    let text = |name: &str| element.child_content(name);
    let details = [
        "groundDetail",
        "altimetryDetail",
        "elevationTerrainDetail",
        "modelDetail",
    ];
    let satellite = Keyword {
        thesaurus: KeywordThesaurus::Platforms,
        text: text("satelliteValueName"),
        id: text("satelliteValueUri"),
        scheme: text("satelliteSchemeName"),
        scheme_uri: text("satelliteSchemeUri"),
        language: String::new(),
    };
    DataSource {
        kind: SourceType::parse(element.get("type")).unwrap_or_default(),
        description: text("description"),
        satellites: vec![satellite],
        detail: (details.into_iter()).find_map(|name| SourceDetail::parse(&text(name))),
        compensation_depth: text("compensationDepth"),
        model_name: text("name"),
        identifier: text("identifier"),
        identifier_type: IdentifierType::parse(&text("identifierType")),
    }
}
