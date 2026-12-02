//! MetMind (Rune) — fase 4: ajustes (tema, tipografía, ancho de línea) con persistencia.

#![forbid(unsafe_code)]

use rune::tok::{self, type_, Theme};
use rune::{col, row, text, text_input, Align, AppSpec, Cx, El, ScrollSpec, TextEdit, TextStyle};
use std::path::PathBuf;

#[derive(Clone, Debug)]
enum Block {
    H(usize, String),
    P(String),
    Item(String),
    Quote(String),
    Code(String),
    Table(Vec<Vec<String>>),
}

#[derive(Clone, Default)]
struct State {
    files: Vec<(String, PathBuf)>,
    tabs: Vec<usize>,
    active: usize,
    title: String,
    blocks: Vec<Block>,
    words: usize,
    side: bool,
    editing: bool,
    edit: TextEdit,
    path: Option<PathBuf>,
    prefs: Prefs,
    settings: bool,
}

fn vault() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    PathBuf::from(home).join("Documentos").join("vault").join("metmind")
}

fn notes(dir: &std::path::Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            notes(&p, out);
        } else if p.extension().is_some_and(|x| x == "md") {
            out.push((p.file_name().unwrap_or_default().to_string_lossy().to_string(), p));
        }
        if out.len() > 60 {
            return;
        }
    }
}

fn inline(s: &str) -> String {
    let src = s.replace("![[", "[[");
    let mut out = String::new();
    let mut rest = src.as_str();
    loop {
        if let Some(i) = rest.find("[[") {
            let (a, b) = rest.split_at(i);
            out.push_str(a);
            let tail = &b[2..];
            if let Some(j) = tail.find("]]") {
                let inner = &tail[..j];
                let label = inner.rsplit('|').next().unwrap_or(inner);
                out.push_str(label);
                rest = &tail[j + 2..];
                continue;
            }
        }
        out.push_str(rest);
        break;
    }
    out.replace("**", "").replace("__", "").replace('\u{60}', "")
}

fn cells(line: &str) -> Vec<String> {
    let t = line.trim().trim_matches('|');
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut esc = false;
    for c in t.chars() {
        if esc {
            cur.push(c);
            esc = false;
            continue;
        }
        match c {
            '\\' => esc = true,
            '|' => {
                out.push(inline(cur.trim()));
                cur.clear();
            }
            _ => cur.push(c),
        }
    }
    out.push(inline(cur.trim()));
    out
}

fn is_separator(line: &str) -> bool {
    let t = line.trim();
    t.starts_with('|') && t.chars().all(|c| matches!(c, '|' | '-' | ':' | ' '))
}

fn parse(text: &str) -> Vec<Block> {
    let mut out = Vec::new();
    let mut para = String::new();
    let mut code: Option<String> = None;
    let mut table: Vec<Vec<String>> = Vec::new();
    let mut front = false;
    let mut first = true;
    let flush = |para: &mut String, out: &mut Vec<Block>| {
        let t = para.trim();
        if !t.is_empty() {
            out.push(Block::P(inline(t)));
        }
        para.clear();
    };
    let flush_table = |table: &mut Vec<Vec<String>>, out: &mut Vec<Block>| {
        if !table.is_empty() {
            out.push(Block::Table(std::mem::take(table)));
        }
    };
    for line in text.lines() {
        if line.trim_start().starts_with("\u{60}\u{60}\u{60}") {
            if let Some(c) = code.take() {
                out.push(Block::Code(c.trim_end().to_string()));
            } else {
                flush(&mut para, &mut out);
                flush_table(&mut table, &mut out);
                code = Some(String::new());
            }
            continue;
        }
        if let Some(c) = code.as_mut() {
            c.push_str(line);
            c.push('\n');
            continue;
        }
        if first && line.trim() == "---" {
            front = true;
            first = false;
            continue;
        }
        first = false;
        if front {
            if line.trim() == "---" {
                front = false;
            }
            continue;
        }
        let t = line.trim_end();
        if t.trim().starts_with('|') {
            flush(&mut para, &mut out);
            if is_separator(t) {
                continue;
            }
            table.push(cells(t));
            continue;
        }
        flush_table(&mut table, &mut out);
        if t.trim().is_empty() {
            flush(&mut para, &mut out);
            continue;
        }
        if let Some(rest) = t.strip_prefix('#') {
            flush(&mut para, &mut out);
            let level = 1 + rest.chars().take_while(|c| *c == '#').count();
            let title = inline(rest.trim_start_matches('#').trim());
            if !title.is_empty() {
                out.push(Block::H(level, title));
            }
            continue;
        }
        if let Some(rest) = t.trim_start().strip_prefix("> ") {
            flush(&mut para, &mut out);
            out.push(Block::Quote(inline(rest.trim())));
            continue;
        }
        if let Some(rest) = t.trim_start().strip_prefix("- ") {
            flush(&mut para, &mut out);
            out.push(Block::Item(inline(rest.trim())));
            continue;
        }
        if let Some(rest) = t.trim_start().strip_prefix("* ") {
            flush(&mut para, &mut out);
            out.push(Block::Item(inline(rest.trim())));
            continue;
        }
        if para.is_empty() {
            para.push_str(t.trim());
        } else {
            para.push(' ');
            para.push_str(t.trim());
        }
    }
    flush(&mut para, &mut out);
    flush_table(&mut table, &mut out);
    if let Some(c) = code {
        out.push(Block::Code(c.trim_end().to_string()));
    }
    out
}

