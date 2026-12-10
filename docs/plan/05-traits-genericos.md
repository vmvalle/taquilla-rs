# 05 · Traits y genéricos

**Fase A · Lenguaje** · Tiempo estimado: 8-10 h · Dificultad para un dev Java: ★★☆

## Objetivo

Definir comportamiento con traits, escribir código genérico, elegir entre despacho estático (`impl Trait`, genéricos) y dinámico (`dyn Trait`), y usar el patrón *newtype* para que el compilador distinga identificadores y cantidades.

## Conexión con Taquilla

Cada tipo de espectáculo tiene su política de precio. Los repositorios deben poder cambiarse (memoria hoy, Postgres en el módulo 11). Y confundir un `SesionId` con un `ReservaId`, o céntimos con euros, es un error muy caro en una plataforma de pagos: los *newtypes* lo convierten en error de compilación.

## Lectura mínima

1. Libro, capítulo 10 (secciones de genéricos y traits) y capítulo 18 (características orientadas a objetos, objetos trait).
2. Rustlings: `generics`, `traits`, `conversions`.
3. Effective Rust, ítems 2, 5, 6, 10 y 12 (comportamiento con tipos, conversiones, newtype, traits estándar, genéricos frente a objetos trait).

## Puente desde Java

| Java | Rust |
|------|------|
| `interface` | `trait` |
| Métodos `default` | Implementaciones por defecto en el trait |
| `class X implements Y` | `impl Y for X` (se puede implementar para tipos ajenos, con la regla de coherencia) |
| Herencia de clases | No existe; se usa composición y traits |
| Genéricos con borrado de tipos | Genéricos **monomorfizados**: sin coste en ejecución |
| Llamada virtual (siempre) | `dyn Trait` solo cuando lo pides; el resto es estático |
| Inyección con Spring | Pasar dependencias por constructor, como genéricos o `Box<dyn Trait>` |
| Wrapper para tipar | `struct Id(Uuid)` con coste cero |

## Concepto → Taquilla

**Newtypes** para identificadores y dinero (sustituyen a los `u64` provisionales):

```rust
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SesionId(pub Uuid);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ReservaId(pub Uuid);

impl std::fmt::Display for SesionId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Dinero {
    centimos: i64, // un solo tipo de moneda por simplicidad
}

impl Dinero {
    pub const fn from_centimos(c: i64) -> Self { Self { centimos: c } }
    pub const fn centimos(self) -> i64 { self.centimos }
    pub fn checked_mul(self, n: u32) -> Option<Self> {
        self.centimos.checked_mul(i64::from(n)).map(Self::from_centimos)
    }
}

impl std::ops::Add for Dinero {
    type Output = Dinero;
    fn add(self, otro: Dinero) -> Dinero { Dinero::from_centimos(self.centimos + otro.centimos) }
}

impl std::iter::Sum for Dinero {
    fn sum<I: Iterator<Item = Dinero>>(iter: I) -> Dinero {
        iter.fold(Dinero::from_centimos(0), |a, b| a + b)
    }
}
```

Con esto, `fn cobrar(reserva: ReservaId, importe: Dinero)` no admite argumentos intercambiados.

**Trait de política de precio** con una implementación por tipo de espectáculo. Se usan puntos básicos (10.000 = 100 %) para no depender de coma flotante en dinero:

```rust
pub trait PoliticaPrecio {
    /// `ocupacion_bp`: ocupación de la sesión en puntos básicos (0..=10_000).
    fn precio_unitario(&self, base: Dinero, ocupacion_bp: u32) -> Dinero;
}

pub struct PrecioFijo;

impl PoliticaPrecio for PrecioFijo {
    fn precio_unitario(&self, base: Dinero, _ocupacion_bp: u32) -> Dinero { base }
}

pub struct PrecioDinamico {
    pub recargo_max_bp: u32, // 5_000 = hasta +50 % con la sala llena
}

impl PoliticaPrecio for PrecioDinamico {
    fn precio_unitario(&self, base: Dinero, ocupacion_bp: u32) -> Dinero {
        let ocupacion = i64::from(ocupacion_bp.min(10_000));
        let recargo = base.centimos() * i64::from(self.recargo_max_bp) * ocupacion / 100_000_000;
        Dinero::from_centimos(base.centimos() + recargo)
    }
}
```

**Despacho estático frente a dinámico:**

```rust
// Estático: se genera una versión por tipo, sin indirección.
pub fn total<P: PoliticaPrecio>(p: &P, base: Dinero, cantidad: u32, ocupacion_bp: u32) -> Option<Dinero> {
    p.precio_unitario(base, ocupacion_bp).checked_mul(cantidad)
}

// Dinámico: una tabla de políticas elegidas en ejecución.
use std::collections::HashMap;
pub type Politicas = HashMap<TipoEspectaculo, Box<dyn PoliticaPrecio + Send + Sync>>;
```

**Repositorio como trait** (síncrono y en memoria por ahora; en el módulo 11 será asíncrono):

```rust
pub trait RepositorioEspectaculos {
    fn guardar(&mut self, id: EspectaculoId, e: Espectaculo);
    fn buscar(&self, id: &EspectaculoId) -> Option<&Espectaculo>;
}
```

Conversiones idiomáticas: implementa `From<Uuid> for SesionId` y `FromStr` para parsear desde el exterior. `TryFrom` cuando la conversión puede fallar.

## Entregable

1. Sustituye los `u64` de identificadores por newtypes con `Uuid` y los céntimos por `Dinero`. Deja que el compilador te indique todos los sitios que cambiar.
2. Implementa `PrecioFijo` (cine), `PrecioDinamico` (concierto) y `PrecioAbono` (deportivo: descuento en puntos básicos si se compran 3 o más sesiones).
3. Escribe `fn calcular_total(politicas: &Politicas, tipo: TipoEspectaculo, ...) -> Result<Dinero, ReservaError>` que use la política adecuada y detecte desbordamiento aritmético.
4. Implementa `RepositorioEspectaculos` con un `HashMap` y escribe una función genérica `publicar<R: RepositorioEspectaculos>(repo: &mut R, ...)`.
5. Test de propiedades o de tabla: con ocupación 0 % el precio dinámico es el base; con 100 % es base más el recargo máximo; nunca baja del precio base.
6. Anota en un comentario cuándo usarías `Box<dyn PoliticaPrecio>` y cuándo un genérico.
7. `git tag m05`.

## Autoevaluación

- [ ] Explicas la diferencia entre `impl Trait` en argumento, en retorno y `dyn Trait`.
- [ ] Sabes por qué `Box<dyn Trait + Send + Sync>` hace falta para compartir entre tareas.
- [ ] Sabes qué es la *regla de coherencia* (no puedes implementar un trait ajeno para un tipo ajeno).
- [ ] Usas `From`/`TryFrom` en vez de funciones sueltas de conversión.
- [ ] Ninguna cantidad de dinero es un `f32` o `f64`.

## Trampas habituales

- Usar `dyn Trait` por reflejo («como una interfaz de Java»): el genérico suele ser más rápido y más simple.
- Exigir `Clone` o `Copy` en genéricos sin necesitarlo.
- Un trait con demasiados métodos: divídelo (ver el principio de segregación de interfaces, que aquí se aplica igual).
- Coma flotante para dinero.

---

Anterior: [04 · Gestión de errores](04-errores.md) · [Índice](README.md) · Siguiente: [06 · Colecciones, iteradores y serde](06-colecciones-iteradores.md)
