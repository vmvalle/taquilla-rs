//! Builds the static website from `docs/curso`.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use crate::html::{escape, json_string};
use crate::render::{Context, Rendered, guide_file, render};

const STYLE: &str = include_str!("../assets/style.css");
const SCRIPT: &str = include_str!("../assets/app.js");
const FAVICON: &str = include_str!("../assets/favicon.svg");
/// highlight.js 11.11.1 (BSD-3-Clause) with Rust, Protobuf and Dockerfile,
/// vendored so the site works without third-party CDNs.
const VENDOR: [(&str, &str); 4] = [
    (
        "highlight.min.js",
        include_str!("../assets/vendor/highlight.min.js"),
    ),
    (
        "hljs-light.css",
        include_str!("../assets/vendor/hljs-light.css"),
    ),
    (
        "hljs-dark.css",
        include_str!("../assets/vendor/hljs-dark.css"),
    ),
    (
        "HIGHLIGHTJS-LICENSE",
        include_str!("../assets/vendor/HIGHLIGHTJS-LICENSE"),
    ),
];

/// Command-line options of `course-site build`.
#[derive(Debug)]
pub struct BuildOptions {
    pub root: PathBuf,
    pub out: PathBuf,
    pub repo: String,
    pub rev: String,
}

/// Metadata read from a `<!-- course: key="value" ... -->` comment.
#[derive(Debug, Default)]
struct Meta {
    phase: String,
    summary: String,
    hours: String,
}

fn read_meta(markdown: &str) -> Meta {
    let mut meta = Meta::default();
    let Some(start) = markdown.find("<!-- course:") else {
        return meta;
    };
    let Some(len) = markdown[start..].find("-->") else {
        return meta;
    };
    let mut rest = &markdown[start + "<!-- course:".len()..start + len];
    while let Some(eq) = rest.find("=\"") {
        let key = rest[..eq].trim();
        let after = &rest[eq + 2..];
        let Some(close) = after.find('"') else { break };
        let value = after[..close].to_owned();
        match key {
            "phase" => meta.phase = value,
            "summary" => meta.summary = value,
            "hours" => meta.hours = value,
            _ => {}
        }
        rest = &after[close + 1..];
    }
    meta
}

#[derive(Debug)]
struct Page {
    key: String,
    file: String,
    kind: Kind,
    meta: Meta,
    rendered: Rendered,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Home,
    Chapter,
    /// Operations guides, from `docs/guia`.
    Guide,
    Appendix,
}

/// Renders every page and writes the site to `options.out`.
pub fn build(options: &BuildOptions) -> Result<(), String> {
    let pages_dir = Path::new("docs/curso");
    let guides_dir = Path::new("docs/guia");
    let ctx = Context {
        root: &options.root,
        repo: &options.repo,
        rev: &options.rev,
        pages_dir,
        guides_dir,
    };
    let mut pages = Vec::new();
    for dir in [pages_dir, guides_dir] {
        let source_dir = options.root.join(dir);
        let mut files: Vec<PathBuf> = fs::read_dir(&source_dir)
            .map_err(|e| format!("{}: {e}", source_dir.display()))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|e| e == "md"))
            .collect();
        files.sort();
        for path in &files {
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_owned();
            let markdown =
                fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
            let (kind, file) = if dir == guides_dir {
                (Kind::Guide, guide_file(&stem))
            } else if stem == "README" {
                (Kind::Home, "index".to_owned())
            } else if stem.as_bytes().first().is_some_and(u8::is_ascii_digit) {
                (Kind::Chapter, stem.clone())
            } else {
                (Kind::Appendix, stem.clone())
            };
            let md_path = options
                .root
                .join(dir)
                .join(path.file_name().unwrap_or_default());
            let rendered = render(&ctx, &md_path, &markdown, &file);
            pages.push(Page {
                key: file.clone(),
                file,
                kind,
                meta: read_meta(&markdown),
                rendered,
            });
        }
    }

    fs::create_dir_all(options.out.join("assets")).map_err(|e| e.to_string())?;
    fs::write(options.out.join("assets/style.css"), STYLE).map_err(|e| e.to_string())?;
    fs::write(options.out.join("assets/app.js"), SCRIPT).map_err(|e| e.to_string())?;
    fs::write(options.out.join("assets/favicon.svg"), FAVICON).map_err(|e| e.to_string())?;
    for (name, content) in VENDOR {
        fs::write(options.out.join("assets").join(name), content).map_err(|e| e.to_string())?;
    }
    fs::write(options.out.join(".nojekyll"), "").map_err(|e| e.to_string())?;

    // Home first, then chapters in order, then guides, then appendices.
    pages.sort_by(|a, b| (a.kind as u8, &a.file).cmp(&(b.kind as u8, &b.file)));
    let course_json = course_json(&pages);
    for (index, page) in pages.iter().enumerate() {
        let html = page_html(options, &pages, index, &course_json);
        fs::write(options.out.join(format!("{}.html", page.file)), html)
            .map_err(|e| e.to_string())?;
    }
    fs::write(options.out.join("search-index.json"), search_json(&pages))
        .map_err(|e| e.to_string())?;
    println!("{} pages written to {}", pages.len(), options.out.display());
    Ok(())
}

