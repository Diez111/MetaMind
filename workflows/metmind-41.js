// Grapher 41 — 40 agentes: multi-ventana, paridad total con Grafito, UI/UX sin límite.
//
// 5 recon + 1 contrato + 6 motores + 6 estructura/UI-A + 6 spine/UI-B + 4 datos/UI-C
// + 5 tests + 6 verificación + 1 síntesis = 40.
//
// Read CONTRACT first. One writer per file. Builds only through scripts/dev.sh.
// Uso: workflow({ script: <este archivo>, background: true, maxAgents: 40, concurrency: 6 })

export const meta = {
  name: "metmind_grapher_41",
  description:
    "Graficador multi-instancia con anclas, paridad Grafito 2D/3D, teclado completo abajo y UI/UX a fondo",
  phases: [
    { title: "Verdad" },
    { title: "Contrato" },
    { title: "Motores" },
    { title: "Ventana" },
    { title: "Spine" },
    { title: "Datos y UI" },
    { title: "Tests" },
    { title: "Verificación" },
    { title: "Cierre" },
  ],
};

const R = "/home/diez/proyectos/RustSidian";
const G = "/home/diez/Documentos/github/Grafito";
const C = R + "/docs/grapher-41/CONTRACT.md";
const SHOTS = "/tmp/mm-grapher-41";

const BASE = [
  "REPO: " + R + " (workspace Rust; app MetMind; motor de plot crates/metmind-plot; UI crates/metamind-ui).",
  "GRAFITO: " + G + " (app GeoGebra-like del mismo operador, GPL-3.0-or-later: fuente de la paridad).",
  "CONTRATO: " + C + " — leelo ENTERO antes de tocar nada. Firmas, comandos, propiedad de archivos y",
  "leyes del motor de UI. Si tu criterio choca con el contrato, gana el contrato; si el contrato está",
  "mal, lo decís en el informe y NO lo editás.",
  "",
  "PEDIDO DEL OPERADOR (textual): el graficador tiene botones rotos; al teclado le faltan un montón de",
  "funciones que Grafito sí tiene (paridad total 2D y 3D); el teclado va ABAJO del gráfico y se puede",
  "ocultar; hay que borrar el texto tipo «Enter grafica»; la ventana se mueve y tiene anclas en las",
  "esquinas; varias instancias a la vez; UI/UX mejorada sin límite.",
  "",
  "REGLAS DURAS:",
  "1. UN ESCRITOR POR ARCHIVO: sólo tocás los archivos que tu tarea lista (más los nuevos que la tarea",
  "   nombra). Si necesitás un cambio en un archivo ajeno, lo describís en el informe.",
  "2. Builds: SIEMPRE scripts/dev.sh (toma flock). Nunca cargo pelado, nunca --workspace, nunca dos en",
  "   paralelo. Tu único build: scripts/dev.sh check -p metmind-plot  o  -p metamind, UNA vez al final.",
  "   No corras la app ni tests de workspace (eso es de la fase de tests).",
  "3. Nada de unsafe, dependencias nuevas, commits, ni git checkout/reset/clean/stash/revert.",
  "4. Código e identificadores en inglés; textos de UI en español rioplatense, cortos y sin relleno.",
  "5. Doc comment en cada fn pública. Cero warnings nuevos. Nombres de test = propiedad, no caso.",
  "6. Informe ≤ 350 palabras con archivo:línea o comando; si no lo verificaste, decí «sin verificar».",
  "7. No leas docs/specs/*.md enteros (500 KB): usá rg y las secciones que el contrato cita.",
].join("\n");

const run = (b, opts) =>
  retry(() => agent(b, opts), { attempts: 2 })
    .then((r) => String(r))
    .catch((e) => "FALLO: " + (e && e.message ? e.message : String(e)));

const brief = (extra) => BASE + "\n\n" + extra;

// ─────────────────────────────────────────────────────────────────────────────
phase("Verdad");

