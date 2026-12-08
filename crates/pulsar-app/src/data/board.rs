//! Tablero libre (experimental, al estilo «edgeless» de AFFiNE): en el documento se ve
//! como un lienzo en miniatura; a pantalla completa tiene barra de herramientas abajo
//! (selección, frames, conectores, enlaces, texto, lápiz, borrador, formas, mapa mental
//! y stickers). El contenido vive en `Block::board` y se guarda con la página.

use crate::i18n::tr;
use crate::icons;
use crate::theme::{self, pal};
use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontFamily, FontId, ImageSource, Key, Modifiers,
    PointerButton, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};
use pulsar_core::board::{Board, ConnStyle, Elem, Element, End, MindMap, Rgba, ShapeKind};
use pulsar_core::{Block, Id};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex};

static ENABLED: AtomicBool = AtomicBool::new(false);

/// Lo fija la app cada fotograma según Configuración → Funciones experimentales.
pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}
pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// Color «automático»: el del texto del tema (trazos que se ven en claro y oscuro).
const AUTO: Rgba = [0, 0, 0, 1];
const SEL: Color32 = Color32::from_rgb(0x1E, 0x96, 0xEB);

const PALETTE: [Rgba; 11] = [
    [0xF4, 0x6F, 0x6F, 255],
    [0xFF, 0x8C, 0x38, 255],
    [0xFF, 0xCF, 0x4A, 255],
    [0x4C, 0xC3, 0x6D, 255],
    [0x84, 0xCF, 0xF5, 255],
    [0x6E, 0x52, 0xDF, 255],
    [0xE9, 0x6E, 0xA8, 255],
    [0x8E, 0x8E, 0x93, 255],
    [0xFF, 0xFF, 0xFF, 255],
    [0x14, 0x14, 0x14, 255],
    AUTO,
];
const NONE: Rgba = [0, 0, 0, 0];

fn col(c: Rgba) -> Color32 {
    if c == AUTO {
        pal().text
    } else {
        Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])
    }
}

/// Tablero inicial de los comandos «/Frame» (0) y «/Mapa mental» (1).
pub fn template(t: u8) -> Board {
    let mut b = Board::default();
    if t == 1 {
        b.add_mind_map([0.0, 0.0], MindMap::Right);
    } else {
        b.add_frame([0.0, 0.0], 640.0, 16.0 / 9.0);
    }
    b
}

// ---------------------------------------------------------------- stickers

#[derive(Clone, Copy, PartialEq, Eq)]
enum Cat {
    Arrows,
    Doodles,
    Labels,
    Emoji,
}

const CATS: [(Cat, &str); 4] = [
    (Cat::Arrows, "board.arrows"),
    (Cat::Doodles, "board.doodles"),
    (Cat::Labels, "board.labels"),
    (Cat::Emoji, "board.emoji"),
];

macro_rules! svg_stickers {
    ($($name:literal, $cat:expr, $keys:literal;)*) => {
        fn svg_source(name: &str) -> Option<ImageSource<'static>> {
            match name {
                $($name => Some(egui::include_image!(concat!("../../assets/stickers/", $name, ".svg"))),)*
                _ => None,
            }
        }
        const SVG_STICKERS: &[(&str, Cat, &str)] = &[$(($name, $cat, $keys)),*];
    };
}

svg_stickers! {
    "arrow-curve", Cat::Arrows, "flecha curva arrow";
    "arrow-loop", Cat::Arrows, "flecha bucle loop arrow";
    "arrow-squiggle", Cat::Arrows, "flecha ondulada garabato arrow";
    "arrow-sketch", Cat::Arrows, "flecha boceto diagonal arrow";
    "arrow-double", Cat::Arrows, "flecha doble arrow";
    "arrow-down", Cat::Arrows, "flecha abajo curva arrow";
    "arrow-zigzag", Cat::Arrows, "flecha zigzag arrow";
    "arrow-back", Cat::Arrows, "flecha vuelta atrás arrow";
    "doodle-star", Cat::Doodles, "estrella star";
    "doodle-heart", Cat::Doodles, "corazón corazon heart amor";
    "doodle-sparkle", Cat::Doodles, "brillo destello sparkle";
    "doodle-crown", Cat::Doodles, "corona crown";
    "doodle-bolt", Cat::Doodles, "rayo bolt energía";
    "doodle-warning", Cat::Doodles, "aviso peligro warning atención";
    "doodle-check", Cat::Doodles, "check hecho visto ok";
    "doodle-cross", Cat::Doodles, "cruz x no error";
    "doodle-cloud", Cat::Doodles, "nube cloud";
    "doodle-pin", Cat::Doodles, "chincheta pin";
    "doodle-smile", Cat::Doodles, "sonrisa cara feliz smile";
    "doodle-info", Cat::Doodles, "info información";
}

const LABELS: [(&str, usize); 10] = [
    ("+1", 0),
    ("board.ok", 3),
    ("board.done", 3),
    ("board.idea", 2),
    ("board.important", 0),
    ("board.in_progress", 4),
    ("board.review", 1),
    ("¿?", 5),
    ("board.new", 6),
    ("Local first", 7),
];

const EMOJI: &str = "👍 ❤️ 🔥 ⭐ ✅ ❌ 💡 🎉 🚀 📌 ⚠️ ❓ 😀 😂 😍 🤔 😎 😢 😡 🙌 👏 💪 👀 🎯 📈 📉 🗓️ ⏰ 💬 📝 🔒 🔑 🏆 🎁 🌱 🌈 ☕ 🍕 🐷 🐱 🐶 🦄";

/// Stickers de una categoría (nombres tal como se guardan en el elemento).
fn stickers(cat: Cat, q: &str) -> Vec<String> {
    let q = q.trim().to_lowercase();
    let ok = |keys: &str| q.is_empty() || keys.to_lowercase().contains(&q);
    match cat {
        Cat::Arrows | Cat::Doodles => SVG_STICKERS
            .iter()
            .filter(|(_, c, k)| *c == cat && ok(k))
            .map(|(n, _, _)| n.to_string())
            .collect(),
        Cat::Labels => LABELS
            .iter()
            .map(|(t, c)| (tr(t), c))
            .filter(|(t, _)| ok(&format!("etiqueta label {t}")))
            .map(|(t, c)| format!("label:{c}:{t}"))
            .collect(),
        Cat::Emoji => EMOJI
            .split(' ')
            .filter(|_| q.is_empty() || "emoji cara".contains(&q))
            .map(|e| format!("emoji:{e}"))
            .collect(),
    }
}

fn paint_sticker(ui: &Ui, painter: &egui::Painter, name: &str, rect: Rect) {
    let p = pal();
    if let Some(e) = name.strip_prefix("emoji:") {
        crate::emoji::paint_icon(ui, rect, e, rect.height() * 0.8);
    } else if let Some(rest) = name.strip_prefix("label:") {
        let (c, text) = rest.split_once(':').unwrap_or(("0", rest));
        let c = PALETTE[c.parse::<usize>().unwrap_or(0) % 8];
        let r = rect.shrink(rect.height() * 0.08);
        let rad = (r.height() * 0.22) as u8;
        painter.rect_filled(
            r.translate(vec2(2.0, 3.0) * rect.height() / 60.0),
            rad,
            Color32::from_black_alpha(60),
        );
        painter.rect(
            r,
            rad,
            col(c),
            Stroke::new((r.height() * 0.07).max(1.0), Color32::WHITE),
            StrokeKind::Inside,
        );
        let size = (r.height() * 0.42).max(2.0);
        let dark = (c[0] as u32 + c[1] as u32 + c[2] as u32) > 520;
        painter.text(
            r.center(),
            Align2::CENTER_CENTER,
            text,
            FontId::new(size, theme::bold()),
            if dark {
                Color32::from_rgb(20, 20, 20)
            } else {
                Color32::WHITE
            },
        );
    } else if let Some(src) = svg_source(name) {
        // Tamaño de rasterizado escalonado: no se crea una textura por cada zoom.
        let px = rect.width().max(rect.height()) * ui.ctx().pixels_per_point();
        let q = [64.0f32, 128.0, 256.0, 512.0]
            .into_iter()
            .find(|q| *q >= px)
            .unwrap_or(512.0);
        let mut img =
            egui::Image::new(src).fit_to_exact_size(Vec2::splat(q / ui.ctx().pixels_per_point()));
        if name.starts_with("arrow-") {
            img = img.tint(p.text);
        }
        img.paint_at(ui, rect);
    }
}

/// Proporción del sticker (ancho / alto).
fn sticker_aspect(name: &str) -> f32 {
    match name.strip_prefix("label:") {
        Some(rest) => {
            let t = rest.split_once(':').map(|x| x.1).unwrap_or(rest);
            (0.9 + t.chars().count() as f32 * 0.32).clamp(1.4, 4.2)
        }
        None => 1.0,
    }
}

// ---------------------------------------------------------------- transformación

#[derive(Clone, Copy)]
struct View {
    /// Posición en pantalla del origen del lienzo.
    origin: Pos2,
    zoom: f32,
}

impl View {
    fn s(&self, p: [f32; 2]) -> Pos2 {
        self.origin + vec2(p[0], p[1]) * self.zoom
    }
    fn w(&self, p: Pos2) -> [f32; 2] {
        let v = (p - self.origin) / self.zoom;
        [v.x, v.y]
    }
    fn rect(&self, r: [f32; 4]) -> Rect {
        Rect::from_min_max(self.s([r[0], r[1]]), self.s([r[2], r[3]]))
    }
}

/// Encaja un rectángulo del lienzo en `area` (zoom máximo `max`).
fn fit(bounds: [f32; 4], area: Rect, pad: f32, max: f32) -> View {
    let (w, h) = (
        (bounds[2] - bounds[0]).max(1.0),
        (bounds[3] - bounds[1]).max(1.0),
    );
    let zoom = ((area.width() - 2.0 * pad) / w)
        .min((area.height() - 2.0 * pad) / h)
        .clamp(0.05, max);
    let c = vec2((bounds[0] + bounds[2]) / 2.0, (bounds[1] + bounds[3]) / 2.0);
    View {
        origin: area.center() - c * zoom,
        zoom,
    }
}

fn font(size: f32, fam: FontFamily) -> FontId {
    // Medio píxel de resolución: no se llena el atlas de fuentes al hacer zoom.
    FontId::new(((size * 2.0).round() / 2.0).max(1.0), fam)
}

// ---------------------------------------------------------------- notas de texto

#[derive(Clone, Copy, PartialEq)]
enum Line {
    P,
    H(u8),
    Quote,
    Bullet,
    Num,
    Todo(bool),
    Code,
}

/// Prefijos de los estilos de línea, en el orden de la barra de texto.
const STYLES: [(&str, &str); 12] = [
    ("", "board.text"),
    ("# ", "board.heading_1"),
    ("## ", "board.heading_2"),
    ("### ", "board.heading_3"),
    ("#### ", "board.heading_4"),
    ("##### ", "board.heading_5"),
    ("###### ", "board.heading_6"),
    ("```", "board.code"),
    ("> ", "board.quote"),
    ("- ", "board.list"),
    ("1. ", "board.numbered_list"),
    ("[ ] ", "board.task"),
];

fn split_line(l: &str) -> (Line, &str) {
    let hashes = l.chars().take_while(|c| *c == '#').count();
    if (1..=6).contains(&hashes) && l[hashes..].starts_with(' ') {
        return (Line::H(hashes as u8), &l[hashes + 1..]);
    }
    if let Some(r) = l.strip_prefix("> ") {
        return (Line::Quote, r);
    }
    if let Some(r) = l.strip_prefix("- ").or_else(|| l.strip_prefix("* ")) {
        return (Line::Bullet, r);
    }
    if let Some(r) = l.strip_prefix("[ ] ") {
        return (Line::Todo(false), r);
    }
    if let Some(r) = l.strip_prefix("[x] ").or_else(|| l.strip_prefix("[X] ")) {
        return (Line::Todo(true), r);
    }
    let digits = l.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits > 0 && l[digits..].starts_with(". ") {
        return (Line::Num, &l[digits + 2..]);
    }
    (Line::P, l)
}

/// Cambia el estilo de una línea (quita el prefijo que tuviera).
fn restyle(line: &str, prefix: &str) -> String {
    let (_, body) = split_line(line);
    format!("{prefix}{body}")
}

