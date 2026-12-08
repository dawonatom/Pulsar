//! Selectores rápidos de las celdas, al estilo de Notion: al pulsar una celda se abre
//! directamente el selector de su tipo (fecha, selección, multiselección o relación).

use crate::calendar::{
    add_months, first_of_month, month_name, month_short, today, weekday_initial,
};
use crate::i18n::{tr, tr_args};
use crate::icons;
use crate::theme::{self, pal};
use chrono::{Datelike, Duration, NaiveDate, NaiveTime};
use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontId, Rect, RichText, Sense, Stroke, Ui, Vec2,
};
use pulsar_core::*;

// ───────────────────────── piezas comunes ─────────────────────────

/// Interruptor deslizante (34 × 20).
pub fn switch(ui: &mut Ui, on: &mut bool) -> bool {
    let p = pal();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(34.0, 20.0), Sense::click());
    let t = ui.ctx().animate_bool_with_time(resp.id, *on, 0.1);
    let bg = p.border.lerp_to_gamma(p.accent, t);
    ui.painter().rect_filled(rect, 10.0, bg);
    let x = egui::lerp(rect.left() + 10.0..=rect.right() - 10.0, t);
    ui.painter()
        .circle_filled(egui::pos2(x, rect.center().y), 8.0, Color32::WHITE);
    let click = resp.on_hover_cursor(CursorIcon::PointingHand).clicked();
    if click {
        *on = !*on;
    }
    click
}

/// Fila de texto a la izquierda y un control a la derecha (altura 30).
fn toggle_row(ui: &mut Ui, text: &str, on: &mut bool) -> bool {
    let p = pal();
    let mut ch = false;
    ui.horizontal(|ui| {
        ui.set_height(30.0);
        ui.add_space(6.0);
        ui.label(RichText::new(text).size(13.5).color(p.text));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(6.0);
            ch = switch(ui, on);
        });
    });
    ch
}

/// Fila con un valor a la derecha que se despliega al pulsarla.
fn fold_row(ui: &mut Ui, text: &str, value: &str, open: &mut bool) {
    let p = pal();
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, 6.0, p.selected);
    }
    ui.painter().text(
        egui::pos2(rect.left() + 6.0, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(13.5),
        p.text,
    );
    ui.painter().text(
        egui::pos2(rect.right() - 20.0, rect.center().y),
        Align2::RIGHT_CENTER,
        value,
        FontId::proportional(13.0),
        p.faint,
    );
    icons::paint(
        ui,
        if *open {
            icons::chevron_down()
        } else {
            icons::chevron_right()
        },
        Rect::from_center_size(
            egui::pos2(rect.right() - 10.0, rect.center().y),
            Vec2::splat(13.0),
        ),
        p.faint,
    );
    if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
        *open = !*open;
    }
}

fn plain_row(
    ui: &mut Ui,
    icon: Option<egui::ImageSource<'static>>,
    text: &str,
    color: Color32,
) -> bool {
    let p = pal();
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, 6.0, p.selected);
    }
    let mut x = rect.left() + 8.0;
    if let Some(i) = icon {
        icons::paint(
            ui,
            i,
            Rect::from_center_size(egui::pos2(x + 7.0, rect.center().y), Vec2::splat(14.0)),
            color,
        );
        x += 22.0;
    }
    ui.painter().text(
        egui::pos2(x, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(13.5),
        color,
    );
    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// Cuadro de texto con borde redondeado (el borde se resalta con el foco de `focus`).
fn field<R>(ui: &mut Ui, focus: egui::Id, add: impl FnOnce(&mut Ui) -> R) -> R {
    let p = pal();
    let focused = ui.memory(|m| m.has_focus(focus));
    egui::Frame::new()
        .fill(p.bg)
        .stroke(Stroke::new(1.0, if focused { p.accent } else { p.border }))
        .corner_radius(6)
        .inner_margin(egui::Margin::symmetric(8, 5))
        .show(ui, add)
        .inner
}

// ───────────────────────── formatos de fecha ─────────────────────────

pub const FORMATS: [&str; 5] = [
    "db_pickers.fmt_full",
    "db_pickers.fmt_mdy",
    "db_pickers.fmt_dmy",
    "db_pickers.fmt_ymd",
    "db_pickers.fmt_relative",
];

pub fn format_name(i: u8) -> &'static str {
    tr(FORMATS[(i as usize).min(FORMATS.len() - 1)])
}

fn full(d: NaiveDate) -> String {
    tr_args(
        "db_pickers.full_date",
        &[
            ("d", d.day().to_string()),
            ("m", month_short(d.month0()).to_string()),
            ("y", d.year().to_string()),
        ],
    )
}

