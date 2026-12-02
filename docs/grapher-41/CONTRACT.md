# Grapher 41 — contrato congelado (multi-ventana, paridad Grafito, UI/UX)

Este documento manda. Un agente que escribe un archivo de la tabla de propiedad implementa
**exactamente** estas firmas y estos strings de comando. Si necesita algo que no está acá, lo
resuelve privado dentro de su archivo y lo reporta; no toca el archivo de otro.

## Pedido del operador (textual, 28-11-2026)

1. «mejores a tope el graficador, los botones están todos rotos».
2. «les falta un montón de funciones al teclado que el programa mío de grafito sí lo tiene:
   agregá para 2D, 3D y todo lo que tiene grafito, paridad total».
3. «el teclado debe estar abajo del gráfico».
4. «el texto de “Enter grafica” y esa mierda quitalo, mucho texto al pedo».
5. «el teclado se debe poder ocultar».
6. «la graficadora se debe poder mover de lugar, aunque está bien que tenga puntos de anclaje en
   las esquinas».
7. «me gustaría poder tener varias instancias, para que el profesor o el alumno pueda dibujar
   varios tipos de gráfica».
8. «mejorá la UI/UX, la interfaz, todo sin límite».

## Estado de partida (HEAD 863bfe2, verificado)

- `crates/app/src/grapher/{mod,camera,keys,panel,actions}.rs` (3267 LOC) ya existe: teclado **abajo**
  del plot, `keys_open`, 3 páginas (72/78 teclas), 18 comandos `exc:graph-*`, un solo grip de
  resize. `scripts/dev.sh check --workspace --all-targets` verde; 6 tests verdes.
- Una sola instancia: `ExcView { grapher: Option<Grapher> }` (`excalidrawview.rs:360`).
- Falta: multi-instancia, 8 anclas, zoom/pan 2D, análisis (derivada/integral/tangente/raíces/
  extremos/intersección/tabla), sliders/animación, export, paridad de teclado con Grafito
  (sec/csc/cot, deg/rad, `ans`, sólidos, caos, constantes), eliminar el pie de texto.
- El motor `metmind-plot` ya tiene `expr`, `sample`, `axes`, `implicit`, `source`, `surface`,
  `display`, `grafito`. Es la base: se **extiende**, no se reescribe.

## Leyes del motor de UI (obligatorias)

1. `max-width/min-width/max-height` con `%` resuelven 0. `calc()`/`min()` con `%` = `width:0`.
   Todo tamaño se calcula en **px desde Rust**; `width: 100%` pelado sí vale.
2. No hay `align-self`, `flex-basis`, `aspect-ratio`, `gap` en columnas sin `display:flex`,
   `box-shadow` (el painter no lo dibuja), ni scroll horizontal. `margin-left:auto` es no-op.
3. El foco se pinta con **borde**: `dom.nodes[i].focus = true`.
4. `aria-label` sale de `el.attrs`; sin label, `a11y.rs` anuncia el `action` crudo. Toda tecla
   necesita `aria-label` humano.
5. Un build por workspace: **siempre** `scripts/dev.sh <cmd>` (toma `flock`). Nunca `cargo` pelado.
   Nunca `--workspace` en un agente: `scripts/dev.sh check -p metmind-plot` o `-p metamind`.
6. Nada de `unsafe`, dependencias nuevas, `git checkout/reset/clean/stash` ni commits.

## Propiedad de archivos (un escritor por archivo)

| Lane | Archivos |
|---|---|
| E1 | `crates/metmind-plot/src/expr.rs` |
| E2 | `crates/metmind-plot/src/sample.rs` |
| E3 | `crates/metmind-plot/src/axes.rs` |
| E4 | `crates/metmind-plot/src/implicit.rs` |
| E5 | `crates/metmind-plot/src/surface.rs`, `crates/metmind-plot/src/attractor.rs` (nuevo) |
| E6 | `crates/metmind-plot/src/analysis.rs` (nuevo), `display.rs`, `lib.rs` |
| S1 | `crates/app/src/grapher/window.rs` (nuevo) |
| S2 | `crates/app/src/grapher/mod.rs`, `crates/app/src/grapher/host.rs` (nuevo) |
| S3 | `crates/app/src/grapher/keys.rs` |
| S4 | `crates/app/src/base.css` (sólo bloque del grapher) |
| S5 | `crates/app/src/contrast.css`, `crates/metamind-ui/src/tokens.rs` (si existe) |
| S6 | `crates/app/src/panes.rs` (barra de pestañas y densidad) |
| S7 | `crates/app/src/grapher/actions.rs` |
| S8 | `crates/app/src/grapher/panel.rs` |
| S9 | `crates/app/src/excalidrawview.rs` |
| S10 | `crates/app/src/icons.rs`, `crates/app/src/rich.rs` |
| S11 | `crates/app/src/menu.rs` |
| S12 | `crates/app/src/a11y.rs` |
| S13 | `crates/app/src/settings.rs` |
| S14 | `crates/app/src/shell.rs` |
| S15 | `crates/metamind-ui/src/scene.rs` |
| Tests | un archivo de test por lane, ver abajo |

