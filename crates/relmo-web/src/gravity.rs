//! The model of a gravity field that the dataset consists of.

use dioxus::prelude::*;
use relmo_core::gravity::{
    Approximation, CelestialBody, Density, DensityType, EllipsoidParameter, Errors, FileFormat,
    LayerApproach, ModelType, ModellingDomain, Representation, TideSystem,
};
use relmo_core::validation::Mistake;

use crate::form::Form;
use crate::i18n::I18n;
use crate::model_file::ModelFile;
use crate::ui::{Assistant, Check, Choice, Input, Section, Select, TextArea, TextField, message};

/// Words that are the same in all languages, because ICGEM's files contain them.
pub fn choices(names: impl Iterator<Item = &'static str>) -> Vec<Choice> {
    let choice = |name: &str| (name.to_owned(), name.to_owned());
    names.map(choice).collect()
}

/// Type, name and format of the model.
#[component]
pub fn Definition() -> Element {
    let i18n = use_context::<I18n>();
    let mut form = use_context::<Form>();
    let model = form.model();
    let mistakes = form.general_mistakes();
    let error = |mistake| message(i18n, &mistakes, &[mistake]);
    let choose = i18n.t("general.choose");
    rsx! {
        Section { id: "model", title: i18n.t("relmo.gravity.definition"), help: "help-model-characteristics-fg",
            div { class: "fields",
                Select {
                    id: "model-type",
                    class: "md:col-span-3 lg:col-span-2",
                    label: i18n.t("relmo.gravity.type"),
                    help: "help-model-type",
                    value: model.kind.map_or("", ModelType::as_str),
                    options: choices(ModelType::ALL.iter().map(|it| it.as_str())),
                    placeholder: choose.clone(),
                    required: true,
                    error: error(Mistake::ModelType),
                    onchange: move |kind: String| form.edit_model(|model| model.kind = ModelType::parse(&kind)),
                }
                Select {
                    id: "model-representation",
                    class: "md:col-span-5 lg:col-span-3",
                    label: i18n.t("relmo.gravity.representation"),
                    help: "help-math-representation",
                    value: model.representation.map_or("", Representation::as_str),
                    options: choices(Representation::ALL.iter().map(|it| it.as_str())),
                    placeholder: choose.clone(),
                    required: true,
                    error: error(Mistake::Representation),
                    onchange: move |name: String| form.edit_model(|model| model.representation = Representation::parse(&name)),
                }
                Select {
                    id: "model-file-format",
                    class: "xs:col-span-2",
                    label: i18n.t("relmo.gravity.fileFormat"),
                    help: "help-file-format",
                    value: model.file_format.map_or("", FileFormat::as_str),
                    options: choices(FileFormat::ALL.iter().map(|it| it.as_str())),
                    placeholder: choose,
                    required: true,
                    error: error(Mistake::FileFormat),
                    onchange: move |name: String| form.edit_model(|model| model.file_format = FileFormat::parse(&name)),
                }
                Select {
                    id: "model-body",
                    class: "xs:col-span-2",
                    label: i18n.t("relmo.gravity.celestialBody"),
                    help: "help-celestial-body",
                    value: model.celestial_body.as_str(),
                    options: choices(CelestialBody::ALL.iter().map(|it| it.as_str())),
                    required: true,
                    onchange: move |name: String| {
                        form.edit_model(|model| model.celestial_body = CelestialBody::parse(&name).unwrap_or_default());
                    },
                }
                TextField {
                    id: "model-name",
                    class: "md:col-span-4 lg:col-span-3",
                    label: i18n.t("relmo.gravity.name"),
                    help: "help-model-name",
                    value: model.name,
                    required: true,
                    placeholder: "GO_CONS_GCF_2_SPW_R5",
                    error: error(Mistake::ModelName),
                    oninput: move |name| form.edit_model(|model| model.name = name),
                }
            }
        }
    }
}

