//! Reads the head of a file with the coefficients of a model (`.gfc`).
//!
//! <https://icgem.gfz.de/docs/ICGEM-Format-2023.pdf> describes the format: free text, then
//! lines with a keyword and its value between `begin_of_head` and `end_of_head`. Older
//! files have no `begin_of_head`, and people paste single lines into the form.

use super::{Errors, FileFormat, GravityModel, TideSystem, is_number};

/// How much of a file is enough for its head. The coefficients can take gigabytes.
pub const LARGEST_HEADER: usize = 1024 * 1024;

/// What came of reading a head.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Header {
    /// Whether there was anything to take over.
    pub has_values: bool,
    /// Whether it has a radius, although the form asks for an ellipsoid instead.
    pub has_unused_radius: bool,
}

impl GravityModel {
    /// Takes over what the head says about the model. Everything that it does not
    /// mention stays as it is.
    pub fn fill_from_header(&mut self, text: &str) -> Header {
        let keyword = |line: &str| line.split_whitespace().next().unwrap_or("").to_owned();
        let all: Vec<&str> = text.lines().collect();
        let end = all.iter().position(|line| keyword(line) == "end_of_head");
        let lines = &all[..end.unwrap_or(all.len())];
        let start = lines
            .iter()
            .position(|line| keyword(line) == "begin_of_head");

        let mut has_values = false;
        let mut has_radius = false;
        let mut has_format = false;
        let mut found = |has_value: bool| has_values |= has_value;
        // Sentences above the head can start with a keyword, too. The last one counts.
        for line in &lines[start.unwrap_or_default()..] {
            let mut words = line.split_whitespace();
            let (Some(keyword), Some(value)) = (words.next(), words.next()) else {
                continue;
            };
            match keyword {
                "modelname" | "model_name" => {
                    found(true);
                    self.name = without_ending(value).to_owned();
                }
                "format" => {
                    has_format = true;
                    let format = FileFormat::parse(value);
                    found(format.is_some());
                    self.file_format = format.or(self.file_format);
                }
                "tide_system" => {
                    let tide_system = TideSystem::parse(&value.replace('_', "-"));
                    found(tide_system.is_some());
                    self.tide_system = tide_system.or(self.tide_system);
                }
                "errors" => {
                    let errors = match value.to_ascii_lowercase().as_str() {
                        "calibrated_and_formal" => Some(Errors::Calibrated),
                        value => Errors::parse(value),
                    };
                    found(errors.is_some());
                    self.errors = errors.or(self.errors);
                }
                "max_degree" | "degree" if value.bytes().all(|byte| byte.is_ascii_digit()) => {
                    found(true);
                    self.degree = value.to_owned();
                }
                "radius" if is_number(value) => {
                    found(true);
                    has_radius = true;
                    // Even if the form does not show it now, it may do so later.
                    self.radius = value.to_owned();
                }
                "earth_gravity_constant" | "gravity_constant" if is_number(value) => {
                    found(true);
                    self.gravity_constant = value.to_owned();
                }
                _ => {}
            }
        }
        // Only files in the second version have to name it.
        if has_values && end.is_some() && !has_format && self.file_format.is_none() {
            self.file_format = Some(FileFormat::Icgem1);
        }
        Header {
            has_values,
            has_unused_radius: has_radius && self.is_ellipsoidal(),
        }
    }
}

/// Some files give their own name instead of that of the model.
fn without_ending(name: &str) -> &str {
    let ending = name.len().checked_sub(".gfc".len());
    match ending.and_then(|start| name.split_at_checked(start)) {
        Some((stem, ending)) if !stem.is_empty() && ending.eq_ignore_ascii_case(".gfc") => stem,
        _ => name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gravity::Representation;

    #[test]
    fn a_complete_head_fills_all_fields() {
        let mut model = GravityModel::default();
        let header = model.fill_from_header(
            "\
radius of the drill holes: unknown
errors 12
begin_of_head ================================================
product_type                gravity_field
format                      icgem2.0
modelname                   EIGEN-X
earth_gravity_constant      0.3986004415D+15
radius                      6378136.460
max_degree                  2190
errors                      calibrated_and_formal
tide_system                 tide_free

key    L    M        C              S
end_of_head ==================================================
gfc    0    0     1.0000e+00     0.0000e+00
radius 1
",
        );
        assert!(header.has_values && !header.has_unused_radius);
        assert_eq!(model.gravity_constant, "0.3986004415D+15");
        assert_eq!(model.radius, "6378136.460");
        assert_eq!(model.degree, "2190");
        assert_eq!(model.errors, Some(Errors::Calibrated));
        assert_eq!(model.tide_system, Some(TideSystem::TideFree));
        assert_eq!(model.name, "EIGEN-X");
        assert_eq!(model.file_format, Some(FileFormat::Icgem2));
    }

    #[test]
    fn missing_lines_change_nothing() {
        let mut model = GravityModel {
            degree: "60".to_owned(),
            tide_system: Some(TideSystem::ZeroTide),
            ..GravityModel::default()
        };
        // Neither begin_of_head nor a tide system, as in WGS72.
        assert!(model.fill_from_header("Errors of the past\r\nradius of Earth\r\nradius 0.6378135E+07\r\nerrors no\r\nend_of_head\r\n").has_values);
        assert_eq!(model.degree, "60");
        assert_eq!(model.radius, "0.6378135E+07");
        assert_eq!(model.errors, Some(Errors::No));
        assert_eq!(model.tide_system, Some(TideSystem::ZeroTide));

        let before = model.clone();
        let header =
            model.fill_from_header("tide_system unknown\nerrors n/a\nmax_degree\nformat x\n");
        assert!(!header.has_values);
        assert_eq!(model, before);
    }

    #[test]
    fn a_file_may_give_its_own_name_and_no_format() {
        // As in Tongji-GMMG2025S.
        let head = "begin_of_head\nmodelname Tongji-GMMG2025S.gfc\nmax_degree 300\n";
        let mut model = GravityModel::default();
        model.fill_from_header(head);
        assert_eq!(model.name, "Tongji-GMMG2025S");
        // Something that has been pasted may only be a part.
        assert_eq!(model.file_format, None);
        model.fill_from_header(&format!("{head}end_of_head"));
        assert_eq!(model.file_format, Some(FileFormat::Icgem1));

        model.file_format = Some(FileFormat::Icgem2);
        model.fill_from_header(&format!("{head}end_of_head"));
        assert_eq!(model.file_format, Some(FileFormat::Icgem2));

        for (value, expected) in [
            ("GO_CONS_GCF_2_TIM_R6.GFC", "GO_CONS_GCF_2_TIM_R6"),
            ("EIGEN-6C4", "EIGEN-6C4"),
            ("XGM2019e_2159.v1", "XGM2019e_2159.v1"),
            (".gfc", ".gfc"),
            ("Ü.gf", "Ü.gf"),
        ] {
            assert_eq!(without_ending(value), expected);
        }
    }

    #[test]
    fn ellipsoidal_harmonics_have_no_radius() {
        let mut model = GravityModel {
            representation: Some(Representation::Ellipsoidal),
            ..GravityModel::default()
        };
        assert!(!model.fill_from_header("max_degree 7200").has_unused_radius);
        assert!(model.fill_from_header("radius 6378137.0").has_unused_radius);
    }
}
