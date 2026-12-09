//! Herramientas de esquema del tablero: alinear, distribuir, agrupar, bloquear,
//! auto-organizar, importar Mermaid/DOT, plantillas y exportar a SVG.

use crate::board::{Board, ConnStyle, Elem, Element, End, Rgba, ShapeKind};
use crate::model::Id;
use std::collections::HashMap;
use std::fmt::Write as _;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    CenterH,
    Right,
    Top,
    CenterV,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Horizontal,
    Vertical,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// Capas de arriba abajo (árbol / jerarquía).
    Tree,
    /// Capas de izquierda a derecha (flujo).
    Flow,
    Grid,
}

const GAP: f32 = 56.0;

impl Board {
    /// Ids ampliados con todos los miembros de los grupos a los que pertenecen.
    pub fn expand_groups(&self, ids: &[Id]) -> Vec<Id> {
        let groups: Vec<Id> = self
            .elements
            .iter()
            .filter(|e| ids.contains(&e.id))
            .filter_map(|e| e.group)
            .collect();
        let mut out: Vec<Id> = ids.to_vec();
        for e in &self.elements {
            if e.group.is_some_and(|g| groups.contains(&g)) && !out.contains(&e.id) {
                out.push(e.id);
            }
        }
        out
    }

    /// Agrupa los elementos (los ya agrupados pasan al grupo nuevo). Devuelve el grupo.
    pub fn group(&mut self, ids: &[Id]) -> Option<Id> {
        let ids = self.expand_groups(ids);
        if ids.len() < 2 {
            return None;
        }
        let g = crate::model::new_id();
        for e in &mut self.elements {
            if ids.contains(&e.id) {
                e.group = Some(g);
            }
        }
        Some(g)
    }

    pub fn ungroup(&mut self, ids: &[Id]) {
        let ids = self.expand_groups(ids);
        for e in &mut self.elements {
            if ids.contains(&e.id) {
                e.group = None;
            }
        }
    }

    /// Bloquea (o desbloquea si todos ya lo estaban) los elementos. Devuelve el estado nuevo.
    pub fn toggle_lock(&mut self, ids: &[Id]) -> bool {
        let ids = self.expand_groups(ids);
        let all = self
            .elements
            .iter()
            .filter(|e| ids.contains(&e.id))
            .all(|e| e.locked);
        for e in &mut self.elements {
            if ids.contains(&e.id) {
                e.locked = !all;
            }
        }
        !all
    }

    fn movable(&self, ids: &[Id]) -> Vec<Id> {
        self.elements
            .iter()
            .filter(|e| ids.contains(&e.id) && !e.is_connector() && !e.locked)
            .map(|e| e.id)
            .collect()
    }

    /// Alinea los elementos al borde o centro de su conjunto.
    pub fn align(&mut self, ids: &[Id], how: Align) {
        let ids = self.movable(ids);
        if ids.len() < 2 {
            return;
        }
        let rs: Vec<[f32; 4]> = ids
            .iter()
            .filter_map(|i| self.get(*i))
            .map(|e| e.rect())
            .collect();
        let (l, t) = rs
            .iter()
            .fold((f32::MAX, f32::MAX), |a, r| (a.0.min(r[0]), a.1.min(r[1])));
        let (r_, b) = rs
            .iter()
            .fold((f32::MIN, f32::MIN), |a, r| (a.0.max(r[2]), a.1.max(r[3])));
        for id in ids {
            if let Some(e) = self.get_mut(id) {
                match how {
                    Align::Left => e.x = l,
                    Align::CenterH => e.x = (l + r_) / 2.0 - e.w / 2.0,
                    Align::Right => e.x = r_ - e.w,
                    Align::Top => e.y = t,
                    Align::CenterV => e.y = (t + b) / 2.0 - e.h / 2.0,
                    Align::Bottom => e.y = b - e.h,
                }
            }
        }
    }

    /// Reparte los elementos con huecos iguales (los dos extremos no se mueven).
    pub fn distribute(&mut self, ids: &[Id], axis: Axis) {
        let mut ids = self.movable(ids);
        if ids.len() < 3 {
            return;
        }
        let pos = |b: &Board, i: Id| {
            let e = b.get(i).unwrap();
            match axis {
                Axis::Horizontal => (e.x, e.w),
                Axis::Vertical => (e.y, e.h),
            }
        };
        ids.sort_by(|a, b| pos(self, *a).0.total_cmp(&pos(self, *b).0));
        let first = pos(self, ids[0]);
        let last = pos(self, *ids.last().unwrap());
        let total: f32 = ids.iter().map(|i| pos(self, *i).1).sum();
        let gap = (last.0 + last.1 - first.0 - total) / (ids.len() - 1) as f32;
        let mut cur = first.0;
        for id in ids {
            let size = pos(self, id).1;
            if let Some(e) = self.get_mut(id) {
                match axis {
                    Axis::Horizontal => e.x = cur,
                    Axis::Vertical => e.y = cur,
                }
            }
            cur += size + gap;
        }
    }

