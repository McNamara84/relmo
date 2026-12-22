//! Light, dark or as the operating system wants it.

use dioxus::prelude::*;
use wasm_bindgen::prelude::*;

use crate::browser;

const STORAGE_KEY: &str = "theme";
const PREFERS_DARK: &str = "(prefers-color-scheme: dark)";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    Auto,
    Light,
    Dark,
}

impl Theme {
    pub const ALL: [Self; 3] = [Self::Auto, Self::Light, Self::Dark];

    fn stored() -> Self {
        match browser::load(STORAGE_KEY).as_deref() {
            Some("light") => Self::Light,
            Some("dark") => Self::Dark,
            _ => Self::Auto,
        }
    }

    pub fn is_dark(self) -> bool {
        match self {
            Self::Light => false,
            Self::Dark => true,
            Self::Auto => browser::window()
                .match_media(PREFERS_DARK)
                .ok()
                .flatten()
                .is_some_and(|query| query.matches()),
        }
    }

    fn apply(self) {
        let name = if self.is_dark() { "dark" } else { "light" };
        if let Some(root) = browser::document().document_element() {
            let _ = root.set_attribute("data-theme", name);
        }
    }

    pub fn choose(self, mut current: Signal<Self>) {
        let stored = match self {
            Self::Auto => None,
            Self::Light => Some("light"),
            Self::Dark => Some("dark"),
        };
        browser::store(STORAGE_KEY, stored);
        self.apply();
        current.set(self);
    }

    /// Provides the setting as `Signal<Theme>` and follows the operating system.
    pub fn provide() {
        use_context_provider(|| Signal::new(Self::stored()));
        use_hook(|| {
            Self::stored().apply();
            let follow = Closure::<dyn FnMut()>::new(|| Self::stored().apply());
            if let Ok(Some(query)) = browser::window().match_media(PREFERS_DARK) {
                query.set_onchange(Some(follow.as_ref().unchecked_ref()));
            }
            // The page listens as long as it is open.
            follow.forget();
        });
    }
}
