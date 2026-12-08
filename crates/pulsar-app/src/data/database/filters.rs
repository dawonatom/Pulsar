use super::*;

pub(super) fn col_name(db_cols: &[Column], id: Id) -> String {
    db_cols
        .iter()
        .find(|c| c.id == id)
        .map(|c| c.name.clone())
        .unwrap_or_else(|| "?".into())
}

pub(super) fn menu_title(ui: &mut Ui, t: &str) {
    ui.add_space(2.0);
    ui.label(
        RichText::new(t)
            .size(11.5)
            .color(pal().muted)
            .family(theme::semibold()),
    );
    ui.add_space(2.0);
}

/// Iconos de la derecha (en orden inverso por el diseño derecha→izquierda).
pub(super) fn toolbar(
    ui: &mut Ui,
    db: &mut Database,
    st: &mut DbUi,
    embedded: bool,
    open_page: &mut bool,
) -> (bool, Option<ViewAct>) {
    let p = pal();
    let mut changed = false;
    let mut act = None;
    let vi = ensure_view(db);
    let n = db.views.len();
    let db_id = db.id;
    let Database {
        columns,
        views,
        locked,
        ..
    } = db;
    let view = &mut views[vi];

    // Ajustes de la vista (panel con subpáginas).
    let o = crate::view_settings::button(
        ui,
        crate::view_settings::Args {
            columns: &mut *columns,
            view: &mut *view,
            locked: &mut *locked,
            n_views: n,
            comp: st.comps.get(&db_id),
            new_opt: &mut st.new_option,
            type_search: &mut st.type_search,
        },
    );
    changed |= o.changed;
    if o.act.is_some() {
        act = o.act;
    }

    // Abrir la base incrustada como página completa.
    if embedded
        && icons::button(ui, icons::maximize(), 15.0, p.muted)
            .on_hover_text(tr("database.open_as_full_page"))
            .clicked()
    {
        *open_page = true;
    }

    // Búsqueda.
    let open = !view.search.is_empty() || st.search_open.contains(&view.id);
    if open {
        if icons::button(ui, icons::x(), 13.0, p.muted)
            .on_hover_text(tr("database.close_search"))
            .clicked()
        {
            view.search.clear();
            st.search_open.remove(&view.id);
            ui.ctx()
                .animate_bool_with_time(egui::Id::new(("search-w", view.id)), false, 0.0);
            changed = true;
        }
        // El campo se despliega con una animación corta, dentro de un recuadro.
        let w = ui
            .ctx()
            .animate_bool_with_time(egui::Id::new(("search-w", view.id)), true, 0.12)
            * 170.0;
        let r = egui::Frame::new()
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(6)
            .inner_margin(egui::Margin::symmetric(8, 3))
            .show(ui, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut view.search)
                        .desired_width(w)
                        .frame(false)
                        .hint_text(RichText::new(tr("database.type_to_search")).color(p.faint)),
                )
            })
            .inner;
        if st.search_focus {
            r.request_focus();
            st.search_focus = false;
        }
        if r.lost_focus() && view.search.is_empty() {
            st.search_open.remove(&view.id);
        }
        ui.add(icons::img(icons::search(), 15.0, p.text));
    } else if icons::button(ui, icons::search(), 15.0, p.muted)
        .on_hover_text(tr("database.search"))
        .clicked()
    {
        st.search_open.insert(view.id);
        st.search_focus = true;
    }

    // Ordenar y filtrar (azules si están activos).
    let sort_c = if view.sorts.is_empty() {
        p.muted
    } else {
        p.accent
    };
    panel_menu(
        ui,
        "sort",
        icons::sort(),
        sort_c,
        tr("database.sort"),
        |ui| {
            changed |= sort_editor(ui, columns, view);
        },
    );
    let filt_c = if view.filters.is_empty() {
        p.muted
    } else {
        p.accent
    };
    panel_menu(
        ui,
        "filter",
        icons::list_filter(),
        filt_c,
        tr("database.filter"),
        |ui| {
            changed |= filter_editor(ui, columns, view);
        },
    );
    (changed, act)
}

