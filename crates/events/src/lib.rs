//! Domain events and their delivery.
//!
//! - [`event`]: what happened ([`DomainEvent`]) and its [`Envelope`].
//! - [`outbox`]: write the event in the **same transaction** as the change,
//!   then relay it to the bus.
//! - [`bus`]: NATS `JetStream`: the stream, publishing and consumers.
//! - [`consumer`]: apply each event **once**, even if it arrives twice, and
//!   send what cannot be processed to a dead-letter subject.

pub mod bus;
pub mod consumer;
pub mod event;
pub mod outbox;

pub use event::{DomainEvent, Envelope, PublishedSession, SCHEMA_VERSION};
