# Contrato del grapher — API congelada para el pase de 40 agentes

Este documento es **la** fuente de verdad. Un agente que escribe un archivo de la tabla de
propiedad implementa exactamente estas firmas. Si necesita algo que no está acá, lo resuelve
dentro de su propio archivo (tipo privado, `fn` privada) y **no** toca el archivo de otro.

Estado de partida (HEAD `e8ba96d` + working tree sucio): el grapher vive entero en
`crates/app/src/excalidrawview.rs:1961-2054` (panel), `:2292-2345` (acciones), `:2587-2596`
(teclas), `:2681-2712` (arrastre). El teclado está **arriba** del plot y no se retrae solo.
`metmind-plot` sólo conoce `y = f(x)` muestreada en 240 intervalos fijos y `z = f(x,y)` en
alambre con una cámara ortográfica de dos ángulos.

## Leyes del motor de UI (obligatorias)

1. `max-width/min-width/max-height` con `%` resuelven **0**. `calc()`/`min()` con `%` = `width:0`.
   Todo tamaño se calcula en **px desde Rust**; `width: 100%` pelado sí vale.
2. No hay `align-self`, `flex-basis`, `aspect-ratio`, `gap` en columnas sin `display: flex`,
   `box-shadow` (el painter no lo dibuja), ni scroll horizontal.
3. `margin-left: auto` es no-op. El foco se pinta con **borde** (`dom.nodes[i].focus = true`).
4. Los `aria-label` salen de `dom.nodes[n].el.attrs`; si no hay label, `a11y.rs` anuncia el
   `action` crudo (`"exc:graph-key:sin("`), que es un defecto.
5. Un build por workspace: **siempre** `scripts/dev.sh <cmd>` (toma `flock`). Nunca `cargo` pelado
   ni dos `cargo` en paralelo.

## Propiedad de archivos (un escritor por archivo)

| # | Archivo | Fase |
|---|---|---|
| E1 | `crates/metmind-plot/src/expr.rs` | motores |
| E2 | `crates/metmind-plot/src/sample.rs` | motores |
| E3 | `crates/metmind-plot/src/axes.rs` (nuevo) | motores |
| E4 | `crates/metmind-plot/src/implicit.rs` (nuevo) | motores |
| E5 | `crates/metmind-plot/src/surface.rs` | motores |
| E6 | `crates/metmind-plot/src/source.rs` (nuevo) | motores |
| E7 | `crates/metmind-plot/src/lib.rs` + `src/display.rs` | motores |
| E8 | `crates/metamind-ui/src/scene.rs` | motores |
| U1 | `crates/app/src/grapher/mod.rs` + `camera.rs` (nuevos) | UI-A |
| U2 | `crates/app/src/grapher/keys.rs` (nuevo) | UI-B |
| U3 | `crates/app/src/grapher/panel.rs` (nuevo) | UI-B |
| U4 | `crates/app/src/grapher/actions.rs` (nuevo) | UI-B |
| U5 | `crates/app/src/base.css` (+ `contrast.css` si hace falta) | UI-B |
| U6 | `crates/app/src/rich.rs` | UI-B |

`crates/app/src/excalidrawview.rs` queda **sólo** con el campo `pub grapher: Option<Grapher>`,
la delegación a `grapher::{panel, actions, camera}` y nada de lógica de teclado ni de geometría.
Ese archivo lo edita únicamente el agente de extracción (P2) y, si hace falta, el fixer final.

## `crates/metmind-plot` — API

### `expr.rs` (E1)

