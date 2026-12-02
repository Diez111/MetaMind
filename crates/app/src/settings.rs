//! Settings window: appearance, editor, AI, plugins and advanced options, with a search across
//! all of them. Every control writes the same `.obsidian/*.json` key the vault format uses (other
//! keys are left as they are) and takes effect at once.

use crate::ai::{AiConfig, AiProfile};
use crate::icons;
use crate::plugins::PluginInfo;
use crate::shell::{default_keymap, load_theme, App, Key, COMMANDS};
use metamind_ui::{Dom, El, NodeId};
use serde_json::{json, Value};
use vault_core::config::JsonFile;
use vault_core::fsio::TrashMode;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Section {
    Appearance,
    Editor,
    Calendar,
    Pen,
    Ai,
    Plugins,
    Advanced,
}

/// The settings categories, in the order they appear: (section, slug in commands, name, one-line
/// description, icon).
const SECTIONS: [(Section, &str, &str, &str, &str); 7] = [
    (
        Section::Appearance,
        "appearance",
        "Apariencia",
        "Temas, tipografía, color de acento y fragmentos CSS.",
        "sun",
    ),
    (
        Section::Editor,
        "editor",
        "Editor",
        "Escritura, sangría, propiedades y corrección ortográfica.",
        "edit",
    ),
    (
        Section::Calendar,
        "calendar",
        "Calendario",
        "Suscripción iCal de Google y archivos .ics de la bóveda.",
        "calendar",
    ),
    (Section::Pen, "pen", "Lápiz", "Tableta de dibujo: presión del lápiz, goma y diagnóstico.", "edit"),
    (Section::Ai, "ai", "IA", "Perfiles de proveedores, modelos y claves del copiloto.", "sparkles"),
    (
        Section::Plugins,
        "plugins",
        "Plugins",
        "Funciones integradas que puedes activar y configurar.",
        "layout-dashboard",
    ),
    (
        Section::Advanced,
        "advanced",
        "Avanzado",
        "Bóveda, archivos y enlaces, atajos de teclado, rendimiento y actualizaciones.",
        "settings",
    ),
];

fn section_for_slug(slug: &str) -> Option<Section> {
    Some(match slug {
        "appearance" => Section::Appearance,
        "editor" => Section::Editor,
        "calendar" => Section::Calendar,
        "pen" | "lapiz" | "tablet" => Section::Pen,
        "ai" => Section::Ai,
        "plugins" | "core-plugins" => Section::Plugins,
        // The old tabs fold into Avanzado; keeping their slugs means old links still work.
        "advanced" | "general" | "files" | "interface" | "hotkeys" => Section::Advanced,
        _ => return None,
    })
}

fn section_meta(
    section: Section,
) -> &'static (Section, &'static str, &'static str, &'static str, &'static str) {
    SECTIONS.iter().find(|s| s.0 == section).unwrap_or(&SECTIONS[0])
}

/// Core plugins this app honors: (id in `core-plugins.json`, name, description, the commands
/// that are blocked and hidden while it is off).
pub(crate) const CORE_PLUGINS: &[(&str, &str, &str, &[&str])] = &[
    (
        "backlink",
        "Retroenlaces",
        "Muestra en la barra lateral derecha los enlaces a la nota activa.",
        &["backlinks:open"],
    ),
    ("bookmarks", "Marcadores", "Ten notas y búsquedas a mano.", &["bookmarks:open"]),
    (
        "calendar",
        "Calendario",
        "Muestra los eventos del mes en la barra lateral, desde una dirección iCal y los .ics de la bóveda.",
        &["calendar:open", "calendar:refresh"],
    ),
    ("canvas", "Canvas", "Coloca notas y tarjetas en un tablero.", &["canvas:new"]),
    ("bases", "Bases", "Muestra notas como tablas y tarjetas a partir de sus propiedades.", &["bases:new"]),
    (
        "command-palette",
        "Paleta de comandos",
        "Ejecuta cualquier comando por su nombre.",
        &["command-palette:open"],
    ),
    (
        "daily-notes",
        "Notas diarias",
        "Abre una nota para hoy.",
        &["daily-notes", "daily-notes:goto-prev", "daily-notes:goto-next"],
    ),
    (
        "file-explorer",
        "Archivos",
        "Lista los archivos de la bóveda en la barra lateral izquierda.",
        &["file-explorer:open"],
    ),
    (
        "graph",
        "Vista de gráfico",
        "Muestra los enlaces entre notas como un gráfico.",
        &["graph:open", "graph:open-local"],
    ),
    (
        "outgoing-link",
        "Enlaces salientes",
        "Muestra los enlaces de la nota activa.",
        &["outgoing-links:open"],
    ),
    ("outline", "Esquema", "Muestra los encabezados de la nota activa.", &["outline:open"]),
    ("switcher", "Selector rápido", "Salta a una nota por su nombre.", &["switcher:open"]),
    ("global-search", "Buscar", "Busca en la bóveda con operadores de consulta.", &["global-search:open"]),
    (
        "workspaces",
        "Espacios de trabajo",
        "Guarda y carga disposiciones de pestañas y paneles.",
        &["workspaces:save", "workspaces:load", "workspaces:delete"],
    ),
    (
        "tag-pane",
        "Vista de etiquetas",
        "Lista las etiquetas de la bóveda con sus recuentos.",
        &["tag-pane:open"],
    ),
    (
        "ai",
        "Copiloto de IA",
        "Pregunta a un modelo compatible con OpenAI sobre la nota abierta.",
        &["ai:open"],
    ),
    (
        "templates",
        "Plantillas",
        "Inserta una plantilla, la fecha o la hora.",
        &["templates:insert-template", "templates:insert-current-date", "templates:insert-current-time"],
    ),
];

pub struct SettingsUi {
    pub section: Section,
    /// The text field being edited, with its caret and selection. Plugin settings use
    /// `@<plugin id>:<key>` as the key.
    pub edit: Option<FieldEdit>,
    /// The command whose hotkey is waiting for a key press.
    pub capture: Option<String>,
    pub filter: String,
    /// The settings search; while it has text, matching settings from every section are shown.
    pub search: String,
    pub themes: Vec<String>,
    pub snippets: Vec<String>,
    /// The built-in plugin whose settings page is open, if any.
    pub plugin: Option<&'static str>,
    /// Keyboard focus ring on the category list: index into `SECTIONS`.
    pub nav: Option<usize>,
    /// The profile whose form Ajustes → IA shows; `None` means the active one.
    pub ai_edit: Option<usize>,
    /// In a phone-sized panel, whether the page is in front (the list of categories behind it).
    pub page: bool,
    /// The open dropdown: which control it belongs to, its options and the highlighted one.
    pub menu: Option<SettingsMenu>,
}

/// A dropdown that is open: the control it belongs to, the options it offers (`value`, `label`)
/// and the row the keyboard is on.
#[derive(Clone, Debug)]
pub struct SettingsMenu {
    pub key: String,
    pub options: Vec<(String, String)>,
    pub at: usize,
    /// The value in force when the list opened: it wears the mark, wherever the keyboard goes.
    pub current: String,
}

/// A settings field with the keyboard: the text, the caret and the selection anchor, all as
/// character indices so a multi-byte character is one step and never splits in half.
#[derive(Clone, Debug)]
pub struct FieldEdit {
    pub key: String,
    pub buf: String,
    /// Caret position, in characters.
    pub caret: usize,
    /// Where a selection started; `None` while it is collapsed.
    pub anchor: Option<usize>,
}

impl FieldEdit {
    /// Editing `key` from the text it opens with, caret at the end.
    pub fn new(key: impl Into<String>, buf: impl Into<String>) -> FieldEdit {
        let buf = buf.into();
        FieldEdit { key: key.into(), caret: buf.chars().count(), buf, anchor: None }
    }

    fn chars(&self) -> Vec<char> {
        self.buf.chars().collect()
    }

    /// The selected range, low to high, or `None` while the caret is collapsed.
    pub fn selection(&self) -> Option<(usize, usize)> {
        let anchor = self.anchor?;
        (anchor != self.caret).then(|| (anchor.min(self.caret), anchor.max(self.caret)))
    }

    /// Writes `text` over the selection, or at the caret, and leaves the caret after it.
    pub fn insert(&mut self, text: &str) {
        let mut chars = self.chars();
        let (start, end) = self.selection().unwrap_or((self.caret, self.caret));
        let start = start.min(chars.len());
        let end = end.min(chars.len());
        chars.splice(start..end.max(start), text.chars());
        self.caret = start + text.chars().count();
        self.anchor = None;
        self.buf = chars.into_iter().collect();
    }

    /// Removes the selection, or the character before the caret.
    pub fn backspace(&mut self) {
        let mut chars = self.chars();
        if let Some((start, end)) = self.selection() {
            let start = start.min(chars.len());
            chars.drain(start..end.min(chars.len()));
            self.caret = start;
        } else if self.caret > 0 {
            let at = (self.caret - 1).min(chars.len().saturating_sub(1));
            chars.remove(at);
            self.caret = at;
        }
        self.anchor = None;
        self.buf = chars.into_iter().collect();
    }

    /// Removes the selection, or the character under the caret.
    pub fn delete(&mut self) {
        let mut chars = self.chars();
        if let Some((start, end)) = self.selection() {
            let start = start.min(chars.len());
            chars.drain(start..end.min(chars.len()));
            self.caret = start;
        } else if self.caret < chars.len() {
            chars.remove(self.caret);
        }
        self.anchor = None;
        self.buf = chars.into_iter().collect();
    }

    /// Removes everything and leaves the caret at the start.
    pub fn clear(&mut self) {
        self.buf.clear();
        self.caret = 0;
        self.anchor = None;
    }

    /// Moves the caret. `extend` is Shift: it drags the selection instead of dropping it.
    pub fn move_caret(&mut self, to: usize, extend: bool) {
        let len = self.buf.chars().count();
        let to = to.min(len);
        if extend {
            if self.anchor.is_none() {
                self.anchor = Some(self.caret);
            }
        } else {
            self.anchor = None;
        }
        self.caret = to;
    }

    /// The visible window of the field: an ellipsis on the side that is out of view and a caret
    /// bar where the caret is. `max` is how many characters fit.
    pub fn view(&self, max: usize) -> String {
        let chars = self.chars();
        let len = chars.len();
        let caret = self.caret.min(len);
        // The caret sits before the character it points at, so the window leaves it room.
        let start = (caret + 1).saturating_sub(max);
        let end = (start + max).min(len);
        let mut out = String::new();
        if start > 0 {
            out.push('\u{2026}');
        }
        for (i, c) in chars.iter().enumerate().take(end).skip(start) {
            if i == caret {
                out.push('\u{258f}');
            }
            out.push(*c);
        }
        if caret >= end {
            out.push('\u{258f}');
        }
        if end < len {
            out.push('\u{2026}');
        }
        out
    }
}

impl SettingsUi {
    fn new(app: &App) -> SettingsUi {
        let mut s = SettingsUi {
            section: Section::Appearance,
            edit: None,
            capture: None,
            filter: String::new(),
            search: String::new(),
            themes: Vec::new(),
            snippets: Vec::new(),
            plugin: None,
            nav: None,
            ai_edit: None,
            page: false,
            menu: None,
        };
        s.scan(app);
        s
    }

