//! Markdown to HTML with the course's interactive extensions:
//!
//! * fenced ```` ```quiz ```` blocks become self-graded quizzes;
//! * fenced ```` ```compare ```` blocks show Java and Rust side by side;
//! * fenced ```` ```mermaid ```` blocks become diagrams;
//! * ```` ```rust,run ```` and ```` ```rust,compile_fail ```` can be sent to
//!   the Rust Playground from the page;
//! * links to source files point at GitHub and can be expanded in place;
//! * task-list items become self-assessment checkboxes saved in the browser.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use pulldown_cmark::{BlockQuoteKind, CodeBlockKind, CowStr, Event, Options, Parser, Tag, TagEnd};

use crate::html::{escape, escape_into, json_string, slugify};
use crate::links::{LineRange, is_local, resolve};

/// Settings shared by every page.
#[derive(Debug)]
pub struct Context<'a> {
    pub root: &'a Path,
    pub repo: &'a str,
    pub rev: &'a str,
    /// Directory (relative to the root) whose Markdown files become pages.
    pub pages_dir: &'a Path,
    /// The operations guides, published as `guia-*.html`.
    pub guides_dir: &'a Path,
}

/// One entry of the table of contents.
#[derive(Debug, Clone)]
pub struct TocEntry {
    pub level: u8,
    pub id: String,
    pub text: String,
}

/// A section of plain text, used by the client-side search.
#[derive(Debug, Default, Clone)]
pub struct SearchSection {
    pub id: String,
    pub heading: String,
    pub text: String,
}

/// The rendered page.
#[derive(Debug, Default)]
pub struct Rendered {
    pub title: String,
    pub body: String,
    pub toc: Vec<TocEntry>,
    pub sections: Vec<SearchSection>,
    /// JSON array with the code snippets referenced by code links.
    pub snippets_json: String,
    pub quiz_count: usize,
    pub check_count: usize,
}

fn options() -> Options {
    Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_GFM
}

/// Renders a Markdown fragment that should not produce a block wrapper.
fn inline(markdown: &str) -> String {
    let mut out = String::new();
    pulldown_cmark::html::push_html(&mut out, Parser::new_ext(markdown, options()));
    let trimmed = out.trim();
    trimmed
        .strip_prefix("<p>")
        .and_then(|s| s.strip_suffix("</p>"))
        .unwrap_or(trimmed)
        .to_owned()
}

/// Maps a file extension to a highlight.js language name.
fn language_for(path: &Path) -> &'static str {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    if name.starts_with("Dockerfile") {
        return "dockerfile";
    }
    match path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
    {
        "rs" => "rust",
        "toml" => "ini",
        "sql" => "sql",
        "proto" => "protobuf",
        "yml" | "yaml" => "yaml",
        "json" => "json",
        "sh" => "bash",
        "js" => "javascript",
        "html" => "xml",
        "css" => "css",
        "java" => "java",
        _ => "plaintext",
    }
}

/// Renders a Markdown file into a page.
pub fn render(ctx: &Context<'_>, md_path: &Path, markdown: &str, page_key: &str) -> Rendered {
    let events: Vec<Event<'_>> = Parser::new_ext(markdown, options()).collect();
    let mut page = Rendered::default();
    let mut snippets = String::from("[");
    let mut snippet_count = 0usize;
    let mut section = SearchSection::default();
    let body = SubRenderer {
        ctx,
        md_path,
        page_key,
        page: &mut page,
        snippets: &mut snippets,
        snippet_count: &mut snippet_count,
        section: &mut section,
    }
    .run(&events);
    flush_section(&mut page.sections, &mut section);
    snippets.push(']');
    page.snippets_json = snippets;
    page.body = body;
    page
}

struct SubRenderer<'c, 'p> {
    ctx: &'c Context<'c>,
    md_path: &'c Path,
    page_key: &'c str,
    page: &'p mut Rendered,
    snippets: &'p mut String,
    snippet_count: &'p mut usize,
    section: &'p mut SearchSection,
}

