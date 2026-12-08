use super::*;

/// Menú de una vista: nombre, tipo, duplicar, mover y eliminar.
pub(super) fn view_menu(
    ui: &mut Ui,
    v: &mut View,
    k: usize,
    n: usize,
    changed: &mut bool,
) -> Option<ViewAct> {
    let p = pal();
    let mut act = None;
    ui.horizontal(|ui| {
        ui.add_space(4.0);
        ui.add(icons::img(view_svg(v.kind), 15.0, p.muted));
        *changed |= ui
            .add(
                egui::TextEdit::singleline(&mut v.name)
                    .desired_width(400.0)
                    .font(FontId::new(13.5, theme::medium())),
            )
            .changed();
    });
    ui.add_space(6.0);
    if let Some(kind) = view_grid(ui, Some(v.kind)) {
        act = Some(ViewAct::Retype(kind));
    }
    ui.add_space(4.0);
    ui.separator();
    if icons::menu_item(ui, icons::copy_plus(), tr("database.duplicate_view"), None).clicked() {
        act = Some(ViewAct::Duplicate);
    }
    if k > 0
        && icons::menu_item(ui, icons::chevron_left(), tr("database.move_left"), None).clicked()
    {
        act = Some(ViewAct::Left);
    }
    if k + 1 < n
        && icons::menu_item(ui, icons::chevron_right(), tr("database.move_right"), None).clicked()
    {
        act = Some(ViewAct::Right);
    }
    if n > 1
        && icons::menu_item(
            ui,
            icons::trash(),
            tr("database.delete_view"),
            Some(p.danger),
        )
        .clicked()
    {
        act = Some(ViewAct::Delete);
    }
    act
}

/// Estilo "ghost": botones sin fondo salvo al pasar el ratón o con el menú abierto.
/// Botón de la cabecera de una columna: icono del tipo (o hueco para el emoji) + nombre.
pub(super) fn head_button(col: &Column, label: RichText) -> egui::Button<'static> {
    if col.icon.is_empty() {
        egui::Button::image_and_text(icons::img(kind_svg(col.kind), 13.0, pal().muted), label)
    } else {
        // El emoji se pinta encima (head_overlay); se reserva su hueco con espacios.
        egui::Button::new(
            RichText::new(format!("     {}", col.name))
                .color(pal().muted)
                .family(theme::medium())
                .size(13.0),
        )
    }
}

pub(super) fn head_overlay(ui: &Ui, col: &Column, rect: Rect) {
    if !col.icon.is_empty() {
        db_props::paint_col_icon(
            ui,
            egui::pos2(rect.left() + 6.0 + 7.5, rect.center().y),
            col,
            13.0,
            pal().muted,
        );
    }
}

/// Botón de icono que abre un menú (filtro, orden, ajustes…).
pub(super) fn icon_menu(
    ui: &mut Ui,
    icon: egui::ImageSource<'static>,
    color: egui::Color32,
    tip: &str,
    add: impl FnOnce(&mut Ui),
) {
    ui.scope(|ui| {
        ghost(ui);
        egui::menu::menu_custom_button(ui, egui::Button::image(icons::img(icon, 15.0, color)), add)
            .response
            .on_hover_text(tip);
    });
}

/// Botón de icono que abre un panel propio (Area) bajo él. A diferencia de los menús de egui,
/// el panel no se cierra al mover el ratón hacia él: solo con un clic fuera o con Esc.
pub(super) fn panel_menu(
    ui: &mut Ui,
    key: &str,
    icon: egui::ImageSource<'static>,
    color: egui::Color32,
    tip: &str,
    add: impl FnOnce(&mut Ui),
) {
    let id = ui.id().with(("panel-menu", key));
    let open: bool = ui.data(|d| d.get_temp(id)).unwrap_or(false);
    let btn = ui
        .scope(|ui| {
            ghost(ui);
            ui.add(egui::Button::image(icons::img(icon, 15.0, color)))
        })
        .inner
        .on_hover_text(tip);
    if btn.clicked() {
        ui.data_mut(|d| d.insert_temp(id, !open));
        return;
    }
    if !open {
        return;
    }
    let area = egui::Area::new(id)
        .order(egui::Order::Foreground)
        .pivot(Align2::RIGHT_TOP)
        .fixed_pos(btn.rect.right_bottom() + Vec2::new(0.0, 4.0))
        .constrain(true)
        .show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, add);
        });
    let ctx = ui.ctx();
    let outside = ctx.input(|i| {
        i.pointer.any_pressed()
            && i.pointer
                .interact_pos()
                .is_some_and(|q| !area.response.rect.contains(q) && !btn.rect.contains(q))
    });
    // Los desplegables internos (menús de egui) viven en capas aparte: no cuentan como «fuera».
    if (outside && !ctx.memory(|m| m.any_popup_open()))
        || ctx.input(|i| i.key_pressed(egui::Key::Escape))
    {
        ui.data_mut(|d| d.insert_temp(id, false));
    }
}

