use super::*;

/// Parte del bloque sin la columna del asa.
pub(super) fn sel_body(r: Rect) -> Rect {
    Rect::from_min_max(egui::pos2(r.left() + GUTTER, r.top()), r.max)
}

/// Desplaza la página si el puntero está cerca del borde mientras se selecciona.
pub(super) fn autoscroll(ui: &Ui, q: egui::Pos2) {
    let ctx = ui.ctx();
    // Solo si el arrastre es real (no un clic que se movió un pelo) y el ratón sigue pulsado.
    let moved = ctx
        .input(|i| i.pointer.press_origin().map(|o| o.distance(q)))
        .is_some_and(|d| d > 8.0);
    if !moved || !ctx.input(|i| i.pointer.primary_down()) {
        return;
    }
    let clip = ui.clip_rect();
    const BAND: f32 = 36.0;
    // Velocidad proporcional a lo cerca que está del borde, y independiente de los fps.
    let dt = ctx.input(|i| i.stable_dt).min(0.05);
    let speed = |depth: f32| (depth / BAND).clamp(0.0, 1.5) * 600.0 * dt;
    let dy = if q.y < clip.top() + BAND {
        speed(clip.top() + BAND - q.y)
    } else if q.y > clip.bottom() - BAND {
        -speed(q.y - (clip.bottom() - BAND))
    } else {
        return;
    };
    ui.scroll_with_delta(Vec2::new(0.0, dy));
    ctx.request_repaint();
}

/// Rectángulo de selección (arrastrando desde un hueco) y paso de selección de texto a
/// selección de bloques cuando el arrastre sale del bloque, hacia arriba o hacia abajo.
pub(super) fn mouse_selection(
    ui: &Ui,
    st: &mut EditorState,
    hits: &[SelHit],
    bg: Option<&egui::Response>,
    origin: egui::Pos2,
) {
    let ctx = ui.ctx();
    let p = pal();
    let (pressed, down, pos, press) = ctx.input(|i| {
        (
            i.pointer.primary_pressed(),
            i.pointer.primary_down(),
            i.pointer.interact_pos(),
            i.pointer.press_origin(),
        )
    });
    let surrender = |ctx: &egui::Context| {
        ctx.memory_mut(|m| {
            if let Some(f) = m.focused() {
                m.surrender_focus(f);
            }
        })
    };

    if pressed {
        st.text_drag = None;
        st.multi = false;
        // Cualquier clic en la página quita la selección de bloques.
        if pos.is_some_and(|q| ui.clip_rect().contains(q)) {
            st.sel.clear();
        }
        // Si en realidad empieza un rectángulo (hueco), `drag_started` lo cancela abajo.
        if let Some(pp) = press
            && let Some(h) = hits.iter().find(|h| sel_body(h.rect).contains(pp))
            && h.text
        {
            st.text_drag = Some(h.id);
        }
    }

    // Rectángulo, como en el escritorio.
    if let Some(b) = bg {
        if b.drag_started()
            && let Some(pp) = press
        {
            st.marquee = Some(pp - origin);
            st.text_drag = None;
            st.sel.clear();
            surrender(ctx);
        }
        if b.clicked() {
            st.sel.clear();
        }
    }
    if let Some(start) = st.marquee {
        match pos {
            Some(q) if down => {
                let rect = Rect::from_two_pos(origin + start, q);
                st.sel = hits
                    .iter()
                    .filter(|h| sel_body(h.rect).intersects(rect))
                    .map(|h| h.id)
                    .collect();
                let painter = ui.painter();
                painter.rect_filled(rect, 3.0, p.accent.gamma_multiply(0.10));
                painter.rect_stroke(
                    rect,
                    3.0,
                    Stroke::new(1.0, p.accent.gamma_multiply(0.55)),
                    egui::StrokeKind::Inside,
                );
                autoscroll(ui, q);
            }
            _ => st.marquee = None,
        }
    }

    // Arrastre que empezó en un texto y sale de su bloque.
    if let Some(oid) = st.text_drag {
        match (pos, hits.iter().find(|h| h.id == oid)) {
            (Some(q), Some(o)) if down => {
                let ob = sel_body(o.rect);
                if !st.multi && !ob.y_range().contains(q.y) {
                    st.multi = true;
                    // El cuadro de texto deja de arrastrar y pierde su selección.
                    ctx.stop_dragging();
                    let tid = tid(oid);
                    if let Some(mut state) = egui::TextEdit::load_state(ctx, tid) {
                        state.cursor.set_char_range(None);
                        state.store(ctx, tid);
                    }
                }
                if st.multi {
                    let (y0, y1) = (ob.top().min(q.y), ob.bottom().max(q.y));
                    st.sel = hits
                        .iter()
                        .filter(|h| h.rect.top() < y1 && h.rect.bottom() > y0)
                        .map(|h| h.id)
                        .collect();
                    surrender(ctx);
                    autoscroll(ui, q);
                }
            }
            _ => {
                st.text_drag = None;
                st.multi = false;
            }
        }
    }

    // Resaltado de los bloques seleccionados.
    for h in hits.iter().filter(|h| st.sel.contains(&h.id)) {
        ui.painter().rect_filled(
            sel_body(h.rect).expand2(Vec2::new(4.0, 1.0)),
            4.0,
            p.accent.gamma_multiply(0.16),
        );
    }
}