```rust
pub enum Func { Sin, Cos, Tan, Asin, Acos, Atan, Sinh, Cosh, Tanh,
                Asinh, Acosh, Atanh, Sqrt, Cbrt, Abs, Ln, Log10, Log2, Exp,
                Floor, Ceil, Round, Sign }
impl Func { pub fn parse(name: &str) -> Option<Func>; pub fn apply(self, v: f64) -> f64; pub fn name(self) -> &'static str }

pub struct Expr { /* privado */ }
impl Expr {
    pub fn parse(src: &str) -> Result<Expr, PlotError>;
    /// Igual que `parse` pero resuelve nombres libres contra `vars` (sliders
    /// `a`, `b`, `k`). Un nombre que no es variable ni función es `PlotError::Expr`.
    pub fn parse_with_vars(src: &str, vars: &std::collections::BTreeMap<String, f64>) -> Result<Expr, PlotError>;
    pub fn eval(&self, x: f64) -> f64;          // y libre = 0
    pub fn eval2(&self, x: f64, y: f64) -> f64;
    /// Variables libres además de `x`/`y`, ordenadas: lo que la UI ofrece como slider.
    pub fn free_vars(&self) -> &std::collections::BTreeSet<String>;
    /// ¿Necesita `y`? Un `z = f(x,y)` con `uses_y() == false` es una superficie de traslación.
    pub fn uses_y(&self) -> bool;
    /// `"y = sin(x)"` → `"sin(x)"`. Acepta `y=`, `z=`, `f(x)=`, `r=`, `x=` y espacios.
    pub fn strip_lhs(src: &str) -> &str;
}
/// Texto que llega del teclado/IME portátil y que el lexer no acepta tal cual.
/// `π→pi`, `×→*`, `÷→/`, `−→-`, `–→-`, `√→` envoltura `sqrt()`, `²→^2`, `³→^3`,
/// `≤→<=`, `≥→>=`, `·→*`, `τ→pi` NO (τ es tau). Lo no-ASCII restante se descarta.
pub fn sanitize(text: &str) -> String;
```

Reglas: `log` **ya no** es `ln` (hoy `expr.rs:55`); `log` es alias de `log10` y `ln` es natural.
`log(b, x)` de dos argumentos existe (`Func::LogBase` no: se resuelve como `ln(x)/ln(b)` en el
parser con un `Op::Div`). `^` sigue asociativo a la derecha. `e` y `pi` son constantes; `e` como
nombre libre no.

### `sample.rs` (E2)

Se conserva **todo** lo que ya está exportado (`display_list`, `display_list_in`,
`display_list_with`, `display_list_from_samples`, `BuiltinSampler`, `Limits`, `Sampler`,
`DEFAULT_MAX_POINTS`). Se agrega:

```rust
/// Muestreo adaptativo con sonda anti-alias: en cada intervalo base compara el punto medio
/// real con la cuerda y subdivide hasta 6 niveles mientras el error > `Limits::max_error_px`.
/// Detecta polos por salto de signo mayor a 4 alturas de ventana (ya existe) y **no** une
/// lados de una asíntota.
pub struct Probe { pub max_error_px: f32, pub max_depth: u8 }
impl Default for Probe { /* 0.5 px, 6 */ }
pub fn explicit_path(expr: &Expr, window: Window, area: [f32; 4], probe: Probe) -> Vec<Vec<[f32; 2]>>;
/// `x = f(t)`, `y = g(t)` en `t ∈ [t0, t1]`.
pub fn parametric_path(x: &Expr, y: &Expr, t: [f64; 2], area: [f32; 4], count: u32) -> Vec<Vec<[f32; 2]>>;
/// `r = f(θ)` en `θ ∈ [0, 2π]`, cerrada si el último punto cae cerca del primero.
pub fn polar_path(r: &Expr, area: [f32; 4], count: u32) -> Vec<Vec<[f32; 2]>>;
```

### `axes.rs` (E3)

```rust
pub struct Tick { pub value: f64, pub px: f32, pub label: String }
pub struct Axes {
    pub x: Vec<Tick>,      // ticks verticales, con `px` en la coordenada x del área
    pub y: Vec<Tick>,      // ticks horizontales, con `px` en la coordenada y del área
    pub zero_x: Option<f32>, pub zero_y: Option<f32>,
    pub step_x: f64, pub step_y: f64,
}
/// Paso 1-2-5 sobre la ventana, apuntando a ~72 px entre ticks, mínimo 3 y máximo 12 ticks
/// por eje. Etiquetas sin ceros de cola (`format_tick`). Con `log` el paso es por décadas.
pub fn ticks(window: Window, area: [f32; 4]) -> Axes;
pub fn ticks_log(window: Window, area: [f32; 4], base: f64) -> Axes;
pub fn format_tick(v: f64) -> String;   // 0 → "0", 1000 → "1000", 0.001 → "0.001", 1e7 → "1e7"
```

### `implicit.rs` (E4)

```rust
/// Marching squares sobre la ventana con resolución `res` por eje (clamp 24..=256), costura de
/// segmentos entre celdas por índice de arista, y **sin** unir lados distintos en una silla.
pub fn contour(expr: &Expr, level: f64, window: Window, area: [f32; 4], res: u32) -> Vec<Vec<[f32; 2]>>;
```

