//! Prototipo del shell de MetMind sobre Rune: sidebar del vault y lectura de una nota.

#![forbid(unsafe_code)]

use rune::tok::{self, type_};
use rune::{AppSpec, Cx, El, col, row, text};
use std::path::PathBuf;

#[derive(Clone, Default)]
struct State {
    files: Vec<String>,
    title: String,
    body: String,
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

fn load() -> State {
    let mut found = Vec::new();
    notes(&vault(), &mut found);
    found.sort_by(|a, b| a.0.cmp(&b.0));
    let files: Vec<String> = found.iter().take(40).map(|(n, _)| n.clone()).collect();
    let (title, body) = found
        .iter()
        .find(|(n, _)| n == "00-Inicio.md")
        .or_else(|| found.first())
        .map(|(n, p)| {
            let text = std::fs::read_to_string(p).unwrap_or_default();
            (n.trim_end_matches(".md").to_string(), text.chars().take(1800).collect::<String>())
        })
        .unwrap_or_else(|| ("MetMind".to_string(), "Sin notas en el vault.".to_string()));
    State { files, title, body }
}

fn view(s: &State, _: &mut Cx<State>) -> El {
    let t = tok::theme(true);
    let mut side = col().size(260.0, 720.0).padding(14.0).gap(3.0).fill(t.card);
    side = side.child(text("metmind").font(type_::SECTION).color(t.text_secondary));
    for (i, f) in s.files.iter().enumerate() {
        let color = if i == 0 { t.text } else { t.text_secondary };
        side = side.child(text(f.clone()).color(color));
    }
    let body = col()
        .size(840.0, 720.0)
        .padding(44.0)
        .gap(10.0)
        .child(text(s.title.clone()).font(type_::TITLE).color(t.text))
        .child(text(s.body.clone()).color(t.text));
    row().size(1100.0, 720.0).fill(t.bg).child(side).child(body)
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
    #[test]
    fn el_vault_se_lee() {
        let s = super::load();
        assert!(!s.files.is_empty(), "el vault tiene notas");
    }
}
