# Design

## Context

El esquema de `bookings` y la columna `sessions.version` existen desde el módulo 11, igual que el *constraint* `sold_within_capacity`. Las reservas solo existían en memoria (módulos 03 y 09).

## Goals / Non-Goals

**Goals:**
- Ninguna sobreventa con 1.000 compradores simultáneos, con cualquier estrategia.
- Una compra repetida (también en paralelo) reserva una sola vez.
- Comparar las estrategias con cifras reproducibles.

**Non-Goals:**
- API de red del servicio (módulo 13).
- Elegir zona o butaca concreta; la reserva es por cantidad sobre la sesión.

## Decisions

- **La base de datos decide, no la memoria.** Con varias réplicas, un contador en memoria no sirve; `Quota` se queda como ejemplo didáctico.
- **Estrategia A por defecto.** Una sola sentencia comprueba y descuenta; en *read committed* una transacción que esperaba vuelve a evaluar el `where` contra la fila confirmada. `why_not` distingue después sesión inexistente de aforo insuficiente.
- **Precio con la ocupación anterior a la reserva**, devuelta por la propia sentencia que descuenta, sin una lectura extra.
- **Idempotencia en dos pasos.** Consulta previa para el reintento normal; `on conflict do nothing` para dos reintentos simultáneos, que suelta la transacción del perdedor y devuelve sus plazas.
- **`BookingError::Storage(String)`** en vez de envolver `sqlx::Error`: el dominio no depende de la base y el cliente no ve detalles internos.
- **Expiración en una sentencia** con `skip locked` y lotes (`limit`), para varias réplicas sin esperas mutuas.
- **Tests con un *pool* de 20 conexiones**: con uno, cualquier estrategia pasaría por serializar.

## Risks / Trade-offs

- [Reintentos optimistas bajo contención] → `max_retries` acotado; el fallo es `Storage` y el cliente puede reintentar.
- [Precio «desde» para sesiones por zonas] → suficiente hasta que se elija zona; queda como ejercicio.
