# Design

## Context

Repositorio vacío (solo licencia y README). El curso debe servir a dos públicos: quien lee en GitHub (Markdown) y quien estudia en la web. Ambos deben apuntar al código real, y el código cambiará en cada módulo.

## Goals / Non-Goals

**Goals:**
- Un único `Cargo.lock` y una única carpeta `target/` para todos los crates.
- Enlaces del curso al código que no se queden desfasados cuando el código se mueve.
- Una web estática, sin servidor, que se genere desde los mismos Markdown.

**Non-Goals:**
- Publicar crates en crates.io.
- Un generador de sitios genérico: `course-site` solo entiende las convenciones de este curso.

## Decisions

- **Workspace con `members = ["crates/*", "services/*", "tools/*"]`.** Equivale a un proyecto Maven multimódulo. Los globs evitan editar la raíz al añadir servicios. Alternativa descartada: un repositorio por servicio (multiplica la gestión de versiones).
- **`[workspace.dependencies]` y `[workspace.lints]`.** Versiones y reglas de calidad en un único sitio; cada crate opta con `workspace = true`.
- **Perfil `release` agresivo (LTO completo, `codegen-units = 1`, `panic = "abort"`, `strip`).** El requisito es código lo más optimizado posible; el módulo 17 mide su efecto. En `dev` las dependencias se compilan con `opt-level = 1` para que los tests de carga no sean artificialmente lentos.
- **Enlaces con «aguja».** Un enlace al código lleva como título un texto que identifica el elemento (`"pub struct Money"`). `course-site sync` busca la aguja, calcula el rango de líneas (incluidos atributos y comentarios de documentación, siguiendo llaves) y reescribe `#Lx-Ly`. GitHub muestra el título como *tooltip* y respeta el ancla. Alternativa descartada: anclas a mano (se rompen en cada refactor) o enlaces a símbolos de docs.rs (no cubre SQL, proto ni YAML).
- **Generador propio en Rust con `pulldown-cmark`.** Es una dependencia pequeña y el propio generador sirve de ejemplo de Rust real (iteradores sobre eventos, préstamos de `CowStr`, `include_str!`). Alternativas descartadas: mdBook (no permite los bloques interactivos y la vista de código en línea sin plugins), Hugo/Jekyll (otra cadena de herramientas).
- **Extensiones de Markdown que degradan bien en GitHub**: bloques ```` ```quiz ````, ```` ```compare ```` y ```` ```mermaid ````, alertas `> [!IMPORTANT]` para los conceptos sin equivalente en Java, y listas de tareas para la autoevaluación.
- **Progreso en `localStorage`.** Sin backend ni cuentas; el progreso vive en el navegador.
- **Rama de producción `master`.** El repositorio ya la usaba; Git Flow funciona igual con `master` o `main`.

## Risks / Trade-offs

- [El Playground de Rust puede bloquear peticiones desde otros orígenes] → La web ofrece siempre un enlace «Playground» que abre el código en una pestaña nueva.
- [Una aguja ambigua apunta al elemento equivocado] → La sintaxis `aguja @N` elige la N-ésima aparición; `sync --check` falla en CI si una aguja desaparece.
- [highlight.js y Mermaid se cargan desde CDN] → Sin conexión, el código se ve sin colores y los diagramas como texto; el contenido sigue siendo legible.

## Migration Plan

Activar GitHub Pages con origen «GitHub Actions» en la configuración del repositorio. El workflow `pages.yml` publica en cada push a `master` (y manualmente).
