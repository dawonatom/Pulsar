//! Calendario mensual: la rejilla compartida por la vista Calendario de las bases de
//! datos y por el calendario global de la barra lateral.

use crate::i18n::tr;
use crate::icons;
use crate::theme::{self, pal};
use chrono::{Datelike, Duration, Local, NaiveDate};
use eframe::egui::{self, Align2, CursorIcon, FontId, Rect, RichText, Sense, Stroke, Ui, Vec2};
use pulsar_core::*;
use std::collections::BTreeMap;

/// Nombre del mes (0 = enero) y su abreviatura, en el idioma activo.
pub fn month_name(i: u32) -> &'static str {
    const K: [&str; 12] = [
        "cal.month.0",
        "cal.month.1",
        "cal.month.2",
        "cal.month.3",
        "cal.month.4",
        "cal.month.5",
        "cal.month.6",
        "cal.month.7",
        "cal.month.8",
        "cal.month.9",
        "cal.month.10",
        "cal.month.11",
    ];
    tr(K[i as usize % 12])
}

pub fn month_short(i: u32) -> &'static str {
    const K: [&str; 12] = [
        "cal.mon.0",
        "cal.mon.1",
        "cal.mon.2",
        "cal.mon.3",
        "cal.mon.4",
        "cal.mon.5",
        "cal.mon.6",
        "cal.mon.7",
        "cal.mon.8",
        "cal.mon.9",
        "cal.mon.10",
        "cal.mon.11",
    ];
    tr(K[i as usize % 12])
}

/// Día de la semana (0 = lunes), abreviado, y su inicial.
pub fn weekday(i: usize) -> &'static str {
    const K: [&str; 7] = [
        "cal.wd.0", "cal.wd.1", "cal.wd.2", "cal.wd.3", "cal.wd.4", "cal.wd.5", "cal.wd.6",
    ];
    tr(K[i % 7])
}

pub fn weekday_initial(i: usize) -> &'static str {
    const K: [&str; 7] = [
        "cal.wi.0", "cal.wi.1", "cal.wi.2", "cal.wi.3", "cal.wi.4", "cal.wi.5", "cal.wi.6",
    ];
    tr(K[i % 7])
}

/// Un elemento en el calendario: fila `row` de la base `db`.
#[derive(Clone)]
pub struct CalEvent {
    pub db: Id,
    pub row: Id,
    pub title: String,
    pub color: u8,
    pub date: NaiveDate,
    /// Hora de inicio si la fecha la lleva ("2026-03-10 14:30").
    pub start: Option<chrono::NaiveTime>,
    /// Color propio (eventos de Google Calendar); si no, el de `color`.
    pub rgb: Option<[u8; 3]>,
    /// Días desde el inicio del evento (los eventos de varios días se reparten en un
    /// elemento por día); al arrastrar se resta para mover el inicio.
    pub off: i64,
}

/// Elementos de calendario de una fecha (un elemento por día que ocupa, hasta 62).
pub fn events_of(db: Id, row: Id, title: &str, color: u8, v: &DateVal) -> Vec<CalEvent> {
    let (Some(s), Some(last)) = (v.start, v.last_day()) else {
        return vec![];
    };
    let n = (last - s).num_days().clamp(0, 61);
    (0..=n)
        .map(|k| CalEvent {
            db,
            row,
            title: title.to_string(),
            color,
            date: s + Duration::days(k),
            start: if k == 0 { v.start_time } else { None },
            rgb: None,
            off: k,
        })
        .collect()
}

impl CalEvent {
    pub fn solid(&self) -> egui::Color32 {
        match self.rgb {
            Some([r, g, b]) => egui::Color32::from_rgb(r, g, b),
            None => theme::tag_solid(self.color),
        }
    }
    /// Fondo suave y color de texto para las píldoras del mes.
    pub fn tints(&self) -> (egui::Color32, egui::Color32) {
        match self.rgb {
            Some([r, g, b]) => (
                egui::Color32::from_rgba_unmultiplied(r, g, b, 70),
                pal().text,
            ),
            None => theme::tag_colors(self.color),
        }
    }
    pub fn is_google(&self) -> bool {
        self.db == crate::gcal::GOOGLE_DB
    }
}

