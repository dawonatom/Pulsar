use super::*;

/// Propiedades no vacías de una fila (excepto el título), para tarjetas.
/// Hueco de una propiedad visible sin contenido: icono y nombre atenuados. Al pulsarlo se abre
/// su editor allí mismo (ver `card_editor`).
pub(super) fn empty_slot(ui: &mut Ui, c: &Column, row: &Row) {
    let p = pal();
    let r = ui
        .horizontal(|ui| {
            db_props::col_icon(ui, c, 11.0, p.faint.gamma_multiply(0.7));
            ui.label(
                RichText::new(&c.name)
                    .size(12.0)
                    .color(p.faint.gamma_multiply(0.7)),
            );
        })
        .response;
    let hover = ui.rect_contains_pointer(r.rect);
    if hover {
        ui.painter()
            .rect_filled(r.rect.expand(2.0), 4.0, p.hover.gamma_multiply(0.6));
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let key = egui::Id::new("card-slots");
    ui.ctx().data_mut(|d| {
        d.get_temp_mut_or_default::<Vec<(Id, Id, Rect)>>(key)
            .push((row.id, c.id, r.rect));
    });
}

/// Registra el rectángulo de una propiedad con valor: pulsarla también abre su editor en línea.
pub(super) fn register_slot(ui: &Ui, c: &Column, row: &Row, rect: Rect) {
    if ui.rect_contains_pointer(rect) {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    ui.ctx().data_mut(|d| {
        d.get_temp_mut_or_default::<Vec<(Id, Id, Rect)>>(egui::Id::new("card-slots"))
            .push((row.id, c.id, rect));
    });
}

/// Clic en una tarjeta: abre la fila, salvo que caiga sobre el hueco de una propiedad vacía
/// (entonces se pide su editor en línea).
pub(super) fn card_click(ui: &Ui, resp: &egui::Response) -> bool {
    if !resp.clicked() {
        return false;
    }
    let Some(pos) = ui.ctx().pointer_interact_pos() else {
        return true;
    };
    let slots: Vec<(Id, Id, Rect)> = ui
        .ctx()
        .data(|d| d.get_temp(egui::Id::new("card-slots")))
        .unwrap_or_default();
    if let Some((r, c, rect)) = slots.iter().find(|s| s.2.contains(pos)) {
        ui.ctx().data_mut(|d| {
            d.insert_temp(egui::Id::new("card-edit-req"), (*r, *c, rect.left_bottom()))
        });
        return false;
    }
    true
}

/// Editor flotante de la propiedad pulsada en una tarjeta: se cambia sin abrir la fila.
pub(super) fn card_editor(ui: &mut Ui, db: &mut Database, st: &mut DbUi) -> bool {
    let ctx = ui.ctx().clone();
    ctx.data_mut(|d| d.remove_temp::<Vec<(Id, Id, Rect)>>(egui::Id::new("card-slots")));
    if let Some((r, c, pos)) =
        ctx.data_mut(|d| d.remove_temp::<(Id, Id, egui::Pos2)>(egui::Id::new("card-edit-req")))
    {
        st.card_edit = Some((r, c, pos, 0));
    }
    let Some((rid, cid, pos, age)) = st.card_edit else {
        return false;
    };
    let db_id = db.id;
    let Database { columns, rows, .. } = db;
    let (Some(ci), Some(ri)) = (
        columns.iter().position(|c| c.id == cid),
        rows.iter().position(|r| r.id == rid),
    ) else {
        st.card_edit = None;
        return false;
    };
    let kind = columns[ci].kind;
    let tag = match kind {
        ColumnKind::Date => Some("date"),
        ColumnKind::Select | ColumnKind::Status | ColumnKind::MultiSelect | ColumnKind::Person => {
            Some("sel")
        }
        ColumnKind::Relation => Some("rel"),
        _ => None,
    };
    let mut changed = false;
    let mut pid_out: Option<egui::Id> = None;
    let area = egui::Area::new(egui::Id::new("card-editor"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos + Vec2::new(0.0, 4.0))
        .constrain(true)
        .show(&ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_width(220.0);
                let col = &mut columns[ci];
                ui.label(RichText::new(&col.name).size(11.5).color(pal().muted));
                if let Some(t) = tag {
                    let pid = ui.make_persistent_id((t, rid, cid));
                    pid_out = Some(pid);
                    if age == 0 {
                        ui.memory_mut(|m| m.open_popup(pid));
                    }
                }
                changed |= db_props::cell(ui, db_id, col, &mut rows[ri], st);
            });
        });
    let outside = ctx.input(|i| {
        i.pointer.any_pressed()
            && i.pointer
                .interact_pos()
                .is_some_and(|q| !area.response.rect.contains(q))
    });
    let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    if let Some(pid) = pid_out {
        close |= age > 2 && !ctx.memory(|m| m.is_popup_open(pid));
    } else {
        close |= age > 2 && outside;
    }
    if close {
        st.card_edit = None;
    } else if let Some(e) = st.card_edit.as_mut() {
        e.3 = age + 1;
        ctx.request_repaint();
    }
    changed
}

