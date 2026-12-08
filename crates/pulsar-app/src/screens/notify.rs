//! Notificaciones: los avisos los lanzan las fórmulas con `notify(condición, mensaje, [fecha])`
//! y los recordatorios de las propiedades de fecha. No hay categorías ni opciones: solo lo que
//! ocurre ahora mismo.
//! Se ven en un panel que se abre desde la campana de la barra superior.

use crate::emoji;
use crate::i18n::tr;
use crate::icons;
use crate::theme::{self, pal};
use chrono::NaiveDate;
use eframe::egui::{self, Align2, CursorIcon, FontId, Rect, RichText, Sense, Stroke, Ui, Vec2};
use pulsar_core::{Id, Workspace};
use std::time::Duration;

#[derive(Clone)]
pub struct Item {
    pub db: Id,
    pub row: Id,
    /// Página que abre el aviso (los de una IA pueden apuntar a una página).
    page: Option<Id>,
    icon: String,
    title: String,
    db_name: String,
    message: String,
    date: Option<NaiveDate>,
    /// Color de la etiqueta (según la fórmula que lo lanzó).
    color: u8,
    /// Colores pedidos por la fórmula para el título y el detalle.
    title_color: Option<String>,
    sub_color: Option<String>,
    /// Texto propio de la línea de detalle (si no, se muestra la fecha).
    detail: Option<String>,
    /// Identifica el aviso para poder descartarlo.
    pub key: String,
}

impl Item {
    /// Qué abre el aviso: una fila, una página o nada.
    fn open(&self) -> Option<Out> {
        if self.row != 0 {
            Some(Out::Open(self.db, self.row))
        } else {
            self.page.map(Out::OpenPage)
        }
    }
}

/// Lo que pide el panel al resto de la app.
pub enum Out {
    Open(Id, Id),
    OpenPage(Id),
    Dismiss(Vec<String>),
}

/// Avisos que lanzan ahora las fórmulas de todas las bases de datos.
fn collect(ws: &Workspace) -> Vec<Item> {
    let mut out: Vec<Item> = pulsar_core::formula_notices(&ws.databases)
        .into_iter()
        .filter_map(|n| {
            let db = ws.databases.get(&n.db)?;
            let row = db.rows.iter().find(|r| r.id == n.row)?;
            let icon = if row.icon.is_empty() {
                db.icon.clone()
            } else {
                row.icon.clone()
            };
            Some(Item {
                db: n.db,
                row: n.row,
                page: None,
                icon,
                title: db.row_title(row),
                db_name: db.display_name().to_string(),
                key: format!("{}:{}:{}", n.row, n.col, n.notice.message),
                message: n.notice.message,
                date: n.notice.date,
                color: (n.col % 8) as u8 + 1,
                title_color: n.notice.title_color,
                sub_color: n.notice.sub_color,
                detail: n.notice.detail,
            })
        })
        .collect();
    out.extend(reminders(ws));
    out.extend(ai_notices(ws));
    out.sort_by_key(|i| (i.date.is_none(), i.date));
    out
}

/// Notificaciones que lanzó una IA conectada por MCP.
fn ai_notices(ws: &Workspace) -> Vec<Item> {
    ws.ai_notices
        .iter()
        .map(|n| {
            let (db, row) = match (n.database, n.row) {
                (Some(d), Some(r)) => (d, r),
                _ => (0, 0),
            };
            let source = n
                .page
                .and_then(|p| ws.notes.get(&p))
                .map(|p| p.display_title().to_string())
                .unwrap_or_default();
            Item {
                db,
                row,
                page: n.page,
                icon: "✨".into(),
                // Sin nombre de la IA: no siempre es la misma la que se conecta.
                title: String::new(),
                db_name: source,
                message: n.message.clone(),
                date: n
                    .date
                    .as_deref()
                    .and_then(|d| NaiveDate::parse_from_str(d.get(..10)?, "%Y-%m-%d").ok()),
                color: 5,
                title_color: n.color.clone(),
                sub_color: None,
                detail: n.detail.clone(),
                key: format!("ai:{}", n.id),
            }
        })
        .collect()
}

