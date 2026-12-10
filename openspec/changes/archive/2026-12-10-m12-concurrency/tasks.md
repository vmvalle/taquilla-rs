# Tasks

## 1. Modelo

- [x] 1.1 `Session::price`, migración `0003_session_price.sql` y precio en la API y el repositorio del catálogo; verificar los tests del catálogo
- [x] 1.2 `BookingError::Storage`

## 2. Reservas

- [x] 2.1 `Quota` con `AtomicU32::try_update` y el test de carrera lógica
- [x] 2.2 `BookingStore::reserve` con las estrategias A, B y C
- [x] 2.3 Idempotencia con `on conflict`; verificar reintentos simultáneos
- [x] 2.4 `release_expired` con `skip locked` y `expiration_loop`; binario del servicio

## 3. Pruebas y medidas

- [x] 3.1 Tests de 1.000 compradores con cada estrategia y cantidades variables
- [x] 3.2 Ejemplo `strategies` y anexo con las medidas
- [x] 3.3 CI: tests de concurrencia en el trabajo `database`; `.sqlx` regenerado

## 4. Curso

- [x] 4.1 Capítulo 12, anexo, glosario y notas de evolución; verificar con `course-site sync --check`