impl SubRenderer<'_, '_> {
    /// Transforms the events (recursively for callouts) and renders them.
    fn run(&mut self, events: &[Event<'_>]) -> String {
        let mut out: Vec<Event<'_>> = Vec::with_capacity(events.len());
        let mut link_stack: Vec<Option<usize>> = Vec::new();
        let mut i = 0;
        while i < events.len() {
            i = match &events[i] {
                Event::Start(Tag::Heading { .. }) => self.heading(events, i, &mut out),
                Event::Start(Tag::CodeBlock(_)) => self.code_block(events, i, &mut out),
                Event::Start(Tag::BlockQuote(Some(kind))) => {
                    self.callout(*kind, events, i, &mut out)
                }
                Event::Start(Tag::Link {
                    link_type,
                    dest_url,
                    title,
                    id,
                }) => {
                    let (href, snippet) = rewrite_link(
                        self.ctx,
                        self.md_path,
                        dest_url,
                        self.snippets,
                        self.snippet_count,
                    );
                    link_stack.push(snippet);
                    if snippet.is_some() {
                        let mut a = String::from("<a class=\"codelink\" href=\"");
                        escape_into(&mut a, &href);
                        a.push_str("\" target=\"_blank\" rel=\"noopener\">");
                        out.push(Event::Html(CowStr::from(a)));
                    } else {
                        let keep_title = href == dest_url.as_ref();
                        out.push(Event::Start(Tag::Link {
                            link_type: *link_type,
                            dest_url: CowStr::from(href),
                            title: if keep_title {
                                title.clone()
                            } else {
                                CowStr::from("")
                            },
                            id: id.clone(),
                        }));
                    }
                    i + 1
                }
                Event::End(TagEnd::Link) => {
                    match link_stack.pop().flatten() {
                        Some(n) => out.push(Event::Html(CowStr::from(format!(
                            "</a><button type=\"button\" class=\"peek\" data-snip=\"{n}\" \
                             title=\"Ver el código aquí\" aria-label=\"Ver el código aquí\">⌄</button>"
                        )))),
                        None => out.push(Event::End(TagEnd::Link)),
                    }
                    i + 1
                }
                Event::TaskListMarker(_) => {
                    self.page.check_count += 1;
                    out.push(Event::Html(CowStr::from(format!(
                        "<input type=\"checkbox\" class=\"selfcheck\" data-key=\"{}:{}\"> ",
                        self.page_key, self.page.check_count
                    ))));
                    i + 1
                }
                Event::Text(t) | Event::Code(t) => {
                    self.section.text.push_str(t);
                    self.section.text.push(' ');
                    out.push(events[i].clone());
                    i + 1
                }
                other => {
                    out.push(other.clone());
                    i + 1
                }
            };
        }
        let mut html = String::new();
        pulldown_cmark::html::push_html(&mut html, out.into_iter());
        html
    }

    /// Adds an id and an anchor to a heading; feeds the TOC and the search.
    fn heading<'e>(&mut self, events: &[Event<'e>], i: usize, out: &mut Vec<Event<'e>>) -> usize {
        let Event::Start(Tag::Heading {
            level,
            classes,
            attrs,
            ..
        }) = &events[i]
        else {
            return i + 1;
        };
        let mut j = i + 1;
        let mut text = String::new();
        while !matches!(events[j], Event::End(TagEnd::Heading(_))) {
            if let Event::Text(t) | Event::Code(t) = &events[j] {
                text.push_str(t);
            }
            j += 1;
        }
        let id = slugify(&text);
        let lvl = *level as u8;
        if lvl == 1 && self.page.title.is_empty() {
            self.page.title.clone_from(&text);
        }
        if lvl == 2 || lvl == 3 {
            self.page.toc.push(TocEntry {
                level: lvl,
                id: id.clone(),
                text: text.clone(),
            });
        }
        if lvl <= 2 {
            flush_section(&mut self.page.sections, self.section);
            self.section.id.clone_from(&id);
            self.section.heading = text;
        }
        out.push(Event::Start(Tag::Heading {
            level: *level,
            id: Some(CowStr::from(id.clone())),
            classes: classes.clone(),
            attrs: attrs.clone(),
        }));
        out.extend(events[i + 1..j].iter().cloned());
        if lvl >= 2 {
            out.push(Event::Html(CowStr::from(format!(
                "<a class=\"anchor\" href=\"#{id}\" aria-label=\"Enlace a esta sección\">#</a>"
            ))));
        }
        out.push(events[j].clone());
        j + 1
    }

    /// Fenced blocks: quizzes, comparisons, diagrams and plain code.
    fn code_block<'e>(
        &mut self,
        events: &[Event<'e>],
        i: usize,
        out: &mut Vec<Event<'e>>,
    ) -> usize {
        let info = match &events[i] {
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info))) => info.to_string(),
            _ => String::new(),
        };
        let mut j = i + 1;
        let mut code = String::new();
        while !matches!(events[j], Event::End(TagEnd::CodeBlock)) {
            if let Event::Text(t) = &events[j] {
                code.push_str(t);
            }
            j += 1;
        }
        let html = match info.split(',').next().unwrap_or_default().trim() {
            "quiz" => {
                self.page.quiz_count += 1;
                render_quiz(&code, self.page_key, self.page.quiz_count)
            }
            "compare" => render_compare(&code),
            "mermaid" => format!("<pre class=\"mermaid\">{}</pre>\n", escape(&code)),
            _ => render_code(&info, &code),
        };
        self.section.text.push_str(&code);
        self.section.text.push(' ');
        out.push(Event::Html(CowStr::from(html)));
        j + 1
    }

    /// GitHub alerts (`> [!NOTE]`...) become styled callouts.
    fn callout<'e>(
        &mut self,
        kind: BlockQuoteKind,
        events: &[Event<'e>],
        i: usize,
        out: &mut Vec<Event<'e>>,
    ) -> usize {
        let (class, label) = callout_label(kind);
        let mut depth = 0;
        let mut j = i + 1;
        loop {
            match &events[j] {
                Event::Start(Tag::BlockQuote(_)) => depth += 1,
                Event::End(TagEnd::BlockQuote(_)) if depth == 0 => break,
                Event::End(TagEnd::BlockQuote(_)) => depth -= 1,
                _ => {}
            }
            j += 1;
        }
        let inner = self.run(&events[i + 1..j]);
        out.push(Event::Html(CowStr::from(format!(
            "<div class=\"callout callout-{class}\"><div class=\"callout-title\">{label}</div>\n{inner}</div>\n"
        ))));
        j + 1
    }
}

