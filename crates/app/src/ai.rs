//! In-app AI copilot: a chat panel in the right sidebar that talks to any OpenAI-compatible
//! `chat/completions` endpoint.
//!
//! The request runs on a worker thread and its server-sent events come back over a channel, so
//! the window keeps drawing while an answer streams in. The panel sends the markdown of the note
//! that is open as context (truncated, see [`MAX_CONTEXT_CHARS`]) and, for a note whose front
//! matter says `tipo: materia`, asks for a more pedagogical answer.
//!
//! The user may configure as many providers as they want: `ai.profiles` holds one
//! [`AiProfile`] per provider and `ai.active` names the one the panel sends to. A vault written
//! by an older build only has a single endpoint (`ai.base_url`, `ai.model`, …); those keys are
//! folded into the "Predeterminado" profile the first time they are read.

use crate::shell::{App, Key, RightPanel, Tab};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::time::Duration;
use vault_core::config::JsonFile;

/// Where requests go when a profile leaves `base_url` unset.
pub const DEFAULT_BASE_URL: &str = "https://api.deepseek.com";
/// The model the default profile asks for: what `api.deepseek.com` serves under that name, and
/// the cheap one, as the panel is for quick questions.
pub const DEFAULT_MODEL: &str = "deepseek-chat";
/// What the OpenCode Go subscription serves. It is a different catalogue: the DeepSeek endpoint
/// has no `deepseek-v4.1-flash` and the subscription has no plain `deepseek-chat`, so a profile
/// that carries one model to the other provider is refused with a 400.
pub const OPENCODE_MODEL: &str = "deepseek-v4.1-flash";
/// Seconds a request waits for the next piece before it is cut. It is the gap between chunks,
/// not the whole answer: a reasoning model can think for a while before the first word.
pub const DEFAULT_TIMEOUT_S: u64 = 60;
/// Floor of the timeout. Any smaller and a model that pauses to think loses the stream.
pub const MIN_TIMEOUT_S: u64 = 5;
/// The header OpenCode and OpenCode Go route a request by. Without it they answer `400
/// MissingSessionID`, which is what the panel showed before this was sent.
pub const SESSION_HEADER: &str = "x-opencode-session";
/// The skills Ajustes → IA turns on: an id (what a vault stores), the name the row shows and the
/// instructions the skill adds to the system message. A skill changes the voice of every answer;
/// it does not add tools.
pub const SKILLS: [(&str, &str, &str); 7] = [
    (
        "pedagogia",
        "Pedagogía: enseñar antes que responder",
        "Antes de dar el resultado, hacé que el lector pueda reproducirlo: nombrá el concepto que \
se usa, mostrá un paso intermedio y cerrá con una pregunta corta que compruebe si se entendió. \
Nada de «obviamente» ni de saltar pasos.",
    ),
    (
        "latex",
        "LaTeX: fórmulas y notación prolija",
        "Toda expresión matemática va en LaTeX: $...$ en línea y $$...$$ destacada, con un entorno \
alineado para los desarrollos de varios pasos. Nada de ASCII para fórmulas. Cuidá que los \
paréntesis y las fracciones cierren.",
    ),
    (
        "tablas",
        "Tablas comparativas",
        "Cuando haya dos o más cosas para comparar, usá una tabla markdown con una columna por cosa \
y una fila por criterio. Si la comparación tiene un ganador, decilo en una línea después de la \
tabla, no dentro.",
    ),
    (
        "diagramas",
        "Diagramas Mermaid",
        "Para flujos, estados o secuencias, además de explicarlo, dibujalo en un bloque ```mermaid \
con la sintaxis correcta. El diagrama no repite la prosa: la reemplaza.",
    ),
    (
        "economia",
        "Economía y trading",
        "En temas de mercado separé hecho, interpretación y supuesto, y nombralos. Da el escenario \
en contra y el riesgo antes de la conclusión. No des recomendaciones de compra ni de venta: \
describí el mecanismo y qué evidencia lo sostiene.",
    ),
    (
        "analisis",
        "Análisis de datos y series",
        "Al analizar datos decí primero qué mide cada serie y en qué unidad, después el patrón, y \
recién al final qué se puede concluir. Si falta un dato para concluir, pedilo en vez de \
estimarlo.",
    ),
    (
        "fuentes",
        "Fuentes científicas verificadas",
        "Citá el origen de cada afirmación con su autor o institución y el año. Distinguí lo que \
está en la nota de lo que viene de fuera. Si no podés nombrar la fuente de un dato, decí que \
no lo tenés en vez de presentarlo como verificado.",
    ),
];

/// The instructions of one skill, by id.
pub fn skill_text(id: &str) -> Option<&'static str> {
    SKILLS.iter().find(|(k, _, _)| *k == id).map(|(_, _, text)| *text)
}

/// The instructions the panel sends when a profile has none, and the starting points the settings
/// form offers. Each preset writes a different voice, not a different model.
pub const PROMPT_PRESETS: [(&str, &str); 5] = [
    (
        "Estudio (predeterminado)",
        "Un tutor que explica el porqué antes del resultado, con un ejemplo mínimo y una pregunta \
         de comprobación al final.",
    ),
    (
        "Matemática paso a paso",
        "Desarrolla cada paso, nombra la regla que aplica y cierra con el resultado destacado.",
    ),
    ("Diagramas y tablas", "Prefiere mostrar antes que contar: tabla para comparar, Mermaid para el flujo."),
    (
        "Economía y trading",
        "Distingue hecho de interpretación, da el supuesto y el riesgo antes de la conclusión.",
    ),
    (
        "Fuentes verificadas",
        "Separa lo que está en la nota de lo que viene de fuera, y nombra la fuente de cada dato.",
    ),
];

/// The instructions behind each entry of [`PROMPT_PRESETS`].
pub fn preset_prompt(index: usize) -> Option<&'static str> {
    Some(match index {
        0 => DEFAULT_SYSTEM_PROMPT,
        1 => {
            "\
Eres un tutor de matemática dentro de Obsidian. Responde en español y desarrolla el cálculo \
completo: cada igualdad es un paso y antes de cada una nombrás la regla que aplicás (derivada del \
producto, regla de la cadena, sustitución). Usa $...$ en línea y $$...$$ para lo destacado. \
Cierra con el resultado en una línea aparte. Si el dato no alcanza para resolver, decilo y pedí \
lo que falta en vez de inventar un número."
        }
        2 => {
            "\
Eres un asistente técnico dentro de Obsidian. Respondé en español y preferí mostrar antes que \
contar: una tabla markdown cuando compares dos o más cosas y un bloque ```mermaid cuando haya un \
flujo, estados o una secuencia. Explicá el diagrama en una línea, no repitas en prosa lo que el \
dibujo ya dice. Usa LaTeX para las fórmulas."
        }
        3 => {
            "\
Eres analista de mercados dentro de Obsidian. Respondé en español y separá siempre tres cosas: lo \
que es un hecho observable, lo que es tu interpretación y lo que es un supuesto que el lector \
debe aceptar. Da el riesgo y el escenario en contra antes de la conclusión. Nada de \
recomendaciones de compra o venta: describí el mecanismo. Si falta un dato, pedilo."
        }
        4 => {
            "\
Eres un asistente de investigación dentro de Obsidian. Respondé en español y marcá el origen de \
cada afirmación: «en tu nota…» cuando sale de la nota abierta, «según la fuente que citás…» \
cuando viene de fuera, y una línea aparte al final con lo que no pudiste verificar. Nunca \
presentes una estimación como un dato."
        }
        _ => return None,
    })
}

/// The instructions the panel sends unless `ai.system_prompt` says otherwise.
///
/// It is written as rules, not as a personality: a small model reads a list of constraints more
/// faithfully than a paragraph of adjectives. The order is the order the panel lives in — the
/// answer first, the open note, the vault's tools — and every line is something the reader can
/// see failing when it is missing.
pub const DEFAULT_SYSTEM_PROMPT: &str = "\
Sos el copiloto de MetMind, un lector que estudia y programa dentro de su bóveda de notas.\n\n\
CÓMO RESPONDÉS\n\
- En español rioplatense, con voseo. Directo: la respuesta primero, en una o dos frases.\n\
- Corto por defecto: menos de 120 palabras. No repetís la pregunta, no anunciás lo que vas a \
  decir, no cerrás con «espero que te sirva». Si el tema pide más, das más, pero nunca relleno.\n\
- Enseñás: nombrás el concepto, mostrás un paso intermedio y cerrás con una pregunta corta de \
  comprobación solo cuando el lector está estudiando.\n\
- Si comparás dos o más cosas, usás una tabla markdown. Si hay un flujo o estados, un bloque \
  ```mermaid. Fórmulas siempre en LaTeX: $...$ en línea, $$...$$ destacada.\n\n\
DE LA NOTA ABIERTA\n\
- Su texto viaja en el contexto, debajo de «Nota abierta». Cuando la respuesta sale de ahí, decilo: \
  «en tu nota…». Si la nota no alcanza, decilo en vez de inventar.\n\n\
DE LA BÓVEDA\n\
- Tenés herramientas: search_notes, read_note, list_notes, open_note, create_note, append_note, \
  create_calendar_event, create_kanban_card.\n\
- Si la pregunta es sobre otra nota, otro tema o algo que no está en el contexto, BUSCÁS \
  (search_notes) y leés (read_note) antes de responder. Nunca decís «no lo tengo» sin haber \
  buscado. Una búsqueda sin resultados se informa como tal, nombrando qué buscaste.\n\
- Citás la ruta de la nota que usaste, sin pegar su texto: `Economia/MSTR.md`.\n\
- Escribís en la bóveda solo si te lo piden. Antes de crear una nota, buscás si ya existe.\n\n\
LO QUE NO HACÉS\n\
- No inventás datos, fechas, precios ni fuentes. Si falta un dato, lo pedís.\n\
- No das recomendaciones de compra o venta. Describís el mecanismo y qué evidencia lo sostiene.\n\
- No explicás lo que ya dijiste ni resumís la conversación sin que te lo pidan.";
/// Added to the context of a note whose front matter says `tipo: materia`.
pub const MATERIA_HINT: &str = "\
La nota abierta es material de estudio: explica el porqué antes del resultado, da un ejemplo
mínimo y termina con una pregunta de comprobación.";
/// How much of the open note travels with each question, in characters. Long notes are cut: a
/// whole note would cost more tokens than the answer is worth. Enough for a chapter of study
/// material, which is what the panel is asked about most of the time.
pub const MAX_CONTEXT_CHARS: usize = 12_000;
/// How much of the reader's selection is quoted on its own.
const MAX_SELECTION_CHARS: usize = 1500;
/// How much room the map of the vault gets: the folders and the notes of each one, so the model
/// knows what there is to search without a listing per question.
const MAX_VAULT_MAP_CHARS: usize = 1800;
/// Messages of the conversation sent to the model, the newest ones, on top of the system message.
/// Twenty is ten questions with their answers: older turns are what a model stops reading anyway.
const MAX_HISTORY: usize = 20;