/// What only one type of model has. Simulated models have nothing like that.
#[component]
pub fn Details() -> Element {
    let i18n = use_context::<I18n>();
    let form = use_context::<Form>();
    let (title, help, fields) = match form.model().kind {
        Some(ModelType::Static) => (
            "relmo.gravity.static",
            "help-static",
            rsx! {
                StaticFields {}
            },
        ),
        Some(ModelType::Temporal) => (
            "relmo.gravity.temporal",
            "help-temporal",
            rsx! {
                TemporalFields {}
            },
        ),
        Some(ModelType::Topographic) => (
            "relmo.gravity.topographic",
            "help-topographic",
            rsx! {
                TopographicFields {}
            },
        ),
        Some(ModelType::Simulated) | None => return rsx! {},
    };
    rsx! {
        Section { id: "model-details", title: i18n.t(title), help, {fields} }
    }
}

#[component]
fn StaticFields() -> Element {
    let i18n = use_context::<I18n>();
    let mut form = use_context::<Form>();
    let mut assistant = use_context::<Assistant>();
    let description = form.model().time_variable_coefficients;
    rsx! {
        div { class: "flex flex-col gap-2",
            Check {
                id: "model-time-variable",
                label: i18n.t("relmo.gravity.timeVariable"),
                checked: description.is_some(),
                onchange: move |is_checked: bool| {
                    form.edit_model(|model| model.time_variable_coefficients = is_checked.then(String::new));
                    if is_checked {
                        assistant.focus("model-time-variable-description");
                    }
                },
            }
            if let Some(description) = description {
                TextArea {
                    id: "model-time-variable-description",
                    label: i18n.t("relmo.gravity.timeVariableDescription"),
                    value: description,
                    oninput: move |text| form.edit_model(|model| model.time_variable_coefficients = Some(text)),
                }
            }
        }
    }
}

/// Usual times between two releases, in days.
const RESOLUTIONS: [(&str, &str); 5] = [
    ("1", "relmo.gravity.resolutions.daily"),
    ("7", "relmo.gravity.resolutions.weekly"),
    ("30", "relmo.gravity.resolutions.monthly"),
    ("90", "relmo.gravity.resolutions.quarterly"),
    ("365", "relmo.gravity.resolutions.yearly"),
];
const OTHER: &str = "other";

#[component]
fn TemporalFields() -> Element {
    let i18n = use_context::<I18n>();
    let mut form = use_context::<Form>();
    let mut assistant = use_context::<Assistant>();
    let temporal = form.model().temporal;
    let mistakes = form.general_mistakes();
    let error = |of_field: &[Mistake]| message(i18n, &mistakes, of_field);

    // The generation of the form in which somebody wanted to enter the days.
    let mut wants_days = use_signal(|| None::<u32>);
    let days = temporal.resolution.trim();
    let is_usual = days.is_empty() || RESOLUTIONS.iter().any(|(usual, _)| *usual == days);
    let has_days = !is_usual || wants_days() == Some((form.generation)());
    let resolutions = RESOLUTIONS.iter();
    let resolutions = resolutions.chain([&(OTHER, "relmo.gravity.resolutions.other")]);
    let resolutions = resolutions.map(|(days, name)| ((*days).to_owned(), i18n.t(name)));

    rsx! {
        div { class: "fields",
            TextField {
                id: "model-start",
                class: "xs:col-span-2 lg:col-span-3",
                kind: Input::Date,
                label: i18n.t("relmo.coverage.dateStart"),
                help: "help-temporal-time-coverage",
                value: temporal.start,
                error: error(&[Mistake::TemporalStart]),
                oninput: move |date| form.edit_model(|model| model.temporal.start = date),
            }
            TextField {
                id: "model-end",
                class: "xs:col-span-2 lg:col-span-3",
                kind: Input::Date,
                label: i18n.t("relmo.coverage.dateEnd"),
                help: "help-temporal-time-coverage",
                value: temporal.end,
                error: error(&[Mistake::TemporalEnd, Mistake::TemporalEndBeforeStart]),
                oninput: move |date| form.edit_model(|model| model.temporal.end = date),
            }
            Select {
                id: "model-resolution",
                class: "lg:col-span-6",
                label: i18n.t("relmo.gravity.resolution"),
                help: "help-temporal-release-frequency",
                value: if has_days { OTHER } else { days },
                options: resolutions.collect::<Vec<_>>(),
                placeholder: i18n.t("general.choose"),
                onchange: move |choice: String| {
                    let is_other = choice == OTHER;
                    wants_days.set(is_other.then(|| *form.generation.peek()));
                    let days = if is_other { String::new() } else { choice };
                    form.edit_model(|model| model.temporal.resolution = days);
                    if is_other {
                        assistant.focus("model-days");
                    }
                },
            }
            if has_days {
                TextField {
                    id: "model-days",
                    class: "xs:col-span-2 lg:col-span-3",
                    kind: Input::Digits,
                    label: i18n.t("relmo.gravity.resolutionDays"),
                    value: temporal.resolution.clone(),
                    error: error(&[Mistake::Resolution]),
                    oninput: move |days| {
                        // "30" is a usual number, but the field stays while somebody is typing.
                        wants_days.set(Some(*form.generation.peek()));
                        form.edit_model(|model| model.temporal.resolution = days);
                    },
                }
            }
            TextField {
                id: "model-institution",
                class: "md:col-span-5 lg:col-span-6",
                label: i18n.t("relmo.gravity.institution"),
                value: temporal.institution,
                oninput: move |name| form.edit_model(|model| model.temporal.institution = name),
            }
            TextField {
                id: "model-release",
                class: "md:col-span-3",
                label: i18n.t("relmo.gravity.release"),
                value: temporal.release,
                placeholder: "RL06",
                oninput: move |release| form.edit_model(|model| model.temporal.release = release),
            }
        }
    }
}

