export const meta = {
  name: "metmind_grapher_40e",
  description: "Reconstruye el grapher: teclado completo y retraible bajo el plot, 3D real, motor de plotting y paridad con Grafito",
  phases: [
    { title: "Mapa" },
    { title: "Especificaciones" },
    { title: "Extraccion" },
    { title: "Motores" },
    { title: "UI-A" },
    { title: "UI-B" },
    { title: "Tests" },
    { title: "Verificacion" },
    { title: "Sintesis" },
  ],
};

const R = "/home/diez/proyectos/RustSidian";
const G = "/home/diez/Documentos/github/Grafito";
const S = R + "/docs/specs";
const spec = (k) => S + "/" + k + ".md";
const j = (a) => a.join("\n");

const BASE = j([
  "REPO: " + R,
  "GRAFITO: " + G + " (GeoGebra-like en Rust, GPL-3.0-or-later, autor: el operador)",
  "CONTRATO: " + R + "/docs/GRAPHER-CONTRACT.md -- leelo ENTERO primero: firmas publicas,",
  "propiedad de archivos y leyes del motor de UI. Si tu criterio choca con el contrato, gana el",
  "contrato; si el contrato esta mal, decilo en tu informe y no lo cambies (nadie lo edita aca).",
  "ANTECEDENTE: " + R + "/docs/AUDIT-40D.md secciones 1, 3, 4, 5. No re-descubras lo ya medido.",
  "",
  "ESTADO REAL (medido, no supuesto):",
  "- El panel del grapher vive entero en crates/app/src/excalidrawview.rs:1963-2054. Orden",
  "  vertical hoy: cabeza, tabs 2D/3D, expresion, TECLADO, Graficar, pie, plot. El teclado esta",
  "  ARRIBA del plot y no se retrae solo: se pliega el panel entero. Bug 1 del operador.",
  "- El 3D vive en crates/metmind-plot/src/surface.rs pero es un alambre con proyeccion ortografica",
  "  fija, sin orbitar, sin ejes con etiquetas, sin solido. Bug 2.",
  "- Paridad con Grafito: metmind-plot solo tiene Curve::Explicit y Curve::SampleTable. Sin",
  "  parametricas, polares, implicitas, variables, log, ticks 1-2-5 ni analisis. 19 funciones en",
  "  total. Bug 3.",
  "- La funcion 'log' del lexer es en realidad ln (crates/metmind-plot/src/expr.rs:55).",
  "- El caret es implicito (siempre al final del String) y Backspace borra el ultimo byte.",
  "- El repo esta SUCIO (54 archivos WIP de sesiones previas). NO reviertas nada: ni git checkout,",
  "  ni git reset, ni git stash, ni git clean. Solo agregar y editar.",
  "",
  "REGLAS DURAS:",
  "1. UN ESCRITOR POR ARCHIVO. Solo tocas los archivos que tu tarea lista. Si necesitas un cambio",
  "   en un archivo ajeno, lo describes en tu informe: lo hace el duenio o el fixer.",
  "2. Un solo build por workspace: SIEMPRE scripts/dev.sh (toma flock). Nunca cargo pelado, nunca",
  "   dos builds en paralelo, nunca cargo test --workspace (lo corre la fase de tests). Tu unico",
  "   build permitido es scripts/dev.sh check -p <crate>, UNA vez al final de tu tarea.",
  "3. Codigo en ingles (identificadores y comentarios). Textos de UI en espanol rioplatense.",
  "4. Nada de dependencias nuevas. Nada de unsafe. Lints del workspace en deny: cero warnings.",
  "5. Doc comment en cada funcion publica. Nombre de test que describa la propiedad, no el caso.",
  "6. Cita archivo:linea o URL en tu informe. Sin verificacion, deci sin verificar.",
]);