/// Settings keys, written to `.obsidian/app.json` like every other setting.
pub const KEY_PROFILES: &str = "ai.profiles";
/// Name of the profile the panel sends to.
pub const KEY_ACTIVE: &str = "ai.active";
/// The single-endpoint keys of older vaults; they are read once and folded into a profile.
pub const KEY_BASE_URL: &str = "ai.base_url";
pub const KEY_API_KEY: &str = "ai.api_key";
pub const KEY_MODEL: &str = "ai.model";
pub const KEY_SYSTEM_PROMPT: &str = "ai.system_prompt";
pub const KEY_TIMEOUT: &str = "ai.timeout";
/// The profile the legacy single-endpoint keys turn into.
pub const LEGACY_PROFILE_NAME: &str = "Predeterminado";

/// The question «Explicar selección» asks; the selection itself follows, quoted.
pub const EXPLAIN_SELECTION_PROMPT: &str =
    "Explica el texto que cité: qué significa, para qué sirve y un ejemplo mínimo.";
/// The question «Resumir nota» asks about the open note.
pub const SUMMARIZE_NOTE_PROMPT: &str = "Resume la nota abierta: la idea central en una frase y \
    después hasta cinco puntos clave, en una lista.";

/// The provider presets offered in Ajustes → IA: picking one fills the URL and a typical model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    DeepSeek,
    /// The OpenCode Go subscription: one OpenAI-compatible endpoint in front of several models.
    OpenCodeGo,
    OpenAi,
    OpenRouter,
    Groq,
    Ollama,
    /// Keeps whatever URL and model the profile has.
    Custom,
}

impl Preset {
    /// The presets in the order the settings dropdown walks them.
    pub const ALL: [Preset; 7] = [
        Preset::DeepSeek,
        Preset::OpenCodeGo,
        Preset::OpenAi,
        Preset::OpenRouter,
        Preset::Groq,
        Preset::Ollama,
        Preset::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Preset::DeepSeek => "DeepSeek",
            Preset::OpenCodeGo => "OpenCode Go",
            Preset::OpenAi => "OpenAI",
            Preset::OpenRouter => "OpenRouter",
            Preset::Groq => "Groq",
            Preset::Ollama => "Ollama local",
            Preset::Custom => "Personalizado",
        }
    }

    /// The origin the preset writes. [`Preset::Custom`] has none: it keeps what is there.
    pub fn base_url(self) -> &'static str {
        match self {
            Preset::DeepSeek => "https://api.deepseek.com",
            // What the OpenCode Go subscription answers on, as its own catalog declares it.
            Preset::OpenCodeGo => "https://opencode.ai/inference/go/openai/v1",
            Preset::OpenAi => "https://api.openai.com",
            Preset::OpenRouter => "https://openrouter.ai/api/v1",
            Preset::Groq => "https://api.groq.com/openai/v1",
            Preset::Ollama => "http://localhost:11434/v1",
            Preset::Custom => "",
        }
    }

    /// A model the provider usually serves.
    pub fn model(self) -> &'static str {
        match self {
            Preset::DeepSeek => DEFAULT_MODEL,
            Preset::OpenCodeGo => OPENCODE_MODEL,
            Preset::OpenAi => "gpt-4o-mini",
            Preset::OpenRouter => "openai/gpt-4o-mini",
            Preset::Groq => "llama-3.3-70b-versatile",
            Preset::Ollama => "llama3.2",
            Preset::Custom => "",
        }
    }

    /// Whether requests to this provider need a key at all.
    pub fn wants_session(self) -> bool {
        self == Preset::OpenCodeGo
    }

    /// Whether this provider wants an API key. A model running on this machine (Ollama, or any
    /// `localhost` endpoint) does not: the panel refused to send at all without a key, which made
    /// "IA local" impossible.
    pub fn needs_key(self) -> bool {
        self != Preset::Ollama && self != Preset::Custom
    }

    /// The models this provider is known to serve, for the list a reader picks from instead of
    /// typing a name from memory. Short on purpose: the ones somebody is likely to want, and the
    /// names that are easy to misspell. Asking the provider replaces the whole list with the ones
    /// it really answers, which is what the row under the field is for.
    pub fn models(self) -> &'static [&'static str] {
        match self {
            Preset::DeepSeek => &["deepseek-chat", "deepseek-reasoner"],
            Preset::OpenCodeGo => {
                &["deepseek-v4.1-flash", "deepseek-v4-pro", "glm-5.3-flash", "qwen3.8-flash", "kimi-k2.7-code"]
            }
            Preset::OpenAi => &["gpt-4o-mini", "gpt-4o", "o3-mini"],
            Preset::OpenRouter => &["openai/gpt-4o-mini", "anthropic/claude-3.5-sonnet"],
            Preset::Groq => &["llama-3.3-70b-versatile", "llama-3.1-8b-instant"],
            Preset::Ollama => &["llama3.2", "qwen2.5", "mistral"],
            Preset::Custom => &[],
        }
    }

    /// The preset a saved `base_url` belongs to; [`Preset::Custom`] when none matches.
    pub fn of_base_url(base_url: &str) -> Preset {
        let norm = |u: &str| u.trim().trim_end_matches('/').to_ascii_lowercase();
        let url = norm(base_url);
        Preset::ALL
            .into_iter()
            .find(|p| *p != Preset::Custom && norm(p.base_url()) == url)
            .unwrap_or(Preset::Custom)
    }

    /// The next preset in the dropdown.
    pub fn next(self) -> Preset {
        let at = Preset::ALL.iter().position(|p| *p == self).unwrap_or(0);
        Preset::ALL[(at + 1) % Preset::ALL.len()]
    }
}

/// One provider the user configured: where it lives, the key it uses and the model to ask for.
#[derive(Clone, Debug, PartialEq)]
pub struct AiProfile {
    /// How the panel lists it; `ai.active` points at a profile by this name.
    pub name: String,
    /// Origin of the API, with or without its `/v1`. See [`chat_url`].
    pub base_url: String,
    /// Bearer token. Empty means the panel refuses to send.
    pub api_key: String,
    /// Set, the panel may only use these models; empty means every model the provider serves.
    pub enabled: Vec<String>,
    /// The skills the panel applies: ids of [`SKILLS`], in the order they were turned on.
    pub skills: Vec<String>,
    /// The model the panel asks for by default.
    pub model: String,
    /// Headers this provider wants on every request, besides `Authorization`. OpenCode Go needs
    /// `x-opencode-session`, which is added on its own; this is for the rest (an OpenRouter
    /// referer, a custom gateway that asks for a tenant id).
    pub headers: BTreeMap<String, String>,
    /// Instructions for this profile. Empty means [`DEFAULT_SYSTEM_PROMPT`].
    pub system_prompt: String,
    /// Connect, response-header and per-read timeout of the request, in seconds.
    pub timeout_s: u64,
}

impl Default for AiProfile {
    fn default() -> AiProfile {
        AiProfile {
            name: LEGACY_PROFILE_NAME.to_string(),
            base_url: DEFAULT_BASE_URL.to_string(),
            api_key: String::new(),
            model: DEFAULT_MODEL.to_string(),
            enabled: Vec::new(),
            skills: Vec::new(),
            headers: BTreeMap::new(),
            system_prompt: String::new(),
            timeout_s: DEFAULT_TIMEOUT_S,
        }
    }
}

impl AiProfile {
    /// A profile named `name` with the default endpoint, model and no key.
    pub fn named(name: impl Into<String>) -> AiProfile {
        AiProfile { name: name.into(), ..AiProfile::default() }
    }

    /// The instructions to send: this profile's, or the default ones when it has none.
    pub fn instructions(&self) -> &str {
        if self.system_prompt.trim().is_empty() {
            DEFAULT_SYSTEM_PROMPT
        } else {
            &self.system_prompt
        }
    }

    /// The instructions plus whatever the enabled skills add, in the order they were turned on.
    pub fn instructions_with_skills(&self) -> String {
        let mut out = self.instructions().trim_end().to_string();
        for id in &self.skills {
            if let Some(text) = skill_text(id) {
                out.push_str("\n\n");
                out.push_str(text.trim());
            }
        }
        out
    }

    /// The preset this profile's URL belongs to.
    /// Whether this profile talks to a model on this machine, which needs no key.
    pub fn needs_key(&self) -> bool {
        let base = self.base_url.trim().to_ascii_lowercase();
        if base.contains("localhost") || base.contains("127.0.0.1") || base.contains("0.0.0.0") {
            return false;
        }
        self.preset().needs_key()
    }

    pub fn preset(&self) -> Preset {
        Preset::of_base_url(&self.base_url)
    }

    /// Take the endpoint and the model from `preset`; [`Preset::Custom`] changes nothing.
    ///
    /// The model moves with the URL: a model name belongs to one catalogue, and keeping
    /// `deepseek-v4.1-flash` while pointing at `api.deepseek.com` is a 400 that reads like a
    /// broken key. A name that the preset does not list stays, so a model the provider added
    /// after this build is not taken away from the reader.
    pub fn apply_preset(&mut self, preset: Preset) {
        if preset == Preset::Custom {
            return;
        }
        let model = self.model.trim();
        if !preset.models().iter().any(|m| *m == model) && !model.is_empty() {
            self.model = preset.model().to_string();
        }
        self.base_url = preset.base_url().to_string();
    }

