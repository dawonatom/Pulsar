use super::*;

pub(super) fn selection_rect(board: &Board, sel: &[Id], v: &View) -> Option<Rect> {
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

pub(super) fn paint_selection(
    ui: &Ui,
    painter: &egui::Painter,
    board: &Board,
    st: &Full,
    v: &View,
) {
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
pub(super) fn context_bar(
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
                    ui.menu_button(tr("board.arrange"), |ui| arrange_menu(ui, board, st, out));
                    if matches!(first.kind, Elem::Shape { .. } | Elem::Connector { .. }) {
                        ui.menu_button(tr("board.style"), |ui| style_menu(ui, board, st, out));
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
pub(super) fn edit_text(
    ui: &mut Ui,
    board: &mut Board,
    eid: Id,
    v: &View,
    st: &mut Full,
    out: &mut BlockOut,
) {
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
pub(super) fn stop_editing(st: &mut Full, board: &mut Board, out: &mut BlockOut) {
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
pub(super) fn apply_style(ui: &Ui, board: &mut Board, st: &mut Full, k: usize, out: &mut BlockOut) {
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
pub(super) fn toolbar(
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
                                Tool::Diagram if st.panel != Panel::Diagram => Panel::Diagram,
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
                    tool(ui, Tool::Diagram, icons::diagram(), tr("board.diagram"));
                    if tb_button(ui, icons::image(), false, tr("board.image"), 40.0).clicked() {
                        add_image(board, st, v.w(canvas.center()), out);
                    }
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
                (
                    ShapeKind::Parallelogram,
                    icons::parallelogram(),
                    tr("board.parallelogram"),
                ),
                (ShapeKind::Cylinder, icons::cylinder(), tr("board.cylinder")),
                (ShapeKind::Hexagon, icons::hexagon(), tr("board.hexagon")),
                (ShapeKind::Document, icons::document(), tr("board.document")),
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
        Panel::Diagram => diagram_panel(ui, board, st, canvas, top, v, out),
        _ => {}
    }
}

pub(super) fn paint_mm_preview(ui: &Ui, r: Rect, tpl: MindMap) {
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

pub(super) fn sticker_panel(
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
pub(super) fn link_panel(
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
