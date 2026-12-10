//! NATS `JetStream`: one stream for every Taquilla event, durable pull
//! consumers, and a [`Publisher`] for the outbox relay.
//!
//! `JetStream` stores what is published to the stream's subjects, so a
//! consumer that is down catches up when it comes back, like a Kafka
//! consumer group.

use std::time::Duration;

use async_nats::jetstream::{self, consumer::PullConsumer, message::PublishMessage, stream};

use sqlx::PgPool;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::outbox::{self, Outgoing, PublishError, Publisher};

/// Name of the stream that stores every Taquilla subject.
pub const STREAM: &str = "TAQUILLA";

/// Subject prefix of the dead-letter queue: `taquilla.dlq.<consumer>`.
pub const DLQ_PREFIX: &str = "taquilla.dlq";

/// Connects to NATS and returns the `JetStream` context.
///
/// # Errors
/// If the server cannot be reached.
pub async fn connect(url: &str) -> Result<jetstream::Context, async_nats::ConnectError> {
    Ok(jetstream::new(async_nats::connect(url).await?))
}

/// Creates the `TAQUILLA` stream if it does not exist. Idempotent: every
/// service calls it at startup.
///
/// # Errors
/// If `JetStream` refuses the configuration.
pub async fn ensure_stream(
    js: &jetstream::Context,
) -> Result<stream::Stream, jetstream::context::CreateStreamError> {
    js.get_or_create_stream(stream::Config {
        name: STREAM.into(),
        subjects: vec!["taquilla.>".into()],
        // Messages published twice with the same id within this window are
        // stored once (see `JetStreamPublisher`).
        duplicate_window: Duration::from_secs(120),
        ..Default::default()
    })
    .await
}

/// A durable pull consumer named `name` that receives `subjects`. Durable:
/// `JetStream` remembers what it acknowledged, across restarts.
///
/// # Errors
/// If the stream does not exist or the consumer cannot be created.
pub async fn durable_consumer(
    js: &jetstream::Context,
    name: &str,
    subjects: &[&str],
) -> Result<PullConsumer, async_nats::Error> {
    let stream = js.get_stream(STREAM).await?;
    let consumer = stream
        .get_or_create_consumer(
            name,
            jetstream::consumer::pull::Config {
                durable_name: Some(name.into()),
                filter_subjects: subjects.iter().map(|&s| s.to_owned()).collect(),
                // Wait this long for an ack before delivering again.
                ack_wait: Duration::from_secs(30),
                ..Default::default()
            },
        )
        .await?;
    Ok(consumer)
}

/// Publishes to `JetStream` and waits for its acknowledgement.
#[derive(Debug, Clone)]
pub struct JetStreamPublisher {
    js: jetstream::Context,
}

impl JetStreamPublisher {
    /// A publisher over a `JetStream` context.
    #[must_use]
    pub const fn new(js: jetstream::Context) -> Self {
        Self { js }
    }
}

impl Publisher for JetStreamPublisher {
    async fn publish(&self, message: Outgoing) -> Result<(), PublishError> {
        // `Nats-Msg-Id` = event id: if the relay publishes the same event
        // again (it crashed before marking it), `JetStream` stores it once.
        // That narrows duplicates; consumers must still be idempotent.
        let publish = PublishMessage::build()
            .payload(message.payload)
            .message_id(message.id.to_string());
        // Two awaits: the first sends, the second waits for the stream's
        // confirmation that the message is stored.
        self.js
            .send_publish(message.subject, publish)
            .await
            .map_err(|error| PublishError(error.to_string()))?
            .await
            .map_err(|error| PublishError(error.to_string()))?;
        Ok(())
    }
}

/// How often an idle relay looks at the outbox.
pub const RELAY_PERIOD: Duration = Duration::from_millis(250);

/// Starts the outbox relay if `NATS_URL` is set: connects, makes sure the
/// stream exists and spawns [`outbox::relay`] until `token` is cancelled.
/// Without `NATS_URL` the events wait in the outbox, which is harmless: a
/// relay started later publishes them all.
///
/// # Errors
/// If `NATS_URL` is set but NATS cannot be reached or set up.
pub async fn spawn_relay_from_env(
    pool: PgPool,
    token: CancellationToken,
) -> Result<Option<JoinHandle<()>>, async_nats::Error> {
    let Ok(url) = std::env::var("NATS_URL") else {
        tracing::info!("no NATS_URL: events stay in the outbox");
        return Ok(None);
    };
    let js = connect(&url).await?;
    ensure_stream(&js).await?;
    tracing::info!(url, "outbox relay started");
    let publisher = JetStreamPublisher::new(js);
    Ok(Some(tokio::spawn(outbox::relay(
        pool,
        publisher,
        RELAY_PERIOD,
        token,
    ))))
}