/// The part of the body that a density belongs to.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    Whole,
    Crust,
    Mantle,
}

#[component]
fn TopographicFields() -> Element {
    let i18n = use_context::<I18n>();
    let mut form = use_context::<Form>();
    let topography = form.model().topography;
    let mistakes = form.general_mistakes();
    let error = |mistake| message(i18n, &mistakes, &[mistake]);
    let choose = i18n.t("general.choose");
    rsx! {
        div { class: "flex flex-col gap-2",
            div { class: "fields",
                Select {
                    id: "model-layers",
                    class: "md:col-span-4",
                    label: i18n.t("relmo.gravity.layers"),
                    value: topography.layers.map_or("", LayerApproach::as_str),
                    options: choices(LayerApproach::ALL.iter().map(|it| it.as_str())),
                    placeholder: choose.clone(),
                    required: true,
                    error: error(Mistake::LayerApproach),
                    onchange: move |name: String| form.edit_model(|model| model.topography.layers = LayerApproach::parse(&name)),
                }
                Select {
                    id: "model-domain",
                    class: "md:col-span-4",
                    label: i18n.t("relmo.gravity.domain"),
                    value: topography.domain.map_or("", ModellingDomain::as_str),
                    options: choices(ModellingDomain::ALL.iter().map(|it| it.as_str())),
                    placeholder: choose.clone(),
                    required: true,
                    error: error(Mistake::ModellingDomain),
                    onchange: move |name: String| form.edit_model(|model| model.topography.domain = ModellingDomain::parse(&name)),
                }
                Select {
                    id: "model-approximation",
                    class: "md:col-span-4",
                    label: i18n.t("relmo.gravity.approximation"),
                    value: topography.approximation.map_or("", Approximation::as_str),
                    options: choices(Approximation::ALL.iter().map(|it| it.as_str())),
                    placeholder: choose,
                    onchange: move |name: String| form.edit_model(|model| model.topography.approximation = Approximation::parse(&name)),
                }
            }
            Check {
                id: "model-separate",
                label: i18n.t("relmo.gravity.separateDensity"),
                checked: topography.is_separate,
                onchange: move |is_separate| form.edit_model(|model| model.topography.is_separate = is_separate),
            }
            if topography.is_separate {
                DensityFields { part: Part::Crust, density: topography.crust, error: error(Mistake::CrustDensity) }
                DensityFields { part: Part::Mantle, density: topography.mantle, error: error(Mistake::MantleDensity) }
            } else {
                DensityFields { part: Part::Whole, density: topography.density, error: error(Mistake::Density) }
            }
        }
    }
}