    /// Coloca los elementos conectados como árbol, flujo o cuadrícula, empezando en la esquina
    /// superior izquierda de su conjunto. Con `ids` vacío usa todo lo que no sea conector.
    pub fn auto_layout(&mut self, ids: &[Id], how: Layout) {
        let nodes: Vec<Id> = self
            .elements
            .iter()
            .filter(|e| {
                !e.is_connector()
                    && !e.locked
                    && !matches!(e.kind, Elem::Stroke { .. } | Elem::Frame { .. })
                    && (ids.is_empty() || ids.contains(&e.id))
            })
            .map(|e| e.id)
            .collect();
        if nodes.len() < 2 {
            return;
        }
        let origin = nodes
            .iter()
            .filter_map(|i| self.get(*i))
            .fold((f32::MAX, f32::MAX), |a, e| (a.0.min(e.x), a.1.min(e.y)));
        let size: HashMap<Id, (f32, f32)> = nodes
            .iter()
            .filter_map(|i| self.get(*i).map(|e| (*i, (e.w, e.h))))
            .collect();
        let mut place: Vec<(Id, f32, f32)> = Vec::new();
        if how == Layout::Grid {
            let mut order = nodes.clone();
            order.sort_by(|a, b| {
                let (ea, eb) = (self.get(*a).unwrap(), self.get(*b).unwrap());
                ea.y.total_cmp(&eb.y).then(ea.x.total_cmp(&eb.x))
            });
            let cols = (order.len() as f32).sqrt().ceil() as usize;
            let cw = order.iter().map(|i| size[i].0).fold(0.0, f32::max) + GAP / 2.0;
            let ch = order.iter().map(|i| size[i].1).fold(0.0, f32::max) + GAP / 2.0;
            for (k, id) in order.iter().enumerate() {
                place.push((
                    *id,
                    origin.0 + (k % cols) as f32 * cw,
                    origin.1 + (k / cols) as f32 * ch,
                ));
            }
        } else {
            let edges: Vec<(Id, Id)> = self
                .elements
                .iter()
                .filter_map(|e| match &e.kind {
                    Elem::Connector { from, to, .. } => Some((from.elem?, to.elem?)),
                    _ => None,
                })
                .filter(|(a, b)| a != b && nodes.contains(a) && nodes.contains(b))
                .collect();
            // Aristas que cierran un ciclo (hacia un nodo aún en la pila): se ignoran en las capas.
            let mut back: Vec<(Id, Id)> = Vec::new();
            {
                let mut state: HashMap<Id, u8> = HashMap::new(); // 1 = en la pila, 2 = hecho
                let mut starts = nodes.clone();
                // Empieza por los nodos sin entradas, para que la "raíz" quede arriba.
                starts.sort_by_key(|n| edges.iter().filter(|(_, b)| b == n).count());
                for start in starts {
                    if state.contains_key(&start) {
                        continue;
                    }
                    let mut stack: Vec<(Id, usize)> = vec![(start, 0)];
                    state.insert(start, 1);
                    while let Some((n, k)) = stack.pop() {
                        let outs: Vec<Id> =
                            edges.iter().filter(|(a, _)| *a == n).map(|e| e.1).collect();
                        if k < outs.len() {
                            stack.push((n, k + 1));
                            let t = outs[k];
                            match state.get(&t) {
                                Some(1) => back.push((n, t)),
                                Some(_) => {}
                                None => {
                                    state.insert(t, 1);
                                    stack.push((t, 0));
                                }
                            }
                        } else {
                            state.insert(n, 2);
                        }
                    }
                }
            }
            // Capas por camino más largo sobre el grafo sin esas aristas.
            let mut layer: HashMap<Id, usize> = nodes.iter().map(|i| (*i, 0)).collect();
            for _ in 0..=nodes.len() {
                let mut changed = false;
                for (a, b) in edges.iter().filter(|e| !back.contains(e)) {
                    if layer[b] <= layer[a] {
                        layer.insert(*b, layer[a] + 1);
                        changed = true;
                    }
                }
                if !changed {
                    break;
                }
            }
            let depth = layer.values().copied().max().unwrap_or(0);
            let mut rows: Vec<Vec<Id>> = vec![Vec::new(); depth + 1];
            let mut sorted = nodes.clone();
            sorted.sort_by(|a, b| {
                let (ea, eb) = (self.get(*a).unwrap(), self.get(*b).unwrap());
                let k = |e: &Element| if how == Layout::Tree { e.x } else { e.y };
                k(ea).total_cmp(&k(eb))
            });
            for id in &sorted {
                rows[layer[id]].push(*id);
            }
            // Una pasada de baricentro: cada elemento cerca de la media de sus padres.
            let mut idx: HashMap<Id, f32> = HashMap::new();
            for row in &mut rows {
                let key = |id: &Id| {
                    let ps: Vec<f32> = edges
                        .iter()
                        .filter(|(a, b)| b == id && !back.contains(&(*a, *b)))
                        .filter_map(|(a, _)| idx.get(a).copied())
                        .collect();
                    if ps.is_empty() {
                        f32::MAX
                    } else {
                        ps.iter().sum::<f32>() / ps.len() as f32
                    }
                };
                let mut keyed: Vec<(f32, usize, Id)> = row
                    .iter()
                    .enumerate()
                    .map(|(k, id)| (key(id), k, *id))
                    .collect();
                keyed.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
                *row = keyed.into_iter().map(|k| k.2).collect();
                for (k, id) in row.iter().enumerate() {
                    idx.insert(*id, k as f32);
                }
            }
            let tree = how == Layout::Tree;
            let main_of = |s: &(f32, f32)| if tree { s.1 } else { s.0 };
            let cross_of = |s: &(f32, f32)| if tree { s.0 } else { s.1 };
            let spans: Vec<f32> = rows
                .iter()
                .map(|r| {
                    r.iter()
                        .map(|i| cross_of(&size[i]) + GAP / 2.0)
                        .sum::<f32>()
                        - GAP / 2.0
                })
                .collect();
            let widest = spans.iter().copied().fold(0.0, f32::max);
            let mut main = 0.0;
            for (r, row) in rows.iter().enumerate() {
                let thick = row.iter().map(|i| main_of(&size[i])).fold(0.0, f32::max);
                let mut cross = (widest - spans[r]) / 2.0;
                for id in row {
                    let c = cross_of(&size[id]);
                    let m = main + (thick - main_of(&size[id])) / 2.0;
                    let (x, y) = if tree { (cross, m) } else { (m, cross) };
                    place.push((*id, origin.0 + x, origin.1 + y));
                    cross += c + GAP / 2.0;
                }
                main += thick + GAP;
            }
        }
        for (id, x, y) in place {
            if let Some(e) = self.get_mut(id) {
                e.x = x;
                e.y = y;
            }
        }
    }
}