`crates/app/src/grapher/camera.rs` no se toca salvo S1, que puede sumar `pub fn orbit_key`.

## `crates/app/src/grapher/window.rs` (S1) — geometría pura

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor { N, S, E, W, NE, NW, SE, SW }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }

pub const MIN_W: f32 = 300.0;   // debajo de esto el teclado no entra en 6 columnas
pub const MIN_H: f32 = 200.0;   // cabeza + plot mínimo + teclado plegado
pub const HANDLE: f32 = 12.0;   // lado del cuadrado de ancla
pub const SNAP: f32 = 8.0;      // imán a bordes y centro del lienzo

impl Rect { pub fn right(self)->f32; pub fn bottom(self)->f32; pub fn contains(self,x:f32,y:f32)->bool; }

/// Rect inicial de la instancia `n`, en cascada de 24 px desde (16,16), limitado al lienzo.
pub fn default_rect(canvas: [f32; 2], n: usize) -> Rect;
/// Mantiene al menos 64 px de la cabeza dentro del lienzo.
pub fn clamp(rect: Rect, canvas: [f32; 2]) -> Rect;
/// Los 8 rectángulos de ancla, para pintar y para hit-test.
pub fn anchor_rects(rect: Rect) -> [(Anchor, Rect); 8];
/// Ancla bajo el puntero, con prioridad esquinas > bordes.
pub fn hit(rect: Rect, x: f32, y: f32) -> Option<Anchor>;
/// Arrastre de la cabeza.
pub fn moved(rect: Rect, dx: f32, dy: f32, canvas: [f32; 2]) -> Rect;
/// Redimensión por ancla, con mínimos y clamp al lienzo.
pub fn resized(rect: Rect, a: Anchor, dx: f32, dy: f32, canvas: [f32; 2]) -> Rect;
/// Imán a los bordes y al centro del lienzo cuando faltan ≤ SNAP px.
pub fn snapped(rect: Rect, canvas: [f32; 2]) -> Rect;
```

## `crates/app/src/grapher/mod.rs` + `host.rs` (S2) — estado

```rust
pub type GraphId = u32;

pub struct Row {
    pub src: String,
    pub error: Option<String>,
    pub color: [u8; 3],      // paleta de 8, por índice de fila
    pub visible: bool,
}

pub struct View2D { pub x0: f64, pub x1: f64, pub y0: f64, pub y1: f64,
                    pub log_x: bool, pub log_y: bool }

pub struct Slider { pub name: String, pub value: f64, pub min: f64, pub max: f64,
                    pub step: f64, pub playing: bool }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Analysis { Derivative(usize), Integral(usize), Tangent(usize), Roots(usize),
                    Extrema(usize), Intersection(usize, usize), Table(usize) }

