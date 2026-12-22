//! Thesauri as a flat, preordered list. That makes searching and drawing the
//! visible part cheap, even with several thousand concepts.

use std::collections::HashSet;

use serde::Deserialize;

/// The file format that ELMO uses for all thesauri.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct File {
    #[serde(default)]
    last_updated: String,
    data: Vec<RawNode>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawNode {
    id: String,
    text: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    language: String,
    #[serde(default)]
    scheme: String,
    #[serde(default, rename = "schemeURI")]
    scheme_uri: String,
    #[serde(default)]
    children: Vec<RawNode>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    /// Address of the concept.
    pub id: String,
    pub text: String,
    pub description: String,
    pub language: String,
    pub scheme: String,
    pub scheme_uri: String,
    pub parent: Option<usize>,
    pub depth: usize,
    /// Index behind the last descendant.
    end: usize,
    folded_text: String,
}

/// A row of the tree as it is drawn, with the values that screen readers need.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub node: usize,
    pub level: usize,
    pub position: usize,
    pub siblings: usize,
    pub has_children: bool,
    pub expanded: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Thesaurus {
    pub last_updated: String,
    nodes: Vec<Node>,
}

/// Concepts that match a search, together with the way to them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Matches {
    hits: HashSet<usize>,
    shown: HashSet<usize>,
}

impl Matches {
    pub fn len(&self) -> usize {
        self.hits.len()
    }

    pub fn is_empty(&self) -> bool {
        self.hits.is_empty()
    }

    pub fn contains(&self, node: usize) -> bool {
        self.hits.contains(&node)
    }
}

