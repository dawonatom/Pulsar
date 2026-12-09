//! Páginas HTML: conversión desde una página normal y política de aislamiento.
//!
//! Una página HTML guarda su código en `Note::html`. Se abre en una ventana aparte (otro
//! proceso, con el motor web del sistema) donde el HTML, el CSS y el JavaScript **funcionan
//! con normalidad**, pero encerrados: sin red, sin archivos locales, sin ventanas nuevas ni
//! navegación fuera del documento. Esa política se aplica con una cabecera
//! Content-Security-Policy que se inserta al principio del documento (ver [`sandboxed`]).

use crate::model::{BlockKind, Note};

/// Política de contenido: scripts y estilos *en línea* (para que las páginas funcionen), e
/// imágenes, fuentes y medios solo desde datos incrustados (`data:`/`blob:`). Todo lo demás
/// (red, iframes, formularios, `<base>`, plugins) queda bloqueado.
pub const CSP: &str = "default-src 'none'; script-src 'unsafe-inline' 'unsafe-eval'; \
style-src 'unsafe-inline'; img-src data: blob:; font-src data:; media-src data: blob:; \
connect-src 'none'; frame-src 'none'; object-src 'none'; form-action 'none'; \
base-uri 'none'; worker-src blob:";

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// HTML de partida a partir de los bloques de una página (editable después).
pub fn from_note(note: &Note) -> String {
    let mut out = format!(
        "<!doctype html>\n<html lang=\"es\">\n<head>\n<meta charset=\"utf-8\">\n<title>{}</title>\n\
<style>\n  body{{font-family:system-ui,sans-serif;max-width:760px;margin:40px auto;padding:0 20px;line-height:1.6}}\n  \
blockquote{{border-left:3px solid #999;margin:0;padding-left:14px;color:#555}}\n  \
pre{{background:#f3f3f3;padding:12px;border-radius:6px;overflow:auto}}\n</style>\n</head>\n<body>\n<h1>{}</h1>\n",
        esc(note.display_title()),
        esc(note.display_title())
    );
    let mut list: Option<&str> = None;
    let close = |out: &mut String, list: &mut Option<&str>| {
        if let Some(tag) = list.take() {
            out.push_str(&format!("</{tag}>\n"));
        }
    };
    for b in &note.blocks {
        let want = match b.kind {
            BlockKind::Bullet | BlockKind::Toggle | BlockKind::Todo => Some("ul"),
            BlockKind::Numbered => Some("ol"),
            _ => None,
        };
        if want != list {
            close(&mut out, &mut list);
            if let Some(t) = want {
                out.push_str(&format!("<{t}>\n"));
                list = want;
            }
        }
        let t = esc(&b.text);
        match b.kind {
            BlockKind::H1 => out.push_str(&format!("<h2>{t}</h2>\n")),
            BlockKind::H2 => out.push_str(&format!("<h3>{t}</h3>\n")),
            BlockKind::H3 => out.push_str(&format!("<h4>{t}</h4>\n")),
            BlockKind::Bullet | BlockKind::Toggle | BlockKind::Numbered => {
                out.push_str(&format!("<li>{t}</li>\n"))
            }
            BlockKind::Todo => out.push_str(&format!(
                "<li>{} {t}</li>\n",
                if b.checked { "☑" } else { "☐" }
            )),
            BlockKind::Quote | BlockKind::Callout => {
                out.push_str(&format!("<blockquote>{t}</blockquote>\n"))
            }
            BlockKind::Code => out.push_str(&format!("<pre><code>{t}</code></pre>\n")),
            BlockKind::Divider => out.push_str("<hr>\n"),
            BlockKind::Equation if !t.trim().is_empty() => {
                out.push_str(&format!("<p><code>{t}</code></p>\n"))
            }
            BlockKind::Paragraph if !t.trim().is_empty() => out.push_str(&format!("<p>{t}</p>\n")),
            _ => {}
        }
    }
    close(&mut out, &mut list);
    out.push_str("</body>\n</html>\n");
    out
}

/// Documento de partida de una página HTML nueva.
pub fn blank_template() -> String {
    "<!doctype html>
<html lang=\"es\">
<head>
<meta charset=\"utf-8\">
<title>Página HTML</title>
<style>
  body{font-family:system-ui,sans-serif;max-width:760px;margin:40px auto;padding:0 20px;line-height:1.6}
</style>
</head>
<body>
<h1>Página HTML</h1>
<p>Escribe aquí tu HTML, CSS y JavaScript.</p>
</body>
</html>
"
        .to_string()
}

/// Contenido de `<title>` (es el título de la página en la barra lateral y la búsqueda).
pub fn title_of(source: &str) -> Option<String> {
    let low = source.to_ascii_lowercase();
    let start = low.find("<title")?;
    let open_end = start + low[start..].find('>')? + 1;
    let end = open_end + low[open_end..].find("</title")?;
    let t = source[open_end..end].trim();
    (!t.is_empty()).then(|| t.replace(['\n', '\r'], " "))
}

