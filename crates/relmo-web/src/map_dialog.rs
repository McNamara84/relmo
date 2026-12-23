//! Dialog with Google Maps to choose a point or a rectangle.

use dioxus::prelude::*;
use futures_util::StreamExt;
use relmo_core::config::ClientConfig;
use relmo_core::coverage::{Coverage, Shape, format_degrees};
use relmo_core::list::Keyed;
use serde_json::json;
use wasm_bindgen::prelude::*;
use web_sys::HtmlElement;

use crate::browser;
use crate::i18n::I18n;
use crate::icons::{Glyph, Icon};
use crate::theme::Theme;
use crate::ui::{BUTTON, BUTTON_PRIMARY, Dialog};

const MAP_ID: &str = "map-canvas";
const SEARCH_ID: &str = "map-search";

#[wasm_bindgen(module = "/js/map.js")]
extern "C" {
    type RelmoMap;

    #[wasm_bindgen(js_name = openMap, catch)]
    async fn open_map(
        host: &HtmlElement,
        search_host: &HtmlElement,
        options: &str,
        emit: &Closure<dyn FnMut(String, String)>,
    ) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(method, js_name = setTool)]
    fn set_tool(this: &RelmoMap, tool: &str);
    #[wasm_bindgen(method, js_name = cancelCorner)]
    fn cancel_corner(this: &RelmoMap) -> bool;
    #[wasm_bindgen(method, js_name = setShape)]
    fn set_shape(this: &RelmoMap, shape: Option<&str>);
    #[wasm_bindgen(method, js_name = pointAtCentre)]
    fn point_at_centre(this: &RelmoMap);
    #[wasm_bindgen(method, js_name = visibleArea)]
    fn visible_area(this: &RelmoMap);
    #[wasm_bindgen(method)]
    fn close(this: &RelmoMap);
}

/// An open map together with the function that JavaScript calls.
struct Session {
    map: RelmoMap,
    _emit: Closure<dyn FnMut(String, String)>,
}

