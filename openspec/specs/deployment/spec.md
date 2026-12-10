# deployment Specification

## Purpose

Arrancar el sistema completo con un comando, en imágenes pequeñas, con un CI que bloquee la deuda.

## Requirements

### Requirement: Imagen mínima
El `Dockerfile` SHALL construir cualquiera de los seis servicios con `SERVICE`, cachear las dependencias con `cargo-chef` y producir una imagen sin shell que se ejecute sin privilegios de root.

#### Scenario: Cambio en el código
- **WHEN** solo cambia un fichero `.rs`
- **THEN** la capa de dependencias se reutiliza

### Requirement: Entorno completo
`docker compose up` SHALL arrancar PostgreSQL, NATS, los seis servicios, Prometheus y Jaeger, y cada servicio MUST tener un *healthcheck*.

#### Scenario: Arranque
- **WHEN** se ejecuta `docker compose up -d --build`
- **THEN** los seis servicios llegan a `healthy` y Prometheus los ve `up`

### Requirement: Cadena de suministro
El CI MUST fallar si una dependencia tiene una vulnerabilidad conocida, una licencia no permitida o un origen distinto de crates.io.

#### Scenario: Dependencia vulnerable
- **WHEN** se añade una versión con un aviso de RustSec
- **THEN** el job `deny` falla
