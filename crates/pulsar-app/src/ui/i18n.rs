//! Idiomas de la interfaz. El motor está en `pulsar_core::i18n`; aquí se embeben los archivos
//! de `assets/lang/` (uno por idioma). Para añadir un idioma: crear `assets/lang/xx.json` con
//! las mismas claves que `es.json` (la clave `lang.name` es su nombre propio) y añadir una
//! línea a [`LANGS`]. El español es el idioma de respaldo.

pub use pulsar_core::i18n::{languages, set_language, tr, tr_args, tr_n, tr_n_args};

pub const LANGS: &[(&str, &str)] = &[
    ("es", include_str!("../../assets/lang/es.json")),
    ("en", include_str!("../../assets/lang/en.json")),
];

/// Registra todos los idiomas (llamar una vez al arrancar).
pub fn init(setting: &str) {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        for (code, json) in LANGS {
            pulsar_core::i18n::register(code, json);
        }
    });
    set_language(setting);
}

/// Aplica el ajuste de idioma (solo hace algo cuando cambia).
pub fn apply(setting: &str) {
    thread_local!(static LAST: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) });
    LAST.with(|l| {
        if l.borrow().as_deref() != Some(setting) {
            set_language(setting);
            *l.borrow_mut() = Some(setting.to_string());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn keys(json: &str) -> BTreeSet<String> {
        let m: std::collections::HashMap<String, String> = serde_json::from_str(json).unwrap();
        m.into_keys().collect()
    }

    #[test]
    fn todos_los_idiomas_tienen_las_mismas_claves() {
        let base = keys(LANGS[0].1);
        for (code, json) in LANGS {
            let k = keys(json);
            let falta: Vec<_> = base.difference(&k).collect();
            let sobra: Vec<_> = k.difference(&base).collect();
            assert!(falta.is_empty(), "{code}: faltan claves {falta:?}");
            assert!(
                sobra.is_empty(),
                "{code}: claves que no están en {}: {sobra:?}",
                LANGS[0].0
            );
        }
    }

    #[test]
    fn los_parametros_coinciden() {
        fn params(s: &str) -> BTreeSet<String> {
            let mut out = BTreeSet::new();
            for r in s.split('{').skip(1) {
                if let Some(e) = r.find('}') {
                    out.insert(r[..e].to_string());
                }
            }
            out
        }
        let base: std::collections::HashMap<String, String> =
            serde_json::from_str(LANGS[0].1).unwrap();
        for (code, json) in LANGS {
            let m: std::collections::HashMap<String, String> = serde_json::from_str(json).unwrap();
            for (k, v) in &m {
                if let Some(b) = base.get(k) {
                    assert_eq!(
                        params(v),
                        params(b),
                        "{code}: parámetros distintos en «{k}»"
                    );
                }
            }
        }
    }
}