pub(super) fn tab_font() -> FontId {
    FontId::new(13.5, theme::medium())
}

pub(super) fn tab_width(ui: &Ui, name: &str) -> f32 {
    ui.fonts(|f| {
        f.layout_no_wrap(name.to_string(), tab_font(), egui::Color32::WHITE)
            .size()
            .x
    }) + 32.0
}

/// Pestaña de vista: icono + nombre; la activa como píldora.
pub(super) fn view_tab(ui: &mut Ui, kind: ViewKind, name: &str, on: bool) -> egui::Response {
    let p = pal();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(tab_width(ui, name), 28.0), Sense::click());
    let fill = if on {
        Some(p.selected)
    } else if resp.hovered() {
        Some(p.hover)
    } else {
        None
    };
    if let Some(f) = fill {
        ui.painter().rect_filled(rect, 6.0, f);
    }
    let color = if on || resp.hovered() {
        p.text
    } else {
        p.muted
    };
    icons::paint(
        ui,
        view_svg(kind),
        Rect::from_center_size(
            egui::pos2(rect.left() + 14.0, rect.center().y),
            Vec2::splat(14.0),
        ),
        color,
    );
    let font = if on {
        FontId::new(13.5, theme::semibold())
    } else {
        tab_font()
    };
    ui.painter().text(
        egui::pos2(rect.left() + 27.0, rect.center().y),
        Align2::LEFT_CENTER,
        name,
        font,
        color,
    );
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// Barra de vistas estilo Notion: pestañas a la izquierda; filtro, orden, búsqueda,
/// ajustes y "Nuevo" a la derecha; debajo, las píldoras de filtros y órdenes activos.
/// Devuelve (cambiado, abrir como página).
pub(super) fn view_bar(
    ui: &mut Ui,
    db: &mut Database,
    st: &mut DbUi,
    embedded: bool,
) -> (bool, bool) {
    let p = pal();
    let mut changed = false;
    let mut open_page = false;
    let active = ensure_view(db);
    let mut act: Option<(usize, ViewAct)> = None;
    let n = db.views.len();
    let view_id = db.views[active].id;
    let searching = !db.views[active].search.is_empty() || st.search_open.contains(&view_id);

    // Espacio que necesitan los botones de la derecha; si no cabe junto a las pestañas
    // (columna estrecha), pasan a una segunda fila en vez de pisarse.
    let reserve = if searching { 410.0 } else { 230.0 } + 100.0 + if embedded { 30.0 } else { 0.0 };
    let narrow = ui.available_width() < reserve + 130.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        // Qué pestañas caben; la activa siempre se muestra.
        let budget = if narrow {
            (ui.available_width() - 70.0).max(90.0)
        } else {
            (ui.available_width() - reserve).max(130.0)
        };
        let widths: Vec<f32> = db
            .views
            .iter()
            .map(|v| tab_width(ui, &v.name) + 2.0)
            .collect();
        let mut shown: Vec<usize> = Vec::new();
        let mut used = 0.0;
        for (k, w) in widths.iter().enumerate() {
            if used + w > budget && !shown.is_empty() {
                break;
            }
            shown.push(k);
            used += w;
        }
        if !shown.contains(&active) {
            while used + widths[active] > budget && shown.len() > 1 {
                if let Some(r) = shown.pop() {
                    used -= widths[r];
                }
            }
            shown.push(active);
        }

        for &k in &shown {
            let on = k == active;
            let (kind, name) = (db.views[k].kind, db.views[k].name.clone());
            let r = view_tab(ui, kind, &name, on);
            let pid = egui::Id::new(("view-menu", db.views[k].id));
            if r.clicked() {
                if on {
                    ui.memory_mut(|m| m.toggle_popup(pid));
                } else {
                    db.active_view = k;
                    changed = true;
                }
            }
            let v = &mut db.views[k];
            egui::popup_below_widget(
                ui,
                pid,
                &r,
                egui::PopupCloseBehavior::CloseOnClickOutside,
                |ui| {
                    if let Some(a) = view_menu(ui, v, k, n, &mut changed) {
                        act = Some((k, a));
                        ui.memory_mut(|m| m.close_popup());
                    }
                },
            );
            r.context_menu(|ui| {
                if let Some(a) = view_menu(ui, v, k, n, &mut changed) {
                    act = Some((k, a));
                    ui.close_menu();
                }
            });
        }

        // Vistas que no caben.
        let hidden: Vec<usize> = (0..n).filter(|k| !shown.contains(k)).collect();
        if !hidden.is_empty() {
            ui.scope(|ui| {
                ghost(ui);
                egui::menu::menu_custom_button(
                    ui,
                    egui::Button::new(
                        RichText::new(crate::i18n::tr_args(
                            "database.more",
                            &[("n0", (hidden.len()).to_string())],
                        ))
                        .color(p.muted)
                        .size(13.0),
                    ),
                    |ui| {
                        ui.set_min_width(200.0);
                        for &k in &hidden {
                            if icons::menu_item(
                                ui,
                                view_svg(db.views[k].kind),
                                &db.views[k].name,
                                None,
                            )
                            .clicked()
                            {
                                db.active_view = k;
                                changed = true;
                                ui.close_menu();
                            }
                        }
                    },
                );
            });
        }

        // "+" solo con el ratón sobre la base (o con su menú abierto), como en Notion.
        let ctx = ui.ctx().clone();
        let pass = ctx.cumulative_pass_nr();
        let flag = egui::Id::new(("add-view-open", db.id));
        let area: Option<Rect> = ctx.data(|d| d.get_temp(area_id(db.id)));
        let over = ctx.pointer_hover_pos().is_some_and(|pp| {
            crate::theme::pointer_on(ui, pp) && area.is_some_and(|a| a.expand(6.0).contains(pp))
        });
        let open = ctx
            .data(|d| d.get_temp::<u64>(flag))
            .is_some_and(|f| f + 2 >= pass);
        if over || open {
            icon_menu(
                ui,
                icons::plus(),
                p.muted,
                tr("database.add_a_view"),
                |ui| {
                    ctx.data_mut(|d| d.insert_temp(flag, pass));
                    if let Some(kind) = view_grid(ui, None) {
                        let mut v = new_view(db, kind);
                        v.name = unique_view_name(db, kind);
                        db.views.push(v);
                        db.active_view = db.views.len() - 1;
                        changed = true;
                        ui.close_menu();
                    }
                },
            );
        }

        if !narrow {
            let (c, a) = bar_right(ui, db, st, embedded, &mut open_page);
            changed |= c;
            if a.is_some() {
                act = a;
            }
        }
    });
    if narrow {
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            let (c, a) = bar_right(ui, db, st, embedded, &mut open_page);
            changed |= c;
            if a.is_some() {
                act = a;
            }
        });
    }

    if let Some((k, a)) = act {
        apply_view_act(db, k, a);
        changed = true;
    }
    changed |= chips(ui, db);
    ui.add_space(6.0);
    (changed, open_page)
}