pub enum CalOut {
    Open(Id, Id),
    Add(NaiveDate),
    Move(Id, Id, NaiveDate),
}

#[derive(Clone, Copy)]
struct CalDrag(Id, Id, i64);

pub fn today() -> NaiveDate {
    Local::now().date_naive()
}

pub fn first_of_month(d: NaiveDate) -> NaiveDate {
    d.with_day(1).unwrap_or(d)
}

pub fn add_months(d: NaiveDate, n: i32) -> NaiveDate {
    let m = d.year() * 12 + d.month0() as i32 + n;
    NaiveDate::from_ymd_opt(m.div_euclid(12), m.rem_euclid(12) as u32 + 1, 1).unwrap_or(d)
}

pub fn parse_date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s.get(..10)?, "%Y-%m-%d").ok()
}

/// Cabecera "diciembre de 2026" con ‹ Hoy ›. Devuelve true si cambió el mes.
pub fn month_nav(ui: &mut Ui, month: &mut NaiveDate, size: f32) -> bool {
    let p = pal();
    let mut changed = false;
    ui.label(
        RichText::new(crate::i18n::tr_args(
            "calendar.txt",
            &[
                ("n0", (month_name(month.month0())).to_string()),
                ("n1", (month.year()).to_string()),
            ],
        ))
        .size(size)
        .family(theme::semibold()),
    );
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if icons::button(ui, icons::chevron_right(), 15.0, p.muted)
            .on_hover_text(tr("calendar.next_month"))
            .clicked()
        {
            *month = add_months(*month, 1);
            changed = true;
        }
        if ui
            .add(
                egui::Button::new(RichText::new(tr("calendar.today")).size(12.5).color(p.text))
                    .fill(p.bg)
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(5),
            )
            .clicked()
        {
            *month = first_of_month(today());
            changed = true;
        }
        if icons::button(ui, icons::chevron_left(), 15.0, p.muted)
            .on_hover_text(tr("calendar.previous_month"))
            .clicked()
        {
            *month = add_months(*month, -1);
            changed = true;
        }
    });
    changed
}