    fn scan(&mut self, app: &App) {
        let list = |sub: &str| -> Vec<std::path::PathBuf> {
            let mut v: Vec<_> = std::fs::read_dir(app.config.dir.join(sub))
                .map(|d| d.flatten().map(|e| e.path()).collect())
                .unwrap_or_default();
            v.sort();
            v
        };
        self.themes = list("themes")
            .into_iter()
            .filter(|p| p.join("theme.css").is_file())
            .filter_map(|p| Some(p.file_name()?.to_str()?.to_string()))
            .collect();
        self.snippets = list("snippets")
            .into_iter()
            .filter(|p| p.extension().is_some_and(|e| e == "css"))
            .filter_map(|p| Some(p.file_stem()?.to_str()?.to_string()))
            .collect();
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum File {
    App,
    Appearance,
}

enum Control {
    Toggle(bool),
    Choice(&'static str, &'static [(&'static str, &'static str)]),
    Text,
    Number(f64, f64, f64),
}

struct Item {
    section: Section,
    file: File,
    key: &'static str,
    name: &'static str,
    desc: &'static str,
    control: Control,
}

use Control::{Choice, Number, Text, Toggle};
use Section::{Advanced, Appearance, Editor};

const ITEMS: &[Item] = &[
    Item {
        section: Section::Calendar,
        file: File::App,
        key: "cal.refresh_on_open",
        name: "Refrescar al abrir la vista",
        desc: "Consulta la dirección cuando el panel Calendario aparece. Con ETag, si nada cambió no se vuelve a bajar.",
        control: Toggle(true),
    },
    Item {
        section: Appearance,
        file: File::Appearance,
        key: "theme",
        name: "Esquema de color base",
        desc: "Base clara u oscura para toda la interfaz. Los swatches la previsualizan.",
        control: Choice(
            "obsidian",
            &[("obsidian", "Oscuro"), ("moonstone", "Claro"), ("system", "Adaptarse al sistema")],
        ),
    },
    Item {
        section: Appearance,
        file: File::Appearance,
        key: "baseFontSize",
        name: "Tamaño de fuente",
        desc: "Tamaño del texto de las notas, en píxeles.",
        control: Number(16.0, 10.0, 30.0),
    },
    Item {
        section: Appearance,
        file: File::Appearance,
        key: "textFontFamily",
        name: "Fuente del texto",
        desc: "Fuente de las notas, separada por comas; se usa la primera instalada.",
        control: Text,
    },
    Item {
        section: Appearance,
        file: File::Appearance,
        key: "accentColor",
        name: "Color de acento",
        desc: "Color de enlaces, etiquetas y resaltados, por ejemplo #8a5cf5. Vacío usa el predeterminado.",
        control: Text,
    },
    Item {
        section: Appearance,
        file: File::Appearance,
        key: "lineWidth",
        name: "Ancho de línea",
        desc: "Ancho máximo del texto cuando «Longitud de línea legible» está activado.",
        control: Number(800.0, 400.0, 2400.0),
    },
    Item {
        section: Appearance,
        file: File::Appearance,
        key: "showRibbon",
        name: "Mostrar barra de iconos",
        desc: "Muestra la columna de botones en el borde izquierdo de la ventana.",
        control: Toggle(true),
    },
    Item {
        section: Appearance,
        file: File::Appearance,
        key: "showViewHeader",
        name: "Mostrar barra de título de la pestaña",
        desc: "Muestra el título de la nota y los botones de vista sobre cada nota.",
        control: Toggle(true),
    },
    Item {
        section: Editor,
        file: File::App,
        key: "vimMode",
        name: "Atajos de teclado Vim",
        desc: "Usa teclas al estilo Vim en el editor.",
        control: Toggle(false),
    },
    Item {
        section: Editor,
        file: File::App,
        key: "readableLineLength",
        name: "Longitud de línea legible",
        desc: "Limita el ancho de las líneas en el editor.",
        control: Toggle(false),
    },
    Item {
        section: Editor,
        file: File::App,
        key: "spellcheck",
        name: "Corrección ortográfica",
        desc: "Subraya palabras mal escritas en inglés; clic derecho para ver sugerencias.",
        control: Toggle(false),
    },
    Item {
        section: Editor,
        file: File::App,
        key: "propertiesInDocument",
        name: "Propiedades en el documento",
        desc: "Muestra el front matter como tabla, como código fuente o no lo muestra.",
        control: Choice(
            "visible",
            &[("visible", "Visibles"), ("source", "Código fuente"), ("hidden", "Ocultas")],
        ),
    },
    Item {
        section: Editor,
        file: File::App,
        key: "useTab",
        name: "Sangrar con tabulaciones",
        desc: "Tab inserta un carácter de tabulación en lugar de espacios.",
        control: Toggle(true),
    },
    Item {
        section: Editor,
        file: File::App,
        key: "tabSize",
        name: "Tamaño de la sangría",
        desc: "Número de espacios que vale un nivel de sangría.",
        control: Number(4.0, 1.0, 16.0),
    },
    Item {
        section: Editor,
        file: File::App,
        key: "autoPairBrackets",
        name: "Cerrar paréntesis automáticamente",
        desc: "Al escribir ( [ { o una comilla también se inserta el cierre.",
        control: Toggle(true),
    },
    Item {
        section: Editor,
        file: File::App,
        key: "autoPairMarkdown",
        name: "Cerrar sintaxis Markdown automáticamente",
        desc: "Al escribir * _ ` o ~ también se inserta el marcador de cierre.",
        control: Toggle(true),
    },
    Item {
        section: Editor,
        file: File::App,
        key: "smartIndentList",
        name: "Listas inteligentes",
        desc: "Intro continúa un elemento de lista y Backspace elimina uno vacío.",
        control: Toggle(true),
    },
    Item {
        section: Advanced,
        file: File::App,
        key: "rememberExpandedFolders",
        name: "Archivos: recordar carpetas expandidas",
        desc: "Al abrir la bóveda, el explorador restaura las carpetas que dejaste abiertas. Apagado, arranca siempre con todas contraídas y no las guarda.",
        control: Toggle(true),
    },
    Item {
        section: Advanced,
        file: File::App,
        key: "newFileLocation",
        name: "Ubicación de las notas nuevas",
        desc: "Dónde guarda el archivo la orden «Crear nota».",
        control: Choice(
            "root",
            &[
                ("root", "Carpeta de la bóveda"),
                ("current", "La misma carpeta que el archivo actual"),
                ("folder", "En la carpeta indicada abajo"),
            ],
        ),
    },
    Item {
        section: Advanced,
        file: File::App,
        key: "newFileFolderPath",
        name: "Carpeta para notas nuevas",
        desc: "Se usa cuando la ubicación anterior es una carpeta concreta.",
        control: Text,
    },
    Item {
        section: Advanced,
        file: File::App,
        key: "newLinkFormat",
        name: "Formato de los enlaces nuevos",
        desc: "Cómo se escriben los enlaces al renombrar o mover un archivo.",
        control: Choice(
            "shortest",
            &[
                ("shortest", "Ruta más corta cuando sea posible"),
                ("relative", "Ruta relativa al archivo"),
                ("absolute", "Ruta absoluta en la bóveda"),
            ],
        ),
    },
    Item {
        section: Advanced,
        file: File::App,
        key: "trashOption",
        name: "Archivos eliminados",
        desc: "Qué pasa cuando eliminas una nota.",
        control: Choice(
            "local",
            &[
                ("system", "Mover a la papelera del sistema"),
                ("local", "Mover a la carpeta .trash de la bóveda"),
                ("none", "Eliminar permanentemente"),
            ],
        ),
    },
];

fn item(key: &str) -> Option<&'static Item> {
    ITEMS.iter().find(|i| i.key == key)
}

fn number_json(n: f64) -> Value {
    if n.fract() == 0.0 {
        json!(n as i64)
    } else {
        json!(n)
    }
}

/// Editor options from `app.json`.
pub fn editor_settings(config: &vault_core::config::VaultConfig) -> editor_core::Settings {
    let a = &config.app;
    editor_core::Settings {
        auto_pair_brackets: a.bool("autoPairBrackets", true),
        auto_pair_markdown: a.bool("autoPairMarkdown", true),
        smart_lists: a.bool("smartIndentList", true),
        tab_size: a.get("tabSize").and_then(Value::as_u64).map_or(4, |n| n.clamp(1, 16) as usize),
        use_tabs: a.bool("useTab", true),
    }
}

fn hotkey_json(k: &Key) -> Value {
    let mut mods = Vec::new();
    if k.ctrl {
        mods.push("Mod");
    }
    if k.alt {
        mods.push("Alt");
    }
    if k.shift {
        mods.push("Shift");
    }
    let key = if k.key.chars().count() == 1 { k.key.to_uppercase() } else { k.key.clone() };
    json!([{ "modifiers": mods, "key": key }])
}

impl App {
    /// Whether a core plugin is on. Plugins that `core-plugins.json` does not mention are on.
    pub(crate) fn core_on(&self, id: &str) -> bool {
        self.config.core_plugin_enabled(id).unwrap_or(true)
    }

    /// The core plugin that owns `command`, when that plugin is off.
    pub(crate) fn disabled_by(&self, command: &str) -> Option<&'static str> {
        CORE_PLUGINS.iter().find(|c| c.3.contains(&command) && !self.core_on(c.0)).map(|c| c.1)
    }

    fn setting_file(&self, f: File) -> &JsonFile {
        match f {
            File::App => &self.config.app,
            File::Appearance => &self.config.appearance,
        }
    }

    fn save_setting(&mut self, f: File, key: &str, v: Value) {
        let file = match f {
            File::App => &mut self.config.app,
            File::Appearance => &mut self.config.appearance,
        };
        file.set(key, v);
        let r = file.save();
        if let Err(e) = r {
            self.notice = Some(format!("No se pudo guardar {}: {e}", self.setting_file(f).path.display()));
        }
        self.setting_changed(key);
    }

    /// Make a changed setting take effect.
    pub(crate) fn setting_changed(&mut self, key: &str) {
        match key {
            "pen.pressure" => {
                self.pen.enabled = self.config.app.bool("pen.pressure", true);
            }
            "vimMode" => {
                let on = self.config.app.bool("vimMode", false);
                self.vim = on;
                for t in self.all_tabs_mut() {
                    t.vim = on.then(Default::default);
                }
            }
            "useTab" | "tabSize" | "autoPairBrackets" | "autoPairMarkdown" | "smartIndentList" => {
                let s = editor_settings(&self.config);
                for t in self.all_tabs_mut() {
                    t.editor.settings = s.clone();
                }
            }
            "newLinkFormat" => self.store.index.link_format = self.config.link_format(),
            "trashOption" => self.store.trash_mode = self.config.trash_option(),
            "theme" => self.dark = self.config.color_scheme().or(self.system_dark).unwrap_or(true),
            "cssTheme" | "baseFontSize" | "textFontFamily" | "accentColor" | "lineWidth"
            | "enabledCssSnippets" => self.theme = load_theme(&self.config),
            "propertiesInDocument" => self.prop_edit = None,
            "cal.ical_url" => self.calendar.forget(),
            _ => {}
        }
    }

    /// Settings-derived state for a note tab that was just opened.
    pub(crate) fn init_new_tab(&mut self) {
        let s = editor_settings(&self.config);
        let i = self.tabs.len().saturating_sub(1);
        if let Some(t) = self.tabs.get_mut(i) {
            t.editor.settings = s;
        }
        self.park_cursor_after_front(i);
    }

    pub(crate) fn config_changed(&mut self) {
        for k in ["vimMode", "useTab", "newLinkFormat", "trashOption", "propertiesInDocument"] {
            self.setting_changed(k);
        }
        self.setting_changed("theme");
    }

    /// Folder that `Create new note` uses.
    pub(crate) fn new_note_dir(&self) -> String {
        match self.config.app.str("newFileLocation") {
            Some("current") => {
                self.tab().map(|t| vault_core::path::parent(&t.path).to_string()).unwrap_or_default()
            }
            Some("folder") => {
                vault_core::path::normalize(self.config.app.str("newFileFolderPath").unwrap_or(""))
            }
            _ => String::new(),
        }
    }

    fn set_hotkey(&mut self, cmd: &str, key: Option<Key>) {
        let v = key.as_ref().map_or_else(|| json!([]), hotkey_json);
        self.config.hotkeys.set(cmd, v);
        self.after_hotkey_change();
        if let Some(k) = key {
            let seq = vec![k];
            let other = self.keymap.iter().find(|(s, c)| *s == seq && c != cmd).map(|(_, c)| c.clone());
            if let Some(name) = other.and_then(|c| COMMANDS.iter().find(|x| x.0 == c).map(|x| x.1)) {
                self.notice = Some(format!("Esta tecla también está asignada a \"{name}\""));
            }
        }
    }

    fn after_hotkey_change(&mut self) {
        if let Err(e) = self.config.hotkeys.save() {
            self.notice = Some(format!("No se pudo guardar hotkeys.json: {e}"));
        }
        self.keymap = default_keymap(&self.config);
    }

    fn commit_setting_edit(&mut self) {
        let Some(field) = self.settings.as_mut().and_then(|s| s.edit.take()) else { return };
        let key = field.key.clone();
        let text = field.buf.clone();
        if key == "hk-filter" || key == "search" {
            if let Some(s) = &mut self.settings {
                if key == "search" {
                    s.search = text;
                } else {
                    s.filter = text;
                }
            }
            return;
        }
        // Plugin settings keep their text under `@<plugin>:<key>`.
        if let Some((plugin, setting)) = key.strip_prefix('@').and_then(|r| r.split_once(':')) {
            self.set_plugin_setting(plugin, setting, json!(text.trim()));
            return;
        }
        if let Some((field, at)) = ai_field_key(&key) {
            self.commit_ai_field(field, at, &text);
            return;
        }
        if key == "cal.ical_url" {
            self.commit_cal_url(&text);
            return;
        }
        let Some(it) = item(&key) else { return };
        let v = match it.control {
            Number(_, lo, hi) => match text.trim().parse::<f64>() {
                Ok(n) if n.is_finite() => number_json(n.clamp(lo, hi)),
                _ => {
                    self.notice = Some(format!("\"{}\" no es un número", text.trim()));
                    return;
                }
            },
            _ if it.key == "accentColor" && !text.trim().is_empty() => {
                if theme_engine::parse_color(text.trim()).is_none() {
                    self.notice = Some(format!("\"{}\" no es un color", text.trim()));
                    return;
                }
                json!(text.trim())
            }
            // The value goes into a CSS declaration.
            _ if it.key == "textFontFamily" && text.contains([';', '{', '}']) => {
                self.notice = Some("Una lista de fuentes no puede contener ; { ni }".to_string());
                return;
            }
            _ => json!(text.trim()),
        };
        self.save_setting(it.file, it.key, v);
    }

