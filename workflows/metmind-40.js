// Workflow de 40 agentes para MetMind.
//
// Qué hace: 1 mapa + 33 auditorías read-only + 1 síntesis + 4 writers secuenciales
// + 1 cierre/revisión. Total: 40 agentes, concurrencia 6.
//
// Los auditores NO editan. Los writers editan de a uno, sin commitear, sin tocar
// cambios ajenos. El repo puede estar sucio: se respeta el estado inicial.
//
// Uso: pasar este script al tool `workflow` con
//   { maxAgents: 40, concurrency: 6, agentRetries: 1 }
// o guardarlo en ~/.pi/workflows/metmind-40.js y llamar workflow("metmind-40").

export const meta = {
  name: "metmind_40_improvement",
  description: "Auditoría de 40 agentes y 4 slices de implementación para MetMind",
  phases: [
    { title: "Mapa" },
    { title: "Auditoría" },
    { title: "Síntesis" },
    { title: "Implementación" },
    { title: "Revisión" },
  ],
};

const REPO = String(args?.repo ?? "/home/diez/proyectos/RustSidian");
const GRAFITO = String(args?.grafito ?? "/home/diez/Documentos/github/Grafito");

const BASE = `REPO: ${REPO} (workspace Rust, app MetMind, fork de RustSidian; binario actual "metamind"; UI crate "metamind-ui"; tablero "excalidraw-core" + crates/app/src/excalidrawview.rs).
GRAFITO: ${GRAFITO} (grafito-core, grafito-whiteboard, grafito-render, etc.; GPL-3.0-or-later).
PLANES: /home/diez/.taskman/plans/mm-* (mm-create, mm-metdraw, mm-grafito, mm-rename, mm-publish).
ESTADO: rama main, 13 commits adelante de origin, WORKING TREE SUCIO con cambios sin commitear. No reviertas, no pises ni commitees cambios ajenos.
BUILD: todos los comandos cargo van por scripts/dev.sh (target en disco, slice pi-build.slice). No corras cargo directo.
REGLA DE AUDITORÍA: read-only. No edites, no escribas, no commitees, no uses git checkout/reset/clean/stash. Citá file:line. Máximo 8 hallazgos, cada uno con severidad, evidencia, cambio propuesto y test de aceptación. Sé específico de este repo; nada de consejos genéricos.`;

phase("Mapa");
const map = String(
  await agent(
    `${BASE}

TAREA: mapa técnico del repo para que 33 auditores no repitan reconocimiento.
Leé: Cargo.toml, crates/*/Cargo.toml, crates/app/src/lib.rs, shell.rs, window.rs, menu.rs, view/mod.rs, excalidrawview.rs, excalidraw.rs, icon.rs, packaging/, .github/workflows/, scripts/dev.sh, README.md, docs/.
Corré solo lectura: git status --short, git log --oneline -8, ls crates, rg -n "MetaMind|MetMind|metamind|metmind" --glob '!target' | head -80.
Entregá en <=1200 palabras:
1. Arquitectura en 10 líneas (entry points, App, panes/tabs, render, persistencia).
2. Tabla de crates con rol y dependencias clave.
3. Estado del working tree: archivos sucios y qué parece estar en curso.
4. Los 10 puntos de extensión para agregar un documento nuevo, un botón de ribbon y una acción de menú.
5. Los 8 riesgos de tocar esto ahora.
6. Comandos de verificación disponibles.
No edites nada.`,
    { label: "mapa del repo", tier: "scout", tools: ["read", "bash"] },
  ),
);