/// Píldoras de órdenes y filtros activos bajo la barra, como en Notion.
pub(super) fn chips(ui: &mut Ui, db: &mut Database) -> bool {
    let vi = ensure_view(db);
    let Database { columns, views, .. } = db;
    let view = &mut views[vi];
    if view.hide_chips || (view.sorts.is_empty() && view.filters.is_empty()) {
        return false;
    }
    let p = pal();
    let mut changed = false;
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
        let chip = |ui: &mut Ui,
                    icon: egui::ImageSource<'static>,
                    text: String,
                    add: &mut dyn FnMut(&mut Ui)| {
            ui.scope(|ui| {
                ghost(ui);
                let w = &mut ui.style_mut().visuals.widgets;
                w.inactive.weak_bg_fill = p.accent.gamma_multiply(0.12);
                w.hovered.weak_bg_fill = p.accent.gamma_multiply(0.2);
                w.open.weak_bg_fill = p.accent.gamma_multiply(0.2);
                for s in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
                    s.corner_radius = egui::CornerRadius::same(7);
                    s.bg_stroke = Stroke::new(1.0, p.accent.gamma_multiply(0.35));
                }
                ui.spacing_mut().button_padding = Vec2::new(9.0, 3.0);
                egui::menu::menu_custom_button(
                    ui,
                    egui::Button::image_and_text(
                        icons::img(icon, 13.0, p.accent),
                        RichText::new(format!("{text}  ▾"))
                            .color(p.accent)
                            .size(12.5)
                            .family(theme::medium()),
                    ),
                    |ui| add(ui),
                );
            });
        };
        if !view.sorts.is_empty() {
            let text = if view.sorts.len() == 1 {
                format!(
                    "{} {}",
                    col_name(columns, view.sorts[0].col),
                    if view.sorts[0].desc { "↓" } else { "↑" }
                )
            } else {
                crate::i18n::tr_n_args("database.sorts", view.sorts.len(), &[])
            };
            chip(ui, icons::sort(), text, &mut |ui| {
                changed |= sort_editor(ui, columns, view)
            });
        }
        for k in 0..view.filters.len() {
            let f = &view.filters[k];
            let mut text = format!(
                "{}: {}",
                col_name(columns, f.col),
                f.op.label().to_lowercase()
            );
            if f.op.needs_value() && !f.value.is_empty() {
                text.push_str(&format!(" {}", f.value));
            }
            chip(ui, icons::list_filter(), text, &mut |ui| {
                changed |= filter_editor(ui, columns, view)
            });
        }
        if ui
            .add(
                egui::Button::new(
                    RichText::new(tr("database.reset"))
                        .color(p.muted)
                        .size(12.5),
                )
                .frame(false),
            )
            .on_hover_cursor(CursorIcon::PointingHand)
            .clicked()
        {
            view.sorts.clear();
            view.filters.clear();
            changed = true;
        }
    });
    changed
}

pub(super) fn pick_col(
    ui: &mut Ui,
    columns: &[Column],
    target: &mut Option<Id>,
    ok: &dyn Fn(&Column) -> bool,
    none: Option<&str>,
) -> bool {
    let p = pal();
    let mut changed = false;
    if let Some(n) = none
        && ui.selectable_label(target.is_none(), n).clicked()
    {
        *target = None;
        changed = true;
    }
    for c in columns.iter().filter(|c| ok(c)) {
        let r = ui.horizontal(|ui| {
            db_props::col_icon(ui, c, 13.0, p.muted);
            ui.selectable_label(*target == Some(c.id), &c.name)
        });
        if r.inner.clicked() {
            *target = Some(c.id);
            changed = true;
        }
    }
    changed
}
