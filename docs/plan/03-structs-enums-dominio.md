# 03 · Structs, enums y pattern matching

**Fase A · Lenguaje** · Tiempo estimado: 6-8 h · Dificultad para un dev Java: ★★☆

## Objetivo

Modelar el dominio con `struct` y `enum`, usar `match` de forma exhaustiva y representar la máquina de estados de la reserva de forma que los estados imposibles no se puedan construir.

## Conexión con Taquilla

Aquí nace el corazón de Taquilla: espectáculos, sesiones, aforos distintos por tipo y el ciclo de vida de la reserva. Los enums de Rust llevan datos, así que un aforo de cine (butacas) y uno de concierto (zonas) pueden convivir en un único tipo.

## Lectura mínima

1. Libro, capítulos 5 y 6 (structs, enums y `match`) y el capítulo de patrones.
2. Rustlings: `structs`, `enums`, `options`.
3. Effective Rust, ítems 1 y 3 (usar el sistema de tipos para expresar datos; transformaciones de `Option` y `Result`).

## Puente desde Java

| Java | Rust |
|------|------|
| `record` | `struct` con campos y `#[derive(...)]` |
| `enum` simple | `enum` sin datos |
| `sealed interface` + `records` implementadores | `enum` con variantes que llevan datos |
| `switch` con pattern matching (Java 21) | `match`, siempre **exhaustivo** |
| `null` | `Option<T>`: la ausencia se ve en el tipo |
| `equals/hashCode/toString` | `#[derive(PartialEq, Eq, Hash, Debug)]` |
| Constructores | Funciones asociadas, por convención `new` o `desde_*` |

## Concepto → Taquilla

Tipos del catálogo:

```rust
use chrono::{DateTime, Utc};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TipoEspectaculo {
    Concierto,
    Deportivo,
    Cine,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Zona {
    pub nombre: String,
    pub capacidad: u32,
    pub precio_centimos: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Butaca {
    pub fila: u8,
    pub numero: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Aforo {
    General { capacidad: u32 },
    Zonas(Vec<Zona>),
    Butacas(Vec<Butaca>),
}

#[derive(Debug, Clone)]
pub struct Espectaculo {
    pub titulo: String,
    pub tipo: TipoEspectaculo,
    pub ciudad: String,
    pub recinto: String,
}

#[derive(Debug, Clone)]
pub struct Sesion {
    pub inicio: DateTime<Utc>,
    pub aforo: Aforo,
}
```

`match` exhaustivo sobre el aforo:

```rust
impl Aforo {
    pub fn capacidad_total(&self) -> u32 {
        match self {
            Aforo::General { capacidad } => *capacidad,
            Aforo::Zonas(zonas) => zonas.iter().map(|z| z.capacidad).sum(),
            Aforo::Butacas(butacas) => butacas.len() as u32,
        }
    }
}
```

Si mañana añades `Aforo::Mixto`, el compilador marcará todos los `match` que debas actualizar. En Java con `switch` sobre `sealed` obtienes algo parecido; con interfaces abiertas, no.

Ciclo de vida de la reserva como enum con datos:

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EstadoReserva {
    Pendiente { expira_en: DateTime<Utc> },
    Pagada,
    Emitida { entradas: u32 },
    Expirada,
    Cancelada { motivo: String },
}

pub struct Reserva {
    pub estado: EstadoReserva,
    // ... lineas, sesión, etc.
}

#[derive(Debug, PartialEq, Eq)]
pub struct TransicionInvalida {
    pub desde: String,
    pub hacia: &'static str,
}

impl Reserva {
    pub fn marcar_pagada(&mut self) -> Result<(), TransicionInvalida> {
        match self.estado {
            EstadoReserva::Pendiente { .. } => {
                self.estado = EstadoReserva::Pagada;
                Ok(())
            }
            _ => Err(TransicionInvalida {
                desde: format!("{:?}", self.estado),
                hacia: "Pagada",
            }),
        }
    }
}
```

Transiciones válidas del dominio:

| Desde | Hacia |
|-------|-------|
| `Pendiente` | `Pagada`, `Expirada`, `Cancelada` |
| `Pagada` | `Emitida`, `Cancelada` (reembolso) |
| `Emitida`, `Expirada`, `Cancelada` | ninguna (estados terminales) |

## Entregable

1. Implementa los tipos anteriores en `taquilla-domain` (añade `chrono` con la característica `serde` cuando llegues al módulo 06).
2. Implementa `capacidad_total` y los métodos `marcar_pagada`, `expirar`, `cancelar` y `marcar_emitida` respetando la tabla.
3. Un test por cada celda de la tabla de transiciones, válida e inválida. Usa `matches!` o `assert_eq!`.
4. Un ejemplo ejecutable (`examples/demo_dominio.rs`) que cree un concierto con zonas, un cine con butacas y un partido con aforo general, e imprima su capacidad.
5. Reto opcional: modela las transiciones con *typestate* (`Reserva<Pendiente>`, `Reserva<Pagada>`) y compara con el enum. Anota cuándo preferirías cada uno.
6. `git tag m03`.

## Autoevaluación

- [ ] Explicas la diferencia entre `Option<T>` y `null` y has eliminado cualquier valor «mágico» (cadenas vacías, `-1`).
- [ ] Sabes qué hace `#[derive(...)]` y cuándo no se puede derivar un trait.
- [ ] Entiendes por qué `match self.estado` sin enlaces no mueve el valor.
- [ ] Puedes añadir una variante a un enum y dejar que el compilador te guíe.
- [ ] Sabes usar `if let` y `let ... else` para casos con una sola variante de interés.

## Trampas habituales

- Usar un `struct` con un campo `tipo` y muchos `Option` en lugar de un enum con datos: permite estados imposibles.
- Derivar `Clone` en todo «por si acaso»: copias costosas escondidas.
- Escribir `_ =>` en cada `match`: pierdes la exhaustividad, que es justo la ventaja.
- Poner demasiada lógica en los enums: deja las reglas en métodos de `Reserva`.

---

Anterior: [02 · Ownership y borrowing](02-ownership-borrowing.md) · [Índice](README.md) · Siguiente: [04 · Gestión de errores](04-errores.md)
