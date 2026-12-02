//! MetMind (Rune) — fase 1.5: lectura con inline y tablas.

#![forbid(unsafe_code)]

use rune::tok::{self, type_, Theme};
use rune::{col, row, text, AppSpec, Cx, El, ScrollSpec, TextStyle};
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
    files: Vec<String>,
    title: String,
    blocks: Vec<Block>,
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

/// Wikilinks a su etiqueta y fuera los marcadores de énfasis: lo que un lector quiere ver.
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
    // El pipe de un wikilink dentro de una tabla viene escapado (\|): no separa celdas.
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

fn load() -> State {
    let mut found = Vec::new();
    notes(&vault(), &mut found);
    found.sort_by(|a, b| a.0.cmp(&b.0));
    let files: Vec<String> = found.iter().take(40).map(|(n, _)| n.clone()).collect();
    let (title, blocks) = found
        .iter()
        .find(|(n, _)| n == "00-Inicio.md")
        .or_else(|| found.first())
        .map(|(n, p)| {
            let text = std::fs::read_to_string(p).unwrap_or_default();
            (n.trim_end_matches(".md").to_string(), parse(&text))
        })
        .unwrap_or_else(|| ("MetMind".to_string(), Vec::new()));
    State { files, title, blocks }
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
    let mut side = col().size(260.0, 720.0).padding(14.0).gap(3.0).fill(t.card);
    side = side.child(text("metmind").font(type_::SECTION).color(t.text_secondary));
    for (i, f) in s.files.iter().enumerate() {
        side = side.child(text(f.clone()).color(if i == 0 { t.text } else { t.text_secondary }));
    }
    let mut body = col().w(780.0).gap(10.0);
    body = body.child(text(s.title.clone()).font(heading(30.0)).color(t.text));
    for b in &s.blocks {
        body = body.child(block_widget(b, &t));
    }
    let mut page = col().w(820.0).h(720.0).padding(40.0).scroll(ScrollSpec { stick_bottom: false });
    page = page.child(body);
    row().size(1100.0, 720.0).fill(t.bg).child(side).child(page)
}

fn initial() -> State {
    load()
}

fn main() {
    rune::run(AppSpec::<State> {
        scenes: &[],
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
}