fn callout_label(kind: BlockQuoteKind) -> (&'static str, &'static str) {
    match kind {
        BlockQuoteKind::Note => ("note", "Nota"),
        BlockQuoteKind::Tip => ("tip", "Consejo"),
        BlockQuoteKind::Important => ("important", "Sin equivalente en Java"),
        BlockQuoteKind::Warning => ("warning", "Cuidado"),
        BlockQuoteKind::Caution => ("caution", "Trampa habitual"),
    }
}

fn flush_section(sections: &mut Vec<SearchSection>, section: &mut SearchSection) {
    if !section.text.trim().is_empty() || !section.heading.is_empty() {
        let mut text: String = section
            .text
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if text.len() > 4000 {
            let mut cut = 4000;
            while !text.is_char_boundary(cut) {
                cut -= 1;
            }
            text.truncate(cut);
        }
        sections.push(SearchSection {
            id: std::mem::take(&mut section.id),
            heading: std::mem::take(&mut section.heading),
            text,
        });
    }
    section.text.clear();
}

/// Name of the page generated for a guide: `docs/guia/01-x.md` becomes
/// `guia-01-x.html`, and its `README.md`, `guia.html`.
pub fn guide_file(stem: &str) -> String {
    if stem == "README" {
        "guia".to_owned()
    } else {
        format!("guia-{stem}")
    }
}

/// The id this site gives to a heading, from the fragment GitHub uses for
/// it. GitHub keeps accents, underscores and doubled hyphens
/// (`#métricas--aforo`); [`slugify`] folds them (`metricas-aforo`). Applying
/// it to the fragment lets one Markdown link work in both places.
fn heading_anchor(fragment: &str) -> String {
    slugify(fragment)
}

