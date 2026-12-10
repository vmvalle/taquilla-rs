//! `Mutex` versus `RwLock` with many readers and one writer.
//!
//! ```text
//! cargo run --release -p taquilla-domain --example lock_contention
//! ```
//!
//! Eight threads search the catalog over and over while another one
//! publishes a show now and then. With a `Mutex` the readers queue behind
//! each other; with a `RwLock` they read at the same time.

use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, RwLock};
use std::thread;
use std::time::{Duration, Instant};

use taquilla_domain::catalog::{Catalog, Filter};
use taquilla_domain::show::{Show, ShowKind};
use taquilla_domain::{ShowId, ShowRepository};
use uuid::Uuid;

const READERS: usize = 8;
const SEARCHES_PER_READER: usize = 20_000;
const WRITES: u128 = 100;

/// What the benchmark needs from a lock, so the same code runs with both.
/// `Sync` because several threads use it through a shared reference.
trait CatalogLock: Sync {
    const NAME: &'static str;
    fn read_with<R>(&self, f: impl FnOnce(&Catalog) -> R) -> R;
    fn write_with<R>(&self, f: impl FnOnce(&mut Catalog) -> R) -> R;
}

impl CatalogLock for Mutex<Catalog> {
    const NAME: &'static str = "Mutex";
    fn read_with<R>(&self, f: impl FnOnce(&Catalog) -> R) -> R {
        f(&self.lock().expect("poisoned"))
    }
    fn write_with<R>(&self, f: impl FnOnce(&mut Catalog) -> R) -> R {
        f(&mut self.lock().expect("poisoned"))
    }
}

impl CatalogLock for RwLock<Catalog> {
    const NAME: &'static str = "RwLock";
    fn read_with<R>(&self, f: impl FnOnce(&Catalog) -> R) -> R {
        f(&self.read().expect("poisoned"))
    }
    fn write_with<R>(&self, f: impl FnOnce(&mut Catalog) -> R) -> R {
        f(&mut self.write().expect("poisoned"))
    }
}

fn show(n: u128) -> Show {
    Show {
        id: ShowId::from(Uuid::from_u128(10_000 + n)),
        title: format!("Pase especial {n}"),
        kind: ShowKind::Cinema,
        city: "Madrid".into(),
        venue: "Cine Doré".into(),
        description: None,
        sessions: Vec::new(),
    }
}

/// Runs the workload and returns the elapsed time and the searches done.
fn run<L: CatalogLock>(lock: &L) -> (Duration, u64) {
    let searches = AtomicU64::new(0);
    let filter = Filter {
        text: Some("noche".into()),
        ..Filter::default()
    };
    let start = Instant::now();
    thread::scope(|scope| {
        for _ in 0..READERS {
            scope.spawn(|| {
                for _ in 0..SEARCHES_PER_READER {
                    let found = lock.read_with(|catalog| catalog.search(&filter).count());
                    black_box(found);
                    // A plain counter shared by all threads: no lock needed.
                    searches.fetch_add(1, Ordering::Relaxed);
                }
            });
        }
        scope.spawn(|| {
            for n in 0..WRITES {
                lock.write_with(|catalog| catalog.insert(show(n)));
                thread::sleep(Duration::from_micros(200));
            }
        });
    });
    (start.elapsed(), searches.into_inner())
}

fn report<L: CatalogLock>(lock: &L) {
    let (elapsed, searches) = run(lock);
    #[expect(
        clippy::cast_precision_loss,
        reason = "a rate for display; precision is irrelevant"
    )]
    let rate = searches as f64 / elapsed.as_secs_f64();
    println!(
        "{:<7} {:>9.1} ms {:>12.0} searches/s",
        L::NAME,
        elapsed.as_secs_f64() * 1_000.0,
        rate
    );
}

fn main() {
    let seed = std::fs::read_to_string("data/seed.json").expect("run it from the repo root");
    println!(
        "{READERS} readers x {SEARCHES_PER_READER} searches, 1 writer x {WRITES} inserts, {} CPUs",
        thread::available_parallelism().map_or(1, std::num::NonZero::get)
    );
    for _ in 0..3 {
        report(&Mutex::new(Catalog::from_json(&seed).expect("valid seed")));
        report(&RwLock::new(Catalog::from_json(&seed).expect("valid seed")));
    }
}