pub(super) fn card_props(
    ui: &mut Ui,
    db: &Database,
    row: &Row,
    view: &View,
    skip: Option<Id>,
    max: usize,
    comp: Option<&Computed>,
) {
    let p = pal();
    let mut shown = 0;
    for c in db.columns.iter().skip(1) {
        if shown >= max || view.hidden.contains(&c.id) || Some(c.id) == skip {
            continue;
        }
        match c.kind {
            ColumnKind::Select
            | ColumnKind::Status
            | ColumnKind::MultiSelect
            | ColumnKind::Person => {
                let vals = row.tags(c.id);
                if vals.is_empty() {
                    empty_slot(ui, c, row);
                    shown += 1;
                    continue;
                }
                let wr = ui.horizontal_wrapped(|ui| {
                    for v in vals {
                        if c.kind == ColumnKind::Person {
                            db_props::person_pill(ui, &v, c.option_color(&v));
                        } else {
                            theme::pill(ui, &v, c.option_color(&v));
                        }
                    }
                });
                register_slot(ui, c, row, wr.response.rect);
            }
            // Los automáticos no aportan en una tarjeta pequeña.
            ColumnKind::Button
            | ColumnKind::CreatedBy
            | ColumnKind::EditedBy
            | ColumnKind::CreatedTime
            | ColumnKind::EditedTime => continue,
            _ => {
                let t = plain(db, c, row, comp);
                if t.trim().is_empty() || (t == "false" && c.kind != ColumnKind::Checkbox) {
                    empty_slot(ui, c, row);
                    shown += 1;
                    continue;
                }
                let hr = ui.horizontal(|ui| {
                    db_props::col_icon(ui, c, 11.0, p.faint);
                    ui.label(RichText::new(t).size(12.0).color(p.muted));
                });
                if !matches!(
                    c.kind,
                    ColumnKind::Formula | ColumnKind::Rollup | ColumnKind::UniqueId
                ) {
                    register_slot(ui, c, row, hr.response.rect);
                }
            }
        }
        shown += 1;
    }
}

/// Tarjeta de fila (tablero y galería). `preview` añade arriba la vista previa del contenido.
#[allow(clippy::too_many_arguments)]
pub(super) fn card(
    ui: &mut Ui,
    db: &Database,
    row: &Row,
    view: &View,
    skip: Option<Id>,
    width: f32,
    preview: Option<&std::path::Path>,
    comp: Option<&Computed>,
) -> egui::Response {
    let p = pal();
    let id = egui::Id::new(("card", row.id));
    let hovered = ui.ctx().read_response(id).is_some_and(|r| r.hovered());
    let tint = comp
        .and_then(|c| db.row_color(row, view, c))
        .map(|c| theme::tag_colors(c).0);
    let r = egui::Frame::new()
        .fill(if let Some(t) = tint {
            t
        } else if hovered {
            p.hover
        } else {
            p.card
        })
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(egui::CornerRadius::same(10))
        .shadow(egui::Shadow {
            offset: [0, 2],
            blur: if hovered { 10 } else { 6 },
            spread: 0,
            color: egui::Color32::from_black_alpha(if hovered { 26 } else { 12 }),
        })
        .inner_margin(egui::Margin::ZERO)
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing.y = 0.0;
                // Miniatura solo si la fila tiene portada o alguna imagen (como en Notion).
                if let Some(assets) = preview
                    && let Some(cover) = row.thumbnail()
                {
                    let ph = match view.card_size {
                        0 => 100.0,
                        2 => 210.0,
                        _ => 150.0,
                    };
                    let (pr, _) = ui.allocate_exact_size(Vec2::new(width, ph), Sense::hover());
                    let pr = pr.shrink(1.0);
                    paint_cover(
                        ui,
                        pr,
                        &cover,
                        assets,
                        egui::CornerRadius {
                            nw: 9,
                            ne: 9,
                            sw: 0,
                            se: 0,
                        },
                    );
                    ui.painter()
                        .hline(pr.x_range(), pr.bottom(), Stroke::new(1.0, p.border));
                }
                egui::Frame::new()
                    .inner_margin(egui::Margin {
                        left: 14,
                        right: 14,
                        top: 12,
                        bottom: 12,
                    })
                    .show(ui, |ui| {
                        ui.set_width(width - 28.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 7.0;
                            ui.horizontal(|ui| {
                                if view.hide_icon {
                                } else if row.icon.is_empty() {
                                    ui.add(icons::img(icons::file_text(), 14.0, p.muted));
                                } else {
                                    emoji::icon(ui, &row.icon, 15.0, Sense::hover());
                                }
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(db.row_title(row))
                                            .family(theme::semibold())
                                            .size(14.0),
                                    )
                                    .wrap(),
                                );
                            });
                            card_props(ui, db, row, view, skip, 4, comp);
                        });
                    });
            })
        })
        .response;
    ui.interact(r.rect, id, Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::PointingHand)
}

