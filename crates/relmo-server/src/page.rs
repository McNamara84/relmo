//! The HTML page around the application.

use relmo_core::config::ClientConfig;

use crate::base_path::BasePath;

const TEMPLATE: &str = include_str!("index.html");

/// Fills the template. `assets` is the directory of the current build inside `dist/`.
pub fn render(base: &BasePath, assets: &str, config: &ClientConfig) -> String {
    let json = serde_json::to_string(config).expect("the configuration is plain data");
    TEMPLATE
        .replace("{{base}}", &escape(base.as_str()))
        .replace("{{assets}}", &escape(assets))
        .replace("{{title}}", &escape(&config.instance_title))
        // A "</script>" in a value must not end the element.
        .replace("{{config}}", &json.replace('<', "\\u003c"))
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
        let page = render(&"/relmo".parse().unwrap(), "app-1", &config);
        assert!(page.contains(r#"<base href="/relmo/">"#));
        assert!(page.contains("&lt;/script&gt;&lt;b&gt;&quot;&amp;"));
        assert!(page.contains(r"\u003c/script>"));
        assert!(!page.contains("</script><b>"));
        assert!(!page.contains("{{"));
    }
}
