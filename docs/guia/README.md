# Guías de operación

<!-- course: summary="Cómo poner Taquilla en marcha desde cero, arrancar cada servicio, ejecutar todas las pruebas, simular una apertura de venta y vigilar el sistema mientras trabaja." -->

El [curso](../curso/README.md) explica **por qué** el código es como es. Estas guías explican **cómo se usa**: qué instalar, qué comando lanzar, qué deberías ver en pantalla y qué hacer cuando no lo ves. Todos los comandos se han ejecutado contra el repositorio tal como está, y las salidas que aparecen son reales.

## Por dónde empezar

```mermaid
flowchart LR
    A["<b>1 · Puesta en marcha</b><br/>herramientas, .env,<br/>PostgreSQL y NATS,<br/>primera compilación"] --> B["<b>2 · Servicios</b><br/>arrancar los seis<br/>y comprar una entrada"]
    B --> C["<b>3 · Pruebas</b><br/>unitarias, con base,<br/>con NATS y la saga"]
    B --> D["<b>4 · Carga</b><br/>simular una apertura<br/>de venta"]
    D --> E["<b>5 · Monitorización</b><br/>logs, métricas, trazas<br/>y perfiles de CPU"]
    C -.-> F["<b>6 · Referencia</b><br/>puertos, variables,<br/>comandos y problemas"]
    E -.-> F
```

| Guía | Responde a | Tiempo |
|------|-----------|--------|
| [1 · Puesta en marcha desde cero](01-puesta-en-marcha.md) | ¿Qué instalo y cómo sé que funciona? | 20-30 min (casi todo, compilar) |
| [2 · Arrancar los servicios](02-servicios.md) | ¿Cómo arranco cada servicio y cómo compro una entrada de punta a punta? | 15 min |
| [3 · Ejecutar las pruebas](03-pruebas.md) | ¿Qué pruebas hay, qué necesita cada una y cómo reproduzco el CI en local? | 15 min |
| [4 · Pruebas de carga](04-pruebas-de-carga.md) | ¿Cómo simulo una apertura de venta y compruebo que no se sobrevende? | 30 min |
| [5 · Monitorización y rendimiento](05-monitorizacion.md) | ¿Cómo veo qué hace el sistema: logs, Prometheus, Jaeger, NATS, PostgreSQL y perfiles de CPU? | 30 min |
| [6 · Referencia rápida](06-referencia.md) | Puertos, variables de entorno, comandos y solución de problemas, en una página | consulta |

## Dos formas de trabajar

Taquilla se puede ejecutar de dos maneras, y las guías usan las dos:

| | **Nativo** (`cargo run`) | **Todo en Docker** (`docker compose up -d --build`) |
|-|--------------------------|------------------------------------------------------|
| Qué corre en Docker | Solo PostgreSQL y NATS | Todo: infraestructura, los seis servicios, Prometheus y Jaeger |
| Qué necesitas instalar | Rust, `protoc`, Docker | Solo Docker |
| Para qué sirve | Programar, depurar, ejecutar pruebas, medir rendimiento | Ver el sistema completo con métricas y trazas, hacer demos |
| Ciclo de cambio | Segundos (`cargo run` recompila lo que cambió) | Minutos (reconstruye la imagen) |
| Logs | Texto con colores en tu terminal | JSON, con `docker compose logs` |

Si solo quieres **ver funcionar** el sistema, ve directo a [Todo con un comando](02-servicios.md#todo-con-un-comando-docker-compose). Si vas a **seguir el curso**, empieza por la [guía 1](01-puesta-en-marcha.md).

## Convenciones

- Los comandos se lanzan desde la **raíz del repositorio**, salvo que se diga otra cosa.
- `$` no aparece delante de los comandos: puedes copiar el bloque entero. Las salidas van en bloques aparte.
- Los ejemplos usan `curl` y, donde ayuda a leer JSON, [`jq`](https://jqlang.org) (opcional).
- En macOS, `open URL` abre el navegador; en Linux, `xdg-open URL`.
