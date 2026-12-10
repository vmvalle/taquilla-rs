# Proposal

## Why

Víctor pidió revisar todo el código Rust y comprobar si está optimizado. La revisión midió tres cosas: el listado del catálogo, la apertura de venta y la saga. Dos resultados justifican un cambio: el listado leía y decodificaba el aforo de cada sesión solo para contarlas, y `payments` cobraba de uno en uno aunque cada cobro pasa casi todo su tiempo esperando a la pasarela (200 reservas tardaban 47 s en cobrarse).

## What Changes

- `CatalogRepository::search` devuelve `ShowSummary` (el espectáculo, cuántas sesiones tiene y la primera fecha) en lugar de `Show` completos. En PostgreSQL lo calcula una consulta con `cross join lateral`: dos consultas por página en vez de tres, sin leer la columna `layout`.
- `Handler::concurrency` (1 por defecto): `consumer::run` atiende hasta ese número de eventos a la vez con `for_each_concurrent`. `payments` lo fija con `PAYMENTS_CONCURRENCY` (8 por defecto).
- El *outbox* escribe y publica el JSON sin pasar por `serde_json::Value`; lo mismo al guardar el aforo de las sesiones.
- Curso: retoques mínimos en los capítulos 11, 14 y 17, el informe de rendimiento y la retrospectiva.

## Capabilities

### New Capabilities
- Ninguna.

### Modified Capabilities
- `catalog-persistence`: la búsqueda devuelve resúmenes.
- `event-delivery`: un consumidor puede atender varios eventos a la vez.
- `payment-processing`: los cobros de la saga se hacen en paralelo, con límite.

## Impact

- La API REST no cambia: `ShowDto` ya solo exponía el número de sesiones y la primera fecha.
- Con `concurrency` mayor que 1, dos eventos de la misma reserva pueden aplicarse en cualquier orden. En `payments` es seguro: cada reserva tiene su fila en `charges`, y una devolución que adelanta a su cobro la vuelve a pedir `booking` cuando el `PaymentConfirmed` tardío llega a una reserva cancelada. Los demás consumidores siguen de uno en uno.
- Cada evento en curso ocupa una conexión del *pool* (10): el límite debe quedar por debajo.