### `surface.rs` (E5)

```rust
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera3 { pub yaw: f64, pub pitch: f64, pub dist: f64, pub ortho: bool }
impl Default for Camera3 { /* yaw 35, pitch 25, dist 4.2, ortho false */ }
impl Camera3 {
    /// Proyección perspectiva (o isométrica si `ortho`) de un punto del mundo [-1,1]³ al área.
    /// `pitch` se recorta a ±85° y `dist` a 1.6..=12.
    pub fn project(&self, p: [f64; 3], area: [f32; 4]) -> [f32; 2];
}

pub struct SurfaceSpec {
    pub expr: String, pub x: [f64; 2], pub y: [f64; 2], pub mesh: u32,
    pub camera: Camera3, pub size: [f32; 2], pub shading: bool,
}
impl Default for SurfaceSpec { /* "x^2 + y^2", -3..3, -3..3, mesh 32, Camera3::default(), [640,360], true */ }

pub struct Quad { pub points: [[f32; 2]; 4], pub color: [u8; 4] }
pub struct Display3 {
    pub quads: Vec<Quad>,        // sólido, de atrás hacia adelante (ya ordenado)
    pub paths: Vec<crate::Polyline>, // alambre, mismo orden
    pub area: [f32; 4],
    pub z_range: [f64; 2],
}
pub fn surface3(spec: &SurfaceSpec) -> Result<Display3, PlotError>;
// Compat (los tests y `rich.rs` de hoy siguen andando):
pub fn surface_display_list(spec: &SurfaceSpec) -> Result<crate::DisplayList, PlotError>;
pub fn surface_display_list_in(spec: &SurfaceSpec, area: [f32; 4]) -> Result<crate::DisplayList, PlotError>;
```

Reglas: painter's algorithm por **profundidad mínima** de los 4 vértices (no centroide); cada
celda de la grilla es **un quad proyectado** (no se triangula: la celda es planar por construcción
en el muestreo); `NaN` rompe la celda (hueco); la normal se calcula por diferencias centrales y
da el color (rampa fría→cálida + Lambert suave), no la altura sola; el alambre usa la misma
cámara y el mismo orden. Tope duro: `mesh ≤ 72` y `mesh² ≤ 5184` celdas.

### `source.rs` (E6)

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind2 { Explicit, Parametric, Polar, Implicit }

pub struct Row { pub kind: Kind2, pub src: String, pub color: [u8; 4], pub width: f32 }
pub struct Source {
    pub rows: Vec<Row>,
    pub window: Option<Window>,
    pub camera: Option<Camera3>,
    pub domain: Option<[[f64; 2]; 2]>,   // `x: -3..3`, `y: -2..2`
    pub mesh: Option<u32>,
    pub errors: Vec<(usize, String)>,    // índice de línea 1-based y motivo
}
/// Un renglón por curva; prefijos: `y=`/`f(x)=` (explícita), `x=`/`y=` en par para paramétrica
/// no: la paramétrica se escribe `(cos(t), sin(t))`, la polar `r = 1 + cos(theta)` con `theta`
/// o `t`, la implícita `x^2 + y^2 = 4`. Directivas: `window: x0..x1, y0..y1`, `x: a..b`,
/// `y: a..b`, `mesh: n`, `yaw: d`, `pitch: d`, `ortho`, `solid`/`wire`.
/// `#` y `//` comentan. Una directiva inválida y un renglón inválido van a `errors`, no abortan
/// el resto.
pub fn parse(text: &str) -> Source;
```

### `lib.rs` + `display.rs` (E7)

`lib.rs`: declarar `mod axes; mod implicit; mod source;` y re-exportar
`Axes, Tick, ticks, ticks_log, format_tick, contour, Camera3, Display3, Quad, surface3, Source, Row, Kind2`
junto con lo que ya exporta. Nada más cambia de comportamiento.

`display.rs`: se agrega `pub struct Poly { pub points: Vec<[f32; 2]>, pub color: [u8; 4] }` y
`#[serde(default)] pub polys: Vec<Poly>` en `DisplayList`, con `pub fn polys(&self) -> &[Poly]`.
`DisplayList::strokes()` sigue igual. `DisplayList` mantiene `Clone + Debug + PartialEq` y
`Serialize/Deserialize` si ya los tiene.

