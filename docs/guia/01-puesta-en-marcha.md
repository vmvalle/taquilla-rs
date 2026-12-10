# 1 · Puesta en marcha desde cero

<!-- course: summary="De una máquina sin nada instalado a Taquilla compilado, con PostgreSQL y NATS en marcha y las pruebas en verde." -->

Esta guía parte de una máquina en la que **no hay nada instalado** y termina con el proyecto compilado, la infraestructura en marcha y las pruebas en verde. Si algo falla por el camino, la sección [Problemas frecuentes](#problemas-frecuentes) recoge los tropiezos habituales.

## El recorrido

```mermaid
flowchart TB
    A["1 · Instalar herramientas<br/>rustup, protoc, Docker"] --> B["2 · Clonar el repositorio"]
    B --> C["3 · Crear .env<br/>desde .env.example"]
    C --> D["4 · Levantar PostgreSQL y NATS<br/>docker compose up -d postgres nats"]
    D --> E["5 · Aplicar las migraciones<br/>sqlx migrate run"]
    E --> F["6 · Compilar<br/>cargo build --workspace"]
    F --> G["7 · Comprobar<br/>cargo test --workspace"]
```

## 1. Herramientas

### Imprescindibles

| Herramienta | Para qué | Versión | Cómo comprobarla |
|-------------|----------|---------|------------------|
| [`rustup`](https://rustup.rs) | Instala y actualiza el compilador de Rust y `cargo` | La que haya; el compilador debe ser **1.95 o posterior** | `rustc --version` |
| `protoc` | Compila los ficheros `.proto` a código Rust (gRPC, capítulo 13) | Cualquiera reciente (probado con la 29) | `protoc --version` |
| Docker con Compose v2 | PostgreSQL, NATS, y el sistema completo con Prometheus y Jaeger | Docker 24 o posterior | `docker compose version` |
| `git` | Clonar el repositorio | Cualquiera reciente | `git --version` |

**Rust.** No hace falta elegir versión: el fichero [`rust-toolchain.toml`](../../rust-toolchain.toml) pide el canal `stable` con `rustfmt` y `clippy`, y `rustup` lo instala solo la primera vez que ejecutas `cargo` dentro del repositorio.

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh   # Linux y macOS
rustup update stable                                             # si ya lo tenías: ponlo al día
```

> [!WARNING]
> Si tu `stable` es antiguo, `cargo` se niega a compilar con un mensaje del estilo `package requires rustc 1.95`. El workspace declara `rust-version = "1.95"`. Se arregla con `rustup update stable`.

**`protoc`.** El crate `taquilla-proto` genera el código gRPC al compilar y necesita el compilador de Protocol Buffers en el `PATH`.

| Sistema | Comando |
|---------|---------|
| macOS | `brew install protobuf` |
| Debian, Ubuntu | `sudo apt install -y protobuf-compiler` |
| Fedora | `sudo dnf install -y protobuf-compiler` |
| Windows | `winget install Google.Protobuf` o `choco install protoc` |
| Cualquiera, sin gestor de paquetes | Descarga `protoc-<versión>-<sistema>.zip` de las [publicaciones de Protocol Buffers](https://github.com/protocolbuffers/protobuf/releases) y copia `bin/protoc` e `include/` a `/usr/local` |

**Docker.** [Docker Desktop](https://www.docker.com/products/docker-desktop/) en macOS y Windows, o [Docker Engine](https://docs.docker.com/engine/install/) con el complemento `compose` en Linux. En macOS también sirven [OrbStack](https://orbstack.dev) y [Colima](https://github.com/abiosoft/colima).

### Según lo que vayas a hacer

| Herramienta | La necesitas para | Instalación |
|-------------|-------------------|-------------|
| `sqlx-cli` 0.9 | Aplicar migraciones a mano, crear la base de las pruebas de carga y regenerar `.sqlx/` tras cambiar SQL | `cargo install sqlx-cli --version "~0.9" --no-default-features --features postgres,rustls --locked` |
| [`oha`](https://github.com/hatoo/oha) | Pruebas de carga HTTP ([guía 4](04-pruebas-de-carga.md)) | `cargo install oha --locked` o `brew install oha` |
| Python 3.9 o posterior | El simulador de apertura de venta `opening.py` (solo biblioteca estándar) | Suele venir instalado |
| `inferno` | Dibujar *flamegraphs* ([guía 5](05-monitorizacion.md#perfilar-la-cpu-flamegraph)) | `cargo install inferno --locked` |
| [`grpcurl`](https://github.com/fullstorydev/grpcurl) | Llamar a `booking` por gRPC desde el terminal | `brew install grpcurl` |
| `jq` | Leer JSON en el terminal | `brew install jq`, `apt install jq` |
| `cargo-deny`, `cargo-llvm-cov` | Reproducir en local los *jobs* `deny` y `coverage` del CI | `cargo install cargo-deny cargo-llvm-cov --locked` |
| JDK 21 y Maven | Solo para la comparación con Spring Boot de [`bench/java-catalog`](../../bench/java-catalog) | `brew install openjdk@21 maven` |
| Node.js 20 | Solo si vas a usar el CLI de OpenSpec (`npm i -g @fission-ai/openspec@2.3.0`) | [nodejs.org](https://nodejs.org) |

`cargo install` compila desde el código fuente: `sqlx-cli` tarda unos cuatro minutos y `oha` otros tantos. Si tienes [`cargo-binstall`](https://github.com/cargo-bins/cargo-binstall), `cargo binstall sqlx-cli oha inferno` descarga binarios ya compilados.

## 2. Clonar

```bash
git clone https://github.com/vmvalle/taquilla-rs.git
cd taquilla-rs
git switch develop      # la rama de integración; master es la última versión publicada
```

## 3. El fichero `.env`

```bash
cp .env.example .env
```

`.env` está en `.gitignore`: es tu configuración local y nunca se sube. Contiene tres variables:

| Variable | Valor de desarrollo | Quién la lee |
|----------|--------------------|--------------|
| `DATABASE_URL` | `postgres://taquilla:taquilla@localhost:5432/taquilla` | Las macros `sqlx::query!` **al compilar**, `sqlx-cli`, y las pruebas `#[sqlx::test]` |
| `NATS_URL` | `nats://localhost:4222` | Las pruebas que usan el bus |
| `TICKETS_KEYS` | `dev:00…ff` (una clave de ejemplo) | El servicio `tickets`, para firmar las entradas |

> [!IMPORTANT]
> `cargo`, `sqlx-cli` y las macros de SQLx leen `.env` por su cuenta. **Los servicios no**: un binario lanzado con `cargo run` solo ve las variables que haya en tu shell. Para cargarlas en la sesión del terminal:
>
> ```bash
> set -a; source .env; set +a
> ```
>
> `set -a` hace que todo lo que se defina a continuación se exporte; `set +a` lo desactiva. Hay que repetirlo en cada terminal nuevo. La tabla completa de variables está en la [referencia](06-referencia.md#variables-de-entorno).

## 4. Infraestructura: PostgreSQL y NATS

```bash
docker compose up -d postgres nats
docker compose ps
```

```text
NAME                     IMAGE                STATUS                    PORTS
taquilla-rs-nats-1       nats:2-alpine        Up 16 seconds (healthy)   0.0.0.0:4222->4222/tcp, 0.0.0.0:8222->8222/tcp, 6222/tcp
taquilla-rs-postgres-1   postgres:17-alpine   Up 16 seconds (healthy)   0.0.0.0:5432->5432/tcp
```

Espera a ver `(healthy)` en los dos. Qué es cada uno:

| Contenedor | Puerto | Qué es | Datos |
|------------|--------|--------|-------|
| `postgres` | 5432 | PostgreSQL 17, base `taquilla`, usuario y contraseña `taquilla` | Volumen `postgres-data` |
| `nats` | 4222 (clientes), 8222 (monitor HTTP) | NATS con JetStream (`-js`), el bus de eventos | Volumen `nats-data` |

Los datos sobreviven a `docker compose down`. Para empezar de cero, `docker compose down -v` borra también los volúmenes.

## 5. Migraciones

El esquema vive en [`migrations/`](../../migrations) (seis ficheros SQL numerados). Hay que aplicarlo **antes de compilar**:

```bash
sqlx migrate run
```

```text
Applied 1/migrate catalog (14.06023ms)
Applied 2/migrate booking (8.666627ms)
Applied 3/migrate session price (2.172244ms)
Applied 4/migrate events (10.469413ms)
Applied 5/migrate saga (9.734731ms)
Applied 6/migrate booking inventory (9.936086ms)
```

> [!CAUTION]
> **El tropiezo más habitual.** Con `DATABASE_URL` en `.env`, las macros `sqlx::query!` comprueban cada consulta contra la base **mientras compilan**. Si la base está vacía, la compilación falla con errores como este:
>
> ```text
> error: error returned from database: relation "outbox" does not exist
> ```
>
> No es un error del código: faltan las migraciones. Tienes dos salidas:
>
> 1. Aplicarlas con `sqlx migrate run` (lo recomendado).
> 2. Compilar **sin base** con `SQLX_OFFLINE=true cargo build --workspace`: las macros leen entonces los metadatos guardados en [`.sqlx/`](../../.sqlx), que es lo que hace el CI. Sirve también si no quieres instalar `sqlx-cli`: los servicios aplican las migraciones al arrancar, así que compilar sin base y arrancar una vez el catálogo con `DATABASE_URL` exportada (`set -a; source .env; set +a; SQLX_OFFLINE=true cargo run -p taquilla-catalog`) deja el esquema creado.

## 6. Compilar

```bash
cargo build --workspace
```

La primera vez descarga y compila unas 400 dependencias (417 paquetes en `Cargo.lock`): entre 3 y 6 minutos según la máquina (3 min 33 s en 4 núcleos). Las siguientes, segundos. El resultado queda en `target/debug/`.

| Comando | Perfil | Cuándo |
|---------|--------|--------|
| `cargo build --workspace` | `dev`: rápido de compilar, con información de depuración; las dependencias van optimizadas (`opt-level = 1`) | Día a día |
| `cargo build --release -p taquilla-catalog` | `release`: LTO completo, una sola unidad de generación de código, sin símbolos. Tarda varios minutos por binario | Medir rendimiento, construir imágenes |
| `cargo build --profile profiling ...` | Como `release`, pero con símbolos | Perfilar ([guía 5](05-monitorizacion.md#perfilar-la-cpu-flamegraph)) |

## 7. Comprobar que todo funciona

```bash
cargo test --workspace                     # pruebas que no necesitan infraestructura
cargo run -p taquilla-catalog              # en un terminal
curl -s localhost:3000/health              # en otro: responde "ok"
curl -s 'localhost:3000/shows?city=madrid' | jq '.items[].title'
```

```text
"Noche de jazz"
"Rock en el Palacio"
...
```

El catálogo arranca **en memoria** si no ve `DATABASE_URL` en el entorno (recuerda: los servicios no leen `.env`). Con la variable exportada, usa PostgreSQL y lo siembra con [`data/seed.json`](../../data/seed.json) si está vacío.

Si has llegado hasta aquí, el entorno está listo. Siguiente paso: [arrancar los seis servicios y comprar una entrada](02-servicios.md).

## Sin instalar Rust: todo en Docker

Si solo quieres ver el sistema en marcha, basta Docker:

```bash
git clone https://github.com/vmvalle/taquilla-rs.git && cd taquilla-rs
docker compose up -d --build      # la primera vez compila todo dentro de Docker: tarda bastantes minutos
```

Los detalles están en [Todo con un comando](02-servicios.md#todo-con-un-comando-docker-compose).

## Problemas frecuentes

| Síntoma | Causa | Arreglo |
|---------|-------|---------|
| `relation "..." does not exist` **al compilar** | `DATABASE_URL` apunta a una base sin migraciones | `sqlx migrate run`, o compila con `SQLX_OFFLINE=true` |
| `error communicating with database` al compilar | `DATABASE_URL` está definida pero PostgreSQL no está en marcha | `docker compose up -d postgres`, o `SQLX_OFFLINE=true` |
| `Could not find protoc` | Falta `protoc` | Instálalo (paso 1) o exporta `PROTOC=/ruta/a/protoc` |
| `package requires rustc 1.95` | Toolchain antiguo | `rustup update stable` |
| `Bind for 0.0.0.0:5432 failed: port is already allocated` | Ya tienes un PostgreSQL local en el 5432 | Para el tuyo, o cambia el puerto publicado en `docker-compose.yml` y en `DATABASE_URL` |
| `missing environment variable DATABASE_URL` al arrancar un servicio | El servicio no lee `.env` | `set -a; source .env; set +a` |
| `Address already in use` | Otro proceso ocupa el puerto (a menudo el mismo servicio en Docker) | `docker compose ps` y para el contenedor, o cambia la dirección con `*_ADDR` |
| Las pruebas `--ignored` fallan con `pool timed out` | PostgreSQL parado, o sin `DATABASE_URL` | `docker compose up -d postgres nats` |
| `clippy` falla en código que no has tocado | Tu `stable` es más antiguo o más nuevo que el del CI y trae otros *lints* | `rustup update stable` |

Más casos, por síntoma, en la [referencia](06-referencia.md#solución-de-problemas).