/// El documento listo para abrirse encerrado: se inserta la política de contenido antes de
/// cualquier otra cosa (justo después del `<!doctype>` si lo tiene, para no romper el modo
/// estándar). Las metaetiquetas CSP del propio documento solo pueden restringir más.
pub fn sandboxed(source: &str) -> String {
    let meta = format!("<meta http-equiv=\"Content-Security-Policy\" content=\"{CSP}\">");
    let head = source.trim_start_matches('\u{feff}');
    let trimmed = head.trim_start();
    if trimmed.len() >= 9
        && trimmed.is_char_boundary(9)
        && trimmed[..9].eq_ignore_ascii_case("<!doctype")
        && let Some(end) = trimmed.find('>')
    {
        return format!("{}{meta}{}", &trimmed[..=end], &trimmed[end + 1..]);
    }
    format!("{meta}{head}")
}

/// ¿Se permite navegar a esta dirección dentro de la ventana encerrada? Solo el documento
/// propio (`about:`, `data:`, `blob:`); nada de web ni archivos.
pub fn allowed_url(url: &str) -> bool {
    let u = url.trim().to_ascii_lowercase();
    u.starts_with("about:") || u.starts_with("data:") || u.starts_with("blob:")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Block;

    #[test]
    fn converts_blocks_to_html() {
        let mut n = Note::new(None);
        n.title = "A & B".into();
        n.blocks = vec![
            Block::text(BlockKind::H1, "Hola <b>"),
            Block::text(BlockKind::Bullet, "uno"),
            Block::text(BlockKind::Bullet, "dos"),
            Block::text(BlockKind::Paragraph, "fin"),
        ];
        let h = from_note(&n);
        assert!(h.contains("<title>A &amp; B</title>"));
        assert!(h.contains("<h2>Hola &lt;b&gt;</h2>"));
        assert!(h.contains("<ul>\n<li>uno</li>\n<li>dos</li>\n</ul>"));
        assert!(h.contains("<p>fin</p>") && h.trim_end().ends_with("</html>"));
    }

    #[test]
    fn title_is_read_from_the_document() {
        assert_eq!(
            title_of("<head><TITLE> Hola \n mundo </Title>").as_deref(),
            Some("Hola   mundo")
        );
        assert_eq!(
            title_of("<head><TITLE> Hola mundo </Title>").as_deref(),
            Some("Hola mundo")
        );
        assert_eq!(title_of("<title></title>"), None);
        assert_eq!(title_of("sin título"), None);
        assert_eq!(title_of(&blank_template()).as_deref(), Some("Página HTML"));
    }

    #[test]
    fn csp_goes_first_and_blocks_the_network() {
        let d = sandboxed("<!DOCTYPE html><html><script>fetch('http://x')</script></html>");
        assert!(d.starts_with("<!DOCTYPE html><meta http-equiv=\"Content-Security-Policy\""));
        assert!(d.contains("connect-src 'none'") && d.contains("default-src 'none'"));
        assert!(d.find("Content-Security-Policy").unwrap() < d.find("<script>").unwrap());
        let d = sandboxed("<p>sin doctype</p>");
        assert!(d.starts_with("<meta http-equiv") && d.ends_with("<p>sin doctype</p>"));
        // No rompe con texto corto ni con caracteres multibyte al principio.
        assert!(sandboxed("é").ends_with('é'));
        assert!(sandboxed("").contains("Content-Security-Policy"));
    }

    #[test]
    fn only_the_document_itself_is_navigable() {
        for ok in [
            "about:blank",
            "data:text/html,hi",
            "blob:abc",
            "ABOUT:blank#x",
        ] {
            assert!(allowed_url(ok), "{ok}");
        }
        for no in [
            "http://x.com",
            "https://x.com",
            "file:///C:/Windows",
            "javascript:alert(1)",
            "ftp://x",
            "",
        ] {
            assert!(!allowed_url(no), "{no}");
        }
    }

    #[test]
    fn only_a_completely_empty_page_is_blank() {
        let mut n = Note::new(None);
        assert!(n.is_blank());
        n.title = "x".into();
        assert!(!n.is_blank());
        n.title.clear();
        n.blocks[0].text = "hola".into();
        assert!(!n.is_blank());
        n.blocks[0].text.clear();
        n.blocks.push(Block::new(BlockKind::Divider));
        assert!(!n.is_blank(), "un divisor ya es contenido");
        n.blocks.pop();
        n.children.push(1);
        assert!(!n.is_blank());
        n.children.clear();
        n.html = Some(blank_template());
        assert!(!n.is_blank(), "ya es HTML");
    }
}