impl Drop for Session {
    fn drop(&mut self) {
        self.map.close();
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tool {
    #[default]
    Move,
    Point,
    Rectangle,
}

impl Tool {
    const ALL: [(Self, Icon, &'static str); 3] = [
        (Self::Move, Icon::Hand, "relmo.map.toolMove"),
        (Self::Point, Icon::MapPin, "relmo.map.toolPoint"),
        (Self::Rectangle, Icon::Rectangle, "relmo.map.toolRectangle"),
    ];

    /// Name in `map.js`.
    fn name(self) -> &'static str {
        match self {
            Self::Move => "move",
            Self::Point => "point",
            Self::Rectangle => "rectangle",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Loading,
    Ready,
    /// Key of the message that explains why there is no map.
    Failed(&'static str),
}

enum MapEvent {
    Shape(Shape),
    Corner(bool),
    Denied,
}

impl MapEvent {
    fn parse(event: &str, payload: &str) -> Option<Self> {
        match event {
            "shape" => serde_json::from_str(payload).ok().map(Self::Shape),
            "corner" => Some(Self::Corner(payload == "true")),
            "denied" => Some(Self::Denied),
            _ => None,
        }
    }
}

#[component]
pub fn MapDialog(
    config: ClientConfig,
    entries: Vec<Keyed<Coverage>>,
    current: u32,
    onaccept: EventHandler<Option<Shape>>,
    oncancel: EventHandler<()>,
) -> Element {
    let i18n = use_context::<I18n>();
    let theme = use_context::<Signal<Theme>>();
    let own = entries.iter().find(|entry| entry.id == current);
    let mut shape = use_signal(|| own.and_then(|entry| entry.shape()));
    let mut state = use_signal(|| State::Loading);
    let mut tool = use_signal(Tool::default);
    let mut corner = use_signal(|| false);
    let mut session = use_signal(|| None::<Session>);

    // JavaScript calls from outside of Dioxus, so its events take the way of a queue.
    let events = use_coroutine(move |mut events: UnboundedReceiver<MapEvent>| async move {
        while let Some(event) = events.next().await {
            match event {
                MapEvent::Shape(drawn) => {
                    shape.set(Some(drawn));
                    corner.set(false);
                }
                MapEvent::Corner(started) => corner.set(started),
                MapEvent::Denied => state.set(State::Failed("relmo.map.denied")),
            }
        }
    });

    let open = move |_| {
        let Some(key) = config.maps_api_key.clone() else {
            state.set(State::Failed("relmo.map.noKey"));
            return;
        };
        let options = json!({
            "apiKey": key,
            "mapId": config.maps_map_id,
            "language": i18n.language(),
            "dark": theme.peek().is_dark(),
            "number": entries.iter().position(|entry| entry.id == current).map(|index| index + 1),
            "searchText": i18n.t("coverage.mapSearch"),
            "shape": *shape.peek(),
            "others": entries
                .iter()
                .enumerate()
                .filter(|(_, entry)| entry.id != current)
                .filter_map(|(index, entry)| {
                    Some(json!({ "number": index + 1, "shape": entry.shape()? }))
                })
                .collect::<Vec<_>>(),
        })
        .to_string();
        let events = events.tx();
        spawn(async move {
            let (Some(host), Some(search)) = (
                browser::html_element(MAP_ID),
                browser::html_element(SEARCH_ID),
            ) else {
                return;
            };
            let emit = Closure::new(move |event: String, payload: String| {
                if let Some(event) = MapEvent::parse(&event, &payload) {
                    let _ = events.unbounded_send(event);
                }
            });
            match open_map(&host, &search, &options, &emit).await {
                Ok(map) => {
                    session.set(Some(Session {
                        map: map.unchecked_into(),
                        _emit: emit,
                    }));
                    if state() == State::Loading {
                        state.set(State::Ready);
                    }
                }
                Err(_) => state.set(State::Failed("relmo.map.failed")),
            }
        });
    };

    let is_ready = state() == State::Ready;
    let with_map = move |action: fn(&RelmoMap)| {
        if let Some(session) = session.peek().as_ref() {
            action(&session.map);
        }
    };
    let hint = match (tool(), corner()) {
        (Tool::Move, _) => "relmo.map.hintMove",
        (Tool::Point, _) => "relmo.map.hintPoint",
        (Tool::Rectangle, false) => "relmo.map.hintRectangle",
        (Tool::Rectangle, true) => "relmo.map.hintSecondCorner",
    };

    rsx! {
        Dialog {
            id: "map-dialog",
            title: i18n.t("relmo.map.title"),
            class: "dialog-wide dialog-tall",
            onclose: move |()| {
                // The first Escape only takes back the corner.
                let cancelled = session.peek().as_ref().is_some_and(|session| session.map.cancel_corner());
                if !cancelled {
                    oncancel.call(());
                }
            },
            footer: rsx! {
                p { class: "map-result", role: "status", {describe(i18n, shape())} }
                button { r#type: "button", class: BUTTON, onclick: move |_| oncancel.call(()),
                    {i18n.t("general.cancel")}
                }
                button { r#type: "button", class: BUTTON_PRIMARY, onclick: move |_| onaccept.call(shape()),
                    {i18n.t("general.accept")}
                }
            },
            div { class: "flex h-full min-h-0 flex-col gap-3", onmounted: open,
                if let State::Failed(reason) = state() {
                    p { class: "notice notice-warning", role: "alert", {i18n.t(reason)} }
                }
                div { class: "map-tools", hidden: matches!(state(), State::Failed(_)),
                    div { id: SEARCH_ID, class: "map-search" }
                    fieldset { disabled: !is_ready,
                        legend { class: "sr-only", {i18n.t("relmo.map.tools")} }
                        div { class: "segments",
                            for (value , icon , label) in Tool::ALL {
                                label { key: "{label}", class: "segment",
                                    input {
                                        r#type: "radio",
                                        class: "sr-only",
                                        name: "map-tool",
                                        checked: tool() == value,
                                        onchange: move |_| {
                                            tool.set(value);
                                            if let Some(session) = session.peek().as_ref() {
                                                session.map.set_tool(value.name());
                                            }
                                        },
                                    }
                                    Glyph { icon }
                                    {i18n.t(label)}
                                }
                            }
                        }
                    }
                    button {
                        r#type: "button",
                        class: BUTTON,
                        disabled: !is_ready,
                        onclick: move |_| with_map(RelmoMap::point_at_centre),
                        Glyph { icon: Icon::Crosshair }
                        {i18n.t("relmo.map.pointCentre")}
                    }
                    button {
                        r#type: "button",
                        class: BUTTON,
                        disabled: !is_ready,
                        onclick: move |_| with_map(RelmoMap::visible_area),
                        Glyph { icon: Icon::Scan }
                        {i18n.t("relmo.map.rectangleView")}
                    }
                    button {
                        r#type: "button",
                        class: BUTTON,
                        disabled: shape().is_none(),
                        onclick: move |_| {
                            with_map(|map| map.set_shape(None));
                            shape.set(None);
                        },
                        Glyph { icon: Icon::Eraser }
                        {i18n.t("relmo.map.clear")}
                    }
                }
                if !matches!(state(), State::Failed(_)) {
                    p { class: "text-sm", role: "status",
                        {i18n.t(if is_ready { hint } else { "relmo.map.loading" })}
                    }
                }
                div { id: MAP_ID, class: "map-canvas", hidden: matches!(state(), State::Failed(_)) }
                if !matches!(state(), State::Failed(_)) {
                    p { class: "map-keyboard-hint text-sm text-muted", {i18n.t("relmo.map.keyboardHint")} }
                }
            }
        }
    }
}

/// The chosen shape in words. This is also how screen readers learn about it.
fn describe(i18n: I18n, shape: Option<Shape>) -> String {
    match shape {
        None => i18n.t("relmo.map.nothing"),
        Some(Shape::Point { lat, lng }) => i18n.fill(
            "relmo.map.point",
            &[("lat", &format_degrees(lat)), ("lng", &format_degrees(lng))],
        ),
        Some(Shape::Rectangle {
            south,
            west,
            north,
            east,
        }) => i18n.fill(
            "relmo.map.rectangle",
            &[
                ("south", &format_degrees(south)),
                ("west", &format_degrees(west)),
                ("north", &format_degrees(north)),
                ("east", &format_degrees(east)),
            ],
        ),
    }
}