/// Dibuja (si `paint`) una nota de texto y devuelve su altura en unidades del lienzo.
fn text_note(
    ui: &Ui,
    painter: &egui::Painter,
    e: &Element,
    text: &str,
    color: Color32,
    v: &View,
    paint: bool,
) -> f32 {
    let p = pal();
    let z = v.zoom;
    let mut y = 0.0f32;
    let mut code = false;
    let mut num = 0;
    let width = e.w;
    for raw in text.split('\n') {
        if raw.trim_start().starts_with("```") {
            code = !code;
            continue;
        }
        let (kind, body) = if code {
            (Line::Code, raw)
        } else {
            split_line(raw)
        };
        if kind == Line::Num {
            num += 1;
        } else if kind != Line::Code {
            num = 0;
        }
        let (size, fam, indent) = match kind {
            Line::H(n) => (
                [30.0, 26.0, 22.0, 19.0, 17.0, 15.5][(n - 1) as usize],
                theme::bold(),
                0.0,
            ),
            Line::Code => (14.0, FontFamily::Monospace, 10.0),
            Line::Quote => (16.0, FontFamily::Proportional, 14.0),
            Line::Bullet | Line::Num | Line::Todo(_) => (16.0, FontFamily::Proportional, 22.0),
            Line::P => (16.0, FontFamily::Proportional, 0.0),
        };
        let wrap = ((width - indent - if kind == Line::Code { 10.0 } else { 0.0 }) * z).max(4.0);
        let tcolor = if matches!(kind, Line::Todo(true)) {
            color.gamma_multiply(0.5)
        } else {
            color
        };
        let galley = painter.layout(body.to_string(), font(size * z, fam), tcolor, wrap);
        let h = (galley.size().y / z).max(size * 1.3);
        let top = e.y + y;
        if paint {
            let at = v.s([e.x + indent, top]);
            let line_mid = v.s([e.x, top + size * 0.68]).y;
            match kind {
                Line::Code => {
                    painter.rect_filled(
                        v.rect([e.x, top - 2.0, e.x + width, top + h + 2.0]),
                        0.0,
                        p.code_bg,
                    );
                }
                Line::Quote => {
                    painter.rect_filled(
                        v.rect([e.x, top, e.x + 3.0, top + h]),
                        0.0,
                        color.gamma_multiply(0.6),
                    );
                }
                Line::Bullet => {
                    painter.circle_filled(pos2(v.s([e.x + 8.0, 0.0]).x, line_mid), 2.6 * z, color);
                }
                Line::Num => {
                    painter.text(
                        pos2(v.s([e.x + 16.0, 0.0]).x, at.y),
                        Align2::RIGHT_TOP,
                        format!("{num}."),
                        font(size * z, FontFamily::Proportional),
                        color,
                    );
                }
                Line::Todo(done) => {
                    let r = Rect::from_center_size(
                        pos2(v.s([e.x + 8.0, 0.0]).x, line_mid),
                        Vec2::splat(13.0 * z),
                    );
                    if done {
                        painter.rect_filled(r, 3.0 * z, SEL);
                        painter.add(Shape::line(
                            vec![
                                r.left_center() + vec2(3.0 * z, 0.0),
                                r.center_bottom() + vec2(-z, -3.0 * z),
                                r.right_top() + vec2(-3.0 * z, 3.0 * z),
                            ],
                            Stroke::new(1.6 * z, Color32::WHITE),
                        ));
                    } else {
                        painter.rect_stroke(
                            r,
                            3.0 * z,
                            Stroke::new(1.4 * z, color),
                            StrokeKind::Inside,
                        );
                    }
                }
                _ => {}
            }
            let at = if kind == Line::Code {
                at + vec2(5.0 * z, 0.0)
            } else {
                at
            };
            painter.galley(at, galley, tcolor);
        }
        y += h + if matches!(kind, Line::H(_)) { 4.0 } else { 2.0 };
    }
    let _ = ui;
    y.max(24.0)
}

// ---------------------------------------------------------------- dibujo

fn sample_cubic(a: Pos2, c1: Pos2, c2: Pos2, b: Pos2, n: usize) -> Vec<Pos2> {
    (0..=n)
        .map(|k| {
            let t = k as f32 / n as f32;
            let u = 1.0 - t;
            (a.to_vec2() * (u * u * u)
                + c1.to_vec2() * (3.0 * u * u * t)
                + c2.to_vec2() * (3.0 * u * t * t)
                + b.to_vec2() * (t * t * t))
                .to_pos2()
        })
        .collect()
}

/// Recorrido de un conector en coordenadas del lienzo.
fn conn_path(a: [f32; 2], b: [f32; 2], style: ConnStyle) -> Vec<Pos2> {
    let (a, b) = (pos2(a[0], a[1]), pos2(b[0], b[1]));
    let d = b - a;
    let horizontal = d.x.abs() >= d.y.abs();
    match style {
        ConnStyle::Straight => vec![a, b],
        ConnStyle::Curve => {
            let (c1, c2) = if horizontal {
                (a + vec2(d.x * 0.5, 0.0), b - vec2(d.x * 0.5, 0.0))
            } else {
                (a + vec2(0.0, d.y * 0.5), b - vec2(0.0, d.y * 0.5))
            };
            sample_cubic(a, c1, c2, b, 28)
        }
        ConnStyle::Elbow => {
            if horizontal {
                let mx = (a.x + b.x) / 2.0;
                vec![a, pos2(mx, a.y), pos2(mx, b.y), b]
            } else {
                let my = (a.y + b.y) / 2.0;
                vec![a, pos2(a.x, my), pos2(b.x, my), b]
            }
        }
    }
}

fn shape_points(kind: ShapeKind, r: Rect) -> Option<Vec<Pos2>> {
    match kind {
        ShapeKind::Diamond => Some(vec![
            r.center_top(),
            r.right_center(),
            r.center_bottom(),
            r.left_center(),
        ]),
        ShapeKind::Triangle => Some(vec![r.center_top(), r.right_bottom(), r.left_bottom()]),
        _ => None,
    }
}

fn link_title(titles: &HashMap<Id, (String, String)>, t: Id) -> (String, String) {
    titles
        .get(&t)
        .cloned()
        .map(|(i, s)| (if i.is_empty() { "📄".into() } else { i }, s))
        .unwrap_or_else(|| ("📄".into(), tr("board.page_deleted").into()))
}

/// Dibuja el tablero. Devuelve la altura medida de cada nota de texto (para ajustarla).
fn paint_board(
    ui: &Ui,
    painter: &egui::Painter,
    board: &Board,
    v: &View,
    titles: &HashMap<Id, (String, String)>,
    skip_text: Option<Id>,
) -> Vec<(Id, f32)> {
    let p = pal();
    let z = v.zoom;
    let mut heights = vec![];
    // Los frames van siempre al fondo.
    let order = board
        .elements
        .iter()
        .filter(|e| e.is_frame())
        .chain(board.elements.iter().filter(|e| !e.is_frame()));
    for e in order {
        let r = v.rect(e.rect());
        match &e.kind {
            Elem::Frame { title } => {
                painter.rect_filled(r, 0.0, p.text.gamma_multiply(0.015));
                painter.rect_stroke(
                    r,
                    0.0,
                    Stroke::new(1.0, p.faint.gamma_multiply(0.8)),
                    StrokeKind::Inside,
                );
                let g = painter.layout_no_wrap(
                    title.clone(),
                    FontId::new(12.0, theme::medium()),
                    Color32::from_rgb(20, 20, 20),
                );
                let pill = Rect::from_min_size(
                    r.left_top() - vec2(0.0, g.size().y + 10.0),
                    g.size() + vec2(12.0, 6.0),
                );
                if skip_text != Some(e.id) {
                    // Etiqueta blanca como en AFFiNE; en tema claro, con borde.
                    painter.rect(
                        pill,
                        4.0,
                        Color32::WHITE,
                        Stroke::new(
                            1.0,
                            if theme::is_dark() {
                                Color32::TRANSPARENT
                            } else {
                                p.border
                            },
                        ),
                        StrokeKind::Inside,
                    );
                    painter.galley(pill.min + vec2(6.0, 3.0), g, Color32::BLACK);
                }
            }
            Elem::Shape {
                shape,
                fill,
                stroke,
                text,
                color,
            } => {
                let sw = (2.5 * z).max(1.0);
                let st = Stroke::new(sw, col(*stroke));
                let inner = r.shrink(sw / 2.0);
                match shape {
                    ShapeKind::Rect => {
                        painter.rect(inner, 0.0, col(*fill), st, StrokeKind::Middle);
                    }
                    ShapeKind::RoundRect => {
                        let rad = (inner.height().min(inner.width()) * 0.18).min(255.0) as u8;
                        // Borde grueso como los nodos de mapa mental de AFFiNE.
                        painter.rect(
                            inner,
                            rad,
                            col(*fill),
                            Stroke::new((4.0 * z).max(1.0), col(*stroke)),
                            StrokeKind::Middle,
                        );
                    }
                    ShapeKind::Ellipse => {
                        let pts: Vec<Pos2> = (0..64)
                            .map(|k| {
                                let a = k as f32 / 64.0 * std::f32::consts::TAU;
                                inner.center()
                                    + vec2(
                                        a.cos() * inner.width() / 2.0,
                                        a.sin() * inner.height() / 2.0,
                                    )
                            })
                            .collect();
                        painter.add(Shape::convex_polygon(pts, col(*fill), st));
                    }
                    k => {
                        if let Some(pts) = shape_points(*k, inner) {
                            painter.add(Shape::convex_polygon(pts, col(*fill), st));
                        }
                    }
                }
                if !text.is_empty() && skip_text != Some(e.id) {
                    let g = painter.layout(
                        text.clone(),
                        font(18.0 * z, theme::medium()),
                        col(*color),
                        (r.width() - 16.0 * z).max(4.0),
                    );
                    let at = r.center() - g.size() / 2.0;
                    painter.with_clip_rect(r).galley(at, g, col(*color));
                }
            }
            Elem::Text { text, color } => {
                let h = text_note(
                    ui,
                    painter,
                    e,
                    text,
                    col(*color),
                    v,
                    skip_text != Some(e.id),
                );
                heights.push((e.id, h));
            }
            Elem::Stroke {
                points,
                color,
                width,
                marker,
            } => {
                let c = if *marker {
                    col(*color).gamma_multiply(0.4)
                } else {
                    col(*color)
                };
                let w = if *marker { width * 3.0 } else { *width };
                let pts: Vec<Pos2> = points
                    .iter()
                    .map(|q| v.s([e.x + q[0], e.y + q[1]]))
                    .collect();
                if pts.len() == 1 {
                    painter.circle_filled(pts[0], w * z / 2.0, c);
                } else {
                    painter.add(Shape::line(pts, Stroke::new((w * z).max(0.5), c)));
                }
            }
            Elem::Connector {
                from,
                to,
                style,
                color,
                width,
                arrow,
            } => {
                let (a, b) = board.connector_ends(from, to, *style);
                let pts: Vec<Pos2> = conn_path(a, b, *style)
                    .into_iter()
                    .map(|q| v.s([q.x, q.y]))
                    .collect();
                let c = col(*color);
                let w = (width * z).max(0.6);
                if *arrow && pts.len() >= 2 {
                    let tip = pts[pts.len() - 1];
                    let prev = pts
                        .iter()
                        .rev()
                        .find(|q| q.distance(tip) > 1.0)
                        .copied()
                        .unwrap_or(pts[0]);
                    let dir = (tip - prev).normalized();
                    let n = vec2(-dir.y, dir.x);
                    let len = (9.0 + width * 2.0) * z;
                    let base = tip - dir * len;
                    let mut line = pts.clone();
                    if let Some(last) = line.last_mut() {
                        *last = base + dir * 0.5;
                    }
                    painter.add(Shape::line(line, Stroke::new(w, c)));
                    painter.add(Shape::convex_polygon(
                        vec![tip, base + n * len * 0.5, base - n * len * 0.5],
                        c,
                        Stroke::NONE,
                    ));
                } else {
                    painter.add(Shape::line(pts, Stroke::new(w, c)));
                }
            }
            Elem::Link { target } => {
                let (icon, title) = link_title(titles, *target);
                painter.rect(
                    r,
                    (8.0 * z).min(255.0) as u8,
                    p.card,
                    Stroke::new(1.0, p.border),
                    StrokeKind::Inside,
                );
                let isz = 22.0 * z;
                let ir = Rect::from_center_size(
                    pos2(r.left() + 26.0 * z, r.center().y),
                    Vec2::splat(isz),
                );
                crate::emoji::paint_icon(ui, ir, &icon, isz * 0.8);
                let clip = painter.with_clip_rect(r.shrink(2.0));
                clip.text(
                    pos2(r.left() + 48.0 * z, r.center().y - 8.0 * z),
                    Align2::LEFT_CENTER,
                    title,
                    font(15.0 * z, theme::semibold()),
                    p.text,
                );
                clip.text(
                    pos2(r.left() + 48.0 * z, r.center().y + 11.0 * z),
                    Align2::LEFT_CENTER,
                    tr("board.page_double_click_to_open"),
                    font(11.5 * z, FontFamily::Proportional),
                    p.muted,
                );
            }
            Elem::Sticker { name } => paint_sticker(ui, painter, name, r),
        }
    }
    heights
}

fn dot_grid(painter: &egui::Painter, area: Rect, v: &View) {
    let p = pal();
    let mut step = 24.0 * v.zoom;
    while step < 12.0 {
        step *= 2.0;
    }
    let off = vec2(
        (v.origin.x - area.left()).rem_euclid(step),
        (v.origin.y - area.top()).rem_euclid(step),
    );
    let c = p.faint.gamma_multiply(0.35);
    let mut x = area.left() + off.x;
    while x < area.right() {
        let mut y = area.top() + off.y;
        while y < area.bottom() {
            painter.rect_filled(Rect::from_center_size(pos2(x, y), Vec2::splat(1.4)), 0.0, c);
            y += step;
        }
        x += step;
    }
}

