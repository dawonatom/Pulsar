//! Propiedades de bases de datos: iconos, selector de tipo (agrupado y con buscador),
//! editores de celda para cada tipo y configuración de relación, rollup, fórmula, botón e ID.

use crate::database::DbUi;
use crate::i18n::tr;
use crate::icons;
use crate::theme::{self, pal};
use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontId, Rect, RichText, Sense, Stroke, Ui, Vec2,
};
use pulsar_core::*;

/// Icono Lucide de cada tipo de propiedad.
pub fn kind_svg(k: ColumnKind) -> egui::ImageSource<'static> {
    match k {
        ColumnKind::Text => icons::align_left(),
        ColumnKind::Number => icons::hash(),
        ColumnKind::Date => icons::calendar(),
        ColumnKind::Checkbox => icons::check_square(),
        ColumnKind::Select => icons::circle_dot(),
        ColumnKind::MultiSelect => icons::list(),
        ColumnKind::Status => icons::status(),
        ColumnKind::Url => icons::link(),
        ColumnKind::Person => icons::users(),
        ColumnKind::Files => icons::paperclip(),
        ColumnKind::Phone => icons::phone(),
        ColumnKind::Email => icons::at(),
        ColumnKind::Relation => icons::arrow_up_right(),
        ColumnKind::Rollup => icons::search(),
        ColumnKind::Formula => icons::sigma(),
        ColumnKind::Button => icons::button_click(),
        ColumnKind::UniqueId => icons::id_card(),
        ColumnKind::Place => icons::map_pin(),
        ColumnKind::CreatedTime => icons::clock(),
        ColumnKind::EditedTime => icons::history(),
        ColumnKind::CreatedBy => icons::user_plus(),
        ColumnKind::EditedBy => icons::user_pen(),
    }
}

/// Icono de una propiedad como widget: el propio (emoji) si lo tiene, si no el de su tipo.
pub fn col_icon(ui: &mut Ui, c: &Column, size: f32, color: Color32) -> egui::Response {
    if c.icon.is_empty() {
        ui.add(icons::img(kind_svg(c.kind), size, color))
    } else {
        crate::emoji::icon(ui, &c.icon, size, Sense::hover())
    }
}

/// Pinta el icono de una propiedad centrado en `center`.
pub fn paint_col_icon(ui: &Ui, center: egui::Pos2, c: &Column, size: f32, color: Color32) {
    let rect = Rect::from_center_size(center, Vec2::splat(size));
    if c.icon.is_empty() {
        icons::paint(ui, kind_svg(c.kind), rect, color);
    } else if let Some((name, _)) = crate::iconset::parse_lucide(&c.icon) {
        // Las propiedades no llevan color propio: usan el de la interfaz.
        crate::iconset::paint_lucide(ui, rect, name, color);
    } else {
        crate::emoji::paint_icon(ui, rect, &c.icon, size);
    }
}

