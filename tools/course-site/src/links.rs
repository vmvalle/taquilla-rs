//! Links from the course to the source code.
//!
//! A *code link* is a Markdown inline link whose destination is a repository
//! file and whose title is a *needle*: a piece of text that identifies the
//! item in that file. `sync` finds the needle, works out where the item ends
//! and rewrites the `#Lstart-Lend` fragment, so the course never points at
//! stale lines after the code moves.
//!
//! The needle may end in ` @N` to select its N-th occurrence.

use std::fs;
use std::path::{Component, Path, PathBuf};

/// A located range of lines, 1-based and inclusive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineRange {
    pub start: usize,
    pub end: usize,
}

impl LineRange {
    pub fn fragment(self) -> String {
        if self.start == self.end {
            format!("L{}", self.start)
        } else {
            format!("L{}-L{}", self.start, self.end)
        }
    }

    /// Parses `L10-L20` or `L10`.
    pub fn parse(fragment: &str) -> Option<Self> {
        let rest = fragment.strip_prefix('L')?;
        let (start, end) = if let Some((a, b)) = rest.split_once("-L") {
            (a.parse().ok()?, b.parse().ok()?)
        } else {
            let n = rest.parse().ok()?;
            (n, n)
        };
        (start >= 1 && end >= start).then_some(Self { start, end })
    }
}

/// Splits a needle into its text and the occurrence it selects.
fn split_needle(title: &str) -> (&str, usize) {
    if let Some((text, n)) = title.rsplit_once(" @")
        && let Ok(n) = n.parse::<usize>()
        && n >= 1
    {
        return (text, n);
    }
    (title, 1)
}

/// Finds the item identified by `needle` in `source` and returns its line range,
/// including the comments and attributes right above it.
///
/// A title `first .. last` spans from the item of `first` to the end of the
/// first item of `last` found after it.
pub fn locate(source: &str, title: &str) -> Option<LineRange> {
    if let Some((first, last)) = title.split_once(" .. ") {
        let from = locate_one(source, first)?;
        let skipped: usize = source
            .split_inclusive('\n')
            .take(from.end)
            .map(str::len)
            .sum();
        let to = locate_one(&source[skipped..], last)?;
        return Some(LineRange {
            start: from.start,
            end: from.end + to.end,
        });
    }
    locate_one(source, title)
}

fn locate_one(source: &str, title: &str) -> Option<LineRange> {
    let (needle, nth) = split_needle(title);
    let lines: Vec<&str> = source.lines().collect();
    let idx = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| line.contains(needle))
        .nth(nth - 1)?
        .0;

    let mut start = idx;
    while start > 0 {
        let prev = lines[start - 1].trim_start();
        if prev.starts_with("//")
            || prev.starts_with("#[")
            || prev.starts_with("# ")
            || prev.starts_with("--")
        {
            start -= 1;
        } else if prev.starts_with(")]") {
            // End of an attribute split over several lines, such as a long
            // `#[derive(\n    A, B,\n)]`: include it up to its `#[` line.
            match (0..start - 1)
                .rev()
                .find(|&i| lines[i].trim_start().starts_with("#["))
            {
                Some(open) => start = open,
                None => break,
            }
        } else {
            break;
        }
    }

    let mut depth: i64 = 0;
    let mut opened = false;
    let mut end = idx;
    let mut lexer = Lexer::default();
    for (i, line) in lines.iter().enumerate().skip(idx) {
        if i > idx && !opened && line.trim().is_empty() {
            end = i - 1;
            break;
        }
        depth += lexer.bracket_delta(line);
        end = i;
        if depth > 0 {
            opened = true;
        }
        if opened && depth <= 0 {
            break;
        }
        let trimmed = line.trim_end();
        let comment = trimmed.trim_start().starts_with("//");
        if !opened && !comment && (trimmed.ends_with(';') || trimmed.ends_with(',')) {
            break;
        }
    }
    // Trim trailing blank lines.
    while end > idx && lines[end].trim().is_empty() {
        end -= 1;
    }
    Some(LineRange {
        start: start + 1,
        end: end + 1,
    })
}

/// Where the scanner is between lines: string literals, including raw
/// strings such as `r#"{ ... }"#`, can span several lines, and brackets
/// inside them do not count.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Lexer {
    #[default]
    Code,
    Str,
    /// Inside `r#..#"`, closed by `"` followed by that many `#`.
    RawStr(usize),
}