/// Rejilla mensual de 6 semanas que empieza en lunes. Se pueden arrastrar los eventos
/// a otro día y crear uno nuevo con el "+" que aparece al pasar por un día.
pub fn month_grid(
    ui: &mut Ui,
    salt: impl std::hash::Hash,
    month: NaiveDate,
    events: &[CalEvent],
    cell_h: f32,
) -> Option<CalOut> {
    let p = pal();
    let mut out = None;
    let ctx = ui.ctx().clone();
    let start = first_of_month(month)
        - Duration::days(first_of_month(month).weekday().num_days_from_monday() as i64);
    let w = ui.available_width();
    let cw = w / 7.0;
    let salt = egui::Id::new(salt);

    // Días de la semana.
    let (hr, _) = ui.allocate_exact_size(Vec2::new(w, 26.0), Sense::hover());
    for k in 0..7usize {
        let d = &weekday(k);
        ui.painter().text(
            egui::pos2(hr.left() + cw * k as f32 + cw - 8.0, hr.center().y),
            Align2::RIGHT_CENTER,
            *d,
            FontId::proportional(12.0),
            p.muted,
        );
    }
    let (grid, _) = ui.allocate_exact_size(Vec2::new(w, cell_h * 6.0), Sense::hover());
    let painter = ui.painter_at(grid.expand(1.0));
    let line = Stroke::new(1.0, p.border);
    painter.rect_stroke(grid, 0.0, line, egui::StrokeKind::Inside);

    let mut by_day: BTreeMap<NaiveDate, Vec<&CalEvent>> = BTreeMap::new();
    for e in events {
        by_day.entry(e.date).or_default().push(e);
    }
    let dragging = egui::DragAndDrop::payload::<CalDrag>(&ctx);
    let pointer = ctx.pointer_interact_pos();
    let now = today();
    let mut drop_day = None;
    let chip_h = 22.0;
    let max_chips = (((cell_h - 32.0) / (chip_h + 3.0)).floor() as usize).max(1);

    for wk in 0..6 {
        for dw in 0..7 {
            let day = start + Duration::days(wk * 7 + dw);
            let r = Rect::from_min_size(
                grid.min + Vec2::new(cw * dw as f32, cell_h * wk as f32),
                Vec2::new(cw, cell_h),
            );
            let in_month = day.month() == month.month();
            if !in_month || dw >= 5 {
                painter.rect_filled(
                    r.shrink(0.5),
                    0.0,
                    p.sidebar.gamma_multiply(if in_month { 0.5 } else { 0.9 }),
                );
            }
            painter.vline(r.right(), r.y_range(), line);
            painter.hline(r.x_range(), r.bottom(), line);
            let id = salt.with(("day", day));
            let resp = ui.interact(r, id, Sense::click());
            let hovered = pointer.is_some_and(|pp| r.contains(pp));
            if dragging.is_some() && hovered {
                painter.rect_stroke(
                    r.shrink(1.5),
                    4.0,
                    Stroke::new(2.0, p.accent),
                    egui::StrokeKind::Inside,
                );
                drop_day = Some(day);
            }
            // Número del día (hoy en un círculo rojo, como Notion).
            let num_pos = egui::pos2(r.right() - 10.0, r.top() + 14.0);
            let label = if day.day() == 1 {
                format!("{} {}", day.day(), month_short(day.month0()))
            } else {
                day.day().to_string()
            };
            if day == now {
                painter.circle_filled(
                    egui::pos2(num_pos.x - 4.0, num_pos.y),
                    11.0,
                    theme::tag_solid(8),
                );
                painter.text(
                    egui::pos2(num_pos.x - 4.0, num_pos.y),
                    Align2::CENTER_CENTER,
                    label,
                    FontId::new(12.0, theme::semibold()),
                    egui::Color32::WHITE,
                );
            } else {
                painter.text(
                    num_pos,
                    Align2::RIGHT_CENTER,
                    label,
                    FontId::proportional(12.0),
                    if in_month { p.muted } else { p.faint },
                );
            }
            // "+" para crear un evento ese día.
            if hovered && dragging.is_none() {
                let br = Rect::from_center_size(
                    egui::pos2(r.left() + 14.0, r.top() + 14.0),
                    Vec2::splat(20.0),
                );
                let b = ui
                    .interact(br, id.with("add"), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text(tr("calendar.new_on_this_day"));
                painter.rect_filled(br, 4.0, if b.hovered() { p.selected } else { p.hover });
                icons::paint(ui, icons::plus(), br.shrink(4.0), p.muted);
                if b.clicked() {
                    out = Some(CalOut::Add(day));
                }
            }
            let list = by_day.get(&day).cloned().unwrap_or_default();
            let mut y = r.top() + 28.0;
            let shown = if list.len() > max_chips {
                max_chips.saturating_sub(1)
            } else {
                list.len()
            };
            for (k, e) in list.iter().enumerate() {
                if k >= shown {
                    painter.text(
                        egui::pos2(r.left() + 8.0, y + 8.0),
                        Align2::LEFT_CENTER,
                        crate::i18n::tr_args(
                            "calendar.more",
                            &[("n0", (list.len() - k).to_string())],
                        ),
                        FontId::proportional(11.5),
                        p.muted,
                    );
                    break;
                }
                let cr =
                    Rect::from_min_size(egui::pos2(r.left() + 4.0, y), Vec2::new(cw - 8.0, chip_h));
                let ch = ui
                    .interact(
                        cr,
                        salt.with(("ev", e.db, e.row, day)),
                        Sense::click_and_drag(),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text(&e.title);
                let (bg, fg) = e.tints();
                painter.rect_filled(
                    cr,
                    4.0,
                    if ch.hovered() {
                        bg.gamma_multiply(0.8)
                    } else {
                        bg
                    },
                );
                painter.rect_filled(
                    Rect::from_min_size(cr.min, Vec2::new(3.0, chip_h)),
                    egui::CornerRadius {
                        nw: 4,
                        sw: 4,
                        ne: 0,
                        se: 0,
                    },
                    e.solid(),
                );
                let galley = ui.painter().layout(
                    e.title.clone(),
                    FontId::new(12.0, theme::medium()),
                    fg,
                    cr.width() - 12.0,
                );
                let galley = if galley.rows.len() > 1 {
                    let mut job = egui::text::LayoutJob::simple_singleline(
                        e.title.clone(),
                        FontId::new(12.0, theme::medium()),
                        fg,
                    );
                    job.wrap = egui::text::TextWrapping::truncate_at_width(cr.width() - 12.0);
                    ui.painter().layout_job(job)
                } else {
                    galley
                };
                painter.galley(
                    egui::pos2(cr.left() + 8.0, cr.center().y - galley.size().y / 2.0),
                    galley,
                    fg,
                );
                if ch.drag_started() && !e.is_google() {
                    egui::DragAndDrop::set_payload(&ctx, CalDrag(e.db, e.row, e.off));
                }
                if ch.clicked() {
                    out = Some(CalOut::Open(e.db, e.row));
                }
                y += chip_h + 3.0;
            }
            if resp.double_clicked() {
                out = Some(CalOut::Add(day));
            }
        }
    }
    if let Some(d) = dragging {
        ctx.set_cursor_icon(CursorIcon::Grabbing);
        if let Some(pp) = pointer
            && let Some(e) = events.iter().find(|e| e.db == d.0 && e.row == d.1)
        {
            ctx.layer_painter(egui::LayerId::new(
                egui::Order::Tooltip,
                egui::Id::new("cal-ghost"),
            ))
            .text(
                pp + Vec2::new(12.0, 0.0),
                Align2::LEFT_CENTER,
                &e.title,
                FontId::proportional(13.0),
                p.text,
            );
        }
        if ctx.input(|i| i.pointer.any_released()) {
            egui::DragAndDrop::clear_payload(&ctx);
            if let Some(day) = drop_day {
                out = Some(CalOut::Move(d.0, d.1, day - Duration::days(d.2)));
            }
        }
    }
    out
}

/// Estado del calendario global.
pub struct GlobalCal {
    pub month: NaiveDate,
    /// Vista (día, 4 días, semana, mes, año, agenda) y fecha de referencia.
    pub view: crate::cal_views::CalView,
    pub anchor: NaiveDate,
    /// Bases ocultas en el calendario global.
    pub hidden: Vec<Id>,
    /// Día para el que se está eligiendo base al crear.
    pub pending: Option<NaiveDate>,
    /// Evento de Google que se está editando o creando.
    pub gedit: Option<GEdit>,
}

/// Formulario de un evento de Google Calendar.
pub struct GEdit {
    /// Evento existente (None = nuevo).
    ev: Option<crate::gcal::GEvent>,
    cal: String,
    title: String,
    date: String,
    all_day: bool,
    start: String,
    end: String,
    error: Option<String>,
}

impl GEdit {
    fn new(cal: &str, day: NaiveDate) -> Self {
        Self {
            ev: None,
            cal: cal.into(),
            title: String::new(),
            date: day.format("%Y-%m-%d").to_string(),
            all_day: true,
            start: "09:00".into(),
            end: "10:00".into(),
            error: None,
        }
    }
    fn of(ev: &crate::gcal::GEvent) -> Self {
        let f = |t: Option<chrono::NaiveTime>| {
            t.map(|t| t.format("%H:%M").to_string()).unwrap_or_default()
        };
        Self {
            ev: Some(ev.clone()),
            cal: ev.cal.clone(),
            title: ev.title.clone(),
            date: ev.date.format("%Y-%m-%d").to_string(),
            all_day: ev.start.is_none(),
            start: if ev.start.is_some() {
                f(ev.start)
            } else {
                "09:00".into()
            },
            end: if ev.end.is_some() {
                f(ev.end)
            } else {
                "10:00".into()
            },
            error: None,
        }
    }
}

impl Default for GlobalCal {
    fn default() -> Self {
        Self {
            month: first_of_month(today()),
            view: Default::default(),
            anchor: today(),
            hidden: vec![],
            pending: None,
            gedit: None,
        }
    }
}

pub struct GlobalOut {
    pub changed: Option<Id>,
    pub open: Option<(Id, Id)>,
    pub open_db: Option<Id>,
}

/// Calendario global: reúne las fechas de todas las bases de datos, cada una con su color.
pub fn global_page(ui: &mut Ui, dbs: &mut BTreeMap<Id, Database>, st: &mut GlobalCal) -> GlobalOut {
    let p = pal();
    let mut out = GlobalOut {
        changed: None,
        open: None,
        open_db: None,
    };
    let dated: Vec<(Id, u8, Id)> = dbs
        .values()
        .enumerate()
        .filter_map(|(k, db)| {
            let col = db.columns.iter().find(|c| c.kind == ColumnKind::Date)?;
            Some((db.id, (k as u8 % (theme::TAG_COUNT - 1)) + 1, col.id))
        })
        .collect();

    ui.add_space(28.0);
    ui.horizontal(|ui| {
        ui.add(icons::img(icons::calendar(), 26.0, p.text));
        ui.label(
            RichText::new(tr("calendar.calendar"))
                .size(30.0)
                .family(theme::bold()),
        );
    });
    ui.label(RichText::new(tr("calendar.all_the_dates_from_your")).color(p.muted));
    ui.add_space(12.0);

    // Leyenda: una pastilla por base, que se puede ocultar.
    ui.horizontal_wrapped(|ui| {
        for (db_id, color, _) in &dated {
            let db = &dbs[db_id];
            let on = !st.hidden.contains(db_id);
            let (bg, fg) = theme::tag_colors(*color);
            let text = RichText::new(format!("{}  {}", db.icon, db.display_name()))
                .size(12.5)
                .color(if on { fg } else { p.faint });
            let r = ui.add(
                egui::Button::new(text)
                    .fill(if on { bg } else { p.bg })
                    .stroke(Stroke::new(1.0, if on { bg } else { p.border }))
                    .corner_radius(12),
            );
            if r.clicked() {
                if on {
                    st.hidden.push(*db_id);
                } else {
                    st.hidden.retain(|h| h != db_id);
                }
            }
            r.on_hover_text(if on {
                tr("calendar.hide_from_calendar")
            } else {
                tr("calendar.show_in_calendar")
            });
        }
        if dated.is_empty() {
            ui.label(RichText::new(tr("calendar.no_database_has_a_date")).color(p.muted));
        }
    });
    ui.add_space(10.0);
    crate::cal_views::toolbar(ui, &mut st.view, &mut st.anchor);
    ui.add_space(6.0);

    // Google Calendar: leyenda de calendarios y estado de la sincronización.
    let g = crate::gcal::get();
    g.maybe_sync(ui.ctx());
    ui.horizontal_wrapped(|ui| {
        if g.connected() {
            for c in g.calendars() {
                let on = g.is_visible(&c.id);
                let [r, gr, b] = c.rgb;
                let text = RichText::new(format!("●  {}", c.name))
                    .size(12.5)
                    .color(if on { p.text } else { p.faint });
                let fill = if on {
                    egui::Color32::from_rgba_unmultiplied(r, gr, b, 60)
                } else {
                    p.bg
                };
                let resp = ui.add(
                    egui::Button::new(text)
                        .fill(fill)
                        .stroke(Stroke::new(
                            1.0,
                            if on {
                                egui::Color32::from_rgb(r, gr, b)
                            } else {
                                p.border
                            },
                        ))
                        .corner_radius(12),
                );
                if resp.clicked() {
                    g.set_visible(&c.id, !on);
                }
            }
            if g.busy() {
                ui.add(egui::Spinner::new().size(14.0));
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(300));
            } else if icons::button(ui, icons::reset(), 13.0, p.muted)
                .on_hover_text(tr("calendar.sync_with_google"))
                .clicked()
            {
                g.sync(ui.ctx());
            }
        } else {
            ui.label(
                RichText::new(tr("calendar.connect_google_calendar_in_settings"))
                    .size(12.0)
                    .color(p.faint),
            );
        }
    });
    if g.connected()
        && let Some(e) = g.error()
    {
        ui.label(RichText::new(e).size(12.0).color(p.danger));
    }

    let mut events = vec![];
    let google: Vec<crate::gcal::GEvent> = if g.connected() { g.events() } else { vec![] };
    for e in &google {
        events.push(CalEvent {
            db: crate::gcal::GOOGLE_DB,
            row: e.key(),
            title: e.title.clone(),
            color: 0,
            date: e.date,
            start: e.start,
            rgb: Some(e.rgb),
            off: 0,
        });
    }
    for (db_id, color, col) in &dated {
        if st.hidden.contains(db_id) {
            continue;
        }
        let db = &dbs[db_id];
        for r in &db.rows {
            let v = DateVal::parse(&r.text(*col));
            events.extend(events_of(*db_id, r.id, &db.row_title(r), *color, &v));
        }
    }
    use crate::cal_views::CalView;
    let h = ((ui.available_height() - 40.0) / 6.0).clamp(96.0, 150.0);
    let view = st.view;
    let grid_h = (ui.ctx().screen_rect().bottom() - ui.cursor().top() - 40.0).max(340.0);
    let res = match view {
        CalView::Month => {
            st.month = first_of_month(st.anchor);
            month_grid(ui, "global-cal", st.month, &events, h)
        }
        CalView::Day | CalView::Days4 | CalView::Week => {
            crate::cal_views::time_grid(ui, "global-tg", view, st.anchor, &events, grid_h)
        }
        CalView::Agenda => {
            let names: std::collections::HashMap<Id, String> = dbs
                .values()
                .map(|d| (d.id, d.display_name().to_string()))
                .collect();
            crate::cal_views::agenda(ui, "global-ag", st.anchor, &events, &|id| {
                names.get(&id).cloned().unwrap_or_default()
            })
        }
        CalView::Year => {
            match crate::cal_views::year(ui, "global-yr", st.anchor.year(), &events) {
                Some(crate::cal_views::YearOut::Day(d)) => {
                    st.anchor = d;
                    st.view = CalView::Day;
                }
                Some(crate::cal_views::YearOut::Month(d)) => {
                    st.anchor = d;
                    st.view = CalView::Month;
                }
                None => {}
            }
            None
        }
    };
    match res {
        Some(CalOut::Open(d, r)) if d == crate::gcal::GOOGLE_DB => {
            if let Some(ev) = google.iter().find(|e| e.key() == r) {
                st.gedit = Some(GEdit::of(ev));
            }
        }
        Some(CalOut::Open(d, r)) => out.open = Some((d, r)),
        Some(CalOut::Move(d, r, day)) => {
            if let Some((_, _, col)) = dated.iter().find(|x| x.0 == d)
                && let Some(db) = dbs.get_mut(&d)
                && let Some(row) = db.rows.iter_mut().find(|x| x.id == r)
            {
                *row.text_mut(*col) = DateVal::parse(&row.text(*col)).moved_to(day).to_text();
                row.touch();
                out.changed = Some(d);
            }
        }
        Some(CalOut::Add(day)) => {
            let writable = g.connected() && g.calendars().iter().any(|c| c.writable);
            if dated.len() == 1 && !writable {
                out.changed = add_on(dbs, dated[0].0, dated[0].2, day, &mut out.open);
            } else if dated.is_empty()
                && writable
                && g.calendars().iter().filter(|c| c.writable).count() == 1
            {
                let c = g.calendars().into_iter().find(|c| c.writable).unwrap();
                st.gedit = Some(GEdit::new(&c.id, day));
            } else {
                st.pending = Some(day);
            }
        }
        None => {}
    }

    // Elegir en qué base crear el elemento.
    if let Some(day) = st.pending {
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::new("cal-pick-db")).show(ui.ctx(), |ui| {
            ui.set_width(340.0);
            ui.label(
                RichText::new(crate::i18n::tr_args(
                    "calendar.new_on",
                    &[
                        ("n0", (day.day()).to_string()),
                        ("n1", (month_name(day.month0())).to_string()),
                    ],
                ))
                .size(16.0)
                .family(theme::semibold()),
            );
            ui.label(RichText::new(tr("calendar.which_database")).color(p.muted));
            ui.add_space(6.0);
            for (db_id, _, col) in &dated {
                let name = format!("{}  {}", dbs[db_id].icon, dbs[db_id].display_name());
                if icons::menu_item(ui, icons::database(), &name, None).clicked() {
                    out.changed = add_on(dbs, *db_id, *col, day, &mut out.open);
                    close = true;
                }
            }
            if g.connected() {
                for c in g.calendars().into_iter().filter(|c| c.writable) {
                    if icons::menu_item(
                        ui,
                        icons::calendar(),
                        &crate::i18n::tr_args("calendar.google", &[("n0", c.name.to_string())]),
                        None,
                    )
                    .clicked()
                    {
                        st.gedit = Some(GEdit::new(&c.id, day));
                        close = true;
                    }
                }
            }
            if dated.is_empty() && !g.connected() {
                ui.label(RichText::new(tr("calendar.first_add_a_date_property")).color(p.muted));
            }
            ui.add_space(6.0);
            if theme::outline_button(ui, None, tr("calendar.cancel")).clicked() {
                close = true;
            }
        });
        if close || modal.should_close() {
            st.pending = None;
        }
    }

    gevent_modal(ui.ctx(), st, &g);

    // Próximos eventos (solo con la vista de mes).
    let now = today();
    let mut upcoming: Vec<&CalEvent> = events.iter().filter(|e| e.date >= now).collect();
    upcoming.sort_by_key(|e| e.date);
    if !upcoming.is_empty() && view == CalView::Month {
        ui.add_space(18.0);
        ui.label(
            RichText::new(tr("calendar.coming_soon"))
                .size(15.0)
                .family(theme::semibold()),
        );
        ui.add_space(4.0);
        for e in upcoming.iter().take(8) {
            let r = ui.horizontal(|ui| {
                let (dot, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                ui.painter().circle_filled(dot.center(), 4.0, e.solid());
                ui.label(
                    RichText::new(format!("{} {}", e.date.day(), month_short(e.date.month0())))
                        .color(p.muted)
                        .size(13.0),
                );
                ui.label(RichText::new(&e.title).size(13.5).family(theme::medium()));
                if let Some(db) = dbs.get(&e.db) {
                    ui.label(
                        RichText::new(format!("· {}", db.display_name()))
                            .color(p.faint)
                            .size(12.5),
                    );
                }
            });
            if ui
                .interact(
                    r.response.rect,
                    egui::Id::new(("upc", e.db, e.row)),
                    Sense::click(),
                )
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
            {
                out.open = Some((e.db, e.row));
            }
        }
    }
    ui.add_space(30.0);
    out
}

/// Ventana para crear, editar o borrar un evento de Google Calendar.
fn gevent_modal(ctx: &egui::Context, st: &mut GlobalCal, g: &crate::gcal::Gcal) {
    let p = pal();
    let Some(ed) = st.gedit.as_mut() else {
        return;
    };
    let cal_name = g
        .calendars()
        .into_iter()
        .find(|c| c.id == ed.cal)
        .map(|c| c.name)
        .unwrap_or_else(|| ed.cal.clone());
    let writable = ed.ev.as_ref().is_none_or(|e| e.writable);
    let mut close = false;
    let mut save = false;
    let mut delete = false;
    egui::Modal::new(egui::Id::new("gevent")).show(ctx, |ui| {
        ui.set_width(380.0);
        ui.label(
            RichText::new(if ed.ev.is_some() {
                tr("calendar.google_calendar_event")
            } else {
                tr("calendar.new_event")
            })
            .size(16.0)
            .family(theme::semibold()),
        );
        ui.label(
            RichText::new(crate::i18n::tr_args(
                "calendar.calendar_2",
                &[("cal_name", cal_name.to_string())],
            ))
            .size(12.5)
            .color(p.muted),
        );
        ui.add_space(8.0);
        ui.add_enabled_ui(writable, |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut ed.title)
                    .hint_text(tr("calendar.title"))
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr("calendar.date")).size(12.5).color(p.muted));
                let mut d = NaiveDate::parse_from_str(ed.date.trim(), "%Y-%m-%d").ok();
                if crate::db_pickers::date_button(ui, egui::Id::new("gevent-date"), &mut d)
                    && let Some(d) = d
                {
                    ed.date = d.format("%Y-%m-%d").to_string();
                }
                ui.checkbox(&mut ed.all_day, tr("calendar.all_day"));
            });
            if !ed.all_day {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr("calendar.from")).size(12.5).color(p.muted));
                    ui.add(
                        egui::TextEdit::singleline(&mut ed.start)
                            .hint_text(tr("calendar.hh_mm"))
                            .desired_width(60.0),
                    );
                    ui.label(RichText::new("a").size(12.5).color(p.muted));
                    ui.add(
                        egui::TextEdit::singleline(&mut ed.end)
                            .hint_text(tr("calendar.hh_mm"))
                            .desired_width(60.0),
                    );
                });
            }
        });
        if !writable {
            ui.label(
                RichText::new(tr("calendar.this_calendar_is_read_only"))
                    .size(12.5)
                    .color(p.muted),
            );
        }
        if let Some(e) = &ed.error {
            ui.label(RichText::new(e).size(12.5).color(p.danger));
        }
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if writable && theme::primary_button(ui, None, tr("calendar.save")).clicked() {
                save = true;
            }
            if theme::outline_button(ui, None, tr("calendar.cancel")).clicked() {
                close = true;
            }
            if writable
                && ed.ev.is_some()
                && theme::outline_button(ui, Some(icons::trash()), tr("calendar.delete")).clicked()
            {
                delete = true;
            }
        });
    });
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        close = true;
    }
    if delete && let Some(ev) = &ed.ev {
        g.delete(ctx, &ev.cal, &ev.id);
        close = true;
    }
    if save {
        let title = ed.title.trim();
        let date = NaiveDate::parse_from_str(ed.date.trim(), "%Y-%m-%d");
        let t = |s: &str| chrono::NaiveTime::parse_from_str(s.trim(), "%H:%M");
        match (date, ed.all_day, t(&ed.start), t(&ed.end)) {
            _ if title.is_empty() => ed.error = Some(tr("calendar.enter_a_title").into()),
            (Err(_), ..) => ed.error = Some(tr("calendar.the_date_must_be_yyyy").into()),
            (Ok(d), true, ..) => {
                apply(g, ctx, ed, d, None, None);
                close = true;
            }
            (Ok(d), false, Ok(s), Ok(e)) => {
                apply(g, ctx, ed, d, Some(s), Some(e));
                close = true;
            }
            _ => ed.error = Some(tr("calendar.times_must_be_hh_mm").into()),
        }
    }
    if close {
        st.gedit = None;
    }
}

