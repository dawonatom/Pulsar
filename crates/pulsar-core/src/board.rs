//! Tablero libre ("edgeless"): frames, formas, notas de texto, trazos a mano, conectores,
//! enlaces a páginas y stickers. Coordenadas en unidades del lienzo (1 = 1 px a zoom 1).

use crate::i18n::tr;
use crate::model::{Id, new_id};
use serde::{Deserialize, Serialize};

pub type Rgba = [u8; 4];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Board {
    #[serde(default)]
    pub elements: Vec<Element>,
    /// Altura de la miniatura dentro del documento.
    #[serde(default = "mini_h")]
    pub height: f32,
    /// Vista del lienzo a pantalla completa: desplazamiento (px de pantalla) y zoom.
    #[serde(default)]
    pub pan: [f32; 2],
    #[serde(default = "one")]
    pub zoom: f32,
}

fn mini_h() -> f32 {
    360.0
}
fn one() -> f32 {
    1.0
}

impl Default for Board {
    fn default() -> Self {
        Self {
            elements: Vec::new(),
            height: mini_h(),
            pan: [0.0, 0.0],
            zoom: 1.0,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Element {
    pub id: Id,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub kind: Elem,
    /// Elementos con el mismo grupo se seleccionan y mueven juntos.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<Id>,
    /// Bloqueado: no se mueve ni se borra hasta desbloquearlo.
    #[serde(default, skip_serializing_if = "is_false")]
    pub locked: bool,
    /// Etiqueta de un conector (se dibuja sobre su trazo).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    /// Conector punteado.
    #[serde(default, skip_serializing_if = "is_false")]
    pub dashed: bool,
    /// Conector con punta también en el origen.
    #[serde(default, skip_serializing_if = "is_false")]
    pub tail: bool,
    /// Tamaño del texto de una forma (0 = automático).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub font: f32,
    #[serde(default, skip_serializing_if = "is_false")]
    pub bold: bool,
}

fn is_false(b: &bool) -> bool {
    !*b
}
fn is_zero(f: &f32) -> bool {
    *f == 0.0
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ShapeKind {
    Rect,
    Ellipse,
    Diamond,
    Triangle,
    RoundRect,
    Parallelogram,
    Cylinder,
    Hexagon,
    Document,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ConnStyle {
    #[default]
    Curve,
    Elbow,
    Straight,
}

/// Extremo de un conector: unido a un elemento (se recalcula al moverlo) o libre.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct End {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elem: Option<Id>,
    pub x: f32,
    pub y: f32,
}

impl End {
    pub fn free(p: [f32; 2]) -> Self {
        Self {
            elem: None,
            x: p[0],
            y: p[1],
        }
    }
    pub fn to(id: Id) -> Self {
        Self {
            elem: Some(id),
            x: 0.0,
            y: 0.0,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Elem {
    Frame {
        title: String,
    },
    Shape {
        shape: ShapeKind,
        fill: Rgba,
        stroke: Rgba,
        #[serde(default)]
        text: String,
        /// Color del texto.
        #[serde(default = "black")]
        color: Rgba,
    },
    /// Nota de texto. Cada línea admite `#`…`######`, `>`, `-`, `1.`, `[ ]` y bloques ```.
    Text {
        text: String,
        color: Rgba,
    },
    /// Trazo a mano; puntos relativos a (x, y).
    Stroke {
        points: Vec<[f32; 2]>,
        color: Rgba,
        width: f32,
        /// Rotulador: trazo ancho y translúcido.
        #[serde(default)]
        marker: bool,
    },
    Connector {
        from: End,
        to: End,
        #[serde(default)]
        style: ConnStyle,
        color: Rgba,
        width: f32,
        #[serde(default = "yes")]
        arrow: bool,
    },
    /// Tarjeta que enlaza a otra página del espacio de trabajo.
    Link {
        target: Id,
    },
    Sticker {
        name: String,
    },
    /// Imagen del espacio de trabajo (ruta relativa a `assets`).
    Image {
        path: String,
    },
}

fn black() -> Rgba {
    [20, 20, 20, 255]
}
fn yes() -> bool {
    true
}

impl Element {
    pub fn new(x: f32, y: f32, w: f32, h: f32, kind: Elem) -> Self {
        Self {
            id: new_id(),
            x,
            y,
            w,
            h,
            kind,
            group: None,
            locked: false,
            label: String::new(),
            dashed: false,
            tail: false,
            font: 0.0,
            bold: false,
        }
    }
    pub fn is_frame(&self) -> bool {
        matches!(self.kind, Elem::Frame { .. })
    }
    pub fn is_connector(&self) -> bool {
        matches!(self.kind, Elem::Connector { .. })
    }
    /// Rectángulo [x0, y0, x1, y1] (los conectores se calculan aparte, ver `Board::bounds`).
    pub fn rect(&self) -> [f32; 4] {
        [self.x, self.y, self.x + self.w, self.y + self.h]
    }
    pub fn center(&self) -> [f32; 2] {
        [self.x + self.w / 2.0, self.y + self.h / 2.0]
    }
}

/// Plantillas de mapa mental.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MindMap {
    /// Idea central con tres ramas a la derecha.
    Right,
    /// Idea central con ramas a ambos lados.
    Balanced,
}

/// Colores de las ramas de un mapa mental.
pub const BRANCH: [Rgba; 4] = [
    [0x6E, 0x52, 0xDF, 255],
    [0xE9, 0x6E, 0xA8, 255],
    [0xFF, 0x8C, 0x38, 255],
    [0x29, 0xA3, 0x6A, 255],
];
pub const CENTER: Rgba = [0x52, 0xAE, 0xF0, 255];
pub const WHITE: Rgba = [255, 255, 255, 255];

/// Punto donde la recta del centro de `r` hacia `toward` sale del rectángulo.
fn clip_rect(r: [f32; 4], toward: [f32; 2]) -> [f32; 2] {
    let c = [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0];
    let (dx, dy) = (toward[0] - c[0], toward[1] - c[1]);
    let (hw, hh) = ((r[2] - r[0]) / 2.0, (r[3] - r[1]) / 2.0);
    if dx.abs() < 1e-4 && dy.abs() < 1e-4 {
        return c;
    }
    let tx = if dx.abs() > 1e-4 {
        hw / dx.abs()
    } else {
        f32::INFINITY
    };
    let ty = if dy.abs() > 1e-4 {
        hh / dy.abs()
    } else {
        f32::INFINITY
    };
    let t = tx.min(ty);
    [c[0] + dx * t, c[1] + dy * t]
}

fn clip_ellipse(r: [f32; 4], toward: [f32; 2]) -> [f32; 2] {
    let c = [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0];
    let (a, b) = (
        ((r[2] - r[0]) / 2.0).max(0.1),
        ((r[3] - r[1]) / 2.0).max(0.1),
    );
    let (dx, dy) = (toward[0] - c[0], toward[1] - c[1]);
    let k = ((dx / a).powi(2) + (dy / b).powi(2)).sqrt();
    if k < 1e-5 {
        return c;
    }
    [c[0] + dx / k, c[1] + dy / k]
}

impl Board {
    pub fn get(&self, id: Id) -> Option<&Element> {
        self.elements.iter().find(|e| e.id == id)
    }
    pub fn get_mut(&mut self, id: Id) -> Option<&mut Element> {
        self.elements.iter_mut().find(|e| e.id == id)
    }

    /// Punto de un extremo; si está unido a un elemento, en su borde mirando a `toward`.
    pub fn end_point(&self, end: &End, toward: [f32; 2]) -> [f32; 2] {
        match end.elem.and_then(|id| self.get(id)) {
            Some(e) => match e.kind {
                Elem::Shape {
                    shape: ShapeKind::Ellipse,
                    ..
                } => clip_ellipse(e.rect(), toward),
                _ => clip_rect(e.rect(), toward),
            },
            None => [end.x, end.y],
        }
    }

    /// Centro de referencia de un extremo (para orientar el otro).
    fn end_anchor(&self, end: &End) -> [f32; 2] {
        match end.elem.and_then(|id| self.get(id)) {
            Some(e) => e.center(),
            None => [end.x, end.y],
        }
    }

    /// Extremos resueltos de un conector. Los curvos y en ángulo salen del centro del
    /// lado que mira al otro extremo (como las ramas de un mapa mental); los rectos,
    /// del borde en la dirección del otro.
    pub fn connector_ends(&self, from: &End, to: &End, style: ConnStyle) -> ([f32; 2], [f32; 2]) {
        let (a, b) = (self.end_anchor(from), self.end_anchor(to));
        if style == ConnStyle::Straight {
            return (self.end_point(from, b), self.end_point(to, a));
        }
        let horizontal = (b[0] - a[0]).abs() >= (b[1] - a[1]).abs();
        let side = |end: &End, toward: [f32; 2]| match end.elem.and_then(|id| self.get(id)) {
            Some(e) => {
                let c = e.center();
                if horizontal {
                    let s = if toward[0] >= c[0] { 1.0 } else { -1.0 };
                    [c[0] + s * e.w / 2.0, c[1]]
                } else {
                    let s = if toward[1] >= c[1] { 1.0 } else { -1.0 };
                    [c[0], c[1] + s * e.h / 2.0]
                }
            }
            None => [end.x, end.y],
        };
        (side(from, b), side(to, a))
    }

    /// Rectángulo que ocupa un elemento (los conectores, por sus extremos).
    pub fn bounds(&self, e: &Element) -> [f32; 4] {
        match &e.kind {
            Elem::Connector {
                from, to, style, ..
            } => {
                let (a, b) = self.connector_ends(from, to, *style);
                [
                    a[0].min(b[0]),
                    a[1].min(b[1]),
                    a[0].max(b[0]),
                    a[1].max(b[1]),
                ]
            }
            _ => e.rect(),
        }
    }

    /// Rectángulo que abarca todo el contenido (None si está vacío).
    pub fn content_bounds(&self) -> Option<[f32; 4]> {
        let mut out: Option<[f32; 4]> = None;
        for e in &self.elements {
            let r = self.bounds(e);
            out = Some(match out {
                None => r,
                Some(o) => [
                    o[0].min(r[0]),
                    o[1].min(r[1]),
                    o[2].max(r[2]),
                    o[3].max(r[3]),
                ],
            });
        }
        out
    }

    /// Elementos (no frames) completamente dentro del frame `id`.
    pub fn frame_children(&self, id: Id) -> Vec<Id> {
        let Some(f) = self.get(id) else {
            return vec![];
        };
        let fr = f.rect();
        self.elements
            .iter()
            .filter(|e| e.id != id && !e.is_frame())
            .filter(|e| {
                let r = self.bounds(e);
                r[0] >= fr[0] && r[1] >= fr[1] && r[2] <= fr[2] && r[3] <= fr[3]
            })
            .map(|e| e.id)
            .collect()
    }

    /// Mueve elementos. Los frames arrastran lo que contienen; los conectores
    /// seleccionados mueven sus extremos libres.
    pub fn move_by(&mut self, ids: &[Id], dx: f32, dy: f32) {
        let mut all: Vec<Id> = self.expand_groups(ids);
        for id in ids {
            if self.get(*id).is_some_and(|e| e.is_frame()) {
                for c in self.frame_children(*id) {
                    if !all.contains(&c) {
                        all.push(c);
                    }
                }
            }
        }
        for e in &mut self.elements {
            if !all.contains(&e.id) || e.locked {
                continue;
            }
            e.x += dx;
            e.y += dy;
            if let Elem::Connector { from, to, .. } = &mut e.kind {
                for end in [from, to] {
                    if end.elem.is_none() {
                        end.x += dx;
                        end.y += dy;
                    }
                }
            }
        }
    }

    /// Borra elementos; los conectores que apuntaban a ellos quedan con el extremo libre.
    pub fn remove(&mut self, ids: &[Id]) {
        let gone: Vec<(Id, [f32; 2])> = ids
            .iter()
            .filter_map(|id| self.get(*id).map(|e| (e.id, e.center())))
            .collect();
        let snapshot = self.clone();
        for e in &mut self.elements {
            if let Elem::Connector {
                from, to, style, ..
            } = &mut e.kind
            {
                let (a, b) = snapshot.connector_ends(from, to, *style);
                for (end, p) in [(from, a), (to, b)] {
                    if end.elem.is_some_and(|x| gone.iter().any(|g| g.0 == x)) {
                        *end = End::free(p);
                    }
                }
            }
        }
        self.elements.retain(|e| e.locked || !ids.contains(&e.id));
    }

    /// Número para el título del próximo frame ("Frame N").
    pub fn next_frame_number(&self) -> usize {
        self.elements.iter().filter(|e| e.is_frame()).count() + 1
    }

    /// Añade un frame vacío centrado en `at` con la proporción dada (ancho/alto).
    pub fn add_frame(&mut self, at: [f32; 2], w: f32, ratio: f32) -> Id {
        let h = w / ratio.max(0.1);
        let e = Element::new(
            at[0] - w / 2.0,
            at[1] - h / 2.0,
            w,
            h,
            Elem::Frame {
                title: crate::i18n::tr_args(
                    "board.frame",
                    &[("n0", (self.next_frame_number()).to_string())],
                ),
            },
        );
        let id = e.id;
        self.elements.push(e);
        id
    }

    /// Añade un mapa mental con su idea central en `at`. Devuelve los ids creados.
    pub fn add_mind_map(&mut self, at: [f32; 2], template: MindMap) -> Vec<Id> {
        let node = |x: f32, y: f32, w: f32, h: f32, text: &str, color: Rgba| {
            Element::new(
                x - w / 2.0,
                y - h / 2.0,
                w,
                h,
                Elem::Shape {
                    shape: ShapeKind::RoundRect,
                    fill: WHITE,
                    stroke: color,
                    text: text.into(),
                    color: black(),
                },
            )
        };
        let center = node(at[0], at[1], 200.0, 64.0, tr("board.mind_map"), CENTER);
        let cid = center.id;
        let mut out = vec![center];
        let branches: Vec<(f32, f32)> = match template {
            MindMap::Right => vec![(360.0, -110.0), (360.0, 0.0), (360.0, 110.0)],
            MindMap::Balanced => vec![
                (-320.0, -70.0),
                (-320.0, 70.0),
                (320.0, -70.0),
                (320.0, 70.0),
            ],
        };
        for (k, (dx, dy)) in branches.into_iter().enumerate() {
            let color = BRANCH[k % BRANCH.len()];
            let child = node(at[0] + dx, at[1] + dy, 120.0, 46.0, tr("board.idea"), color);
            let conn = Element::new(
                0.0,
                0.0,
                0.0,
                0.0,
                Elem::Connector {
                    from: End::to(cid),
                    to: End::to(child.id),
                    style: ConnStyle::Curve,
                    color,
                    width: 3.0,
                    arrow: false,
                },
            );
            out.push(conn);
            out.push(child);
        }
        let ids = out.iter().map(|e| e.id).collect();
        self.elements.extend(out);
        ids
    }

    /// Añade una rama a un nodo de mapa mental (o a cualquier forma): un nodo nuevo
    /// a la derecha, debajo de sus hermanos, unido con un conector curvo.
    pub fn add_branch(&mut self, parent: Id) -> Option<Id> {
        let p = self.get(parent)?.clone();
        let kids: Vec<&Element> = self
            .elements
            .iter()
            .filter_map(|e| match &e.kind {
                Elem::Connector { from, to, .. } if from.elem == Some(parent) => {
                    to.elem.and_then(|t| self.get(t))
                }
                _ => None,
            })
            .collect();
        let n = kids.len();
        let (x, y) = match kids.iter().max_by(|a, b| a.y.total_cmp(&b.y)) {
            Some(last) => (last.x, last.y + last.h + 24.0),
            None => (p.x + p.w + 120.0, p.y + p.h / 2.0 - 23.0),
        };
        let color = BRANCH[n % BRANCH.len()];
        let child = Element::new(
            x,
            y,
            120.0,
            46.0,
            Elem::Shape {
                shape: ShapeKind::RoundRect,
                fill: WHITE,
                stroke: color,
                text: tr("board.idea").into(),
                color: black(),
            },
        );
        let id = child.id;
        let conn = Element::new(
            0.0,
            0.0,
            0.0,
            0.0,
            Elem::Connector {
                from: End::to(parent),
                to: End::to(id),
                style: ConnStyle::Curve,
                color,
                width: 3.0,
                arrow: false,
            },
        );
        self.elements.push(conn);
        self.elements.push(child);
        Some(id)
    }

    /// Copia de elementos con ids nuevos, desplazada; los conectores entre copiados se
    /// reenganchan a las copias. Devuelve los ids nuevos.
    pub fn duplicate(&mut self, ids: &[Id], dx: f32, dy: f32) -> Vec<Id> {
        let src: Vec<Element> = self
            .elements
            .iter()
            .filter(|e| ids.contains(&e.id))
            .cloned()
            .collect();
        let map: Vec<(Id, Id)> = src.iter().map(|e| (e.id, new_id())).collect();
        let remap = |id: Id| map.iter().find(|m| m.0 == id).map(|m| m.1);
        let mut gmap: std::collections::HashMap<Id, Id> = Default::default();
        let mut out = vec![];
        for mut e in src {
            e.id = remap(e.id).unwrap_or_else(new_id);
            e.locked = false;
            e.group = e.group.map(|g| *gmap.entry(g).or_insert_with(new_id));
            e.x += dx;
            e.y += dy;
            if let Elem::Connector { from, to, .. } = &mut e.kind {
                for end in [from, to] {
                    match end.elem.map(|x| (x, remap(x))) {
                        Some((_, Some(n))) => end.elem = Some(n),
                        Some((old, None)) => {
                            let c = self.get(old).map(|o| o.center()).unwrap_or([0.0, 0.0]);
                            *end = End::free([c[0] + dx, c[1] + dy]);
                        }
                        None => {
                            end.x += dx;
                            end.y += dy;
                        }
                    }
                }
            }
            out.push(e.id);
            self.elements.push(e);
        }
        out
    }

    /// Pasa los elementos al frente (`front`) o al fondo, conservando su orden relativo.
    pub fn reorder(&mut self, ids: &[Id], front: bool) {
        let (mut sel, rest): (Vec<Element>, Vec<Element>) = std::mem::take(&mut self.elements)
            .into_iter()
            .partition(|e| ids.contains(&e.id));
        if front {
            self.elements = rest;
            self.elements.append(&mut sel);
        } else {
            sel.extend(rest);
            self.elements = sel;
        }
    }

    /// Páginas enlazadas desde el tablero (para el grafo).
    pub fn links(&self) -> impl Iterator<Item = Id> + '_ {
        self.elements.iter().filter_map(|e| match e.kind {
            Elem::Link { target } => Some(target),
            _ => None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mind_map_and_connectors() {
        let mut b = Board::default();
        let ids = b.add_mind_map([0.0, 0.0], MindMap::Right);
        assert_eq!(ids.len(), 7, "centro + 3 conectores + 3 ramas");
        let conn = b
            .elements
            .iter()
            .find(|e| e.is_connector())
            .unwrap()
            .clone();
        let Elem::Connector {
            from, to, style, ..
        } = conn.kind
        else {
            unreachable!()
        };
        let (a, z) = b.connector_ends(&from, &to, style);
        // Sale del centro del lado derecho de la idea central (ancho 200) y llega al
        // centro del lado izquierdo de la rama (x = 360 - 60).
        assert_eq!(a, [100.0, 0.0]);
        assert_eq!(z[0], 300.0);
        let (s, _) = b.connector_ends(&from, &to, ConnStyle::Straight);
        assert!(
            (s[0] - 100.0).abs() < 0.5 && s[1] < 0.0,
            "recto: borde hacia la rama {s:?}"
        );
        let kid = b.add_branch(ids[0]).unwrap();
        assert!(
            b.get(kid).unwrap().y > 110.0,
            "la rama nueva va debajo de las demás"
        );
    }

    #[test]
    fn frames_carry_children_and_remove_detaches() {
        let mut b = Board::default();
        let f = b.add_frame([0.0, 0.0], 400.0, 16.0 / 9.0);
        let s = Element::new(
            -20.0,
            -20.0,
            40.0,
            40.0,
            Elem::Sticker {
                name: "star".into(),
            },
        );
        let sid = s.id;
        b.elements.push(s);
        let c = Element::new(
            0.0,
            0.0,
            0.0,
            0.0,
            Elem::Connector {
                from: End::to(sid),
                to: End::free([500.0, 0.0]),
                style: ConnStyle::Straight,
                color: WHITE,
                width: 2.0,
                arrow: true,
            },
        );
        let cid = c.id;
        b.elements.push(c);
        assert_eq!(b.frame_children(f), vec![sid]);
        b.move_by(&[f], 10.0, 5.0);
        assert_eq!(b.get(sid).unwrap().x, -10.0);
        b.remove(&[sid]);
        let Elem::Connector { from, .. } = &b.get(cid).unwrap().kind else {
            unreachable!()
        };
        assert!(from.elem.is_none(), "el extremo queda libre");
        assert_eq!(b.next_frame_number(), 2);
    }

    #[test]
    fn serde_roundtrip_and_duplicate() {
        let mut b = Board::default();
        b.add_mind_map([0.0, 0.0], MindMap::Balanced);
        let all: Vec<Id> = b.elements.iter().map(|e| e.id).collect();
        let copies = b.duplicate(&all, 50.0, 0.0);
        assert_eq!(copies.len(), all.len());
        // Los conectores copiados apuntan a las copias, no a los originales.
        for e in &b.elements {
            if let Elem::Connector { from, .. } = &e.kind
                && copies.contains(&e.id)
            {
                assert!(copies.contains(&from.elem.unwrap()));
            }
        }
        let json = serde_json::to_string(&b).unwrap();
        let back: Board = serde_json::from_str(&json).unwrap();
        assert_eq!(back, b);
        let old: Board = serde_json::from_str("{}").unwrap();
        assert_eq!(old.height, 360.0);
    }
}