impl Thesaurus {
    pub fn parse(json: &str) -> Result<Self, serde_json::Error> {
        let file: File = serde_json::from_str(json)?;
        let mut nodes = Vec::new();
        for root in file.data {
            push(&mut nodes, root, None, 0);
        }
        Ok(Self {
            last_updated: file.last_updated,
            nodes,
        })
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn node(&self, index: usize) -> &Node {
        &self.nodes[index]
    }

    pub fn has_children(&self, index: usize) -> bool {
        self.nodes[index].end > index + 1
    }

    /// Top-level concepts only name the vocabulary, unless they stand alone.
    pub fn is_selectable(&self, index: usize) -> bool {
        self.nodes[index].depth > 0 || !self.has_children(index)
    }

    /// Names from the top-level concept down to this one, joined as in ELMO.
    pub fn path(&self, index: usize) -> String {
        let mut names = vec![self.nodes[index].text.as_str()];
        let mut current = self.nodes[index].parent;
        while let Some(parent) = current {
            names.push(&self.nodes[parent].text);
            current = self.nodes[parent].parent;
        }
        names.reverse();
        names.join(" > ")
    }

    /// Finds all concepts that contain every word of the query. `None` for an empty query.
    pub fn search(&self, query: &str) -> Option<Matches> {
        let folded = query.to_lowercase();
        let words: Vec<&str> = folded.split_whitespace().collect();
        if words.is_empty() {
            return None;
        }
        let mut matches = Matches::default();
        for (index, node) in self.nodes.iter().enumerate() {
            if words.iter().all(|word| node.folded_text.contains(word)) {
                matches.hits.insert(index);
                let mut current = Some(index);
                while let Some(shown) = current {
                    if !matches.shown.insert(shown) {
                        break;
                    }
                    current = self.nodes[shown].parent;
                }
            }
        }
        Some(matches)
    }

    /// The rows to draw from top to bottom.
    ///
    /// Without a search, `toggled` holds the opened concepts. During a search
    /// everything that leads to a match is open and `toggled` holds the closed ones.
    pub fn rows(&self, toggled: &HashSet<usize>, matches: Option<&Matches>) -> Vec<Row> {
        let mut rows = Vec::new();
        self.push_rows(0, self.nodes.len(), toggled, matches, &mut rows);
        rows
    }

    fn push_rows(
        &self,
        start: usize,
        end: usize,
        toggled: &HashSet<usize>,
        matches: Option<&Matches>,
        rows: &mut Vec<Row>,
    ) {
        let is_shown = |index: &usize| matches.is_none_or(|matches| matches.shown.contains(index));
        let siblings: Vec<usize> = std::iter::successors(Some(start), |&index| {
            Some(self.nodes[index].end).filter(|&next| next < end)
        })
        .take_while(|&index| index < end)
        .filter(is_shown)
        .collect();

        for (position, &index) in siblings.iter().enumerate() {
            let children = index + 1..self.nodes[index].end;
            let has_children = match matches {
                None => !children.is_empty(),
                Some(_) => children.clone().any(|child| is_shown(&child)),
            };
            let expanded = has_children && (toggled.contains(&index) != matches.is_some());
            rows.push(Row {
                node: index,
                level: self.nodes[index].depth + 1,
                position: position + 1,
                siblings: siblings.len(),
                has_children,
                expanded,
            });
            if expanded {
                self.push_rows(children.start, children.end, toggled, matches, rows);
            }
        }
    }
}

fn push(nodes: &mut Vec<Node>, raw: RawNode, parent: Option<usize>, depth: usize) {
    let index = nodes.len();
    nodes.push(Node {
        folded_text: raw.text.to_lowercase(),
        id: raw.id,
        text: raw.text,
        description: raw.description,
        language: raw.language,
        scheme: raw.scheme,
        scheme_uri: raw.scheme_uri,
        parent,
        depth,
        end: 0,
    });
    for child in raw.children {
        push(nodes, child, Some(index), depth + 1);
    }
    nodes[index].end = nodes.len();
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{"lastUpdated":"2026-01-01","data":[
        {"id":"m","text":"Material","children":[
            {"id":"r","text":"sedimentary rock","children":[
                {"id":"b","text":"breccia"},{"id":"c","text":"coal"}]},
            {"id":"i","text":"igneous rock"}]},
        {"id":"p","text":"Pore fluid","children":[{"id":"w","text":"water"}]},
        {"id":"s","text":"Standalone"}]}"#;

    fn texts(thesaurus: &Thesaurus, rows: &[Row]) -> Vec<String> {
        rows.iter()
            .map(|row| thesaurus.node(row.node).text.clone())
            .collect()
    }

    fn sample() -> Thesaurus {
        Thesaurus::parse(SAMPLE).unwrap()
    }

    #[test]
    fn closed_tree_shows_the_top_level() {
        let thesaurus = sample();
        let rows = thesaurus.rows(&HashSet::new(), None);
        assert_eq!(
            texts(&thesaurus, &rows),
            ["Material", "Pore fluid", "Standalone"]
        );
        assert_eq!(
            (rows[1].level, rows[1].position, rows[1].siblings),
            (1, 2, 3)
        );
        assert!(rows[0].has_children && !rows[0].expanded);
        assert!(!rows[2].has_children);
    }

    #[test]
    fn opening_a_concept_shows_its_children() {
        let thesaurus = sample();
        let rows = thesaurus.rows(&HashSet::from([0]), None);
        assert_eq!(
            texts(&thesaurus, &rows),
            [
                "Material",
                "sedimentary rock",
                "igneous rock",
                "Pore fluid",
                "Standalone"
            ]
        );
        assert_eq!(
            (rows[2].level, rows[2].position, rows[2].siblings),
            (2, 2, 2)
        );
    }

    #[test]
    fn search_shows_the_way_to_the_match() {
        let thesaurus = sample();
        let matches = thesaurus.search("COAL").unwrap();
        assert_eq!(matches.len(), 1);
        let rows = thesaurus.rows(&HashSet::new(), Some(&matches));
        assert_eq!(
            texts(&thesaurus, &rows),
            ["Material", "sedimentary rock", "coal"]
        );
        assert_eq!(rows[2].siblings, 1);
        assert!(!matches.contains(0));

        let closed = thesaurus.rows(&HashSet::from([1]), Some(&matches));
        assert_eq!(texts(&thesaurus, &closed), ["Material", "sedimentary rock"]);
    }

    #[test]
    fn search_needs_all_words() {
        let thesaurus = sample();
        assert_eq!(thesaurus.search("rock ign").unwrap().len(), 1);
        assert!(thesaurus.search("rock water").unwrap().is_empty());
        assert_eq!(thesaurus.search("  "), None);
    }

    #[test]
    fn only_standalone_top_level_concepts_are_selectable() {
        let thesaurus = sample();
        let selectable: Vec<bool> = (0..thesaurus.len())
            .map(|index| thesaurus.is_selectable(index))
            .collect();
        assert_eq!(
            selectable,
            [false, true, true, true, true, false, true, true]
        );
        assert_eq!(thesaurus.path(3), "Material > sedimentary rock > coal");
    }

    #[test]
    fn reads_the_real_vocabulary() {
        let thesaurus =
            Thesaurus::parse(include_str!("../../../data/thesauri/msl-vocabularies.json")).unwrap();
        assert_eq!(thesaurus.rows(&HashSet::new(), None).len(), 11);
        assert!(thesaurus.len() > 2_500);
        let everything: HashSet<usize> = (0..thesaurus.len()).collect();
        assert_eq!(thesaurus.rows(&everything, None).len(), thesaurus.len());
    }
}