/// Fecha en el formato de la propiedad.
pub fn fmt_date(d: NaiveDate, fmt: u8) -> String {
    match fmt {
        1 => d.format("%m/%d/%Y").to_string(),
        2 => d.format("%d/%m/%Y").to_string(),
        3 => d.format("%Y/%m/%d").to_string(),
        4 => match (d - today()).num_days() {
            0 => tr("db_pickers.today").to_string(),
            1 => tr("db_pickers.tomorrow").to_string(),
            -1 => tr("db_pickers.yesterday").to_string(),
            n if (2..=14).contains(&n) => tr_args("db_pickers.in_days", &[("n", n.to_string())]),
            n if (-14..=-2).contains(&n) => {
                tr_args("db_pickers.days_ago", &[("n", (-n).to_string())])
            }
            _ => full(d),
        },
        _ => full(d),
    }
}

fn hm(t: NaiveTime) -> String {
    t.format("%H:%M").to_string()
}

/// Texto de la celda: «7 dic 2026 09:30 → 9 dic 2026».
pub fn fmt_val(v: &DateVal, fmt: u8) -> String {
    let Some(s) = v.start else {
        return String::new();
    };
    let mut out = fmt_date(s, fmt);
    if let Some(t) = v.start_time {
        out.push(' ');
        out.push_str(&hm(t));
    }
    if let Some(e) = v.end {
        out.push_str(" → ");
        if e != s || v.start_time.is_none() {
            out.push_str(&fmt_date(e, fmt));
            if let Some(t) = v.end_time {
                out.push(' ');
                out.push_str(&hm(t));
            }
        } else if let Some(t) = v.end_time {
            out.push_str(&hm(t));
        }
    }
    out
}

fn reminder_name(r: Option<u32>) -> String {
    match r {
        None => tr("db_pickers.rem_none").to_string(),
        Some(0) => tr("db_pickers.rem_at_time").to_string(),
        Some(m) if m >= 1440 => tr_args("db_pickers.rem_days", &[("n", (m / 1440).to_string())]),
        Some(m) if m >= 60 => tr_args("db_pickers.rem_hours", &[("n", (m / 60).to_string())]),
        Some(m) => tr_args("db_pickers.rem_minutes", &[("n", m.to_string())]),
    }
}

/// Lee una fecha escrita a mano: AAAA-MM-DD, DD/MM/AAAA o AAAA/MM/DD.
pub fn parse_typed(s: &str) -> Option<NaiveDate> {
    let s = s.trim();
    ["%Y-%m-%d", "%d/%m/%Y", "%Y/%m/%d", "%d-%m-%Y"]
        .iter()
        .find_map(|f| NaiveDate::parse_from_str(s, f).ok())
}

// ───────────────────────── calendario ─────────────────────────

#[derive(Clone, Default)]
struct DpState {
    month: Option<NaiveDate>,
    picking_end: bool,
    /// Modo de rango (interruptor «Fecha de fin»); None = se deduce del valor.
    range: Option<bool>,
    fmt_open: bool,
    rem_open: bool,
}

/// Qué controles muestra el selector de fecha.
#[derive(Clone, Copy)]
pub struct DpOpts {
    pub end: bool,
    pub time: bool,
    pub format: bool,
    pub remind: bool,
    pub clear: bool,
}

impl DpOpts {
    pub const FULL: DpOpts = DpOpts {
        end: true,
        time: true,
        format: true,
        remind: true,
        clear: true,
    };
    pub const PLAIN: DpOpts = DpOpts {
        end: false,
        time: false,
        format: false,
        remind: false,
        clear: false,
    };
}

/// Primer día de la semana en el idioma activo (1 = lunes, 0 = domingo).
fn week_starts_monday() -> bool {
    tr("db_pickers.week_starts_monday") == "1"
}

/// Campo de fecha editable. Devuelve true si se cambió la fecha.
fn date_field(ui: &mut Ui, id: egui::Id, date: &mut Option<NaiveDate>, fmt: u8, w: f32) -> bool {
    let shown = date
        .map(|d| fmt_date(d, if fmt == 4 { 0 } else { fmt }))
        .unwrap_or_default();
    let key = id.with("buf");
    let mut buf: String = ui
        .data(|d| d.get_temp(key))
        .unwrap_or_else(|| shown.clone());
    let editing = ui.memory(|m| m.has_focus(id));
    if !editing {
        buf = shown;
    }
    let mut changed = false;
    let r = field(ui, id, |ui| {
        ui.add(
            egui::TextEdit::singleline(&mut buf)
                .id(id)
                .frame(false)
                .desired_width(w)
                .hint_text(tr("db_pickers.date_hint")),
        )
    });
    if r.lost_focus() {
        if let Some(d) = parse_typed(&buf) {
            *date = Some(d);
            changed = true;
        }
        ui.data_mut(|d| d.remove::<String>(key));
    } else {
        ui.data_mut(|d| d.insert_temp(key, buf));
    }
    changed
}

