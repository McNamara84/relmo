//! Small helpers around the browser's own interfaces.

use relmo_core::config::ClientConfig;
use wasm_bindgen::prelude::*;
use web_sys::{Document, Element, HtmlElement, Storage, Window};

#[wasm_bindgen(module = "/js/browser.js")]
extern "C" {
    /// Waits until no mouse button, pen or finger is down. See `browser.js`.
    #[wasm_bindgen(js_name = pointerReleased)]
    pub async fn pointer_released();

    /// Whether the whole text fits to a regular expression.
    pub fn fits(pattern: &str, text: &str) -> bool;

    #[wasm_bindgen(js_name = timeZones)]
    pub fn time_zones() -> Vec<String>;
    #[wasm_bindgen(js_name = localTimeZone)]
    pub fn local_time_zone() -> String;
    /// The offset such as `+01:00` that a time zone has on a day.
    #[wasm_bindgen(js_name = offsetOf)]
    pub fn offset_of(zone: &str, date: &str, time: &str) -> String;

    /// The date on this computer, such as `2026-01-31`.
    pub fn today() -> String;

    /// Hands a text to the browser as a file to save.
    pub fn download(name: &str, media_type: &str, text: &str);

    /// The content of a file that somebody chose.
    #[wasm_bindgen(js_name = textOf)]
    async fn text_of_js(file: &web_sys::File) -> JsValue;

    /// Lower case without accents.
    pub fn folded(text: &str) -> String;

    /// Writes a moment for readers of a language, with or without the day.
    pub fn formatted(moment: &str, language: &str, with_day: bool) -> String;
}

pub async fn text_of(file: &web_sys::File) -> String {
    text_of_js(file).await.as_string().unwrap_or_default()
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

/// The part of the address after the base path, for example `guide`.
pub fn view() -> String {
    let base = document().base_uri().ok().flatten().unwrap_or_default();
    let address = window().location().href().unwrap_or_default();
    let address = address.split(['?', '#']).next().unwrap_or_default();
    let view = address.strip_prefix(&base).unwrap_or_default();
    view.trim_matches('/').to_owned()
}

/// Milliseconds since 1970.
pub fn now() -> f64 {
    js_sys::Date::now()
}
