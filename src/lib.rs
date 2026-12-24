//! # poriadok-cis
//!
//! Typed, deterministic parser for Slovak CIS CP timetable XLSX workbooks.
//!
//! The entry point is [`parse`], which turns an XLSX byte slice into a
//! [`model::Timetable`]. Recoverable input problems are returned in
//! [`model::Timetable::diagnostics`]; only unreadable workbooks and workbooks
//! without a recognised direction sheet fail with [`diagnostic::ParseError`].

pub mod diagnostic;
mod grid;
pub mod model;
mod parse;
mod sheets;

pub use parse::parse;