const recon = [
  {
    key: "verdad-ui",
    label: "verdad de la UI",
    tools: ["read", "bash"],
    brief: [
      "Sos el forense. No arreglás nada: medís y probás.",
      "1. Corré `git -C " + R + " log --oneline -3` y `git -C " + R + " status --short`.",
      "2. Leé crates/app/src/grapher/{panel,actions,keys}.rs y crates/app/src/excalidrawview.rs (sólo la",
      "   zona del grapher: rg -n grapher). Enumerá TODOS los `action` que el panel emite y, para cada uno,",
      "   si `actions::run` lo contesta y con qué string. Marcá los botones muertos: acción emitida sin rama,",
      "   rama inalcanzable, o acción con id mal formado.",
      "3. Corré `scripts/dev.sh test -p metamind --test grapher --test grapher_keys --test graph_panel` y",
      "   pegá el resumen.",
      "4. Mirá crates/app/examples/grapher_shot.rs y el CLI `metamind screenshot` (crates/app/src/cli.rs:21).",
      "   Escribí en /tmp/mm-grapher-41/repro.sh el comando exacto que reproduce el grapher hoy en PNG, y",
      "   ejecutalo una vez. Si falta un comando para abrirlo, decí cuál es el action que lo abre.",
      "5. Leé la captura del operador (la describe el pedido): teclado arriba, botones rotos. Decí en qué",
      "   se diferencia de lo que hay en el árbol.",
      "Entregá: tabla botón→acción→estado (vivo/muerto/dudoso) con file:line, y el repro.sh que funciona.",
    ].join("\n"),
  },
  {
    key: "paridad",
    label: "paridad Grafito",
    tools: ["read", "bash"],
    brief: [
      "Sos el cartógrafo de Grafito. Inventario EXHAUSTIVO de lo que Grafito hace, para paridad total.",
      "Leé en " + G + ": crates/grafito-app/src/keyboard.rs (5 páginas: álgebra, trig, alfabeto, 3D/caos,",
      "física), crates/grafito-app/src/{app,input,algebra,teaching_ui}.rs, crates/grafito-geometry/src/",
      "types3d.rs, crates/grafito-render/src/render_3d.rs, crates/grafito-complex, crates/grafito-lab,",
      "crates/grafito-pedagogy (rg para no leer todo).",
      "Entregá una tabla de 5 columnas: capacidad | cómo se invoca en Grafito (file:line) | qué hace |",
      "está en metmind-plot (rg en crates/metmind-plot/src) | costo (S/M/L).",
      "Cubrí: explícitas, implícitas, paramétricas, polares, secciones, puntos, vectores, rectas, cónicas,",
      "inecuaciones, familias con parámetros/sliders, animación, derivada/integral/tangente/raíces/",
      "extremos/intersección/tabla, asíntotas, 2D zoom/pan/trace, export, 3D superficie, sólidos,",
      "atractores caóticos, cámara, mallas, iluminación, complejos, estadística si existe.",
      "Cerrá con las 10 capacidades de mayor impacto que hoy NO están en MetMind, en orden.",
    ].join("\n"),
  },
  {
    key: "auditoria-grapher",
    label: "auditoría del grapher",
    tools: ["read", "bash"],
    brief: [
      "Revisión adversarial del código actual (no del diseño): crates/app/src/grapher/*.rs completos y la",
      "delegación en excalidrawview.rs (rg -n 'grapher|graph-').",
      "Buscá defectos reales: panics (unwrap, índices, divisiones, char boundaries), estados imposibles,",
      "doble fuente de verdad (mesh en el source vs campo), comandos que no llegan, clics que caen en el",
      "nodo equivocado, foco robado al board, teclas que se pierden con IME, textos que mienten, aria",
      "que anuncia el action crudo, fugas de memoria por nodos por frame.",
      "Para cada hallazgo: file:line, por qué es un bug, fix mínimo propuesto, test que lo demuestra.",
      "Máximo 12 hallazgos ordenados por severidad. Nada de estilo ni de «podría ser más lindo».",
    ].join("\n"),
  },
  {
    key: "auditoria-uiux",
    label: "auditoría UI/UX",
    tools: ["read", "bash"],
    brief: [
      "Sos diseñador de producto senior. Auditá la UI real del grapher y del tablero.",
      "Fuentes: crates/app/src/grapher/panel.rs (geometría y orden), crates/app/src/base.css (bloque",
      "`.exc-grapher*`, rg -n 'exc-grapher'), crates/app/src/contrast.css, crates/app/src/excalidrawview.rs",
      "(toolbar y panel de estilo), crates/app/src/panes.rs, crates/app/src/shell.rs.",
      "Evaluá con números: jerarquía, densidad, tamaños táctiles (≥28 px), contraste (pares de tokens),",
      "alineación de íconos, textos redundantes, estados hover/active/focus/disabled, transiciones,",
      "comportamiento 360/560/900/1440/2560 px, luz/oscuridad.",
      "Entregá 15 mejoras concretas con: qué duele, cambio exacto (px, token, orden de nodos), archivo que",
      "lo implementa, y cómo se verifica. Priorizá las que el operador ya pidió.",
    ].join("\n"),
  },
  {
    key: "auditoria-motor",
    label: "auditoría del motor",
    tools: ["read", "bash"],
    brief: [
      "Auditá crates/metmind-plot entero (expr, sample, axes, implicit, source, surface, display, grafito,",
      "lib) y su uso desde crates/app/src/rich.rs.",
      "Preguntas a responder con evidencia: ¿el muestreo se rompe en polos, asíntotas, dominio vacío, NaN,",
      "valores enormes? ¿la ventana por defecto recorta? ¿los ticks se solapan? ¿la implícita tiene",
      "resolución fija? ¿el 3D ordena caras y recorta? ¿cuánto cuesta un frame a 1440×900 con 4 curvas y",
      "una superficie 48×48 (medilo con un bench o un test de tiempo si podés, si no estimá por bucles)?",
      "¿qué API falta para multicurva, zoom/pan, análisis (derivada/integral/tangente/raíces/extremos/",
      "intersección/tabla), sliders, export y sólidos/atractores?",
      "Entregá 10 defectos numéricos con file:line y la API mínima que falta, en forma de firmas Rust.",
    ].join("\n"),
  },
];

const reconReports = await parallel(recon.map((t) => () =>
  run(brief(t.brief), { label: t.label, tier: "scout", tools: t.tools })));
const truth = reconReports.map((r, i) => "## " + recon[i].key + "\n" + r.slice(0, 2600)).join("\n\n");
log("verdad: " + reconReports.filter((r) => !r.startsWith("FALLO")).length + "/5");

// ─────────────────────────────────────────────────────────────────────────────
phase("Contrato");

const contract = await run(brief([
  "Sos el arquitecto del pase. Leé " + C + " y el código real.",
  "Escribí " + R + "/docs/grapher-41/PLAN.md (único archivo tuyo) con:",
  "1. Verificación del contrato contra el código: qué firma no compila como está escrita, qué comando",
  "   falta, qué archivo de la tabla no existe. Correcciones mínimas, en bullets, sin reescribir el",
  "   contrato entero.",
  "2. Matriz de aceptación: una fila por criterio del contrato, con el comando exacto que lo prueba y el",
  "   archivo de test que lo cubre.",
  "3. Orden de aterrizaje por lane (motores → ventana → spine → integración → tests) y qué lane puede",
  "   quedar rojo si otro no termina.",
  "4. Riesgos con nombre y mitigación (colisiones de tipos, panel que no compila, build serializado).",
  "5. Trampas del motor de UI que los lanes van a pisar (porcentajes, box-shadow, focus, aria).",
  "Máximo 900 palabras. Este documento lo leen los 34 agentes siguientes: tiene que ser operativo.",
  "",
  "Material de la fase de verdad:",
  truth.slice(0, 7000),
].join("\n")), { label: "arquitecto y plan", tier: "synthesizer", tools: ["read", "bash", "write"] });
log("contrato listo");

// ─────────────────────────────────────────────────────────────────────────────
phase("Motores");