const SPECS = [
  { k: "keys-2d", l: "teclado 2D", b: j([
    "Disena el teclado virtual 2D COMPLETO. Hoy son 32 teclas en 8 filas (excalidrawview.rs:2013-2030)",
    "y le faltan casi todas las funciones. Paridad con la calculadora de Grafito: busca la paleta de",
    "entrada en " + G + "/crates (rg palette|keypad|insert_|symbol) y contrasta con las 19 funciones",
    "de metmind-plot (expr.rs:19-65).",
    "Entrega: tabla de 3 paginas (Basico / Funciones / Avanzado) con filas exactas, label visible,",
    "insert ASCII, aria; que teclas faltan y por que (file:line); geometria por fila en px para",
    "paneles de 300, 360, 420 y 520 px (tecla 34 px de alto, gap 4, fuente nunca debajo de 11 px);",
    "que teclas son de accion y como se distinguen.",
  ]) },
  { k: "keys-3d", l: "teclado 3D", b: j([
    "Disena lo que el modo 3D necesita: barra de camara y teclado propio. Lee",
    G + "/crates/grafito-geometry/src/types3d.rs:494-990 (Camera3D) y busca la UI de orbita en",
    G + "/crates/grafito-render/src/render_3d.rs.",
    "Entrega: controles del 3D (Solido/Alambre, Orto/Persp, reset, mesh mas y menos, yaw y pitch con",
    "drag y con teclas); filas exactas del teclado 3D (x, y, ^, funciones de dos variables, z=,",
    "window:, mesh:); como se ve el arrastre sobre el plot (cursor, umbral, 0.6 grados por px, pitch",
    "a mas menos 85 grados); inventario de iconos nuevos con nombre exacto. Hoy existen chart,",
    "minimize, maximize, x, rotate-ccw, chevron-down, collapse; NO existen chevron-up, cube, keyboard.",
  ]) },
  { k: "caret", l: "edicion y caret", b: j([
    "Define el modelo de edicion de la fuente, que hoy no existe (append-only, caret al final,",
    "Backspace igual a pop del ultimo byte: excalidrawview.rs:524-534).",
    "Entrega: caret y anchor como byte offsets siempre en char boundary; insert reemplaza seleccion y",
    "si el texto termina en parentesis de apertura agrega el de cierre y deja el caret adentro;",
    "Backspace, Delete, flechas, Home, End y Ctrl+A justificados; filas multiples con Enter,",
    "Shift+Enter y flechas arriba y abajo; sanitize de IME y teclado de telefono (pi, por, dividido,",
    "menos tipografico, raiz, cuadrado, al cubo, menor o igual, mayor o igual, punto medio) con",
    "descarte del resto no-ASCII; que teclas NO deben llegar al tablero con el panel abierto (hoy",
    "Backspace borra el elemento seleccionado: excalidrawview.rs:2506-2512). Cada regla con su test.",
  ]) },
  { k: "layout", l: "geometria del panel", b: j([
    "Define la geometria del panel en px calculados desde Rust, respetando las leyes del motor",
    "(contrato, seccion Leyes; medi dom.rs). El operador pidio textualmente que el teclado se pueda",
    "retraer y que este ABAJO del grafico.",
    "Entrega: orden vertical definitivo (cabeza, tabs, expresion, PLOT, teclado, Graficar, error,",
    "pie) con altura y clase de cada bloque; tres modos (tarjeta de 560 o mas, hoja debajo de 560,",
    "hoja sobre workspace con menos de 320 de alto) con numeros exactos; el chevron que pliega el",
    "TECLADO y no el panel, y el estado con el teclado cerrado (el plot crece); convivencia con la",
    "barra de herramientas y el panel de estilo a 360, 390, 560, 768, 900, 1440 y 4K; alto minimo",
    "del plot en 2D y 3D y que pasa si no entra.",
  ]) },
  { k: "engine-2d", l: "motor 2D", b: j([
    "Especifica el motor 2D de metmind-plot para llegar a paridad con Grafito, solo lo verificable.",
    "Lee " + G + "/crates (rg fn sample|marching|parametric|implicit) y comparalo con",
    "crates/metmind-plot/src/sample.rs.",
    "Entrega: muestreo adaptativo exacto (sonda anti-alias, profundidad, criterio de error en px,",
    "deteccion de polo) con seudocodigo y cotas; parametricas y polares con dominio por defecto,",
    "muestras y cierre; implicitas con marching squares, resolucion, costura entre celdas y decision",
    "en la silla; variables libres y sliders via parse_with_vars; que hace Grafito que NO vamos a",
    "hacer y por que. Cada punto con test de aceptacion y con el file:line que lo respalda.",
  ]) },
  { k: "axes", l: "ejes y ticks", b: j([
    "Especifica ejes, grilla y etiquetas. Hoy son 5 lineas fijas (rich.rs:861-885) con labels",
    "repetidos y 1 unidad de x mide 2.7 de y. Lee",
    G + "/crates/grafito-render/src/render_2d.rs:1246-1296 y decí que se porta.",
    "Entrega: algoritmo 1-2-5 con objetivo de 72 px entre ticks, de 3 a 12 ticks; format_tick con",
    "los casos 0, 1, -1, 0.5, 0.001, 1e-7, 1e7, 123456 y -0.00025; log por decadas con etiquetas",
    "10^k y que pasa si la ventana cruza 0; margenes por ancho de la etiqueta mas larga (medido);",
    "eje cero resaltado; como evitar que un circulo salga ovalado sin romper el fit.",
  ]) },
  { k: "surface3d", l: "superficie 3D", b: j([
    "Especifica el 3D real sin GPU. Lee " + G + "/crates/grafito-geometry/src/types3d.rs:494-990,",
    G + "/crates/grafito-render/src/render_3d.rs:4700-4800 y polytopes.rs:4796.",
    "Entrega: camara desde yaw, pitch y dist con base ortonormal, y perspectiva y ortografica con la",
    "MISMA escala en el plano del target (formulas listas para portar); particion del cubo -1..1 por",
    "eje y clamp de z; malla n = clamp(sqrt(area_px/48), 16, 72) con normal por diferencias",
    "centrales, Lambert suave y rampa de color; orden de pintado por profundidad minima de los 4",
    "vertices y por que no el centroide; ejes 3D con etiquetas y grilla del piso; presupuesto de",
    "celdas y ms por frame; que NO se hace (oclusion entre quads, z-buffer, transparencia) y por que.",
  ]) },
  { k: "grafito-parity", l: "paridad Grafito", b: j([
    "Inventario de paridad leido del repo, no de memoria. Recorre " + G + "/crates y arma la tabla:",
    "capacidad, crate:archivo:linea, ya lo tiene metmind-plot, decision (portar, adaptar, no).",
    "Cubri muestreo, parametricas, polares, implicitas, inecuaciones, sliders y variables, analisis",
    "(raices, extremos, asintotas), ticks y log, camara 3D, mallas implicitas, matrices",
    "(rank, null, eigen, svd), politopos N-D y la calculadora o paleta de entrada. Marca lo que",
    "Grafito tiene y metmind-plot no, con severidad y esfuerzo. Maximo 40 filas.",
  ]) },
  { k: "css", l: "CSS del grapher", b: j([
    "Especifica el CSS completo del grapher dentro de las leyes del motor: nada de porcentaje en",
    "min/max, nada de calc con porcentaje, nada de box-shadow (medi dom.rs:170-260 y",
    "theme-engine/src/css.rs). Lee base.css:479-502 y base.css:1-120 y decí si existe font-monospace.",
    "Entrega: bloque CSS final por clase .exc-grapher con valores en px; tokens que faltan y donde se",
    "definen; estados (hover, is-active, is-disabled, focus-visible, is-collapsed, is-narrow) sin",
    "opacidad debajo de 0.55; contraste 4.5:1 para texto y 3:1 para bordes con el par de colores",
    "concreto; que no se puede expresar y como se resuelve desde Rust.",
  ]) },
  { k: "a11y", l: "accesibilidad", b: j([
    "Especifica la accesibilidad del grapher. Lee crates/app/src/a11y.rs:40-110 (por que hoy el",
    "panel entero es UN boton con label concatenado) y settings.rs:1736 (patron real de foco).",
    "Entrega: arbol de roles (dialog, toolbar, grid de teclas, textbox) y que soporta de verdad",
    "a11y.rs, con el minimo cambio de una linea si falta; aria-label hablado para CADA tecla de las 3",
    "paginas; foco desde la expresion con Tab a la grilla, flechas, Enter y Space, Escape suelta y",
    "segundo Escape cierra; anuncio de errores; que se rompe hoy y que test lo prueba.",
  ]) },
  { k: "errors", l: "errores y validacion", b: j([
    "Especifica errores y estados vacios. Hoy rich.rs:876 traga el Err y deja un rectangulo vacio.",
    "Entrega: catalogo de errores con mensaje en espanol rioplatense, seco, sin culpar al usuario",
    "(expresion vacia, parentesis sin cerrar, funcion desconocida, variable desconocida, dominio",
    "vacio, ventana invalida, malla fuera de rango, superficie sin puntos finitos, parametrica sin t);",
    "donde se muestra cada uno y con que formato; que se valida al tipear y que al apretar Graficar;",
    "estado vacio del plot; una fila rota no rompe las otras. Cada mensaje con su test.",
  ]) },
  { k: "tests", l: "tests de aceptacion", b: j([
    "Escribi la lista COMPLETA de tests de aceptacion en formato ejecutable. Lee",
    "crates/app/tests/plot_block.rs y excalidraw_view.rs (estilo de la casa: render a Pixmap y",
    "consultar dom y pixeles) y metmind-plot/tests/contract.rs.",
    "Por test: archivo, nombre exacto, que construye, que afirma con valores concretos, que bug",
    "previene. Cubri sin(2*pi*12*x) que no salga recta; un polo que no una ramas; parametro t; polar",
    "cerrada; implicita circulo con area dentro del 5 por ciento; ticks 1-2-5 en 4 ventanas;",
    "format_tick con los 9 casos; log sin cruzar 0; el 3D proyecta dentro del area y los quads salen",
    "de atras a adelante; NaN deja hueco; el panel cabe y el plot esta ARRIBA del teclado a 360x640,",
    "560x430, 900x700 y 1440x900; el teclado se retrae y el plot crece; ninguna tecla repite aria;",
    "log base diez inserta log10(; sin deja el caret adentro; una tecla del sistema no llega al",
    "tablero; 2D a 3D reescribe a z = y vuelve sin perder el texto. Maximo 45 tests.",
  ]) },
];

