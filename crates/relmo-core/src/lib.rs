//! Domain model and rules of RELMO.
//!
//! This crate knows neither Dioxus nor Axum. The browser and the server use the
//! same code, so a value that the form accepts is a value that the server accepts.

pub mod authors;
pub mod config;
pub mod coverage;
pub mod i18n;
pub mod orcid;
pub mod text;
pub mod thesaurus;
