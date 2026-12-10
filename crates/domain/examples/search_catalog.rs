//! Loads `data/seed.json` into a typed [`Catalog`] and searches it.
//!
//! ```text
//! cargo run -p taquilla-domain --example search_catalog
//! cargo run -p taquilla-domain --example search_catalog -- kind=concert city=madrid
//! cargo run -p taquilla-domain --example search_catalog -- text=noche page=0 size=1
//! ```

use anyhow::{Context, Result, bail};
use chrono::{TimeZone, Utc};
use taquilla_domain::catalog::{Catalog, Filter, page};
use taquilla_domain::show::ShowKind;

/// Turns `key=value` arguments into a filter and page settings.
fn parse_args(args: impl Iterator<Item = String>) -> Result<(Filter, usize, usize)> {
    let mut filter = Filter::default();
    let (mut number, mut size) = (0, 20);
    for arg in args {
        let Some((key, value)) = arg.split_once('=') else {
            bail!("expected key=value, got {arg:?}");
        };
        match key {
            // Reuse serde to parse the kind: `"concert"` -> `ShowKind::Concert`.
            "kind" => {
                filter.kind = Some(
                    serde_json::from_value::<ShowKind>(value.into())
                        .with_context(|| format!("unknown kind {value:?}"))?,
                );
            }
            "city" => filter.city = Some(value.to_owned()),
            "text" => filter.text = Some(value.to_owned()),
            "page" => number = value.parse().context("page must be a number")?,
            "size" => size = value.parse().context("size must be a number")?,
            _ => bail!("unknown option {key:?} (use kind, city, text, page, size)"),
        }
    }
    Ok((filter, number, size))
}

fn main() -> Result<()> {
    let json = std::fs::read_to_string("data/seed.json").context("run it from the repo root")?;
    let catalog = Catalog::from_json(&json).context("data/seed.json is not a valid catalog")?;
    let (filter, number, size) = parse_args(std::env::args().skip(1))?;

    let found: Vec<_> = catalog.search(&filter).collect();
    println!(
        "{} of {} shows match {filter:?}",
        found.len(),
        catalog.len()
    );
    for show in page(&found, number, size) {
        println!(
            "  {:<24} {:<8} {:<10} {} session(s)",
            show.title,
            format!("{:?}", show.kind),
            show.city,
            show.sessions.len()
        );
    }

    let now = Utc
        .with_ymd_and_hms(2027, 3, 1, 0, 0, 0)
        .single()
        .context("valid date")?;
    println!("\nNext sessions after {now}:");
    for (show, session) in catalog.upcoming(now, 3) {
        println!(
            "  {}  {}",
            session.starts_at.format("%Y-%m-%d %H:%M"),
            show.title
        );
    }
    println!("\nTotal places on sale: {}", catalog.total_places());
    Ok(())
}
