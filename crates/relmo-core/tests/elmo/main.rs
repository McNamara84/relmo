//! Compares RELMO with files that the real ELMO wrote for the same datasets.
//!
//! `inputs` holds the datasets, `expected` the downloads of ELMO, unchanged.
//! tools/elmo-reference/README.md tells how to renew them. `deviations` holds every
//! difference between ELMO and RELMO, so that a new one makes these tests fail.
//! Run them with `UPDATE_DEVIATIONS=1` to accept the current differences.

mod compare;
mod models;
mod schema;

use std::path::{Path, PathBuf};
use std::{env, fs};

use relmo_core::coverage::Coverage;
use relmo_core::dataset::{
    Affiliation, Author, Contributor, Dataset, Funding, Institution, Party, Person, Reachability,
    RelatedWork, Title,
};
use relmo_core::export::{self, Context};
use relmo_core::import;
use relmo_core::vocabulary::{KeywordThesaurus, RelationType, Role, TitleType};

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

    // ELMO wrote the day on which the file was made. Only ISO contains it.
    let date_stamp =
        (elmo_xml.split_once("<dateStamp>")).and_then(|(_, after)| after.split_once("<gco:Date>"));
    let mut context = Context::new(date_stamp.map_or("", |(_, after)| &after[..10]));
    for thesaurus in KeywordThesaurus::ALL {
        let updated = match thesaurus {
            KeywordThesaurus::Msl => "2026-01-25 10:38:53",
            _ => "2026-03-01",
        };
        context
            .thesaurus_updates
            .insert(*thesaurus, updated.to_owned());
    }
    context.msl_version = Some("1.3".to_owned());
    Case {
        name,
        dataset,
        context,
        elmo_xml,
        elmo_jsonld,
    }
}

impl Case {
    /// The XML download of RELMO.
    fn xml(&self, dataset: &Dataset) -> String {
        match self.dataset.gravity {
            Some(_) => export::icgem(dataset, &self.context),
            None => export::envelope(dataset, &self.context),
        }
    }
}

#[test]
fn exports_only_differ_where_documented() {
    let update = env::var_os("UPDATE_DEVIATIONS").is_some();
    let mut failures = String::new();
    for case in cases() {
        let xml = compare::xml_differences(&case.elmo_xml, &case.xml(&case.dataset));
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
        let xml = case.xml(&case.dataset);
        let loaded = import::read(&xml).unwrap().dataset;
        assert_eq!(case.xml(&loaded), xml, "{}", case.name);

        let Case {
            name,
            dataset,
            context,
            ..
        } = case;
        let normalized = dataset.normalized();
        assert_eq!(normalized.normalized(), normalized, "{name}");
        assert_eq!(loaded, without_satellites(normalized), "{name}");

        // JSON-LD only contains DataCite, so the addresses of the contacts are missing.
        // It says nothing about a model at all.
        if dataset.gravity.is_some() {
            continue;
        }
        let jsonld = export::jsonld(&dataset, &context);
        let loaded = import::read(&jsonld).unwrap().dataset;
        let differences = compare::json_differences(&jsonld, &export::jsonld(&loaded, &context));
        assert_eq!(differences, "", "{name}");
    }
}

/// Whoever saves a file in the middle of the work gets everything back.
#[test]
fn unfinished_entries_survive() {
    let institution = |name: &str, ror: &str| {
        Party::Institution(Institution {
            name: name.into(),
            ror: ror.into(),
        })
    };
    let affiliations = vec![Affiliation {
        name: "GFZ".into(),
        ror: "04z8jg394".into(),
    }];
    let reachability = Reachability {
        email: "erika@gfz.de".into(),
        website: String::new(),
    };
    let coverage = |change: fn(&mut Coverage)| {
        let mut coverage = Coverage::default();
        change(&mut coverage);
        coverage
    };
    let dataset = Dataset {
        authors: vec![
            Author {
                affiliations: affiliations.clone(),
                is_contact: true,
                reachability: reachability.clone(),
                ..Author::new(Party::Person(Person::default()))
            },
            Author {
                affiliations: affiliations.clone(),
                ..Author::new(institution("", ""))
            },
        ],
        contributors: vec![
            Contributor {
                party: institution("", ""),
                affiliations: Vec::new(),
                roles: vec![Role::Sponsor, Role::ContactPerson],
                reachability,
            },
            Contributor::new(institution("Without a role", "04z8jg394")),
            Contributor::new(institution("", "02feahw73")),
        ],
        related_works: vec![
            RelatedWork {
                identifier: "10.5880/x".into(),
                ..RelatedWork::default()
            },
            RelatedWork {
                relation: Some(RelationType::Cites),
                ..RelatedWork::default()
            },
        ],
        funding: vec![Funding {
            award_number: "1".into(),
            ..Funding::default()
        }],
        coverages: vec![
            coverage(|it| {
                it.date_start = "2026-01-01".into();
                it.time_start = "08:00".into();
                it.timezone = "-05:00".into();
                it.zone = "America/New_York".into();
            }),
            coverage(|it| {
                it.time_end = "08:00".into();
                it.timezone = "+01:00".into();
            }),
            coverage(|it| it.lat_max = "52.4".into()),
            coverage(|it| it.lng_min = "13.1".into()),
        ],
        ..Dataset::default()
    };
    assert_eq!(dataset.normalized(), dataset);
    let loaded = import::read(&export::envelope(&dataset, &Context::new("2026-12-22"))).unwrap();
    assert_eq!(loaded.dataset, dataset);
    assert_eq!(loaded.left_out, []);
}

