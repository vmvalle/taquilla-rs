# 10 · API REST con Axum

<!-- course: phase="B · Async y web" hours="8-10" summary="Rutas, extractores, estado compartido, errores como respuestas HTTP, capas de Tower, tests sin red y apagado ordenado: el servicio de catálogo." -->

**Rama:** `feature/m10-rest-axum` · **OpenSpec:** [`m10-rest-axum`](../../openspec/changes/archive/2026-12-10-m10-rest-axum/proposal.md) · **Plan original:** [módulo 10](../plan/10-api-rest-axum.md)

## Qué vas a aprender

- Construir una API con Axum: rutas, *handlers* y extractores.
- Compartir estado entre peticiones con `State`.
- Convertir errores en respuestas HTTP en un único sitio con `IntoResponse`.
- Separar el contrato HTTP (DTO) del dominio y validar en la frontera.
- Añadir *middleware* con capas de Tower: trazas, *timeout* e identificador de correlación.
- Probar la API sin abrir un puerto.
- Activar código opcional con *features* de Cargo.

## Puente desde Java

| Spring MVC | Axum |
|------------|------|
| `@RestController` y métodos anotados | Funciones `async fn` registradas con `Router::route` |
| `@PathVariable`, `@RequestParam`, `@RequestBody` | Extractores: `Path<T>`, `Query<T>`, `Json<T>` |
| *Beans* inyectados | `State<AppState>`, clonado en cada petición (con `Arc` dentro) |
| `@ControllerAdvice` | Un `enum` de error que implementa `IntoResponse` |
| `ResponseEntity<T>` | Cualquier tipo que implemente `IntoResponse`: tuplas `(StatusCode, headers, Json)` |
| Filtros e interceptores | Capas `tower::Layer` |
| Bean Validation | Conversión DTO → dominio que devuelve `Result` |
| `MockMvc` | `tower::ServiceExt::oneshot` sobre el `Router` |
| Perfiles de Maven | *Features* de Cargo |

La diferencia de fondo: Spring descubre los *handlers* por reflexión al arrancar. En Axum todo es código normal que el compilador comprueba. Si un *handler* pide un extractor que no se puede construir, o devuelve algo que no se puede convertir en respuesta, **no compila**.

## Qué es Axum y sobre qué se apoya

En Java, «Spring Boot» incluye de una vez el servidor HTTP (Tomcat), el enrutado (Spring MVC), la serialización (Jackson) y los filtros. En Rust son crates separados que encajan por capas, y **Axum** es solo la de arriba:

```mermaid
flowchart TB
    axum["<b>Axum</b> · rutas, extractores y respuestas<br/>lo que escribes tú"]
    tower["<b>Tower</b> · el trait Service y el middleware<br/>timeout, trazas, identificador de petición (tower-http)"]
    hyper["<b>Hyper</b> · el protocolo HTTP/1.1 y HTTP/2<br/>convierte bytes en peticiones y respuestas"]
    tokio["<b>Tokio</b> · runtime asíncrono y red<br/>acepta conexiones TCP y reparte tareas (capítulo 09)"]
    axum --> tower --> hyper --> tokio
```

| Crate | Papel | Lo más parecido en Spring |
|-------|-------|---------------------------|
| `tokio` | Runtime y *sockets* asíncronos | El *pool* de hilos del servidor |
| `hyper` | Implementación de HTTP; casi nunca se usa directamente | Tomcat o Netty |
| `tower` | Una abstracción: «algo que recibe una petición y devuelve una respuesta» | La cadena de filtros |
| `tower-http` | *Middleware* ya hecho: trazas, *timeout*, compresión, CORS | Filtros de Spring |
| `axum` | Enrutado y conversión entre HTTP y tus tipos | Spring MVC |
| `serde` + `serde_json` | JSON (capítulo 06) | Jackson |