pub(super) fn board(ui: &mut Ui, db: &mut Database, st: &mut DbUi) -> bool {
    const COL_W: f32 = 272.0;
    let p = pal();
    let mut changed = false;
    let vi = ensure_view(db);
    let view = db.views[vi].clone();
    let Some(gcol) = db.group_col(&view) else {
        ui.label(RichText::new(tr("database.add_a_status_or_select")).color(p.muted));
        return false;
    };
    let rows_idx = visible(db, st, &view);
    let comp = st.comps.get(&db.id);
    let options = db
        .column(gcol)
        .map(|c| c.options.clone())
        .unwrap_or_default();
    let mut groups: Vec<(String, String, u8)> =
        vec![(String::new(), tr("database.no_value").into(), 0)];
    groups.extend(
        options
            .iter()
            .map(|o| (o.name.clone(), o.name.clone(), o.color)),
    );
    let names: Vec<&String> = options.iter().map(|o| &o.name).collect();

    let ctx = ui.ctx().clone();
    let card_drag = egui::DragAndDrop::payload::<RowDrag>(&ctx).map(|d| d.0);
    let group_drag = egui::DragAndDrop::payload::<GroupDrag>(&ctx).map(|d| d.0.clone());
    let mut rects: Vec<(String, Rect)> = vec![];
    let mut cards: Vec<(Id, String, Rect)> = vec![];
    let mut new_in: Option<String> = None;
    ui.add_space(6.0);
    egui::ScrollArea::horizontal()
        .id_salt(("board", db.id, view.id))
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                for (value, label, color) in &groups {
                    let members: Vec<usize> = rows_idx
                        .iter()
                        .copied()
                        .filter(|&i| {
                            let v = db.rows[i].text(gcol);
                            if value.is_empty() {
                                !names.contains(&&v)
                            } else {
                                &v == value
                            }
                        })
                        .collect();
                    if value.is_empty() && members.is_empty() {
                        continue;
                    }
                    // Columna teñida con el color de la opción, como en Notion.
                    let tint = if value.is_empty() {
                        p.sidebar.lerp_to_gamma(p.selected, 0.5)
                    } else {
                        theme::tag_colors(*color).0.gamma_multiply(0.35)
                    };
                    let moving = group_drag.as_deref() == Some(value.as_str());
                    let r = ui
                        .scope(|ui| {
                            if moving {
                                ui.set_opacity(0.45);
                            }
                            egui::Frame::new()
                                .fill(tint)
                                .corner_radius(egui::CornerRadius::same(12))
                                .inner_margin(egui::Margin::same(10))
                                .show(ui, |ui| {
                                    ui.vertical(|ui| {
                                        ui.set_width(COL_W);
                                        ui.spacing_mut().item_spacing.y = 10.0;
                                        // Cabecera: se arrastra para mover la columna.
                                        let hr = ui
                                            .horizontal(|ui| {
                                                ui.set_min_height(26.0);
                                                theme::pill(ui, label, *color);
                                                ui.label(
                                                    RichText::new(members.len().to_string())
                                                        .color(p.muted)
                                                        .family(theme::medium()),
                                                );
                                            })
                                            .response;
                                        let hr = Rect::from_min_size(
                                            hr.rect.min,
                                            Vec2::new(COL_W, hr.rect.height()),
                                        );
                                        if !value.is_empty() {
                                            let d = ui.interact(
                                                hr,
                                                egui::Id::new(("group-drag", db.id, value)),
                                                Sense::drag(),
                                            );
                                            if d.hovered() && group_drag.is_none() {
                                                ui.ctx().set_cursor_icon(CursorIcon::Grab);
                                            }
                                            if d.drag_started() {
                                                egui::DragAndDrop::set_payload(
                                                    &ctx,
                                                    GroupDrag(value.clone()),
                                                );
                                            }
                                        }
                                        for &i in &members {
                                            let row = &db.rows[i];
                                            let resp = ui
                                                .scope(|ui| {
                                                    if card_drag == Some(row.id) {
                                                        ui.set_opacity(0.4);
                                                    }
                                                    card(
                                                        ui,
                                                        db,
                                                        row,
                                                        &view,
                                                        Some(gcol),
                                                        COL_W,
                                                        None,
                                                        comp,
                                                    )
                                                })
                                                .inner;
                                            cards.push((row.id, value.clone(), resp.rect));
                                            if resp.drag_started() {
                                                egui::DragAndDrop::set_payload(
                                                    &ctx,
                                                    RowDrag(row.id),
                                                );
                                            }
                                            if card_click(ui, &resp) {
                                                st.open_row = Some((db.id, row.id));
                                            }
                                        }
                                        if add_row_button(ui, tr("database.new")).clicked() {
                                            new_in = Some(value.clone());
                                        }
                                    });
                                })
                        })
                        .inner
                        .response;
                    rects.push((value.clone(), r.rect));
                }
            });
        });

    let released = ctx.input(|i| i.pointer.any_released());
    // Soltar una tarjeta: cambia de columna y se coloca junto a la tarjeta bajo el puntero.
    if let Some(src) = card_drag
        && let Some(pp) = ctx.pointer_interact_pos()
    {
        let title = db
            .rows
            .iter()
            .find(|r| r.id == src)
            .map(|r| db.row_title(r))
            .unwrap_or_default();
        drag_ghost(&ctx, &title);
        let hit = rects
            .iter()
            .find(|(_, r)| r.x_range().contains(pp.x))
            .cloned();
        if let Some((value, col_rect)) = &hit {
            ui.painter().rect_stroke(
                *col_rect,
                12.0,
                Stroke::new(2.0, p.accent),
                egui::StrokeKind::Inside,
            );
            let in_col: Vec<&(Id, String, Rect)> = cards
                .iter()
                .filter(|(id, v, _)| v == value && *id != src)
                .collect();
            let before = in_col
                .iter()
                .find(|(_, _, r)| pp.y < r.center().y)
                .map(|(id, _, r)| (*id, r.top() - 5.0));
            let y = before
                .map(|b| b.1)
                .or_else(|| in_col.last().map(|(_, _, r)| r.bottom() + 5.0));
            if let Some(y) = y {
                ui.painter().hline(
                    col_rect.left() + 10.0..=col_rect.right() - 10.0,
                    y,
                    Stroke::new(2.0, p.accent),
                );
            }
            if released && let Some(s) = db.rows.iter().position(|r| r.id == src) {
                let mut row = db.rows.remove(s);
                *row.text_mut(gcol) = value.clone();
                row.touch();
                let t = match before {
                    Some((b, _)) => db
                        .rows
                        .iter()
                        .position(|r| r.id == b)
                        .unwrap_or(db.rows.len()),
                    None => in_col
                        .last()
                        .and_then(|(l, _, _)| db.rows.iter().position(|r| r.id == *l))
                        .map(|t| t + 1)
                        .unwrap_or(db.rows.len()),
                };
                db.rows.insert(t, row);
                changed = true;
            }
        }
        if released {
            egui::DragAndDrop::clear_payload(&ctx);
        }
    }
    // Soltar una columna: reordena las opciones del grupo.
    if let Some(src) = group_drag
        && let Some(pp) = ctx.pointer_interact_pos()
    {
        drag_ghost(&ctx, &src);
        let movable: Vec<&(String, Rect)> = rects.iter().filter(|(v, _)| !v.is_empty()).collect();
        let target = movable
            .iter()
            .find(|(_, r)| pp.x < r.center().x)
            .map(|(v, r)| (Some(v.clone()), r.left() - 7.0));
        let target = target.or_else(|| movable.last().map(|(_, r)| (None, r.right() + 7.0)));
        if let Some((before, x)) = target {
            if let Some((_, r)) = movable.first() {
                ui.painter()
                    .vline(x, r.y_range(), Stroke::new(2.0, p.accent));
            }
            if released
                && before.as_deref() != Some(src.as_str())
                && let Some(col) = db.columns.iter_mut().find(|c| c.id == gcol)
                && let Some(s) = col.options.iter().position(|o| o.name == src)
            {
                let opt = col.options.remove(s);
                let t = before
                    .and_then(|b| col.options.iter().position(|o| o.name == b))
                    .unwrap_or(col.options.len());
                col.options.insert(t, opt);
                changed = true;
            }
        }
        if released {
            egui::DragAndDrop::clear_payload(&ctx);
        }
    }
    if let Some(v) = new_in {
        let mut row = db.new_row();
        *row.text_mut(gcol) = v;
        st.open_row = Some((db.id, row.id));
        db.rows.push(row);
        changed = true;
    }
    changed
}

