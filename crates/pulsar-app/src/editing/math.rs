//! Ecuaciones LaTeX: maqueta el árbol de `pulsar_core::latex` en cajas (al estilo TeX:
//! estilos display/texto/índice, espaciado por clases, eje matemático) y lo dibuja con
//! Cambria Math. También el bloque «Ecuación» del editor.

use crate::i18n::tr;
use crate::icons;
use crate::theme::{self, pal};
use eframe::egui::{
    self, Color32, CursorIcon, FontFamily, FontId, Galley, Key, Modifiers, Pos2, Rect, RichText,
    Sense, Shape, Stroke, Ui, Vec2, pos2, vec2,
};
use pulsar_core::latex::{self, Accent, Class, Font, Node};
use pulsar_core::{Block, Id};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

static MATH_FONT: AtomicBool = AtomicBool::new(false);
static WANT_EDIT: Mutex<Option<Id>> = Mutex::new(None);

pub fn set_font_available(on: bool) {
    MATH_FONT.store(on, Ordering::Relaxed);
}

/// El bloque recién creado abre su editor al dibujarse.
pub fn want_edit(block: Id) {
    *WANT_EDIT.lock().unwrap() = Some(block);
}

fn family() -> FontFamily {
    FontFamily::Name("math".into())
}

/// Letras en cursiva matemática (y negrita) con los alfanuméricos de Unicode.
fn styled(text: &str, font: Font) -> String {
    if !MATH_FONT.load(Ordering::Relaxed) {
        return text.to_string();
    }
    text.chars()
        .map(|c| {
            let u = c as u32;
            let m = match font {
                Font::Italic => match c {
                    'h' => Some(0x210E),
                    'A'..='Z' => Some(0x1D434 + u - 'A' as u32),
                    'a'..='z' => Some(0x1D44E + u - 'a' as u32),
                    'α'..='ω' => Some(0x1D6FC + u - 'α' as u32),
                    'ϵ' => Some(0x1D716),
                    'ϑ' => Some(0x1D717),
                    'ϕ' => Some(0x1D719),
                    'ϱ' => Some(0x1D71A),
                    'ϖ' => Some(0x1D71B),
                    _ => None,
                },
                Font::Bold => match c {
                    'A'..='Z' => Some(0x1D400 + u - 'A' as u32),
                    'a'..='z' => Some(0x1D41A + u - 'a' as u32),
                    '0'..='9' => Some(0x1D7CE + u - '0' as u32),
                    _ => None,
                },
                Font::Roman => None,
            };
            m.and_then(char::from_u32).unwrap_or(c)
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Style {
    Display,
    Text,
    Script,
    ScriptScript,
}

impl Style {
    fn scale(self) -> f32 {
        match self {
            Style::Display | Style::Text => 1.0,
            Style::Script => 0.72,
            Style::ScriptScript => 0.55,
        }
    }
    fn sup(self) -> Style {
        match self {
            Style::Display | Style::Text => Style::Script,
            _ => Style::ScriptScript,
        }
    }
    fn frac(self) -> Style {
        match self {
            Style::Display => Style::Text,
            Style::Text => Style::Script,
            _ => Style::ScriptScript,
        }
    }
}

enum Item {
    Text { at: Vec2, galley: Arc<Galley> },
    Rule(Rect),
    Path { pts: Vec<Pos2>, width: f32 },
    Dot { c: Pos2, r: f32 },
}

/// Caja maquetada; coordenadas relativas a (borde izquierdo, línea base), y hacia abajo.
#[derive(Default)]
struct MBox {
    w: f32,
    asc: f32,
    desc: f32,
    items: Vec<Item>,
}

impl MBox {
    fn place(&mut self, other: MBox, dx: f32, dy: f32) {
        let off = vec2(dx, dy);
        for it in other.items {
            self.items.push(match it {
                Item::Text { at, galley } => Item::Text {
                    at: at + off,
                    galley,
                },
                Item::Rule(r) => Item::Rule(r.translate(off)),
                Item::Path { pts, width } => Item::Path {
                    pts: pts.into_iter().map(|p| p + off).collect(),
                    width,
                },
                Item::Dot { c, r } => Item::Dot { c: c + off, r },
            });
        }
    }
}

struct Lay<'a> {
    ui: &'a Ui,
    base: f32,
    color: Color32,
}

/// Espacio entre átomos (en 1/18 em), simplificado de la tabla de TeX.
fn spacing(prev: Class, cur: Class) -> f32 {
    use Class::*;
    match (prev, cur) {
        (_, Punct) | (Open, _) | (_, Close) => 0.0,
        (Punct, _) => 3.0,
        (Rel, Rel) => 0.0,
        (Rel, _) | (_, Rel) => 5.0,
        (Bin, _) | (_, Bin) => 4.0,
        (Op, Open) => 0.0,
        (Op, _) | (_, Op) => 3.0,
        _ => 0.0,
    }
}

fn class_of(n: &Node) -> Option<Class> {
    match n {
        Node::Atom { class, .. } => Some(*class),
        Node::BigOp { .. } => Some(Class::Op),
        Node::Scripts { base, .. } => class_of(base),
        Node::Space(_) => None,
        Node::Delim { .. } => Some(Class::Ord),
        _ => Some(Class::Ord),
    }
}

impl Lay<'_> {
    fn size(&self, st: Style) -> f32 {
        self.base * st.scale()
    }
    /// Altura del eje matemático (centro de las rayas de fracción).
    fn axis(&self, st: Style) -> f32 {
        0.25 * self.size(st)
    }
    fn rule(&self, st: Style) -> f32 {
        (0.055 * self.size(st)).max(1.0)
    }

    fn text(&self, s: &str, size: f32, fam: FontFamily) -> MBox {
        let galley =
            self.ui
                .painter()
                .layout_no_wrap(s.to_string(), FontId::new(size, fam), self.color);
        let baseline = galley
            .rows
            .first()
            .and_then(|r| r.glyphs.first())
            .map(|g| g.pos.y)
            .unwrap_or(size * 0.8);
        let w = galley.size().x;
        MBox {
            w,
            asc: 0.74 * size,
            desc: 0.24 * size,
            items: vec![Item::Text {
                at: vec2(0.0, -baseline),
                galley,
            }],
        }
    }

    fn row(&self, nodes: &[Node], st: Style) -> MBox {
        let mut out = MBox::default();
        let mut prev: Option<Class> = None;
        let tight = st >= Style::Script;
        for (k, n) in nodes.iter().enumerate() {
            let mut cls = class_of(n);
            // Un binario al principio o tras otro operador es unario (−x).
            if cls == Some(Class::Bin)
                && matches!(
                    prev,
                    None | Some(Class::Bin | Class::Rel | Class::Open | Class::Punct | Class::Op)
                )
            {
                cls = Some(Class::Ord);
            }
            if cls == Some(Class::Bin)
                && nodes
                    .get(k + 1)
                    .and_then(class_of)
                    .is_none_or(|c| matches!(c, Class::Rel | Class::Close | Class::Punct))
            {
                cls = Some(Class::Ord);
            }
            if let (Some(p), Some(c)) = (prev, cls)
                && !tight
            {
                out.w += spacing(p, c) / 18.0 * self.size(st);
            }
            let b = self.node(n, st);
            out.asc = out.asc.max(b.asc);
            out.desc = out.desc.max(b.desc);
            let x = out.w;
            out.w += b.w;
            out.place(b, x, 0.0);
            if cls.is_some() {
                prev = cls;
            }
        }
        if nodes.is_empty() {
            out.asc = 0.6 * self.size(st);
        }
        out
    }

    fn node(&self, n: &Node, st: Style) -> MBox {
        let size = self.size(st);
        match n {
            Node::Atom { text, font, class } => {
                let fam = match font {
                    Font::Bold if !MATH_FONT.load(Ordering::Relaxed) => theme::bold(),
                    _ => family(),
                };
                let mut b = self.text(&styled(text, *font), size, fam);
                // Las funciones (sin, log…) llevan un respiro antes del argumento.
                if *class == Class::Op {
                    b.w += 0.08 * size;
                }
                b
            }
            Node::Text(s) => self.text(s, size, family()),
            Node::Row(v) => self.row(v, st),
            Node::Space(em) => MBox {
                w: em * size,
                ..Default::default()
            },
            Node::Lines(lines) => {
                let boxes: Vec<MBox> = lines.iter().map(|l| self.node(l, st)).collect();
                let w = boxes.iter().map(|b| b.w).fold(0.0, f32::max);
                let mut out = MBox {
                    w,
                    ..Default::default()
                };
                let mut y = 0.0;
                let n = boxes.len();
                for (k, b) in boxes.into_iter().enumerate() {
                    if k > 0 {
                        y += b.asc + 0.35 * size;
                    } else {
                        out.asc = b.asc;
                    }
                    let (dx, desc) = ((w - b.w) / 2.0, b.desc);
                    out.place(b, dx, y);
                    if k + 1 < n {
                        y += desc;
                    } else {
                        out.desc = y + desc;
                    }
                }
                out
            }
            Node::Frac { num, den, line } => {
                let sub = st.frac();
                let a = self.node(num, sub);
                let b = self.node(den, sub);
                let t = if *line { self.rule(st) } else { 0.0 };
                let gap = if st == Style::Display {
                    0.16 * size
                } else {
                    0.1 * size
                };
                let pad = 0.12 * size;
                let w = a.w.max(b.w) + 2.0 * pad;
                let axis = self.axis(st);
                let ny = -axis - t / 2.0 - gap - a.desc;
                let dy = -axis + t / 2.0 + gap + b.asc;
                let mut out = MBox {
                    w,
                    asc: -ny + a.asc,
                    desc: dy + b.desc,
                    items: vec![],
                };
                if *line {
                    out.items.push(Item::Rule(Rect::from_min_max(
                        pos2(pad * 0.5, -axis - t / 2.0),
                        pos2(w - pad * 0.5, -axis + t / 2.0),
                    )));
                }
                let (ax, bx) = ((w - a.w) / 2.0, (w - b.w) / 2.0);
                out.place(a, ax, ny);
                out.place(b, bx, dy);
                out
            }
            Node::Sqrt { index, body } => {
                let b = self.node(body, st);
                let t = self.rule(st);
                let gap = 0.12 * size;
                let top = -(b.asc + gap + t / 2.0);
                let bottom = b.desc.max(0.1 * size);
                let mid = (top + bottom) / 2.0;
                let ix = index.as_ref().map(|i| self.node(i, Style::ScriptScript));
                let lead = ix
                    .as_ref()
                    .map(|i| (i.w - 0.3 * size).max(0.0))
                    .unwrap_or(0.0);
                let sw = 0.55 * size;
                let x0 = lead + 0.05 * size;
                let pts = vec![
                    pos2(x0, mid + 0.06 * size),
                    pos2(x0 + 0.12 * size, mid - 0.02 * size),
                    pos2(x0 + 0.3 * size, bottom),
                    pos2(x0 + sw, top),
                    pos2(x0 + sw + b.w + 0.1 * size, top),
                ];
                let mut out = MBox {
                    w: x0 + sw + b.w + 0.15 * size,
                    asc: -top + t,
                    desc: bottom,
                    items: vec![Item::Path { pts, width: t }],
                };
                if let Some(i) = ix {
                    let iy = mid - 0.08 * size - i.desc;
                    out.asc = out.asc.max(-iy + i.asc);
                    out.place(i, 0.0, iy);
                }
                out.place(b, x0 + sw + 0.05 * size, 0.0);
                out
            }
            Node::BigOp { sym, .. } => {
                let is_word = sym.chars().all(|c| c.is_ascii_alphabetic());
                if is_word {
                    let mut b = self.text(sym, size, family());
                    b.w += 0.08 * size;
                    return b;
                }
                let integral = matches!(sym.as_str(), "∫" | "∬" | "∭" | "∮");
                let k = match (st, integral) {
                    (Style::Display, true) => 2.0,
                    (Style::Display, false) => 1.55,
                    (_, true) => 1.3,
                    _ => 1.1,
                };
                let big = size * k;
                let b = self.text(sym, big, family());
                // Centrado en el eje: su caja nominal se desplaza hacia abajo.
                let shift = 0.25 * (big - size);
                let mut out = MBox {
                    w: b.w,
                    asc: b.asc - shift,
                    desc: b.desc + shift,
                    items: vec![],
                };
                out.place(b, 0.0, shift);
                out
            }
            Node::Scripts { base, sup, sub } => self.scripts(base, sup, sub, st),
            Node::Delim { open, close, body } => {
                let b = self.node(body, st);
                self.delimited(b, open, close, st)
            }
            Node::Accent { kind, body } => {
                let b = self.node(body, st);
                let t = self.rule(st) * 0.9;
                let w = b.w;
                let top = -b.asc - 0.08 * size;
                let mut out = MBox {
                    w,
                    asc: b.asc,
                    desc: b.desc,
                    items: vec![],
                };
                let cx = w / 2.0 + 0.05 * size;
                let aw = (w * 0.8).clamp(0.3 * size, 0.6 * size);
                match kind {
                    Accent::Hat => {
                        let hw = if w > 1.2 * size { w * 0.45 } else { aw / 2.0 };
                        out.items.push(Item::Path {
                            pts: vec![
                                pos2(cx - hw, top),
                                pos2(cx, top - 0.18 * size),
                                pos2(cx + hw, top),
                            ],
                            width: t,
                        });
                        out.asc += 0.24 * size;
                    }
                    Accent::Bar | Accent::Overline => {
                        let (x0, x1) = if *kind == Accent::Bar && w < 1.2 * size {
                            (cx - aw / 2.0, cx + aw / 2.0)
                        } else {
                            (0.05 * size, w)
                        };
                        out.items.push(Item::Rule(Rect::from_min_max(
                            pos2(x0, top - t),
                            pos2(x1, top),
                        )));
                        out.asc += 0.12 * size + t;
                    }
                    Accent::Vec => {
                        let (x0, x1) = (cx - aw.max(w * 0.45), cx + aw.max(w * 0.45));
                        let y = top - 0.08 * size;
                        let h = 0.1 * size;
                        out.items.push(Item::Path {
                            pts: vec![pos2(x0, y), pos2(x1, y)],
                            width: t,
                        });
                        out.items.push(Item::Path {
                            pts: vec![
                                pos2(x1 - h * 1.4, y - h),
                                pos2(x1, y),
                                pos2(x1 - h * 1.4, y + h),
                            ],
                            width: t,
                        });
                        out.asc += 0.22 * size;
                    }
                    Accent::Dot | Accent::Ddot => {
                        let r = 0.055 * size;
                        let y = top - 0.06 * size;
                        if *kind == Accent::Dot {
                            out.items.push(Item::Dot { c: pos2(cx, y), r });
                        } else {
                            for dx in [-0.13 * size, 0.13 * size] {
                                out.items.push(Item::Dot {
                                    c: pos2(cx + dx, y),
                                    r,
                                });
                            }
                        }
                        out.asc += 0.16 * size;
                    }
                    Accent::Tilde => {
                        let hw = aw.max(w * 0.4);
                        let pts = (0..=16)
                            .map(|k| {
                                let f = k as f32 / 16.0;
                                pos2(
                                    cx - hw + 2.0 * hw * f,
                                    top - 0.08 * size
                                        - (f * std::f32::consts::TAU).sin() * 0.05 * size,
                                )
                            })
                            .collect();
                        out.items.push(Item::Path { pts, width: t });
                        out.asc += 0.2 * size;
                    }
                    Accent::Underline => {
                        let y = b.desc + 0.1 * size;
                        out.items
                            .push(Item::Rule(Rect::from_min_max(pos2(0.0, y), pos2(w, y + t))));
                        out.desc = y + t;
                    }
                }
                out.place(b, 0.0, 0.0);
                out
            }
            Node::Matrix {
                rows,
                open,
                close,
                left,
            } => {
                let sub = if st == Style::Display {
                    Style::Text
                } else {
                    st
                };
                let cells: Vec<Vec<MBox>> = rows
                    .iter()
                    .map(|r| r.iter().map(|c| self.node(c, sub)).collect())
                    .collect();
                let ncol = cells.iter().map(|r| r.len()).max().unwrap_or(0);
                let mut cw = vec![0.0f32; ncol];
                for r in &cells {
                    for (c, b) in r.iter().enumerate() {
                        cw[c] = cw[c].max(b.w);
                    }
                }
                // aligned: pares de columnas derecha|izquierda; cases: todo a la izquierda.
                let aligned = *left && open.is_empty();
                let gap = 0.9 * size;
                let mut xs = vec![0.0f32; ncol];
                let mut x = 0.0;
                for c in 0..ncol {
                    xs[c] = x;
                    x += cw[c];
                    if c + 1 < ncol {
                        x += if aligned && c % 2 == 0 {
                            0.28 * size
                        } else {
                            gap
                        };
                    }
                }
                let mut out = MBox {
                    w: x,
                    ..Default::default()
                };
                let mut y = 0.0;
                let nrows = cells.len();
                for (ri, r) in cells.into_iter().enumerate() {
                    let asc = r.iter().map(|b| b.asc).fold(0.6 * size, f32::max);
                    let desc = r.iter().map(|b| b.desc).fold(0.2 * size, f32::max);
                    if ri == 0 {
                        out.asc = asc;
                    } else {
                        y += asc + 0.3 * size;
                    }
                    for (c, b) in r.into_iter().enumerate() {
                        let dx = if aligned && c % 2 == 0 {
                            cw[c] - b.w
                        } else if *left {
                            0.0
                        } else {
                            (cw[c] - b.w) / 2.0
                        };
                        out.place(b, xs[c] + dx, y);
                    }
                    if ri + 1 < nrows {
                        y += desc;
                    } else {
                        out.desc = y + desc;
                    }
                }
                // Centrado vertical en el eje.
                let h = out.asc + out.desc;
                let axis = self.axis(st);
                let mut fixed = MBox {
                    w: out.w,
                    asc: h / 2.0 + axis,
                    desc: h / 2.0 - axis,
                    items: vec![],
                };
                let dy = out.asc - fixed.asc;
                fixed.place(out, 0.0, dy);
                if open.is_empty() && close.is_empty() {
                    let mut padded = MBox {
                        w: fixed.w + 0.2 * size,
                        asc: fixed.asc,
                        desc: fixed.desc,
                        items: vec![],
                    };
                    padded.place(fixed, 0.1 * size, 0.0);
                    padded
                } else {
                    self.delimited(fixed, open, close, st)
                }
            }
        }
    }

    fn scripts(
        &self,
        base: &Node,
        sup: &Option<Box<Node>>,
        sub: &Option<Box<Node>>,
        st: Style,
    ) -> MBox {
        let size = self.size(st);
        let limits = matches!(base, Node::BigOp { limits: true, .. })
            && (st == Style::Display
                || matches!(base, Node::BigOp { sym, .. } if sym.chars().all(|c| c.is_ascii_alphabetic())));
        let b = self.node(base, st);
        let ss = st.sup();
        let up = sup.as_ref().map(|n| self.node(n, ss));
        let dn = sub.as_ref().map(|n| self.node(n, ss));
        if limits {
            let w =
                b.w.max(up.as_ref().map_or(0.0, |u| u.w))
                    .max(dn.as_ref().map_or(0.0, |d| d.w));
            let gap = 0.1 * size;
            let mut out = MBox {
                w,
                asc: b.asc,
                desc: b.desc,
                items: vec![],
            };
            if let Some(u) = up {
                let y = -b.asc - gap - u.desc;
                out.asc = -y + u.asc;
                let x = (w - u.w) / 2.0;
                out.place(u, x, y);
            }
            if let Some(d) = dn {
                let y = b.desc + gap + d.asc;
                out.desc = y + d.desc;
                let x = (w - d.w) / 2.0;
                out.place(d, x, y);
            }
            let x = (w - b.w) / 2.0;
            out.place(b, x, 0.0);
            return out;
        }
        let integral = matches!(base, Node::BigOp { sym, .. } if sym.starts_with('∫') || sym == "∬" || sym == "∭" || sym == "∮");
        let mut out = MBox {
            w: b.w,
            asc: b.asc,
            desc: b.desc,
            items: vec![],
        };
        let bw = b.w;
        let (base_asc, base_desc) = (b.asc, b.desc);
        out.place(b, 0.0, 0.0);
        let mut sup_y = -(base_asc - 0.32 * size).max(0.36 * size);
        let mut sub_y = (base_desc + 0.05 * size).max(0.18 * size);
        if let (Some(u), Some(d)) = (&up, &dn) {
            // Separación mínima entre ambos índices.
            let gap = (sub_y - d.asc) - (sup_y + u.desc);
            if gap < 0.18 * size {
                let fix = (0.18 * size - gap) / 2.0;
                sup_y -= fix;
                sub_y += fix;
            }
        }
        let mut w = bw;
        if let Some(u) = up {
            let x = bw + if integral { -0.05 * size } else { 0.04 * size };
            out.asc = out.asc.max(-sup_y + u.asc);
            w = w.max(x + u.w);
            out.place(u, x, sup_y);
        }
        if let Some(d) = dn {
            let x = bw + if integral { -0.25 * size } else { 0.02 * size };
            out.desc = out.desc.max(sub_y + d.desc);
            w = w.max(x + d.w);
            out.place(d, x, sub_y);
        }
        out.w = w + 0.04 * size;
        out
    }

    /// Rodea una caja con delimitadores que crecen con ella.
    fn delimited(&self, b: MBox, open: &str, close: &str, st: Style) -> MBox {
        let size = self.size(st);
        let axis = self.axis(st);
        let half = (b.asc - axis).max(b.desc + axis).max(0.5 * size) + 0.08 * size;
        let (top, bottom) = (-axis - half, -axis + half);
        let h = bottom - top;
        let t = self.rule(st) * 1.2;
        let mut out = MBox {
            w: 0.0,
            asc: b.asc.max(-top),
            desc: b.desc.max(bottom),
            items: vec![],
        };
        let small = h <= 1.15 * size;
        let put = |out: &mut MBox, d: &str| {
            if d.is_empty() {
                return;
            }
            if small && d != "‖" {
                let g = self.text(d, size, family());
                let x = out.w;
                out.w += g.w;
                out.place(g, x, 0.0);
                return;
            }
            let dw = (0.28 * size + h * 0.06).min(0.6 * size);
            let x0 = out.w + 0.06 * size;
            let pts = delim_path(d, x0, dw, top, bottom, size);
            for p in pts {
                out.items.push(Item::Path { pts: p, width: t });
            }
            out.w = x0 + dw + 0.08 * size;
        };
        put(&mut out, open);
        let x = out.w + 0.04 * size;
        out.w = x + b.w + 0.04 * size;
        out.place(b, x, 0.0);
        put(&mut out, close);
        out
    }
}

fn quad(a: Pos2, c: Pos2, b: Pos2, n: usize) -> Vec<Pos2> {
    (0..=n)
        .map(|k| {
            let t = k as f32 / n as f32;
            let u = 1.0 - t;
            pos2(
                u * u * a.x + 2.0 * u * t * c.x + t * t * b.x,
                u * u * a.y + 2.0 * u * t * c.y + t * t * b.y,
            )
        })
        .collect()
}

/// Trazos de un delimitador alto entre `top` y `bottom`. Los de cierre son el reflejo
/// horizontal del de apertura.
fn delim_path(d: &str, x0: f32, w: f32, top: f32, bottom: f32, size: f32) -> Vec<Vec<Pos2>> {
    let (xl, xr) = (x0, x0 + w);
    let mid = (top + bottom) / 2.0;
    let (open, flip) = match d {
        ")" => ("(", true),
        "]" => ("[", true),
        "}" => ("{", true),
        "⟩" => ("⟨", true),
        "⌋" => ("⌊", true),
        "⌉" => ("⌈", true),
        other => (other, false),
    };
    let paths = match open {
        "(" => vec![quad(
            pos2(xr, top),
            pos2(xl - w * 0.25, mid),
            pos2(xr, bottom),
            24,
        )],
        "[" => vec![vec![
            pos2(xr, top),
            pos2(xl + w * 0.3, top),
            pos2(xl + w * 0.3, bottom),
            pos2(xr, bottom),
        ]],
        "{" => {
            let xm = xl + w * 0.5;
            let q1 = top + (mid - top) * 0.35;
            let q2 = bottom - (bottom - mid) * 0.35;
            let mut a = quad(pos2(xr, top), pos2(xm - w * 0.05, top), pos2(xm, q1), 8);
            a.extend(quad(pos2(xm, q1), pos2(xm, mid), pos2(xl, mid), 8));
            let mut b = quad(pos2(xl, mid), pos2(xm, mid), pos2(xm, q2), 8);
            b.extend(quad(
                pos2(xm, q2),
                pos2(xm - w * 0.05, bottom),
                pos2(xr, bottom),
                8,
            ));
            vec![a, b]
        }
        "⟨" => vec![vec![
            pos2(xr, top),
            pos2(xl + w * 0.15, mid),
            pos2(xr, bottom),
        ]],
        "⌊" => vec![vec![
            pos2(xl + w * 0.3, top),
            pos2(xl + w * 0.3, bottom),
            pos2(xr, bottom),
        ]],
        "⌈" => vec![vec![
            pos2(xr, top),
            pos2(xl + w * 0.3, top),
            pos2(xl + w * 0.3, bottom),
        ]],
        "‖" => {
            let (c, g) = ((xl + xr) / 2.0, 0.07 * size);
            vec![
                vec![pos2(c - g, top), pos2(c - g, bottom)],
                vec![pos2(c + g, top), pos2(c + g, bottom)],
            ]
        }
        "/" => vec![vec![pos2(xr, top), pos2(xl, bottom)]],
        _ => {
            let c = (xl + xr) / 2.0;
            vec![vec![pos2(c, top), pos2(c, bottom)]]
        }
    };
    if !flip {
        return paths;
    }
    paths
        .into_iter()
        .map(|v| v.into_iter().map(|p| pos2(xl + xr - p.x, p.y)).collect())
        .collect()
}

/// Fórmula maquetada lista para dibujar.
pub struct Formula {
    b: MBox,
}

impl Formula {
    pub fn size(&self) -> Vec2 {
        vec2(self.b.w, self.b.asc + self.b.desc)
    }
    /// Dibuja con la esquina superior izquierda en `at`.
    pub fn paint(&self, painter: &egui::Painter, at: Pos2, color: Color32) {
        let origin = at + vec2(0.0, self.b.asc);
        for it in &self.b.items {
            match it {
                Item::Text { at, galley } => {
                    painter.galley(origin + *at, galley.clone(), color);
                }
                Item::Rule(r) => {
                    painter.rect_filled(r.translate(origin.to_vec2()), 0.0, color);
                }
                Item::Path { pts, width } => {
                    let pts: Vec<Pos2> = pts.iter().map(|p| *p + origin.to_vec2()).collect();
                    painter.add(Shape::line(pts, Stroke::new(*width, color)));
                }
                Item::Dot { c, r } => {
                    painter.circle_filled(*c + origin.to_vec2(), *r, color);
                }
            }
        }
    }
}

/// Maqueta una fórmula (estilo display).
pub fn layout(ui: &Ui, src: &str, size: f32, color: Color32) -> Result<Formula, String> {
    let tree = latex::parse(src)?;
    let lay = Lay {
        ui,
        base: size,
        color,
    };
    Ok(Formula {
        b: lay.node(&tree, Style::Display),
    })
}

fn edit_id(block: Id) -> egui::Id {
    egui::Id::new(("eq-edit", block))
}

/// Bloque «Ecuación»: la fórmula centrada; al pulsarla se edita el código debajo.
pub fn block(ui: &mut Ui, b: &mut Block, locked: bool, base: f32) -> bool {
    let p = pal();
    let ctx = ui.ctx().clone();
    let mut changed = false;
    let eid = edit_id(b.id);
    if WANT_EDIT.lock().unwrap().take_if(|x| *x == b.id).is_some() {
        ctx.data_mut(|d| d.insert_temp(eid, true));
        ctx.memory_mut(|m| m.request_focus(egui::Id::new(("eq-src", b.id))));
    }
    let editing = !locked && ctx.data(|d| d.get_temp::<bool>(eid).unwrap_or(false));
    let w = ui.available_width();
    let size = base * 1.3;

    ui.vertical(|ui| {
        ui.set_width(w);
        let formula = (!b.text.trim().is_empty()).then(|| layout(ui, &b.text, size, p.text));
        let (h, inner) = match &formula {
            Some(Ok(f)) => (f.size().y + 24.0, Some(f)),
            _ => (44.0, None),
        };
        let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
        let hovered = resp.hovered() && !locked;
        if editing {
            ui.painter()
                .rect_filled(rect, 6.0, p.hover.gamma_multiply(0.7));
        } else if hovered {
            ui.painter()
                .rect_filled(rect, 6.0, p.hover.gamma_multiply(0.5));
        }
        match (&formula, inner) {
            (Some(_), Some(f)) => {
                let s = f.size();
                // Si no cabe, se reduce para encajar en el ancho.
                let at = pos2(
                    (rect.center().x - s.x / 2.0).max(rect.left() + 8.0),
                    rect.top() + 12.0,
                );
                f.paint(&ui.painter().with_clip_rect(rect), at, p.text);
            }
            (Some(Err(e)), _) => {
                ui.painter()
                    .rect_filled(rect, 6.0, p.danger.gamma_multiply(0.08));
                icons::paint(
                    ui,
                    icons::sigma(),
                    Rect::from_center_size(
                        pos2(rect.left() + 20.0, rect.center().y),
                        Vec2::splat(16.0),
                    ),
                    p.danger,
                );
                ui.painter().with_clip_rect(rect).text(
                    pos2(rect.left() + 38.0, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    crate::i18n::tr_args("math.equation_error", &[("e", e.to_string())]),
                    FontId::new(13.0, FontFamily::Proportional),
                    p.danger,
                );
            }
            _ => {
                ui.painter()
                    .rect_filled(rect, 6.0, p.hover.gamma_multiply(0.6));
                icons::paint(
                    ui,
                    icons::sigma(),
                    Rect::from_center_size(
                        pos2(rect.left() + 20.0, rect.center().y),
                        Vec2::splat(16.0),
                    ),
                    p.muted,
                );
                ui.painter().text(
                    pos2(rect.left() + 38.0, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    tr("math.add_a_tex_equation"),
                    FontId::new(14.0, FontFamily::Proportional),
                    p.muted,
                );
            }
        }
        if !locked {
            let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
            if resp.clicked() {
                ctx.data_mut(|d| d.insert_temp(eid, !editing));
                if !editing {
                    ctx.memory_mut(|m| m.request_focus(egui::Id::new(("eq-src", b.id))));
                }
            }
        }
        if editing {
            ui.add_space(6.0);
            let mut close = false;
            egui::Frame::new()
                .fill(p.bg)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(8)
                .inner_margin(10)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let src_id = egui::Id::new(("eq-src", b.id));
                    let ed = ui.add(
                        egui::TextEdit::multiline(&mut b.text)
                            .id(src_id)
                            .font(FontId::new(14.0, FontFamily::Monospace))
                            .hint_text(r"x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}")
                            .desired_rows(2)
                            .desired_width(f32::INFINITY)
                            .frame(false),
                    );
                    if ed.changed() {
                        changed = true;
                    }
                    if ed.has_focus()
                        && ui.input_mut(|i| {
                            i.consume_key(Modifiers::COMMAND, Key::Enter)
                                || i.consume_key(Modifiers::NONE, Key::Escape)
                        })
                    {
                        close = true;
                    }
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(tr("math.ctrl_enter_to_finish_supports"))
                                .size(11.5)
                                .color(p.muted),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if theme::primary_button(
                                ui,
                                Some(icons::corner_down_left()),
                                tr("math.done"),
                            )
                            .clicked()
                            {
                                close = true;
                            }
                        });
                    });
                });
            if close {
                ctx.data_mut(|d| d.insert_temp(eid, false));
                ctx.memory_mut(|m| m.surrender_focus(egui::Id::new(("eq-src", b.id))));
            }
        }
    });
    changed
}