// ───────────────────────── Importar Mermaid / DOT ─────────────────────────

const FILL: Rgba = [255, 255, 255, 255];
const STROKE: Rgba = [70, 70, 90, 255];
const INK: Rgba = [20, 20, 20, 255];

fn node_size(text: &str, shape: ShapeKind) -> (f32, f32) {
    let w = (text.chars().count() as f32 * 8.5 + 40.0).clamp(110.0, 260.0);
    match shape {
        ShapeKind::Diamond => (w * 1.25, 84.0),
        ShapeKind::Cylinder => (w, 80.0),
        _ => (w, 54.0),
    }
}

/// Separa `id` + forma + texto de un nodo Mermaid: `A`, `A[Texto]`, `B{¿Sí?}`, `C((Fin))`…
fn parse_node(tok: &str) -> Option<(String, Option<(ShapeKind, String)>)> {
    let tok = tok.trim();
    let split = tok.find(['[', '(', '{', '>']).unwrap_or(tok.len());
    let id = tok[..split].trim().to_string();
    if id.is_empty() {
        return None;
    }
    let rest = tok[split..].trim();
    if rest.is_empty() {
        return Some((id, None));
    }
    let strip = |s: &str, a: &str, b: &str| s.strip_prefix(a)?.strip_suffix(b).map(str::to_string);
    let table: [(&str, &str, ShapeKind); 8] = [
        ("((", "))", ShapeKind::Ellipse),
        ("[(", ")]", ShapeKind::Cylinder),
        ("{{", "}}", ShapeKind::Hexagon),
        ("[/", "/]", ShapeKind::Parallelogram),
        ("([", "])", ShapeKind::RoundRect),
        ("[", "]", ShapeKind::Rect),
        ("(", ")", ShapeKind::RoundRect),
        ("{", "}", ShapeKind::Diamond),
    ];
    for (a, b, k) in table {
        if let Some(t) = strip(rest, a, b) {
            return Some((id, Some((k, t.trim().trim_matches('"').to_string()))));
        }
    }
    if let Some(t) = strip(rest, ">", "]") {
        return Some((id, Some((ShapeKind::Document, t.trim().to_string()))));
    }
    Some((id, None))
}

