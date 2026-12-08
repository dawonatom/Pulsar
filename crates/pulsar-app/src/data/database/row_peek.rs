use super::*;

/// Pinta una portada (degradado o imagen recortada al centro, sin deformar).
pub fn paint_cover(
    ui: &Ui,
    rect: Rect,
    cover: &Cover,
    assets: &std::path::Path,
    radius: egui::CornerRadius,
) {
    match cover {
        Cover::Gradient(k) => {
            let painter = ui.painter_at(rect);
            if radius.nw > 0 || radius.ne > 0 {
                theme::paint_gradient_top_rounded(
                    &painter,
                    rect,
                    *k,
                    radius.nw.max(radius.ne) as f32,
                );
            } else {
                theme::paint_gradient(&painter, rect, *k);
            }
        }
        Cover::Image(name) => {
            let uri = format!("file://{}", assets.join(name).display());
            if !paint_image_cropped(ui, rect, uri, radius) {
                ui.painter().rect_filled(rect, radius, pal().selected);
            }
        }
    }
}

/// Dibuja una imagen recortada al centro para llenar `rect` (como object-fit: cover).
/// Devuelve false mientras no está cargada (o si falla).
pub fn paint_image_cropped(ui: &Ui, rect: Rect, uri: String, radius: egui::CornerRadius) -> bool {
    match egui::Image::new(uri).load_for_size(ui.ctx(), rect.size()) {
        Ok(egui::load::TexturePoll::Ready { texture }) => {
            let ts = texture.size;
            let scale = (rect.width() / ts.x).max(rect.height() / ts.y);
            let uv = Vec2::new(
                rect.width() / (ts.x * scale),
                rect.height() / (ts.y * scale),
            );
            let min = egui::pos2((1.0 - uv.x) / 2.0, (1.0 - uv.y) / 2.0);
            egui::Image::from_texture(egui::load::SizedTexture::new(texture.id, ts))
                .uv(Rect::from_min_size(min, uv))
                .corner_radius(radius)
                .paint_at(ui, rect);
            true
        }
        _ => false,
    }
}

/// Ventana de fila. Si la fila abierta es una plantilla, se pasa un momento a `rows`
/// para reutilizar el mismo editor y luego se devuelve a `templates`.
pub fn row_window(
    ctx: &egui::Context,
    dbs: &mut std::collections::BTreeMap<Id, Database>,
    st: &mut DbUi,
    titles: &HashMap<Id, (String, String)>,
    t: f32,
) -> RowOut {
    let Some((db_id, row_id)) = st.open_row else {
        st.row_is_template = false;
        return row_window_inner(ctx, dbs, st, titles, t);
    };
    let tpl_idx = dbs
        .get(&db_id)
        .and_then(|d| d.templates.iter().position(|r| r.id == row_id));
    st.row_is_template = tpl_idx.is_some();
    let Some(ti) = tpl_idx else {
        return row_window_inner(ctx, dbs, st, titles, t);
    };
    let db = dbs.get_mut(&db_id).unwrap();
    let tpl = db.templates.remove(ti);
    db.rows.push(tpl);
    let n = db.rows.len() - 1;
    let out = row_window_inner(ctx, dbs, st, titles, t);
    let db = dbs.get_mut(&db_id).unwrap();
    let mut back: Vec<Row> = db.rows.split_off(n.min(db.rows.len()));
    // Primero la plantilla (si no se borró); lo demás son copias hechas desde su menú.
    if !back.is_empty() {
        let at = ti.min(db.templates.len());
        for (k, r) in back.drain(..).enumerate() {
            db.templates.insert(at + k, r);
        }
    }
    out
}

