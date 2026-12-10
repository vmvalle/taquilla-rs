# performance Specification

## Purpose

Que el rendimiento de Taquilla se pueda medir, reproducir y comparar, y que la venta siga siendo correcta bajo carga.

## Requirements

### Requirement: Benchmarks reproducibles
El dominio SHALL tener *benchmarks* de `criterion` para el *parser* de consultas, la búsqueda y el cálculo de precios, ejecutables con `cargo bench -p taquilla-domain --bench domain`.

#### Scenario: Comparar una optimización
- **WHEN** se ejecuta el grupo `substring`
- **THEN** mide `str::contains` y `memmem::Finder` sobre los mismos 10.000 títulos en el mismo proceso

### Requirement: Búsqueda de texto con un buscador preparado una vez
`Catalog::search` SHALL preparar el buscador de subcadenas una vez por búsqueda y MUST devolver los mismos resultados que antes.

#### Scenario: Mismo resultado
- **WHEN** se busca «jazz» en el catálogo
- **THEN** se obtienen los mismos espectáculos que con `str::contains`

### Requirement: Aceptadas igual a aforo
Bajo carga concurrente por el *gateway*, el número de plazas aceptadas MUST ser exactamente el aforo de la sesión, con cualquier estrategia de reserva.

#### Scenario: Apertura de venta
- **WHEN** 1.000 compradores piden 1 entrada para una sesión de 100 plazas
- **THEN** se aceptan 100 reservas, se rechazan 900 con 409 y la base registra 100 vendidas

### Requirement: Perfilado sin herramientas del sistema
El catálogo SHALL poder perfilarse bajo carga sin `perf`, con un perfil de compilación que conserve los símbolos.

#### Scenario: Flamegraph
- **WHEN** se ejecuta `examples/profile.rs` con carga
- **THEN** escribe pilas *folded* que `inferno-flamegraph` convierte en SVG
