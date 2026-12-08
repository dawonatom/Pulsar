//! Formato en línea estilo markdown (**negrita**, *cursiva*, `código`, ~~tachado~~,
//! enlaces `[texto](url)` y direcciones sueltas `https://…`).
//! Los marcadores siguen en el texto; se muestran tenues al editar y se ocultan al leer,
//! así el cursor siempre corresponde 1:1 con el texto guardado.

use crate::theme::Pal;
use eframe::egui::{Color32, FontFamily, FontId, Stroke, TextFormat, text::LayoutJob};

pub struct Style {
    pub size: f32,
    pub family: FontFamily,
    pub bold_family: FontFamily,
    pub color: Color32,
    pub strike_all: bool,
    pub mono: bool,
}

pub fn job(text: &str, st: &Style, show_markers: bool, pal: &Pal) -> LayoutJob {
    let mut job = LayoutJob::default();
    let (mut bold, mut italic, mut strike, mut code) = (false, false, false, false);
    let base_family = if st.mono {
        FontFamily::Monospace
    } else {
        st.family.clone()
    };

    let fmt = |bold: bool, italic: bool, strike: bool, code: bool| -> TextFormat {
        let family = if code || st.mono {
            FontFamily::Monospace
        } else if bold {
            st.bold_family.clone()
        } else {
            base_family.clone()
        };
        let size = if code && !st.mono {
            st.size * 0.9
        } else {
            st.size
        };
        let mut f = TextFormat::simple(FontId::new(size, family), st.color);
        f.italics = italic;
        if strike || st.strike_all {
            f.strikethrough = Stroke::new(1.0, st.color);
        }
        if code && !st.mono {
            f.background = pal.code_bg;
            f.color = Color32::from_rgb(235, 87, 87);
        }
        f
    };
    let marker_fmt = |size: f32| -> TextFormat {
        if show_markers {
            TextFormat::simple(FontId::new(size * 0.85, FontFamily::Monospace), pal.faint)
        } else {
            TextFormat::simple(
                FontId::new(0.1, FontFamily::Proportional),
                Color32::TRANSPARENT,
            )
        }
    };

    if st.mono {
        job.append(text, 0.0, fmt(false, false, false, false));
        crate::emoji::hide(&mut job);
        return job;
    }

    let spans = link_spans(text);
    let bytes = text.as_bytes();
    let mut i = 0;
    let mut start = 0;
    while i < bytes.len() {
        let rest = &text[i..];
        if !code && let Some(l) = spans.iter().find(|l| l.start == i) {
            if start < i {
                job.append(&text[start..i], 0.0, fmt(bold, italic, strike, code));
            }
            let mut f = fmt(bold, italic, strike, false);
            // Los enlaces a páginas/bases de datos de Pulsar van en el color del texto.
            let c = if l.url.starts_with("pulsar:") {
                pal.text
            } else {
                pal.accent
            };
            f.color = c;
            f.underline = Stroke::new(1.0, c.gamma_multiply(0.6));
            if l.label.start > l.start {
                job.append(&text[l.start..l.label.start], 0.0, marker_fmt(st.size));
            }
            // El hueco del icono (espacio ancho + espacio) va sin subrayar: su fuente alternativa
            // lo pintaría más abajo y con otro ancho que el del texto.
            let label = &text[l.label.clone()];
            let gap = if l.url.starts_with("pulsar:") && label.starts_with('\u{2003}') {
                label.len() - label.trim_start_matches(['\u{2003}', ' ']).len()
            } else {
                0
            };
            if gap > 0 {
                let mut g = f.clone();
                g.underline = Stroke::NONE;
                job.append(&label[..gap], 0.0, g);
            }
            job.append(&label[gap..], 0.0, f);
            if l.end > l.label.end {
                job.append(&text[l.label.end..l.end], 0.0, marker_fmt(st.size));
            }
            i = l.end;
            start = i;
            continue;
        }
        let tok: Option<&str> = if code {
            rest.starts_with('`').then_some("`")
        } else if rest.starts_with("**") {
            Some("**")
        } else if rest.starts_with("~~") {
            Some("~~")
        } else if rest.starts_with('`') {
            Some("`")
        } else if rest.starts_with('*') {
            Some("*")
        } else {
            None
        };
        if let Some(t) = tok {
            let active = match t {
                "**" => bold,
                "~~" => strike,
                "`" => code,
                _ => italic,
            };
            // Solo abrimos si hay un cierre más adelante.
            let after = &text[i + t.len()..];
            let closes = match t {
                "*" => after.replace("**", "").contains('*'),
                _ => after.contains(t),
            };
            if active || closes {
                if start < i {
                    job.append(&text[start..i], 0.0, fmt(bold, italic, strike, code));
                }
                job.append(t, 0.0, marker_fmt(st.size));
                match t {
                    "**" => bold = !bold,
                    "~~" => strike = !strike,
                    "`" => code = !code,
                    _ => italic = !italic,
                }
                i += t.len();
                start = i;
                continue;
            }
        }
        i += rest.chars().next().map(|c| c.len_utf8()).unwrap_or(1);
    }
    if start < text.len() {
        job.append(&text[start..], 0.0, fmt(bold, italic, strike, code));
    }
    // Los emojis se dibujan transparentes y luego se superponen a color (emoji::overlay).
    crate::emoji::hide(&mut job);
    job
}

