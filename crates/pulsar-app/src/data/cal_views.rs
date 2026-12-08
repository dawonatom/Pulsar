//! Vistas del calendario global además del mes: día, 4 días, semana (con horas), año y agenda.

use crate::calendar::{CalEvent, CalOut, month_name, month_short, today, weekday, weekday_initial};
use crate::i18n::tr;
use crate::icons;
use crate::theme::{self, pal};
use chrono::{Datelike, Duration, Local, NaiveDate, NaiveTime, Timelike};
use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontId, Rect, RichText, Sense, Stroke, Ui, Vec2,
};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum CalView {
    Day,
    Days4,
    Week,
    #[default]
    Month,
    Year,
    Agenda,
}

impl CalView {
    pub const ALL: [CalView; 6] = [
        CalView::Day,
        CalView::Days4,
        CalView::Week,
        CalView::Month,
        CalView::Year,
        CalView::Agenda,
    ];
    pub fn label(self) -> &'static str {
        match self {
            CalView::Day => tr("cal_views.day"),
            CalView::Days4 => tr("cal_views.4_days"),
            CalView::Week => tr("cal_views.week"),
            CalView::Month => tr("cal_views.month"),
            CalView::Year => tr("cal_views.year"),
            CalView::Agenda => tr("cal_views.agenda"),
        }
    }
    /// Cuántos días muestran las vistas con horas.
    fn days(self) -> usize {
        match self {
            CalView::Day => 1,
            CalView::Days4 => 4,
            _ => 7,
        }
    }
}

pub fn monday(d: NaiveDate) -> NaiveDate {
    d - Duration::days(d.weekday().num_days_from_monday() as i64)
}

/// Primer día que se muestra en las vistas con horas.
pub fn first_day(view: CalView, anchor: NaiveDate) -> NaiveDate {
    match view {
        CalView::Week => monday(anchor),
        _ => anchor,
    }
}

fn add_months(d: NaiveDate, n: i32) -> NaiveDate {
    let m = d.year() * 12 + d.month0() as i32 + n;
    let (y, mo) = (m.div_euclid(12), m.rem_euclid(12) as u32 + 1);
    let mut day = d.day();
    loop {
        if let Some(nd) = NaiveDate::from_ymd_opt(y, mo, day) {
            return nd;
        }
        day -= 1;
    }
}

/// Mueve la fecha de referencia una "página" hacia delante (+1) o atrás (-1).
pub fn step(view: CalView, anchor: NaiveDate, dir: i32) -> NaiveDate {
    let n = dir as i64;
    match view {
        CalView::Day => anchor + Duration::days(n),
        CalView::Days4 => anchor + Duration::days(4 * n),
        CalView::Week | CalView::Agenda => anchor + Duration::days(7 * n),
        CalView::Month => add_months(anchor, dir),
        CalView::Year => add_months(anchor, 12 * dir),
    }
}

fn short_month(d: NaiveDate) -> &'static str {
    month_short(d.month0())
}

