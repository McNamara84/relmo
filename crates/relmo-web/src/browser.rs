//! Small helpers around the browser's own interfaces.

use relmo_core::config::ClientConfig;
use wasm_bindgen::prelude::*;
use web_sys::{Document, Element, HtmlElement, HtmlInputElement, Storage, Window};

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
    /// Day and time for the name of a file, such as `20260131_140500`.
    pub fn timestamp() -> String;

    /// Hands a text to the browser as a file to save.
    pub fn download(name: &str, media_type: &str, text: &str);

    /// Shows a `<dialog>` in front of everything else.
    #[wasm_bindgen(js_name = openDialog)]
    pub fn open_dialog(dialog: &Element);

    /// Keeps an element where it is on the screen while the page changes above it.
    #[wasm_bindgen(js_name = keepInPlace)]
    pub fn keep_in_place(id: &str);

    /// Scrolls to a section of the form and moves the focus to its heading.
    #[wasm_bindgen(js_name = showSection)]
    pub fn show_section(id: &str);

    /// Calls `report` with the id of the section that somebody is looking at, whenever it is
    /// a different one.
    #[wasm_bindgen(js_name = watchSections)]
    pub fn watch_sections(report: &Closure<dyn FnMut(String)>);

    /// Scrolls the overview to the current section, but never the page.
    #[wasm_bindgen(js_name = revealCurrent)]
    pub fn reveal_current();

    /// The content of a file that somebody chose.
    #[wasm_bindgen(js_name = textOf)]
    async fn text_of_js(file: &web_sys::Blob) -> JsValue;

    /// Sends JSON to the server at once, even if the page is about to close.
    pub fn send(method: &str, address: &str, text: &str) -> js_sys::Promise;

    /// Calls `hide` when the page may be about to close, and `leave` when it certainly is. If
    /// that returns `true`, the browser asks whether to stay.
    #[wasm_bindgen(js_name = watchLeaving)]
    pub fn watch_leaving(hide: &Closure<dyn FnMut()>, leave: &Closure<dyn FnMut() -> bool>);

    /// Lower case without accents.
    pub fn folded(text: &str) -> String;

    /// Writes a moment for readers of a language, with or without the day.
    pub fn formatted(moment: &str, language: &str, with_day: bool) -> String;
}

/// `None` if the browser cannot read the file.
pub async fn text_of(file: &web_sys::Blob) -> Option<String> {
    text_of_js(file).await.as_string()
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

/// Whether an element takes up space on the page.
pub fn is_visible(id: &str) -> bool {
    element(id).is_some_and(|element| element.get_client_rects().length() > 0)
}

pub fn scroll_to_top() {
    window().scroll_to_with_x_and_y(0.0, 0.0);
}

/// Moves the focus into a text field and selects what is in there.
pub fn select(id: &str) {
    if let Some(input) = element(id).and_then(|it| it.dyn_into::<HtmlInputElement>().ok()) {
        let _ = input.focus();
        input.select();
    }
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

/// Whether this media query is true at the moment.
pub fn matches(query: &str) -> bool {
    let list = window().match_media(query);
    list.ok().flatten().is_some_and(|list| list.matches())
}

/// How long the page has been open.
pub fn seconds_since_start() -> f64 {
    let time = window().performance().map(|performance| performance.now());
    (time.unwrap_or_default() / 1000.0).round()
}

/// Milliseconds since 1970.
pub fn now() -> f64 {
    js_sys::Date::now()
}