// ---------------------------------------------------------------- impacto

fn dist_seg(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_sq().max(1e-6)).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

fn dist_poly(p: Pos2, pts: &[Pos2]) -> f32 {
    match pts.len() {
        0 => f32::INFINITY,
        1 => p.distance(pts[0]),
        _ => pts
            .windows(2)
            .map(|w| dist_seg(p, w[0], w[1]))
            .fold(f32::INFINITY, f32::min),
    }
}

/// ¿Toca el punto `q` (lienzo) al elemento? `tol` en unidades del lienzo.
fn hits(board: &Board, e: &Element, q: [f32; 2], tol: f32) -> bool {
    let qp = pos2(q[0], q[1]);
    match &e.kind {
        Elem::Stroke {
            points,
            width,
            marker,
            ..
        } => {
            let pts: Vec<Pos2> = points
                .iter()
                .map(|p| pos2(e.x + p[0], e.y + p[1]))
                .collect();
            let w = if *marker { width * 3.0 } else { *width };
            dist_poly(qp, &pts) <= tol + w / 2.0
        }
        Elem::Connector {
            from,
            to,
            style,
            width,
            ..
        } => {
            let (a, b) = board.connector_ends(from, to, *style);
            dist_poly(qp, &conn_path(a, b, *style)) <= tol + width / 2.0
        }
        Elem::Frame { .. } => {
            // Un frame se coge por el borde o por el título, no por dentro.
            let r = Rect::from_min_max(pos2(e.x, e.y), pos2(e.x + e.w, e.y + e.h));
            let th = tol * 26.0 / 6.0;
            let title = Rect::from_min_size(pos2(e.x, e.y - th), vec2(th * 3.5, th));
            (r.expand(tol).contains(qp) && !r.shrink(tol).contains(qp)) || title.contains(qp)
        }
        _ => {
            let r = e.rect();
            q[0] >= r[0] - tol && q[0] <= r[2] + tol && q[1] >= r[1] - tol && q[1] <= r[3] + tol
        }
    }
}

/// Elemento de más arriba bajo el punto (los frames, solo si no hay otro).
fn pick(board: &Board, q: [f32; 2], tol: f32) -> Option<Id> {
    board
        .elements
        .iter()
        .rev()
        .filter(|e| !e.is_frame())
        .find(|e| hits(board, e, q, tol))
        .or_else(|| {
            board
                .elements
                .iter()
                .rev()
                .filter(|e| e.is_frame())
                .find(|e| hits(board, e, q, tol))
        })
        .map(|e| e.id)
}

/// Elemento al que se puede enganchar un conector bajo el punto.
fn pick_anchor(board: &Board, q: [f32; 2], skip: Id) -> Option<Id> {
    board
        .elements
        .iter()
        .rev()
        .filter(|e| e.id != skip && !e.is_connector() && !matches!(e.kind, Elem::Stroke { .. }))
        .find(|e| {
            let r = e.rect();
            if e.is_frame() {
                hits(board, e, q, 6.0)
            } else {
                q[0] >= r[0] && q[0] <= r[2] && q[1] >= r[1] && q[1] <= r[3]
            }
        })
        .map(|e| e.id)
}

// ---------------------------------------------------------------- estado

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tool {
    Select,
    Frame,
    Connector,
    Link,
    Text,
    Pen,
    Eraser,
    Shape,
    MindMap,
    Sticker,
}

struct Prefs {
    ratio: usize,
    conn_style: ConnStyle,
    conn_width: usize,
    conn_color: Rgba,
    marker: bool,
    pen_width: usize,
    pen_color: Rgba,
    shape: ShapeKind,
    shape_fill: Rgba,
    text_style: usize,
}

static PREFS: LazyLock<Mutex<Prefs>> = LazyLock::new(|| {
    Mutex::new(Prefs {
        ratio: 3,
        conn_style: ConnStyle::Curve,
        conn_width: 1,
        conn_color: PALETTE[7],
        marker: false,
        pen_width: 1,
        pen_color: AUTO,
        shape: ShapeKind::Rect,
        shape_fill: PALETTE[2],
        text_style: 0,
    })
});

const RATIOS: [(&str, f32); 5] = [
    ("board.free", 0.0),
    ("1:1", 1.0),
    ("4:3", 4.0 / 3.0),
    ("16:9", 16.0 / 9.0),
    ("2:1", 2.0),
];
const CONN_W: [f32; 6] = [1.0, 2.0, 3.0, 4.0, 6.0, 8.0];
const PEN_W: [f32; 6] = [2.0, 3.0, 5.0, 8.0, 12.0, 16.0];

enum Drag {
    None,
    Pan,
    Move { last: [f32; 2], moved: bool },
    Resize { anchor: [f32; 2], orig: Element },
    Marquee { start: [f32; 2] },
    Create { start: [f32; 2], id: Id },
    Stroke { id: Id },
    Connect { id: Id },
    ConnEnd { id: Id, to: bool },
    Erase,
}

#[derive(Clone, Copy, PartialEq)]
enum Panel {
    None,
    Stickers,
    Link,
    Color,
}

struct Full {
    block: Id,
    tool: Tool,
    sel: Vec<Id>,
    drag: Drag,
    editing: Option<Id>,
    origin: Vec2,
    zoom: f32,
    undo: Vec<Vec<Element>>,
    redo: Vec<Vec<Element>>,
    panel: Panel,
    search: String,
    cat: usize,
    /// Encajar el contenido en el primer fotograma.
    fit_pending: bool,
    pass: u64,
}

static FULL: Mutex<Option<Full>> = Mutex::new(None);

fn open(block: Id) {
    *FULL.lock().unwrap() = Some(Full {
        block,
        tool: Tool::Select,
        sel: vec![],
        drag: Drag::None,
        editing: None,
        origin: Vec2::ZERO,
        zoom: 1.0,
        undo: vec![],
        redo: vec![],
        panel: Panel::None,
        search: String::new(),
        cat: 0,
        fit_pending: true,
        pass: 0,
    });
}

/// Cierra el tablero a pantalla completa si su bloque ya no se dibuja (otra página).
pub fn end_frame(ctx: &egui::Context) {
    let mut g = FULL.lock().unwrap();
    if g.as_ref()
        .is_some_and(|f| f.pass + 1 < ctx.cumulative_pass_nr())
    {
        *g = None;
    }
}

/// Para el modo captura: abre un tablero a pantalla completa con una herramienta.
pub fn shot_open(block: Id, tool: &str) {
    open(block);
    if let Some(f) = FULL.lock().unwrap().as_mut() {
        let (t, panel) = match tool {
            "pen" => (Tool::Pen, Panel::None),
            "shape" => (Tool::Shape, Panel::None),
            "frame" => (Tool::Frame, Panel::None),
            "connector" => (Tool::Connector, Panel::None),
            "text" => (Tool::Text, Panel::None),
            "mindmap" => (Tool::MindMap, Panel::None),
            "stickers" => (Tool::Sticker, Panel::Stickers),
            "link" => (Tool::Link, Panel::Link),
            _ => (Tool::Select, Panel::None),
        };
        f.tool = t;
        f.panel = panel;
    }
}

/// Tablero de ejemplo para las capturas.
pub fn shot_demo(link: Option<Id>) -> Board {
    let mut b = Board::default();
    let f = b.add_frame([360.0, 200.0], 720.0, 16.0 / 9.0);
    if let Some(e) = b.get_mut(f)
        && let Elem::Frame { title } = &mut e.kind
    {
        *title = tr("board.frame_1_brainstorm").into();
    }
    let shape = |x, y, w, h, shape, fill: Rgba, text: &str| {
        Element::new(
            x,
            y,
            w,
            h,
            Elem::Shape {
                shape,
                fill,
                stroke: darker(fill),
                text: text.into(),
                color: [20, 20, 20, 255],
            },
        )
    };
    let a = shape(
        50.0,
        200.0,
        160.0,
        86.0,
        ShapeKind::Rect,
        PALETTE[2],
        tr("board.research"),
    );
    let c = shape(
        290.0,
        200.0,
        160.0,
        86.0,
        ShapeKind::Ellipse,
        PALETTE[4],
        tr("board.design"),
    );
    let d = shape(
        530.0,
        180.0,
        140.0,
        126.0,
        ShapeKind::Diamond,
        PALETTE[3],
        tr("board.ready"),
    );
    let conn = |from: Id, to: Id, style| {
        Element::new(
            0.0,
            0.0,
            0.0,
            0.0,
            Elem::Connector {
                from: End::to(from),
                to: End::to(to),
                style,
                color: PALETTE[7],
                width: 2.0,
                arrow: true,
            },
        )
    };
    let (ai, ci, di) = (a.id, c.id, d.id);
    b.elements.extend([a, c, d]);
    b.elements.push(conn(ai, ci, ConnStyle::Curve));
    b.elements.push(conn(ci, di, ConnStyle::Elbow));
    b.elements.push(Element::new(
        40.0,
        24.0,
        330.0,
        120.0,
        Elem::Text {
            text: tr("board.launch_plan_shapes_and_connectors").into(),
            color: AUTO,
        },
    ));
    let pts: Vec<[f32; 2]> = (0..40)
        .map(|k| [k as f32 * 7.0, (k as f32 * 0.6).sin() * 6.0])
        .collect();
    b.elements.push(Element::new(
        44.0,
        160.0,
        280.0,
        12.0,
        Elem::Stroke {
            points: pts,
            color: PALETTE[6],
            width: 3.0,
            marker: false,
        },
    ));
    b.elements.push(Element::new(
        560.0,
        20.0,
        90.0,
        90.0,
        Elem::Sticker {
            name: "doodle-star".into(),
        },
    ));
    b.elements.push(Element::new(
        470.0,
        330.0,
        130.0,
        52.0,
        Elem::Sticker {
            name: "label:2:Idea".into(),
        },
    ));
    b.elements.push(Element::new(
        380.0,
        40.0,
        110.0,
        110.0,
        Elem::Sticker {
            name: "arrow-loop".into(),
        },
    ));
    b.elements.push(Element::new(
        60.0,
        320.0,
        90.0,
        60.0,
        Elem::Stroke {
            points: vec![
                [0.0, 30.0],
                [20.0, 10.0],
                [40.0, 40.0],
                [60.0, 0.0],
                [90.0, 30.0],
            ],
            color: PALETTE[2],
            width: 4.0,
            marker: true,
        },
    ));
    if let Some(t) = link {
        b.elements.push(Element::new(
            780.0,
            60.0,
            260.0,
            64.0,
            Elem::Link { target: t },
        ));
    }
    b.height = 420.0;
    b
}

impl Full {
    fn snapshot(&mut self, b: &Board) {
        self.undo.push(b.elements.clone());
        if self.undo.len() > 100 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }
}

pub struct BlockOut {
    pub changed: bool,
    pub open: Option<Id>,
}

// ---------------------------------------------------------------- bloque en el documento

pub fn block(
    ui: &mut Ui,
    b: &mut Block,
    locked: bool,
    titles: &HashMap<Id, (String, String)>,
) -> BlockOut {
    let mut out = BlockOut {
        changed: false,
        open: None,
    };
    let p = pal();
    if b.board.is_none() {
        b.board = Some(Box::default());
        out.changed = true;
    }
    let board = b.board.as_mut().unwrap();
    let w = ui.available_width();
    let h = board.height.clamp(160.0, 1200.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    painter.rect_filled(rect, 8.0, p.bg);
    let inner = rect.shrink(1.0);
    let v = match board.content_bounds() {
        Some(bb) => fit([bb[0], bb[1] - 30.0, bb[2], bb[3]], inner, 28.0, 1.0),
        None => View {
            origin: inner.center(),
            zoom: 1.0,
        },
    };
    dot_grid(
        &painter.with_clip_rect(inner.intersect(ui.clip_rect())),
        inner,
        &v,
    );
    paint_board(
        ui,
        &painter.with_clip_rect(inner.intersect(ui.clip_rect())),
        board,
        &v,
        titles,
        None,
    );
    if board.elements.is_empty() {
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            tr("board.empty_board_double_click_to"),
            FontId::new(13.0, FontFamily::Proportional),
            p.muted,
        );
    }
    painter.rect_stroke(rect, 8.0, Stroke::new(1.0, p.border), StrokeKind::Inside);

    let hovered = ui.rect_contains_pointer(rect);
    if hovered {
        // Botón para abrir a pantalla completa (arriba a la derecha).
        let br = Rect::from_min_size(
            pos2(rect.right() - 40.0, rect.top() + 8.0),
            Vec2::splat(30.0),
        );
        let bt = ui
            .interact(br, egui::Id::new(("board-open", b.id)), Sense::click())
            .on_hover_text(tr("board.open_full_screen"));
        painter.rect(
            br,
            6.0,
            if bt.hovered() { p.hover } else { p.bg },
            Stroke::new(1.0, p.border),
            StrokeKind::Inside,
        );
        icons::paint(
            ui,
            icons::maximize(),
            Rect::from_center_size(br.center(), Vec2::splat(15.0)),
            p.text,
        );
        if bt.clicked() {
            open(b.id);
        }
        // Asa inferior para cambiar la altura.
        if !locked {
            let hr =
                Rect::from_center_size(rect.center_bottom() - vec2(0.0, 5.0), vec2(56.0, 10.0));
            let hd = ui.interact(hr, egui::Id::new(("board-h", b.id)), Sense::drag());
            painter.rect_filled(
                Rect::from_center_size(hr.center(), vec2(40.0, 4.0)),
                2.0,
                if hd.hovered() || hd.dragged() {
                    p.muted
                } else {
                    p.faint
                },
            );
            if hd.hovered() || hd.dragged() {
                ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
            }
            if hd.dragged() {
                board.height = (board.height + hd.drag_delta().y).clamp(160.0, 1200.0);
                out.changed = true;
            }
        }
    }
    if resp.double_clicked() {
        open(b.id);
    }
    let is_open = FULL
        .lock()
        .unwrap()
        .as_ref()
        .is_some_and(|f| f.block == b.id);
    if is_open {
        let fo = fullscreen(ui.ctx(), board, locked, titles);
        out.changed |= fo.changed;
        out.open = fo.open;
    }
    out
}

