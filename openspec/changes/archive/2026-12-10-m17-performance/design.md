# Design

## Decisiones

- **A/B en el mismo proceso.** Las vCPU compartidas derivan hasta un 30 % entre ejecuciones; una mejora se demuestra con las dos variantes en el mismo *benchmark* (`substring`), no solo con `--baseline`.
- **`Finder<'static>` con `into_owned`.** El iterador de `search` no puede tomar prestada la aguja local; copiarla una vez por búsqueda es barato frente a preparar un buscador por espectáculo.
- **Perfilar sin `perf`.** `pprof` muestrea con una señal de temporizador desde dentro del proceso; el ejemplo escribe pilas *folded* y el SVG lo dibuja `inferno-flamegraph`. La función `flamegraph` de `pprof` arrastra un `quick-xml` vulnerable que `cargo deny` bloquea.
- **`test_before_acquire(false)`.** SQLx ya hace `ping` al devolver cada conexión; el segundo `ping` al sacarla dobla las idas y vueltas sin aportar mucho. Las conexiones ociosas se cierran a los 10 minutos (`idle_timeout`).
- **Corrección bajo carga en Python estándar.** `oha` no puede variar la clave de idempotencia por petición; un script sin dependencias sí, y compara con la base al terminar.
- **Java comparable, no idéntico.** Mismas consultas, mismo JSON y mismo *pool*; solo la lectura. Lo que no se midió está en el informe.
