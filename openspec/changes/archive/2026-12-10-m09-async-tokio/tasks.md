# Tasks

## 1. Pasarela

- [x] 1.1 Crate `services/payments` y dependencias de Tokio en el workspace; verificar que compila sin avisos
- [x] 1.2 `PaymentGateway`, `SimulatedGateway` y `charge_with_timeout`; verificar con tiempo pausado y `advance`

## 2. Cola y expiración

- [x] 2.1 `process_charges` con semáforo, `JoinSet` y resumen; verificar 1 000 cobros con máximo 50 en vuelo
- [x] 2.2 Apagado ordenado con `CancellationToken`; verificar cobros en vuelo terminados y peticiones no iniciadas
- [x] 2.3 `Clock`, `expire_overdue` y `expiration_loop`; verificar con reloj manual y tiempo pausado

## 3. Binario y curso

- [x] 3.1 Binario con Ctrl+C y ejemplo `blocking_runtime`; anotar las salidas reales en el capítulo
- [x] 3.2 Capítulo 09; verificar con `course-site sync --check`