type Edge = (bool, bool, String);

/// Divide una línea en nodos y flechas: (textos de nodo, [(punteada, con punta, etiqueta)]).
fn split_edges(line: &str) -> (Vec<String>, Vec<Edge>) {
    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    let mut cur = String::new();
    let cs: Vec<char> = line.chars().collect();
    let mut i = 0;
    let mut depth = 0i32;
    while i < cs.len() {
        let c = cs[i];
        if matches!(c, '[' | '(' | '{') {
            depth += 1;
        } else if matches!(c, ']' | ')' | '}') {
            depth -= 1;
        }
        let two: String = cs[i..].iter().take(2).collect();
        let is_arrow = depth <= 0 && matches!(two.as_str(), "--" | "==" | "-.");
        if is_arrow {
            let mut j = i;
            while j < cs.len() && matches!(cs[j], '-' | '=' | '.' | '>') {
                j += 1;
            }
            let op: String = cs[i..j].iter().collect();
            let mut label = String::new();
            let mut k = j;
            while k < cs.len() && cs[k] == ' ' {
                k += 1;
            }
            if k < cs.len()
                && cs[k] == '|'
                && let Some(end) = cs[k + 1..].iter().position(|c| *c == '|')
            {
                label = cs[k + 1..k + 1 + end]
                    .iter()
                    .collect::<String>()
                    .trim()
                    .to_string();
                j = k + end + 2;
            }
            nodes.push(std::mem::take(&mut cur));
            edges.push((op.contains('.'), op.ends_with('>'), label));
            i = j;
            continue;
        }
        cur.push(c);
        i += 1;
    }
    nodes.push(cur);
    (nodes, edges)
}