fn time_field(ui: &mut Ui, id: egui::Id, t: &mut Option<NaiveTime>) -> bool {
    let key = id.with("buf");
    let cur = t.map(hm).unwrap_or_default();
    let mut buf: String = ui.data(|d| d.get_temp(key)).unwrap_or_else(|| cur.clone());
    if !ui.memory(|m| m.has_focus(id)) {
        buf = cur;
    }
    let mut changed = false;
    let r = field(ui, id, |ui| {
        ui.add(
            egui::TextEdit::singleline(&mut buf)
                .id(id)
                .frame(false)
                .desired_width(40.0)
                .hint_text("HH:MM"),
        )
    });
    if r.lost_focus() {
        if let Ok(v) = NaiveTime::parse_from_str(buf.trim(), "%H:%M") {
            *t = Some(v);
            changed = true;
        }
        ui.data_mut(|d| d.remove::<String>(key));
    } else {
        ui.data_mut(|d| d.insert_temp(key, buf));
    }
    changed
}

/// Cuerpo del selector de fecha. `pid` identifica el selector (estado interno).
/// Devuelve true si cambió el valor o el formato.
pub fn date_body(ui: &mut Ui, pid: egui::Id, v: &mut DateVal, fmt: &mut u8, o: DpOpts) -> bool {
    let p = pal();
    let mut changed = false;
    let mut st: DpState = ui.data(|d| d.get_temp(pid)).unwrap_or_default();
    let month = st
        .month
        .unwrap_or_else(|| first_of_month(v.start.unwrap_or_else(today)));
    let mut month = month;
    ui.set_width(268.0);
    ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);

    // Campos de fecha (y hora).
    let has_end = st
        .range
        .unwrap_or_else(|| v.end.is_some_and(|e| Some(e) != v.start));
    ui.horizontal(|ui| {
        let w = if has_end { 70.0 } else { 150.0 };
        changed |= date_field(ui, pid.with("fs"), &mut v.start, *fmt, w);
        if o.time && v.has_time() {
            changed |= time_field(ui, pid.with("ts"), &mut v.start_time);
        }
    });
    if has_end {
        ui.horizontal(|ui| {
            let mut e = v.end;
            if date_field(ui, pid.with("fe"), &mut e, *fmt, 70.0) {
                v.end = e;
                changed = true;
            }
            if o.time && v.has_time() {
                changed |= time_field(ui, pid.with("te"), &mut v.end_time);
            }
        });
    } else if o.time && v.has_time() {
        // Sin fecha de fin: solo la hora a la que termina el mismo día.
        ui.horizontal(|ui| {
            ui.add_space(4.0);
            ui.label(
                RichText::new(tr("db_pickers.ends_at"))
                    .size(12.5)
                    .color(p.faint),
            );
            if time_field(ui, pid.with("te"), &mut v.end_time) {
                v.end = v.end.or(v.start);
                changed = true;
            }
        });
    }
    ui.add_space(4.0);

    // Mes con ‹ Hoy ›.
    ui.horizontal(|ui| {
        ui.add_space(4.0);
        ui.label(
            RichText::new(format!("{} {}", month_name(month.month0()), month.year()))
                .size(14.0)
                .family(theme::semibold()),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if icons::button(ui, icons::chevron_right(), 14.0, p.muted).clicked() {
                month = add_months(month, 1);
            }
            if ui
                .add(
                    egui::Button::new(
                        RichText::new(tr("db_pickers.today_btn"))
                            .size(12.5)
                            .color(p.text),
                    )
                    .frame(false),
                )
                .clicked()
            {
                month = first_of_month(today());
                v.start = Some(today());
                if has_end {
                    v.end = Some(today());
                }
                changed = true;
            }
            if icons::button(ui, icons::chevron_left(), 14.0, p.muted).clicked() {
                month = add_months(month, -1);
            }
        });
    });

    // Rejilla de días.
    let monday = week_starts_monday();
    let lead = if monday {
        month.weekday().num_days_from_monday()
    } else {
        month.weekday().num_days_from_sunday()
    };
    let first = month - Duration::days(lead as i64);
    let cell = Vec2::new(36.0, 30.0);
    ui.spacing_mut().item_spacing = Vec2::ZERO;
    ui.horizontal(|ui| {
        for i in 0..7usize {
            let wd = if monday { i } else { (i + 6) % 7 };
            let (r, _) = ui.allocate_exact_size(Vec2::new(cell.x, 22.0), Sense::hover());
            ui.painter().text(
                r.center(),
                Align2::CENTER_CENTER,
                weekday_initial(wd),
                FontId::proportional(11.5),
                p.faint,
            );
        }
    });
    let range = v.start.map(|s| (s, v.end.filter(|e| *e >= s).unwrap_or(s)));
    for w in 0..6 {
        ui.horizontal(|ui| {
            for i in 0..7 {
                let day = first + Duration::days(w * 7 + i);
                let (r, resp) = ui.allocate_exact_size(cell, Sense::click());
                let inside = range.is_some_and(|(a, b)| day >= a && day <= b);
                let edge = range.is_some_and(|(a, b)| day == a || day == b);
                let this_month = day.month() == month.month();
                if inside && !edge {
                    ui.painter()
                        .rect_filled(r, 0.0, p.accent.gamma_multiply(0.18));
                }
                let c = Rect::from_center_size(r.center(), Vec2::new(30.0, 26.0));
                if edge {
                    ui.painter().rect_filled(c, 6.0, p.accent);
                } else if resp.hovered() {
                    ui.painter().rect_filled(c, 6.0, p.selected);
                }
                let is_today = day == today();
                let color = if edge {
                    Color32::WHITE
                } else if is_today {
                    p.accent
                } else if this_month {
                    p.text
                } else {
                    p.faint.gamma_multiply(0.7)
                };
                ui.painter().text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    day.day().to_string(),
                    FontId::new(
                        13.0,
                        if is_today || edge {
                            theme::semibold()
                        } else {
                            egui::FontFamily::Proportional
                        },
                    ),
                    color,
                );
                if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    if has_end {
                        if st.picking_end && v.start.is_some_and(|s| day >= s) {
                            v.end = Some(day);
                            st.picking_end = false;
                        } else if st.picking_end {
                            v.end = v.start;
                            v.start = Some(day);
                            st.picking_end = false;
                        } else {
                            v.start = Some(day);
                            v.end = Some(day);
                            st.picking_end = true;
                        }
                    } else {
                        v.start = Some(day);
                        if v.end.is_some() {
                            v.end = Some(day);
                        }
                    }
                    if !this_month {
                        month = first_of_month(day);
                    }
                    changed = true;
                }
            }
        });
    }
    ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
    st.month = Some(month);

    if o.end || o.time || o.format || o.remind || o.clear {
        ui.add(egui::Separator::default().spacing(6.0));
    }
    if o.end {
        let mut on = has_end;
        if toggle_row(ui, tr("db_pickers.end_date"), &mut on) {
            st.range = Some(on);
            if on {
                let s = v.start.unwrap_or_else(today);
                v.start = Some(s);
                v.end = Some(s);
                st.picking_end = true;
            } else {
                v.end = if v.end_time.is_some() { v.start } else { None };
                st.picking_end = false;
            }
            changed = true;
        }
    }
    if o.format {
        fold_row(
            ui,
            tr("db_pickers.date_format"),
            format_name(*fmt),
            &mut st.fmt_open,
        );
        if st.fmt_open {
            for k in 0..FORMATS.len() as u8 {
                let label = format_name(k);
                let on = *fmt == k;
                if plain_row(
                    ui,
                    if on { Some(icons::check()) } else { None },
                    label,
                    p.text,
                ) {
                    *fmt = k;
                    st.fmt_open = false;
                    changed = true;
                }
            }
        }
    }
    if o.time {
        let mut on = v.has_time();
        if toggle_row(ui, tr("db_pickers.include_time"), &mut on) {
            if on {
                let now = chrono::Local::now().time();
                let h: u32 = now.format("%H").to_string().parse().unwrap_or(9);
                v.start = v.start.or(Some(today()));
                v.start_time = NaiveTime::from_hms_opt(h.min(22), 0, 0);
                v.end = v.end.or(v.start);
                v.end_time = NaiveTime::from_hms_opt(h.min(22) + 1, 0, 0);
            } else {
                v.start_time = None;
                v.end_time = None;
                if !has_end {
                    v.end = None;
                }
            }
            changed = true;
        }
    }
    if o.remind {
        fold_row(
            ui,
            tr("db_pickers.remind"),
            &reminder_name(v.remind),
            &mut st.rem_open,
        );
        if st.rem_open {
            let opts: Vec<Option<u32>> = std::iter::once(None)
                .chain(pulsar_core::dateval::REMINDERS.iter().map(|m| Some(*m)))
                .collect();
            for r in opts {
                let on = v.remind == r;
                if plain_row(
                    ui,
                    if on { Some(icons::check()) } else { None },
                    &reminder_name(r),
                    p.text,
                ) {
                    v.remind = r;
                    st.rem_open = false;
                    changed = true;
                }
            }
        }
    }
    if o.clear {
        ui.add(egui::Separator::default().spacing(6.0));
        if plain_row(ui, Some(icons::x()), tr("db_pickers.clear"), p.text) {
            *v = DateVal::default();
            st.picking_end = false;
            changed = true;
            ui.memory_mut(|m| m.close_popup());
        }
    }
    ui.data_mut(|d| d.insert_temp(pid, st));
    changed
}