impl State {
    fn open(&mut self, idx: usize) {
        let Some((name, path)) = self.files.get(idx).cloned() else { return };
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        self.words = text.split_whitespace().count();
        self.edit = TextEdit::new(&text);
        self.path = Some(path.clone());
        self.title = name.trim_end_matches(".md").to_string();
        self.blocks = parse(&text);
        if let Some(pos) = self.tabs.iter().position(|i| *i == idx) {
            self.active = pos;
        } else {
            self.tabs.push(idx);
            self.active = self.tabs.len() - 1;
        }
    }
}

fn load() -> State {
    let mut files = Vec::new();
    notes(&vault(), &mut files);
    files.sort_by(|a, b| a.0.cmp(&b.0));
    files.truncate(60);
    let mut st = State { files, side: true, prefs: Prefs::load(), ..State::default() };
    let start = st.files.iter().position(|(n, _)| n == "00-Inicio.md").unwrap_or(0);
    st.open(start);
    st
}

fn heading(size: f32) -> TextStyle {
    TextStyle::new(size, 700.0)
}

/// Preferencias de lectura. Se guardan como clave=valor para no arrastrar dependencias.
#[derive(Clone, Debug, PartialEq)]
struct Prefs {
    light: bool,
    font: f32,
    line: f32,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs { light: false, font: 14.0, line: 740.0 }
    }
}

impl Prefs {
    fn parse(text: &str) -> Prefs {
        let mut p = Prefs::default();
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let v = v.trim();
            match k.trim() {
                "light" => p.light = v == "1" || v == "true",
                "font" => p.font = v.parse::<f32>().unwrap_or(14.0).clamp(11.0, 20.0),
                "line" => p.line = v.parse::<f32>().unwrap_or(740.0).clamp(560.0, 900.0),
                _ => {}
            }
        }
        p
    }

    fn config() -> PathBuf {
        let home = std::env::var("HOME").unwrap_or_default();
        PathBuf::from(home).join(".config").join("metmind").join("settings.conf")
    }

    fn load() -> Prefs {
        std::fs::read_to_string(Self::config()).map(|t| Self::parse(&t)).unwrap_or_default()
    }

    fn save(&self) {
        let p = Self::config();
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(
            &p,
            format!("light={}\nfont={}\nline={}\n", self.light as u8, self.font, self.line),
        );
    }
}

