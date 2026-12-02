//! Miniaturas de YouTube: se bajan una vez y quedan en la caché del usuario.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

/// Dónde vive la miniatura de `id`.
pub fn path(id: &str) -> PathBuf {
    let base = std::env::var("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".cache"));
    base.join("metmind").join("youtube").join(format!("{id}.jpg"))
}

static FLIGHT: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();

/// Pide la miniatura si no está y no hay ya un pedido en vuelo. No bloquea: un hilo la baja y
/// escribe el archivo de forma atómica; el próximo frame la encuentra.
pub fn request(id: &str) {
    if path(id).exists() {
        return;
    }
    let flight = FLIGHT.get_or_init(|| Mutex::new(HashSet::new()));
    {
        let mut set = flight.lock().unwrap_or_else(|e| e.into_inner());
        if !set.insert(id.to_string()) {
            return;
        }
    }
    let id = id.to_string();
    std::thread::spawn(move || {
        let url = format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg");
        let bytes = ureq::get(&url)
            .header("User-Agent", concat!("MetMind/", env!("CARGO_PKG_VERSION")))
            .call()
            .ok()
            .and_then(|mut r| {
                r.body_mut().with_config().limit(4 * 1024 * 1024).read_to_vec().ok()
            });
        if let Some(bytes) = bytes {
            let dst = path(&id);
            if let Some(dir) = dst.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let tmp = dst.with_extension("jpg.part");
            if std::fs::write(&tmp, &bytes).is_ok() {
                let _ = std::fs::rename(&tmp, &dst);
            }
        }
        if let Some(f) = FLIGHT.get() {
            f.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
        }
    });
}