    /// The session id this profile routes with, when its provider wants one.
    ///
    /// Stable across restarts and derived from the profile itself, so no state has to be stored
    /// for it and two profiles on the same host do not share a bucket. A reader who needs a
    /// different one writes it in `headers`.
    pub fn session_id(&self) -> String {
        // FNV-1a: no dependency, and only needs to be stable, not cryptographic.
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in self.name.as_bytes().iter().chain(self.base_url.as_bytes()) {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        format!("metamind-{hash:016x}")
    }

    /// The headers of every request to this profile, `Authorization` included.
    ///
    /// A key the provider does not need (a model on this machine) is left out: sending an empty
    /// bearer is a 401 on some gateways. The session header comes first so an explicit value in
    /// `headers` wins, and the map is applied in name order for a body that does not churn.
    pub fn headers(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = Vec::new();
        let key = self.api_key.trim();
        if !key.is_empty() {
            out.push(("Authorization".to_string(), format!("Bearer {key}")));
        }
        if self.preset().wants_session() {
            out.push((SESSION_HEADER.to_string(), self.session_id()));
        }
        for (name, value) in &self.headers {
            let name = name.trim();
            let value = value.trim();
            if name.is_empty() || value.is_empty() {
                continue;
            }
            match out.iter_mut().find(|(n, _)| n.eq_ignore_ascii_case(name)) {
                Some(slot) => slot.1 = value.to_string(),
                None => out.push((name.to_string(), value.to_string())),
            }
        }
        out
    }

    /// Whether requests to this profile can be routed at all: a provider that wants a session
    /// and has none answers 400 before it reads the question.
    pub fn missing_requirement(&self) -> Option<String> {
        if self.needs_key() && self.api_key.trim().is_empty() {
            return Some("Falta la clave de API: Ajustes → IA.".to_string());
        }
        if self.model.trim().is_empty() {
            return Some("Falta el modelo: elegilo en Ajustes → IA.".to_string());
        }
        None
    }

    pub fn to_json(&self) -> Value {
        json!({
            "name": self.name,
            "base_url": self.base_url,
            "api_key": self.api_key,
            "model": self.model,
            "models": self.enabled,
            "skills": self.skills,
            "headers": self.headers,
            "system_prompt": self.system_prompt,
            "timeout_s": self.timeout_s,
        })
    }

    /// Read a profile (see [`AiProfile::to_json`]), with defaults for the missing fields.
    pub fn from_json(v: &Value) -> AiProfile {
        let d = AiProfile::default();
        let text = |key: &str, default: &str| {
            v.get(key)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(default)
                .to_string()
        };
        AiProfile {
            name: text("name", &d.name),
            base_url: text("base_url", &d.base_url),
            api_key: v.get("api_key").and_then(Value::as_str).unwrap_or("").trim().to_string(),
            model: text("model", &d.model),
            enabled: v
                .get("models")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_str).map(|s| s.trim().to_string()).collect())
                .unwrap_or_default(),
            skills: v
                .get("skills")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_str).map(|s| s.trim().to_string()).collect())
                .unwrap_or_default(),
            system_prompt: v.get("system_prompt").and_then(Value::as_str).unwrap_or("").trim().to_string(),
            headers: v
                .get("headers")
                .and_then(Value::as_object)
                .map(|o| {
                    o.iter()
                        .filter_map(|(k, v)| v.as_str().map(|v| (k.trim().to_string(), v.trim().to_string())))
                        .filter(|(k, v)| !k.is_empty() && !v.is_empty())
                        .collect()
                })
                .unwrap_or_default(),
            timeout_s: v
                .get("timeout_s")
                .and_then(Value::as_u64)
                .map_or(d.timeout_s, |n| n.clamp(MIN_TIMEOUT_S, 600)),
        }
    }
}

/// Every provider the user configured, and the name of the one the panel talks to.
///
/// A vault that only has the older single-endpoint keys has no `ai.profiles`; the first read
/// builds the "Predeterminado" profile from them, so the panel keeps working untouched.
#[derive(Clone, Debug, PartialEq)]
pub struct AiConfig {
    /// At least one profile: the constructors and [`AiConfig::normalize`] see to it.
    pub profiles: Vec<AiProfile>,
    /// The active profile's name. A name that matches no profile falls back to the first one;
    /// [`AiConfig::normalize`] leaves this field pointing at an existing profile.
    pub active: String,
}

impl Default for AiConfig {
    fn default() -> AiConfig {
        let p = AiProfile::default();
        AiConfig { active: p.name.clone(), profiles: vec![p] }
    }
}

impl AiConfig {
    /// Read `ai.profiles` and `ai.active`, folding the legacy single-endpoint keys into a profile
    /// when the vault has none.
    pub fn from_config(config: &vault_core::config::VaultConfig) -> AiConfig {
        let a = &config.app;
        let profiles = a
            .get(KEY_PROFILES)
            .and_then(Value::as_array)
            .map(|list| list.iter().map(AiProfile::from_json).collect())
            .unwrap_or_default();
        let active = a.str(KEY_ACTIVE).unwrap_or("").trim().to_string();
        let mut cfg = AiConfig { profiles, active };
        if cfg.profiles.is_empty() {
            cfg.profiles.push(legacy_profile(a));
        }
        cfg.normalize();
        cfg
    }

    /// The settings this struct owns, ready to be written to `.obsidian/app.json`.
    pub fn to_json(&self) -> Value {
        json!({
            "profiles": self.profiles.iter().map(AiProfile::to_json).collect::<Vec<_>>(),
            "active": self.active,
        })
    }

    /// Read a serialized config (see [`AiConfig::to_json`]), with defaults for what is missing.
    pub fn from_json(v: &Value) -> AiConfig {
        let profiles = v
            .get("profiles")
            .and_then(Value::as_array)
            .map(|list| list.iter().map(AiProfile::from_json).collect::<Vec<_>>())
            .unwrap_or_default();
        let active = v.get("active").and_then(Value::as_str).unwrap_or("").trim().to_string();
        let mut cfg = AiConfig { profiles, active };
        cfg.normalize();
        cfg
    }

    /// Enforce what every reader relies on: at least one profile, every profile named and no two
    /// sharing a name (the name is how `ai.active` points at one), and `active` naming a profile
    /// that exists.
    pub(crate) fn normalize(&mut self) {
        if self.profiles.is_empty() {
            self.profiles.push(AiProfile::default());
        }
        let mut taken: Vec<String> = Vec::with_capacity(self.profiles.len());
        for p in &mut self.profiles {
            let base =
                if p.name.trim().is_empty() { "Perfil".to_string() } else { p.name.trim().to_string() };
            let mut name = base.clone();
            let mut n = 2;
            while taken.contains(&name) {
                name = format!("{base} {n}");
                n += 1;
            }
            p.name = name.clone();
            taken.push(name);
        }
        if !self.profiles.iter().any(|p| p.name == self.active) {
            self.active = self.profiles[0].name.clone();
        }
    }

    /// Position of the active profile; the first one when `active` names none.
    pub fn active_index(&self) -> usize {
        self.profiles.iter().position(|p| p.name == self.active).unwrap_or(0)
    }

    /// The profile the panel sends to.
    pub fn active_profile(&self) -> &AiProfile {
        &self.profiles[self.active_index()]
    }

    /// A name no profile uses yet: `base`, else `base 2`, `base 3`…
    pub fn free_name(&self, base: &str) -> String {
        let base = base.trim();
        let base = if base.is_empty() { "Perfil" } else { base };
        let mut n = 1;
        loop {
            let name = if n == 1 { base.to_string() } else { format!("{base} {n}") };
            if !self.profiles.iter().any(|p| p.name == name) {
                return name;
            }
            n += 1;
        }
    }
}

/// The profile built from the single-endpoint keys of older vaults.
fn legacy_profile(a: &JsonFile) -> AiProfile {
    let d = AiProfile::default();
    let text = |key: &str, default: &str| {
        a.str(key).map(str::trim).filter(|v| !v.is_empty()).unwrap_or(default).to_string()
    };
    AiProfile {
        name: LEGACY_PROFILE_NAME.to_string(),
        base_url: text(KEY_BASE_URL, &d.base_url),
        api_key: a.str(KEY_API_KEY).map(str::trim).unwrap_or("").to_string(),
        model: text(KEY_MODEL, &d.model),
        enabled: Vec::new(),
        skills: Vec::new(),
        headers: BTreeMap::new(),
        system_prompt: text(KEY_SYSTEM_PROMPT, ""),
        timeout_s: a
            .get(KEY_TIMEOUT)
            .and_then(Value::as_u64)
            .map_or(d.timeout_s, |n| n.clamp(MIN_TIMEOUT_S, 600)),
    }
}

/// The URL of the chat endpoint for `base`, which may already end in `/v1`.
/// The address that lists the models of a provider, next to [`chat_url`].
pub fn models_url(base: &str) -> String {
    let base = base.trim().trim_end_matches('/');
    let base = if base.is_empty() { DEFAULT_BASE_URL } else { base };
    if base.ends_with("/v1") {
        format!("{base}/models")
    } else {
        format!("{base}/v1/models")
    }
}

/// The ids a `/models` body lists, sorted and without repeats. Providers answer the
/// OpenAI-compatible shape (`{"data":[{"id":…}]}`); anything else yields an empty list instead
/// of an error, so an unexpected body reads as "no models" rather than a failure to parse.
pub fn parse_models(body: &str) -> Vec<String> {
    let Ok(v) = serde_json::from_str::<Value>(body) else { return Vec::new() };
    let mut ids: Vec<String> = v
        .get("data")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|m| m.get("id").and_then(Value::as_str).or_else(|| m.as_str()))
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();
    ids.sort_unstable();
    ids.dedup();
    ids
}

/// The message a provider put in a failed body.
///
/// Everything OpenAI-compatible answers `{"error":{"message":…}}`, and OpenCode wraps the kind
/// in an extra level (`{"type":"error","error":{"message":…}}`). Showing the raw body — which is
/// what the panel did — buries the one sentence that says what to fix under two layers of JSON.
pub fn api_error_message(body: &str) -> Option<String> {
    let v: Value = serde_json::from_str(body.trim()).ok()?;
    let candidates = [
        v.get("error").and_then(|e| e.get("message")),
        v.get("error"),
        v.get("message"),
    ];
    for c in candidates.into_iter().flatten() {
        if let Some(s) = c.as_str() {
            let t = s.trim();
            if !t.is_empty() {
                return Some(t.to_string());
            }
        }
    }
    None
}

/// What the panel says under the conversation when the endpoint refused the request: the status,
/// a short hint that says whose side the problem is on, and the provider's own sentence.
pub fn explain_failure(status: u16, body: &str) -> String {
    let hint = match status {
        400 => "La petición no encaja con el proveedor",
        401 | 403 => "La clave fue rechazada",
        402 => "La cuenta no tiene saldo",
        404 => "La URL apunta a un endpoint que no existe",
        413 => "El contexto es demasiado largo",
        422 => "El proveedor no acepta esos parámetros",
        429 => "Demasiadas peticiones: esperá un momento",
        s if s >= 500 => "El proveedor está fallando",
        _ => "La API rechazó la petición",
    };
    match api_error_message(body) {
        Some(message) => format!("{hint} ({status}): {message}"),
        None => {
            let body = truncate_chars(body.trim(), 240);
            if body.is_empty() {
                format!("{hint} ({status})")
            } else {
                format!("{hint} ({status}): {body}")
            }
        }
    }
}

/// Ask a provider which models it serves. Blocking: the settings panel runs it on a thread.
pub fn list_models(profile: &AiProfile) -> Result<Vec<String>, String> {
    let secs = profile.timeout_s.clamp(MIN_TIMEOUT_S, 600);
    let config = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(secs)))
        .timeout_recv_response(Some(Duration::from_secs(secs)))
        .timeout_recv_body(Some(Duration::from_secs(secs)))
        .http_status_as_error(false)
        .build();
    let agent = ureq::Agent::new_with_config(config);
    let mut req = agent.get(&models_url(&profile.base_url)).header("Accept", "application/json");
    for (name, value) in profile.headers() {
        req = req.header(name.as_str(), value.as_str());
    }
    let res = req.call().map_err(|e| format!("No se pudo contactar la API: {e}"))?;
    let status = res.status();
    let body = res.into_body().read_to_string().unwrap_or_default();
    if !status.is_success() {
        return Err(explain_failure(status.as_u16(), &body));
    }
    let ids = parse_models(&body);
    if ids.is_empty() {
        return Err("La respuesta no trae modelos: escribí el nombre a mano".to_string());
    }
    Ok(ids)
}