#[component]
fn DensityFields(part: Part, density: Density, error: Option<String>) -> Element {
    let i18n = use_context::<I18n>();
    let mut form = use_context::<Form>();
    let (id, name) = match part {
        Part::Whole => ("model-density", None),
        Part::Crust => ("model-crust", Some("relmo.gravity.crust")),
        Part::Mantle => ("model-mantle", Some("relmo.gravity.mantle")),
    };
    let label = |key: &str| match name {
        Some(name) => format!("{}: {}", i18n.t(name), i18n.t(key)),
        None => i18n.t(key),
    };
    let mut edit = move |change: &dyn Fn(&mut Density)| {
        form.edit_model(|model| {
            let topography = &mut model.topography;
            change(match part {
                Part::Whole => &mut topography.density,
                Part::Crust => &mut topography.crust,
                Part::Mantle => &mut topography.mantle,
            });
        });
    };
    rsx! {
        div { class: "fields",
            Select {
                id,
                class: "md:col-span-3 lg:col-span-4",
                label: label("relmo.gravity.density"),
                value: density.kind.map_or("", DensityType::as_str),
                options: choices(DensityType::ALL.iter().map(|it| it.as_str())),
                placeholder: i18n.t("general.choose"),
                error,
                onchange: move |name: String| edit(&|density| density.kind = DensityType::parse(&name)),
            }
            TextField {
                id: "{id}-details",
                class: "md:col-span-5 lg:col-span-8",
                label: label("relmo.gravity.densityDetails"),
                value: density.details,
                oninput: move |text: String| edit(&|density| density.details.clone_from(&text)),
            }
        }
    }
}

