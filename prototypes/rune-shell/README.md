# Prototipo del shell en Rune

Fase 1 del port de la capa visual a Rune: sidebar con las notas del vault y lectura con markdown
renderizado (títulos, párrafos, listas, citas y código) y scroll.

## Cómo se corre

El prototipo vive dentro de un clon de Rune para heredar dependencias y patches:

    git clone --depth 1 https://github.com/anomalyco/rune.git
    cp -r prototypes/rune-shell rune/examples/metmind
    # agregar "examples/metmind" a members en rune/Cargo.toml
    cd rune && cargo run -p metmind-shell -- --snap /tmp/metmind.png

El PNG de referencia está en docs/rune-shell.png.

## Qué demuestra

- El stack compila y renderiza headless en Linux (wgpu, 109 nodos, 2.607 glifos).
- Lee el vault real y renderiza el markdown de bloque.
- Es la base para migrar vista por vista: editor, tabs, calendario, graficador y ajustes.
