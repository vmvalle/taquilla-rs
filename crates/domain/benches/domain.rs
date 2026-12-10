//! Benchmarks of the hot paths that do no I/O (chapter 17).
//!
//! ```text
//! cargo bench -p taquilla-domain                       # all of them
//! cargo bench -p taquilla-domain -- search             # only the searches
//! cargo bench -p taquilla-domain --bench domain -- --save-baseline before
//! cargo bench -p taquilla-domain --bench domain -- --baseline before
//! ```
//!
//! The reports, with plots, end up in `target/criterion/report/index.html`.

use std::hint::black_box;

use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use memchr::memmem::Finder;
use taquilla_domain::catalog::{Catalog, Filter};
use taquilla_domain::pricing::{
    DynamicPrice, PriceRequest, calculate_total, default_policies, total,
};
use taquilla_domain::query::Query;
use taquilla_domain::show::{Show, ShowKind};
use taquilla_domain::{Money, ShowId};
use uuid::Uuid;

const CITIES: [&str; 8] = [
    "Madrid",
    "Barcelona",
    "Sevilla",
    "Valencia",
    "Bilbao",
    "Málaga",
    "Zaragoza",
    "Valladolid",
];
const WORDS: [&str; 12] = [
    "noche",
    "rock",
    "jazz",
    "derbi",
    "festival",
    "estreno",
    "gira",
    "final",
    "clásico",
    "acústico",
    "maratón",
    "copa",
];

/// `size` shows spread over 8 cities and 3 kinds, with three-word titles.
fn catalog(size: usize) -> Catalog {
    let shows = (0..size)
        .map(|i| Show {
            id: ShowId::from_uuid(Uuid::from_u128(i as u128 + 1)),
            title: format!(
                "{} de {} {i}",
                WORDS[i % WORDS.len()],
                WORDS[(i / WORDS.len()) % WORDS.len()]
            ),
            kind: [ShowKind::Concert, ShowKind::Sports, ShowKind::Cinema][i % 3],
            city: CITIES[i % CITIES.len()].to_owned(),
            venue: format!("Sala {i}"),
            description: None,
            sessions: Vec::new(),
        })
        .collect();
    Catalog::from_shows(shows).expect("unique ids")
}

fn query(c: &mut Criterion) {
    let input = "noche de jazz city:Madrid kind:concert";
    let mut group = c.benchmark_group("query");
    group.bench_function("parse", |b| b.iter(|| Query::parse(black_box(input))));
    group.bench_function("parse_to_filter", |b| {
        b.iter(|| Filter::try_from(Query::parse(black_box(input))));
    });
    group.finish();
}

fn search(c: &mut Criterion) {
    let filters = [
        (
            "city",
            Filter {
                city: Some("madrid".into()),
                ..Filter::default()
            },
        ),
        (
            "text",
            Filter {
                text: Some("jazz".into()),
                ..Filter::default()
            },
        ),
        (
            "all",
            Filter {
                kind: Some(ShowKind::Concert),
                city: Some("Madrid".into()),
                text: Some("noche".into()),
            },
        ),
    ];
    let mut group = c.benchmark_group("search");
    for size in [1_000, 10_000] {
        let catalog = catalog(size);
        group.throughput(Throughput::Elements(size as u64));
        for (name, filter) in &filters {
            group.bench_with_input(BenchmarkId::new(*name, size), filter, |b, filter| {
                b.iter(|| catalog.search(black_box(filter)).count());
            });
        }
    }
    group.finish();
}

/// The optimization of chapter 17, isolated: the same 10,000 lowercased
/// titles searched with `str::contains` and with a `Finder` prepared once.
/// Both run in the same process, one after the other, so the noise of the
/// machine hits both alike.
fn substring(c: &mut Criterion) {
    let titles: Vec<String> = catalog(10_000)
        .shows()
        .iter()
        .map(|show| show.title.to_lowercase())
        .collect();
    let mut group = c.benchmark_group("substring");
    group.throughput(Throughput::Elements(titles.len() as u64));
    group.bench_function("contains", |b| {
        b.iter(|| {
            let needle = black_box("jazz");
            titles.iter().filter(|title| title.contains(needle)).count()
        });
    });
    group.bench_function("finder", |b| {
        b.iter(|| {
            let finder = Finder::new(black_box("jazz"));
            titles
                .iter()
                .filter(|title| finder.find(title.as_bytes()).is_some())
                .count()
        });
    });
    group.finish();
}

fn pricing(c: &mut Criterion) {
    let policies = default_policies();
    let request = PriceRequest {
        base: Money::from_cents(4_500),
        occupancy_bp: 8_000,
        sessions: 1,
    };
    let policy = DynamicPrice {
        max_surcharge_bp: 5_000,
    };
    let mut group = c.benchmark_group("pricing");
    // The same computation through a generic (static dispatch, inlinable)
    // and through the map of `Box<dyn PricingPolicy>` (a lookup and a
    // virtual call): chapter 05 in numbers.
    group.bench_function("static", |b| {
        b.iter(|| total(black_box(&policy), black_box(&request), black_box(4)));
    });
    group.bench_function("dynamic", |b| {
        b.iter(|| {
            calculate_total(
                &policies,
                black_box(ShowKind::Concert),
                black_box(&request),
                black_box(4),
            )
        });
    });
    group.finish();
}

criterion_group!(benches, query, search, substring, pricing);
criterion_main!(benches);
