//! Head of the page: logos and menus, arranged as in ELMO.

use dioxus::prelude::*;
use dioxus::web::WebEventExt;
use relmo_core::config::{ClientConfig, Variant};
use wasm_bindgen::JsCast;

use crate::browser;
use crate::egg::use_egg;
use crate::guide::Text;
use crate::help::Help;
use crate::i18n::{I18n, language_name};
use crate::icons::{Glyph, Icon};
use crate::theme::Theme;
use crate::ui::{Assistant, BUTTON_PRIMARY, Dialog, Rich};

#[component]
pub fn Header(config: ClientConfig, text: Option<Text>) -> Element {
    let i18n = use_context::<I18n>();
    let mut menu_open = use_signal(|| false);
    let mut about_open = use_signal(|| false);
    let mut assistant = use_context::<Assistant>();
    let new_tab = i18n.t("relmo.opensNewTab");
    let egg = use_egg();

    rsx! {
        a { class: "skip-link", href: "#form",
            // The base element would turn "#form" into a different address.
            onclick: move |event| {
                event.prevent_default();
                assistant.focus("form");
            },
            {i18n.t(if text.is_some() { "relmo.skipToText" } else { "relmo.skipToForm" })}
        }
        // "contents" lets the bar stick to the top of the whole page.
        header { class: "contents",
            div { class: "page-header",
                div { class: "page-header-bar",
                    a { class: "logo-gfz", href: "https://www.gfz.de/", target: "_blank", rel: "noopener noreferrer",
                        img { src: "logos/gfz-logo.svg", width: "2048", height: "694", alt: "GFZ ({new_tab})" }
                    }
                    a { class: "logo-data-services", href: "https://dataservices.gfz.de/web/", target: "_blank", rel: "noopener noreferrer",
                        img { src: "logos/gfz-data-services-logo.svg", width: "2048", height: "413", alt: "GFZ Data Services ({new_tab})" }
                    }
                    button {
                        r#type: "button",
                        class: "menu-toggle",
                        "aria-expanded": "{menu_open}",
                        "aria-controls": "page-menu",
                        "aria-label": i18n.t("relmo.menu"),
                        onclick: move |_| menu_open.toggle(),
                        Glyph { icon: if menu_open() { Icon::Close } else { Icon::Menu }, class: "size-6" }
                    }
                    nav { id: "page-menu", class: "page-menu", "data-open": "{menu_open}", "aria-label": i18n.t("relmo.menu"),
                        a { class: "menu-button", href: "guide", target: "_blank", rel: "noopener noreferrer",
                            onmouseenter: move |_| egg.pass(),
                            onmouseleave: move |_| egg.pass(),
                            Glyph { icon: Icon::Book }
                            span {
                                {i18n.t("buttons.elmoGuide")}
                                span { class: "sr-only", " ({new_tab})" }
                            }
                        }
                        HelpMenu { onabout: move |_| about_open.set(true) }
                        ThemeMenu {}
                        LanguageMenu { languages: config.languages.clone() }
                    }
                }
            }
            div { class: "page-subheader",
                div { class: "page-width flex flex-wrap items-center gap-x-3 gap-y-1 py-3",
                    h1 { class: "text-lg font-semibold",
                        match text {
                            Some(text) => i18n.t(text.title()),
                            None => config.instance_title.clone(),
                        }
                    }
                    if let Some(name) = variant_name(config.variant) {
                        span { class: "badge badge-brand", "{name}" }
                    }
                    if text.is_none() && config.variant == Variant::Msl {
                        a { class: "logo-epos", href: "https://epos-msl.uu.nl/", target: "_blank", rel: "noopener noreferrer",
                            img { src: "logos/epos-logo.png", width: "1384", height: "468", alt: "EPOS Multi-Scale Laboratories ({new_tab})" }
                        }
                    }
                    if text.is_some() {
                        a { class: "link ml-auto", href: "./", {i18n.t("relmo.toForm")} }
                    }
                }
            }
        }
        if about_open() {
            Dialog {
                id: "about",
                title: i18n.t("modals.about.heading"),
                onclose: move |_| {
                    about_open.set(false);
                    assistant.focus("menu-help");
                },
                footer: rsx! {
                    button {
                        r#type: "button",
                        class: BUTTON_PRIMARY,
                        onclick: move |_| {
                            about_open.set(false);
                            assistant.focus("menu-help");
                        },
                        {i18n.t("relmo.close")}
                    }
                },
                p { {i18n.t("welcome.paragraph1")} }
                p { class: "mt-3", {i18n.t("welcome.paragraph2")} }
                p { class: "mt-3",
                    Rich { text: i18n.rich("welcome.paragraph3") }
                }
                h3 { class: "mt-5 font-semibold", "RELMO {config.version}" }
                p { class: "mt-2", {i18n.t("modals.about.text")} }
            }
        }
    }
}

fn variant_name(variant: Variant) -> Option<&'static str> {
    match variant {
        Variant::Standard => None,
        Variant::Msl => Some("MSL"),
        Variant::Igsn => Some("IGSN"),
        Variant::Gem => Some("GEM"),
    }
}