impl Board {
    /// Crea nodos y conectores a partir de texto Mermaid (`flowchart`/`graph`) o DOT simple
    /// (`digraph { a -> b }`) y los coloca según la dirección. Devuelve los ids creados.
    pub fn import_text(&mut self, text: &str, at: [f32; 2]) -> Vec<Id> {
        let mut dir = Layout::Tree;
        let mut order: Vec<String> = Vec::new();
        let mut shapes: HashMap<String, (ShapeKind, String)> = HashMap::new();
        let mut links: Vec<(String, String, Edge)> = Vec::new();
        for raw in text.lines() {
            let line = raw.trim().trim_end_matches(';').trim();
            let low = line.to_lowercase();
            if line.is_empty() || line.starts_with("%%") || line.starts_with("//") {
                continue;
            }
            if low.starts_with("flowchart") || low.starts_with("graph") {
                let d = low.split_whitespace().nth(1).unwrap_or("td");
                dir = if d == "lr" || d == "rl" {
                    Layout::Flow
                } else {
                    Layout::Tree
                };
                continue;
            }
            if low.starts_with("digraph") || line == "{" || line == "}" || low == "end" {
                continue;
            }
            if low.starts_with("rankdir") {
                dir = if low.contains("lr") {
                    Layout::Flow
                } else {
                    Layout::Tree
                };
                continue;
            }
            if ["subgraph", "style ", "classdef", "class ", "linkstyle"]
                .iter()
                .any(|p| low.starts_with(p))
            {
                continue;
            }
            // DOT: `a [label="X"]` y `a -> b` (se normaliza a la sintaxis Mermaid).
            let norm = line.replace("->", "-->");
            if norm.contains("[label=") && !norm.contains("--") {
                if let Some((id, rest)) = norm.split_once('[') {
                    let label = rest
                        .trim_start_matches("label=")
                        .trim_end_matches(']')
                        .trim_matches('"');
                    let id = id.trim().to_string();
                    shapes.insert(id.clone(), (ShapeKind::RoundRect, label.to_string()));
                    if !order.contains(&id) {
                        order.push(id);
                    }
                }
                continue;
            }
            if !norm.contains("--") && !norm.contains("==") && !norm.contains("-.") {
                if let Some((id, sh)) = parse_node(&norm) {
                    if let Some(sh) = sh {
                        shapes.insert(id.clone(), sh);
                    }
                    if !order.contains(&id) {
                        order.push(id);
                    }
                }
                continue;
            }
            let (toks, edges) = split_edges(&norm);
            let mut ids = Vec::new();
            for t in &toks {
                let Some((id, sh)) = parse_node(t) else { break };
                if let Some(sh) = sh {
                    shapes.insert(id.clone(), sh);
                }
                if !order.contains(&id) {
                    order.push(id.clone());
                }
                ids.push(id);
            }
            if ids.len() == toks.len() {
                for (k, e) in edges.into_iter().enumerate() {
                    links.push((ids[k].clone(), ids[k + 1].clone(), e));
                }
            }
        }
        let mut made: HashMap<String, Id> = HashMap::new();
        let mut nodes = Vec::new();
        let mut out = Vec::new();
        for key in &order {
            let (shape, label) = shapes
                .get(key)
                .cloned()
                .unwrap_or((ShapeKind::RoundRect, key.clone()));
            let (w, h) = node_size(&label, shape);
            let e = Element::new(
                at[0],
                at[1],
                w,
                h,
                Elem::Shape {
                    shape,
                    fill: FILL,
                    stroke: STROKE,
                    text: label,
                    color: INK,
                },
            );
            made.insert(key.clone(), e.id);
            nodes.push(e.id);
            out.push(e.id);
            self.elements.push(e);
        }
        for (a, b, (dashed, arrow, label)) in links {
            let (Some(fa), Some(tb)) = (made.get(&a), made.get(&b)) else {
                continue;
            };
            let mut c = Element::new(
                0.0,
                0.0,
                0.0,
                0.0,
                Elem::Connector {
                    from: End {
                        elem: Some(*fa),
                        x: 0.0,
                        y: 0.0,
                    },
                    to: End {
                        elem: Some(*tb),
                        x: 0.0,
                        y: 0.0,
                    },
                    style: ConnStyle::Elbow,
                    color: STROKE,
                    width: 2.0,
                    arrow,
                },
            );
            c.dashed = dashed;
            c.label = label;
            out.push(c.id);
            self.elements.push(c);
        }
        self.auto_layout(&nodes, dir);
        out
    }

    /// Esquemas de ejemplo (texto Mermaid): flujo, organigrama, arquitectura y línea de tiempo.
    pub fn diagram_template(kind: usize) -> Board {
        let src = match kind {
            0 => {
                "flowchart TD\nA([Inicio]) --> B[Recibir datos]\nB --> C{¿Válidos?}\nC -->|Sí| D[Procesar]\nC -->|No| E[Mostrar error]\nD --> F([Fin])\nE --> B"
            }
            1 => {
                "flowchart TD\nA[Dirección] --> B[Producto]\nA --> C[Ingeniería]\nA --> D[Ventas]\nC --> E[Frontend]\nC --> F[Backend]\nD --> G[Cuentas]"
            }
            2 => {
                "flowchart LR\nA[Cliente] --> B[API]\nB --> C[Servicio]\nC --> D[(Base de datos)]\nC --> E{{Cola}}\nE --> F[Worker]"
            }
            _ => {
                "flowchart LR\nA([2024]) --> B[Idea]\nB --> C[Prototipo]\nC --> D[Beta]\nD --> E[Lanzamiento]"
            }
        };
        let mut b = Board::default();
        b.import_text(src, [0.0, 0.0]);
        b
    }
}

// ───────────────────────── Exportar a SVG ─────────────────────────