    pub(crate) fn run_settings(&mut self, command: &str) -> bool {
        if command == "app:open-settings" {
            if self.settings.is_some() {
                self.settings = None;
            } else {
                self.prompt = None;
                self.prop_edit = None;
                // The editor's suggestion popover is drawn after the window's overlays, so it
                // would sit on top of the settings scrim: nothing of the editor stays on.
                self.suggest = None;
                self.settings = Some(SettingsUi::new(self));
                self.scrolls.remove("settings-content");
                // The bottom navigation of a compact window follows the destination.
                self.nav_go(4.0);
            }
            return true;
        }
        let Some(rest) = command.strip_prefix("settings:") else { return false };
        if self.settings.is_none() {
            return true;
        }
        let (op, arg) = rest.split_once(':').unwrap_or((rest, ""));
        let keeps_edit = matches!(op, "noop") || (op == "edit" && self.edit_key() == Some(arg));
        if !keeps_edit {
            self.commit_setting_edit();
        }
        // Any other action closes an open dropdown: the click landed elsewhere.
        if !matches!(op, "menu" | "pick" | "menu-move") {
            if let Some(s) = &mut self.settings {
                s.menu = None;
            }
        }
        match op {
            // A click that only grazed the panel: the open list closes (the pass above), and the
            // window stays, with everything the reader typed into it.
            "veil" => {}
            // A click outside closes the open list first: choosing a provider must never take the
            // panel away from the reader, and the list is drawn over the part the veil covers.
            "close" => {
                let had_menu = self.settings.as_ref().is_some_and(|s| s.menu.is_some());
                if let Some(s) = &mut self.settings {
                    if had_menu {
                        s.menu = None;
                    } else {
                        self.settings = None;
                    }
                }
            }
            "back" => {
                if let Some(s) = &mut self.settings {
                    s.page = false;
                    s.search.clear();
                }
            }
            "section" | "badge" => {
                // The count on the Plugins nav item opens that page too, so the badge is a
                // shortcut with a hint rather than a number nobody can place.
                let sec = match op {
                    "badge" => Some(Section::Plugins),
                    _ => section_for_slug(arg),
                };
                if let Some(sec) = sec {
                    let at = SECTIONS.iter().position(|s| s.0 == sec);
                    if let Some(s) = &mut self.settings {
                        s.section = sec;
                        s.capture = None;
                        s.plugin = None;
                        s.nav = at;
                        s.page = true;
                    }
                    self.scrolls.remove("settings-content");
                }
            }
            "set" => {
                // `settings:set:<key>:<value>` writes a choice directly (the theme swatches).
                let Some((key, value)) = arg.split_once(':') else { return true };
                let Some((it, Choice(default, opts))) = item(key).map(|i| (i, &i.control)) else {
                    return true;
                };
                let cur = self.setting_file(it.file).str(it.key).unwrap_or(default);
                if cur == value || opts.iter().any(|o| o.0 == value) {
                    self.save_setting(it.file, it.key, json!(value));
                }
            }
            "toggle" => {
                if let Some(it) = item(arg) {
                    let Toggle(default) = it.control else { return true };
                    let now = self.setting_file(it.file).bool(it.key, default);
                    self.save_setting(it.file, it.key, json!(!now));
                }
            }
            "menu" | "menu-move" | "pick" => {
                self.menu_action(op, arg);
            }
            "cycle" => {
                if let Some((it, Choice(default, opts))) = item(arg).map(|i| (i, &i.control)) {
                    let cur = self.setting_file(it.file).str(it.key).unwrap_or(default).to_string();
                    let at = opts.iter().position(|o| o.0 == cur).map_or(0, |p| p + 1);
                    self.save_setting(it.file, it.key, json!(opts[at % opts.len()].0));
                }
            }
            "edit" => {
                let text = if arg == "hk-filter" {
                    self.settings.as_ref().map(|s| s.filter.clone()).unwrap_or_default()
                } else if arg == "search" {
                    self.settings.as_ref().map(|s| s.search.clone()).unwrap_or_default()
                } else if let Some((plugin, setting)) = arg.strip_prefix('@').and_then(|r| r.split_once(':'))
                {
                    match self.plugin_registry().get(plugin).cloned() {
                        Some(p) => self.plugin_setting(&p, setting).as_str().unwrap_or("").to_string(),
                        None => return true,
                    }
                } else if let Some((field, at)) = ai_field_key(arg) {
                    match ai_field_text(&self.ai_config(), field, at) {
                        Some(text) => text,
                        None => return true,
                    }
                } else {
                    match item(arg) {
                        Some(it) => match self.setting_file(it.file).get(it.key) {
                            Some(Value::String(s)) => s.clone(),
                            Some(Value::Number(n)) => n.as_f64().map(vault_core_num).unwrap_or_default(),
                            _ => match it.control {
                                Number(d, ..) => vault_core_num(d),
                                _ => String::new(),
                            },
                        },
                        None => return true,
                    }
                };
                if let Some(s) = &mut self.settings {
                    s.edit = Some(FieldEdit::new(arg, text));
                }
            }
            "plugin" => {
                if let Some(p) = self.plugin_registry().get(arg) {
                    let id = p.id;
                    if let Some(s) = &mut self.settings {
                        s.plugin = Some(id);
                    }
                    self.scrolls.remove("settings-content");
                }
            }
            "plugins" => {
                if let Some(s) = &mut self.settings {
                    s.plugin = None;
                }
                self.scrolls.remove("settings-content");
            }
            "penable" => {
                let on = self.plugin_registry().get(arg).map(|p| p.enabled).unwrap_or(false);
                self.set_builtin_plugin(arg, !on);
            }
            "ptoggle" => {
                let Some((plugin, key)) = arg.split_once(':') else { return true };
                let Some(p) = self.plugin_registry().get(plugin).cloned() else { return true };
                let Some(setting) = p.settings.iter().find(|s| s.key == key) else { return true };
                let crate::plugins::SettingKind::Toggle(default) = setting.kind else { return true };
                let on = self.plugin_setting(&p, key).as_bool().unwrap_or(default);
                self.set_plugin_setting(plugin, key, json!(!on));
            }
            "pset" => {
                let parts: Vec<&str> = arg.splitn(3, ':').collect();
                if let [plugin, key, value] = parts.as_slice() {
                    self.set_plugin_setting(plugin, key, json!(value));
                }
            }
            "community" => {
                let on = self.plugin_list().iter().find(|p| p.id == arg).is_some_and(|p| p.enabled);
                if let Err(e) = self.set_plugin_enabled(arg, !on) {
                    self.notice = Some(format!("No se pudo guardar community-plugins.json: {e}"));
                } else {
                    self.run("plugins:reload");
                }
            }
            "reload-plugins" => {
                self.run("plugins:reload");
            }
            "snippet" => {
                let mut on: Vec<Value> = self
                    .config
                    .appearance
                    .get("enabledCssSnippets")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                match on.iter().position(|v| v.as_str() == Some(arg)) {
                    Some(p) => {
                        on.remove(p);
                    }
                    None => on.push(json!(arg)),
                }
                self.save_setting(File::Appearance, "enabledCssSnippets", Value::Array(on));
            }
            "reload" => {
                self.run("app:reload-theme");
                self.config_changed();
                let ui = SettingsUi::new(self);
                if let Some(s) = &mut self.settings {
                    s.themes = ui.themes;
                    s.snippets = ui.snippets;
                }
            }
            "ai-new" => {
                let mut cfg = AiConfig::from_config(&self.config);
                let name = cfg.free_name("Perfil");
                cfg.profiles.push(AiProfile::named(name));
                self.set_ai_config(&cfg);
                if let Some(s) = &mut self.settings {
                    s.ai_edit = Some(cfg.profiles.len() - 1);
                }
            }
            "ai-dup" => {
                let Ok(at) = arg.parse::<usize>() else { return true };
                let mut cfg = AiConfig::from_config(&self.config);
                let Some(src) = cfg.profiles.get(at).cloned() else { return true };
                let mut copy = src;
                copy.name = cfg.free_name(&format!("{} (copia)", copy.name));
                cfg.profiles.insert(at + 1, copy);
                self.set_ai_config(&cfg);
                if let Some(s) = &mut self.settings {
                    s.ai_edit = Some(at + 1);
                }
            }
            "ai-del" => {
                let Ok(at) = arg.parse::<usize>() else { return true };
                let mut cfg = AiConfig::from_config(&self.config);
                if at >= cfg.profiles.len() {
                    return true;
                }
                cfg.profiles.remove(at);
                // Normalising keeps at least one profile and points `active` at one that exists.
                cfg.normalize();
                self.set_ai_config(&cfg);
                if let Some(s) = &mut self.settings {
                    s.ai_edit = Some(at.min(cfg.profiles.len() - 1));
                }
            }
            "ai-use" => {
                let Ok(at) = arg.parse::<usize>() else { return true };
                let mut cfg = AiConfig::from_config(&self.config);
                if let Some(p) = cfg.profiles.get(at) {
                    cfg.active = p.name.clone();
                    self.set_ai_config(&cfg);
                }
                if let Some(s) = &mut self.settings {
                    s.ai_edit = Some(at);
                }
            }
            // The models the provider lists: asked for on demand, then enabled one by one.
            "ai-models" => {
                let Ok(at) = arg.parse::<usize>() else { return true };
                let cfg = AiConfig::from_config(&self.config);
                if let Some(p) = cfg.profiles.get(at) {
                    self.ai_models.fetch(p);
                }
            }
            "ai-default-model" => {
                if let Some((at, model)) =
                    arg.split_once(':').and_then(|(a, m)| Some((a.parse::<usize>().ok()?, m)))
                {
                    let mut cfg = AiConfig::from_config(&self.config);
                    if at < cfg.profiles.len() {
                        cfg.profiles[at].model = model.to_string();
                        self.set_ai_config(&cfg);
                        self.notice = Some(format!("«{model}» es el modelo predeterminado"));
                    }
                }
            }
            "ai-toggle-model" => {
                if let Some((at, model)) =
                    arg.split_once(':').and_then(|(a, m)| Some((a.parse::<usize>().ok()?, m)))
                {
                    self.ai_toggle_model(at, model);
                }
            }
            "ai-skill" => {
                if let Some((at, skill)) =
                    arg.split_once(':').and_then(|(a, s)| Some((a.parse::<usize>().ok()?, s)))
                {
                    self.ai_toggle_skill(at, skill);
                }
            }
            "ai-select" => {
                if let Ok(at) = arg.parse::<usize>() {
                    if let Some(s) = &mut self.settings {
                        s.ai_edit = Some(at);
                    }
                }
            }
            "ai-preset" => {
                let Ok(at) = arg.parse::<usize>() else { return true };
                let mut cfg = AiConfig::from_config(&self.config);
                if let Some(p) = cfg.profiles.get_mut(at) {
                    let next = p.preset().next();
                    p.apply_preset(next);
                }
                self.set_ai_config(&cfg);
                if let Some(s) = &mut self.settings {
                    s.ai_edit = Some(at);
                }
            }
            "cal-test" => self.calendar_test(),
            "pen-toggle" => {
                let on = !self.config.app.bool("pen.pressure", true);
                self.save_setting(File::App, "pen.pressure", Value::Bool(on));
                self.pen.enabled = on;
            }
            "pen-refresh" => {
                self.pen.refresh();
                self.notice = Some(match (&self.pen.device, &self.pen.error) {
                    (_, Some(error)) => error.clone(),
                    (Some(device), None) => format!("Leyendo {}", device.name),
                    (None, None) => "No se detectó ninguna tableta".to_string(),
                });
            }
            "perf" => self.perf = !self.perf,
            "core" => {
                if CORE_PLUGINS.iter().any(|c| c.0 == arg) {
                    let on = self.core_on(arg);
                    self.config.set_core_plugin(arg, !on);
                    if let Err(e) = self.config.core_plugins.save() {
                        self.notice = Some(format!("No se pudo guardar core-plugins.json: {e}"));
                    }
                }
            }
            "auto-update" => {
                if let Err(e) = crate::update::set_auto_check(!crate::update::auto_check()) {
                    self.notice = Some(format!("No se pudo guardar el ajuste de actualizaciones: {e}"));
                }
            }
            "hk" => {
                if let Some(s) = &mut self.settings {
                    s.capture = (s.capture.as_deref() != Some(arg)).then(|| arg.to_string());
                }
            }
            "hk-reset" => {
                self.config.hotkeys.remove(arg);
                self.after_hotkey_change();
            }
            _ => {}
        }
        true
    }

    /// Store the iCal address, refusing anything that is not an http(s) URL. The value is a
    /// secret: it goes to `app.json` and nowhere else.
    fn commit_cal_url(&mut self, text: &str) {
        let url = text.trim();
        if !url.is_empty() && !(url.starts_with("https://") || url.starts_with("http://")) {
            self.notice = Some("La dirección iCal empieza con https://".to_string());
            return;
        }
        self.save_setting(File::App, "cal.ical_url", json!(url));
        self.notice = Some(if url.is_empty() {
            "Se quitó la dirección del calendario".to_string()
        } else {
            "Dirección guardada. «Probar» la consulta ahora".to_string()
        });
    }

    /// Ask for the calendar now, and report what comes back in a notice.
    fn calendar_test(&mut self) {
        let root = self.store.root.clone();
        let url = self.config.app.str("cal.ical_url").unwrap_or_default().trim().to_string();
        if url.is_empty() {
            self.notice = Some("Pegá primero la dirección iCal de Google".to_string());
            return;
        }
        self.calendar.announce();
        self.calendar.refresh(&root, &url);
        self.notice = Some("Consultando el calendario…".to_string());
    }

    /// Write one field of profile `at`, then save the profiles.
    fn commit_ai_field(&mut self, field: &str, at: usize, text: &str) {
        let mut cfg = AiConfig::from_config(&self.config);
        if at >= cfg.profiles.len() {
            return;
        }
        let old_name = cfg.profiles[at].name.clone();
        let mut new_name: Option<String> = None;
        match field {
            "name" => {
                let name = text.trim();
                if name.is_empty() {
                    self.notice = Some("El perfil necesita un nombre".to_string());
                    return;
                }
                new_name = Some(name.to_string());
            }
            "base_url" => cfg.profiles[at].base_url = text.trim().to_string(),
            "model" => cfg.profiles[at].model = text.trim().to_string(),
            "api_key" => cfg.profiles[at].api_key = text.trim().to_string(),
            "system_prompt" => cfg.profiles[at].system_prompt = text.trim().to_string(),
            "timeout_s" => match text.trim().parse::<u64>() {
                Ok(n) => cfg.profiles[at].timeout_s = n.clamp(1, 600),
                Err(_) => {
                    self.notice = Some(format!("\"{}\" no es un número de segundos", text.trim()));
                    return;
                }
            },
            _ => return,
        }
        if let Some(name) = new_name {
            cfg.profiles[at].name = name.clone();
            if cfg.active == old_name {
                cfg.active = name;
            }
        }
        // A blank URL or model means the default one.
        let d = AiProfile::default();
        if cfg.profiles[at].base_url.trim().is_empty() {
            cfg.profiles[at].base_url = d.base_url;
        }
        if cfg.profiles[at].model.trim().is_empty() {
            cfg.profiles[at].model = d.model;
        }
        cfg.normalize();
        self.set_ai_config(&cfg);
    }

