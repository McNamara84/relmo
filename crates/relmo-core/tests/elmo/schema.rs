//! Checks against the official schemas of DataCite 4.7, ISO 19139 and ICGEM.

use std::collections::BTreeSet;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::{env, fs};

use relmo_core::coverage::Coverage;
use relmo_core::dataset::{
    Affiliation, Author, Contributor, Dataset, Institution, Party, Person, RelatedWork,
};
use relmo_core::export::{self, Context};
use relmo_core::gravity::{
    Approximation, CelestialBody, DensityType, EllipsoidParameter, Errors, FileFormat,
    LayerApproach, ModelType, ModellingDomain, Representation, SourceType, Texts, TideSystem,
};
use relmo_core::import;
use relmo_core::validation::{self, Rules};
use relmo_core::vocabulary::{
    DescriptionType, FunderIdType, IdentifierType, RelationType, ResourceType, Role, TitleType,
};

fn directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/schemas/datacite-4.7")
}

/// Where the schema of ICGEM lies. It has no license, so it is not a part of this
/// repository. `scripts/icgem-schema.sh` fetches it.
fn icgem_directory() -> Option<PathBuf> {
    let directory = env::var_os("ICGEM_SCHEMA").map(PathBuf::from);
    if directory.is_none() {
        eprintln!("ICGEM_SCHEMA is not set, the schema of ICGEM was not checked");
    }
    directory
}

fn complaints(xml: &str) -> Option<String> {
    complaints_of(&directory().join("metadata.xsd"), xml)
}

/// The complaints of xmllint. `None` if it is not installed, which only CI does not accept.
fn complaints_of(schema: &Path, xml: &str) -> Option<String> {
    let child = Command::new("xmllint")
        .args(["--noout", "--nonet", "--schema"])
        .arg(schema)
        .arg("-")
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let mut child = match child {
        Ok(child) => child,
        Err(error) if error.kind() == ErrorKind::NotFound && env::var_os("CI").is_none() => {
            eprintln!("xmllint is missing, the schema was not checked");
            return None;
        }
        Err(error) => panic!("xmllint: {error}"),
    };
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(xml.as_bytes()).unwrap();
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    if output.status.success() {
        return Some(String::new());
    }
    Some(String::from_utf8(output.stderr).unwrap())
}

#[test]
fn exports_are_valid() {
    let mut submittable = 0;
    for case in crate::cases() {
        let Some(complaints) = complaints(&export::datacite(&case.dataset, &case.context)) else {
            return;
        };
        // Drafts can be saved, too. DataCite then misses what is not filled in yet.
        let missing: BTreeSet<_> = (complaints.lines())
            .filter(|line| line.contains("error"))
            .map(|line| {
                let (_, element) = line.split_once("kernel-4}").unwrap();
                element.split_once('\'').unwrap().0
            })
            .collect();
        let expected: &[&str] = match case.name.as_str() {
            "draft" => &[
                "creators",
                "identifier",
                "language",
                "publicationYear",
                "resourceType",
            ],
            // GFZ Data Services assigns the DOI after the submission.
            "minimal" | "gravity-temporal" => &["identifier"],
            // Submitting refuses these: a contributor without a role,
            "contributors" => &["contributor"],
            // a work without its type, funding without a funder.
            "quirks" => &["funderName", "relatedIdentifier"],
            _ => &[],
        };
        let missing: Vec<_> = missing.into_iter().collect();
        assert_eq!(missing, expected, "{}\n{complaints}", case.name);

        // Whatever can be submitted is valid as soon as it has a DOI.
        if validation::issues(&case.dataset, Rules::default()).is_empty() {
            let rest: Vec<_> = (missing.iter())
                .filter(|name| **name != "identifier")
                .collect();
            assert!(rest.is_empty(), "{}\n{complaints}", case.name);
            submittable += 1;
        }
    }
    assert!(submittable > 10, "only {submittable} datasets are complete");
}

