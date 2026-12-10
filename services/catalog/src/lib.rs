//! Catalog service: publish and search shows over HTTP.
//!
//! The handlers translate between HTTP and the domain; the rules (search,
//! validation, paging) live in `taquilla-domain`. Everything is testable
//! without opening a socket: a `Router` is a `tower::Service`.

pub mod api;
pub mod dto;
pub mod error;
pub mod repository;
pub mod state;

pub use api::app;
pub use repository::{CatalogRepository, MemoryRepository, PgRepository};
pub use state::AppState;