/// Celda de fecha: texto con la fecha y, al pulsarla, el selector. Devuelve true si cambió.
pub fn date_cell(ui: &mut Ui, pid: egui::Id, text: &mut String, fmt: &mut u8) -> bool {
    let p = pal();
    let mut v = DateVal::parse(text);
    let (rect, resp) = ui.allocate_exact_size(
        Vec2::new(ui.available_width().max(60.0), 28.0),
        Sense::click(),
    );
    let shown = fmt_val(&v, *fmt);
    ui.painter().with_clip_rect(rect).text(
        egui::pos2(rect.left() + 2.0, rect.center().y),
        Align2::LEFT_CENTER,
        &shown,
        FontId::proportional(13.5),
        p.text,
    );
    if v.remind.is_some() && !shown.is_empty() {
        icons::paint(
            ui,
            icons::bell(),
            Rect::from_center_size(
                egui::pos2(rect.right() - 10.0, rect.center().y),
                Vec2::splat(11.0),
            ),
            p.faint,
        );
    }
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if resp.clicked() {
        ui.data_mut(|d| d.remove::<DpState>(pid));
        ui.memory_mut(|m| m.toggle_popup(pid));
    }
    let mut changed = false;
    egui::popup_below_widget(
        ui,
        pid,
        &resp,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            changed = date_body(ui, pid.with("body"), &mut v, fmt, DpOpts::FULL);
        },
    );
    if changed {
        *text = v.to_text();
    }
    changed
}