## `crates/metamind-ui/src/scene.rs` (E8)

```rust
Cmd::FillPoly { points: Vec<[f32; 2]>, color: Color }
```

`bounds()` con el rectángulo que encierra los puntos; el pintado con `PathBuilder`
(`move_to` + `line_to` + `close`), `FillRule::Winding`, `anti_alias = true`, recortado por el
`clip` vigente y por el `limit` del damage igual que `Cmd::Stroke`. Un polígono de menos de 3
puntos se ignora. **No** cambia el formato serializado ni el orden de las variantes existentes
(agregar al final).

## `crates/app/src/grapher/` — API

### `mod.rs` (U1) — estado, sin DOM

```rust
pub enum GraphMode { D2, D3 }

#[derive(Clone, Debug, PartialEq)]
pub struct Row { pub src: String, pub error: Option<String> }

pub struct Grapher {
    pub rows: Vec<Row>,
    pub focus: usize,          // fila con el caret
    pub caret: usize,          // byte offset, siempre en char boundary
    pub anchor: usize,         // inicio de la selección (== caret si no hay)
    pub editing: bool,
    pub mode: GraphMode,
    pub collapsed: bool,       // panel entero, deja sólo la barra de título
    pub keys_open: bool,       // **el teclado**; arranca abierto, se retrae con el chevron
    pub keys_page: KeyPage,    // Básico | Funciones | Avanzado
    pub camera: Camera3,
    pub ortho: bool,
    pub solid: bool,
    pub left: Option<f32>, pub top: Option<f32>,
    pub width: Option<f32>, pub height: Option<f32>,
    pub error: Option<String>, // último error de validación (no de fila)
}
impl Default for Grapher { /* "y = sin(x)", keys_open: true, keys_page: Basic, D2, editing: true */ }
impl Grapher {
    pub fn text(&self) -> &str;                  // fila enfocada
    pub fn insert(&mut self, text: &str);        // reemplaza selección; si termina en '(' agrega ')' y deja el caret adentro
    pub fn backspace(&mut self);
    pub fn delete(&mut self);
    pub fn left(&mut self); pub fn right(&mut self);
    pub fn home(&mut self); pub fn end(&mut self);
    pub fn select_all(&mut self);
    pub fn clear_row(&mut self);
    pub fn new_row(&mut self);                   // Enter: confirma y agrega fila debajo
    pub fn focus_row(&mut self, i: usize);
    pub fn next_row(&mut self, dir: i32);
    pub fn set_mode(&mut self, mode: GraphMode); // 2D↔3D reescribe la fuente si el LHS no coincide
    pub fn toggle_keys(&mut self);
    pub fn toggle_collapsed(&mut self);
    pub fn orbit(&mut self, dyaw: f64, dpitch: f64);
    pub fn zoom(&mut self, factor: f64);
    pub fn reset_camera(&mut self);
    pub fn validate(&mut self);                  // corre `metmind_plot::source::parse` y llena `rows[i].error`
    pub fn key_page(&mut self);                  // cicla las tres páginas
}

pub mod actions; pub mod camera; pub mod keys; pub mod panel;
pub use keys::KeyPage;
```

### `keys.rs` (U2) — datos puros, sin DOM

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyPage { Basic, Functions, Advanced }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyKind { Digit, Op, Func, Const, Var, Action }