pub fn title(view: CalView, anchor: NaiveDate) -> String {
    let long = |d: NaiveDate| {
        crate::i18n::tr_args(
            "cal_views.txt",
            &[
                ("n0", (d.day()).to_string()),
                ("n1", (month_name(d.month0())).to_string()),
                ("n2", (d.year()).to_string()),
            ],
        )
    };
    match view {
        CalView::Day => long(anchor),
        CalView::Month => crate::i18n::tr_args(
            "cal_views.txt_2",
            &[
                ("n0", (month_name(anchor.month0())).to_string()),
                ("n1", (anchor.year()).to_string()),
            ],
        ),
        CalView::Year => anchor.year().to_string(),
        CalView::Agenda => {
            crate::i18n::tr_args("cal_views.from", &[("n0", (long(anchor)).to_string())])
        }
        CalView::Days4 | CalView::Week => {
            let a = first_day(view, anchor);
            let b = a + Duration::days(view.days() as i64 - 1);
            if a.month() == b.month() {
                crate::i18n::tr_args(
                    "cal_views.txt_3",
                    &[
                        ("n0", (a.day()).to_string()),
                        ("n1", (b.day()).to_string()),
                        ("n2", (month_name(a.month0())).to_string()),
                        ("n3", (a.year()).to_string()),
                    ],
                )
            } else if a.year() == b.year() {
                crate::i18n::tr_args(
                    "cal_views.txt_4",
                    &[
                        ("n0", (a.day()).to_string()),
                        ("n1", (short_month(a)).to_string()),
                        ("n2", (b.day()).to_string()),
                        ("n3", (short_month(b)).to_string()),
                        ("n4", (a.year()).to_string()),
                    ],
                )
            } else {
                crate::i18n::tr_args(
                    "cal.fmt.cross_year",
                    &[
                        ("a", a.day().to_string()),
                        ("ma", short_month(a).to_string()),
                        ("ya", a.year().to_string()),
                        ("b", b.day().to_string()),
                        ("mb", short_month(b).to_string()),
                        ("yb", b.year().to_string()),
                    ],
                )
            }
        }
    }
}

/// Barra superior: Hoy, ‹ ›, título y selector de vista.
pub fn toolbar(ui: &mut Ui, view: &mut CalView, anchor: &mut NaiveDate) {
    let p = pal();
    ui.horizontal(|ui| {
        if theme::outline_button(ui, None, tr("cal_views.today")).clicked() {
            *anchor = today();
        }
        if icons::button(ui, icons::chevron_left(), 15.0, p.muted)
            .on_hover_text(tr("cal_views.previous"))
            .clicked()
        {
            *anchor = step(*view, *anchor, -1);
        }
        if icons::button(ui, icons::chevron_right(), 15.0, p.muted)
            .on_hover_text(tr("cal_views.next"))
            .clicked()
        {
            *anchor = step(*view, *anchor, 1);
        }
        ui.label(
            RichText::new(title(*view, *anchor))
                .size(20.0)
                .family(theme::semibold()),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            egui::ComboBox::from_id_salt("cal-view")
                .width(110.0)
                .selected_text(view.label())
                .show_ui(ui, |ui| {
                    for v in CalView::ALL {
                        if ui.selectable_label(*view == v, v.label()).clicked() {
                            *view = v;
                        }
                    }
                });
        });
    });
}

fn time_label(t: NaiveTime) -> String {
    format!("{:02}:{:02}", t.hour(), t.minute())
}

const HOUR_H: f32 = 48.0;
const GUTTER: f32 = 56.0;

