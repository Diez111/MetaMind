// Workflow de auditoría profunda de 40 agentes para MetMind.
//
// 1 mapa + 38 auditorías/investigaciones (varias con internet) + 1 síntesis = 40.
// Es read-only: ningún agente edita código; la síntesis escribe el informe en docs/AUDIT-40B.md.
// El repo está sucio: no se revierte ni se commitea nada.
//
// Uso: pasar el script al tool `workflow` con maxAgents=40, concurrency=6, agentRetries=1.

export const meta = {
  name: "metmind_40b_audit",
  description: "Auditoría de 40 agentes: MetDraw, imágenes responsive, Grafito 2D/3D y AI drawing",
  phases: [
    { title: "Mapa" },
    { title: "Auditoría" },
    { title: "Síntesis" },
  ],
};

const REPO = String(args?.repo ?? `${cwd}/proyectos/RustSidian`);
const GRAFITO = String(args?.grafito ?? `${cwd}/Documentos/github/Grafito`);

const BASE = `REPO: ${REPO} (workspace Rust, app MetMind; binario "metamind"; UI "metamind-ui"; tablero interno "excalidraw-core" + excalidrawview.rs; el nombre visible del tablero debe ser MetDraw, el formato .excalidraw y los nombres internos se quedan).
GRAFITO: ${GRAFITO} (grafito-core, grafito-geometry, grafito-render, grafito-whiteboard, etc.; GPL-3.0-or-later).
PLANES: ${cwd}/.taskman/plans/mm-*.
ESTADO: rama main, 40+ archivos sucios/WIP, sin commitear. NO edites, NO commitees, NO uses git checkout/reset/clean/stash. Solo lectura.
CONTEXTO: ya existe un bloque \`\`\`plot en notas con metmind-plot (2D: y=f(x), grilla, ejes, curvas; sin 3D y sin herramienta de IA para dibujar). Las imágenes de notas se acaban de hacer responsive con app.editor_w y un tope de 640 px; el motor CSS NO maneja bien porcentajes dentro de min()/calc()/max-width (vimos width:0), así que las propuestas deben usar píxeles calculados o width porcentual simple, no max-width:100%.
REGLA: citá file:line o URL. Máximo 8 hallazgos por agente; cada uno con severidad, evidencia, cambio propuesto y test de aceptación. Sé específico de ESTE repo; nada de consejos genéricos. Para investigación web usá web_search/fetch_content y citá URLs.`;

phase("Mapa");
const map = String(
  await agent(
    `${BASE}

TAREA: mapa técnico del repo y del estado actual.
Leé: Cargo.toml, crates/*/Cargo.toml, crates/app/src/lib.rs, shell.rs, view/mod.rs, excalidrawview.rs, excalidraw.rs, rich.rs, media.rs, base.css, ai_tools.rs, ai.rs, metmind-plot/src/*.rs, packaging/, .github/workflows/.
Corré solo lectura: git status --short | head -60, git log --oneline -8, ls crates, rg -n "Excalidraw|MetDraw|image-embed|plot|grafito|ai_tool" --glob '!target' | head -120.
Entregá en <=1400 palabras:
1. Arquitectura en 12 líneas (App, view, render, tablero, notas, AI).
2. Tabla de crates y dependencias clave.
3. Estado del working tree y qué WIP no hay que tocar.
4. Dónde se pinta cada cosa: toolbar/panel de estilo, imágenes .md, bloques rich, tablero, AI tools.
5. Los 10 puntos de extensión para agregar un graficador 2D/3D y una herramienta de IA.
6. Los 8 riesgos de integrar Grafito ahora.
7. Comandos de build/test.
No edites nada.`,
    { label: "mapa del repo", tier: "scout", tools: ["read", "bash"] },
  ),
);

