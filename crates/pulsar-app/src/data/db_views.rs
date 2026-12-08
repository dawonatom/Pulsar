//! Vistas extra de las bases de datos: calendario, cronograma, gráfico, panel, feed y mapa.

use crate::calendar::{self, CalEvent, CalOut, month_name, month_short};
use crate::database::DbUi;
use crate::db_props::{self, plain};
use crate::i18n::tr;
use crate::icons;
use crate::theme::{self, pal};
use chrono::{Datelike, Duration, NaiveDate};
use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontId, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2,
};
use pulsar_core::*;

/// Estado vacío con un botón para crear la propiedad que falta.
fn missing(ui: &mut Ui, icon: egui::ImageSource<'static>, text: &str, button: &str) -> bool {
    let p = pal();
    let mut clicked = false;
    ui.add_space(30.0);
    ui.vertical_centered(|ui| {
        ui.add(icons::img(icon, 34.0, p.faint));
        ui.add_space(8.0);
        ui.label(RichText::new(text).color(p.muted));
        ui.add_space(8.0);
        clicked = theme::outline_button(ui, Some(icons::plus()), button).clicked();
    });
    ui.add_space(30.0);
    clicked
}

fn rows_of(db: &Database, st: &DbUi, view: &View) -> Vec<usize> {
    match st.comps.get(&db.id) {
        Some(c) => db.visible_rows_with(view, c),
        None => db.visible_rows(view),
    }
}

/// Color de una fila: el de su estado o selección, si tiene.
fn row_color(db: &Database, row: &Row) -> u8 {
    db.columns
        .iter()
        .filter(|c| matches!(c.kind, ColumnKind::Status | ColumnKind::Select))
        .find_map(|c| {
            let v = row.text(c.id);
            (!v.is_empty()).then(|| c.option_color(&v))
        })
        .filter(|c| *c != 0)
        .unwrap_or(5)
}

fn new_row_on(db: &mut Database, st: &mut DbUi, col: Id, day: NaiveDate) {
    let mut row = db.new_row();
    *row.text_mut(col) = day.format("%Y-%m-%d").to_string();
    st.open_row = Some((db.id, row.id));
    db.rows.push(row);
    db.ensure_seqs();
}

// ───────────────────────────── Calendario ─────────────────────────────

pub fn calendar_view(
    ui: &mut Ui,
    db: &mut Database,
    st: &mut DbUi,
    view: &View,
    embedded: bool,
) -> bool {
    let Some(col) = db.date_col(view) else {
        if missing(
            ui,
            icons::calendar(),
            tr("db_views.the_calendar_needs_a_date"),
            tr("db_views.add_date_property"),
        ) {
            db.columns
                .push(Column::new(tr("db_views.date"), ColumnKind::Date));
            return true;
        }
        return false;
    };
    let editable = db.column(col).is_some_and(|c| c.kind == ColumnKind::Date);
    let rows = rows_of(db, st, view);
    let events: Vec<CalEvent> = rows
        .iter()
        .flat_map(|&i| {
            let r = &db.rows[i];
            let v = match db.column(col).map(|c| c.kind) {
                Some(ColumnKind::Date) => DateVal::parse(&r.text(col)),
                _ => DateVal::parse(&db.row_date(r, col).unwrap_or_default()),
            };
            calendar::events_of(db.id, r.id, &db.row_title(r), row_color(db, r), &v)
        })
        .collect();
    let month = st
        .cal_month
        .entry(view.id)
        .or_insert_with(|| calendar::first_of_month(calendar::today()));
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        calendar::month_nav(ui, month, 16.0);
    });
    ui.add_space(4.0);
    let m = *month;
    let mut changed = false;
    match calendar::month_grid(
        ui,
        ("dbcal", db.id, view.id),
        m,
        &events,
        if embedded { 92.0 } else { 118.0 },
    ) {
        Some(CalOut::Open(d, r)) => st.open_row = Some((d, r)),
        Some(CalOut::Add(day)) if editable => {
            new_row_on(db, st, col, day);
            changed = true;
        }
        Some(CalOut::Move(_, r, day)) if editable => {
            if let Some(row) = db.rows.iter_mut().find(|x| x.id == r) {
                *row.text_mut(col) = DateVal::parse(&row.text(col)).moved_to(day).to_text();
                row.touch();
                changed = true;
            }
        }
        _ => {}
    }
    let undated = rows
        .len()
        .saturating_sub(events.iter().filter(|e| e.off == 0).count());
    if undated > 0 {
        ui.label(
            RichText::new(crate::i18n::tr_n_args(
                "db_views.items_without_a_date",
                (undated) as usize,
                &[],
            ))
            .size(11.5)
            .color(pal().faint),
        );
    }
    changed
}

// ───────────────────────────── Cronograma ─────────────────────────────