/// Día, 4 días o semana: columnas por día con franja de "todo el día" y horas.
pub fn time_grid(
    ui: &mut Ui,
    salt: &str,
    view: CalView,
    anchor: NaiveDate,
    events: &[CalEvent],
    height: f32,
) -> Option<CalOut> {
    let p = pal();
    let mut out = None;
    let ctx = ui.ctx().clone();
    let first = first_day(view, anchor);
    let n = view.days();
    let w = ui.available_width();
    let cw = (w - GUTTER) / n as f32;
    let now = today();
    let line = Stroke::new(1.0, p.border);
    let sid = egui::Id::new(salt);

    // Cabecera con el día de la semana y su número.
    let (head, _) = ui.allocate_exact_size(Vec2::new(w, 58.0), Sense::hover());
    for k in 0..n {
        let day = first + Duration::days(k as i64);
        let cx = head.left() + GUTTER + cw * k as f32 + cw / 2.0;
        ui.painter().text(
            egui::pos2(cx, head.top() + 10.0),
            Align2::CENTER_CENTER,
            weekday(day.weekday().num_days_from_monday() as usize).to_uppercase(),
            FontId::new(11.0, theme::medium()),
            if day == now {
                theme::tag_solid(8)
            } else {
                p.muted
            },
        );
        let c = egui::pos2(cx, head.top() + 34.0);
        if day == now {
            ui.painter().circle_filled(c, 15.0, theme::tag_solid(8));
        }
        ui.painter().text(
            c,
            Align2::CENTER_CENTER,
            day.day().to_string(),
            FontId::new(18.0, theme::semibold()),
            if day == now { Color32::WHITE } else { p.text },
        );
    }

    // Franja de eventos de todo el día.
    let all_day: Vec<Vec<&CalEvent>> = (0..n)
        .map(|k| {
            let d = first + Duration::days(k as i64);
            events
                .iter()
                .filter(|e| e.date == d && e.start.is_none())
                .collect()
        })
        .collect();
    let rows = all_day.iter().map(Vec::len).max().unwrap_or(0);
    if rows > 0 {
        let (strip, _) =
            ui.allocate_exact_size(Vec2::new(w, rows as f32 * 24.0 + 6.0), Sense::hover());
        ui.painter().text(
            egui::pos2(strip.left() + GUTTER - 8.0, strip.top() + 14.0),
            Align2::RIGHT_CENTER,
            tr("cal_views.all_day"),
            FontId::proportional(10.0),
            p.faint,
        );
        for (k, list) in all_day.iter().enumerate() {
            for (r, e) in list.iter().enumerate() {
                let rect = Rect::from_min_size(
                    egui::pos2(
                        strip.left() + GUTTER + cw * k as f32 + 3.0,
                        strip.top() + 3.0 + r as f32 * 24.0,
                    ),
                    Vec2::new(cw - 8.0, 21.0),
                );
                let resp = ui.interact(rect, sid.with(("ad", e.db, e.row)), Sense::click());
                let fill = e.solid();
                ui.painter().rect_filled(
                    rect,
                    5.0,
                    if resp.hovered() {
                        fill
                    } else {
                        fill.gamma_multiply(0.85)
                    },
                );
                let g = ui.painter().layout(
                    e.title.clone(),
                    FontId::new(12.0, theme::medium()),
                    Color32::WHITE,
                    rect.width() - 10.0,
                );
                ui.painter().galley(
                    egui::pos2(rect.left() + 6.0, rect.center().y - g.size().y / 2.0),
                    g,
                    Color32::WHITE,
                );
                if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    out = Some(CalOut::Open(e.db, e.row));
                }
            }
        }
    }
    ui.painter().hline(
        egui::Rangef::new(head.left(), head.right()),
        ui.cursor().top(),
        line,
    );

    // Horas con desplazamiento; al abrir empieza hacia las 7:00.
    let init_id = sid.with("scrolled");
    let fresh = !ctx.data(|d| d.get_temp::<bool>(init_id).unwrap_or(false));
    let mut sa = egui::ScrollArea::vertical()
        .id_salt(sid.with("hours"))
        .max_height(height)
        .auto_shrink([false, false]);
    if fresh {
        sa = sa.vertical_scroll_offset(7.0 * HOUR_H - 12.0);
        ctx.data_mut(|d| d.insert_temp(init_id, true));
    }
    sa.show(ui, |ui| {
        let (rect, bg) = ui.allocate_exact_size(Vec2::new(w, HOUR_H * 24.0), Sense::click());
        let painter = ui.painter_at(rect);
        for h in 0..24 {
            let y = rect.top() + HOUR_H * h as f32;
            if h > 0 {
                painter.text(
                    egui::pos2(rect.left() + GUTTER - 8.0, y),
                    Align2::RIGHT_CENTER,
                    format!("{h:02}:00"),
                    FontId::proportional(10.5),
                    p.faint,
                );
            }
            painter.hline(
                egui::Rangef::new(rect.left() + GUTTER - 4.0, rect.right()),
                y,
                line,
            );
        }
        for k in 0..=n {
            let x = rect.left() + GUTTER + cw * k as f32;
            painter.vline(x, rect.y_range(), line);
        }
        // Hoy resaltado.
        for k in 0..n {
            if first + Duration::days(k as i64) == now {
                painter.rect_filled(
                    Rect::from_min_size(
                        egui::pos2(rect.left() + GUTTER + cw * k as f32, rect.top()),
                        Vec2::new(cw, rect.height()),
                    ),
                    0.0,
                    p.accent.gamma_multiply(0.05),
                );
            }
        }

        // Eventos con hora, repartidos en carriles cuando se solapan.
        let mut clicked_event = false;
        for k in 0..n {
            let day = first + Duration::days(k as i64);
            let mut list: Vec<(&CalEvent, f32, f32)> = events
                .iter()
                .filter(|e| e.date == day)
                .filter_map(|e| {
                    let t = e.start?;
                    let top = t.hour() as f32 + t.minute() as f32 / 60.0;
                    Some((e, top, (top + 1.0).min(24.0)))
                })
                .collect();
            list.sort_by(|a, b| a.1.total_cmp(&b.1));
            // Carriles por grupos de eventos que se tocan.
            let mut placed: Vec<(usize, usize, usize)> = vec![]; // (índice, carril, nº carriles)
            let mut i = 0;
            while i < list.len() {
                let mut j = i;
                let mut end = list[i].2;
                let mut lane_ends: Vec<f32> = vec![];
                let mut lanes_of: Vec<usize> = vec![];
                while j < list.len() && list[j].1 < end {
                    let lane = lane_ends
                        .iter()
                        .position(|e| *e <= list[j].1)
                        .unwrap_or_else(|| {
                            lane_ends.push(0.0);
                            lane_ends.len() - 1
                        });
                    lane_ends[lane] = list[j].2;
                    lanes_of.push(lane);
                    end = end.max(list[j].2);
                    j += 1;
                }
                for (off, lane) in lanes_of.iter().enumerate() {
                    placed.push((i + off, *lane, lane_ends.len()));
                }
                i = j;
            }
            for (idx, lane, lanes) in placed {
                let (e, top, bottom) = list[idx];
                let col_w = (cw - 6.0) / lanes as f32;
                let r = Rect::from_min_size(
                    egui::pos2(
                        rect.left() + GUTTER + cw * k as f32 + 3.0 + col_w * lane as f32,
                        rect.top() + top * HOUR_H + 1.0,
                    ),
                    Vec2::new(col_w - 2.0, ((bottom - top) * HOUR_H - 2.0).max(20.0)),
                );
                let resp = ui.interact(r, sid.with(("ev", e.db, e.row)), Sense::click());
                let fill = e.solid();
                painter.rect_filled(
                    r,
                    6.0,
                    if resp.hovered() {
                        fill
                    } else {
                        fill.gamma_multiply(0.88)
                    },
                );
                let g = painter.layout(
                    format!(
                        "{}\n{}",
                        e.title,
                        e.start.map(time_label).unwrap_or_default()
                    ),
                    FontId::new(11.5, theme::medium()),
                    Color32::WHITE,
                    r.width() - 10.0,
                );
                painter
                    .with_clip_rect(r)
                    .galley(r.min + Vec2::new(6.0, 3.0), g, Color32::WHITE);
                if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    out = Some(CalOut::Open(e.db, e.row));
                    clicked_event = true;
                }
            }
        }

        // Línea de la hora actual.
        for k in 0..n {
            if first + Duration::days(k as i64) == now {
                let t = Local::now().time();
                let y = rect.top() + (t.hour() as f32 + t.minute() as f32 / 60.0) * HOUR_H;
                let x0 = rect.left() + GUTTER + cw * k as f32;
                let red = theme::tag_solid(8);
                painter.hline(egui::Rangef::new(x0, x0 + cw), y, Stroke::new(2.0, red));
                painter.circle_filled(egui::pos2(x0, y), 4.5, red);
            }
        }

        // Clic en un hueco: crear en ese día.
        if bg.clicked()
            && !clicked_event
            && let Some(pp) = bg.interact_pointer_pos()
            && pp.x > rect.left() + GUTTER
        {
            let k = (((pp.x - rect.left() - GUTTER) / cw) as usize).min(n - 1);
            out = Some(CalOut::Add(first + Duration::days(k as i64)));
        }
    });
    out
}

