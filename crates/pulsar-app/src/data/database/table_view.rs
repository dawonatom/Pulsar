use super::*;

/// Etiqueta flotante que sigue al puntero mientras se arrastra algo.
pub(super) fn drag_ghost(ctx: &egui::Context, text: &str) {
    let Some(pp) = ctx.pointer_interact_pos() else {
        return;
    };
    let p = pal();
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Tooltip,
        egui::Id::new("drag-ghost"),
    ));
    let galley =
        painter.layout_no_wrap(text.to_string(), FontId::new(13.5, theme::medium()), p.text);
    let rect = Rect::from_min_size(
        pp + Vec2::new(14.0, -16.0),
        Vec2::new(galley.size().x + 28.0, 32.0),
    );
    painter.add(
        egui::Shadow {
            offset: [0, 4],
            blur: 14,
            spread: 0,
            color: egui::Color32::from_black_alpha(50),
        }
        .as_shape(rect, 8),
    );
    painter.rect(
        rect,
        8.0,
        p.card,
        Stroke::new(1.0, p.border),
        egui::StrokeKind::Inside,
    );
    painter.rect_filled(
        Rect::from_min_size(rect.min + Vec2::new(0.0, 6.0), Vec2::new(3.0, 20.0)),
        2.0,
        p.accent,
    );
    painter.galley(
        egui::pos2(rect.left() + 14.0, rect.center().y - galley.size().y / 2.0),
        galley,
        p.text,
    );
    ctx.set_cursor_icon(CursorIcon::Grabbing);
}

