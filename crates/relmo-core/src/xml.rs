//! A small XML tree for writing exports and reading imports.
//!
//! Exports only need elements, attributes and text, and imports only look at local
//! names. That keeps both sides independent of prefixes and of the exact layout.

use std::borrow::Cow;
use std::fmt;

type Name = Cow<'static, str>;

#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Element(Element),
    Text(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Element {
    pub name: Name,
    pub attributes: Vec<(Name, String)>,
    pub children: Vec<Node>,
}

impl Element {
    pub fn new(name: impl Into<Name>) -> Self {
        Self {
            name: name.into(),
            attributes: Vec::new(),
            children: Vec::new(),
        }
    }

    /// An element that holds only text, or nothing if the text is empty.
    pub fn with_text(name: impl Into<Name>, text: impl Into<String>) -> Self {
        Self::new(name).text(text)
    }

    pub fn attribute(mut self, name: impl Into<Name>, value: impl Into<String>) -> Self {
        self.attributes.push((name.into(), value.into()));
        self
    }

    pub fn text(mut self, text: impl Into<String>) -> Self {
        let text = text.into();
        if !text.is_empty() {
            self.children.push(Node::Text(text));
        }
        self
    }

    pub fn child(mut self, child: Element) -> Self {
        self.children.push(Node::Element(child));
        self
    }

    /// Adds any number of elements. An `Option` adds one or none.
    pub fn children(mut self, children: impl IntoIterator<Item = Element>) -> Self {
        self.children
            .extend(children.into_iter().map(Node::Element));
        self
    }

    pub fn elements(&self) -> impl Iterator<Item = &Element> {
        self.children.iter().filter_map(|node| match node {
            Node::Element(element) => Some(element),
            Node::Text(_) => None,
        })
    }

    pub fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Element> {
        self.elements().filter(move |element| element.name == name)
    }

    pub fn first(&self, name: &str) -> Option<&Element> {
        self.elements().find(|element| element.name == name)
    }

    /// All elements below this one with that name, in document order.
    pub fn descendants<'a>(&'a self, name: &'a str) -> Vec<&'a Element> {
        let mut found = Vec::new();
        for element in self.elements() {
            if element.name == name {
                found.push(element);
            }
            found.extend(element.descendants(name));
        }
        found
    }

    pub fn get(&self, attribute: &str) -> &str {
        self.attributes
            .iter()
            .find(|(name, _)| name == attribute)
            .map_or("", |(_, value)| value)
    }

    /// The text of this element and everything below it, without surrounding space.
    pub fn content(&self) -> String {
        fn collect(element: &Element, text: &mut String) {
            for node in &element.children {
                match node {
                    Node::Text(part) => text.push_str(part),
                    // Older descriptions contain line breaks from HTML.
                    Node::Element(child) if child.name == "br" => text.push('\n'),
                    Node::Element(child) => collect(child, text),
                }
            }
        }
        let mut text = String::new();
        collect(self, &mut text);
        text.trim().to_owned()
    }

    /// The text of the first child with that name, empty if there is none.
    pub fn child_content(&self, name: &str) -> String {
        self.first(name).map(Element::content).unwrap_or_default()
    }

    fn write(&self, out: &mut fmt::Formatter<'_>, depth: usize) -> fmt::Result {
        write!(out, "{:width$}<{}", "", self.name, width = depth * 2)?;
        for (name, value) in &self.attributes {
            write!(out, " {name}=\"{}\"", Escaped(value, true))?;
        }
        if self.children.is_empty() {
            return writeln!(out, "/>");
        }
        out.write_str(">")?;
        // Added space would become part of the text, so text stays on one line with its tags.
        let has_text = (self.children.iter()).any(|node| matches!(node, Node::Text(_)));
        if !has_text {
            out.write_str("\n")?;
        }
        for node in &self.children {
            match node {
                Node::Text(text) => write!(out, "{}", Escaped(text, false))?,
                Node::Element(child) => child.write(out, depth + 1)?,
            }
        }
        if !has_text {
            write!(out, "{:width$}", "", width = depth * 2)?;
        }
        writeln!(out, "</{}>", self.name)
    }
}

/// Writes the element with an indentation of two spaces and without an XML declaration.
impl fmt::Display for Element {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.write(out, 0)
    }
}

