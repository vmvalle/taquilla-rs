# Glosario español ↔ código

El curso se explica en español y el código está en inglés. Esta tabla relaciona los términos del negocio (los del [caso práctico](../plan/00-caso-practico.md)) con los nombres que verás en el código. Se amplía en cada módulo.

> [!TIP]
> ¿Buscas qué es una biblioteca o una herramienta (Tokio, Axum, SQLx, NATS...) o en qué capítulo se explica un concepto de Rust? Están en el [Mapa de tecnologías](tecnologias.md). Cada capítulo tiene además su propia tabla de vocabulario.

## Negocio

| Español (curso) | Código | Nota |
|-----------------|--------|------|
| Taquilla | `taquilla` | Nombre del producto; se mantiene en los nombres de crate (`taquilla-domain`). |
| Espectáculo | `Show` | Un concierto, un partido o una película. |
| Tipo de espectáculo | `ShowKind` | `Concert`, `Sports`, `Cinema`. |
| Sesión | `Session` | Una función concreta: fecha, recinto y aforo. |
| Recinto | `venue` | Campo de `Show`. |
| Aforo | `Capacity` | General, por zonas o por butacas. |
| Zona | `Zone` | Pista, grada... |
| Butaca | `Seat` | Fila y número. |
| Reserva | `Booking` | Retención temporal de plazas hasta el pago. |
| Estado de la reserva | `BookingStatus` | `Pending`, `Paid`, `Issued`, `Expired`, `Cancelled`. |
| Línea de reserva | `BookingLine` | Zona, cantidad y precio. |
| Entrada | `Ticket` | Se emite tras el pago, con código QR firmado. |
| Dinero, importe | `Money` | Céntimos en un entero, nunca coma flotante. |
| Política de precio | `PricingPolicy` | Fijo, dinámico, abono. |
| Catálogo | `Catalog` | Búsqueda, filtros y paginación. |
| Filtro | `Filter` | Criterios de búsqueda. |
| Error de reserva | `BookingError` | El `ReservaError` del plan original. |
| Precio base | `price` | Campo de `Session`, en `Money`. |
| Repositorio del catálogo | `CatalogRepository` | En memoria (`MemoryRepository`) o en PostgreSQL (`PgRepository`). |
| Almacén de reservas | `BookingStore` | Reserva plazas en PostgreSQL. |
| Estrategia de reserva | `Strategy` | `Atomic`, `Pessimistic`, `Optimistic`. |
| Clave de idempotencia | `idempotency_key` | La misma compra repetida reserva una sola vez. |
| Pasarela (pública) | `gateway` | Servicio REST que traduce a gRPC. |
| Disponibilidad | `Availability` | Plazas libres de una sesión, emitidas en *streaming*. |
| Cupo | `Quota` | Contador atómico de plazas en memoria (capítulo 12). |
| Vendidas | `sold` | Columna de `inventory` (hasta la 1.2.0, de `sessions`). |
| Inventario | `inventory` | Tabla de booking con el aforo, las plazas vendidas y el precio de cada sesión; se llena con `ShowPublished`. |
| Sesión publicada | `PublishedSession` | Lo que `ShowPublished` cuenta de cada sesión: aforo, precio y tipo de espectáculo. |
| Evento de dominio | `DomainEvent` | Mensaje del bus. |
| Sobre (del evento) | `Envelope` | Identificador, versión, correlación y datos. |
| Evento de dominio | `DomainEvent` | `enum` con todo lo que Taquilla anuncia en el bus (capítulo 14). |
| Bandeja de salida | `outbox` | Tabla donde el evento se guarda en la misma transacción que el cambio. |
| Repetidor | `relay` | Tarea que copia el outbox al bus y marca lo publicado. |
| Eventos procesados | `processed_events` | Registro de idempotencia de cada consumidor. |
| Cola de cartas muertas | `taquilla.dlq.<consumidor>` | Mensajes que no se pudieron procesar, para revisarlos a mano. |
| Saga | `saga` | Transacciones locales enlazadas por eventos, con compensaciones (capítulo 15). |
| Compensación | `cancel_in` tras `PaymentRejected` | Transacción que deshace en el negocio un paso anterior. |
| Cobro | `charges` | Una fila por reserva en `payments`: `confirmed`, `rejected` o `refunded`. |
| Reembolso | `RefundRequested`, `PaymentRefunded` | Devolución de un cobro de una reserva que ya no vale. |
| Código de la entrada | `SigningKeys::sign` | `<entrada>.<clave>.<firma HMAC>`, lo que contiene el QR. |
| Aviso | `notifications` | Mensaje al comprador sobre cómo terminó su reserva. |
| Configuración | `Config`, `config::from_env` | `struct` leído de variables de entorno al arrancar (capítulo 16). |
| Secreto | `Secret` | Valor que nunca se imprime: `Debug` muestra `***`. |
| Traza, tramo | *span* | Intervalo con nombre y campos que heredan los logs de dentro. |
| Identificador de correlación | `correlation_id` | Une los logs y trazas de una misma compra en todos los servicios. |
| Sonda de vida / de disponibilidad | `/health`, `/ready` | ¿Está vivo? ¿Puede atender ahora? |
| Métricas | `/metrics` | Contadores, *gauges* e histogramas en formato Prometheus. |
| Banco de pruebas, *benchmark* | `benches/`, `criterion` | Medida repetida de una función, con intervalo de confianza (capítulo 17). |
| Gráfico de llamas | *flamegraph* | Pilas de llamadas muestreadas; la anchura es la proporción de CPU. |
| Apertura de venta | `bench/load/opening.py` | Prueba de carga: muchos compradores a la vez para la misma sesión. |

## Eventos de dominio

| Plan original | Código |
|---------------|--------|
| `EspectaculoPublicado` | `ShowPublished` |
| `AsientosReservados` | `SeatsReserved` |
| `PagoConfirmado` | `PaymentConfirmed` |
| `PagoRechazado` | `PaymentRejected` |
| `EntradaEmitida` | `TicketIssued` |
| `ReservaExpirada` | `BookingExpired` |
| `ReservaCancelada` | `BookingCancelled` |

## Rust ↔ Java (vocabulario básico)

| Rust | Más parecido en Java |
|------|----------------------|
| `let` / `let mut` | variable `final` / variable normal |
| *shadowing* (`let x` repetido) | no hay equivalente: redeclarar en el mismo ámbito es un error |
| `u32`, `usize` | no hay equivalente: enteros sin signo |
| `String` / `&str` | `StringBuilder` / un `String` prestado de solo lectura |
| `struct` | campos de una clase (o un `record`) |
| función asociada (`Venue::new`) | método estático o constructor |
| `&self` / `&mut self` / `self` | `this` para leer / para modificar / consumiendo el objeto |
| `#[derive(...)]` | `equals`, `hashCode`, `toString` generados |
| `Display` / `Debug` | `toString()` para personas / para depurar |
| `match` | `switch` exhaustivo con patrones |
| `panic!` | error no recuperable; no se captura como una excepción |
| crate | artefacto (jar) |
| workspace | proyecto Maven multimódulo |
| `Cargo.toml` | `pom.xml` |
| trait | interface |
| `enum` con datos | `sealed interface` + `record` |
| `Result<T, E>` | excepción comprobada, pero como valor de retorno |
| `Option<T>` | `Optional<T>` (sin `null` posible) |
| `impl` | cuerpo de la clase (métodos) |
| `Send` / `Sync` | no hay equivalente: «se puede mover / compartir entre hilos», comprobado al compilar |
| `AtomicU32` | `AtomicInteger` |
| macro (`println!`) | no hay equivalente: genera código en compilación |