pub struct Grapher {
    pub id: GraphId,
    pub z: u32,
    pub rect: Rect,                 // reemplaza left/top/width/height
    pub rows: Vec<Row>, pub focus: usize, pub caret: usize, pub anchor: usize,
    pub editing: bool, pub mode: GraphMode, pub collapsed: bool, pub keys_open: bool,
    pub keys_page: KeyPage, pub camera: Camera3, pub ortho: bool, pub solid: bool,
    pub mesh: u32,                  // ahora es campo, no directiva del source
    pub view: View2D, pub show_grid: bool, pub show_axes: bool,
    pub sliders: Vec<Slider>, pub analysis: Vec<Analysis>,
    pub trace: Option<[f64; 2]>,
    pub error: Option<String>,
}
impl Grapher {
    pub fn new(id: GraphId, rect: Rect) -> Grapher;      // reemplaza Default en la app
    pub fn color(i: usize) -> [u8; 3];                   // paleta estable
    pub fn add_row(&mut self); pub fn remove_row(&mut self, i: usize);
    pub fn toggle_row(&mut self, i: usize); pub fn cycle_color(&mut self, i: usize);
    pub fn zoom(&mut self, f: f64);                      // 2D, alrededor del centro
    pub fn zoom_at(&mut self, f: f64, at: [f64; 2]);      // rueda sobre el puntero
    pub fn pan(&mut self, fx: f64, fy: f64);              // fracción de la ventana
    pub fn fit(&mut self);                                // encuadra lo dibujado
    pub fn toggle_log_x(&mut self); pub fn toggle_log_y(&mut self);
    pub fn toggle_analysis(&mut self, a: Analysis);
    pub fn sync_sliders(&mut self);                       // free_vars() -> sliders
    pub fn set_slider(&mut self, name: &str, v: f64);
    pub fn animate(&mut self);                            // un paso de los sliders en play
}