/// Short title for navigation: drops the "NN · " prefix.
fn short_title(title: &str) -> &str {
    title.split_once(" · ").map_or(title, |(_, t)| t)
}

fn number(page: &Page) -> &str {
    page.file.split('-').next().unwrap_or_default()
}

fn course_json(pages: &[Page]) -> String {
    let mut out = String::from("[");
    for (i, p) in pages.iter().filter(|p| p.kind == Kind::Chapter).enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str("{\"key\":");
        json_string(&mut out, &p.key);
        out.push_str(",\"title\":");
        json_string(&mut out, short_title(&p.rendered.title));
        let _ = write!(
            out,
            ",\"checks\":{},\"quizzes\":{}}}",
            p.rendered.check_count, p.rendered.quiz_count
        );
    }
    out.push(']');
    out
}

fn search_json(pages: &[Page]) -> String {
    let mut out = String::from("[");
    let mut first = true;
    for p in pages {
        for s in &p.rendered.sections {
            if !first {
                out.push(',');
            }
            first = false;
            out.push_str("{\"page\":");
            json_string(&mut out, &p.rendered.title);
            out.push_str(",\"url\":");
            let url = if s.id.is_empty() {
                format!("{}.html", p.file)
            } else {
                format!("{}.html#{}", p.file, s.id)
            };
            json_string(&mut out, &url);
            out.push_str(",\"heading\":");
            json_string(&mut out, &s.heading);
            out.push_str(",\"text\":");
            json_string(&mut out, &s.text);
            out.push('}');
        }
    }
    out.push(']');
    out
}

fn sidebar(pages: &[Page], current: usize) -> String {
    let mut html = String::from("<nav class=\"sidebar\" aria-label=\"Capítulos\"><ul>");
    let mut phase = "";
    let mut appendix_open = false;
    let mut guides_open = false;
    for (i, p) in pages.iter().enumerate() {
        let active = if i == current {
            " class=\"active\" aria-current=\"page\""
        } else {
            ""
        };
        match p.kind {
            Kind::Home => {
                let _ = write!(
                    html,
                    "<li><a href=\"index.html\"{active}>Inicio y mapa del curso</a></li>"
                );
            }
            Kind::Chapter => {
                if !p.meta.phase.is_empty() && p.meta.phase != phase {
                    phase = &p.meta.phase;
                    let _ = write!(html, "<li class=\"phase\">{}</li>", escape(phase));
                }
                let _ = write!(
                    html,
                    "<li><a href=\"{}.html\"{active} data-key=\"{}\"><span class=\"num\">{}</span>{}<span class=\"dot\"></span></a></li>",
                    p.file,
                    p.key,
                    escape(number(p)),
                    escape(short_title(&p.rendered.title))
                );
            }
            Kind::Guide => {
                if !guides_open {
                    guides_open = true;
                    html.push_str("<li class=\"phase\">Guías de operación</li>");
                }
                let _ = write!(
                    html,
                    "<li><a href=\"{}.html\"{active}>{}</a></li>",
                    p.file,
                    escape(short_title(&p.rendered.title))
                );
            }
            Kind::Appendix => {
                if !appendix_open {
                    appendix_open = true;
                    html.push_str("<li class=\"phase\">Anexos</li>");
                }
                let _ = write!(
                    html,
                    "<li><a href=\"{}.html\"{active}>{}</a></li>",
                    p.file,
                    escape(&p.rendered.title)
                );
            }
        }
    }
    html.push_str("</ul></nav>");
    html
}

fn toc(page: &Page) -> String {
    if page.rendered.toc.is_empty() {
        return String::new();
    }
    let mut html =
        String::from("<aside class=\"toc\"><div class=\"toc-title\">En esta página</div><ul>");
    for entry in &page.rendered.toc {
        let _ = write!(
            html,
            "<li class=\"l{}\"><a href=\"#{}\">{}</a></li>",
            entry.level,
            entry.id,
            escape(&entry.text)
        );
    }
    html.push_str("</ul></aside>");
    html
}

fn chapter_map(pages: &[Page]) -> String {
    let mut html = String::from(
        "<section class=\"map\"><h2 id=\"mapa\">Mapa interactivo<a class=\"anchor\" href=\"#mapa\">#</a></h2><p class=\"map-progress\"></p><div class=\"cards\">",
    );
    for p in pages.iter().filter(|p| p.kind == Kind::Chapter) {
        let _ = write!(
            html,
            "<a class=\"card\" href=\"{}.html\" data-key=\"{}\"><span class=\"card-phase\">{}</span><span class=\"card-num\">{}</span><span class=\"card-title\">{}</span><span class=\"card-summary\">{}</span><span class=\"card-meta\">{}</span><span class=\"bar\"><span></span></span></a>",
            p.file,
            p.key,
            escape(&p.meta.phase),
            escape(number(p)),
            escape(short_title(&p.rendered.title)),
            escape(&p.meta.summary),
            if p.meta.hours.is_empty() {
                String::new()
            } else {
                format!("{} h", escape(&p.meta.hours))
            },
        );
    }
    html.push_str("</div></section>");
    html
}

