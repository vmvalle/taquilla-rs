# Tasks

## 1. Contrato

- [x] 1.1 Crate `taquilla-proto` con `booking.proto`, `build.rs` y descriptor; verificar que compila con `protoc`

## 2. Servicio booking

- [x] 2.1 `BookingNotFound` y `check_transition` en el dominio
- [x] 2.2 `get`, `cancel`, `confirm_payment` y `availability` en `BookingStore`
- [x] 2.3 `BookingService` con `status`, `AvailabilityFeed` y *stream*; tests unitarios de códigos
- [x] 2.4 `main` con salud, reflexión, traza y `--health`
- [x] 2.5 Tests gRPC con puerto efímero contra PostgreSQL

## 3. Gateway

- [x] 3.1 Rutas REST, SSE, plazos y correlación
- [x] 3.2 Tests contra un servidor gRPC falso
- [x] 3.3 Prueba de punta a punta con `curl` (reserva, repetición, error 422 y SSE)

## 4. CI y curso

- [x] 4.1 `protoc` en CI, tests gRPC en el trabajo `database` y `.sqlx` regenerado
- [x] 4.2 Capítulo 13, glosario, README y nota de evolución; verificar con `course-site sync --check`
