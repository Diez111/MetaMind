//! MetMind (Rune) — fase 1: lectura con markdown renderizado.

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

/// Markdown de bloque a una lista de bloques. Lo que no entiende, lo deja como párrafo.
fn parse(text: &str) -> Vec<Block> {
    let mut out = Vec::new();
    let mut para = String::new();
    let mut code: Option<String> = None;
    let mut front = false;
    let mut first = true;
    let flush = |para: &mut String, out: &mut Vec<Block>| {
        let t = para.trim();
        if !t.is_empty() {
            out.push(Block::P(t.to_string()));
        }
        para.clear();
    };
    for line in text.lines() {
        if line.trim_start().starts_with("\u{60}\u{60}\u{60}") {
            if let Some(c) = code.take() {
                out.push(Block::Code(c.trim_end().to_string()));
            } else {
                flush(&mut para, &mut out);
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
        if t.trim().is_empty() {
            flush(&mut para, &mut out);
            continue;
        }
        if let Some(rest) = t.strip_prefix('#') {
            flush(&mut para, &mut out);
            let level = 1 + rest.chars().take_while(|c| *c == '#').count();
            let title = rest.trim_start_matches('#').trim();
            if !title.is_empty() {
                out.push(Block::H(level, title.to_string()));
            }
            continue;
        }
        if let Some(rest) = t.trim_start().strip_prefix("> ") {
            flush(&mut para, &mut out);
            out.push(Block::Quote(rest.trim().to_string()));
            continue;
        }
        if let Some(rest) = t.trim_start().strip_prefix("- ") {
            flush(&mut para, &mut out);
            out.push(Block::Item(rest.trim().to_string()));
            continue;
        }
        if let Some(rest) = t.trim_start().strip_prefix("* ") {
            flush(&mut para, &mut out);
            out.push(Block::Item(rest.trim().to_string()));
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
    let page = page.child(body);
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
    fn el_markdown_se_parsea() {
        let b = parse("---\ntipo: x\n---\n# Título\n\nUn párrafo\ncon dos líneas.\n\n- item\n\n> cita\n\n\u{60}\u{60}\u{60}\ncode\n\u{60}\u{60}\u{60}\n");
        assert!(matches!(b[0], Block::H(1, _)));
        assert!(matches!(&b[1], Block::P(p) if p.contains("dos líneas")));
        assert!(matches!(b[2], Block::Item(_)));
        assert!(matches!(b[3], Block::Quote(_)));
        assert!(matches!(b[4], Block::Code(_)));
    }
}
