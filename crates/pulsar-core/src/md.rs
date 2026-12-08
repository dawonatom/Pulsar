//! Conversión entre bloques de Pulsar y Markdown (para que una IA lea y escriba páginas).
//!
//! Es un subconjunto: títulos `#`, listas `-` y `1.`, tareas `[ ]`/`[x]`, citas `>`, código con
//! ```, divisor `---`, ecuaciones `$$ … $$` y párrafos. El texto en línea (negrita `**`,
//! cursiva `*`, `` `código` ``, enlaces `[texto](url)`) se conserva tal cual, porque el editor
//! de Pulsar ya lo entiende. Los enlaces internos son `[título](pulsar:note/ID)` y
//! `[título](pulsar:db/ID)`.

use crate::model::{Block, BlockKind, Id};

/// Bloques → Markdown. `title_of` da el título de una página o base enlazada.
pub fn blocks_to_markdown(blocks: &[Block], title_of: &dyn Fn(Id) -> String) -> String {
    let mut out = String::new();
    let mut n = 0;
    let mut in_cols = 0u64;
    for b in blocks {
        if b.group != 0 && b.group != in_cols {
            out.push_str("<!-- columnas -->\n");
        }
        in_cols = b.group;
        let pad = "  ".repeat(b.depth as usize);
        let line = match b.kind {
            BlockKind::Paragraph => b.text.clone(),
            BlockKind::H1 => format!("# {}", b.text),
            BlockKind::H2 => format!("## {}", b.text),
            BlockKind::H3 => format!("### {}", b.text),
            BlockKind::Bullet | BlockKind::Toggle => format!("- {}", b.text),
            BlockKind::Numbered => {
                n += 1;
                format!("{n}. {}", b.text)
            }
            BlockKind::Todo => format!("- [{}] {}", if b.checked { "x" } else { " " }, b.text),
            BlockKind::Quote | BlockKind::Callout => format!("> {}", b.text),
            BlockKind::Code => format!("```\n{}\n```", b.text),
            BlockKind::Divider => "---".into(),
            BlockKind::Equation => format!("$$ {} $$", b.text.trim()),
            BlockKind::Image => format!("![imagen]({})", b.src),
            BlockKind::Embed => format!("[enlace]({})", b.src),
            BlockKind::Page => match b.target {
                Some(t) => format!("[{}](pulsar:note/{t})", title_of(t)),
                None => String::new(),
            },
            BlockKind::Database => match b.target {
                Some(t) => format!("[{}](pulsar:db/{t})", title_of(t)),
                None => String::new(),
            },
            BlockKind::Board => "<!-- tablero -->".into(),
            BlockKind::Button => format!("<!-- botón: {} -->", b.text),
        };
        if b.kind != BlockKind::Numbered {
            n = 0;
        }
        for (i, l) in line.split('\n').enumerate() {
            if i == 0 || b.kind == BlockKind::Code {
                out.push_str(&pad);
            }
            out.push_str(l);
            out.push('\n');
        }
    }
    out
}

