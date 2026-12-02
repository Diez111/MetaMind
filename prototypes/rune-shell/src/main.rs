//! MetMind (Rune) — fase 2: tabs, sidebar plegable y barra de estado.

#![forbid(unsafe_code)]

use rune::tok::{self, type_, Theme};
use rune::{col, row, text, text_input, AppSpec, Cx, El, ScrollSpec, TextEdit, TextStyle};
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
    let mut st = State { files, side: true, ..State::default() };
    let start = st.files.iter().position(|(n, _)| n == "00-Inicio.md").unwrap_or(0);
    st.open(start);
    st
}

fn heading(size: f32) -> TextStyle {
    TextStyle::new(size, 700.0)
}

fn block_widget(b: &Block, t: &Theme) -> El {
    match b {
        Block::H(1, s) => text(s.clone()).w(760.0).wrap().font(heading(30.0)).color(t.text),
        Block::H(2, s) => text(s.clone()).w(760.0).wrap().font(heading(22.0)).color(t.text),
        Block::H(_, s) => text(s.clone()).w(760.0).wrap().font(heading(16.0)).color(t.text),
        Block::P(s) => text(s.clone()).w(740.0).wrap().font(TextStyle::new(14.0, 400.0)).color(t.text),
        Block::Item(s) => row()
            .gap(8.0)
            .child(text("•").font(TextStyle::new(14.0, 400.0)).color(t.text_secondary))
            .child(text(s.clone()).w(720.0).wrap().font(TextStyle::new(14.0, 400.0)).color(t.text)),
        Block::Quote(s) => text(format!("│  {s}")).w(740.0).wrap().font(TextStyle::new(13.5, 400.0)).color(t.text_secondary),
        Block::Code(s) => col()
            .w(740.0)
            .padding(12.0)
            .fill(t.control_track)
            .child(text(s.clone()).w(716.0).wrap().font(TextStyle::new(12.0, 400.0)).color(t.text_secondary)),
        Block::Table(rows) => {
            let cols = rows.iter().map(|r| r.len()).max().unwrap_or(1).max(1);
            let w = 740.0 / cols as f32;
            let mut table = col().w(740.0).gap(3.0);
            for (i, r) in rows.iter().enumerate() {
                let mut line = row().w(740.0).gap(4.0);
                for c in 0..cols {
                    let cell = r.get(c).cloned().unwrap_or_default();
                    let style = TextStyle::new(12.5, if i == 0 { 600.0 } else { 400.0 });
                    let color = if i == 0 { t.text } else { t.text_secondary };
                    line = line.child(text(cell).w(w - 4.0).wrap().font(style).color(color));
                }
                table = table.child(line);
            }
            table
        }
    }
}

fn view(s: &State, _: &mut Cx<State>) -> El {
    let t = tok::theme(true);
    // Barra de pestañas: el botón de archivos, una pestaña por nota abierta y nada más.
    let mut tabs = row().w_full().h(34.0).gap(2.0).padding(8.0).fill(t.card);
    tabs = tabs.child(
        text("☰")
            .font(TextStyle::new(14.0, 500.0))
            .color(t.text_secondary)
            .on_press(|s: &mut State| s.side = !s.side),
    );
    tabs = tabs.child(
        text(if s.editing { "👁" } else { "✎" })
            .font(TextStyle::new(14.0, 500.0))
            .color(t.text_secondary)
            .on_press(|s: &mut State| s.editing = !s.editing),
    );
    for (i, idx) in s.tabs.iter().enumerate() {
        let name = s.files[*idx].0.trim_end_matches(".md").to_string();
        let color = if i == s.active { t.text } else { t.text_secondary };
        tabs = tabs.child(text(name).color(color).on_press(move |s: &mut State| s.active = i));
    }

    let mut body = row().w_full().h(662.0).fill(t.bg);
    if s.side {
        let mut side = col().size(260.0, 662.0).padding(14.0).gap(3.0).fill(t.card);
        side = side.child(text("metmind").font(type_::SECTION).color(t.text_secondary));
        for (i, (name, _)) in s.files.iter().enumerate() {
            let color = if s.tabs.get(s.active).copied() == Some(i) { t.text } else { t.text_secondary };
            side = side.child(
                text(name.clone()).color(color).on_press(move |s: &mut State| s.open(i)),
            );
        }
        let mut scroller = col().size(260.0, 662.0).scroll(ScrollSpec { stick_bottom: false });
        scroller = scroller.child(side);
        body = body.child(scroller);
    }
    let mut page = col().w(780.0).h(662.0).padding(40.0);
    if s.editing {
        // Modo fuente: el texto crudo con caret, y cada cambio se escribe en disco.
        let field = text_input(&s.edit, TextStyle::new(14.0, 400.0))
            .on_edit(|s: &mut State| &mut s.edit)
            .on_input_change(|s: &mut State, _tx| {
                s.words = s.edit.text.split_whitespace().count();
                if let Some(p) = &s.path {
                    let _ = std::fs::write(p, &s.edit.text);
                }
            })
            .w(740.0)
            .h(580.0)
            .padding(12.0)
            .fill(t.card)
            .color(t.text);
        page = page.child(field);
    } else {
        let mut doc = col().w(740.0).gap(10.0);
        doc = doc.child(text(s.title.clone()).font(heading(30.0)).color(t.text));
        for b in &s.blocks {
            doc = doc.child(block_widget(b, &t));
        }
        page = page.child(doc);
    }
    let page = page.scroll(ScrollSpec { stick_bottom: false });
    body = body.child(page);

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

    col().size(1100.0, 720.0).child(tabs).child(body).child(status)
}

fn initial() -> State {
    load()
}

fn main() {
    rune::run(AppSpec::<State> {
        scenes: &[("edit", |s: &mut State| s.editing = true)],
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
}