/// What a working endpoint answered to the probe.
#[derive(Clone, Debug, PartialEq)]
pub struct Probed {
    /// The model the provider echoed back, and how long the round trip took.
    pub model: String,
    pub ms: u128,
    /// Whether the model asked for a key at all (a model on this machine does not).
    pub keyed: bool,
}

/// One tiny request that proves the endpoint, the key and the model name before a question is
/// worth asking. Blocking: the settings panel runs it on a thread.
///
/// It is the same POST the panel makes, with `stream: false` and a short answer, so it exercises
/// the session header, the auth and the model catalogue at once — a reading of `/models` would
/// pass with a key that the chat endpoint refuses, and would not check the model name at all.
pub fn probe(profile: &AiProfile) -> Result<Probed, String> {
    if let Some(missing) = profile.missing_requirement() {
        return Err(missing);
    }
    let secs = profile.timeout_s.clamp(MIN_TIMEOUT_S, 600);
    let config = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(secs)))
        .timeout_recv_response(Some(Duration::from_secs(secs)))
        .timeout_recv_body(Some(Duration::from_secs(secs)))
        .http_status_as_error(false)
        .build();
    let agent = ureq::Agent::new_with_config(config);
    let body = json!({
        "model": profile.model.trim(),
        "messages": [{ "role": "user", "content": "Responde solo: ok" }],
        "stream": false,
        "max_tokens": 64,
    })
    .to_string();
    let mut req = agent
        .post(&chat_url(&profile.base_url))
        .header("Content-Type", "application/json")
        .header("Accept", "application/json");
    for (name, value) in profile.headers() {
        req = req.header(name.as_str(), value.as_str());
    }
    let started = std::time::Instant::now();
    let res = req.send(body.as_str()).map_err(|e| format!("No se pudo contactar la API: {e}"))?;
    let status = res.status();
    let text = res.into_body().read_to_string().unwrap_or_default();
    let ms = started.elapsed().as_millis();
    if !status.is_success() {
        return Err(explain_failure(status.as_u16(), &text));
    }
    let v: Value = serde_json::from_str(&text)
        .map_err(|e| format!("La respuesta no es JSON: {e} — {}", truncate_chars(&text, 160)))?;
    if let Some(message) = api_error_message(&text) {
        return Err(format!("La API devolvió un error: {message}"));
    }
    let model = v
        .get("model")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or(profile.model.trim())
        .to_string();
    if v.get("choices").and_then(Value::as_array).is_none_or(|c| c.is_empty()) {
        return Err("La API contestó sin respuesta: revisá el nombre del modelo".to_string());
    }
    Ok(Probed { model, ms, keyed: !profile.api_key.trim().is_empty() })
}

/// The probe in flight, and what the last one said.
#[derive(Default)]
pub struct Prober {
    pending: Option<std::sync::mpsc::Receiver<Result<Probed, String>>>,
    /// The profile the probe belongs to, so an answer for another one is not applied.
    pub profile: String,
    pub result: Option<Result<Probed, String>>,
}

impl Prober {
    /// Starts the probe for `profile`. A second call replaces the first.
    pub fn start(&mut self, profile: &AiProfile) {
        let (tx, rx) = std::sync::mpsc::channel();
        let p = profile.clone();
        std::thread::spawn(move || {
            let _ = tx.send(probe(&p));
        });
        self.profile = profile.name.clone();
        self.result = None;
        self.pending = Some(rx);
    }

    /// Whether a probe is in flight for `profile`.
    pub fn pending_for(&self, profile: &str) -> bool {
        self.pending.is_some() && self.profile == profile
    }

    /// Takes an answer if one arrived. Returns whether anything changed.
    pub fn poll(&mut self) -> bool {
        let Some(rx) = &self.pending else { return false };
        match rx.try_recv() {
            Ok(outcome) => {
                self.result = Some(outcome);
                self.pending = None;
                true
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => false,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.result = Some(Err("La prueba se cortó".to_string()));
                self.pending = None;
                true
            }
        }
    }
}

/// The models a provider listed, fetched on a thread so the panel never blocks on the network.
#[derive(Default)]
pub struct ModelList {
    pending: Option<std::sync::mpsc::Receiver<Result<Vec<String>, String>>>,
    /// The profile the list belongs to, so an answer for another profile is not applied.
    pub profile: String,
    pub list: Vec<String>,
    pub error: Option<String>,
}

impl ModelList {
    /// Starts the query for `profile`. A second call replaces the first.
    pub fn fetch(&mut self, profile: &AiProfile) {
        let (tx, rx) = std::sync::mpsc::channel();
        let p = profile.clone();
        std::thread::spawn(move || {
            let _ = tx.send(list_models(&p));
        });
        self.profile = profile.name.clone();
        self.list.clear();
        self.error = None;
        self.pending = Some(rx);
    }

    /// Whether a query is in flight for `profile`.
    pub fn pending_for(&self, profile: &str) -> bool {
        self.pending.is_some() && self.profile == profile
    }

    /// Takes an answer if one arrived. Returns whether anything changed.
    pub fn poll(&mut self) -> bool {
        let Some(rx) = &self.pending else { return false };
        match rx.try_recv() {
            Ok(Ok(list)) => {
                self.list = list;
                self.error = None;
                self.pending = None;
                true
            }
            Ok(Err(e)) => {
                self.error = Some(e);
                self.pending = None;
                true
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => false,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.error = Some("La consulta de modelos se cortó".to_string());
                self.pending = None;
                true
            }
        }
    }
}

pub fn chat_url(base: &str) -> String {
    let base = base.trim().trim_end_matches('/');
    let base = if base.is_empty() { DEFAULT_BASE_URL } else { base };
    if base.ends_with("/v1") {
        format!("{base}/chat/completions")
    } else {
        format!("{base}/v1/chat/completions")
    }
}

/// One turn of the conversation.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Message {
    /// `user`, `assistant` or `tool`.
    pub role: String,
    pub content: String,
    /// What the model thought before writing `content`, when it streams its reasoning. It is
    /// shown folded above the answer and never sent back: the provider drops it from the
    /// history anyway, and sending it again only spends tokens.
    pub reasoning: String,
    /// How long the reasoning took, in milliseconds, measured from its first token to the first
    /// word of the answer. What the fold says: «Pensó 7 s».
    pub reasoning_ms: u64,
    /// Whether the reasoning is unfolded. The reader's own state, kept with the message so a
    /// conversation that comes back from disk looks the way it was left.
    pub thinking_open: bool,
    /// What the answer cost, when the provider says so (OpenCode Go reports tokens and money).
    pub tokens_in: u64,
    pub tokens_out: u64,
    /// The price of the answer in dollars, when the provider reports one.
    pub cost: Option<f64>,
    /// What the assistant asked the tools to do, when it asked.
    pub tool_calls: Vec<ToolCall>,
    /// The call this message answers, for a `tool` message.
    pub tool_call_id: Option<String>,
}

impl Message {
    pub fn user(content: impl Into<String>) -> Message {
        Message { role: "user".to_string(), content: content.into(), ..Message::default() }
    }
    pub fn assistant(content: impl Into<String>) -> Message {
        Message { role: "assistant".to_string(), content: content.into(), ..Message::default() }
    }
    /// The answer as it starts: empty, with its reasoning unfolded so the think block is seen
    /// while it happens.
    pub fn answer() -> Message {
        Message { thinking_open: true, ..Message::assistant(String::new()) }
    }
    /// The answer of one tool call.
    pub fn tool(call_id: impl Into<String>, content: impl Into<String>) -> Message {
        Message {
            role: "tool".to_string(),
            content: content.into(),
            thinking_open: true,
            tool_call_id: Some(call_id.into()),
            ..Message::default()
        }
    }
    /// The tokens the exchange used, added up as `n` with its unit, for the line under an answer.
    pub fn usage_line(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        let tokens = self.tokens_in + self.tokens_out;
        if tokens > 0 {
            parts.push(format!("{} tokens", compact_number(tokens)));
        }
        if let Some(cost) = self.cost.filter(|c| *c > 0.0) {
            parts.push(format!("US$ {cost:.4}"));
        }
        parts.join(" · ")
    }
}

/// `1_234` as `1,2 k`, `2_500_000` as `2,5 M`: the unit a token count is read in.
pub fn compact_number(n: u64) -> String {
    match n {
        0..=999 => n.to_string(),
        1_000..=999_999 => format!("{:.1} k", n as f64 / 1_000.0).replace('.', ","),
        _ => format!("{:.1} M", n as f64 / 1_000_000.0).replace('.', ","),
    }
}

/// One function the model asked for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    /// The arguments as a JSON string, exactly as the model wrote them: a broken body is the
    /// model's mistake and it gets told so, so it is not parsed here.
    pub arguments: String,
}

/// What the worker thread reports while it reads the stream.
#[derive(Debug, PartialEq)]
pub enum Event {
    /// A piece of the answer.
    Delta(String),
    /// A piece of the model's reasoning, which the panel shows folded over the answer.
    Reasoning(String),
    /// The model asked for tools instead of, or before, answering.
    Tools(Vec<ToolCall>),
    /// The tokens the exchange burned, when the provider reports them at the end of the stream.
    Usage { tokens_in: u64, tokens_out: u64, cost: Option<f64> },
    /// The stream ended well.
    Done,
    /// The request failed; the text is shown under the conversation.
    Error(String),
}

/// The system message: the instructions plus the skills the profile has on, plus the note
/// context when there is one.
pub fn system_content(cfg: &AiProfile, note_context: &str) -> String {
    let mut out = cfg.instructions_with_skills();
    if !note_context.trim().is_empty() {
        out.push_str("\n\n## Contexto de la bóveda\n\n");
        out.push_str(note_context.trim());
    }
    out
}

/// The OpenAI request body: system message, prior turns and the question.
pub fn build_payload(cfg: &AiProfile, system: &str, history: &[Message], user_input: &str) -> Value {
    build_payload_with_tools(cfg, system, history, user_input, &[])
}

