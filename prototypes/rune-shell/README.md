# Prototipo del shell en Rune

Primer paso del port de la capa visual a [Rune](https://github.com/anomalyco/rune): sidebar con
las notas del vault y lectura de una nota, sin markdown renderizado todavía.

## Cómo se corre

Rune se usa como workspace (hereda dependencias y patches), así que el prototipo vive dentro de
un clon de Rune:

```bash
git clone --depth 1 https://github.com/anomalyco/rune.git
cp -r prototypes/rune-shell rune/examples/metmind
# agregar "examples/metmind" a members en rune/Cargo.toml
cd rune && cargo run -p metmind-shell -- --snap /tmp/metmind.png
```

El PNG de referencia está en `docs/rune-shell.png`.

## Qué demuestra

- El stack compila y renderiza headless en Linux (wgpu, 46 nodos, 2.149 glifos).
- La sidebar lee el vault real y la nota se muestra en el panel.
- Es la base para migrar vista por vista: primero lectura con markdown, después editor, tabs,
  calendario, graficador y ajustes.