fn block_widget(b: &Block, t: &Theme, w: f32, fs: f32) -> El {
    let body = TextStyle::new(fs, 400.0);
    match b {
        Block::H(1, s) => text(s.clone()).w(w).wrap().font(heading(fs * 2.05)).color(t.text),
        Block::H(2, s) => text(s.clone()).w(w).wrap().font(heading(fs * 1.5)).color(t.text),
        Block::H(_, s) => text(s.clone()).w(w).wrap().font(heading(fs * 1.12)).color(t.text),
        Block::P(s) => text(s.clone()).w(w).wrap().font(body).color(t.text),
        Block::Item(s) => row()
            .gap(8.0)
            .child(text("•").font(body).color(t.text_secondary))
            .child(text(s.clone()).w(w - 20.0).wrap().font(body).color(t.text)),
        Block::Quote(s) => text(format!("│  {s}"))
            .w(w)
            .wrap()
            .font(TextStyle::new(fs * 0.96, 400.0))
            .color(t.text_secondary),
        Block::Code(s) => col()
            .w(w)
            .padding(12.0)
            .radius(8.0)
            .fill(t.control_track)
            .child(
                text(s.clone())
                    .w(w - 24.0)
                    .wrap()
                    .font(TextStyle::new(fs * 0.86, 400.0))
                    .color(t.text_secondary),
            ),
        Block::Table(rows) => {
            let cols = rows.iter().map(|r| r.len()).max().unwrap_or(1).max(1);
            let cw = w / cols as f32;
            let mut table = col().w(w).gap(3.0);
            for (i, r) in rows.iter().enumerate() {
                let mut line = row().w(w).gap(4.0);
                for c in 0..cols {
                    let cell = r.get(c).cloned().unwrap_or_default();
                    let style = TextStyle::new(fs * 0.9, if i == 0 { 600.0 } else { 400.0 });
                    let color = if i == 0 { t.text } else { t.text_secondary };
                    line = line.child(text(cell).w(cw - 4.0).wrap().font(style).color(color));
                }
                table = table.child(line);
            }
            table
        }
    }
}

fn pill(label: &str, on: bool, t: &Theme, dark: bool, f: impl Fn(&mut State) + 'static) -> El {
    text(label.to_string())
        .w(150.0)
        .h(30.0)
        .align(Align::Center)
        .align_y(Align::Center)
        .font(TextStyle::new(12.5, 550.0))
        .color(if on { t.bg } else { t.text_secondary })
        .fill(if on { tok::accent(1, dark) } else { t.control_track })
        .radius(7.0)
        .on_press(f)
}

fn step(label: &str, t: &Theme, f: impl Fn(&mut State) + 'static) -> El {
    text(label.to_string())
        .size(26.0, 26.0)
        .align(Align::Center)
        .align_y(Align::Center)
        .font(TextStyle::new(14.0, 500.0))
        .color(t.text)
        .fill(t.control_track)
        .radius(6.0)
        .on_press(f)
}

fn settings_view(s: &State, t: &Theme, dark: bool) -> El {
    let mut page = col().w_full().h(662.0).padding(44.0).gap(18.0).fill(t.bg);
    let mut head = row().w_full().gap(10.0);
    head = head.child(text("Ajustes").font(heading(26.0)).color(t.text));
    head = head.child(col().grow(1.0));
    head = head.child(
        text("✕")
            .size(28.0, 28.0)
            .align(Align::Center)
            .align_y(Align::Center)
            .font(TextStyle::new(15.0, 500.0))
            .color(t.text_secondary)
            .radius(6.0)
            .on_press(|s: &mut State| s.settings = false),
    );
    page = page.child(head);

    page = page.child(
        text("Apariencia")
            .font(TextStyle::new(11.0, 600.0))
            .color(t.text_secondary),
    );
    let mut seg = row().w(310.0).h(36.0).radius(9.0).fill(t.control_track).padding(3.0).gap(3.0);
    seg = seg.child(pill("Oscuro", !s.prefs.light, t, dark, |s: &mut State| {
        s.prefs.light = false;
        s.prefs.save();
    }));
    seg = seg.child(pill("Claro", s.prefs.light, t, dark, |s: &mut State| {
        s.prefs.light = true;
        s.prefs.save();
    }));
    page = page.child(seg);

    page = page.child(
        text("Lectura")
            .font(TextStyle::new(11.0, 600.0))
            .color(t.text_secondary),
    );

    let mut font_row = row().w(440.0).h(34.0).gap(8.0);
    font_row = font_row.child(
        text("Tamaño del texto")
            .grow(1.0)
            .font(TextStyle::new(13.5, 450.0))
            .color(t.text),
    );
    font_row = font_row.child(step("−", t, |s: &mut State| {
        s.prefs.font = (s.prefs.font - 1.0).max(11.0);
        s.prefs.save();
    }));
    font_row = font_row.child(
        text(format!("{:.0} px", s.prefs.font))
            .w(52.0)
            .align(Align::End)
            .align_y(Align::Center)
            .font(TextStyle::new(12.5, 500.0))
            .color(t.text_secondary),
    );
    font_row = font_row.child(step("+", t, |s: &mut State| {
        s.prefs.font = (s.prefs.font + 1.0).min(20.0);
        s.prefs.save();
    }));
    page = page.child(font_row);

    let mut line_row = row().w(440.0).h(34.0).gap(8.0);
    line_row = line_row.child(
        text("Ancho de línea")
            .grow(1.0)
            .font(TextStyle::new(13.5, 450.0))
            .color(t.text),
    );
    line_row = line_row.child(step("−", t, |s: &mut State| {
        s.prefs.line = (s.prefs.line - 40.0).max(560.0);
        s.prefs.save();
    }));
    line_row = line_row.child(
        text(format!("{:.0} px", s.prefs.line))
            .w(52.0)
            .align(Align::End)
            .align_y(Align::Center)
            .font(TextStyle::new(12.5, 500.0))
            .color(t.text_secondary),
    );
    line_row = line_row.child(step("+", t, |s: &mut State| {
        s.prefs.line = (s.prefs.line + 40.0).min(900.0);
        s.prefs.save();
    }));
    page = page.child(line_row);

    page = page.child(
        text("Bóveda")
            .font(TextStyle::new(11.0, 600.0))
            .color(t.text_secondary),
    );
    page = page.child(
        text(vault().display().to_string())
            .font(TextStyle::new(11.5, 400.0))
            .color(t.text_secondary),
    );

    page = page.child(col().grow(1.0));
    page = page.child(
        row().w_full().child(
            text("Restablecer")
                .padding(10.0)
                .radius(7.0)
                .fill(t.control_track)
                .font(TextStyle::new(12.0, 500.0))
                .color(t.text_secondary)
                .on_press(|s: &mut State| {
                    s.prefs = Prefs::default();
                    s.prefs.save();
                }),
        ),
    );
    page
}