phase("Mapa");

const map = String(await agent(j([
  BASE,
  "",
  "Sos el cartografo. Producí el mapa que las otras 39 lanes van a usar.",
  "Mapea con rg, sed y read: crates/metmind-plot/src/{expr,sample,spec,display,surface,error}.rs",
  "(firma publica por firma y donde duele); excalidrawview.rs:1963-2054, 2587-2596, 2681-2712,",
  "2292-2345 y 1764 (panel, teclas, arrastre, acciones, boton de la barra); base.css:479-502;",
  "rich.rs:61-69, 140-200 y 838-900; metamind-ui/src/scene.rs:106-145 y 620-660;",
  "metamind-ui/src/dom.rs (que propiedades de style entiende de verdad); icons.rs:1125-1185;",
  "app/tests/plot_block.rs y metmind-plot/tests.",
  "Escribi " + S + "/00-map.md (unico archivo que creas), maximo 1800 palabras: tabla archivo, rol,",
  "firma, riesgo; inventario de acciones exc:graph-*; clases CSS y nodos del panel actual; y una",
  "lista de lo que NO se puede hacer con este motor de UI, con file:line.",
].join("\n")), { label: "mapa del repo", tier: "scout", tools: ["read", "bash", "write"] }));

phase("Especificaciones");

const specReports = await parallel(SPECS.map((t) => () => retry(() => agent(j([
  BASE,
  "",
  "Sos especialista de UNA especificacion. El mapa esta en " + S + "/00-map.md (leelo).",
  "",
  t.b,
  "",
  "Escribi " + spec(t.k) + ". Es el UNICO archivo que tocas. No compiles. No edites codigo.",
].join("\n")), { label: t.l, tier: "worker", tools: ["read", "bash", "write"] }), { attempts: 1 })
  .catch((e) => "FALLO " + t.k + ": " + String(e && e.message ? e.message : e)))));

const specsOk = SPECS.filter((t, i) => !String(specReports[i] || "").startsWith("FALLO")).map((t) => t.k);

phase("Extraccion");

