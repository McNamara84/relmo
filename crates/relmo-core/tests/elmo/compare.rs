//! Compares two files by their content. Layout does not matter, and neither does the
//! order of the entries in lists that have no order.

use roxmltree::{Document, Node};
use serde_json::Value;

/// Lists whose order says nothing, neither in DataCite nor in ISO.
const UNORDERED: &[&str] = &["dates", "geoLocations", "extent"];

/// The differences line by line, `-` for the first file and `+` for the second one.
pub fn xml_differences(first: &str, second: &str) -> String {
    let lines = |xml: &str| {
        let document = Document::parse(xml).unwrap_or_else(|error| panic!("{error}\n{xml}"));
        let mut lines = Vec::new();
        xml_lines(document.root_element(), "", &mut lines);
        lines
    };
    differences(&lines(first), &lines(second))
}

pub fn json_differences(first: &str, second: &str) -> String {
    let lines = |json: &str| {
        let value: Value = serde_json::from_str(json).unwrap();
        let mut lines = Vec::new();
        json_lines(&value, "", &mut lines);
        lines
    };
    differences(&lines(first), &lines(second))
}

/// One line per attribute and text, with the way to it in front.
fn xml_lines(element: Node, path: &str, lines: &mut Vec<String>) {
    let is_iso = element
        .tag_name()
        .namespace()
        .is_some_and(|uri| !uri.contains("datacite"));
    let path = format!("{path}/{}", element.tag_name().name());
    let before = lines.len();
    let mut attributes: Vec<_> = element
        .attributes()
        // The numbers of the periods follow the order of the entries, and ELMO names a
        // schema file on a developer's computer.
        .filter(|attribute| !(is_iso && ["id", "schemaLocation"].contains(&attribute.name())))
        .filter(|attribute| !(is_iso && attribute.value().is_empty()))
        .map(|attribute| format!("{path} @{}={:?}", attribute.name(), attribute.value()))
        .collect();
    attributes.sort();
    lines.append(&mut attributes);

    let children: Vec<_> = element.children().filter(Node::is_element).collect();
    if children.is_empty() {
        let text: String = element.children().filter_map(|node| node.text()).collect();
        if !text.trim().is_empty() {
            lines.push(format!("{path} {text:?}"));
        }
    }
    let mut groups: Vec<(&str, Vec<String>)> = Vec::new();
    for child in children {
        let mut group = Vec::new();
        xml_lines(child, &path, &mut group);
        groups.push((child.tag_name().name(), group));
    }
    if UNORDERED.contains(&element.tag_name().name()) {
        groups.sort_by(|a, b| a.1.cmp(&b.1));
    }
    // Places and periods of ISO lie among other elements, so only their own order is ignored.
    let mut extents: Vec<_> = (groups.iter())
        .filter(|(name, _)| *name == "extent")
        .map(|(_, group)| group.clone())
        .collect();
    extents.sort();
    let mut extents = extents.into_iter();
    for (name, group) in groups {
        lines.extend(if name == "extent" {
            extents.next().unwrap()
        } else {
            group
        });
    }
    // ELMO's ISO export contains empty elements where a dataset has no value. They say
    // nothing. In DataCite they stay visible, because JSON-LD shows them as empty lists.
    if lines.len() == before && !is_iso {
        lines.push(path);
    }
}

fn json_lines(value: &Value, path: &str, lines: &mut Vec<String>) {
    match value {
        Value::Object(entries) => {
            for (name, value) in entries {
                json_lines(value, &format!("{path}/{name}"), lines);
            }
        }
        Value::Array(entries) if !entries.is_empty() => {
            let mut groups: Vec<_> = entries
                .iter()
                .map(|value| {
                    let mut group = Vec::new();
                    json_lines(value, path, &mut group);
                    group
                })
                .collect();
            if UNORDERED
                .iter()
                .any(|name| path.contains(&format!("/{name}/")))
            {
                groups.sort();
            }
            lines.extend(groups.into_iter().flatten());
        }
        value => lines.push(format!("{path} {value}")),
    }
}

/// The shortest list of removed and added lines.
fn differences(first: &[String], second: &[String]) -> String {
    // common[i][j] is the length of the longest common part of first[i..] and second[j..].
    let mut common = vec![vec![0_u32; second.len() + 1]; first.len() + 1];
    for i in (0..first.len()).rev() {
        for j in (0..second.len()).rev() {
            common[i][j] = if first[i] == second[j] {
                common[i + 1][j + 1] + 1
            } else {
                common[i + 1][j].max(common[i][j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut text = String::new();
    while i < first.len() || j < second.len() {
        if i < first.len() && j < second.len() && first[i] == second[j] {
            (i, j) = (i + 1, j + 1);
        } else if j == second.len() || (i < first.len() && common[i + 1][j] >= common[i][j + 1]) {
            text += &format!("-{}\n", first[i]);
            i += 1;
        } else {
            text += &format!("+{}\n", second[j]);
            j += 1;
        }
    }
    text
}
