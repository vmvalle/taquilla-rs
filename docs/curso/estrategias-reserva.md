# Anexo · Estrategias de reserva medidas

Resultados del ejemplo [`strategies`](../../services/booking/examples/strategies.rs) del [capítulo 12](12-concurrencia-reservas.md). Cada fila lanza 4.000 compras de 1 plaza desde 20 clientes concurrentes; cada cliente envía su siguiente compra cuando recibe la respuesta de la anterior. El *pool* tiene 20 conexiones.

```bash
docker compose up -d postgres
DATABASE_URL=postgres://taquilla:taquilla@localhost:5432/taquilla \
    cargo run --release -p taquilla-booking --example strategies
```

Dos escenarios:

- **hot**: todos quieren la misma sesión de 2.000 plazas. Es una sola fila y el peor caso de contención. La mitad de las compras se rechaza por falta de aforo.
- **spread**: las compras se reparten entre 50 sesiones de 40 plazas.

Medido el 10 de diciembre de 2026 en el contenedor de desarrollo (4 CPU, PostgreSQL 17 en Docker en la misma máquina):

| Escenario | Estrategia | Peticiones/s | p50 | p95 | p99 | Vendidas | Reintentos | Fallidas |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| hot | A · atómica | 1480 | 4,6 ms | 53,9 ms | 105,5 ms | 2000 | 0 | 0 |
| hot | B · pesimista | 1222 | 8,7 ms | 62,9 ms | 103,2 ms | 2000 | 0 | 0 |
| hot | C · optimista | 1124 | 5,1 ms | 75,7 ms | 140,1 ms | 2000 | 2770 | 0 |
| spread | A · atómica | 3776 | 5,0 ms | 9,0 ms | 10,9 ms | 2000 | 0 | 0 |
| spread | B · pesimista | 3855 | 4,6 ms | 9,5 ms | 12,4 ms | 2000 | 0 | 0 |
| spread | C · optimista | 3835 | 4,9 ms | 8,9 ms | 11,0 ms | 2000 | 1 | 0 |

Ninguna estrategia vende de más: las tres venden exactamente las 2.000 plazas. Lo que cambia es el coste.

## Lectura

- **Con contención (hot)**, la atómica es la más rápida. Hace una sola sentencia y mantiene el bloqueo de la fila solo mientras se ejecuta. La pesimista lo mantiene durante dos viajes de ida y vuelta (`select ... for update` y `update`). La optimista no bloquea al leer, pero pierde a menudo: 2.770 reintentos para 2.000 ventas, y la cola de latencia más larga (p99).
- **Sin contención (spread)**, las tres rinden igual. El coste está en la transacción y en los viajes a la base, no en la estrategia. Los reintentos optimistas casi desaparecen.
- Las cifras son de una máquina de desarrollo y sirven para **comparar** estrategias entre sí, no para dimensionar producción. Repite la medición en tu equipo: los valores absolutos cambian, pero el orden suele mantenerse.

## Cuándo elegir cada una

| Estrategia | Elígela cuando | Evítala cuando |
|---|---|---|
| **A · Actualización condicional** | La regla se puede escribir en el `where` (aquí, `sold + n <= capacity`). Es la opción por defecto de Taquilla. | La decisión necesita datos de varias tablas o lógica que no cabe en SQL. |
| **B · `select ... for update`** | Hay que leer varios datos, decidir en Rust y escribir, y la contención es moderada. | Hay mucha contención sobre una fila o la transacción hace algo lento con el bloqueo tomado. |
| **C · Versión optimista** | Los conflictos son raros y no se quiere bloquear al leer (formularios largos, edición). | Hay mucha contención: los reintentos se disparan. Limítalos siempre (`max_retries`). |

En las tres, el *constraint* `inventory_sold_within_capacity` es la última red de seguridad: si alguna se implementara mal, PostgreSQL rechazaría la sobreventa.

---

Volver al [capítulo 12](12-concurrencia-reservas.md) · [Índice](README.md)
