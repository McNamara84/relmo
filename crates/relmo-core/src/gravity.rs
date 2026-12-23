//! Models of a gravity field, as ICGEM, the International Centre for Global Earth Models,
//! collects them.
//!
//! The words come from ICGEM's schema. A test compares them.

mod header;

pub use header::{Header, LARGEST_HEADER};

use serde::{Deserialize, Serialize};

use crate::dataset::{Dataset, Description, Keyword, RelatedWork, trim};
use crate::text;
use crate::vocabulary::{
    DescriptionType, IdentifierType, KeywordThesaurus, RelationType, TitleType, vocabulary,
};

vocabulary! {
    ModelType {
        Static = "Static",
        Temporal = "Temporal",
        Topographic = "Topographic",
        Simulated = "Simulated",
    }
}

vocabulary! {
    /// The functions whose coefficients the model consists of.
    Representation {
        Spherical = "Spherical harmonics",
        Ellipsoidal = "Ellipsoidal harmonics",
    }
}

vocabulary! {
    FileFormat {
        Icgem1 = "icgem1.0",
        Icgem2 = "icgem2.0",
    }
}

vocabulary! {
    #[derive(Default)]
    CelestialBody {
        #[default]
        Earth = "Earth",
        Moon = "Moon of the Earth",
        Mars = "Mars",
        Ceres = "Ceres",
        Venus = "Venus",
        Other = "Other",
    }
}

vocabulary! {
    /// How the model treats the permanent part of the tides.
    TideSystem {
        ZeroTide = "Zero-tide",
        MeanTide = "Mean-tide",
        TideFree = "Tide-free",
    }
}

vocabulary! {
    /// The kind of errors that the file contains next to the coefficients.
    Errors {
        Calibrated = "Calibrated",
        Formal = "Formal",
        No = "No",
    }
}

vocabulary! {
    LayerApproach {
        Single = "Single-layer",
        Multi = "Multi-layer",
    }
}

vocabulary! {
    /// Where the effect of the masses was calculated.
    ModellingDomain {
        Spatial = "Spatial",
        Spectral = "Spectral",
    }
}

vocabulary! {
    Approximation {
        Spherical = "Spherical",
        Ellipsoidal = "Ellipsoidal",
    }
}

vocabulary! {
    DensityType {
        Constant = "Constant",
        LayerSpecific = "Layer-specific",
        Model = "Density model",
    }
}

vocabulary! {
    /// The value that describes an ellipsoid together with its semimajor axis.
    EllipsoidParameter {
        SemiminorAxis = "semiminorAxisB",
        Flattening = "flattening",
        InverseFlattening = "inverseFlattening",
    }
}

vocabulary! {
    #[derive(Default)]
    SourceType {
        #[default]
        Satellite = "Satellite",
        Ground = "Ground data",
        Altimetry = "Altimetry",
        Model = "Model",
        Terrain = "Elevation/Terrain",
    }
}

vocabulary! {
    /// What a source is exactly. Each type of source has its own choices.
    SourceDetail {
        Terrestrial = "Terrestrial",
        Shipborne = "Shipborne",
        Airborne = "Airborne",
        ComputedFromModel = "Ground data computed from GGM",
        Other = "Other",
        AltimetryObservations = "Direct observations from altimetry satellites",
        AltimetryGrids = "Altimetric gridded datasets",
        GlobalModel = "Global Gravitational Model",
        TopographicModel = "Topographic gravity model",
        Bathymetry = "Bathymetry",
        Isostasy = "Isostasy",
        ElevationModel = "Digital Elevation Model (DEM/DTM)",
        DensityModel = "Density model",
    }
}

impl SourceType {
    /// The choices in the order of ELMO.
    pub fn details(self) -> &'static [SourceDetail] {
        use SourceDetail as Detail;
        match self {
            Self::Satellite => &[],
            Self::Ground => &[
                Detail::Terrestrial,
                Detail::Shipborne,
                Detail::Airborne,
                Detail::ComputedFromModel,
                Detail::Other,
            ],
            Self::Altimetry => &[Detail::AltimetryObservations, Detail::AltimetryGrids],
            Self::Model => &[Detail::GlobalModel, Detail::TopographicModel],
            Self::Terrain => &[
                Detail::Bathymetry,
                Detail::Isostasy,
                Detail::ElevationModel,
                Detail::DensityModel,
            ],
        }
    }
}