// ---------------------------------------------------------------- pantalla completa

fn tb_button(
    ui: &mut Ui,
    icon: ImageSource<'static>,
    active: bool,
    tip: &str,
    size: f32,
) -> egui::Response {
    let p = pal();
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let t = theme::hover_t(ui, resp.id, resp.hovered());
    if active {
        ui.painter().rect_filled(r, 8.0, p.selected);
    } else if t > 0.0 {
        ui.painter().rect_filled(r, 8.0, p.hover.gamma_multiply(t));
    }
    icons::paint(
        ui,
        icon,
        Rect::from_center_size(r.center(), Vec2::splat(size * 0.55)),
        if active { SEL } else { p.text },
    );
    resp.on_hover_text(tip)
        .on_hover_cursor(CursorIcon::PointingHand)
}

fn swatch(ui: &mut Ui, c: Rgba, active: bool) -> egui::Response {
    let p = pal();
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
    if active {
        ui.painter()
            .circle_stroke(r.center(), 11.0, Stroke::new(1.5, SEL));
    }
    if c == NONE {
        ui.painter()
            .circle_stroke(r.center(), 8.0, Stroke::new(1.0, p.muted));
        ui.painter().line_segment(
            [r.center() + vec2(-6.0, 6.0), r.center() + vec2(6.0, -6.0)],
            Stroke::new(1.2, p.danger),
        );
    } else if c == AUTO {
        // «Automático»: mitad color del texto, mitad fondo (cambia con el tema).
        ui.painter().circle_filled(r.center(), 8.5, p.bg);
        let half: Vec<Pos2> = (0..=16)
            .map(|k| {
                let a = std::f32::consts::FRAC_PI_4 + k as f32 / 16.0 * std::f32::consts::PI;
                r.center() + vec2(a.cos(), -a.sin()) * 8.5
            })
            .collect();
        ui.painter()
            .add(Shape::convex_polygon(half, p.text, Stroke::NONE));
        ui.painter()
            .circle_stroke(r.center(), 8.5, Stroke::new(1.0, p.muted));
    } else {
        ui.painter().circle_filled(r.center(), 8.5, col(c));
        if c[0] > 230 && c[1] > 230 {
            ui.painter()
                .circle_stroke(r.center(), 8.5, Stroke::new(1.0, p.border));
        }
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

fn width_dots(ui: &mut Ui, sel: &mut usize) -> bool {
    let p = pal();
    let mut changed = false;
    ui.spacing_mut().item_spacing.x = 0.0;
    for k in 0..6 {
        let (r, resp) = ui.allocate_exact_size(vec2(16.0, 24.0), Sense::click());
        if k > 0 {
            ui.painter().hline(
                r.left()..=r.center().x,
                r.center().y,
                Stroke::new(1.0, p.faint),
            );
        }
        if k < 5 {
            ui.painter().hline(
                r.center().x..=r.right(),
                r.center().y,
                Stroke::new(1.0, p.faint),
            );
        }
        let rad = 2.5 + k as f32 * 0.9;
        ui.painter()
            .circle_filled(r.center(), rad, if k == *sel { p.text } else { p.faint });
        if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            *sel = k;
            changed = true;
        }
    }
    ui.spacing_mut().item_spacing.x = 4.0;
    changed
}

fn bar_frame(ui: &Ui) -> egui::Frame {
    let p = pal();
    let _ = ui;
    egui::Frame::new()
        .fill(p.sidebar)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(12)
        .inner_margin(egui::Margin::symmetric(8, 5))
        .shadow(egui::Shadow {
            offset: [0, 6],
            blur: 20,
            spread: 0,
            color: Color32::from_black_alpha(50),
        })
}

fn vsep(ui: &mut Ui) {
    let p = pal();
    let (r, _) = ui.allocate_exact_size(vec2(9.0, 28.0), Sense::hover());
    ui.painter()
        .vline(r.center().x, r.y_range(), Stroke::new(1.0, p.border));
}

/// Texto de un elemento editable (forma, nota o título de frame).
fn text_of(e: &mut Element) -> Option<&mut String> {
    match &mut e.kind {
        Elem::Shape { text, .. } | Elem::Text { text, .. } => Some(text),
        Elem::Frame { title } => Some(title),
        _ => None,
    }
}

fn fullscreen(
    ctx: &egui::Context,
    board: &mut Board,
    locked: bool,
    titles: &HashMap<Id, (String, String)>,
) -> BlockOut {
    let mut out = BlockOut {
        changed: false,
        open: None,
    };
    let mut guard = FULL.lock().unwrap();
    let Some(st) = guard.as_mut() else {
        return out;
    };
    st.pass = ctx.cumulative_pass_nr();
    let p = pal();
    let screen = ctx.screen_rect();
    let mut close = false;
    let mut prefs = PREFS.lock().unwrap();

    // La capa del tablero va encima de la página; sus barras, encima de ella.
    ctx.move_to_top(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("board-full"),
    ));
    let _layer = egui::Area::new(egui::Id::new("board-full"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .constrain(false)
        .show(ctx, |ui| {
            ui.set_min_size(screen.size());
            // Fondo atenuado y panel con margen, como el visor de AFFiNE.
            ui.painter()
                .rect_filled(screen, 0.0, Color32::from_black_alpha(120));
            let panel = screen
                .shrink2(vec2(40.0, 20.0))
                .with_max_x(screen.right() - 64.0);
            ui.painter().rect_filled(panel, 12.0, p.bg);
            let canvas = panel.shrink(1.0);
            // Bloquea los clics al documento de debajo.
            let _ = ui.interact(screen, egui::Id::new("board-backdrop"), Sense::click());

            if st.fit_pending {
                st.fit_pending = false;
                let v = match board.content_bounds() {
                    Some(bb) => fit([bb[0], bb[1] - 30.0, bb[2], bb[3]], canvas, 80.0, 1.5),
                    None => View {
                        origin: canvas.center(),
                        zoom: 1.0,
                    },
                };
                st.origin = v.origin.to_vec2();
                st.zoom = v.zoom;
            }
            let resp = ui.interact(
                canvas,
                egui::Id::new("board-canvas"),
                Sense::click_and_drag(),
            );
            let mut v = View {
                origin: st.origin.to_pos2(),
                zoom: st.zoom,
            };
            let pointer = ui.input(|i| i.pointer.interact_pos().or(i.pointer.hover_pos()));
            let typing = ctx.wants_keyboard_input();

            // --- zoom y desplazamiento ---
            if resp.hovered() {
                let (scroll, zd) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta()));
                if zd != 1.0 {
                    if let Some(q) = pointer {
                        zoom_at(&mut v, q, zd);
                    }
                } else if scroll != Vec2::ZERO {
                    v.origin += scroll;
                }
            }
            if resp.dragged_by(PointerButton::Middle)
                || (resp.dragged_by(PointerButton::Primary) && matches!(st.drag, Drag::Pan))
            {
                v.origin += resp.drag_delta();
            }

            // --- teclado ---
            if !typing {
                let tools = [
                    (Key::V, Tool::Select),
                    (Key::F, Tool::Frame),
                    (Key::C, Tool::Connector),
                    (Key::T, Tool::Text),
                    (Key::P, Tool::Pen),
                    (Key::E, Tool::Eraser),
                    (Key::S, Tool::Shape),
                    (Key::M, Tool::MindMap),
                ];
                for (k, t) in tools {
                    if !locked && ui.input_mut(|i| i.consume_key(Modifiers::NONE, k)) {
                        st.tool = t;
                        st.panel = Panel::None;
                    }
                }
                if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                    if st.panel != Panel::None {
                        st.panel = Panel::None;
                    } else if !st.sel.is_empty() {
                        st.sel.clear();
                    } else if st.tool != Tool::Select {
                        st.tool = Tool::Select;
                    } else {
                        close = true;
                    }
                }
                if !locked {
                    let del = ui.input_mut(|i| {
                        i.consume_key(Modifiers::NONE, Key::Delete)
                            || i.consume_key(Modifiers::NONE, Key::Backspace)
                    });
                    if del && !st.sel.is_empty() {
                        st.snapshot(board);
                        let ids = std::mem::take(&mut st.sel);
                        board.remove(&ids);
                        out.changed = true;
                    }
                    if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z))
                        && let Some(prev) = st.undo.pop()
                    {
                        st.redo.push(std::mem::replace(&mut board.elements, prev));
                        st.sel.clear();
                        out.changed = true;
                    }
                    if ui.input_mut(|i| {
                        i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)
                            || i.consume_key(Modifiers::COMMAND, Key::Y)
                    }) && let Some(next) = st.redo.pop()
                    {
                        st.undo.push(std::mem::replace(&mut board.elements, next));
                        st.sel.clear();
                        out.changed = true;
                    }
                    if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::D))
                        && !st.sel.is_empty()
                    {
                        st.snapshot(board);
                        st.sel = board.duplicate(&st.sel, 24.0, 24.0);
                        out.changed = true;
                    }
                    if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::A)) {
                        st.sel = board.elements.iter().map(|e| e.id).collect();
                    }
                    // Tab: nueva rama del nodo de mapa mental seleccionado.
                    if st.sel.len() == 1
                        && board
                            .get(st.sel[0])
                            .is_some_and(|e| matches!(e.kind, Elem::Shape { .. }))
                        && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab))
                    {
                        st.snapshot(board);
                        if let Some(id) = board.add_branch(st.sel[0]) {
                            st.sel = vec![id];
                            out.changed = true;
                        }
                    }
                }
                if ui.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::Num1))
                    && let Some(bb) = board.content_bounds()
                {
                    v = fit(bb, canvas, 80.0, 2.0);
                }
            }
            if locked {
                st.tool = Tool::Select;
            }

            // --- ratón: acciones de cada herramienta ---
            let tol = 6.0 / v.zoom;
            let (pressed, released, down, shift) = ui.input(|i| {
                (
                    i.pointer.primary_pressed(),
                    i.pointer.primary_released(),
                    i.pointer.primary_down(),
                    i.modifiers.shift,
                )
            });
            let space = ui.input(|i| i.key_down(Key::Space)) && !typing;
            if pressed
                && resp.hovered()
                && let Some(q) = pointer
            {
                let wq = v.w(q);
                // Al pulsar fuera del texto que se edita, se termina de editar.
                stop_editing(st, board, &mut out);
                if st.tool == Tool::Link {
                    st.tool = Tool::Select;
                }
                st.panel = if st.panel == Panel::Stickers && st.tool == Tool::Sticker {
                    Panel::Stickers
                } else {
                    Panel::None
                };
                if space {
                    st.drag = Drag::Pan;
                } else {
                    st.drag = press(st, board, &mut prefs, wq, tol, shift, locked, &mut out);
                }
            }
            if down && let Some(q) = pointer {
                let wq = v.w(q);
                drag_update(
                    st,
                    board,
                    &prefs,
                    wq,
                    tol,
                    ui.input(|i| i.modifiers.shift),
                    &mut out,
                );
            }
            if released && let Some(q) = pointer {
                let wq = v.w(q);
                release(st, board, &prefs, wq, &mut out);
            }
            if resp.double_clicked()
                && !locked
                && let Some(q) = pointer
            {
                if let Some(id) = pick(board, v.w(q), tol) {
                    match board.get(id).map(|e| &e.kind) {
                        Some(Elem::Link { target }) => out.open = Some(*target),
                        Some(Elem::Shape { .. } | Elem::Text { .. } | Elem::Frame { .. }) => {
                            st.editing = Some(id);
                            st.sel = vec![id];
                        }
                        _ => {}
                    }
                } else if st.tool == Tool::Select {
                    // Doble clic en vacío: nota de texto nueva.
                    let wq = v.w(q);
                    st.snapshot(board);
                    let e = Element::new(
                        wq[0],
                        wq[1] - 12.0,
                        280.0,
                        24.0,
                        Elem::Text {
                            text: String::new(),
                            color: AUTO,
                        },
                    );
                    st.editing = Some(e.id);
                    st.sel = vec![e.id];
                    board.elements.push(e);
                    out.changed = true;
                }
            } else if resp.double_clicked()
                && locked
                && let Some(q) = pointer
                && let Some(Elem::Link { target }) = pick(board, v.w(q), tol)
                    .and_then(|id| board.get(id))
                    .map(|e| &e.kind)
            {
                out.open = Some(*target);
            }

            // --- dibujo ---
            let painter = ui.painter().with_clip_rect(canvas);
            dot_grid(&painter, canvas, &v);
            let heights = paint_board(ui, &painter, board, &v, titles, st.editing);
            for (id, h) in heights {
                if let Some(e) = board.get_mut(id)
                    && (e.h - h).abs() > 0.5
                {
                    e.h = h;
                }
            }
            paint_selection(ui, &painter, board, st, &v);
            if let Drag::Marquee { start } = st.drag
                && let Some(q) = pointer
            {
                let r = Rect::from_two_pos(v.s(start), q);
                painter.rect(
                    r,
                    2.0,
                    SEL.gamma_multiply(0.08),
                    Stroke::new(1.0, SEL),
                    StrokeKind::Inside,
                );
            }
            if st.tool == Tool::Eraser
                && let Some(q) = pointer.filter(|q| canvas.contains(*q))
            {
                painter.circle_stroke(q, 8.0, Stroke::new(1.2, p.muted));
                ctx.set_cursor_icon(CursorIcon::None);
            } else if matches!(
                st.tool,
                Tool::Pen | Tool::Frame | Tool::Shape | Tool::Connector
            ) && resp.hovered()
            {
                ctx.set_cursor_icon(CursorIcon::Crosshair);
            } else if space
                || matches!(st.drag, Drag::Pan)
                || resp.dragged_by(PointerButton::Middle)
            {
                ctx.set_cursor_icon(CursorIcon::Grab);
            }

            // --- texto en edición ---
            if let Some(eid) = st.editing {
                edit_text(ui, board, eid, &v, st, &mut out);
            }

            // --- barras y paneles ---
            if !locked {
                if let Some(r) = selection_rect(board, &st.sel, &v)
                    && matches!(st.drag, Drag::None)
                    && st.editing.is_none()
                {
                    context_bar(ui, board, st, r, canvas, &mut out);
                }
                toolbar(ui, board, st, &mut prefs, canvas, &v, titles, &mut out);
            }
            zoom_controls(ui, board, canvas, &mut v);
            // Botones de la derecha: cerrar y encajar.
            let x = panel.right() + 12.0;
            let close_r = Rect::from_min_size(pos2(x, panel.top()), Vec2::splat(34.0));
            if side_button(ui, close_r, icons::x(), tr("board.close_esc")) {
                close = true;
            }
            let fit_r = close_r.translate(vec2(0.0, 42.0));
            if side_button(ui, fit_r, icons::fit(), tr("board.fit_all_shift_1"))
                && let Some(bb) = board.content_bounds()
            {
                v = fit(bb, canvas, 80.0, 2.0);
            }
            if !locked {
                let u = fit_r.translate(vec2(0.0, 42.0));
                if side_button(ui, u, icons::undo(), tr("board.undo_ctrl_z"))
                    && let Some(prev) = st.undo.pop()
                {
                    st.redo.push(std::mem::replace(&mut board.elements, prev));
                    st.sel.clear();
                    out.changed = true;
                }
                if side_button(
                    ui,
                    u.translate(vec2(0.0, 42.0)),
                    icons::redo(),
                    tr("board.redo_ctrl_y"),
                ) && let Some(next) = st.redo.pop()
                {
                    st.undo.push(std::mem::replace(&mut board.elements, next));
                    st.sel.clear();
                    out.changed = true;
                }
            }
            st.origin = v.origin.to_vec2();
            st.zoom = v.zoom;
        });
    if close {
        board.pan = [st.origin.x, st.origin.y];
        board.zoom = st.zoom;
        *guard = None;
    }
    out
}

