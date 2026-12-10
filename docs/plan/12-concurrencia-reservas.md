# 12 · Concurrencia y consistencia: reservas sin sobreventa

**Fase C · Datos y consistencia** · Tiempo estimado: 10-12 h · Dificultad para un dev Java: ★★★

## Objetivo

Entender qué garantiza Rust (ausencia de *data races*) y qué **no** garantiza (condiciones de carrera lógicas), y construir el núcleo de `booking`: reservar entradas sin sobreventa bajo carga, con tres estrategias comparadas.

## Conexión con Taquilla

Es el requisito más importante del proyecto: **nunca más entradas que aforo**. Rust impide que dos hilos corrompan la memoria, pero no impide que dos compradores lean «quedan 5 plazas» a la vez y reserven 5 cada uno. Ese problema se resuelve con diseño de datos y transacciones, y es idéntico en Java.

## Lectura mínima

1. Libro, capítulo 16 (concurrencia), prestando atención a `Send` y `Sync`.
2. Effective Rust, ítem 17 (cuidado con el paralelismo con estado compartido).
3. *Rust Atomics and Locks*, capítulos 1 y 2 (conceptos básicos y atómicos), gratis online en [marabos.nl/atomics](https://marabos.nl/atomics/).
4. PostgreSQL: [bloqueos explícitos](https://www.postgresql.org/docs/current/explicit-locking.html) (`FOR UPDATE`, `SKIP LOCKED`) y niveles de aislamiento.
5. Tutorial de Tokio, sección *Shared state*.

## Puente desde Java

| Java | Rust |
|------|------|
| Un `HashMap` compartido sin sincronizar compila y falla en ejecución | Un acceso sin sincronizar **no compila** (`Send`/`Sync`) |
| `synchronized`, `ReentrantLock` | `Mutex<T>`, `RwLock<T>` (el dato vive dentro del cerrojo) |
| `AtomicInteger.compareAndSet` | `AtomicU32::compare_exchange` |
| `SELECT ... FOR UPDATE` en JPA (`@Lock`) | Igual en SQL, escrito a mano con SQLx |
| `@Version` (bloqueo optimista) | Columna `version` y `where version = $n` |
| `ConcurrentHashMap` | `DashMap` (crate) o mapa fragmentado por `Mutex` |

Qué evita el compilador: dos hilos escribiendo a la vez en la misma memoria. Qué **no** evita: «leer, decidir, escribir» entre dos peticiones. Ese patrón (comprobar-y-actuar) es la fuente de la sobreventa.

## Concepto → Taquilla

Tres estrategias para reservar `n` plazas de una sesión. Implementa y compara las tres.

**A. Actualización condicional atómica (la preferida).** Una sola sentencia comprueba y descuenta:

```rust
pub async fn reservar_atomico(
    tx: &mut sqlx::PgConnection,
    sesion: Uuid,
    n: i32,
) -> Result<(), ReservaError> {
    let filas = sqlx::query!(
        "update sesiones
            set vendidas = vendidas + $2
          where id = $1 and vendidas + $2 <= capacidad",
        sesion,
        n
    )
    .execute(tx)
    .await
    .map_err(ReservaError::almacen)?
    .rows_affected();

    if filas == 0 {
        // O la sesión no existe, o no hay plazas: distínguelo con una consulta de apoyo.
        return Err(ReservaError::AforoInsuficiente { pedidas: n as u32, disponibles: 0 });
    }
    Ok(())
}
```

**B. Bloqueo pesimista de la fila.** Más flexible si necesitas leer varios datos antes de decidir:

```rust
let fila = sqlx::query!(
    "select capacidad, vendidas from sesiones where id = $1 for update",
    sesion
)
.fetch_one(&mut *tx)
.await?;
if fila.vendidas + n > fila.capacidad { /* AforoInsuficiente */ }
sqlx::query!("update sesiones set vendidas = vendidas + $2 where id = $1", sesion, n)
    .execute(&mut *tx)
    .await?;
```

**C. Bloqueo optimista con versión.** Reintentas si otra transacción modificó la fila:

```sql
update sesiones set vendidas = vendidas + $2, version = version + 1
 where id = $1 and version = $3 and vendidas + $2 <= capacidad
```

**Butacas numeradas (cine):** una tabla `butacas_reservadas` con `unique (sesion_id, fila, numero)`. El conflicto aparece como violación de unicidad, que se traduce a un error de dominio:

```rust
match sqlx::query!(/* insert ... */).execute(&mut *tx).await {
    Err(sqlx::Error::Database(e)) if e.is_unique_violation() => {
        Err(ReservaError::ButacaOcupada)
    }
    otro => otro.map(|_| ()).map_err(ReservaError::almacen),
}
```

**Versión en memoria** (para entender los tipos): un `Mutex` por sesión en un mapa. Verás por qué es un cuello de botella y por qué el compilador te obliga a no tener el cerrojo a través de un `.await` con `std::sync::Mutex`.

```rust
use std::sync::atomic::{AtomicU32, Ordering};

pub struct Cupo { restante: AtomicU32 }

impl Cupo {
    pub fn tomar(&self, n: u32) -> bool {
        self.restante
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |r| r.checked_sub(n))
            .is_ok()
    }
}
```

`fetch_update` repite el ciclo comparar-e-intercambiar hasta acertar o hasta que la función devuelva `None` (no queda cupo).

**El test que lo demuestra todo:**

```rust
#[sqlx::test(migrations = "../../migrations")]
async fn mil_compradores_cien_plazas(pool: PgPool) -> sqlx::Result<()> {
    let sesion = crear_sesion(&pool, 100).await;
    let mut tareas = tokio::task::JoinSet::new();

    for _ in 0..1000 {
        let pool = pool.clone();
        tareas.spawn(async move { reservar(&pool, sesion, 1).await });
    }

    let mut ok = 0;
    while let Some(res) = tareas.join_next().await {
        if res.expect("la tarea no debe fallar").is_ok() {
            ok += 1;
        }
    }
    assert_eq!(ok, 100, "ni una entrada de más ni de menos");
    Ok(())
}
```

## Entregable

0. Amplía `ReservaError` con una variante `Almacen(String)` y una función `ReservaError::almacen(e: sqlx::Error)` que convierta los fallos de base de datos sin exponer detalles internos. Los usan los fragmentos de este módulo y el módulo 13.
1. En `services/booking` (aún sin gRPC), una función `reservar(pool, sesion, cantidad, clave_idempotencia)` que en **una transacción** descuente aforo, inserte la reserva `Pendiente` con caducidad y devuelva `ReservaId`.
2. Implementa las estrategias A y B y, opcionalmente, C. Un parámetro de configuración elige la activa.
3. Idempotencia: si llega dos veces la misma `clave_idempotencia`, la segunda devuelve la reserva ya creada, sin descontar de nuevo (usa el `unique` de la columna y `on conflict`).
4. El test de 1.000 compradores y 100 plazas pasa con cada estrategia, y también con `cantidad` variable entre 1 y 4.
5. Tabla de resultados en `docs/estrategias-reserva.md`: reservas por segundo, p95 de latencia, reintentos y cuándo elegirías cada una.
6. Expiración real: `liberar_vencidas(pool, ahora)` que marque como `Expirada` y devuelva el aforo, ejecutada por el bucle del módulo 09. Test: tras expirar, vuelven a caber compradores.
7. `git tag m12`.

## Autoevaluación

- [ ] Explicas la diferencia entre *data race* y *condición de carrera lógica*.
- [ ] Sabes por qué la estrategia A no necesita bloquear explícitamente y qué garantiza Postgres en ese `update`.
- [ ] Sabes qué hace `SKIP LOCKED` y cuándo es útil (lo usarás en el módulo 14).
- [ ] Sabes cuándo un `AtomicU32` basta y cuándo necesitas un `Mutex`.
- [ ] Puedes explicar qué ordenamiento de memoria (`Ordering`) has elegido y por qué.

## Trampas habituales

- Leer la disponibilidad, decidir en Rust y luego escribir: es la receta de la sobreventa.
- Pool de conexiones más pequeño que la concurrencia del test: la prueba pasa «por serializar» y no revela el problema real. Varía el tamaño del pool.
- Reintentar sin límite en el bloqueo optimista.
- Usar `Ordering::Relaxed` por costumbre sin razonarlo.

---

Anterior: [11 · Persistencia con SQLx](11-persistencia-sqlx.md) · [Índice](README.md) · Siguiente: [13 · gRPC con Tonic](13-grpc-tonic.md)