/// Botón que abre un selector de fecha simple (sin fin, hora ni recordatorio).
pub fn date_button(ui: &mut Ui, pid: egui::Id, date: &mut Option<NaiveDate>) -> bool {
    let p = pal();
    let label = date
        .map(full)
        .unwrap_or_else(|| tr("db_pickers.pick_date").to_string());
    let resp = ui.add(
        egui::Button::image_and_text(
            icons::img(icons::calendar(), 13.0, p.muted),
            RichText::new(label).size(13.0).color(p.text),
        )
        .fill(p.bg)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(6),
    );
    if resp.clicked() {
        ui.data_mut(|d| d.remove::<DpState>(pid));
        ui.memory_mut(|m| m.toggle_popup(pid));
    }
    let mut changed = false;
    egui::popup_below_widget(
        ui,
        pid,
        &resp,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            let mut v = DateVal {
                start: *date,
                ..Default::default()
            };
            let mut fmt = 0u8;
            if date_body(ui, pid.with("body"), &mut v, &mut fmt, DpOpts::PLAIN) {
                *date = v.start;
                changed = true;
                ui.memory_mut(|m| m.close_popup());
            }
        },
    );
    changed
}

// ───────────────────────── selección y multiselección ─────────────────────────

/// Lo que cambia el selector de opciones (aparte de la celda en sí).
#[derive(Default)]
pub struct SelOut {
    pub changed: bool,
    pub ops: Vec<crate::database::ColOp>,
}

fn pill(ui: &mut Ui, person: bool, name: &str, color: u8) {
    if person {
        crate::db_props::person_pill(ui, name, color);
    } else {
        theme::pill(ui, name, color);
    }
}