/// Rewrites a link destination for the website. Returns the new URL and, for
/// code links with a line range, the index of the embedded snippet.
fn rewrite_link(
    ctx: &Context<'_>,
    md_path: &Path,
    dest: &str,
    snippets: &mut String,
    snippet_count: &mut usize,
) -> (String, Option<usize>) {
    // A heading of the same page.
    if let Some(heading) = dest.strip_prefix('#') {
        return (format!("#{}", heading_anchor(heading)), None);
    }
    if !is_local(dest) {
        return (dest.to_owned(), None);
    }
    let Some(rel) = resolve(ctx.root, md_path, dest) else {
        return (dest.to_owned(), None);
    };
    let fragment = dest.split_once('#').map(|(_, f)| f);
    let rel_str = rel.to_string_lossy().replace('\\', "/");

    // Pages of the course and the guides link to each other inside the website.
    if rel.extension().is_some_and(|e| e == "md") {
        let stem = rel.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
        let file = if rel.parent() == Some(ctx.pages_dir) {
            Some(if stem == "README" {
                "index".to_owned()
            } else {
                stem.to_owned()
            })
        } else if rel.parent() == Some(ctx.guides_dir) {
            Some(guide_file(stem))
        } else {
            None
        };
        if let Some(file) = file {
            return match fragment {
                Some(f) => (format!("{file}.html#{}", heading_anchor(f)), None),
                None => (format!("{file}.html"), None),
            };
        }
    }

    let full = ctx.root.join(&rel);
    if full.is_dir() {
        return (format!("{}/tree/{}/{rel_str}", ctx.repo, ctx.rev), None);
    }
    let mut url = format!("{}/blob/{}/{rel_str}", ctx.repo, ctx.rev);
    let range = fragment.and_then(LineRange::parse);
    if let Some(f) = fragment {
        let _ = write!(url, "#{f}");
    }
    let Some(range) = range else {
        return (url, None);
    };
    let Ok(source) = fs::read_to_string(&full) else {
        return (url, None);
    };
    let code: Vec<&str> = source
        .lines()
        .skip(range.start - 1)
        .take(range.end - range.start + 1)
        .collect();

    if *snippet_count > 0 {
        snippets.push(',');
    }
    snippets.push_str("{\"path\":");
    json_string(snippets, &rel_str);
    let _ = write!(
        snippets,
        ",\"start\":{},\"end\":{},\"lang\":",
        range.start, range.end
    );
    json_string(snippets, language_for(&rel));
    snippets.push_str(",\"url\":");
    json_string(snippets, &url);
    snippets.push_str(",\"code\":");
    json_string(snippets, &code.join("\n"));
    snippets.push('}');
    let index = *snippet_count;
    *snippet_count += 1;
    (url, Some(index))
}

/// A fenced code block. Flags after the language: `run`, `compile_fail`,
/// `ignore`, and `title=...`.
fn render_code(info: &str, code: &str) -> String {
    let mut parts = info.split(',').map(str::trim);
    let lang = parts
        .next()
        .filter(|l| !l.is_empty())
        .unwrap_or("plaintext");
    let mut mode = "";
    let mut title = String::new();
    for flag in parts {
        match flag {
            "run" => mode = "run",
            "compile_fail" => mode = "compile_fail",
            f if f.starts_with("title=") => f["title=".len()..].clone_into(&mut title),
            _ => {}
        }
    }
    let hl = match lang {
        "toml" => "ini",
        "proto" => "protobuf",
        "sh" | "shell" | "console" => "bash",
        "text" | "txt" => "plaintext",
        other => other,
    };
    let mut html = String::with_capacity(code.len() + 200);
    let _ = write!(
        html,
        "<div class=\"code-block\" data-lang=\"{}\"",
        escape(lang)
    );
    if !mode.is_empty() {
        let _ = write!(html, " data-mode=\"{mode}\"");
    }
    html.push('>');
    if !title.is_empty() {
        let _ = write!(html, "<div class=\"code-title\">{}</div>", escape(&title));
    }
    let _ = write!(html, "<pre><code class=\"language-{}\">", escape(hl));
    escape_into(&mut html, code.trim_end_matches('\n'));
    html.push_str("</code></pre></div>\n");
    html
}

/// ```text
/// --- java
/// ...code...
/// --- rust
/// ...code...
/// ```
fn render_compare(code: &str) -> String {
    let mut panes: Vec<(String, String)> = Vec::new();
    for line in code.lines() {
        if let Some(label) = line.strip_prefix("--- ") {
            panes.push((label.trim().to_owned(), String::new()));
        } else if let Some((_, body)) = panes.last_mut() {
            body.push_str(line);
            body.push('\n');
        }
    }
    let mut html = String::from("<div class=\"compare\">");
    for (label, body) in &panes {
        let lang = label.to_lowercase();
        let display = match lang.as_str() {
            "java" => "Java",
            "rust" => "Rust",
            _ => label.as_str(),
        };
        let _ = write!(
            html,
            "<div class=\"pane pane-{lang}\"><div class=\"pane-label\">{}</div><pre><code class=\"language-{}\">",
            escape(display),
            escape(&lang)
        );
        escape_into(&mut html, body.trim_end());
        html.push_str("</code></pre></div>");
    }
    html.push_str("</div>\n");
    html
}