    /// Opens, closes, walks and answers the dropdown of Ajustes. `op` is `menu`, `menu-move` or
    /// `pick`, with the key, the row step or the `<key>:<row>` of the pick in `arg`.
    fn menu_action(&mut self, op: &str, arg: &str) {
        match op {
            "menu" => {
                let open = self.settings.as_ref().and_then(|s| s.menu.as_ref()).map(|m| m.key.clone());
                if open.as_deref() == Some(arg) {
                    if let Some(s) = &mut self.settings {
                        s.menu = None;
                    }
                    return;
                }
                let current;
                let options = if let Some(at) =
                    arg.strip_prefix("ai.model:").and_then(|a| a.parse::<usize>().ok())
                {
                    let cfg = AiConfig::from_config(&self.config);
                    let Some(p) = cfg.profiles.get(at) else { return };
                    current = p.model.clone();
                    model_options(p, &self.ai_models)
                } else if let Some((plugin, key)) = arg.strip_prefix('@').and_then(|r| r.split_once(':')) {
                    let Some(p) = self.plugin_registry().get(plugin).cloned() else { return };
                    let Some(setting) = p.settings.iter().find(|s| s.key == key) else { return };
                    let crate::plugins::SettingKind::Choice(default, opts) = setting.kind else { return };
                    let cur = self.plugin_setting(&p, key);
                    current = cur.as_str().unwrap_or(default).to_string();
                    opts.iter().map(|(v, l)| ((*v).to_string(), (*l).to_string())).collect()
                } else if arg == "cssTheme" {
                    current = self.config.css_theme().unwrap_or("").to_string();
                    let themes = self.settings.as_ref().map(|s| s.themes.clone()).unwrap_or_default();
                    let mut opts = vec![(String::new(), "Predeterminado".to_string())];
                    opts.extend(themes.into_iter().map(|t| (t.clone(), t)));
                    // A theme in force whose folder is gone still has to be marked in the list.
                    if !current.is_empty() && !opts.iter().any(|(v, _)| *v == current) {
                        opts.push((current.clone(), current.clone()));
                    }
                    opts
                } else if arg.starts_with("ai.") {
                    let Some(options) = choice_options(arg) else { return };
                    current = self.ai_field(arg).unwrap_or_default();
                    options
                } else {
                    let Some(options) = choice_options(arg) else { return };
                    let cur = item(arg)
                        .and_then(|it| self.setting_file(it.file).str(it.key).map(str::to_string))
                        .unwrap_or_default();
                    current = cur;
                    options
                };
                // It opens on the row the value in force is on.
                let at = options.iter().position(|(v, _)| *v == current).unwrap_or(0);
                let current = options.get(at).map(|(v, _)| v.clone()).unwrap_or_default();
                if let Some(s) = &mut self.settings {
                    s.menu = Some(SettingsMenu { key: arg.to_string(), options, at, current });
                }
            }
            "menu-move" => {
                let step: isize = arg.parse().unwrap_or(1);
                if let Some(m) = self.settings.as_mut().and_then(|s| s.menu.as_mut()) {
                    let n = m.options.len() as isize;
                    if n > 0 {
                        m.at = (m.at as isize + step).rem_euclid(n) as usize;
                    }
                }
            }
            _ => {
                let picked = arg.rsplit_once(':').and_then(|(key, i)| {
                    let i: usize = i.parse().ok()?;
                    let m = self.settings.as_ref()?.menu.as_ref()?;
                    let value = m.options.get(i)?.0.clone();
                    Some((key.to_string(), value))
                });
                if let Some((key, value)) = picked {
                    self.apply_choice(&key, &value);
                }
                if let Some(s) = &mut self.settings {
                    s.menu = None;
                }
            }
        }
    }

    /// Writes what a dropdown picked: a settings choice, or the preset of an AI profile, which
    /// fills the URL and a model that provider usually serves.
    fn apply_choice(&mut self, key: &str, value: &str) {
        if key == "cssTheme" {
            self.save_setting(File::Appearance, "cssTheme", json!(value));
            return;
        }
        if let Some((plugin, setting)) = key.strip_prefix('@').and_then(|r| r.split_once(':')) {
            self.set_plugin_setting(plugin, setting, json!(value));
            return;
        }
        if let Some(at) = key.strip_prefix("ai.prompt:").and_then(|a| a.parse::<usize>().ok()) {
            let Ok(index) = value.parse::<usize>() else { return };
            let Some(text) = crate::ai::preset_prompt(index) else { return };
            let mut cfg = AiConfig::from_config(&self.config);
            if at < cfg.profiles.len() {
                cfg.profiles[at].system_prompt = text.to_string();
                self.set_ai_config(&cfg);
                self.notice = Some("Plantilla del prompt aplicada".to_string());
            }
            return;
        }
        if let Some(at) = key.strip_prefix("ai.model:").and_then(|a| a.parse::<usize>().ok()) {
            // The last row of the list is not a model: it is the way to ask the provider which
            // ones it serves, which is what fills the list with the names it really answers.
            if value == ASK_MODELS {
                // The query lives in `run_settings` (it is an action of its own, button included),
                // not in the pick pass: it is asked for by name.
                self.run_settings(&format!("settings:ai-models:{at}"));
                return;
            }
            if value == WRITE_MODEL {
                self.run_settings(&format!("settings:edit:ai.p:model:{at}"));
                return;
            }
            let mut cfg = AiConfig::from_config(&self.config);
            if at < cfg.profiles.len() && !value.trim().is_empty() {
                cfg.profiles[at].model = value.trim().to_string();
                self.set_ai_config(&cfg);
                self.notice = Some(format!("Modelo: {value}"));
            }
            return;
        }
        if let Some(at) = key.strip_prefix("ai.preset:").and_then(|a| a.parse::<usize>().ok()) {
            let Ok(index) = value.parse::<usize>() else { return };
            let Some(preset) = crate::ai::Preset::ALL.get(index).copied() else { return };
            let mut cfg = AiConfig::from_config(&self.config);
            if at < cfg.profiles.len() && preset != crate::ai::Preset::Custom {
                cfg.profiles[at].base_url = preset.base_url().to_string();
                cfg.profiles[at].model = preset.model().to_string();
                // The list belonged to the provider that was picked before: asking this one is
                // the only way to know what it serves.
                self.ai_models = Default::default();
                self.set_ai_config(&cfg);
            }
            return;
        }
        if let Some((it, Choice(_, opts))) = item(key).map(|i| (i, &i.control)) {
            if opts.iter().any(|o| o.0 == value) {
                self.save_setting(it.file, it.key, json!(value));
            }
        }
    }

    /// Turns one model of profile `at` on or off. An empty list means "every model the provider
    /// serves", so the first toggle seeds it with everything that was listed.
    fn ai_toggle_model(&mut self, at: usize, model: &str) {
        let mut cfg = AiConfig::from_config(&self.config);
        if at >= cfg.profiles.len() {
            return;
        }
        let listed = self.ai_models.list.clone();
        let mut enabled = if cfg.profiles[at].enabled.is_empty() {
            listed.clone()
        } else {
            cfg.profiles[at].enabled.clone()
        };
        if let Some(i) = enabled.iter().position(|m| m == model) {
            enabled.remove(i);
        } else {
            enabled.push(model.to_string());
        }
        // Having every listed model enabled is the same as having none singled out.
        let all = !listed.is_empty()
            && listed.iter().all(|m| enabled.iter().any(|e| e == m))
            && enabled.len() == listed.len();
        cfg.profiles[at].enabled = if all { Vec::new() } else { enabled };
        self.set_ai_config(&cfg);
    }

    /// Turns a skill on or off for profile `at`. The skill only changes the instructions; nothing
    /// else of the request moves.
    fn ai_toggle_skill(&mut self, at: usize, skill: &str) {
        let mut cfg = AiConfig::from_config(&self.config);
        let Some(p) = cfg.profiles.get_mut(at) else { return };
        if let Some(i) = p.skills.iter().position(|s| s == skill) {
            p.skills.remove(i);
        } else if crate::ai::skill_text(skill).is_some() {
            p.skills.push(skill.to_string());
        }
        self.set_ai_config(&cfg);
    }

    fn edit_key(&self) -> Option<&str> {
        self.settings.as_ref()?.edit.as_ref().map(|e| e.key.as_str())
    }

    /// One key press while a control of Ajustes is being edited: the caret, the selection and the
    /// clipboard. Returns whether the key was used, which is always here.
    fn settings_field_key(&mut self, key: &Key) -> bool {
        let Some(e) = self.settings.as_mut().and_then(|s| s.edit.as_mut()) else { return true };
        let notice = if key.ctrl && !key.alt {
            field_clipboard(e, &key.key)
        } else {
            field_caret(e, key);
            None
        };
        if let Some(n) = notice {
            self.notice = Some(n);
        }
        true
    }

    /// Key press while a property or a settings control has the keyboard. `None` lets the
    /// regular shortcuts see the key.
    pub(crate) fn modal_key(&mut self, key: &Key) -> Option<bool> {
        if let Some(r) = self.prop_key(key) {
            return Some(r);
        }
        if let Some(r) = self.graph_key(key) {
            return Some(r);
        }
        if let Some(r) = self.backlinks_key(key) {
            return Some(r);
        }
        if let Some(r) = self.ai_key(key) {
            return Some(r);
        }
        // An open dropdown takes the arrows, Enter and Escape before the categories do.
        let menu = self.settings.as_ref().and_then(|s| s.menu.as_ref()).map(|m| (m.key.clone(), m.at));
        if let Some((mkey, at)) = menu {
            match key.key.as_str() {
                step @ ("ArrowDown" | "ArrowUp") => {
                    let d = if step == "ArrowDown" { 1 } else { -1 };
                    self.run_settings(&format!("settings:menu-move:{d}"));
                    return Some(true);
                }
                "Enter" => {
                    self.run_settings(&format!("settings:pick:{mkey}:{at}"));
                    return Some(true);
                }
                "Escape" => {
                    if let Some(s) = &mut self.settings {
                        s.menu = None;
                    }
                    return Some(true);
                }
                _ => {}
            }
        }
        let s = self.settings.as_mut()?;
        let plain = !key.ctrl && !key.alt && !key.shift;
        if let Some(cmd) = s.capture.clone() {
            match key.key.as_str() {
                "Escape" if plain => s.capture = None,
                "Backspace" | "Delete" if plain => {
                    s.capture = None;
                    self.set_hotkey(&cmd, None);
                }
                k if k.chars().count() == 1 && !key.ctrl && !key.alt => {
                    self.notice = Some("Un atajo para un carácter necesita Ctrl o Alt".into());
                }
                _ => {
                    s.capture = None;
                    self.set_hotkey(&cmd, Some(key.clone()));
                }
            }
            return Some(true);
        }
        // A field with the keyboard: the caret moves and the clipboard reaches it. Every key is
        // answered here, so no shortcut fires halfway through typing (Ctrl+V used to paste into
        // the note behind the panel). Enter commits and Escape abandons before the buffer is
        // borrowed, because both end the edit.
        if s.edit.is_some() {
            match key.key.as_str() {
                "Escape" if !key.ctrl && !key.alt => {
                    if let Some(s) = self.settings.as_mut() {
                        s.edit = None;
                    }
                    return Some(true);
                }
                "Enter" | "Tab" if !key.ctrl && !key.alt => {
                    self.commit_setting_edit();
                    return Some(true);
                }
                _ => return Some(self.settings_field_key(key)),
            }
        }
        // Keyboard navigation: arrows and Tab move the focus ring through the categories.
        if !key.ctrl && !key.alt {
            let step = match key.key.as_str() {
                "ArrowDown" => Some(1isize),
                "ArrowUp" => Some(-1isize),
                "Tab" => Some(if key.shift { -1 } else { 1 }),
                _ => None,
            };
            if let Some(step) = step {
                let n = SECTIONS.len() as isize;
                let cur = s.nav.map_or(if step > 0 { -1 } else { 0 }, |i| i as isize);
                let slug = SECTIONS[(cur + step).rem_euclid(n) as usize].1;
                self.run_settings(&format!("settings:section:{slug}"));
                return Some(true);
            }
        }
        if key.key == "Escape" {
            self.settings = None;
            return Some(true);
        }
        if key.ctrl || key.alt {
            return None;
        }
        Some(true)
    }

    pub(crate) fn modal_text(&mut self, text: &str) -> bool {
        if self.ai_text(text) {
            return true;
        }
        if self.prop_text(text) || self.graph_text(text) || self.backlinks_text(text) {
            return true;
        }
        let Some(s) = &mut self.settings else { return false };
        if let Some(e) = &mut s.edit {
            e.insert(text);
        }
        true
    }

    /// The value the list of an AI field opens on: the provider preset in force, or the prompt
    /// template in force, spelled the way [`choice_options`] spells the options (their index).
    fn ai_field(&self, arg: &str) -> Option<String> {
        let (key, rest) = arg.split_once(':')?;
        let at: usize = rest.parse().ok()?;
        let cfg = AiConfig::from_config(&self.config);
        let p = cfg.profiles.get(at)?;
        match key {
            "ai.preset" => {
                crate::ai::Preset::ALL.iter().position(|x| *x == p.preset()).map(|i| i.to_string())
            }
            "ai.prompt" => crate::ai::PROMPT_PRESETS
                .iter()
                .enumerate()
                .find(|(i, _)| {
                    crate::ai::preset_prompt(*i).is_some_and(|t| t.trim() == p.system_prompt.trim())
                })
                .map(|(i, _)| i.to_string()),
            _ => None,
        }
    }
}