/// Recordatorios de las propiedades de fecha: aparecen desde `antelación` antes del inicio
/// y hasta que termina el último día del evento.
fn reminders(ws: &Workspace) -> Vec<Item> {
    use pulsar_core::{ColumnKind, DateVal};
    let now = chrono::Local::now().naive_local();
    let mut out = vec![];
    for db in ws.databases.values() {
        for col in db.columns.iter().filter(|c| c.kind == ColumnKind::Date) {
            for row in &db.rows {
                let text = row.text(col.id);
                let v = DateVal::parse(&text);
                let (Some(m), Some(start), Some(last)) = (v.remind, v.start_dt(), v.last_day())
                else {
                    continue;
                };
                let until = (last + chrono::Duration::days(1)).and_time(chrono::NaiveTime::MIN);
                if now < start - chrono::Duration::minutes(m as i64) || now >= until {
                    continue;
                }
                out.push(Item {
                    db: db.id,
                    row: row.id,
                    page: None,
                    icon: if row.icon.is_empty() {
                        db.icon.clone()
                    } else {
                        row.icon.clone()
                    },
                    title: db.row_title(row),
                    db_name: db.display_name().to_string(),
                    message: crate::i18n::tr_args(
                        "notify.reminder",
                        &[
                            ("when", crate::db_pickers::fmt_val(&v, 0)),
                            ("col", col.name.clone()),
                        ],
                    ),
                    date: v.start,
                    color: 3,
                    title_color: None,
                    sub_color: None,
                    detail: None,
                    key: format!("rem:{}:{}:{}", row.id, col.id, text),
                });
            }
        }
    }
    out
}

/// Huella de lo que puede cambiar los avisos (fórmulas y ediciones de filas).
fn signature(ws: &Workspace) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    ws.ai_notices
        .iter()
        .map(|n| &n.id)
        .collect::<Vec<_>>()
        .hash(&mut h);
    for db in ws.databases.values() {
        db.id.hash(&mut h);
        db.rows.len().hash(&mut h);
        for c in &db.columns {
            if !c.formula.is_empty() {
                c.formula.hash(&mut h);
            }
        }
        db.rows.iter().map(|r| r.edited()).max().hash(&mut h);
    }
    h.finish()
}

/// Avisos con caché: se recalculan al cambiar algo y, si no, cada pocos segundos
/// (por si llega el momento de un aviso, p. ej. al cambiar de día).
fn items(ctx: &egui::Context, ws: &Workspace) -> Vec<Item> {
    let id = egui::Id::new("notify-cache");
    let now = ctx.input(|i| i.time);
    let sig = signature(ws);
    if let Some((t, s, list)) = ctx.data(|d| d.get_temp::<(f64, u64, Vec<Item>)>(id))
        && s == sig
        && now - t < 5.0
    {
        return list;
    }
    let list = collect(ws);
    ctx.data_mut(|d| d.insert_temp(id, (now, sig, list.clone())));
    ctx.request_repaint_after(Duration::from_secs(5));
    list
}

/// Color pedido en una fórmula: un nombre de la paleta o #rrggbb.
enum Tint {
    Idx(u8),
    Rgb(egui::Color32),
}

fn tint(s: &str) -> Option<Tint> {
    if let Some(h) = s.strip_prefix('#')
        && h.len() == 6
        && let Ok(v) = u32::from_str_radix(h, 16)
    {
        return Some(Tint::Rgb(egui::Color32::from_rgb(
            (v >> 16) as u8,
            (v >> 8) as u8,
            v as u8,
        )));
    }
    crate::formula_ui::color_of(s).map(Tint::Idx)
}

/// Cuándo es la fecha, sin dar a entender nada más (no siempre es un vencimiento).
fn when(date: NaiveDate) -> String {
    let d = (date - chrono::Local::now().date_naive()).num_days();
    let pretty = crate::db_props::pretty_date(&date.format("%Y-%m-%d").to_string());
    match d {
        ..-1 => format!(
            "{}  ·  {pretty}",
            crate::i18n::tr_args("notify.d_ago", &[("n", (-d).to_string())])
        ),
        -1 => format!("{}  ·  {pretty}", tr("notify.d_yesterday")),
        0 => tr("notify.today").to_string(),
        1 => format!("{}  ·  {pretty}", tr("notify.tomorrow")),
        _ => format!(
            "{}  ·  {pretty}",
            crate::i18n::tr_args("notify.d_in", &[("n", d.to_string())])
        ),
    }
}

