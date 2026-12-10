# 04 · Gestión de errores

**Fase A · Lenguaje** · Tiempo estimado: 5-6 h · Dificultad para un dev Java: ★★☆

## Objetivo

Diseñar errores de dominio tipados con `Result`, propagarlos con `?`, convertir entre tipos de error y saber cuándo usar `thiserror` (bibliotecas) y `anyhow` (binarios).

## Conexión con Taquilla

Reservar entradas puede fallar de formas que importan al negocio: sesión inexistente, aforo insuficiente, cantidad inválida, transición de estado no permitida. Más adelante cada error se traducirá a un código HTTP (módulo 10) y a un `Status` gRPC (módulo 13). Si los modelas bien ahora, esas traducciones serán un simple `match`.

## Lectura mínima

1. Libro, capítulo 9 (manejo de errores).
2. Rustlings: `error_handling`, `conversions` (la parte de `From`).
3. Effective Rust, ítems 3 y 4 (transformaciones de `Option`/`Result` y errores idiomáticos) e ítem 18 (no hacer `panic`).
4. Documentación de [`thiserror`](https://docs.rs/thiserror) y [`anyhow`](https://docs.rs/anyhow).

## Puente desde Java

| Java | Rust |
|------|------|
| Excepciones comprobadas (`throws`) | `Result<T, E>`: el fallo está en el tipo de retorno |
| Excepciones no comprobadas | `panic!`, reservado para **bugs** y estados imposibles |
| `try / catch` | `match` sobre el `Result`, o propagación con `?` |
| Jerarquía de excepciones | Un `enum` de errores con una variante por causa |
| `Optional` en retornos | `Option<T>` cuando la ausencia no es un error |
| Causa encadenada (`getCause`) | `#[source]` / `#[from]` en `thiserror` |

Diferencia clave: en Rust no se puede ignorar un `Result` sin que el compilador avise (`#[must_use]`).

## Concepto → Taquilla

Errores del dominio (biblioteca, por tanto `thiserror`):

```rust
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ReservaError {
    #[error("la sesión {0} no existe")]
    SesionNoEncontrada(u64),

    #[error("aforo insuficiente: pedidas {pedidas}, disponibles {disponibles}")]
    AforoInsuficiente { pedidas: u32, disponibles: u32 },

    #[error("la cantidad debe estar entre 1 y {max}")]
    CantidadInvalida { max: u32 },

    #[error("transición no permitida de {desde} a {hacia}")]
    TransicionInvalida { desde: String, hacia: &'static str },
}
```

Validación con `?` y errores tempranos:

```rust
pub const MAX_ENTRADAS_POR_RESERVA: u32 = 8;

pub fn validar_cantidad(cantidad: u32) -> Result<u32, ReservaError> {
    if cantidad == 0 || cantidad > MAX_ENTRADAS_POR_RESERVA {
        return Err(ReservaError::CantidadInvalida { max: MAX_ENTRADAS_POR_RESERVA });
    }
    Ok(cantidad)
}

pub fn reservar(disponibles: u32, pedidas: u32) -> Result<u32, ReservaError> {
    let pedidas = validar_cantidad(pedidas)?; // `?` devuelve el error si lo hay
    if pedidas > disponibles {
        return Err(ReservaError::AforoInsuficiente { pedidas, disponibles });
    }
    Ok(disponibles - pedidas)
}
```

Conversión automática con `#[from]` (útil cuando lleguen otros errores):

```rust
#[derive(Debug, Error)]
pub enum CargaCatalogoError {
    #[error("no se pudo leer el fichero")]
    Io(#[from] std::io::Error),
    #[error("JSON inválido")]
    Json(#[from] serde_json::Error),
}
```

Regla práctica:

- **Biblioteca** (`taquilla-domain`): `thiserror` y enums propios, para que quien llama pueda decidir según la causa.
- **Binario** (`main` de un servicio): `anyhow::Result<()>` con `.context("...")`, porque solo importa informar.
- `unwrap()` y `expect()` solo en tests y en invariantes que de verdad no pueden fallar, con un mensaje que explique por qué.

## Entregable

1. Añade `ReservaError` y las funciones de validación a `taquilla-domain`. Sustituye cualquier `panic` o `unwrap` de los módulos anteriores por `Result`.
2. Implementa `FromStr` para un tipo `LineaPeticion` que lea textos como `"pista:2"` y devuelva un error descriptivo si el formato es incorrecto (zona vacía, cantidad no numérica, cantidad fuera de rango).
3. Haz que `Reserva::marcar_pagada` y el resto de transiciones del módulo 03 devuelvan `ReservaError::TransicionInvalida`.
4. Crea un binario `examples/carga_catalogo.rs` con `anyhow` que lea un JSON del disco y muestre un error con contexto si falla.
5. Tests: un caso por variante de error, usando `assert_eq!` o `assert!(matches!(..))`.
6. `git tag m04`.

## Autoevaluación

- [ ] Sabes explicar qué hace `?` exactamente, incluida la llamada a `From::from`.
- [ ] Sabes por qué una biblioteca no debería devolver `anyhow::Error`.
- [ ] Distingues error esperado (`Result`) de bug (`panic`).
- [ ] Todos los mensajes de error se entienden sin mirar el código.
- [ ] No queda ningún `unwrap()` fuera de tests.

## Trampas habituales

- Devolver `Box<dyn Error>` en una biblioteca: quien llama pierde la capacidad de distinguir causas.
- Un único `enum` gigante para todo el sistema: mejor uno por frontera (dominio, persistencia, API), con conversiones `From` entre ellos.
- Tragarse errores con `let _ = ...`.
- Usar `String` como tipo de error: no se puede hacer `match` fiable.

---

Anterior: [03 · Structs, enums y pattern matching](03-structs-enums-dominio.md) · [Índice](README.md) · Siguiente: [05 · Traits y genéricos](05-traits-genericos.md)