/// Botones de la derecha de la barra de vistas: filtro, orden, búsqueda… y "Nuevo".
pub(super) fn bar_right(
    ui: &mut Ui,
    db: &mut Database,
    st: &mut DbUi,
    embedded: bool,
    open_page: &mut bool,
) -> (bool, Option<(usize, ViewAct)>) {
    let mut changed = false;
    let mut act = None;
    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        changed |= new_button(ui, db, st);
        ui.add_space(6.0);
        let (c, a) = toolbar(ui, db, st, embedded, open_page);
        changed |= c;
        if let Some(a) = a {
            act = Some((db.active_view, a));
        }
    });
    (changed, act)
}

/// Rectángulo de la base del cuadro anterior (para mostrar controles al pasar el ratón).
pub(super) fn area_id(db: Id) -> egui::Id {
    egui::Id::new(("db-area", db))
}

pub(super) enum NewAct {
    New { top: bool, open: bool },
    From(Option<Id>),
    NewTemplate,
    Edit(Id),
    Duplicate(Id),
    SetDefault(Option<Id>),
    Delete(Id),
}

/// Botón azul "Nuevo" con desplegable de plantillas.
pub(super) fn new_button(ui: &mut Ui, db: &mut Database, st: &mut DbUi) -> bool {
    let p = pal();
    let blue = egui::Color32::from_rgb(0x23, 0x83, 0xE2);
    let white = egui::Color32::WHITE;
    let mut pending: Option<NewAct> = None;
    let menu_id = egui::Id::new(("tpl-menu", db.id));
    let open: bool = ui.data(|d| d.get_temp(menu_id)).unwrap_or(false);
    let mut arrow: Option<egui::Response> = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.spacing_mut().button_padding = Vec2::new(8.0, 4.0);
        let w = &mut ui.style_mut().visuals.widgets;
        for s in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
            s.bg_stroke = Stroke::NONE;
            s.expansion = 0.0;
        }
        // En diseño derecha→izquierda, primero la flecha y luego el texto.
        let right = egui::CornerRadius::same(6);
        let a = ui.add(
            egui::Button::image(icons::img(icons::chevron_down(), 17.0, white))
                .fill(blue)
                .corner_radius(right)
                .min_size(Vec2::new(28.0, 30.0)),
        );
        if a.clicked() {
            ui.data_mut(|d| d.insert_temp(menu_id, !open));
        }
        arrow = Some(a);
        let left = egui::CornerRadius::same(6);
        let r = ui.add(
            egui::Button::new(
                RichText::new(tr("database.new"))
                    .color(white)
                    .family(theme::semibold())
                    .size(13.5),
            )
            .fill(blue)
            .corner_radius(left)
            .min_size(Vec2::new(0.0, 30.0)),
        );
        if r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            pending = Some(NewAct::New {
                top: false,
                open: true,
            });
        }
    });
    if let (true, Some(arrow)) = (open, arrow) {
        let area = egui::Area::new(menu_id)
            .order(egui::Order::Foreground)
            .pivot(Align2::RIGHT_TOP)
            .fixed_pos(arrow.rect.right_bottom() + Vec2::new(0.0, 4.0))
            .constrain(true)
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_width(280.0);
                    ui.spacing_mut().item_spacing.y = 1.0;
                    if icons::menu_item(ui, icons::plus(), tr("database.new_entry"), None).clicked()
                    {
                        pending = Some(NewAct::New {
                            top: false,
                            open: true,
                        });
                    }
                    if icons::menu_item(
                        ui,
                        icons::arrow_up(),
                        tr("database.new_entry_at_the_top"),
                        None,
                    )
                    .clicked()
                    {
                        pending = Some(NewAct::New {
                            top: true,
                            open: true,
                        });
                    }
                    if icons::menu_item(ui, icons::list(), tr("database.add_without_opening"), None)
                        .clicked()
                    {
                        pending = Some(NewAct::New {
                            top: false,
                            open: false,
                        });
                    }
                    ui.separator();
                    menu_title(
                        ui,
                        &tr("database.templates_of").replace("{}", db.display_name()),
                    );
                    egui::ScrollArea::vertical()
                        .max_height(320.0)
                        .show(ui, |ui| {
                            template_rows(ui, db, st, &mut pending);
                        });
                    ui.separator();
                    if icons::menu_item(ui, icons::plus(), tr("database.new_template"), None)
                        .clicked()
                    {
                        pending = Some(NewAct::NewTemplate);
                    }
                });
            });
        let ctx = ui.ctx();
        let outside = ctx.input(|i| {
            i.pointer.any_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|q| !area.response.rect.contains(q) && !arrow.rect.contains(q))
        });
        if outside || ctx.input(|i| i.key_pressed(egui::Key::Escape)) || pending.is_some() {
            ui.data_mut(|d| d.insert_temp(menu_id, false));
            st.tpl_actions = None;
        }
    }
    let Some(act) = pending else { return false };
    match act {
        NewAct::New { top, open } => {
            let row = db.new_row();
            if open {
                st.open_row = Some((db.id, row.id));
            }
            if top {
                db.rows.insert(0, row);
            } else {
                db.rows.push(row);
            }
        }
        NewAct::From(t) => {
            let row = db.new_row_from(t);
            st.open_row = Some((db.id, row.id));
            db.rows.push(row);
        }
        NewAct::NewTemplate => {
            let id = db.add_template();
            st.open_row = Some((db.id, id));
        }
        NewAct::Edit(id) => st.open_row = Some((db.id, id)),
        NewAct::Duplicate(id) => {
            db.duplicate_template(id);
        }
        NewAct::SetDefault(t) => db.default_template = t,
        NewAct::Delete(id) => {
            db.delete_template(id);
            if st.open_row == Some((db.id, id)) {
                st.open_row = None;
            }
        }
    }
    let _ = p;
    true
}