/// Escapes markup and leaves out characters that XML 1.0 does not allow at all.
struct Escaped<'a>(&'a str, bool);

impl fmt::Display for Escaped<'_> {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self(text, in_attribute) = *self;
        for character in text.chars() {
            match character {
                '&' => out.write_str("&amp;")?,
                '<' => out.write_str("&lt;")?,
                '>' => out.write_str("&gt;")?,
                '"' if in_attribute => out.write_str("&quot;")?,
                '\n' if in_attribute => out.write_str("&#10;")?,
                '\t' if in_attribute => out.write_str("&#9;")?,
                '\n' | '\t' => write!(out, "{character}")?,
                '\0'..='\x1F' | '\u{FFFE}' | '\u{FFFF}' => {}
                _ => write!(out, "{character}")?,
            }
        }
        Ok(())
    }
}

/// Names lose their prefix, so `gmd:URL` and `URL` are the same, as are `xml:lang` and `lang`.
impl From<roxmltree::Node<'_, '_>> for Element {
    fn from(node: roxmltree::Node<'_, '_>) -> Self {
        Self {
            name: node.tag_name().name().to_owned().into(),
            attributes: node
                .attributes()
                .map(|attribute| (attribute.name().to_owned().into(), attribute.value().into()))
                .collect(),
            children: node
                .children()
                .filter_map(|child| {
                    if child.is_element() {
                        Some(Node::Element(child.into()))
                    } else if child.is_text() {
                        child.text().map(|text| Node::Text(text.to_owned()))
                    } else {
                        None
                    }
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(xml: &str) -> Element {
        roxmltree::Document::parse(xml)
            .unwrap()
            .root_element()
            .into()
    }

    #[test]
    fn writes_nested_elements() {
        let element = Element::new("a")
            .attribute("title", "x < \"y\"\n& z")
            .child(Element::with_text("b", " 1 < 2 & 3 > 2\n\"quoted\" "))
            .child(Element::with_text("c", ""))
            .children(None);
        assert_eq!(
            element.to_string(),
            "<a title=\"x &lt; &quot;y&quot;&#10;&amp; z\">\n  \
             <b> 1 &lt; 2 &amp; 3 &gt; 2\n\"quoted\" </b>\n  <c/>\n</a>\n"
        );
    }

    #[test]
    fn leaves_out_forbidden_characters() {
        let text = "a\u{b}b\r\nc\u{FFFE}\u{1F30B}";
        let xml = Element::with_text("a", text).to_string();
        assert_eq!(xml, "<a>ab\nc\u{1F30B}</a>\n");
        assert_eq!(parse(&xml).content(), "ab\nc\u{1F30B}");
    }

    #[test]
    fn reads_what_it_writes() {
        let element = Element::new("a")
            .attribute("note", "\t<&>\"'\n")
            .child(Element::with_text("b", "ä & <ö>"));
        let read = parse(&element.to_string());
        assert_eq!(read.get("note"), "\t<&>\"'\n");
        assert_eq!(read.child_content("b"), "ä & <ö>");
    }

    #[test]
    fn ignores_prefixes_and_finds_elements_at_any_depth() {
        let element = parse(
            r#"<r xmlns:p="urn:p"><p:a xml:lang="en"><b>1</b></p:a><b>2 <![CDATA[<3>]]></b><!-- 4 --></r>"#,
        );
        assert_eq!(element.first("a").unwrap().get("lang"), "en");
        let texts: Vec<_> = (element.descendants("b").into_iter())
            .map(Element::content)
            .collect();
        assert_eq!(texts, ["1", "2 <3>"]);
        assert_eq!(element.child_content("missing"), "");
    }
}