/// Lista cronológica de lo que viene, agrupada por día.
pub fn agenda(
    ui: &mut Ui,
    salt: &str,
    from: NaiveDate,
    events: &[CalEvent],
    db_name: &dyn Fn(pulsar_core::Id) -> String,
) -> Option<CalOut> {
    let p = pal();
    let mut out = None;
    let to = from + Duration::days(90);
    let mut by_day: BTreeMap<NaiveDate, Vec<&CalEvent>> = BTreeMap::new();
    for e in events.iter().filter(|e| e.date >= from && e.date < to) {
        by_day.entry(e.date).or_default().push(e);
    }
    if by_day.is_empty() {
        ui.add_space(30.0);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new(tr("cal_views.no_events_in_the_next"))
                    .size(14.0)
                    .family(theme::semibold()),
            );
            ui.label(RichText::new(tr("cal_views.change_the_date_with_the")).color(p.muted));
        });
        return None;
    }
    let now = today();
    for (day, mut list) in by_day {
        list.sort_by_key(|e| e.start);
        ui.add_space(2.0);
        let rows = list.len() as f32;
        let (rect, _) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), rows * 32.0 + 14.0),
            Sense::hover(),
        );
        ui.painter().hline(
            egui::Rangef::new(rect.left(), rect.right()),
            rect.top(),
            Stroke::new(1.0, p.border),
        );
        // Día a la izquierda.
        let today_c = if day == now {
            theme::tag_solid(8)
        } else {
            p.text
        };
        ui.painter().text(
            egui::pos2(rect.left() + 34.0, rect.top() + 24.0),
            Align2::RIGHT_CENTER,
            day.day().to_string(),
            FontId::new(22.0, theme::semibold()),
            today_c,
        );
        ui.painter().text(
            egui::pos2(rect.left() + 44.0, rect.top() + 24.0),
            Align2::LEFT_CENTER,
            format!(
                "{}, {}",
                short_month(day),
                weekday(day.weekday().num_days_from_monday() as usize)
            )
            .to_uppercase(),
            FontId::new(11.0, theme::medium()),
            p.muted,
        );
        for (k, e) in list.iter().enumerate() {
            let r = Rect::from_min_size(
                egui::pos2(rect.left() + 140.0, rect.top() + 7.0 + k as f32 * 32.0),
                Vec2::new(rect.width() - 150.0, 30.0),
            );
            let resp = ui.interact(
                r,
                egui::Id::new(salt).with(("ag", e.db, e.row)),
                Sense::click(),
            );
            if resp.hovered() {
                ui.painter().rect_filled(r, 6.0, p.hover);
            }
            ui.painter()
                .circle_filled(egui::pos2(r.left() + 12.0, r.center().y), 5.0, e.solid());
            ui.painter().text(
                egui::pos2(r.left() + 30.0, r.center().y),
                Align2::LEFT_CENTER,
                e.start
                    .map(time_label)
                    .unwrap_or_else(|| tr("cal_views.all_day_2").into()),
                FontId::proportional(12.5),
                p.muted,
            );
            ui.painter().text(
                egui::pos2(r.left() + 130.0, r.center().y),
                Align2::LEFT_CENTER,
                &e.title,
                FontId::new(13.5, theme::medium()),
                p.text,
            );
            ui.painter().text(
                egui::pos2(r.right() - 10.0, r.center().y),
                Align2::RIGHT_CENTER,
                db_name(e.db),
                FontId::proportional(12.0),
                p.faint,
            );
            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                out = Some(CalOut::Open(e.db, e.row));
            }
        }
    }
    out
}