pub fn timeline(ui: &mut Ui, db: &mut Database, st: &mut DbUi, view: &View) -> bool {
    let p = pal();
    let Some(col) = db.date_col(view) else {
        if missing(
            ui,
            icons::timeline(),
            tr("db_views.the_timeline_needs_a_date"),
            tr("db_views.add_date_property"),
        ) {
            db.columns
                .push(Column::new(tr("db_views.date"), ColumnKind::Date));
            return true;
        }
        return false;
    };
    let end_col = view
        .end_col
        .filter(|e| db.column(*e).is_some_and(|c| c.kind == ColumnKind::Date) && *e != col);
    let editable = db.column(col).is_some_and(|c| c.kind == ColumnKind::Date);
    let mut changed = false;
    // Escala: Mes (días) o Día (horas).
    let scale = st.tl_scale.get(&view.id).copied().unwrap_or(0);
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        for (k, key) in [(0u8, "db_views.scale_month"), (1, "db_views.scale_day")] {
            let on = scale == k;
            let b = egui::Button::new(RichText::new(tr(key)).size(12.5).color(if on {
                p.text
            } else {
                p.muted
            }))
            .fill(if on {
                p.selected
            } else {
                egui::Color32::TRANSPARENT
            })
            .corner_radius(6);
            if ui.add(b).clicked() {
                st.tl_scale.insert(view.id, k);
            }
        }
    });
    if scale == 1 {
        return timeline_day(ui, db, st, view, col, editable);
    }
    let start = *st
        .tl_start
        .entry(view.id)
        .or_insert_with(|| calendar::today() - Duration::days(7));

    // Navegación.
    ui.add_space(6.0);
    let mut new_start = start;
    ui.horizontal(|ui| {
        let mid = start + Duration::days(10);
        ui.label(
            RichText::new(crate::i18n::tr_args(
                "db_views.txt",
                &[
                    ("n0", (month_name(mid.month0())).to_string()),
                    ("n1", (mid.year()).to_string()),
                ],
            ))
            .size(16.0)
            .family(theme::semibold()),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if icons::button(ui, icons::chevron_right(), 15.0, p.muted).clicked() {
                new_start = start + Duration::days(14);
            }
            if ui
                .add(
                    egui::Button::new(RichText::new(tr("db_views.today")).size(12.5))
                        .fill(p.bg)
                        .stroke(Stroke::new(1.0, p.border))
                        .corner_radius(5),
                )
                .clicked()
            {
                new_start = calendar::today() - Duration::days(7);
            }
            if icons::button(ui, icons::chevron_left(), 15.0, p.muted).clicked() {
                new_start = start - Duration::days(14);
            }
        });
    });
    st.tl_start.insert(view.id, new_start);
    let start = new_start;

    let rows = rows_of(db, st, view);
    let items: Vec<(usize, NaiveDate, NaiveDate)> = rows
        .iter()
        .filter_map(|&i| {
            let r = &db.rows[i];
            let a = calendar::parse_date(&db.row_date(r, col)?)?;
            let b = end_col
                .and_then(|e| calendar::parse_date(&r.text(e)))
                .or_else(|| DateVal::parse(&r.text(col)).end)
                .filter(|b| *b >= a)
                .unwrap_or(a);
            Some((i, a, b))
        })
        .collect();

    let label_w = 200.0;
    let day_w = 34.0;
    let w = ui.available_width();
    let days = (((w - label_w) / day_w).floor() as i64).max(7);
    let row_h = 36.0;
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(w, 48.0 + row_h * items.len().max(1) as f32),
        Sense::hover(),
    );
    let painter = ui.painter_at(rect);
    let x0 = rect.left() + label_w;
    let line = Stroke::new(1.0, p.border);
    let today = calendar::today();

    // Cabecera: meses y días; fines de semana sombreados.
    for k in 0..days {
        let d = start + Duration::days(k);
        let x = x0 + k as f32 * day_w;
        let col_r = Rect::from_min_max(
            Pos2::new(x, rect.top() + 22.0),
            Pos2::new(x + day_w, rect.bottom()),
        );
        if d.weekday().num_days_from_monday() >= 5 {
            painter.rect_filled(col_r, 0.0, p.hover.gamma_multiply(0.55));
        }
        if d.day() == 1 || k == 0 {
            painter.text(
                Pos2::new(x + 4.0, rect.top() + 9.0),
                Align2::LEFT_CENTER,
                month_short(d.month0()),
                FontId::new(11.5, theme::semibold()),
                p.muted,
            );
            painter.vline(x, rect.top() + 2.0..=rect.bottom(), line);
        }
        let c = if d == today {
            theme::tag_solid(8)
        } else {
            p.muted
        };
        painter.text(
            Pos2::new(x + day_w / 2.0, rect.top() + 34.0),
            Align2::CENTER_CENTER,
            d.day().to_string(),
            FontId::proportional(11.5),
            c,
        );
    }
    painter.hline(rect.x_range(), rect.top() + 47.5, line);
    painter.vline(x0, rect.y_range(), line);

    // Línea de hoy.
    let tk = (today - start).num_days();
    if (0..days).contains(&tk) {
        let x = x0 + tk as f32 * day_w + day_w / 2.0;
        painter.vline(
            x,
            rect.top() + 44.0..=rect.bottom(),
            Stroke::new(1.5, theme::tag_solid(8)),
        );
        painter.circle_filled(Pos2::new(x, rect.top() + 44.0), 3.0, theme::tag_solid(8));
    }

    let ctx = ui.ctx().clone();
    let mut move_to: Option<(Id, i64)> = None;
    for (n, (i, a, b)) in items.iter().enumerate() {
        let row = &db.rows[*i];
        let y = rect.top() + 48.0 + n as f32 * row_h;
        painter.hline(
            rect.x_range(),
            y + row_h - 0.5,
            Stroke::new(1.0, p.border.gamma_multiply(0.5)),
        );
        // Título a la izquierda.
        let lr = Rect::from_min_size(Pos2::new(rect.left(), y), Vec2::new(label_w, row_h));
        let lresp = ui
            .interact(lr, egui::Id::new(("tl-l", row.id)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        if lresp.hovered() {
            painter.rect_filled(lr, 0.0, p.hover);
        }
        icons::paint(
            ui,
            icons::file_text(),
            Rect::from_center_size(
                Pos2::new(lr.left() + 14.0, lr.center().y),
                Vec2::splat(13.0),
            ),
            p.muted,
        );
        let mut job = egui::text::LayoutJob::simple_singleline(
            db.row_title(row),
            FontId::new(13.0, theme::medium()),
            p.text,
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width(label_w - 36.0);
        let g = ui.painter().layout_job(job);
        painter.galley(
            Pos2::new(lr.left() + 28.0, lr.center().y - g.size().y / 2.0),
            g,
            p.text,
        );
        if lresp.clicked() {
            st.open_row = Some((db.id, row.id));
        }
        // Barra.
        let ka = (*a - start).num_days() as f32;
        let kb = (*b - start).num_days() as f32 + 1.0;
        let bar_id = egui::Id::new(("tl-b", row.id));
        let mut br = Rect::from_min_max(
            Pos2::new(x0 + ka * day_w + 2.0, y + 6.0),
            Pos2::new(x0 + kb * day_w - 2.0, y + row_h - 6.0),
        );
        let resp = ui.interact(
            br.intersect(Rect::from_min_max(Pos2::new(x0, rect.top()), rect.max)),
            bar_id,
            if editable {
                Sense::click_and_drag()
            } else {
                Sense::click()
            },
        );
        let drag_dx = if resp.dragged() || resp.drag_stopped() {
            ctx.input(
                |i| match (i.pointer.press_origin(), i.pointer.latest_pos()) {
                    (Some(o), Some(l)) => l.x - o.x,
                    _ => 0.0,
                },
            )
        } else {
            0.0
        };
        let shift = (drag_dx / day_w).round();
        br = br.translate(Vec2::new(shift * day_w, 0.0));
        if resp.drag_stopped() && shift != 0.0 {
            move_to = Some((row.id, shift as i64));
        }
        let color = row_color(db, row);
        let (bg, fg) = theme::tag_colors(color);
        let vis = br.intersect(Rect::from_min_max(Pos2::new(x0, rect.top()), rect.max));
        if vis.width() > 0.0 {
            painter.rect_filled(
                vis,
                6.0,
                if resp.hovered() || resp.dragged() {
                    bg.gamma_multiply(0.85)
                } else {
                    bg
                },
            );
            painter.rect_stroke(
                vis,
                6.0,
                Stroke::new(1.0, theme::tag_solid(color).gamma_multiply(0.5)),
                egui::StrokeKind::Inside,
            );
            // Si el título no cabe en la barra, va a su derecha (como en Notion).
            let g = ui.painter().layout_no_wrap(
                db.row_title(row),
                FontId::new(12.0, theme::medium()),
                fg,
            );
            if g.size().x + 16.0 <= vis.width() {
                painter.galley(
                    Pos2::new(vis.left() + 8.0, vis.center().y - g.size().y / 2.0),
                    g,
                    fg,
                );
            } else {
                let g = ui.painter().layout_no_wrap(
                    db.row_title(row),
                    FontId::new(12.0, theme::medium()),
                    p.text,
                );
                painter.galley(
                    Pos2::new(vis.right() + 8.0, vis.center().y - g.size().y / 2.0),
                    g,
                    p.text,
                );
            }
        } else {
            // Fuera de la ventana: flecha en el borde.
            let left = br.right() < x0;
            let x = if left { x0 + 10.0 } else { rect.right() - 10.0 };
            painter.text(
                Pos2::new(x, y + row_h / 2.0),
                Align2::CENTER_CENTER,
                if left { "‹" } else { "›" },
                FontId::proportional(16.0),
                p.faint,
            );
        }
        let resp = resp.on_hover_cursor(if editable {
            CursorIcon::Grab
        } else {
            CursorIcon::PointingHand
        });
        if resp.clicked() {
            st.open_row = Some((db.id, row.id));
        }
    }
    if items.is_empty() {
        painter.text(
            Pos2::new(x0 + 16.0, rect.top() + 48.0 + row_h / 2.0),
            Align2::LEFT_CENTER,
            tr("db_views.no_dated_items_in_this"),
            FontId::proportional(13.0),
            p.faint,
        );
    }
    if let Some((id, dd)) = move_to
        && let Some(row) = db.rows.iter_mut().find(|r| r.id == id)
    {
        for c in std::iter::once(col).chain(end_col) {
            let old = DateVal::parse(&row.text(c));
            if let Some(d) = old.start {
                *row.text_mut(c) = old.moved_to(d + Duration::days(dd)).to_text();
            }
        }
        row.touch();
        changed = true;
    }
    let undated = rows.len() - items.len();
    ui.horizontal(|ui| {
        if editable && crate::database::add_row_button(ui, tr("db_views.new")).clicked() {
            new_row_on(db, st, col, calendar::today());
            changed = true;
        }
    });
    if undated > 0 {
        ui.label(
            RichText::new(crate::i18n::tr_n_args(
                "db_views.items_without_a_date",
                (undated) as usize,
                &[],
            ))
            .size(11.5)
            .color(p.faint),
        );
    }
    changed
}

// ───────────────────────────── Gráficos ─────────────────────────────

/// Recuento de filas por valor de la columna `col` (nombre, color, cantidad).
pub fn group_counts(db: &Database, rows: &[usize], col: Id) -> Vec<(String, u8, usize)> {
    let Some(c) = db.column(col) else {
        return vec![];
    };
    if c.kind == ColumnKind::Checkbox {
        let n = rows
            .iter()
            .filter(|&&i| db.rows[i].text(col) == "true")
            .count();
        return vec![
            (tr("db_views.checked").into(), 4, n),
            (tr("db_views.unchecked").into(), 0, rows.len() - n),
        ];
    }
    let mut out: Vec<(String, u8, usize)> = c
        .options
        .iter()
        .map(|o| (o.name.clone(), o.color, 0))
        .collect();
    let mut none = 0;
    for &i in rows {
        let vals = db.rows[i].tags(col);
        if vals.is_empty() {
            none += 1;
        }
        for v in vals {
            match out.iter_mut().find(|g| g.0 == v) {
                Some(g) => g.2 += 1,
                None => out.push((v.clone(), c.option_color(&v), 1)),
            }
        }
    }
    if none > 0 {
        out.push((tr("db_views.no_value").into(), 0, none));
    }
    out
}

fn bar_color(c: u8, k: usize) -> Color32 {
    if c == 0 {
        theme::tag_solid(((k % 8) + 1) as u8).gamma_multiply(0.85)
    } else {
        theme::tag_solid(c)
    }
}

pub fn bar_chart(ui: &mut Ui, data: &[(String, u8, usize)], height: f32) {
    let p = pal();
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, height), Sense::hover());
    let painter = ui.painter_at(rect);
    let top = data.iter().map(|d| d.2).max().unwrap_or(0).max(1);
    // Eje con valores enteros sin repetir: hasta 4 marcas.
    let ticks = top.min(4);
    let step = top.div_ceil(ticks);
    let max = step * ticks;
    let plot = Rect::from_min_max(
        rect.min + Vec2::new(30.0, 20.0),
        rect.max - Vec2::new(4.0, 26.0),
    );
    for k in 0..=ticks {
        let y = plot.bottom() - plot.height() * k as f32 / ticks as f32;
        painter.hline(
            plot.x_range(),
            y,
            Stroke::new(1.0, p.border.gamma_multiply(if k == 0 { 1.0 } else { 0.5 })),
        );
        painter.text(
            Pos2::new(plot.left() - 6.0, y),
            Align2::RIGHT_CENTER,
            (k * step).to_string(),
            FontId::proportional(10.5),
            p.faint,
        );
    }
    let n = data.len().max(1) as f32;
    let slot = plot.width() / n;
    let bw = (slot * 0.6).min(56.0);
    let hover = ui
        .input(|i| i.pointer.hover_pos())
        .filter(|pp| crate::theme::pointer_on(ui, *pp));
    for (k, (name, c, v)) in data.iter().enumerate() {
        let cx = plot.left() + slot * (k as f32 + 0.5);
        let h = plot.height() * *v as f32 / max as f32;
        let r = Rect::from_min_max(
            Pos2::new(cx - bw / 2.0, plot.bottom() - h),
            Pos2::new(cx + bw / 2.0, plot.bottom()),
        );
        let hot = hover.is_some_and(|h| {
            Rect::from_min_max(
                Pos2::new(cx - slot / 2.0, plot.top()),
                Pos2::new(cx + slot / 2.0, plot.bottom()),
            )
            .contains(h)
        });
        painter.rect_filled(
            r,
            egui::CornerRadius {
                nw: 4,
                ne: 4,
                sw: 0,
                se: 0,
            },
            if hot {
                bar_color(*c, k)
            } else {
                bar_color(*c, k).gamma_multiply(0.85)
            },
        );
        painter.text(
            Pos2::new(cx, r.top() - 8.0),
            Align2::CENTER_CENTER,
            v.to_string(),
            FontId::new(11.5, theme::semibold()),
            p.text,
        );
        let mut job = egui::text::LayoutJob::simple_singleline(
            name.clone(),
            FontId::proportional(11.5),
            p.muted,
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width(slot - 4.0);
        let g = ui.painter().layout_job(job);
        painter.galley(
            Pos2::new(cx - g.size().x / 2.0, plot.bottom() + 6.0),
            g,
            p.muted,
        );
    }
}

pub fn hbar_chart(ui: &mut Ui, data: &[(String, u8, usize)]) {
    let p = pal();
    let max = data.iter().map(|d| d.2).max().unwrap_or(0).max(1);
    let w = ui.available_width();
    for (k, (name, c, v)) in data.iter().enumerate() {
        let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 30.0), Sense::hover());
        let mut job = egui::text::LayoutJob::simple_singleline(
            name.clone(),
            FontId::proportional(12.5),
            p.text,
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width(130.0);
        let g = ui.painter().layout_job(job);
        ui.painter().galley(
            Pos2::new(r.left(), r.center().y - g.size().y / 2.0),
            g,
            p.text,
        );
        let track = Rect::from_min_max(
            Pos2::new(r.left() + 140.0, r.top() + 6.0),
            Pos2::new(r.right() - 40.0, r.bottom() - 6.0),
        );
        ui.painter().rect_filled(track, 4.0, p.hover);
        let fill = Rect::from_min_size(
            track.min,
            Vec2::new(track.width() * *v as f32 / max as f32, track.height()),
        );
        ui.painter().rect_filled(
            fill,
            4.0,
            if resp.hovered() {
                bar_color(*c, k)
            } else {
                bar_color(*c, k).gamma_multiply(0.85)
            },
        );
        ui.painter().text(
            Pos2::new(r.right() - 4.0, r.center().y),
            Align2::RIGHT_CENTER,
            v.to_string(),
            FontId::new(12.0, theme::semibold()),
            p.text,
        );
    }
}