const AUDITS = [
  {
    key: "icon-brand",
    label: "icono y marca",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá identidad visual y branding. Leé packaging/metamind.svg, crates/app/src/icon.rs, packaging/*.desktop, .github/workflows/release.yml, README.md, Cargo.toml. El usuario dice que el icono de MetMind todavía no está hecho. Proponé un icono nuevo concreto (concepto, paleta, estructura SVG), dónde reemplazarlo (asset, icon.rs, desktop, release, ventana/taskbar) y qué restos de "MetaMind" quedan. No edites.`,
  },
  {
    key: "ribbon",
    label: "ribbon y barra lateral",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá la ribbon/barra lateral izquierda. Encontrá el array de ítems (view/mod.rs cerca de la línea 3233), iconos, estados activos, tooltips, disabled_by y orden. El usuario pide un ítem de MetDraw en la ribbon. Verificá si ya existe, si el icono "pen-tool"/"edit" sirve, y qué falta para que MetDraw, Kanban, Canvas y Base sean descubribles. Proponé el cambio exacto y un test.`,
  },
  {
    key: "folder-menu",
    label: "menú de carpeta",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá el menú contextual del árbol (menu.rs folder_items/file_items) y las acciones de creación (shell.rs: new-note-in, new-folder-in, kanban:new, canvas:new-in, draw:new-in, base:new-in, create, free_name, prompts). El usuario pide que al hacer clic derecho en una carpeta aparezca crear MetDraw y otros documentos. Verificá qué ya funciona, qué está roto (destino, nombre, abrir pestaña, foco) y qué falta. Proponé el menú final y tests.`,
  },
  {
    key: "metdraw-crud",
    label: "MetDraw ciclo de vida",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá el ciclo de vida de MetDraw: .excalidraw abrir/guardar, excalidrawview.rs, media.rs, pestañas, embeds ![[...excalidraw]], archivos nuevos, export, renombrar/eliminar, cambios sin guardar. Buscá bugs y huecos de UX. Citá file:line.`,
  },
  {
    key: "metdraw-tools",
    label: "MetDraw herramientas",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá las herramientas del tablero: presión de lápiz, goma, selección, formas, texto, imágenes, undo/redo, portapapeles, zoom/pan, grilla, colores y estilos de trazo. Compará con Excalidraw y decí qué falta o está frágil. Citá file:line.`,
  },
  {
    key: "metdraw-openboard",
    label: "MetDraw vs OpenBoard",
    tier: "worker",
    tools: ["read", "bash", "web_search", "fetch_content"],
    brief: `Investigá OpenBoard (sitio oficial, GitHub, docs, videos) y extraé las 10 ideas de UX que más convenga adoptar en MetDraw: modo documento/páginas, puntero láser, cortina/spotlight, biblioteca, anotaciones, presentación, toolbar. Para cada una: qué es, por qué sirve, cómo se mapea a excalidrawview.rs/excalidraw-core, fase y URL. No repitas lo que Excalidraw ya hace.`,
  },
  {
    key: "metdraw-ux",
    label: "MetDraw UI/UX",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá la UI/UX del tablero: layout de toolbar, descubribilidad, atajos, feedback, estados vacíos, responsive, foco, reduced motion y textos. Proponé un rediseño acotado con componentes concretos y medidas.`,
  },
  {
    key: "theme-a11y",
    label: "temas y accesibilidad",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá temas, contraste, focus rings, tamaños de acierto, navegación por teclado, labels para lectores de pantalla, reduced motion, RTL y alto contraste. Leé a11y.rs, theme-engine y el CSS de metamind-ui. Proponé fixes medibles.`,
  },
  {
    key: "grafito-arch",
    label: "Grafito arquitectura",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá ${GRAFITO}: crates, cargo metadata, dependencias, licencias, qué crates son UI-independent y cuáles usan wgpu/egui/tiny-skia. Proponé la arquitectura de integración más limpia con MetMind (adapter crate, feature flag, git/path/vendor, tipos compartidos).`,
  },
  {
    key: "grafito-core",
    label: "Grafito core API",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Inspeccioná la API pública de grafito-core: objetos, restricciones, curvas, escena y evaluación. Proponé la superficie mínima que MetMind necesita para graficar 2D/3D (entrada, evaluación, display list) y qué se puede reutilizar sin copiar UI.`,
  },
  {
    key: "grafito-render",
    label: "Grafito render",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Inspeccioná grafito-render/grafito-tex y el renderer de MetMind (tiny-skia 0.12, crates/app). Decidí si conviene reutilizar el render de Grafito o pintar su display list con el painter de MetMind. Encontrá incompatibilidades (tiny-skia 0.11.4, wgpu, fuentes) y proponé un camino concreto.`,
  },
  {
    key: "grafito-math",
    label: "Grafito matemática",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Inspeccioná grafito-core/grafito-geometry/grafito-complex: expresiones, curvas implícitas, sampling, transformaciones, unidades y estabilidad numérica. Encontrá huecos para un graficador tipo GeoGebra dentro de MetDraw.`,
  },
  {
    key: "grafito-ux",
    label: "Grafito UI",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Inspeccioná grafito-ui/grafito-app/grafito-whiteboard: paleta de herramientas, inspector, vista de grafo e interacciones. Proponé cómo embeber un panel de Grafito en MetDraw y en notas .md sin duplicar UI, con atajos y estados.`,
  },
  {
    key: "grafito-perf",
    label: "Grafito performance",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Inspeccioná tamaño de build, dependencias, performance de render y carga de Grafito. Proponé feature flags, lazy loading y presupuestos para que el arranque de MetMind no se degrade.`,
  },
  {
    key: "grafito-license",
    label: "Grafito licencia",
    tier: "reviewer",
    tools: ["read", "bash"],
    brief: `Auditá compatibilidad GPL-3.0-or-later entre MetMind y Grafito, NOTICE, avisos de terceros y obligaciones de distribuir fuente. Proponé los archivos y textos exactos.`,
  },
  {
    key: "shell-arch",
    label: "shell y estado",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá App/shell.rs: estado, panes, pestañas, dispatch de comandos, foco y ciclo de eventos. Encontrá los puntos de extensión limpios para nuevos tipos de documento y botones de ribbon; señalá riesgos.`,
  },
  {
    key: "render-perf",
    label: "render performance",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá hot spots de render (rich.rs, view/mod.rs, dataview.rs, shell.rs, media.rs). Encontrá los 6 riesgos de frame-time y proponé fixes medidos con scripts/window-budget.sh.`,
  },
  {
    key: "startup-index",
    label: "arranque e indexado",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá arranque, indexado de bóveda, caché, trabajo en background y primer paint. Encontrá demoras concretas y proponé fixes con presupuesto.`,
  },
  {
    key: "editor-core",
    label: "editor y markdown",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá editor-core/md-engine/math-core: input, markdown, math, highlights, notas grandes, IME y undo. Encontrá bugs y huecos de UX.`,
  },
  {
    key: "media-pdf",
    label: "media y PDF",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá imágenes/audio/PDF/video: media.rs, pdf.rs, video.rs, youtube.rs. Encontrá funciones faltantes y problemas de performance/UX.`,
  },
  {
    key: "search-graph",
    label: "búsqueda y grafo",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá search-core, graph-core, dataview, backlinks y tags. Encontrá comportamiento frágil o faltante.`,
  },
  {
    key: "plugins-ext",
    label: "plugins y AI",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá plugin host, ext-api, mcp-client y copiloto AI. Encontrá huecos de seguridad y UX.`,
  },
  {
    key: "persistence",
    label: "persistencia",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá guardado/autosave/recovery/crash safety/conflictos. Encontrá riesgos de pérdida de datos.`,
  },
  {
    key: "tests",
    label: "tests",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá la suite de tests: cobertura, gaps, flaky, fixtures y tests de UI. Proponé el plan de tests para los 4 slices (icono, ribbon/menú, MetDraw, Grafito).`,
  },
  {
    key: "security",
    label: "seguridad",
    tier: "reviewer",
    tools: ["read", "bash"],
    brief: `Auditá el modelo de amenaza: path traversal, IPC, update trust, sandbox de plugins, contenido web y secretos. Leé SECURITY.md y el código. Priorizá.`,
  },
  {
    key: "privacy",
    label: "privacidad",
    tier: "reviewer",
    tools: ["read", "bash"],
    brief: `Auditá PII/telemetría/logs/prompts AI/datos de bóveda. Asegurá que no se filtren datos personales en repo, logs ni prompts.`,
  },
  {
    key: "docs",
    label: "documentación",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá README/CHANGELOG/FEATURES/DECISIONS/ROADMAP/docs. Encontrá nombres MetaMind viejos, falta de docs de MetDraw/Grafito, onboarding y capturas.`,
  },
  {
    key: "release",
    label: "release y packaging",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá packaging/release workflow, desktop entry, iconos, tarball/AppImage, cross-platform y update URL. Encontrá huecos para MetMind.`,
  },
  {
    key: "lint-clippy",
    label: "lint y clippy",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Inspeccioná clippy/fmt/deny/unsafe/dependencias. No corras builds largos. Encontrá warnings y código riesgoso; proponé comandos y fixes.`,
  },
  {
    key: "perf-budget",
    label: "presupuestos",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Inspeccioná scripts/window-budget.sh y los presupuestos medidos (RSS/CPU/arranque). Proponé presupuestos exigibles para las funciones nuevas.`,
  },
  {
    key: "design-system",
    label: "design system",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá metamind-ui DOM/CSS/tokens/componentes: spacing, tipografía, colores, consistencia y estados. Proponé un pase compacto de design system.`,
  },
  {
    key: "openboard-research",
    label: "OpenBoard investigación",
    tier: "worker",
    tools: ["read", "bash", "web_search", "fetch_content"],
    brief: `Investigá OpenBoard a fondo (sitio oficial, GitHub, docs, videos) y extraé las 10 ideas de UX/feature que más convenga adoptar en MetDraw. Para cada una: qué es, por qué, cómo se mapea a excalidrawview.rs/excalidraw-core, fase y URL. No repitas lo que ya hace Excalidraw.`,
  },
  {
    key: "interaction-commands",
    label: "comandos y atajos",
    tier: "worker",
    tools: ["read", "bash"],
    brief: `Auditá command palette, keybindings, atajos, conflictos y descubribilidad. Proponé el set de comandos/atajos para MetDraw y Grafito, y cómo mostrarlos.`,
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

Sos el sintetizador de una auditoría de 33 especialistas. No repitas sus textos: deduplicá, priorizá y convertí en un plan ejecutable.

MAPA:
${map}

AUDITORÍAS:
${AUDITS.map((audit) => `### ${audit.key}\n${byKey[audit.key]}`).join("\n\n")}

ENTREGÁ (en markdown, <=3500 palabras) y además escribí el informe completo en ${REPO}/docs/AUDIT-40.md con la tool write:
1. Diagnóstico en 10 líneas.
2. Tabla de 12 slices priorizados: id, objetivo, archivos, cambio, test de aceptación, riesgo, dependencias.
3. Los 4 slices que van a implementar los writers, con instrucciones exactas y límites:
   - icono/marca;
   - ribbon + menú de carpeta + acciones de creación;
   - MetDraw inspirado en OpenBoard (presentación/láser/cortina/spotlight/páginas);
   - integración Grafito (spike feature-gated, sin romper el build por defecto).
4. Lista "no tocar": archivos sucios, zonas frágiles, cambios ajenos en curso.
5. Cinco quick wins.
Cada afirmación con file:line o URL. No edites código.`,
    { label: "síntesis y plan", tier: "synthesizer", tools: ["read", "write"] },
  ),
);

phase("Implementación");
const WRITERS = [
  {
    key: "icon",
    label: "writer icono",
    task: `Implementá el slice de icono/marca.
- Creá packaging/metmind.svg con un icono nuevo (no una copia del viejo) y actualizá crates/app/src/icon.rs para que dibuje lo mismo.
- Actualizá packaging/*.desktop, .github/workflows/release.yml y README.md donde se use metamind.svg o el nombre viejo.
- NO renombres crates ni el binario: eso es otro slice. Mantené el build actual.
- Verificá que el SVG sea válido y legible a 16/32/128 px.
- Tests: los que existan en icon.rs y scripts/dev.sh test -p metamind.
- No toques archivos fuera de branding/icono.`,
  },
  {
    key: "create",
    label: "writer creación",
    task: `Implementá el slice de creación desde ribbon y menú de carpeta.
- Agregá el ítem MetDraw a la ribbon con su icono, estado activo y tooltip.
- Completá/corregí las acciones de creación en shell.rs: draw:new-in:<dir>, canvas:new-in:<dir>, base:new-in:<dir>, kanban:new-in:<dir>, new-note-named-in:<dir>; que kanban use el destino, que no pise nombres y que abra la pestaña con foco.
- Agregá el bloque de creación a folder_items y file_items en menu.rs, con separadores y orden: Nota nueva, Carpeta nueva, Kanban, Canvas, MetDraw, Base, Plantilla.
- Tests: create_actions, menus_create, ribbon (creá los que falten). Corré scripts/dev.sh test -p metamind con los filtros correspondientes.
- No toques el resto del menú ni otros comandos.`,
  },
  {
    key: "metdraw",
    label: "writer MetDraw",
    task: `Implementá el slice de MetDraw inspirado en OpenBoard.
- Agregá un modo presentación mínimo: puntero láser, cortina/spotlight y navegación de páginas/encuadres con teclado (flechas/PageUp/PageDown/Esc).
- Si el tablero no tiene páginas, implementá "encuadres" de presentación guardados sin romper la compatibilidad .excalidraw (appState o sidecar; documentá el modelo).
- Agregá los botones/atajos a la toolbar y el feedback visual (cursor, foco, reduced motion).
- Tests de estado/atajos; no rompas el formato ni el roundtrip existente.
- Corré scripts/dev.sh test -p metamind con los filtros de excalidraw.`,
  },
  {
    key: "grafito",
    label: "writer Grafito",
    task: `Implementá el spike de integración de Grafito.
- Creá un crate adapter (por ejemplo crates/grafito-bridge) con una API mínima para evaluar una función/curva y devolver un display list.
- Conectalo detrás de una feature "grafito" y mostralo en un panel mínimo de MetDraw o en una nota .md.
- Si Grafito no es una dependencia portable, usá un trait + implementación de prueba y documentá el path/git exacto para el build real; el build por defecto no debe romperse.
- Agregá tests sin la feature y un test cfg(feature="grafito") que compile si el path existe.
- Corré scripts/dev.sh test -p <crate> con y sin feature. Si el build real no es posible, entregá el diseño, el adapter y el test de contrato, y decilo.`,
  },
];

const writerResults = [];
for (const writer of WRITERS) {
  let output = "";
  try {
    output = String(
      await retry(
        () =>
          agent(`${BASE}

PLAN APROBADO:
${synthesis}

TU SLICE:
${writer.task}

REGLAS DE ESCRITURA:
- Sos el único writer en este momento. Trabajá en ${REPO}.
- Antes de editar, leé los archivos y corré git diff de los archivos que vas a tocar. No reviertas cambios ajenos.
- No commitees, no uses git checkout/reset/clean/stash.
- Si un archivo está sucio con cambios ajenos, no lo pises: elegí otro punto o abortá con un reporte.
- Hacé el cambio mínimo que compile y pase tests. Si el slice es demasiado grande, entregá la versión mínima y documentá lo que queda.
- Corré el test más chico que cubra el cambio y scripts/dev.sh fmt --check si está disponible.
- Devolvé: archivos cambiados, qué se hizo, comandos corridos, resultados, riesgos y pendientes.`,
          {
            label: writer.label,
            tier: "worker",
            tools: ["read", "bash", "edit", "write"],
          }),
        { attempts: 2 },
      ),
    );
  } catch (error) {
    output = `FALLÓ ${writer.key}: ${error?.message ?? String(error)}`;
  }
  writerResults.push({ key: writer.key, output });
}

phase("Revisión");
const finalReport = String(
  await agent(
    `${BASE}

Cierre de la implementación. No edites código.

Leé:
- git status --short
- git diff --stat
- el diff de los archivos que tocaron los writers (icono, menú/ribbon, excalidrawview, grafito-bridge)
- ${REPO}/docs/AUDIT-40.md

Verificá:
1. Cada slice: PASS/FAIL con evidencia (archivo:línea y test).
2. Que no se hayan revertido cambios ajenos y que no haya archivos basura.
3. Compilación/tests: scripts/dev.sh test -p metamind y, si el tiempo lo permite, scripts/dev.sh test --workspace. Corré scripts/dev.sh fmt --all --check.
4. Riesgos y próximo slice recomendado.

Escribí el cierre en ${REPO}/docs/AUDIT-40-cierre.md con write. Devolvé un resumen <=1500 palabras con PASS/FAIL por slice, comandos y salida real.`,
    { label: "cierre y revisión", tier: "synthesizer", tools: ["read", "bash", "write"] },
  ),
);

return {
  workflow: "metmind-40",
  agents: 1 + AUDITS.length + 1 + WRITERS.length + 1,
  auditKeys: AUDITS.map((audit) => audit.key),
  map: map.slice(0, 3000),
  synthesis: synthesis.slice(0, 6000),
  writers: writerResults.map((writer) => ({
    key: writer.key,
    summary: writer.output.slice(0, 2500),
  })),
  final: finalReport.slice(0, 6000),
  reports: {
    plan: `${REPO}/docs/AUDIT-40.md`,
    close: `${REPO}/docs/AUDIT-40-cierre.md`,
  },
};