fn view(s: &State, _: &mut Cx<State>) -> El {
    let dark = !s.prefs.light;
    let t = tok::theme(dark);
    let mut tabs = row().w_full().h(34.0).gap(2.0).padding(8.0).fill(t.card);
    tabs = tabs.child(
        text("☰")
            .size(20.0, 20.0)
            .align(Align::Center)
            .align_y(Align::Center)
            .font(TextStyle::new(14.0, 500.0))
            .color(t.text_secondary)
            .on_press(|s: &mut State| s.side = !s.side),
    );
    tabs = tabs.child(
        text(if s.editing { "👁" } else { "✎" })
            .size(20.0, 20.0)
            .align(Align::Center)
            .align_y(Align::Center)
            .font(TextStyle::new(14.0, 500.0))
            .color(if s.editing { t.text } else { t.text_secondary })
            .on_press(|s: &mut State| s.editing = !s.editing),
    );
    for (i, idx) in s.tabs.iter().enumerate() {
        let name = s.files[*idx].0.trim_end_matches(".md").to_string();
        let color = if i == s.active { t.text } else { t.text_secondary };
        tabs = tabs.child(
            text(name)
                .padding(4.0)
                .color(color)
                .on_press(move |s: &mut State| s.active = i),
        );
    }
    tabs = tabs.child(col().grow(1.0));
    tabs = tabs.child(
        text("⚙")
            .size(22.0, 20.0)
            .align(Align::Center)
            .align_y(Align::Center)
            .font(TextStyle::new(14.0, 500.0))
            .color(if s.settings { t.text } else { t.text_secondary })
            .on_press(|s: &mut State| s.settings = !s.settings),
    );

    let note_w = s.prefs.line;
    let body = if s.settings {
        settings_view(s, &t, dark)
    } else {
        let mut body = row().w_full().h(662.0).fill(t.bg);
        if s.side {
            let mut side = col().size(240.0, 662.0).padding(14.0).gap(3.0).fill(t.card);
            side = side.child(text("metmind").font(type_::SECTION).color(t.text_secondary));
            for (i, (name, _)) in s.files.iter().enumerate() {
                let color = if s.tabs.get(s.active).copied() == Some(i) { t.text } else { t.text_secondary };
                side = side.child(
                    text(name.clone())
                        .w(212.0)
                        .truncate()
                        .color(color)
                        .on_press(move |s: &mut State| s.open(i)),
                );
            }
            let mut scroller = col().size(240.0, 662.0).scroll(ScrollSpec { stick_bottom: false });
            scroller = scroller.child(side);
            body = body.child(scroller);
        }
        let mut page = col().w(note_w + 80.0).h(662.0).padding(40.0);
        if s.editing {
            // Modo fuente: el texto crudo con caret, y cada cambio se escribe en disco.
            let field = text_input(&s.edit, TextStyle::new(s.prefs.font, 400.0))
                .key("editor")
                .on_edit(|s: &mut State| &mut s.edit)
                .on_input_change(|s: &mut State, _tx| {
                    s.words = s.edit.text.split_whitespace().count();
                    if let Some(p) = &s.path {
                        let _ = std::fs::write(p, &s.edit.text);
                    }
                })
                .w(note_w)
                .h(580.0)
                .padding(12.0)
                .fill(t.card)
                .color(t.text);
            page = page.child(field);
        } else {
            let mut doc = col().w(note_w).gap(10.0);
            doc = doc.child(text(s.title.clone()).font(heading(s.prefs.font * 2.05)).color(t.text));
            for b in &s.blocks {
                doc = doc.child(block_widget(b, &t, note_w, s.prefs.font));
            }
            page = page.child(doc);
        }
        let page = page.scroll(ScrollSpec { stick_bottom: false });
        body = body.child(page);
        body
    };

    let tabs_txt = if s.tabs.len() == 1 {
        "1 pestaña".to_string()
    } else {
        format!("{} pestañas", s.tabs.len())
    };
    let status = row().w_full().h(24.0).padding(10.0).gap(12.0).fill(t.card).child(
        text(format!("{} palabras · {} notas · {tabs_txt}", s.words, s.files.len()))
            .font(TextStyle::new(11.0, 400.0))
            .color(t.text_secondary),
    );

    col()
        .size(1100.0, 720.0)
        .fill(t.bg)
        .child(tabs)
        .child(body)
        .child(status)
}

