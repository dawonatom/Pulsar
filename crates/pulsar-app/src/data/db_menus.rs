//! Menú de la cabecera de una columna, al estilo de Notion: nombre editable arriba y,
//! debajo, la lista de acciones (editar, cambiar tipo, filtrar, ordenar, agrupar, calcular,
//! ocultar, mostrar como, insertar, duplicar y eliminar).

use crate::database::{ColOp, column_edit, ghost};
use crate::db_props::ColInfo;
use crate::i18n::tr;
use crate::icons;
use crate::theme::{self, pal};
use eframe::egui::{self, Color32, RichText, Stroke, Ui, Vec2};
use pulsar_core::*;

const W: f32 = 268.0;

/// Fila de acción: icono + texto y, a la derecha, un valor o la flecha de submenú.
fn button(
    icon: egui::ImageSource<'static>,
    text: &str,
    right: &str,
    color: Option<Color32>,
) -> egui::Button<'static> {
    let p = pal();
    let c = color.unwrap_or(p.text);
    let mut b = egui::Button::image_and_text(
        icons::img(icon, 15.0, color.unwrap_or(p.muted)),
        RichText::new(text).size(13.5).color(c),
    )
    .frame(true)
    .min_size(Vec2::new(W - 12.0, 30.0));
    if !right.is_empty() {
        b = b.shortcut_text(RichText::new(right).size(12.5).color(p.faint));
    }
    b
}

/// Acción simple. Devuelve true al pulsarla.
fn action(
    ui: &mut Ui,
    icon: egui::ImageSource<'static>,
    text: &str,
    color: Option<Color32>,
) -> bool {
    ui.add(button(icon, text, "", color)).clicked()
}

/// Fila que abre un submenú a la derecha (se abre al pasar el ratón). El valor actual,
/// si lo hay, se añade al texto entre paréntesis.
pub(crate) fn submenu(
    ui: &mut Ui,
    icon: egui::ImageSource<'static>,
    text: &str,
    value: &str,
    add: impl FnOnce(&mut Ui),
) {
    let p = pal();
    // El submenú de egui no dibuja icono: se reserva el hueco con espacios y se pinta encima.
    let label = if value.is_empty() {
        text.to_string()
    } else {
        format!("{text}  ·  {value}")
    };
    let r = ui.menu_button(
        RichText::new(format!("     {label}"))
            .size(13.5)
            .color(p.text),
        add,
    );
    let rect = r.response.rect;
    icons::paint(
        ui,
        icon,
        egui::Rect::from_center_size(
            egui::pos2(rect.left() + 15.5, rect.center().y),
            Vec2::splat(15.0),
        ),
        p.muted,
    );
}

fn sep(ui: &mut Ui) {
    ui.add(egui::Separator::default().spacing(5.0));
}