/// Atajos sugeridos (como la sección "Skills" de Notion): tipo + nombre listo.
fn suggested() -> [(ColumnKind, &'static str); 4] {
    [
        (ColumnKind::Text, tr("db_props.description")),
        (ColumnKind::Files, tr("db_props.files")),
        (ColumnKind::Date, tr("db_props.due_date")),
        (ColumnKind::Person, tr("db_props.assignee")),
    ]
}

/// Selector de tipo de propiedad: buscador + rejilla de dos columnas por categorías.
/// Devuelve el tipo elegido y, si es una sugerencia, el nombre propuesto.
pub fn type_picker(
    ui: &mut Ui,
    current: Option<ColumnKind>,
    search: &mut String,
) -> Option<(ColumnKind, Option<&'static str>)> {
    let p = pal();
    let mut out = None;
    ui.set_width(340.0);
    ui.horizontal(|ui| {
        ui.add_space(6.0);
        ui.label(
            RichText::new(tr("db_props.property_type"))
                .size(12.0)
                .color(p.muted)
                .family(theme::semibold()),
        );
    });
    ui.horizontal(|ui| {
        ui.add_space(4.0);
        ui.add(icons::img(icons::search(), 13.0, p.faint));
        ui.add(
            egui::TextEdit::singleline(search)
                .hint_text(tr("db_props.search_type"))
                .frame(false)
                .desired_width(f32::INFINITY),
        );
    });
    ui.add(egui::Separator::default().spacing(6.0));
    let q = search.trim().to_lowercase();
    let item = |ui: &mut Ui, icon: egui::ImageSource<'static>, label: &str, on: bool| -> bool {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(162.0, 30.0), Sense::click());
        if resp.hovered() || on {
            ui.painter().rect_filled(rect, 6.0, p.selected);
        }
        icons::paint(
            ui,
            icon,
            Rect::from_center_size(
                egui::pos2(rect.left() + 16.0, rect.center().y),
                Vec2::splat(15.0),
            ),
            p.muted,
        );
        ui.painter().text(
            egui::pos2(rect.left() + 34.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(13.5),
            p.text,
        );
        resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
    };
    egui::ScrollArea::vertical()
        .max_height(470.0)
        .show(ui, |ui| {
            let mut any = false;
            for (k, (group, kinds)) in ColumnKind::GROUPS.iter().enumerate() {
                let list: Vec<ColumnKind> = kinds
                    .iter()
                    .copied()
                    .filter(|t| q.is_empty() || t.label().to_lowercase().contains(&q))
                    .collect();
                if list.is_empty() {
                    continue;
                }
                any = true;
                if k > 0 && q.is_empty() {
                    ui.add(egui::Separator::default().spacing(8.0));
                }
                if !q.is_empty() || k > 0 {
                    ui.horizontal(|ui| {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(tr(group))
                                .size(11.5)
                                .color(p.faint)
                                .family(theme::semibold()),
                        );
                    });
                }
                egui::Grid::new(("types", k))
                    .spacing([4.0, 2.0])
                    .show(ui, |ui| {
                        for (n, t) in list.iter().enumerate() {
                            if item(ui, kind_svg(*t), t.label(), current == Some(*t)) {
                                out = Some((*t, None));
                            }
                            if n % 2 == 1 {
                                ui.end_row();
                            }
                        }
                    });
            }
            let sugg: Vec<_> = suggested()
                .into_iter()
                .filter(|(_, n)| q.is_empty() || n.to_lowercase().contains(&q))
                .collect();
            if current.is_none() && !sugg.is_empty() {
                any = true;
                ui.add(egui::Separator::default().spacing(8.0));
                ui.horizontal(|ui| {
                    ui.add_space(6.0);
                    ui.add(icons::img(icons::sparkles(), 12.0, p.faint));
                    ui.label(
                        RichText::new(tr("db_props.suggestions"))
                            .size(11.5)
                            .color(p.faint)
                            .family(theme::semibold()),
                    );
                });
                egui::Grid::new("types-sugg")
                    .spacing([4.0, 2.0])
                    .show(ui, |ui| {
                        for (n, (t, name)) in sugg.iter().enumerate() {
                            if item(ui, kind_svg(*t), name, false) {
                                out = Some((*t, Some(*name)));
                            }
                            if n % 2 == 1 {
                                ui.end_row();
                            }
                        }
                    });
            }
            if !any {
                ui.label(RichText::new(tr("db_props.no_type_matches")).color(p.muted));
            }
        });
    if out.is_some() {
        search.clear();
    }
    out
}

/// Codifica un texto para una URL (para enlaces de lugares).
pub fn url_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            b' ' => "+".into(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Enlace para abrir un lugar en el mapa.
pub fn map_url(place: &str) -> String {
    format!(
        "https://www.openstreetmap.org/search?query={}",
        url_encode(place.trim())
    )
}

/// Pastilla de persona: círculo con la inicial + nombre.
pub fn person_pill(ui: &mut Ui, name: &str, color: u8) -> egui::Response {
    let p = pal();
    let (bg, fg) = theme::tag_colors(color);
    let galley = ui
        .painter()
        .layout_no_wrap(name.to_string(), FontId::proportional(13.0), p.text);
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(galley.size().x + 28.0, 22.0), Sense::hover());
    let c = egui::pos2(rect.left() + 10.0, rect.center().y);
    ui.painter().circle_filled(c, 9.0, bg);
    let initial: String = name
        .chars()
        .next()
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_default();
    ui.painter().text(
        c,
        Align2::CENTER_CENTER,
        initial,
        FontId::new(10.5, theme::semibold()),
        fg,
    );
    ui.painter().galley(
        egui::pos2(rect.left() + 24.0, rect.center().y - galley.size().y / 2.0),
        galley,
        p.text,
    );
    resp
}

