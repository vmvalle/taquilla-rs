//! Reads a catalog JSON file and reports errors with context.
//!
//! ```text
//! cargo run -p taquilla-domain --example load_catalog -- data/seed.json
//! cargo run -p taquilla-domain --example load_catalog -- missing.json
//! cargo run -p taquilla-domain --example load_catalog -- crates/domain/examples/broken.json
//! ```
//!
//! A binary does not need to tell causes apart, only to report them well:
//! `anyhow::Result` accepts any error and `.context(...)` adds a layer of
//! explanation on top of the original cause.

use std::path::Path;

use anyhow::{Context, Result, bail};

fn load(path: &Path) -> Result<Vec<serde_json::Value>> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("could not read the catalog at {}", path.display()))?;
    let shows: Vec<serde_json::Value> = serde_json::from_str(&text)
        .with_context(|| format!("{} is not a valid catalog JSON", path.display()))?;
    if shows.is_empty() {
        bail!("the catalog at {} is empty", path.display());
    }
    Ok(shows)
}

fn main() -> Result<()> {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "data/seed.json".to_owned());
    let shows = load(Path::new(&path))?;
    for show in &shows {
        println!("{}", show["title"].as_str().unwrap_or("(untitled)"));
    }
    println!("{} shows loaded", shows.len());
    Ok(())
}