/// Campana con número y panel desplegable.
pub fn bell(ui: &mut Ui, ws: &Workspace) -> Option<Out> {
    let p = pal();
    let ctx = ui.ctx().clone();
    let dismissed = &ws.settings.dismissed_notices;
    let all = items(&ctx, ws);
    let list: Vec<Item> = all
        .into_iter()
        .filter(|i| !dismissed.contains(&i.key))
        .collect();
    let n = list.len();

    let pid = egui::Id::new("notifications");
    let open = ui.memory(|m| m.is_popup_open(pid));
    let resp = icons::button(ui, icons::bell(), 16.0, if open { p.text } else { p.muted })
        .on_hover_text(tr("notify.notifications"));
    if n > 0 {
        let c = resp.rect.right_top() + Vec2::new(-7.0, 7.0);
        let txt = if n > 9 {
            "9+".to_string()
        } else {
            n.to_string()
        };
        let w = if n > 9 { 20.0 } else { 16.0 };
        ui.painter().rect(
            Rect::from_center_size(c, Vec2::new(w, 16.0)),
            8.0,
            p.danger,
            Stroke::new(2.0, p.bg),
            egui::StrokeKind::Outside,
        );
        ui.painter().text(
            c,
            Align2::CENTER_CENTER,
            txt,
            FontId::new(10.0, theme::bold()),
            egui::Color32::WHITE,
        );
    }
    if resp.clicked() {
        ui.memory_mut(|m| m.toggle_popup(pid));
    }
    let open = ui.memory(|m| m.is_popup_open(pid));
    let t = theme::pop_anim(&ctx, pid, open);
    if t <= 0.0 {
        return None;
    }

    let mut out = None;
    ctx.data_mut(|d| d.remove::<Rect>(egui::Id::new("notify-menu-rect")));
    // Panel alineado al borde derecho de la campana.
    let pos = egui::pos2(
        resp.rect.right() + 46.0 - 380.0,
        resp.rect.bottom() + 8.0 + (1.0 - t) * -6.0,
    );
    let area = egui::Area::new(pid.with("area"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(&ctx, |ui| {
            ui.set_opacity(t);
            egui::Frame::new()
                .fill(p.card)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(10)
                .shadow(egui::Shadow {
                    offset: [0, 8],
                    blur: 28,
                    spread: 0,
                    color: egui::Color32::from_black_alpha(48),
                })
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(360.0);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    panel(ui, &list, &mut out);
                });
        });
    let menu_rect = ctx.data(|d| d.get_temp::<Rect>(egui::Id::new("notify-menu-rect")));
    let clicked_out = ui.input(|i| i.pointer.any_click())
        && ui.input(|i| i.pointer.interact_pos()).is_some_and(|pp| {
            !area.response.rect.contains(pp)
                && !resp.rect.contains(pp)
                && !menu_rect.is_some_and(|m| m.contains(pp))
        });
    if open && (clicked_out || ui.input(|i| i.key_pressed(egui::Key::Escape))) {
        ui.memory_mut(|m| m.close_popup());
    }
    if matches!(out, Some(Out::Open(..))) {
        ui.memory_mut(|m| m.close_popup());
    }
    if !ui.memory(|m| m.is_popup_open(pid)) {
        ctx.data_mut(|d| d.remove::<String>(egui::Id::new("notify-menu-key")));
    }
    out
}

fn panel(ui: &mut Ui, list: &[Item], out: &mut Option<Out>) {
    let p = pal();
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(tr("notify.notifications"))
                .size(14.0)
                .family(theme::semibold()),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if !list.is_empty()
                && ui
                    .add(
                        egui::Button::new(
                            RichText::new(tr("notify.dismiss_all"))
                                .size(12.0)
                                .color(p.muted),
                        )
                        .frame(false),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
            {
                *out = Some(Out::Dismiss(list.iter().map(|i| i.key.clone()).collect()));
            }
        });
    });
    ui.label(
        RichText::new(tr("notify.alerts_raised_by_your_databases"))
            .size(12.0)
            .color(p.muted),
    );
    ui.add_space(6.0);
    if list.is_empty() {
        ui.add_space(14.0);
        ui.vertical_centered(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 22.0, p.selected);
            icons::paint(
                ui,
                icons::bell(),
                Rect::from_center_size(r.center(), Vec2::splat(20.0)),
                p.muted,
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new(tr("notify.no_alerts"))
                    .size(14.0)
                    .family(theme::semibold()),
            );
            ui.label(
                RichText::new(tr("notify.when_a_formula_asks_for"))
                    .size(12.0)
                    .color(p.muted),
            );
        });
        ui.add_space(12.0);
        how_it_works(ui);
        return;
    }
    egui::ScrollArea::vertical()
        .max_height(400.0)
        .auto_shrink([true, true])
        .show(ui, |ui| {
            for it in list {
                row(ui, it, out);
            }
        });
    ui.add_space(4.0);
    ui.add(egui::Separator::default().spacing(6.0));
    how_it_works(ui);
}