/// Selector de opciones de una celda (selección, estado, multiselección y personas).
pub fn select_popup(
    ui: &mut Ui,
    pid: egui::Id,
    col: &mut Column,
    row: &mut Row,
    values: &[String],
    out: &mut SelOut,
) {
    let p = pal();
    let multi = col.kind.is_multi();
    let person = col.kind == ColumnKind::Person;
    ui.set_width(268.0);
    ui.spacing_mut().item_spacing = Vec2::new(4.0, 2.0);
    let qkey = pid.with("q");
    let mut q: String = ui.data(|d| d.get_temp(qkey)).unwrap_or_default();

    // Valores ya elegidos + buscador.
    let hint = if person {
        tr("db_pickers.search_person")
    } else {
        tr("db_pickers.search_option")
    };
    let r = field(ui, pid.with("sf"), |ui| {
        ui.horizontal_wrapped(|ui| {
            for v in values {
                pill(ui, person, v, col.option_color(v));
            }
            let r = ui.add(
                egui::TextEdit::singleline(&mut q)
                    .id(pid.with("sf"))
                    .frame(false)
                    .hint_text(hint)
                    .desired_width(ui.available_width().max(90.0)),
            );
            if !r.has_focus() && q.is_empty() && !ui.memory(|m| m.focused().is_some()) {
                r.request_focus();
            }
            r
        })
        .inner
    });
    ui.add_space(4.0);
    ui.label(
        RichText::new(if person {
            tr("db_pickers.pick_people")
        } else {
            tr("db_pickers.pick_or_create")
        })
        .size(11.5)
        .color(p.faint),
    );

    let needle = q.trim().to_lowercase();
    let exact = col.options.iter().any(|o| o.name.to_lowercase() == needle);
    let mut select: Option<String> = None;
    let mut create: Option<String> = None;
    let editing_key = pid.with("editing");
    let drag_key = pid.with("drag");
    let mut editing: Option<usize> = ui.data(|d| d.get_temp(editing_key)).unwrap_or(None);
    let mut drag: Option<usize> = ui.data(|d| d.get_temp(drag_key)).unwrap_or(None);
    let mut rects: Vec<(usize, Rect)> = vec![];
    let mut delete: Option<usize> = None;
    let mut started: Option<usize> = None;

    egui::ScrollArea::vertical()
        .max_height(300.0)
        .show(ui, |ui| {
            for i in 0..col.options.len() {
                let name = col.options[i].name.clone();
                if !needle.is_empty() && !name.to_lowercase().contains(&needle) {
                    continue;
                }
                let on = values.contains(&name);
                let (rect, resp) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::click());
                rects.push((i, rect));
                let hov = resp.hovered() || editing == Some(i);
                if hov {
                    ui.painter().rect_filled(rect, 6.0, p.selected);
                }
                // Asa para reordenar.
                let grip = Rect::from_min_size(rect.left_top(), Vec2::new(22.0, 30.0));
                let gr = ui.interact(grip, pid.with(("grip", i)), Sense::drag());
                if gr.drag_started() {
                    started = Some(i);
                }
                if gr.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::Grab);
                }
                icons::paint(
                    ui,
                    icons::grip(),
                    Rect::from_center_size(grip.center(), Vec2::splat(13.0)),
                    if hov {
                        p.muted
                    } else {
                        p.faint.gamma_multiply(0.6)
                    },
                );
                // Píldora.
                let mut sub = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(Rect::from_min_max(
                            egui::pos2(rect.left() + 24.0, rect.top()),
                            rect.right_bottom(),
                        ))
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                pill(&mut sub, person, &name, col.options[i].color);
                if on {
                    icons::paint(
                        ui,
                        icons::check(),
                        Rect::from_center_size(
                            egui::pos2(rect.right() - 36.0, rect.center().y),
                            Vec2::splat(13.0),
                        ),
                        p.muted,
                    );
                }
                // «…» al pasar el ratón.
                let more = Rect::from_center_size(
                    egui::pos2(rect.right() - 14.0, rect.center().y),
                    Vec2::splat(24.0),
                );
                let mr = ui.interact(more, pid.with(("more", i)), Sense::click());
                if hov {
                    icons::paint(
                        ui,
                        icons::more(),
                        Rect::from_center_size(more.center(), Vec2::splat(14.0)),
                        if mr.hovered() { p.text } else { p.muted },
                    );
                }
                if mr.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    editing = if editing == Some(i) { None } else { Some(i) };
                } else if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() && !gr.dragged()
                {
                    select = Some(name.clone());
                }
                // Edición en línea: nombre, color y borrar.
                if editing == Some(i) {
                    egui::Frame::new()
                        .fill(p.bg)
                        .stroke(Stroke::new(1.0, p.border))
                        .corner_radius(8)
                        .inner_margin(egui::Margin::same(8))
                        .show(ui, |ui| {
                            let old = col.options[i].name.clone();
                            let mut nm = old.clone();
                            let te = ui.add(
                                egui::TextEdit::singleline(&mut nm).desired_width(f32::INFINITY),
                            );
                            if nm != old {
                                col.options[i].name = nm.clone();
                                out.ops
                                    .push(crate::database::ColOp::RenameOption(col.id, old, nm));
                                out.changed = true;
                            }
                            let _ = te;
                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                for c in 0..theme::TAG_COUNT {
                                    let (bg, _) = theme::tag_colors(c);
                                    let (r, resp) =
                                        ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                                    ui.painter().rect_filled(r, 5.0, bg);
                                    if col.options[i].color == c {
                                        ui.painter().rect_stroke(
                                            r.expand(2.0),
                                            6.0,
                                            Stroke::new(1.5, p.accent),
                                            egui::StrokeKind::Outside,
                                        );
                                    }
                                    if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                        col.options[i].color = c;
                                        out.changed = true;
                                    }
                                }
                            });
                            ui.add_space(4.0);
                            if plain_row(
                                ui,
                                Some(icons::trash()),
                                tr("db_pickers.delete_option"),
                                p.danger,
                            ) {
                                delete = Some(i);
                            }
                        });
                    ui.add_space(2.0);
                }
            }
            if col.options.is_empty() && needle.is_empty() {
                ui.label(RichText::new(tr("db_props.no_options_yet")).color(p.muted));
            }
            // Crear una opción nueva con lo escrito.
            if !needle.is_empty() && !exact {
                let (rect, resp) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(rect, 6.0, p.selected);
                }
                ui.painter().text(
                    egui::pos2(rect.left() + 8.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    tr("db_pickers.create"),
                    FontId::proportional(13.0),
                    p.muted,
                );
                let mut sub = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(Rect::from_min_max(
                            egui::pos2(rect.left() + 56.0, rect.top()),
                            rect.right_bottom(),
                        ))
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                pill(
                    &mut sub,
                    person,
                    q.trim(),
                    col.options.len() as u8 % theme::TAG_COUNT,
                );
                if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    create = Some(q.trim().to_string());
                }
            }
        });

    // Reordenar arrastrando el asa.
    if let Some(s) = started {
        drag = Some(s);
    }
    if let Some(from) = drag {
        if let Some(pp) = ui.ctx().pointer_interact_pos() {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            let target = rects
                .iter()
                .find(|(_, r)| pp.y < r.center().y)
                .map(|(i, r)| (*i, r.top()))
                .or_else(|| rects.last().map(|(i, r)| (*i + 1, r.bottom())));
            if let Some((to, y)) = target {
                if let Some((_, r0)) = rects.first() {
                    ui.painter()
                        .hline(r0.x_range(), y, Stroke::new(2.0, p.accent));
                }
                if ui.input(|i| i.pointer.any_released()) {
                    let o = col.options.remove(from);
                    let to = if from < to { to - 1 } else { to }.min(col.options.len());
                    col.options.insert(to, o);
                    out.changed = true;
                    drag = None;
                }
            }
        }
        if ui.input(|i| i.pointer.any_released()) {
            drag = None;
        }
    }
    if let Some(i) = delete {
        let name = col.options[i].name.clone();
        out.ops
            .push(crate::database::ColOp::DeleteOption(col.id, name));
        editing = None;
        out.changed = true;
    }

    // Intro: elige la primera coincidencia o crea la opción.
    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    if enter && !needle.is_empty() {
        if exact {
            select = col
                .options
                .iter()
                .find(|o| o.name.to_lowercase() == needle)
                .map(|o| o.name.clone());
        } else if let Some(o) = col
            .options
            .iter()
            .find(|o| o.name.to_lowercase().contains(&needle))
        {
            select = Some(o.name.clone());
        } else {
            create = Some(q.trim().to_string());
        }
    }
    if let Some(name) = create {
        col.options.push(SelectOption {
            name: name.clone(),
            color: col.options.len() as u8 % theme::TAG_COUNT,
        });
        select = Some(name);
        out.changed = true;
    }
    if let Some(name) = select {
        let on = values.contains(&name);
        if multi {
            let tags = row.tags_mut(col.id);
            if on {
                tags.retain(|t| *t != name);
            } else {
                tags.push(name);
            }
        } else {
            let s = row.text_mut(col.id);
            *s = if on { String::new() } else { name };
            ui.memory_mut(|m| m.close_popup());
        }
        q.clear();
        out.changed = true;
    }
    ui.data_mut(|d| {
        d.insert_temp(qkey, q);
        d.insert_temp(editing_key, editing);
        d.insert_temp(drag_key, drag);
    });
}

