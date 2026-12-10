//! `course-site`: tooling for the Taquilla course.
//!
//! * `course-site sync [--check]` recomputes the `#Lstart-Lend` anchors of every
//!   Markdown link that points at source code and carries a *needle* title,
//!   e.g. `[Money](../../crates/domain/src/money.rs#L10-L20 "pub struct Money")`.
//!   With `--check` nothing is written and the process fails if any anchor is
//!   stale, which is what CI runs.
//! * `course-site build [--out DIR] [--repo URL] [--rev REV]` renders
//!   `docs/curso/*.md` (the course) and `docs/guia/*.md` (the operations
//!   guides) into a static, interactive website.

mod html;
mod links;
mod render;
mod site;

use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "usage:
  course-site sync [--check] [--root DIR]
  course-site build [--root DIR] [--out DIR] [--repo URL] [--rev REV]";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(command) = args.first() else {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    };

    let flag = |name: &str| args.iter().any(|a| a == name);
    let value = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let root = PathBuf::from(value("--root").unwrap_or_else(|| ".".to_owned()));

    let result = match command.as_str() {
        "sync" => links::sync(&root, flag("--check")),
        "build" => {
            let options = site::BuildOptions {
                out: root.join(value("--out").unwrap_or_else(|| "site-dist".to_owned())),
                repo: value("--repo")
                    .unwrap_or_else(|| "https://github.com/vmvalle/taquilla-rs".to_owned()),
                rev: value("--rev").unwrap_or_else(|| "develop".to_owned()),
                root,
            };
            site::build(&options)
        }
        _ => Err(format!("unknown command `{command}`\n{USAGE}")),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}