fn rgb(c: Rgba) -> String {
    format!("rgb({},{},{})", c[0], c[1], c[2])
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn svg_shape(kind: ShapeKind, x: f32, y: f32, w: f32, h: f32) -> String {
    let poly = |pts: &[(f32, f32)]| {
        let s: Vec<String> = pts
            .iter()
            .map(|p| format!("{:.1},{:.1}", p.0, p.1))
            .collect();
        format!("<polygon points=\"{}\"", s.join(" "))
    };
    match kind {
        ShapeKind::Rect => format!("<rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\""),
        ShapeKind::RoundRect => {
            format!("<rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" rx=\"12\"")
        }
        ShapeKind::Ellipse => format!(
            "<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\"",
            x + w / 2.0,
            y + h / 2.0,
            w / 2.0,
            h / 2.0
        ),
        ShapeKind::Diamond => poly(&[
            (x + w / 2.0, y),
            (x + w, y + h / 2.0),
            (x + w / 2.0, y + h),
            (x, y + h / 2.0),
        ]),
        ShapeKind::Triangle => poly(&[(x + w / 2.0, y), (x + w, y + h), (x, y + h)]),
        ShapeKind::Parallelogram => poly(&[
            (x + w * 0.18, y),
            (x + w, y),
            (x + w * 0.82, y + h),
            (x, y + h),
        ]),
        ShapeKind::Hexagon => poly(&[
            (x + w * 0.2, y),
            (x + w * 0.8, y),
            (x + w, y + h / 2.0),
            (x + w * 0.8, y + h),
            (x + w * 0.2, y + h),
            (x, y + h / 2.0),
        ]),
        ShapeKind::Cylinder => format!(
            "<path d=\"M{x},{} a{},{} 0 0 1 {w},0 v{} a{},{} 0 0 1 -{w},0 z M{x},{} a{},{} 0 0 0 {w},0\"",
            y + h * 0.12,
            w / 2.0,
            h * 0.12,
            h * 0.76,
            w / 2.0,
            h * 0.12,
            y + h * 0.12,
            w / 2.0,
            h * 0.12
        ),
        ShapeKind::Document => format!(
            "<path d=\"M{x},{y} h{w} v{} q-{},{} -{},0 t-{},0 z\"",
            h * 0.85,
            w / 4.0,
            h * 0.2,
            w / 2.0,
            w / 2.0
        ),
    }
}

#[allow(clippy::too_many_arguments)]
fn svg_text(
    s: &mut String,
    x: f32,
    y: f32,
    t: &str,
    size: f32,
    bold: bool,
    col: Rgba,
    anchor: &str,
) {
    let _ = writeln!(
        s,
        "<text x=\"{x:.1}\" y=\"{y:.1}\" font-size=\"{size}\" text-anchor=\"{anchor}\" dominant-baseline=\"middle\" fill=\"{}\"{}>{}</text>",
        rgb(col),
        if bold { " font-weight=\"bold\"" } else { "" },
        esc(t)
    );
}

impl Board {
    /// El tablero como SVG autocontenido (formas, texto, conectores con etiquetas y trazos).
    pub fn to_svg(&self) -> String {
        let Some(b) = self.content_bounds() else {
            return "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10\" height=\"10\"/>".into();
        };
        let pad = 24.0;
        let (ox, oy) = (b[0] - pad, b[1] - pad);
        let (w, h) = (b[2] - b[0] + 2.0 * pad, b[3] - b[1] + 2.0 * pad);
        let mut s = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w:.0}\" height=\"{h:.0}\" viewBox=\"{ox:.1} {oy:.1} {w:.1} {h:.1}\" font-family=\"sans-serif\">\n<defs><marker id=\"ah\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" markerWidth=\"7\" markerHeight=\"7\" orient=\"auto-start-reverse\"><path d=\"M0,0 L10,5 L0,10 z\" fill=\"context-stroke\"/></marker></defs>\n<rect x=\"{ox:.1}\" y=\"{oy:.1}\" width=\"{w:.1}\" height=\"{h:.1}\" fill=\"white\"/>\n"
        );
        for e in &self.elements {
            match &e.kind {
                Elem::Frame { title } => {
                    let _ = writeln!(
                        s,
                        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"none\" stroke=\"#aaa\" stroke-dasharray=\"6 4\" rx=\"6\"/>",
                        e.x, e.y, e.w, e.h
                    );
                    svg_text(
                        &mut s,
                        e.x + 8.0,
                        e.y - 10.0,
                        title,
                        13.0,
                        true,
                        [110, 110, 110, 255],
                        "start",
                    );
                }
                Elem::Shape {
                    shape,
                    fill,
                    stroke,
                    text: t,
                    color,
                } => {
                    let _ = writeln!(
                        s,
                        "{} fill=\"{}\" stroke=\"{}\" stroke-width=\"2\"/>",
                        svg_shape(*shape, e.x, e.y, e.w, e.h),
                        rgb(*fill),
                        rgb(*stroke)
                    );
                    let size = if e.font > 0.0 { e.font } else { 15.0 };
                    let lines: Vec<&str> = t.lines().collect();
                    let top = e.y + e.h / 2.0 - (lines.len() as f32 - 1.0) * size * 0.6;
                    for (i, l) in lines.iter().enumerate() {
                        svg_text(
                            &mut s,
                            e.x + e.w / 2.0,
                            top + i as f32 * size * 1.2,
                            l,
                            size,
                            e.bold,
                            *color,
                            "middle",
                        );
                    }
                }
                Elem::Text { text: t, color } => {
                    for (i, l) in t.lines().enumerate() {
                        svg_text(
                            &mut s,
                            e.x,
                            e.y + 12.0 + i as f32 * 20.0,
                            l,
                            15.0,
                            false,
                            *color,
                            "start",
                        );
                    }
                }
                Elem::Stroke {
                    points,
                    color,
                    width,
                    marker,
                } => {
                    let d: Vec<String> = points
                        .iter()
                        .enumerate()
                        .map(|(i, p)| {
                            format!(
                                "{}{:.1},{:.1}",
                                if i == 0 { "M" } else { "L" },
                                e.x + p[0],
                                e.y + p[1]
                            )
                        })
                        .collect();
                    let _ = writeln!(
                        s,
                        "<path d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"{}/>",
                        d.join(" "),
                        rgb(*color),
                        width,
                        if *marker { " opacity=\"0.4\"" } else { "" }
                    );
                }
                Elem::Connector {
                    from,
                    to,
                    style,
                    color,
                    width,
                    arrow,
                } => {
                    let (a, b) = self.connector_ends(from, to, *style);
                    let m = (a[0] + b[0]) / 2.0;
                    let d = match style {
                        ConnStyle::Straight => {
                            format!("M{:.1},{:.1} L{:.1},{:.1}", a[0], a[1], b[0], b[1])
                        }
                        ConnStyle::Elbow => format!(
                            "M{:.1},{:.1} L{m:.1},{:.1} L{m:.1},{:.1} L{:.1},{:.1}",
                            a[0], a[1], a[1], b[1], b[0], b[1]
                        ),
                        ConnStyle::Curve => format!(
                            "M{:.1},{:.1} C{m:.1},{:.1} {m:.1},{:.1} {:.1},{:.1}",
                            a[0], a[1], a[1], b[1], b[0], b[1]
                        ),
                    };
                    let _ = writeln!(
                        s,
                        "<path d=\"{d}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{width}\"{}{}{}/>",
                        rgb(*color),
                        if e.dashed {
                            " stroke-dasharray=\"7 5\""
                        } else {
                            ""
                        },
                        if *arrow {
                            " marker-end=\"url(#ah)\""
                        } else {
                            ""
                        },
                        if e.tail {
                            " marker-start=\"url(#ah)\""
                        } else {
                            ""
                        }
                    );
                    if !e.label.is_empty() {
                        let (mx, my) = (m, (a[1] + b[1]) / 2.0);
                        let n = e.label.chars().count() as f32;
                        let _ = writeln!(
                            s,
                            "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"18\" fill=\"white\" rx=\"4\"/>",
                            mx - n * 3.8 - 4.0,
                            my - 9.0,
                            n * 7.6 + 8.0
                        );
                        svg_text(
                            &mut s,
                            mx,
                            my,
                            &e.label,
                            13.0,
                            false,
                            [60, 60, 60, 255],
                            "middle",
                        );
                    }
                }
                Elem::Link { .. } | Elem::Sticker { .. } | Elem::Image { .. } => {
                    let _ = writeln!(
                        s,
                        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"#f1f1f4\" stroke=\"#ccc\" rx=\"6\"/>",
                        e.x, e.y, e.w, e.h
                    );
                }
            }
        }
        s.push_str("</svg>\n");
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boxes(n: usize) -> (Board, Vec<Id>) {
        let mut b = Board::default();
        let mut ids = Vec::new();
        for k in 0..n {
            let e = Element::new(
                k as f32 * 37.0,
                k as f32 * 21.0,
                100.0,
                50.0,
                Elem::Shape {
                    shape: ShapeKind::Rect,
                    fill: FILL,
                    stroke: STROKE,
                    text: format!("n{k}"),
                    color: INK,
                },
            );
            ids.push(e.id);
            b.elements.push(e);
        }
        (b, ids)
    }

    #[test]
    fn align_and_distribute() {
        let (mut b, ids) = boxes(4);
        b.align(&ids, Align::Left);
        assert!(ids.iter().all(|i| b.get(*i).unwrap().x == 0.0));
        b.align(&ids, Align::CenterV);
        let y0 = b.get(ids[0]).unwrap().y;
        assert!(ids.iter().all(|i| (b.get(*i).unwrap().y - y0).abs() < 0.01));
        let (mut b, ids) = boxes(4);
        b.get_mut(ids[3]).unwrap().x = 600.0;
        b.distribute(&ids, Axis::Horizontal);
        let xs: Vec<f32> = ids.iter().map(|i| b.get(*i).unwrap().x).collect();
        let gaps: Vec<f32> = xs.windows(2).map(|w| w[1] - w[0]).collect();
        assert!(gaps.iter().all(|g| (g - gaps[0]).abs() < 0.01), "{gaps:?}");
    }

    #[test]
    fn groups_and_locks() {
        let (mut b, ids) = boxes(3);
        let g = b.group(&ids[..2]).unwrap();
        assert_eq!(b.get(ids[1]).unwrap().group, Some(g));
        b.move_by(&ids[..1], 10.0, 0.0);
        assert_eq!(b.get(ids[1]).unwrap().x, 47.0, "el grupo se mueve junto");
        assert_eq!(b.get(ids[2]).unwrap().x, 74.0);
        assert!(b.toggle_lock(&ids[2..]));
        b.move_by(&ids[2..], 99.0, 0.0);
        b.remove(&ids[2..]);
        assert_eq!(
            b.get(ids[2]).unwrap().x,
            74.0,
            "bloqueado: ni se mueve ni se borra"
        );
        let copies = b.duplicate(&ids[..2], 5.0, 5.0);
        assert_ne!(b.get(copies[0]).unwrap().group, Some(g));
        assert_eq!(
            b.get(copies[0]).unwrap().group,
            b.get(copies[1]).unwrap().group
        );
        b.ungroup(&ids[..1]);
        assert!(b.get(ids[1]).unwrap().group.is_none());
    }

    #[test]
    fn mermaid_import_and_layout() {
        let mut b = Board::default();
        let made = b.import_text(
            "flowchart TD\nA([Inicio]) --> B{¿Ok?}\nB -->|Sí| C[Hecho]\nB -.->|No| D[(BD)]\nD --> A",
            [100.0, 100.0],
        );
        let nodes = b.elements.iter().filter(|e| !e.is_connector()).count();
        let conns = b.elements.iter().filter(|e| e.is_connector()).count();
        assert_eq!((nodes, conns), (4, 4), "{made:?}");
        let shape_of = |t: &str| {
            b.elements.iter().find_map(|e| match &e.kind {
                Elem::Shape { shape, text, .. } if text == t => Some((*shape, e.y)),
                _ => None,
            })
        };
        assert_eq!(shape_of("¿Ok?").unwrap().0, ShapeKind::Diamond);
        assert_eq!(shape_of("BD").unwrap().0, ShapeKind::Cylinder);
        assert!(shape_of("Inicio").unwrap().1 < shape_of("¿Ok?").unwrap().1);
        assert!(b.elements.iter().any(|e| e.dashed && e.label == "No"));
        assert!(b.elements.iter().any(|e| e.label == "Sí"));
        let rects: Vec<[f32; 4]> = b
            .elements
            .iter()
            .filter(|e| !e.is_connector())
            .map(|e| e.rect())
            .collect();
        for (i, p) in rects.iter().enumerate() {
            for q in &rects[i + 1..] {
                assert!(
                    p[2] <= q[0] || q[2] <= p[0] || p[3] <= q[1] || q[3] <= p[1],
                    "solape {p:?} {q:?}"
                );
            }
        }
        let mut f = Board::default();
        f.import_text(
            "digraph G {\n rankdir=LR;\n a -> b;\n b -> c;\n}",
            [0.0, 0.0],
        );
        let x = |t: &str| {
            f.elements
                .iter()
                .find(|e| matches!(&e.kind, Elem::Shape { text, .. } if text == t))
                .unwrap()
                .x
        };
        assert!(x("a") < x("b") && x("b") < x("c"));
    }

    #[test]
    fn templates_and_svg() {
        for k in 0..4 {
            let b = Board::diagram_template(k);
            assert!(b.elements.len() >= 8, "plantilla {k}");
            let svg = b.to_svg();
            assert!(svg.starts_with("<svg") && svg.trim_end().ends_with("</svg>"));
            assert!(svg.contains("<text"));
        }
        let (mut b, ids) = boxes(5);
        b.auto_layout(&ids, Layout::Grid);
        let mut pos: Vec<(i32, i32)> = ids
            .iter()
            .map(|i| (b.get(*i).unwrap().x as i32, b.get(*i).unwrap().y as i32))
            .collect();
        pos.sort();
        pos.dedup();
        assert_eq!(pos.len(), 5);
    }
}