pub struct Key {
    pub label: &'static str,   // lo que se ve: "log₁₀", "√", "sin⁻¹"
    pub insert: &'static str,  // lo que se tipea: "log10(", "sqrt(", "asin("
    pub aria: &'static str,    // hablado: "logaritmo base diez"
    pub kind: KeyKind,
    pub action: Option<&'static str>, // "back" | "clear" | "page" | "space"
}
/// Teclas de una página para un modo. `wide` = el panel mide ≥ 360 px de ancho útil:
/// entonces la última fila gana las teclas de acción y las etiquetas son las largas.
pub fn rows(mode: GraphMode, page: KeyPage, wide: bool) -> Vec<Vec<Key>>;
pub fn page_label(page: KeyPage) -> &'static str;   // "123", "ƒ(x)", "⋯"
```

Mínimos de contenido (esto es la paridad con Grafito que falta hoy):

- **Básico**: 0-9 `.` `+` `−` `×` `÷` `^` `(` `)` `x` `y` `,` `=` `<` `>` `≤` `≥` `π` `e` `⌫` `C`.
- **Funciones**: `√` `∛` `|x|` `sin` `cos` `tan` `sin⁻¹` `cos⁻¹` `tan⁻¹` `sinh` `cosh` `tanh`
  `ln` `log₁₀` `log₂` `exp` `⌊x⌋` `⌈x⌉` `round` `sign`.
- **Avanzado**: `(cos(t),sin(t))` paramétrica, `r =` polar, `theta`, `t`, `window:`, `x:`,
  `y:`, `mesh:`, `solid`, `wire`, `ortho`, `abs`, `%` no (no está en el lexer), `∞` no.
- En **3D** la página Básico cambia `x`/`y` por `x` e `y` con `z =` al frente y suma
  `yaw`/`pitch` como acciones de órbita.

Cada tecla tiene `aria` no vacío y **distinto** del `action`; un test enumera todas y falla si
alguna repite el label crudo o si `insert` tiene un carácter que el lexer rechaza.

### `panel.rs` (U3) — DOM

```rust
pub fn panel(g: &Grapher, dom: &mut Dom, board: NodeId, info: &mut crate::view::ViewInfo, width: f32, height: f32);
```

Orden vertical **obligatorio** (de arriba hacia abajo):

1. `.exc-grapher-head` — icono, «Graficador», `[2D|3D]`, chevron de plegado, cerrar.
2. `.exc-grapher-tabs` — sólo en 3D: `Sólido|Alambre`, `Orto|Persp`, `↺` cámara, `mesh ±`.
3. `.exc-grapher-expr` — la fila con el caret (`[pre][caret][post]`), una por fila visible (máx 3).
4. `.exc-grapher-plot` — el plot, `height: 0; flex-grow: 1; min-height: 120px; width: 100%`.
5. `.exc-grapher-keys` — **el teclado, debajo del plot**, colapsable por `keys_open`.
6. `.exc-grapher-primary` — «Graficar».
7. `.exc-grapher-error` — cuando `g.error` o una fila tiene error.
8. `.exc-grapher-foot` — «Enter grafica · Shift+Enter otra línea · ← → mueven el caret».

El `<div>` del plot lleva `action("exc:graph-orbit")` en 3D para que arrastrar orbite.

Anchos: `pw = if width < 560 { width - 16 } else { 420.min(width - 32).max(300) }`;
alto por defecto `(height - 120).clamp(300, 620)`; plegado 34 px. Ningún `%` en min/max.

### `actions.rs` (U4)

```rust
/// Devuelve `true` si el comando era del grapher. `command` ya viene sin el prefijo `exc:`.
pub fn run(v: &mut ExcView, command: &str) -> bool;
```
Atiende: `graph`, `graph-close`, `graph-collapse`, `graph-keys`, `graph-page`, `graph-mode:2d|3d`,
`graph-key:<insert>`, `graph-back`, `graph-clear`, `graph-edit`, `graph-apply`, `graph-orbit`,
`graph-solid`, `graph-ortho`, `graph-reset`, `graph-mesh:±1`, `graph-row:<i>`, `graph-newline`.
`graph-key:` recibe el `insert` **crudo** codificado con `%20` para el espacio.

### `camera.rs` (U1)

```rust
pub struct Orbit { pub last: [f32; 2], pub moved: bool }
pub fn begin(g: &Grapher, x: f32, y: f32) -> Orbit;
pub fn drag(g: &mut Grapher, o: &mut Orbit, x: f32, y: f32);   // 0.6°/px, pitch a ±85°
pub fn end(o: Orbit) -> bool;                                  // true si hubo movimiento
```

## Deprecaciones

- `Grapher::expr: String` (público hoy) desaparece: `rows: Vec<Row>`.
- `grapher_edit/text/backspace/collapse/mode/apply/close` se mudan a `Grapher`; en `ExcView`
  quedan sólo envoltorios privados que delegan (o se borran si no tienen llamadores).
- `Kind::Plot(String)`/`Kind::Plot3d(String)` **no** cambian: el fence sigue siendo el contrato
  de la nota. `rich.rs` (U6) puede parsear con `metmind_plot::source::parse`.

## Gate de cierre

```
scripts/dev.sh fmt
scripts/dev.sh clippy
scripts/dev.sh test --workspace
```

Verde y sin warnings nuevos. El binario se instala sólo si el gate está verde.