pub(super) fn gallery(ui: &mut Ui, db: &mut Database, st: &mut DbUi) -> bool {
    const GAP: f32 = 18.0;
    let p = pal();
    let vi = ensure_view(db);
    let view = db.views[vi].clone();
    let rows_idx = visible(db, st, &view);
    let comp = st.comps.get(&db.id);
    let mut changed = false;
    ui.add_space(10.0);
    // Ancho mínimo de la tarjeta según su tamaño.
    let min_w = match view.card_size {
        0 => 190.0,
        2 => 360.0,
        _ => 260.0,
    };
    let cols = ((ui.available_width() + GAP) / (min_w + GAP))
        .floor()
        .max(1.0) as usize;
    let w = ((ui.available_width() - (cols as f32 - 1.0) * GAP) / cols as f32 - 2.0).floor();
    // Filas manuales: `horizontal_wrapped` no sabe partir marcos (Frame) de ancho fijo.
    let mut items: Vec<Option<usize>> = rows_idx.iter().map(|&i| Some(i)).collect();
    items.push(None);
    ui.spacing_mut().item_spacing.y = GAP;
    // Alto de la última tarjeta: el botón «Nuevo» mide lo mismo que ellas.
    let mut card_h = 46.0_f32;
    for chunk in items.chunks(cols) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for item in chunk {
                if let Some(i) = *item {
                    let resp = card(
                        ui,
                        db,
                        &db.rows[i],
                        &view,
                        None,
                        w,
                        (view.card_preview == 0).then_some(st.asset_dir.as_path()),
                        comp,
                    );
                    card_h = resp.rect.height();
                    if card_click(ui, &resp) {
                        st.open_row = Some((db.id, db.rows[i].id));
                    }
                    continue;
                }
                let (rect, resp) =
                    ui.allocate_exact_size(Vec2::new(w + 2.0, card_h), Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(rect, 10.0, p.hover);
                }
                ui.painter().rect_stroke(
                    rect,
                    10.0,
                    Stroke::new(1.0, p.border),
                    egui::StrokeKind::Inside,
                );
                icons::paint(
                    ui,
                    icons::plus(),
                    Rect::from_center_size(rect.center() - Vec2::new(30.0, 0.0), Vec2::splat(16.0)),
                    p.muted,
                );
                ui.painter().text(
                    rect.center() + Vec2::new(8.0, 0.0),
                    Align2::CENTER_CENTER,
                    tr("database.new"),
                    FontId::proportional(14.0),
                    p.muted,
                );
                if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    changed = true;
                }
            }
        });
    }
    if changed {
        let row = db.new_row();
        st.open_row = Some((db.id, row.id));
        db.rows.push(row);
    }
    ui.add_space(8.0);
    changed
}