#[test]
fn files_for_icgem_are_valid() {
    let Some(directory) = icgem_directory() else {
        return;
    };
    let schema = directory.join("icgemSchemaBase.xsd");
    let mut models = 0;
    for case in crate::cases() {
        if case.dataset.gravity.is_none() {
            continue;
        }
        models += 1;
        let mut dataset = case.dataset;
        // ICGEM prepares a model before it has a DOI.
        for doi in ["", "10.5880/icgem.2026.001"] {
            dataset.doi = doi.to_owned();
            let xml = export::icgem(&dataset, &case.context);
            let Some(complaints) = complaints_of(&schema, &xml) else {
                return;
            };
            assert_eq!(complaints, "", "{}, DOI \"{doi}\"", case.name);
        }
        // The schema has an opinion about the words in the file.
        let model = dataset.gravity.as_mut().unwrap();
        model.degree = "many".to_owned();
        let wrong = export::icgem(&dataset, &case.context);
        assert_ne!(complaints_of(&schema, &wrong).unwrap(), "", "{}", case.name);
    }
    assert_eq!(models, 3);
}

/// ELMO cannot write this, so none of its files contains it.
#[test]
fn institutions_with_a_ror_id_are_valid() {
    let mut case = crate::case("gravity-static".to_owned());
    let dataset = &mut case.dataset;
    dataset.doi = "10.5880/icgem.2026.001".to_owned();
    let institution = Party::Institution(Institution {
        name: "Example Organisation".to_owned(),
        ror: "02feahw73".to_owned(),
    });
    dataset.authors.push(Author::new(institution.clone()));
    let is_contact = |entry: &&mut Contributor| entry.is_contact() && !entry.party.is_person();
    let contact = dataset.contributors.iter_mut().find(is_contact).unwrap();
    assert_eq!(contact.affiliations[0].ror, "04z8jg394");
    contact.party = institution;

    let datacite = export::datacite(dataset, &case.context);
    let identifier = "<nameIdentifier nameIdentifierScheme=\"ROR\" schemeURI=\"https://ror.org\">\
                      https://ror.org/02feahw73</nameIdentifier>";
    assert!(datacite.matches(identifier).count() > 1, "{datacite}");
    if let Some(complaints) = complaints(&datacite) {
        assert_eq!(complaints, "");
    }

    // The ID of the institution comes before the one of its affiliation.
    let icgem = export::icgem(dataset, &case.context);
    let (_, contact) = (icgem.split_once("<grav:name>Example Organisation</grav:name>")).unwrap();
    let identifier = "<grav:identifier>02feahw73</grav:identifier>";
    assert!(contact.trim_start().starts_with(identifier), "{icgem}");
    let loaded = import::read(&icgem).unwrap().dataset;
    assert_eq!(loaded.authors[1..], dataset.authors[1..]);
    assert_eq!(loaded.contributors, dataset.contributors);
    if let Some(directory) = icgem_directory()
        && let Some(complaints) = complaints_of(&directory.join("icgemSchemaBase.xsd"), &icgem)
    {
        assert_eq!(complaints, "");
    }
}

/// Drafts are valid, too, because ISO allows to say that something is missing.
/// `scripts/iso-schema.sh` fetches the schema.
#[test]
fn iso_is_valid() {
    let Some(directory) = env::var_os("ISO_SCHEMA").map(PathBuf::from) else {
        eprintln!("ISO_SCHEMA is not set, the schema of ISO 19139 was not checked");
        return;
    };
    let schema = "pycsw/plugins/profiles/apiso/schemas/ogc/iso/19139/20060504/gmd/gmd.xsd";
    let schema = directory.join(schema);
    // The schema finds a mistake.
    let empty = "<MD_Metadata xmlns=\"http://www.isotc211.org/2005/gmd\"/>";
    let Some(complaints) = complaints_of(&schema, empty) else {
        return;
    };
    assert!(complaints.contains("MD_Metadata"), "{complaints}");

    let unfinished = Dataset {
        coverages: vec![
            Coverage {
                lat_max: "52.4".into(),
                time_start: "08:00".into(),
                timezone: "+01:00".into(),
                ..Coverage::default()
            },
            Coverage {
                description: "Potsdam".into(),
                ..Coverage::default()
            },
        ],
        related_works: vec![RelatedWork {
            identifier: "10.5880/x".into(),
            ..RelatedWork::default()
        }],
        authors: vec![Author {
            is_contact: true,
            affiliations: vec![Affiliation::default()],
            ..Author::new(Party::Person(Person::default()))
        }],
        ..Dataset::default()
    };
    let without_dates = Context::new("2026-12-22");
    let cases = (crate::cases().into_iter()).flat_map(|case| {
        // An installation without ERNIE does not know when its thesauri were updated.
        let context = Context {
            today: without_dates.today.clone(),
            ..case.context
        };
        [
            (case.name.clone(), case.dataset.clone(), context),
            (case.name, case.dataset, without_dates.clone()),
        ]
    });
    for (name, dataset, context) in cases.chain([
        (
            "empty".to_owned(),
            Dataset::default(),
            without_dates.clone(),
        ),
        ("unfinished".to_owned(), unfinished, without_dates.clone()),
    ]) {
        let xml = export::iso(&dataset, &context);
        assert_eq!(complaints_of(&schema, &xml).unwrap(), "", "{name}\n{xml}");
    }
}

