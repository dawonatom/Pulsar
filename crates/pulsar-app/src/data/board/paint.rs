use super::*;

/// Stickers de una categoría (nombres tal como se guardan en el elemento).
pub(super) fn stickers(cat: Cat, q: &str) -> Vec<String> {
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

pub(super) fn paint_sticker(ui: &Ui, painter: &egui::Painter, name: &str, rect: Rect) {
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
pub(super) fn sticker_aspect(name: &str) -> f32 {
    match name.strip_prefix("label:") {
        Some(rest) => {
            let t = rest.split_once(':').map(|x| x.1).unwrap_or(rest);
            (0.9 + t.chars().count() as f32 * 0.32).clamp(1.4, 4.2)
        }
        None => 1.0,
    }
}

// ---------------------------------------------------------------- transformación

/// Dibuja (si `paint`) una nota de texto y devuelve su altura en unidades del lienzo.
pub(super) fn text_note(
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

pub(super) fn sample_cubic(a: Pos2, c1: Pos2, c2: Pos2, b: Pos2, n: usize) -> Vec<Pos2> {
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
pub(super) fn conn_path(a: [f32; 2], b: [f32; 2], style: ConnStyle) -> Vec<Pos2> {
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

pub(super) fn shape_points(kind: ShapeKind, r: Rect) -> Option<Vec<Pos2>> {
    match kind {
        ShapeKind::Diamond => Some(vec![
            r.center_top(),
            r.right_center(),
            r.center_bottom(),
            r.left_center(),
        ]),
        ShapeKind::Triangle => Some(vec![r.center_top(), r.right_bottom(), r.left_bottom()]),
        ShapeKind::Parallelogram => {
            let k = r.width() * 0.18;
            Some(vec![
                pos2(r.left() + k, r.top()),
                r.right_top(),
                pos2(r.right() - k, r.bottom()),
                r.left_bottom(),
            ])
        }
        ShapeKind::Hexagon => {
            let k = r.width() * 0.2;
            Some(vec![
                pos2(r.left() + k, r.top()),
                pos2(r.right() - k, r.top()),
                r.right_center(),
                pos2(r.right() - k, r.bottom()),
                pos2(r.left() + k, r.bottom()),
                r.left_center(),
            ])
        }
        ShapeKind::Cylinder => {
            // Silueta convexa: arco superior hacia arriba y arco inferior hacia abajo.
            let ry = r.height() * 0.12;
            let (top, bot) = (r.top() + ry, r.bottom() - ry);
            let arc = |y: f32, sign: f32| {
                (0..=16).map(move |k| {
                    let a = k as f32 / 16.0 * std::f32::consts::PI;
                    pos2(
                        r.center().x + a.cos() * r.width() / 2.0,
                        y + sign * a.sin() * ry,
                    )
                })
            };
            // Arriba, de derecha a izquierda; abajo, de izquierda a derecha.
            let mut pts: Vec<Pos2> = arc(top, -1.0).collect();
            pts.extend(arc(bot, 1.0).collect::<Vec<_>>().into_iter().rev());
            Some(pts)
        }
        ShapeKind::Document => {
            // Rectángulo con el borde inferior ligeramente curvado (convexo).
            let bulge = r.height() * 0.1;
            let mut pts = vec![r.left_top(), r.right_top()];
            for k in 0..=12 {
                let t = k as f32 / 12.0;
                pts.push(pos2(
                    r.right() - t * r.width(),
                    r.bottom() - bulge + (t * std::f32::consts::PI).sin() * bulge,
                ));
            }
            Some(pts)
        }
        _ => None,
    }
}

pub(super) fn link_title(titles: &HashMap<Id, (String, String)>, t: Id) -> (String, String) {
    titles
        .get(&t)
        .cloned()
        .map(|(i, s)| (if i.is_empty() { "📄".into() } else { i }, s))
        .unwrap_or_else(|| ("📄".into(), tr("board.page_deleted").into()))
}

/// Dibuja el tablero. Devuelve la altura medida de cada nota de texto (para ajustarla).
pub(super) fn paint_board(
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
                        if *k == ShapeKind::Cylinder {
                            // Borde frontal de la tapa superior.
                            let ry = inner.height() * 0.12;
                            let rim: Vec<Pos2> = (0..=16)
                                .map(|i| {
                                    let a = i as f32 / 16.0 * std::f32::consts::PI;
                                    pos2(
                                        inner.center().x + a.cos() * inner.width() / 2.0,
                                        inner.top() + ry + a.sin() * ry,
                                    )
                                })
                                .collect();
                            painter.add(Shape::line(rim, st));
                        }
                    }
                }
                if !text.is_empty() && skip_text != Some(e.id) {
                    let fam = if e.bold {
                        theme::semibold()
                    } else {
                        theme::medium()
                    };
                    let fsz = if e.font > 0.0 { e.font } else { 18.0 };
                    let g = painter.layout(
                        text.clone(),
                        font(fsz * z, fam),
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
                let mut pts = pts;
                if e.tail && pts.len() >= 2 {
                    let tip = pts[0];
                    let next = pts
                        .iter()
                        .find(|q| q.distance(tip) > 1.0)
                        .copied()
                        .unwrap_or(tip);
                    let dir = (tip - next).normalized();
                    let n = vec2(-dir.y, dir.x);
                    let len = (9.0 + width * 2.0) * z;
                    let base = tip - dir * len;
                    pts[0] = base + dir * 0.5;
                    painter.add(Shape::convex_polygon(
                        vec![tip, base + n * len * 0.5, base - n * len * 0.5],
                        c,
                        Stroke::NONE,
                    ));
                }
                let line_of = |painter: &egui::Painter, pts: Vec<Pos2>| {
                    if e.dashed {
                        painter.extend(Shape::dashed_line(
                            &pts,
                            Stroke::new(w, c),
                            9.0 * z,
                            6.0 * z,
                        ));
                    } else {
                        painter.add(Shape::line(pts, Stroke::new(w, c)));
                    }
                };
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
                    line_of(painter, line);
                    painter.add(Shape::convex_polygon(
                        vec![tip, base + n * len * 0.5, base - n * len * 0.5],
                        c,
                        Stroke::NONE,
                    ));
                } else {
                    line_of(painter, pts.clone());
                }
                if !e.label.is_empty() && pts.len() >= 2 {
                    let mid = pts[pts.len() / 2];
                    let g = painter.layout_no_wrap(
                        e.label.clone(),
                        font(13.0 * z, theme::medium()),
                        p.text,
                    );
                    let pill = Rect::from_center_size(mid, g.size() + vec2(10.0, 4.0) * z);
                    painter.rect_filled(pill, 4.0 * z, p.bg);
                    painter.galley(pill.center() - g.size() / 2.0, g, p.text);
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
            Elem::Image { path } => {
                let uri = format!("file://{}", super::assets_dir().join(path).display());
                egui::Image::new(uri).corner_radius(4.0 * z).paint_at(ui, r);
            }
        }
        if e.locked && !e.is_connector() {
            let s = (14.0 * z).clamp(10.0, 18.0);
            let b = Rect::from_min_size(pos2(r.right() - s - 3.0, r.top() + 3.0), Vec2::splat(s));
            painter.rect_filled(b.expand(2.0), 4.0, p.card.gamma_multiply(0.9));
            crate::icons::paint(ui, crate::icons::lock(), b, p.muted);
        }
    }
    heights
}

pub(super) fn dot_grid(painter: &egui::Painter, area: Rect, v: &View) {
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

pub(super) fn dist_seg(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_sq().max(1e-6)).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

pub(super) fn dist_poly(p: Pos2, pts: &[Pos2]) -> f32 {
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
pub(super) fn hits(board: &Board, e: &Element, q: [f32; 2], tol: f32) -> bool {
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
pub(super) fn pick(board: &Board, q: [f32; 2], tol: f32) -> Option<Id> {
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
pub(super) fn pick_anchor(board: &Board, q: [f32; 2], skip: Id) -> Option<Id> {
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