fn pager(pages: &[Page], current: usize) -> String {
    let mut html = String::from("<nav class=\"pager\">");
    if current > 0 {
        let p = &pages[current - 1];
        let _ = write!(
            html,
            "<a class=\"prev\" href=\"{}.html\">← {}</a>",
            p.file,
            escape(short_title(&p.rendered.title))
        );
    } else {
        html.push_str("<span></span>");
    }
    if let Some(p) = pages.get(current + 1) {
        let _ = write!(
            html,
            "<a class=\"next\" href=\"{}.html\">{} →</a>",
            p.file,
            escape(short_title(&p.rendered.title))
        );
    }
    html.push_str("</nav>");
    html
}

fn page_html(options: &BuildOptions, pages: &[Page], index: usize, course_json: &str) -> String {
    let page = &pages[index];
    let title = if page.kind == Kind::Home {
        "Aprende Rust con Taquilla".to_owned()
    } else {
        format!("{} · Aprende Rust con Taquilla", page.rendered.title)
    };
    let mut html = String::with_capacity(page.rendered.body.len() + 16 * 1024);
    let _ = write!(
        html,
        r##"<!doctype html>
<html lang="es">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title>
<meta name="description" content="{description}">
<link rel="icon" href="assets/favicon.svg" type="image/svg+xml">
<link rel="stylesheet" href="assets/style.css">
<link rel="stylesheet" id="hljs-light" href="assets/hljs-light.css">
<link rel="stylesheet" id="hljs-dark" href="assets/hljs-dark.css" disabled>
<script>try{{const t=localStorage.getItem('taquilla:theme');if(t)document.documentElement.dataset.theme=t;}}catch(e){{}}</script>
</head>
<body data-page="{key}">
<a class="skip" href="#contenido">Saltar al contenido</a>
<header class="topbar">
  <button type="button" class="burger" aria-label="Mostrar capítulos">☰</button>
  <a class="brand" href="index.html"><img src="assets/favicon.svg" alt="" width="24" height="24"> Taquilla <span>· Aprende Rust desde Java</span></a>
  <div class="search"><input type="search" placeholder="Buscar en el curso (/)" aria-label="Buscar en el curso"><div class="results" hidden></div></div>
  <button type="button" class="theme" aria-label="Cambiar tema">◐</button>
  <a class="gh" href="{repo}" target="_blank" rel="noopener">GitHub</a>
</header>
<div class="layout">
{sidebar}
<main id="contenido" class="content"><article>
"##,
        title = escape(&title),
        description = escape(if page.meta.summary.is_empty() {
            "Curso práctico de Rust para desarrolladores Java construyendo una plataforma de venta de entradas."
        } else {
            &page.meta.summary
        }),
        key = page.key,
        repo = escape(&options.repo),
        sidebar = sidebar(pages, index),
    );
    if page.kind == Kind::Chapter {
        let _ = write!(
            html,
            "<div class=\"chapter-meta\"><span>{}</span>",
            escape(&page.meta.phase)
        );
        if !page.meta.hours.is_empty() {
            let _ = write!(html, "<span>⏱ {} h</span>", escape(&page.meta.hours));
        }
        html.push_str("<span class=\"chapter-progress\"></span></div>");
    }
    html.push_str(&page.rendered.body);
    if page.kind == Kind::Home {
        html.push_str(&chapter_map(pages));
    }
    html.push_str("</article>");
    html.push_str(&pager(pages, index));
    let _ = write!(
        html,
        "<footer>Generado con <code>course-site</code> desde <a href=\"{repo}/tree/{rev}/docs/curso\">docs/curso</a> · revisión <code>{rev_short}</code></footer>",
        repo = escape(&options.repo),
        rev = escape(&options.rev),
        rev_short = escape(&options.rev.chars().take(10).collect::<String>()),
    );
    html.push_str("</main>");
    html.push_str(&toc(page));
    html.push_str("</div>\n<script id=\"snippets\" type=\"application/json\">");
    html.push_str(&page.rendered.snippets_json);
    html.push_str("</script>\n<script id=\"course\" type=\"application/json\">");
    html.push_str(course_json);
    html.push_str(
        "</script>
<script src=\"assets/highlight.min.js\"></script>
<script src=\"assets/app.js\"></script>
</body>
</html>
",
    );
    html
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_meta_comment() {
        let meta = read_meta(
            "# T\n<!-- course: phase=\"A · Lenguaje\" summary=\"Hola\" hours=\"3-4\" -->\n",
        );
        assert_eq!(meta.phase, "A · Lenguaje");
        assert_eq!(meta.summary, "Hola");
        assert_eq!(meta.hours, "3-4");
    }

    #[test]
    fn short_title_drops_number() {
        assert_eq!(short_title("01 · Entorno"), "Entorno");
        assert_eq!(short_title("Glosario"), "Glosario");
    }
}