/// Teclas sobre los bloques seleccionados: borrar, copiar, cortar, sangría, Esc, Ctrl+A.
pub(super) fn selection_keys(
    ctx: &egui::Context,
    note: &mut Note,
    st: &mut EditorState,
    no_focus: bool,
) -> bool {
    st.sel.retain(|id| note.blocks.iter().any(|b| b.id == *id));
    if !no_focus {
        return false;
    }
    if key(ctx, Key::A, Modifiers::COMMAND) {
        st.sel = note.blocks.iter().map(|b| b.id).collect();
        return false;
    }
    if st.sel.is_empty() {
        return false;
    }
    if key(ctx, Key::Escape, Modifiers::NONE) {
        st.sel.clear();
        return false;
    }
    let (copy, cut) = ctx.input(|i| {
        (
            i.events.iter().any(|e| matches!(e, egui::Event::Copy)),
            i.events.iter().any(|e| matches!(e, egui::Event::Cut)),
        )
    });
    if copy || cut {
        let mut tmp = Note::new(None);
        tmp.blocks = note
            .blocks
            .iter()
            .filter(|b| st.sel.contains(&b.id))
            .cloned()
            .collect();
        ctx.copy_text(tmp.plain_text().trim_end().to_string());
    }
    if note.locked {
        return false;
    }
    let delete =
        cut || key(ctx, Key::Delete, Modifiers::NONE) || key(ctx, Key::Backspace, Modifiers::NONE);
    if delete {
        let first = note.blocks.iter().position(|b| st.sel.contains(&b.id));
        note.blocks.retain(|b| !st.sel.contains(&b.id));
        st.sel.clear();
        if note.blocks.is_empty() {
            note.blocks.push(Block::new(BlockKind::Paragraph));
        }
        // El foco queda en el bloque de texto más cercano a lo borrado.
        let at = first.unwrap_or(0).min(note.blocks.len() - 1);
        if let Some(b) = note.blocks[..=at].iter().rev().find(|b| b.kind.is_text()) {
            st.pending_focus = Some((b.id, b.text.chars().count()));
        }
        return true;
    }
    let tab = key(ctx, Key::Tab, Modifiers::NONE);
    let untab = key(ctx, Key::Tab, Modifiers::SHIFT);
    if tab || untab {
        // Cada bloque arrastra a sus hijos: no se mueve dos veces un hijo seleccionado.
        let mut changed = false;
        let mut covered = 0;
        for i in 0..note.blocks.len() {
            if i < covered || !st.sel.contains(&note.blocks[i].id) {
                continue;
            }
            covered = subtree_end(&note.blocks, i);
            changed |= indent(note, i, tab);
        }
        return changed;
    }
    false
}

