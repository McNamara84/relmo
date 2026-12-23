//! Thesauri as a flat, preordered list. That makes searching and drawing the
//! visible part cheap, even with several thousand concepts.

use std::collections::HashSet;

use serde::Deserialize;

use crate::dataset::Keyword;
use crate::search::Found;
use crate::vocabulary::KeywordThesaurus;

/// Between the names of a path, as ELMO writes them.
pub const SEPARATOR: &str = " > ";

/// The vocabularies of the multi-scale laboratories that fit all their domains. The
/// others belong to one domain each, as in ELMO.
const GENERAL_VOCABULARIES: [&str; 5] = [
    "materials",
    "geologicalage",
    "porefluids",
    "geologicalsetting",
    "subsurface",
];

/// The names of the vocabularies of GCMD. They stand above all concepts.
const GCMD_VOCABULARIES: [&str; 3] = ["science keywords", "platforms", "instruments"];

/// Reads `https://epos-msl.uu.nl/voc/materials/1.3/`, in any version.
fn is_general(id: &str) -> bool {
    let name = id
        .split_once("/voc/")
        .and_then(|(_, rest)| rest.split('/').next());
    name.is_some_and(|name| GENERAL_VOCABULARIES.contains(&name))
}

/// What stays the same in the address of a concept of the multi-scale laboratories when its
/// vocabulary gets a new version: `materials` and `basalt` in
/// `https://epos-msl.uu.nl/voc/materials/1.3/basalt`.
fn without_version(id: &str) -> Option<(&str, &str)> {
    let (_, rest) = id.split_once("epos-msl.uu.nl/voc/")?;
    let (name, rest) = rest.split_once('/')?;
    let (_version, concept) = rest.split_once('/')?;
    Some((name, concept))
}

