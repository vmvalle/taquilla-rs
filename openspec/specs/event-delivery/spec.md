# event-delivery Specification

## Purpose

Llevar los eventos de la base de datos de cada servicio al bus y a sus consumidores sin perderlos ni aplicarlos dos veces.

## Requirements

### Requirement: Outbox transaccional
Cada cambio de estado de una reserva (reservar, cancelar, caducar) y cada publicación de un espectáculo SHALL escribir su evento en `outbox` en la misma transacción; si la transacción no se confirma, MUST NOT quedar evento.

#### Scenario: Reserva y cancelación
- **WHEN** se reservan plazas con correlación `corr-a`, se repite la petición, falla otra por aforo y después se cancela la primera
- **THEN** el outbox contiene un `SeatsReserved` con `corr-a` y un `BookingCancelled`, y nada de la repetición ni del fallo

#### Scenario: Transacción deshecha
- **WHEN** se encola un evento y la transacción se suelta sin `commit`
- **THEN** el outbox está vacío

### Requirement: Relay ordenado
El relay SHALL publicar los eventos pendientes en el orden en que se escribieron, MUST detenerse en el primer fallo y marcar solo lo publicado, y SHALL terminar su pasada antes de apagarse.

#### Scenario: Bus caído
- **WHEN** hay cinco eventos pendientes, el bus falla, después acepta dos y después todos
- **THEN** quedan cinco, luego tres, luego ninguno, y el bus los recibió en el orden de escritura

### Requirement: Publicación deduplicada
El publicador SHALL usar el id del evento como `Nats-Msg-Id`, de modo que una republicación dentro de la ventana de deduplicación se guarde una sola vez.

#### Scenario: Republicación
- **WHEN** el relay publica otra vez un evento ya publicado
- **THEN** el stream sigue teniendo un único mensaje para ese evento

### Requirement: Consumidor idempotente
Un consumidor SHALL aplicar cada evento una sola vez, registrando su id en `processed_events` en la misma transacción que el efecto; si el efecto falla, MUST NOT quedar registro.

#### Scenario: Duplicado
- **WHEN** el mismo evento llega dos veces al consumidor `tickets`
- **THEN** el efecto ocurre una vez y la segunda entrega es `Duplicate`; otro consumidor lo aplica por su cuenta

#### Scenario: Fallo y reintento
- **WHEN** el *handler* falla y después funciona
- **THEN** tras el fallo no hay efecto ni registro, y el reintento lo aplica

### Requirement: Cartas muertas
Un mensaje ilegible SHALL ir a `taquilla.dlq.<consumidor>` sin reintentos; uno que falla SHALL reintentarse con espera creciente y, al agotar los intentos, ir a la misma cola; ninguno MUST bloquear a los demás.

#### Scenario: Mensaje venenoso primero
- **WHEN** llegan un evento que siempre falla, tres buenos y un JSON roto
- **THEN** los tres buenos se aplican una vez, y la DLQ recibe dos mensajes con motivo «failed 3 times» y «unreadable message»

### Requirement: Consumidor actualizable
Arrancar un consumidor duradero SHALL crearlo si no existe o actualizar su configuración si existe, de modo que un tema añadido a su lista MUST recibirse sin borrar el consumidor.

#### Scenario: Tema nuevo
- **WHEN** el consumidor `booking` ya existía con tres temas y arranca con cuatro
- **THEN** recibe también los mensajes del cuarto tema

### Requirement: Consumo concurrente con límite
Un consumidor SHALL atender a la vez como máximo los eventos que declare su *handler* (uno por defecto), y al apagarse MUST dejar de tomar mensajes y terminar los que tenga en curso.

#### Scenario: Handler lento con límite 4
- **WHEN** hay doce eventos pendientes y el *handler* tarda 100 ms y declara un límite de 4
- **THEN** llega a haber exactamente 4 eventos en curso a la vez, nunca más, y se aplican los doce