const AUDITS = [
  {
    key: "metdraw-brand",
    label: "MetDraw marca",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá todo lo que el usuario ve y todavía dice "Excalidraw": strings de comandos, notices, errores, tooltips, docs, README, tests. El tablero debe decir MetDraw; el formato .excalidraw y los nombres internos se quedan. Buscá restos con rg. Citá file:line. Proponé un test que falle si aparece "Excalidraw:" en una cadena de UI.`,
  },
  {
    key: "metdraw-toolbar",
    label: "MetDraw toolbar",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá la toolbar superior del tablero (la del screenshot): iconos, orden, alineación, separación, botones "Estilo" y "Presentar", overflow a 900/600/360 px, active states y tooltips. Enfocate en textos/íconos descentrados y en la jerarquía visual. Citá excalidrawview.rs y base.css. Proponé fixes CSS/DOM exactos y un test de geometría.`,
  },
  {
    key: "metdraw-style-panel",
    label: "MetDraw style panel",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá el panel de estilo del screenshot: Trazo, Fondo, Grosor, Relleno; swatches, widths, segmentos Sólido/Rayado/Cruzado, padding, centrado del texto, contraste, ancho 248 px y comportamiento en ventana angosta. Verificá .exc-seg/.exc-widths/.exc-style-panel en base.css y style_panel en excalidrawview.rs. Proponé el rediseño exacto y tests.`,
  },
  {
    key: "metdraw-ux",
    label: "MetDraw UX",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá la UX del tablero contra Excalidraw y OpenBoard: orden de herramientas, descubribilidad, atajos, presentación, feedback, estado vacío, undo/redo, selección, texto, goma. Encontrá los 8 roces más caros para un usuario real y proponé fixes acotados.`,
  },
  {
    key: "metdraw-a11y",
    label: "MetDraw accesibilidad",
    tier: "reviewer",
    tools: ["read", "bash"],
    brief: `Auditá accesibilidad del tablero y del panel de estilo: foco visible, navegación por teclado, aria-labels, contraste, tamaños de acierto, reduced motion, touch/pen. Citá a11y.rs, icons.rs y base.css. Proponé fixes y tests.`,
  },
  {
    key: "metdraw-perf",
    label: "MetDraw performance",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá performance del tablero: escenas grandes, texto, imágenes, repintado por frame, allocs por trazo, caché de display lists. Encontrá los 6 hot spots y proponé mediciones con frame_bench/window-budget.`,
  },
  {
    key: "images-reading",
    label: "imágenes en lectura",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá las imágenes embebidas en notas (reading/live preview): image-embed, IMAGE_MAX_WIDTH, app.editor_w, embeds() en view/mod.rs, .image-embed en base.css. Verificá que una imagen ancha se achique con la columna y no se estire; que una chica no se agrande; que el clic abra el visor. Proponé tests a 1100/500/360 px. Citá file:line.`,
  },
  {
    key: "images-source",
    label: "imágenes en source/HTML",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá imágenes en source mode, live preview, HTML <img>, SVG, GIF y URLs remotas. Encontrá dónde no se aplica el mismo ancho responsive y qué CSS/atributos faltan. Citá file:line.`,
  },
  {
    key: "media-embeds",
    label: "media embeds",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá PDF, video, audio, YouTube y embeds de notas: anchos fijos, aspect ratio, overflow, max-width, comportamiento en ventana angosta y en lectura. Citá media.rs, pdf.rs, video.rs, youtube.rs, base.css. Proponé un sistema común de tamaño responsive.`,
  },
  {
    key: "board-embeds",
    label: "board embeds",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá embeds de .excalidraw, canvas, base y kanban dentro de notas: ancho, alto, zoom, scroll, aspect y responsive. Citá view/mod.rs, excalidraw.rs, canvasview.rs, baseview.rs, kanbanview.rs. Proponé fixes y tests.`,
  },
  {
    key: "markdown-layout",
    label: "layout markdown",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá tablas, code blocks, math, callouts, listas y blockquotes a anchos 1100/500/360: overflow, wrapping, centrado, scroll horizontal y padding. Citá view/mod.rs y base.css. Priorizá los que rompen la lectura.`,
  },
  {
    key: "compact-mobile",
    label: "compact/mobile",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá la ventana compacta: sidebars flotantes, ribbon, bottom nav, más-sheet, toolbar del tablero, imágenes y texto. Encontrá los 10 desbordes/descentrados a 360/390/768 y proponé fixes.`,
  },
  {
    key: "grafito-arch",
    label: "Grafito arquitectura",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá ${GRAFITO}: cargo metadata, crates, dependencias, licencias, qué es UI-independent, qué usa wgpu/egui/tiny-skia. Diseñá la arquitectura de integración más limpia con MetMind: adapter crate, tipos compartidos, display list, feature flags, git/path/vendor. Citá archivos y Cargo.toml.`,
  },
  {
    key: "grafito-core",
    label: "Grafito core",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá la API pública de grafito-core/geometry: expresiones, objetos, restricciones, curvas, escenas, sampling y evaluación. Decí exactamente qué se puede reutilizar para 2D/3D en MetMind y qué hay que adaptar. Citá file:line.`,
  },
  {
    key: "grafito-2d",
    label: "Grafito 2D",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá el graficador 2D de Grafito: funciones explícitas, implícitas, paramétricas, polares, sliders, sampling, ejes, zoom/pan y estilo. Compará con el metmind-plot actual y diseñá la brecha para un graficador 2D completo en MetMind.`,
  },
  {
    key: "grafito-3d",
    label: "Grafito 3D",
    tier: "reviewer",
    tools: ["read", "bash"],
    brief: `Auditá el 3D de Grafito: superficies z=f(x,y), curvas 3D, cámara, proyección, mallas, normales, shading y ejes. Decí qué código existe y qué habría que adaptar para pintar 3D con tiny-skia (sin wgpu). Proponé una arquitectura concreta y las fórmulas de proyección.`,
  },
  {
    key: "grafito-render",
    label: "Grafito render",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá grafito-render/grafito-tex y el renderer de MetMind (tiny-skia 0.12, metamind-ui scene). Decidí si reutilizar el render de Grafito o pintar su display list con MetMind. Encontrá incompatibilidades (wgpu, tiny-skia 0.11.4, fuentes) y proponé el camino más corto a un 3D visible.`,
  },
  {
    key: "grafito-ui",
    label: "Grafito UI",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá la UI/UX de Grafito (grafito-ui/app/whiteboard): paleta, inspector, sliders, vista de grafo, interacciones. Diseñá cómo embeber un panel de Grafito en MetDraw y en notas .md sin duplicar UI, con atajos y estados.`,
  },
  {
    key: "grafito-perf",
    label: "Grafito performance",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá build, deps, tamaño, lazy loading y performance de Grafito. Proponé feature flags, carga perezosa y presupuestos para que el arranque de MetMind no se degrade.`,
  },
  {
    key: "grafito-license",
    label: "Grafito licencia",
    tier: "reviewer",
    tools: ["read", "bash"],
    brief: `Auditá GPL-3.0-or-later: compatibilidad MetMind/Grafito, NOTICE, avisos de terceros, vendorizado y obligaciones de fuente. Proponé los archivos/textos exactos.`,
  },
  {
    key: "grafito-metdraw",
    label: "Grafito en MetDraw",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Diseñá el graficador dentro de MetDraw: ¿un elemento de escena (imagen/SVG generado), un panel flotante, una pestaña propia o los tres? Considerá guardar/cargar, undo, zoom, export, selección y AI. Proponé el modelo de datos y los puntos de integración exactos.`,
  },
  {
    key: "grafito-notes",
    label: "Grafito en notas",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Diseñá la integración en notas: bloques \`\`\`plot (2D actual) y \`\`\`plot3d (3D), opciones de ventana/cámara, grilla/ejes, export, responsive, caché y AI. Revisá rich.rs/metmind-plot. Proponé el parser y el display list.`,
  },
  {
    key: "ai-tools",
    label: "AI tools",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá el copiloto: ai_tools.rs, ai.rs, permisos, function calling, undo, preview y límites. Diseñá la herramienta para que la IA cree un gráfico 2D/3D (schema, validación, insert, undo). Citá file:line.`,
  },
  {
    key: "ai-graph",
    label: "AI graph",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Diseñá el flujo natural language → gráfico: detección de intención, extracción de expresión/ventana/cámara, validación con metmind-plot/Grafito, preview, inserción en nota o tablero, undo y errores. Dame 10 ejemplos de prompts y su JSON esperado.`,
  },
  {
    key: "ai-prompt",
    label: "AI prompt/seguridad",
    tier: "reviewer",
    tools: ["read", "bash"],
    brief: `Diseñá prompts, JSON schema, validación y manejo de errores para la herramienta de gráficos de la IA. Cubrí expresiones maliciosas, tamaño de muestras, timeouts, prompt injection y límites de recursos. Citá ai.rs/ai_tools.rs.`,
  },
  {
    key: "web-3d",
    label: "web 3D math",
    tier: "worker",
    tools: ["read", "bash", "web_search", "fetch_content"],
    brief: `Investigá en internet cómo implementar un graficador 3D z=f(x,y) en Rust con renderer 2D: proyección ortográfica/perspectiva, cámara orbital, wireframe vs superficie, painter's algorithm, z-sorting, clipping, iluminación/color por altura, crates (plotters, egui_plot, three-d, plotly, geo). Citá URLs y proponé la opción más compatible con tiny-skia.`,
  },
  {
    key: "web-graph-ux",
    label: "web grapher UX",
    tier: "worker",
    tools: ["read", "bash", "web_search", "fetch_content"],
    brief: `Investigá GeoGebra, Desmos y graphing calculators: entrada de funciones, sliders, zoom/pan, 3D controls, accesibilidad, export. Extraé las 10 ideas que más convenga copiar en MetMind y citá URLs.`,
  },
  {
    key: "web-openboard",
    label: "web OpenBoard",
    tier: "worker",
    tools: ["read", "bash", "web_search", "fetch_content"],
    brief: `Investigá OpenBoard y Excalidraw: toolbar, panel de estilo, centrado, presentación, páginas, láser, cortina, spotlight, biblioteca. Extraé las 10 mejoras concretas para MetDraw y citá URLs.`,
  },
  {
    key: "web-responsive",
    label: "web responsive media",
    tier: "worker",
    tools: ["read", "bash", "web_search", "fetch_content"],
    brief: `Investigá patrones responsive para imágenes/media en apps Markdown/PKM: max-width, aspect-ratio, container queries, object-fit, zoom, lightbox. Citá URLs y adaptá a un motor CSS propio sin porcentajes en min()/calc().`,
  },
  {
    key: "rust-ui-perf",
    label: "Rust UI perf",
    tier: "worker",
    tools: ["read", "bash", "web_search", "fetch_content"],
    brief: `Investigá performance de UIs Rust con tiny-skia/DOM propio: caching de display lists, damage tracking, layout incremental, text shaping, imágenes. Citá fuentes y proponé las 6 optimizaciones de mayor impacto para MetMind.`,
  },
  {
    key: "tests",
    label: "tests",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Diseñá el plan de tests para: MetDraw name/centering/style panel, imágenes responsive a 3 anchos, 2D/3D fences, AI graph tool, export, performance. Dame archivos, nombres de test y comandos exactos.`,
  },
  {
    key: "security",
    label: "seguridad",
    tier: "reviewer",
    tools: ["read", "bash"],
    brief: `Amenazas de un graficador/AI: expresiones hostiles, DoS por muestras 3D, path traversal, prompt injection, archivos exportados, plugins. Proponé límites y tests. Citá SECURITY.md y código.`,
  },
  {
    key: "privacy",
    label: "privacidad",
    tier: "reviewer",
    tools: ["read", "bash"],
    brief: `Auditá PII/logs/prompts/rutas en las funciones nuevas: nada de /home, emails, tokens ni datos del vault en ejemplos, tests, docs o logs. Citá file:line.`,
  },
  {
    key: "docs",
    label: "documentación",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá README/CHANGELOG/FEATURES/DECISIONS/docs para MetDraw, plot, Grafito, 3D y AI. Encontrá nombres viejos, faltantes y capturas; proponé la estructura de docs y ejemplos.`,
  },
  {
    key: "release",
    label: "release",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá packaging/CI/release para las funciones nuevas: tamaño del binario, deps opcionales, icono, installer, updater, GPL, assets. Proponé el plan de release y los gates.`,
  },
  {
    key: "design-system",
    label: "design system",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá tokens/espaciado/tipografía/colores/centrado/estados en MetDraw, panel de estilo, notas y AI. Proponé un pase de design system concreto (variables, clases, medidas) y tests visuales.`,
  },
  {
    key: "functions-roadmap",
    label: "funciones nuevas",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Proponé 12 funciones nuevas de alto valor para MetMind (2D/3D/AI/UX), cada una con impacto, esfuerzo, archivos, test y dependencia. Priorizá las que se puedan hacer en slices de horas, no semanas.`,
  },
  {
    key: "competitive",
    label: "competencia",
    tier: "worker",
    tools: ["read", "bash", "web_search", "fetch_content"],
    brief: `Investigá Obsidian Excalidraw, GeoGebra, Desmos, OpenBoard y graphing tools: funciones, 3D, AI, responsive, export. Extraé gaps y oportunidades para MetMind con URLs.`,
  },
];

phase("Auditoría");
const reports = await parallel(
  AUDITS.map(
    (audit) => () =>
      retry(
        () =>
          agent(`${BASE}

${audit.brief}`, {
            label: audit.label,
            tier: audit.tier,
            tools: audit.tools,
          }),
        { attempts: 1 },
      ).catch((error) => `FALLÓ ${audit.key}: ${error?.message ?? String(error)}`),
  ),
);

const byKey = {};
for (let i = 0; i < AUDITS.length; i += 1) {
  byKey[AUDITS[i].key] = String(reports[i] ?? "");
}

phase("Síntesis");
const synthesis = String(
  await agent(
    `${BASE}

Sos el sintetizador de una auditoría de 38 especialistas (varias con investigación web). No repitas: deduplicá, priorizá y convertí en un plan técnico ejecutable.

MAPA:
${map}

AUDITORÍAS:
${AUDITS.map((audit) => `### ${audit.key}\n${byKey[audit.key]}`).join("\n\n")}

ESCRIBÍ el informe completo en ${REPO}/docs/AUDIT-40B.md con la tool write (es el ÚNICO archivo que se escribe; no toques código). Incluí:
1. Diagnóstico en 15 líneas: marca MetDraw, centrado, imágenes responsive, estado real de Grafito/2D/3D/AI.
2. MetDraw: fixes de toolbar/panel de estilo/centrado, nombres, accesibilidad y tests; medidas exactas.
3. Imágenes/media responsive: arquitectura común, qué se calcula en píxeles (recordá que el motor CSS no maneja bien porcentajes en min()/calc()/max-width), casos reading/source/PDF/video/embeds, tests a 1100/500/360.
4. Grafito 2D/3D: arquitectura concreta (crates, seams, feature flags, display list, parser de 2 variables, sampling de superficie, cámara, proyección, wireframe/superficie, painter's algorithm, ejes, límites), qué se reutiliza de Grafito y qué se adapta, licencia, performance y presupuesto.
5. AI drawing: schema de la herramienta (2D y 3D), prompt, validación, preview, inserción en nota/MetDraw, undo, errores, límites y tests. Diez ejemplos de pedidos y su JSON.
6. Veinte slices priorizados: id, objetivo, archivos, cambio, test de aceptación, riesgo, dependencias. Los primeros 5 deben ser implementables en esta sesión.
7. Diez funciones nuevas de alto valor.
8. Performance/optimización, seguridad, privacidad, docs y release.
Cada afirmación con file:line o URL. Máximo 6000 palabras. Sé concreto y técnico; nada de relleno.`,
    { label: "síntesis y plan", tier: "synthesizer", tools: ["read", "write"] },
  ),
);

return {
  workflow: "metmind-40b",
  agents: 1 + AUDITS.length + 1,
  auditKeys: AUDITS.map((audit) => audit.key),
  map: map.slice(0, 3000),
  synthesis: synthesis.slice(0, 8000),
  report: `${REPO}/docs/AUDIT-40B.md`,
};
