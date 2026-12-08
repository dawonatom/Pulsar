//! Grafo de relaciones (experimental), al estilo del Graph view de Obsidian: nodos
//! circulares (páginas, bases de datos y filas) colocados por una simulación de fuerzas
//! (centro, repulsión y enlaces), con zoom, desplazamiento, nodos arrastrables, vecinos
//! resaltados al pasar el ratón y apertura con un clic.

use crate::i18n::tr;
use crate::icons;
use crate::theme::{self, pal};
use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontFamily, FontId, Rect, RichText, Sense, Shape, Stroke,
    StrokeKind, Ui, Vec2, pos2, vec2,
};
use pulsar_core::Workspace;
use pulsar_core::graph::{self, Graph, GraphCfg, NodeRef};
use std::collections::{HashMap, HashSet};

/// Color de acento al resaltar (el violeta de Obsidian).
const ACCENT: Color32 = Color32::from_rgb(0x8B, 0x6C, 0xEF);
const DB: Color32 = Color32::from_rgb(0xE8, 0xA2, 0x3A);
const ROW: Color32 = Color32::from_rgb(0x3F, 0xB6, 0xA8);

#[derive(Default)]
pub struct GraphUi {
    pos: HashMap<NodeRef, Vec2>,
    vel: HashMap<NodeRef, Vec2>,
    alpha: f32,
    /// Desplazamiento de la vista (px) y zoom.
    pan: Vec2,
    zoom: f32,
    drag: Option<NodeRef>,
    /// Nodo bajo el puntero al pulsar (para distinguir clic de arrastre).
    pressed: Option<NodeRef>,
    panning: bool,
    panel: bool,
    /// Firma del grafo anterior: si cambia, la simulación se recalienta.
    sig: (usize, usize),
    cfg_prev: Option<GraphCfg>,
}

fn node_color(k: NodeRef, p: &theme::Pal) -> Color32 {
    match k {
        NodeRef::Note(_) => p.muted,
        NodeRef::Db(_) => DB,
        NodeRef::Row(..) => ROW,
    }
}

impl GraphUi {
    /// Un paso de la simulación (como d3-force: velocidad con rozamiento y `alpha`
    /// que se enfría poco a poco).
    fn tick(&mut self, g: &Graph, cfg: &GraphCfg) {
        let n = g.nodes.len();
        if n == 0 {
            return;
        }
        let keys: Vec<NodeRef> = g.nodes.iter().map(|x| x.key).collect();
        let pos: Vec<Vec2> = keys.iter().map(|k| self.pos[k]).collect();
        let mut force = vec![Vec2::ZERO; n];
        let a = self.alpha;
        // Repulsión entre todos (n² basta para espacios de trabajo personales).
        let repel = 60.0 + cfg.repel * 900.0;
        for i in 0..n {
            for j in (i + 1)..n {
                let mut d = pos[i] - pos[j];
                let mut l2 = d.length_sq();
                if l2 < 0.01 {
                    d = vec2(
                        ((i * 7 + j) % 5) as f32 - 2.0,
                        ((i * 3 + j) % 5) as f32 - 2.0,
                    ) * 0.1;
                    l2 = d.length_sq().max(0.01);
                }
                if l2 > 640_000.0 {
                    continue;
                }
                let f = d * (repel / l2);
                force[i] += f;
                force[j] -= f;
            }
        }
        // Enlaces: muelles hacia una distancia de reposo.
        let deg = g.degree();
        let rest = 30.0 + cfg.distance * 220.0;
        let k = 0.02 + cfg.link * 0.5;
        for &(i, j) in &g.edges {
            let d = pos[j] - pos[i];
            let l = d.length().max(0.01);
            // Como en d3: los nodos con muchos enlaces se mueven menos.
            let bias = deg[i] as f32 / (deg[i] + deg[j]).max(1) as f32;
            let f = d * ((l - rest) / l * k);
            force[i] += f * (1.0 - bias);
            force[j] -= f * bias;
        }
        // Centro: atrae suavemente hacia el origen.
        let c = 0.005 + cfg.center * 0.08;
        for i in 0..n {
            force[i] -= pos[i] * c;
        }
        for (i, key) in keys.iter().enumerate() {
            if Some(*key) == self.drag {
                self.vel.insert(*key, Vec2::ZERO);
                continue;
            }
            let v = self.vel.entry(*key).or_default();
            *v = (*v + force[i] * a) * 0.6;
            let step = v.length();
            if step > 40.0 {
                *v *= 40.0 / step;
            }
            *self.pos.get_mut(key).unwrap() += *v;
        }
        self.alpha += (0.0 - self.alpha) * 0.0228;
    }

