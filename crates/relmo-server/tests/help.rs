//! The guide and the privacy policy exist in three languages. The form finds the parts of
//! the guide by their ids, so a translation has to have everything that the original has.

/// The tags that build the page and its links. Within a sentence, languages may differ.
fn structure(name: &str) -> Vec<String> {
    let path = format!("{}/../../static/help/{name}", env!("CARGO_MANIFEST_DIR"));
    let html = std::fs::read_to_string(path).unwrap();
    let (_, html) = html.split_once("-->").unwrap();
    html.split('<')
        .skip(1)
        .map(|piece| piece.split_once('>').unwrap().0)
        .filter(|tag| {
            let name = tag.trim_start_matches('/').split(' ').next().unwrap();
            ["div", "h2", "h3", "h4", "p", "ul", "li", "a"].contains(&name)
        })
        .map(str::to_owned)
        .collect()
}

#[test]
fn translations_have_the_same_parts() {
    for text in ["guide", "privacy"] {
        let original = structure(&format!("{text}.html"));
        assert!(original.len() > 100);
        for language in ["de", "fr"] {
            let translation = structure(&format!("{text}.{language}.html"));
            for (index, (theirs, ours)) in original.iter().zip(&translation).enumerate() {
                assert_eq!(ours, theirs, "tag {index} of {text}.{language}.html");
            }
            assert_eq!(translation.len(), original.len(), "{text}.{language}.html");
        }
    }
}