fn side_button(ui: &mut Ui, r: Rect, icon: ImageSource<'static>, tip: &str) -> bool {
    let p = pal();
    let resp = ui
        .interact(r, egui::Id::new(("board-side", tip)), Sense::click())
        .on_hover_text(tip);
    ui.painter().rect(
        r,
        8.0,
        if resp.hovered() { p.hover } else { p.sidebar },
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
    icons::paint(
        ui,
        icon,
        Rect::from_center_size(r.center(), Vec2::splat(16.0)),
        p.text,
    );
    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

fn zoom_at(v: &mut View, q: Pos2, factor: f32) {
    let wq = v.w(q);
    v.zoom = (v.zoom * factor).clamp(0.1, 6.0);
    v.origin = q - vec2(wq[0], wq[1]) * v.zoom;
}

fn zoom_controls(ui: &mut Ui, board: &Board, canvas: Rect, v: &mut View) {
    let p = pal();
    let at = pos2(canvas.left() + 16.0, canvas.bottom() - 46.0);
    egui::Area::new(egui::Id::new("board-zoom"))
        .order(egui::Order::Foreground)
        .fixed_pos(at)
        .show(ui.ctx(), |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if tb_button(ui, icons::fit(), false, tr("board.fit_all"), 30.0).clicked()
                    && let Some(bb) = board.content_bounds()
                {
                    *v = fit(bb, canvas, 80.0, 2.0);
                }
                if tb_button(ui, icons::minus(), false, tr("board.zoom_out"), 30.0).clicked() {
                    zoom_at(v, canvas.center(), 1.0 / 1.25);
                }
                ui.label(
                    RichText::new(format!("{:.0}%", v.zoom * 100.0))
                        .size(12.5)
                        .color(p.muted),
                );
                if tb_button(ui, icons::plus(), false, tr("board.zoom_in"), 30.0).clicked() {
                    zoom_at(v, canvas.center(), 1.25);
                }
            });
        });
}

/// Pulsación del botón principal sobre el lienzo: empieza la acción de la herramienta.
#[allow(clippy::too_many_arguments)]
fn press(
    st: &mut Full,
    board: &mut Board,
    prefs: &mut Prefs,
    q: [f32; 2],
    tol: f32,
    shift: bool,
    locked: bool,
    out: &mut BlockOut,
) -> Drag {
    match st.tool {
        Tool::Select | Tool::Link | Tool::Sticker | Tool::MindMap => {
            // Asas: extremos del conector o esquinas de la selección.
            if !locked
                && st.sel.len() == 1
                && let Some(e) = board.get(st.sel[0]).cloned()
            {
                if let Elem::Connector {
                    from, to, style, ..
                } = &e.kind
                {
                    let (a, b) = board.connector_ends(from, to, *style);
                    for (pt, is_to) in [(a, false), (b, true)] {
                        if pos2(pt[0], pt[1]).distance(pos2(q[0], q[1])) <= tol * 1.6 {
                            st.snapshot(board);
                            return Drag::ConnEnd {
                                id: e.id,
                                to: is_to,
                            };
                        }
                    }
                } else {
                    let r = e.rect();
                    let corners = [[r[0], r[1]], [r[2], r[1]], [r[0], r[3]], [r[2], r[3]]];
                    for (k, c) in corners.iter().enumerate() {
                        if pos2(c[0], c[1]).distance(pos2(q[0], q[1])) <= tol * 1.6 {
                            st.snapshot(board);
                            let anchor = corners[3 - k];
                            return Drag::Resize { anchor, orig: e };
                        }
                    }
                }
            }
            match pick(board, q, tol) {
                Some(id) => {
                    if shift {
                        if let Some(k) = st.sel.iter().position(|x| *x == id) {
                            st.sel.remove(k);
                        } else {
                            st.sel.push(id);
                        }
                    } else if !st.sel.contains(&id) {
                        st.sel = vec![id];
                    }
                    if locked {
                        return Drag::None;
                    }
                    st.snapshot(board);
                    Drag::Move {
                        last: q,
                        moved: false,
                    }
                }
                None => {
                    if !shift {
                        st.sel.clear();
                    }
                    Drag::Marquee { start: q }
                }
            }
        }
        Tool::Frame => {
            st.snapshot(board);
            let e = Element::new(
                q[0],
                q[1],
                1.0,
                1.0,
                Elem::Frame {
                    title: format!("Frame {}", board.next_frame_number()),
                },
            );
            let id = e.id;
            board.elements.push(e);
            out.changed = true;
            Drag::Create { start: q, id }
        }
        Tool::Shape => {
            st.snapshot(board);
            let e = Element::new(
                q[0],
                q[1],
                1.0,
                1.0,
                Elem::Shape {
                    shape: prefs.shape,
                    fill: prefs.shape_fill,
                    stroke: if prefs.shape_fill == NONE {
                        AUTO
                    } else {
                        darker(prefs.shape_fill)
                    },
                    text: String::new(),
                    color: [20, 20, 20, 255],
                },
            );
            let id = e.id;
            board.elements.push(e);
            out.changed = true;
            Drag::Create { start: q, id }
        }
        Tool::Text => {
            st.snapshot(board);
            let prefix = STYLES[prefs.text_style].0;
            let text = if prefix == "```" {
                "```\n\n```".to_string()
            } else {
                prefix.to_string()
            };
            let e = Element::new(
                q[0],
                q[1] - 12.0,
                280.0,
                24.0,
                Elem::Text { text, color: AUTO },
            );
            st.editing = Some(e.id);
            st.sel = vec![e.id];
            board.elements.push(e);
            st.tool = Tool::Select;
            out.changed = true;
            Drag::None
        }
        Tool::Pen => {
            st.snapshot(board);
            let e = Element::new(
                q[0],
                q[1],
                0.0,
                0.0,
                Elem::Stroke {
                    points: vec![[0.0, 0.0]],
                    color: prefs.pen_color,
                    width: PEN_W[prefs.pen_width],
                    marker: prefs.marker,
                },
            );
            let id = e.id;
            board.elements.push(e);
            out.changed = true;
            Drag::Stroke { id }
        }
        Tool::Eraser => {
            st.snapshot(board);
            erase_at(board, q, tol * 1.5, out);
            Drag::Erase
        }
        Tool::Connector => {
            st.snapshot(board);
            let from = match pick_anchor(board, q, 0) {
                Some(id) => End::to(id),
                None => End::free(q),
            };
            let e = Element::new(
                0.0,
                0.0,
                0.0,
                0.0,
                Elem::Connector {
                    from,
                    to: End::free(q),
                    style: prefs.conn_style,
                    color: prefs.conn_color,
                    width: CONN_W[prefs.conn_width],
                    arrow: true,
                },
            );
            let id = e.id;
            board.elements.push(e);
            out.changed = true;
            Drag::Connect { id }
        }
    }
}

fn darker(c: Rgba) -> Rgba {
    if c == AUTO || c == NONE {
        return AUTO;
    }
    [
        (c[0] as f32 * 0.72) as u8,
        (c[1] as f32 * 0.72) as u8,
        (c[2] as f32 * 0.72) as u8,
        255,
    ]
}

fn erase_at(board: &mut Board, q: [f32; 2], tol: f32, out: &mut BlockOut) {
    let gone: Vec<Id> = board
        .elements
        .iter()
        .filter(|e| !e.is_frame() && hits(board, e, q, tol))
        .map(|e| e.id)
        .collect();
    if !gone.is_empty() {
        board.remove(&gone);
        out.changed = true;
    }
}