fn initial() -> State {
    load()
}

fn main() {
    rune::run(AppSpec::<State> {
        scenes: &[
            ("edit", |s: &mut State| s.editing = true),
            ("settings", |s: &mut State| s.settings = true),
            ("light", |s: &mut State| s.prefs.light = true),
            ("light-settings", |s: &mut State| {
                s.prefs.light = true;
                s.settings = true;
            }),
        ],
        ..AppSpec::new("MetMind", (1100.0, 720.0), initial, view)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_limpia() {
        assert_eq!(inline("[[Facultad/Nota|Nota]]"), "Nota");
        assert_eq!(inline("**negrita**"), "negrita");
    }

    #[test]
    fn tabla_se_parsea() {
        let b = parse("| a | b |\n|---|---|\n| 1 | 2 |\n");
        assert!(matches!(&b[0], Block::Table(rows) if rows.len() == 2 && rows[1][1] == "2"));
    }

    #[test]
    fn abrir_nota_la_pone_en_una_pestana() {
        let mut s = State { files: vec![("N.md".into(), PathBuf::from("/tmp/N.md"))], ..State::default() };
        std::fs::write("/tmp/N.md", "# Hola\n\ntexto\n").unwrap();
        s.open(0);
        assert_eq!(s.tabs.len(), 1);
        assert_eq!(s.title, "N");
        assert!(s.words > 0);
    }

    #[test]
    fn editor_pega_deshace_y_autoguarda() {
        use rune::{Env, Key, KeyEvent, Mods, Runtime};
        let p = std::env::temp_dir().join("metmind_edit_test.md");
        std::fs::write(&p, "hola").unwrap();
        let mut s = State { files: vec![("t.md".into(), p.clone())], ..State::default() };
        s.open(0);
        s.editing = true;
        let cmd = |k| KeyEvent { key: k, mods: Mods { cmd: true, ..Mods::default() } };
        let mut rt = Runtime::new(s, view, (1100.0, 720.0), Env::new(true, 3.0));
        rt.frame(0.0);
        let (x, y) = rt.find("editor").expect("campo de edición");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        rt.paste("mundo ");
        rt.frame(1.0 / 60.0);
        assert_ne!(rt.state.edit.text, "hola", "pegar inserta texto");
        rt.key(cmd(Key::Command('z')));
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.edit.text, "hola", "deshacer revierte el pegado");
        rt.key(cmd(Key::Command('a')));
        rt.frame(1.0 / 60.0);
        rt.paste("adios");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.edit.text, "adios", "seleccionar todo y pegar reemplaza");
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "adios", "el cambio se guarda en disco");
    }

    #[test]
    fn prefs_parsea_y_clampea() {
        let p = Prefs::parse("light=1\nfont=99\nline=100\n");
        assert!(p.light);
        assert_eq!(p.font, 20.0);
        assert_eq!(p.line, 560.0);
        let q = Prefs::parse("font=14\nline=740");
        assert!(!q.light);
        assert_eq!(q, Prefs::default());
    }
}
