//! Finds entries of long lists for a text that somebody types.

/// How well an entry fits. All texts have to be in lower case.
///
/// The best is the exact name, then names that start with the query, then names that
/// contain all its words, and at last entries where a word is only in the details.
fn distance(query: &str, name: &str, details: &str) -> Option<u8> {
    let mut words = query.split_whitespace();
    if name == query {
        Some(0)
    } else if name.starts_with(query) {
        Some(1)
    } else if words.clone().all(|word| name.contains(word)) {
        Some(2)
    } else {
        let is_known = words.all(|word| name.contains(word) || details.contains(word));
        is_known.then_some(3)
    }
}

/// The entries that fit best, and how many there are in all.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    /// Positions in the list that was searched.
    pub places: Vec<usize>,
    pub total: usize,
}

impl Found {
    pub fn new(mut places: Vec<usize>, most: usize) -> Self {
        let total = places.len();
        places.truncate(most);
        Self { places, total }
    }

    pub fn is_empty(&self) -> bool {
        self.places.is_empty()
    }
}

/// Finds the entries that fit best. Each entry consists of a name and of further details,
/// both in lower case. Without a query these are simply the first ones.
pub fn best<'a>(
    entries: impl Iterator<Item = (&'a str, &'a str)>,
    query: &str,
    most: usize,
) -> Found {
    let query = query.trim().to_lowercase();
    let mut found: Vec<_> = (entries.enumerate())
        .filter_map(|(index, (name, details))| Some((distance(&query, name, details)?, index)))
        .collect();
    // Entries that fit equally well keep the order of the list.
    found.sort_unstable();
    Found::new(found.into_iter().map(|(_, index)| index).collect(), most)
}

/// Splits a list of keywords and leaves out repeated ones.
pub fn keywords(text: &str, separators: &[char]) -> Vec<String> {
    let mut keywords = Vec::new();
    for keyword in text.split(separators) {
        add_keyword(&mut keywords, keyword);
    }
    keywords
}

/// Reads the keywords in a CSV file. Text in quotation marks is one keyword, whatever it
/// contains, and two of them inside stand for one, as spreadsheets write it.
pub fn csv_keywords(text: &str) -> Vec<String> {
    let mut keywords = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let (keyword, others) = quoted_field(rest).unwrap_or_else(|| {
            let end = rest.find(is_separator).unwrap_or(rest.len());
            (rest[..end].to_owned(), &rest[end..])
        });
        // A line break inside of a keyword is only there for the layout.
        let words: Vec<_> = keyword.split_whitespace().collect();
        add_keyword(&mut keywords, &words.join(" "));
        let mut others = others.chars();
        others.next();
        rest = others.as_str();
    }
    keywords
}

fn is_separator(character: char) -> bool {
    [',', ';', '\n', '\r'].contains(&character)
}

/// The first field and everything behind it, if the field is in quotation marks. Marks that
/// nobody closes, or with something behind them, belong to the text.
fn quoted_field(text: &str) -> Option<(String, &str)> {
    let mut rest = text.trim_start_matches([' ', '\t']).strip_prefix('"')?;
    let mut field = String::new();
    loop {
        let (part, behind) = rest.split_once('"')?;
        field.push_str(part);
        if let Some(more) = behind.strip_prefix('"') {
            field.push('"');
            rest = more;
            continue;
        }
        let behind = behind.trim_start_matches([' ', '\t']);
        let is_end = behind.is_empty() || behind.starts_with(is_separator);
        return is_end.then_some((field, behind));
    }
}

/// Adds a keyword unless the list contains it already, in upper or lower case.
pub fn add_keyword(keywords: &mut Vec<String>, keyword: &str) {
    let keyword = keyword.trim();
    let folded = keyword.to_lowercase();
    if !keyword.is_empty() && !keywords.iter().any(|it| it.to_lowercase() == folded) {
        keywords.push(keyword.to_owned());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_best_entries_come_first() {
        let entries = [
            ("deep sea drill", ""),
            ("rock drill", "drill"),
            ("probe", "drill, rock"),
            ("drill", ""),
            ("drill rig", ""),
            ("gravimeter", ""),
        ];
        let find = |query| best(entries.into_iter(), query, 4);
        assert_eq!(find(" Drill").places, [3, 4, 0, 1]);
        assert_eq!(find(" Drill").total, 5);
        assert_eq!(find("drill rock").places, [1, 2]);
        assert_eq!(find("").places, [0, 1, 2, 3]);
        assert!(find("magnetometer").is_empty());
    }

    #[test]
    fn a_csv_file_can_have_quotation_marks() {
        for (text, keywords) in [
            (
                "alpha,\"beta, two\";gamma\r\ndelta",
                &["alpha", "beta, two", "gamma", "delta"][..],
            ),
            (r#" "say ""hi""" , b"#, &[r#"say "hi""#, "b"]),
            ("\"two\n lines\",b", &["two lines", "b"]),
            (r#""",a,,a,A"#, &["a"]),
            // Not a field in quotation marks.
            (r#""open, b"#, &[r#""open"#, "b"]),
            (r#"5" pipe,"a" b"#, &[r#"5" pipe"#, r#""a" b"#]),
            ("", &[]),
        ] {
            assert_eq!(csv_keywords(text), keywords, "{text}");
        }
    }

    #[test]
    fn keywords_are_split_and_unique() {
        let list = keywords(
            " GNSS, gravity;\r\n\"\"; gnss\nsea level ,",
            &[',', ';', '\n'],
        );
        assert_eq!(list, ["GNSS", "gravity", "\"\"", "sea level"]);
    }
}