/// Fila "Cómo funciona" con un signo de exclamación en un círculo; al pulsarla se expande.
fn how_it_works(ui: &mut Ui) {
    let p = pal();
    let id = egui::Id::new("notify-how");
    let open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    let t = {
        let dur = theme::anim_time(0.18);
        if dur == 0.0 {
            open as u8 as f32
        } else {
            ui.ctx().animate_bool_with_time(id.with("t"), open, dur)
        }
    };
    let (rect, r) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::click());
    if r.hovered() {
        ui.painter().rect_filled(rect, 7.0, p.hover);
    }
    let c = egui::pos2(rect.left() + 18.0, rect.center().y);
    ui.painter()
        .circle_stroke(c, 8.5, Stroke::new(1.4, p.muted));
    ui.painter().text(
        c + Vec2::new(0.0, 0.5),
        Align2::CENTER_CENTER,
        "!",
        FontId::new(11.0, theme::bold()),
        p.muted,
    );
    ui.painter().text(
        egui::pos2(rect.left() + 36.0, rect.center().y),
        Align2::LEFT_CENTER,
        tr("notify.how_it_works"),
        FontId::new(13.0, theme::medium()),
        p.text,
    );
    // Chevron que gira al abrir.
    let cc = egui::pos2(rect.right() - 16.0, rect.center().y);
    let a = t * std::f32::consts::FRAC_PI_2;
    let rot = |x: f32, y: f32| cc + Vec2::new(x * a.cos() - y * a.sin(), x * a.sin() + y * a.cos());
    let st = Stroke::new(1.5, p.muted);
    ui.painter()
        .line_segment([rot(-2.0, -4.0), rot(2.0, 0.0)], st);
    ui.painter()
        .line_segment([rot(2.0, 0.0), rot(-2.0, 4.0)], st);
    if r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
        ui.data_mut(|d| d.insert_temp(id, !open));
    }
    if t <= 0.0 {
        return;
    }
    ui.scope(|ui| {
        ui.set_opacity(t);
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(10, 4))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.label(
                    RichText::new(tr("notify.alerts_are_raised_by_your"))
                        .size(12.0)
                        .color(p.muted),
                );
                code(ui, tr("notify.syntax"));
                ui.label(
                    RichText::new(tr("notify.for_example_an_overdue_task"))
                        .size(12.0)
                        .color(p.muted),
                );
                code(ui, "notify(prop(\"Fecha\") < today(), \"Vencida\")");
                ui.label(
                    RichText::new(tr("notify.it_is_evaluated_on_every"))
                        .size(12.0)
                        .color(p.muted),
                );
                // Avisos que envía una IA conectada por MCP.
                ui.add_space(4.0);
                ui.label(
                    RichText::new(tr("notify.how_mcp_title"))
                        .size(12.5)
                        .family(theme::semibold()),
                );
                ui.label(
                    RichText::new(tr("notify.how_mcp"))
                        .size(12.0)
                        .color(p.muted),
                );
                code(ui, "send_notification(message, detail, date, color, page)");
            });
    });
    ui.add_space(4.0);
}

fn code(ui: &mut Ui, text: &str) {
    let p = pal();
    egui::Frame::new()
        .fill(p.code_bg)
        .corner_radius(6)
        .inner_margin(egui::Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(text).monospace().size(12.0).color(p.text));
        });
}