/// ```text
/// ? Question text (Markdown allowed)
/// - [ ] wrong option
/// - [x] right option
/// > explanation shown after answering
/// ```
fn render_quiz(code: &str, page_key: &str, number: usize) -> String {
    struct Question {
        text: String,
        options: Vec<(bool, String)>,
        explanation: String,
    }
    let mut questions: Vec<Question> = Vec::new();
    for line in code.lines() {
        let line = line.trim_end();
        if let Some(q) = line.strip_prefix("? ") {
            questions.push(Question {
                text: q.to_owned(),
                options: Vec::new(),
                explanation: String::new(),
            });
        } else if let Some(q) = questions.last_mut() {
            if let Some(o) = line
                .strip_prefix("- [x] ")
                .or_else(|| line.strip_prefix("- [X] "))
            {
                q.options.push((true, o.to_owned()));
            } else if let Some(o) = line.strip_prefix("- [ ] ") {
                q.options.push((false, o.to_owned()));
            } else if let Some(e) = line.strip_prefix("> ") {
                q.explanation.push_str(e);
                q.explanation.push(' ');
            } else if !line.is_empty() && q.options.is_empty() {
                q.text.push(' ');
                q.text.push_str(line);
            }
        }
    }

    let mut html = format!(
        "<div class=\"quiz\" data-key=\"{page_key}:quiz{number}\"><div class=\"quiz-head\">Comprueba lo que sabes</div>"
    );
    for (qi, q) in questions.iter().enumerate() {
        let multi = q.options.iter().filter(|(ok, _)| *ok).count() > 1;
        let _ = write!(
            html,
            "<fieldset class=\"question\" data-multi=\"{multi}\"><legend>{}. {}</legend>",
            qi + 1,
            inline(&q.text)
        );
        if multi {
            html.push_str("<p class=\"hint\">Hay varias respuestas correctas.</p>");
        }
        for (oi, (ok, text)) in q.options.iter().enumerate() {
            let _ = write!(
                html,
                "<label class=\"option\" data-ok=\"{ok}\"><input type=\"{}\" name=\"{page_key}-q{number}-{qi}\" value=\"{oi}\"> <span>{}</span></label>",
                if multi { "checkbox" } else { "radio" },
                inline(text)
            );
        }
        let _ = write!(
            html,
            "<button type=\"button\" class=\"check\">Comprobar</button><div class=\"explanation\" hidden>{}</div></fieldset>",
            inline(q.explanation.trim())
        );
    }
    html.push_str("<div class=\"quiz-score\" aria-live=\"polite\"></div></div>\n");
    html
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quiz_marks_right_answers() {
        let html = render_quiz("? ¿Uno?\n- [ ] no\n- [x] sí\n> porque sí\n", "p", 1);
        assert!(html.contains("data-ok=\"true\""));
        assert!(html.contains("porque sí"));
        assert!(html.contains("type=\"radio\""));
    }

    #[test]
    fn compare_renders_both_panes() {
        let html = render_compare("--- java\nint a = 1;\n--- rust\nlet a = 1;\n");
        assert!(html.contains("pane-java") && html.contains("pane-rust"));
        assert!(html.contains("let a = 1;"));
    }

    #[test]
    fn links_between_course_and_guides_stay_inside_the_site() {
        let ctx = Context {
            root: Path::new("."),
            repo: "https://example.com/repo",
            rev: "abc",
            pages_dir: Path::new("docs/curso"),
            guides_dir: Path::new("docs/guia"),
        };
        let rewrite = |from: &str, dest: &str| {
            rewrite_link(&ctx, Path::new(from), dest, &mut String::new(), &mut 0).0
        };
        let chapter = "./docs/curso/16-x.md";
        let guide = "./docs/guia/05-y.md";
        assert_eq!(rewrite(chapter, "../guia/05-y.md"), "guia-05-y.html");
        assert_eq!(rewrite(chapter, "../guia/README.md"), "guia.html");
        assert_eq!(rewrite(guide, "../curso/16-x.md"), "16-x.html");
        assert_eq!(rewrite(guide, "../curso/README.md"), "index.html");
        assert_eq!(rewrite(guide, "01-z.md"), "guia-01-z.html");
        // Fragments written the way GitHub slugs headings.
        assert_eq!(
            rewrite(guide, "04-w.md#b-apertura-de-venta-aceptadas--aforo"),
            "guia-04-w.html#b-apertura-de-venta-aceptadas-aforo"
        );
        assert_eq!(
            rewrite(guide, "#métricas-con-prometheus"),
            "#metricas-con-prometheus"
        );
        assert_eq!(
            rewrite(guide, "#por-su-correlation_id"),
            "#por-su-correlation-id"
        );
    }

    #[test]
    fn code_blocks_carry_their_mode() {
        let html = render_code("rust,compile_fail", "fn main() { let x; }");
        assert!(html.contains("data-mode=\"compile_fail\""));
        assert!(html.contains("language-rust"));
    }
}
