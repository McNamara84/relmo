//! What happens to models of the gravity field between two files.

use relmo_core::dataset::Dataset;
use relmo_core::export::{self, Context};
use relmo_core::gravity::{DataSource, FileFormat, SourceType};
use relmo_core::import::{self, Detail, Import, LeftOut};
use relmo_core::vocabulary::{RelationType, ResourceType, Role};

fn model() -> Dataset {
    crate::case("gravity-static".to_owned()).dataset
}

fn save(dataset: &Dataset) -> String {
    export::icgem(dataset, &Context::new("2026-12-23"))
}

fn load(xml: &str) -> Import {
    import::read(xml).unwrap()
}

fn left_out(detail: Detail, values: &[&str]) -> LeftOut {
    LeftOut {
        detail,
        values: values.iter().map(|value| (*value).to_owned()).collect(),
    }
}

#[test]
fn changes_after_loading_leave_no_traces() {
    let mut loaded = load(&save(&model())).dataset;
    assert_eq!(loaded.titles, model().titles);
    let gravity = loaded.gravity.as_mut().unwrap();
    gravity.name = "RELMO-S2".to_owned();
    gravity
        .sources
        .retain(|source| source.kind == SourceType::Ground);

    let xml = save(&loaded);
    assert!(xml.contains(">RELMO-S2: A static model of the gravity field<"));
    for old in ["RELMO-S1", "GRACE-FO\"", "GOCE<", "IsDerivedFrom"] {
        assert!(!xml.contains(old), "{old}\n{xml}");
    }

    // The same words are kept if they do not come from the model.
    let mut own = model();
    own.titles[0].text = "RELMO-S1, a static model".to_owned();
    own.related_works.push(relmo_core::dataset::RelatedWork {
        identifier: "10.5880/icgem.2026.009".to_owned(),
        relation: Some(RelationType::IsDerivedFrom),
        ..own.related_works[0].clone()
    });
    let loaded = load(&save(&own)).dataset;
    assert_eq!(loaded.titles, own.titles);
    assert_eq!(loaded.related_works, own.related_works);
}

#[test]
fn unknown_details_of_a_model_are_named() {
    let xml = save(&model());
    let own = load(&xml);
    assert_eq!(own.left_out, []);

    let replace = |xml: &str, from: &str, to: &str| {
        assert!(xml.contains(from), "{from}\n{xml}");
        xml.replacen(from, to, 1)
    };
    let model = "<grav:harmonicCoefficientsModel>";
    let other = replace(
        &xml,
        "<grav:fileFormat>icgem2.0<",
        "<grav:fileFormat>NetCDF<",
    );
    let product = format!("{model}<grav:productType>Gridded data</grav:productType>");
    let other = replace(&other, model, &product);
    let found = load(&other);
    assert_eq!(found.dataset.gravity.as_ref().unwrap().file_format, None);
    assert_eq!(
        found.left_out,
        [left_out(
            Detail::GravityModel,
            &["Gridded data (productType)", "NetCDF (fileFormat)"]
        )]
    );
}

/// The schema had a single contact without a name before October 2026.
#[test]
fn the_address_of_an_older_file_belongs_to_the_contact_person() {
    let mut dataset = model();
    for author in &mut dataset.authors {
        author.is_contact = false;
    }
    let xml = save(&dataset);
    let (before, rest) = xml.split_once("<grav:contacts>").unwrap();
    let (_, after) = rest.split_once("</grav:contacts>").unwrap();
    let contact = "<grav:contact><grav:address>data@example.org</grav:address></grav:contact>";
    let loaded = load(&format!("{before}{contact}{after}"));
    assert_eq!(loaded.left_out, []);
    let contacts: Vec<_> = (loaded.dataset.contributors.iter())
        .filter(|contributor| contributor.roles.contains(&Role::ContactPerson))
        .map(|contributor| {
            (
                contributor.party.display_name(),
                &*contributor.reachability.email,
            )
        })
        .collect();
    assert_eq!(
        contacts,
        [("GFZ Data Services".to_owned(), "data@example.org")]
    );
}

#[test]
fn a_source_without_its_details_survives() {
    let mut dataset = model();
    let gravity = dataset.gravity.as_mut().unwrap();
    gravity.sources = vec![DataSource {
        description: "GPS tracking".to_owned(),
        ..DataSource::default()
    }];
    let loaded = load(&save(&dataset)).dataset;
    let sources = |dataset: &Dataset| dataset.gravity.as_ref().unwrap().sources.clone();
    assert_eq!(sources(&loaded), sources(&dataset));
}

/// JSON-LD and DataCite's records know nothing about models except the format of the file.
#[test]
fn everything_fits_into_the_edition_for_models() {
    let context = Context::new("2026-12-23");
    let mut dataset = model();
    dataset.resource_type = Some(ResourceType::Model);
    let read = |dataset: &Dataset| import::read(&export::jsonld(dataset, &context)).unwrap();

    let plain = read(&dataset);
    assert_eq!(plain.left_out, [left_out(Detail::Formats, &["icgem2.0"])]);
    let fitted = plain.for_gravity_models();
    let gravity = fitted.dataset.gravity.as_ref().unwrap();
    assert_eq!(gravity.file_format, Some(FileFormat::Icgem2));
    assert_eq!(fitted.dataset.resource_type, Some(ResourceType::Dataset));
    assert_eq!(
        fitted.left_out,
        [left_out(Detail::OnlyDatasets, &["Model → Dataset"])]
    );
    // The second time changes nothing.
    assert_eq!(fitted.clone().for_gravity_models(), fitted);

    let xml = save(&model());
    let own = load(&xml);
    assert_eq!(own.clone().for_gravity_models(), own);
}