pub(super) fn list(ui: &mut Ui, db: &mut Database, st: &mut DbUi) -> bool {
    let p = pal();
    let vi = ensure_view(db);
    let view = db.views[vi].clone();
    let rows_idx = visible(db, st, &view);
    let comp = st.comps.get(&db.id);
    ui.add_space(4.0);
    for &i in &rows_idx {
        let row = &db.rows[i];
        let id = egui::Id::new(("list", row.id));
        let hovered = ui.ctx().read_response(id).is_some_and(|r| r.hovered());
        let r = egui::Frame::new()
            .fill(if hovered {
                p.hover
            } else {
                egui::Color32::TRANSPARENT
            })
            .corner_radius(6)
            .inner_margin(egui::Margin::symmetric(8, 6))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.set_min_width(ui.available_width());
                    ui.add(icons::img(icons::file_text(), 15.0, p.muted));
                    ui.label(
                        RichText::new(db.row_title(row))
                            .family(theme::medium())
                            .size(14.0),
                    );
                    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                        card_props(ui, db, row, &view, None, 3, comp);
                    });
                });
            })
            .response;
        let resp = ui
            .interact(r.rect, id, Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        if card_click(ui, &resp) {
            st.open_row = Some((db.id, row.id));
        }
        ui.painter().hline(
            r.rect.x_range(),
            r.rect.bottom() + 0.5,
            Stroke::new(1.0, p.border.gamma_multiply(0.6)),
        );
    }
    if add_row_button(ui, tr("database.new")).clicked() {
        let row = db.new_row();
        st.open_row = Some((db.id, row.id));
        db.rows.push(row);
        return true;
    }
    false
}
