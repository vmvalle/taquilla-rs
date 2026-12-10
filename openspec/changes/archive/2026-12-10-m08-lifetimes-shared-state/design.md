# Design

## Context

El catálogo (módulo 06) se consulta con un `Filter` con dueño. No hay forma de construirlo a partir de texto libre ni de compartir el catálogo entre hilos.

## Goals / Non-Goals

**Goals:**
- Interpretar una consulta sin copiar el texto.
- Que una consulta inválida sea un error, no un filtro más amplio.
- Compartir el catálogo entre hilos con muchas lecturas simultáneas.

**Non-Goals:**
- Sintaxis con comillas, operadores o rangos de fechas.
- Concurrencia asíncrona (módulo 09) ni cerrojos de Tokio.

## Decisions

- **`TryFrom` en lugar del `From` del plan**: un `kind:` desconocido debe fallar; convertirlo en «cualquier tipo» devolvería resultados no pedidos.
- **Claves en inglés (`city:`, `kind:`)**, coherentes con el JSON y la API REST.
- **Clave con valor vacío como palabra**: `city:` sin valor no borra un filtro anterior.
- **`Cow` en `Query::text`**: sin asignación para cero o una palabra.
- **`std::sync::RwLock`** y no el de Tokio: las secciones críticas son cortas y nunca cruzan un `.await`. Se revisa en el módulo 10.
- **Medición con un ejemplo y no con `criterion`**: el objetivo es la diferencia de orden de magnitud; los *benchmarks* rigurosos llegan en el módulo 17.

## Risks / Trade-offs

- [`expect` ante cerrojos envenenados] → Aceptable en tests y ejemplos; el capítulo explica `PoisonError::into_inner` para servicios.