pub struct Graphers { /* privado */ }
impl Graphers {
    pub fn new() -> Graphers;
    pub fn len(&self) -> usize; pub fn is_empty(&self) -> bool;
    pub fn add(&mut self, mode: GraphMode, canvas: [f32; 2]) -> GraphId;   // en cascada, al frente
    pub fn duplicate(&mut self, id: GraphId, canvas: [f32; 2]) -> Option<GraphId>;
    pub fn close(&mut self, id: GraphId) -> bool;
    pub fn focus(&mut self, id: GraphId);
    pub fn active(&self) -> Option<GraphId>;
    pub fn get(&self, id: GraphId) -> Option<&Grapher>;
    pub fn get_mut(&mut self, id: GraphId) -> Option<&mut Grapher>;
    pub fn active_mut(&mut self) -> Option<&mut Grapher>;
    pub fn iter(&self) -> impl Iterator<Item = &Grapher>;
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut Grapher>;
    /// De arriba abajo: la ventana que recibe el clic.
    pub fn topmost(&self, x: f32, y: f32) -> Option<GraphId>;
    pub fn clamp_all(&mut self, canvas: [f32; 2]);
    pub fn cascade(&mut self, canvas: [f32; 2]);
}
```

`Grapher::default()` queda como alias de `Grapher::new(1, default_rect([900.0,600.0],0))` para no
romper tests viejos. Todo campo nuevo arranca con un valor sensato y documentado.

## Comandos (S7 emite, S8 pinta, S9 enruta)

Forma nueva, obligatoria, con id: **`exc:graph:<id>:<cmd>[:<arg>]`**. Si falta el id, se aplica a
la ventana activa (compatibilidad con el pie y con tests viejos).

| Comando | Arg | Efecto |
|---|---|---|
| `new` / `new3d` | — | crea instancia 2D/3D en cascada y la enfoca |
| `dup` | — | duplica la instancia |
| `close` | — | cierra la instancia |
| `front` | — | la trae al frente |
| `apply` | — | valida y grafica ya (live-plot ya lo hace; queda para Enter) |
| `keys` | — | pliega/despliega el teclado |
| `collapse` | — | pliega la ventana entera a la cabeza |
| `mode` | `2d`/`3d` | cambia de modo reescribiendo el LHS |
| `page` | — | cicla la página del teclado |
| `key` | texto | inserta en el caret (URL-encodeado) |
| `back` / `clear` | — | borra un char / el renglón |
| `row` | `<i>` | enfoca el renglón `i` |
| `add-row` / `del-row` | — / `<i>` | agrega / borra curva |
| `color` | `<i>` | cicla el color de la curva `i` |
| `visible` | `<i>` | muestra/oculta la curva `i` |
| `solid` / `ortho` / `grid` / `axes` | — | toggles |
| `mesh` | `+1`/`-1` | resolución 8..64 |
| `orbit` | `yaw-`/`yaw+`/`pitch-`/`pitch+`/`reset` | cámara 3D |
| `zoom` | `in`/`out`/`fit`/`1.5`/`0.66` | 2D |
| `pan` | `l`/`r`/`u`/`d` | 2D |
| `log` | `x`/`y` | escala log |
| `analysis` | `deriv`/`int`/`tan`/`roots`/`extrema`/`inter`/`table` + `:<i>` | agrega/quita análisis |
| `slider` | `<nombre>:<valor>` | setea slider |
| `play` | `<nombre>` | anima/pausa |
| `export` | `png`/`svg`/`csv` | exporta el plot |
| `trace` | `<x>`/`off` | lectura sobre la curva |

Acciones del tablero que no son de una ventana: `exc:graph-new`, `exc:graph-new-3d`,
`exc:graph-close-all`, `exc:graph-arrange`.

## Layout del panel (S8) — orden vertical obligatorio

```
┌ cabeza 30px ─────────────────────────────┐  título (editable) + chip 2D/3D + teclado ⌨ + ⋯ + ×
├ plot (flex-grow, mínimo 120/180 px) ─────┤  ejes, ticks, traza, análisis, anclas de resize
├ tira de curvas 24px (sólo si hay ≥2) ────┤  color + ojo + fuente corta
├ tira de sliders 26px (sólo si hay vars) ─┤  nombre, valor, rango, play
├ teclado (plegable, 3 filas visibles) ────┤  debajo del plot SIEMPRE
└ sin pie: cero texto de ayuda ────────────┘
```

Prohibido: `.exc-grapher-foot`, «Enter grafica», «Shift+Enter otra línea», cualquier párrafo de
ayuda dentro del panel. El build no puede contener esos strings (test de S8/T3).

## Paridad Grafito (S3 teclado, E1..E6 motor)

Páginas del teclado (5, con nombre corto y completo para aria):

1. `123` — dígitos, `. , + − × ÷ ^ ( ) = < > ≤ ≥`, `x y z`, `π e`, `ans`, `⌫`, `C`.
2. `ƒ(x)` — `sin cos tan asin acos atan sec csc cot sinh cosh tanh asinh acosh atanh ln log log₂
   exp sqrt cbrt abs floor ceil round`, `| |`, `!`, `deg`, `rad`.
3. `abc` — variables libres para sliders (`a b c d f g h j k m n p q r s u v w`) y `t θ`.
4. `3D` — `z=`, `Sphere[`, `Cube[`, `Cylinder[`, `Cone[`, `Torus[`, `Point3D[`, `Segment3D[`,
   `Lorenz[`, `Rossler[`, `Aizawa[`, `Dadras[`, `Thomas[`, `Chen[`, `Halvorsen[`, `Chua[`,
   `mesh+`, `mesh−`, `solid`, `ortho`, `reset`.
5. `FIS` — `g G c h k me Na`, `VelocidadOnda[`, `LeyGravitacion[`, `EnergiaBohr[`,
   `AceleracionCentripeta[`, `CantidadMovimiento[` (constantes numéricas + expresiones).

Cada tecla: `label` visible (≤5 chars o se achica), `insert` ASCII que el lexer acepte, `aria`
humano. Un test debe probar que **todo** `insert` de tipo texto parsea en el motor (o es directiva).

## Criterios de aceptación (los corre la fase de verificación)

1. `scripts/dev.sh check --workspace --all-targets` verde y `clippy` sin warnings nuevos.
2. `scripts/dev.sh test -p metamind --test grapher_window --test grapher_keys --test graph_panel
   --test grapher_actions` verde.
3. Con la ventana abierta: hay ≥2 instancias a la vez, cada una se mueve, se redimensiona por las 8
   anclas, se cierra y se trae al frente con un clic; la de arriba recibe el puntero.
4. El teclado está **debajo** del plot, se pliega con el chip ⌨ y el panel no muestra ningún texto
   de ayuda.
5. `y=sin(x)`, `y=x^2-3`, implícita `x^2+y^2=9`, polar `r=1+cos(theta)`, paramétrica
   `(cos(t), sin(t))`, `z=x^2+y^2` sólido y con órbita, un atractor y una esfera se dibujan.
6. Derivada, integral, tangente, raíces, extremos, intersección y tabla responden en el panel.
7. Zoom con rueda, pan con arrastre, `fit`, log x/y funcionan y no rompen el caret.
8. PNG de evidencia en `/tmp/mm-grapher-41/` a 360×640, 560×430, 900×700, 1440×900 y 2560×1440.
