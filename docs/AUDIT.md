# Auditoría de MetaMind — 23 noviembre 2026

Un inventario medido, no una opinión. Cada punto trae el comando que lo produce, para que se pueda
volver a correr.

## 1. Forma del código

```
$ find crates -name "*.rs" | xargs wc -l | tail -1        → 91.747 líneas
$ for d in crates/*/; do ... done | sort -k2 -rn           → app 55.076 (60 %) · el resto ≤ 4.640
```

`app` es el 60 % del código. Los archivos más grandes después de la separación de esta sesión:

| archivo | líneas | qué es |
| --- | --- | --- |
| `crates/app/src/view/mod.rs` | 4.225 | el árbol de toda superficie de la ventana |
| `crates/app/src/shell.rs` | 2.972 | estado + comandos |
| `crates/app/src/ai.rs` | 2.936 | perfiles, payload, stream, panel, turnos |
| `crates/app/src/settings.rs` | 2.897 | ajustes (datos + dibujo) |
| `crates/app/src/kanbanview.rs` | 2.837 | tablero |
| `crates/app/src/excalidrawview.rs` | 1.794 | pizarra |
| `crates/app/src/calendar.rs` | 1.754 | calendario |

Hecho en esta sesión: `view.rs` (4.778) → `view/mod.rs` (4.225) + `view/ai.rs` (570). El panel del
copiloto es una superficie cerrada, no tenía nada que compartir con el resto, y su código ahora se
lee de un tirón.

**Siguiente corte, por el mismo criterio** (cada superficie con todas sus piezas juntas):
`view/sidebar.rs` (árbol, búsqueda, retroenlaces, esquema, calendario de la barra),
`view/overlays.rs` (menú ⋮, paleta, avisos, hojas), `view/note.rs` (`note_blocks`, `block_display`,
tablas, incrustados), `view/workspace.rs` (paneles, pestañas, divisores).
Después, `ai.rs` en `ai/profile.rs` (perfiles y presets) + `ai/stream.rs` (payload y SSE) +
`ai/panel.rs` (estado del panel y turnos) + `ai/tools_prompt.rs`.

## 2. Arquitectura de crates

17 crates, sin ciclos, en capas:

```
md-engine · theme-engine · vault-core · canvas-core · pen-input · ext-api
editor-core · highlight-core · math-core · mermaid-core · calendar-core · search-core
graph-core · dataview-core · excalidraw-core · plugin-host-wasm · scripting
metamind-ui
app  ←  todas
```

```
$ for d in crates/*/; do echo "$(basename $d) → $(grep -oP '^\s*\K[a-z0-9-]+(?=\s*=\s*\{?\s*path)' $d/Cargo.toml)"; done
```

No hay una arista invertida (nada de un crate de dominio hacia `app`) ni una capa saltada. Lo único
discutible: `app` depende de los 17 a la vez porque es el ensamblador; eso es correcto para un
binario y es la razón de que el 60 % del código viva ahí.

## 3. Robustez

```
$ grep -cE "\.unwrap\(\)|\.expect\(" en src (sin tests)   → 4 en view, 3 en panes, 3 en bases, 2 en split
```

El proyecto tiene `unsafe_code = deny` y `clippy::all = deny` en el workspace, y no hay `unwrap`
fuera de tests salvo un puñado. Esas cuatro de `view.rs` se revisaron: tres son `expect` sobre
índices que se acaban de comprobar y una es un `unwrap` de `Rc`/`Arc`; se dejaron como están porque
convertirlas en `match` no agrega nada verificable.

## 4. Peso muerto

```
$ shrink-anything scan
  antes   ✂ 8 funciones públicas sin una sola referencia, 1 constante, 1 dependencia (spike), 367 KB
  después "0 lines can go now"
```

Eliminados: `pen::width_scale`, `damage::disable`, `damage::is_enabled`, `excalidrawview::element_at`,
`shell::close_player`, `editing::cursor_in_table`, `SHELL::SIDE_W_COMPACT`,
`cascade::sheet_names`, `taffy` en `spikes/ui`, y `qa-final-{1,2}.png`.

```
$ du -sh target          → 147 G   (85 binarios del mismo crate, 112 G en deps/)
$ scripts/dev.sh clean   → 150,5 GB liberados
```

## 5. Rendimiento y memoria, medidos

```
$ cargo run --release --example frame_bench -- <bóveda> <nota>
  note 0.0 MB, 4093 files: keystroke-to-pixels median 4,63 ms · p95 6,74 ms · max 8,42 ms
  scroll frame mean 2,76 ms

$ cargo run --release --example ai_bench
  panel con 10 mensajes: mediana 1,58 ms · p95 1,61 ms (frame completo de 1280×800)

$ /proc/<pid>/status con la bóveda real abierta
  VmRSS 51 MB · VmHWM 51 MB · 24 hilos
```

Con el presupuesto de 60 fps en 16,7 ms, el panel del copiloto ocupa menos de una décima parte y no
necesita caché de markdown: se midió antes de escribirlo. La memoria es plana (HWM = RSS: no crece
al abrir una bóveda de 755 notas).

## 6. Lo que falta, en orden de valor

1. **Separar `shell.rs`** en `shell/mod.rs` (estado y bucle), `shell/commands.rs` (el `run`),
   `shell/keys.rs` (teclado), `shell/session.rs` (persistencia de pestañas). 3.000 líneas con cuatro
   responsabilidades es el archivo que más cuesta tocar después de `view`.
2. **Unificar las dos tablas**: `view::table` (nota) y `view::ai::ai_table` (panel) comparten la
   mitad de su lógica —columnas por peso, celdas con `block_display`, enlaces con acción—. Una
   `grid()` común con un `Cell` por lado borra ~80 líneas duplicadas.
3. **`ai.rs` en cuatro**: perfiles, stream, panel y prompts. Hoy mezcla la config del proveedor con
   el estado de la conversación.
4. **`settings.rs`**: los datos (leer/escribir `.obsidian/*.json`) y el dibujo del panel están en el
   mismo archivo; separarlos deja la parte de datos testeable sin una ventana.
5. **`dom.rs` sin límites porcentuales**: `min-width`/`max-width` leen `100%` como `0`
   (`parse_length` resuelve contra `percent_base = 0`). `width` sí funciona porque pasa por `Dim`.
   Es un cambio de motor con las capturas headless como red.
6. **`kanbanview.rs`** (2.837) tiene el modelo y las tres vistas en un archivo.
7. Los duplicados que marca `shrink-anything` (49 líneas) son helpers de tests: unificarlos hace
   los tests menos directos; no vale la pena.

## 7. Cómo se verifica todo esto

```
scripts/dev.sh test --workspace     862 tests
scripts/dev.sh clippy --all-targets  deny(clippy::all) + deny(unsafe_code)
scripts/dev.sh run -p metamind --example frame_bench -- <bóveda> <nota>
scripts/dev.sh run -p metamind --example ai_bench
scripts/dev.sh run -p metamind --example ui_shot -- <bóveda> <nota> <w> <h> <png> [comandos…]
shrink-anything scan | weigh dist
```
