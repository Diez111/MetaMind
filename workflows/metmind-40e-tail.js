export const meta = {
  name: "metmind_grapher_40e_tail",
  description: "Cola del pase 40E: fixer, gate, suite, evidencia visual, revision y sintesis del grapher",
  phases: [
    { title: "Fixer" },
    { title: "Gate" },
    { title: "Suite" },
    { title: "Visual" },
    { title: "Review" },
    { title: "Sintesis" },
  ],
};

const DIR = "/home/diez/proyectos/RustSidian/workflows/tasks";
const R = "/home/diez/proyectos/RustSidian";

const call = (file, label, tier, tools) =>
  agent(
    [
      "Tu tarea esta escrita en " + DIR + "/" + file + ".md -- leela ENTERA con read y ejecutala al pie",
      "de la letra. Contexto del pase: docs/RESUME-40E.md y docs/GRAPHER-CONTRACT.md.",
      "Un solo build por workspace: siempre scripts/dev.sh (toma flock). Nunca cargo pelado.",
      "No reviertas nada con git checkout, reset, stash ni clean.",
      "",
      "Al terminar, devolve solo tu informe, en el formato y la extension que pide la tarea.",
    ].join("\n"),
    { label: label, tier: tier, tools: tools },
  );

const ED = ["read", "bash", "write", "edit"];

phase("Fixer");
const fixer = String(await call("35-fixer-de-compilacion.md", "fixer de compilacion", "worker", ED));

phase("Gate");
const gate = String(await call("36-gate-fmt-y-clippy.md", "gate fmt y clippy", "worker", ED));

phase("Suite");
const suite = String(await call("37-suite-completa.md", "suite completa", "worker", ED));

phase("Visual");
const visual = String(await call("38-evidencia-visual.md", "evidencia visual", "worker", ED));

phase("Review");
const review = String(await call("39-revision-adversarial.md", "revision adversarial", "reviewer", ["read", "bash"]));

phase("Sintesis");
const synthesis = String(await agent(
  [
    "Sos el sintetizador del pase de 40 agentes sobre el grapher de MetMind (" + R + ").",
    "Lee docs/GRAPHER-CONTRACT.md, docs/specs/*.md y docs/RESUME-40E.md para el contexto.",
    "",
    "== fixer ==", fixer.slice(0, 2000),
    "== gate ==", gate.slice(0, 2000),
    "== suite ==", suite.slice(0, 2000),
    "== visual ==", visual.slice(0, 3000),
    "== review ==", review.slice(0, 3000),
    "",
    "Escribi " + R + "/docs/GRAPHER-40E.md (unico archivo que tocas) con:",
    "1. Que se arreglo de lo que el operador pidio, punto por punto y textual: no se puede retraer",
    "   el teclado; no se puede pasar al modo 3d; no puede graficar tanto como grafito; el teclado",
    "   esta incompleto; esta mal estructurado; el teclado deberia estar abajo del grafico. Para",
    "   cada uno el estado nuevo y el file:line que lo prueba. Si algo NO se arreglo, decilo primero.",
    "2. Arquitectura nueva: arbol de archivos con una linea de rol cada uno.",
    "3. Paridad con Grafito: que quedo implementado y que falta.",
    "4. Gate: salida textual de fmt, clippy y test.",
    "5. Evidencia visual: los PNGs de /tmp/mm-grapher-shots y que muestra cada uno.",
    "6. Deuda y proximos pasos ordenados por impacto, con el archivo que toca cada uno.",
    "Nada de relleno. Si el gate no esta verde, decilo en la primera linea. Maximo 1200 palabras.",
  ].join("\n"),
  { label: "sintesis y doc", tier: "synthesizer", tools: ["read", "bash", "write"] },
));

return {
  workflow: "metmind-40e-tail",
  agents: 6,
  doc: R + "/docs/GRAPHER-40E.md",
  gate: gate.slice(0, 1500),
  suite: suite.slice(0, 1500),
  review: review.slice(0, 2000),
  synthesis: synthesis.slice(0, 3000),
};
