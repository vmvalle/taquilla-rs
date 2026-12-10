# course-site Specification

## Purpose

Mantener el curso de Taquilla enlazado al código real y publicarlo como una web interactiva que explique cada concepto y su aplicación en el proyecto.

## Requirements

### Requirement: Enlaces al código siempre vigentes
Cada enlace del curso a un fichero de código con título SHALL apuntar al rango de líneas del elemento que el título identifica.

#### Scenario: El código se desplaza
- **WHEN** se insertan líneas por encima de un elemento enlazado y se ejecuta `course-site sync`
- **THEN** el ancla `#Lx-Ly` del enlace se actualiza al nuevo rango

#### Scenario: Comprobación en CI
- **WHEN** `course-site sync --check` encuentra un ancla desfasada, una aguja inexistente o un enlace local roto
- **THEN** el comando termina con error y lista los problemas

### Requirement: Web del curso
`course-site build` SHALL generar una web estática con una página por capítulo, un índice con el mapa del curso y un índice de búsqueda.

#### Scenario: Ver código sin salir de la página
- **WHEN** el lector despliega un enlace al código
- **THEN** ve el fragmento exacto con números de línea y un enlace a GitHub en la revisión publicada

#### Scenario: Cuestionarios y progreso
- **WHEN** el lector responde un cuestionario o marca un punto de autoevaluación
- **THEN** recibe la corrección con su explicación y el progreso del capítulo se guarda en el navegador

#### Scenario: Ejecutar ejemplos
- **WHEN** un bloque está marcado como `rust,run` o `rust,compile_fail`
- **THEN** la página ofrece ejecutarlo o compilarlo en el Rust Playground y muestra la salida o el error

### Requirement: Publicación en GitHub Pages
La web MUST publicarse automáticamente desde la rama de producción.

#### Scenario: Merge en master
- **WHEN** se hace push a `master`
- **THEN** el workflow de Pages genera la web con los enlaces fijados a ese commit y la publica

### Requirement: Anexo de arquitectura
El curso SHALL incluir un anexo `arquitectura.md` que describa cada componente de Taquilla, los protocolos entre ellos (REST, gRPC, SSE y eventos de NATS JetStream), qué eventos publica y consume cada servicio, qué tablas usa y qué comparten los servicios en el monorepo. Sus enlaces al código MUST pasar `course-site sync --check`.

#### Scenario: Evento nuevo
- **WHEN** se añade una variante a `DomainEvent`
- **THEN** la tabla de eventos del anexo se actualiza en el mismo cambio

#### Scenario: Navegar desde el inicio
- **WHEN** se abre el índice del curso
- **THEN** la lista de anexos enlaza a «Arquitectura del sistema»

### Requirement: Conceptos presentados antes de usarse
Cada capítulo del curso SHALL presentar, antes de entrar en el código del proyecto, los conceptos de Rust y las tecnologías que usa por primera vez: qué son, qué problema resuelven y a qué se parecen en Java, con al menos un diagrama o una tabla.

#### Scenario: Lector que no conoce la tecnología
- **WHEN** alguien que sabe Java y no ha usado Tokio, Axum, SQLx, gRPC ni NATS abre el capítulo que los introduce
- **THEN** encuentra tras el «Puente desde Java» una sección que explica qué es cada uno y una tabla de vocabulario del capítulo

#### Scenario: Diagramas que se dibujan
- **WHEN** se añade o cambia un bloque `mermaid`
- **THEN** se comprueba que la biblioteca Mermaid lo dibuja sin error antes de publicarlo

### Requirement: Mapa de tecnologías
El curso SHALL incluir un anexo `tecnologias.md` que liste cada biblioteca y herramienta del proyecto con qué es, para qué la usa Taquilla, su equivalente en Java y el capítulo que la introduce.

#### Scenario: Dependencia nueva
- **WHEN** se añade una dependencia al workspace que el curso menciona
- **THEN** el anexo gana su fila en el mismo cambio

### Requirement: Guías de operación
El repositorio SHALL incluir en `docs/guia` guías que expliquen cómo poner el proyecto en marcha desde cero, arrancar cada servicio, ejecutar todas las pruebas, simular una apertura de venta con carga y monitorizar el sistema, y el README SHALL enlazarlas.

#### Scenario: Máquina sin nada instalado
- **WHEN** alguien sigue la guía de puesta en marcha en una máquina sin Rust, `protoc` ni Docker
- **THEN** encuentra qué instalar, en qué orden lanzar cada comando, la salida esperada y los errores habituales con su arreglo

#### Scenario: Comandos comprobados
- **WHEN** se añade o cambia un comando en una guía
- **THEN** se ejecuta contra el repositorio antes de publicarlo y la salida que se muestra es la real

#### Scenario: Guías en la web
- **WHEN** se ejecuta `course-site build`
- **THEN** cada fichero de `docs/guia` se publica como `guia-*.html` bajo el grupo «Guías de operación» del menú, y los enlaces entre capítulos y guías apuntan a páginas de la web
