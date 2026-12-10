//! Rust fundamentals, before Taquilla's real domain (chapter 00 of the course).
//!
//! Each module covers one topic of the chapter with small box-office
//! examples. Nothing here is used by the services: the real model starts in
//! `taquilla-domain` (chapter 03).
//!
//! ```
//! use taquilla_basics::structs::Venue;
//!
//! let mut venue = Venue::new("Sala Galileo", 300);
//! venue.sell(2)?;
//! assert_eq!(venue.available(), 298);
//! # Ok::<(), taquilla_basics::enums::SaleError>(())
//! ```

#![warn(missing_docs)]

pub mod control_flow;
pub mod enums;
pub mod functions;
pub mod structs;
pub mod text;
pub mod traits;
pub mod types;
pub mod variables;

/// Chapter 00 of the course. Every Rust snippet in it is compiled by
/// `cargo test`: `rust,run` snippets must run without panicking, and
/// `rust,compile_fail` snippets must fail with the error code they name.
//
// The text is Spanish prose for the course, not API docs: product names
// such as OpenSpec are not code, so `doc_markdown` does not apply.
#[doc = include_str!("../../../docs/curso/00-fundamentos.md")]
#[allow(clippy::doc_markdown)]
pub mod chapter {}
