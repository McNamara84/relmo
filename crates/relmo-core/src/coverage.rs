//! Spatial coverage: a point or a rectangle in decimal degrees.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Shape {
    Point {
        lat: f64,
        lng: f64,
    },
    Rectangle {
        south: f64,
        west: f64,
        north: f64,
        east: f64,
    },
}

/// One entry as the form shows it. The coordinates stay text while someone types.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Coverage {
    /// Identifies the entry in the list. Not part of the metadata.
    pub id: u32,
    pub lat_min: String,
    pub lat_max: String,
    pub lng_min: String,
    pub lng_max: String,
    pub description: String,
}

impl Coverage {
    pub fn new(id: u32) -> Self {
        Self {
            id,
            ..Self::default()
        }
    }

    /// The shape to draw. As in ELMO, the two minimum values alone make a point.
    pub fn shape(&self) -> Option<Shape> {
        let lat = parse_latitude(&self.lat_min)?;
        let lng = parse_longitude(&self.lng_min)?;
        if self.lat_max.trim().is_empty() && self.lng_max.trim().is_empty() {
            return Some(Shape::Point { lat, lng });
        }
        Some(Shape::Rectangle {
            south: lat,
            west: lng,
            north: parse_latitude(&self.lat_max)?,
            east: parse_longitude(&self.lng_max)?,
        })
    }

    pub fn set_shape(&mut self, shape: Option<Shape>) {
        let (lat_min, lng_min, lat_max, lng_max) = match shape {
            None => Default::default(),
            Some(Shape::Point { lat, lng }) => (
                format_degrees(lat),
                format_degrees(lng),
                String::new(),
                String::new(),
            ),
            Some(Shape::Rectangle {
                south,
                west,
                north,
                east,
            }) => (
                format_degrees(south),
                format_degrees(west),
                format_degrees(north),
                format_degrees(east),
            ),
        };
        self.lat_min = lat_min;
        self.lng_min = lng_min;
        self.lat_max = lat_max;
        self.lng_max = lng_max;
    }
}

pub fn parse_latitude(value: &str) -> Option<f64> {
    parse_degrees(value, 90.0)
}

pub fn parse_longitude(value: &str) -> Option<f64> {
    parse_degrees(value, 180.0)
}

/// Accepts plain decimals such as `-13.5`, no exponents and no leading plus sign.
fn parse_degrees(value: &str, limit: f64) -> Option<f64> {
    let value = value.trim();
    let unsigned = value.strip_prefix('-').unwrap_or(value);
    let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, "0"));
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    if !digits(whole) || !digits(fraction) {
        return None;
    }
    value
        .parse::<f64>()
        .ok()
        .filter(|degrees| degrees.abs() <= limit)
}

/// Six decimal places are about ten centimetres, finer than any click on a map.
pub fn format_degrees(degrees: f64) -> String {
    let rounded = (degrees * 1e6).round() / 1e6;
    // Avoids "-0" for values just below zero.
    format!("{}", if rounded == 0.0 { 0.0 } else { rounded })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn coverage(values: [&str; 4]) -> Coverage {
        let [lat_min, lng_min, lat_max, lng_max] = values.map(str::to_owned);
        Coverage {
            lat_min,
            lng_min,
            lat_max,
            lng_max,
            ..Coverage::default()
        }
    }

    #[test]
    fn degrees_stay_in_range() {
        assert_eq!(parse_latitude("52.379"), Some(52.379));
        assert_eq!(parse_latitude("-90"), Some(-90.0));
        assert_eq!(parse_latitude("90.1"), None);
        assert_eq!(parse_longitude("179.999"), Some(179.999));
        for value in ["", "-", "52,3", "1e1", "+5", ".5", "5.", "NaN", "inf"] {
            assert_eq!(parse_longitude(value), None, "{value}");
        }
    }

    #[test]
    fn two_values_make_a_point_and_four_a_rectangle() {
        assert_eq!(
            coverage(["52.4", "13.1", "", ""]).shape(),
            Some(Shape::Point {
                lat: 52.4,
                lng: 13.1
            })
        );
        assert_eq!(
            coverage(["52", "13", "53", "14"]).shape(),
            Some(Shape::Rectangle {
                south: 52.0,
                west: 13.0,
                north: 53.0,
                east: 14.0
            })
        );
        assert_eq!(coverage(["52", "13", "53", ""]).shape(), None);
        assert_eq!(coverage(["52", "", "", ""]).shape(), None);
    }

    #[test]
    fn shapes_survive_the_way_through_the_form() {
        for shape in [
            Shape::Point {
                lat: -33.918861,
                lng: 18.4233,
            },
            Shape::Rectangle {
                south: -1.5,
                west: -70.25,
                north: 3.0,
                east: 0.0,
            },
        ] {
            let mut entry = coverage(["1", "2", "3", "4"]);
            entry.set_shape(Some(shape));
            assert_eq!(entry.shape(), Some(shape));
        }
        let mut entry = coverage(["1", "2", "3", "4"]);
        entry.set_shape(None);
        assert_eq!(entry, Coverage::default());
    }

    #[test]
    fn map_values_are_rounded() {
        assert_eq!(format_degrees(52.379_295_407_573_25), "52.379295");
        assert_eq!(format_degrees(-0.000_000_01), "0");
        assert_eq!(format_degrees(13.0), "13");
    }
}