const extraction = String(await agent(j([
  BASE,
  "",
  "Sos el que hace la cirugia estructural. El operador dijo textual: esta mal estructurado. Hoy el",
  "grapher son unas 90 lineas de panel dentro de un archivo de 2806 lineas (excalidrawview.rs).",
  "",
  "OBJETIVO: mover el grapher a crates/app/src/grapher/ con estos archivos y solo estos:",
  "grapher/mod.rs, grapher/keys.rs, grapher/panel.rs, grapher/actions.rs y grapher/camera.rs.",
  "Tambien podes editar crates/app/src/lib.rs (agregar pub mod grapher si corresponde) y",
  "crates/app/src/excalidrawview.rs (sacar lo que se muda y dejar la delegacion).",
  "",
  "Este pase es MECANICO: comportamiento identico al de hoy, ni una mejora. Al terminar:",
  "1. Grapher (con expr: String como hoy, NO la version del contrato todavia), GraphMode y",
  "   GraphDrag viven en grapher/mod.rs y se re-exportan desde ahi.",
  "2. panel.rs tiene pub fn panel con el cuerpo actual de grapher_panel; las filas de teclas quedan",
  "   tal cual en keys.rs.",
  "3. actions.rs tiene pub fn run(v: &mut ExcView, command: &str) -> bool con los brazos graph-*",
  "   que hoy estan en ExcView::run_exc, y exc_key delega ahi el bloque del grapher.",
  "4. camera.rs tiene la parte de arrastre.",
  "5. excalidrawview.rs conserva pub grapher, pub fn grapher_press, exc_text y exc_key delegando,",
  "   sin logica propia del panel.",
  "6. Compila: scripts/dev.sh check -p metamind-app verde, una sola vez.",
  "",
  "Lee " + S + "/00-map.md y " + spec("layout") + " si existen. Los nombres de archivo, clase y accion de hoy NO",
  "cambian en este pase. Informe de 400 palabras maximo: archivos creados, lineas movidas antes y",
  "despues de excalidrawview.rs, salida exacta del check y lo que quedo torcido.",
].join("\n")), { label: "extraer modulo grapher", tier: "worker", tools: ["read", "write", "edit", "bash"] }));

phase("Motores");

const ENGINES = [
  { k: "expr", l: "expr.rs", f: "crates/metmind-plot/src/expr.rs", s: "engine-2d", t: j([
    "Reescribi crates/metmind-plot/src/expr.rs con la API de expr.rs del contrato: las 25 funciones",
    "de Func, log igual a log10 y NO ln, log(b, x) de dos argumentos, parse_with_vars, free_vars,",
    "uses_y, strip_lhs para y=, z=, f(x)=, r= y x=, y sanitize. Conserva el parser Pratt que ya",
    "esta: extiendelo, no lo tires. Los tests existentes siguen pasando. Agrega tests de funciones",
    "nuevas, log, strip_lhs y sanitize. Compila con scripts/dev.sh check -p metmind-plot.",
  ]) },
  { k: "sample", l: "sample.rs", f: "crates/metmind-plot/src/sample.rs", s: "engine-2d", t: j([
    "Reescribi crates/metmind-plot/src/sample.rs conservando TODA la API exportada y agregando",
    "Probe, explicit_path, parametric_path y polar_path del contrato. El muestreo tiene que matar el",
    "aliasing medido: sin(2*pi*12*x) con 240 intervalos hoy sale una recta plana. Sonda anti-alias en",
    "el punto medio, profundidad maxima 6, error maximo 0.5 px, tope de puntos que respeta Limits.",
    "Tests: la sinusoide rapida tiene 40 o mas extremos locales; un polo no une ramas; una",
    "parametrica cerrada empieza y termina cerca; la polar 1+cos(theta) es cerrada. Compila con",
    "scripts/dev.sh check -p metmind-plot.",
  ]) },
  { k: "axes-new", l: "axes.rs", f: "crates/metmind-plot/src/axes.rs (NUEVO)", s: "axes", t: j([
    "Crea crates/metmind-plot/src/axes.rs con Tick, Axes, ticks, ticks_log y format_tick del",
    "contrato. Paso 1-2-5 a 72 px, de 3 a 12 ticks, etiquetas sin ceros de cola, notacion cientifica",
    "solo fuera de 1e-4 a 1e6. Tests: 4 ventanas distintas, los 9 casos raros, log sin cruzar 0.",
    "NO toques lib.rs: lo enlaza otro agente. No compiles, todavia no enlaza, y eso es esperado.",
  ]) },
  { k: "implicit", l: "implicit.rs", f: "crates/metmind-plot/src/implicit.rs (NUEVO)", s: "engine-2d", t: j([
    "Crea crates/metmind-plot/src/implicit.rs con contour de cuatro argumentos mas level y res, del",
    "contrato: marching squares con costura por indice de arista y decision explicita en la silla",
    "(promedio de los 4 valores). res clamp 24 a 256. Tests: la circunferencia x^2+y^2-4 da un solo",
    "contorno cerrado; el area da pi*r^2 mas menos 5 por ciento; una funcion sin cruce devuelve",
    "vacio. NO toques lib.rs. No compiles: no enlaza todavia.",
  ]) },
  { k: "surface", l: "surface.rs", f: "crates/metmind-plot/src/surface.rs", s: "surface3d", t: j([
    "Reescribi crates/metmind-plot/src/surface.rs con Camera3, SurfaceSpec, Quad, Display3 y",
    "surface3 del contrato, conservando surface_display_list y surface_display_list_in como",
    "envoltorios compatibles: los tests de hoy y rich.rs los usan. Proyeccion perspectiva real mas",
    "isometrica, painter algorithm por profundidad minima, normal por diferencias centrales, Lambert",
    "suave, NaN deja hueco, eje del piso con grilla. Tests: el origen proyecta al centro; el orden de",
    "quads es monotono en profundidad; NaN deja hueco; perspectiva y ortografica coinciden en el",
    "plano del target. Compila con scripts/dev.sh check -p metmind-plot; si falla por axes o implicit",
    "sin declarar, informa el error exacto y segui.",
  ]) },
  { k: "source", l: "source.rs", f: "crates/metmind-plot/src/source.rs (NUEVO)", s: "engine-2d", t: j([
    "Crea crates/metmind-plot/src/source.rs con Kind2, Row, Source y parse del contrato. Un renglon",
    "por curva; directivas window:, x:, y:, mesh:, yaw:, pitch:, ortho, solid y wire; comentarios con",
    "numeral y con doble barra; errores por renglon sin abortar el resto. Detecta parametrica como",
    "(cos(t), sin(t)), polar con r =, implicita con x^2+y^2 = 4, explicita con y = o f(x) =, o",
    "desnuda. Tests: cada forma se clasifica; una directiva rota va a errors sin romper las filas; el",
    "texto vacio devuelve un Source vacio sin error. NO toques lib.rs. No compiles.",
  ]) },
  { k: "wire", l: "lib.rs y display.rs", f: "crates/metmind-plot/src/lib.rs y crates/metmind-plot/src/display.rs", s: "engine-2d", t: j([
    "En crates/metmind-plot/src/lib.rs declara mod axes, mod implicit y mod source, y re-exporta",
    "todo lo del contrato. En crates/metmind-plot/src/display.rs agrega pub struct Poly y el campo",
    "polys: Vec<Poly> en DisplayList con su metodo polys, manteniendo strokes, serde e igualdad.",
    "Es un archivo de ENLACE: otros seis agentes estan escribiendo axes.rs, implicit.rs, source.rs,",
    "expr.rs, sample.rs y surface.rs al mismo tiempo, asi que tu check puede fallar por algo ajeno:",
    "si falla por otro archivo, espera una vez con sleep 90 y reintenta; si sigue, informa el error",
    "exacto y segui. Los nombres que re-exportas tienen que coincidir exacto con el contrato.",
  ]) },
  { k: "fillpoly", l: "Cmd::FillPoly", f: "crates/metamind-ui/src/scene.rs", s: "surface3d", t: j([
    "Agrega Cmd::FillPoly con points y color AL FINAL de la enum Cmd de",
    "crates/metamind-ui/src/scene.rs, con bounds, el rectangulo que encierra, y pintado con",
    "PathBuilder mas fill_path, FillRule::Winding, anti_alias, recortado por el clip vigente y por el",
    "limit del damage igual que Cmd::Stroke. Menos de 3 puntos se ignora. Contempla el poligono que",
    "se sale del area danada, con mascara como Stroke. Test unitario en el mismo archivo que pinte un",
    "quad y verifique un pixel adentro y otro afuera. Compila con scripts/dev.sh check -p metamind-ui.",
  ]) },
];