/// The rows of a model list that are not a model: asking the provider which ones it serves, and
/// writing one the list does not have. NUL cannot appear in a model name, so neither can clash.
const ASK_MODELS: &str = "\u{0}ask-models";
const WRITE_MODEL: &str = "\u{0}write-model";

/// The models a profile can be pointed at: the ones the provider answered when it was asked (the
/// real catalogue), the ones that provider is known to serve when it has not been asked, the one
/// in force — the only one that could be missing — and last the way to ask the provider itself.
fn model_options(p: &crate::ai::AiProfile, listed: &crate::ai::ModelList) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut push = |m: &str| {
        if !m.trim().is_empty() && !out.iter().any(|(v, _)| v == m) {
            out.push((m.to_string(), m.to_string()));
        }
    };
    // The model in force goes first: it is what the reader has and what the list has to mark.
    push(&p.model);
    if listed.profile == p.name {
        for m in &listed.list {
            push(m);
        }
    } else {
        for m in p.preset().models() {
            push(m);
        }
    }
    out.push((WRITE_MODEL.to_string(), "Escribir otro…".to_string()));
    out.push((ASK_MODELS.to_string(), "Consultar los del proveedor…".to_string()));
    out
}

fn vault_core_num(n: f64) -> String {
    md_engine::frontmatter::fmt_number(n)
}

/// What a dropdown offers: the options of a settings choice, or the provider presets of an AI
/// profile (their index is the value, so picking one fills the URL and a model).
fn choice_options(key: &str) -> Option<Vec<(String, String)>> {
    if key.starts_with("ai.preset:") {
        return Some(
            crate::ai::Preset::ALL
                .iter()
                .enumerate()
                .map(|(i, p)| (i.to_string(), p.label().to_string()))
                .collect(),
        );
    }
    if key.starts_with("ai.prompt:") {
        return Some(
            crate::ai::PROMPT_PRESETS
                .iter()
                .enumerate()
                .map(|(i, (label, desc))| (i.to_string(), format!("{label} — {desc}")))
                .collect(),
        );
    }
    let Choice(_, opts) = item(key)?.control else { return None };
    Some(opts.iter().map(|(v, l)| ((*v).to_string(), (*l).to_string())).collect())
}

/// The dropdown of a settings row: the value in force and, when it is open, the list to pick
/// from. The list is laid over the rows, anchored to the control, so opening it moves nothing.
fn dropdown(dom: &mut Dom, ctl: NodeId, ui: &SettingsUi, key: &str, label: &str) {
    let open = ui.menu.as_ref().filter(|m| m.key == key);
    dom.add(
        ctl,
        El::div()
            .class("dropdown")
            .class_if(open.is_some(), "is-open")
            .attr("title", label)
            .attr("aria-haspopup", "listbox")
            .attr("aria-expanded", if open.is_some() { "true" } else { "false" })
            .text(format!("{label} ▾"))
            .action(format!("settings:menu:{key}")),
    );
    // The list is not part of this row: a node that grows inside it either pushes the content or
    // leaves a hole where it opened. The control of the list that is open marks itself as the
    // anchor -- only that one: the panel has a dozen dropdowns and the first of them is not the
    // row the list belongs to -- and the overlay pass (`view::settings_menu`) puts the list over
    // everything, after layout, where it can be measured and placed.
    if open.is_some() {
        if let Some(el) = dom.nodes[ctl].children.last().copied() {
            dom.nodes[el].el.id = Some("sm-anchor".to_string());
        }
    }
}

/// A setting row: the name and its description in the label column, the control beside them.
fn row(dom: &mut Dom, parent: NodeId, name: &str, desc: &str) -> NodeId {
    let item = dom.add(parent, El::div().class("setting-item"));
    let main = dom.add(item, El::div().class("setting-item-main"));
    let info = dom.add(main, El::div().class("setting-item-info"));
    dom.add(info, El::div().class("setting-item-name").text(name));
    // The description belongs to the label column: it wraps inside it, so a long one never runs
    // under the control, and the control centers against the whole block of text.
    if !desc.is_empty() {
        dom.add(info, El::div().class("setting-item-description").text(desc));
    }
    dom.add(main, El::div().class("setting-item-control"))
}

fn toggle(dom: &mut Dom, ctl: NodeId, on: bool, action: String) {
    let c = dom.add(ctl, El::div().class("checkbox-container").class_if(on, "is-enabled").action(action));
    dom.add(c, El::div().class("checkbox-thumb"));
}

fn button(dom: &mut Dom, ctl: NodeId, label: &str, action: String, cta: bool) {
    dom.add(ctl, El::div().class("setting-button").class_if(cta, "mod-cta").text(label).action(action));
}

/// The value a text setting takes while its field is empty: the default the app already
/// applies, so the control says what is in force instead of looking broken.
fn text_placeholder(key: &str) -> Option<&'static str> {
    match key {
        // `--font-text` in the base sheet, which is what the notes are set in until one is picked.
        "textFontFamily" => Some("sans-serif"),
        // hsl(258, 88%, 66%): the accent of the default scheme, the one the chip beside the
        // field shows.
        "accentColor" => Some("#8a5cf5"),
        _ => None,
    }
}

/// A text control. While it is the one being edited it gets the keyboard focus ring.
/// `placeholder` is what an empty field shows, in the faint colour of a hint.
fn input(
    dom: &mut Dom,
    ctl: NodeId,
    key: &str,
    shown: &str,
    edit: Option<&FieldEdit>,
    placeholder: Option<&str>,
) -> NodeId {
    let editing = edit.filter(|e| e.key == key);
    // An empty field keeps saying what goes in it while it is being written, instead of turning
    // into a blank box with a caret in it.
    let empty = editing.map_or(shown.trim().is_empty(), |e| e.buf.trim().is_empty());
    let placeholder = placeholder.filter(|p| !p.is_empty() && empty && shown.trim().is_empty());
    let text = match (editing, placeholder) {
        // An empty field says what goes in it even while the caret is in it.
        (Some(e), Some(p)) if e.buf.is_empty() => p.to_string(),
        // The field shows the text around the caret, with the caret in it.
        (Some(e), _) => e.view(24),
        (None, Some(p)) => p.to_string(),
        (None, None) => shown.to_string(),
    };
    let id = dom.add(
        ctl,
        El::div()
            .class("setting-input")
            .class_if(editing.is_some(), "is-editing")
            .class_if(editing.is_some_and(|e| e.selection().is_some()), "is-selecting")
            .class_if(placeholder.is_some(), "is-placeholder")
            .text(text)
            .action(format!("settings:edit:{key}")),
    );
    if editing.is_some() {
        dom.nodes[id].focus = true;
    }
    id
}

fn heading(dom: &mut Dom, parent: NodeId, text: &str) {
    dom.add(parent, El::div().class("setting-item-heading").text(text));
}

/// The prominent header of a settings category: icon, title and a one-line description.
fn section_header(dom: &mut Dom, parent: NodeId, section: Section) {
    let (_, _, name, desc, icon) = *section_meta(section);
    let header = dom.add(parent, El::div().class("settings-section-header"));
    let box_ = dom.add(header, El::div().class("settings-section-icon"));
    dom.add(box_, icons::el(icon));
    let text = dom.add(header, El::div().class("settings-section-text"));
    dom.add(text, El::div().class("settings-section-title").text(name));
    dom.add(text, El::div().class("settings-section-desc").text(desc));
}

fn search_header(dom: &mut Dom, parent: NodeId, query: &str, results: usize) {
    let header = dom.add(parent, El::div().class("settings-section-header"));
    let box_ = dom.add(header, El::div().class("settings-section-icon"));
    dom.add(box_, icons::el("search"));
    let text = dom.add(header, El::div().class("settings-section-text"));
    dom.add(text, El::div().class("settings-section-title").text("Resultados de búsqueda"));
    let n = if results == 1 { "1 ajuste".to_string() } else { format!("{results} ajustes") };
    dom.add(text, El::div().class("settings-section-desc").text(format!("{n} para «{query}».")));
}

/// The three theme swatches, each a mini window painted with that theme's colors.
struct Swatch {
    value: &'static str,
    label: &'static str,
    bg: &'static str,
    bar: &'static str,
    accent: &'static str,
}

const SWATCHES: [Swatch; 3] = [
    Swatch { value: "obsidian", label: "Oscuro", bg: "#1e1e1e", bar: "#3a3a3a", accent: "#8a5cf5" },
    Swatch { value: "moonstone", label: "Claro", bg: "#ffffff", bar: "#dcdcdc", accent: "#8a5cf5" },
    Swatch { value: "system", label: "Sistema", bg: "#3c3c3c", bar: "#d8d8d8", accent: "#8a5cf5" },
];

fn theme_swatches(dom: &mut Dom, ctl: NodeId, current: &str) {
    let wrap = dom.add(ctl, El::div().class("theme-swatches"));
    for s in &SWATCHES {
        // The name goes under the preview, in the flow: a label laid over the box was cut by the
        // row below it.
        let item =
            dom.add(wrap, El::div().class("theme-swatch-item").class_if(s.value == current, "is-active"));
        let sw = dom.add(
            item,
            El::div()
                .class("theme-swatch")
                .style(&format!("background-color: {};", s.bg))
                .attr("data-value", s.value)
                .action(format!("settings:set:theme:{}", s.value)),
        );
        dom.add(sw, El::div().class("theme-swatch-bar").style(&format!("background-color: {};", s.bar)));
        dom.add(sw, El::div().class("theme-swatch-dot").style(&format!("background-color: {};", s.accent)));
        dom.add(item, El::div().class("theme-swatch-label").text(s.label));
    }
}

/// The categories of the panel, as the column that lists them or as the only screen a
/// phone-sized window shows at first.
fn category_list(app: &App, dom: &mut Dom, tabs: NodeId, ui: &SettingsUi) {
    dom.add(tabs, El::div().class("vertical-tab-header-group-title").text("Categorías"));
    for (i, (sec, slug, name, desc, icon)) in SECTIONS.iter().enumerate() {
        let item = dom.add(
            tabs,
            El::div()
                .class("vertical-tab-nav-item")
                .class_if(*sec == ui.section, "is-active")
                .class_if(ui.nav == Some(i), "is-focused")
                .action(format!("settings:section:{slug}")),
        );
        dom.add(item, icons::el(icon).class("vertical-tab-nav-icon"));
        let text = dom.add(item, El::div().class("vertical-tab-nav-text"));
        dom.add(text, El::div().class("vertical-tab-nav-label").text(*name));
        // The line under the name is for the roomy single screen only; the column would cut it.
        dom.add(text, El::div().class("vertical-tab-nav-desc").text(*desc));
        if *sec == Section::Plugins {
            let n = app.plugin_registry().enabled_count();
            dom.add(
                item,
                El::div()
                    .class("vertical-tab-nav-badge")
                    .text(n.to_string())
                    .action(format!("settings:badge:{n}")),
            );
        }
        if ui.nav == Some(i) {
            dom.nodes[item].focus = true;
        }
    }
    // The note is a sentence about behaviour that the app already shows: a change applies on the
    // spot, so saying it only adds text. It stays on a desktop, where the column has room.
    if !app.compact {
        dom.add(tabs, El::div().class("settings-nav-note").text("Los cambios se guardan al instante."));
    }
}

/// The rows of a section. `previews` is what the panel shows and a row of search results does
/// not: the scheme as three previews instead of a dropdown that names it.
fn items_view(
    app: &App,
    dom: &mut Dom,
    parent: NodeId,
    ui: &SettingsUi,
    section: Section,
    needle: &str,
    previews: bool,
) {
    for it in ITEMS
        .iter()
        .filter(|i| i.section == section && (needle.is_empty() || matches(needle, i.name, i.desc)))
    {
        let ctl = row(dom, parent, it.name, it.desc);
        let file = app.setting_file(it.file);
        match &it.control {
            Toggle(d) => toggle(dom, ctl, file.bool(it.key, *d), format!("settings:toggle:{}", it.key)),
            Choice(d, opts) => {
                let cur = file.str(it.key).unwrap_or(d).to_string();
                let label = opts.iter().find(|o| o.0 == cur).map_or(cur.as_str(), |o| o.1).to_string();
                // The scheme picks itself from three previews; the dropdown that says its name is
                // the same control twice. It stays for a row of search results, which has no room
                // for the previews.
                if it.key == "theme" && previews {
                    theme_swatches(dom, ctl, &cur);
                    continue;
                }
                dropdown(dom, ctl, ui, it.key, &label);
            }
            Text => {
                input(
                    dom,
                    ctl,
                    it.key,
                    file.str(it.key).unwrap_or(""),
                    ui.edit.as_ref(),
                    text_placeholder(it.key),
                );
                match it.key {
                    "accentColor" => {
                        let color = file
                            .str(it.key)
                            .filter(|c| !c.trim().is_empty())
                            .unwrap_or("var(--interactive-accent)");
                        dom.add(
                            ctl,
                            El::div()
                                .class("color-chip")
                                .style(&format!("background-color: {};", color.trim())),
                        );
                    }
                    "textFontFamily" => {
                        if let Some(font) = file.str(it.key).filter(|f| !f.trim().is_empty()) {
                            dom.add(
                                ctl,
                                El::div()
                                    .class("font-sample")
                                    .style(&format!("font-family: {};", font.trim()))
                                    .text("Aa"),
                            );
                        }
                    }
                    _ => {}
                }
            }
            Number(d, ..) => {
                let n = file.get(it.key).and_then(Value::as_f64).unwrap_or(*d);
                input(dom, ctl, it.key, &vault_core_num(n), ui.edit.as_ref(), None);
            }
        }
    }
}