pub enum YearOut {
    Day(NaiveDate),
    Month(NaiveDate),
}

/// Los doce meses del año; los días con eventos van marcados.
pub fn year(ui: &mut Ui, salt: &str, year: i32, events: &[CalEvent]) -> Option<YearOut> {
    let p = pal();
    let mut out = None;
    let now = today();
    let w = ui.available_width();
    let cols = if w > 980.0 {
        4
    } else if w > 640.0 {
        3
    } else {
        2
    };
    let mw = (w - 16.0 * (cols as f32 - 1.0)) / cols as f32;
    let cell = (mw / 7.0).min(34.0);
    let mh = 30.0 + cell * 6.0 + 18.0;
    let with_events: std::collections::HashSet<NaiveDate> = events.iter().map(|e| e.date).collect();
    let (area, _) = ui.allocate_exact_size(
        Vec2::new(w, (12 / cols) as f32 * (mh + 8.0)),
        Sense::hover(),
    );
    for m in 0..12u32 {
        let (r, c) = ((m / cols as u32) as f32, (m % cols as u32) as f32);
        let origin = area.min + Vec2::new(c * (mw + 16.0), r * (mh + 8.0));
        let first = NaiveDate::from_ymd_opt(year, m + 1, 1).unwrap();
        let name_r = Rect::from_min_size(origin, Vec2::new(mw, 24.0));
        let nr = ui.interact(name_r, egui::Id::new(salt).with(("m", m)), Sense::click());
        ui.painter().text(
            egui::pos2(origin.x + 6.0, origin.y + 12.0),
            Align2::LEFT_CENTER,
            {
                let s = month_name(m);
                let mut c = s.chars();
                c.next()
                    .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                    .unwrap_or_default()
            },
            FontId::new(14.0, theme::semibold()),
            if nr.hovered() { p.accent } else { p.text },
        );
        if nr.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            out = Some(YearOut::Month(first));
        }
        for k in 0..7usize {
            let d = &weekday_initial(k);
            ui.painter().text(
                egui::pos2(origin.x + cell * k as f32 + cell / 2.0, origin.y + 36.0),
                Align2::CENTER_CENTER,
                *d,
                FontId::proportional(10.0),
                p.faint,
            );
        }
        let start = monday(first);
        for k in 0..42 {
            let day = start + Duration::days(k);
            if day.month() != first.month() {
                continue;
            }
            let (wk, dw) = ((k / 7) as f32, (k % 7) as f32);
            let cr = Rect::from_min_size(
                origin + Vec2::new(dw * cell, 46.0 + wk * cell),
                Vec2::splat(cell),
            );
            let resp = ui.interact(cr, egui::Id::new(salt).with(("d", day)), Sense::click());
            if resp.hovered() {
                ui.painter()
                    .circle_filled(cr.center(), cell * 0.42, p.hover);
            }
            if day == now {
                ui.painter()
                    .circle_filled(cr.center(), cell * 0.42, theme::tag_solid(8));
            }
            ui.painter().text(
                cr.center(),
                Align2::CENTER_CENTER,
                day.day().to_string(),
                FontId::new(
                    11.5,
                    if with_events.contains(&day) {
                        theme::semibold()
                    } else {
                        egui::FontFamily::Proportional
                    },
                ),
                if day == now {
                    Color32::WHITE
                } else if with_events.contains(&day) {
                    p.text
                } else {
                    p.muted
                },
            );
            if with_events.contains(&day) && day != now {
                ui.painter().circle_filled(
                    cr.center() + Vec2::new(0.0, cell * 0.34),
                    1.8,
                    p.accent,
                );
            }
            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                out = Some(YearOut::Day(day));
            }
        }
    }
    out
}
