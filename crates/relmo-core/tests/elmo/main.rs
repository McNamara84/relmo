//! Compares RELMO with files that the real ELMO wrote for the same datasets.
//!
//! `inputs` holds the datasets, `expected` the downloads of ELMO, unchanged.
//! tools/elmo-reference/README.md tells how to renew them. `deviations` holds every
//! difference between ELMO and RELMO, so that a new one makes these tests fail.
//! Run them with `UPDATE_DEVIATIONS=1` to accept the current differences.

mod compare;
mod schema;

use std::path::{Path, PathBuf};
use std::{env, fs};

use relmo_core::dataset::Dataset;
use relmo_core::export::{self, Context};
use relmo_core::import;
use relmo_core::vocabulary::KeywordThesaurus;

struct Case {
    name: String,
    dataset: Dataset,
    context: Context,
    elmo_xml: String,
    elmo_jsonld: String,
}

fn directory(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/elmo")
        .join(name)
}

fn read(path: PathBuf) -> String {
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn cases() -> Vec<Case> {
    let mut names: Vec<_> = fs::read_dir(directory("inputs"))
        .unwrap()
        .map(|entry| {
            entry
                .unwrap()
                .path()
                .file_stem()
                .unwrap()
                .to_str()
                .unwrap()
                .to_owned()
        })
        .collect();
    names.sort();
    assert!(names.len() >= 18, "some inputs are missing: {names:?}");
    names.into_iter().map(case).collect()
}

fn case(name: String) -> Case {
    let input = read(directory("inputs").join(format!("{name}.json")));
    let dataset = serde_json::from_str(&input).unwrap_or_else(|error| panic!("{name}: {error}"));
    let elmo_xml = read(directory("expected").join(format!("{name}.xml")));
    let elmo_jsonld = read(directory("expected").join(format!("{name}.jsonld")));

    // ELMO wrote the day on which the file was made.
    let (_, after) = elmo_xml.split_once("<dateStamp>").unwrap();
    let (_, after) = after.split_once("<gco:Date>").unwrap();
    let mut context = Context::new(&after[..10]);
    for thesaurus in KeywordThesaurus::ALL {
        let updated = match thesaurus {
            KeywordThesaurus::Msl => "2026-01-25 10:38:53",
            _ => "2026-03-01",
        };
        context
            .thesaurus_updates
            .insert(*thesaurus, updated.to_owned());
    }
    Case {
        name,
        dataset,
        context,
        elmo_xml,
        elmo_jsonld,
    }
}

#[test]
fn exports_only_differ_where_documented() {
    let update = env::var_os("UPDATE_DEVIATIONS").is_some();
    let mut failures = String::new();
    for case in cases() {
        let xml = compare::xml_differences(
            &case.elmo_xml,
            &export::envelope(&case.dataset, &case.context),
        );
        let jsonld = compare::json_differences(
            &case.elmo_jsonld,
            &export::jsonld(&case.dataset, &case.context),
        );
        let mut differences = String::new();
        for (heading, lines) in [("XML", xml), ("JSON-LD", jsonld)] {
            if !lines.is_empty() {
                differences += &format!("{heading}\n{lines}");
            }
        }

        let path = directory("deviations").join(format!("{}.diff", case.name));
        if update {
            if differences.is_empty() {
                let _ = fs::remove_file(&path);
            } else {
                fs::write(&path, &differences).unwrap();
            }
        } else if differences != fs::read_to_string(&path).unwrap_or_default() {
            failures += &format!("--- {}\n{differences}\n", case.name);
        }
    }
    assert!(
        failures.is_empty(),
        "undocumented differences (-ELMO +RELMO)\n{failures}"
    );
}

/// What someone sees after saving and loading is what they saved.
#[test]
fn own_files_survive_loading_and_saving() {
    for case in cases() {
        let Case {
            name,
            dataset,
            context,
            ..
        } = case;
        let normalized = dataset.normalized();
        assert_eq!(normalized.normalized(), normalized, "{name}");
        let xml = export::envelope(&dataset, &context);
        let loaded = import::read(&xml).unwrap();
        assert_eq!(loaded, dataset.normalized(), "{name}");
        assert_eq!(export::envelope(&loaded, &context), xml, "{name}");

        // JSON-LD only contains DataCite, so the addresses of the contacts are missing.
        let jsonld = export::jsonld(&dataset, &context);
        let loaded = import::read(&jsonld).unwrap();
        let differences = compare::json_differences(&jsonld, &export::jsonld(&loaded, &context));
        assert_eq!(differences, "", "{name}");
    }
}

#[test]
fn files_of_elmo_contain_the_same_dataset() {
    for case in cases() {
        let Case {
            name,
            dataset,
            context,
            elmo_xml,
            elmo_jsonld,
        } = case;
        if name == "quirks" {
            // ELMO already lost or changed values while saving.
            continue;
        }
        let loaded = import::read(&elmo_xml).unwrap();
        assert_eq!(loaded, dataset.normalized(), "{name}");
        if ["coverage-mixed", "coverage-periods"].contains(&name.as_str()) {
            // Without ISO, nothing tells which of ELMO's dates belongs to which place.
            continue;
        }
        let loaded = import::read(&elmo_jsonld).unwrap();
        let differences = compare::json_differences(
            &export::jsonld(&dataset, &context),
            &export::jsonld(&loaded, &context),
        );
        assert_eq!(differences, "", "{name}");
    }
}

/// Two datasets that GFZ Data Services has published.
#[test]
fn published_files_can_be_loaded() {
    let load = |name: &str| {
        let loaded = import::read(&read(directory("published").join(name))).unwrap();
        // Nothing gets lost when the dataset is saved again.
        let again = import::read(&export::envelope(&loaded, &Context::new("2026-12-22"))).unwrap();
        assert_eq!(again, loaded, "{name}");
        loaded
    };
    let geochemistry = load("lithogeochemistry-of-the-volcanic-sedimentary-datacite.xml");
    let seismology = load("seismic-data-from-the-hochvogel-summit-array-datacite.xml");

    let main_title = |dataset: &Dataset| dataset.titles[0].text.clone();
    assert_eq!(geochemistry.doi, "10.5880/fidgeo.d.2025.001");
    assert!(main_title(&geochemistry).starts_with("Lithogeochemistry of the Volcanic"));
    assert_eq!(
        geochemistry.license.as_ref().unwrap().identifier,
        "CC-BY-4.0"
    );
    assert_eq!(geochemistry.keywords.len(), 7);
    assert_eq!(geochemistry.free_keywords.len(), 12);

    assert_eq!(
        main_title(&seismology),
        "Seismic data from the Hochvogel summit array"
    );
    // The file names eight contributors, but these are two people with several roles.
    let roles: Vec<_> = (seismology.contributors.iter())
        .map(|entry| (entry.party.display_name(), entry.roles.len()))
        .collect();
    assert_eq!(
        roles,
        [
            ("Dietze, Michael".into(), 6),
            ("Krautblatter, Michael".into(), 2)
        ]
    );
    assert_eq!(seismology.date_created, "2018-07-12");
    assert_eq!(seismology.embargo_until, "2022-07-12");
    let [coverage] = &seismology.coverages[..] else {
        panic!("one place expected")
    };
    assert_eq!(
        (&*coverage.lat_min, &*coverage.lng_max),
        ("47.3832", "10.4335")
    );
    assert_eq!(
        (&*coverage.date_start, &*coverage.date_end),
        ("2018-07-12", "2018-10-12")
    );
    assert_eq!(seismology.related_works.len(), 4);
}