/// What ICGEM needs to know about a model, besides the metadata that every dataset has.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GravityModel {
    #[serde(rename = "type")]
    pub kind: Option<ModelType>,
    pub representation: Option<Representation>,
    pub file_format: Option<FileFormat>,
    pub celestial_body: CelestialBody,
    /// Without spaces, for example `GOCO06s`.
    pub name: String,

    /// What a static model says about coefficients that change with time. `None` if it
    /// has no such coefficients.
    pub time_variable_coefficients: Option<String>,
    pub temporal: Temporal,
    pub topography: Topography,

    pub tide_system: Option<TideSystem>,
    /// The highest degree and order of the coefficients.
    pub degree: String,
    pub errors: Option<Errors>,
    /// How calibrated errors were calculated.
    pub error_handling: String,
    /// In metres, as in the file with the coefficients.
    pub radius: String,
    pub ellipsoid: Ellipsoid,
    /// The product of the gravitational constant and the mass of the body.
    pub gravity_constant: String,

    pub sources: Vec<DataSource>,
    pub texts: Texts,
}

/// Only for temporal models.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Temporal {
    pub start: String,
    pub end: String,
    /// The days between two releases.
    pub resolution: String,
    pub institution: String,
    pub release: String,
}

/// Only for topographic models.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Topography {
    pub layers: Option<LayerApproach>,
    pub domain: Option<ModellingDomain>,
    pub approximation: Option<Approximation>,
    /// Whether crust and mantle have densities of their own instead of a common one.
    pub is_separate: bool,
    pub density: Density,
    pub crust: Density,
    pub mantle: Density,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Density {
    #[serde(rename = "type")]
    pub kind: Option<DensityType>,
    pub details: String,
}

/// The ellipsoid that ellipsoidal harmonics refer to.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Ellipsoid {
    /// In metres.
    pub semimajor_axis: String,
    pub parameter: Option<EllipsoidParameter>,
    pub value: String,
}

/// Something that the model was calculated from.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DataSource {
    #[serde(rename = "type")]
    pub kind: SourceType,
    pub description: String,
    /// GCMD Platforms, only for satellites.
    pub satellites: Vec<Keyword>,
    /// For everything but satellites.
    pub detail: Option<SourceDetail>,
    /// In metres, only for isostasy.
    pub compensation_depth: String,
    /// The name and the two identifiers are only for models.
    pub model_name: String,
    pub identifier: String,
    pub identifier_type: Option<IdentifierType>,
}

/// Descriptions that DataCite has no type for.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Texts {
    pub model: String,
    pub input_data: String,
    pub processing: String,
    pub features: String,
}

impl Texts {
    /// The texts with their names in ICGEM's files.
    pub fn sections(&self) -> [(&'static str, &String); 4] {
        [
            ("General model description", &self.model),
            ("Input data", &self.input_data),
            ("Processing procedures", &self.processing),
            (
                "Specific features of resulting gravity field",
                &self.features,
            ),
        ]
    }

    pub(crate) fn section_mut(&mut self, name: &str) -> Option<&mut String> {
        let names = Self::default().sections().map(|(name, _)| name);
        let index = names.iter().position(|it| it.eq_ignore_ascii_case(name))?;
        let texts = [
            &mut self.model,
            &mut self.input_data,
            &mut self.processing,
            &mut self.features,
        ];
        texts.into_iter().nth(index)
    }
}

/// Whether this is a number without a sign such as `6378136.3` or `0.3986E+15`. Some
/// files write `D` for the exponent, as Fortran does.
pub fn is_number(value: &str) -> bool {
    let is_digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    let value = value.trim();
    let (mantissa, exponent) = match value.split_once(['e', 'E', 'd', 'D']) {
        Some((mantissa, exponent)) => (mantissa, Some(exponent)),
        None => (value, None),
    };
    let (whole, fraction) = match mantissa.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (mantissa, None),
    };
    is_digits(whole)
        && fraction.is_none_or(is_digits)
        && exponent.is_none_or(|it| is_digits(it.strip_prefix(['+', '-']).unwrap_or(it)))
}

/// The value of a number that [`is_number`] accepts.
pub(crate) fn value(number: &str) -> Option<f64> {
    let number = Some(number.trim()).filter(|number| is_number(number))?;
    number.replace(['d', 'D'], "E").parse().ok()
}

/// Whether this is a number that a length or a mass can have.
pub(crate) fn is_positive(number: &str) -> bool {
    value(number).is_some_and(|value| value > 0.0 && value.is_finite())
}