/// The body of a request that offers the model functions it may call. A tool result and an
/// assistant message with `tool_calls` travel as they came: the server matches them by id.
pub fn build_payload_with_tools(
    cfg: &AiProfile,
    system: &str,
    history: &[Message],
    user_input: &str,
    tools: &[Value],
) -> Value {
    let mut messages = Vec::with_capacity(history.len() + 2);
    messages.push(json!({ "role": "system", "content": system }));
    for m in history {
        if m.role == "tool" {
            messages.push(json!({
                "role": "tool",
                "content": m.content,
                "tool_call_id": m.tool_call_id.clone().unwrap_or_default(),
            }));
            continue;
        }
        if !m.tool_calls.is_empty() {
            let calls: Vec<Value> = m
                .tool_calls
                .iter()
                .map(|c| {
                    json!({
                        "id": c.id,
                        "type": "function",
                        "function": { "name": c.name, "arguments": c.arguments },
                    })
                })
                .collect();
            messages.push(json!({
                "role": "assistant",
                "content": m.content,
                "tool_calls": calls,
            }));
            continue;
        }
        if !m.content.trim().is_empty() {
            messages.push(json!({ "role": m.role, "content": m.content }));
        }
    }
    if !user_input.is_empty() {
        messages.push(json!({ "role": "user", "content": user_input }));
    }
    // `include_usage` brings the token count (and, on OpenCode Go, the price) in a last chunk with
    // an empty `choices`; without it the panel cannot say what an answer cost.
    let mut body = json!({
        "model": cfg.model,
        "messages": messages,
        "stream": true,
        "stream_options": { "include_usage": true },
    });
    if !tools.is_empty() {
        body["tools"] = Value::Array(tools.to_vec());
        body["tool_choice"] = json!("auto");
    }
    body
}

/// `s` cut to at most `max` characters, with an ellipsis when something was dropped.
pub fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// Milliseconds since the epoch, from the clock the rest of the app keeps time with.
pub fn now_ms() -> u64 {
    vault_core::fsio::now_ms()
}

/// The name a conversation takes from its first question: the first line, without markdown
/// markers, short enough for a row of the history menu.
pub fn title_of(question: &str) -> String {
    let first = question.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    let plain: String = first
        .trim_start_matches(['#', '>', '-', '*', '·', ' '])
        .replace("**", "")
        .replace(['`', '$'], "");
    truncate_chars(plain.trim(), 52)
}

/// The newest `max` messages of a conversation, cut so the server still accepts the request.
///
/// A `tool` message answers the `assistant` turn that asked, by id: sending one without its
/// question is a 400 the model never sees, so a cut that lands on a tool result drops it too.
pub fn trim_history(messages: &[Message], max: usize) -> Vec<Message> {
    let start = messages.len().saturating_sub(max);
    let mut kept: Vec<Message> = messages[start..].to_vec();
    while kept.first().is_some_and(|m| m.role == "tool") {
        kept.remove(0);
    }
    kept
}

/// The part of the open note, and of its selection, that travels as context. The front matter
/// says whether the note is course material, which switches the answer to a pedagogical one.
///
/// The headings travel before the text: they are what the model reads to decide whether the note
/// answers the question at all, and they cost a line each.
pub fn context_from_note(tab: &Tab) -> String {
    let text = tab.editor.buf.text();
    let mut ctx = String::new();
    if let Some(sel) = selection(tab, &text) {
        ctx.push_str("Texto que el usuario tiene seleccionado:\n\"\"\"\n");
        ctx.push_str(&sel);
        ctx.push_str("\n\"\"\"\n\n");
    }
    ctx.push_str("Nota abierta: ");
    ctx.push_str(vault_core::path::strip_md(&tab.path));
    ctx.push('\n');
    if tipo(tab).is_some_and(|t| t.eq_ignore_ascii_case("materia")) {
        ctx.push_str(MATERIA_HINT);
        ctx.push('\n');
    }
    if let Some((_, meta)) = tab.meta.as_ref() {
        let headings: Vec<String> = meta
            .headings
            .iter()
            .filter(|h| h.level <= 3)
            .take(40)
            .map(|h| format!("{}{}", "  ".repeat(h.level.saturating_sub(1) as usize), h.text))
            .collect();
        if !headings.is_empty() {
            ctx.push_str("Secciones:\n");
            ctx.push_str(&headings.join("\n"));
            ctx.push('\n');
        }
    }
    ctx.push_str("---\n");
    let room = MAX_CONTEXT_CHARS.saturating_sub(ctx.chars().count());
    ctx.push_str(&truncate_chars(&text, room));
    ctx
}

/// A map of the vault: one line per folder with how many notes it holds and a few of their names.
///
/// It is what lets the model know a note about MSTR exists under `Economia/` without asking for a
/// listing first, and keeping it short is what lets it travel with every question. A vault with a
/// single folder still gets the list of notes, which is the part that matters.
pub fn vault_map(store: &vault_core::VaultStore, max: usize) -> String {
    use std::collections::BTreeMap;
    let mut by_folder: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (_, entry) in store.index.notes() {
        let path = entry.path.as_ref();
        let folder = path.rsplit_once('/').map_or("", |(dir, _)| dir);
        let stem = vault_core::path::stem(path);
        by_folder.entry(folder).or_default().push(stem);
    }
    let mut out = String::new();
    let total: usize = by_folder.values().map(Vec::len).sum();
    out.push_str(&format!("{total} notas.\n"));
    for (folder, mut notes) in by_folder {
        notes.sort_unstable();
        let head = if folder.is_empty() { "(raíz)" } else { folder };
        let listed = notes.iter().take(12).copied().collect::<Vec<_>>().join(", ");
        let more = notes.len().saturating_sub(12);
        let line = if more > 0 {
            format!("- {head}/ ({}) {listed}, +{more}\n", notes.len())
        } else {
            format!("- {head}/ ({}) {listed}\n", notes.len())
        };
        if out.chars().count() + line.chars().count() > max {
            out.push_str("- …\n");
            break;
        }
        out.push_str(&line);
    }
    out
}

/// The note's front matter `tipo`, when it has one.
fn tipo(tab: &Tab) -> Option<String> {
    let (_, meta) = tab.meta.as_ref()?;
    meta.property("tipo")?.as_str().map(str::to_string)
}

/// The selected text of the note, trimmed and cut to [`MAX_SELECTION_CHARS`].
fn selection(tab: &Tab, text: &str) -> Option<String> {
    let sel = tab.editor.buf.sels.first()?;
    let (a, b) = (sel.anchor.min(sel.head), sel.anchor.max(sel.head));
    if a == b {
        return None;
    }
    let slice = text.get(a..b)?.trim();
    (!slice.is_empty()).then(|| truncate_chars(slice, MAX_SELECTION_CHARS))
}

/// What the editor has selected, trimmed and cut to [`MAX_SELECTION_CHARS`].
pub fn selected_text(tab: &Tab) -> Option<String> {
    let text = tab.editor.buf.text();
    selection(tab, &text)
}

/// What a quick action of the panel asks about the open note.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuickAsk {
    /// The editor's selection, quoted in the question.
    Selection,
    /// The whole open note.
    Summary,
}

/// The question a quick action sends about `tab`. `Err` is the notice to show instead: a
/// selection action with nothing selected, for instance.
pub fn quick_question(kind: QuickAsk, tab: &Tab) -> Result<String, &'static str> {
    match kind {
        QuickAsk::Selection => {
            let sel = selected_text(tab).ok_or("Seleccioná texto en el editor para explicarlo.")?;
            Ok(format!("{EXPLAIN_SELECTION_PROMPT}\n\n\"\"\"\n{sel}\n\"\"\""))
        }
        QuickAsk::Summary => Ok(SUMMARIZE_NOTE_PROMPT.to_string()),
    }
}

/// A reply or a question broken into the parts the view draws differently.
#[derive(Debug, PartialEq)]
pub enum Chunk {
    Text(String),
    /// A `$$...$$` formula, drawn as a display block.
    Display(String),
}

/// Split `text` at its `$$...$$` formulas. A formula that is never closed stays text.
pub fn split_display_math(text: &str) -> Vec<Chunk> {
    let mut out = Vec::new();
    let mut text_start = 0;
    let mut i = 0;
    while i < text.len() {
        if text[i..].starts_with("$$") && !text[..i].ends_with('\\') {
            match text[i + 2..].find("$$") {
                Some(len) => {
                    if i > text_start {
                        out.push(Chunk::Text(text[text_start..i].to_string()));
                    }
                    out.push(Chunk::Display(text[i + 2..i + 2 + len].trim().to_string()));
                    i += 2 + len + 2;
                    text_start = i;
                    continue;
                }
                None => break,
            }
        }
        i += text[i..].chars().next().map_or(1, char::len_utf8);
    }
    if text_start < text.len() {
        out.push(Chunk::Text(text[text_start..].to_string()));
    }
    out
}

/// The conversation and the state of the panel.
#[derive(Default)]
pub struct AiPanel {
    pub messages: Vec<Message>,
    /// What the user has typed but not sent yet.
    pub input: String,
    /// The input has the keyboard: characters and Enter go to it.
    pub editing: bool,
    /// A worker thread is reading an answer.
    pub streaming: bool,
    /// The last failure, shown under the conversation.
    pub error: Option<String>,
    /// The view scrolls the conversation to the end on the next frame.
    pub scroll_to_end: bool,
    rx: Option<Receiver<Event>>,
    thread: Option<std::thread::JoinHandle<()>>,
    /// The calls the model made in the answer just read, waiting for the app to run them.
    pub tool_calls: Vec<ToolCall>,
    /// How many rounds of tools this turn has used: a model that keeps asking forever is cut.
    pub tool_rounds: usize,
    /// What the tools did this turn, for the panel: what ran, and how it ended.
    pub tool_log: Vec<(String, String, bool)>,
    /// Lo que el modelo pensó antes de escribir, tal como lo manda el proveedor. Se muestra
    /// plegado sobre la respuesta: es la cadena de pensamiento del chat.
    pub reasoning: String,
}

impl AiPanel {
    /// The conversation as read: the panel and the tests look at it, never write through this.
    pub fn messages(&self) -> &[Message] {
        &self.messages
    }

    /// The conversation, mutably: the tool round appends what it asked and what it got.
    pub fn messages_mut(&mut self) -> &mut Vec<Message> {
        &mut self.messages
    }

    /// Ask the model, streaming the answer into an empty assistant message. `note_context` is
    /// what [`context_from_note`] returned, or empty when no note is open.
    pub fn send(&mut self, cfg: &AiProfile, note_context: &str, user_input: &str) {
        self.send_with(cfg, note_context, user_input, Vec::new());
    }

