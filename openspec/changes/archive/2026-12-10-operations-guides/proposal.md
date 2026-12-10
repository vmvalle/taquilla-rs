# Proposal

## Why

Víctor pidió documentar al detalle cómo arrancar el proyecto desde cero, ejecutar las pruebas, simular la venta de entradas con carga y monitorizar los resultados y el rendimiento. El README resumía todo eso en un bloque de comandos sin explicar requisitos, orden, salidas esperadas ni qué hacer cuando algo falla, y esa información estaba repartida por los capítulos 11 a 17 y el informe de rendimiento.

## What Changes

- Carpeta nueva `docs/guia/` con seis guías de operación y su índice: puesta en marcha desde cero, arrancar los servicios, ejecutar las pruebas, pruebas de carga, monitorización y rendimiento, y una referencia rápida (puertos, variables, comandos y solución de problemas).
- Cada comando de las guías se ejecutó contra el repositorio; las salidas que muestran son reales.
- El README pasa a ser un mapa: qué es el proyecto, dos formas de arrancarlo en pocos minutos y enlaces a las guías, al curso y a los informes.
- `course-site build` publica las guías en la web, en un grupo «Guías de operación» del menú, y los enlaces entre curso y guías funcionan dentro de la web.
- `bench/load/opening.py` acepta `--session` para simular una apertura de venta sobre cualquier sesión, también con el sistema completo en Docker Compose.

## Capabilities

### New Capabilities
- Ninguna.

### Modified Capabilities
- `course-site`: la web incluye las guías de operación de `docs/guia`.

## Impact

- Documentación, la herramienta `course-site` y una opción nueva en el guion de carga. Ningún servicio cambia.