const engineReports = await parallel(ENGINES.map((e) => () => retry(() => agent(j([
  BASE,
  "",
  "Sos duenio de UN archivo del motor de plotting. El mapa esta en " + S + "/00-map.md y la",
  "especificacion en " + spec(e.s) + " (leela). Tu archivo: " + e.f + ". Ningun otro salvo los que diga",
  "tu tarea.",
  "",
  e.t,
  "",
  "Si tuviste que desviarte del contrato, decilo con el motivo. Informe de 450 palabras maximo.",
].join("\n")), { label: e.l, tier: "worker", tools: ["read", "bash", "write", "edit"] }), { attempts: 1 })
  .catch((e2) => "FALLO " + e.k + ": " + String(e2 && e2.message ? e2.message : e2)))));

phase("UI-A");

const uiA = String(await agent(j([
  BASE,
  "",
  "Sos duenio del ESTADO del grapher: crates/app/src/grapher/mod.rs y",
  "crates/app/src/grapher/camera.rs. Nada mas.",
  "",
  "Lee " + spec("caret") + ", " + spec("layout") + ", " + spec("keys-3d") + " y el contrato, seccion grapher.",
  "",
  "Implementa EXACTAMENTE la API de mod.rs del contrato: Grapher con rows, focus, caret, anchor,",
  "editing, mode, collapsed, keys_open, keys_page, camera, ortho, solid, left, top, width, height y",
  "error; y todos los metodos: insert con auto-parentesis y reemplazo de seleccion, backspace,",
  "delete, left, right, home, end, select_all, clear_row, new_row, focus_row, next_row, set_mode,",
  "toggle_keys, toggle_collapsed, orbit, zoom, reset_camera, validate y key_page. validate usa",
  "metmind_plot::source::parse cuando exista; si todavia no existe y no compila, deja la firma sin",
  "la llamada y anotalo.",
  "",
  "camera.rs: Orbit, begin, drag y end con 0.6 grados por px y pitch a mas menos 85 grados.",
  "",
  "Cuidado con los char boundaries: todo movimiento del caret pasa por is_char_boundary y queda",
  "clamped. Tests propios en mod.rs: insertar en el medio, borrar con seleccion, auto-parentesis,",
  "flecha sobre un caracter multibyte, y validate de una fila rota que no borra las demas. Compila",
  "con scripts/dev.sh check -p metamind-app una vez y anota el resultado exacto.",
].join("\n")), { label: "estado del grapher", tier: "worker", tools: ["read", "write", "edit", "bash"] }));

phase("UI-B");