/// Opción dentro de un submenú: texto y marca si está activa.
fn choice(ui: &mut Ui, text: &str, on: bool) -> bool {
    let p = pal();
    let b = egui::Button::new(RichText::new(text).size(13.5).color(p.text))
        .frame(true)
        .min_size(Vec2::new(ui.available_width().max(190.0), 28.0))
        .shortcut_text(
            RichText::new(if on { "✓" } else { "" })
                .size(13.0)
                .color(p.accent),
        );
    ui.add(b).clicked()
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn header_menu(
    ui: &mut Ui,
    col: &mut Column,
    is_title: bool,
    view: &View,
    ops: &mut Vec<ColOp>,
    texts: (&mut String, &mut String),
    infos: &[ColInfo],
    comp: Option<&Computed>,
    changed: &mut bool,
) {
    let p = pal();
    let (new_opt, type_search) = texts;
    ghost(ui);
    ui.spacing_mut().button_padding = Vec2::new(8.0, 5.0);
    ui.spacing_mut().item_spacing = Vec2::new(0.0, 1.0);
    ui.set_width(W);

    // Icono de la propiedad + nombre editable.
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (r, resp) = ui.allocate_exact_size(Vec2::splat(30.0), egui::Sense::click());
        ui.painter().rect_stroke(
            r,
            6.0,
            Stroke::new(1.0, if resp.hovered() { p.accent } else { p.border }),
            egui::StrokeKind::Inside,
        );
        crate::db_props::paint_col_icon(ui, r.center(), col, 15.0, p.muted);
        let pid = ui.id().with(("col-icon", col.id));
        if resp
            .clone()
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            ui.memory_mut(|m| m.toggle_popup(pid));
        }
        egui::popup_below_widget(
            ui,
            pid,
            &resp,
            egui::PopupCloseBehavior::CloseOnClickOutside,
            |ui| {
                if !col.icon.is_empty()
                    && ui
                        .add(egui::Button::image_and_text(
                            icons::img(icons::reset(), 13.0, p.muted),
                            RichText::new(tr("db_menus.default_icon")).size(13.0),
                        ))
                        .clicked()
                {
                    col.icon.clear();
                    *changed = true;
                    ui.memory_mut(|m| m.close_popup());
                }
                if let Some(e) = crate::iconset::picker(ui, false) {
                    col.icon = e;
                    *changed = true;
                    ui.memory_mut(|m| m.close_popup());
                }
            },
        );
        egui::Frame::new()
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(6)
            .inner_margin(egui::Margin::symmetric(8, 4))
            .show(ui, |ui| {
                *changed |= ui
                    .add(
                        egui::TextEdit::singleline(&mut col.name)
                            .frame(false)
                            .font(egui::FontId::new(13.5, theme::medium()))
                            .hint_text(tr("database.property_name"))
                            .desired_width(W - 30.0 - 12.0 - 8.0 - 22.0 - 16.0),
                    )
                    .changed();
            });
    });
    ui.add_space(4.0);
    sep(ui);

    // Editar propiedad: solo si el tipo tiene ajustes (si no, el submenú quedaría vacío).
    if !is_title && has_settings(col.kind) {
        submenu(
            ui,
            icons::sliders(),
            tr("db_menus.edit_property"),
            "",
            |ui| {
                ui.set_width(300.0);
                if col.kind == ColumnKind::Relation {
                    relation_settings(ui, col, comp, changed);
                } else {
                    column_edit(
                        ui,
                        col,
                        is_title,
                        false,
                        ops,
                        (new_opt, type_search),
                        infos,
                        comp,
                        changed,
                    );
                }
            },
        );
    }
    if !is_title {
        let cur = col.kind.label();
        submenu(
            ui,
            icons::shuffle(),
            tr("db_menus.change_type"),
            cur,
            |ui| {
                if let Some((k, _)) = crate::db_props::type_picker(ui, Some(col.kind), type_search)
                {
                    if col.kind != k {
                        col.kind = k;
                        col.init_kind();
                        *changed = true;
                    }
                    ui.close_menu();
                }
            },
        );
    }
    sep(ui);

    if action(ui, icons::filter(), tr("db_menus.filter"), None) {
        ops.push(ColOp::Filter(col.id));
        ui.close_menu();
    }
    let sort = view.sorts.iter().find(|s| s.col == col.id).map(|s| s.desc);
    submenu(
        ui,
        icons::sort(),
        tr("db_menus.sort"),
        match sort {
            Some(false) => tr("db_menus.ascending"),
            Some(true) => tr("db_menus.descending"),
            None => "",
        },
        |ui| {
            if choice(ui, tr("db_menus.ascending"), sort == Some(false)) {
                ops.push(ColOp::Sort(col.id, false));
                ui.close_menu();
            }
            if choice(ui, tr("db_menus.descending"), sort == Some(true)) {
                ops.push(ColOp::Sort(col.id, true));
                ui.close_menu();
            }
        },
    );
    if col.kind.groupable() {
        let on = view.group_by == Some(col.id);
        if ui
            .add(button(
                icons::layout_grid(),
                tr("db_menus.group"),
                if on { "✓" } else { "" },
                None,
            ))
            .clicked()
        {
            ops.push(ColOp::Group(col.id));
            ui.close_menu();
        }
    }
    let cur = view.calcs.iter().find(|c| c.0 == col.id).map(|c| c.1);
    let numeric = matches!(
        col.kind,
        ColumnKind::Number | ColumnKind::Formula | ColumnKind::Rollup
    );
    submenu(
        ui,
        icons::sigma(),
        tr("db_menus.calculate"),
        cur.map(|c| c.label()).unwrap_or(""),
        |ui| {
            if choice(ui, tr("db_menus.none"), cur.is_none()) {
                ops.push(ColOp::Calc(col.id, None));
                ui.close_menu();
            }
            for f in Calc::ALL {
                if f.numeric() && !numeric {
                    continue;
                }
                if choice(ui, f.label(), cur == Some(f)) {
                    ops.push(ColOp::Calc(col.id, Some(f)));
                    ui.close_menu();
                }
            }
        },
    );
    sep(ui);

    // Ajustar el contenido (varias líneas) en vez de recortarlo; solo para texto.
    if col.kind.wrappable() {
        let on = view.wraps(col.id);
        let (ic, label) = if on {
            (icons::arrow_right_to_line(), tr("db_menus.unwrap"))
        } else {
            (icons::wrap_text(), tr("db_menus.wrap"))
        };
        if action(ui, ic, label, None) {
            ops.push(ColOp::Wrap(col.id));
            ui.close_menu();
        }
    }
    if !is_title && action(ui, icons::eye_off(), tr("db_menus.hide"), None) {
        ops.push(ColOp::Hide(col.id));
        ui.close_menu();
    }
    if col.kind == ColumnKind::Date {
        let cur = crate::db_pickers::format_name(col.date_fmt);
        submenu(ui, icons::eye(), tr("db_menus.display_as"), cur, |ui| {
            for k in 0..crate::db_pickers::FORMATS.len() as u8 {
                if choice(ui, crate::db_pickers::format_name(k), col.date_fmt == k) {
                    col.date_fmt = k;
                    *changed = true;
                    ui.close_menu();
                }
            }
        });
    }
    sep(ui);

    if !is_title && action(ui, icons::arrow_left(), tr("db_menus.insert_left"), None) {
        ops.push(ColOp::Insert(col.id, false));
        ui.close_menu();
    }
    if action(
        ui,
        icons::arrow_up_right(),
        tr("db_menus.insert_right"),
        None,
    ) {
        ops.push(ColOp::Insert(col.id, true));
        ui.close_menu();
    }
    if !is_title {
        if action(ui, icons::copy(), tr("db_menus.duplicate"), None) {
            ops.push(ColOp::Duplicate(col.id));
            ui.close_menu();
        }
        if action(ui, icons::trash(), tr("db_menus.delete"), Some(p.danger)) {
            ops.push(ColOp::Delete(col.id));
            ui.close_menu();
        }
    }
}