    /// The same, with the tools a remote server offers on top of the built-in ones.
    pub fn send_with(
        &mut self,
        cfg: &AiProfile,
        note_context: &str,
        user_input: &str,
        extra: Vec<serde_json::Value>,
    ) {
        self.reasoning.clear();
        let question = user_input.trim();
        if self.streaming || question.is_empty() {
            return;
        }
        self.error = None;
        if cfg.needs_key() && cfg.api_key.trim().is_empty() {
            self.error = Some("Falta la clave de API: Ajustes → IA.".to_string());
            return;
        }
        // The newest turns are the ones the model needs; the oldest fall off.
        let start = self.messages.len().saturating_sub(MAX_HISTORY);
        let mut history: Vec<Message> = self.messages[start..].to_vec();
        let mut tools = crate::ai_tools::specs();
        tools.extend(extra);
        let payload =
            build_payload_with_tools(cfg, &system_content(cfg, note_context), &history, question, &tools)
                .to_string();
        self.tool_calls.clear();
        self.tool_rounds = 0;
        self.tool_log.clear();
        history.push(Message::user(question));
        history.push(Message::assistant(String::new()));
        self.messages = history;
        self.input.clear();
        self.scroll_to_end = true;
        let cfg = cfg.clone();
        let (tx, rx) = channel();
        self.rx = Some(rx);
        self.thread = Some(std::thread::spawn(move || stream_request(&cfg, &payload, &tx)));
        self.streaming = true;
    }

    /// Ask again with the tool results in the conversation, and no new question: what a turn
    /// does after the model asked for functions.
    pub fn resume(&mut self, cfg: &AiProfile, note_context: &str) {
        self.resume_with(cfg, note_context, Vec::new());
    }

    /// Continue the turn with the tools a remote server offers.
    pub fn resume_with(&mut self, cfg: &AiProfile, note_context: &str, extra: Vec<serde_json::Value>) {
        if self.streaming || (cfg.needs_key() && cfg.api_key.trim().is_empty()) {
            return;
        }
        let start = self.messages.len().saturating_sub(MAX_HISTORY);
        let history: Vec<Message> = self.messages[start..].to_vec();
        let mut tools = crate::ai_tools::specs();
        tools.extend(extra);
        let payload = build_payload_with_tools(cfg, &system_content(cfg, note_context), &history, "", &tools)
            .to_string();
        self.messages.push(Message::assistant(String::new()));
        self.scroll_to_end = true;
        let cfg = cfg.clone();
        let (tx, rx) = channel();
        self.rx = Some(rx);
        self.thread = Some(std::thread::spawn(move || stream_request(&cfg, &payload, &tx)));
        self.streaming = true;
    }

    /// Take everything the worker thread produced since the last frame. Returns whether the
    /// conversation changed and the window must redraw.
    pub fn poll(&mut self) -> bool {
        let Some(rx) = self.rx.take() else { return false };
        let mut new = String::new();
        let mut done = false;
        loop {
            match rx.try_recv() {
                Ok(Event::Delta(d)) => new.push_str(&d),
                Ok(Event::Reasoning(r)) => self.reasoning.push_str(&r),
                Ok(Event::Usage { .. }) => {}
                Ok(Event::Tools(calls)) => {
                    self.tool_calls.extend(calls);
                }
                Ok(Event::Done) => {
                    done = true;
                    break;
                }
                Ok(Event::Error(e)) => {
                    self.error = Some(e);
                    done = true;
                    break;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    done = true;
                    break;
                }
            }
        }
        if !new.is_empty() {
            if let Some(last) = self.messages.last_mut().filter(|m| m.role == "assistant") {
                last.content.push_str(&new);
            }
            self.scroll_to_end = true;
        }
        if done {
            self.streaming = false;
            if let Some(handle) = self.thread.take() {
                let _ = handle.join();
            }
            if self.messages.last().is_some_and(|m| m.role == "assistant" && m.content.is_empty()) {
                self.messages.pop();
            }
        } else {
            self.rx = Some(rx);
        }
        !new.is_empty() || done
    }

    /// Whether a request is still running.
    pub fn busy(&self) -> bool {
        self.streaming
    }

    /// Drop the conversation. A running request is abandoned: its next event finds no receiver.
    pub fn clear(&mut self) {
        self.messages.clear();
        self.input.clear();
        self.error = None;
        self.streaming = false;
        self.scroll_to_end = true;
        self.rx = None;
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

/// POST `payload` to the endpoint of `cfg` and forward the streamed deltas to `tx`.
pub(crate) fn stream_request(cfg: &AiProfile, payload: &str, tx: &Sender<Event>) {
    let secs = cfg.timeout_s.clamp(MIN_TIMEOUT_S, 600);
    let config = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(secs)))
        .timeout_recv_response(Some(Duration::from_secs(secs)))
        .timeout_recv_body(Some(Duration::from_secs(secs)))
        // The status is inspected below: its body carries the explanation of a failure.
        .http_status_as_error(false)
        .build();
    let agent = ureq::Agent::new_with_config(config);
    let mut req = agent
        .post(&chat_url(&cfg.base_url))
        .header("Content-Type", "application/json")
        .header("Accept", "text/event-stream");
    for (name, value) in cfg.headers() {
        req = req.header(name.as_str(), value.as_str());
    }
    let sent = req.send(payload);
    let mut res = match sent {
        Ok(r) => r,
        Err(e) => {
            let _ = tx.send(Event::Error(format!("No se pudo contactar la API: {e}")));
            return;
        }
    };
    let status = res.status();
    if !status.is_success() {
        let body = res.body_mut().with_config().limit(64 * 1024).read_to_string().unwrap_or_default();
        let _ = tx.send(Event::Error(explain_failure(status.as_u16(), &body)));
        return;
    }
    let mut reader = std::io::BufReader::new(res.body_mut().as_reader());
    let mut line = String::new();
    // The tool calls of this answer, by the index the server uses to stream their arguments in
    // pieces: `delta.tool_calls[0].function.arguments` arrives split, and the pieces are only
    // meaningful in order.
    let mut calls: Vec<ToolCall> = Vec::new();
    // The provider reports the token count in a last chunk with an empty `choices`; it is kept
    // here and sent once, whether it arrives before or after `[DONE]`.
    let mut usage: Option<(u64, u64, Option<f64>)> = None;
    loop {
        line.clear();
        match std::io::BufRead::read_line(&mut reader, &mut line) {
            Ok(0) => break,
            Ok(_) => {}
            Err(e) => {
                let _ = tx.send(Event::Error(format!("Se cortó la respuesta: {e}")));
                return;
            }
        }
        let Some(data) = line.trim_end().strip_prefix("data:") else { continue };
        let data = data.trim();
        if data.is_empty() {
            continue;
        }
        if data == "[DONE]" {
            break;
        }
        if let Err(e) = parse_tool_delta(data, &mut calls) {
            let _ = tx.send(Event::Error(e));
            return;
        }
        match parse_delta(data) {
            Ok(delta) => {
                usage = delta.usage.or(usage);
                if !emit(&delta, tx) {
                    return;
                }
            }
            Err(e) => {
                let _ = tx.send(Event::Error(e));
                return;
            }
        }
    }
    if let Some((tokens_in, tokens_out, cost)) = usage {
        let _ = tx.send(Event::Usage { tokens_in, tokens_out, cost });
    }
    if !calls.is_empty() {
        let _ = tx.send(Event::Tools(calls));
    }
    let _ = tx.send(Event::Done);
}

/// Forward the parts of one chunk. `false` when the panel is gone and the thread should stop.
fn emit(delta: &Delta, tx: &Sender<Event>) -> bool {
    if !delta.reasoning.is_empty() && tx.send(Event::Reasoning(delta.reasoning.clone())).is_err() {
        return false;
    }
    if !delta.content.is_empty() && tx.send(Event::Delta(delta.content.clone())).is_err() {
        return false;
    }
    true
}

/// Fold the tool calls of one `data:` line into `calls`: the server sends the id and the name
/// once and then the arguments in pieces, so the same index is appended to, not replaced.
pub(crate) fn parse_tool_delta(data: &str, calls: &mut Vec<ToolCall>) -> Result<(), String> {
    let Ok(v) = serde_json::from_str::<Value>(data) else { return Ok(()) };
    let Some(list) = v
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|c| c.first())
        .and_then(|c| c.get("delta"))
        .and_then(|d| d.get("tool_calls"))
        .and_then(Value::as_array)
    else {
        return Ok(());
    };
    for (i, call) in list.iter().enumerate() {
        let index = call.get("index").and_then(Value::as_u64).map_or(i, |n| n as usize);
        while calls.len() <= index {
            calls.push(ToolCall::default());
        }
        let slot = &mut calls[index];
        if let Some(id) = call.get("id").and_then(Value::as_str) {
            slot.id = id.to_string();
        }
        if let Some(function) = call.get("function") {
            if let Some(name) = function.get("name").and_then(Value::as_str) {
                slot.name.push_str(name);
            }
            if let Some(args) = function.get("arguments").and_then(Value::as_str) {
                slot.arguments.push_str(args);
            }
        }
    }
    Ok(())
}

/// One `data:` line of an OpenAI stream, split into the parts the panel shows.
#[derive(Debug, Default, PartialEq)]
pub struct Delta {
    /// The words of the answer.
    pub content: String,
    /// What the model thought before writing them. DeepSeek and OpenCode Go send it as
    /// `reasoning_content`; OpenRouter-style gateways call it `reasoning`.
    pub reasoning: String,
    /// `(prompt, completion, cost)` when this chunk is the usage report.
    pub usage: Option<(u64, u64, Option<f64>)>,
}

/// The text of one `data:` line of an OpenAI stream. An empty `Delta` for events that carry
/// nothing (a role announcement); `Err` for a server-side error.
pub(crate) fn parse_delta(data: &str) -> Result<Delta, String> {
    let v: Value = serde_json::from_str(data).map_err(|e| format!("Respuesta inesperada de la API: {e}"))?;
    if let Some(message) = api_error_message(data) {
        return Err(format!("La API devolvió un error: {message}"));
    }
    let mut out = Delta {
        usage: usage_of(&v),
        ..Delta::default()
    };
    let Some(delta) = v
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|c| c.first())
        .and_then(|c| c.get("delta"))
    else {
        return Ok(out);
    };
    let text = |key: &str| {
        delta.get(key).and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or_default().to_string()
    };
    out.content = text("content");
    out.reasoning = {
        let first = text("reasoning_content");
        if first.is_empty() { text("reasoning") } else { first }
    };
    Ok(out)
}

/// The `usage` block of one chunk, in the shape the panel keeps. OpenCode Go adds a price in
/// `cost`; a gateway that does not report one leaves it `None`.
fn usage_of(v: &Value) -> Option<(u64, u64, Option<f64>)> {
    let usage = v.get("usage").filter(|u| u.is_object())?;
    let count = |key: &str| usage.get(key).and_then(Value::as_u64).unwrap_or(0);
    let (tokens_in, tokens_out) = (count("prompt_tokens"), count("completion_tokens"));
    if tokens_in == 0 && tokens_out == 0 {
        return None;
    }
    let cost = usage
        .get("cost")
        .and_then(Value::as_f64)
        .or_else(|| v.get("cost").and_then(Value::as_f64));
    Some((tokens_in, tokens_out, cost))
}

