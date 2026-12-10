# 13 · gRPC con Tonic

**Fase D · Sistema distribuido** · Tiempo estimado: 12-14 h (dos semanas) · Dificultad para un dev Java: ★★☆

## Objetivo

Definir contratos con Protocol Buffers, implementar un servidor y un cliente gRPC con Tonic, usar *streaming*, traducir errores de dominio a códigos gRPC y exponer el servicio al exterior con un `gateway` REST.

## Conexión con Taquilla

`booking` es un servicio interno y exigente: baja latencia, contrato estricto, observación en tiempo real de la disponibilidad. gRPC encaja. El `gateway` REST (Axum) es la única puerta pública: valida, autentica y traduce a gRPC.

## Lectura mínima

1. README de [Tonic](https://github.com/hyperium/tonic) y su tutorial `helloworld-tutorial.md`; después `routeguide-tutorial.md` para *streaming*. Tonic necesita el compilador `protoc` instalado.
2. Documentación de [Protocol Buffers](https://protobuf.dev) (proto3): tipos, `oneof`, compatibilidad hacia atrás.
3. Guía de códigos de estado de [gRPC](https://grpc.io/docs/guides/status-codes/).
4. Documentación de `tonic-health` y de `tower` (interceptores y capas).
5. Nota de versión: en Tonic 0.14 la generación de código con `prost` pasó a vivir en crates propios (`tonic-prost`, `tonic-prost-build`). Sigue el README de la versión que uses.

## Puente desde Java

| Java | Rust |
|------|------|
| `protoc` + plugin `grpc-java` | `tonic-build` / `tonic-prost-build` desde `build.rs` |
| `ServiceGrpc.ServiceImplBase` | `trait` generado que implementas en tu struct |
| `StreamObserver<T>` | `Stream<Item = Result<T, Status>>` |
| `ServerInterceptor` / `ClientInterceptor` | Interceptores de Tonic o capas `tower` |
| `Status.NOT_FOUND`, etc. | `tonic::Status::not_found(..)` |
| Deadlines (`withDeadlineAfter`) | `Request::set_timeout` y cabecera `grpc-timeout` |
| gRPC health checking | `tonic-health` |

## Concepto → Taquilla

Contrato (`crates/proto/proto/booking.proto`):

```proto
syntax = "proto3";
package taquilla.booking.v1;

service Booking {
  rpc ReservarEntradas(ReservarRequest) returns (Reserva);
  rpc ConfirmarPago(ConfirmarPagoRequest) returns (Reserva);
  rpc CancelarReserva(CancelarRequest) returns (Reserva);
  rpc ObtenerReserva(ObtenerRequest) returns (Reserva);
  rpc ObservarDisponibilidad(ObservarRequest) returns (stream Disponibilidad);
}

message ReservarRequest {
  string sesion_id = 1;
  uint32 cantidad = 2;
  string zona = 3;
  string clave_idempotencia = 4;
}

message Reserva {
  string id = 1;
  string sesion_id = 2;
  uint32 cantidad = 3;
  Estado estado = 4;
  int64 expira_en_unix = 5;
}

enum Estado {
  ESTADO_DESCONOCIDO = 0;
  PENDIENTE = 1;
  PAGADA = 2;
  EMITIDA = 3;
  EXPIRADA = 4;
  CANCELADA = 5;
}

message ObservarRequest { string sesion_id = 1; }
message Disponibilidad { string sesion_id = 1; uint32 disponibles = 2; }
```

Reglas de evolución: nunca reutilices ni renumeres un campo; añade campos nuevos con números nuevos; el valor `0` de un enum significa «desconocido».

Servidor:

```rust
use tonic::{Request, Response, Status};

pub struct BookingSvc {
    pool: sqlx::PgPool,
}

#[tonic::async_trait]
impl booking_server::Booking for BookingSvc {
    async fn reservar_entradas(
        &self,
        req: Request<ReservarRequest>,
    ) -> Result<Response<Reserva>, Status> {
        let r = req.into_inner();
        let sesion: uuid::Uuid = r
            .sesion_id
            .parse()
            .map_err(|_| Status::invalid_argument("sesion_id inválido"))?;

        let reserva = crate::reservar(&self.pool, sesion, r.cantidad as i32, &r.clave_idempotencia)
            .await
            .map_err(Status::from)?; // usa el From<ReservaError> de abajo

        Ok(Response::new(reserva.into()))
    }
    // ... resto de métodos
}
```

Traducción de errores, en un único sitio:

```rust
impl From<ReservaError> for Status {
    fn from(e: ReservaError) -> Self {
        match e {
            ReservaError::SesionNoEncontrada(_) => Status::not_found(e.to_string()),
            ReservaError::CantidadInvalida { .. } => Status::invalid_argument(e.to_string()),
            ReservaError::AforoInsuficiente { .. } => Status::resource_exhausted(e.to_string()),
            ReservaError::TransicionInvalida { .. } => Status::failed_precondition(e.to_string()),
            ReservaError::Almacen(_) => Status::internal("error interno"),
        }
    }
}
```

| `ReservaError` | gRPC | HTTP en el `gateway` |
|----------------|------|----------------------|
| `SesionNoEncontrada` | `NOT_FOUND` | 404 |
| `CantidadInvalida` | `INVALID_ARGUMENT` | 422 |
| `AforoInsuficiente` | `RESOURCE_EXHAUSTED` | 409 |
| `TransicionInvalida` | `FAILED_PRECONDITION` | 409 |
| `Almacen` | `INTERNAL` | 500 (sin detalles) |

*Streaming* de disponibilidad con un canal de difusión:

```rust
type DisponibilidadStream =
    std::pin::Pin<Box<dyn tokio_stream::Stream<Item = Result<Disponibilidad, Status>> + Send>>;

async fn observar_disponibilidad(
    &self,
    req: Request<ObservarRequest>,
) -> Result<Response<Self::ObservarDisponibilidadStream>, Status> {
    let rx = self.cambios.subscribe(); // tokio::sync::broadcast::Receiver<Disponibilidad>
    let flujo = tokio_stream::wrappers::BroadcastStream::new(rx)
        .filter_map(|r| r.ok().map(Ok)); // descarta los mensajes perdidos por retraso
    Ok(Response::new(Box::pin(flujo)))
}
```

(Filtra por `sesion_id` de la petición y requiere `tokio_stream::StreamExt`.)

Servicio de salud y plazos:

```rust
let (mut sanidad, servicio_sanidad) = tonic_health::server::health_reporter();
sanidad.set_serving::<booking_server::BookingServer<BookingSvc>>().await;
```

Cliente en el `gateway`, con tiempo máximo por llamada:

```rust
let mut cliente = BookingClient::connect("http://booking:50051").await?;
let mut peticion = Request::new(ReservarRequest { /* ... */ });
peticion.set_timeout(std::time::Duration::from_secs(2));
let resp = cliente.reservar_entradas(peticion).await.map_err(ApiError::from)?;
```

## Entregable

1. Crate `taquilla-proto` con el `.proto` y un `build.rs` que genere el código. Documenta en el README que hace falta `protoc`.
2. Servicio `booking` gRPC reutilizando el núcleo del módulo 12: `ReservarEntradas`, `ObtenerReserva`, `CancelarReserva` y `ConfirmarPago`.
3. `ObservarDisponibilidad` con *streaming*: cada reserva y cada liberación de plazas emite un mensaje.
4. `From<ReservaError> for Status` y `From<Status> for ApiError` con la tabla anterior.
5. Servicio `gateway` (Axum): `POST /reservas`, `GET /reservas/{id}`, `DELETE /reservas/{id}` y un endpoint SSE que reenvíe el *stream* de disponibilidad. Propaga `x-correlation-id` como *metadata* gRPC.
6. Tests: servidor gRPC en un puerto efímero con cliente real; caso de aforo insuficiente → `RESOURCE_EXHAUSTED` → HTTP 409.
7. Servicio de salud con `tonic-health` y una comprobación en `docker compose`.
8. `git tag m13`.

## Autoevaluación

- [ ] Explicas por qué gRPC usa HTTP/2 y qué ventaja da frente a REST para tráfico interno.
- [ ] Sabes cambiar un contrato `.proto` sin romper a los clientes antiguos.
- [ ] Mapeas errores de dominio a códigos de estado sin filtrar detalles internos.
- [ ] Sabes qué ocurre en el servidor cuando el cliente cancela la llamada o expira el plazo.
- [ ] Puedes depurar con una herramienta externa (por ejemplo `grpcurl`, activando reflexión con `tonic-reflection`).

## Trampas habituales

- Dejar el `build.rs` sin `cargo:rerun-if-changed`, o compilar en CI sin `protoc`.
- Usar `Status::internal` como cajón de sastre: pierdes la semántica que los clientes necesitan.
- *Streams* sin control de retraso: un consumidor lento no debe bloquear a los demás.
- Exponer `booking` directamente a Internet: el contrato interno no es una API pública.

---

Anterior: [12 · Concurrencia y consistencia](12-concurrencia-reservas.md) · [Índice](README.md) · Siguiente: [14 · Eventos y bus de mensajes](14-eventos-bus-outbox.md)