const engines = [
  {
    label: "expr completo",
    files: "crates/metmind-plot/src/expr.rs",
    brief: [
      "Archivo tuyo: crates/metmind-plot/src/expr.rs (987 LOC, ya tiene parser y funciones).",
      "Completá el lenguaje para paridad: sec, csc, cot, asin/acos/atan (¿están?), asinh/acosh/atanh,",
      "log2, cbrt, floor/ceil/round/sign, factorial `!` postfijo, `%` módulo, comparadores, `deg`/`rad`",
      "como funciones, constante `tau`, `ans` como variable especial, `log(b,x)` de dos argumentos,",
      "yuxtaposición implícita `2x`/`3sin(x)` si el lexer lo permite sin ambigüedad.",
      "sanitize: unicode de teclado móvil (π, ×, ÷, −, –, √, ², ³, ≤, ≥, ·, θ, τ, ∞) sin romper `tau`.",
      "parse_with_vars debe reportar variables libres ordenadas y `uses_y`. Errores con posición.",
      "Tests en el mismo archivo: cada función nueva evaluada en un punto conocido; `sanitize` idempotente;",
      "precedencia y asociatividad (`^` a la derecha, unario, `!`); factorial de negativos/no enteros = NaN.",
      "Cerrá con `scripts/dev.sh check -p metmind-plot` y pegá el resultado.",
    ].join("\n"),
  },
  {
    label: "sample adaptativo",
    files: "crates/metmind-plot/src/sample.rs",
    brief: [
      "Archivo tuyo: crates/metmind-plot/src/sample.rs (694 LOC).",
      "Implementá/extendé: `explicit_path` con probe adaptativo (error en px, profundidad 6) que no una",
      "asíntotas y corte en NaN/infinito; `parametric_path` x(t),y(t); `polar_path` r(θ) cerrada;",
      "`piecewise_path` si el source lo expresa; `slope_field` y `vector_field` (puntos + segmentos con",
      "largo normalizado); `points_path` para tablas; `implicit_path` se queda en implicit.rs.",
      "Presupuesto: ≤ 4000 vértices por curva; sin asignaciones por punto; `Vec::with_capacity`.",
      "Tests: sin(x) a 240 px no tiene alias; 1/x no cruza el cero; tan(x) corta en π/2; polar de corazón",
      "cierra; paramétrica de círculo vuelve cerca del inicio; presupuesto respetado.",
      "Cerrá con `scripts/dev.sh check -p metmind-plot`.",
    ].join("\n"),
  },
  {
    label: "axes y viewport",
    files: "crates/metmind-plot/src/axes.rs",
    brief: [
      "Archivo tuyo: crates/metmind-plot/src/axes.rs (696 LOC).",
      "Agregá: `ticks_log(window, area, base)` por décadas y medias décadas; ticks «de π» (π/4, π/2, π)",
      "para trigonometría; minor ticks (5 por paso) sin etiqueta; `format_tick` con notación científica,",
      "coma decimal opcional y sin -0; ejes con flecha y etiquetas x/y; recorte de la ventana a valores",
      "finitos; `Window::fit(points)` que encuadre con 8% de margen.",
      "Mantené las firmas que el contrato fija y las que ya usan panel/rich.",
      "Tests: paso 1-2-5 en 5 órdenes de magnitud; log no produce ticks ≤0; π ticks en [-2π,2π];",
      "fit de un conjunto incluye todos los puntos; etiquetas sin solaparse a 300 px.",
      "Cerrá con `scripts/dev.sh check -p metmind-plot`.",
    ].join("\n"),
  },
  {
    label: "implícitas",
    files: "crates/metmind-plot/src/implicit.rs",
    brief: [
      "Archivo tuyo: crates/metmind-plot/src/implicit.rs (490 LOC).",
      "Mejorá marching squares: grilla adaptativa (resolución por px: 1 celda cada 3 px, tope 256×256),",
      "cruce por interpolación lineal del valor, segmentos cosidos en polilíneas, niveles múltiples",
      "(x^2+y^2=9 y =1 y =4 a la vez), detección de región (relleno opcional) y `inequality` sombreada.",
      "Aceptá F(x,y) con `Expr::eval2` y también `x=f(y)` como caso implícito barato.",
      "Presupuesto: ≤ 30 ms por frame a 900×700 en release; sin alloc por celda.",
      "Tests: círculo de radio 3 pasa por (3,0) y (0,3); hipérbola no se une entre ramas; nivel múltiple",
      "devuelve 2 contornos; región de x^2+y^2<1 no toca el borde.",
      "Cerrá con `scripts/dev.sh check -p metmind-plot`.",
    ].join("\n"),
  },
  {
    label: "3D y atractores",
    files: "crates/metmind-plot/src/surface.rs + attractor.rs (nuevo)",
    brief: [
      "Archivos tuyos: crates/metmind-plot/src/surface.rs (904 LOC) y attractor.rs (nuevo).",
      "Superficie: malla N×N con normales por diferencias, sombreado direccional (luz fija + ambiente),",
      "orden de pintado por profundidad media de cara, recorte a la ventana, wireframe y sólido, curvas de",
      "nivel opcionales, ejes y caja 3D con ticks con etiquetas.",
      "Primitivas: Sphere[cx,cy,cz,r], Cube, Cylinder, Cone, Torus, Point3D, Segment3D — devueltas como",
      "malla + líneas para el mismo painter.",
      "Atractores (attractor.rs): Lorenz, Rossler, Aizawa, Dadras, Thomas, Chen, Halvorsen, Chua con RK4,",
      "paso adaptado, 8–20k puntos, reescalado al cubo unitario, proyección con la misma cámara.",
      "Tests: esfera de radio 5 no sale de la caja; superficie z=x^2+y^2 tiene mínimo en el centro;",
      "Lorenz no diverge en 20k pasos y queda acotado; depth-sort estable.",
      "Cerrá con `scripts/dev.sh check -p metmind-plot`.",
    ].join("\n"),
  },
  {
    label: "análisis y API",
    files: "analysis.rs (nuevo) + display.rs + lib.rs",
    brief: [
      "Archivos tuyos: crates/metmind-plot/src/analysis.rs (nuevo), display.rs, lib.rs.",
      "analysis.rs: derivada numérica por diferencia central (con simplificación simbólica si el AST lo",
      "permite), integral definida por Simpson con N adaptativo y área para sombrear, recta tangente en x0,",
      "raíces por bisección + signo (todas las del intervalo, no una), extremos por cambio de signo de f',",
      "intersecciones entre dos curvas, tabla de valores con paso «lindo», asíntotas verticales/horizontales.",
      "display.rs: `to_svg(&DisplayList) -> String` y `to_csv(points) -> String` para export.",
      "lib.rs: re-exportá todo lo nuevo con doc comment y sin romper nombres viejos.",
      "Tests: d/dx x^3 en 2 = 12 ± 1e-6; ∫₀¹ x² = 1/3 ± 1e-4; raíces de x²-4 = {-2,2}; intersección de",
      "x² y x+2 = {-1,2}; tabla de sin en [0,π] con 5 filas; SVG parsea como XML (chequeo de prefijo).",
      "Cerrá con `scripts/dev.sh check -p metmind-plot`.",
    ].join("\n"),
  },
];

