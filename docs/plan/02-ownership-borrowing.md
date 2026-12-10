# 02 · Ownership y borrowing

**Fase A · Lenguaje** · Tiempo estimado: 8-10 h · Dificultad para un dev Java: ★★★

## Objetivo

Entender quién es el dueño de cada valor, cuándo se mueve, cuándo se presta y por qué el compilador te lo exige. Este es el módulo que más condiciona el resto del plan.

## Conexión con Taquilla

El cálculo del total de una reserva se invoca muchas veces y no debe copiar las líneas de compra. Además, una reserva *pendiente* no debería poder usarse una vez pagada: lo modelaremos **consumiendo** el valor, de modo que el compilador impida el error.

## Lectura mínima

1. Libro, capítulos 3 y 4 (conceptos básicos y ownership). Hazlo con la [versión interactiva de Brown](https://rust-book.cs.brown.edu) si te cuesta visualizarlo.
2. Rustlings: `move_semantics`, `primitive_types`, `strings`.
3. Effective Rust, ítem 8 (tipos de referencia y puntero).
4. Opcional: la sección de gestión de memoria de Comprehensive Rust, como segunda explicación.

## Puente desde Java

| Java | Rust |
|------|------|
| Las variables de objeto son referencias compartidas y mutables | Un valor tiene **un único dueño**; los demás lo toman prestado |
| El GC libera cuando nadie referencia | El valor se libera (`Drop`) cuando su dueño sale de ámbito |
| Pasar un objeto a un método comparte la referencia | Pasar por valor **mueve** la propiedad; el original deja de ser válido |
| `final` impide reasignar la variable | `mut` es la excepción; `&T` impide mutar a través de la referencia |
| `ConcurrentModificationException` en ejecución | Error de compilación: no se puede mutar mientras hay lectores |
| `String` inmutable, comparte buffers | `String` (dueño, crece) frente a `&str` (vista prestada) |

Regla práctica: **muchos lectores (`&T`) o un solo escritor (`&mut T`), nunca ambos a la vez.**

## Concepto → Taquilla

Cálculo sin copiar (préstamo inmutable sobre un *slice*):

```rust
pub struct Linea {
    pub zona: String,
    pub cantidad: u32,
    pub precio_centimos: u64,
}

pub fn total_centimos(lineas: &[Linea]) -> u64 {
    lineas
        .iter()
        .map(|l| u64::from(l.cantidad) * l.precio_centimos)
        .sum()
}
```

Transición de estado por **movimiento**: pagar consume la reserva pendiente y devuelve otra distinta.

```rust
pub struct ReservaId(pub u64); // temporal; pasará a Uuid en el módulo 05

pub struct ReservaPendiente {
    pub id: ReservaId,
    pub lineas: Vec<Linea>,
}

pub struct ReservaPagada {
    pub id: ReservaId,
    pub lineas: Vec<Linea>,
    pub total_centimos: u64,
}

impl ReservaPendiente {
    pub fn pagar(self) -> ReservaPagada {
        let total = total_centimos(&self.lineas);
        ReservaPagada { id: self.id, lineas: self.lineas, total_centimos: total }
    }
}
```

Tras `let pagada = pendiente.pagar();`, usar `pendiente` es un error de compilación. Una reserva no puede pagarse dos veces porque el valor ya no existe.

## Entregable

1. Añade al crate `taquilla-domain` las estructuras y funciones anteriores.
2. Escribe `pub fn normalizar_codigo(entrada: &str) -> String` (recorta espacios y pasa a mayúsculas) y `pub fn primera_palabra(texto: &str) -> &str`. Explica con un comentario por qué la segunda no necesita anotar lifetimes.
3. **Provoca y arregla a propósito** estos tres errores, copiando el mensaje del compilador en un fichero `docs/errores-ownership.md` con tu explicación:
   - Usar una variable `String` después de moverla (E0382).
   - Dos `&mut` simultáneos sobre el mismo `Vec` (E0499).
   - Función que devuelve `&String` apuntando a una variable local (E0106 o E0515).
4. Tests: total con varias líneas, total con lista vacía, y un test que demuestre que `pagar` conserva el `id`.
5. `git tag m02`.

## Autoevaluación

- [ ] Sabes explicar qué ocurre en memoria con `let b = a;` según `a` sea `i32` o `String`.
- [ ] Sabes cuándo usar `.clone()` y por qué no es la solución por defecto.
- [ ] Distingues `&str`, `String` y `&String`, y eliges el tipo correcto para parámetros.
- [ ] Sabes por qué `fn f(self)` y `fn f(&self)` expresan intenciones distintas.
- [ ] Puedes leer un mensaje de error del borrow checker y localizar el préstamo en conflicto.

## Trampas habituales

- Resolver todo con `.clone()`: compila, pero oculta el problema de diseño.
- Pedir `String` en parámetros cuando basta `&str`.
- Pelear contra el borrow checker en vez de reestructurar: si necesitas mutar y leer a la vez, suele sobrar un paso intermedio.
- Pensar que `&` es «un puntero como en Java»: es un préstamo con reglas, no una referencia libre.

---

Anterior: [01 · Entorno y Cargo](01-entorno-cargo.md) · [Índice](README.md) · Siguiente: [03 · Structs, enums y pattern matching](03-structs-enums-dominio.md)