pub fn donut(ui: &mut Ui, data: &[(String, u8, usize)], radius: f32) {
    let p = pal();
    let total: usize = data.iter().map(|d| d.2).sum();
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(radius * 2.0 + 20.0), Sense::hover());
        let c = rect.center();
        let thick = radius * 0.32;
        let r = radius - thick / 2.0;
        if total == 0 {
            ui.painter()
                .circle_stroke(c, r, Stroke::new(thick, p.hover));
        } else {
            let mut a = -std::f32::consts::FRAC_PI_2;
            for (k, (_, col, v)) in data.iter().enumerate() {
                if *v == 0 {
                    continue;
                }
                let sweep = std::f32::consts::TAU * *v as f32 / total as f32;
                let steps = ((sweep * 30.0) as usize).max(2);
                let pts: Vec<Pos2> = (0..=steps)
                    .map(|s| {
                        let t = a + sweep * s as f32 / steps as f32;
                        c + Vec2::new(t.cos(), t.sin()) * r
                    })
                    .collect();
                ui.painter().add(egui::Shape::line(
                    pts,
                    Stroke::new(thick, bar_color(*col, k)),
                ));
                a += sweep;
            }
        }
        ui.painter().text(
            c - Vec2::new(0.0, 7.0),
            Align2::CENTER_CENTER,
            total.to_string(),
            FontId::new(22.0, theme::bold()),
            p.text,
        );
        ui.painter().text(
            c + Vec2::new(0.0, 14.0),
            Align2::CENTER_CENTER,
            tr("db_views.in_total"),
            FontId::proportional(11.0),
            p.muted,
        );
        ui.add_space(12.0);
        ui.vertical(|ui| {
            ui.add_space(10.0);
            for (k, (name, col, v)) in data.iter().enumerate() {
                ui.horizontal(|ui| {
                    let (d, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                    ui.painter().rect_filled(d, 3.0, bar_color(*col, k));
                    ui.label(RichText::new(name).size(12.5));
                    let pct = if total > 0 {
                        *v as f32 * 100.0 / total as f32
                    } else {
                        0.0
                    };
                    ui.label(
                        RichText::new(format!("{v} · {pct:.0}%"))
                            .size(12.0)
                            .color(p.muted),
                    );
                });
            }
        });
    });
}

