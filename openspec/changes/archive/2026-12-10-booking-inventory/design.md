# Design

## Decisiones

- **Booking es dueño del aforo vendido.** El catálogo describe qué se vende (espectáculo, sesiones, aforo, precio); booking lleva cuánto se ha vendido. Ningún servicio escribe en tablas de otro.
- **Transferencia de estado en el evento.** `ShowPublished` lleva lo que booking necesita de cada sesión (id, tipo, aforo, precio base), así booking no consulta al catálogo ni lee sus tablas. Alternativa descartada: que booking pida la sesión por gRPC en cada reserva, que acopla la venta a la disponibilidad del catálogo justo en el pico.
- **Alta idempotente.** `inventory::stock` inserta con `on conflict (session_id) do nothing`: el mismo evento dos veces, o un evento tras la copia de la migración, no reinicia las ventas.
- **El catálogo no necesita las ventas.** Su campo `available` es el aforo publicado; la disponibilidad en vivo llega de booking por el SSE del *gateway*. Por eso no hay un consumidor nuevo en el catálogo.
- **Una migración con copia.** `0006` copia `sessions` (con `sold` y `version`) a `inventory` antes de quitar las columnas, de modo que una base con ventas no pierde nada.
- **Crear o actualizar el consumidor.** `get_or_create_consumer` dejaba igual un consumidor existente, y con él sus temas antiguos: el tema nuevo se habría ignorado sin error. `create_consumer` actualiza la configuración.
- **Compromiso aceptado.** Hasta que llega el evento, una sesión recién publicada no se puede reservar (`SessionNotFound`). En la práctica son milisegundos; el curso lo explica como consistencia eventual.