fn drag_update(
    st: &mut Full,
    board: &mut Board,
    prefs: &Prefs,
    q: [f32; 2],
    tol: f32,
    shift: bool,
    out: &mut BlockOut,
) {
    match &mut st.drag {
        Drag::Move { last, moved } => {
            let (dx, dy) = (q[0] - last[0], q[1] - last[1]);
            if dx != 0.0 || dy != 0.0 {
                let ids = st.sel.clone();
                board.move_by(&ids, dx, dy);
                *last = q;
                *moved = true;
                out.changed = true;
            }
        }
        Drag::Resize { anchor, orig } => {
            let (x0, x1) = (anchor[0].min(q[0]), anchor[0].max(q[0]));
            let (y0, y1) = (anchor[1].min(q[1]), anchor[1].max(q[1]));
            let (mut w, mut h) = ((x1 - x0).max(8.0), (y1 - y0).max(8.0));
            if shift || matches!(orig.kind, Elem::Sticker { .. }) {
                let k = (w / orig.w.max(1.0)).max(h / orig.h.max(1.0));
                w = orig.w * k;
                h = orig.h * k;
            }
            let x = if q[0] < anchor[0] {
                anchor[0] - w
            } else {
                anchor[0]
            };
            let y = if q[1] < anchor[1] {
                anchor[1] - h
            } else {
                anchor[1]
            };
            let orig = orig.clone();
            if let Some(e) = board.get_mut(orig.id) {
                if let (Elem::Stroke { points, .. }, Elem::Stroke { points: op, .. }) =
                    (&mut e.kind, &orig.kind)
                {
                    let (sx, sy) = (w / orig.w.max(1.0), h / orig.h.max(1.0));
                    *points = op.iter().map(|p| [p[0] * sx, p[1] * sy]).collect();
                }
                e.x = x;
                e.y = y;
                e.w = w;
                if !matches!(e.kind, Elem::Text { .. }) {
                    e.h = h;
                }
                out.changed = true;
            }
        }
        Drag::Create { start, id } => {
            let ratio = RATIOS[prefs.ratio].1;
            let is_frame = board.get(*id).is_some_and(|e| e.is_frame());
            let (mut w, mut h) = ((q[0] - start[0]).abs(), (q[1] - start[1]).abs());
            if is_frame && ratio > 0.0 {
                h = w / ratio;
            } else if shift {
                w = w.max(h);
                h = w;
            }
            let x = if q[0] < start[0] {
                start[0] - w
            } else {
                start[0]
            };
            let y = if q[1] < start[1] {
                start[1] - h
            } else {
                start[1]
            };
            if let Some(e) = board.get_mut(*id) {
                e.x = x;
                e.y = y;
                e.w = w.max(1.0);
                e.h = h.max(1.0);
            }
        }
        Drag::Stroke { id } => {
            if let Some(e) = board.get_mut(*id)
                && let Elem::Stroke { points, .. } = &mut e.kind
            {
                let rel = [q[0] - e.x, q[1] - e.y];
                if points
                    .last()
                    .is_none_or(|l| (l[0] - rel[0]).hypot(l[1] - rel[1]) > tol * 0.25)
                {
                    points.push(rel);
                }
            }
        }
        Drag::Connect { id } | Drag::ConnEnd { id, to: true } => {
            let id = *id;
            if let Some(e) = board.get_mut(id)
                && let Elem::Connector { to, .. } = &mut e.kind
            {
                *to = End::free(q);
            }
        }
        Drag::ConnEnd { id, to: false } => {
            let id = *id;
            if let Some(e) = board.get_mut(id)
                && let Elem::Connector { from, .. } = &mut e.kind
            {
                *from = End::free(q);
            }
        }
        Drag::Erase => erase_at(board, q, tol * 1.5, out),
        Drag::Marquee { .. } | Drag::Pan | Drag::None => {}
    }
}

fn release(st: &mut Full, board: &mut Board, prefs: &Prefs, q: [f32; 2], out: &mut BlockOut) {
    match std::mem::replace(&mut st.drag, Drag::None) {
        Drag::Move { moved: false, .. } => {
            // Un clic sin mover no deja nada que deshacer.
            st.undo.pop();
        }
        Drag::Marquee { start } => {
            let r = [
                start[0].min(q[0]),
                start[1].min(q[1]),
                start[0].max(q[0]),
                start[1].max(q[1]),
            ];
            if r[2] - r[0] > 2.0 || r[3] - r[1] > 2.0 {
                for e in &board.elements {
                    let b = board.bounds(e);
                    if b[0] >= r[0]
                        && b[1] >= r[1]
                        && b[2] <= r[2]
                        && b[3] <= r[3]
                        && !st.sel.contains(&e.id)
                    {
                        st.sel.push(e.id);
                    }
                }
            }
        }
        Drag::Create { id, .. } => {
            if let Some(e) = board.get_mut(id)
                && e.w < 6.0
                && e.h < 6.0
            {
                // Clic sin arrastrar: tamaño por defecto.
                let (w, h) = if e.is_frame() {
                    let ratio = RATIOS[prefs.ratio].1;
                    let r = if ratio > 0.0 { ratio } else { 16.0 / 9.0 };
                    (480.0, 480.0 / r)
                } else {
                    (120.0, 120.0)
                };
                e.w = w;
                e.h = h;
            }
            st.sel = vec![id];
            st.tool = Tool::Select;
            out.changed = true;
        }
        Drag::Stroke { id } => {
            // Normaliza el trazo: (x, y, w, h) abarcan sus puntos.
            if let Some(e) = board.get_mut(id)
                && let Elem::Stroke { points, .. } = &mut e.kind
            {
                let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
                for p in points.iter() {
                    x0 = x0.min(p[0]);
                    y0 = y0.min(p[1]);
                    x1 = x1.max(p[0]);
                    y1 = y1.max(p[1]);
                }
                for p in points.iter_mut() {
                    p[0] -= x0;
                    p[1] -= y0;
                }
                e.x += x0;
                e.y += y0;
                e.w = (x1 - x0).max(1.0);
                e.h = (y1 - y0).max(1.0);
            }
            out.changed = true;
        }
        d @ (Drag::Connect { .. } | Drag::ConnEnd { .. }) => {
            let (id, moving_to) = match d {
                Drag::ConnEnd { id, to } => (id, to),
                Drag::Connect { id } => (id, true),
                _ => unreachable!(),
            };
            // Se engancha el extremo que se movía al elemento bajo el puntero.
            if let Some(a) = pick_anchor(board, q, id)
                && let Some(e) = board.get_mut(id)
                && let Elem::Connector { from, to, .. } = &mut e.kind
            {
                let other = if moving_to { from.elem } else { to.elem };
                if other != Some(a) {
                    *(if moving_to { to } else { from }) = End::to(a);
                }
            }
            let short = board.get(id).is_some_and(|e| match &e.kind {
                Elem::Connector {
                    from, to, style, ..
                } => {
                    let (a, b) = board.connector_ends(from, to, *style);
                    (a[0] - b[0]).hypot(a[1] - b[1]) < 6.0
                }
                _ => false,
            });
            if short {
                board.remove(&[id]);
                st.sel.clear();
            } else {
                st.sel = vec![id];
            }
            st.tool = Tool::Select;
            out.changed = true;
        }
        _ => {}
    }
}

fn selection_rect(board: &Board, sel: &[Id], v: &View) -> Option<Rect> {
    let mut r: Option<Rect> = None;
    for id in sel {
        if let Some(e) = board.get(*id) {
            let mut b = v.rect(board.bounds(e));
            if e.is_frame() {
                b.min.y -= 26.0;
            }
            r = Some(r.map_or(b, |x| x.union(b)));
        }
    }
    r
}

fn paint_selection(ui: &Ui, painter: &egui::Painter, board: &Board, st: &Full, v: &View) {
    let _ = ui;
    for id in &st.sel {
        let Some(e) = board.get(*id) else { continue };
        if let Elem::Connector {
            from, to, style, ..
        } = &e.kind
        {
            let (a, b) = board.connector_ends(from, to, *style);
            for pt in [a, b] {
                painter.circle(v.s(pt), 5.0, Color32::WHITE, Stroke::new(1.5, SEL));
            }
            continue;
        }
        let r = v.rect(e.rect()).expand(2.0);
        painter.rect_stroke(r, 2.0, Stroke::new(1.5, SEL), StrokeKind::Outside);
        if st.sel.len() == 1 {
            for c in [
                r.left_top(),
                r.right_top(),
                r.left_bottom(),
                r.right_bottom(),
            ] {
                painter.circle(c, 4.5, Color32::WHITE, Stroke::new(1.5, SEL));
            }
        }
    }
}

/// Barra contextual sobre la selección: colores, orden, duplicar, borrar…
fn context_bar(
    ui: &mut Ui,
    board: &mut Board,
    st: &mut Full,
    sel_r: Rect,
    canvas: Rect,
    out: &mut BlockOut,
) {
    let p = pal();
    let first = st.sel.first().and_then(|id| board.get(*id)).cloned();
    let Some(first) = first else { return };
    let at = pos2(
        sel_r
            .center()
            .x
            .clamp(canvas.left() + 160.0, canvas.right() - 160.0),
        (sel_r.top() - 52.0).max(canvas.top() + 8.0),
    );
    let mut color_btn: Option<Rect> = None;
    let area = egui::Area::new(egui::Id::new("board-ctx"))
        .order(egui::Order::Foreground)
        .pivot(Align2::CENTER_TOP)
        .fixed_pos(at)
        .show(ui.ctx(), |ui| {
            bar_frame(ui).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    let has_color = !matches!(
                        first.kind,
                        Elem::Frame { .. } | Elem::Link { .. } | Elem::Sticker { .. }
                    );
                    if has_color {
                        let c = match &first.kind {
                            Elem::Shape { fill, .. } => *fill,
                            Elem::Text { color, .. }
                            | Elem::Stroke { color, .. }
                            | Elem::Connector { color, .. } => *color,
                            _ => AUTO,
                        };
                        let r = swatch(ui, c, st.panel == Panel::Color)
                            .on_hover_text(tr("board.color"));
                        if r.clicked() {
                            st.panel = if st.panel == Panel::Color {
                                Panel::None
                            } else {
                                Panel::Color
                            };
                        }
                        color_btn = Some(r.rect);
                    }
                    if let Elem::Connector { style, arrow, .. } = first.kind {
                        vsep(ui);
                        for (s, icon, tip) in [
                            (ConnStyle::Curve, icons::spline(), tr("board.curved")),
                            (ConnStyle::Elbow, icons::elbow(), tr("board.elbow")),
                            (ConnStyle::Straight, icons::straight(), tr("board.straight")),
                        ] {
                            if tb_button(ui, icon, style == s, tip, 30.0).clicked() {
                                st.snapshot(board);
                                for id in &st.sel {
                                    if let Some(Element {
                                        kind: Elem::Connector { style, .. },
                                        ..
                                    }) = board.get_mut(*id)
                                    {
                                        *style = s;
                                    }
                                }
                                out.changed = true;
                            }
                        }
                        let icon = if arrow {
                            icons::arrow_end()
                        } else {
                            icons::no_arrow()
                        };
                        if tb_button(
                            ui,
                            icon,
                            false,
                            if arrow {
                                tr("board.remove_arrow")
                            } else {
                                tr("board.add_arrow")
                            },
                            30.0,
                        )
                        .clicked()
                        {
                            st.snapshot(board);
                            for id in &st.sel {
                                if let Some(Element {
                                    kind: Elem::Connector { arrow, .. },
                                    ..
                                }) = board.get_mut(*id)
                                {
                                    *arrow = !*arrow;
                                }
                            }
                            out.changed = true;
                        }
                    }
                    if st.sel.len() == 1 && matches!(first.kind, Elem::Shape { .. }) {
                        vsep(ui);
                        if tb_button(ui, icons::branch(), false, tr("board.add_branch_tab"), 30.0)
                            .clicked()
                        {
                            st.snapshot(board);
                            if let Some(id) = board.add_branch(first.id) {
                                st.sel = vec![id];
                            }
                            out.changed = true;
                        }
                        if tb_button(
                            ui,
                            icons::type_(),
                            false,
                            tr("board.edit_text_double_click"),
                            30.0,
                        )
                        .clicked()
                        {
                            st.editing = Some(first.id);
                        }
                    }
                    if st.sel.len() == 1
                        && let Elem::Link { target } = first.kind
                    {
                        vsep(ui);
                        if tb_button(
                            ui,
                            icons::external(),
                            false,
                            tr("board.open_the_page"),
                            30.0,
                        )
                        .clicked()
                        {
                            out.open = Some(target);
                        }
                    }
                    vsep(ui);
                    if tb_button(ui, icons::front(), false, tr("board.bring_to_front"), 30.0)
                        .clicked()
                    {
                        st.snapshot(board);
                        board.reorder(&st.sel, true);
                        out.changed = true;
                    }
                    if tb_button(ui, icons::back(), false, tr("board.send_to_back"), 30.0).clicked()
                    {
                        st.snapshot(board);
                        board.reorder(&st.sel, false);
                        out.changed = true;
                    }
                    if tb_button(
                        ui,
                        icons::copy_plus(),
                        false,
                        tr("board.duplicate_ctrl_d"),
                        30.0,
                    )
                    .clicked()
                    {
                        st.snapshot(board);
                        st.sel = board.duplicate(&st.sel, 24.0, 24.0);
                        out.changed = true;
                    }
                    let (r, resp) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
                    if resp.hovered() {
                        ui.painter()
                            .rect_filled(r, 8.0, p.danger.gamma_multiply(0.12));
                    }
                    icons::paint(
                        ui,
                        icons::trash(),
                        Rect::from_center_size(r.center(), Vec2::splat(16.0)),
                        p.danger,
                    );
                    if resp.on_hover_text(tr("board.delete_del")).clicked() {
                        st.snapshot(board);
                        let ids = std::mem::take(&mut st.sel);
                        board.remove(&ids);
                        out.changed = true;
                    }
                });
            });
        });
    ui.ctx().move_to_top(area.response.layer_id);
    if st.panel == Panel::Color
        && let Some(btn) = color_btn
    {
        let is_shape = matches!(first.kind, Elem::Shape { .. });
        let a = egui::Area::new(egui::Id::new("board-colors"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos2(btn.left() - 8.0, area.response.rect.bottom() + 6.0))
            .show(ui.ctx(), |ui| {
                bar_frame(ui).show(ui, |ui| {
                    let rows: Vec<(&str, bool)> = if is_shape {
                        vec![(tr("board.fill"), true), (tr("board.border"), false)]
                    } else {
                        vec![(tr("board.color"), true)]
                    };
                    for (label, fill) in rows {
                        ui.label(RichText::new(label).size(11.5).color(p.muted));
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            let mut options: Vec<Rgba> = PALETTE.to_vec();
                            if is_shape && fill {
                                options.push(NONE);
                            }
                            for c in options {
                                let cur = match &first.kind {
                                    Elem::Shape {
                                        fill: f, stroke, ..
                                    } => {
                                        if fill {
                                            *f
                                        } else {
                                            *stroke
                                        }
                                    }
                                    Elem::Text { color, .. }
                                    | Elem::Stroke { color, .. }
                                    | Elem::Connector { color, .. } => *color,
                                    _ => AUTO,
                                };
                                if swatch(ui, c, cur == c).clicked() {
                                    st.snapshot(board);
                                    for id in &st.sel {
                                        if let Some(e) = board.get_mut(*id) {
                                            match &mut e.kind {
                                                Elem::Shape {
                                                    fill: f, stroke, ..
                                                } => {
                                                    if fill {
                                                        *f = c;
                                                    } else {
                                                        *stroke = c;
                                                    }
                                                }
                                                Elem::Text { color, .. }
                                                | Elem::Stroke { color, .. }
                                                | Elem::Connector { color, .. } => *color = c,
                                                _ => {}
                                            }
                                        }
                                    }
                                    out.changed = true;
                                }
                            }
                        });
                    }
                });
            });
        ui.ctx().move_to_top(a.response.layer_id);
    }
}