/// Enlaces del texto: al pasar se ve la dirección; un clic los abre (con el bloque
/// sin foco, o con Ctrl pulsado mientras se edita).
/// Barra flotante al seleccionar texto: muestra el tipo del bloque (y lo cambia) y da formato.
pub(super) fn selection_bar(
    ui: &mut Ui,
    b: &mut Block,
    i: usize,
    out: &egui::text_edit::TextEditOutput,
    ops: &mut Vec<RowOp>,
    changed: &mut bool,
) {
    if !b.kind.is_text() || b.kind == BlockKind::Code {
        return;
    }
    let ctx = ui.ctx().clone();
    let p = pal();
    let eid = tid(b.id);
    let pin_id = egui::Id::new(("selbar-pin", b.id));
    let focused = out.response.has_focus();
    let r = &out.response;
    if r.dragged() || r.drag_stopped() {
        ctx.data_mut(|d| d.insert_temp(pin_id, true));
    }
    let pinned: bool = ctx.data(|d| d.get_temp(pin_id)).unwrap_or(false);
    if pinned && !focused {
        // un clic fuera del texto y de la barra suelta el anclaje
        let bar_rect: Option<egui::Rect> =
            ctx.memory(|m| m.area_rect(egui::Id::new(("selbar", b.id))));
        let clicked_out = ctx.input(|i| i.pointer.any_pressed())
            && ctx
                .input(|i| i.pointer.interact_pos())
                .is_some_and(|p| !r.rect.contains(p) && !bar_rect.is_some_and(|b| b.contains(p)));
        if clicked_out {
            ctx.data_mut(|d| d.insert_temp(pin_id, false));
            return;
        }
    }
    if !focused && !pinned {
        return;
    }
    let Some(range) = egui::TextEdit::load_state(&ctx, eid).and_then(|s| s.cursor.char_range())
    else {
        return;
    };
    let (lo, hi) = (
        range.primary.index.min(range.secondary.index),
        range.primary.index.max(range.secondary.index),
    );
    if lo == hi {
        ctx.data_mut(|d| d.insert_temp(pin_id, false));
        return;
    }
    let top = out
        .galley
        .pos_from_cursor(&out.galley.from_ccursor(egui::text::CCursor::new(lo)));
    let anchor = out.galley_pos + top.left_top().to_vec2();
    let menu_id = egui::Id::new(("selbar-types", b.id));
    let menu_open: bool = ctx.data(|d| d.get_temp(menu_id)).unwrap_or(false);
    let mut act: Option<BlockKind> = None;
    let mut wrap: Option<&'static str> = None;
    let area = egui::Area::new(egui::Id::new(("selbar", b.id)))
        .order(egui::Order::Foreground)
        .pivot(egui::Align2::LEFT_BOTTOM)
        .fixed_pos(anchor + Vec2::new(0.0, -6.0))
        .constrain(true)
        .show(&ctx, |ui| {
            egui::Frame::popup(ui.style())
                .inner_margin(egui::Margin::symmetric(6, 4))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        let r = ui.add(
                            egui::Button::image_and_text(
                                icons::img(kind_icon(b.kind), 14.0, p.muted),
                                RichText::new(format!("{}  ▾", b.kind.label())).size(13.0),
                            )
                            .frame(false),
                        );
                        if r.clicked() {
                            ctx.data_mut(|d| d.insert_temp(menu_id, !menu_open));
                        }
                        ui.separator();
                        for (label, marker) in [("B", "**"), ("I", "*"), ("<>", "`"), ("S", "~~")] {
                            let rt = match label {
                                "B" => RichText::new(label).strong(),
                                "I" => RichText::new(label).italics(),
                                "S" => RichText::new(label).strikethrough(),
                                _ => RichText::new(label).monospace(),
                            };
                            if ui
                                .add(egui::Button::new(rt.size(13.0)).frame(false))
                                .clicked()
                            {
                                wrap = Some(marker);
                            }
                        }
                    });
                });
        });
    let bar_rect = area.response.rect;
    // Lista de tipos (panel propio bajo la barra).
    let mut list_rect = None;
    if menu_open {
        let la = egui::Area::new(egui::Id::new(("selbar-list", b.id)))
            .order(egui::Order::Foreground)
            .fixed_pos(bar_rect.left_bottom() + Vec2::new(0.0, 4.0))
            .constrain(true)
            .show(&ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_min_width(190.0);
                    for k in [
                        BlockKind::Paragraph,
                        BlockKind::H1,
                        BlockKind::H2,
                        BlockKind::H3,
                        BlockKind::Bullet,
                        BlockKind::Numbered,
                        BlockKind::Todo,
                        BlockKind::Toggle,
                        BlockKind::Quote,
                        BlockKind::Code,
                        BlockKind::Callout,
                    ] {
                        let on = k == b.kind;
                        if menu_row(ui, kind_icon(k), k.label(), if on { "✓" } else { "" }, None)
                            .clicked()
                        {
                            act = Some(k);
                        }
                    }
                });
            });
        list_rect = Some(la.response.rect);
    }
    // Mientras se pulsa la barra, el texto pierde el foco: se mantiene visible hasta actuar.
    let pressed_in = ctx.input(|i| {
        i.pointer.any_pressed()
            && i.pointer
                .interact_pos()
                .is_some_and(|q| bar_rect.contains(q) || list_rect.is_some_and(|r| r.contains(q)))
    });
    let pressed_out = ctx.input(|i| {
        i.pointer.any_pressed()
            && i.pointer.interact_pos().is_some_and(|q| {
                !bar_rect.contains(q)
                    && !list_rect.is_some_and(|r| r.contains(q))
                    && !out.response.rect.contains(q)
            })
    });
    if pressed_in {
        ctx.data_mut(|d| d.insert_temp(pin_id, true));
    }
    if pressed_out || ctx.input(|i| i.key_pressed(Key::Escape)) {
        ctx.data_mut(|d| {
            d.insert_temp(pin_id, false);
            d.insert_temp(menu_id, false);
        });
    }
    if let Some(m) = wrap {
        let t = &mut b.text;
        let (a, z) = (byte_idx(t, lo), byte_idx(t, hi));
        t.insert_str(z, m);
        t.insert_str(a, m);
        let n = m.chars().count();
        set_cursor(&ctx, b.id, lo + n, hi + n);
        ctx.memory_mut(|mem| mem.request_focus(eid));
        ctx.data_mut(|d| d.insert_temp(pin_id, false));
        *changed = true;
    }
    if let Some(k) = act {
        ops.push(RowOp::TurnInto(i, k));
        ctx.data_mut(|d| {
            d.insert_temp(menu_id, false);
            d.insert_temp(pin_id, false);
        });
        ctx.memory_mut(|mem| mem.request_focus(eid));
    }
}

/// Decide dónde caería el bloque arrastrado según la posición del puntero.
pub(super) fn drop_target(hits: &[Hit], pp: egui::Pos2) -> Option<DropAt> {
    if let Some(h) = hits.iter().find(|h| h.rect.contains(pp)) {
        let body_left = h.rect.left() + h.g;
        return Some(if pp.x > h.rect.right() - 56.0 {
            DropAt::Side(h.i, true)
        } else if pp.x < body_left + 20.0 {
            DropAt::Side(h.i, false)
        } else if pp.y < h.rect.center().y {
            DropAt::Before(h.i)
        } else {
            DropAt::After(h.i)
        });
    }
    // Entre bloques: buscamos en la columna que está bajo el puntero.
    let in_col: Vec<&Hit> = hits
        .iter()
        .filter(|h| h.rect.x_range().contains(pp.x))
        .collect();
    let pool: Vec<&Hit> = if in_col.is_empty() {
        hits.iter().collect()
    } else {
        in_col
    };
    match pool.iter().find(|h| pp.y < h.rect.top()) {
        Some(h) => Some(DropAt::Before(h.i)),
        None => pool.last().map(|h| DropAt::After(h.i)),
    }
}
