//! Checks against the official schema of DataCite 4.7.

use std::collections::BTreeSet;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::{env, fs};

use relmo_core::export;
use relmo_core::validation::{self, Rules};
use relmo_core::vocabulary::{
    DescriptionType, FunderIdType, IdentifierType, RelationType, ResourceType, Role, TitleType,
};

fn directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/schemas/datacite-4.7")
}

/// The complaints of xmllint. `None` if it is not installed, which only CI does not accept.
fn complaints(xml: &str) -> Option<String> {
    let child = Command::new("xmllint")
        .args(["--noout", "--nonet", "--schema"])
        .arg(directory().join("metadata.xsd"))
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
            "minimal" => &["identifier"],
            // Submitting refuses these: a work without its type, funding without a funder.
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