fn appearance_view(app: &App, dom: &mut Dom, parent: NodeId, ui: &SettingsUi, previews: bool) {
    items_view(app, dom, parent, ui, Section::Appearance, "", previews);
    heading(dom, parent, "Tema de la comunidad");
    let theme = app.config.css_theme().unwrap_or("");
    let ctl = row(
        dom,
        parent,
        "Tema",
        if ui.themes.is_empty() {
            "No hay temas en .obsidian/themes: la bóveda usa el de MetMind."
        } else {
            "Los temas de .obsidian/themes, con el nombre de la carpeta de cada uno."
        },
    );
    let label = if theme.is_empty() { "Predeterminado" } else { theme };
    dropdown(dom, ctl, ui, "cssTheme", label);
    heading(dom, parent, "Fragmentos CSS");
    let ctl = row(dom, parent, "Recargar", "Vuelve a leer temas, fragmentos y ajustes del disco.");
    button(dom, ctl, "Recargar", "settings:reload".into(), false);
    if ui.snippets.is_empty() {
        dom.add(parent, El::div().class("settings-note").text("No hay fragmentos en .obsidian/snippets."));
    }
    let enabled = app.config.enabled_snippets();
    for s in &ui.snippets {
        let ctl = row(dom, parent, &format!("{s}.css"), "Activa este fragmento al instante.");
        toggle(dom, ctl, enabled.contains(&s.as_str()), format!("settings:snippet:{s}"));
    }
}

fn hotkeys_view(app: &App, dom: &mut Dom, parent: NodeId, ui: &SettingsUi) {
    let ctl = row(dom, parent, "Filtrar", "Muestra los comandos cuyo nombre contiene este texto.");
    let shown = if ui.filter.is_empty() { "Filtrar comandos…" } else { &ui.filter };
    input(dom, ctl, "hk-filter", shown, ui.edit.as_ref(), None);
    let needle = ui.filter.to_lowercase();
    let custom = app.config.hotkeys.value.as_object();
    for (id, name, _) in COMMANDS.iter().filter(|c| c.1.to_lowercase().contains(&needle)) {
        let ctl = row(dom, parent, name, "");
        let capturing = ui.capture.as_deref() == Some(id);
        let bound = app.hotkey_for(id);
        let label = if capturing {
            "Pulsa una tecla (Esc cancela, Backspace borra)".to_string()
        } else if bound.is_empty() {
            "Sin asignar".to_string()
        } else {
            bound
        };
        let key = dom.add(
            ctl,
            El::div()
                .class("setting-hotkey")
                .class_if(capturing, "is-capturing")
                .class_if(label == "Sin asignar", "is-blank")
                .text(label)
                .action(format!("settings:hk:{id}")),
        );
        if capturing {
            dom.nodes[key].focus = true;
        }
        if custom.is_some_and(|o| o.contains_key(*id)) {
            dom.add(
                ctl,
                El::div().class("setting-hotkey-reset").text("↺").action(format!("settings:hk-reset:{id}")),
            );
        }
    }
}

/// Core plugins not promoted to a card in the built-in registry.
fn core_plugins_view(app: &App, dom: &mut Dom, parent: NodeId, needle: &str, skip: &[&str]) {
    for (id, name, desc, _) in CORE_PLUGINS {
        if skip.contains(id) || (!needle.is_empty() && !matches(needle, name, desc)) {
            continue;
        }
        let ctl = row(dom, parent, name, desc);
        toggle(dom, ctl, app.core_on(id), format!("settings:core:{id}"));
    }
}

fn kind_label(kind: ext_api::PluginKind) -> &'static str {
    match kind {
        ext_api::PluginKind::Wasm => "WASM",
        ext_api::PluginKind::Js => "JavaScript",
        ext_api::PluginKind::Script => "Script",
    }
}

fn community_plugins_view(app: &App, dom: &mut Dom, parent: NodeId) {
    let list = app.plugin_list();
    heading(dom, parent, "Plugins de la comunidad");
    let ctl = row(dom, parent, "Recargar plugins", "Vuelve a leer .obsidian/plugins y .obsidian/scripts.");
    button(dom, ctl, "Recargar", "settings:reload-plugins".into(), false);
    if list.is_empty() {
        dom.add(
            parent,
            El::div()
                .class("settings-note")
                .text("No hay plugins ni scripts en esta bóveda. Añádelos en .obsidian/plugins."),
        );
        return;
    }
    for p in &list {
        let state = match (&p.error, p.loaded, p.enabled) {
            // A plugin without a native port is expected to sit there until its port arrives:
            // the row says so without the word the list uses for real failures.
            (Some(e), _, _) if e == crate::plugins::NO_PORT => {
                format!("v{} · {} · {e}", p.version, kind_label(p.kind))
            }
            (Some(e), _, _) => format!("Error: {e}"),
            (_, true, _) => format!("v{} · {} · en ejecución", p.version, kind_label(p.kind)),
            (_, _, true) => format!("v{} · {} · se cargará al recargar", p.version, kind_label(p.kind)),
            _ => format!("v{} · {} · desactivado", p.version, kind_label(p.kind)),
        };
        let ctl = row(dom, parent, &p.name, &state);
        toggle(dom, ctl, p.enabled, format!("settings:community:{}", p.id));
    }
    if list.iter().any(|p| p.error.as_deref() == Some(crate::plugins::NO_PORT)) {
        dom.add(
            parent,
            El::div()
                .class("settings-note")
                .text("Los plugins sin port nativo aún quedan en la lista: llegarán los que hagan falta."),
        );
    }
}

fn plugin_matches(needle: &str, p: &PluginInfo) -> bool {
    matches(needle, p.name, p.description)
        || p.settings.iter().any(|s| matches(needle, s.label, s.description))
}

fn plugin_card(app: &App, dom: &mut Dom, parent: NodeId, p: &PluginInfo) {
    let card = dom.add(
        parent,
        El::div()
            .class("plugin-card")
            .class_if(p.enabled, "is-enabled")
            .action(format!("settings:plugin:{}", p.id)),
    );
    let head = dom.add(card, El::div().class("plugin-card-head"));
    let icon = dom.add(head, El::div().class("plugin-icon"));
    dom.add(icon, icons::el(p.icon));
    let info = dom.add(head, El::div().class("plugin-card-info"));
    let title = dom.add(info, El::div().class("plugin-card-title"));
    dom.add(title, El::div().class("plugin-card-name").text(p.name));
    dom.add(title, El::div().class("plugin-card-version").text(format!("v{}", p.version)));
    dom.add(info, El::div().class("plugin-card-desc").text(p.description));
    let ctl = dom.add(head, El::div().class("setting-item-control"));
    toggle(dom, ctl, p.enabled, format!("settings:penable:{}", p.id));
    button(dom, ctl, "Configurar", format!("settings:plugin:{}", p.id), false);
    if !p.settings.is_empty() {
        dom.add(card, El::div().class("plugin-card-meta").text(format!("{} ajustes", p.settings.len())));
    }
    let _ = app;
}

fn plugin_list_view(app: &App, dom: &mut Dom, parent: NodeId, needle: &str) {
    let reg = app.plugin_registry();
    let active = reg.enabled_count();
    let summary = dom.add(parent, El::div().class("plugin-summary"));
    dom.add(
        summary,
        El::div()
            .class("plugin-summary-text")
            .text(format!("{active} de {} plugins integrados activos", reg.plugins.len())),
    );
    for p in reg.plugins.iter().filter(|p| needle.is_empty() || plugin_matches(needle, p)) {
        plugin_card(app, dom, parent, p);
    }
    if !needle.is_empty() {
        if !reg.plugins.iter().any(|p| plugin_matches(needle, p)) {
            dom.add(parent, El::div().class("settings-note").text("Ningún plugin coincide."));
        }
        return;
    }
    community_plugins_view(app, dom, parent);
    heading(dom, parent, "Otros complementos principales");
    core_plugins_view(app, dom, parent, "", &["daily-notes", "templates", "bookmarks"]);
}

fn plugin_detail_view(app: &App, dom: &mut Dom, parent: NodeId, ui: &SettingsUi, p: &PluginInfo) {
    let back = dom.add(parent, El::div().class("plugin-back").action("settings:plugins"));
    dom.add(back, icons::el("arrow-left"));
    dom.add(back, El::div().class("plugin-back-label").text("Plugins"));
    let head = dom.add(parent, El::div().class("plugin-detail-head"));
    let icon = dom.add(head, El::div().class("plugin-icon mod-large"));
    dom.add(icon, icons::el(p.icon));
    let info = dom.add(head, El::div().class("plugin-detail-info"));
    let title = dom.add(info, El::div().class("plugin-card-title"));
    dom.add(title, El::div().class("plugin-detail-name").text(p.name));
    dom.add(title, El::div().class("plugin-card-version").text(format!("v{}", p.version)));
    dom.add(info, El::div().class("plugin-detail-desc").text(p.description));
    let ctl = dom.add(head, El::div().class("setting-item-control"));
    toggle(dom, ctl, p.enabled, format!("settings:penable:{}", p.id));
    heading(dom, parent, "Ajustes del plugin");
    if p.settings.is_empty() {
        dom.add(
            parent,
            El::div()
                .class("settings-note")
                .text("Este plugin no tiene ajustes propios: se activa y se desactiva con el interruptor."),
        );
        return;
    }
    for s in &p.settings {
        let ctl = row(dom, parent, s.label, s.description);
        let current = app.plugin_setting(p, s.key);
        match s.kind {
            crate::plugins::SettingKind::Toggle(default) => {
                let on = current.as_bool().unwrap_or(default);
                toggle(dom, ctl, on, format!("settings:ptoggle:{}:{}", p.id, s.key));
            }
            crate::plugins::SettingKind::Choice(default, opts) => {
                // The same list every other choice in the panel opens: a control that says ▾ and
                // walks the options on every press is a dropdown that never drops.
                let cur = current.as_str().unwrap_or(default);
                let label = opts.iter().find(|o| o.0 == cur).map_or(cur, |o| o.1);
                dropdown(dom, ctl, ui, &format!("@{0}:{1}", p.id, s.key), label);
            }
            crate::plugins::SettingKind::Text(_) => {
                let shown = current.as_str().unwrap_or("");
                input(dom, ctl, &format!("@{}:{}", p.id, s.key), shown, ui.edit.as_ref(), None);
            }
        }
    }
}

fn plugins_view(app: &App, dom: &mut Dom, parent: NodeId, ui: &SettingsUi, needle: &str) {
    if let Some(id) = ui.plugin {
        if let Some(p) = app.plugin_registry().get(id) {
            return plugin_detail_view(app, dom, parent, ui, p);
        }
    }
    plugin_list_view(app, dom, parent, needle);
}

fn matches(needle: &str, name: &str, desc: &str) -> bool {
    name.to_lowercase().contains(needle) || desc.to_lowercase().contains(needle)
}

/// Whether the needle names the category itself (its title or its description).
fn category_matches(needle: &str, section: Section) -> bool {
    let (_, _, name, desc, _) = *section_meta(section);
    matches(needle, name, desc)
}

fn search_empty(dom: &mut Dom, parent: NodeId, needle: &str) {
    let empty = dom.add(parent, El::div().class("settings-empty"));
    dom.add(empty, icons::el("search").class("settings-empty-icon"));
    dom.add(empty, El::div().class("settings-empty-title").text("Ningún ajuste coincide"));
    dom.add(empty, El::div().class("settings-empty-text").text(format!("No hay ajustes para «{needle}».")));
}

/// Settings from every category whose name or description contains the search text.
fn search_view(app: &App, dom: &mut Dom, parent: NodeId, ui: &SettingsUi, needle: &str) {
    let reg = app.plugin_registry();
    let mut found = 0usize;
    for (sec, ..) in SECTIONS {
        let whole = category_matches(needle, sec);
        let hits = if whole {
            usize::MAX
        } else {
            match sec {
                Section::Plugins => {
                    reg.plugins.iter().filter(|p| plugin_matches(needle, p)).count()
                        + CORE_PLUGINS.iter().filter(|c| matches(needle, c.1, c.2)).count()
                }
                Section::Ai => usize::from(ai_matches(needle)),
                Section::Calendar => usize::from(calendar_matches(needle)),
                Section::Pen => usize::from(pen_matches(needle)),
                _ => ITEMS.iter().filter(|i| i.section == sec && matches(needle, i.name, i.desc)).count(),
            }
        };
        if hits == 0 {
            continue;
        }
        found += 1;
        section_header(dom, parent, sec);
        match sec {
            Section::Plugins => plugins_view(app, dom, parent, ui, if whole { "" } else { needle }),
            Section::Calendar => calendar_view(app, dom, parent, ui),
            Section::Pen => pen_view(app, dom, parent),
            Section::Ai => ai_view(app, dom, parent, ui),
            Section::Appearance if whole => appearance_view(app, dom, parent, ui, false),
            Section::Advanced => advanced_view(app, dom, parent, ui, if whole { "" } else { needle }),
            _ => items_view(app, dom, parent, ui, sec, if whole { "" } else { needle }, false),
        }
    }
    if found == 0 {
        search_empty(dom, parent, needle);
    } else {
        dom.add(
            parent,
            El::div()
                .class("settings-note")
                .text("Se muestran los ajustes que coinciden con la búsqueda en todas las categorías."),
        );
    }
}