pub(super) fn table(ui: &mut Ui, db: &mut Database, st: &mut DbUi, embedded: bool) -> bool {
    let p = pal();
    let mut changed = false;
    let vi = ensure_view(db);
    let view = db.views[vi].clone();
    let mut rows_idx = visible(db, st, &view);
    // Cálculos del pie de columnas (sobre todas las filas visibles de la vista).
    let calc_vals: Vec<(Id, Calc, String)> = {
        let empty = Computed::default();
        let comp = st.comps.get(&db.id).unwrap_or(&empty);
        view.calcs
            .iter()
            .filter(|(c, _)| db.column(*c).is_some())
            .map(|(c, f)| (*c, *f, db.calc(*c, &rows_idx, *f, comp)))
            .collect()
    };
    // Límite de carga: se muestran las primeras filas y un botón para ver más.
    let total_rows = rows_idx.len();
    if view.limit > 0 {
        let shown = view.limit as usize + st.extra_rows.get(&view.id).copied().unwrap_or(0);
        rows_idx.truncate(shown);
    }
    // Color condicional por fila.
    let row_bg: HashMap<Id, egui::Color32> = match st.comps.get(&db.id) {
        Some(comp) if !view.colors.is_empty() => rows_idx
            .iter()
            .filter_map(|&ri| {
                let row = &db.rows[ri];
                db.row_color(row, &view, comp)
                    .map(|c| (row.id, theme::tag_colors(c).0))
            })
            .collect(),
        _ => HashMap::new(),
    };
    let locked = db.locked;
    let vlines = view.v_lines;
    let vis_cols: Vec<usize> = (0..db.columns.len())
        .filter(|&c| c == 0 || !view.hidden.contains(&db.columns[c].id))
        .collect();
    let db_id = db.id;
    let infos = col_infos(db);
    let mut ops: Vec<ColOp> = vec![];
    let mut delete_row: Option<Id> = None;
    let mut add_col: Option<(ColumnKind, Option<&'static str>)> = None;
    let ctx = ui.ctx().clone();
    let col_drag = egui::DragAndDrop::payload::<ColDrag>(&ctx).map(|d| d.0);
    let row_drag = egui::DragAndDrop::payload::<TableRowDrag>(&ctx).map(|d| d.0);
    // Con un orden activo, mover filas a mano no tendría efecto visible.
    let can_move_rows = view.sorts.is_empty();
    let mut head_rects: Vec<(usize, Rect)> = vec![];
    let mut row_rects: Vec<(Id, Rect)> = vec![];
    let Database {
        columns,
        rows,
        templates,
        default_template,
        ..
    } = db;

    // Solo líneas horizontales, como pidió el usuario; la fila se resalta al pasar.
    let line = Stroke::new(1.0, p.border);
    let grid = move |ui: &Ui, top: bool| {
        let r = ui.max_rect();
        let row_hover = ui.input(|i| i.pointer.hover_pos()).is_some_and(|pp| {
            crate::theme::pointer_on(ui, pp)
                && r.y_range().contains(pp.y)
                && ui.clip_rect().expand2(Vec2::new(2000.0, 0.0)).contains(pp)
        });
        if row_hover && !top {
            ui.painter().rect_filled(r, 0.0, p.hover);
        }
        if top {
            ui.painter().hline(r.x_range(), r.top() + 0.5, line);
        }
        ui.painter().hline(r.x_range(), r.bottom() - 0.5, line);
        if vlines {
            ui.painter().vline(r.right() - 0.5, r.y_range(), line);
        }
        row_hover
    };
    ui.push_id(("tbl", db_id, view.id), |ui| {
        egui::ScrollArea::horizontal().id_salt("h").show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            // Sin líneas verticales: el asa para redimensionar solo se ve al pasar el ratón.
            ui.visuals_mut().widgets.noninteractive.bg_stroke = Stroke::NONE;
            // Alto de cada fila: crece si hay columnas con el contenido ajustado.
            let widths: HashMap<usize, f32> = ctx
                .data(|d| d.get_temp::<Vec<(usize, f32)>>(egui::Id::new(("tbl-w", view.id))))
                .unwrap_or_default()
                .into_iter()
                .collect();
            let body_font = egui::TextStyle::Body.resolve(&ctx.style());
            let heights: Vec<f32> = rows_idx
                .iter()
                .map(|&ri| {
                    let row = &rows[ri];
                    let mut h = 36.0_f32;
                    for &c in &vis_cols {
                        let col = &columns[c];
                        if !col.kind.wrappable() || !view.wraps(col.id) {
                            continue;
                        }
                        let text = if col.kind == ColumnKind::Formula {
                            st.comps
                                .get(&db_id)
                                .and_then(|x| x.get(row.id, col.id))
                                .unwrap_or("")
                                .to_string()
                        } else {
                            row.text(col.id)
                        };
                        let extra = if c == 0 && !row.icon.is_empty() {
                            40.0
                        } else {
                            26.0
                        };
                        let saved = view
                            .col_widths
                            .iter()
                            .find(|(id, _)| *id == col.id)
                            .map(|x| x.1);
                        let w = (widths.get(&c).copied().or(saved).unwrap_or(if c == 0 {
                            280.0
                        } else {
                            180.0
                        }) - extra)
                            .max(40.0);
                        let g = ctx.fonts(|f| f.layout(text, body_font.clone(), p.text, w));
                        h = h.max(g.size().y + 16.0);
                    }
                    h
                })
                .collect();
            let mut tb = TableBuilder::new(ui)
                .striped(false)
                .resizable(true)
                .vscroll(!embedded)
                .auto_shrink([false, true])
                .cell_layout(Layout::left_to_right(egui::Align::Center));
            tb = tb.column(TCol::exact(24.0).resizable(false));
            for (k, &c) in vis_cols.iter().enumerate() {
                let saved = view
                    .col_widths
                    .iter()
                    .find(|(id, _)| *id == columns[c].id)
                    .map(|x| x.1);
                tb = tb.column(
                    TCol::initial(saved.unwrap_or(if k == 0 { 280.0 } else { 180.0 }))
                        .at_least(80.0)
                        .clip(true),
                );
            }
            tb = tb.column(TCol::exact(44.0).resizable(false));
            tb.header(36.0, |mut h| {
                h.col(|_| {});
                for &c in &vis_cols {
                    h.col(|ui| {
                        grid(ui, true);
                        let rect = ui.max_rect();
                        head_rects.push((c, rect));
                        let col = &mut columns[c];
                        // Arrastrar la cabecera mueve la columna (el título se queda primero).
                        if c != 0 {
                            let d = ui.interact(
                                rect,
                                egui::Id::new(("col-drag", col.id)),
                                Sense::drag(),
                            );
                            if d.drag_started() {
                                egui::DragAndDrop::set_payload(&ctx, ColDrag(col.id));
                            }
                            if d.hovered() && col_drag.is_none() {
                                ui.ctx().set_cursor_icon(CursorIcon::Grab);
                            }
                        }
                        if col_drag == Some(col.id) {
                            ui.painter()
                                .rect_filled(rect, 0.0, p.accent.gamma_multiply(0.08));
                        }
                        ui.add_space(2.0);
                        let label = RichText::new(&col.name)
                            .color(p.muted)
                            .family(theme::medium())
                            .size(13.0);
                        let comp = st.comps.get(&db_id);
                        ui.scope(|ui| {
                            ghost(ui);
                            ui.spacing_mut().button_padding = Vec2::new(6.0, 4.0);
                            // Las fórmulas abren directamente su editor.
                            if col.kind == ColumnKind::Formula && c != 0 {
                                let b = ui.add(head_button(col, label.clone()));
                                head_overlay(ui, col, b.rect);
                                if b.clicked() {
                                    crate::formula_ui::request_open(ui.ctx(), col.id);
                                }
                                return;
                            }
                            let hb = head_button(col, label);
                            let m = egui::menu::menu_custom_button(ui, hb, |ui| {
                                crate::db_menus::header_menu(
                                    ui,
                                    col,
                                    c == 0,
                                    &view,
                                    &mut ops,
                                    (&mut st.new_option, &mut st.type_search),
                                    &infos,
                                    comp,
                                    &mut changed,
                                )
                            });
                            head_overlay(ui, col, m.response.rect);
                        });
                    });
                }
                h.col(|ui| {
                    grid(ui, true);
                    ui.add_space(6.0);
                    if locked {
                        return;
                    }
                    icon_menu(
                        ui,
                        icons::plus(),
                        p.muted,
                        tr("database.add_property"),
                        |ui| {
                            if let Some(k) = db_props::type_picker(ui, None, &mut st.type_search) {
                                add_col = Some(k);
                                ui.close_menu();
                            }
                        },
                    );
                });
            })
            .body(|body| {
                body.heterogeneous_rows(heights.iter().copied(), |mut trow| {
                    let ri = rows_idx[trow.index()];
                    let row = &mut rows[ri];
                    // Asa para arrastrar la fila (fuera de la cuadrícula, como en Notion).
                    trow.col(|ui| {
                        let r = ui.max_rect();
                        row_rects.push((row.id, r));
                        if !can_move_rows {
                            return;
                        }
                        let resp =
                            ui.interact(r, egui::Id::new(("row-grip", row.id)), Sense::drag());
                        let row_hover = ui.input(|i| i.pointer.hover_pos()).is_some_and(|pp| {
                            crate::theme::pointer_on(ui, pp)
                                && r.y_range().contains(pp.y)
                                && ui.clip_rect().expand2(Vec2::new(2000.0, 0.0)).contains(pp)
                        });
                        if (row_hover && row_drag.is_none()) || row_drag == Some(row.id) {
                            let c = if resp.hovered() { p.text } else { p.faint };
                            if resp.hovered() {
                                ui.painter().rect_filled(
                                    Rect::from_center_size(r.center(), Vec2::new(18.0, 24.0)),
                                    4.0,
                                    p.selected,
                                );
                            }
                            icons::paint(
                                ui,
                                icons::grip(),
                                Rect::from_center_size(r.center(), Vec2::splat(14.0)),
                                c,
                            );
                        }
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::Grab);
                        }
                        if resp.drag_started() {
                            egui::DragAndDrop::set_payload(&ctx, TableRowDrag(row.id));
                        }
                    });
                    for &c in &vis_cols {
                        trow.col(|ui| {
                            if let Some(bg) = row_bg.get(&row.id) {
                                ui.painter().rect_filled(
                                    ui.max_rect(),
                                    0.0,
                                    bg.gamma_multiply(0.6),
                                );
                            }
                            let hover = grid(ui, false);
                            if row_drag == Some(row.id) {
                                ui.painter().rect_filled(
                                    ui.max_rect(),
                                    0.0,
                                    p.accent.gamma_multiply(0.08),
                                );
                            }
                            ui.add_space(8.0);
                            let rect = ui.max_rect();
                            if c == 0 && !view.hide_icon && !row.icon.is_empty() {
                                emoji::icon(ui, &row.icon, 15.0, Sense::hover());
                                ui.add_space(4.0);
                            }
                            st.wrap_cell = columns[c].kind.wrappable() && view.wraps(columns[c].id);
                            changed |= db_props::cell(ui, db_id, &mut columns[c], row, st);
                            st.wrap_cell = false;
                            // Botón "Abrir" sobre el título al pasar el ratón, como en Notion.
                            if c == 0 && hover && row_drag.is_none() {
                                let br = Rect::from_min_size(
                                    egui::pos2(rect.right() - 80.0, rect.center().y - 12.0),
                                    Vec2::new(72.0, 24.0),
                                );
                                let b = ui.put(
                                    br,
                                    egui::Button::image_and_text(
                                        icons::img(icons::arrow_up_right(), 12.0, p.muted),
                                        RichText::new(tr("database.open"))
                                            .size(11.5)
                                            .color(p.muted)
                                            .family(theme::medium()),
                                    )
                                    .fill(p.bg)
                                    .stroke(Stroke::new(1.0, p.border))
                                    .corner_radius(4),
                                );
                                if b.clicked() {
                                    st.open_row = Some((db_id, row.id));
                                }
                            }
                        });
                    }
                    trow.col(|ui| {
                        let hover = grid(ui, false);
                        ui.add_space(8.0);
                        // El botón sigue mientras su menú está abierto: si no, al bajar hacia
                        // el menú se sale de la fila, el botón desaparece y el menú se cierra.
                        let open_id = egui::Id::new(("row-menu-open", row.id));
                        let was_open = ui.data(|d| d.get_temp::<bool>(open_id).unwrap_or(false));
                        if hover || was_open {
                            // Id propio por fila: egui guarda el estado del menú por contenedor y,
                            // si todas las filas comparten id, al pasar por el «…» de otra fila
                            // el menú salta a ella y se cierra.
                            ui.push_id(("row-more", row.id), |ui| {
                                let mut shown = false;
                                ui.menu_image_button(
                                    icons::img(icons::more(), 14.0, p.faint),
                                    |ui| {
                                        // Solo se ejecuta mientras el menú está abierto.
                                        shown = true;
                                        if icons::menu_item(
                                            ui,
                                            icons::arrow_up_right(),
                                            tr("database.open"),
                                            None,
                                        )
                                        .clicked()
                                        {
                                            st.open_row = Some((db_id, row.id));
                                            ui.close_menu();
                                        }
                                        if icons::menu_item(
                                            ui,
                                            icons::trash(),
                                            tr("database.delete_row"),
                                            Some(p.danger),
                                        )
                                        .clicked()
                                        {
                                            delete_row = Some(row.id);
                                            ui.close_menu();
                                        }
                                    },
                                );
                                ui.data_mut(|d| d.insert_temp(open_id, shown));
                            });
                        }
                    });
                });
            });
        });
    });

    // Guarda los anchos que el usuario dio a las columnas (al soltar el ratón).
    if !head_rects.is_empty() && !ctx.input(|i| i.pointer.primary_down()) {
        let mut upd: Vec<(Id, f32)> = vec![];
        for (c, r) in &head_rects {
            let id = columns[*c].id;
            let default = if *c == 0 { 280.0 } else { 180.0 };
            let cur = view
                .col_widths
                .iter()
                .find(|(i, _)| *i == id)
                .map(|x| x.1)
                .unwrap_or(default);
            if (r.width() - cur).abs() > 2.0 {
                upd.push((id, r.width().round()));
            }
        }
        if !upd.is_empty() {
            let v = &mut db.views[vi];
            for (id, w) in upd {
                match v.col_widths.iter_mut().find(|(i, _)| *i == id) {
                    Some(e) => e.1 = w,
                    None => v.col_widths.push((id, w)),
                }
            }
            changed = true;
        }
    }
    ctx.data_mut(|d| {
        d.insert_temp(
            egui::Id::new(("tbl-w", view.id)),
            head_rects
                .iter()
                .map(|(c, r)| (*c, r.width()))
                .collect::<Vec<_>>(),
        )
    });

    // Soltar una columna: se inserta delante de la cabecera bajo el puntero.
    if let Some(src) = col_drag
        && let Some(pp) = ctx.pointer_interact_pos()
    {
        let name = columns
            .iter()
            .find(|c| c.id == src)
            .map(|c| c.name.clone())
            .unwrap_or_default();
        drag_ghost(&ctx, &name);
        let movable: Vec<&(usize, Rect)> = head_rects.iter().filter(|(c, _)| *c != 0).collect();
        let bottom = row_rects.last().map(|(_, r)| r.bottom()).unwrap_or(0.0);
        let target = movable
            .iter()
            .find(|(_, r)| pp.x < r.center().x)
            .map(|(c, r)| (*c, r.left()));
        let target = target.or_else(|| movable.last().map(|(c, r)| (*c + 1, r.right())));
        if let Some((t, x)) = target
            && let Some((_, top)) = head_rects.first()
        {
            ui.painter().with_clip_rect(ctx.screen_rect()).vline(
                x,
                top.top()..=bottom.max(top.bottom()),
                Stroke::new(2.0, p.accent),
            );
            if ctx.input(|i| i.pointer.any_released())
                && let Some(s) = columns.iter().position(|c| c.id == src)
            {
                {
                    let col = columns.remove(s);
                    let t = if s < t { t - 1 } else { t }.clamp(1, columns.len());
                    columns.insert(t, col);
                    changed = true;
                }
            }
        }
        if ctx.input(|i| i.pointer.any_released()) {
            egui::DragAndDrop::clear_payload(&ctx);
        }
    }

    // Soltar una fila: se coloca encima o debajo de la fila bajo el puntero.
    if let Some(src) = row_drag
        && let Some(pp) = ctx.pointer_interact_pos()
    {
        let title = rows
            .iter()
            .find(|r| r.id == src)
            .map(|r| r.text(columns[0].id))
            .unwrap_or_default();
        drag_ghost(
            &ctx,
            if title.trim().is_empty() {
                tr("database.untitled")
            } else {
                &title
            },
        );
        let left = head_rects.first().map(|(_, r)| r.left()).unwrap_or(0.0);
        let right = head_rects.last().map(|(_, r)| r.right()).unwrap_or(0.0);
        let hit = row_rects
            .iter()
            .find(|(_, r)| pp.y < r.center().y)
            .map(|(id, r)| (*id, false, r.top()));
        let hit = hit.or_else(|| row_rects.last().map(|(id, r)| (*id, true, r.bottom())));
        if let Some((target, after, y)) = hit {
            ui.painter().with_clip_rect(ctx.screen_rect()).hline(
                left..=right,
                y,
                Stroke::new(2.0, p.accent),
            );
            if ctx.input(|i| i.pointer.any_released())
                && target != src
                && let Some(s) = rows.iter().position(|r| r.id == src)
            {
                let row = rows.remove(s);
                let t = rows
                    .iter()
                    .position(|r| r.id == target)
                    .map(|t| if after { t + 1 } else { t })
                    .unwrap_or(rows.len());
                rows.insert(t, row);
                changed = true;
            }
        }
        if ctx.input(|i| i.pointer.any_released()) {
            egui::DragAndDrop::clear_payload(&ctx);
        }
    }

    ui.add_space(2.0);
    if add_row_button(ui, tr("database.new_row")).clicked() {
        let tpl = default_template.and_then(|t| templates.iter().find(|r| r.id == t));
        rows.push(tpl.map(|t| t.instantiate()).unwrap_or_default());
        changed = true;
    }
    if view.limit > 0 && total_rows > rows_idx.len() {
        let rest = total_rows - rows_idx.len();
        let more = (view.limit as usize).min(rest);
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            if ui
                .add(
                    egui::Button::new(
                        RichText::new(crate::i18n::tr_args(
                            "database.show_more",
                            &[("more", more.to_string())],
                        ))
                        .size(12.5)
                        .color(p.muted),
                    )
                    .frame(false),
                )
                .clicked()
            {
                *st.extra_rows.entry(view.id).or_insert(0) += more;
            }
        });
    }
    if !calc_vals.is_empty() {
        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 26.0), Sense::hover());
        for (c, f, v) in &calc_vals {
            let Some(idx) = columns.iter().position(|x| x.id == *c) else {
                continue;
            };
            let Some((_, hr)) = head_rects.iter().find(|(i, _)| *i == idx) else {
                continue;
            };
            ui.painter()
                .with_clip_rect(Rect::from_x_y_ranges(hr.x_range(), r.y_range()))
                .text(
                    egui::pos2(hr.right() - 8.0, r.center().y),
                    egui::Align2::RIGHT_CENTER,
                    if v.is_empty() {
                        f.label().to_string()
                    } else {
                        format!("{}  {}", f.label(), v)
                    },
                    FontId::new(12.0, theme::medium()),
                    p.muted,
                );
        }
    }
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        ui.label(
            RichText::new(crate::i18n::tr_args(
                "database.count",
                &[("total_rows", total_rows.to_string())],
            ))
            .size(11.5)
            .color(p.faint)
            .family(theme::medium()),
        );
    });

    if let Some((k, name)) = add_col {
        let base = name.unwrap_or(k.label());
        let mut n = 1;
        let mut name = base.to_string();
        while columns.iter().any(|c| c.name == name) {
            n += 1;
            name = format!("{base} {n}");
        }
        columns.push(Column::new(&name, k));
        changed = true;
    }
    if let Some(id) = delete_row {
        rows.retain(|r| r.id != id);
        changed = true;
    }
    if !ops.is_empty() {
        changed = true;
        apply_col_ops(db, vi, ops);
    }
    changed
}

/// Filas visibles usando los valores calculados (para filtrar/ordenar por fórmulas).
pub(super) fn visible(db: &Database, st: &DbUi, view: &View) -> Vec<usize> {
    match st.comps.get(&db.id) {
        Some(c) => db.visible_rows_with(view, c),
        None => db.visible_rows(view),
    }
}

pub(super) fn col_infos(db: &Database) -> Vec<ColInfo> {
    db.columns
        .iter()
        .map(|c| (c.id, c.name.clone(), c.kind, c.relation))
        .collect()
}
