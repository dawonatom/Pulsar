use super::*;

pub(super) fn tb_button(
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

pub(super) fn swatch(ui: &mut Ui, c: Rgba, active: bool) -> egui::Response {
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

pub(super) fn width_dots(ui: &mut Ui, sel: &mut usize) -> bool {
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

pub(super) fn bar_frame(ui: &Ui) -> egui::Frame {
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

pub(super) fn vsep(ui: &mut Ui) {
    let p = pal();
    let (r, _) = ui.allocate_exact_size(vec2(9.0, 28.0), Sense::hover());
    ui.painter()
        .vline(r.center().x, r.y_range(), Stroke::new(1.0, p.border));
}

/// Texto de un elemento editable (forma, nota o título de frame).
pub(super) fn text_of(e: &mut Element) -> Option<&mut String> {
    match &mut e.kind {
        Elem::Shape { text, .. } | Elem::Text { text, .. } => Some(text),
        Elem::Frame { title } => Some(title),
        _ => None,
    }
}

pub(super) fn fullscreen(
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
                    let cs = Modifiers::COMMAND | Modifiers::SHIFT;
                    if ui.input_mut(|i| i.consume_key(cs, Key::G)) {
                        st.snapshot(board);
                        board.ungroup(&st.sel.clone());
                        out.changed = true;
                    } else if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::G)) {
                        st.snapshot(board);
                        board.group(&st.sel.clone());
                        st.sel = board.expand_groups(&st.sel);
                        out.changed = true;
                    }
                    if ui.input_mut(|i| i.consume_key(cs, Key::L)) && !st.sel.is_empty() {
                        st.snapshot(board);
                        board.toggle_lock(&st.sel.clone());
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
            for (vertical, pos) in &st.guides {
                let (a, b) = if *vertical {
                    (v.s([*pos, -1.0e5]), v.s([*pos, 1.0e5]))
                } else {
                    (v.s([-1.0e5, *pos]), v.s([1.0e5, *pos]))
                };
                painter.add(Shape::dashed_line(
                    &[a, b],
                    Stroke::new(1.0, Color32::from_rgb(0xE9, 0x4F, 0x8E)),
                    5.0,
                    4.0,
                ));
            }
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

pub(super) fn side_button(ui: &mut Ui, r: Rect, icon: ImageSource<'static>, tip: &str) -> bool {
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

pub(super) fn zoom_at(v: &mut View, q: Pos2, factor: f32) {
    let wq = v.w(q);
    v.zoom = (v.zoom * factor).clamp(0.1, 6.0);
    v.origin = q - vec2(wq[0], wq[1]) * v.zoom;
}

pub(super) fn zoom_controls(ui: &mut Ui, board: &Board, canvas: Rect, v: &mut View) {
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
pub(super) fn press(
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
        Tool::Select | Tool::Link | Tool::Sticker | Tool::MindMap | Tool::Diagram => {
            // Asas: extremos del conector o esquinas de la selección.
            if !locked
                && st.sel.len() == 1
                && let Some(e) = board.get(st.sel[0]).filter(|e| !e.locked).cloned()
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
                        st.sel = board.expand_groups(&[id]);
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

pub(super) fn darker(c: Rgba) -> Rgba {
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

pub(super) fn erase_at(board: &mut Board, q: [f32; 2], tol: f32, out: &mut BlockOut) {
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

pub(super) fn drag_update(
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
                // Se deshace el imán anterior, se aplica el cursor y se vuelve a imantar.
                board.move_by(&ids, dx - st.snap[0], dy - st.snap[1]);
                let thr = 6.0 / st.zoom.max(0.05);
                let (off, guides) = snap_offset(board, &ids, thr);
                board.move_by(&ids, off[0], off[1]);
                st.snap = off;
                st.guides = guides;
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

pub(super) fn release(
    st: &mut Full,
    board: &mut Board,
    prefs: &Prefs,
    q: [f32; 2],
    out: &mut BlockOut,
) {
    match std::mem::replace(&mut st.drag, Drag::None) {
        Drag::Move { moved, .. }
            if {
                st.snap = [0.0, 0.0];
                st.guides.clear();
                !moved
            } =>
        {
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

/// Imán: desplazamiento (≤ `thr`) que alinea los bordes o centros de la selección con los de
/// otros elementos, y las guías resultantes (vertical?, posición).
pub(super) fn snap_offset(board: &Board, ids: &[Id], thr: f32) -> ([f32; 2], Vec<(bool, f32)>) {
    let set = board.expand_groups(ids);
    let mine: Vec<[f32; 4]> = board
        .elements
        .iter()
        .filter(|e| set.contains(&e.id) && !e.is_connector())
        .map(|e| e.rect())
        .collect();
    if mine.is_empty() {
        return ([0.0, 0.0], vec![]);
    }
    let b = mine
        .iter()
        .fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |a, r| {
            [
                a[0].min(r[0]),
                a[1].min(r[1]),
                a[2].max(r[2]),
                a[3].max(r[3]),
            ]
        });
    let mx = [b[0], (b[0] + b[2]) / 2.0, b[2]];
    let my = [b[1], (b[1] + b[3]) / 2.0, b[3]];
    let mut bx: Option<(f32, f32)> = None;
    let mut by: Option<(f32, f32)> = None;
    for e in board
        .elements
        .iter()
        .filter(|e| !set.contains(&e.id) && !e.is_connector() && !e.is_frame())
        .filter(|e| !matches!(e.kind, Elem::Stroke { .. }))
    {
        let r = e.rect();
        for t in [r[0], (r[0] + r[2]) / 2.0, r[2]] {
            for m in mx {
                let d = t - m;
                if d.abs() <= thr && bx.is_none_or(|(bd, _)| d.abs() < bd.abs()) {
                    bx = Some((d, t));
                }
            }
        }
        for t in [r[1], (r[1] + r[3]) / 2.0, r[3]] {
            for m in my {
                let d = t - m;
                if d.abs() <= thr && by.is_none_or(|(bd, _)| d.abs() < bd.abs()) {
                    by = Some((d, t));
                }
            }
        }
    }
    let mut guides = vec![];
    if let Some((_, t)) = bx {
        guides.push((true, t));
    }
    if let Some((_, t)) = by {
        guides.push((false, t));
    }
    ([bx.map_or(0.0, |x| x.0), by.map_or(0.0, |y| y.0)], guides)
}
