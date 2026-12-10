# 10 · API REST con Axum

**Fase B · Async y web** · Tiempo estimado: 8-10 h · Dificultad para un dev Java: ★★☆

## Objetivo

Construir una API REST con Axum: rutas, extractores, estado compartido, errores como respuestas HTTP, capas de middleware (`tower`), pruebas sin levantar un servidor y apagado ordenado.

## Conexión con Taquilla

Este módulo da vida al servicio `catalog`: publicar y consultar espectáculos y sus sesiones. Los datos siguen en memoria (el catálogo de los módulos 06 y 08) para centrarse en HTTP; en el módulo 11 se sustituirá el almacenamiento por Postgres sin cambiar los handlers.

## Lectura mínima

1. [Documentación de Axum](https://docs.rs/axum): secciones *Routing*, *Handlers*, *Extractors*, *Building responses* y *Error handling*. Esta guía usa la sintaxis de rutas de Axum 0.8 (`/{id}`); si usas una versión anterior, era `/:id`.
2. Ejemplos oficiales del repositorio de Axum: `todos`, `error-handling`, `testing`, `graceful-shutdown`.
3. Documentación de [`tower-http`](https://docs.rs/tower-http): `TraceLayer`, `TimeoutLayer`, `CorsLayer`.
4. Si tienes *Zero To Production*, los capítulos de arranque del servicio y de pruebas de integración (usa actix-web, pero las ideas son las mismas).

## Puente desde Java

| Spring MVC | Axum |
|------------|------|
| `@RestController` y métodos anotados | Funciones `async fn` registradas con `Router::route` |
| `@PathVariable`, `@RequestParam`, `@RequestBody` | Extractores: `Path<T>`, `Query<T>`, `Json<T>` |
| Beans inyectados | `State<AppState>`, que se clona por petición (usa `Arc` dentro) |
| `@ControllerAdvice` / `ResponseEntityExceptionHandler` | Un `enum` de error que implementa `IntoResponse` |
| Filtros e interceptores | Capas `tower::Layer` (`TraceLayer`, `TimeoutLayer`...) |
| Bean Validation | `TryFrom<Dto> for Dominio`, o un crate como `validator` |
| `MockMvc` | `tower::ServiceExt::oneshot` sobre el `Router`, sin red |
| springdoc / OpenAPI | `utoipa` (opcional) |

## Concepto → Taquilla

Rutas del servicio `catalog`:

| Método | Ruta | Descripción |
|--------|------|-------------|
| GET | `/health` | Comprobación de vida |
| GET | `/espectaculos?tipo=&ciudad=&q=&pagina=&tamano=` | Búsqueda paginada |
| POST | `/espectaculos` | Publicar un espectáculo |
| GET | `/espectaculos/{id}` | Detalle |
| GET | `/espectaculos/{id}/sesiones` | Sesiones y disponibilidad |

Estado, DTOs y handlers. El DTO de entrada/salida **no es** el tipo de dominio: se convierte en la frontera.

```rust
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use std::sync::Arc;
use tokio::sync::RwLock;
use uuid::Uuid;

#[derive(Clone)]
pub struct AppState {
    pub catalogo: Arc<RwLock<Catalogo>>,
}

#[derive(serde::Deserialize)]
pub struct BusquedaQuery {
    pub tipo: Option<TipoEspectaculo>,
    pub ciudad: Option<String>,
    pub q: Option<String>,
    pub pagina: Option<usize>,
    pub tamano: Option<usize>,
}

async fn listar(
    State(s): State<AppState>,
    Query(q): Query<BusquedaQuery>,
) -> Json<Vec<EspectaculoDto>> {
    let cat = s.catalogo.read().await;
    let filtro = Filtro { tipo: q.tipo, ciudad: q.ciudad, texto: q.q };
    let tam = q.tamano.unwrap_or(20).clamp(1, 100);
    let resultados = cat.buscar(&filtro);
    let pagina = pagina(&resultados, q.pagina.unwrap_or(0), tam);
    Json(pagina.iter().map(|e| EspectaculoDto::from(*e)).collect())
}

async fn detalle(
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<EspectaculoDto>, ApiError> {
    let cat = s.catalogo.read().await;
    cat.obtener(id)
        .map(|e| Json(EspectaculoDto::from(e)))
        .ok_or(ApiError::NoEncontrado)
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(|| async { "ok" }))
        .route("/espectaculos", get(listar))
        .route("/espectaculos/{id}", get(detalle))
        .with_state(state)
}
```

Errores como respuestas HTTP, en un único sitio:

```rust
pub enum ApiError {
    NoEncontrado,
    Invalido(String),
    Interno(anyhow::Error),
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (estado, mensaje) = match self {
            ApiError::NoEncontrado => (StatusCode::NOT_FOUND, "no encontrado".to_string()),
            ApiError::Invalido(m) => (StatusCode::UNPROCESSABLE_ENTITY, m),
            ApiError::Interno(e) => {
                tracing::error!(error = ?e, "error interno");
                (StatusCode::INTERNAL_SERVER_ERROR, "error interno".to_string())
            }
        };
        (estado, Json(serde_json::json!({ "error": mensaje }))).into_response()
    }
}
```

Capas y arranque con apagado ordenado:

```rust
use std::time::Duration;
use tower_http::{timeout::TimeoutLayer, trace::TraceLayer};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();
    let app = router(estado_inicial()?)
        .layer(TraceLayer::new_for_http())
        .layer(TimeoutLayer::new(Duration::from_secs(5)));

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await?;
    axum::serve(listener, app)
        .with_graceful_shutdown(async { let _ = tokio::signal::ctrl_c().await; })
        .await?;
    Ok(())
}
```

Prueba sin red:

```rust
use tower::ServiceExt; // oneshot
use axum::{body::Body, http::Request};

#[tokio::test]
async fn health_responde_ok() {
    let app = router(estado_de_prueba());
    let resp = app
        .oneshot(Request::get("/health").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
}
```

(El constructor de `TimeoutLayer` ha variado entre versiones de `tower-http`; contrasta la firma en docs.rs.)

## Entregable

1. Servicio `taquilla-catalog` con las cinco rutas, datos de `seed.json` cargados al arrancar y el catálogo detrás de `Arc<RwLock<_>>`.
2. `EspectaculoDto` con `From<&Espectaculo>` y `TryFrom<NuevoEspectaculoDto> for Espectaculo` (validación: título no vacío, ciudad no vacía, al menos una sesión futura).
3. `ApiError` con `From<ReservaError>` o el error que corresponda, y respuestas JSON coherentes.
4. Capas: traza de peticiones, tiempo máximo de 5 s y cabecera `x-correlation-id` generada si no llega (se propagará en módulos posteriores).
5. Al menos cinco tests con `oneshot`: lista vacía, filtro por ciudad, detalle existente, detalle inexistente y creación inválida (422).
6. Colección de peticiones (`docs/catalog.http` o curl) para probarlo a mano.
7. `git tag m10`.

## Autoevaluación

- [ ] Explicas por qué `AppState` debe ser `Clone` y por qué lleva `Arc` dentro.
- [ ] Sabes por qué un handler no puede devolver cualquier tipo, sino algo que implemente `IntoResponse`.
- [ ] Entiendes por qué el orden de las capas importa (la última añadida envuelve a las anteriores).
- [ ] Puedes añadir una ruta nueva y su test en menos de diez minutos.
- [ ] Ningún detalle interno (rutas, mensajes de SQL) llega al cliente en errores 5xx.

## Trampas habituales

- Devolver el tipo de dominio directamente como JSON: acopla el contrato público a tu modelo interno.
- Mantener un `RwLock` durante operaciones lentas o a través de varios `.await`.
- Olvidar el orden de los extractores: el que consume el cuerpo (`Json`) debe ir **el último**.
- `unwrap()` sobre el parseo de cabeceras o parámetros: un cliente puede enviar cualquier cosa.

---

Anterior: [09 · Async y Tokio](09-async-tokio.md) · [Índice](README.md) · Siguiente: [11 · Persistencia con SQLx](11-persistencia-sqlx.md)