/// Un enlace dentro del texto (posiciones en bytes).
#[derive(Clone, Debug, PartialEq)]
pub struct LinkSpan {
    pub start: usize,
    pub end: usize,
    /// Parte visible (el texto de `[texto](url)` o la dirección entera).
    pub label: std::ops::Range<usize>,
    pub url: String,
}

/// ¿Es `s` una dirección web sola (sin espacios)? Devuelve la URL.
pub fn bare_url(s: &str) -> Option<String> {
    let t = s.trim();
    // Enlace interno a una página o base de datos de Pulsar.
    if let Some(rest) = t.strip_prefix("pulsar:") {
        let (kind, id) = rest.split_once('/')?;
        return (matches!(kind, "note" | "db")
            && !id.is_empty()
            && id.bytes().all(|b| b.is_ascii_digit()))
        .then(|| t.to_string());
    }
    let rest = t
        .strip_prefix("https://")
        .or_else(|| t.strip_prefix("http://"))?;
    let host = rest.split(['/', '?', '#']).next()?;
    (!t.chars().any(char::is_whitespace) && host.contains('.') && !host.ends_with('.'))
        .then(|| t.to_string())
}

/// Enlaces del texto: `[texto](https://…)` y direcciones `http(s)://…` sueltas.
pub fn link_spans(text: &str) -> Vec<LinkSpan> {
    let mut out = vec![];
    let mut i = 0;
    while i < text.len() {
        let rest = &text[i..];
        if rest.starts_with('[')
            && let Some(close) = rest.find("](")
            && close > 1
            && !rest[1..close].contains(['[', '\n'])
            && let Some(paren) = rest[close + 2..].find(')')
        {
            let url = &rest[close + 2..close + 2 + paren];
            if bare_url(url).is_some() {
                let end = i + close + 3 + paren;
                out.push(LinkSpan {
                    start: i,
                    end,
                    label: i + 1..i + close,
                    url: url.to_string(),
                });
                i = end;
                continue;
            }
        }
        let boundary = i == 0
            || text[..i]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_whitespace() || c == '(');
        if boundary && (rest.starts_with("https://") || rest.starts_with("http://")) {
            let mut len = rest.find(char::is_whitespace).unwrap_or(rest.len());
            // Sin la puntuación final de la frase.
            while len > 0 && rest[..len].ends_with(['.', ',', ';', ':', '!', '?', ')', '"']) {
                len -= 1;
            }
            if let Some(url) = bare_url(&rest[..len]) {
                out.push(LinkSpan {
                    start: i,
                    end: i + len,
                    label: i..i + len,
                    url,
                });
                i += len;
                continue;
            }
        }
        i += rest.chars().next().map(|c| c.len_utf8()).unwrap_or(1);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_links() {
        let t = "mira https://a.com/x, y [Docs](https://b.io/d) fin";
        let l = link_spans(t);
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].url, "https://a.com/x");
        assert_eq!(&t[l[0].label.clone()], "https://a.com/x");
        assert_eq!(&t[l[1].label.clone()], "Docs");
        assert_eq!(l[1].url, "https://b.io/d");
        assert_eq!(&t[l[1].start..l[1].end], "[Docs](https://b.io/d)");
        assert!(link_spans("[no](hola)").is_empty());
        assert_eq!(
            bare_url(" https://x.com/a?b=1 ").as_deref(),
            Some("https://x.com/a?b=1")
        );
        assert_eq!(bare_url("https://x.com a"), None);
        assert_eq!(bare_url("hola"), None);
    }
}
