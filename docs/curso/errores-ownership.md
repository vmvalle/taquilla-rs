# Errores de ownership provocados a propósito

Tres errores clásicos del *borrow checker*, provocados a propósito, con el mensaje real del compilador y su arreglo. Acompaña al capítulo [02 · Ownership y borrowing](02-ownership-borrowing.md).

> [!NOTE]
> Este fichero también es documentación del crate `taquilla-domain` (módulo `ownership_errors`). Cada bloque marcado como `compile_fail` se compila en `cargo test` y **debe fallar con el código de error indicado**; cada arreglo debe compilar y ejecutarse. Si un día Rust cambiara las reglas, el test lo detectaría.

## 1. Usar un `String` después de moverlo (E0382)

```rust,compile_fail,E0382
fn send(code: String) -> usize {
    code.len()
}

fn main() {
    let code = String::from("JAZZ-2026");
    let n = send(code);
    println!("{code} tiene {n} caracteres");
}
```

```text
error[E0382]: borrow of moved value: `code`
 --> a.rs:5:16
  |
3 |     let code = String::from("JAZZ-2026");
  |         ---- move occurs because `code` has type `String`, which does not implement the `Copy` trait
4 |     let n = send(code);
  |                  ---- value moved here
5 |     println!("{code} tiene {n} caracteres");
  |                ^^^^ value borrowed here after move
note: consider changing this parameter type in function `send` to borrow instead if owning the value isn't necessary
help: consider cloning the value if the performance cost is acceptable
```

**Qué pasa.** `send` recibe un `String` por valor, así que la propiedad pasa a la función y se libera al terminar. En Java, pasar un objeto comparte la referencia; aquí la transfiere.

**Arreglo.** El compilador sugiere dos salidas, y la buena es la primera: `send` solo lee, así que debe **tomar prestado** con `&str`. Clonar funcionaría, pero copiaría el texto sin necesidad.

```rust
fn send(code: &str) -> usize {
    code.len()
}

fn main() {
    let code = String::from("JAZZ-2026");
    let n = send(&code); // préstamo: `code` sigue siendo nuestro
    println!("{code} tiene {n} caracteres");
}
```

## 2. Dos préstamos mutables a la vez (E0499)

```rust,compile_fail,E0499
fn main() {
    let mut zones = vec![String::from("floor"), String::from("stand")];
    let first = &mut zones[0];
    let last = &mut zones[1];
    first.push_str(" (A)");
    last.push_str(" (B)");
}
```

```text
error[E0499]: cannot borrow `zones` as mutable more than once at a time
 --> b.rs:4:21
  |
3 |     let first = &mut zones[0];
  |                      ----- first mutable borrow occurs here
4 |     let last = &mut zones[1];
  |                     ^^^^^ second mutable borrow occurs here
5 |     first.push_str(" (A)");
  |     ----- first borrow later used here
  = help: use `.split_at_mut(position)` to obtain two mutable non-overlapping sub-slices
```

**Qué pasa.** `zones[0]` toma prestado **todo el vector** de forma mutable. El compilador no razona sobre índices, así que no sabe que `0` y `1` son elementos distintos. La regla es «un solo escritor o muchos lectores»: así se evitan, entre otras cosas, las `ConcurrentModificationException` de Java, pero en compilación.

**Arreglo.** La pista lo dice: `split_at_mut` divide el slice en dos mitades que no se solapan, y cada una se puede prestar de forma mutable. Otra opción es acabar con un préstamo antes de empezar el siguiente.

```rust
fn main() {
    let mut zones = vec![String::from("floor"), String::from("stand")];
    let (head, tail) = zones.split_at_mut(1);
    head[0].push_str(" (A)");
    tail[0].push_str(" (B)");
    assert_eq!(zones, ["floor (A)", "stand (B)"]);
}
```

## 3. Devolver una referencia a una variable local (E0106 y E0515)

```rust,compile_fail,E0106
fn longest_zone() -> &String {
    let zone = String::from("tribuna norte");
    &zone
}

fn main() {
    println!("{}", longest_zone());
}
```

```text
error[E0106]: missing lifetime specifier
 --> c.rs:1:22
  |
1 | fn longest_zone() -> &String {
  |                      ^ expected named lifetime parameter
  = help: this function's return type contains a borrowed value, but there is no value for it to be borrowed from
help: instead, you are more likely to want to return an owned value
  |
1 + fn longest_zone() -> String {
```

Si intentas «engañar» al compilador inventando un *lifetime*, aparece el error de fondo:

```rust,compile_fail,E0515
fn longest_zone<'a>() -> &'a String {
    let zone = String::from("tribuna norte");
    &zone
}

fn main() {
    println!("{}", longest_zone());
}
```

```text
error[E0515]: cannot return reference to local variable `zone`
 --> d.rs:3:5
  |
3 |     &zone
  |     ^^^^^ returns a reference to data owned by the current function
```

**Qué pasa.** `zone` se libera al salir de la función. Una referencia a ella apuntaría a memoria liberada (un *dangling pointer*). En Java esto no puede ocurrir porque el recolector de basura mantiene vivo el objeto mientras alguien lo referencie; en Rust no hay recolector, así que el compilador lo prohíbe.

**Arreglo.** Devolver el valor con dueño. Mover un `String` al llamante cuesta tres palabras de máquina (puntero, longitud y capacidad), no una copia del texto.

```rust
fn longest_zone() -> String {
    String::from("tribuna norte")
}

fn main() {
    assert_eq!(longest_zone(), "tribuna norte");
}
```

## Resumen

| Error | Regla que rompe | Arreglo idiomático |
|-------|-----------------|--------------------|
| E0382 | Un valor tiene un solo dueño; tras moverlo, el original no es válido | Tomar prestado (`&str`, `&[T]`) en lugar de recibir por valor |
| E0499 | Un solo préstamo mutable a la vez | Separar los préstamos (`split_at_mut`) o acortar su vida |
| E0106 / E0515 | Una referencia no puede sobrevivir a su dueño | Devolver un valor con dueño |