Axum es de los mismos autores que Tokio y es una biblioteca, no un *framework* que tome el control: no hay contenedor de dependencias, ni escaneo de clases, ni anotaciones. Tú construyes un valor `Router` y se lo entregas al servidor.

Este es un servicio Axum completo. Todo lo demás del capítulo son variaciones sobre estas líneas:

```rust,ignore
use axum::{Router, routing::get, extract::Path};

// Un handler: una función async normal.
async fn greet(Path(name): Path<String>) -> String {
    format!("Hola, {name}")
}

#[tokio::main]
async fn main() {
    let app = Router::new().route("/hello/{name}", get(greet));         // 1. rutas
    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap(); // 2. puerto
    axum::serve(listener, app).await.unwrap();                          // 3. servir
}
```

### El viaje de una petición

```mermaid
sequenceDiagram
    participant C as Cliente
    participant L as Capas de Tower
    participant R as Router
    participant E as Extractores
    participant H as Handler
    C->>L: GET /shows/5b0f…
    L->>R: petición (ya con x-correlation-id)
    R->>E: la ruta /shows/{id} coincide
    E->>H: Path(id), State(state)
    Note over E,H: si un extractor falla,<br/>el handler no se ejecuta
    H-->>L: Ok(Json(ShowDto)) o Err(ApiError)
    Note over H,L: IntoResponse lo convierte en<br/>código, cabeceras y cuerpo
    L-->>C: 200 OK + JSON
```

Un **extractor** es un tipo que sabe construirse a partir de la petición. Declaras en los parámetros del *handler* lo que necesitas, y Axum lo saca de la petición antes de llamarte:

| Extractor | Qué saca | De dónde | Spring |
|-----------|----------|----------|--------|
| `Path<T>` | Los segmentos variables de la ruta | `/shows/{id}` | `@PathVariable` |
| `Query<T>` | Los parámetros tras `?` | `?city=Madrid&page=2` | `@RequestParam` |
| `Json<T>` | El cuerpo, deserializado con serde | El cuerpo de la petición | `@RequestBody` |
| `State<T>` | El estado compartido de la aplicación | Lo que pasaste a `with_state` | Un *bean* inyectado |
| `HeaderMap` | Las cabeceras | La petición | `@RequestHeader` |

El extractor que lee el cuerpo (`Json`) tiene que ir el último, porque el cuerpo solo se puede leer una vez.

En el otro sentido, **`IntoResponse`** es el trait de «esto se puede convertir en una respuesta HTTP». Lo implementan `String`, `Json<T>`, `StatusCode`, las tuplas como `(StatusCode, Json<T>)` y `Result<T, E>` si `T` y `E` lo implementan. Por eso un *handler* puede devolver `Result<Json<ShowDto>, ApiError>`: Axum llama a `into_response` sobre lo que salga.

## Rutas y *handlers*

