use super::*;

/// Dibuja un bloque con su columna de asa (+ y ⠿) a la izquierda.
pub(super) fn render_block(
    ui: &mut Ui,
    b: &mut Block,
    i: usize,
    env: &mut Env,
    st: &mut EditorState,
    r: &mut Rcx,
) {
    let ctx = ui.ctx().clone();
    let p = pal();
    let d = (b.depth as usize).min(15);
    if b.kind == BlockKind::Numbered {
        r.counters[d] += 1;
    } else {
        r.counters[d] = 0;
    }
    for c in r.counters.iter_mut().skip(d + 1) {
        *c = 0;
    }
    let num = r.counters[d];
    let base = r.base;
    let size = match b.kind {
        BlockKind::H1 => base * 1.9,
        BlockKind::H2 => base * 1.5,
        BlockKind::H3 => base * 1.25,
        BlockKind::Code => base * 0.88,
        _ => base,
    };
    let line_h = size * 1.45 + 6.0;
    let top_pad = match b.kind {
        BlockKind::H1 => 18.0,
        BlockKind::H2 => 12.0,
        BlockKind::H3 => 8.0,
        _ => 1.0,
    };
    ui.add_space(top_pad);

    let row = ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let (gut, _) = ui.allocate_exact_size(Vec2::new(r.gutter, line_h), Sense::hover());
        ui.add_space(b.depth as f32 * 26.0);
        block_body(
            ui,
            b,
            i,
            num,
            size,
            line_h,
            &r.fam,
            &r.bfam,
            r.locked,
            env,
            st,
            &mut r.ops,
            &mut r.changed,
            r.slash.as_ref(),
            r.cmds.as_deref(),
            r.pasted.clone(),
            r.origin,
        );
        gut
    });
    let gut = row.inner;
    let row_rect = row.response.rect;
    let g = r.gutter;
    r.hits.push(Hit {
        i,
        rect: row_rect,
        g,
    });

    if r.locked {
        return;
    }
    // Sin columna propia para el asa (columnas posteriores), el asa queda fuera del bloque.
    let (plus_x, handle_x, plus_w) = if g > 0.0 {
        (13.0, 34.0, 22.0)
    } else {
        (-29.0, -10.0, 20.0)
    };
    let hover_rect = if g > 0.0 {
        row_rect
    } else {
        row_rect.with_min_x(row_rect.left() - 40.0)
    };
    let hovered = ui.rect_contains_pointer(hover_rect) && r.dragging.is_none();
    let cy = gut.top() + line_h / 2.0;
    let plus_rect =
        Rect::from_center_size(egui::pos2(gut.left() + plus_x, cy), Vec2::new(plus_w, 22.0));
    let handle_rect =
        Rect::from_center_size(egui::pos2(gut.left() + handle_x, cy), Vec2::new(18.0, 24.0));
    let plus = ui
        .interact(plus_rect, egui::Id::new(("plus", b.id)), Sense::click())
        .on_hover_text(tr("editor.click_to_add_a_block"));
    let handle = ui
        .interact(
            handle_rect,
            egui::Id::new(("handle", b.id)),
            Sense::click_and_drag(),
        )
        .on_hover_text(tr("editor.drag_to_move_click_to"));
    if hovered || plus.hovered() || handle.hovered() {
        for (rc, resp, icon) in [
            (plus_rect, &plus, icons::plus()),
            (handle_rect, &handle, icons::grip()),
        ] {
            if resp.hovered() {
                ui.painter().rect_filled(rc, 4.0, p.hover);
            }
            icons::paint(
                ui,
                icon,
                Rect::from_center_size(rc.center(), Vec2::splat(16.0)),
                p.faint,
            );
        }
    }
    if handle.hovered() {
        ctx.set_cursor_icon(CursorIcon::Grab);
    }
    if plus.clicked() {
        r.ops.push(RowOp::InsertSlash(i));
    }
    if handle.drag_started() {
        egui::DragAndDrop::set_payload(&ctx, BlockDrag(b.id));
    }
    let popup_id = egui::Id::new(("bmenu", b.id));
    if handle.clicked() {
        ui.memory_mut(|m| m.toggle_popup(popup_id));
    }
    let (kind, in_cols) = (b.kind, b.group != 0);
    let colors = (b.color, b.bg);
    let stats = (b.text.split_whitespace().count(), b.text.chars().count());
    if handle.clicked() || handle.secondary_clicked() {
        ctx.data_mut(|d| d.remove::<String>(egui::Id::new("bm-search")));
        ctx.data_mut(|d| d.remove::<bool>(egui::Id::new("bm-color-open")));
    }
    let ops = &mut r.ops;
    egui::popup_below_widget(
        ui,
        popup_id,
        &handle,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            if block_menu(ui, kind, in_cols, i, stats, colors, ops) {
                ui.memory_mut(|m| m.close_popup());
            }
        },
    );
    handle.context_menu(|ui| {
        if block_menu(ui, kind, in_cols, i, stats, colors, ops) {
            ui.close_menu();
        }
    });
}

