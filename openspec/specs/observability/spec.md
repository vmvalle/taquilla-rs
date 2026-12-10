# observability Specification

## Purpose

Que cada servicio diga qué hace, cuánto tarda y si puede atender, y que una compra se pueda seguir entre servicios.

## Requirements

### Requirement: Configuración validada al arrancar
Cada servicio SHALL leer su configuración de variables de entorno a un `struct` y MUST terminar con un mensaje que nombre la variable si falta una obligatoria. Los secretos MUST NOT aparecer en `Debug` ni en los logs.

#### Scenario: Falta una variable
- **WHEN** `payments` arranca sin `DATABASE_URL`
- **THEN** termina con un error que nombra `DATABASE_URL`

### Requirement: Logs estructurados
Con `LOG_FORMAT=json`, cada línea de log SHALL ser un objeto JSON con los campos del *span* en curso.

#### Scenario: Un mensaje del bus
- **WHEN** un consumidor procesa un evento
- **THEN** sus logs incluyen `consumer`, `subject`, `event_id` y `correlation_id`

### Requirement: Correlación de extremo a extremo
El `correlation_id` de una petición SHALL aparecer en los logs de todos los servicios que intervienen en ella.

#### Scenario: Una compra
- **WHEN** se reserva por el gateway con `x-correlation-id: c-1`
- **THEN** `c-1` aparece en los logs de gateway, booking, payments, tickets y notifications

### Requirement: Sondas
Cada servicio SHALL responder `/health` (vivo), `/ready` (base y bus accesibles; 503 si no) y `/metrics` (formato Prometheus).

#### Scenario: Base caída
- **WHEN** PostgreSQL no responde
- **THEN** `/ready` devuelve 503 y nombra `postgres`, y `/health` sigue en 200

### Requirement: Métricas
Los servicios SHALL publicar peticiones por ruta y código, latencias en histogramas, reservas por resultado, eventos por resultado y tamaño del *outbox*, con etiquetas de valores fijos.

#### Scenario: Ruta con id
- **WHEN** se pide `/bookings/<uuid>/tickets`
- **THEN** la etiqueta `route` vale `/bookings/{id}/tickets`