// ───────────────────────── relación ─────────────────────────

/// Resultado del selector de relación.
#[derive(Default)]
pub struct RelOut {
    pub changed: bool,
    /// Título de una página nueva que hay que crear en la base relacionada.
    pub create: Option<String>,
}

/// Selector «Vincular o crear una página…», como el de Notion: buscador con la base a la
/// derecha, las páginas ya vinculadas arriba y el resto debajo (con «+» al pasar el ratón).
#[allow(clippy::too_many_arguments)]
pub fn relation_popup(
    ui: &mut Ui,
    pid: egui::Id,
    col: &Column,
    row: &mut Row,
    pages: &[(Id, String)],
    comp: Option<&Computed>,
    target: Id,
    db_icon: &str,
    db_name: &str,
    out: &mut RelOut,
) {
    let p = pal();
    ui.set_width(340.0);
    ui.spacing_mut().item_spacing = Vec2::new(4.0, 2.0);
    let qkey = pid.with("q");
    let mut q: String = ui.data(|d| d.get_temp(qkey)).unwrap_or_default();
    let linked = row.related(col.id);

    // El texto de la derecha («En 🗄 Base») se mide para que el buscador no lo pise.
    let right_w = {
        let f = FontId::new(12.5, theme::semibold());
        let w =
            |t: &str, f: FontId| ui.fonts(|x| x.layout_no_wrap(t.to_string(), f, p.text).size().x);
        w(db_name, f) + w(tr("db_pickers.in"), FontId::proportional(12.0)) + 14.0 + 28.0
    };
    let r = ui
        .horizontal(|ui| {
            ui.add_space(4.0);
            let r = ui.add(
                egui::TextEdit::singleline(&mut q)
                    .id(pid.with("rf"))
                    .frame(false)
                    .hint_text(tr("db_pickers.link_or_create"))
                    .desired_width((ui.available_width() - right_w).max(60.0)),
            );
            if !r.has_focus() && q.is_empty() && !ui.memory(|m| m.focused().is_some()) {
                r.request_focus();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(db_name)
                        .size(12.5)
                        .family(theme::semibold())
                        .color(p.text),
                );
                crate::emoji::icon(ui, db_icon, 13.0, Sense::hover());
                ui.label(RichText::new(tr("db_pickers.in")).size(12.0).color(p.faint));
            });
            r
        })
        .inner;
    ui.add(egui::Separator::default().spacing(6.0));

    let needle = q.trim().to_lowercase();
    let mut toggle: Option<Id> = None;
    let mut first_match: Option<Id> = None;
    let matches = |t: &str| needle.is_empty() || t.to_lowercase().contains(&needle);
    type Page<'a> = &'a (Id, String);
    let (sel, rest): (Vec<Page>, Vec<Page>) = pages
        .iter()
        .filter(|x| matches(&x.1))
        .partition(|x| linked.contains(&x.0));
    let head = |ui: &mut Ui, t: &str| {
        ui.add_space(2.0);
        ui.label(RichText::new(t).size(11.5).color(p.faint));
    };
    egui::ScrollArea::vertical()
        .max_height(300.0)
        .show(ui, |ui| {
            let mut list = |ui: &mut Ui, items: &[&(Id, String)], on: bool| {
                for (id, title) in items.iter().map(|x| (&x.0, &x.1)) {
                    first_match.get_or_insert(*id);
                    let (rect, resp) = ui
                        .allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::click());
                    let hot = resp.hovered() || (first_match == Some(*id) && !needle.is_empty());
                    if hot {
                        ui.painter().rect_filled(rect, 6.0, p.selected);
                    }
                    let ic = comp.map(|c| c.rel_icon(target, *id)).unwrap_or("");
                    if ic.is_empty() {
                        icons::paint(
                            ui,
                            icons::file_text(),
                            Rect::from_center_size(
                                egui::pos2(rect.left() + 15.0, rect.center().y),
                                Vec2::splat(15.0),
                            ),
                            p.muted,
                        );
                    } else {
                        crate::emoji::paint_icon(
                            ui,
                            Rect::from_center_size(
                                egui::pos2(rect.left() + 15.0, rect.center().y),
                                Vec2::splat(16.0),
                            ),
                            ic,
                            15.0,
                        );
                    }
                    ui.painter()
                        .with_clip_rect(rect.shrink2(Vec2::new(0.0, 0.0)))
                        .text(
                            egui::pos2(rect.left() + 32.0, rect.center().y),
                            Align2::LEFT_CENTER,
                            title,
                            FontId::new(13.5, theme::medium()),
                            p.text,
                        );
                    if on {
                        icons::paint(
                            ui,
                            icons::check(),
                            Rect::from_center_size(
                                egui::pos2(rect.right() - 14.0, rect.center().y),
                                Vec2::splat(14.0),
                            ),
                            p.accent,
                        );
                    } else if hot {
                        let b = Rect::from_center_size(
                            egui::pos2(rect.right() - 18.0, rect.center().y),
                            Vec2::splat(22.0),
                        );
                        ui.painter().rect_filled(b, 5.0, p.card);
                        ui.painter().rect_stroke(
                            b,
                            5.0,
                            Stroke::new(1.0, p.border),
                            egui::StrokeKind::Inside,
                        );
                        icons::paint(
                            ui,
                            icons::plus(),
                            Rect::from_center_size(b.center(), Vec2::splat(13.0)),
                            p.muted,
                        );
                    }
                    if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        toggle = Some(*id);
                    }
                }
            };
            if !sel.is_empty() {
                let t = if sel.len() == 1 {
                    tr("db_pickers.one_selected").to_string()
                } else {
                    tr_args("db_pickers.n_selected", &[("n", sel.len().to_string())])
                };
                head(ui, &t);
                list(ui, &sel, true);
                ui.add_space(4.0);
            }
            if !rest.is_empty() {
                head(
                    ui,
                    if sel.is_empty() {
                        tr("db_pickers.select_page")
                    } else {
                        tr("db_pickers.select_more")
                    },
                );
                list(ui, &rest, false);
            }
            if pages.is_empty() {
                ui.label(RichText::new(tr("db_props.that_database_has_no_rows")).color(p.muted));
            }
            // «+ Crear» con lo escrito.
            if !needle.is_empty() && !pages.iter().any(|x| x.1.to_lowercase() == needle) {
                let label = tr_args("db_pickers.create_page", &[("t", q.trim().to_string())]);
                if plain_row(ui, Some(icons::plus()), &label, p.text) {
                    out.create = Some(q.trim().to_string());
                }
            }
        });
    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    if enter && !needle.is_empty() {
        match first_match {
            Some(id) => toggle = Some(id),
            None => out.create = Some(q.trim().to_string()),
        }
    }
    if let Some(id) = toggle {
        let tags = row.tags_mut(col.id);
        let key = id.to_string();
        if tags.contains(&key) {
            tags.retain(|t| *t != key);
        } else {
            // Con límite, la nueva página sustituye a las anteriores.
            if col.rel_limit > 0 {
                let keep = (col.rel_limit as usize).saturating_sub(1);
                let drop = tags.len().saturating_sub(keep);
                tags.drain(..drop);
            }
            tags.push(key);
        }
        out.changed = true;
    }
    if out.create.is_some() {
        q.clear();
    }
    ui.data_mut(|d| d.insert_temp(qkey, q));
}