#[allow(clippy::too_many_arguments)]
pub(super) fn block_body(
    ui: &mut Ui,
    b: &mut Block,
    i: usize,
    num: u32,
    size: f32,
    line_h: f32,
    fam: &egui::FontFamily,
    bfam: &egui::FontFamily,
    locked: bool,
    env: &mut Env,
    st: &mut EditorState,
    ops: &mut Vec<RowOp>,
    changed: &mut bool,
    slash: Option<&(usize, String)>,
    cmds: Option<&[SlashItem]>,
    r_pasted: Option<String>,
    r_origin: egui::Pos2,
) {
    let p = pal();
    let ctx = ui.ctx().clone();
    match b.kind {
        BlockKind::Divider => {
            let (r, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), line_h), Sense::hover());
            ui.painter()
                .hline(r.x_range(), r.center().y, Stroke::new(1.0, p.border));
            return;
        }
        BlockKind::Embed => {
            *changed |= crate::embed::show(ui, b, locked, env.asset_dir);
            return;
        }
        BlockKind::Equation => {
            *changed |= crate::math::block(ui, b, locked, size);
            return;
        }
        BlockKind::Button => {
            if crate::button_ui::take_want(b.id) {
                env.actions.push(Action::EditButton(b.id));
            }
            let (run, edit) = crate::button_ui::block(ui, b, locked);
            if run {
                env.actions.push(Action::RunButton(b.id));
            }
            if edit {
                env.actions.push(Action::EditButton(b.id));
            }
            return;
        }
        BlockKind::Board => {
            crate::board::set_assets(env.asset_dir);
            let out = crate::board::block(ui, b, locked, env.titles);
            *changed |= out.changed;
            if let Some(t) = out.open {
                env.actions.push(Action::OpenNote(t));
            }
            return;
        }
        BlockKind::Image => {
            if b.src.is_empty() {
                match crate::embed::image_empty(ui, b, locked) {
                    crate::embed::ImagePick::Upload => env.actions.push(Action::PickImage(b.id)),
                    crate::embed::ImagePick::Url(u) => {
                        b.src = u;
                        *changed = true;
                    }
                    crate::embed::ImagePick::Nothing => {}
                }
            } else {
                // Imagen subida (archivo en assets/) o de la web: escalar y recortar.
                // En vertical: el bloque vive dentro de una fila (margen + cuerpo).
                *changed |= ui
                    .vertical(|ui| crate::image_block::show(ui, b, env.asset_dir, locked))
                    .inner;
            }
            return;
        }
        BlockKind::Page => {
            let (icon, title) = b
                .target
                .and_then(|t| env.titles.get(&t).cloned())
                .unwrap_or_else(|| {
                    (
                        "📄".into(),
                        if b.target.is_some() {
                            tr("editor.page_deleted").into()
                        } else {
                            tr("editor.creating").into()
                        },
                    )
                });
            let icon = if icon.is_empty() {
                "📄".to_string()
            } else {
                icon
            };
            let gap = 6.0;
            let iw = size * 1.3;
            let galley = ui.painter().layout_no_wrap(
                title,
                egui::FontId::new(size, crate::theme::medium()),
                p.text,
            );
            let total = Vec2::new(iw + gap + galley.size().x, galley.size().y.max(size));
            let (rect, r) = ui.allocate_exact_size(total, Sense::click());
            let hov = r.hovered();
            let col = if hov {
                if ui.visuals().dark_mode {
                    Color32::WHITE
                } else {
                    Color32::BLACK
                }
            } else {
                p.text
            };
            let ic = Rect::from_min_size(rect.min, Vec2::new(iw, rect.height()));
            crate::emoji::paint_icon(ui, ic, &icon, size);
            let tpos = egui::pos2(
                rect.left() + iw + gap,
                rect.center().y - galley.size().y / 2.0,
            );
            ui.painter().galley(tpos, galley.clone(), col);
            // Subrayado una línea más arriba que el del texto por defecto.
            let y = (tpos.y + galley.size().y - 2.0).round();
            ui.painter().line_segment(
                [
                    egui::pos2(tpos.x, y),
                    egui::pos2(tpos.x + galley.size().x, y),
                ],
                egui::Stroke::new(1.0, col),
            );
            if r.clicked()
                && let Some(t) = b.target
            {
                env.actions.push(Action::OpenNote(t));
            }
            if r.hovered()
                && let Some(pv) = b.target.and_then(|t| env.previews.get(&t))
                && let Some(pp) = ui.input(|i| i.pointer.hover_pos())
            {
                preview_card(ui, pp, pv, env.asset_dir);
            }
            r.on_hover_cursor(CursorIcon::PointingHand);
            return;
        }
        BlockKind::Database => {
            if let Some(t) = b.target
                && env.databases.contains_key(&t)
            {
                let comp = pulsar_core::compute(env.databases, t);
                env.db_ui.comps.insert(t, comp);
            }
            match b.target.and_then(|t| env.databases.get_mut(&t)) {
                Some(db) => {
                    let clip: Rect = ui
                        .data(|d| d.get_temp(egui::Id::new("editor-view")))
                        .unwrap_or_else(|| ui.clip_rect());
                    ui.vertical(|ui| {
                        let top = ui.cursor().top();
                        let out = database::embedded(ui, db, env.db_ui);
                        if out.changed {
                            env.changed_dbs.push(db.id);
                        }
                        if out.open {
                            env.actions.push(Action::OpenDb(db.id));
                        }
                        // Las tablas/galerías solo dibujan lo que se ve y fuera de pantalla miden
                        // menos: sin esto el alto de la página cambia al desplazarse, el
                        // desplazamiento se recorta y salta. Se recuerda el alto medido a la vista.
                        let key = egui::Id::new(("db-block-h", b.id));
                        let h = ui.cursor().top() - top;
                        let off = top < clip.top() || top > clip.bottom();
                        let last: Option<f32> = ui.data(|d| d.get_temp(key));
                        match last {
                            Some(l) if off && l > h => {
                                ui.add_space(l - h);
                            }
                            _ => ui.data_mut(|d| d.insert_temp(key, h)),
                        }
                    });
                }
                None => {
                    ui.label(
                        RichText::new(if b.target.is_some() {
                            tr("editor.database_deleted")
                        } else {
                            tr("editor.creating_database")
                        })
                        .color(p.muted),
                    );
                }
            }
            return;
        }
        _ => {}
    }

    // Marcador a la izquierda.
    match b.kind {
        BlockKind::Bullet => {
            let (r, _) = ui.allocate_exact_size(Vec2::new(24.0, line_h), Sense::hover());
            let c = r.center();
            match b.depth % 3 {
                0 => ui.painter().circle_filled(c, 2.8, p.text),
                1 => ui.painter().circle_stroke(c, 2.8, Stroke::new(1.2, p.text)),
                _ => ui.painter().rect_filled(
                    Rect::from_center_size(c, Vec2::splat(5.0)),
                    0.0,
                    p.text,
                ),
            };
        }
        BlockKind::Numbered => {
            let (r, _) = ui.allocate_exact_size(Vec2::new(26.0, line_h), Sense::hover());
            ui.painter().text(
                egui::pos2(r.right() - 5.0, r.center().y),
                Align2::RIGHT_CENTER,
                format!("{num}."),
                FontId::new(size, fam.clone()),
                p.text,
            );
        }
        BlockKind::Todo => {
            let (r, resp) = ui.allocate_exact_size(Vec2::new(26.0, line_h), Sense::click());
            let bx = Rect::from_center_size(r.center(), Vec2::splat(16.0));
            if b.checked {
                ui.painter().rect_filled(bx, 3.0, p.accent);
                ui.painter().text(
                    bx.center(),
                    Align2::CENTER_CENTER,
                    "✔",
                    FontId::proportional(12.0),
                    Color32::WHITE,
                );
            } else {
                ui.painter().rect_stroke(
                    bx,
                    3.0,
                    Stroke::new(1.5, p.muted),
                    egui::StrokeKind::Inside,
                );
            }
            if resp.clicked() && !locked {
                b.checked = !b.checked;
                *changed = true;
            }
        }
        BlockKind::Toggle => {
            let (r, resp) = ui.allocate_exact_size(Vec2::new(24.0, line_h), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(
                    Rect::from_center_size(r.center(), Vec2::splat(20.0)),
                    3.0,
                    p.hover,
                );
            }
            let c = r.center();
            let pts = if b.checked {
                vec![
                    egui::pos2(c.x - 5.0, c.y - 3.0),
                    egui::pos2(c.x + 5.0, c.y - 3.0),
                    egui::pos2(c.x, c.y + 4.0),
                ]
            } else {
                vec![
                    egui::pos2(c.x - 3.0, c.y - 5.0),
                    egui::pos2(c.x + 4.0, c.y),
                    egui::pos2(c.x - 3.0, c.y + 5.0),
                ]
            };
            ui.painter()
                .add(Shape::convex_polygon(pts, p.text, Stroke::NONE));
            if resp.clicked() {
                b.checked = !b.checked;
                *changed = true;
            }
        }
        BlockKind::Quote => {
            ui.add_space(14.0);
        }
        _ => {}
    }

    let heading = matches!(b.kind, BlockKind::H1 | BlockKind::H2 | BlockKind::H3);
    let style = markdown::Style {
        size,
        family: if heading { bfam.clone() } else { fam.clone() },
        bold_family: bfam.clone(),
        color: if b.kind == BlockKind::Todo && b.checked {
            p.muted
        } else {
            color_pair(b.color).map(|c| c.0).unwrap_or(p.text)
        },
        strike_all: b.kind == BlockKind::Todo && b.checked,
        mono: b.kind == BlockKind::Code,
    };
    let id = tid(b.id);
    let has_focus = ctx.memory(|m| m.has_focus(id));
    let hint = match b.kind {
        BlockKind::Paragraph if has_focus => tr("editor.type_for_commands"),
        BlockKind::H1 => tr("editor.heading_1"),
        BlockKind::H2 => tr("editor.heading_2"),
        BlockKind::H3 => tr("editor.heading_3"),
        BlockKind::Bullet | BlockKind::Numbered => tr("editor.list"),
        BlockKind::Todo => tr("editor.task"),
        BlockKind::Toggle => tr("editor.toggle"),
        BlockKind::Quote => tr("editor.quote"),
        BlockKind::Code => tr("editor.code"),
        _ => "",
    };

    let edit = |ui: &mut Ui, b: &mut Block| -> egui::text_edit::TextEditOutput {
        let mut layouter = |ui: &Ui, text: &str, wrap: f32| {
            let mut job = markdown::job(text, &style, has_focus, &p);
            job.wrap.max_width = wrap;
            ui.fonts(|f| f.layout_job(job))
        };
        let out = egui::TextEdit::multiline(&mut b.text)
            .id(id)
            .frame(false)
            .desired_rows(1)
            .desired_width(f32::INFINITY)
            .lock_focus(true)
            .interactive(!locked)
            .font(FontId::new(size, style.family.clone()))
            .hint_text(RichText::new(hint).color(p.faint))
            .margin(egui::Margin::symmetric(0, 3))
            .layouter(&mut layouter)
            .show(ui);
        crate::emoji::overlay(ui, &out.galley, out.galley_pos);
        out
    };

    let out = match b.kind {
        BlockKind::Code => {
            theme::frame(color_pair(b.bg).map(|c| c.1).unwrap_or(p.code_bg), 12, 4)
                .show(ui, |ui| edit(ui, b))
                .inner
        }
        BlockKind::Callout => {
            theme::frame(color_pair(b.bg).map(|c| c.1).unwrap_or(p.callout_bg), 12, 4)
                .show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        let r = crate::emoji::icon(ui, &b.src, size * 1.1, Sense::click());
                        let pid = egui::Id::new(("callout-icon", b.id));
                        if r.clicked() && !locked {
                            ui.memory_mut(|m| m.toggle_popup(pid));
                        }
                        egui::popup_below_widget(
                            ui,
                            pid,
                            &r,
                            egui::PopupCloseBehavior::CloseOnClickOutside,
                            |ui| {
                                if let Some(e) = crate::page::emoji_grid(ui) {
                                    b.src = e;
                                    *changed = true;
                                    ui.memory_mut(|m| m.close_popup());
                                }
                            },
                        );
                        edit(ui, b)
                    })
                    .inner
                })
                .inner
        }
        _ => match color_pair(b.bg) {
            Some((_, bg)) => {
                egui::Frame::new()
                    .fill(bg)
                    .corner_radius(4)
                    .inner_margin(egui::Margin::symmetric(4, 0))
                    .show(ui, |ui| edit(ui, b))
                    .inner
            }
            None => edit(ui, b),
        },
    };

    link_clicks(ui, b, &out, has_focus, env);
    link_icons(ui, b, &out, env);
    selection_bar(ui, b, i, &out, ops, changed);
    if let Some(url) = r_pasted
        && out.response.has_focus()
        && out.response.changed()
        && let Some(cr) = out.cursor_range
    {
        let end = cr.primary.ccursor.index;
        let start = end.saturating_sub(url.chars().count());
        if b.text.chars().skip(start).take(end - start).eq(url.chars()) {
            let c = out
                .galley
                .pos_from_cursor(&out.galley.from_ccursor(cr.primary.ccursor));
            let at = out.galley_pos + c.left_bottom().to_vec2() + Vec2::new(0.0, 6.0);
            st.paste_link = Some(PasteLink {
                block: b.id,
                url,
                start,
                at: at - r_origin,
            });
        }
    }

    if b.kind == BlockKind::Quote {
        let r = out.response.rect;
        ui.painter()
            .vline(r.left() - 10.0, r.y_range(), Stroke::new(3.0, p.text));
    }

    if out.response.changed() {
        *changed = true;
        if apply_shortcut(b) {
            if b.kind == BlockKind::Divider {
                ops.push(RowOp::DividerFrom(i));
            } else {
                st.pending_focus = Some((b.id, 0));
            }
        }
    }
    if out.response.has_focus() {
        let rows = &out.galley.rows;
        if let (Some(first), Some(last)) = (rows.first(), rows.last()) {
            let total = b.text.chars().count();
            let first_end = first.char_count_excluding_newline();
            let last_start = total.saturating_sub(last.char_count_excluding_newline());
            st.rows = Some((b.id, first_end, last_start));
        }
    }

    // Menú "/" junto al bloque con foco.
    if let (Some((si, _)), Some(cmds)) = (slash, cmds)
        && *si == i
    {
        slash_menu(&ctx, out.response.rect, cmds, st, i, b.id, ops);
    }
}
