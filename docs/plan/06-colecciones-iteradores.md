# 06 · Colecciones, iteradores, closures y serde

**Fase A · Lenguaje** · Tiempo estimado: 6-8 h · Dificultad para un dev Java: ★★☆

## Objetivo

Trabajar con `Vec`, `HashMap` y `HashSet`, encadenar iteradores de forma idiomática, entender los tres tipos de closure y serializar el dominio a JSON con `serde`.

## Conexión con Taquilla

El servicio `catalog` necesita buscar, filtrar y paginar espectáculos, y hablar JSON. Construiremos el catálogo en memoria con esos requisitos. Cuando en el módulo 10 se exponga por HTTP, solo faltará el enrutado.

## Lectura mínima

1. Libro, capítulo 8 (colecciones) y capítulo 13 (closures e iteradores).
2. Rustlings: `vecs`, `hashmaps`, `iterators`.
3. Effective Rust, ítem 9 (preferir transformaciones de iterador a bucles explícitos).
4. Guía de [serde](https://serde.rs): atributos `rename_all`, `skip_serializing_if`, `default`.

## Puente desde Java

| Java | Rust |
|------|------|
| `ArrayList<T>` | `Vec<T>` |
| `HashMap<K,V>`, `HashSet<T>` | `HashMap<K,V>`, `HashSet<T>` (claves con `Hash + Eq`) |
| `Stream<T>` | `Iterator<Item = T>`: perezoso, sin objetos intermedios en el montón |
| `Collectors.toList()` | `.collect::<Vec<_>>()` |
| `Collectors.groupingBy` | `entry().or_default().push(..)` o `itertools` |
| `Optional.map/orElse` | `Option::map`, `unwrap_or`, `unwrap_or_else` |
| Lambdas | Closures con **modo de captura**: `Fn`, `FnMut`, `FnOnce` |
| Jackson | `serde` + `serde_json` con `#[derive(Serialize, Deserialize)]` |

## Concepto → Taquilla

Filtro de búsqueda y función de consulta:

```rust
#[derive(Debug, Default)]
pub struct Filtro {
    pub tipo: Option<TipoEspectaculo>,
    pub ciudad: Option<String>,
    pub texto: Option<String>,
}

pub fn buscar<'a>(catalogo: &'a [Espectaculo], f: &Filtro) -> Vec<&'a Espectaculo> {
    catalogo
        .iter()
        .filter(|e| f.tipo.is_none_or(|t| e.tipo == t))
        .filter(|e| {
            f.ciudad
                .as_deref()
                .is_none_or(|c| e.ciudad.eq_ignore_ascii_case(c))
        })
        .filter(|e| {
            f.texto
                .as_deref()
                .is_none_or(|t| e.titulo.to_lowercase().contains(&t.to_lowercase()))
        })
        .collect()
}
```

Ese `'a` es un adelanto del módulo 08: el resultado **toma prestado** del catálogo, no lo copia.

Agrupar y paginar:

```rust
use std::collections::HashMap;

pub fn por_tipo(catalogo: &[Espectaculo]) -> HashMap<TipoEspectaculo, Vec<&Espectaculo>> {
    let mut grupos: HashMap<_, Vec<_>> = HashMap::new();
    for e in catalogo {
        grupos.entry(e.tipo).or_default().push(e);
    }
    grupos
}

pub fn pagina<T>(items: &[T], numero: usize, tamano: usize) -> &[T] {
    let inicio = numero.saturating_mul(tamano).min(items.len());
    let fin = (inicio + tamano).min(items.len());
    &items[inicio..fin]
}
```

Closures: `|e| e.tipo == t` captura `t` por referencia (`Fn`). Un closure que acumula (`|e| contador += 1`) es `FnMut`. Uno que consume lo capturado (`move || vec`) es `FnOnce`. `move` fuerza a tomar propiedad, imprescindible al enviar closures a otros hilos o tareas.

Serialización con serde:

```rust
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TipoEspectaculo {
    Concierto,
    Deportivo,
    Cine,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Espectaculo {
    pub titulo: String,
    pub tipo: TipoEspectaculo,
    pub ciudad: String,
    pub recinto: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub descripcion: Option<String>,
}
```

(Recuerda que `TipoEspectaculo` también deriva `Clone, Copy, PartialEq, Eq, Hash` del módulo 03.)

Lectura y escritura: `serde_json::from_str::<Vec<Espectaculo>>(&texto)?` y `serde_json::to_string_pretty(&catalogo)?`.

## Entregable

1. Añade `serde` y `serde_json` a `taquilla-domain`. Deriva `Serialize` y `Deserialize` en los tipos del catálogo; `Aforo` debe serializarse con una etiqueta (`#[serde(tag = "tipo")]`) para que el JSON sea legible.
2. Crea `data/seed.json` con al menos 12 espectáculos: 4 conciertos, 4 partidos y 4 películas, repartidos en tres ciudades.
3. Implementa `Catalogo { items: Vec<Espectaculo> }` con `cargar_desde_json`, `buscar`, `por_tipo` y `pagina`.
4. Test de tabla: combinaciones de filtros (tipo, ciudad, texto) con resultados esperados. Prueba también páginas fuera de rango.
5. Reescribe un bucle `for` con acumuladores como cadena de iteradores, y al revés, uno que sea más claro como bucle. Comenta cuál prefieres y por qué.
6. `git tag m06`.

## Autoevaluación

- [ ] Sabes qué diferencia hay entre `iter()`, `iter_mut()` e `into_iter()`.
- [ ] Sabes por qué los iteradores no hacen nada hasta que se consumen (`collect`, `sum`, `for`).
- [ ] Diferencias `Fn`, `FnMut` y `FnOnce` y sabes cuándo hace falta `move`.
- [ ] Puedes añadir un campo opcional al JSON sin romper datos antiguos (`#[serde(default)]`).
- [ ] Sabes por qué una `HashMap` itera en orden no determinista y qué usar si necesitas orden (`BTreeMap`).

## Trampas habituales

- `.collect()` sin tipo: usa la anotación `Vec<_>` o el *turbofish* `collect::<Vec<_>>()`.
- `clone()` dentro de cada `map` para esquivar préstamos.
- Indexar con `[]` y provocar `panic` en rangos inválidos: usa `get(..)` o *slices* acotados.
- Cadenas de iteradores ilegibles: extrae una función con nombre cuando pasen de cuatro o cinco pasos.

---

Anterior: [05 · Traits y genéricos](05-traits-genericos.md) · [Índice](README.md) · Siguiente: [07 · Módulos, tests y calidad](07-modulos-tests.md)
