//! Spatial and temporal coverage: a point or a rectangle in decimal degrees, and a period.

use std::borrow::Cow;

use serde::{Deserialize, Serialize};

use crate::text;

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
#[serde(rename_all = "camelCase", default)]
pub struct Coverage {
    pub lat_min: String,
    pub lat_max: String,
    pub lng_min: String,
    pub lng_max: String,
    pub description: String,
    /// `YYYY-MM-DD`
    pub date_start: String,
    /// `HH:MM`, or `HH:MM:SS` from files that contain seconds.
    pub time_start: String,
    pub date_end: String,
    pub time_end: String,
    /// Offset from UTC such as `+01:00`. Belongs to the times.
    pub timezone: String,
    /// The offset at the end, if it is a different one because of daylight saving time.
    pub timezone_end: String,
    /// The place that the offsets come from, such as `Europe/Berlin`. Only the ISO part of
    /// a file contains it.
    pub zone: String,
}

impl Coverage {
    pub(crate) fn normalize(&mut self) {
        for coordinate in [
            &mut self.lat_min,
            &mut self.lat_max,
            &mut self.lng_min,
            &mut self.lng_max,
        ] {
            *coordinate = shorten_decimal(&with_point(coordinate.trim()));
        }
        self.description = text::unix_lines(self.description.trim());
        for field in [
            &mut self.date_start,
            &mut self.time_start,
            &mut self.date_end,
            &mut self.time_end,
            &mut self.timezone,
            &mut self.timezone_end,
            &mut self.zone,
        ] {
            *field = field.trim().to_owned();
        }
        for time in [&mut self.time_start, &mut self.time_end] {
            if time.len() == "HH:MM:SS".len() && time.ends_with(":00") {
                time.truncate("HH:MM".len());
            }
        }
        // The form always has a time zone selected, so it says nothing on its own.
        if !self.has_time() {
            self.timezone.clear();
            self.zone.clear();
        }
        if !self.has_time() || self.timezone_end == self.timezone {
            self.timezone_end.clear();
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        *self
            == Self {
                timezone: self.timezone.clone(),
                timezone_end: self.timezone_end.clone(),
                zone: self.zone.clone(),
                ..Self::default()
            }
    }

    pub fn has_time(&self) -> bool {
        !self.time_start.trim().is_empty() || !self.time_end.trim().is_empty()
    }

    pub fn has_date(&self) -> bool {
        !self.date_start.is_empty() || !self.date_end.is_empty()
    }

    /// The period as DataCite writes it, `start/end`. One side stays empty if it is not known.
    pub(crate) fn period(&self) -> Option<String> {
        (self.has_date() || self.has_time()).then(|| format!("{}/{}", self.start(), self.end()))
    }

    pub(crate) fn start(&self) -> String {
        moment(&self.date_start, &self.time_start, &self.timezone)
    }

    pub(crate) fn end(&self) -> String {
        let timezone = if self.timezone_end.is_empty() {
            &self.timezone
        } else {
            &self.timezone_end
        };
        moment(&self.date_end, &self.time_end, timezone)
    }

    /// The coordinates in the order south, west, north, east.
    fn coordinates(&self) -> [&String; 4] {
        [&self.lat_min, &self.lng_min, &self.lat_max, &self.lng_max]
    }

    pub fn has_coordinates(&self) -> bool {
        (self.coordinates().iter()).any(|value| !value.trim().is_empty())
    }

    /// Whether there are two minimum values at most.
    pub(crate) fn is_point(&self) -> bool {
        self.lat_max.trim().is_empty() && self.lng_max.trim().is_empty()
    }

    /// The shape to draw. As in ELMO, the two minimum values alone make a point.
    pub fn shape(&self) -> Option<Shape> {
        let lat = parse_latitude(&self.lat_min)?;
        let lng = parse_longitude(&self.lng_min)?;
        if self.is_point() {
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

/// Many languages write decimals with a comma.
fn with_point(value: &str) -> Cow<'_, str> {
    if value.contains('.') || value.matches(',').count() != 1 {
        return value.into();
    }
    value.replace(',', ".").into()
}

/// Accepts plain decimals such as `-13.5` or `-13,5`, no exponents and no leading plus sign.
fn parse_degrees(value: &str, limit: f64) -> Option<f64> {
    let value = &*with_point(value.trim());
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

/// `2026-01-31T08:00:00+01:00`, or only the date if there is no time. A time without a date
/// is not finished, but should not get lost either.
fn moment(date: &str, time: &str, timezone: &str) -> String {
    if time.is_empty() {
        return date.to_owned();
    }
    let seconds = if time.len() == "HH:MM".len() {
        ":00"
    } else {
        ""
    };
    format!("{date}T{time}{seconds}{timezone}")
}

/// Removes zeros at the end of a decimal, `52.10` becomes `52.1`. Other text stays as it is.
fn shorten_decimal(value: &str) -> String {
    if parse_degrees(value, f64::MAX).is_none() || !value.contains('.') {
        return value.to_owned();
    }
    let short = value.trim_end_matches('0').trim_end_matches('.');
    if short == "-0" { "0" } else { short }.to_owned()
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
    fn saving_shortens_numbers_and_times() {
        let mut entry = Coverage {
            time_start: "08:00:00".into(),
            time_end: " 18:30:15 ".into(),
            timezone: "+01:00".into(),
            description: "Depth 1.50".into(),
            ..coverage(["52,100", "-0.0", "10", "5."])
        };
        entry.normalize();
        assert_eq!(
            [
                &entry.lat_min,
                &entry.lng_min,
                &entry.lat_max,
                &entry.lng_max
            ],
            ["52.1", "0", "10", "5."]
        );
        assert_eq!([&entry.time_start, &entry.time_end], ["08:00", "18:30:15"]);
        assert_eq!(entry.timezone, "+01:00");
        assert_eq!(entry.description, "Depth 1.50");
    }

    #[test]
    fn summer_and_winter_can_have_different_offsets() {
        let mut entry = Coverage {
            date_start: "2026-01-01".into(),
            time_start: "08:00".into(),
            date_end: "2026-07-01".into(),
            time_end: "08:00".into(),
            timezone: "+01:00".into(),
            timezone_end: "+02:00".into(),
            zone: "Europe/Berlin".into(),
            ..Coverage::default()
        };
        entry.normalize();
        assert_eq!(
            entry.period().unwrap(),
            "2026-01-01T08:00:00+01:00/2026-07-01T08:00:00+02:00"
        );
        entry.timezone_end = "+01:00".into();
        entry.normalize();
        assert_eq!(entry.timezone_end, "");
        assert_eq!(entry.end(), "2026-07-01T08:00:00+01:00");
    }

    #[test]
    fn a_time_zone_alone_says_nothing() {
        let mut entry = Coverage {
            timezone: "+01:00".into(),
            zone: "Europe/Berlin".into(),
            ..Coverage::default()
        };
        assert!(entry.is_empty());
        entry.date_start = "2026-01-01".into();
        entry.normalize();
        assert!(!entry.is_empty() && entry.has_date());
        assert_eq!(entry.timezone, "");
    }

    #[test]
    fn degrees_stay_in_range() {
        assert_eq!(parse_latitude("52.379"), Some(52.379));
        assert_eq!(parse_latitude("-90"), Some(-90.0));
        assert_eq!(parse_latitude("90.1"), None);
        assert_eq!(parse_longitude("179.999"), Some(179.999));
        assert_eq!(parse_latitude("-52,3"), Some(-52.3));
        for value in [
            "", "-", "1,234.5", "1,2,3", "1e1", "+5", ".5", "5.", "NaN", "inf",
        ] {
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