impl Lexer {
    /// Net count of opening minus closing brackets in `line`, ignoring string
    /// literals, char literals that are brackets, and `//` comments.
    fn bracket_delta(&mut self, line: &str) -> i64 {
        let bytes = line.as_bytes();
        let mut delta = 0;
        let mut i = 0;
        while i < bytes.len() {
            let b = bytes[i];
            match *self {
                Lexer::Str => match b {
                    b'\\' => i += 1,
                    b'"' => *self = Lexer::Code,
                    _ => {}
                },
                Lexer::RawStr(hashes) => {
                    if b == b'"'
                        && bytes[i + 1..].iter().take_while(|&&c| c == b'#').count() >= hashes
                    {
                        *self = Lexer::Code;
                        i += hashes;
                    }
                }
                Lexer::Code => match b {
                    b'r' if matches!(bytes.get(i + 1), Some(b'"' | b'#'))
                        && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric()) =>
                    {
                        let hashes = bytes[i + 1..].iter().take_while(|&&c| c == b'#').count();
                        if bytes.get(i + 1 + hashes) == Some(&b'"') {
                            *self = Lexer::RawStr(hashes);
                            i += 1 + hashes;
                        }
                    }
                    b'"' => *self = Lexer::Str,
                    b'/' if bytes.get(i + 1) == Some(&b'/') => break,
                    b'\'' if bytes.get(i + 2) == Some(&b'\'') => i += 2,
                    b'{' | b'(' | b'[' => delta += 1,
                    b'}' | b')' | b']' => delta -= 1,
                    _ => {}
                },
            }
            i += 1;
        }
        delta
    }
}

/// One inline link found in a Markdown document.
#[derive(Debug)]
pub struct RawLink {
    /// Byte range of the destination (path plus optional `#fragment`).
    pub dest_start: usize,
    pub dest_end: usize,
    pub title: Option<String>,
}

/// Scans Markdown for inline links `](dest "title")`, skipping fenced code.
pub fn scan(markdown: &str) -> Vec<RawLink> {
    let mut found = Vec::new();
    let mut offset = 0;
    let mut in_fence = false;
    for line in markdown.split_inclusive('\n') {
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
        }
        if !in_fence {
            scan_line(line, offset, &mut found);
        }
        offset += line.len();
    }
    found
}

fn scan_line(line: &str, offset: usize, found: &mut Vec<RawLink>) {
    let mut from = 0;
    while let Some(pos) = line[from..].find("](") {
        let dest_start = from + pos + 2;
        let rest = &line[dest_start..];
        let Some(close) = find_link_end(rest) else {
            from = dest_start;
            continue;
        };
        let inner = &rest[..close];
        let (dest, title) = match inner.find(" \"") {
            Some(q) if inner.ends_with('"') && inner.len() > q + 2 => {
                (&inner[..q], Some(inner[q + 2..inner.len() - 1].to_owned()))
            }
            _ => (inner, None),
        };
        found.push(RawLink {
            dest_start: offset + dest_start,
            dest_end: offset + dest_start + dest.len(),
            title,
        });
        from = dest_start + close;
    }
}

/// Finds the `)` that closes a link destination, honouring a quoted title.
fn find_link_end(rest: &str) -> Option<usize> {
    let mut in_title = false;
    for (i, c) in rest.char_indices() {
        match c {
            '"' => in_title = !in_title,
            ')' if !in_title => return Some(i),
            '\n' => return None,
            _ => {}
        }
    }
    None
}

/// Whether a destination is local (not a URL or an in-page anchor).
pub fn is_local(dest: &str) -> bool {
    !(dest.is_empty()
        || dest.starts_with('#')
        || dest.starts_with("http://")
        || dest.starts_with("https://")
        || dest.starts_with("mailto:"))
}

/// Resolves `dest` (relative to the Markdown file) to a path relative to `root`.
pub fn resolve(root: &Path, md_file: &Path, dest: &str) -> Option<PathBuf> {
    let path_part = dest.split('#').next().unwrap_or(dest);
    let base = md_file.parent()?;
    let joined = base.join(path_part);
    let mut normal = PathBuf::new();
    for component in joined.components() {
        match component {
            Component::ParentDir => {
                if !normal.pop() {
                    return None;
                }
            }
            Component::CurDir => {}
            other => normal.push(other),
        }
    }
    let root_norm: PathBuf = root
        .components()
        .filter(|c| *c != Component::CurDir)
        .collect();
    let rel = normal.strip_prefix(&root_norm).ok()?.to_path_buf();
    Some(rel)
}

/// Every Markdown file under `docs/`, sorted for deterministic output.
pub fn markdown_files(root: &Path) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    let mut stack = vec![root.join("docs")];
    while let Some(dir) = stack.pop() {
        let entries = fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        for entry in entries {
            let path = entry.map_err(|e| e.to_string())?.path();
            if path.is_dir() {
                // The original study plan is kept verbatim.
                if !path.ends_with("plan") {
                    stack.push(path);
                }
            } else if path.extension().is_some_and(|e| e == "md") {
                files.push(path);
            }
        }
    }
    files.sort();
    Ok(files)
}

