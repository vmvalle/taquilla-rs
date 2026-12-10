//! What a blocking call does to a Tokio runtime.
//!
//! ```text
//! cargo run --release -p taquilla-payments --example blocking_runtime
//! ```
//!
//! A "heartbeat" task wants to wake up every 10 ms. Next to it, a "work"
//! task waits 100 ms three times in three different ways. The heartbeat's
//! worst delay shows whether the runtime could keep serving other tasks.

use std::time::{Duration, Instant};

/// How the work task waits.
#[derive(Debug, Clone, Copy)]
enum Wait {
    /// `std::thread::sleep`: blocks the runtime thread. **Wrong** in async code.
    ThreadSleep,
    /// `tokio::time::sleep`: suspends the task and frees the thread.
    TokioSleep,
    /// Blocking code moved to Tokio's pool of blocking threads.
    SpawnBlocking,
}

async fn work(wait: Wait) {
    for _ in 0..3 {
        match wait {
            Wait::ThreadSleep => std::thread::sleep(Duration::from_millis(100)),
            Wait::TokioSleep => tokio::time::sleep(Duration::from_millis(100)).await,
            Wait::SpawnBlocking => {
                tokio::task::spawn_blocking(|| std::thread::sleep(Duration::from_millis(100)))
                    .await
                    .expect("the blocking task panicked");
            }
        }
    }
}

/// Ticks every 10 ms for `total` and returns the worst lateness observed.
async fn heartbeat(total: Duration) -> Duration {
    let mut worst = Duration::ZERO;
    let start = Instant::now();
    while start.elapsed() < total {
        let before = Instant::now();
        tokio::time::sleep(Duration::from_millis(10)).await;
        let late = before.elapsed().saturating_sub(Duration::from_millis(10));
        worst = worst.max(late);
    }
    worst
}

fn main() {
    println!("{:<14} {:>22}", "work waits with", "worst heartbeat delay");
    for wait in [Wait::ThreadSleep, Wait::TokioSleep, Wait::SpawnBlocking] {
        // A single-threaded runtime makes the effect obvious. With the
        // multi-threaded one, each blocking call takes one of the worker
        // threads out of service: the same problem, harder to see.
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .expect("runtime");
        let worst = runtime.block_on(async {
            let beat = tokio::spawn(heartbeat(Duration::from_millis(350)));
            tokio::task::yield_now().await; // let the heartbeat start first
            work(wait).await;
            beat.await.expect("heartbeat panicked")
        });
        println!("{:<14} {:>19} ms", format!("{wait:?}"), worst.as_millis());
    }
}
