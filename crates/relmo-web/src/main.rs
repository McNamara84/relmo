//! User interface of RELMO.
//!
//! All addresses in here are relative. The server fills in the `<base>` element,
//! so the same build works under `/relmo`, `/relmo-msl` and every other path.

mod actions;
mod affiliations;
mod api;
mod app;
mod browser;
mod cards;
mod changelog;
mod combobox;
mod coverage;
mod dates;
mod descriptions;
mod doi;
mod drafts;
mod egg;
mod feedback;
mod files;
mod footer;
mod form;
mod free_keywords;
mod funding;
mod gravity;
mod guide;
mod header;
mod help;
mod i18n;
mod icons;
mod instruments;
mod keywords;
mod laboratories;
mod left_out;
mod lists;
mod map_dialog;
mod model_file;
mod orcid_search;
mod overview;
mod people;
mod related_work;
mod resource;
mod rights;
mod sources;
mod submit;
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