const engineReports = await parallel(engines.map((t) => () =>
  run(brief(t.brief), { label: t.label, tier: "worker", tools: ["read", "bash", "write", "edit"] })));
log("motores: " + engineReports.filter((r) => !r.startsWith("FALLO")).length + "/6");

// ─────────────────────────────────────────────────────────────────────────────
phase("Ventana");

const waveA = [
  {
    label: "geometría de ventana",
    brief: [
      "Archivo tuyo: crates/app/src/grapher/window.rs (nuevo). Implementá EXACTAMENTE las firmas del",
      "contrato (Rect, Anchor, default_rect, clamp, anchor_rects, hit, moved, resized, snapped).",
      "Reglas: MIN_W 300 / MIN_H 200 / HANDLE 12 / SNAP 8; clamp deja ≥64 px de cabeza visible; resize",
      "respeta mínimos y no invierte el rect; snapped imanta a 0, al centro y al borde derecho/inferior.",
      "Tests en el mismo archivo: cada ancla mueve el borde correcto y el opuesto queda quieto; el mínimo",
      "no se cruza; arrastrar fuera y volver no acumula error; hit prioriza esquinas; snap a 7 px imanta.",
      "Cerrá con `scripts/dev.sh check -p metamind`.",
    ].join("\n"),
  },
  {
    label: "estado multi-instancia",
    brief: [
      "Archivos tuyos: crates/app/src/grapher/mod.rs (944 LOC) y crates/app/src/grapher/host.rs (nuevo).",
      "Implementá el contrato: GraphId, Row{color,visible}, View2D, Slider, Analysis, Grapher{id,z,rect,",
      "mesh,view,show_grid,show_axes,sliders,analysis,trace,...} y el contenedor Graphers con add/dup/",
      "close/focus/get/iter/topmost/clamp_all/cascade. `Grapher::default()` sigue existiendo.",
      "No rompas el modelo de edición (caret/anchor, MAX_ROWS/MAX_ROW_BYTES, validate). `sync_sliders`",
      "deriva de `Expr::free_vars` y respeta el valor previo. `animate` avanza ±step y rebota en los topes.",
      "Tests: 3 ventanas se apilan con z creciente; close de la activa enfoca la siguiente; topmost respeta",
      "z y rect; cascade no deja dos ventanas exactamente encima; zoom/pan/fit mantienen x0<x1 y no cruzan",
      "log ≤0; sync_sliders conserva valores.",
      "Cerrá con `scripts/dev.sh check -p metamind` (va a fallar si panel/actions todavía no están: es",
      "esperado, reportá sólo los errores de TU archivo).",
    ].join("\n"),
  },
  {
    label: "teclado 5 páginas",
    brief: [
      "Archivo tuyo: crates/app/src/grapher/keys.rs (645 LOC). Implementá las 5 páginas del contrato con",
      "paridad Grafito: 123, ƒ(x), abc, 3D, FIS. Cada Key: label, insert ASCII, aria humano, kind.",
      "Reglas de diseño: 6 columnas; labels de acción cortos; el insert SIEMPRE debe parsear (probalo contra",
      "metmind_plot::Expr::parse o contra el parser de source, según corresponda); nada de unicode en el",
      "insert salvo π→pi ya sanitizado; las teclas de directiva (`mesh: 32`, `window: ...`) se marcan como",
      "tales y el panel las trata distinto.",
      "Sumá al enum KeyPage las 2 páginas nuevas sin romper `page_label`/`next_page` ni los tests viejos.",
      "Tests en el archivo: toda tecla de texto parsea o es directiva conocida; ninguna fila supera 6; cada",
      "página tiene ≤3 filas visibles en 300 px; los aria no repiten el label crudo.",
      "Cerrá con `scripts/dev.sh check -p metamind`.",
    ].join("\n"),
  },
  {
    label: "CSS del grapher",
    brief: [
      "Archivo tuyo: crates/app/src/base.css — SÓLO el bloque `.exc-grapher*` y nodos nuevos del grapher",
      "(rg -n 'exc-grapher'). No toques otras reglas.",
      "Objetivo: que el panel se vea como una app de escritorio moderna: cabeza compacta, chips, sombra",
      "imposible→borde sutil, anclas de resize visibles en hover (8 px, esquina redondeada, contraste),",
      "teclado debajo con teclas de 30–34 px, foco por borde, hover por fondo, activo por acento, sin",
      "transiciones que el painter no pueda animar. Nada de % en min/max. Usá variables existentes",
      "(--background-*, --text-*, --interactive-accent) y agregá las que falten con prefijo --graph-.",
      "Documentá arriba del bloque una tabla token→valor y en qué archivo Rust se calcula la geometría.",
      "Verificá con `rg -n 'exc-grapher' crates/app/src/base.css` que no rompiste selectores existentes.",
      "Cerrá con un `scripts/dev.sh check -p metamind` (el CSS se valida igual por el parser propio).",
    ].join("\n"),
  },
  {
    label: "tokens y contraste",
    brief: [
      "Archivos tuyos: crates/app/src/contrast.css y crates/theme-engine (si tiene tokens) — NO base.css.",
      "Definí la escala del grapher y del tablero: espaciado 2/4/6/8/12/16/24, radios 4/6/8, alturas de",
      "control 24/28/32/36, tipografías 11/12/13/14, y pares de color con contraste ≥4.5:1 en claro y",
      "oscuro (calculá el ratio y listalo). Agregá tokens `--graph-*` que base.css pueda consumir.",
      "Entregá en el informe la tabla token→valor→ratio medido y el archivo donde vive cada uno.",
      "Cerrá con `scripts/dev.sh check -p metamind`.",
    ].join("\n"),
  },
  {
    label: "pestañas y densidad",
    brief: [
      "Archivo tuyo: crates/app/src/panes.rs. Pulido de la barra de pestañas y la densidad del shell:",
      "alturas consistentes, hit areas ≥24 px, estado activo claro, botón cerrar sólo en hover+activo,",
      "overflow con scroll horizontal contenido, drag hint, tooltip con ruta completa.",
      "No cambies el modelo de datos de panes ni los actions existentes; sólo geometría, clases y textos",
      "cortos. Medí con las leyes del motor (sin % en min/max, sin box-shadow).",
      "Tests en el archivo o en el módulo: una pestaña activa como máximo; cerrar la última no deja el pane",
      "vacío; 12 pestañas a 360 px no desbordan la barra.",
      "Cerrá con `scripts/dev.sh check -p metamind`.",
    ].join("\n"),
  },
];