/// XML does not know the exponent of Fortran.
fn normalize_number(value: &mut String) {
    trim(value);
    if is_number(value) {
        *value = value.replace(['d', 'D'], "E");
    }
}

impl GravityModel {
    /// A new model, with a first source to fill in as in ELMO.
    pub fn new() -> Self {
        Self {
            sources: vec![DataSource::default()],
            ..Self::default()
        }
    }

    /// The main title as catalogues show it. It names the model.
    pub fn title(&self, title: &str) -> String {
        if title.to_lowercase().contains(&self.name.to_lowercase()) {
            title.to_owned()
        } else {
            format!("{}: {title}", self.name)
        }
    }

    /// The opposite of [`Self::title`]: the title without the name that it adds. Otherwise
    /// the old name would stay in the title of a file after somebody has changed it.
    fn title_without_name<'a>(&self, title: &'a str) -> &'a str {
        let rest = (title.strip_prefix(&self.name)).and_then(|rest| rest.strip_prefix(": "));
        rest.filter(|rest| self.title(rest) == title)
            .unwrap_or(title)
    }

    pub fn is_ellipsoidal(&self) -> bool {
        self.representation == Some(Representation::Ellipsoidal)
    }

    /// Leaves out what the form does not show for this type of model.
    pub(crate) fn normalize(&mut self) {
        for field in [&mut self.name, &mut self.degree] {
            trim(field);
        }
        for text in [
            &mut self.error_handling,
            &mut self.texts.model,
            &mut self.texts.input_data,
            &mut self.texts.processing,
            &mut self.texts.features,
        ] {
            normalize_text(text);
        }

        self.time_variable_coefficients = (self.time_variable_coefficients.take())
            .filter(|_| self.kind == Some(ModelType::Static))
            .map(|mut text| {
                normalize_text(&mut text);
                text
            })
            .filter(|text| !text.is_empty());
        if self.kind == Some(ModelType::Temporal) {
            self.temporal.normalize();
        } else {
            self.temporal = Temporal::default();
        }
        if self.kind == Some(ModelType::Topographic) {
            self.topography.normalize();
        } else {
            self.topography = Topography::default();
        }

        if self.errors != Some(Errors::Calibrated) {
            self.error_handling.clear();
        }
        if self.is_ellipsoidal() {
            self.radius.clear();
            normalize_number(&mut self.ellipsoid.semimajor_axis);
            normalize_number(&mut self.ellipsoid.value);
        } else {
            normalize_number(&mut self.radius);
            self.ellipsoid = Ellipsoid::default();
        }
        normalize_number(&mut self.gravity_constant);

        self.sources.iter_mut().for_each(DataSource::normalize);
        self.sources
            .retain(|source| *source != DataSource::default());
        // A file has one entry for each satellite. Those with the same description
        // belong together.
        self.sources.dedup_by(|next, first| {
            let is_same = [&next, &first]
                .iter()
                .all(|source| !source.satellites.is_empty())
                && next.description == first.description;
            if is_same {
                for satellite in next.satellites.drain(..) {
                    if !first.satellites.contains(&satellite) {
                        first.satellites.push(satellite);
                    }
                }
            }
            is_same
        });
    }
}

fn normalize_text(text: &mut String) {
    *text = text::unix_lines(text.trim());
}

impl Temporal {
    fn normalize(&mut self) {
        for field in [
            &mut self.start,
            &mut self.end,
            &mut self.resolution,
            &mut self.institution,
            &mut self.release,
        ] {
            trim(field);
        }
    }
}

impl Topography {
    /// The parts of the body that have a density, with their names in ICGEM's files.
    pub fn densities(&self) -> Vec<(&'static str, &Density)> {
        if self.is_separate {
            vec![("Mantle", &self.mantle), ("Crust", &self.crust)]
        } else {
            vec![("Whole", &self.density)]
        }
    }

    fn normalize(&mut self) {
        if self.is_separate {
            self.density = Density::default();
        } else {
            self.crust = Density::default();
            self.mantle = Density::default();
        }
        for density in [&mut self.density, &mut self.crust, &mut self.mantle] {
            trim(&mut density.details);
        }
        let is_empty = |density: &Density| *density == Density::default();
        self.is_separate &= !(is_empty(&self.crust) && is_empty(&self.mantle));
    }
}