/// Campo de texto sobre el elemento en edición.
fn edit_text(ui: &mut Ui, board: &mut Board, eid: Id, v: &View, st: &mut Full, out: &mut BlockOut) {
    let p = pal();
    let Some(e) = board.get(eid).cloned() else {
        st.editing = None;
        return;
    };
    let z = v.zoom;
    let te_id = egui::Id::new(("board-text", eid));
    let (rect, size, fam, align, color) = match &e.kind {
        Elem::Frame { .. } => {
            let r = v.rect(e.rect());
            (
                Rect::from_min_size(r.left_top() - vec2(0.0, 26.0), vec2(200.0, 22.0)),
                12.0,
                theme::medium(),
                egui::Align::Min,
                p.text,
            )
        }
        Elem::Shape { color, .. } => {
            let r = v.rect(e.rect());
            let h = 26.0 * z;
            (
                Rect::from_center_size(r.center(), vec2(r.width() - 12.0 * z, h.max(18.0))),
                18.0 * z,
                theme::medium(),
                egui::Align::Center,
                col(*color),
            )
        }
        Elem::Text { color, .. } => (
            v.rect(e.rect()),
            16.0 * z,
            FontFamily::Proportional,
            egui::Align::Min,
            col(*color),
        ),
        _ => {
            st.editing = None;
            return;
        }
    };
    let Some(text) = board.get_mut(eid).and_then(text_of) else {
        return;
    };
    let before = text.clone();
    let area = egui::Area::new(egui::Id::new("board-edit"))
        .order(egui::Order::Foreground)
        .fixed_pos(rect.min)
        .show(ui.ctx(), |ui| {
            ui.set_width(rect.width());
            let r = ui.add(
                egui::TextEdit::multiline(text)
                    .id(te_id)
                    .font(FontId::new(((size * 2.0).round() / 2.0).max(6.0), fam))
                    .text_color(color)
                    .horizontal_align(align)
                    .desired_width(rect.width())
                    .desired_rows(1)
                    .frame(false)
                    .margin(egui::Margin::ZERO),
            );
            if !r.has_focus() && !r.lost_focus() {
                r.request_focus();
            }
            r
        });
    ui.ctx().move_to_top(area.response.layer_id);
    let r = area.inner;
    if *text != before {
        out.changed = true;
    }
    let esc = ui.input(|i| i.key_pressed(Key::Escape));
    if r.lost_focus() || esc {
        stop_editing(st, board, out);
    }
}

/// Termina la edición de texto; una nota que queda vacía se borra.
fn stop_editing(st: &mut Full, board: &mut Board, out: &mut BlockOut) {
    let Some(eid) = st.editing.take() else { return };
    let empty = board
        .get(eid)
        .is_some_and(|e| matches!(&e.kind, Elem::Text { text, .. } if text.trim().is_empty()));
    if empty {
        board.remove(&[eid]);
        st.sel.retain(|x| *x != eid);
        out.changed = true;
    }
}

/// Aplica un estilo de línea: a la línea del cursor si se edita, o a todas las líneas
/// de las notas seleccionadas.
fn apply_style(ui: &Ui, board: &mut Board, st: &mut Full, k: usize, out: &mut BlockOut) {
    let prefix = STYLES[k].0;
    if let Some(eid) = st.editing {
        let te_id = egui::Id::new(("board-text", eid));
        let cursor = egui::TextEdit::load_state(ui.ctx(), te_id)
            .and_then(|s| s.cursor.char_range())
            .map(|r| r.primary.index)
            .unwrap_or(0);
        if let Some(Element {
            kind: Elem::Text { text, .. },
            ..
        }) = board.get_mut(eid)
        {
            let mut lines: Vec<String> = text.split('\n').map(String::from).collect();
            let mut acc = 0;
            let mut li = lines.len().saturating_sub(1);
            for (i, l) in lines.iter().enumerate() {
                let n = l.chars().count();
                if cursor <= acc + n {
                    li = i;
                    break;
                }
                acc += n + 1;
            }
            if prefix == "```" {
                let body = split_line(&lines[li]).1.to_string();
                lines.splice(li..=li, ["```".to_string(), body, "```".to_string()]);
            } else {
                lines[li] = restyle(&lines[li], prefix);
            }
            *text = lines.join("\n");
            out.changed = true;
        }
        return;
    }
    let ids = st.sel.clone();
    let mut any = false;
    for id in ids {
        if let Some(Element {
            kind: Elem::Text { text, .. },
            ..
        }) = board.get_mut(id)
        {
            if !any {
                any = true;
            }
            *text = if prefix == "```" {
                format!("```\n{}\n```", text.trim_matches('`').trim())
            } else {
                text.split('\n')
                    .map(|l| restyle(l, prefix))
                    .collect::<Vec<_>>()
                    .join("\n")
            };
        }
    }
    if any {
        out.changed = true;
    }
}

#[allow(clippy::too_many_arguments)]
fn toolbar(
    ui: &mut Ui,
    board: &mut Board,
    st: &mut Full,
    prefs: &mut Prefs,
    canvas: Rect,
    v: &View,
    titles: &HashMap<Id, (String, String)>,
    out: &mut BlockOut,
) {
    let p = pal();
    let bottom = canvas.bottom() - 14.0;
    let main = egui::Area::new(egui::Id::new("board-toolbar"))
        .order(egui::Order::Foreground)
        .pivot(Align2::CENTER_BOTTOM)
        .fixed_pos(pos2(canvas.center().x, bottom))
        .show(ui.ctx(), |ui| {
            bar_frame(ui).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    let mut tool = |ui: &mut Ui, t: Tool, icon, tip: &str| {
                        let active = st.tool == t || (t == Tool::Link && st.panel == Panel::Link);
                        if tb_button(ui, icon, active, tip, 40.0).clicked() {
                            st.tool = t;
                            st.panel = match t {
                                Tool::Sticker if st.panel != Panel::Stickers => Panel::Stickers,
                                Tool::Link if st.panel != Panel::Link => Panel::Link,
                                _ => Panel::None,
                            };
                            if st.panel == Panel::Link {
                                st.search.clear();
                            }
                        }
                    };
                    tool(ui, Tool::Select, icons::pointer(), tr("board.select_v"));
                    tool(ui, Tool::Frame, icons::frame(), tr("board.frame_f"));
                    tool(
                        ui,
                        Tool::Connector,
                        icons::spline(),
                        tr("board.connector_c"),
                    );
                    tool(ui, Tool::Link, icons::link(), tr("board.link_a_page"));
                    vsep(ui);
                    tool(ui, Tool::Text, icons::type_(), tr("board.text_t"));
                    tool(ui, Tool::Pen, icons::pen(), tr("board.pencil_p"));
                    tool(ui, Tool::Eraser, icons::eraser(), tr("board.eraser_e"));
                    tool(ui, Tool::Shape, icons::shapes(), tr("board.shapes_s"));
                    tool(ui, Tool::MindMap, icons::mind_map(), tr("board.mind_map_m"));
                    tool(ui, Tool::Sticker, icons::sticker(), tr("board.stickers"));
                });
            });
        });
    ui.ctx().move_to_top(main.response.layer_id);
    let top = main.response.rect.top() - 8.0;
    let sub = |ui: &Ui, f: &mut dyn FnMut(&mut Ui)| {
        let a = egui::Area::new(egui::Id::new("board-subbar"))
            .order(egui::Order::Foreground)
            .pivot(Align2::CENTER_BOTTOM)
            .fixed_pos(pos2(canvas.center().x, top))
            .show(ui.ctx(), |ui| {
                bar_frame(ui).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 3.0;
                        f(ui)
                    });
                });
            });
        ui.ctx().move_to_top(a.response.layer_id);
    };
    let colors = |ui: &mut Ui, cur: &mut Rgba| {
        for c in PALETTE {
            let tip = if c == AUTO {
                tr("board.automatic_follows_the_theme")
            } else {
                tr("board.color")
            };
            if swatch(ui, c, *cur == c).on_hover_text(tip).clicked() {
                *cur = c;
            }
        }
    };
    match st.tool {
        Tool::Frame => sub(ui, &mut |ui| {
            for (k, (label, _)) in RATIOS.iter().enumerate() {
                let active = prefs.ratio == k;
                let b = egui::Button::new(RichText::new(tr(label)).size(12.5).color(if active {
                    p.text
                } else {
                    p.muted
                }))
                .fill(if active {
                    p.selected
                } else {
                    Color32::TRANSPARENT
                })
                .stroke(Stroke::NONE)
                .corner_radius(6)
                .min_size(vec2(46.0, 28.0));
                if ui.add(b).clicked() {
                    prefs.ratio = k;
                }
            }
        }),
        Tool::Connector => sub(ui, &mut |ui| {
            for (s, icon, tip) in [
                (ConnStyle::Curve, icons::spline(), tr("board.curved")),
                (ConnStyle::Elbow, icons::elbow(), tr("board.elbow")),
                (ConnStyle::Straight, icons::straight(), tr("board.straight")),
            ] {
                if tb_button(ui, icon, prefs.conn_style == s, tip, 30.0).clicked() {
                    prefs.conn_style = s;
                }
            }
            vsep(ui);
            width_dots(ui, &mut prefs.conn_width);
            vsep(ui);
            colors(ui, &mut prefs.conn_color);
        }),
        Tool::Text => sub(ui, &mut |ui| {
            for (k, (_, tip)) in STYLES.iter().enumerate() {
                let label = match k {
                    0 => "T".to_string(),
                    1..=6 => format!("H{k}"),
                    7 => "</>".into(),
                    8 => "❝".into(),
                    9 => "•".into(),
                    10 => "1.".into(),
                    _ => "☐".into(),
                };
                let active = prefs.text_style == k;
                let b = egui::Button::new(
                    RichText::new(label)
                        .size(13.0)
                        .family(theme::semibold())
                        .color(if active { SEL } else { p.text }),
                )
                .fill(if active {
                    p.selected
                } else {
                    Color32::TRANSPARENT
                })
                .stroke(Stroke::NONE)
                .corner_radius(6)
                .min_size(vec2(30.0, 28.0));
                if ui.add(b).on_hover_text(tr(tip)).clicked() {
                    prefs.text_style = k;
                }
            }
        }),
        Tool::Pen => sub(ui, &mut |ui| {
            if tb_button(ui, icons::pen(), !prefs.marker, tr("board.pencil"), 30.0).clicked() {
                prefs.marker = false;
            }
            if tb_button(ui, icons::marker(), prefs.marker, tr("board.marker"), 30.0).clicked() {
                prefs.marker = true;
            }
            vsep(ui);
            width_dots(ui, &mut prefs.pen_width);
            vsep(ui);
            colors(ui, &mut prefs.pen_color);
        }),
        Tool::Shape => sub(ui, &mut |ui| {
            for (s, icon, tip) in [
                (ShapeKind::Rect, icons::sq(), tr("board.rectangle")),
                (ShapeKind::Ellipse, icons::circle(), tr("board.ellipse")),
                (ShapeKind::Diamond, icons::diamond(), tr("board.diamond")),
                (ShapeKind::Triangle, icons::triangle(), tr("board.triangle")),
                (
                    ShapeKind::RoundRect,
                    icons::round_sq(),
                    tr("board.rounded_rectangle"),
                ),
            ] {
                if tb_button(ui, icon, prefs.shape == s, tip, 30.0).clicked() {
                    prefs.shape = s;
                }
            }
            vsep(ui);
            colors(ui, &mut prefs.shape_fill);
            if swatch(ui, NONE, prefs.shape_fill == NONE)
                .on_hover_text(tr("board.no_fill"))
                .clicked()
            {
                prefs.shape_fill = NONE;
            }
        }),
        Tool::MindMap => sub(ui, &mut |ui| {
            for (tpl, label) in [
                (MindMap::Right, tr("board.branches_to_the_right")),
                (MindMap::Balanced, tr("board.balanced")),
            ] {
                let (r, resp) = ui.allocate_exact_size(vec2(96.0, 54.0), Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(r, 8.0, p.hover);
                }
                paint_mm_preview(ui, r.shrink(8.0), tpl);
                if resp
                    .on_hover_text(label)
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
                {
                    st.snapshot(board);
                    let c = v.w(canvas.center());
                    let ids = board.add_mind_map(c, tpl);
                    st.sel = vec![ids[0]];
                    st.tool = Tool::Select;
                    out.changed = true;
                }
            }
            ui.label(
                RichText::new(tr("board.tab_adds_a_branch_to"))
                    .size(11.5)
                    .color(p.muted),
            );
        }),
        _ => {}
    }
    if st
        .editing
        .is_some_and(|id| matches!(board.get(id).map(|e| &e.kind), Some(Elem::Text { .. })))
    {
        // Barra de estilos mientras se edita una nota.
        let mut chosen = None;
        let a = egui::Area::new(egui::Id::new("board-text-styles"))
            .order(egui::Order::Foreground)
            .pivot(Align2::CENTER_BOTTOM)
            .fixed_pos(pos2(canvas.center().x, top))
            .show(ui.ctx(), |ui| {
                bar_frame(ui).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 3.0;
                        for (k, (_, tip)) in STYLES.iter().enumerate() {
                            let label = match k {
                                0 => "T".to_string(),
                                1..=6 => format!("H{k}"),
                                7 => "</>".into(),
                                8 => "❝".into(),
                                9 => "•".into(),
                                10 => "1.".into(),
                                _ => "☐".into(),
                            };
                            let b = egui::Button::new(
                                RichText::new(label).size(13.0).family(theme::semibold()),
                            )
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::NONE)
                            .corner_radius(6)
                            .min_size(vec2(30.0, 28.0));
                            // Sin robar el foco al texto: se detecta la pulsación.
                            let r = ui.add(b).on_hover_text(tr(tip));
                            if r.is_pointer_button_down_on()
                                && ui.input(|i| i.pointer.primary_pressed())
                            {
                                chosen = Some(k);
                            }
                        }
                    });
                });
            });
        ui.ctx().move_to_top(a.response.layer_id);
        if let Some(k) = chosen {
            apply_style(ui, board, st, k, out);
            if let Some(eid) = st.editing {
                ui.ctx()
                    .memory_mut(|m| m.request_focus(egui::Id::new(("board-text", eid))));
            }
        }
    }

    match st.panel {
        Panel::Stickers => sticker_panel(ui, board, st, canvas, top, v, out),
        Panel::Link => link_panel(ui, board, st, canvas, top, v, titles, out),
        _ => {}
    }
}

