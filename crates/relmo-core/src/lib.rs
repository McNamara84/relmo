//! Domain model and rules of RELMO.
//!
//! This crate knows neither Dioxus nor Axum. The browser and the server use the
//! same code, so a value that the form accepts is a value that the server accepts.

pub mod config;
pub mod coverage;
pub mod dataset;
pub mod export;
pub mod gravity;
pub mod i18n;
pub mod identifier;
pub mod import;
mod license;
pub mod list;
pub mod orcid;
pub mod overview;
pub mod people;
pub mod profile;
pub mod ror;
pub mod search;
pub mod submission;
pub mod text;
pub mod thesaurus;
pub mod validation;
pub mod vocabulary;
mod xml;
