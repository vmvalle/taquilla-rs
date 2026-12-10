# Design

## Decisiones

- **Añadir, no reescribir.** Las explicaciones existentes son correctas y están enlazadas al código con agujas que la CI comprueba. Lo que faltaba era el escalón anterior. Cada capítulo recibe una sección nueva al principio y diagramas en los puntos donde el texto describía un proceso; el resto no se toca.
- **Una sección de conceptos previos por capítulo, con título propio.** No se llama igual en todos («Por qué async, y qué es Tokio», «Qué es gRPC y por qué aquí», «El problema: dos compradores y una plaza») para que el índice lateral de la web diga de qué trata.
- **Cada tecnología: qué es, qué problema resuelve, a qué se parece en Java.** El lector sabe Java; la comparación con Spring, JPA, Kafka o Micrometer es el atajo más corto. Donde no hay equivalente se dice.
- **Vocabulario en tabla.** Los términos en inglés que el ecosistema no traduce (*future*, *span*, *backpressure*) se definen una vez por capítulo en una tabla a la que volver.
- **Diagramas verificados.** Los 52 diagramas Mermaid se dibujan con la biblioteca real en un navegador antes de publicar; dos que salían ilegibles se simplificaron.
- **Los hechos, del código.** Los valores que aparecen en diagramas y tablas (orden de `acquire_owned` y `recv` en la cola de cobros, espera inicial de 500 ms en los reintentos, ruta del binario en la imagen, columnas de las tablas) se comprobaron contra el código y las migraciones.
- **Un anexo para el mapa completo.** `tecnologias.md` evita repetir en cada capítulo qué es cada crate y sirve de índice inverso: de un nombre al capítulo que lo explica.
