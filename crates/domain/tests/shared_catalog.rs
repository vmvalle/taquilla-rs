//! Many threads reading the catalog while another one publishes shows.

use std::sync::{Arc, RwLock};
use std::thread;

use taquilla_domain::catalog::{Catalog, Filter, SharedCatalog};
use taquilla_domain::show::{Show, ShowKind};
use taquilla_domain::{ShowId, ShowRepository};
use uuid::Uuid;

const SEED: &str = include_str!("../../../data/seed.json");
const READERS: usize = 8;
const NEW_SHOWS: u128 = 50;

fn new_show(n: u128) -> Show {
    Show {
        id: ShowId::from(Uuid::from_u128(1_000 + n)),
        title: format!("Sesión golfa {n}"),
        kind: ShowKind::Cinema,
        city: "Madrid".into(),
        venue: "Cine Doré".into(),
        description: None,
        sessions: Vec::new(),
    }
}

#[test]
fn eight_readers_and_one_writer_with_arc() {
    let shared: SharedCatalog = Catalog::from_json(SEED).unwrap().into_shared();

    let writer = {
        let catalog = Arc::clone(&shared);
        thread::spawn(move || {
            for n in 0..NEW_SHOWS {
                // The write guard lives only inside this statement: the lock
                // is held for one insert, never for the whole loop.
                assert!(catalog.write().expect("lock poisoned").insert(new_show(n)));
                thread::yield_now();
            }
        })
    };

    let readers: Vec<_> = (0..READERS)
        .map(|_| {
            let catalog = Arc::clone(&shared);
            thread::spawn(move || {
                let filter = Filter {
                    kind: Some(ShowKind::Cinema),
                    ..Filter::default()
                };
                let mut last_seen = 0;
                for _ in 0..200 {
                    let guard = catalog.read().expect("lock poisoned");
                    let cinemas = guard.search(&filter).count();
                    // A reader never sees the catalog shrink or half-updated.
                    assert!(cinemas >= last_seen);
                    assert_eq!(guard.shows().len(), 8 + cinemas);
                    last_seen = cinemas;
                }
                last_seen
            })
        })
        .collect();

    writer.join().expect("writer panicked");
    for reader in readers {
        let seen = reader.join().expect("reader panicked");
        assert!((4..=4 + NEW_SHOWS as usize).contains(&seen));
    }
    assert_eq!(shared.read().unwrap().len(), 12 + NEW_SHOWS as usize);
    assert_eq!(
        Arc::strong_count(&shared),
        1,
        "every thread dropped its clone"
    );
}

#[test]
fn scoped_threads_borrow_without_arc() {
    // `thread::scope` guarantees every thread ends before the scope does,
    // so the threads may borrow `catalog` from this stack frame: no `Arc`.
    let catalog = RwLock::new(Catalog::from_json(SEED).unwrap());
    let found: usize = thread::scope(|scope| {
        let handles: Vec<_> = ["madrid", "barcelona", "sevilla"]
            .into_iter()
            .map(|city| {
                let catalog = &catalog;
                scope.spawn(move || {
                    let filter = Filter {
                        city: Some(city.to_owned()),
                        ..Filter::default()
                    };
                    catalog.read().unwrap().search(&filter).count()
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).sum()
    });
    assert_eq!(found, 12);
}
