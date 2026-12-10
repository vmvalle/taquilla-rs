# 15 · Saga y servicios consumidores

**Fase D · Sistema distribuido** · Tiempo estimado: 12-14 h (dos semanas) · Dificultad para un dev Java: ★★★

## Objetivo

Completar el flujo de venta con una saga coreografiada: `payments`, `tickets` y `notifications` reaccionan a eventos, `booking` compensa los fallos, las entradas se firman y validan de forma segura, y el sistema se prueba bajo fallos (duplicados, desorden, caídas).

## Conexión con Taquilla

Hasta ahora existe la reserva y el bus. Este módulo cierra el ciclo de negocio: pagar, emitir la entrada con un código QR que no se pueda falsificar y avisar al comprador. También define qué ocurre cuando algo sale mal, que es donde se demuestra la calidad de un sistema distribuido.

## Lectura mínima

1. Patrón [Saga](https://microservices.io/patterns/data/saga.html): coreografía frente a orquestación.
2. Patrón [Idempotent Consumer](https://microservices.io/patterns/communication-style/idempotent-consumer.html).
3. Documentación de los crates [`hmac`](https://docs.rs/hmac) y [`sha2`](https://docs.rs/sha2), y de `qrcode`.
4. Documentación de [`testcontainers`](https://docs.rs/testcontainers) para levantar Postgres y NATS en tests.
5. Effective Rust, ítem 30 (más tipos de test que los unitarios).

## Puente desde Java

| Java | Rust |
|------|------|
| Axon, Temporal, Camunda para sagas | Aquí, coreografía a mano con eventos; para orquestación compleja existen motores externos |
| `javax.crypto.Mac` | Crates `hmac` + `sha2` |
| `MessageDigest.isEqual` (tiempo constante) | `verify_slice` de `hmac` (tiempo constante) |
| Testcontainers (Java) | `testcontainers` (Rust) |
| Awaitility | Bucle con `tokio::time::timeout` y reintentos acotados |

**Coreografía u orquestación.** Con tres servicios y un flujo lineal, la coreografía es suficiente y más sencilla. Si el flujo creciera (reembolsos parciales, múltiples proveedores de pago), un orquestador explícito sería más fácil de razonar.

## Concepto → Taquilla

Tabla de la saga:

| Evento recibido | Quién | Acción | Evento publicado |
|-----------------|-------|--------|------------------|
| `AsientosReservados` | `payments` | Intenta el cobro (simulador del módulo 09) | `PagoConfirmado` o `PagoRechazado` |
| `PagoConfirmado` | `tickets` | Genera entradas firmadas | `EntradaEmitida` |
| `EntradaEmitida` | `booking` | Reserva → `Emitida` | — |
| `PagoRechazado` | `booking` | **Compensación**: cancela y libera aforo | `ReservaCancelada` |
| (reloj) | `booking` | Reserva vencida → `Expirada`, libera aforo | `ReservaExpirada` |
| `EntradaEmitida`, `PagoRechazado`, `ReservaExpirada` | `notifications` | Avisa al comprador | — |

Casos límite que tu diseño debe resolver:

- **Pago tardío:** llega `PagoConfirmado` de una reserva ya `Expirada`. `booking` ignora el evento (transición inválida) y `payments` debe iniciar un reembolso. Decide qué evento lo dispara.
- **Duplicados:** `AsientosReservados` llega dos veces. Debe cobrarse una sola vez (idempotencia por `evento_id` y por `reserva_id`).
- **Desorden:** `PagoRechazado` llega antes de que `booking` haya guardado la reserva. Reintenta con *backoff*; no pierdas el mensaje.
- **Compensación fallida:** liberar aforo debe ser también idempotente (liberar dos veces no suma plazas de más).

**Entrada con código firmado.** El QR contiene el identificador de la entrada y una firma HMAC; la puerta valida sin consultar al comprador y sin poder falsificarlas:

```rust
use hmac::{Hmac, Mac};
use sha2::Sha256;
use uuid::Uuid;

type HmacSha256 = Hmac<Sha256>;

pub fn firmar(clave: &[u8], entrada: Uuid) -> String {
    let mut mac = HmacSha256::new_from_slice(clave).expect("HMAC acepta cualquier longitud de clave");
    mac.update(entrada.as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

pub fn verificar(clave: &[u8], entrada: Uuid, firma_hex: &str) -> bool {
    let Ok(firma) = hex::decode(firma_hex) else { return false };
    let mut mac = HmacSha256::new_from_slice(clave).expect("HMAC acepta cualquier longitud de clave");
    mac.update(entrada.as_bytes());
    mac.verify_slice(&firma).is_ok() // comparación en tiempo constante
}

pub fn contenido_qr(clave: &[u8], entrada: Uuid) -> String {
    format!("{entrada}.{}", firmar(clave, entrada))
}
```

Validación en puerta, de un solo uso y atómica:

```sql
update entradas
   set usada_en = now()
 where id = $1 and usada_en is null
```

Si `rows_affected() == 0`, la entrada no existe o ya se usó: responde «ya utilizada».

La clave de firma viene de configuración o de un gestor de secretos, nunca del código. Rotación: incluye un identificador de clave en el QR para admitir varias claves vigentes.

**Pruebas de resiliencia** con `testcontainers` (Postgres y NATS reales):

1. Publicar el mismo evento cinco veces → un cobro, un conjunto de entradas.
2. Reiniciar `payments` a mitad de un lote → el consumidor duradero continúa sin pérdidas ni duplicados.
3. Inyectar `PagoRechazado` → el aforo vuelve a su valor original y la reserva queda `Cancelada`.
4. Pago tardío tras expiración → reserva sigue `Expirada` y se emite orden de reembolso.

Invariantes que comprobar al final de cada prueba:

```text
entradas emitidas por sesión ≤ capacidad de la sesión
toda reserva en estado terminal (Emitida, Cancelada, Expirada) en ≤ TTL + margen
aforo liberado = suma de reservas Canceladas + Expiradas
```

## Entregable

1. Servicios `payments`, `tickets` y `notifications`, cada uno con su binario, su consumidor duradero y su tabla `eventos_procesados`.
2. `booking` consume `EntradaEmitida` y `PagoRechazado` y aplica las transiciones con idempotencia.
3. Entradas con QR firmado (`qrcode` para la imagen, `hmac` para la firma) y `POST /entradas/validar` de un solo uso.
4. `notifications` registra en un fichero o consola los avisos (o usa un servidor SMTP de pruebas con `lettre`).
5. Las cuatro pruebas de resiliencia anteriores y el test de invariantes.
6. Diagrama de secuencia del flujo feliz y de cada compensación en `docs/saga.md`.
7. `git tag m15`.

## Autoevaluación

- [ ] Sabes explicar por qué una saga no ofrece aislamiento y qué lo sustituye (compensaciones y estados intermedios visibles).
- [ ] Todas las acciones de los consumidores son idempotentes y lo has comprobado con una prueba.
- [ ] Puedes describir qué ocurre si cualquier servicio muere en cualquier punto del flujo.
- [ ] Sabes por qué la verificación de la firma debe ser de tiempo constante.
- [ ] El sistema converge: ninguna reserva queda para siempre en `Pendiente`.

## Trampas habituales

- Compensaciones que dependen de que otro servicio esté disponible en ese momento: deben poder reintentarse.
- Confiar en el orden de entrega entre temas distintos.
- Incluir datos personales en eventos y logs sin necesidad.
- Comparar firmas con `==` en vez de usar la verificación de tiempo constante.

---

Anterior: [14 · Eventos y bus de mensajes](14-eventos-bus-outbox.md) · [Índice](README.md) · Siguiente: [16 · Observabilidad y producción](16-observabilidad-produccion.md)