/// Botón pequeño de icono dentro de una celda (abrir enlace, llamar, etc.).
fn mini(ui: &mut Ui, src: egui::ImageSource<'static>, tip: &str) -> bool {
    icons::button(ui, src, 13.0, pal().muted)
        .on_hover_text(tip)
        .clicked()
}

/// Texto plano de una propiedad (tarjetas, listas, gráficos).
pub fn plain(db: &Database, col: &Column, row: &Row, comp: Option<&Computed>) -> String {
    match col.kind {
        ColumnKind::Formula | ColumnKind::Rollup | ColumnKind::Relation => comp
            .and_then(|c| c.get(row.id, col.id))
            .unwrap_or_default()
            .to_string(),
        ColumnKind::UniqueId => {
            if col.prefix.is_empty() {
                row.seq.to_string()
            } else {
                format!("{}-{}", col.prefix, row.seq)
            }
        }
        ColumnKind::CreatedTime => fmt_ms(row.created, true),
        ColumnKind::EditedTime => fmt_ms(row.edited(), true),
        ColumnKind::CreatedBy | ColumnKind::EditedBy => user_name(),
        ColumnKind::Checkbox => {
            if row.text(col.id) == "true" {
                format!("✓ {}", col.name)
            } else {
                String::new()
            }
        }
        ColumnKind::Files => {
            let n = row.tags(col.id).len();
            if n == 0 {
                String::new()
            } else {
                crate::i18n::tr_n_args("db_props.files_2", n, &[])
            }
        }
        ColumnKind::Button => String::new(),
        ColumnKind::Date => {
            crate::db_pickers::fmt_val(&DateVal::parse(&row.text(col.id)), col.date_fmt)
        }
        _ => {
            let _ = db;
            row.text(col.id)
        }
    }
}

/// Editor de una celda según el tipo de columna. Devuelve true si cambió.
pub fn cell(ui: &mut Ui, db_id: Id, col: &mut Column, row: &mut Row, st: &mut DbUi) -> bool {
    let changed = cell_inner(ui, db_id, col, row, st);
    if changed {
        row.touch();
    }
    changed
}

