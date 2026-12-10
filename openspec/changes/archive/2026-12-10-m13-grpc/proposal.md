# Proposal

## Why

El núcleo de reservas del módulo 12 no tiene API. `booking` es un servicio interno con un contrato estricto y necesita avisar en tiempo real de la disponibilidad, así que encaja con gRPC. La única puerta pública es un *gateway* REST que valida y traduce a gRPC.

## What Changes

- Crate `taquilla-proto`: `proto/booking.proto` (`taquilla.booking.v1`) y `build.rs` con `tonic-prost-build`, más el descriptor para la reflexión.
- `booking` sirve gRPC: `ReserveTickets`, `GetBooking`, `CancelBooking`, `ConfirmPayment` y `WatchAvailability` (*stream*), con salud (`tonic-health`), reflexión y traza con `x-correlation-id`. `--health` consulta el estado.
- `BookingStore` gana `get`, `cancel`, `confirm_payment` y `availability`. `AvailabilityFeed` (`broadcast`) recibe los cambios de reservas, cancelaciones y expiraciones.
- Dominio: `BookingError::BookingNotFound` y `BookingStatus::check_transition`.
- Nuevo servicio `gateway` (Axum): `POST /bookings`, `GET /bookings/{id}`, `DELETE /bookings/{id}` y `GET /sessions/{id}/availability` (SSE). Plazo de 2 s por llamada y correlación como metadato.
- Traducción de errores dominio → gRPC (`status`) → HTTP (`http_status`).
- CI instala `protoc` y ejecuta los tests gRPC con PostgreSQL.
- Capítulo 13 del curso y nota de evolución en el capítulo 12.

## Capabilities

### New Capabilities
- `booking-grpc`: API gRPC interna de reservas.
- `public-gateway`: API REST pública de reservas.

### Modified Capabilities
- Ninguna.

## Impact

- Dependencias del *workspace*: `tonic`, `tonic-prost`, `tonic-prost-build`, `prost`, `tonic-health`, `tonic-reflection` y `tokio-stream`.
- Herramienta de compilación: `protoc`.