/// Rewrites stale anchors (or reports them with `check`). Also fails on links
/// to files that do not exist and on needles that cannot be found.
pub fn sync(root: &Path, check: bool) -> Result<(), String> {
    let mut problems = Vec::new();
    let mut stale = 0usize;
    let mut total = 0usize;

    for md in markdown_files(root)? {
        let text = fs::read_to_string(&md).map_err(|e| format!("{}: {e}", md.display()))?;
        let mut edits: Vec<(usize, usize, String)> = Vec::new();

        for link in scan(&text) {
            let dest = &text[link.dest_start..link.dest_end];
            if !is_local(dest) {
                continue;
            }
            let Some(rel) = resolve(root, &md, dest) else {
                problems.push(format!(
                    "{}: link escapes the repository: {dest}",
                    md.display()
                ));
                continue;
            };
            let target = root.join(&rel);
            if !target.exists() {
                problems.push(format!("{}: broken link: {dest}", md.display()));
                continue;
            }
            let Some(title) = link.title.as_deref() else {
                continue;
            };
            if target.is_dir() || rel.extension().is_some_and(|e| e == "md") {
                continue;
            }
            total += 1;
            let source = fs::read_to_string(&target).map_err(|e| e.to_string())?;
            let Some(range) = locate(&source, title) else {
                problems.push(format!(
                    "{}: needle \"{title}\" not found in {}",
                    md.display(),
                    rel.display()
                ));
                continue;
            };
            let path_part = dest.split('#').next().unwrap_or(dest);
            let wanted = format!("{path_part}#{}", range.fragment());
            if wanted != dest {
                stale += 1;
                edits.push((link.dest_start, link.dest_end, wanted));
            }
        }

        if !check && !edits.is_empty() {
            let mut out = text.clone();
            for (start, end, replacement) in edits.into_iter().rev() {
                out.replace_range(start..end, &replacement);
            }
            fs::write(&md, out).map_err(|e| e.to_string())?;
        }
    }

    for problem in &problems {
        eprintln!("{problem}");
    }
    if check && stale > 0 {
        problems.push(format!(
            "{stale} code link(s) out of date: run `cargo run -p course-site -- sync`"
        ));
    }
    println!(
        "{total} code links checked, {stale} {}",
        if check { "stale" } else { "updated" }
    );
    if problems.is_empty() {
        Ok(())
    } else {
        Err(format!("{} problem(s) found", problems.len()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = "use std::fmt;

/// Money in cents.
#[derive(Debug)]
pub struct Money {
    cents: i64,
}

pub const ZERO: Money = Money { cents: 0 };

impl Money {
    pub fn cents(self) -> i64 {
        let s = \"}\";
        self.cents
    }
}
";

    #[test]
    fn locates_struct_with_docs_and_attributes() {
        assert_eq!(
            locate(SOURCE, "pub struct Money"),
            Some(LineRange { start: 3, end: 7 })
        );
    }

    #[test]
    fn locates_single_line_items() {
        assert_eq!(
            locate(SOURCE, "pub const ZERO"),
            Some(LineRange { start: 9, end: 9 })
        );
    }

    #[test]
    fn ignores_brackets_inside_strings() {
        assert_eq!(
            locate(SOURCE, "impl Money"),
            Some(LineRange { start: 11, end: 16 })
        );
    }

    #[test]
    fn spans_multi_line_raw_strings_and_attributes() {
        let src = "#[derive(\n    Debug,\n)]\n#[serde(transparent)]\npub struct M {\n    c: i64,\n}\n\n#[test]\nfn t() {\n    let j = r#\"{\n  \"a\": 1\n}\"#;\n    assert!(j.len() > 0);\n}\nfn after() {}\n";
        assert_eq!(
            locate(src, "pub struct M"),
            Some(LineRange { start: 1, end: 7 })
        );
        assert_eq!(locate(src, "fn t()"), Some(LineRange { start: 9, end: 15 }));
    }

    #[test]
    fn spans_between_two_needles_and_whole_doc_blocks() {
        let src = "//! Crate docs.\n//! use x;\n//! more\n\nmod a;\nmod b;\n\npub use a::A;\n";
        assert_eq!(
            locate(src, "//! Crate"),
            Some(LineRange { start: 1, end: 3 })
        );
        assert_eq!(
            locate(src, "mod a; .. pub use"),
            Some(LineRange { start: 5, end: 8 })
        );
    }

    #[test]
    fn selects_nth_occurrence() {
        assert_eq!(locate(SOURCE, "Money @3").map(|r| r.start), Some(9));
        assert_eq!(locate(SOURCE, "missing"), None);
    }

    #[test]
    fn scans_links_with_titles() {
        let md = "See [x](a.rs#L1 \"fn a\") and [y](https://e.com).\n```\n[z](no.rs)\n```\n";
        let links = scan(md);
        assert_eq!(links.len(), 2);
        assert_eq!(&md[links[0].dest_start..links[0].dest_end], "a.rs#L1");
        assert_eq!(links[0].title.as_deref(), Some("fn a"));
        assert_eq!(links[1].title, None);
    }

    #[test]
    fn parses_fragments() {
        assert_eq!(
            LineRange::parse("L3-L7"),
            Some(LineRange { start: 3, end: 7 })
        );
        assert_eq!(LineRange::parse("L9"), Some(LineRange { start: 9, end: 9 }));
        assert_eq!(LineRange::parse("intro"), None);
    }

    #[test]
    fn resolves_relative_paths() {
        let root = Path::new(".");
        let md = Path::new("./docs/curso/01.md");
        assert_eq!(
            resolve(root, md, "../../crates/domain/src/lib.rs#L1"),
            Some(PathBuf::from("crates/domain/src/lib.rs"))
        );
        assert_eq!(resolve(root, md, "../../../etc/passwd"), None);
    }
}