const UIB = [
  { k: "keys", l: "keys.rs", f: "crates/app/src/grapher/keys.rs", t: j([
    "Reescribi crates/app/src/grapher/keys.rs con KeyPage, KeyKind, Key, rows y page_label del",
    "contrato, con las TRES paginas completas de " + spec("keys-2d") + " y las filas 3D de",
    spec("keys-3d") + ". Minimo 3 paginas por 5 a 8 filas por 5 a 8 teclas, sin placeholders. Cada insert",
    "tiene que ser ASCII que metmind_plot::Expr::parse acepte, con la unica excepcion de las teclas",
    "de accion. Cada aria en espanol, distinto del label y del insert. Tests en el propio archivo:",
    "ninguna tecla repite aria; ningun insert de Func, Op o Digit queda vacio; todo insert de funcion",
    "termina en parentesis de apertura; la pagina Basico incluye los 10 digitos; rows devuelve 40 o",
    "mas teclas entre las tres paginas.",
  ]) },
  { k: "panel", l: "panel.rs", f: "crates/app/src/grapher/panel.rs", t: j([
    "Reescribi crates/app/src/grapher/panel.rs con pub fn panel respetando el orden vertical del",
    "contrato: cabeza con icono, titulo, 2D y 3D, chevron de plegado y cerrar; tabs 3D con solido y",
    "alambre, orto y persp, reset, mesh mas y menos; filas de expresion con caret visible como",
    "pre, caret y post, y no un caracter pegado al final; PLOT con height 0, flex-grow 1 y",
    "min-height 120px; TECLADO que solo existe si g.keys_open y con un chevron que lo retrae;",
    "Graficar; fila de error; pie. Geometria exacta de " + spec("layout") + ", en px calculados. El plot en",
    "3D lleva action exc:graph-orbit. Acciones: exc:graph-keys, exc:graph-page, exc:graph-row:i,",
    "exc:graph-solid, exc:graph-ortho, exc:graph-reset, exc:graph-mesh:1 y exc:graph-mesh:-1. Cada",
    "tecla con aria-label en el.attrs. El plot sigue siendo rich::add con Kind::Plot o Kind::Plot3d:",
    "ese contrato no cambia.",
  ]) },
  { k: "actions", l: "actions.rs", f: "crates/app/src/grapher/actions.rs", t: j([
    "Reescribi crates/app/src/grapher/actions.rs con pub fn run(v: &mut ExcView, command: &str) ->",
    "bool para todos los comandos del contrato, incluidos graph-keys, graph-page, graph-row:,",
    "graph-newline, graph-clear, graph-orbit, graph-solid, graph-ortho, graph-reset y graph-mesh:.",
    "graph-key: llega con el insert CRUDO y el espacio como %20; los dos puntos son separador, asi",
    "que un insert como window: tiene que llegar entero: parti con split_once sobre rest, no con",
    "split. Ademas pub fn key(v: &mut ExcView, key: &crate::Key) -> bool, que resuelve el teclado",
    "fisico mientras g.editing (Escape, Enter, Shift+Enter, Backspace, Delete, flechas, Home, End,",
    "Ctrl+A, arriba y abajo) y devuelve false si la tecla no es del grapher; y pub fn text que pasa",
    "por sanitize.",
  ]) },
  { k: "css", l: "base.css", f: "crates/app/src/base.css y crates/app/src/contrast.css", t: j([
    "Implementa el CSS de " + spec("css") + ": reemplaza el bloque .exc-grapher de",
    "crates/app/src/base.css:479-502 por el nuevo (cabeza con tabs, expresion con caret, plot, teclado",
    "colapsable con chevron, filas de 3 paginas, boton Graficar, fila de error, pie, grip de resize)",
    "y agrega lo que falte a contrast.css. Nada de porcentaje en min/max, nada de calc con",
    "porcentaje, nada de box-shadow. Define los tokens que faltan, font-monospace incluido, sin",
    "romper los temas: si un token no esta, usa el valor concreto y no una variable inexistente.",
    "Contraste 4.5:1 para texto y 3:1 para bordes; verifica los pares con numeros en el informe.",
  ]) },
  { k: "rich", l: "rich.rs", f: "crates/app/src/rich.rs", t: j([
    "Reescribi la parte de plot de crates/app/src/rich.rs, o sea Kind::Plot y Kind::Plot3d: parsea",
    "con metmind_plot::source::parse una vez por bloque y no por frame, si se puede cachear en el",
    "Item; si no, dejalo y anotalo. Dibuja grilla y ticks con metmind_plot::axes::ticks, adios a los 5",
    "fijos y a los labels repetidos; eje cero resaltado; ticks con etiqueta en los margenes medidos.",
    "En Plot3d usa metmind_plot::surface3 mas Cmd::FillPoly para el solido y Display3::paths para el",
    "alambre. Los errores del Source se muestran como texto en el bloque, no un rectangulo vacio, y",
    "una fila rota no impide dibujar las otras.",
  ]) },
  { k: "icons", l: "icons.rs", f: "crates/app/src/icons.rs", t: j([
    "Agrega los glifos que el panel nuevo necesita y hoy no existen: chevron-up, cube, keyboard y el",
    "nombre exacto que fije " + spec("keys-3d") + ", leelo. Respeta el formato del archivo: match name con",
    "el path SVG, mismo viewBox y stroke. Despues, un test unitario que recorra los nombres nuevos",
    "con known y falle si alguno quedo como cuadrado placeholder. No cambies glifos existentes.",
  ]) },
];