impl DataSource {
    fn normalize(&mut self) {
        normalize_text(&mut self.description);
        if self.kind == SourceType::Satellite {
            for satellite in &mut self.satellites {
                satellite.thesaurus = KeywordThesaurus::Platforms;
                satellite.normalize();
                // Keywords that came with a file may only have a name.
                if satellite.scheme.is_empty() {
                    satellite.scheme = "NASA/GCMD Earth Platforms Keywords".to_owned();
                }
                if satellite.scheme_uri.is_empty() {
                    satellite.scheme_uri =
                        "https://gcmd.earthdata.nasa.gov/kms/concepts/concept_scheme/platforms"
                            .to_owned();
                }
                if satellite.language.is_empty() {
                    satellite.language = "en".to_owned();
                }
            }
            self.satellites
                .retain(|satellite| !satellite.text.is_empty());
        } else {
            self.satellites.clear();
        }
        self.detail = (self.detail).filter(|detail| self.kind.details().contains(detail));
        if self.detail == Some(SourceDetail::Isostasy) {
            trim(&mut self.compensation_depth);
        } else {
            self.compensation_depth.clear();
        }
        if self.kind == SourceType::Model {
            trim(&mut self.model_name);
            let mut work = RelatedWork {
                identifier: std::mem::take(&mut self.identifier),
                identifier_type: self.identifier_type,
                relation: None,
            };
            work.normalize();
            self.identifier = work.identifier;
            self.identifier_type = work.identifier_type.filter(|_| !self.identifier.is_empty());
        } else {
            self.model_name.clear();
            self.identifier.clear();
            self.identifier_type = None;
        }
    }
}

/// The dataset as everybody finds it who does not know the format of ICGEM: the title
/// names the model, the satellites are keywords, the models it is based on are related
/// works, and the abstract contains all descriptions.
///
/// Expects and returns a normalized dataset.
pub(crate) fn for_datacite(mut dataset: Dataset) -> Dataset {
    let Some(model) = dataset.gravity.take() else {
        return dataset;
    };

    let mut titles = dataset.titles.iter_mut();
    let main_title = titles.find(|title| title.kind == TitleType::MainTitle);
    if let Some(title) = main_title {
        title.text = model.title(&title.text);
    }

    for source in &model.sources {
        // Whoever filled in the keyword or the work decides what the files say about it.
        for satellite in &source.satellites {
            let is_known = (dataset.keywords.iter())
                .any(|known| known.id == satellite.id && known.text == satellite.text);
            if !is_known {
                dataset.keywords.push(satellite.clone());
            }
        }
        let is_known = (dataset.related_works.iter()).any(|work| {
            work.identifier == source.identifier && work.identifier_type == source.identifier_type
        });
        if source.identifier_type.is_some() && !is_known {
            dataset.related_works.push(RelatedWork {
                identifier: source.identifier.clone(),
                identifier_type: source.identifier_type,
                relation: Some(RelationType::IsDerivedFrom),
            });
        }
    }

    let texts = model.texts.sections().map(|(_, text)| text.as_str());
    let texts = [dataset.description(DescriptionType::Abstract).unwrap_or("")]
        .into_iter()
        .chain(texts);
    let text = texts
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");
    (dataset.descriptions).retain(|entry| entry.kind != DescriptionType::Abstract);
    let kind = DescriptionType::Abstract;
    dataset.descriptions.push(Description { kind, text });

    dataset.gravity = Some(model);
    dataset.normalized()
}

/// The opposite of [`for_datacite`] for a dataset from a file: leaves out what the file only
/// says because of the model. The form would otherwise keep it when the model changes.
///
/// Expects a normalized dataset. The abstract is not here, because the files of ICGEM have
/// their own one.
pub(crate) fn from_datacite(mut dataset: Dataset) -> Dataset {
    let Some(model) = &dataset.gravity else {
        return dataset;
    };

    let mut titles = dataset.titles.iter_mut();
    let main_title = titles.find(|title| title.kind == TitleType::MainTitle);
    if let Some(title) = main_title {
        title.text = model.title_without_name(&title.text).to_owned();
    }
    dataset.keywords.retain(|keyword| {
        let mut satellites = model.sources.iter().flat_map(|source| &source.satellites);
        !satellites.any(|it| it.id == keyword.id && it.text == keyword.text)
    });
    dataset.related_works.retain(|work| {
        let is_source = |source: &DataSource| {
            source.identifier_type.is_some()
                && work.identifier == source.identifier
                && work.identifier_type == source.identifier_type
        };
        work.relation != Some(RelationType::IsDerivedFrom) || !model.sources.iter().any(is_source)
    });
    dataset
}