/// Markdown → bloques nuevos (ids nuevos).
pub fn markdown_to_blocks(text: &str) -> Vec<Block> {
    let mut out: Vec<Block> = vec![];
    let mut lines = text.lines().peekable();
    while let Some(raw) = lines.next() {
        if raw.trim().is_empty() || raw.trim_start().starts_with("<!--") {
            continue;
        }
        let indent = raw.len() - raw.trim_start().len();
        let depth = (indent / 2).min(6) as u8;
        let l = raw.trim_start();
        let mut b = if l.starts_with("```") {
            let mut code = vec![];
            for next in lines.by_ref() {
                if next.trim_start().starts_with("```") {
                    break;
                }
                code.push(next);
            }
            Block::text(BlockKind::Code, &code.join("\n"))
        } else if let Some(b) = special_line(l) {
            b
        } else if l == "---" || l == "***" {
            Block::new(BlockKind::Divider)
        } else if let Some(rest) = l
            .strip_prefix("$$")
            .and_then(|r| r.trim_end().strip_suffix("$$"))
        {
            Block::text(BlockKind::Equation, rest.trim())
        } else if let Some(r) = l.strip_prefix("### ") {
            Block::text(BlockKind::H3, r)
        } else if let Some(r) = l.strip_prefix("## ") {
            Block::text(BlockKind::H2, r)
        } else if let Some(r) = l.strip_prefix("# ") {
            Block::text(BlockKind::H1, r)
        } else if let Some(r) = l.strip_prefix("- [ ] ").or_else(|| l.strip_prefix("[ ] ")) {
            Block::text(BlockKind::Todo, r)
        } else if let Some(r) = l
            .strip_prefix("- [x] ")
            .or_else(|| l.strip_prefix("- [X] "))
            .or_else(|| l.strip_prefix("[x] "))
        {
            let mut t = Block::text(BlockKind::Todo, r);
            t.checked = true;
            t
        } else if let Some(r) = l.strip_prefix("- ").or_else(|| l.strip_prefix("* ")) {
            Block::text(BlockKind::Bullet, r)
        } else if let Some((num, r)) = l.split_once(". ")
            && !num.is_empty()
            && num.chars().all(|c| c.is_ascii_digit())
        {
            Block::text(BlockKind::Numbered, r)
        } else if let Some(r) = l.strip_prefix("> ") {
            Block::text(BlockKind::Quote, r)
        } else {
            Block::text(BlockKind::Paragraph, l)
        };
        b.depth = depth;
        out.push(b);
    }
    if out.is_empty() {
        out.push(Block::new(BlockKind::Paragraph));
    }
    out
}

/// Línea que es solo un enlace interno (`[t](pulsar:note/ID)` → bloque página,
/// `[t](pulsar:db/ID)` → base de datos) o una imagen (`![imagen](archivo)`).
fn special_line(l: &str) -> Option<Block> {
    let l = l.trim();
    if let Some(rest) = l.strip_prefix("![")
        && let Some((_, src)) = rest.split_once("](")
        && let Some(src) = src.strip_suffix(')')
        && !src.contains(')')
    {
        let mut b = Block::new(BlockKind::Image);
        b.src = src.to_string();
        return Some(b);
    }
    if l.starts_with('[') && l.ends_with(')') && l.matches("](").count() == 1 {
        let (_, url) = l.rsplit_once("](")?;
        let url = url.strip_suffix(')')?;
        if let Some(id) = url
            .strip_prefix("pulsar:note/")
            .and_then(|i| i.parse::<Id>().ok())
        {
            let mut b = Block::new(BlockKind::Page);
            b.target = Some(id);
            return Some(b);
        }
        if let Some(id) = url
            .strip_prefix("pulsar:db/")
            .and_then(|i| i.parse::<Id>().ok())
        {
            let mut b = Block::new(BlockKind::Database);
            b.target = Some(id);
            return Some(b);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_basic_blocks() {
        let src = "# Título\n\nTexto con **negrita**.\n- uno\n  - anidado\n1. primero\n2. segundo\n- [x] hecha\n- [ ] pendiente\n> cita\n```\ncódigo\n```\n---\n";
        let blocks = markdown_to_blocks(src);
        let kinds: Vec<_> = blocks.iter().map(|b| b.kind).collect();
        assert_eq!(kinds[0], BlockKind::H1);
        assert_eq!(blocks[3].depth, 1);
        assert!(blocks[6].checked || blocks[7].checked);
        let back = blocks_to_markdown(&blocks, &|_| String::new());
        let again = markdown_to_blocks(&back);
        assert_eq!(again.len(), blocks.len());
        assert_eq!(again.iter().map(|b| b.kind).collect::<Vec<_>>(), kinds);
    }
}