[`router`](../../services/catalog/src/api.rs#L30-L41 "pub fn router") declara las rutas del servicio:

| Método | Ruta | Respuesta |
|--------|------|-----------|
| GET | `/health` | `ok` |
| GET | `/shows?q=&kind=&city=&page=&size=` | Página de resultados |
| POST | `/shows` | `201 Created` + `Location` |
| GET | `/shows/{id}` | Detalle o `404` |
| GET | `/shows/{id}/sessions` | Sesiones y plazas disponibles |

Un *handler* es una `async fn` cuyos parámetros son **extractores** y cuyo resultado implementa `IntoResponse`. Así es [`show_detail`](../../services/catalog/src/api.rs#L100-L108 "async fn show_detail"):

```rust
async fn show_detail<R: CatalogRepository>(
    State(state): State<AppState<R>>,
    id: Result<Path<ShowId>, PathRejection>,
) -> Result<Json<ShowDto>, ApiError> {
    let Path(id) = id.map_err(|rejection| ApiError::BadRequest(rejection.body_text()))?;
    let show = state.repo.find(id).await?.ok_or(ApiError::NotFound)?;
    Ok(Json(ShowDto::from(&show)))
}
```

> **Así evolucionó.** En este capítulo los *handlers* leían directamente un `Arc<RwLock<Catalog>>`. En el capítulo 11 el catálogo pasó a PostgreSQL y los *handlers* se volvieron genéricos sobre un repositorio asíncrono (`R: CatalogRepository`); el código de este capítulo ya muestra esa versión. Para leerlo ahora basta con pensar en `state.repo` como «el catálogo» y en `.await` como «espera a que conteste».

- **`State(state)`** es un patrón: desestructura el extractor en el propio parámetro.
- **`Path<ShowId>`** extrae `{id}` de la ruta y lo deserializa con serde. Como `ShowId` es un *newtype* de `Uuid` (capítulo 05), un id mal formado ni siquiera llega al *handler*.
- **`Result<Path<..>, PathRejection>`**: si se pide el extractor envuelto en `Result`, el *handler* recibe el fallo y decide la respuesta. Sin envolver, Axum responde por su cuenta con un error en texto plano. Aquí se envuelve para que **todos** los errores salgan con el mismo formato JSON.

> [!IMPORTANT]
> **Los *handlers* se comprueban con *traits*.** Axum acepta como *handler* cualquier función cuyos parámetros implementen `FromRequestParts` o `FromRequest` y cuyo resultado implemente `IntoResponse`. No hay anotaciones ni reflexión: son implementaciones de *traits* que el compilador resuelve. El precio son mensajes de error largos cuando algo no encaja; la macro `#[axum::debug_handler]` los hace legibles.

## Estado compartido

[`AppState`](../../services/catalog/src/state.rs#L9-L21 "pub struct AppState") lleva el catálogo y el reloj:

```rust
#[derive(Clone)]
pub struct AppState<R> {
    pub repo: R,                    // en este capítulo, el Arc<RwLock<Catalog>> del capítulo 08
    pub clock: Arc<dyn Clock>,
}
```

Axum lo **clona en cada petición**, así que debe ser barato de clonar: dos `Arc`, dos incrementos de contador.

`Arc<dyn Clock>` funciona como *trait object* porque `Clock` no tiene métodos asíncronos, a diferencia de `PaymentGateway` en el capítulo 09. En producción es [`SystemClock`](../../crates/domain/src/clock.rs#L18-L28 "pub struct SystemClock .. impl Clock for SystemClock"); en los tests, un `ManualClock` parado el 1 de enero de 2027.

**¿`std::sync::RwLock` o `tokio::sync::RwLock`?** El plan original usaba el de Tokio. Aquí basta el estándar: los *handlers* toman el cerrojo, hacen trabajo en memoria y lo sueltan, sin ningún `.await` en medio. Si un día un *handler* necesitara esperar algo con el cerrojo tomado, el compilador lo impediría (el guardia estándar no es `Send`, capítulo 09) y habría que cambiar de cerrojo o, mejor, de diseño. El repositorio en memoria convierte un cerrojo envenenado en un error, que la API traduce a 500 ([`read` y `poisoned`](../../services/catalog/src/repository/memory.rs#L28-L76 "fn read(&self) .. fn poisoned")).

### Una *feature* para el reloj

`SystemClock` necesita la *feature* `clock` de `chrono` para leer la hora del sistema. En el capítulo 09 vivía en `payments`; ahora la necesitan dos servicios, así que se movió al dominio **detrás de una *feature* de Cargo**:

```toml
# crates/domain/Cargo.toml
[features]
system-clock = ["chrono/clock"]

# services/catalog/Cargo.toml
taquilla-domain = { workspace = true, features = ["system-clock"] }
```

El código marcado con `#[cfg(feature = "system-clock")]` solo se compila si alguien activa la *feature*. Los servicios la activan; el dominio, por sí solo, no puede leer el reloj. Las *features* son aditivas: si un crate del *workspace* la activa, queda activa para todos los que comparten esa compilación.

## Errores como respuestas

[`ApiError`](../../services/catalog/src/error.rs#L16-L32 "pub enum ApiError") reúne todos los fallos y [`IntoResponse`](../../services/catalog/src/error.rs#L34-L47 "impl IntoResponse for ApiError") decide el código HTTP en un único sitio:

| Variante | Código | Cuándo |
|----------|--------|--------|
| `NotFound` | 404 | El espectáculo no existe |
| `BadRequest` | 400 | JSON que no se puede leer, *query string* inválida, `kind=opera` |
| `Invalid` | 422 | Petición legible que incumple una regla: sesión en el pasado, título vacío |
| `Internal` | 500 | Un fallo nuestro. El detalle va al log, **nunca** al cliente |

El cuerpo es siempre `{"error": "..."}`. Las conversiones `From` (desde `JsonRejection`, `QueryError`, `PublishError`...) permiten usar `?` en los *handlers* sin `map_err` en cada línea, como en el capítulo 04.

## DTO y validación en la frontera

El dominio ya es serializable, ¿por qué no devolver `Show` directamente? Porque el JSON de la API es un **contrato** con los clientes y el dominio debe poder cambiar sin romperlo. [`ShowDto`](../../services/catalog/src/dto.rs#L14-L50 "pub struct ShowDto .. impl From<&Show> for ShowDto") muestra un resumen (`session_count`, `first_session`) en lugar de todas las sesiones, que tienen su propia ruta.

Un **DTO** (*data transfer object*) es un `struct` cuya única misión es tener la forma del JSON. La regla es que el dominio nunca toca la red, y la conversión entre los dos mundos ocurre en un sitio:

```mermaid
flowchart LR
    json_in["JSON de la petición"] -->|"serde"| dto_in["NewShowDto<br/>forma del JSON, sin reglas"]
    dto_in -->|"into_show(): valida"| domain["Show<br/>dominio: siempre válido"]
    domain -->|"From&lt;&Show&gt;"| dto_out["ShowDto<br/>lo que ve el cliente"]
    dto_out -->|"serde"| json_out["JSON de la respuesta"]
    dto_in -. "si no cumple una regla" .-> err["ApiError::Invalid<br/>422"]
```

En la entrada, [`NewShowDto::into_show`](../../services/catalog/src/dto.rs#L189-L234 "pub fn into_show") valida y construye el dominio con identificadores nuevos (`Uuid::new_v4`, con la *feature* `v4` de `uuid` activada solo en este servicio). No es un `TryFrom`, como proponía el plan: comprobar que las sesiones son futuras necesita «ahora», y `TryFrom` no recibe parámetros extra. El título y la ciudad los valida el dominio en `publish` (capítulo 05), sin duplicar la regla.

Fíjate en el `collect` de `into_show`:

```rust
.map(|(index, session)| { /* Ok(Session) o Err(InvalidShow) */ })
.collect::<Result<Vec<_>, _>>()?;
```

Un iterador de `Result` se puede recoger en un `Result<Vec<_>, _>`: o todos son `Ok` y obtienes el vector, o se detiene en el primer `Err`.

La búsqueda reutiliza el parser del capítulo 08: [`SearchParams::filter`](../../services/catalog/src/dto.rs#L111-L128 "pub fn filter") interpreta `q` con la sintaxis `noche city:Madrid` y después aplica `kind` y `city` si vienen como parámetros propios.

## Capas de Tower

[`app`](../../services/catalog/src/api.rs#L43-L71 "pub fn app") envuelve las rutas en *middleware*:

```rust
router(state)
    .layer(TimeoutLayer::with_status_code(StatusCode::REQUEST_TIMEOUT, Duration::from_secs(5)))
    .layer(TraceLayer::new_for_http() /* span con método, URI y correlation id */)
    .layer(PropagateRequestIdLayer::new(CORRELATION_ID))
    .layer(SetRequestIdLayer::new(CORRELATION_ID, MakeRequestUuid))
```

Cada `.layer` envuelve todo lo anterior, así que **la última capa es la más externa**. Una petición entra por `SetRequestId` (pone un `x-correlation-id` si no lo trae), pasa por `PropagateRequestId` (lo copiará en la respuesta), abre una traza que ya ve ese identificador, aplica el *timeout* y llega al *handler*. La respuesta recorre el camino inverso.

```text
INFO request{method=GET uri=/shows/5b0f…0099 correlation_id=demo-42}: tower_http::trace::on_response: finished processing request latency=0 ms status=404
```

> [!IMPORTANT]
> **Todo es un `Service`.** Tower define un único *trait*: `Service<Request>` con un método `call` que devuelve un future con la respuesta. Un *router*, un *handler*, un cliente HTTP o una capa de *timeout* son `Service`, y una capa (`Layer`) es una función que recibe un `Service` y devuelve otro que lo envuelve. Por eso el mismo *middleware* sirve para Axum, para Tonic (gRPC, capítulo 13) y para clientes. En Spring, filtros, interceptores y *advice* son tres mecanismos distintos.

## Tests sin red

Un `Router` es un `Service`, así que se le puede enviar una petición directamente con `oneshot`, sin puerto ni red ([`send`](../../services/catalog/tests/api.rs#L32-L41 "async fn send")):

```rust
let response = app.oneshot(Request::get("/health").body(Body::empty())?).await?;
assert_eq!(response.status(), StatusCode::OK);
```

Los [tests de la API](../../services/catalog/tests/api.rs) cubren lista vacía, filtros, la sintaxis de búsqueda, páginas, detalle existente e inexistente, sesiones, creación válida e inválida, JSON roto y el identificador de correlación. Se ejecutan en milisegundos y en paralelo, porque cada uno construye su propio estado.

[`create_then_find`](../../services/catalog/tests/api.rs#L168-L184 "async fn create_then_find") clona el `Router` para enviar dos peticiones: los clones comparten el mismo `AppState`, así que el espectáculo publicado en la primera aparece en la segunda.

## Arranque y apagado ordenado

[`main`](../../services/catalog/src/main.rs#L54-L111 "async fn main()") carga el catálogo de `data/seed.json` (desde el capítulo 11, en PostgreSQL si hay `DATABASE_URL`), abre el puerto y sirve hasta recibir una señal:

```rust
axum::serve(listener, app(state))
    .with_graceful_shutdown(shutdown_signal())
    .await?;
```

[`shutdown_signal`](../../crates/service/src/lib.rs#L60-L83 "pub async fn shutdown_signal") espera Ctrl+C o `SIGTERM`, la señal que envían Docker y Kubernetes para parar un contenedor. Al recibirla, el servidor deja de aceptar conexiones y termina las peticiones en curso. La configuración llega por variables de entorno (`CATALOG_ADDR`, `CATALOG_SEED`).

> **Así evolucionó.** En el [capítulo 16](16-observabilidad-produccion.md), `shutdown_signal` pasó al crate común `taquilla-service` (la usan los seis servicios) y las variables de entorno se leen a un `struct Config` validado al arrancar.

```bash
cargo run -p taquilla-catalog
curl -s 'localhost:3000/shows?kind=concert&city=madrid' | jq
```

El fichero [`catalog.http`](../../services/catalog/catalog.http) tiene todas las peticiones listas para lanzarlas desde VS Code (extensión REST Client) o IntelliJ.

## Pruébalo tú

```bash
git switch feature/m10-rest-axum
cargo test -p taquilla-catalog
cargo run -p taquilla-catalog
curl -i localhost:3000/shows/5b0f6a1e-0000-4000-8000-000000000005
curl -i -X POST localhost:3000/shows -H 'content-type: application/json' -d '{"title": "x"}'
```

Experimentos:

1. Añade `GET /cities` que devuelva `Catalog::cities()` y su test. ¿Cuánto tardas?
2. Cambia el orden de las capas `SetRequestIdLayer` y `TraceLayer`. ¿Qué identificador aparece ahora en el log?
3. Quita el `Result<..., PathRejection>` de `show_detail` y pide `/shows/no-es-un-uuid`. ¿Qué formato tiene el error?
4. Convierte `MemoryRepository::find` en una `async fn` que mantenga el guardia de `self.read()` durante un `tokio::time::sleep(...).await`, y lee el error de compilación.

## Comprueba lo que sabes

```quiz
? ¿Por qué `AppState` debe implementar `Clone`?
- [ ] Porque Axum lo serializa entre peticiones
- [x] Porque Axum entrega una copia a cada petición; con `Arc` dentro, clonar solo incrementa contadores
- [ ] Porque `Arc` exige `Clone`
> El estado se comparte, no se copia: lo que se clona son los punteros.

? ¿Qué capa ve primero una petición en `router.layer(A).layer(B)`?
- [ ] A
- [x] B
- [ ] Depende del orden de las rutas
> Cada `.layer` envuelve todo lo anterior. La última añadida es la más externa.

? Un *handler* devuelve `Result<Json<ShowDto>, ApiError>`. ¿Qué tiene que cumplir `ApiError`?
- [ ] Implementar `std::error::Error`
- [x] Implementar `IntoResponse`
- [ ] Ser `Copy`
> `Result<T, E>` es respuesta si `T` y `E` lo son.

? ¿Qué código devuelve el servicio para un JSON con la sintaxis correcta pero sin el campo `kind`?
- [ ] 400
- [x] 422
- [ ] 500
> Se puede leer, pero no encaja con el tipo. 400 queda para el JSON que ni siquiera se puede analizar.

? ¿Por qué los tests usan `oneshot` en lugar de arrancar el servidor?
- [x] Porque el `Router` es un `Service` al que se le pueden enviar peticiones en memoria, sin red ni puertos
- [ ] Porque Axum no permite arrancar servidores en tests
- [ ] Porque `oneshot` es más preciso
> Tests más rápidos, sin puertos ocupados y que pueden ejecutarse en paralelo.
```

## Autoevaluación

- [ ] Explico por qué `AppState` debe ser `Clone` y por qué lleva `Arc` dentro.
- [ ] Sé por qué un *handler* no puede devolver cualquier tipo, sino algo que implemente `IntoResponse`.
- [ ] Entiendo por qué importa el orden de las capas.
- [ ] Puedo añadir una ruta y su test en menos de diez minutos.
- [ ] Ningún detalle interno llega al cliente en un error 500.

## Trampas habituales

- Devolver tipos del dominio como contrato de la API: cualquier cambio interno rompe a los clientes.
- Dejar que los extractores respondan por su cuenta: cada error con un formato distinto.
- Mantener el cerrojo del estado durante un `.await`.
- Mensajes de error de base de datos o trazas de pila en las respuestas 500.
- Olvidar `SIGTERM`: en un contenedor, Ctrl+C no existe.

## Para profundizar

- [Documentación de Axum](https://docs.rs/axum): *Routing*, *Extractors*, *Error handling* y *Middleware*.
- Ejemplos oficiales de Axum: `todos`, `error-handling`, `testing` y `graceful-shutdown`.
- [`tower-http`](https://docs.rs/tower-http): `TraceLayer`, `TimeoutLayer` y `request_id`.
- *Zero To Production in Rust*, capítulos de arranque del servicio y tests de integración.

---

Anterior: [09 · Async con Tokio](09-async-tokio.md) · [Índice](README.md) · Siguiente: [11 · Persistencia con SQLx](11-persistencia-sqlx.md)