const waveAReports = await parallel(waveA.map((t) => () =>
  run(brief(t.brief), { label: t.label, tier: "worker", tools: ["read", "bash", "write", "edit"] })));
log("ventana: " + waveAReports.filter((r) => !r.startsWith("FALLO")).length + "/6");

// ─────────────────────────────────────────────────────────────────────────────
phase("Spine");

const waveB = [
  {
    label: "comandos del grapher",
    brief: [
      "Archivo tuyo: crates/app/src/grapher/actions.rs (667 LOC).",
      "Reescribí el despacho al esquema `exc:graph:<id>:<cmd>[:<arg>]` del contrato, con fallback a la",
      "ventana activa para `exc:graph-<cmd>` viejo. Todos los comandos de la tabla, con validación de arg",
      "y sin panics. La edición de texto (caret, selección, IME, flechas, Home/End, Ctrl+A/C/X/V) se queda",
      "como está, pero `Enter` abre renglón y valida, `Shift+Enter` inserta renglón, `Escape` sale de",
      "edición. Live-plot: después de cada mutación, `apply` silencioso (sin cerrar edición ni borrar el",
      "error de la fila). Comandos nuevos: zoom/pan/fit/log x/y/color/visible/add-row/del-row/analysis/",
      "slider/play/export/trace/dup/front/close/new/new3d/arrange.",
      "Tests en el archivo: cada comando de la tabla devuelve true y cambia el estado esperado; un `id`",
      "inexistente no rompe; el fallback sin id funciona; un arg inválido es no-op.",
      "Cerrá con `scripts/dev.sh check -p metamind`.",
    ].join("\n"),
  },
  {
    label: "panel rediseñado",
    brief: [
      "Archivo tuyo: crates/app/src/grapher/panel.rs (845 LOC).",
      "Rehacé el layout según el contrato: cabeza 30 px (título corto + chip 2D/3D + chip ⌨ + ⋯ + ×), plot",
      "arriba con flex-grow, tira de curvas (≥2 filas), tira de sliders, teclado ABAJO plegable, CERO pie",
      "de ayuda. Borrá el nodo `.exc-grapher-foot` y todo texto tipo «Enter grafica». Pintá las 8 anclas",
      "de resize con `window::anchor_rects` (12×12 esquinas, 8×12 bordes) usando divs con clase e",
      "`action` `exc:graph:<id>:resize:<anchor>`; el hit-test real lo hace S9.",
      "Cada `action` que emitas debe existir en la tabla del contrato con el id de la instancia.",
      "Responsive: 300/360/420/560/900/1440 px de ancho; el teclado muestra 3 filas y scrollea por páginas;",
      "a 300 el título se trunca con elipsis; nunca texto < 11 px; nada se solapa.",
      "Tests: sin nodo `.exc-grapher-foot`; el plot está antes que el teclado en el DOM; a 7 anchos no hay",
      "solape (rects disjuntos); con keys_open=false el plot crece; toda action tiene forma válida.",
      "Cerrá con `scripts/dev.sh check -p metamind`.",
    ].join("\n"),
  },
  {
    label: "integración en el tablero",
    brief: [
      "Archivo tuyo: crates/app/src/excalidrawview.rs (zona grapher: rg -n 'grapher|graph-').",
      "Cambiá `grapher: Option<Grapher>` por `graphers: Graphers`. Enrutado del puntero en este orden:",
      "ancla de resize → cabeza (arrastre con snap) → plot (órbita 3D / traza 2D / zoom con rueda) →",
      "teclado → cuerpo. Un clic en cualquier parte trae la ventana al frente. Máquina de arrastre con",
      "estado explícito (mover/redimensionar), umbral 3 px, sin perder el puntero al salir del lienzo.",
      "Toolbar del tablero: botón gráfico abre/crea instancia (2D con clic, 3D con Shift o menú), indicador",
      "de cuántas ventanas hay, `exc:graph-arrange`. Escape cierra el menú, no la ventana.",
      "Ocultá la zoombar del tablero sólo si una hoja la tapa (comportamiento actual), no por ventana.",
      "Tests: dos ventanas y clic en la de atrás la enfoca; arrastre de 40 px mueve 40; resize por esquina",
      "SE cambia w/h sin mover x/y; click en plot no mueve la ventana; teclado recibe foco.",
      "Cerrá con `scripts/dev.sh check -p metamind`.",
    ].join("\n"),
  },
  {
    label: "iconos y spans",
    brief: [
      "Archivos tuyos: crates/app/src/icons.rs y crates/app/src/rich.rs (sólo lo que el grapher necesita).",
      "Agregá los íconos que faltan para: nueva ventana, duplicar, cerrar ventana, cerrar todas, acomodar,",
      "ancla/grip, log x, log y, integral, derivada, tangente, raíz, tabla, exportar, play/pause, ojo/ojo",
      "tachado, candado de aspecto. Trazos de 1.5 px en viewBox 16, mismo estilo que los existentes.",
      "En rich.rs: si el plot necesita un nodo nuevo (crosshair, área sombreada, punto de traza), agregalo",
      "con la misma API y sin romper los rich nodes viejos.",
      "Tests: todo nombre pedido existe; ningún path queda vacío; `cargo check -p metamind` verde.",
      "Cerrá con `scripts/dev.sh check -p metamind`.",
    ].join("\n"),
  },
  {
    label: "menú y atajos",
    brief: [
      "Archivo tuyo: crates/app/src/menu.rs.",
      "Entradas del grapher en el menú y la paleta: Nuevo graficador (2D), Nuevo graficador (3D),",
      "Duplicar, Acomodar ventanas, Cerrar todas, Exportar PNG/SVG, Ayuda de teclas. Atajos:",
      "Ctrl+Shift+G nuevo, Ctrl+Shift+D duplicar, Ctrl+Shift+W cerrar activa, F1 con el panel abierto",
      "muestra la chuleta de teclas (panel efímero, no texto permanente en el grapher).",
      "Registrá los atajos donde el repo ya registra los suyos (rg -n 'KeyBinding|shortcut|chord' crates/app).",
      "No dupliques ids de comando; reusá `exc:graph-*`.",
      "Tests: el atajo dispara el comando esperado; no colisiona con uno existente; la paleta lista las 7.",
      "Cerrá con `scripts/dev.sh check -p metamind`.",
    ].join("\n"),
  },
  {
    label: "accesibilidad",
    brief: [
      "Archivo tuyo: crates/app/src/a11y.rs (más los labels que falten, pero sin tocar panel.rs: los",
      "describís). Objetivo: que el grapher se pueda usar con lector de pantalla y teclado.",
      "Reglas: todo nodo con `action` tiene aria-label humano (nunca `exc:graph-3:key:sin(`); el panel",
      "anuncia «Graficador N, 2D, 3 trazos» al enfocar; cambios de estado por `role=status`; orden de",
      "tabulación = orden visual; foco visible por borde; Escape devuelve el foco al tablero; hit areas",
      "≥28 px o padding equivalente; contraste ≥4.5:1.",
      "Tests: recorrer el DOM del panel y fallar si algún action no tiene label o si el label contiene",
      "`exc:`; un panel de 2 ventanas anuncia la activa; el foco vuelve al tablero con Escape.",
      "Cerrá con `scripts/dev.sh check -p metamind`.",
    ].join("\n"),
  },
];