fn cell_inner(ui: &mut Ui, db_id: Id, col: &mut Column, row: &mut Row, st: &mut DbUi) -> bool {
    let p = pal();
    let mut changed = false;
    let wrap = st.wrap_cell;
    fn text_edit(s: &mut String, color: Option<Color32>, wrap: bool) -> egui::TextEdit<'_> {
        let mut te = if wrap {
            egui::TextEdit::multiline(s).desired_rows(1)
        } else {
            egui::TextEdit::singleline(s)
        }
        .frame(false)
        .desired_width(f32::INFINITY);
        if let Some(c) = color {
            te = te.text_color(c);
        }
        te
    }
    match col.kind {
        ColumnKind::Text => {
            changed |= ui
                .add(text_edit(row.text_mut(col.id), None, wrap))
                .changed();
        }
        ColumnKind::Number => {
            let s = row.text_mut(col.id);
            let bad = !s.trim().is_empty() && s.trim().parse::<f64>().is_err();
            changed |= ui
                .add(text_edit(s, bad.then_some(p.danger), false))
                .changed();
        }
        ColumnKind::Url | ColumnKind::Email | ColumnKind::Phone | ColumnKind::Place => {
            let s = row.text_mut(col.id);
            ui.horizontal(|ui| {
                if !s.trim().is_empty() {
                    let (icon, tip, url) = match col.kind {
                        ColumnKind::Url => (
                            icons::external(),
                            tr("db_props.open_link"),
                            if s.contains("://") {
                                s.clone()
                            } else {
                                format!("https://{s}")
                            },
                        ),
                        ColumnKind::Email => (
                            icons::at(),
                            tr("db_props.write_email"),
                            format!("mailto:{}", s.trim()),
                        ),
                        ColumnKind::Phone => (
                            icons::phone(),
                            tr("db_props.call"),
                            format!("tel:{}", s.trim().replace(' ', "")),
                        ),
                        _ => (icons::map_pin(), tr("db_props.view_on_map"), map_url(s)),
                    };
                    if mini(ui, icon, tip) {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                    }
                }
                let color = (col.kind != ColumnKind::Place).then_some(p.accent);
                changed |= ui.add(text_edit(s, color, wrap)).changed();
            });
        }
        ColumnKind::Checkbox => {
            let v = row.bool_mut(col.id);
            let (r, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
            let bx = Rect::from_center_size(r.center(), Vec2::splat(16.0));
            if *v {
                ui.painter().rect_filled(bx, 4.0, p.accent);
                icons::paint(ui, icons::check(), bx.shrink(2.0), Color32::WHITE);
            } else {
                ui.painter().rect_stroke(
                    bx,
                    4.0,
                    Stroke::new(1.5, if resp.hovered() { p.text } else { p.faint }),
                    egui::StrokeKind::Inside,
                );
            }
            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                *v = !*v;
                changed = true;
            }
        }
        ColumnKind::Date => {
            let pid = ui.make_persistent_id(("date", row.id, col.id));
            let mut fmt = col.date_fmt;
            let s = row.text_mut(col.id);
            if crate::db_pickers::date_cell(ui, pid, s, &mut fmt) {
                changed = true;
            }
            if fmt != col.date_fmt {
                col.date_fmt = fmt;
            }
        }
        ColumnKind::Select | ColumnKind::Status | ColumnKind::MultiSelect | ColumnKind::Person => {
            changed |= select_cell(ui, db_id, col, row, st);
        }
        ColumnKind::Files => {
            ui.horizontal(|ui| {
                let files = row.tags(col.id);
                let mut remove = None;
                for f in &files {
                    let base = f.rsplit('/').next().unwrap_or(f);
                    let short: String = if base.chars().count() > 20 {
                        base.chars().take(18).chain(['…']).collect()
                    } else {
                        base.to_string()
                    };
                    let r = ui.add(
                        egui::Button::image_and_text(
                            icons::img(icons::paperclip(), 11.0, p.muted),
                            RichText::new(short).size(12.0),
                        )
                        .fill(p.hover)
                        .corner_radius(4),
                    );
                    if r.clicked() {
                        st.open_path = Some(st.asset_dir.join(f));
                    }
                    r.context_menu(|ui| {
                        if icons::menu_item(ui, icons::x(), tr("db_props.remove_file"), None)
                            .clicked()
                        {
                            remove = Some(f.clone());
                            ui.close_menu();
                        }
                    });
                }
                if let Some(f) = remove {
                    row.tags_mut(col.id).retain(|x| *x != f);
                    changed = true;
                }
                if icons::button(ui, icons::plus(), 12.0, p.faint)
                    .on_hover_text(tr("db_props.add_files"))
                    .clicked()
                {
                    st.pick_files = Some((db_id, row.id, col.id));
                }
            });
        }
        ColumnKind::Relation => changed |= relation_cell(ui, db_id, col, row, st),
        ColumnKind::Formula | ColumnKind::Rollup => {
            let comp = st.comps.get(&db_id);
            if let Some(err) = comp.and_then(|c| c.errors.get(&(row.id, col.id))) {
                ui.add(icons::img(icons::x(), 12.0, p.danger));
                ui.label(
                    RichText::new(tr("db_props.error"))
                        .size(12.5)
                        .color(p.danger),
                )
                .on_hover_text(err);
            } else {
                let v = comp.and_then(|c| c.get(row.id, col.id)).unwrap_or("");
                match v {
                    "true" => {
                        ui.add(icons::img(icons::check(), 14.0, p.accent));
                    }
                    "false" => {
                        ui.label(RichText::new("—").color(p.faint));
                    }
                    _ => match comp.and_then(|c| c.get_styled(row.id, col.id)) {
                        Some(s) => {
                            ui.label(crate::formula_ui::styled_job(s, 13.5, p.text));
                        }
                        None => {
                            ui.add(egui::Label::new(RichText::new(v).size(13.5)).wrap_mode(
                                if wrap {
                                    egui::TextWrapMode::Wrap
                                } else {
                                    egui::TextWrapMode::Truncate
                                },
                            ));
                        }
                    },
                }
            }
        }
        ColumnKind::Button => {
            let label = col
                .button
                .as_ref()
                .map(|b| b.label.clone())
                .filter(|l| !l.trim().is_empty())
                .unwrap_or_else(|| col.name.clone());
            let r = ui.add(
                egui::Button::image_and_text(
                    icons::img(icons::button_click(), 12.0, p.muted),
                    RichText::new(label).size(12.5),
                )
                .fill(p.bg)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(5),
            );
            if r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                st.button_press = Some((db_id, row.id, col.id));
            }
        }
        ColumnKind::UniqueId => {
            let t = if col.prefix.is_empty() {
                row.seq.to_string()
            } else {
                format!("{}-{}", col.prefix, row.seq)
            };
            ui.label(
                RichText::new(t)
                    .size(13.0)
                    .color(p.muted)
                    .family(egui::FontFamily::Monospace),
            );
        }
        ColumnKind::CreatedTime | ColumnKind::EditedTime => {
            let ms = if col.kind == ColumnKind::CreatedTime {
                row.created
            } else {
                row.edited()
            };
            ui.label(RichText::new(theme_date(ms)).size(13.0).color(p.muted));
        }
        ColumnKind::CreatedBy | ColumnKind::EditedBy => {
            person_pill(ui, &user_name(), 5);
        }
    }
    changed
}