/// A button that opens a short list. Closes on a choice, on Escape, on a click
/// elsewhere and when the focus leaves it.
#[component]
fn Menu(
    id: &'static str,
    icon: Icon,
    label: String,
    open: Signal<bool>,
    children: Element,
) -> Element {
    let mut open = open;
    let mut assistant = use_context::<Assistant>();
    rsx! {
        div {
            id: "{id}-area",
            class: "menu",
            onkeydown: move |event| {
                if event.key() == Key::Escape && open() {
                    event.stop_propagation();
                    open.set(false);
                    assistant.focus(id);
                }
            },
            onfocusout: move |event| {
                let menu = browser::element(&format!("{id}-area"));
                let next = event.as_web_event().related_target().and_then(|it| it.dyn_into::<web_sys::Node>().ok());
                // Without a new target the window lost the focus or an empty spot was clicked.
                if let (Some(menu), Some(next)) = (menu, next)
                    && !menu.contains(Some(&next))
                {
                    open.set(false);
                }
            },
            button {
                id,
                r#type: "button",
                class: "menu-button",
                "aria-expanded": "{open}",
                "aria-controls": "{id}-list",
                onclick: move |_| open.toggle(),
                Glyph { icon }
                span { "{label}" }
                Glyph { icon: Icon::ChevronDown, class: "size-4" }
            }
            if open() {
                div { class: "menu-backdrop", onclick: move |_| open.set(false) }
                ul { id: "{id}-list", class: "menu-list", {children} }
            }
        }
    }
}

#[component]
fn MenuItem(
    label: String,
    #[props(default)] icon: Option<Icon>,
    #[props(default)] current: Option<bool>,
    onclick: EventHandler<()>,
) -> Element {
    rsx! {
        li {
            button {
                r#type: "button",
                class: "menu-item",
                "aria-pressed": current.map(|current| current.to_string()),
                onclick: move |_| onclick.call(()),
                if let Some(icon) = icon {
                    Glyph { icon }
                }
                span { class: "flex-1", "{label}" }
                if current == Some(true) {
                    Glyph { icon: Icon::Check, class: "size-4" }
                }
            }
        }
    }
}

#[component]
fn HelpMenu(onabout: EventHandler<()>) -> Element {
    let i18n = use_context::<I18n>();
    let help = use_context::<Help>();
    let mut assistant = use_context::<Assistant>();
    let mut open = use_signal(|| false);
    rsx! {
        Menu { id: "menu-help", icon: Icon::Help, label: i18n.t("header.help"), open,
            for (is_on , name) in [(true, "header.on"), (false, "header.off")] {
                MenuItem {
                    key: "{name}",
                    label: i18n.t(name),
                    current: help.is_on() == is_on,
                    onclick: move |_| {
                        help.switch(is_on);
                        open.set(false);
                        assistant.focus("menu-help");
                    },
                }
            }
            MenuItem {
                label: i18n.t("relmo.about"),
                onclick: move |_| {
                    open.set(false);
                    onabout.call(());
                },
            }
        }
    }
}

#[component]
fn ThemeMenu() -> Element {
    let i18n = use_context::<I18n>();
    let current = use_context::<Signal<Theme>>();
    let mut assistant = use_context::<Assistant>();
    let mut open = use_signal(|| false);
    rsx! {
        Menu { id: "menu-theme", icon: Icon::Contrast, label: i18n.t("header.mode"), open,
            for theme in Theme::ALL {
                MenuItem {
                    key: "{theme:?}",
                    icon: match theme {
                        Theme::Auto => Icon::Contrast,
                        Theme::Light => Icon::Sun,
                        Theme::Dark => Icon::Moon,
                    },
                    label: match theme {
                        Theme::Auto => i18n.t("relmo.auto"),
                        Theme::Light => i18n.t("header.light"),
                        Theme::Dark => i18n.t("header.dark"),
                    },
                    current: current() == theme,
                    onclick: move |_| {
                        theme.choose(current);
                        open.set(false);
                        assistant.focus("menu-theme");
                    },
                }
            }
        }
    }
}

#[component]
fn LanguageMenu(languages: Vec<String>) -> Element {
    let mut i18n = use_context::<I18n>();
    let mut assistant = use_context::<Assistant>();
    let mut open = use_signal(|| false);
    let mut choose = move |language: Option<String>| {
        i18n.choose(language);
        open.set(false);
        assistant.focus("menu-language");
    };
    rsx! {
        Menu { id: "menu-language", icon: Icon::Languages, label: i18n.t("header.language"), open,
            MenuItem {
                label: i18n.t("relmo.auto"),
                current: i18n.choice().is_none(),
                onclick: move |_| choose(None),
            }
            for language in languages {
                MenuItem {
                    key: "{language}",
                    label: language_name(&language),
                    current: i18n.choice().as_deref() == Some(language.as_str()),
                    onclick: move |_| choose(Some(language.clone())),
                }
            }
        }
    }
}