/// Fila de una plantilla en el menú: clic = crear con ella; «…» = sus acciones.
#[allow(clippy::too_many_arguments)]
pub(super) fn template_row(
    ui: &mut Ui,
    db: &Database,
    st: &mut DbUi,
    key: Option<Id>,
    icon: &str,
    name: &str,
    is_default: bool,
    pending: &mut Option<NewAct>,
) {
    let p = pal();
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::click());
    let more_rect = Rect::from_center_size(
        egui::pos2(rect.right() - 16.0, rect.center().y),
        Vec2::splat(24.0),
    );
    let more = ui.interact(more_rect, ui.id().with(("tpl-more", key)), Sense::click());
    if resp.hovered() || more.hovered() {
        ui.painter().rect_filled(rect, 4.0, p.hover);
    }
    let (ir, _) = (
        Rect::from_center_size(
            egui::pos2(rect.left() + 16.0, rect.center().y),
            Vec2::splat(16.0),
        ),
        (),
    );
    if icon.is_empty() {
        icons::paint(ui, icons::file_text(), ir, p.muted);
    } else {
        emoji::paint_icon(ui, ir, icon, 14.0);
    }
    let name_x = rect.left() + 32.0;
    let galley_w = rect.right() - name_x - 36.0;
    let shown = ui.fonts(|f| {
        f.layout(
            name.to_string(),
            FontId::proportional(13.5),
            p.text,
            galley_w,
        )
    });
    let mut y = rect.center().y - 8.0;
    if is_default {
        y = rect.center().y - 14.0;
    }
    ui.painter()
        .with_clip_rect(Rect::from_min_max(
            egui::pos2(name_x, rect.top()),
            egui::pos2(name_x + galley_w, rect.bottom()),
        ))
        .galley(egui::pos2(name_x, y.max(rect.top() + 2.0)), shown, p.text);
    if is_default {
        ui.painter().text(
            egui::pos2(name_x, rect.center().y + 8.0),
            Align2::LEFT_CENTER,
            tr("database.template_default"),
            FontId::proportional(11.0),
            p.faint,
        );
    }
    icons::paint(
        ui,
        icons::more(),
        Rect::from_center_size(more_rect.center(), Vec2::splat(15.0)),
        p.muted,
    );
    if more.clicked() {
        st.tpl_actions = if st.tpl_actions == Some(key) {
            None
        } else {
            Some(key)
        };
    } else if resp.clicked() {
        *pending = Some(NewAct::From(key));
    }
    let _ = db;
}

