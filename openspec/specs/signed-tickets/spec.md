# signed-tickets Specification

## Purpose

Entradas que la puerta puede verificar sin consultar a nadie y que nadie puede falsificar sin la clave.

## Requirements

### Requirement: Código firmado
Cada entrada SHALL tener un código `<id>.<clave>.<firma>` con firma HMAC-SHA256; la verificación MUST ser de tiempo constante y rechazar códigos alterados, mal formados o de claves desconocidas.

#### Scenario: Código alterado
- **WHEN** se cambia el id de la entrada o un dígito de la firma
- **THEN** la verificación falla

### Requirement: Rotación de claves
La primera clave de `TICKETS_KEYS` SHALL firmar y todas MUST verificar; las claves de menos de 32 bytes MUST rechazarse y nunca SHALL mostrarse en `Debug`.

#### Scenario: Clave nueva
- **WHEN** se arranca con `k2,k1`
- **THEN** las entradas nuevas usan `k2` y las firmadas con `k1` siguen siendo válidas

### Requirement: Un solo uso
La validación SHALL admitir una entrada una sola vez, también con lecturas simultáneas: 200 la primera, 409 después, 403 si la firma es falsa y 404 si no existe.

#### Scenario: Dos puertas
- **WHEN** ocho puertas validan la misma entrada a la vez
- **THEN** solo una la admite

### Requirement: Emisión idempotente
Emitir dos veces las entradas de la misma reserva MUST NOT crear entradas nuevas.

#### Scenario: BookingPaid duplicado
- **WHEN** se emiten dos veces las entradas de una reserva de 2 plazas
- **THEN** la segunda vez no se inserta ninguna
