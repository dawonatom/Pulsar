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

mod canvas;
mod diagram;
mod paint;
mod panels;
use self::canvas::*;
use self::diagram::*;
use self::paint::*;
use self::panels::*;

static ENABLED: AtomicBool = AtomicBool::new(false);

/// Lo fija la app cada fotograma según Configuración → Funciones experimentales.
static ASSETS: std::sync::Mutex<Option<std::path::PathBuf>> = std::sync::Mutex::new(None);

/// Carpeta `assets/` del espacio de trabajo (para las imágenes del tablero).
pub fn set_assets(dir: &std::path::Path) {
    if let Ok(mut a) = ASSETS.lock() {
        *a = Some(dir.to_path_buf());
    }
}

pub(super) fn assets_dir() -> std::path::PathBuf {
    ASSETS
        .lock()
        .ok()
        .and_then(|a| a.clone())
        .unwrap_or_default()
}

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
                $($name => Some(egui::include_image!(concat!("../../../assets/stickers/", $name, ".svg"))),)*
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
    Diagram,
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
    Diagram,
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
    /// Texto Mermaid/DOT del panel de esquemas.
    diagram_text: String,
    /// Desplazamiento añadido por el imán durante un arrastre.
    snap: [f32; 2],
    /// Guías de alineación activas: (vertical?, posición).
    guides: Vec<(bool, f32)>,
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
        diagram_text: String::new(),
        snap: [0.0, 0.0],
        guides: Vec::new(),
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
            "diagram" => (Tool::Diagram, Panel::Diagram),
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