pub const CHART_KINDS: [(&str, u8); 3] = [
    ("db_views.bars", 0),
    ("db_views.ring", 1),
    ("db_views.horizontal_bars", 2),
];

pub fn chart(ui: &mut Ui, db: &mut Database, st: &mut DbUi, view: &mut View) -> bool {
    let p = pal();
    let mut changed = false;
    let Some(col) = db.chart_col(view) else {
        if missing(
            ui,
            icons::bar_chart(),
            tr("db_views.charts_group_by_status_select"),
            tr("db_views.add_status_property"),
        ) {
            db.columns
                .push(Column::new(tr("db_views.status"), ColumnKind::Status));
            return true;
        }
        return false;
    };
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(crate::i18n::tr_args(
                "db_views.rows_by",
                &[(
                    "n0",
                    (db.column(col).map(|c| c.name.as_str()).unwrap_or("")).to_string(),
                )],
            ))
            .size(15.0)
            .family(theme::semibold()),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            for (name, k) in CHART_KINDS.iter().rev() {
                let on = view.chart == *k;
                let icon = match k {
                    0 => icons::bar_chart(),
                    1 => icons::pie(),
                    _ => icons::align_left(),
                };
                let r = ui.add(
                    egui::Button::image(icons::img(icon, 14.0, if on { p.text } else { p.muted }))
                        .fill(if on { p.selected } else { Color32::TRANSPARENT })
                        .corner_radius(5),
                );
                if r.on_hover_text(*name).clicked() && !on {
                    view.chart = *k;
                    changed = true;
                }
            }
        });
    });
    ui.add_space(8.0);
    let rows = rows_of(db, st, view);
    let data = group_counts(db, &rows, col);
    egui::Frame::new()
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(10)
        .inner_margin(16)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            match view.chart {
                1 => donut(ui, &data, 100.0),
                2 => hbar_chart(ui, &data),
                _ => bar_chart(ui, &data, 280.0),
            }
        });
    changed
}

// ───────────────────────────── Panel ─────────────────────────────

fn tile(
    ui: &mut Ui,
    w: f32,
    icon: egui::ImageSource<'static>,
    label: &str,
    value: &str,
    sub: &str,
) {
    let p = pal();
    egui::Frame::new()
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(10)
        .inner_margin(14)
        .show(ui, |ui| {
            ui.set_width(w - 30.0);
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.add(icons::img(icon, 14.0, p.muted));
                    ui.label(
                        RichText::new(label)
                            .size(12.5)
                            .color(p.muted)
                            .family(theme::medium()),
                    );
                });
                ui.label(RichText::new(value).size(28.0).family(theme::bold()));
                ui.label(RichText::new(sub).size(11.5).color(p.faint));
            });
        });
}