    fn reheat(&mut self, a: f32) {
        self.alpha = self.alpha.max(a);
    }

    /// Coloca los nodos nuevos: junto a un vecino ya colocado o en espiral.
    fn place(&mut self, g: &Graph) {
        let mut idx = self.pos.len();
        for (i, node) in g.nodes.iter().enumerate() {
            if self.pos.contains_key(&node.key) {
                continue;
            }
            let neighbor = g
                .edges
                .iter()
                .filter_map(|&(a, b)| {
                    if a == i {
                        Some(b)
                    } else if b == i {
                        Some(a)
                    } else {
                        None
                    }
                })
                .find_map(|j| self.pos.get(&g.nodes[j].key).copied());
            let t = idx as f32;
            let p = match neighbor {
                Some(q) => q + vec2((t * 2.4).cos(), (t * 2.4).sin()) * 30.0,
                None => vec2((t * 2.399).cos(), (t * 2.399).sin()) * (12.0 * t.sqrt() + 10.0),
            };
            self.pos.insert(node.key, p);
            idx += 1;
        }
    }
}

pub enum Out {
    None,
    Open(NodeRef),
}

fn slider(ui: &mut Ui, label: &str, v: &mut f32) -> bool {
    let p = pal();
    ui.label(RichText::new(label).size(12.0).color(p.muted));
    let r = ui.add(egui::Slider::new(v, 0.0..=1.0).show_value(false));
    r.changed()
}

fn toggle(ui: &mut Ui, label: &str, v: &mut bool) -> bool {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(12.5));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.checkbox(v, "").changed()
        })
        .inner
    })
    .inner
}

fn section(ui: &mut Ui, title: &str) {
    ui.add_space(8.0);
    ui.label(RichText::new(title).size(12.5).family(theme::semibold()));
    ui.add_space(2.0);
}