/// Otherwise the check above could accept everything.
#[test]
fn the_schema_finds_mistakes() {
    let example = fs::read_to_string(directory().join("example.xml")).unwrap();
    let wrong = example.replace("resourceTypeGeneral=\"", "resourceTypeGeneral=\"No");
    assert_ne!(example, wrong);
    if let Some(complaints) = complaints(&example) {
        assert_eq!(complaints, "");
        assert_ne!(self::complaints(&wrong).unwrap(), "");
    }
}

#[test]
fn vocabularies_match_the_schema() {
    fn check<T: Copy>(file: &str, all: &[T], name: fn(T) -> &'static str) {
        let path = directory().join(format!("include/datacite-{file}-v4.xsd"));
        let schema = fs::read_to_string(path).unwrap();
        let official: BTreeSet<_> = schema
            .split("<xs:enumeration value=\"")
            .skip(1)
            .map(|rest| rest.split_once('"').unwrap().0)
            .collect();
        let ours: BTreeSet<_> = all.iter().map(|entry| name(*entry)).collect();
        assert_eq!(ours, official, "{file}");
    }
    check("resourceType", ResourceType::ALL, ResourceType::as_str);
    check("contributorType", Role::ALL, Role::as_str);
    check(
        "descriptionType",
        DescriptionType::ALL,
        DescriptionType::as_str,
    );
    check("relationType", RelationType::ALL, RelationType::as_str);
    check(
        "relatedIdentifierType",
        IdentifierType::ALL,
        IdentifierType::as_str,
    );
    check(
        "funderIdentifierType",
        FunderIdType::ALL,
        FunderIdType::as_str,
    );
    // DataCite marks the main title by leaving the type out.
    check("titleType", &TitleType::ALL[1..], TitleType::as_str);
}

/// RELMO offers what ELMO offers. The schema allows more, but every word has to be in it.
#[test]
fn words_for_icgem_are_in_the_schema() {
    let Some(directory) = icgem_directory() else {
        return;
    };
    let check = |file: &str, words: Vec<&'static str>| {
        let schema = fs::read_to_string(directory.join("include").join(file)).unwrap();
        for word in words {
            let is_known = schema.contains(&format!("<xs:enumeration value=\"{word}\"/>"))
                || schema.contains(&format!("<xs:enumeration value=\"{word}\">"))
                || schema.contains(&format!("<xs:element name=\"{word}\""));
            assert!(is_known, "{file} does not contain \"{word}\"");
        }
    };
    macro_rules! check {
        ($($file:literal: $name:ident,)*) => {
            $(check($file, $name::ALL.iter().map(|word| word.as_str()).collect());)*
        };
    }
    check! {
        "modelType.xsd": ModelType,
        "mathematicalRepresentation.xsd": Representation,
        "fileFormat.xsd": FileFormat,
        "celestialBody.xsd": CelestialBody,
        "tideSystem.xsd": TideSystem,
        "errors.xsd": Errors,
        "topographicModelProperties.xsd": LayerApproach,
        "topographicModelProperties.xsd": ModellingDomain,
        "topographicModelProperties.xsd": Approximation,
        "densityInformation.xsd": DensityType,
        "ellipsoidalParameters.xsd": EllipsoidParameter,
        "include4datasources/inputDataSourceType.xsd": SourceType,
    }
    for (kind, file) in [
        (SourceType::Ground, "ground"),
        (SourceType::Altimetry, "altimetry"),
        (SourceType::Terrain, "elevationTerrain"),
        (SourceType::Model, "model"),
    ] {
        let words = kind.details().iter().map(|word| word.as_str()).collect();
        check(&format!("include4datasources/{file}Details.xsd"), words);
    }
    let texts = Texts::default();
    let sections = texts.sections().map(|(name, _)| name);
    check("description.xsd", sections.to_vec());
}
