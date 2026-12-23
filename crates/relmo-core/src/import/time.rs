//! Dates and periods in files. DataCite also allows a year or a month alone, but the form
//! only has room for whole days.

use crate::validation;

/// Which end of a year or a month counts.
#[derive(Clone, Copy)]
enum Side {
    Start,
    End,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Moment {
    pub date: String,
    pub time: String,
    /// Offset from UTC
    pub zone: String,
}

/// The day of a text such as `2026-01-31` or `2026-01-31T08:00:00+01:00`. A period counts
/// by its start. A year or a month does not say which day is meant.
pub(super) fn day(text: &str) -> Option<String> {
    let text = text.split_once('/').map_or(text, |(start, _)| start).trim();
    let (date, _) = split_time_zone(text);
    let date = date.split_once('T').map_or(date, |(date, _)| date);
    validation::is_day(date).then(|| date.to_owned())
}

/// Start and end of a text such as `2026-01-31T08:00:00+01:00/2026-02-15`. A year or a
/// month lasts from its first to its last day. What is not a date stays empty.
pub(super) fn period(text: &str) -> [Moment; 2] {
    if let Some((start, end)) = text.split_once('/') {
        return [moment(start, Side::Start), moment(end, Side::End)];
    }
    let (start, end) = (moment(text, Side::Start), moment(text, Side::End));
    if start == end {
        [start, Moment::default()]
    } else {
        [start, end]
    }
}

/// The period as the form shows it if that is something else than the text says.
pub(super) fn changed_period(text: &str) -> Option<String> {
    let text = text.trim();
    let [start, end] = period(text);
    let is_exact = |text: &str, moment: &Moment| {
        // ISO 8601 writes two dots for an open end.
        let is_open = ["", ".."].contains(&text.trim());
        let has_date = day(text).is_some() || text.starts_with('T');
        is_open || has_date && text.contains('T') != moment.time.is_empty()
    };
    let is_same = match text.split_once('/') {
        Some((first, last)) => is_exact(first, &start) && is_exact(last, &end),
        None => is_exact(text, &start),
    };
    let shown = |moment: &Moment| {
        let separator = if moment.time.is_empty() { "" } else { "T" };
        [&moment.date, separator, &moment.time, &moment.zone].concat()
    };
    (!is_same).then(|| match [shown(&start), shown(&end)] {
        [start, end] if start.is_empty() && end.is_empty() => String::new(),
        [start, end] => format!("{start}/{end}"),
    })
}

fn moment(text: &str, side: Side) -> Moment {
    let (rest, zone) = split_time_zone(text.trim());
    let (date, time) = rest.split_once('T').unwrap_or((rest, ""));
    let Some(date) = whole_day(date, side) else {
        return Moment::default();
    };
    // Fractions of a second have no place in the form.
    let time = time.split('.').next().unwrap_or_default();
    let time = if validation::is_time(time) { time } else { "" };
    let zone = if time.is_empty() { "" } else { zone };
    Moment {
        date,
        time: time.to_owned(),
        zone: zone.to_owned(),
    }
}

/// The first or the last day of a year or a month. A day stays as it is. Files that are not
/// finished can have a time without a date.
fn whole_day(date: &str, side: Side) -> Option<String> {
    if date.is_empty() {
        return Some(String::new());
    }
    let days: &[&str] = match (date.len(), side) {
        (4, Side::Start) => &["-01-01"],
        (4, Side::End) => &["-12-31"],
        (7, Side::Start) => &["-01"],
        (7, Side::End) => &["-31", "-30", "-29", "-28"],
        _ => &[""],
    };
    (days.iter().map(|day| format!("{date}{day}"))).find(|date| validation::is_day(date))
}

fn split_time_zone(text: &str) -> (&str, &str) {
    if let Some(rest) = text.strip_suffix('Z') {
        return (rest, "+00:00");
    }
    let start = text.len().saturating_sub("+00:00".len());
    let is_zone = |zone: &str| {
        let bytes = zone.as_bytes();
        bytes.len() == 6
            && matches!(bytes[0], b'+' | b'-')
            && bytes[3] == b':'
            && [1, 2, 4, 5]
                .iter()
                .all(|&index| bytes[index].is_ascii_digit())
    };
    match text.split_at_checked(start) {
        Some((rest, zone)) if is_zone(zone) => (rest, zone),
        _ => (text, ""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn years_and_months_become_whole_days() {
        for (text, start, end, changed) in [
            ("2019/2021", "2019-01-01", "2021-12-31", true),
            ("2019", "2019-01-01", "2019-12-31", true),
            ("2020-02", "2020-02-01", "2020-02-29", true),
            ("2021-02/2021-04", "2021-02-01", "2021-04-30", true),
            ("2019-05-03/2021", "2019-05-03", "2021-12-31", true),
            ("2019/", "2019-01-01", "", true),
            ("/2021-13", "", "", true),
            ("in spring", "", "", true),
            ("2020-02-30", "", "", true),
            ("2019-05-03", "2019-05-03", "", false),
            ("2019-05-03/2019-05-03", "2019-05-03", "2019-05-03", false),
            ("2019-05-03/..", "2019-05-03", "", false),
            ("/2019-05-03", "", "2019-05-03", false),
            ("", "", "", false),
        ] {
            let [first, last] = period(text);
            assert_eq!((&*first.date, &*last.date), (start, end), "{text}");
            let shown = match (start, end) {
                ("", "") => String::new(),
                _ => format!("{start}/{end}"),
            };
            assert_eq!(changed_period(text), changed.then_some(shown), "{text}");
        }
    }

    #[test]
    fn times_keep_their_zone() {
        let text = "2026-01-31T08:00:00.5+01:00/2026-02-01T09:30Z";
        let moment = |date: &str, time: &str, zone: &str| Moment {
            date: date.to_owned(),
            time: time.to_owned(),
            zone: zone.to_owned(),
        };
        let expected = [
            moment("2026-01-31", "08:00:00", "+01:00"),
            moment("2026-02-01", "09:30", "+00:00"),
        ];
        assert_eq!(period(text), expected);
        assert_eq!(changed_period(text), None);
        let changed = changed_period("2026-01-31T25:00");
        assert_eq!(changed.as_deref(), Some("2026-01-31/"));

        // A file that is not finished
        let expected = [Moment::default(), moment("", "08:00", "+01:00")];
        assert_eq!(period("/T08:00+01:00"), expected);
        assert_eq!(changed_period("/T08:00+01:00"), None);
    }

    #[test]
    fn a_day_is_not_a_month() {
        assert_eq!(day("2020-05-01T12:00:00Z").as_deref(), Some("2020-05-01"));
        assert_eq!(day(" 2020-05-01 ").as_deref(), Some("2020-05-01"));
        let period = "2020-05-01/2020-06-01";
        assert_eq!(day(period).as_deref(), Some("2020-05-01"));
        for text in ["2020-05", "2020", "2020/2021-01-01", "", "May"] {
            assert_eq!(day(text), None, "{text}");
        }
    }
}