const uiReports = await parallel(UIB.map((u) => () => retry(() => agent(j([
  BASE,
  "",
  "Sos duenio de UN archivo de la UI del grapher. Archivos tuyos: " + u.f + ". Ningun otro. El",
  "estado (Grapher, Camera3, Row) YA esta escrito en crates/app/src/grapher/mod.rs y camera.rs:",
  "leelo antes de escribir una linea y usa esos nombres. Si te falta un metodo del estado, NO lo",
  "agregues a mod.rs, no es tuyo: resolvelo en tu archivo o anotalo.",
  "",
  "Especificaciones: " + spec("keys-2d") + ", " + spec("keys-3d") + ", " + spec("layout") + ", " + spec("css") + ",",
  spec("a11y") + " y " + spec("errors") + ". Contrato: docs/GRAPHER-CONTRACT.md.",
  "",
  u.t,
  "",
  "Compila con scripts/dev.sh check -p metamind-app una vez al final. Los otros cinco archivos de",
  "esta fase se escriben en paralelo: si el error es de un archivo ajeno, decilo y segui. Informe de",
  "350 palabras maximo: que hiciste, que no entro y el error exacto del check si lo hubo.",
].join("\n")), { label: u.l, tier: "worker", tools: ["read", "bash", "write", "edit"] }), { attempts: 1 })
  .catch((e) => "FALLO " + u.k + ": " + String(e && e.message ? e.message : e)))));

phase("Tests");

const TESTS = [
  { k: "t-expr", l: "tests expr", f: "crates/metmind-plot/tests/expr.rs", t: j([
    "Crea crates/metmind-plot/tests/expr.rs con las aserciones de " + spec("tests") + ": las 25 funciones,",
    "log(100) igual a 2 y ln(e) igual a 1, log(2,8) igual a 3, parse_with_vars con a igual a 2,",
    "strip_lhs en 6 formas, sanitize con pi, por, dividido, menos tipografico, raiz, cuadrado, menor",
    "o igual, mayor o igual y un emoji que se descarta, uses_y, free_vars, y los errores sin(,",
    "2 mas por 3, y nombre desconocido.",
  ]) },
  { k: "t-axes", l: "tests axes e implicita", f: "crates/metmind-plot/tests/axes.rs y crates/metmind-plot/tests/implicit.rs", t: j([
    "Crea crates/metmind-plot/tests/axes.rs y crates/metmind-plot/tests/implicit.rs con las",
    "aserciones de " + spec("tests") + ": ticks 1-2-5 en 4 ventanas, format_tick con los 9 casos, log sin",
    "cruzar 0, y el contorno de x^2+y^2-4 cerrado con area igual a pi*r^2 mas menos 5 por ciento.",
  ]) },
  { k: "t-surface", l: "tests 3D", f: "crates/metmind-plot/tests/surface.rs", t: j([
    "Crea crates/metmind-plot/tests/surface.rs: el origen proyecta al centro del area; los quads",
    "salen ordenados por profundidad; una superficie con NaN tiene huecos y no paniquea; perspectiva",
    "y ortografica coinciden en escala en el plano del target; surface3 respeta el tope de celdas; el",
    "alambre y el solido cubren el mismo rectangulo.",
  ]) },
  { k: "t-panel", l: "tests panel", f: "crates/app/tests/grapher.rs", t: j([
    "Crea crates/app/tests/grapher.rs con el estilo de la casa: render a Pixmap y consultar el dom.",
    "Afirmaciones: a 360x640, 560x430, 900x700 y 1440x900 el panel cabe y no se sale; el plot esta",
    "ARRIBA del teclado, comparando rect.y; exc:graph-keys retrae el teclado y el plot crece; el",
    "teclado nunca se superpone a la barra; el boton 3D cambia la fuente a z =; exc:graph-reset",
    "devuelve la camara por defecto.",
  ]) },
  { k: "t-keys", l: "tests teclado", f: "crates/app/tests/grapher_keys.rs", t: j([
    "Crea crates/app/tests/grapher_keys.rs: cada tecla de las 3 paginas tiene aria no vacio y",
    "distinto del insert; la tecla log base diez inserta log10(; sin deja el caret dentro del",
    "parentesis; insertar en el medio respeta el caret; Backspace con seleccion borra la seleccion;",
    "una tecla del tablero como Delete no borra el elemento seleccionado con el panel abierto.",
  ]) },
  { k: "fixer", l: "fixer de compilacion", f: "cualquiera, es el unico que puede", t: j([
    "Sos el fixer. Corre scripts/dev.sh check --workspace --all-targets y arregla TODO lo que impida",
    "compilar, con el cambio minimo. Reglas: no cambies la API publica del contrato; no borres tests",
    "para que pasen; si un archivo de otro agente esta mal, lo corriges vos pero lo anotas; no toques",
    "docs. Cuando el check este verde, corre scripts/dev.sh fmt e informa las lineas tocadas por",
    "archivo.",
  ]) },
];

const testReports = await parallel(TESTS.map((t) => () => retry(() => agent(j([
  BASE,
  "",
  t.k === "fixer" ? "" : "Escribis tests, no implementacion. Archivos tuyos: " + t.f + ". Si un test revela un bug real, NO arregles el codigo: deja el test y anota el bug con file:line en tu informe; lo arregla el fixer.",
  "",
  "Especificacion: " + spec("tests") + ". Contrato: docs/GRAPHER-CONTRACT.md.",
  "",
  t.t,
  "",
  "Usa scripts/dev.sh test -p <crate> <filtro> si necesitas correr algo puntual; NO --workspace.",
  "Informe de 350 palabras maximo.",
].join("\n")), { label: t.l, tier: "worker", tools: ["read", "bash", "write", "edit"] }), { attempts: 1 }))));

phase("Verificacion");