fn general_view(app: &App, dom: &mut Dom, parent: NodeId) {
    let ctl = row(dom, parent, "MetMind", "Base de conocimiento Markdown nativa y rápida.");
    dom.add(ctl, El::div().class("setting-value").text(format!("v{}", env!("CARGO_PKG_VERSION"))));
    // The path is data, not a tooltip, so it wraps under its row instead of being shortened.
    let ctl = row(dom, parent, "Bóveda", "");
    dom.add(ctl, El::div().class("setting-value").text(app.store.root.display().to_string()));
    let ctl = row(dom, parent, "Notas", "Notas que el índice conoce ahora mismo.");
    dom.add(ctl, El::div().class("setting-value").text(app.store.index.notes().count().to_string()));
    let ctl = row(
        dom,
        parent,
        "Superposición de rendimiento",
        "Muestra el tiempo por fotograma y el número de nodos en la esquina.",
    );
    toggle(dom, ctl, app.perf, "settings:perf".into());
    let ctl = row(dom, parent, "Actualizaciones", &app.update.describe());
    match &app.update {
        crate::update::State::Available(r) => {
            button(dom, ctl, &format!("Install {}", r.tag), "app:install-update".into(), true)
        }
        s if !s.busy() => button(dom, ctl, "Buscar ahora", "app:check-for-updates".into(), false),
        _ => {}
    }
    let ctl =
        row(dom, parent, "Buscar actualizaciones automáticamente", "Una vez al día, al iniciar MetMind.");
    toggle(dom, ctl, crate::update::auto_check(), "settings:auto-update".into());
}

fn advanced_view(app: &App, dom: &mut Dom, parent: NodeId, ui: &SettingsUi, needle: &str) {
    if needle.is_empty() {
        heading(dom, parent, "Bóveda y actualizaciones");
        general_view(app, dom, parent);
        heading(dom, parent, "Archivos y enlaces");
    }
    items_view(app, dom, parent, ui, Section::Advanced, needle, false);
    if needle.is_empty() {
        heading(dom, parent, "Atajos de teclado");
        hotkeys_view(app, dom, parent, ui);
    }
}

/// The fields of a profile the settings form edits, keyed `ai.p:<field>:<index>`.
fn ai_field_key(key: &str) -> Option<(&str, usize)> {
    let (field, at) = key.strip_prefix("ai.p:")?.rsplit_once(':')?;
    Some((field, at.parse().ok()?))
}

/// The text a profile field opens with.
fn ai_field_text(cfg: &AiConfig, field: &str, at: usize) -> Option<String> {
    let p = cfg.profiles.get(at)?;
    Some(match field {
        "name" => p.name.clone(),
        "base_url" => p.base_url.clone(),
        "model" => p.model.clone(),
        "api_key" => p.api_key.clone(),
        "system_prompt" => p.system_prompt.clone(),
        "timeout_s" => p.timeout_s.to_string(),
        _ => return None,
    })
}

/// Whether the settings search text names something of Ajustes → IA.
fn ai_matches(needle: &str) -> bool {
    ["perfil", "perfiles", "proveedor", "proveedores", "modelo", "clave", "endpoint", "ollama"]
        .iter()
        .any(|w| w.contains(needle) || needle.contains(w))
        || category_matches(needle, Section::Ai)
}

/// A text control whose contents are never painted: a row of dots when a value is set, and one
/// dot per character while it is being edited.
fn masked_input(
    dom: &mut Dom,
    ctl: NodeId,
    key: &str,
    set: bool,
    edit: Option<&FieldEdit>,
    blank: &str,
) -> NodeId {
    let editing = edit.filter(|e| e.key == key);
    // Never the text itself: one dot per character with the caret among them, so a pasted key
    // still reads as one value of the right length.
    let text = match editing {
        Some(e) => {
            let n = e.buf.chars().count().clamp(1, 24);
            let caret = e.caret.min(n);
            let mut dots = "•".repeat(caret);
            dots.push('\u{258f}');
            dots.push_str(&"•".repeat(n - caret));
            dots
        }
        None if set => "••••••••".to_string(),
        // The label of an empty field is the reader's: a key has none, an address has not been
        // written yet.
        None => blank.to_string(),
    };
    let id = dom.add(
        ctl,
        El::div()
            .class("setting-input")
            .class_if(editing.is_some(), "is-editing")
            .text(text)
            .action(format!("settings:edit:{key}")),
    );
    if editing.is_some() {
        dom.nodes[id].focus = true;
    }
    id
}

fn ai_view(app: &App, dom: &mut Dom, parent: NodeId, ui: &SettingsUi) {
    let cfg = AiConfig::from_config(&app.config);
    let active = cfg.active_index();
    heading(dom, parent, "Perfiles de proveedor");
    dom.add(
        parent,
        El::div().class("settings-note").text(
            "Cada perfil guarda la URL, el modelo y la clave de un proveedor compatible con OpenAI. \
             El copiloto usa el perfil activo: podés tener uno por servicio.",
        ),
    );
    for (i, p) in cfg.profiles.iter().enumerate() {
        let ctl = row(dom, parent, &p.name, &format!("{} · {}", p.model, p.base_url));
        if i == active {
            dom.add(ctl, El::div().class("setting-value").text("Activo"));
        } else {
            button(dom, ctl, "Activar", format!("settings:ai-use:{i}"), false);
        }
        button(dom, ctl, "Editar", format!("settings:ai-select:{i}"), false);
        button(dom, ctl, "Duplicar", format!("settings:ai-dup:{i}"), false);
        button(dom, ctl, "Eliminar", format!("settings:ai-del:{i}"), false);
    }
    let ctl = row(dom, parent, "Nuevo perfil", "Agrega un perfil con el endpoint predeterminado.");
    button(dom, ctl, "Agregar", "settings:ai-new".into(), true);

    let at = ui.ai_edit.filter(|&i| i < cfg.profiles.len()).unwrap_or(active);
    let p = &cfg.profiles[at];
    heading(dom, parent, &format!("Perfil «{}»", p.name));
    dom.add(
        parent,
        El::div().class("settings-note").text(
            "Un perfil es un servicio con su clave. Los campos de esta página son los del perfil \
             elegido arriba; el copiloto usa el activo.",
        ),
    );
    heading(dom, parent, "Conexión");
    let ctl = row(dom, parent, "Nombre", "Cómo se llama en la lista y en el panel del copiloto.");
    input(dom, ctl, &format!("ai.p:name:{at}"), &p.name, ui.edit.as_ref(), Some("Mi perfil"));
    let ctl = row(
        dom,
        parent,
        "Proveedor",
        "Elegir un preset completa la URL y un modelo típico; «Personalizado» deja los tuyos.",
    );
    dropdown(dom, ctl, ui, &format!("ai.preset:{at}"), p.preset().label());
    let ctl = row(dom, parent, "URL base", "Origen de la API, con o sin su /v1.");
    input(
        dom,
        ctl,
        &format!("ai.p:base_url:{at}"),
        &p.base_url,
        ui.edit.as_ref(),
        Some("https://api.deepseek.com"),
    );
    // The model is picked from a list, the way the provider is: the field appears only while the
    // reader writes one that is not on it. Typing a model from memory was the one field of this
    // panel that could only be guessed.
    let editing_model = ui.edit.as_ref().is_some_and(|e| e.key == format!("ai.p:model:{at}"));
    let ctl = row(
        dom,
        parent,
        "Modelo",
        if editing_model {
            "Enter lo aplica; Esc lo cancela."
        } else {
            "El nombre tal como lo espera el proveedor: elegilo de la lista o escribí otro."
        },
    );
    if editing_model {
        input(dom, ctl, &format!("ai.p:model:{at}"), &p.model, ui.edit.as_ref(), Some("deepseek-v4.1-flash"));
    } else {
        dropdown(dom, ctl, ui, &format!("ai.model:{at}"), &p.model);
    }
    // What the provider says it serves, asked for on demand: the list is the source of truth for
    // the spelling of a model, which is where a hand-written name usually goes wrong.
    let listing = app.ai_models.pending_for(&p.name);
    let ctl = row(
        dom,
        parent,
        "Modelos del proveedor",
        "Se consultan por API con la clave cargada. Sin ninguno habilitado, el panel acepta cualquier \
         modelo que el proveedor sirva.",
    );
    if listing {
        dom.add(ctl, El::div().class("setting-value").text("Consultando…"));
    } else {
        button(dom, ctl, "Consultar", format!("settings:ai-models:{at}"), false);
        if let Some(err) = &app.ai_models.error {
            dom.add(ctl, El::div().class("setting-value").text(err.clone()));
        } else if app.ai_models.profile == p.name && !app.ai_models.list.is_empty() {
            let n = app.ai_models.list.len();
            dom.add(
                ctl,
                El::div().class("setting-value").text(format!("{n} modelo{}", if n == 1 { "" } else { "s" })),
            );
        }
    }
    if app.ai_models.profile == p.name && !app.ai_models.list.is_empty() {
        let listed = app.ai_models.list.clone();
        for m in &listed {
            let on = p.enabled.is_empty() || p.enabled.iter().any(|e| e == m);
            let ctl = row(dom, parent, m, "");
            if p.model == *m {
                dom.add(ctl, El::div().class("setting-value").text("Por defecto"));
            } else {
                button(dom, ctl, "Predeterminar", format!("settings:ai-default-model:{at}:{m}"), false);
            }
            toggle(dom, ctl, on, format!("settings:ai-toggle-model:{at}:{m}"));
        }
    }
    let ctl = row(
        dom,
        parent,
        "Clave de API",
        "Se guarda en .obsidian/app.json y no se muestra en claro. Sin clave el panel no envía.",
    );
    masked_input(
        dom,
        ctl,
        &format!("ai.p:api_key:{at}"),
        !p.api_key.trim().is_empty(),
        ui.edit.as_ref(),
        "Sin clave",
    );
    let ctl = row(dom, parent, "Tiempo de espera", "Segundos antes de cortar la conexión (1 a 600).");
    input(dom, ctl, &format!("ai.p:timeout_s:{at}"), &p.timeout_s.to_string(), ui.edit.as_ref(), Some("30"));
    heading(dom, parent, "Instrucciones");
    let ctl = row(
        dom,
        parent,
        "Prompt del sistema",
        "Instrucciones de este perfil. Vacío usa el prompt predeterminado.",
    );
    input(dom, ctl, &format!("ai.p:system_prompt:{at}"), &p.system_prompt, ui.edit.as_ref(), None);
    // A starting point for the prompt: picking one writes the text, which stays editable.
    let preset = crate::ai::PROMPT_PRESETS
        .iter()
        .enumerate()
        .find(|(i, _)| crate::ai::preset_prompt(*i).is_some_and(|t| t.trim() == p.system_prompt.trim()))
        .map_or("Personalizado", |(_, (label, _))| *label);
    let ctl = row(
        dom,
        parent,
        "Plantilla del prompt",
        "Escribe el texto del prompt; después se puede editar a mano.",
    );
    dropdown(dom, ctl, ui, &format!("ai.prompt:{at}"), preset);
    // The skills: standing instructions that ride along with every question of this profile.
    heading(dom, parent, "Skills del copiloto");
    dom.add(
        parent,
        El::div().class("settings-note").text(
            "Cada skill agrega instrucciones fijas al mensaje de sistema de este perfil. Se combinan \
             entre sí y con el prompt de arriba.",
        ),
    );
    for (id, label, text) in crate::ai::SKILLS {
        let ctl = row(dom, parent, label, text);
        let on = p.skills.iter().any(|s| s == id);
        toggle(dom, ctl, on, format!("settings:ai-skill:{at}:{id}"));
    }
}

/// Whether the settings search text names something of Ajustes → Calendario.
fn calendar_matches(needle: &str) -> bool {
    ["calendario", "ical", "google", "ics", "eventos", "agenda", "url", "dirección"]
        .iter()
        .any(|w| w.contains(needle) || needle.contains(w))
        || category_matches(needle, Section::Calendar)
}

/// Ajustes → Calendario: the Google address, in the same masked field the API key uses, with a
/// button that proves it works, and the one toggle the pane reads.
fn calendar_view(app: &App, dom: &mut Dom, parent: NodeId, ui: &SettingsUi) {
    dom.add(
        parent,
        El::div().class("settings-note").text(
            "Google Calendar → Configuración → Integrar calendario → «Dirección secreta en formato iCal».",
        ),
    );
    dom.add(
        parent,
        El::div().class("settings-note").text(
            "Se pega una vez: MetMind la consulta sola, sin OAuth y sin credenciales. \
             También se leen los archivos .ics que estén en la bóveda.",
        ),
    );
    let url = app.config.app.str("cal.ical_url").unwrap_or_default().trim().to_string();
    let ctl = row(
        dom,
        parent,
        "Dirección iCal de Google",
        "Se guarda en .obsidian/app.json y no se muestra en claro. Los eventos de Google son de solo lectura.",
    );
    masked_input(dom, ctl, "cal.ical_url", !url.is_empty(), ui.edit.as_ref(), "Sin dirección");
    button(dom, ctl, "Probar", "settings:cal-test".into(), false);
    let ctl = row(dom, parent, "Eventos del calendario", "Lo que la última consulta encontró, y cuándo fue.");
    let status = match (app.calendar.fetched_ms, &app.calendar.error) {
        (_, Some(error)) => error.clone(),
        (0, None) if url.is_empty() => "Sin dirección configurada".to_string(),
        (0, None) => "Todavía sin consultar".to_string(),
        (ms, None) => {
            let secs = ms / 1000;
            let (_, _, _, h, m, _, _) = crate::datetime::local(secs);
            format!("Actualizado hoy a las {h:02}:{m:02}")
        }
    };
    dom.add(ctl, El::div().class("setting-value").text(status));
    items_view(app, dom, parent, ui, Section::Calendar, "", false);
    dom.add(
        parent,
        El::div().class("settings-note").text(
            "MetMind nunca escribe en Google: con la dirección iCal el calendario es de solo lectura.",
        ),
    );
}

