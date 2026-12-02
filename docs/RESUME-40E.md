# RESUME — pase 40E del grapher

Checkpoint: commit **988dbb4** en `main` (`~/proyectos/RustSidian`). Todo lo que había en disco quedó
commiteado, así que apagar no pierde nada.

## Qué se puso cuando volvés

```bash
cd ~/proyectos/RustSidian
pi -c            # retoma esta sesión
```

Y si querés arrancar limpio, decime:

> seguí el pase 40E del grapher: leé docs/RESUME-40E.md

## Estado real al 28-11-2026 16:15

Hecho y en disco (sin verificar que compile: el gate no corrió todavía):

| Fase | Estado | Archivos |
|---|---|---|
| Mapa | ✅ | `docs/specs/00-map.md` |
| 12 especificaciones | ✅ | `docs/specs/{keys-2d,keys-3d,caret,layout,engine-2d,axes,surface3d,grafito-parity,css,a11y,errors,tests}.md` (~500 KB medidos) |
| Extracción | ✅ | `crates/app/src/grapher/{mod,camera,keys,panel,actions}.rs` (grapher fuera de `excalidrawview.rs`) |
| Motores | ✅ | `crates/metmind-plot/src/{expr,sample,axes,implicit,source,surface,display,lib}.rs` + `Cmd::FillPoly` en `metamind-ui/src/scene.rs` |
| UI-B | ✅ (tardío) | `base.css`, `icons.rs`, `rich.rs` tocados 15:32–15:44 |
| Tests | ⏳ a medias | `crates/app/tests/grapher.rs`, `grapher_keys.rs` escritos; `panel.rs` se estaba reescribiendo a las 16:14 |
| Gate / suite / visual / síntesis | ❌ no corrió | |

El workflow se cortó por el apagado, no por un error. `panel.rs` pudo quedar a medio escribir:
por eso está commiteado como estaba, y el primer paso es compilar.

## Primer comando al volver

```bash
cd ~/proyectos/RustSidian
scripts/dev.sh check --workspace --all-targets 2>&1 | tail -40
```

Va a fallar. El orden de arreglo es: `crates/metmind-plot` → `metamind-ui` → `crates/app`.
Un solo build por vez: `scripts/dev.sh` toma `flock`.

## Cola del pase (lo que falta), en orden

1. **35 — fixer**: compilar todo y arreglar lo mínimo. Brief: `workflows/tasks/35-fixer-de-compilacion.md`.
2. **36 — gate**: `scripts/dev.sh fmt`, `clippy`, `check --workspace --all-targets`.
   Brief: `workflows/tasks/36-gate-fmt-y-clippy.md`.
3. **37 — suite**: `scripts/dev.sh test --workspace`. Brief: `workflows/tasks/37-suite-completa.md`.
4. **38 — evidencia visual**: PNGs en `/tmp/mm-grapher-shots`. Brief: `workflows/tasks/38-evidencia-visual.md`.
5. **39 — revisión adversaria**. Brief: `workflows/tasks/39-revision-adversarial.md`.
6. **40 — síntesis** en `docs/GRAPHER-40E.md`. Brief: `workflows/tasks/40-sintesis-y-doc.md`.

Se puede lanzar de una con el script de cola:

```
workflow({ script: <contenido de workflows/metmind-40e-tail.js>, background: true, maxAgents: 6, concurrency: 3 })
```

## Criterio de aceptación del pase (lo que pidió el operador)

1. El teclado **se retrae solo** (no el panel entero) y está **debajo** del plot.
2. El modo **3D** orbita, tiene ejes y dibuja algo reconocible (sólido y alambre).
3. Grafica **como Grafito**: adaptativo sin alias, paramétricas, polares, implícitas, variables,
   log, ticks 1-2-5.
4. Teclado **completo**: 3 páginas con las funciones que el lexer acepta.
5. **Estructurado**: el grapher vive en `crates/app/src/grapher/`, no en `excalidrawview.rs`.

El contrato congelado (firmas y propiedad de archivos) está en `docs/GRAPHER-CONTRACT.md`.
No se toca: si un agente se desvió, se corrige el código, no el contrato.

## Cosas que se dejaron sueltas y hay que mirar

- `crates/app/tests/t37_probe.rs` (1.9 KB) parece basura de un agente: borrar si no aporta.
- `docs/specs/*.md` pesan ~500 KB: sirven de referencia, no hace falta leerlos enteros.
- Los `.md` de especificación están en español, con file:line; son la fuente para decidir
  cualquier duda de diseño sin volver a medir.
- Backup del WIP previo (antes de este pase): `/tmp/mm-baseline/wip.patch` — **se borra al apagar**.
  Si algo del WIP anterior no quedó en el commit, se pierde. Ya está dentro de 988dbb4, así que
  solo importa si el commit se pierde.
