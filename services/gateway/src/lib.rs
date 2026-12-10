//! Public REST gateway.
//!
//! The only door from the Internet. It reads and validates HTTP requests,
//! forwards them to the internal gRPC services with a deadline and the
//! correlation id, and translates gRPC status codes back into HTTP. The
//! booking contract is internal and can change; the REST API is the
//! stable, public one.

pub mod api;
pub mod error;

pub use api::{AppState, app};
