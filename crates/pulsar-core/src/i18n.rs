//! Internacionalización: tablas de textos por idioma, idioma activo y funciones `tr*`.
//!
//! Los archivos de idioma son JSON planos `{"clave": "texto"}` (viven en
//! `pulsar-app/assets/lang/`) y se registran al arrancar con [`register`]. El primer idioma
//! registrado es el de respaldo: si falta una clave en el idioma activo se usa ése y, si
//! tampoco está, la propia clave. Los parámetros se escriben `{nombre}` y los plurales son
//! claves hermanas `clave.one` / `clave.other` (ver [`tr_n`]).

use std::collections::HashMap;
use std::sync::RwLock;
use std::sync::atomic::{AtomicUsize, Ordering};

pub struct Lang {
    pub code: &'static str,
    pub name: &'static str,
    map: HashMap<&'static str, &'static str>,
}

static LANGS: RwLock<Vec<&'static Lang>> = RwLock::new(Vec::new());
static CURRENT: AtomicUsize = AtomicUsize::new(0);

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

/// Registra un idioma desde su JSON. El primero registrado es el de respaldo.
/// El nombre propio del idioma se toma de la clave `lang.name`.
pub fn register(code: &str, json: &str) {
    let raw: HashMap<String, String> = serde_json::from_str(json).unwrap_or_default();
    let map: HashMap<&'static str, &'static str> =
        raw.into_iter().map(|(k, v)| (leak(k), leak(v))).collect();
    let name = map
        .get("lang.name")
        .copied()
        .unwrap_or_else(|| leak(code.to_string()));
    let lang: &'static Lang = Box::leak(Box::new(Lang {
        code: leak(code.to_string()),
        name,
        map,
    }));
    LANGS.write().unwrap().push(lang);
}

/// Idiomas registrados (código, nombre propio).
pub fn languages() -> Vec<(&'static str, &'static str)> {
    LANGS
        .read()
        .unwrap()
        .iter()
        .map(|l| (l.code, l.name))
        .collect()
}

/// Todas las claves de un idioma (para el test de coherencia).
pub fn keys_of(code: &str) -> Vec<&'static str> {
    LANGS
        .read()
        .unwrap()
        .iter()
        .find(|l| l.code == code)
        .map(|l| l.map.keys().copied().collect())
        .unwrap_or_default()
}

/// Elige el idioma activo por código (`"es"`, `"en-US"`…). Cadena vacía: el del sistema.
/// Devuelve el código realmente activado.
pub fn set_language(code: &str) -> &'static str {
    let wanted = if code.is_empty() {
        system_language()
    } else {
        code.to_string()
    };
    let base = wanted.split(['-', '_']).next().unwrap_or("").to_lowercase();
    let langs = LANGS.read().unwrap();
    let idx = langs.iter().position(|l| l.code == base).unwrap_or(0);
    CURRENT.store(idx, Ordering::Relaxed);
    langs.get(idx).map(|l| l.code).unwrap_or("es")
}

pub fn current_code() -> &'static str {
    let langs = LANGS.read().unwrap();
    langs
        .get(CURRENT.load(Ordering::Relaxed))
        .map(|l| l.code)
        .unwrap_or("es")
}

/// Idioma del sistema operativo (código de dos letras si se puede).
pub fn system_language() -> String {
    for v in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(s) = std::env::var(v)
            && s.len() >= 2
            && s != "C"
            && s != "POSIX"
        {
            return s;
        }
    }
    #[cfg(windows)]
    {
        if let Some(l) = sys_win::locale() {
            return l;
        }
    }
    "es".into()
}

#[cfg(windows)]
mod sys_win {
    unsafe extern "system" {
        fn GetUserDefaultLocaleName(buf: *mut u16, len: i32) -> i32;
    }
    pub fn locale() -> Option<String> {
        let mut b = [0u16; 85];
        let n = unsafe { GetUserDefaultLocaleName(b.as_mut_ptr(), b.len() as i32) };
        (n > 1).then(|| String::from_utf16_lossy(&b[..n as usize - 1]))
    }
}

fn lookup(key: &str) -> Option<&'static str> {
    #[cfg(test)]
    test_init();
    let langs = LANGS.read().unwrap();
    let cur = langs.get(CURRENT.load(Ordering::Relaxed))?;
    if let Some(v) = cur.map.get(key) {
        return Some(v);
    }
    langs.first()?.map.get(key).copied()
}

/// Texto de una clave en el idioma activo (con respaldo; si no existe, la propia clave).
pub fn tr(key: &str) -> &'static str {
    match lookup(key) {
        Some(v) => v,
        None => leak_missing(key),
    }
}

fn leak_missing(key: &str) -> &'static str {
    use std::sync::Mutex;
    static MISSING: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
    let mut m = MISSING.lock().unwrap();
    if let Some(s) = m.iter().find(|s| **s == key) {
        return s;
    }
    let s = leak(key.to_string());
    m.push(s);
    s
}

/// Como [`tr`] sustituyendo `{nombre}` por los valores dados.
pub fn tr_args(key: &str, args: &[(&str, String)]) -> String {
    let mut s = tr(key).to_string();
    for (k, v) in args {
        s = s.replace(&format!("{{{k}}}"), v);
    }
    s
}

/// Plural: usa `clave.one` si `n == 1` y `clave.other` en otro caso; `{n}` se sustituye.
pub fn tr_n(key: &str, n: usize) -> String {
    tr_n_args(key, n, &[])
}

pub fn tr_n_args(key: &str, n: usize, args: &[(&str, String)]) -> String {
    let k = format!("{key}.{}", if n == 1 { "one" } else { "other" });
    let mut v: Vec<(&str, String)> = vec![("n", n.to_string())];
    v.extend(args.iter().map(|(a, b)| (*a, b.clone())));
    tr_args(&k, &v)
}

/// En los tests de este crate se registra el español (el idioma de respaldo) a mano.
#[cfg(test)]
fn test_init() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        if LANGS.read().unwrap().is_empty() {
            register("es", include_str!("../../pulsar-app/assets/lang/es.json"));
        }
    });
}