fn apply(
    g: &crate::gcal::Gcal,
    ctx: &egui::Context,
    ed: &GEdit,
    date: NaiveDate,
    start: Option<chrono::NaiveTime>,
    end: Option<chrono::NaiveTime>,
) {
    match &ed.ev {
        Some(old) => {
            let mut ev = old.clone();
            ev.title = ed.title.trim().to_string();
            ev.date = date;
            ev.start = start;
            ev.end = end;
            g.update(ctx, &ev);
        }
        None => g.create(ctx, &ed.cal, ed.title.trim(), date, start, end),
    }
}

fn add_on(
    dbs: &mut BTreeMap<Id, Database>,
    db_id: Id,
    col: Id,
    day: NaiveDate,
    open: &mut Option<(Id, Id)>,
) -> Option<Id> {
    let db = dbs.get_mut(&db_id)?;
    let mut row = db.new_row();
    *row.text_mut(col) = day.format("%Y-%m-%d").to_string();
    *open = Some((db_id, row.id));
    db.rows.push(row);
    db.ensure_seqs();
    Some(db_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn month_math() {
        let d = NaiveDate::from_ymd_opt(2026, 12, 6).unwrap();
        assert_eq!(
            add_months(d, 1),
            NaiveDate::from_ymd_opt(2027, 1, 1).unwrap()
        );
        assert_eq!(
            add_months(d, -12),
            NaiveDate::from_ymd_opt(2025, 12, 1).unwrap()
        );
        assert_eq!(
            parse_date("2026-03-04T10:00"),
            NaiveDate::from_ymd_opt(2026, 3, 4)
        );
    }
}
