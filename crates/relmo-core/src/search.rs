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

/// Positions of the entries that fit best. Each entry consists of a name and of further
/// details, both in lower case. Without a query these are simply the first ones.
pub fn best<'a>(
    entries: impl Iterator<Item = (&'a str, &'a str)>,
    query: &str,
    most: usize,
) -> Vec<usize> {
    let query = query.trim().to_lowercase();
    let mut found: Vec<_> = (entries.enumerate())
        .filter_map(|(index, (name, details))| Some((distance(&query, name, details)?, index)))
        .collect();
    // Entries that fit equally well keep the order of the list.
    found.sort_unstable();
    found.truncate(most);
    found.into_iter().map(|(_, index)| index).collect()
}

/// Splits a list of keywords and leaves out repeated ones.
pub fn keywords(text: &str, separators: &[char]) -> Vec<String> {
    let mut keywords = Vec::new();
    for keyword in text.split(separators) {
        add_keyword(&mut keywords, keyword);
    }
    keywords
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
        assert_eq!(find(" Drill"), [3, 4, 0, 1]);
        assert_eq!(find("drill rock"), [1, 2]);
        assert_eq!(find(""), [0, 1, 2, 3]);
        assert!(find("magnetometer").is_empty());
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