/// "2026-12-04" → "4 dic 2026" (acepta también fechas con hora, rango o recordatorio).
pub fn pretty_date(s: &str) -> String {
    let v = DateVal::parse(s);
    if v.is_empty() {
        return s.to_string();
    }
    crate::db_pickers::fmt_val(&v, 0)
}

/// Fecha legible: "6 dic 2026, 17:20".
pub fn theme_date(ms: i64) -> String {
    use chrono::TimeZone;
    const M: [&str; 12] = [
        "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sept", "oct", "nov", "dic",
    ];
    match chrono::Local.timestamp_millis_opt(ms).single() {
        Some(d) => {
            use chrono::{Datelike, Timelike};
            format!(
                "{} {} {}, {:02}:{:02}",
                d.day(),
                M[d.month0() as usize],
                d.year(),
                d.hour(),
                d.minute()
            )
        }
        None => String::new(),
    }
}

fn relation_cell(ui: &mut Ui, db_id: Id, col: &mut Column, row: &mut Row, st: &mut DbUi) -> bool {
    let p = pal();
    let Some(target) = col.relation else {
        ui.label(
            RichText::new(tr("db_props.pick_a_database_in_the"))
                .size(12.0)
                .color(p.faint),
        );
        return false;
    };
    let ids = row.related(col.id);
    let comp = st.comps.get(&db_id);
    let area = ui
        .allocate_ui_with_layout(
            Vec2::new(ui.available_width(), 28.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_size(Vec2::new(ui.available_width(), 28.0));
                for id in &ids {
                    let title = comp
                        .and_then(|c| c.rel_title(target, *id))
                        .unwrap_or(tr("db_props.row_deleted"));
                    let ic = comp.map(|c| c.rel_icon(target, *id)).unwrap_or("");
                    if ic.is_empty() {
                        ui.add(icons::img(icons::file_text(), 12.0, p.muted));
                    } else {
                        crate::emoji::icon(ui, ic, 12.0, Sense::hover());
                    }
                    ui.add(
                        egui::Label::new(RichText::new(title).size(12.5).underline())
                            .selectable(false),
                    );
                }
            },
        )
        .response;
    let pid = ui.make_persistent_id(("rel", row.id, col.id));
    let resp = ui
        .interact(area.rect, pid.with("btn"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    if resp.clicked() {
        ui.data_mut(|d| d.remove::<String>(pid.with("q")));
        ui.memory_mut(|m| m.toggle_popup(pid));
    }
    let pages: Vec<(Id, String)> = comp
        .and_then(|c| c.rel_rows.get(&target))
        .cloned()
        .unwrap_or_default();
    let db_name = comp
        .and_then(|c| c.rel_names.get(&target))
        .cloned()
        .unwrap_or_default();
    let db_icon = comp
        .and_then(|c| c.all_dbs.iter().find(|d| d.0 == target))
        .map(|d| d.1.clone())
        .unwrap_or_default();
    let mut out = crate::db_pickers::RelOut::default();
    egui::popup_below_widget(
        ui,
        pid,
        &resp,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            crate::db_pickers::relation_popup(
                ui, pid, col, row, &pages, comp, target, &db_icon, &db_name, &mut out,
            );
        },
    );
    if let Some(title) = out.create {
        st.rel_create.push((db_id, row.id, col.id, target, title));
    }
    out.changed
}

fn select_cell(ui: &mut Ui, db_id: Id, col: &mut Column, row: &mut Row, st: &mut DbUi) -> bool {
    let person = col.kind == ColumnKind::Person;
    let values: Vec<String> = if col.kind.is_multi() {
        row.tags(col.id)
    } else {
        let t = row.text(col.id);
        if t.is_empty() { vec![] } else { vec![t] }
    };
    let area = ui
        .allocate_ui_with_layout(
            Vec2::new(ui.available_width(), 28.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_size(Vec2::new(ui.available_width(), 28.0));
                for v in &values {
                    if person {
                        person_pill(ui, v, col.option_color(v));
                    } else {
                        theme::pill(ui, v, col.option_color(v));
                    }
                }
            },
        )
        .response;
    let pid = ui.make_persistent_id(("sel", row.id, col.id));
    let resp = ui
        .interact(area.rect, pid.with("btn"), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    if resp.clicked() {
        ui.data_mut(|d| {
            d.remove::<String>(pid.with("q"));
            d.remove::<Option<usize>>(pid.with("editing"));
        });
        ui.memory_mut(|m| m.toggle_popup(pid));
    }
    let mut out = crate::db_pickers::SelOut::default();
    egui::popup_below_widget(
        ui,
        pid,
        &resp,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            crate::db_pickers::select_popup(ui, pid, col, row, &values, &mut out);
        },
    );
    st.col_ops.extend(out.ops.into_iter().map(|o| (db_id, o)));
    out.changed
}

/// Resumen de una propiedad: id, nombre, tipo y base relacionada (si es relación).
pub type ColInfo = (Id, String, ColumnKind, Option<Id>);

/// Ajustes propios de cada tipo, dentro del menú de la propiedad.
/// `cols` son las demás propiedades de la base (id, nombre, tipo).
pub fn kind_settings(
    ui: &mut Ui,
    col: &mut Column,
    cols: &[ColInfo],
    comp: Option<&Computed>,
) -> bool {
    let p = pal();
    let mut changed = false;
    let label = |ui: &mut Ui, t: &str| {
        ui.label(
            RichText::new(t)
                .size(11.5)
                .color(p.muted)
                .family(theme::semibold()),
        );
    };
    match col.kind {
        ColumnKind::Relation => {
            label(ui, tr("db_props.related_to"));
            let current = comp
                .and_then(|c| c.all_dbs.iter().find(|d| Some(d.0) == col.relation))
                .map(|d| {
                    format!("{} {}", crate::emoji::as_text(&d.1), d.2)
                        .trim_start()
                        .to_string()
                })
                .unwrap_or(tr("db_props.pick_database").into());
            ui.menu_button(current, |ui| {
                for (id, icon, name) in comp.map(|c| c.all_dbs.clone()).unwrap_or_default() {
                    if ui
                        .selectable_label(
                            col.relation == Some(id),
                            format!("{}  {name}", crate::emoji::as_text(&icon))
                                .trim_start()
                                .to_string(),
                        )
                        .clicked()
                    {
                        col.relation = Some(id);
                        changed = true;
                        ui.close_menu();
                    }
                }
            });
        }
        ColumnKind::Rollup => {
            let cfg = col.rollup.get_or_insert_with(Default::default);
            label(ui, tr("db_props.relation"));
            let rels: Vec<&ColInfo> = cols
                .iter()
                .filter(|c| c.2 == ColumnKind::Relation)
                .collect();
            let cur = rels
                .iter()
                .find(|c| c.0 == cfg.relation)
                .map(|c| c.1.clone())
                .unwrap_or(tr("db_props.pick").into());
            ui.menu_button(cur, |ui| {
                if rels.is_empty() {
                    ui.label(
                        RichText::new(tr("db_props.first_create_a_relation_property"))
                            .color(p.muted),
                    );
                }
                for c in &rels {
                    if ui.selectable_label(cfg.relation == c.0, &c.1).clicked() {
                        cfg.relation = c.0;
                        changed = true;
                        ui.close_menu();
                    }
                }
            });
            // Propiedades de la base relacionada (si la relación ya apunta a una).
            let target_cols: Vec<(Id, String, ColumnKind)> = rels
                .iter()
                .find(|r| r.0 == cfg.relation)
                .and_then(|r| r.3)
                .and_then(|db| comp.and_then(|c| c.rel_cols.get(&db).cloned()))
                .unwrap_or_default();
            label(ui, tr("db_props.property"));
            let cur = target_cols
                .iter()
                .find(|c| c.0 == cfg.target)
                .map(|c| c.1.clone())
                .unwrap_or(tr("db_props.pick").into());
            ui.menu_button(cur, |ui| {
                for c in &target_cols {
                    if ui.selectable_label(cfg.target == c.0, &c.1).clicked() {
                        cfg.target = c.0;
                        changed = true;
                        ui.close_menu();
                    }
                }
            });
            label(ui, tr("db_props.calculate"));
            ui.menu_button(cfg.func.label(), |ui| {
                for f in RollupFn::ALL {
                    if ui.selectable_label(cfg.func == f, f.label()).clicked() {
                        cfg.func = f;
                        changed = true;
                        ui.close_menu();
                    }
                }
            });
        }
        ColumnKind::Formula => {
            label(ui, tr("db_props.formula"));
            changed |= ui
                .add(
                    egui::TextEdit::multiline(&mut col.formula)
                        .font(egui::TextStyle::Monospace)
                        .desired_rows(3)
                        .desired_width(260.0)
                        .hint_text(tr("db_props.prop_price_2")),
                )
                .changed();
            ui.label(
                RichText::new(tr("db_props.insert_property"))
                    .size(11.0)
                    .color(p.faint),
            );
            ui.horizontal_wrapped(|ui| {
                ui.set_max_width(260.0);
                for (_, name, _, _) in cols.iter().filter(|c| c.1 != col.name) {
                    if ui
                        .add(
                            egui::Button::new(RichText::new(name).size(11.5))
                                .fill(p.hover)
                                .corner_radius(4),
                        )
                        .clicked()
                    {
                        col.formula.push_str(&format!("prop(\"{name}\")"));
                        changed = true;
                    }
                }
            });
            if ui
                .add(
                    egui::Button::new(
                        RichText::new(tr("db_props.open_the_formula_editor")).size(12.5),
                    )
                    .fill(p.hover)
                    .corner_radius(6),
                )
                .clicked()
            {
                crate::formula_ui::request_open(ui.ctx(), col.id);
                ui.close_menu();
            }
            ui.label(
                RichText::new(tr("db_props.compatible_with_notion_formulas_notify"))
                    .size(11.0)
                    .color(p.faint),
            );
        }
        ColumnKind::Button => {
            let cfg = col.button.get_or_insert_with(Default::default);
            label(ui, tr("db_props.button_text"));
            changed |= ui
                .add(egui::TextEdit::singleline(&mut cfg.label).desired_width(240.0))
                .changed();
            let n = cfg.steps.len();
            ui.add_space(4.0);
            ui.label(
                RichText::new(if n == 0 {
                    tr("db_props.button_no_actions").to_string()
                } else {
                    crate::i18n::tr_args("db_props.button_n_actions", &[("n", n.to_string())])
                })
                .size(12.0)
                .color(p.faint),
            );
            if ui
                .add(egui::Button::image_and_text(
                    icons::img(icons::sliders(), 14.0, p.muted),
                    tr("button_ui.edit_actions"),
                ))
                .clicked()
            {
                ui.ctx()
                    .data_mut(|d| d.insert_temp(egui::Id::new("btn-edit-req"), col.id));
                ui.close_menu();
            }
        }
        ColumnKind::UniqueId => {
            label(ui, tr("db_props.prefix"));
            changed |= ui
                .add(
                    egui::TextEdit::singleline(&mut col.prefix)
                        .hint_text(tr("db_props.e_g_task"))
                        .desired_width(160.0),
                )
                .changed();
        }
        _ => {}
    }
    changed
}