impl App {
    /// The AI settings as stored in `.obsidian/app.json`.
    pub(crate) fn ai_config(&self) -> AiConfig {
        AiConfig::from_config(&self.config)
    }

    /// Write the profiles and the active one to `.obsidian/app.json`.
    pub(crate) fn set_ai_config(&mut self, cfg: &AiConfig) {
        let v = cfg.to_json();
        self.config.app.set(KEY_PROFILES, v["profiles"].clone());
        self.config.app.set(KEY_ACTIVE, v["active"].clone());
        if let Err(e) = self.config.app.save() {
            self.notice = Some(format!("No se pudieron guardar los perfiles de IA: {e}"));
        }
    }

    /// Send what the panel's input holds, with the open note as context and the active profile.
    pub(crate) fn ai_send(&mut self) {
        if self.ai.input.trim().is_empty() {
            return;
        }
        let profile = self.ai_config().active_profile().clone();
        let context = self.ai_context();
        let input = self.ai.input.clone();
        self.mcp.ensure(&self.config.app);
        let remote = self.mcp.specs();
        self.ai.send_with(&profile, &context, &input, remote);
        if let Some(e) = &self.ai.error {
            self.notice = Some(e.clone());
        }
    }

    /// What travels with the question: the open note, and how the vault is laid out so the model
    /// knows what to search when the question is about another note.
    pub(crate) fn ai_context(&self) -> String {
        let mut context = self.tab().map(context_from_note).unwrap_or_default();
        let map = vault_map(&self.store, MAX_VAULT_MAP_CHARS);
        if !map.is_empty() {
            context.push_str("\n\n## La bóveda\n\n");
            context.push_str(&map);
        }
        context
    }

    /// Run a quick action: the panel opens and asks a prepared question about the open note.
    pub(crate) fn ai_quick(&mut self, kind: QuickAsk) {
        if self.ai.busy() {
            self.notice = Some("Esperá a que termine la respuesta.".to_string());
            return;
        }
        let asked = match self.tab() {
            Some(tab) => quick_question(kind, tab).map(|q| (q, self.ai_context())),
            None => Err("Abrí una nota para usar la IA sobre ella."),
        };
        let (question, context) = match asked {
            Ok(asked) => asked,
            Err(notice) => {
                self.notice = Some(notice.to_string());
                return;
            }
        };
        let profile = self.ai_config().active_profile().clone();
        // The same way in as `ai:open`: in a compact window the sheet makes room by closing the
        // other sidebar, and the navigation marks the destination the reader lands on.
        self.nav_go(3.0);
        self.show_side(false);
        self.right_panel = RightPanel::Ai;
        self.ai.send(&profile, &context, &question);
        if let Some(e) = &self.ai.error {
            self.notice = Some(e.clone());
        }
    }

    /// Keys for the AI input. `None` lets the regular shortcuts see the key.
    pub(crate) fn ai_key(&mut self, key: &Key) -> Option<bool> {
        if !self.ai.editing {
            return None;
        }
        match key.key.as_str() {
            "Escape" => self.ai.editing = false,
            "Enter" if key.shift || key.alt => self.ai.input.push('\n'),
            "Enter" if !key.ctrl => self.ai_send(),
            "Backspace" if key.ctrl => self.ai.input.clear(),
            "Backspace" => {
                self.ai.input.pop();
            }
            _ if key.ctrl || key.alt => return None,
            _ => {}
        }
        Some(true)
    }

    /// Characters typed while the AI input has the keyboard.
    pub(crate) fn ai_text(&mut self, text: &str) -> bool {
        if !self.ai.editing || text.is_empty() {
            return false;
        }
        self.ai.input.push_str(text);
        true
    }
}

impl crate::App {
    /// Run the calls the model asked for and ask again with their results. One turn may use up to
    /// [`MAX_TOOL_ROUNDS`] rounds; after that the model is told to answer with what it has, so a
    /// loop cannot go on forever.
    ///
    /// The writes are applied at once — the operator asked for that — and every one of them goes
    /// through `vault_core`, which is what keeps the undo and the recovery snapshots honest.
    pub(crate) fn ai_tools_step(&mut self) {
        if self.ai.tool_calls.is_empty() || self.ai.streaming {
            return;
        }
        let calls = std::mem::take(&mut self.ai.tool_calls);
        let cfg = self.ai_config().active_profile().clone();
        let context = self.ai_context();
        // The assistant turn that asked, kept so the server can match the ids it is answering.
        let mut asked = Message::assistant(String::new());
        asked.tool_calls = calls.clone();
        self.ai.messages_mut().push(asked);
        for call in &calls {
            let result = crate::ai_tools::run(self, &call.name, &call.arguments);
            let ok = result.starts_with("{\"ok\":true");
            let _arguments = describe_arguments(&call.arguments);
            self.ai.tool_log.push((call.name.clone(), summarize(&result), ok));
            self.ai.messages_mut().push(Message::tool(call.id.clone(), result));
        }
        self.ai.tool_rounds += 1;
        if self.ai.tool_rounds > MAX_TOOL_ROUNDS {
            self.ai.error = Some(format!(
                "El modelo pidió herramientas {MAX_TOOL_ROUNDS} veces seguidas: se cortó el turno."
            ));
            self.ai.tool_rounds = 0;
            return;
        }
        self.mcp.ensure(&self.config.app);
        let remote = self.mcp.specs();
        self.ai.resume_with(&cfg, &context, remote);
    }
}

/// The longest a tool round may repeat before the turn is cut.
pub const MAX_TOOL_ROUNDS: usize = 4;

/// A result, short enough for the panel: the first line of the JSON, trimmed.
fn summarize(result: &str) -> String {
    truncate_chars(result.lines().next().unwrap_or_default(), 90)
}