/// Dibuja el grafo en todo el espacio disponible. `changed`: los ajustes cambiaron.
pub fn show(
    ui: &mut Ui,
    ws: &Workspace,
    cfg: &mut GraphCfg,
    st: &mut GraphUi,
    changed: &mut bool,
) -> Out {
    let p = pal();
    let ctx = ui.ctx().clone();
    let mut out = Out::None;
    if st.zoom == 0.0 {
        st.zoom = 1.0;
        st.panel = std::env::var("PULSAR_GRAPH_PANEL").is_ok();
    }
    let g = graph::build(ws, cfg);
    let first = st.pos.is_empty();
    st.place(&g);
    let sig = (g.nodes.len(), g.edges.len());
    if sig != st.sig || st.cfg_prev.as_ref() != Some(cfg) {
        st.sig = sig;
        st.cfg_prev = Some(cfg.clone());
        st.reheat(0.4);
    }
    if first {
        // Primer cálculo: se asienta antes de mostrarse.
        st.alpha = 1.0;
        for _ in 0..240 {
            st.tick(&g, cfg);
        }
    }
    if st.alpha > 0.004 {
        st.tick(&g, cfg);
        ctx.request_repaint();
    }

    let canvas = ui.available_rect_before_wrap();
    if first {
        fit(st, &g, canvas);
    }
    let resp = ui.interact(
        canvas,
        egui::Id::new("graph-canvas"),
        Sense::click_and_drag(),
    );
    let painter = ui.painter().with_clip_rect(canvas);
    painter.rect_filled(canvas, 0.0, p.bg);
    let center = canvas.center() + st.pan;
    let z = st.zoom;
    let to_s = |v: Vec2| center + v * z;
    let deg = g.degree();
    let radius = |i: usize| {
        (cfg.node_size * (3.5 + 2.2 * (deg[i] as f32).sqrt())) * z.sqrt().clamp(0.6, 2.0)
    };

    // --- puntero ---
    let pointer = ui
        .input(|i| i.pointer.hover_pos())
        .filter(|q| canvas.contains(*q));
    let hover = pointer
        .filter(|_| resp.hovered() || st.drag.is_some())
        .and_then(|q| {
            g.nodes
                .iter()
                .enumerate()
                .map(|(i, n)| (i, (to_s(st.pos[&n.key]) - q).length() - radius(i)))
                .filter(|(_, d)| *d <= 4.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(i, _)| i)
        });
    let hover = st
        .drag
        .and_then(|k| g.nodes.iter().position(|n| n.key == k))
        .or(hover);

    // Zoom con la rueda, alrededor del puntero.
    if resp.hovered()
        && let Some(q) = pointer
    {
        let (scroll, zd) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
        let factor = if zd != 1.0 {
            zd
        } else {
            (scroll * 0.0018).exp()
        };
        if factor != 1.0 {
            let world = (q - center) / z;
            st.zoom = (st.zoom * factor).clamp(0.08, 6.0);
            let new_center = q - world * st.zoom;
            st.pan += new_center - center;
        }
    }
    if resp.drag_started() {
        st.pressed = hover.map(|i| g.nodes[i].key);
        st.drag = st.pressed;
        st.panning = st.drag.is_none();
    }
    if resp.dragged() {
        if let Some(k) = st.drag {
            if let Some(q) = pointer {
                st.pos.insert(k, (q - center) / z);
            }
            st.reheat(0.25);
        } else if st.panning {
            st.pan += resp.drag_delta();
        }
    }
    if resp.drag_stopped() {
        st.drag = None;
        st.panning = false;
    }
    if resp.clicked()
        && let Some(i) = hover
    {
        out = Out::Open(g.nodes[i].key);
    }
    if resp.double_clicked() && hover.is_none() {
        fit(st, &g, canvas);
    }
    if hover.is_some() {
        ctx.set_cursor_icon(if st.drag.is_some() {
            CursorIcon::Grabbing
        } else {
            CursorIcon::PointingHand
        });
    } else if st.panning {
        ctx.set_cursor_icon(CursorIcon::Grabbing);
    }

    // --- dibujo ---
    let neighbors: HashSet<usize> = hover
        .map(|h| {
            g.edges
                .iter()
                .filter_map(|&(a, b)| {
                    if a == h {
                        Some(b)
                    } else if b == h {
                        Some(a)
                    } else {
                        None
                    }
                })
                .chain([h])
                .collect()
        })
        .unwrap_or_default();
    let focus = hover.is_some();
    let t = theme::hover_t(ui, egui::Id::new("graph-focus"), focus);
    let lw = (cfg.line_width * z.sqrt()).clamp(0.4, 4.0);
    for &(a, b) in &g.edges {
        let (pa, pb) = (to_s(st.pos[&g.nodes[a].key]), to_s(st.pos[&g.nodes[b].key]));
        let lit = hover.is_some_and(|h| a == h || b == h);
        let c = if lit {
            ACCENT
        } else {
            p.faint.gamma_multiply(0.55 * (1.0 - 0.7 * t))
        };
        painter.line_segment([pa, pb], Stroke::new(if lit { lw * 1.6 } else { lw }, c));
        if cfg.arrows {
            let d = (pb - pa).normalized();
            let tip = pb - d * (radius(b) + 1.5);
            let n = vec2(-d.y, d.x);
            let s = 4.0 + lw * 2.0;
            painter.add(Shape::convex_polygon(
                vec![tip, tip - d * s + n * s * 0.5, tip - d * s - n * s * 0.5],
                c,
                Stroke::NONE,
            ));
        }
    }
    let thr = 0.25 + cfg.text_fade * 1.6;
    let label_a = ((z - thr) / 0.3 + 1.0).clamp(0.0, 1.0);
    for (i, node) in g.nodes.iter().enumerate() {
        let c = to_s(st.pos[&node.key]);
        let r = radius(i);
        if !canvas.expand(r + 80.0).contains(c) {
            continue;
        }
        let near = neighbors.contains(&i);
        let base = node_color(node.key, &p);
        let col = if Some(i) == hover {
            ACCENT
        } else if near {
            base.lerp_to_gamma(ACCENT, 0.35)
        } else {
            base.gamma_multiply(1.0 - 0.75 * t)
        };
        painter.circle_filled(c, r, col);
        let la = if near { 1.0 } else { label_a * (1.0 - 0.8 * t) };
        if la > 0.02 {
            let size = (12.0 * z.sqrt()).clamp(9.0, 18.0);
            let title = if node.title.chars().count() > 40 {
                format!("{}…", node.title.chars().take(38).collect::<String>())
            } else {
                node.title.clone()
            };
            painter.text(
                c + vec2(0.0, r + 4.0),
                Align2::CENTER_TOP,
                title,
                FontId::new(
                    size,
                    if Some(i) == hover {
                        theme::semibold()
                    } else {
                        FontFamily::Proportional
                    },
                ),
                p.text.gamma_multiply(la),
            );
        }
    }
    if g.nodes.is_empty() {
        painter.text(
            canvas.center(),
            Align2::CENTER_CENTER,
            tr("graph_view.nothing_to_show_with_these"),
            FontId::new(14.0, FontFamily::Proportional),
            p.muted,
        );
    }

    // --- cabecera y leyenda ---
    let title_at = canvas.left_top() + vec2(24.0, 18.0);
    icons::paint(
        ui,
        icons::graph(),
        Rect::from_min_size(title_at, Vec2::splat(20.0)),
        p.text,
    );
    painter.text(
        title_at + vec2(30.0, 10.0),
        Align2::LEFT_CENTER,
        tr("graph_view.graph"),
        FontId::new(20.0, theme::bold()),
        p.text,
    );
    let (mut notes, mut dbs, mut rows) = (0, 0, 0);
    for n in &g.nodes {
        match n.key {
            NodeRef::Note(_) => notes += 1,
            NodeRef::Db(_) => dbs += 1,
            NodeRef::Row(..) => rows += 1,
        }
    }
    let mut x = canvas.left() + 24.0;
    let y = canvas.bottom() - 24.0;
    for (c, label, show) in [
        (p.muted, crate::i18n::tr_n("graph.pages", notes), true),
        (DB, crate::i18n::tr_n("graph.databases", dbs), cfg.databases),
        (ROW, crate::i18n::tr_n("count.rows", rows), cfg.rows),
    ] {
        if !show {
            continue;
        }
        painter.circle_filled(pos2(x + 5.0, y), 5.0, c);
        let g = painter.layout_no_wrap(label, FontId::new(12.5, FontFamily::Proportional), p.muted);
        let w = g.size().x;
        painter.galley(pos2(x + 15.0, y - g.size().y / 2.0), g, p.muted);
        x += w + 34.0;
    }
    painter.text(
        pos2(canvas.right() - 24.0, y),
        Align2::RIGHT_CENTER,
        crate::i18n::tr_n("graph.links_hint", g.edges.len()),
        FontId::new(11.5, FontFamily::Proportional),
        p.faint,
    );

    // --- panel de ajustes (como el de Obsidian, arriba a la derecha) ---
    let gear = Rect::from_min_size(
        pos2(canvas.right() - 48.0, canvas.top() + 14.0),
        Vec2::splat(32.0),
    );
    let gr = ui
        .interact(gear, egui::Id::new("graph-gear"), Sense::click())
        .on_hover_text(tr("graph_view.graph_settings"));
    painter.rect(
        gear,
        8.0,
        if gr.hovered() || st.panel {
            p.hover
        } else {
            p.bg
        },
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
    icons::paint(
        ui,
        icons::sliders(),
        Rect::from_center_size(gear.center(), Vec2::splat(16.0)),
        p.text,
    );
    if gr.clicked() {
        st.panel = !st.panel;
    }
    if st.panel {
        let area = egui::Area::new(egui::Id::new("graph-panel"))
            .order(egui::Order::Middle)
            .fixed_pos(pos2(canvas.right() - 276.0, canvas.top() + 54.0))
            .show(&ctx, |ui| {
                egui::Frame::new()
                    .fill(p.sidebar)
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(10)
                    .inner_margin(12)
                    .shadow(egui::Shadow {
                        offset: [0, 6],
                        blur: 18,
                        spread: 0,
                        color: Color32::from_black_alpha(40),
                    })
                    .show(ui, |ui| {
                        ui.set_width(228.0);
                        ui.spacing_mut().slider_width = 220.0;
                        let mut c = false;
                        section(ui, tr("graph_view.filters"));
                        c |= ui
                            .add(
                                egui::TextEdit::singleline(&mut cfg.search)
                                    .hint_text(tr("graph_view.search_nodes"))
                                    .desired_width(f32::INFINITY),
                            )
                            .changed();
                        c |= toggle(ui, tr("graph_view.database_rows"), &mut cfg.rows);
                        c |= toggle(ui, tr("graph_view.databases"), &mut cfg.databases);
                        c |= toggle(ui, tr("graph_view.sub_pages"), &mut cfg.hierarchy);
                        c |= toggle(ui, tr("graph_view.orphans"), &mut cfg.orphans);
                        section(ui, tr("graph_view.appearance"));
                        c |= toggle(ui, tr("graph_view.arrows"), &mut cfg.arrows);
                        c |= slider(ui, tr("graph_view.text_threshold"), &mut cfg.text_fade);
                        let mut ns = (cfg.node_size - 0.4) / 1.6;
                        if slider(ui, tr("graph_view.node_size"), &mut ns) {
                            cfg.node_size = 0.4 + ns * 1.6;
                            c = true;
                        }
                        let mut lw = (cfg.line_width - 0.3) / 2.7;
                        if slider(ui, tr("graph_view.link_thickness"), &mut lw) {
                            cfg.line_width = 0.3 + lw * 2.7;
                            c = true;
                        }
                        section(ui, tr("graph_view.forces"));
                        c |= slider(ui, tr("graph_view.center_force"), &mut cfg.center);
                        c |= slider(ui, tr("graph_view.repel_force"), &mut cfg.repel);
                        c |= slider(ui, tr("graph_view.link_force"), &mut cfg.link);
                        c |= slider(ui, tr("graph_view.link_distance"), &mut cfg.distance);
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if theme::outline_button(
                                ui,
                                Some(icons::shuffle()),
                                tr("graph_view.shuffle"),
                            )
                            .clicked()
                            {
                                st.pos.clear();
                                st.vel.clear();
                            }
                            if theme::outline_button(
                                ui,
                                Some(icons::reset()),
                                tr("graph_view.default"),
                            )
                            .clicked()
                            {
                                *cfg = GraphCfg::default();
                                c = true;
                            }
                        });
                        if c {
                            *changed = true;
                        }
                    });
            });
        let _ = area;
    }
    out
}

fn fit(st: &mut GraphUi, g: &Graph, canvas: Rect) {
    if g.nodes.is_empty() {
        return;
    }
    let mut r = Rect::NOTHING;
    for n in &g.nodes {
        r.extend_with(st.pos[&n.key].to_pos2());
    }
    let r = r.expand(40.0);
    st.zoom = ((canvas.width() - 80.0) / r.width())
        .min((canvas.height() - 120.0) / r.height())
        .clamp(0.08, 3.0);
    st.pan = -r.center().to_vec2() * st.zoom;
}