/// What stands in the header of the file with the coefficients.
#[component]
pub fn Characteristics() -> Element {
    let i18n = use_context::<I18n>();
    let mut form = use_context::<Form>();
    let model = form.model();
    let mistakes = form.general_mistakes();
    let error = |mistake| message(i18n, &mistakes, &[mistake]);
    let choose = i18n.t("general.choose");
    let tide_system = |it: &TideSystem| {
        let name = match it {
            TideSystem::ZeroTide => "technical.tideSystemOptions.zeroTide",
            TideSystem::MeanTide => "technical.tideSystemOptions.meanTide",
            TideSystem::TideFree => "technical.tideSystemOptions.tideFree",
        };
        (it.as_str().to_owned(), i18n.t(name))
    };
    let errors = |it: &Errors| {
        let name = match it {
            Errors::Calibrated => "technical.errorOptions.calibrated",
            Errors::Formal => "technical.errorOptions.formal",
            Errors::No => "technical.errorOptions.no",
        };
        (it.as_str().to_owned(), i18n.t(name))
    };
    let parameter = |it: &EllipsoidParameter| {
        let name = match it {
            EllipsoidParameter::SemiminorAxis => "technical.secondVariableOptions.axisB",
            EllipsoidParameter::Flattening => "technical.secondVariableOptions.flattening",
            EllipsoidParameter::InverseFlattening => {
                "technical.secondVariableOptions.reciprocalFlattening"
            }
        };
        (it.as_str().to_owned(), i18n.t(name))
    };
    let is_calibrated = model.errors == Some(Errors::Calibrated);
    let is_ellipsoidal = model.is_ellipsoidal();

    rsx! {
        Section { id: "characteristics", title: i18n.t("relmo.gravity.characteristics"), help: "help-technical",
            ModelFile {}
            div { class: "fields mt-0",
                Select {
                    id: "model-tide-system",
                    class: "xs:col-span-2 md:col-span-3 lg:col-span-2",
                    label: i18n.t("technical.tideSystem"),
                    help: "help-tide-system",
                    value: model.tide_system.map_or("", TideSystem::as_str),
                    options: TideSystem::ALL.iter().map(tide_system).collect::<Vec<_>>(),
                    placeholder: choose.clone(),
                    required: true,
                    error: error(Mistake::TideSystem),
                    onchange: move |name: String| form.edit_model(|model| model.tide_system = TideSystem::parse(&name)),
                }
                TextField {
                    id: "model-degree",
                    class: "xs:col-span-2",
                    kind: Input::Digits,
                    label: i18n.t("technical.degree"),
                    help: "help-degree",
                    value: model.degree,
                    required: true,
                    error: error(Mistake::Degree),
                    oninput: move |degree| form.edit_model(|model| model.degree = degree),
                }
                Select {
                    id: "model-errors",
                    class: "xs:col-span-2 md:col-span-3 lg:col-span-2",
                    label: i18n.t("technical.errors"),
                    help: "help-errors",
                    value: model.errors.map_or("", Errors::as_str),
                    options: Errors::ALL.iter().map(errors).collect::<Vec<_>>(),
                    placeholder: choose.clone(),
                    required: true,
                    error: error(Mistake::Errors),
                    onchange: move |name: String| form.edit_model(|model| model.errors = Errors::parse(&name)),
                }
                if is_calibrated {
                    TextArea {
                        id: "model-error-handling",
                        label: i18n.t("technical.errorHandling"),
                        value: model.error_handling,
                        required: true,
                        error: error(Mistake::ErrorHandling),
                        oninput: move |text| form.edit_model(|model| model.error_handling = text),
                    }
                }
                if is_ellipsoidal {
                    TextField {
                        id: "model-semimajor-axis",
                        class: "md:col-span-4 lg:col-span-3",
                        label: i18n.t("technical.referenceEllipsoid"),
                        help: "help-reference-ellipsoid",
                        value: model.ellipsoid.semimajor_axis,
                        required: true,
                        placeholder: "6378137.0",
                        error: error(Mistake::SemimajorAxis),
                        oninput: move |axis| form.edit_model(|model| model.ellipsoid.semimajor_axis = axis),
                    }
                    Select {
                        id: "model-parameter",
                        class: "md:col-span-4 lg:col-span-3",
                        label: i18n.t("technical.secondVariable"),
                        help: "help-second-variable",
                        value: model.ellipsoid.parameter.map_or("", EllipsoidParameter::as_str),
                        options: EllipsoidParameter::ALL.iter().map(parameter).collect::<Vec<_>>(),
                        placeholder: choose,
                        required: true,
                        error: error(Mistake::EllipsoidParameter),
                        onchange: move |name: String| form.edit_model(|model| {
                            model.ellipsoid.parameter = EllipsoidParameter::parse(&name);
                            // The value would stay in its field, but not get into the files.
                            if model.ellipsoid.parameter.is_none() {
                                model.ellipsoid.value.clear();
                            }
                        }),
                    }
                    TextField {
                        id: "model-parameter-value",
                        class: "md:col-span-4 lg:col-span-3",
                        label: i18n.t("relmo.gravity.ellipsoidValue"),
                        help: "help-second-variable",
                        value: model.ellipsoid.value,
                        required: true,
                        // The files only have a place for it if they know what it is.
                        readonly: model.ellipsoid.parameter.is_none(),
                        error: message(i18n, &mistakes, &[
                            Mistake::EllipsoidValue,
                            Mistake::SemiminorAxis,
                            Mistake::Flattening,
                            Mistake::InverseFlattening,
                        ]),
                        oninput: move |value| form.edit_model(|model| model.ellipsoid.value = value),
                    }
                } else {
                    TextField {
                        id: "model-radius",
                        class: "xs:col-span-2 md:col-span-4 lg:col-span-3",
                        label: i18n.t("relmo.gravity.radius"),
                        help: "help-radius",
                        value: model.radius,
                        required: true,
                        placeholder: "6378136.3",
                        error: error(Mistake::Radius),
                        oninput: move |radius| form.edit_model(|model| model.radius = radius),
                    }
                }
                TextField {
                    id: "model-gravity-constant",
                    class: "xs:col-span-2 md:col-span-4 lg:col-span-3",
                    label: i18n.t("technical.earthGravityConstant"),
                    help: "help-gravity-constant",
                    value: model.gravity_constant,
                    required: true,
                    placeholder: "3.986004415e14",
                    error: error(Mistake::GravityConstant),
                    oninput: move |value| form.edit_model(|model| model.gravity_constant = value),
                }
            }
        }
    }
}