fn row(ui: &mut Ui, it: &Item, out: &mut Option<Out>) {
    let p = pal();
    // Etiqueta de color con el mensaje (como las opciones de un selector).
    let (bg, fg) = match it.title_color.as_deref().and_then(tint) {
        Some(Tint::Idx(i)) => theme::tag_colors(i),
        // Color propio: etiqueta sólida con texto claro u oscuro según el fondo.
        Some(Tint::Rgb(c)) => {
            let luma = 0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32;
            (
                c,
                if luma > 150.0 {
                    egui::Color32::BLACK
                } else {
                    egui::Color32::WHITE
                },
            )
        }
        None => theme::tag_colors(it.color),
    };
    let max_w = ui.available_width() - 80.0;
    let galley = ui.painter().layout(
        it.message.clone(),
        FontId::new(12.5, theme::medium()),
        fg,
        max_w - 14.0,
    );
    // Origen y detalle: el texto de la fórmula o, si no hay, la fecha.
    let lead = match (&it.detail, it.date) {
        (Some(d), _) => Some(d.clone()),
        (None, Some(d)) => Some(when(d)),
        _ => None,
    };
    let label = lead
        .into_iter()
        .chain([it.title.clone(), it.db_name.clone()])
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("  ·  ");
    let color = match it.sub_color.as_deref().and_then(tint) {
        Some(Tint::Idx(i)) => theme::tag_solid(i),
        Some(Tint::Rgb(c)) => c,
        None => p.muted,
    };
    let sub = ui
        .painter()
        .layout(label, FontId::proportional(11.5), color, max_w);
    let h = (6.0 + galley.size().y + 4.0 + 4.0 + sub.size().y + 8.0).max(50.0);
    let (rect, r) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h), Sense::click());
    // El ratón sobre el botón «…» sigue contando como estar sobre la fila.
    let hovered = ui.rect_contains_pointer(rect);
    if hovered {
        ui.painter().rect_filled(rect, 7.0, p.hover);
    }
    // Icono de la página.
    let ic = egui::pos2(rect.left() + 18.0, rect.top() + 18.0);
    emoji::paint_icon(
        ui,
        Rect::from_center_size(ic, Vec2::splat(18.0)),
        if it.icon.is_empty() { "📄" } else { &it.icon },
        15.0,
    );
    let pill = Rect::from_min_size(
        egui::pos2(rect.left() + 36.0, rect.top() + 6.0),
        Vec2::new(galley.size().x + 14.0, galley.size().y + 4.0),
    );
    ui.painter().rect_filled(pill, 4.0, bg);
    ui.painter()
        .galley(pill.min + Vec2::new(7.0, 2.0), galley, fg);
    ui.painter().galley(
        egui::pos2(rect.left() + 36.0, pill.bottom() + 4.0),
        sub,
        color,
    );

    // Menú "…" al pasar el ratón (como en las opciones de un selector).
    // Se gestiona aparte del popup del panel para no cerrar este al abrirlo.
    let dots = Rect::from_center_size(
        egui::pos2(rect.right() - 16.0, rect.top() + 18.0),
        Vec2::splat(22.0),
    );
    let key_id = egui::Id::new("notify-menu-key");
    let ctx = ui.ctx().clone();
    let menu_open = ctx.data(|d| d.get_temp::<String>(key_id)).as_deref() == Some(it.key.as_str());
    let dr = ui.interact(
        dots,
        egui::Id::new(("notice-dots", &it.key)),
        Sense::click(),
    );
    if hovered || menu_open {
        if dr.hovered() || menu_open {
            ui.painter().rect_filled(dots, 5.0, p.selected);
        }
        for dx in [-5.0, 0.0, 5.0] {
            ui.painter()
                .circle_filled(dots.center() + Vec2::new(dx, 0.0), 1.6, p.muted);
        }
    }
    let dots_clicked = dr
        .clone()
        .on_hover_cursor(CursorIcon::PointingHand)
        .clicked();
    if dots_clicked {
        ctx.data_mut(|d| {
            if menu_open {
                d.remove::<String>(key_id);
            } else {
                d.insert_temp(key_id, it.key.clone());
            }
        });
    }
    let mut over_menu = false;
    if menu_open {
        let area = egui::Area::new(egui::Id::new(("notice-menu", &it.key)))
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(dots.right() - 150.0, dots.bottom() + 2.0))
            .show(&ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_min_width(138.0);
                    let item = |ui: &mut Ui, text: &str| {
                        ui.add(
                            egui::Button::new(RichText::new(text).size(13.0))
                                .frame(false)
                                .min_size(Vec2::new(ui.available_width(), 26.0)),
                        )
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    };
                    let mut done = false;
                    if it.open().is_some() && item(ui, tr("notify.open")) {
                        *out = it.open();
                        done = true;
                    }
                    if item(ui, tr("notify.dismiss")) {
                        *out = Some(Out::Dismiss(vec![it.key.clone()]));
                        done = true;
                    }
                    done
                })
            });
        let mr = area.response.rect;
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("notify-menu-rect"), mr));
        over_menu = true;
        let outside = ctx.input(|i| i.pointer.any_click())
            && ctx
                .input(|i| i.pointer.interact_pos())
                .is_some_and(|pp| !mr.contains(pp) && !dots.contains(pp));
        if area.inner.inner || outside || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            ctx.data_mut(|d| d.remove::<String>(key_id));
        }
    }
    if r.on_hover_cursor(CursorIcon::PointingHand).clicked()
        && !dots_clicked
        && !dr.hovered()
        && !over_menu
    {
        *out = it.open().or(out.take());
    }
}
