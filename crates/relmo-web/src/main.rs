//! User interface of RELMO.
//!
//! All addresses in here are relative. The server fills in the `<base>` element,
//! so the same build works under `/relmo`, `/relmo-msl` and every other path.

mod app;
mod authors;
mod browser;
mod coverage;
mod header;
mod i18n;
mod icons;
mod map_dialog;
mod theme;
mod thesaurus;
mod ui;

fn main() {
    console_error_panic_hook::set_once();
    // The server put a loading notice there. Dioxus would keep it.
    if let Some(root) = browser::element("app") {
        root.set_inner_html("");
    }
    dioxus::LaunchBuilder::web()
        .with_cfg(dioxus::web::Config::new().rootname("app"))
        .launch(app::App);
}