/// Página de una fila en vista previa central (como Notion): título, propiedades y contenido.
pub(super) fn row_window_inner(
    ctx: &egui::Context,
    dbs: &mut std::collections::BTreeMap<Id, Database>,
    st: &mut DbUi,
    titles: &HashMap<Id, (String, String)>,
    t: f32,
) -> RowOut {
    let mut out = RowOut::default();
    let Some((db_id, row_id)) = st.open_row else {
        st.last_open = None;
        return out;
    };
    // Al abrir una fila nueva, la vista decide si se abre a pantalla completa.
    if st.last_open != Some((db_id, row_id)) {
        st.last_open = Some((db_id, row_id));
        if let Some(db) = dbs.get(&db_id) {
            st.row_full = db.views.get(db.active_view).is_some_and(|v| v.open_full);
        }
    }
    let Some(ri) = dbs
        .get(&db_id)
        .and_then(|db| db.rows.iter().position(|r| r.id == row_id))
    else {
        st.open_row = None;
        return out;
    };
    let p = pal();
    let mut changed = false;
    let mut delete = false;
    let mut duplicate = false;
    let mut close = false;

    // El contenido se edita como una nota temporal con los bloques de la fila.
    let mut note = Note::new(None);
    note.id = row_id;
    note.blocks = std::mem::take(&mut dbs.get_mut(&db_id).unwrap().rows[ri].blocks);
    let had_blocks = !note.blocks.is_empty();
    {
        let r = &dbs[&db_id].rows[ri];
        note.font = r.font;
        note.small_text = r.small_text;
        note.full_width = r.full_width;
        note.locked = r.locked;
    }
    let row_title = dbs[&db_id].rows[ri].text(dbs[&db_id].title_col());
    let mut ed = std::mem::take(&mut st.row_ed);

    let screen = ctx.screen_rect();
    let size = if st.row_full {
        screen.size() - Vec2::splat(32.0)
    } else {
        Vec2::new(
            (screen.width() - 120.0).min(960.0),
            (screen.height() - 80.0).min(screen.height() * 0.9),
        )
    };
    let frame = egui::Frame::new()
        .fill(p.bg.gamma_multiply(t))
        .stroke(Stroke::new(1.0, p.border.gamma_multiply(t)))
        .corner_radius(12)
        .shadow(egui::Shadow {
            offset: [0, 12],
            blur: 40,
            spread: 0,
            color: egui::Color32::from_black_alpha((70.0 * t) as u8),
        })
        .inner_margin(egui::Margin::same(0));
    let modal = egui::Modal::new(egui::Id::new("row-peek"))
        .frame(frame)
        .backdrop_color(egui::Color32::from_black_alpha((120.0 * t) as u8))
        .show(ctx, |ui| {
            ui.set_opacity(t);
            ui.set_width(size.x);
            ui.set_height(size.y);
            ui.spacing_mut().item_spacing.y = 0.0;
            // Barra superior: ampliar, ruta y acciones.
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.set_width(size.x - 24.0);
                        let (ic, tip) = if st.row_full {
                            (icons::minimize(), tr("database.center_preview"))
                        } else {
                            (icons::maximize(), tr("database.expand_to_full_window"))
                        };
                        if icons::button(ui, ic, 15.0, p.muted)
                            .on_hover_text(tip)
                            .clicked()
                        {
                            st.row_full = !st.row_full;
                        }
                        if let Some(db) = dbs.get(&db_id) {
                            ui.add_space(4.0);
                            let (ir, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                            emoji::paint_icon(ui, ir, &db.icon, 15.0);
                            emoji::label(
                                ui,
                                RichText::new(db.display_name()).size(13.0).color(p.muted),
                                Sense::hover(),
                            );
                            if st.row_is_template {
                                ui.label(
                                    RichText::new(format!("· {}", tr("database.template_editing")))
                                        .size(12.5)
                                        .color(p.accent)
                                        .family(theme::semibold()),
                                );
                            }
                        }
                        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                            if icons::button(ui, icons::x(), 15.0, p.muted)
                                .on_hover_text(tr("database.close_esc"))
                                .clicked()
                            {
                                close = true;
                            }
                            icon_menu(ui, icons::more(), p.muted, tr("database.more_2"), |ui| {
                                ui.set_min_width(240.0);
                                if crate::page::font_selector(ui, &mut note.font) {
                                    changed = true;
                                }
                                ui.separator();
                                if icons::menu_item(
                                    ui,
                                    icons::copy(),
                                    tr("page.copy_content"),
                                    None,
                                )
                                .clicked()
                                {
                                    ui.ctx().copy_text(format!(
                                        "{}

{}",
                                        row_title,
                                        note.plain_text()
                                    ));
                                    ui.close_menu();
                                }
                                if icons::menu_item(
                                    ui,
                                    icons::copy_plus(),
                                    tr("page.duplicate"),
                                    None,
                                )
                                .clicked()
                                {
                                    duplicate = true;
                                    ui.close_menu();
                                }
                                if icons::menu_item(
                                    ui,
                                    icons::trash(),
                                    tr("page.move_to_trash"),
                                    Some(p.danger),
                                )
                                .clicked()
                                {
                                    delete = true;
                                    ui.close_menu();
                                }
                                ui.separator();
                                changed |= crate::page::toggle_row(
                                    ui,
                                    icons::type_(),
                                    tr("page.small_text"),
                                    &mut note.small_text,
                                );
                                let full_icon = if note.full_width {
                                    icons::minimize()
                                } else {
                                    icons::maximize()
                                };
                                changed |= crate::page::toggle_row(
                                    ui,
                                    full_icon,
                                    tr("page.full_width"),
                                    &mut note.full_width,
                                );
                                ui.separator();
                                let lock_icon = if note.locked {
                                    icons::lock()
                                } else {
                                    icons::unlock()
                                };
                                changed |= crate::page::toggle_row(
                                    ui,
                                    lock_icon,
                                    tr("page.lock_page"),
                                    &mut note.locked,
                                );
                            });
                        });
                    });
                });
            const SIDE_FULL: f32 = 290.0;
            let side_t = {
                let dur = theme::anim_time(0.18);
                let id = egui::Id::new(("row-props-anim", row_id));
                if dur == 0.0 {
                    if st.row_props_open { 1.0 } else { 0.0 }
                } else {
                    egui::emath::easing::cubic_out(ui.ctx().animate_bool_with_time(
                        id,
                        st.row_props_open,
                        dur,
                    ))
                }
            };
            let side_w = SIDE_FULL * side_t;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let main_w = ui.available_width() - side_w;
                let main_h = ui.available_height();
                ui.allocate_ui_with_layout(
                    Vec2::new(main_w, main_h),
                    Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        egui::ScrollArea::vertical()
                            .id_salt(("row-peek-scroll", row_id))
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                // Portada a todo el ancho.
                                let cover_menu = egui::Id::new(("row-cover", row_id));
                                let cover = dbs.get(&db_id).and_then(|d| d.rows[ri].cover.clone());
                                let mut cover_anchor: Option<egui::Response> = None;
                                if let Some(c) = &cover {
                                    let (rect, resp) = ui.allocate_exact_size(
                                        Vec2::new(ui.available_width(), 200.0),
                                        Sense::hover(),
                                    );
                                    paint_cover(
                                        ui,
                                        rect,
                                        c,
                                        &st.asset_dir,
                                        egui::CornerRadius::ZERO,
                                    );
                                    if resp.hovered()
                                        || ui.rect_contains_pointer(rect)
                                        || ui.memory(|m| m.is_popup_open(cover_menu))
                                    {
                                        let br = Rect::from_min_size(
                                            rect.right_bottom() - Vec2::new(150.0, 40.0),
                                            Vec2::new(136.0, 28.0),
                                        );
                                        let b = ui.put(
                                            br,
                                            egui::Button::new(
                                                RichText::new(tr("database.change_cover"))
                                                    .size(12.5),
                                            )
                                            .fill(p.bg)
                                            .corner_radius(6),
                                        );
                                        if b.clicked() {
                                            ui.memory_mut(|m| m.toggle_popup(cover_menu));
                                        }
                                        cover_anchor = Some(b);
                                    }
                                }
                                let pad = if note.full_width {
                                    48.0
                                } else {
                                    ((ui.available_width() - 760.0) / 2.0).max(40.0)
                                };
                                ui.horizontal_top(|ui| {
                                    ui.add_space(pad);
                                    ui.vertical(|ui| {
                                        ui.set_width(ui.available_width() - pad);
                                        ui.spacing_mut().item_spacing.y = 6.0;
                                        if let Some(db) = dbs.get_mut(&db_id) {
                                            let title_col = db.columns[0].id;
                                            let Database { rows, .. } = db;
                                            let row = &mut rows[ri];
                                            ui.add_space(if row.cover.is_some() {
                                                12.0
                                            } else {
                                                28.0
                                            });
                                            // Icono y portada (opcionales).
                                            let pid = egui::Id::new(("row-icon", row_id));
                                            let mut add_cover = None;
                                            let anchor = if row.icon.is_empty() {
                                                ui.horizontal(|ui| {
                                                    let r = ui.add(
                                                        egui::Button::image_and_text(
                                                            icons::img(
                                                                icons::smile(),
                                                                14.0,
                                                                p.faint,
                                                            ),
                                                            RichText::new(tr("database.add_icon"))
                                                                .size(12.5)
                                                                .color(p.faint),
                                                        )
                                                        .frame(false),
                                                    );
                                                    if row.cover.is_none() {
                                                        add_cover = Some(
                                                            ui.add(
                                                                egui::Button::image_and_text(
                                                                    icons::img(
                                                                        icons::image(),
                                                                        14.0,
                                                                        p.faint,
                                                                    ),
                                                                    RichText::new(tr(
                                                                        "database.add_cover",
                                                                    ))
                                                                    .size(12.5)
                                                                    .color(p.faint),
                                                                )
                                                                .frame(false),
                                                            ),
                                                        );
                                                    }
                                                    r
                                                })
                                                .inner
                                            } else {
                                                let r = emoji::icon(
                                                    ui,
                                                    &row.icon,
                                                    54.0,
                                                    Sense::click(),
                                                );
                                                if row.cover.is_none() {
                                                    add_cover = Some(
                                                        ui.add(
                                                            egui::Button::image_and_text(
                                                                icons::img(
                                                                    icons::image(),
                                                                    14.0,
                                                                    p.faint,
                                                                ),
                                                                RichText::new(tr(
                                                                    "database.add_cover",
                                                                ))
                                                                .size(12.5)
                                                                .color(p.faint),
                                                            )
                                                            .frame(false),
                                                        ),
                                                    );
                                                }
                                                r
                                            };
                                            if let Some(ac) = add_cover
                                                && ac.clicked()
                                            {
                                                // Como en Notion: una portada al azar que luego se cambia.
                                                row.cover = Some(Cover::Gradient(
                                                    (now_ms() % theme::GRADIENTS.len() as i64)
                                                        as u8,
                                                ));
                                                changed = true;
                                            }
                                            if let Some(ca) = &cover_anchor {
                                                egui::popup_below_widget(
                                                    ui,
                                                    cover_menu,
                                                    ca,
                                                    egui::PopupCloseBehavior::CloseOnClickOutside,
                                                    |ui| {
                                                        ui.set_width(330.0);
                                                        ui.label(
                                                            RichText::new(tr("database.gradients"))
                                                                .size(12.0)
                                                                .color(p.muted),
                                                        );
                                                        egui::Grid::new(("row-grads", row_id))
                                                            .spacing([6.0, 6.0])
                                                            .show(ui, |ui| {
                                                                for k in 0..theme::GRADIENTS.len() {
                                                                    let (r, resp) = ui
                                                                        .allocate_exact_size(
                                                                            Vec2::new(58.0, 38.0),
                                                                            Sense::click(),
                                                                        );
                                                                    theme::paint_gradient(
                                                                        &ui.painter_at(r),
                                                                        r,
                                                                        k as u8,
                                                                    );
                                                                    if resp
                                                            .on_hover_cursor(
                                                                CursorIcon::PointingHand,
                                                            )
                                                            .clicked()
                                                        {
                                                            row.cover =
                                                                Some(Cover::Gradient(k as u8));
                                                            changed = true;
                                                            ui.memory_mut(|m| m.close_popup());
                                                        }
                                                                    if k % 5 == 4 {
                                                                        ui.end_row();
                                                                    }
                                                                }
                                                            });
                                                        ui.add_space(6.0);
                                                        if icons::menu_item(
                                                            ui,
                                                            icons::upload(),
                                                            tr("database.upload_image"),
                                                            None,
                                                        )
                                                        .clicked()
                                                        {
                                                            st.pick_cover = Some((db_id, row_id));
                                                            ui.memory_mut(|m| m.close_popup());
                                                        }
                                                        if icons::menu_item(
                                                            ui,
                                                            icons::trash(),
                                                            tr("database.remove_cover"),
                                                            Some(p.danger),
                                                        )
                                                        .clicked()
                                                        {
                                                            row.cover = None;
                                                            changed = true;
                                                            ui.memory_mut(|m| m.close_popup());
                                                        }
                                                    },
                                                );
                                            }
                                            if anchor.clicked() {
                                                ui.memory_mut(|m| m.toggle_popup(pid));
                                            }
                                            egui::popup_below_widget(
                                                ui,
                                                pid,
                                                &anchor,
                                                egui::PopupCloseBehavior::CloseOnClickOutside,
                                                |ui| {
                                                    if !row.icon.is_empty()
                                                        && ui
                                                            .button(tr("database.remove_icon"))
                                                            .clicked()
                                                    {
                                                        row.icon.clear();
                                                        changed = true;
                                                        ui.memory_mut(|m| m.close_popup());
                                                    }
                                                    if let Some(e) = crate::page::emoji_grid(ui) {
                                                        row.icon = e;
                                                        changed = true;
                                                        ui.memory_mut(|m| m.close_popup());
                                                    }
                                                },
                                            );
                                            ui.add_space(6.0);
                                            changed |= ui
                                                .add(
                                                    egui::TextEdit::multiline(
                                                        row.text_mut(title_col),
                                                    )
                                                    .font(FontId::new(34.0, theme::bold()))
                                                    .frame(false)
                                                    .desired_rows(1)
                                                    .hint_text(
                                                        RichText::new(tr("database.untitled"))
                                                            .color(p.faint),
                                                    )
                                                    .desired_width(f32::INFINITY),
                                                )
                                                .changed();
                                            if row.text(title_col).contains('\n') {
                                                *row.text_mut(title_col) =
                                                    row.text(title_col).replace('\n', " ");
                                            }
                                            ui.add_space(10.0);
                                            // «Ver propiedades»: abre una zona lateral con las propiedades de la fila.
                                            let label = if st.row_props_open {
                                                tr("database.hide_properties")
                                            } else {
                                                tr("database.view_properties")
                                            };
                                            if ui
                                                .add(
                                                    egui::Button::image_and_text(
                                                        icons::img(
                                                            icons::panel_open(),
                                                            13.0,
                                                            p.muted,
                                                        ),
                                                        RichText::new(label)
                                                            .size(12.5)
                                                            .color(p.muted),
                                                    )
                                                    .frame(false),
                                                )
                                                .clicked()
                                            {
                                                st.row_props_open = !st.row_props_open;
                                            }
                                            ui.add_space(12.0);
                                            ui.add(egui::Separator::default().spacing(1.0));
                                            ui.add_space(14.0);
                                        }
                                        // Contenido de la página.
                                        if !had_blocks && note.blocks.len() <= 1 {
                                            ui.label(
                                                RichText::new(tr(
                                                    "database.type_something_or_press_to",
                                                ))
                                                .size(12.5)
                                                .color(p.faint),
                                            );
                                            ui.add_space(4.0);
                                        }
                                        let asset_dir = st.asset_dir.clone();
                                        let no_previews = HashMap::new();
                                        let mut env = crate::editor::Env {
                                            titles,
                                            previews: &no_previews,
                                            databases: dbs,
                                            db_ui: st,
                                            changed_dbs: vec![],
                                            asset_dir: &asset_dir,
                                            actions: vec![],
                                        };
                                        let body_changed =
                                            crate::editor::show(ui, &mut note, &mut env, &mut ed);
                                        out.changed.extend(env.changed_dbs);
                                        out.actions.extend(
                                            env.actions.into_iter().map(|a| (db_id, row_id, a)),
                                        );
                                        // Una página vacía sin tocar no se guarda.
                                        if body_changed
                                            && (had_blocks
                                                || note.blocks.iter().any(|b| {
                                                    !b.text.is_empty() || !b.kind.is_text()
                                                }))
                                        {
                                            changed = true;
                                        }
                                        ui.add_space(80.0);
                                    });
                                });
                            });
                    },
                );
                if side_w > 1.0 {
                    let (sep, _) = ui.allocate_exact_size(Vec2::new(1.0, main_h), Sense::hover());
                    ui.painter()
                        .vline(sep.center().x, sep.y_range(), Stroke::new(1.0, p.border));
                    ui.allocate_ui_with_layout(
                        Vec2::new(side_w - 1.0, main_h),
                        Layout::top_down(egui::Align::Min),
                        |ui| {
                            let clip = ui.max_rect();
                            ui.set_clip_rect(ui.clip_rect().intersect(clip));
                            let side_w = SIDE_FULL;
                            egui::ScrollArea::vertical()
                                .id_salt(("row-props-scroll", row_id))
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.add_space(16.0);
                                    ui.horizontal(|ui| {
                                        ui.add_space(16.0);
                                        ui.label(
                                            RichText::new(tr("database.properties"))
                                                .size(12.5)
                                                .color(p.muted)
                                                .family(theme::semibold()),
                                        );
                                    });
                                    ui.add_space(8.0);
                                    let Some(db) = dbs.get_mut(&db_id) else {
                                        return;
                                    };
                                    let Database { columns, rows, .. } = db;
                                    let row = &mut rows[ri];
                                    for col in columns.iter_mut().skip(1) {
                                        ui.horizontal(|ui| {
                                            ui.add_space(16.0);
                                            ui.vertical(|ui| {
                                                ui.set_width(side_w - 40.0);
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 6.0;
                                                    let (ir, _) = ui.allocate_exact_size(
                                                        Vec2::splat(16.0),
                                                        Sense::hover(),
                                                    );
                                                    db_props::paint_col_icon(
                                                        ui,
                                                        ir.center(),
                                                        col,
                                                        14.0,
                                                        p.muted,
                                                    );
                                                    ui.label(
                                                        RichText::new(&col.name)
                                                            .size(13.0)
                                                            .color(p.muted),
                                                    );
                                                });
                                                let blank = !matches!(
                                                    col.kind,
                                                    ColumnKind::Checkbox | ColumnKind::Button
                                                ) && !col.kind.is_computed()
                                                    && row.text(col.id).trim().is_empty()
                                                    && row.tags(col.id).is_empty();
                                                if blank {
                                                    let at = ui.cursor().min;
                                                    ui.painter().text(
                                                        egui::pos2(at.x + 4.0, at.y + 16.0),
                                                        Align2::LEFT_CENTER,
                                                        tr("button_ui.empty"),
                                                        FontId::proportional(13.5),
                                                        p.faint,
                                                    );
                                                }
                                                ui.allocate_ui(
                                                    Vec2::new(side_w - 40.0, 32.0),
                                                    |ui| {
                                                        changed |=
                                                            db_props::cell(ui, db_id, col, row, st);
                                                    },
                                                );
                                            });
                                        });
                                        ui.add_space(6.0);
                                    }
                                    ui.horizontal(|ui| {
                                        ui.add_space(12.0);
                                        ui.menu_image_text_button(
                                            icons::img(icons::plus(), 13.0, p.faint),
                                            RichText::new(tr("database.add_property"))
                                                .size(13.0)
                                                .color(p.faint),
                                            |ui| {
                                                if let Some((k, name)) = db_props::type_picker(
                                                    ui,
                                                    None,
                                                    &mut st.type_search,
                                                ) {
                                                    let base = name.unwrap_or(k.label());
                                                    let mut n = 1;
                                                    let mut nm = base.to_string();
                                                    while columns.iter().any(|c| c.name == nm) {
                                                        n += 1;
                                                        nm = format!("{base} {n}");
                                                    }
                                                    columns.push(Column::new(&nm, k));
                                                    changed = true;
                                                    ui.close_menu();
                                                }
                                            },
                                        );
                                    });
                                });
                        },
                    );
                }
            });
        });
    st.row_ed = ed;
    if let Some(db) = dbs.get_mut(&db_id) {
        // Siempre se devuelven los bloques: si no, el párrafo vacío se recrearía en cada
        // cuadro con otro id y se perdería el foco (no se podía escribir).
        if let Some(row) = db.rows.get_mut(ri) {
            row.blocks = note.blocks;
            (row.font, row.small_text, row.full_width, row.locked) =
                (note.font, note.small_text, note.full_width, note.locked);
            if changed {
                row.touch();
            }
        }
        if duplicate {
            let mut copy = db.rows[ri].clone();
            copy.id = new_id();
            copy.seq = 0;
            copy.created = now_ms();
            copy.touch();
            db.rows.insert(ri + 1, copy);
            changed = true;
        }
        if delete {
            db.rows.remove(ri);
            close = true;
            changed = true;
        }
    }
    if modal.should_close() || close {
        st.open_row = None;
        st.row_full = false;
    }
    if changed {
        out.changed.push(db_id);
    }
    out
}