pub(super) fn template_rows(
    ui: &mut Ui,
    db: &Database,
    st: &mut DbUi,
    pending: &mut Option<NewAct>,
) {
    let p = pal();
    let default = db.default_template;
    // «Vacía» siempre está primera.
    let mut entries: Vec<(Option<Id>, String, String)> =
        vec![(None, String::new(), tr("database.template_empty").into())];
    for t in &db.templates {
        entries.push((Some(t.id), t.icon.clone(), db.template_name(t)));
    }
    for (key, icon, name) in entries {
        let is_default = default == key;
        template_row(ui, db, st, key, &icon, &name, is_default, pending);
        if st.tpl_actions == Some(key) {
            ui.indent(("tpl-actions", key), |ui| {
                if let Some(id) = key {
                    if icons::menu_item(ui, icons::file_text(), tr("database.template_edit"), None)
                        .clicked()
                    {
                        *pending = Some(NewAct::Edit(id));
                    }
                    if icons::menu_item(
                        ui,
                        icons::copy_plus(),
                        tr("database.template_duplicate"),
                        None,
                    )
                    .clicked()
                    {
                        *pending = Some(NewAct::Duplicate(id));
                    }
                }
                if !is_default
                    && icons::menu_item(
                        ui,
                        icons::check(),
                        tr("database.template_set_default"),
                        None,
                    )
                    .clicked()
                {
                    *pending = Some(NewAct::SetDefault(key));
                }
                if let Some(id) = key
                    && icons::menu_item(
                        ui,
                        icons::trash(),
                        tr("database.template_delete"),
                        Some(p.danger),
                    )
                    .clicked()
                {
                    *pending = Some(NewAct::Delete(id));
                }
            });
        }
    }
}