const waveBReports = await parallel(waveB.map((t) => () =>
  run(brief(t.brief), { label: t.label, tier: "worker", tools: ["read", "bash", "write", "edit"] })));
log("spine: " + waveBReports.filter((r) => !r.startsWith("FALLO")).length + "/6");

// ─────────────────────────────────────────────────────────────────────────────
phase("Datos y UI");

const waveC = [
  {
    label: "preferencias del grapher",
    brief: [
      "Archivo tuyo: crates/app/src/settings.rs.",
      "Preferencias del grapher persistidas con el mecanismo que ya usa settings: modo por defecto (2D/3D),",
      "teclado abierto/cerrado, tema de trazos (paleta), pasos de malla, snap on/off, live-plot on/off,",
      "mostrar grilla/ejes. Las ventanas abiertas NO se persisten entre sesiones; el layout sí se puede",
      "recordar por tipo (último tamaño y posición).",
      "UI de preferencias: 6 filas compactas con switch, sin texto de ayuda largo.",
      "Tests: default sin archivo; ida y vuelta a disco; una preferencia desconocida no rompe el archivo.",
      "Cerrá con `scripts/dev.sh check -p metamind`.",
    ].join("\n"),
  },
  {
    label: "shell y estados vacíos",
    brief: [
      "Archivo tuyo: crates/app/src/shell.rs.",
      "Pulido: barra de estado con pistas contextuales cortas cuando el grapher está activo («arrastrá para",
      "mover · esquinas para redimensionar»), tooltip de una línea, estado vacío del tablero sin párrafos,",
      "indicador de ventanas abiertas. Nada de texto permanente dentro del grapher.",
      "Sin tocar el layout de otras vistas; sólo esta capa. Medí a 360 y 1440 px.",
      "Tests: el hint aparece y desaparece con el grapher; el estado vacío no rompe el layout.",
      "Cerrá con `scripts/dev.sh check -p metamind`.",
    ].join("\n"),
  },
  {
    label: "primitivas del painter",
    brief: [
      "Archivo tuyo: crates/metamind-ui/src/scene.rs.",
      "Si falta para el plot, agregá primitivas: polilínea con joins redondeados, arco, círculo relleno,",
      "dash pattern, gradiente vertical simple, texto rotado 0/90 (etiquetas de ejes), clip a rect.",
      "Cada una con doc comment, test unitario de geometría (puntos dentro del rect, dash no excede el",
      "largo) y sin romper `Cmd::FillPoly` que ya existe.",
      "Cerrá con `scripts/dev.sh check -p metamind-ui`.",
    ].join("\n"),
  },
  {
    label: "export del plot",
    brief: [
      "Archivos tuyos: crates/app/src/grapher/export.rs (nuevo) y su cableado mínimo en actions.rs SOLO si",
      "el contrato lo deja (si no, reportá la firma).",
      "Implementá: PNG desde el display list del plot (usa el Pixmap/Canvas existente), SVG desde",
      "`metmind_plot::display::to_svg`, CSV desde la tabla de valores. Nombre con timestamp, guardado en",
      "la carpeta de la nota o en Descargas, aviso corto «Guardado en …» (una línea, se va solo).",
      "Export debe funcionar con la ventana en cualquier tamaño y modo (2D y 3D).",
      "Tests: el SVG tiene <svg> y ≥2 <path>; el CSV tiene encabezado x,y y N filas; el PNG tiene ancho y",
      "alto pedidos; sin panics si no hay curvas.",
      "Cerrá con `scripts/dev.sh check -p metamind`.",
    ].join("\n"),
  },
];

const waveCReports = await parallel(waveC.map((t) => () =>
  run(brief(t.brief), { label: t.label, tier: "worker", tools: ["read", "bash", "write", "edit"] })));
log("datos/UI: " + waveCReports.filter((r) => !r.startsWith("FALLO")).length + "/4");

// ─────────────────────────────────────────────────────────────────────────────
phase("Tests");