#[test]
fn iso_keeps_all_main_titles() {
    let title = |text: &str, kind| Title {
        text: text.into(),
        kind,
    };
    let dataset = Dataset {
        titles: vec![
            title("First", TitleType::MainTitle),
            title("Second", TitleType::MainTitle),
            title("Third", TitleType::Subtitle),
        ],
        ..Dataset::default()
    };
    let iso = export::iso(&dataset, &Context::new("2026-12-22"));
    let position = |text: &str| iso.find(text).expect(text);
    assert_eq!(iso.matches("<alternateTitle>").count(), 2, "{iso}");
    assert!(position("First") < position("<alternateTitle>"));
    assert!(position("Second") < position("Third"));
}

/// The files repeat the satellites of a model among the keywords. The form does not, not
/// even if somebody has chosen them in both places.
fn without_satellites(mut dataset: Dataset) -> Dataset {
    let sources = dataset.gravity.iter().flat_map(|model| &model.sources);
    let satellites: Vec<_> = sources
        .flat_map(|source| source.satellites.clone())
        .collect();
    dataset.keywords.retain(|it| !satellites.contains(it));
    dataset
}

#[test]
fn files_of_elmo_contain_the_same_dataset() {
    for case in cases() {
        let Case {
            name,
            mut dataset,
            context,
            elmo_xml,
            elmo_jsonld,
        } = case;
        if name == "quirks" {
            // ELMO already lost or changed values while saving.
            continue;
        }
        for contributor in &mut dataset.contributors {
            if contributor.roles.is_empty() {
                // ELMO made one up, see docs/deviations-from-elmo.md.
                contributor.roles.push(Role::Other);
            }
        }
        let loaded = import::read(&elmo_xml).unwrap().dataset;
        let mut expected = without_satellites(dataset.normalized());
        if let (Some(loaded), Some(expected)) = (&loaded.gravity, &mut expected.gravity)
            && loaded.gravity_constant.contains('E')
        {
            // ELMO writes large numbers with an exponent.
            let number = |text: &str| text.parse::<f64>().unwrap();
            let (one, two) = (&loaded.gravity_constant, &mut expected.gravity_constant);
            assert_eq!(number(one), number(two), "{name}");
            two.clone_from(one);
        }
        assert_eq!(loaded, expected, "{name}");
        // Without ISO, nothing tells which of ELMO's dates belongs to which place.
        let is_incomplete = ["coverage-mixed", "coverage-periods"].contains(&name.as_str());
        if is_incomplete || dataset.gravity.is_some() {
            continue;
        }
        let loaded = import::read(&elmo_jsonld).unwrap().dataset;
        let differences = compare::json_differences(
            &export::jsonld(&dataset, &context),
            &export::jsonld(&loaded, &context),
        );
        assert_eq!(differences, "", "{name}");
    }
}

/// The form has a field for everything that RELMO writes, so there is nothing to report.
#[test]
fn own_files_come_back_completely() {
    for case in cases() {
        let loaded = import::read(&case.xml(&case.dataset)).unwrap();
        assert_eq!(loaded.left_out, [], "{}", case.name);
    }
}

/// Two datasets that GFZ Data Services has published.
#[test]
fn published_files_can_be_loaded() {
    let load = |name: &str| {
        let loaded = import::read(&read(directory("published").join(name)))
            .unwrap()
            .dataset;
        // Nothing gets lost when the dataset is saved again.
        let again = import::read(&export::envelope(&loaded, &Context::new("2026-12-22")))
            .unwrap()
            .dataset;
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