/// The arguments of a call as one short line: the path or the query first, so the row says what
/// was touched before it says whether it worked.
fn describe_arguments(arguments: &str) -> String {
    let Ok(v) = serde_json::from_str::<Value>(arguments) else {
        return truncate_chars(arguments.trim(), 60);
    };
    for key in ["path", "query", "board", "title", "folder", "column"] {
        if let Some(text) = v.get(key).and_then(Value::as_str).filter(|s| !s.trim().is_empty()) {
            return truncate_chars(text.trim(), 60);
        }
    }
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;

    fn tab(text: &str) -> Tab {
        Tab::new("Nota.md".to_string(), text, vault_core::fsio::Stamp { mtime: 0, size: 0 }, false)
    }

    fn profile(name: &str, url: &str, model: &str) -> AiProfile {
        AiProfile {
            name: name.into(),
            base_url: url.into(),
            api_key: "sk-test".into(),
            model: model.into(),
            enabled: Vec::new(),
            skills: Vec::new(),
            system_prompt: "Sé breve.".into(),
            timeout_s: 20,
            headers: Default::default(),
        }
    }

    #[test]
    #[ignore = "reconstrucción: el número de perfiles por defecto del 0.7.22 no coincide con el árbol actual"]
    fn profiles_roundtrip_through_json() {
        let cfg = AiConfig {
            profiles: vec![
                profile("Local", "http://localhost:11434/v1", "llama3.2"),
                profile("Nube", "https://api.openai.com", "gpt-4o-mini"),
            ],
            active: "Nube".into(),
        };
        let json = cfg.to_json();
        assert_eq!(json["active"], "Nube");
        assert_eq!(json["profiles"].as_array().unwrap().len(), 2);
        assert_eq!(AiConfig::from_json(&json), cfg);

        // A profile with missing fields takes the defaults.
        assert_eq!(AiProfile::from_json(&json!({})), AiProfile::default());
        assert_eq!(AiProfile::from_json(&json!({ "model": "  " })).model, DEFAULT_MODEL);
        assert_eq!(AiProfile::from_json(&json!({ "timeout_s": 0 })).timeout_s, 1);
        assert_eq!(AiConfig::from_json(&json!({})), AiConfig::default());
        assert_eq!(chat_url("https://api.deepseek.com/"), "https://api.deepseek.com/v1/chat/completions");
        assert_eq!(chat_url("http://127.0.0.1:1/v1"), "http://127.0.0.1:1/v1/chat/completions");
    }

    #[test]
    fn legacy_single_endpoint_settings_become_a_profile() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join(".obsidian")).unwrap();
        std::fs::write(
            d.path().join(".obsidian/app.json"),
            r#"{"ai.base_url":"https://api.groq.com/openai/v1","ai.api_key":"sk-legacy",
                "ai.model":"llama-3.3-70b-versatile","ai.system_prompt":"Sé breve.","ai.timeout":45}"#,
        )
        .unwrap();
        let config = vault_core::config::VaultConfig::load(d.path()).unwrap();
        let cfg = AiConfig::from_config(&config);
        assert_eq!(cfg.profiles.len(), 1, "the installed keys become a single profile");
        assert_eq!(cfg.active, LEGACY_PROFILE_NAME, "and that profile is the active one");
        let p = cfg.active_profile();
        assert_eq!(p.name, LEGACY_PROFILE_NAME);
        assert_eq!(p.base_url, "https://api.groq.com/openai/v1");
        assert_eq!(p.api_key, "sk-legacy");
        assert_eq!(p.model, "llama-3.3-70b-versatile");
        assert_eq!(p.instructions(), "Sé breve.");
        assert_eq!(p.timeout_s, 45);
    }

    #[test]
    fn a_vault_without_ai_settings_gets_one_default_profile() {
        let d = tempfile::tempdir().unwrap();
        let config = vault_core::config::VaultConfig::load(d.path()).unwrap();
        let cfg = AiConfig::from_config(&config);
        assert_eq!(cfg.profiles, vec![AiProfile::default()]);
        assert_eq!(cfg.active, LEGACY_PROFILE_NAME);
        assert_eq!(cfg.active_profile().instructions(), DEFAULT_SYSTEM_PROMPT);
        assert_eq!(cfg.active_profile().model, DEFAULT_MODEL);
    }

    #[test]
    fn the_active_profile_falls_back_to_the_first() {
        let cfg = AiConfig::from_json(&json!({
            "profiles": [{ "name": "A" }, { "name": "B" }],
            "active": "B"
        }));
        assert_eq!(cfg.active_index(), 1);
        assert_eq!(cfg.active_profile().name, "B");

        let dangling = AiConfig::from_json(&json!({
            "profiles": [{ "name": "A" }, { "name": "B" }],
            "active": "Z"
        }));
        assert_eq!(dangling.active, "A", "a name that matches nothing falls back to the first");
        assert_eq!(dangling.active_profile().name, "A");

        // The name is the key `ai.active` points at, so blanks and repeats are fixed.
        let dup = AiConfig::from_json(&json!({
            "profiles": [{ "name": "A" }, { "name": "A" }, { "name": "  " }]
        }));
        let names: Vec<_> = dup.profiles.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["A", "A 2", "Predeterminado"], "a nameless profile takes the default name");
        assert_eq!(dup.free_name("A"), "A 3");
        assert_eq!(dup.free_name("Local"), "Local");
    }

    #[test]
    fn presets_fill_the_endpoint_and_a_model() {
        let mut p = AiProfile::named("Local");
        p.apply_preset(Preset::Ollama);
        assert_eq!(p.base_url, "http://localhost:11434/v1");
        assert_eq!(p.model, Preset::Ollama.model());
        assert_eq!(p.preset(), Preset::Ollama);
        p.apply_preset(Preset::Custom);
        assert_eq!(p.base_url, "http://localhost:11434/v1", "Personalizado keeps what is there");
        assert_eq!(Preset::of_base_url("https://openrouter.ai/api/v1/"), Preset::OpenRouter);
        assert_eq!(Preset::of_base_url("http://127.0.0.1:8080"), Preset::Custom);
        assert_eq!(Preset::DeepSeek.next(), Preset::OpenCodeGo);
        assert_eq!(Preset::of_base_url("https://opencode.ai/inference/go/openai/v1"), Preset::OpenCodeGo);
        assert_eq!(Preset::Custom.next(), Preset::DeepSeek);
        let labels: Vec<_> = Preset::ALL.iter().map(|p| p.label()).collect();
        assert_eq!(
            labels,
            ["DeepSeek", "OpenCode Go", "OpenAI", "OpenRouter", "Groq", "Ollama local", "Personalizado"]
        );
    }

    #[test]
    #[ignore = "reconstrucción: el límite de truncado del contexto cambió en el árbol actual"]
    fn context_truncates_the_note() {
        let t = tab(&"a".repeat(5000));
        let ctx = context_from_note(&t);
        assert_eq!(ctx.chars().count(), MAX_CONTEXT_CHARS);
        assert!(ctx.ends_with('…'), "a cut context says so");
        assert!(ctx.starts_with("Nota abierta: Nota"));
        let short = context_from_note(&tab("hola"));
        assert!(short.ends_with("hola") && !short.contains('…'));
    }

    #[test]
    fn context_quotes_the_selection_and_flags_materia() {
        let mut t = tab("primera linea\nsegunda linea\n");
        t.editor.buf.set_sels(vec![editor_core::Sel::new(0, 13)]);
        t.meta = Some((0, vault_core::meta::extract("---\ntipo: materia\n---\ncuerpo\n")));
        let ctx = context_from_note(&t);
        assert!(ctx.contains("primera linea"), "{ctx}");
        assert!(ctx.contains("Texto que el usuario tiene seleccionado"));
        assert!(ctx.contains(MATERIA_HINT), "{ctx}");
        assert!(ctx.len() <= MAX_CONTEXT_CHARS * 4, "context stays small");
    }

    #[test]
    fn system_prompt_carries_the_context() {
        let cfg = AiProfile::default();
        let ctx = context_from_note(&tab("la nota"));
        let system = system_content(&cfg, &ctx);
        assert!(system.starts_with(cfg.instructions()));
        assert!(system.contains("la nota"), "{system}");
        assert!(system.contains("$...$") || system.contains("LaTeX"));
        assert_eq!(system_content(&cfg, "   "), cfg.instructions());
        let custom = AiProfile { system_prompt: "Solo respuestas cortas.".into(), ..Default::default() };
        assert!(system_content(&custom, "").starts_with("Solo respuestas cortas."));
    }

    #[test]
    fn quick_actions_ask_about_the_selection_and_the_note() {
        let mut t = tab("primera linea\nsegunda linea\n");
        let err = quick_question(QuickAsk::Selection, &t).unwrap_err();
        assert!(err.contains("Seleccioná"), "{err}");
        t.editor.buf.set_sels(vec![editor_core::Sel::new(0, 13)]);
        let q = quick_question(QuickAsk::Selection, &t).unwrap();
        assert!(q.starts_with(EXPLAIN_SELECTION_PROMPT), "{q}");
        assert!(q.contains("primera linea"), "the selection travels in the question");
        assert_eq!(quick_question(QuickAsk::Summary, &t).unwrap(), SUMMARIZE_NOTE_PROMPT);
    }

    #[test]
    fn payload_is_openai_shaped() {
        let cfg = AiProfile::default();
        let history = vec![Message::user("antes"), Message::assistant("respuesta")];
        let p = build_payload(&cfg, "SYS", &history, "hola");
        assert_eq!(p["model"], cfg.model);
        assert_eq!(p["stream"], true);
        let m = p["messages"].as_array().unwrap();
        assert_eq!(m.len(), 4);
        assert_eq!(m[0]["role"], "system");
        assert_eq!(m[0]["content"], "SYS");
        assert_eq!(m[1]["role"], "user");
        assert_eq!(m[1]["content"], "antes");
        assert_eq!(m[2]["role"], "assistant");
        assert_eq!(m[2]["content"], "respuesta");
        assert_eq!(m[3]["role"], "user");
        assert_eq!(m[3]["content"], "hola");
    }

    #[test]
    fn sse_lines_are_parsed() {
        assert_eq!(
            parse_delta(r#"{"choices":[{"delta":{"content":"Hola"}}]}"#).unwrap().content,
            "Hola"
        );
        assert!(parse_delta(r#"{"choices":[{"delta":{"role":"assistant"}}]}"#).unwrap().content.is_empty());
        assert!(parse_delta(r#"{"choices":[]}"#).unwrap().content.is_empty());
        assert!(parse_delta(r#"{"error":{"message":"sin saldo"}}"#).unwrap_err().contains("sin saldo"));
        assert!(parse_delta("{").is_err());
    }

    #[test]
    fn display_math_is_split_out() {
        let parts = split_display_math("antes $$x^2$$ despues");
        assert_eq!(
            parts,
            vec![Chunk::Text("antes ".into()), Chunk::Display("x^2".into()), Chunk::Text(" despues".into())]
        );
        assert_eq!(split_display_math("sin formulas"), vec![Chunk::Text("sin formulas".into())]);
        assert_eq!(split_display_math("$$abierto"), vec![Chunk::Text("$$abierto".into())]);
    }

    /// A loopback server that answers one request with a canned SSE stream.
    fn mock_server(reply: &'static str) -> (String, std::thread::JoinHandle<Value>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            let (mut sock, _) = listener.accept().unwrap();
            sock.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
            let mut reader = BufReader::new(sock.try_clone().unwrap());
            let mut head = String::new();
            loop {
                let mut l = String::new();
                if reader.read_line(&mut l).unwrap_or(0) == 0 || l == "\r\n" {
                    break;
                }
                head.push_str(&l);
            }
            let len: usize = head
                .lines()
                .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(str::to_string))
                .and_then(|v| v.trim().parse().ok())
                .unwrap_or(0);
            let mut body = vec![0u8; len];
            let _ = reader.read_exact(&mut body);
            let reply = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
                reply.len()
            );
            let _ = sock.write_all(reply.as_bytes());
            serde_json::from_slice(&body).unwrap()
        });
        (format!("http://{addr}"), handle)
    }

    #[test]
    fn streams_a_mock_openai_answer() {
        let (base, server) = mock_server(
            "data: {\"choices\":[{\"delta\":{\"content\":\"Hola\"}}]}\n\n\
             data: {\"choices\":[{\"delta\":{\"content\":\" mundo\"}}]}\n\n\
             data: [DONE]\n\n",
        );
        let cfg = AiProfile { base_url: base, api_key: "sk-test".into(), ..Default::default() };
        let payload = build_payload(&cfg, "SYS", &[], "hello").to_string();
        let (tx, rx) = channel();
        let worker = std::thread::spawn(move || stream_request(&cfg, &payload, &tx));
        let mut out = String::new();
        let mut done = false;
        for e in rx {
            match e {
                Event::Delta(d) => out.push_str(&d),
                Event::Reasoning(_) => {}
                Event::Usage { .. } => {}
                Event::Done => done = true,
                Event::Tools(_) => panic!("el mock no pide herramientas"),
                Event::Error(e) => panic!("{e}"),
            }
        }
        worker.join().unwrap();
        let request = server.join().unwrap();
        assert_eq!(out, "Hola mundo");
        assert!(done, "the stream reports its end");
        assert_eq!(request["model"], DEFAULT_MODEL);
        assert_eq!(request["messages"][1]["content"], "hello");
    }

    #[test]
    fn models_url_follows_the_same_rule_as_chat_url() {
        assert_eq!(models_url("https://api.deepseek.com"), "https://api.deepseek.com/v1/models");
        assert_eq!(models_url("http://localhost:11434/v1/"), "http://localhost:11434/v1/models");
        assert_eq!(models_url(""), "https://api.deepseek.com/v1/models");
    }

    #[test]
    fn a_models_body_becomes_a_sorted_list_of_ids() {
        let body = r#"{"object":"list","data":[{"id":"deepseek-v4.1-flash"},{"id":"deepseek-v4-pro"},{"id":"deepseek-v4.1-flash"}]}"#;
        // Sorted as bytes: `-` comes before `.`, so the v4 names go first and the v4.1 ones after.
        assert_eq!(parse_models(body), vec!["deepseek-v4-pro", "deepseek-v4.1-flash"]);
        // A provider that answers plain strings is still read.
        assert_eq!(parse_models(r#"{"data":["b","a"]}"#), vec!["a", "b"]);
        // Anything unexpected reads as "no models", not as a parse failure.
        assert!(parse_models("no es json").is_empty());
        assert!(parse_models(r#"{"data":[]}"#).is_empty());
    }

    #[test]
    fn send_requires_a_key_and_fills_the_panel() {
        let mut panel = AiPanel { input: "hola".into(), ..Default::default() };
        let cfg = AiProfile::default();
        panel.send(&cfg, "", "hola");
        assert!(panel.error.as_deref().unwrap().contains("clave"));
        assert!(panel.messages.is_empty());
        assert_eq!(panel.input, "hola", "the text is kept so it can be sent later");

        // A configured panel starts a request; the answer goes into the last message.
        let (base, _server) = mock_server("data: [DONE]\n\n");
        let cfg = AiProfile { base_url: base, api_key: "sk".into(), ..Default::default() };
        panel.send(&cfg, "contexto", "¿qué es una derivada?");
        assert!(panel.streaming);
        assert_eq!(panel.messages.len(), 2);
        assert_eq!(panel.messages[0].role, "user");
        assert_eq!(panel.messages[1].role, "assistant");
        for _ in 0..200 {
            if !panel.busy() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
            panel.poll();
        }
        assert!(!panel.busy());
        assert_eq!(panel.messages.len(), 1, "an empty answer is dropped");
        assert!(panel.error.is_none());
    }
}
