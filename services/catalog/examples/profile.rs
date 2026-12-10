//! Serves the catalog from PostgreSQL while sampling the CPU, then writes
//! the samples as *folded stacks* (chapter 17). Without `perf`: `pprof`
//! samples with a timer signal from inside the process.
//!
//! ```text
//! cargo install inferno                       # the SVG renderer, a CLI tool
//! DATABASE_URL=postgres://taquilla:taquilla@localhost:5432/bench \
//!   cargo run --profile profiling -p taquilla-catalog --example profile &
//! oha -z 25s -c 64 'http://127.0.0.1:3200/shows?city=madrid'
//! # after PROFILE_SECONDS (30 by default):
//! inferno-flamegraph < catalog.folded > flamegraph.svg
//! ```
//!
//! A folded stack is one line per distinct call stack, root first, with the
//! number of samples at the end: `main;serve;handler;decode 42`.

use std::fmt::Write as _;
use std::fs::File;
use std::io::{BufWriter, Write as _};
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use sqlx::postgres::PgPoolOptions;
use taquilla_catalog::{AppState, PgRepository, app};
use taquilla_domain::clock::SystemClock;
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let url = std::env::var("DATABASE_URL").context("DATABASE_URL is required")?;
    let seconds = std::env::var("PROFILE_SECONDS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(30);
    let output = std::env::var("PROFILE_OUTPUT").unwrap_or_else(|_| "catalog.folded".into());

    // The same pool as the service.
    let pool = PgPoolOptions::new()
        .max_connections(10)
        .test_before_acquire(false)
        .connect(&url)
        .await
        .context("cannot connect to PostgreSQL")?;
    let state = AppState::new(PgRepository::new(pool), Arc::new(SystemClock));
    let listener = TcpListener::bind("127.0.0.1:3200").await?;
    println!("profiling the catalog on http://127.0.0.1:3200 for {seconds} s");

    // 999 Hz, not 1000: a round frequency can fall in step with periodic
    // work (timers ticking every millisecond) and over-sample it.
    let guard = pprof::ProfilerGuardBuilder::default()
        .frequency(999)
        .blocklist(&["libc", "libgcc", "pthread", "vdso"])
        .build()?;
    axum::serve(listener, app(state))
        .with_graceful_shutdown(tokio::time::sleep(Duration::from_secs(seconds)))
        .await?;

    let report = guard.report().build()?;
    let mut folded = BufWriter::new(File::create(&output)?);
    for (stack, samples) in &report.data {
        let mut line = stack.thread_name_or_id();
        // pprof keeps the innermost frame first; flamegraphs want the root.
        for frame in stack.frames.iter().rev() {
            for symbol in frame.iter().rev() {
                write!(line, ";{symbol}")?;
            }
        }
        writeln!(folded, "{line} {samples}")?;
    }
    folded.flush()?;
    println!("{} stacks written to {output}", report.data.len());
    Ok(())
}