pub fn dashboard(ui: &mut Ui, db: &mut Database, st: &mut DbUi, view: &View) -> bool {
    let p = pal();
    let rows = rows_of(db, st, view);
    let comp = st.comps.get(&db.id);
    ui.add_space(8.0);
    let gap = 12.0;
    let w = ui.available_width();
    let n_tiles = 4.0;
    let tw = ((w - gap * (n_tiles - 1.0)) / n_tiles).floor() - 1.0;
    let week_ago = chrono::Utc::now().timestamp_millis() - 7 * 24 * 3600 * 1000;
    let recent = rows
        .iter()
        .filter(|&&i| db.rows[i].created >= week_ago)
        .count();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        tile(
            ui,
            tw,
            icons::database(),
            tr("db_views.items"),
            &rows.len().to_string(),
            tr("db_views.in_this_view"),
        );
        tile(
            ui,
            tw,
            icons::clock(),
            tr("db_views.new_2"),
            &recent.to_string(),
            tr("db_views.in_the_last_7_days"),
        );
        match db.columns.iter().find(|c| c.kind == ColumnKind::Checkbox) {
            Some(c) => {
                let done = rows
                    .iter()
                    .filter(|&&i| db.rows[i].text(c.id) == "true")
                    .count();
                let pct = if rows.is_empty() {
                    0.0
                } else {
                    done as f32 * 100.0 / rows.len() as f32
                };
                tile(
                    ui,
                    tw,
                    icons::check_square(),
                    &c.name,
                    &format!("{pct:.0}%"),
                    &crate::i18n::tr_args(
                        "db_views.of_checked",
                        &[("done", done.to_string()), ("n1", (rows.len()).to_string())],
                    ),
                );
            }
            None => {
                let dated = db
                    .date_col(view)
                    .map(|dc| {
                        rows.iter()
                            .filter(|&&i| db.row_date(&db.rows[i], dc).is_some())
                            .count()
                    })
                    .unwrap_or(0);
                tile(
                    ui,
                    tw,
                    icons::calendar(),
                    tr("db_views.with_date"),
                    &dated.to_string(),
                    tr("db_views.items_with_a_date"),
                );
            }
        }
        match db
            .columns
            .iter()
            .find(|c| c.kind == ColumnKind::Number || c.kind == ColumnKind::Formula)
        {
            Some(c) => {
                let sum: f64 = rows
                    .iter()
                    .filter_map(|&i| plain(db, c, &db.rows[i], comp).trim().parse::<f64>().ok())
                    .sum();
                tile(
                    ui,
                    tw,
                    icons::sigma(),
                    &crate::i18n::tr_args("db_views.sum_of", &[("n0", c.name.to_string())]),
                    &pulsar_core::formula::fmt_num(sum),
                    tr("db_views.view_total"),
                );
            }
            None => {
                let edited = rows.iter().map(|&i| db.rows[i].edited()).max().unwrap_or(0);
                tile(
                    ui,
                    tw,
                    icons::history(),
                    tr("db_views.last_edit"),
                    &if edited > 0 {
                        fmt_ms(edited, false)
                    } else {
                        "—".into()
                    },
                    tr("db_views.most_recent_row"),
                );
            }
        }
    });
    ui.add_space(gap);
    if let Some(col) = db.chart_col(view) {
        let data = group_counts(db, &rows, col);
        let name = db.column(col).map(|c| c.name.clone()).unwrap_or_default();
        let half = (w - gap) / 2.0;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            egui::Frame::new()
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(10)
                .inner_margin(14)
                .show(ui, |ui| {
                    ui.set_width(half - 30.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(crate::i18n::tr_args(
                                "db_views.by",
                                &[("name", name.to_string())],
                            ))
                            .size(13.5)
                            .family(theme::semibold()),
                        );
                        bar_chart(ui, &data, 200.0);
                    });
                });
            egui::Frame::new()
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(10)
                .inner_margin(14)
                .show(ui, |ui| {
                    ui.set_width(half - 30.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(tr("db_views.distribution"))
                                .size(13.5)
                                .family(theme::semibold()),
                        );
                        donut(ui, &data, 80.0);
                    });
                });
        });
        ui.add_space(gap);
    }
    // Editados recientemente.
    let mut recent: Vec<usize> = rows.clone();
    recent.sort_by_key(|&i| std::cmp::Reverse(db.rows[i].edited()));
    egui::Frame::new()
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(10)
        .inner_margin(14)
        .show(ui, |ui| {
            ui.set_width(w - 30.0);
            ui.label(
                RichText::new(tr("db_views.recently_edited"))
                    .size(13.5)
                    .family(theme::semibold()),
            );
            ui.add_space(4.0);
            for &i in recent.iter().take(6) {
                let row = &db.rows[i];
                let r = ui.horizontal(|ui| {
                    ui.set_min_width(ui.available_width());
                    ui.add(icons::img(icons::file_text(), 14.0, p.muted));
                    ui.label(RichText::new(db.row_title(row)).family(theme::medium()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(db_props::theme_date(row.edited()))
                                .size(12.0)
                                .color(p.faint),
                        );
                    });
                });
                let resp = ui
                    .interact(
                        r.response.rect,
                        egui::Id::new(("dash-r", row.id)),
                        Sense::click(),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand);
                if resp.hovered() {
                    ui.painter().rect_filled(
                        r.response.rect.expand(3.0),
                        4.0,
                        p.hover.gamma_multiply(0.6),
                    );
                }
                if resp.clicked() {
                    st.open_row = Some((db.id, row.id));
                }
            }
            if rows.is_empty() {
                ui.label(RichText::new(tr("db_views.there_are_no_rows_yet")).color(p.muted));
            }
        });
    false
}

// ───────────────────────────── Feed ─────────────────────────────

