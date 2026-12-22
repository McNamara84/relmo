//! DataCite as JSON-LD, in the shape of DataCite's linked data context.

use serde::ser::{Serialize, SerializeMap, SerializeSeq, Serializer};
use serde_json::ser::{PrettyFormatter, Serializer as JsonSerializer};

use crate::xml::{Element, Node};

/// Turns the DataCite XML into JSON. Elements that repeat become a list.
pub fn document(resource: &Element, context: &str) -> String {
    let mut json = Vec::new();
    let formatter = PrettyFormatter::with_indent(b"    ");
    Document { resource, context }
        .serialize(&mut JsonSerializer::with_formatter(&mut json, formatter))
        .expect("text and lists can always be written");
    let mut json = String::from_utf8(json).expect("JSON is UTF-8");
    json.push('\n');
    json
}

struct Document<'a> {
    resource: &'a Element,
    context: &'a str,
}

impl Serialize for Document<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("@context", self.context)?;
        let doi = self.resource.child_content("identifier");
        if !doi.is_empty() {
            map.serialize_entry("@id", &format!("https://doi.org/{doi}"))?;
        }
        serialize_children(self.resource, &mut map)?;
        map.end()
    }
}

struct Value<'a>(&'a Element);

impl Serialize for Value<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let Self(element) = *self;
        if element.attributes.is_empty() && element.children.is_empty() {
            // An empty list of entries.
            return serializer.serialize_seq(Some(0))?.end();
        }
        let mut map = serializer.serialize_map(None)?;
        if !element.attributes.is_empty() {
            map.serialize_entry("attrs", &Attributes(element))?;
        }
        serialize_children(element, &mut map)?;
        let text: String = element
            .children
            .iter()
            .filter_map(|node| match node {
                Node::Text(text) => Some(text.as_str()),
                Node::Element(_) => None,
            })
            .collect();
        if !text.is_empty() {
            map.serialize_entry("value", &text)?;
        }
        map.end()
    }
}

struct Attributes<'a>(&'a Element);

impl Serialize for Attributes<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let attributes = self.0.attributes.iter();
        serializer.collect_map(
            attributes.map(|(name, value)| (name.strip_prefix("xml:").unwrap_or(name), value)),
        )
    }
}

fn serialize_children<M: SerializeMap>(element: &Element, map: &mut M) -> Result<(), M::Error> {
    let mut written: Vec<&str> = Vec::new();
    for child in element.elements() {
        let name = child.name.as_ref();
        if written.contains(&name) {
            continue;
        }
        written.push(name);
        let entries: Vec<_> = element.all(name).map(Value).collect();
        match entries.as_slice() {
            [entry] => map.serialize_entry(name, entry)?,
            entries => map.serialize_entry(name, entries)?,
        }
    }
    Ok(())
}