/// The address and the version of the vocabulary that a concept of the multi-scale
/// laboratories comes from: `https://epos-msl.uu.nl/voc/materials/1.3/` and `1.3` for
/// `https://epos-msl.uu.nl/voc/materials/1.3/basalt`.
pub fn msl_vocabulary(id: &str) -> Option<(&str, &str)> {
    let (_, rest) = id.split_once("epos-msl.uu.nl/voc/")?;
    let (_name, rest) = rest.split_once('/')?;
    let (version, concept) = rest.split_once('/')?;
    let is_version = version.starts_with(|first: char| first.is_ascii_digit());
    is_version.then(|| (&id[..id.len() - concept.len()], version))
}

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
    /// The path to a concept at the top, if the thesaurus only has some of its branches.
    above: String,
    /// Index behind the last descendant.
    end: usize,
    folded_text: String,
    folded_description: String,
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
    /// Index behind the general vocabularies of the multi-scale laboratories.
    general_end: Option<usize>,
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
        Ok(Self::new(serde_json::from_str(json)?))
    }

    /// Reads the vocabularies of the multi-scale laboratories, the general ones first.
    pub fn parse_msl(json: &str) -> Result<Self, serde_json::Error> {
        let mut file: File = serde_json::from_str(json)?;
        file.data.sort_by_key(|root| !is_general(&root.id));
        let mut thesaurus = Self::new(file);
        let is_domain = |node: &Node| node.parent.is_none() && !is_general(&node.id);
        let end = thesaurus.nodes.iter().position(is_domain);
        thesaurus.general_end = Some(end.unwrap_or(thesaurus.len()));
        Ok(thesaurus)
    }

    fn new(file: File) -> Self {
        let mut nodes = Vec::new();
        for root in file.data {
            push(&mut nodes, root, None, 0);
        }
        Self {
            last_updated: file.last_updated,
            nodes,
            general_end: None,
        }
    }

    /// Leaves only the branches below these concepts. Their paths stay complete. If the
    /// thesaurus has none of them, everything stays.
    pub fn with_branches(self, ids: &[&str]) -> Self {
        let place = |id: &&str| self.nodes.iter().position(|node| node.id == *id);
        let tops: Vec<_> = ids.iter().filter_map(place).collect();
        if tops.is_empty() {
            return self;
        }
        let mut nodes: Vec<Node> = Vec::new();
        for top in tops {
            let start = nodes.len();
            let Node { depth, parent, .. } = self.nodes[top];
            let branch = self.nodes[top..self.nodes[top].end].iter();
            nodes.extend(branch.map(|node| {
                Node {
                    parent: (node.parent)
                        .filter(|parent| *parent >= top)
                        .map(|parent| parent - top + start),
                    depth: node.depth - depth,
                    end: node.end - top + start,
                    ..node.clone()
                }
            }));
            if let Some(parent) = parent {
                nodes[start].above = self.path(parent);
            }
        }
        Self { nodes, ..self }
    }

    /// Where the concepts end that fit all domains, if the thesaurus has two such halves.
    pub fn general_end(&self) -> Option<usize> {
        self.general_end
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

    /// Whether an entry at the top only names its vocabulary, or a part of it that has no
    /// address as a concept. That says nothing about a dataset, so it is no keyword.
    pub fn is_heading(&self, index: usize) -> bool {
        let Node { id, text, .. } = &self.nodes[index];
        if self.nodes[index].parent.is_some() || !self.nodes[index].above.is_empty() {
            return false;
        }
        GCMD_VOCABULARIES.contains(&text.to_lowercase().as_str())
            || id.contains("/gemet/supergroup/")
            || without_version(id).is_some_and(|(_, concept)| concept.is_empty())
    }

    /// Names from the top-level concept down to this one, joined as in ELMO.
    pub fn path(&self, index: usize) -> String {
        let mut names = Vec::new();
        let mut current = Some(index);
        while let Some(index) = current {
            let node = &self.nodes[index];
            names.push(node.text.as_str());
            if !node.above.is_empty() {
                names.push(&node.above);
            }
            current = node.parent;
        }
        names.reverse();
        names.join(SEPARATOR)
    }

    /// The concept as a keyword of a dataset.
    pub fn keyword(&self, index: usize, thesaurus: KeywordThesaurus) -> Keyword {
        let node = self.nodes[index].clone();
        Keyword {
            thesaurus,
            text: self.path(index),
            id: node.id,
            scheme: node.scheme,
            scheme_uri: node.scheme_uri,
            language: node.language,
        }
    }

    /// The keywords as this thesaurus writes them. Files often contain nothing but the last
    /// name of the path, and the same name can stand for several concepts. What the thesaurus
    /// does not know stays as it is, and every concept is there only once.
    pub fn complete(&self, keywords: &[Keyword]) -> Vec<Keyword> {
        let mut found = HashSet::new();
        let mut complete = Vec::new();
        for keyword in keywords {
            let Some(index) = self.find(keyword) else {
                complete.push(keyword.clone());
                continue;
            };
            if !found.insert(index) {
                continue;
            }
            let mut known = self.keyword(index, keyword.thesaurus);
            if !keyword.language.is_empty() {
                known.language.clone_from(&keyword.language);
            }
            // As in ELMO, keywords of the multi-scale laboratories keep the version of the
            // vocabulary that they were taken from.
            if keyword.thesaurus == KeywordThesaurus::Msl
                && let Some((vocabulary, _)) = msl_vocabulary(&keyword.id)
            {
                known.scheme = vocabulary.to_owned();
                known.scheme_uri = vocabulary.to_owned();
                known.id.clone_from(&keyword.id);
            }
            complete.push(known);
        }
        complete
    }

    /// Finds the concept that a keyword from a file stands for: by its whole path, by its
    /// address, or by the end of its path, because some files leave out the first names. An
    /// end that fits several concepts says nothing.
    pub fn find(&self, keyword: &Keyword) -> Option<usize> {
        let text = keyword.text.trim();
        let ends_with = |index: &usize| {
            let own = &self.nodes[*index].text;
            text == own || text.ends_with(&format!("{SEPARATOR}{own}"))
        };
        // Working out all paths is slow, so only those with the same end count.
        let similar: Vec<_> = (0..self.len()).filter(ends_with).collect();
        let (gemet, concept) = (gemet_address(&keyword.id), without_version(&keyword.id));
        let has_id = |index: &usize| {
            let id = &self.nodes[*index].id;
            *id == keyword.id
                || (gemet.is_some() && gemet_address(id) == gemet)
                || (concept.is_some() && without_version(id) == concept)
        };
        // Files that were written with ERNIE's addresses call every concept a group.
        let is_called_group = |index: &usize| {
            let own = gemet_address(&self.nodes[*index].id);
            matches!((gemet, own), (Some(("group", one)), Some(("concept", other))) if one == other)
        };
        // The address names a vocabulary, so a concept of another one is not meant.
        let is_possible = |index: &usize| {
            let own = without_version(&self.nodes[*index].id);
            concept.is_none_or(|(name, _)| own.is_none_or(|(own, _)| own == name))
        };
        let by_path = similar
            .iter()
            .copied()
            .find(|index| self.path(*index) == text);
        let by_id = || {
            let similar_group = similar.iter().copied().find(is_called_group);
            let has_id = || (0..self.len()).find(has_id);
            let group = || (0..self.len()).find(is_called_group);
            similar_group.or_else(has_id).or_else(group)
        };
        let by_id = || (!keyword.id.is_empty()).then(by_id)?;
        let by_end = || {
            let end = format!("{SEPARATOR}{text}");
            let mut fitting = (similar.iter().copied())
                .filter(|index| is_possible(index) && self.path(*index).ends_with(&end));
            fitting.next().filter(|_| fitting.next().is_none())
        };
        by_path
            .or_else(by_id)
            .or_else(by_end)
            .filter(|_| !text.is_empty())
    }

    /// Adds the concept to the keywords, or removes everything that stands for it.
    pub fn toggle(&self, keywords: &mut Vec<Keyword>, index: usize, thesaurus: KeywordThesaurus) {
        let count = keywords.len();
        keywords.retain(|it| it.thesaurus != thesaurus || self.find(it) != Some(index));
        if keywords.len() == count {
            keywords.push(self.keyword(index, thesaurus));
        }
    }

    /// Concepts to suggest for a text that somebody types: first those whose own name
    /// starts with it. Definitions do not count here, because the list does not show them.
    pub fn suggest(&self, query: &str, most: usize) -> Found {
        let folded = query.trim().to_lowercase();
        let words: Vec<&str> = folded.split_whitespace().collect();
        if words.is_empty() {
            return Found::default();
        }
        let name = |index: &usize| &self.nodes[*index].folded_text;
        let fits = |index: &usize| words.iter().all(|word| name(index).contains(word));
        let mut hits: Vec<_> = (0..self.len())
            .filter(|index| fits(index) && !self.is_heading(*index))
            .collect();
        hits.sort_by_key(|index| !name(index).starts_with(&folded));
        Found::new(hits, most)
    }

    /// Finds all concepts with every word of the query in their name or definition. `None`
    /// for an empty query.
    pub fn search(&self, query: &str) -> Option<Matches> {
        let folded = query.to_lowercase();
        let words: Vec<&str> = folded.split_whitespace().collect();
        if words.is_empty() {
            return None;
        }
        let mut matches = Matches::default();
        for (index, node) in self.nodes.iter().enumerate() {
            let has = |word: &&str| {
                node.folded_text.contains(word) || node.folded_description.contains(word)
            };
            if words.iter().all(has) {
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

/// What an address of GEMET stands for: `concept` and `96` for
/// `http://www.eionet.europa.eu/gemet/concept/96`.
fn gemet_address(address: &str) -> Option<(&str, &str)> {
    let path = address.split_once("://www.eionet.europa.eu/gemet/")?.1;
    let (kind, number) = path.trim_end_matches('/').split_once('/')?;
    (!number.is_empty()).then_some((kind, number))
}

/// GEMET has concepts in groups in supergroups. ERNIE gives the concepts the addresses of
/// groups, which belong to something else or to nothing at all.
fn correct_address(id: String, depth: usize) -> String {
    match gemet_address(&id) {
        Some(("group", _)) if depth >= 2 => id.replacen("/gemet/group/", "/gemet/concept/", 1),
        _ => id,
    }
}

fn push(nodes: &mut Vec<Node>, raw: RawNode, parent: Option<usize>, depth: usize) {
    let index = nodes.len();
    nodes.push(Node {
        folded_text: raw.text.to_lowercase(),
        folded_description: raw.description.to_lowercase(),
        id: correct_address(raw.id, depth),
        text: raw.text,
        description: raw.description,
        language: raw.language,
        scheme: raw.scheme,
        scheme_uri: raw.scheme_uri,
        parent,
        depth,
        above: String::new(),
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
    fn search_reads_the_definitions() {
        let thesaurus = Thesaurus::parse(
            r#"{"data":[
                {"id":"1","text":"Earthquakes","description":"Sudden release of SEISMIC energy"},
                {"id":"2","text":"seismic networks"}]}"#,
        )
        .unwrap();
        assert_eq!(thesaurus.search("seismic").unwrap().len(), 2);
        // The words can be in different places.
        assert_eq!(thesaurus.search("seismic earth").unwrap().len(), 1);
        assert_eq!(thesaurus.suggest("seismic", 9).places, [1]);
    }

    #[test]
    fn names_of_vocabularies_are_no_keywords() {
        let gemet = "http://www.eionet.europa.eu/gemet";
        let file = format!(
            r#"{{"data":[
                {{"id":"a","text":"Science Keywords","children":[
                    {{"id":"b","text":"EARTH SCIENCE","children":[
                        {{"id":"c","text":"Platforms"}}]}}]}},
                {{"id":"{gemet}/supergroup/1","text":"NATURAL ENVIRONMENT","children":[
                    {{"id":"{gemet}/group/2","text":"AIR"}}]}},
                {{"id":"https://epos-msl.uu.nl/voc/materials/1.3/","text":"Material","children":[
                    {{"id":"https://epos-msl.uu.nl/voc/materials/1.3/rock","text":"rock"}}]}},
                {{"id":"http://resource.geosciml.org/classifier/ics/ischart/Phanerozoic",
                    "text":"Phanerozoic"}}]}}"#
        );
        let thesaurus = Thesaurus::parse(&file).unwrap();
        let headings = |thesaurus: &Thesaurus| {
            let is_heading = |index: &usize| thesaurus.is_heading(*index);
            (0..thesaurus.len()).filter(is_heading).collect::<Vec<_>>()
        };
        assert_eq!(headings(&thesaurus), [0, 3, 5]);
        assert_eq!(thesaurus.suggest("science", 9).places, [1]);
        // Here a concept is at the top because the rest is missing.
        assert_eq!(headings(&thesaurus.with_branches(&["c"])), [0; 0]);
    }

    fn keyword(text: &str, id: &str) -> Keyword {
        Keyword {
            thesaurus: KeywordThesaurus::Msl,
            text: text.to_owned(),
            id: id.to_owned(),
            scheme: String::new(),
            scheme_uri: String::new(),
            language: String::new(),
        }
    }

    #[test]
    fn finds_the_concept_of_a_keyword() {
        let thesaurus = sample();
        assert_eq!(thesaurus.path(3), "Material > sedimentary rock > coal");
        for (text, id, found) in [
            ("Material > sedimentary rock > coal", "", Some(3)),
            // The path wins over the address, as in ELMO.
            ("Material > sedimentary rock > coal", "w", Some(3)),
            ("an old name", "w", Some(6)),
            ("sedimentary rock > coal", "", Some(3)),
            ("coal", "", Some(3)),
            ("rock > coal", "", None),
            ("charcoal", "", None),
            ("", "", None),
        ] {
            assert_eq!(thesaurus.find(&keyword(text, id)), found, "{text} {id}");
        }
        assert_eq!(thesaurus.keyword(3, KeywordThesaurus::Msl).id, "c");
    }

    #[test]
    fn finds_concepts_of_another_version() {
        let vocabulary = |name: &str| {
            let id = format!("https://epos-msl.uu.nl/voc/{name}/1.3/");
            let concept = format!(r#"{{"id": "{id}apparatus", "text": "Apparatus"}}"#);
            format!(r#"{{"id": "{id}", "text": "{name}", "children": [{concept}]}}"#)
        };
        let names = ["analoguemodelling", "rockphysics"];
        let file = format!(r#"{{"data": [{}]}}"#, names.map(vocabulary).join(","));
        let thesaurus = Thesaurus::parse_msl(&file).unwrap();
        let address = |rest: &str| format!("https://epos-msl.uu.nl/voc/{rest}");
        for (id, found) in [
            (address("rockphysics/1.1/apparatus"), Some(3)),
            (address("analoguemodelling/2.0/apparatus"), Some(1)),
            // The name alone fits both.
            (address("testbeds/1.3/apparatus"), None),
            (String::new(), None),
        ] {
            assert_eq!(thesaurus.find(&keyword("Apparatus", &id)), found, "{id}");
        }

        let old = keyword("Apparatus", &address("rockphysics/1.1/apparatus"));
        let mut keywords = vec![old.clone()];
        thesaurus.toggle(&mut keywords, 1, KeywordThesaurus::Msl);
        assert_eq!(keywords.len(), 2);
        assert_eq!(keywords[0], old);
        thesaurus.toggle(&mut keywords, 3, KeywordThesaurus::Msl);
        assert_eq!(keywords.len(), 1);
        assert_eq!(keywords[0].text, "analoguemodelling > Apparatus");
    }

    #[test]
    fn branches_keep_their_paths() {
        let thesaurus = sample().with_branches(&["w", "unknown", "r"]);
        let rows = thesaurus.rows(&HashSet::from([1]), None);
        let names = ["water", "sedimentary rock", "breccia", "coal"];
        assert_eq!(texts(&thesaurus, &rows), names);
        assert_eq!((rows[0].level, rows[2].level), (1, 2));
        assert_eq!(thesaurus.path(0), "Pore fluid > water");
        assert_eq!(thesaurus.path(3), "Material > sedimentary rock > coal");
        let coal = keyword("Material > sedimentary rock > coal", "");
        assert_eq!(thesaurus.find(&coal), Some(3));
        assert_eq!(sample().with_branches(&["unknown"]), sample());
    }

    #[test]
    fn concepts_of_gemet_have_the_address_of_a_concept() {
        let gemet = "http://www.eionet.europa.eu/gemet";
        // As ERNIE delivers them. The group and the concept with the number 96 differ.
        let tree = |kind: &str| {
            let file = format!(
                r#"{{"data":[{{"id":"{gemet}/supergroup/1","text":"NATURAL","children":[
                    {{"id":"{gemet}/group/96","text":"AIR","children":[
                        {{"id":"{gemet}/{kind}/7","text":"wind"}},
                        {{"id":"{gemet}/{kind}/96","text":"acid"}}]}}]}}]}}"#
            );
            Thesaurus::parse(&file).unwrap()
        };
        let thesaurus = tree("group");
        assert_eq!(thesaurus, tree("concept"));
        let ids = (0..4).map(|index| thesaurus.node(index).id.replace(gemet, ""));
        assert!(ids.eq(["/supergroup/1", "/group/96", "/concept/7", "/concept/96"]));

        for (text, address, expected) in [
            ("wind", "concept/7", Some(2)),
            // From a file that contains the wrong address
            ("wind", "group/7", Some(2)),
            ("acid", "group/96", Some(3)),
            ("Wind (en)", "group/7", Some(2)),
            ("Wind (en)", "concept/7/", Some(2)),
            ("AIR", "group/96", Some(1)),
            ("Air (en)", "group/96", Some(1)),
            ("Acid (en)", "concept/96", Some(3)),
            ("Something", "concept/9", None),
        ] {
            let address = format!("https://www.eionet.europa.eu/gemet/{address}");
            let keyword = keyword(text, &address);
            assert_eq!(thesaurus.find(&keyword), expected, "{text}, {address}");
        }
        let right = format!("{gemet}/concept/7");
        for address in ["group/7", "concept/7"] {
            let file = keyword("wind", &format!("{gemet}/{address}"));
            assert_eq!(thesaurus.complete(&[file])[0].id, right);
        }
    }

    /// The vocabularies of the multi-scale laboratories use the same names several times.
    #[test]
    fn another_vocabulary_is_not_meant() {
        let root = |name: &str, text: &str| {
            let id = format!("https://epos-msl.uu.nl/voc/{name}/1.4/");
            format!(
                r#"{{"id":"{id}","text":"{text}","children":[
                    {{"id":"{id}engineering-tunnel","text":"tunnel"}}]}}"#
            )
        };
        let file = format!(
            r#"{{"data":[{},{}]}}"#,
            root("subsurface", "(sub)surface utilization setting"),
            root("fieldscale", "Field-Scale Laboratories").replace("tunnel", "borehole")
        );
        let thesaurus = Thesaurus::parse_msl(&file).unwrap();
        let old = "https://epos-msl.uu.nl/voc/geologicalsetting/1.3/tunnel";
        assert_eq!(thesaurus.find(&keyword("tunnel", old)), None);
        let kept = thesaurus.complete(&[keyword("tunnel", old)]);
        assert_eq!((&*kept[0].text, &*kept[0].id), ("tunnel", old));

        let own = "https://epos-msl.uu.nl/voc/subsurface/1.3/tunnel";
        assert_eq!(thesaurus.find(&keyword("tunnel", own)), Some(1));
        assert_eq!(thesaurus.find(&keyword("tunnel", "")), Some(1));
        let path = "(sub)surface utilization setting > tunnel";
        assert_eq!(thesaurus.find(&keyword(path, old)), Some(1));
    }

    #[test]
    fn the_general_vocabularies_come_first() {
        let root = |name: &str| {
            let id = format!("https://epos-msl.uu.nl/voc/{name}/2.0/");
            format!(r#"{{"id": "{id}", "text": "{name}", "children": [{{"id": "", "text": ""}}]}}"#)
        };
        let names = ["rockphysics", "materials", "newdomain", "subsurface"];
        let file = format!(r#"{{"data": [{}]}}"#, names.map(root).join(","));
        let thesaurus = Thesaurus::parse_msl(&file).unwrap();
        let rows = thesaurus.rows(&HashSet::new(), None);
        let order = rows
            .iter()
            .map(|row| thesaurus.node(row.node).text.as_str());
        assert!(order.eq(["materials", "subsurface", "rockphysics", "newdomain"]));
        assert_eq!(thesaurus.general_end(), Some(4));
        assert_eq!(sample().general_end(), None);
    }

    #[test]
    fn suggests_names_with_the_same_start_first() {
        let thesaurus = sample();
        assert_eq!(thesaurus.suggest("s", 9).places, [1, 7, 4]);
        let rocks = thesaurus.suggest("ROCK", 1);
        assert_eq!((rocks.places, rocks.total), (vec![1], 2));
        assert_eq!(thesaurus.suggest(" ", 9), Found::default());
    }

    #[test]
    fn keywords_get_their_whole_path() {
        let vocabulary = "https://epos-msl.uu.nl/voc/analoguemodelling";
        let concept = |id: &str, text: &str, children: &str| {
            let id = format!("{vocabulary}/1.4/{id}");
            let uri = format!("{vocabulary}/1.4/");
            format!(
                r#"{{"id": "{id}", "text": "{text}", "language": "en", "scheme": "{uri}",
                    "schemeURI": "{uri}", "children": [{children}]}}"#
            )
        };
        let one = concept("one-cohesion", "cohesion", "");
        let two = concept("two-cohesion", "cohesion", "");
        let branches = [concept("one", "one", &one), concept("two", "two", &two)];
        let file = concept("", "Modelling", &branches.join(","));
        let thesaurus = Thesaurus::parse_msl(&format!(r#"{{"data": [{file}]}}"#)).unwrap();

        let from = |text: &str, id: &str, scheme_uri: &str| Keyword {
            thesaurus: KeywordThesaurus::Msl,
            text: text.to_owned(),
            id: id.to_owned(),
            scheme: "EPOS MSL vocabulary".to_owned(),
            scheme_uri: scheme_uri.to_owned(),
            language: "en".to_owned(),
        };
        let old = format!("{vocabulary}/1.2/two-cohesion");
        let unknown = from("no longer there", &format!("{vocabulary}/1.2/x"), "");
        let keywords = [
            // As in published datasets and in the answers of ERNIE
            from("cohesion", &old, "https://epos-msl.uu.nl/voc"),
            unknown.clone(),
            // Without an address, nobody knows which one is meant.
            from("cohesion", "", ""),
            from(
                "Modelling > two > cohesion",
                &format!("{vocabulary}/1.4/two-cohesion"),
                "",
            ),
        ];
        let complete = thesaurus.complete(&keywords);
        let whole = Keyword {
            scheme: format!("{vocabulary}/1.2/"),
            ..from(
                "Modelling > two > cohesion",
                &old,
                &format!("{vocabulary}/1.2/"),
            )
        };
        assert_eq!(complete, [whole, unknown, keywords[2].clone()]);
        assert_eq!(thesaurus.complete(&complete), complete);
    }

    #[test]
    fn the_address_of_a_concept_names_the_vocabulary() {
        let vocabulary = "https://epos-msl.uu.nl/voc/materials/1.4/";
        for id in [
            vocabulary,
            "https://epos-msl.uu.nl/voc/materials/1.4/minerals-calcite",
        ] {
            assert_eq!(msl_vocabulary(id), Some((vocabulary, "1.4")));
        }
        for id in [
            "",
            "https://epos-msl.uu.nl/voc",
            "https://example.org/voc/materials/1.4/",
        ] {
            assert_eq!(msl_vocabulary(id), None, "{id}");
        }
    }

    #[test]
    fn reads_the_real_vocabulary() {
        let thesaurus =
            Thesaurus::parse_msl(include_str!("../../../data/thesauri/msl-vocabularies.json"))
                .unwrap();
        let roots = thesaurus.rows(&HashSet::new(), None);
        assert_eq!(roots.len(), 11);
        let end = thesaurus.general_end().unwrap();
        let general = roots.iter().filter(|row| row.node < end);
        assert_eq!(general.count(), GENERAL_VOCABULARIES.len());
        assert!(roots.iter().all(|row| thesaurus.is_heading(row.node)));
        assert!(thesaurus.len() > 2_500);
        let everything: HashSet<usize> = (0..thesaurus.len()).collect();
        assert_eq!(thesaurus.rows(&everything, None).len(), thesaurus.len());
        let ids = (0..thesaurus.len()).map(|index| msl_vocabulary(&thesaurus.node(index).id));
        let versions: HashSet<_> = ids.map(|vocabulary| vocabulary.unwrap().1).collect();
        assert_eq!(versions, HashSet::from(["1.4"]));
    }
}