pub fn feed(ui: &mut Ui, db: &mut Database, st: &mut DbUi, view: &View) -> bool {
    let p = pal();
    let rows = {
        let mut r = rows_of(db, st, view);
        if view.sorts.is_empty() {
            r.sort_by_key(|&i| std::cmp::Reverse(db.rows[i].created));
        }
        r
    };
    let comp = st.comps.get(&db.id);
    let w = ui.available_width().min(680.0);
    let pad = ((ui.available_width() - w) / 2.0).max(0.0);
    ui.add_space(10.0);
    let mut open = None;
    for &i in &rows {
        let row = &db.rows[i];
        ui.horizontal(|ui| {
            ui.add_space(pad);
            let id = egui::Id::new(("feed", row.id));
            let hovered = ui.ctx().read_response(id).is_some_and(|r| r.hovered());
            let r = egui::Frame::new()
                .fill(if hovered {
                    p.hover.gamma_multiply(0.5)
                } else {
                    p.bg
                })
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(12)
                .inner_margin(18)
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(w - 36.0);
                        ui.horizontal(|ui| {
                            db_props::person_pill(ui, &user_name(), 5);
                            ui.label(
                                RichText::new(format!("· {}", db_props::theme_date(row.created)))
                                    .size(12.0)
                                    .color(p.faint),
                            );
                        });
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(db.row_title(row))
                                .size(19.0)
                                .family(theme::bold()),
                        );
                        ui.add_space(4.0);
                        // Texto largo de la publicación: propiedades de texto.
                        for c in
                            db.columns.iter().skip(1).filter(|c| {
                                c.kind == ColumnKind::Text && !view.hidden.contains(&c.id)
                            })
                        {
                            let t = row.text(c.id);
                            if !t.trim().is_empty() {
                                ui.label(RichText::new(t).size(14.0));
                            }
                        }
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            for c in db.columns.iter().skip(1).filter(|c| {
                                c.kind != ColumnKind::Text && !view.hidden.contains(&c.id)
                            }) {
                                match c.kind {
                                    ColumnKind::Select
                                    | ColumnKind::Status
                                    | ColumnKind::MultiSelect => {
                                        for v in row.tags(c.id) {
                                            theme::pill(ui, &v, c.option_color(&v));
                                        }
                                    }
                                    ColumnKind::Person => {
                                        for v in row.tags(c.id) {
                                            db_props::person_pill(ui, &v, c.option_color(&v));
                                        }
                                    }
                                    ColumnKind::CreatedBy
                                    | ColumnKind::EditedBy
                                    | ColumnKind::CreatedTime
                                    | ColumnKind::Button => {}
                                    _ => {
                                        let t = plain(db, c, row, comp);
                                        if !t.trim().is_empty() {
                                            db_props::col_icon(ui, c, 12.0, p.faint);
                                            ui.label(RichText::new(t).size(12.5).color(p.muted));
                                            ui.add_space(6.0);
                                        }
                                    }
                                }
                            }
                        });
                    })
                })
                .response;
            if ui
                .interact(r.rect, id, Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
            {
                open = Some(row.id);
            }
        });
        ui.add_space(12.0);
    }
    if let Some(r) = open {
        st.open_row = Some((db.id, r));
    }
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.add_space(pad);
        ui.allocate_ui(Vec2::new(w, 40.0), |ui| {
            if crate::database::add_row_button(ui, tr("db_views.new_post")).clicked() {
                let row = db.new_row();
                st.open_row = Some((db.id, row.id));
                db.rows.push(row);
                db.ensure_seqs();
                changed = true;
            }
        });
    });
    changed
}

// ───────────────────────────── Mapa ─────────────────────────────

pub fn map(ui: &mut Ui, db: &mut Database, st: &mut DbUi, view: &View) -> bool {
    let p = pal();
    let Some(col) = db
        .columns
        .iter()
        .find(|c| c.kind == ColumnKind::Place)
        .map(|c| c.id)
    else {
        if missing(
            ui,
            icons::map(),
            tr("db_views.the_map_shows_the_rows"),
            tr("db_views.add_place_property"),
        ) {
            db.columns
                .push(Column::new(tr("db_views.place"), ColumnKind::Place));
            return true;
        }
        return false;
    };
    let rows = rows_of(db, st, view);
    let placed: Vec<usize> = rows
        .iter()
        .copied()
        .filter(|&i| !db.rows[i].text(col).trim().is_empty())
        .collect();
    // Color de la chincheta: el de la opción de Estado/Selección de la fila, si hay.
    let tint_col = db
        .columns
        .iter()
        .find(|c| matches!(c.kind, ColumnKind::Status | ColumnKind::Select));
    let pins: Vec<crate::geo::Pin> = placed
        .iter()
        .map(|&i| {
            let row = &db.rows[i];
            let color = tint_col
                .map(|c| theme::tag_solid(c.option_color(&row.text(c.id))))
                .filter(|_| tint_col.is_some_and(|c| !row.text(c.id).is_empty()));
            crate::geo::Pin {
                id: row.id,
                title: db.row_title(row),
                place: row.text(col),
                color: color.unwrap_or(theme::tag_solid(8)),
            }
        })
        .collect();
    let dir = st.asset_dir.clone();
    st.geo.set_dir(&dir);
    ui.add_space(6.0);
    if let crate::geo::MapOut::Open(id) = st.geo.map(ui, view.id, &pins, 440.0) {
        st.open_row = Some((db.id, id));
    }

    // Estado de la búsqueda de lugares.
    let places: Vec<String> = pins.iter().map(|p| p.place.clone()).collect();
    let (pending, not_found) = st.geo.status(&places);
    let without = rows.len() - placed.len();
    let mut notes = vec![];
    if pending > 0 {
        notes.push(crate::i18n::tr_n_args(
            "db_views.looking_up_places",
            pending,
            &[],
        ));
    }
    if not_found > 0 {
        notes.push(crate::i18n::tr_n_args(
            "db_views.places_not_found",
            not_found,
            &[],
        ));
    }
    if without > 0 {
        notes.push(crate::i18n::tr_n_args(
            "db_views.items_without_a_place",
            (without) as usize,
            &[],
        ));
    }
    ui.add_space(6.0);
    if !notes.is_empty() {
        ui.label(RichText::new(notes.join("  ·  ")).size(11.5).color(p.faint));
        ui.add_space(6.0);
    }

    // Lista de lugares: un clic centra el mapa; el título abre la página.
    let mut open = None;
    ui.spacing_mut().item_spacing.y = 8.0;
    for chunk in pins.chunks(3) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for pin in chunk {
                let id = egui::Id::new(("map-item", pin.id));
                let hovered = ui.ctx().read_response(id).is_some_and(|r| r.hovered());
                // Se registra debajo del contenido (rectángulo del cuadro anterior) para que el botón de abrir reciba su clic.
                let behind = ui
                    .ctx()
                    .read_response(id)
                    .map(|prev| ui.interact(prev.rect, id, Sense::click()));
                let r = egui::Frame::new()
                    .fill(if hovered { p.hover } else { p.card })
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(8)
                    .inner_margin(egui::Margin::symmetric(10, 7))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (dot, _) =
                                ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                            ui.painter().circle_filled(dot.center(), 4.5, pin.color);
                            ui.label(
                                RichText::new(&pin.title)
                                    .size(13.0)
                                    .family(theme::semibold()),
                            );
                            ui.label(RichText::new(&pin.place).size(12.5).color(p.muted));
                            if icons::button(ui, icons::arrow_up_right(), 12.0, p.muted)
                                .on_hover_text(tr("db_views.open_page"))
                                .clicked()
                            {
                                open = Some(pin.id);
                            }
                        });
                    })
                    .response;
                let click = behind.unwrap_or_else(|| ui.interact(r.rect, id, Sense::click()));
                if click
                    .on_hover_text(tr("db_views.center_on_map"))
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
                    && open.is_none()
                {
                    st.geo.focus(ui.ctx(), view.id, &pin.place);
                }
            }
        });
    }
    if let Some(r) = open {
        st.open_row = Some((db.id, r));
    }
    false
}