const tests = [
  {
    label: "tests ventana",
    file: "crates/app/tests/grapher_window.rs",
    brief: [
      "Archivo tuyo: crates/app/tests/grapher_window.rs (nuevo).",
      "Cubrí: dos/tres instancias con z distinto y foco por clic; arrastre con snap a borde y centro; las 8",
      "anclas redimensionan el borde correcto y respetan mínimos; clamp al cambiar de tamaño de lienzo;",
      "close/dup/arrange; el rect de cada ventana no se pisa con el de otra.",
      "Usá la API real del contrato (Rect/Anchor/window::*/Graphers). Sin tocar código de producción: si",
      "falta API, reportá la firma y escribí el test con `#[ignore]` + el motivo.",
      "Cerrá con `scripts/dev.sh test -p metamind --test grapher_window`.",
    ].join("\n"),
  },
  {
    label: "tests teclado",
    file: "crates/app/tests/grapher_keys.rs",
    brief: [
      "Archivo tuyo: crates/app/tests/grapher_keys.rs (ya existe: extendelo, no lo tires).",
      "Cubrí las 5 páginas: todo `insert` de texto parsea en el motor o es directiva conocida; labels",
      "únicos por página; aria humano; la tecla de página cicla 5; 3D inserta lo que el contrato lista;",
      "FIS inserta constantes numéricas válidas; ninguna tecla con `insert` vacío y sin `action`.",
      "Cerrá con `scripts/dev.sh test -p metamind --test grapher_keys`.",
    ].join("\n"),
  },
  {
    label: "tests panel",
    file: "crates/app/tests/graph_panel.rs",
    brief: [
      "Archivo tuyo: crates/app/tests/graph_panel.rs (extendelo).",
      "Cubrí el layout nuevo: el plot está antes que el teclado en el DOM; NO existe `.exc-grapher-foot`;",
      "ningún texto visible contiene «Enter grafica»; a 300/360/420/560/900/1440 px los rects no se",
      "solapan; el teclado se pliega y el plot crece; las 8 anclas existen en el DOM con action válida;",
      "con 2 ventanas cada uno emite su propio id.",
      "Cerrá con `scripts/dev.sh test -p metamind --test graph_panel`.",
    ].join("\n"),
  },
  {
    label: "tests motor",
    file: "crates/metmind-plot/tests/parity.rs",
    brief: [
      "Archivo tuyo: crates/metmind-plot/tests/parity.rs (nuevo).",
      "Paridad numérica: explícita/implícita/paramétrica/polar; log; ticks 1-2-5 y de π; derivada, integral,",
      "tangente, raíces, extremos, intersección, tabla; superficie y sus normales; sólidos y atractores",
      "acotados; export SVG/CSV. Tolerancias explícitas y mensajes que digan el error real.",
      "Cerrá con `scripts/dev.sh test -p metmind-plot --test parity`.",
    ].join("\n"),
  },
  {
    label: "tests comandos",
    file: "crates/app/tests/grapher_actions.rs",
    brief: [
      "Archivo tuyo: crates/app/tests/grapher_actions.rs (nuevo).",
      "Un test por comando del contrato: cada uno devuelve true, cambia el estado esperado y no rompe al",
      "repetirse; el fallback sin id va a la activa; id inexistente = false y estado intacto; todo `action`",
      "que el panel emite con 2 ventanas abiertas resuelve a una ventana. Test de cobertura: recorrer el",
      "DOM de una ventana y fallar si alguna `action` no está en la tabla o no es `exc:graph:`.",
      "Cerrá con `scripts/dev.sh test -p metamind --test grapher_actions`.",
    ].join("\n"),
  },
];

const testReports = await parallel(tests.map((t) => () =>
  run(brief(t.brief), { label: t.label, tier: "worker", tools: ["read", "bash", "write", "edit"] })));
log("tests: " + testReports.filter((r) => !r.startsWith("FALLO")).length + "/5");

// ─────────────────────────────────────────────────────────────────────────────
phase("Verificación");

const fixer = await run(brief([
  "Sos el fixer. El repo está a mitad de un pase grande y probablemente no compile.",
  "1. Corré `scripts/dev.sh check --workspace --all-targets 2>&1 | tail -80`.",
  "2. Arreglá en orden: crates/metmind-plot → crates/metamind-ui → crates/app. Cambios mínimos, sin",
  "   rediseñar: nombres, firmas, imports, campos, tipos. Podés editar CUALQUIER archivo, pero no revertir",
  "   features ni borrar tests: si un test quedó contra una API vieja, adaptalo a la API del contrato.",
  "3. Repetí hasta verde. Un build a la vez.",
  "4. Al final: `scripts/dev.sh check --workspace --all-targets` y `scripts/dev.sh test -p metamind",
  "   --test grapher --test grapher_window --test grapher_keys --test graph_panel --test grapher_actions`.",
  "Informe: qué estaba roto, qué tocaste (archivo:línea), salida final de los dos comandos. Si algo no se",
  "puede arreglar sin diseño, decilo y dejá el resto verde.",
].join("\n")), { label: "fixer de compilación", tier: "worker", tools: ["read", "bash", "write", "edit"] });
log("fixer terminado");