/// The settings window, drawn over everything else. The status bar is painted over the bottom
/// edge of the window, so the panel carries that height as a bottom margin: it ends up centered
/// on what the reader sees, while the veil behind it still covers the whole window.
pub fn modal(app: &App, dom: &mut Dom) {
    let Some(ui) = &app.settings else { return };
    let t = app.anims.t("settings");
    let backdrop = El::div().class("modal-container mod-dim").action("settings:close");
    // The panel ends where the window's footer begins: the status bar, and the navigation over
    // it in a compact window.
    let single = app.window_w < crate::view::SETTINGS_SINGLE_W;
    // The panel ends where the window's footer begins: the status bar, and the navigation over
    // it in a compact window.
    let footer = if app.compact { crate::view::NAV_H } else { crate::view::STATUS_BAR_H };
    let mut style = if single {
        // A phone gets the whole screen: a card floating on a 360 px window wastes the room the
        // categories and the rows need, and reads as a dialog on top of another app.
        String::from("width: 100%; height: 100%; margin: 0; border-radius: 0; border: none; ")
    } else {
        format!("margin-bottom: {footer:.0}px; ")
    };
    if !single {
        // The panel asks for 760 px, which is more than a small window has: it takes the height
        // the window can give, so it never sticks out of the top with its bar cut.
        let room = (app.window_h - footer - 16.0).max(180.0);
        style.push_str(&format!("height: {:.0}px; ", room.min(760.0)));
    }
    if t < 1.0 {
        style.push_str(&format!("margin-top: {:.1}px; opacity: {:.2}; ", 14.0 * (1.0 - t), t));
    }
    // A short window (a phone held sideways, a split pane) keeps the seven categories reachable:
    // the descriptions fold away and the rows get tighter.
    let modal = El::div()
        .class("modal mod-settings")
        .class_if(app.window_h < 640.0, "is-short")
        .style(&style)
        .action("settings:noop");
    let backdrop = dom.add(0, backdrop);
    let modal = dom.add(backdrop, modal);

    let bar = dom.add(modal, El::div().class("settings-topbar"));
    if single && ui.page {
        let back = dom.add(bar, El::div().class("settings-back").action("settings:back"));
        dom.nodes[back].el.attrs.push(("aria-label".into(), "Volver a las categorías".into()));
        dom.add(back, icons::el("chevron-right").class("settings-back-icon"));
    }
    dom.add(bar, El::div().class("settings-topbar-title").text("Ajustes"));
    let search_box = dom.add(bar, El::div().class("settings-search"));
    dom.add(search_box, icons::el("search").class("settings-search-icon"));
    let search =
        ui.edit.as_ref().filter(|e| e.key == "search").map_or(ui.search.as_str(), |e| e.buf.as_str());
    // On a phone the field says one word: the icon and the label carry the meaning, and the
    // placeholder was the only text left when the row folded.
    input(
        dom,
        search_box,
        "search",
        search,
        ui.edit.as_ref(),
        Some(if app.compact { "Buscar" } else { "Buscar ajustes…" }),
    );
    // The hint only says how to close: Ctrl+, is what opens this window, and it is in the
    // command list and the ribbon already.
    // On a phone the topbar has no room for the hint: the search field keeps its width and the
    // close button stays reachable.
    if app.window_w >= 560.0 {
        dom.add(bar, El::div().class("settings-topbar-hint").text("Esc cierra"));
    }
    let close = dom.add(
        bar,
        El::div()
            .class("settings-topbar-close")
            .attr("aria-label", "Cerrar ajustes")
            .action("settings:close"),
    );
    dom.add(close, icons::el("x"));

    let body = dom.add(modal, El::div().class("settings-body"));
    // A phone-sized panel shows the list, or the page with the list behind it.
    let page_open = ui.page || !ui.search.trim().is_empty();
    if !single {
        // Two columns: the list beside the page.
        let tabs = dom.add(body, El::div().class("vertical-tab-header"));
        category_list(app, dom, tabs, ui);
    } else if !page_open {
        // One screen: the list, alone.
        let tabs = dom.add(body, El::div().class("vertical-tab-header is-single"));
        category_list(app, dom, tabs, ui);
        let _ = TrashMode::Vault;
        return;
    }

    let container = dom.add(body, El::div().class("vertical-tab-content-container"));
    let needle = search.trim().to_lowercase();
    if !needle.is_empty() {
        let results = ITEMS.iter().filter(|i| matches(&needle, i.name, i.desc)).count();
        search_header(dom, container, search.trim(), results);
    } else if !(ui.section == Section::Plugins && ui.plugin.is_some()) {
        section_header(dom, container, ui.section);
    }
    let content = dom.add(container, El::div().class("vertical-tab-content").id("settings-content"));
    if !needle.is_empty() {
        search_view(app, dom, content, ui, &needle);
    } else {
        match ui.section {
            Section::Appearance => appearance_view(app, dom, content, ui, true),
            Section::Editor => items_view(app, dom, content, ui, Section::Editor, "", false),
            Section::Calendar => calendar_view(app, dom, content, ui),
            Section::Pen => pen_view(app, dom, content),
            Section::Ai => ai_view(app, dom, content, ui),
            Section::Plugins => plugins_view(app, dom, content, ui, ""),
            Section::Advanced => advanced_view(app, dom, content, ui, ""),
        }
    }
    let _ = TrashMode::Vault;
}

/// Select all, copy, cut, paste and the word-wise deletes of a field being edited. Returns the
/// notice to show when the clipboard is out of reach.
fn field_clipboard(e: &mut FieldEdit, key: &str) -> Option<String> {
    let word = key.to_lowercase();
    match word.as_str() {
        // Select all, so the next thing typed or pasted replaces the field.
        "a" => {
            e.anchor = Some(0);
            e.caret = e.buf.chars().count();
        }
        "c" | "x" => {
            let n = e.buf.chars().count();
            let range = e.selection().or_else(|| (n > 0).then_some((0, n)));
            if let Some((a, b)) = range {
                let text: String = e.chars()[a..b].iter().collect();
                if let Err(err) = crate::clipboard::set(&text) {
                    return Some(format!("No se pudo copiar: {err}"));
                }
                // Cutting empties what it copies, which is how a whole key gets replaced.
                if word == "x" {
                    e.anchor = Some(a);
                    e.caret = b;
                    e.backspace();
                }
            }
        }
        "v" => {
            return match crate::clipboard::get_paste() {
                Ok(crate::clipboard::Paste::Text(t)) => {
                    e.insert(&t);
                    None
                }
                Ok(_) => Some("El portapapeles no tiene texto".to_string()),
                Err(err) => Some(format!("No se pudo leer el portapapeles: {err}")),
            }
        }
        // Ctrl+Backspace erases the word before the caret, Ctrl+Delete the one after.
        "backspace" | "delete" => {
            let left = word == "backspace";
            let chars = e.chars();
            let mut at = e.caret.min(chars.len());
            if left {
                while at > 0 && chars[at - 1].is_whitespace() {
                    at -= 1;
                }
                while at > 0 && !chars[at - 1].is_whitespace() {
                    at -= 1;
                }
                e.anchor = Some(at);
                e.caret = e.caret.min(chars.len());
            } else {
                while at < chars.len() && chars[at].is_whitespace() {
                    at += 1;
                }
                while at < chars.len() && !chars[at].is_whitespace() {
                    at += 1;
                }
                e.anchor = Some(e.caret.min(chars.len()));
                e.caret = at;
            }
            e.backspace();
        }
        _ => {}
    }
    None
}

/// The caret keys of a field: the arrows, Home, End and the two deletes, dragging the selection
/// along while Shift is down.
fn field_caret(e: &mut FieldEdit, key: &Key) {
    match key.key.as_str() {
        "Backspace" => e.backspace(),
        "Delete" => e.delete(),
        "ArrowLeft" => {
            let to = e.selection().map_or(e.caret.saturating_sub(1), |(a, _)| a);
            e.move_caret(to, key.shift);
        }
        "ArrowRight" => {
            let len = e.buf.chars().count();
            let at = e.selection().map_or(e.caret + 1, |(_, b)| b);
            e.move_caret(at.min(len), key.shift);
        }
        "Home" => e.move_caret(0, key.shift),
        "End" => {
            let len = e.buf.chars().count();
            e.move_caret(len, key.shift);
        }
        _ => {}
    }
}

/// Whether the settings search text names something of Ajustes → Lápiz.
fn pen_matches(needle: &str) -> bool {
    let words = ["lapiz", "lápiz", "tableta", "tablet", "presion", "presión", "evdev", "xp-pen"];
    words.iter().any(|w| needle.contains(w))
        || matches(needle, "Lápiz", "Tableta de dibujo: presión del lápiz, goma y diagnóstico.")
}

/// Ajustes → Lápiz: what the machine has, what it reports right now, and the way out when the
/// device cannot be read.
fn pen_view(app: &App, dom: &mut Dom, parent: NodeId) {
    let pen = &app.pen;
    let ctl = row(
        dom,
        parent,
        "Tableta",
        "Un lápiz que reporta presión dibuja trazos de ancho variable en los tableros.",
    );
    let state = match (&pen.device, pen.connected()) {
        (Some(dev), true) => format!("Conectada: {}", dev.name),
        (Some(dev), false) => format!("{} (sin permiso de lectura)", dev.name),
        (None, _) => "No se detectó ninguna tableta".to_string(),
    };
    dom.add(ctl, El::div().class("setting-status").text(state));
    button(dom, ctl, "Buscar de nuevo", "pen:refresh".into(), false);

    let ctl = row(
        dom,
        parent,
        "Usar la presión",
        "Apagado, el trazo mantiene el grosor elegido aunque aprietes más.",
    );
    let on = app.config.app.bool("pen.pressure", true);
    toggle(dom, ctl, on, "pen:toggle".to_string());

    let ctl = row(dom, parent, "Presión ahora mismo", "Pasá el lápiz por la tableta: la barra se mueve.");
    let level = if pen.connected() { pen.pressure } else { 0.0 };
    let bar = dom.add(ctl, El::div().class("pen-meter"));
    dom.add(bar, El::div().class("pen-meter-fill").style(&format!("width: {:.0}%", level * 100.0)));
    dom.add(
        ctl,
        El::div().class("setting-status").text(if pen.enabled {
            format!("{:.0} %", level * 100.0)
        } else {
            "apagada".to_string()
        }),
    );

    if let Some(error) = &pen.error {
        dom.add(parent, El::div().class("settings-note mod-warning").text(error.clone()));
    }
    let found = pen.devices();
    if !found.is_empty() {
        let mut lines = String::new();
        for device in &found {
            lines.push_str(&format!("{}  ·  {}\n", device.path.display(), device.name));
        }
        dom.add(parent, El::div().class("settings-note").text(lines.trim_end().to_string()));
    }
    dom.add(
        parent,
        El::div()
            .class("settings-note")
            .text("Para probar la tableta sin abrir la app: scripts/pen-probe.sh"),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotkey_json_uses_vault_names() {
        let k = Key::parse("Ctrl+Shift+h").unwrap();
        assert_eq!(hotkey_json(&k), json!([{ "modifiers": ["Mod", "Shift"], "key": "H" }]));
        let k = Key::parse("Alt+ArrowUp").unwrap();
        assert_eq!(hotkey_json(&k), json!([{ "modifiers": ["Alt"], "key": "ArrowUp" }]));
    }

    #[test]
    fn items_have_unique_keys() {
        let mut keys: Vec<_> = ITEMS.iter().map(|i| i.key).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), ITEMS.len());
    }

    #[test]
    fn field_editing_moves_the_caret_and_replaces_the_selection() {
        let mut e = FieldEdit::new("k", "abc");
        assert_eq!(e.caret, 3);
        e.insert("d");
        assert_eq!(e.buf, "abcd");
        e.backspace();
        assert_eq!(e.buf, "abc");
        e.move_caret(1, false);
        e.insert("X");
        assert_eq!(e.buf, "aXbc");
        // Select all and type over it: the whole field goes.
        e.anchor = Some(0);
        e.caret = e.buf.chars().count();
        assert_eq!(e.selection(), Some((0, 4)));
        e.insert("z");
        assert_eq!((e.buf.as_str(), e.caret), ("z", 1));
        // A multi-byte character is one step and never splits in half.
        let mut e = FieldEdit::new("k", "año");
        e.move_caret(1, false);
        e.backspace();
        assert_eq!(e.buf, "ño");
        e.delete();
        assert_eq!(e.buf, "o");
    }

    #[test]
    fn field_view_keeps_the_caret_visible() {
        let mut e = FieldEdit::new("k", "0123456789");
        assert!(e.view(4).ends_with('\u{258f}'), "{} ", e.view(4));
        e.move_caret(0, false);
        let start = e.view(4);
        assert!(start.starts_with('\u{258f}'), "{start}");
        e.move_caret(5, false);
        let mid = e.view(4);
        assert!(mid.contains('\u{258f}') && mid.starts_with('\u{2026}'), "{mid}");
    }

    #[test]
    fn field_select_all_marks_the_whole_value() {
        let mut e = FieldEdit::new("k", "sk-live-1234");
        assert_eq!(field_clipboard(&mut e, "a"), None);
        assert_eq!(e.selection(), Some((0, 12)));
        // Typing over a selection replaces it, which is how a key is swapped.
        e.insert("nueva");
        assert_eq!((e.buf.as_str(), e.caret), ("nueva", 5));
    }

    #[test]
    fn shifting_the_caret_selects() {
        let mut e = FieldEdit::new("k", "hello");
        e.move_caret(2, true);
        assert_eq!(e.selection(), Some((2, 5)));
        e.move_caret(1, false);
        assert_eq!(e.selection(), None);
        assert_eq!(e.caret, 1);
    }
}