/// Cronograma por horas: el eje es el día (0–24 h); las barras se arrastran para mover el
/// evento y se estiran por los extremos para cambiar la hora de inicio y de fin.
fn timeline_day(
    ui: &mut Ui,
    db: &mut Database,
    st: &mut DbUi,
    view: &View,
    col: Id,
    editable: bool,
) -> bool {
    let p = pal();
    let mut changed = false;
    let day = *st.tl_day.entry(view.id).or_insert_with(calendar::today);
    let mut new_day = day;
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!(
                "{} {} {}",
                calendar::weekday(day.weekday().num_days_from_monday() as usize),
                day.day(),
                month_name(day.month0())
            ))
            .size(16.0)
            .family(theme::semibold()),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if icons::button(ui, icons::chevron_right(), 15.0, p.muted).clicked() {
                new_day = day + Duration::days(1);
            }
            if ui
                .add(
                    egui::Button::new(RichText::new(tr("db_views.today")).size(12.5))
                        .fill(p.bg)
                        .stroke(Stroke::new(1.0, p.border))
                        .corner_radius(5),
                )
                .clicked()
            {
                new_day = calendar::today();
            }
            if icons::button(ui, icons::chevron_left(), 15.0, p.muted).clicked() {
                new_day = day - Duration::days(1);
            }
        });
    });
    st.tl_day.insert(view.id, new_day);
    let day = new_day;

    let date_kind = db.column(col).is_some_and(|c| c.kind == ColumnKind::Date);
    let rows = rows_of(db, st, view);
    let items: Vec<(usize, DateVal, (i64, i64, bool))> = rows
        .iter()
        .filter_map(|&i| {
            let r = &db.rows[i];
            let v = if date_kind {
                DateVal::parse(&r.text(col))
            } else {
                DateVal::parse(&db.row_date(r, col)?)
            };
            let span = v.day_span(day)?;
            Some((i, v, span))
        })
        .collect();

    let label_w = 200.0;
    let w = ui.available_width();
    let vis_w = (w - label_w).max(100.0);
    let fit = vis_w / 24.0;
    let row_h = 36.0;
    let head_h = 30.0;
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(w, head_h + row_h * items.len().max(1) as f32),
        Sense::hover(),
    );
    let x0 = rect.left() + label_w;
    let area = Rect::from_min_max(Pos2::new(x0, rect.top()), rect.max);
    let painter = ui.painter_at(rect);
    let tpaint = ui.painter_at(area);
    let line = Stroke::new(1.0, p.border);

    // Zoom con la rueda (anclado al puntero) y desplazamiento con Mayús+rueda o rueda horizontal.
    let (mut hour_w, mut off) = st.tl_zoom.get(&view.id).copied().unwrap_or((fit, 0.0));
    hour_w = hour_w.clamp(fit, 6000.0);
    if let Some(pp) = ui.input(|i| i.pointer.hover_pos())
        && area.contains(pp)
        && crate::theme::pointer_on(ui, pp)
    {
        let (sd, shift) = ui.input(|i| (i.smooth_scroll_delta, i.modifiers.shift));
        if shift || sd.x.abs() > 0.0 {
            off -= if sd.x.abs() > 0.0 { sd.x } else { sd.y };
        } else if sd.y != 0.0 {
            let m = (pp.x - x0 + off) / (hour_w / 60.0);
            hour_w = (hour_w * (sd.y * 0.004).exp()).clamp(fit, 6000.0);
            off = m * (hour_w / 60.0) - (pp.x - x0);
        }
        if sd != Vec2::ZERO {
            ui.input_mut(|i| i.smooth_scroll_delta = Vec2::ZERO);
        }
    }
    off = off.clamp(0.0, (24.0 * hour_w - vis_w).max(0.0));
    st.tl_zoom.insert(view.id, (hour_w, off));
    let per_min = hour_w / 60.0;
    let xm = |m: f32| x0 + m * per_min - off;
    // Cuadrícula: el paso baja de horas a minutos según el zoom.
    let step = [1.0f32, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 180.0, 360.0]
        .into_iter()
        .find(|s| s * per_min >= 56.0)
        .unwrap_or(360.0);
    let first = (off / per_min / step).floor() as i64;
    let last = ((off + vis_w) / per_min / step).ceil() as i64;
    for k in first..=last {
        let m = k as f32 * step;
        if !(0.0..=1440.0).contains(&m) {
            continue;
        }
        let x = xm(m);
        tpaint.vline(
            x,
            rect.top() + 4.0..=rect.bottom(),
            Stroke::new(1.0, p.border.gamma_multiply(0.45)),
        );
        tpaint.text(
            Pos2::new(x + 4.0, rect.top() + 14.0),
            Align2::LEFT_CENTER,
            if step >= 60.0 {
                format!("{:02}", (m / 60.0) as i64)
            } else {
                format!("{:02}:{:02}", (m / 60.0) as i64, (m % 60.0) as i64)
            },
            FontId::proportional(11.5),
            p.muted,
        );
    }
    painter.hline(rect.x_range(), rect.top() + head_h - 0.5, line);
    painter.vline(x0, rect.y_range(), line);
    if day == calendar::today() {
        use chrono::Timelike;
        let n = chrono::Local::now().time();
        let x = xm((n.hour() * 60 + n.minute()) as f32);
        tpaint.vline(
            x,
            rect.top() + head_h - 4.0..=rect.bottom(),
            Stroke::new(1.5, theme::tag_solid(8)),
        );
        tpaint.circle_filled(
            Pos2::new(x, rect.top() + head_h - 4.0),
            3.0,
            theme::tag_solid(8),
        );
    }

    let ctx = ui.ctx().clone();
    // (fila, nuevo inicio, nuevo fin) en minutos.
    let mut edit: Option<(Id, i64, i64)> = None;
    let unit = if per_min < 0.8 {
        15.0
    } else if per_min < 3.0 {
        5.0
    } else {
        1.0
    };
    let snap = |m: f32| ((m / unit).round() * unit) as i64;
    for (n, (i, _v, (a, b, timed))) in items.iter().enumerate() {
        let row = &db.rows[*i];
        let y = rect.top() + head_h + n as f32 * row_h;
        painter.hline(
            rect.x_range(),
            y + row_h - 0.5,
            Stroke::new(1.0, p.border.gamma_multiply(0.5)),
        );
        let lr = Rect::from_min_size(Pos2::new(rect.left(), y), Vec2::new(label_w, row_h));
        let lresp = ui
            .interact(lr, egui::Id::new(("tld-l", row.id)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        if lresp.hovered() {
            painter.rect_filled(lr, 0.0, p.hover);
        }
        let mut job = egui::text::LayoutJob::simple_singleline(
            db.row_title(row),
            FontId::new(13.0, theme::medium()),
            p.text,
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width(label_w - 20.0);
        let g = ui.painter().layout_job(job);
        painter.galley(
            Pos2::new(lr.left() + 12.0, lr.center().y - g.size().y / 2.0),
            g,
            p.text,
        );
        if lresp.clicked() {
            st.open_row = Some((db.id, row.id));
        }

        // Barra con tres zonas: borde izquierdo, cuerpo y borde derecho.
        let br = Rect::from_min_max(
            Pos2::new(xm(*a as f32), y + 6.0),
            Pos2::new(xm(*b as f32), y + row_h - 6.0),
        );
        let edge = 9.0f32.min(br.width() / 3.0);
        let sense = if editable {
            Sense::click_and_drag()
        } else {
            Sense::click()
        };
        let body_r = Rect::from_min_max(
            Pos2::new(br.left() + edge, br.top()),
            Pos2::new(br.right() - edge, br.bottom()),
        );
        let left_r = Rect::from_min_max(br.left_top(), Pos2::new(br.left() + edge, br.bottom()));
        let right_r = Rect::from_min_max(Pos2::new(br.right() - edge, br.top()), br.right_bottom());
        let clip = |r: Rect| {
            let c = r.intersect(area);
            if c.width() < 1.0 {
                Rect::from_min_size(Pos2::new(-100.0, -100.0), Vec2::splat(1.0))
            } else {
                c
            }
        };
        let body = ui.interact(clip(body_r), egui::Id::new(("tld-b", row.id)), sense);
        let (lh, rh) = if editable {
            (
                ui.interact(
                    clip(left_r),
                    egui::Id::new(("tld-s", row.id)),
                    Sense::drag(),
                ),
                ui.interact(
                    clip(right_r),
                    egui::Id::new(("tld-e", row.id)),
                    Sense::drag(),
                ),
            )
        } else {
            (body.clone(), body.clone())
        };
        // El desplazamiento se guarda mientras se arrastra: al soltar el puntero ya no tiene origen.
        let dx = |r: &egui::Response| {
            let key = r.id.with("dx");
            if r.dragged() {
                let d = ctx.input(
                    |i| match (i.pointer.press_origin(), i.pointer.latest_pos()) {
                        (Some(o), Some(l)) => l.x - o.x,
                        _ => 0.0,
                    },
                );
                ctx.data_mut(|m| m.insert_temp(key, d));
                d
            } else if r.drag_stopped() {
                ctx.data(|m| m.get_temp::<f32>(key)).unwrap_or(0.0)
            } else {
                0.0
            }
        };
        let (mut na, mut nb) = (*a, *b);
        let mut dragging = false;
        if editable {
            if body.dragged() || body.drag_stopped() {
                let d = snap(dx(&body) / per_min).clamp(-*a, 1440 - *b);
                na = a + d;
                nb = b + d;
                dragging = true;
            } else if lh.dragged() || lh.drag_stopped() {
                na = (a + snap(dx(&lh) / per_min)).clamp(0, b - 1);
                dragging = true;
            } else if rh.dragged() || rh.drag_stopped() {
                nb = (b + snap(dx(&rh) / per_min)).clamp(a + 1, 1440);
                dragging = true;
            }
            if dragging
                && (body.drag_stopped() || lh.drag_stopped() || rh.drag_stopped())
                && (na, nb) != (*a, *b)
            {
                edit = Some((row.id, na, nb));
            }
        }
        let color = row_color(db, row);
        let (bg, fg) = theme::tag_colors(color);
        let vis = Rect::from_min_max(
            Pos2::new(xm(na as f32), br.top()),
            Pos2::new(xm(nb as f32), br.bottom()),
        );
        let painter = &tpaint;
        let hot = body.hovered() || lh.hovered() || rh.hovered() || dragging;
        painter.rect_filled(
            vis,
            6.0,
            if hot {
                bg.gamma_multiply(0.85)
            } else if *timed {
                bg
            } else {
                bg.gamma_multiply(0.55)
            },
        );
        painter.rect_stroke(
            vis,
            6.0,
            Stroke::new(1.0, theme::tag_solid(color).gamma_multiply(0.5)),
            egui::StrokeKind::Inside,
        );
        if editable && (hot || vis.width() > 24.0) {
            for (r, on) in [(&lh, vis.left() + 3.0), (&rh, vis.right() - 3.0)] {
                if r.hovered() || r.dragged() || hot {
                    painter.vline(
                        on,
                        vis.top() + 7.0..=vis.bottom() - 7.0,
                        Stroke::new(2.0, fg.gamma_multiply(0.7)),
                    );
                }
            }
        }
        let hm = |m: i64| format!("{:02}:{:02}", (m / 60).min(23), m % 60);
        let label = if *timed || dragging {
            format!("{}  {}–{}", db.row_title(row), hm(na), hm(nb.min(1439)))
        } else {
            db.row_title(row)
        };
        let g = ui
            .painter()
            .layout_no_wrap(label, FontId::new(12.0, theme::medium()), fg);
        painter.with_clip_rect(vis).galley(
            Pos2::new(
                vis.left().max(area.left()) + 8.0,
                vis.center().y - g.size().y / 2.0,
            ),
            g,
            fg,
        );
        if editable {
            for (r, cursor) in [
                (&lh, CursorIcon::ResizeHorizontal),
                (&rh, CursorIcon::ResizeHorizontal),
                (&body, CursorIcon::Grab),
            ] {
                if r.hovered() || r.dragged() {
                    ctx.set_cursor_icon(cursor);
                }
            }
        }
        if body.clicked() {
            st.open_row = Some((db.id, row.id));
        }
    }
    if items.is_empty() {
        painter.text(
            Pos2::new(x0 + 16.0, rect.top() + head_h + row_h / 2.0),
            Align2::LEFT_CENTER,
            tr("db_views.no_dated_items_this_day"),
            FontId::proportional(13.0),
            p.faint,
        );
    }
    if let Some((id, a, b)) = edit
        && date_kind
        && let Some(row) = db.rows.iter_mut().find(|r| r.id == id)
    {
        let mut v = DateVal::parse(&row.text(col));
        v.set_day_span(day, a, b);
        *row.text_mut(col) = v.to_text();
        row.touch();
        changed = true;
    }
    ui.horizontal(|ui| {
        if editable && crate::database::add_row_button(ui, tr("db_views.new")).clicked() {
            new_row_on(db, st, col, day);
            changed = true;
        }
    });
    changed
}
