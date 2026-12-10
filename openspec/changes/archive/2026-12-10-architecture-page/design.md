# Design

## Decisiones

- **Un anexo, no un capítulo.** La arquitectura no enseña un concepto de Rust; es un mapa al que volver desde cualquier capítulo. Por eso va con los anexos y no lleva número.
- **Contado desde el código.** Los eventos, sus productores y consumidores, las rutas y los puertos salen de `DomainEvent::subject`, de los `SUBJECTS` de cada consumidor, de los `Router` y de `docker-compose.yml`. Los enlaces usan agujas, así que `course-site sync --check` avisa si el código se mueve.
- **Honestos con la base compartida.** `booking` actualiza `sessions.sold` del catálogo. La página lo dice y explica cómo se separaría en producción, en lugar de presentar una separación de datos que no existe.
- **Diagramas legibles.** El mapa general deja fuera Prometheus, Jaeger y las conexiones a la base, que se explican en texto: con todas las flechas, el diagrama no se lee.
