//! What Ajustes → IA → «Probar» does, from a terminal: one tiny request to the profile the
//! copilot sends to, with the same headers, and the answer or the reason there is none.
//!
//! It is the diagnostic for the one failure that looks like a broken key and is not: the endpoint,
//! the model name and the routing header belong together, and the panel only says which one is
//! wrong when you ask it.
//!
//! ```text
//! cargo run -p metamind --example ai_probe -- ~/Documentos/metmind
//! ```

use metamind_app::ai::{self, AiConfig};

fn main() {
    let path = std::env::args().nth(1).unwrap_or_else(|| ".".to_string());
    let root = std::path::Path::new(&path);
    let config = match vault_core::config::VaultConfig::load(root) {
        Ok(config) => config,
        Err(e) => {
            eprintln!("no se pudo abrir {}: {e}", root.display());
            std::process::exit(1);
        }
    };
    let cfg = AiConfig::from_config(&config);
    let profile = cfg.active_profile().clone();
    println!("perfil      {}", profile.name);
    println!("endpoint    {}", ai::chat_url(&profile.base_url));
    println!("modelo      {}", profile.model);
    println!("espera      {} s sin datos", profile.timeout_s);
    println!("clave       {}", if profile.api_key.trim().is_empty() { "sin cargar" } else { "cargada" });
    // The header names, never their values: the key is a secret and the session id is only
    // meaningful to the provider.
    let headers = profile.headers();
    let names: Vec<&str> = headers.iter().map(|(n, _)| n.as_str()).collect();
    println!("encabezados {}", names.join(", "));
    if let Some(missing) = profile.missing_requirement() {
        println!("\nNO SE PUEDE PROBAR: {missing}");
        std::process::exit(2);
    }
    println!("\nprobando…");
    match ai::probe(&profile) {
        Ok(probed) => {
            println!("OK  respondió {} en {} ms", probed.model, probed.ms);
            if !probed.keyed {
                println!("    (el endpoint no pidió clave)");
            }
        }
        Err(e) => {
            println!("FALLÓ  {e}");
            std::process::exit(1);
        }
    }
}