/// Ajustes de una relación, como en Notion: base relacionada, límite y relación bidireccional.
fn relation_settings(ui: &mut Ui, col: &mut Column, comp: Option<&Computed>, changed: &mut bool) {
    ui.set_width(300.0);
    ui.spacing_mut().button_padding = Vec2::new(8.0, 5.0);
    ui.spacing_mut().item_spacing = Vec2::new(0.0, 1.0);
    let dbs = comp.map(|c| c.all_dbs.clone()).unwrap_or_default();
    let cur = dbs
        .iter()
        .find(|d| Some(d.0) == col.relation)
        .map(|d| d.2.clone())
        .unwrap_or_else(|| tr("db_props.pick_database").to_string());
    submenu(
        ui,
        icons::database(),
        tr("db_menus.related_to"),
        &cur,
        |ui| {
            ui.set_min_width(220.0);
            for (id, icon, name) in &dbs {
                let icon = crate::emoji::as_text(icon);
                let label = if icon.is_empty() {
                    name.clone()
                } else {
                    format!("{icon}  {name}")
                };
                if choice(ui, &label, col.relation == Some(*id)) {
                    if col.relation != Some(*id) {
                        col.relation = Some(*id);
                        // La pareja de la base anterior deja de valer (la separa `sync_relations`).
                        col.rel_two_way = false;
                        *changed = true;
                    }
                    ui.close_menu();
                }
            }
        },
    );
    let lim = if col.rel_limit == 0 {
        tr("db_menus.no_limit")
    } else {
        tr("db_menus.one_page")
    };
    submenu(ui, icons::hash(), tr("db_menus.limit"), lim, |ui| {
        if choice(ui, tr("db_menus.no_limit"), col.rel_limit == 0) {
            col.rel_limit = 0;
            *changed = true;
            ui.close_menu();
        }
        if choice(ui, tr("db_menus.one_page"), col.rel_limit == 1) {
            col.rel_limit = 1;
            *changed = true;
            ui.close_menu();
        }
    });
    let two = if col.rel_two_way {
        tr("db_menus.on")
    } else {
        tr("db_menus.off")
    };
    submenu(
        ui,
        icons::arrow_up_right(),
        tr("db_menus.two_way"),
        two,
        |ui| {
            if col.relation.is_none() {
                ui.label(
                    RichText::new(tr("db_menus.pick_base_first"))
                        .size(12.5)
                        .color(pal().faint),
                );
                return;
            }
            if choice(ui, tr("db_menus.on"), col.rel_two_way) {
                col.rel_two_way = true;
                *changed = true;
                ui.close_menu();
            }
            if choice(ui, tr("db_menus.off"), !col.rel_two_way) {
                col.rel_two_way = false;
                *changed = true;
                ui.close_menu();
            }
        },
    );
}

fn has_settings(k: ColumnKind) -> bool {
    k.has_options()
        || matches!(
            k,
            ColumnKind::Relation
                | ColumnKind::Rollup
                | ColumnKind::Formula
                | ColumnKind::Button
                | ColumnKind::UniqueId
        )
}