const VERIFY = [
  { k: "gate", l: "gate fmt y clippy", t: j([
    "Corre en orden y arregla lo minimo para que quede limpio: scripts/dev.sh fmt, scripts/dev.sh",
    "clippy y scripts/dev.sh check --workspace --all-targets. Reglas: no silencies lints con allow",
    "salvo un caso justificado por linea; no borres codigo para callar un warning. Devolve la salida",
    "exacta de los tres comandos, ultimas 15 lineas de cada uno, y la lista de archivos tocados.",
  ]) },
  { k: "suite", l: "suite completa", t: j([
    "Corre scripts/dev.sh test --workspace y devolve el conteo final de tests, los nombres de los que",
    "fallan con su mensaje y el veredicto. Si algo falla por un test mal escrito, arregla el test; si",
    "falla el codigo, arregla el codigo con el cambio minimo y anota que cambiaste. Nada de marcar",
    "tests como ignorados.",
  ]) },
  { k: "visual", l: "evidencia visual", t: j([
    "Producí evidencia visual real. Con crates/app/examples/ui_shot.rs, binario ui_shot, arma una",
    "boveda temporal en /tmp con un .excalidraw minimo y una nota con un bloque plot, y captura",
    "PNGs: grapher 2D a 360x640, 560x430, 900x700 y 1440x900; grapher 3D con z igual a x^2 mas y^2 a",
    "900x700 y a 560x430; teclado retraido con exc:graph-keys; nota con bloque plot y plot3d.",
    "Guarda todo en /tmp/mm-grapher-shots y describe en el informe, para CADA PNG, que se ve y si el",
    "plot esta arriba del teclado. Si ui_shot no alcanza para abrir el tablero, escribi",
    "crates/app/examples/grapher_shot.rs, es tuyo, y comenta como se usa.",
  ]) },
  { k: "review", l: "revision adversarial", t: j([
    "Sos el revisor adversario. Read-only. Lee el diff del pase y los archivos nuevos de",
    "crates/app/src/grapher y crates/metmind-plot/src, y busca lo que los otros 39 agentes no ven:",
    "el teclado quedo REALMENTE abajo del plot y se retrae solo, o es un flag que no hace nada; el 3D",
    "dibuja algo reconocible y orbita, o solo cambia una etiqueta; hay estado que se pierde al cerrar",
    "el panel o un unwrap que paniquea con fuente vacia; el caret puede quedar en medio de un char",
    "multibyte y panicear insert; algun test afirma algo trivial en vez de la propiedad; alguna tecla",
    "inserta algo que el lexer rechaza; el muestreo adaptativo puede explotar en puntos por recursion",
    "sin tope. Entrega 12 hallazgos como maximo: severidad, archivo:linea, que esta mal y fix de una",
    "linea.",
  ]) },
];

const verifyReports = await parallel(VERIFY.map((v) => () => retry(() => agent(j([
  BASE,
  "",
  v.k === "review" ? "" : "Podes editar cualquier archivo. Cambios minimos, con criterio de cirujano.",
  "",
  v.t,
  "",
  "Contrato: docs/GRAPHER-CONTRACT.md. Informe de 400 palabras maximo.",
].join("\n")), {
  label: v.l,
  tier: v.k === "review" ? "reviewer" : "worker",
  tools: v.k === "review" ? ["read", "bash"] : ["read", "bash", "write", "edit"],
}), { attempts: 1 }))));

phase("Sintesis");

const synthesis = String(await agent(j([
  BASE,
  "",
  "Sos el sintetizador. Escribi " + R + "/docs/GRAPHER-40E.md, unico archivo tuyo, con:",
  "1. Que se arreglo de lo que el operador pidio, punto por punto y textual: no se puede retraer el",
  "   teclado, no se puede pasar al modo 3d, no puede graficar tanto como grafito, el teclado esta",
  "   incompleto, esta mal estructurado, el teclado deberia estar abajo del grafico. Para cada uno:",
  "   el estado nuevo y el file:line que lo prueba. Si algo NO se arreglo, decilo primero.",
  "2. Arquitectura nueva: arbol de archivos con una linea de rol cada uno.",
  "3. Paridad con Grafito: que quedo implementado y que falta.",
  "4. Resultado del gate: salida textual de fmt, clippy y test.",
  "5. Evidencia visual: la lista de PNGs de /tmp/mm-grapher-shots con que muestra cada uno.",
  "6. Deuda y proximos pasos ordenados por impacto, con el archivo que toca cada uno.",
  "Nada de relleno. Si el gate no esta verde, el documento lo dice en la primera linea. Maximo 1200",
  "palabras.",
  "",
  "Material del pase:",
  "extraccion: " + extraction.slice(0, 2200),
  "motores: " + engineReports.map((r) => String(r).slice(0, 280)).join(" | "),
  "UI-A: " + uiA.slice(0, 1200),
  "UI-B: " + uiReports.map((r) => String(r).slice(0, 350)).join(" | "),
  "tests: " + testReports.map((r) => String(r).slice(0, 350)).join(" | "),
  "verificacion: " + verifyReports.map((r) => String(r).slice(0, 1100)).join(" | "),
].join("\n")), { label: "sintesis y doc", tier: "synthesizer", tools: ["read", "bash", "write"] }));

return {
  workflow: "metmind-40e",
  agents: 1 + SPECS.length + 1 + ENGINES.length + 1 + UIB.length + TESTS.length + VERIFY.length + 1,
  specsOk: specsOk,
  map: map.slice(0, 1000),
  structure: extraction.slice(0, 2000),
  uiA: uiA.slice(0, 1200),
  keys: String(uiReports[0] || "").slice(0, 1000),
  panel: String(uiReports[1] || "").slice(0, 1000),
  verify: verifyReports.map((r) => String(r).slice(0, 1000)),
  doc: R + "/docs/GRAPHER-40E.md",
  synthesis: synthesis.slice(0, 3000),
};