const verify = await parallel([
  () => run(brief([
    "Gate de calidad. Corré y pegá la salida:",
    "`scripts/dev.sh fmt` (aplicá), `scripts/dev.sh clippy --workspace --all-targets -- -D warnings`,",
    "y `scripts/dev.sh check --workspace --all-targets`. Arreglá SÓLO warnings de formato y lints triviales",
    "(imports sin usar, `clone` innecesario, `&String`→`&str`). No cambies semántica. Si un lint requiere",
    "rediseño, agregalo con `#[allow]` y un comentario que explique por qué, y reportalo.",
    "Informe: antes/después de cada comando.",
  ].join("\n")), { label: "fmt y clippy", tier: "worker", tools: ["read", "bash", "write", "edit"] }),
  () => run(brief([
    "Suite completa. Corré `scripts/dev.sh test --workspace 2>&1 | tail -120`.",
    "Arreglá los tests que fallen por API vieja (no los borres). Si un test falla por un bug real del",
    "código, arreglá el código si es ≤20 líneas; si no, marcá el test `#[ignore]` con un comentario que",
    "diga qué bug lo bloquea y reportalo como hallazgo.",
    "Informe: total pass/fail/ignored por crate y el detalle de cada fallo.",
  ].join("\n")), { label: "suite completa", tier: "worker", tools: ["read", "bash", "write", "edit"] }),
  () => run(brief([
    "Evidencia visual. Con `metamind screenshot` (crates/app/src/cli.rs:21) o crates/app/examples/",
    "grapher_shot.rs, armá una bóveda temporal en /tmp y capturá en " + SHOTS + ":",
    "1. grapher 2D con y=sin(x) y y=x^2-3 a 360×640, 560×430, 900×700, 1440×900, 2560×1440.",
    "2. teclado plegado (action `exc:graph-1:keys`).",
    "3. 3D z=x^2+y^2 sólido a 900×700 y 560×430.",
    "4. dos instancias abiertas a la vez, una movida y redimensionada.",
    "5. una implícita, una polar y una paramétrica.",
    "Nombralos con tamaño y caso. Para cada PNG decí qué se ve y si el teclado está debajo del plot.",
    "Si el CLI no puede abrir el grapher, escribí crates/app/examples/grapher_shot.rs (es tuyo) y comentá",
    "cómo se usa. Cerrá con la lista de archivos y sus tamaños en bytes.",
  ].join("\n")), { label: "evidencia visual", tier: "worker", tools: ["read", "bash", "write", "edit"] }),
  () => run(brief([
    "Revisión adversaria, SÓLO lectura. No edites nada.",
    "Leé el diff: `git -C " + R + " diff --stat` y los archivos nuevos (git status). Buscá: botones que",
    "emiten actions inexistentes, comandos sin efecto, estados imposibles, doble fuente de verdad,",
    "panics por índice/char boundary, allocs por frame, texto de ayuda que sobrevive, anclas que no",
    "responden, z-order invertido, accesibilidad que anuncia `exc:`, tests que no prueban nada.",
    "Entregá 15 hallazgos máximo, cada uno con file:line, por qué importa y el fix mínimo. Ordenalos por",
    "severidad y marcá los 3 que bloquean la entrega.",
  ].join("\n")), { label: "revisión adversaria", tier: "reviewer", tools: ["read", "bash"] }),
  () => run(brief([
    "Revisión de UX sobre la evidencia. Mirá los PNG de " + SHOTS + " (leelos con la tool de imágenes) y",
    "el CSS del grapher. Evaluá: ¿se entiende sin leer? ¿el teclado estorba? ¿las anclas se ven? ¿la",
    "jerarquía es clara a 360 y a 2560? ¿hay texto al pedo?",
    "Entregá 10 ajustes concretos con px/token y el archivo que los implementa, ordenados por impacto.",
    "Si un PNG no muestra lo que debería, decilo primero.",
  ].join("\n")), { label: "revisión de UX", tier: "reviewer", tools: ["read", "bash"] }),
  () => run(brief([
    "Presupuesto de performance del grapher. Medí con un test o bench temporal en /tmp: muestreo de una",
    "curva a 1440 px, implícita 256², superficie 48×48 sólida con sombreado, atractor 20k puntos, y el",
    "panel completo con 2 ventanas. Reportá ms y MB por caso, y el cuello de botella con file:line.",
    "Si algo supera 16 ms por frame en debug, decí cuánto y qué habría que cambiar (no lo cambies vos",
    "salvo que sean ≤10 líneas en un archivo que nadie más toca: en ese caso reportalo).",
  ].join("\n")), { label: "presupuesto de perf", tier: "worker", tools: ["read", "bash"] }),
].map((f) => f));

const verifyReports = verify;
log("verificación: " + verifyReports.filter((r) => !String(r).startsWith("FALLO")).length + "/6");

// ─────────────────────────────────────────────────────────────────────────────
phase("Cierre");

const closeReports = await parallel([
  () => run(brief([
    "Instalación y humo. NO toques código de features.",
    "1. Averiguá cómo se instala el binario: ~/.local/bin/metmind → metamind (symlink). Mirá el nombre de",
    "   paquete/bin del workspace y cómo se construyó la última vez (mtime de ~/.local/bin/metamind).",
    "2. Construí el binario de release con `scripts/dev.sh build --release -p metamind` (una vez).",
    "3. Respaldá el binario actual (`cp -a` a ~/.local/bin/metamind.bak-$(date +%s)) y copiá el nuevo",
    "   encima. Verificá `~/.local/bin/metamind --version` y que arranque con `--help`.",
    "4. Corré un humo con `metamind screenshot` sobre una bóveda temporal con el grapher abierto y guardá",
    "   el PNG en " + SHOTS + "/smoke.png.",
    "Informe: rutas, tamaños, versión, y si el humo salió.",
  ].join("\n")), { label: "instalar y humo", tier: "worker", tools: ["read", "bash", "write", "edit"] }),
  () => run(brief([
    "Síntesis. Escribí " + R + "/docs/grapher-41/ENTREGA.md (único archivo tuyo) con:",
    "1. Veredicto en la primera línea: verde / verde con deuda / rojo, y por qué.",
    "2. Punto por punto lo que pidió el operador (los 8 puntos del contrato), con estado y el file:line que",
    "   lo prueba. Si algo no se hizo, va primero y sin maquillaje.",
    "3. Arquitectura nueva: árbol de archivos con una línea de rol.",
    "4. Paridad Grafito: tabla implementado / falta.",
    "5. Gate: salida de fmt, clippy, test y los PNGs con qué muestra cada uno.",
    "6. Deuda ordenada por impacto, con archivo por ítem.",
    "Máximo 1200 palabras. Sin relleno.",
    "",
    "Material:",
    "fixer: " + fixer.slice(0, 1200),
    "verificación: " + verifyReports.map((r) => String(r).slice(0, 900)).join(" | "),
  ].join("\n")), { label: "documento de entrega", tier: "synthesizer", tools: ["read", "bash", "write"] }),
]);

return {
  workflow: "metmind-41",
  agents: 5 + 1 + 6 + 6 + 6 + 4 + 5 + 1 + 6 + 2,
  truth: truth.slice(0, 1200),
  plan: contract.slice(0, 900),
  engines: engineReports.map((r) => String(r).slice(0, 300)),
  window: waveAReports.map((r) => String(r).slice(0, 260)),
  spine: waveBReports.map((r) => String(r).slice(0, 260)),
  data: waveCReports.map((r) => String(r).slice(0, 260)),
  tests: testReports.map((r) => String(r).slice(0, 260)),
  fixer: fixer.slice(0, 1200),
  verify: verifyReports.map((r) => String(r).slice(0, 900)),
  close: closeReports.map((r) => String(r).slice(0, 1200)),
  shots: SHOTS,
  doc: R + "/docs/grapher-41/ENTREGA.md",
};
