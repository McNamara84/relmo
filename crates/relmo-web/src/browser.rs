//! Small helpers around the browser's own interfaces.

use relmo_core::config::ClientConfig;
use wasm_bindgen::prelude::*;
use web_sys::{Document, Element, HtmlElement, Storage, Window};

#[wasm_bindgen(module = "/js/pointer.js")]
extern "C" {
    /// Waits until no mouse button, pen or finger is down. See `pointer.js`.
    #[wasm_bindgen(js_name = pointerReleased)]
    pub async fn pointer_released();
}

pub fn window() -> Window {
    web_sys::window().expect("RELMO runs in a browser window")
}

pub fn document() -> Document {
    window().document().expect("the window shows a document")
}

pub fn element(id: &str) -> Option<Element> {
    document().get_element_by_id(id)
}

pub fn html_element(id: &str) -> Option<HtmlElement> {
    element(id)?.dyn_into().ok()
}

/// Settings that the server wrote into the page.
pub fn config() -> ClientConfig {
    element("relmo-config")
        .and_then(|script| script.text_content())
        .and_then(|json| serde_json::from_str(&json).ok())
        .unwrap_or_default()
}

/// ELMO runs on the same host, so every key starts with "relmo.".
fn storage() -> Option<Storage> {
    window().local_storage().ok().flatten()
}

pub fn load(key: &str) -> Option<String> {
    storage()?.get_item(&format!("relmo.{key}")).ok().flatten()
}

/// Remembers a setting, or forgets it with `None`. Fails silently where storage is blocked.
pub fn store(key: &str, value: Option<&str>) {
    let Some(storage) = storage() else { return };
    let key = format!("relmo.{key}");
    let _ = match value {
        Some(value) => storage.set_item(&key, value),
        None => storage.remove_item(&key),
    };
}

/// The reader's languages in order of preference, for example `["de-DE", "en"]`.
pub fn languages() -> Vec<String> {
    window()
        .navigator()
        .languages()
        .iter()
        .filter_map(|language| language.as_string())
        .collect()
}
