# 17 · Rendimiento y cierre

**Fase E · Producción** · Tiempo estimado: 8-10 h · Dificultad para un dev Java: ★★☆

## Objetivo

Medir en lugar de suponer: *benchmarks* de las piezas críticas, prueba de carga del sistema completo, perfilado, ajustes de compilación y una comparación honesta con una implementación equivalente en Java. Cerrar con una retrospectiva y un plan de continuación.

## Conexión con Taquilla

El motivo inicial para aprender Rust era el rendimiento. Aquí compruebas cuánto de esa promesa se cumple en un servicio real y, sobre todo, **dónde no importa**: en Taquilla el cuello de botella probable es Postgres, no el lenguaje. Saber demostrarlo es parte de la formación.

## Lectura mínima

1. [The Rust Performance Book](https://nnethercote.github.io/perf-book/): perfiles de compilación, asignaciones de memoria, tipos y *benchmarking*.
2. Documentación de [`criterion`](https://docs.rs/criterion) y de `cargo flamegraph`.
3. Effective Rust, ítem 20 (no optimices prematuramente).
4. Herramientas de carga: [k6](https://k6.io) u `oha`, para peticiones HTTP concurrentes.
5. Para después del plan: *Rust for Rustaceans* (Jon Gjengset), *Programming Rust* 3.ª edición y *Rust Atomics and Locks* completo.

## Puente desde Java

| Java | Rust |
|------|------|
| JMH | `criterion` |
| JFR, async-profiler | `perf`, `cargo flamegraph`, `samply` |
| Calentamiento de JIT | No existe: el rendimiento es estable desde la primera petición |
| `-Xmx`, pausas de GC | Memoria determinista; sin pausas de recolección |
| Tiempo de arranque de Spring | Arranque en milisegundos |
| Perfiles `-O` de la JVM | `[profile.release]`: `opt-level`, `lto`, `codegen-units`, `panic` |

## Concepto → Taquilla

**Micro-benchmarks** de lo que se ejecuta a menudo y sin I/O:

```rust
use criterion::{black_box, criterion_group, criterion_main, Criterion};

fn bench_parsear(c: &mut Criterion) {
    c.bench_function("parsear consulta", |b| {
        b.iter(|| taquilla_domain::consulta::parsear(black_box("jazz ciudad:Madrid tipo:concierto")))
    });
}

fn bench_buscar(c: &mut Criterion) {
    let catalogo = catalogo_de_prueba(10_000);
    let filtro = Filtro { ciudad: Some("Madrid".into()), ..Default::default() };
    c.bench_function("buscar 10k", |b| b.iter(|| catalogo.buscar(black_box(&filtro))));
}

criterion_group!(benches, bench_parsear, bench_buscar);
criterion_main!(benches);
```

**Perfil de compilación** para producción, a medir antes y después:

```toml
[profile.release]
opt-level = 3
lto = "thin"
codegen-units = 1
panic = "abort"   # binarios más pequeños; ten en cuenta que ya no se puede capturar el pánico
strip = true
```

**Prueba de carga del flujo completo** con k6 (esquema):

```javascript
import http from 'k6/http';
import { check } from 'k6';

export const options = {
  scenarios: {
    apertura_de_venta: {
      executor: 'ramping-arrival-rate',
      startRate: 50, timeUnit: '1s', preAllocatedVUs: 200,
      stages: [{ target: 500, duration: '30s' }, { target: 500, duration: '60s' }],
    },
  },
  thresholds: { http_req_duration: ['p(95)<200'], checks: ['rate>0.99'] },
};

export default function () {
  const r = http.post(`${__ENV.BASE}/reservas`,
    JSON.stringify({ sesion_id: __ENV.SESION, cantidad: 2 }),
    { headers: { 'content-type': 'application/json', 'idempotency-key': `${__VU}-${__ITER}` } });
  check(r, { 'creada o sin aforo': (x) => x.status === 201 || x.status === 409 });
}
```

Criterio de corrección bajo carga: con aforo conocido, el número de reservas aceptadas es **exactamente** el aforo (ver invariantes del módulo 15).

**Comparación con Java.** Implementa el servicio `catalog` (solo lectura: `GET /espectaculos` y `GET /espectaculos/{id}`) en Spring Boot contra el mismo Postgres y los mismos datos. Mide con la misma carga, en la misma máquina y con la misma configuración de recursos:

| Métrica | Rust (Axum) | Java (Spring Boot) |
|---------|-------------|--------------------|
| Tiempo de arranque hasta `ready` | | |
| Memoria en reposo (RSS) | | |
| Memoria bajo carga | | |
| Peticiones por segundo máximas | | |
| Latencia p50 / p95 / p99 | | |
| Tamaño de la imagen Docker | | |
| Líneas de código y tiempo de desarrollo | | |

Interpreta con honestidad: calienta la JVM, ajusta el tamaño de *heap*, usa el mismo tamaño de pool de conexiones y comprueba si el límite lo pone la base de datos. Documenta lo que **no** midió la comparación.

## Entregable

1. `benches/` con al menos tres *benchmarks* (parseo de consultas, búsqueda y cálculo de precios) y una tabla de resultados antes y después de una optimización concreta.
2. Un *flamegraph* de `catalog` bajo carga y un párrafo que explique el punto caliente más ancho.
3. Perfil `release` ajustado y su efecto medido en tamaño de binario y rendimiento.
4. Prueba de carga con k6 u `oha` sobre el `gateway`, con la verificación de «aceptadas = aforo».
5. Tabla de comparación con la versión Java rellena y `docs/informe-rendimiento.md` con conclusiones.
6. `docs/retrospectiva.md`: qué te costó más, qué conceptos de Java echas de menos, qué harías distinto, y qué decisión de diseño te sorprendió.
7. Revisa la **definición de «terminado»** del [caso práctico](00-caso-practico.md) y marca cada punto.
8. `git tag m17` y `git tag v1.0.0`.

## Autoevaluación

- [ ] Sabes distinguir latencia, rendimiento y cola, y por qué el p99 importa más que la media.
- [ ] Puedes explicar un *flamegraph* a otra persona.
- [ ] Sabes qué parte de la mejora viene del lenguaje y qué parte de decisiones de arquitectura.
- [ ] Puedes decir en qué tipo de servicio elegirías Rust y en cuál seguirías con Java, con argumentos.
- [ ] Has leído código ajeno de calidad (por ejemplo `mini-redis`) y has aprendido algo aplicable a Taquilla.

## Trampas habituales

- Comparar un binario `debug` con una JVM caliente.
- Medir en un portátil con otras cargas, sin repetir ni fijar frecuencias.
- Optimizar sin perfil previo.
- Concluir «Rust es X veces más rápido» sin separar el efecto del lenguaje del efecto de la base de datos y la red.

## Qué viene después

| Camino | Recursos |
|--------|----------|
| Dominar el lenguaje | *Rust for Rustaceans*, *Programming Rust* 3.ª ed., Effective Rust completo |
| Concurrencia a fondo | *Rust Atomics and Locks* completo |
| Integrar Rust con tu código Java | JNI o la API de funciones externas de Java (Panama) para un módulo crítico; compara con un servicio aparte |
| Backend de producción | *Zero To Production In Rust* de principio a fin |
| WebAssembly | Rust en navegadores y en entornos *edge* |
| Contribuir | Elige una dependencia de Taquilla (Axum, SQLx, Tonic...) y arregla una incidencia etiquetada para principiantes |

---

Anterior: [16 · Observabilidad y producción](16-observabilidad-produccion.md) · [Índice](README.md) · Siguiente: —