fn paint_mm_preview(ui: &Ui, r: Rect, tpl: MindMap) {
    let pt = ui.painter();
    let c = match tpl {
        MindMap::Right => pos2(r.left() + 12.0, r.center().y),
        MindMap::Balanced => r.center(),
    };
    let ends: Vec<Pos2> = match tpl {
        MindMap::Right => vec![
            pos2(r.right() - 10.0, r.top() + 5.0),
            pos2(r.right() - 10.0, r.center().y),
            pos2(r.right() - 10.0, r.bottom() - 5.0),
        ],
        MindMap::Balanced => vec![
            pos2(r.left() + 8.0, r.top() + 8.0),
            pos2(r.left() + 8.0, r.bottom() - 8.0),
            pos2(r.right() - 8.0, r.top() + 8.0),
            pos2(r.right() - 8.0, r.bottom() - 8.0),
        ],
    };
    for (k, e) in ends.iter().enumerate() {
        let colr = col(pulsar_core::board::BRANCH[k % 4]);
        let d = *e - c;
        let pts = sample_cubic(
            c,
            c + vec2(d.x * 0.5, 0.0),
            *e - vec2(d.x * 0.5, 0.0),
            *e,
            12,
        );
        pt.add(Shape::line(pts, Stroke::new(1.5, colr)));
        pt.rect(
            Rect::from_center_size(*e, vec2(14.0, 8.0)),
            2.0,
            Color32::WHITE,
            Stroke::new(1.2, colr),
            StrokeKind::Inside,
        );
    }
    pt.rect(
        Rect::from_center_size(c, vec2(20.0, 11.0)),
        3.0,
        Color32::WHITE,
        Stroke::new(1.5, col(pulsar_core::board::CENTER)),
        StrokeKind::Inside,
    );
}

fn sticker_panel(
    ui: &mut Ui,
    board: &mut Board,
    st: &mut Full,
    canvas: Rect,
    top: f32,
    v: &View,
    out: &mut BlockOut,
) {
    let p = pal();
    let a = egui::Area::new(egui::Id::new("board-stickers"))
        .order(egui::Order::Foreground)
        .pivot(Align2::RIGHT_BOTTOM)
        .fixed_pos(pos2(canvas.center().x + 300.0, top))
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(p.sidebar)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(12)
                .inner_margin(10)
                .shadow(egui::Shadow {
                    offset: [0, 8],
                    blur: 24,
                    spread: 0,
                    color: Color32::from_black_alpha(60),
                })
                .show(ui, |ui| {
                    ui.set_width(360.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut st.search)
                            .hint_text(tr("board.search_stickers"))
                            .desired_width(f32::INFINITY)
                            .margin(egui::Margin::symmetric(8, 6)),
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for (k, (_, name)) in CATS.iter().enumerate() {
                            let active = st.cat == k;
                            let b = egui::Button::new(
                                RichText::new(tr(name))
                                    .size(12.5)
                                    .family(theme::medium())
                                    .color(if active { p.text } else { p.muted }),
                            )
                            .fill(if active {
                                p.selected
                            } else {
                                Color32::TRANSPARENT
                            })
                            .stroke(Stroke::NONE)
                            .corner_radius(6);
                            if ui.add(b).clicked() {
                                st.cat = k;
                            }
                        }
                    });
                    ui.add_space(6.0);
                    // Con búsqueda se muestran todas las categorías que coinciden.
                    let cats: Vec<Cat> = if st.search.trim().is_empty() {
                        vec![CATS[st.cat].0]
                    } else {
                        CATS.iter().map(|c| c.0).collect()
                    };
                    let names: Vec<String> = cats
                        .into_iter()
                        .flat_map(|c| stickers(c, &st.search))
                        .collect();
                    egui::ScrollArea::vertical()
                        .max_height(280.0)
                        .show(ui, |ui| {
                            if names.is_empty() {
                                ui.label(RichText::new(tr("board.no_results")).color(p.muted));
                            }
                            let per_row = 4;
                            for chunk in names.chunks(per_row) {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    for name in chunk {
                                        let (r, resp) = ui
                                            .allocate_exact_size(vec2(82.0, 70.0), Sense::click());
                                        ui.painter().rect_filled(
                                            r,
                                            8.0,
                                            if resp.hovered() { p.selected } else { p.bg },
                                        );
                                        let asp = sticker_aspect(name);
                                        let inner = if asp > 1.0 {
                                            Rect::from_center_size(
                                                r.center(),
                                                vec2(70.0, 70.0 / asp),
                                            )
                                        } else {
                                            r.shrink(12.0)
                                        };
                                        paint_sticker(ui, ui.painter(), name, inner);
                                        if resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
                                        {
                                            st.snapshot(board);
                                            let c = v.w(canvas.center());
                                            let (w, h) = (110.0 * asp.sqrt(), 110.0 / asp.sqrt());
                                            let e = Element::new(
                                                c[0] - w / 2.0,
                                                c[1] - h / 2.0,
                                                w,
                                                h,
                                                Elem::Sticker { name: name.clone() },
                                            );
                                            st.sel = vec![e.id];
                                            board.elements.push(e);
                                            st.tool = Tool::Select;
                                            st.panel = Panel::None;
                                            out.changed = true;
                                        }
                                    }
                                });
                                ui.add_space(4.0);
                            }
                        });
                    ui.label(
                        RichText::new(tr("board.pulsar_s_own_stickers_system"))
                            .size(10.5)
                            .color(p.faint),
                    );
                });
        });
    ui.ctx().move_to_top(a.response.layer_id);
}

#[allow(clippy::too_many_arguments)]
fn link_panel(
    ui: &mut Ui,
    board: &mut Board,
    st: &mut Full,
    canvas: Rect,
    top: f32,
    v: &View,
    titles: &HashMap<Id, (String, String)>,
    out: &mut BlockOut,
) {
    let p = pal();
    let a = egui::Area::new(egui::Id::new("board-links"))
        .order(egui::Order::Foreground)
        .pivot(Align2::CENTER_BOTTOM)
        .fixed_pos(pos2(canvas.center().x - 120.0, top))
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(p.sidebar)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(12)
                .inner_margin(10)
                .show(ui, |ui| {
                    ui.set_width(380.0);
                    ui.label(
                        RichText::new(tr("board.link_a_page"))
                            .size(11.5)
                            .color(p.muted),
                    );
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut st.search)
                            .hint_text(tr("board.search_pages"))
                            .desired_width(f32::INFINITY)
                            .margin(egui::Margin::symmetric(8, 6)),
                    );
                    if !r.has_focus() && st.search.is_empty() {
                        r.request_focus();
                    }
                    ui.add_space(4.0);
                    let q = st.search.trim().to_lowercase();
                    let mut list: Vec<(&Id, &(String, String))> = titles
                        .iter()
                        .filter(|(_, (_, t))| q.is_empty() || t.to_lowercase().contains(&q))
                        .collect();
                    list.sort_by(|a, b| a.1.1.to_lowercase().cmp(&b.1.1.to_lowercase()));
                    egui::ScrollArea::vertical()
                        .max_height(260.0)
                        .show(ui, |ui| {
                            if list.is_empty() {
                                ui.label(
                                    RichText::new(tr("board.no_pages_with_that_name"))
                                        .color(p.muted),
                                );
                            }
                            for (id, (icon, title)) in list.into_iter().take(40) {
                                let (r, resp) = ui.allocate_exact_size(
                                    vec2(ui.available_width(), 32.0),
                                    Sense::click(),
                                );
                                if resp.hovered() {
                                    ui.painter().rect_filled(r, 6.0, p.hover);
                                }
                                let icon = if icon.is_empty() {
                                    "📄"
                                } else {
                                    icon.as_str()
                                };
                                crate::emoji::paint_icon(
                                    ui,
                                    Rect::from_center_size(
                                        pos2(r.left() + 16.0, r.center().y),
                                        Vec2::splat(18.0),
                                    ),
                                    icon,
                                    14.0,
                                );
                                ui.painter().text(
                                    pos2(r.left() + 34.0, r.center().y),
                                    Align2::LEFT_CENTER,
                                    title,
                                    FontId::new(14.0, FontFamily::Proportional),
                                    p.text,
                                );
                                if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                    st.snapshot(board);
                                    let c = v.w(canvas.center());
                                    let e = Element::new(
                                        c[0] - 130.0,
                                        c[1] - 32.0,
                                        260.0,
                                        64.0,
                                        Elem::Link { target: *id },
                                    );
                                    st.sel = vec![e.id];
                                    board.elements.push(e);
                                    st.tool = Tool::Select;
                                    st.panel = Panel::None;
                                    out.changed = true;
                                }
                            }
                        });
                });
        });
    ui.ctx().move_to_top(a.response.layer_id);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_styles_roundtrip() {
        assert!(matches!(split_line("### Hola"), (Line::H(3), "Hola")));
        assert!(matches!(split_line("12. paso"), (Line::Num, "paso")));
        assert!(matches!(
            split_line("[x] hecho"),
            (Line::Todo(true), "hecho")
        ));
        assert!(matches!(
            split_line("#sin espacio"),
            (Line::P, "#sin espacio")
        ));
        assert_eq!(restyle("## Título", "- "), "- Título");
        assert_eq!(restyle("> cita", ""), "cita");
    }

    #[test]
    fn every_sticker_resolves() {
        for (name, _, _) in SVG_STICKERS {
            assert!(svg_source(name).is_some());
        }
        assert_eq!(stickers(Cat::Arrows, "").len(), 8);
        assert!(stickers(Cat::Doodles, "corazon").len() == 1);
        assert!(
            stickers(Cat::Labels, "")
                .iter()
                .all(|n| n.starts_with("label:"))
        );
    }

    #[test]
    fn connector_paths() {
        let p = conn_path([0.0, 0.0], [100.0, 40.0], ConnStyle::Elbow);
        assert_eq!(p.len(), 4);
        assert_eq!(p[1], pos2(50.0, 0.0));
        let c = conn_path([0.0, 0.0], [100.0, 40.0], ConnStyle::Curve);
        assert_eq!(c.first(), Some(&pos2(0.0, 0.0)));
        assert!(c.last().unwrap().distance(pos2(100.0, 40.0)) < 0.01);
    }
}
