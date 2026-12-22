//! The HTML page around the application.

use relmo_core::config::ClientConfig;

use crate::base_path::BasePath;

const TEMPLATE: &str = include_str!("index.html");

/// Fills the template. `assets` is the directory of the current build inside `dist/`, and
/// `nonce` the one in the [`policy`] of the same answer.
pub fn render(base: &BasePath, assets: &str, config: &ClientConfig, nonce: &str) -> String {
    let json = serde_json::to_string(config).expect("the configuration is plain data");
    TEMPLATE
        .replace("{{base}}", &escape(base.as_str()))
        .replace("{{assets}}", &escape(assets))
        .replace("{{nonce}}", nonce)
        .replace("{{title}}", &escape(&config.instance_title))
        // A "</script>" in a value must not end the element.
        .replace("{{config}}", &json.replace('<', "\\u003c"))
}

/// What the page may load and run. Only scripts with the nonce count, and what they load.
///
/// The hosts of Google are those from its own guide, which also says that the maps need
/// `unsafe-eval`: https://developers.google.com/maps/documentation/javascript/content-security-policy
pub fn policy(nonce: &str, with_maps: bool) -> String {
    let google = |sources: &'static str| if with_maps { sources } else { "" };
    [
        "default-src 'self'".to_owned(),
        // Browsers that know "strict-dynamic" ignore "https:".
        format!(
            "script-src 'nonce-{nonce}' 'strict-dynamic' https: 'wasm-unsafe-eval'{}",
            google(" 'unsafe-eval' blob:")
        ),
        // The interface moves cards and draws the tree with style attributes.
        format!(
            "style-src 'self' 'unsafe-inline'{}",
            google(" https://fonts.googleapis.com")
        ),
        format!("font-src 'self'{}", google(" https://fonts.gstatic.com")),
        format!(
            "img-src 'self' data:{}",
            google(
                " https://*.googleapis.com https://*.gstatic.com https://*.google.com \
                 https://*.googleusercontent.com"
            )
        ),
        format!(
            "connect-src 'self' https://pub.orcid.org{}",
            google(
                " https://*.googleapis.com https://*.google.com https://*.gstatic.com data: blob:"
            )
        ),
        if with_maps {
            "frame-src https://*.google.com; worker-src blob:".to_owned()
        } else {
            "frame-src 'none'; worker-src 'none'".to_owned()
        },
        "object-src 'none'".to_owned(),
        "base-uri 'self'".to_owned(),
        "form-action 'self'".to_owned(),
        "frame-ancestors 'self'".to_owned(),
    ]
    .join("; ")
}

/// Makes a text safe for HTML, also as the value of an attribute.
pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_cannot_break_out_of_the_page() {
        let config = ClientConfig {
            instance_title: "</script><b>\"&".into(),
            ..ClientConfig::default()
        };
        let page = render(&"/relmo".parse().unwrap(), "app-1", &config, "n1");
        assert!(page.contains(r#"<base href="/relmo/">"#));
        assert!(page.contains("&lt;/script&gt;&lt;b&gt;&quot;&amp;"));
        assert!(page.contains(r"\u003c/script>"));
        assert!(!page.contains("</script><b>"));
        assert!(!page.contains("{{"));
    }

    #[test]
    fn every_script_has_the_nonce() {
        let base = "/relmo".parse().unwrap();
        let page = render(&base, "app-1", &ClientConfig::default(), "n1");
        let scripts = page.match_indices("<script").map(|(index, _)| {
            let tag = &page[index..];
            &tag[..tag.find('>').unwrap()]
        });
        for script in scripts.filter(|script| !script.contains("application/json")) {
            assert!(script.contains(r#"nonce="n1""#), "{script}");
        }
    }

    #[test]
    fn only_the_map_needs_google() {
        assert!(policy("n1", true).contains("https://*.googleapis.com"));
        let without = policy("n1", false);
        assert!(!without.contains("google") && !without.contains("'unsafe-eval'"));
        assert!(without.contains("script-src 'nonce-n1' 'strict-dynamic'"));
    }
}
