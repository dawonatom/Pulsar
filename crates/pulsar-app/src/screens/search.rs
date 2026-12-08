//! Buscador (Ctrl+K) al estilo Notion: filtros, resultados agrupados por fecha de
//! edición, rutas de cada página y una vista previa a la derecha.

use crate::database::paint_cover;
use crate::i18n::tr;
use crate::theme::{self, pal};
use crate::{emoji, icons};
use chrono::{Local, TimeZone};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontId, Key, Modifiers, Rect, RichText, Sense,
    Stroke, TextFormat, Ui, UiBuilder, Vec2, text::LayoutJob,
};
use pulsar_core::{Block, BlockKind, Cover, Id, Workspace};
use std::collections::HashMap;
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hit {
    Note(Id),
    Db(Id),
    /// (base, fila)
    Row(Id, Id),
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Kind {
    #[default]
    All,
    Pages,
    Dbs,
    Rows,
}

impl Kind {
    const ALL: [Kind; 4] = [Kind::All, Kind::Pages, Kind::Dbs, Kind::Rows];
    fn label(self) -> &'static str {
        match self {
            Kind::All => tr("search.all"),
            Kind::Pages => tr("search.pages"),
            Kind::Dbs => tr("search.databases"),
            Kind::Rows => tr("search.database_entries"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum When {
    #[default]
    Any,
    Today,
    Week,
    Month,
}

impl When {
    const ALL: [When; 4] = [When::Any, When::Today, When::Week, When::Month];
    fn label(self) -> &'static str {
        match self {
            When::Any => tr("search.any_date"),
            When::Today => tr("search.today"),
            When::Week => tr("search.last_7_days"),
            When::Month => tr("search.last_30_days"),
        }
    }
    fn max_days(self) -> i64 {
        match self {
            When::Any => i64::MAX,
            When::Today => 0,
            When::Week => 7,
            When::Month => 30,
        }
    }
}

/// Estado del buscador mientras está abierto.
#[derive(Default)]
pub struct Quick {
    pub query: String,
    pub sel: usize,
    pub title_only: bool,
    pub kind: Kind,
    /// Buscar solo dentro de esta página (y sus subpáginas) o de esta base.
    pub within: Option<Id>,
    pub when: When,
    scroll: bool,
}

impl Quick {
    pub fn with_query(q: &str) -> Self {
        Self {
            query: q.into(),
            ..Default::default()
        }
    }
}

pub enum Out {
    Keep,
    Close,
    Open(Hit),
    /// Crear una página nueva con este título.
    Create(String),
}

struct Item {
    hit: Hit,
    icon: String,
    title: String,
    path: String,
    snippet: Option<String>,
    updated: i64,
    /// 0 = coincide el título, 1 = coincide el contenido.
    rank: u8,
}

/// Días desde la fecha (ms) hasta hoy, en hora local.
fn days_ago(ms: i64) -> i64 {
    let today = Local::now().date_naive();
    Local
        .timestamp_millis_opt(ms)
        .single()
        .map(|d| (today - d.date_naive()).num_days())
        .unwrap_or(i64::MAX)
}

fn bucket(ms: i64) -> &'static str {
    match days_ago(ms) {
        i64::MIN..=0 => tr("search.today"),
        1 => tr("search.yesterday"),
        2..=7 => tr("search.last_7_days"),
        8..=30 => tr("search.last_30_days"),
        _ => tr("search.older"),
    }
}

fn edited(ms: i64) -> String {
    let Some(d) = Local.timestamp_millis_opt(ms).single() else {
        return String::new();
    };
    match days_ago(ms) {
        i64::MIN..=0 => crate::i18n::tr_args(
            "search.edited_today_at",
            &[("n0", d.format("%H:%M").to_string())],
        ),
        1 => crate::i18n::tr_args(
            "search.edited_yesterday_at",
            &[("n0", d.format("%H:%M").to_string())],
        ),
        _ => crate::i18n::tr_args(
            "search.edited_on",
            &[("n0", d.format("%d/%m/%Y").to_string())],
        ),
    }
}

/// Trozo de texto alrededor de la coincidencia.
fn snippet(text: &str, q: &str) -> String {
    let flat = text.replace('\n', " ");
    let lower = flat.to_lowercase();
    let pos = if lower.len() == flat.len() {
        lower.find(q).unwrap_or(0)
    } else {
        0
    };
    let mut start = pos.saturating_sub(40);
    while !flat.is_char_boundary(start) {
        start -= 1;
    }
    let s: String = flat[start..].chars().take(120).collect();
    if start > 0 {
        format!("…{}", s.trim_start())
    } else {
        s
    }
}

/// ¿Coincide? Devuelve (rango, trozo del contenido).
fn matches<'a>(
    title: &str,
    body: impl Iterator<Item = &'a str>,
    q: &str,
    title_only: bool,
) -> Option<(u8, Option<String>)> {
    if q.is_empty() {
        return Some((1, None));
    }
    if title.to_lowercase().contains(q) {
        return Some((0, None));
    }
    if title_only {
        return None;
    }
    for t in body {
        if t.to_lowercase().contains(q) {
            return Some((1, Some(snippet(t, q))));
        }
    }
    None
}

/// Página donde está insertada cada base (para su ruta y el filtro «En»).
fn db_homes(ws: &Workspace) -> HashMap<Id, Id> {
    let mut out = HashMap::new();
    for n in ws.notes.values().filter(|n| !n.trashed) {
        for b in &n.blocks {
            if b.kind == BlockKind::Database
                && let Some(d) = b.target
            {
                out.entry(d).or_insert(n.id);
            }
        }
    }
    out
}

fn note_path(ws: &Workspace, id: Id, include_self: bool) -> Vec<String> {
    let mut crumbs = ws.breadcrumb(id);
    if !include_self {
        crumbs.pop();
    }
    crumbs
        .iter()
        .filter_map(|c| ws.notes.get(c))
        .map(|n| n.display_title().to_string())
        .collect()
}

fn collect(ws: &Workspace, q: &Quick) -> Vec<Item> {
    let ql = q.query.trim().to_lowercase();
    let homes = db_homes(ws);
    let within_note = |id: Id| q.within.is_none_or(|w| ws.breadcrumb(id).contains(&w));
    let within_db = |d: Id| {
        q.within.is_none_or(|w| {
            d == w
                || homes
                    .get(&d)
                    .is_some_and(|h| ws.breadcrumb(*h).contains(&w))
        })
    };
    let max_days = q.when.max_days();
    let mut out = vec![];

    if matches!(q.kind, Kind::All | Kind::Pages) {
        for n in ws.notes.values().filter(|n| !n.trashed) {
            if !within_note(n.id) || days_ago(n.updated) > max_days {
                continue;
            }
            let body = n.blocks.iter().map(|b| b.text.as_str());
            if let Some((rank, snip)) = matches(&n.title, body, &ql, q.title_only) {
                out.push(Item {
                    hit: Hit::Note(n.id),
                    icon: n.icon.clone(),
                    title: n.display_title().to_string(),
                    path: note_path(ws, n.id, false).join(" / "),
                    snippet: snip,
                    updated: n.updated,
                    rank,
                });
            }
        }
    }
    for d in &ws.db_order {
        let Some(db) = ws.databases.get(d) else {
            continue;
        };
        if !within_db(db.id) {
            continue;
        }
        let db_path = match homes.get(&db.id) {
            Some(h) => note_path(ws, *h, true).join(" / "),
            None => tr("search.databases").to_string(),
        };
        if matches!(q.kind, Kind::All | Kind::Dbs) && days_ago(db.updated) <= max_days {
            let body = std::iter::once(db.description.as_str());
            if let Some((rank, snip)) = matches(&db.name, body, &ql, q.title_only) {
                out.push(Item {
                    hit: Hit::Db(db.id),
                    icon: db.icon.clone(),
                    title: db.display_name().to_string(),
                    path: db_path.clone(),
                    snippet: snip,
                    updated: db.updated,
                    rank,
                });
            }
        }
        if matches!(q.kind, Kind::All | Kind::Rows) {
            let row_path = if db_path == tr("search.databases") {
                db.display_name().to_string()
            } else {
                format!("{db_path} / {}", db.display_name())
            };
            for row in &db.rows {
                let updated = if row.updated == 0 {
                    row.created
                } else {
                    row.updated
                };
                if days_ago(updated) > max_days {
                    continue;
                }
                let title = db.row_title(row);
                let cells: Vec<String> = row.cells.values().map(|c| c.as_text()).collect();
                let body = row
                    .blocks
                    .iter()
                    .map(|b| b.text.as_str())
                    .chain(cells.iter().map(String::as_str));
                if let Some((rank, snip)) = matches(&title, body, &ql, q.title_only) {
                    out.push(Item {
                        hit: Hit::Row(db.id, row.id),
                        icon: if row.icon.is_empty() {
                            "📄".into()
                        } else {
                            row.icon.clone()
                        },
                        title,
                        path: row_path.clone(),
                        snippet: snip,
                        updated,
                        rank,
                    });
                }
            }
        }
    }
    out.sort_by(|a, b| a.rank.cmp(&b.rank).then(b.updated.cmp(&a.updated)));
    out.truncate(80);
    out
}

/// Texto con la coincidencia resaltada, en una sola línea con «…» si no cabe.
fn highlight(text: &str, q: &str, font: FontId, color: Color32, width: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    let fmt = |bg: Color32| TextFormat {
        font_id: font.clone(),
        color,
        background: bg,
        ..Default::default()
    };
    let hl = Color32::from_rgba_unmultiplied(0xF5, 0xC5, 0x18, 70);
    let lower = text.to_lowercase();
    let mut i = 0;
    if !q.is_empty() && lower.len() == text.len() {
        while let Some(f) = lower[i..].find(q) {
            let (a, b) = (i + f, i + f + q.len());
            if !text.is_char_boundary(a) || !text.is_char_boundary(b) {
                break;
            }
            job.append(&text[i..a], 0.0, fmt(Color32::TRANSPARENT));
            job.append(&text[a..b], 0.0, fmt(hl));
            i = b;
        }
    }
    job.append(&text[i..], 0.0, fmt(Color32::TRANSPARENT));
    job.wrap.max_width = width;
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    job
}

/// Botón de filtro con forma de píldora; resaltado si el filtro está activo.
fn chip(
    ui: &mut Ui,
    icon: egui::ImageSource<'static>,
    label: &str,
    active: bool,
    add: impl FnOnce(&mut Ui),
) {
    let p = pal();
    let c = if active { p.accent } else { p.muted };
    let btn = egui::Button::image_and_text(
        icons::img(icon, 13.0, c),
        RichText::new(format!("{label}  ▾"))
            .size(12.5)
            .family(theme::medium())
            .color(c),
    )
    .fill(if active {
        p.accent.gamma_multiply(0.12)
    } else {
        Color32::TRANSPARENT
    })
    .stroke(Stroke::new(
        1.0,
        if active {
            p.accent.gamma_multiply(0.5)
        } else {
            p.border
        },
    ))
    .corner_radius(14)
    .min_size(Vec2::new(0.0, 28.0));
    egui::menu::menu_custom_button(ui, btn, |ui| {
        ui.set_min_width(220.0);
        add(ui);
    })
    .response
    .on_hover_cursor(CursorIcon::PointingHand);
}

/// Opción de menú con marca de selección.
fn pick(ui: &mut Ui, icon: &str, text: &str, on: bool) -> bool {
    let p = pal();
    let (rect, r) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::click());
    if r.hovered() {
        ui.painter().rect_filled(rect, 6.0, p.selected);
    }
    let mut x = rect.left() + 10.0;
    if !icon.is_empty() {
        emoji::paint_icon(
            ui,
            Rect::from_center_size(egui::pos2(x + 8.0, rect.center().y), Vec2::splat(16.0)),
            icon,
            14.0,
        );
        x += 24.0;
    }
    let g = ui.painter().layout(
        text.to_string(),
        FontId::new(13.0, theme::medium()),
        p.text,
        rect.width() - (x - rect.left()) - 30.0,
    );
    ui.painter()
        .galley(egui::pos2(x, rect.center().y - g.size().y / 2.0), g, p.text);
    if on {
        icons::paint(
            ui,
            icons::check(),
            Rect::from_center_size(
                egui::pos2(rect.right() - 16.0, rect.center().y),
                Vec2::splat(14.0),
            ),
            p.accent,
        );
    }
    let clicked = r.on_hover_cursor(CursorIcon::PointingHand).clicked();
    if clicked {
        ui.close_menu();
    }
    clicked
}

fn filters(ui: &mut Ui, ws: &Workspace, q: &mut Quick) -> bool {
    let p = pal();
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        // Solo título: interruptor directo.
        let on = q.title_only;
        let btn = egui::Button::image_and_text(
            icons::img(icons::type_(), 13.0, if on { p.accent } else { p.muted }),
            RichText::new(tr("search.title_only"))
                .size(12.5)
                .family(theme::medium())
                .color(if on { p.accent } else { p.muted }),
        )
        .fill(if on {
            p.accent.gamma_multiply(0.12)
        } else {
            Color32::TRANSPARENT
        })
        .stroke(Stroke::new(
            1.0,
            if on {
                p.accent.gamma_multiply(0.5)
            } else {
                p.border
            },
        ))
        .corner_radius(14)
        .min_size(Vec2::new(0.0, 28.0));
        if ui
            .add(btn)
            .on_hover_cursor(CursorIcon::PointingHand)
            .clicked()
        {
            q.title_only = !q.title_only;
            changed = true;
        }

        let kind_label = if q.kind == Kind::All {
            tr("search.type").to_string()
        } else {
            q.kind.label().to_string()
        };
        chip(
            ui,
            icons::layout_grid(),
            &kind_label,
            q.kind != Kind::All,
            |ui| {
                for k in Kind::ALL {
                    if pick(ui, "", k.label(), q.kind == k) {
                        q.kind = k;
                        changed = true;
                    }
                }
            },
        );

        let in_label = match q.within {
            None => tr("search.in").to_string(),
            Some(w) => ws
                .notes
                .get(&w)
                .map(|n| n.display_title().to_string())
                .or_else(|| ws.databases.get(&w).map(|d| d.display_name().to_string()))
                .map(|s| crate::i18n::tr_args("search.in_2", &[("s", s.to_string())]))
                .unwrap_or_else(|| tr("search.in").into()),
        };
        chip(
            ui,
            icons::file_text(),
            &in_label,
            q.within.is_some(),
            |ui| {
                if pick(ui, "", tr("search.anywhere"), q.within.is_none()) {
                    q.within = None;
                    changed = true;
                }
                ui.separator();
                egui::ScrollArea::vertical()
                    .max_height(320.0)
                    .show(ui, |ui| {
                        ui.label(RichText::new(tr("search.pages")).size(11.5).color(p.faint));
                        for id in &ws.root_order {
                            if let Some(n) = ws.notes.get(id).filter(|n| !n.trashed)
                                && pick(ui, &n.icon, n.display_title(), q.within == Some(*id))
                            {
                                q.within = Some(*id);
                                changed = true;
                            }
                        }
                        if !ws.db_order.is_empty() {
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(tr("search.databases"))
                                    .size(11.5)
                                    .color(p.faint),
                            );
                        }
                        for id in &ws.db_order {
                            if let Some(d) = ws.databases.get(id)
                                && pick(ui, &d.icon, d.display_name(), q.within == Some(*id))
                            {
                                q.within = Some(*id);
                                changed = true;
                            }
                        }
                    });
            },
        );

        let when_label = if q.when == When::Any {
            tr("search.date").to_string()
        } else {
            q.when.label().to_string()
        };
        chip(
            ui,
            icons::calendar(),
            &when_label,
            q.when != When::Any,
            |ui| {
                for w in When::ALL {
                    if pick(ui, "", w.label(), q.when == w) {
                        q.when = w;
                        changed = true;
                    }
                }
            },
        );

        let any = q.title_only || q.kind != Kind::All || q.within.is_some() || q.when != When::Any;
        if any
            && ui
                .add(
                    egui::Button::new(
                        RichText::new(tr("search.clear_filters"))
                            .size(12.5)
                            .color(p.faint),
                    )
                    .frame(false),
                )
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
        {
            q.title_only = false;
            q.kind = Kind::All;
            q.within = None;
            q.when = When::Any;
            changed = true;
        }
    });
    changed
}

/// Texto con formato en línea (negrita, cursiva…) sin mostrar los marcadores.
fn md(ui: &mut Ui, text: &str, size: f32, color: Color32) {
    let st = crate::markdown::Style {
        size,
        family: egui::FontFamily::Proportional,
        bold_family: theme::semibold(),
        color,
        strike_all: false,
        mono: false,
    };
    let mut job = crate::markdown::job(text, &st, false, &pal());
    job.wrap.max_width = ui.available_width();
    ui.add(egui::Label::new(job).wrap());
}

/// Vista previa reducida de los bloques de una página.
fn mini_blocks(ui: &mut Ui, ws: &Workspace, blocks: &[Block], assets: &Path) {
    let p = pal();
    let mut n = 0;
    for b in blocks.iter().take(40) {
        if b.kind == BlockKind::Paragraph && b.text.trim().is_empty() {
            continue;
        }
        n = if b.kind == BlockKind::Numbered {
            n + 1
        } else {
            0
        };
        ui.horizontal_top(|ui| {
            ui.add_space(b.depth as f32 * 16.0);
            ui.spacing_mut().item_spacing.x = 6.0;
            match b.kind {
                BlockKind::H1 => {
                    ui.label(RichText::new(&b.text).size(19.0).family(theme::bold()));
                }
                BlockKind::H2 => {
                    ui.label(RichText::new(&b.text).size(16.5).family(theme::semibold()));
                }
                BlockKind::H3 => {
                    ui.label(RichText::new(&b.text).size(14.5).family(theme::semibold()));
                }
                BlockKind::Bullet | BlockKind::Toggle => {
                    ui.label(
                        RichText::new(if b.kind == BlockKind::Bullet {
                            "•"
                        } else {
                            "▸"
                        })
                        .color(p.muted),
                    );
                    md(ui, &b.text, 13.0, p.text);
                }
                BlockKind::Numbered => {
                    ui.label(RichText::new(format!("{n}.")).size(13.0).color(p.muted));
                    md(ui, &b.text, 13.0, p.text);
                }
                BlockKind::Todo => {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                    let r = Rect::from_center_size(r.center(), Vec2::splat(13.0));
                    if b.checked {
                        ui.painter().rect_filled(r, 3.0, p.accent);
                        icons::paint(ui, icons::check(), r.shrink(1.5), Color32::WHITE);
                    } else {
                        ui.painter().rect_stroke(
                            r,
                            3.0,
                            Stroke::new(1.3, p.muted),
                            egui::StrokeKind::Inside,
                        );
                    }
                    let t = RichText::new(&b.text)
                        .size(13.0)
                        .color(p.faint)
                        .strikethrough();
                    if b.checked {
                        ui.add(egui::Label::new(t).wrap());
                    } else {
                        md(ui, &b.text, 13.0, p.text);
                    }
                }
                BlockKind::Quote => {
                    let (r, _) = ui.allocate_exact_size(Vec2::new(3.0, 18.0), Sense::hover());
                    ui.painter().rect_filled(r, 1.0, p.text);
                    md(ui, &b.text, 13.0, p.text);
                }
                BlockKind::Callout => {
                    egui::Frame::new()
                        .fill(p.callout_bg)
                        .corner_radius(6)
                        .inner_margin(10)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal_top(|ui| {
                                emoji::icon(
                                    ui,
                                    if b.src.is_empty() { "💡" } else { &b.src },
                                    15.0,
                                    Sense::hover(),
                                );
                                md(ui, &b.text, 13.0, p.text);
                            });
                        });
                }
                BlockKind::Code => {
                    egui::Frame::new()
                        .fill(p.code_bg)
                        .corner_radius(6)
                        .inner_margin(10)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(RichText::new(&b.text).monospace().size(12.0));
                        });
                }
                BlockKind::Divider => {
                    let r = ui.available_rect_before_wrap();
                    ui.painter()
                        .hline(r.x_range(), r.top() + 6.0, Stroke::new(1.0, p.border));
                    ui.add_space(12.0);
                }
                BlockKind::Image => {
                    if !b.src.is_empty() {
                        let uri = format!("file://{}", assets.join(&b.src).display());
                        ui.add(
                            egui::Image::new(uri)
                                .max_height(150.0)
                                .max_width(ui.available_width())
                                .corner_radius(6),
                        );
                    }
                }
                BlockKind::Page => {
                    let (icon, title) = b
                        .target
                        .and_then(|t| ws.notes.get(&t))
                        .map(|n| (n.icon.clone(), n.display_title().to_string()))
                        .unwrap_or(("📄".into(), tr("search.page").into()));
                    emoji::icon(ui, &icon, 14.0, Sense::hover());
                    ui.label(RichText::new(title).size(13.0).underline());
                }
                BlockKind::Database => {
                    let (icon, name) = b
                        .target
                        .and_then(|t| ws.databases.get(&t))
                        .map(|d| (d.icon.clone(), d.display_name().to_string()))
                        .unwrap_or(("🗃".into(), tr("search.database").into()));
                    emoji::icon(ui, &icon, 14.0, Sense::hover());
                    ui.label(RichText::new(name).size(13.0).family(theme::medium()));
                }
                BlockKind::Embed => {
                    ui.add(icons::img(icons::link(), 13.0, p.muted));
                    ui.label(RichText::new(&b.src).size(12.5).color(p.muted));
                }
                BlockKind::Equation => {
                    ui.add(icons::img(icons::sigma(), 13.0, p.muted));
                    ui.label(
                        RichText::new(&b.text)
                            .size(12.5)
                            .family(egui::FontFamily::Monospace)
                            .color(p.muted),
                    );
                }
                BlockKind::Board => {
                    ui.add(icons::img(icons::frame(), 13.0, p.muted));
                    let n = b.board.as_ref().map_or(0, |x| x.elements.len());
                    ui.label(
                        RichText::new(crate::i18n::tr_n_args("search.board_items", n, &[]))
                            .size(12.5)
                            .color(p.muted),
                    );
                }
                BlockKind::Button => {
                    ui.add(icons::img(icons::button_click(), 13.0, p.muted));
                    let l = b.button.as_ref().map_or("", |c| c.label.as_str());
                    ui.label(RichText::new(l).size(12.5).color(p.muted));
                }
                BlockKind::Paragraph => {
                    md(ui, &b.text, 13.0, p.text);
                }
            }
        });
    }
}

fn preview(ui: &mut Ui, ws: &Workspace, hit: Hit, assets: &Path) {
    let p = pal();
    let (cover, icon, title, updated): (Option<Cover>, String, String, i64) = match hit {
        Hit::Note(id) => {
            let Some(n) = ws.notes.get(&id) else { return };
            (
                n.cover.clone(),
                n.icon.clone(),
                n.display_title().to_string(),
                n.updated,
            )
        }
        Hit::Db(id) => {
            let Some(d) = ws.databases.get(&id) else {
                return;
            };
            (
                None,
                d.icon.clone(),
                d.display_name().to_string(),
                d.updated,
            )
        }
        Hit::Row(d, r) => {
            let Some(db) = ws.databases.get(&d) else {
                return;
            };
            let Some(row) = db.rows.iter().find(|x| x.id == r) else {
                return;
            };
            (
                row.cover.clone(),
                if row.icon.is_empty() {
                    "📄".into()
                } else {
                    row.icon.clone()
                },
                db.row_title(row),
                if row.updated == 0 {
                    row.created
                } else {
                    row.updated
                },
            )
        }
    };
    if let Some(c) = &cover {
        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 96.0), Sense::hover());
        paint_cover(ui, r, c, assets, CornerRadius::same(8));
        ui.add_space(-26.0);
    }
    ui.horizontal(|ui| {
        ui.add_space(2.0);
        let icon = if icon.is_empty() { "📄" } else { &icon };
        emoji::icon(ui, icon, 34.0, Sense::hover());
    });
    ui.add_space(4.0);
    ui.add(egui::Label::new(RichText::new(title).size(22.0).family(theme::bold())).wrap());
    ui.label(RichText::new(edited(updated)).size(11.5).color(p.faint));
    ui.add_space(10.0);

    match hit {
        Hit::Note(id) => {
            if let Some(n) = ws.notes.get(&id) {
                mini_blocks(ui, ws, &n.blocks, assets);
                if !n.children.is_empty() {
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(crate::i18n::tr_n_args(
                            "search.subpages",
                            n.children.len(),
                            &[],
                        ))
                        .size(11.5)
                        .color(p.faint),
                    );
                }
            }
        }
        Hit::Db(id) => {
            let Some(d) = ws.databases.get(&id) else {
                return;
            };
            if !d.description.is_empty() {
                ui.label(RichText::new(&d.description).size(13.0).color(p.muted));
                ui.add_space(6.0);
            }
            ui.label(
                RichText::new(format!(
                    "{} · {} · {}",
                    crate::i18n::tr_n("count.entries", d.rows.len()),
                    crate::i18n::tr_n("count.properties", d.columns.len()),
                    crate::i18n::tr_n("count.views", d.views.len())
                ))
                .size(12.0)
                .color(p.muted),
            );
            ui.add_space(8.0);
            for row in d.rows.iter().take(10) {
                ui.horizontal(|ui| {
                    let i = if row.icon.is_empty() {
                        "📄"
                    } else {
                        &row.icon
                    };
                    emoji::icon(ui, i, 13.0, Sense::hover());
                    ui.label(RichText::new(d.row_title(row)).size(13.0));
                });
                let r = ui.available_rect_before_wrap();
                ui.painter()
                    .hline(r.x_range(), r.top() + 1.0, Stroke::new(1.0, p.border));
                ui.add_space(4.0);
            }
            if d.rows.len() > 10 {
                ui.label(
                    RichText::new(crate::i18n::tr_args(
                        "search.and_more",
                        &[("n0", (d.rows.len() - 10).to_string())],
                    ))
                    .size(12.0)
                    .color(p.faint),
                );
            }
        }
        Hit::Row(d, r) => {
            let Some(db) = ws.databases.get(&d) else {
                return;
            };
            let Some(row) = db.rows.iter().find(|x| x.id == r) else {
                return;
            };
            let props: Vec<(String, String)> = db
                .columns
                .iter()
                .skip(1)
                .filter_map(|c| {
                    let v = row.cells.get(&c.id)?.as_text();
                    (!v.trim().is_empty()).then(|| (c.name.clone(), v))
                })
                .take(6)
                .collect();
            if !props.is_empty() {
                egui::Grid::new(("search-props", r))
                    .num_columns(2)
                    .spacing([14.0, 6.0])
                    .show(ui, |ui| {
                        for (k, v) in props {
                            ui.label(RichText::new(k).size(12.5).color(p.muted));
                            ui.label(RichText::new(v).size(12.5));
                            ui.end_row();
                        }
                    });
                ui.add_space(8.0);
                let rr = ui.available_rect_before_wrap();
                ui.painter()
                    .hline(rr.x_range(), rr.top(), Stroke::new(1.0, p.border));
                ui.add_space(10.0);
            }
            if row
                .blocks
                .iter()
                .all(|b| b.text.trim().is_empty() && b.kind.is_text())
            {
                ui.label(
                    RichText::new(tr("search.empty_page"))
                        .size(12.5)
                        .color(p.faint),
                );
            } else {
                mini_blocks(ui, ws, &row.blocks, assets);
            }
        }
    }
}

enum Line {
    Header(&'static str),
    Entry(usize),
    Create,
}

pub fn show(ctx: &egui::Context, ws: &Workspace, q: &mut Quick, assets: &Path) -> Out {
    let p = pal();
    let items = collect(ws, q);
    let ql = q.query.trim().to_lowercase();
    let can_create = !q.query.trim().is_empty();
    let total = items.len() + can_create as usize;
    q.sel = q.sel.min(total.saturating_sub(1));

    let mut out = Out::Keep;
    if key(ctx, Key::ArrowDown) && total > 0 {
        q.sel = (q.sel + 1) % total;
        q.scroll = true;
    }
    if key(ctx, Key::ArrowUp) && total > 0 {
        q.sel = (q.sel + total - 1) % total;
        q.scroll = true;
    }
    if key(ctx, Key::Enter) {
        out = match items.get(q.sel) {
            Some(it) => Out::Open(it.hit),
            None if can_create => Out::Create(q.query.trim().to_string()),
            None => Out::Keep,
        };
    }

    // Líneas de la lista: primero las mejores coincidencias, luego por fecha.
    let mut lines = vec![];
    let mut last: Option<&'static str> = None;
    for (k, it) in items.iter().enumerate() {
        let g = if !ql.is_empty() && it.rank == 0 {
            tr("search.best_matches")
        } else {
            bucket(it.updated)
        };
        if last != Some(g) {
            lines.push(Line::Header(g));
            last = Some(g);
        }
        lines.push(Line::Entry(k));
    }
    if can_create {
        lines.push(Line::Create);
    }

    let screen = ctx.screen_rect();
    let size = Vec2::new(
        (screen.width() - 80.0).min(940.0),
        (screen.height() - 100.0).min(600.0),
    );
    let frame = egui::Frame::new()
        .fill(p.bg)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(12)
        .shadow(egui::Shadow {
            offset: [0, 12],
            blur: 40,
            spread: 0,
            color: Color32::from_black_alpha(70),
        });
    let pointer_moved = ctx.input(|i| i.pointer.delta() != Vec2::ZERO);
    let modal = egui::Modal::new(egui::Id::new("quick"))
        .frame(frame)
        .backdrop_color(Color32::from_black_alpha(90))
        .show(ctx, |ui| {
            ui.set_width(size.x);
            ui.set_height(size.y);
            let full = ui.max_rect();
            let top = Rect::from_min_size(full.min, Vec2::new(size.x, 56.0));
            let chips = Rect::from_min_size(top.left_bottom(), Vec2::new(size.x, 44.0));
            let foot = Rect::from_min_max(full.left_bottom() - Vec2::new(0.0, 36.0), full.max);
            let body = Rect::from_min_max(chips.left_bottom(), foot.right_top());
            let split = body.left() + (size.x * 0.5).max(340.0);
            let list = Rect::from_min_max(body.min, egui::pos2(split, body.bottom()));
            let side = Rect::from_min_max(egui::pos2(split, body.top()), body.max);

            // Búsqueda.
            ui.scope_builder(
                UiBuilder::new().max_rect(top.shrink2(Vec2::new(18.0, 0.0))),
                |ui| {
                    ui.horizontal_centered(|ui| {
                        ui.add(icons::img(icons::search(), 18.0, p.muted));
                        ui.add_space(4.0);
                        let r = ui.add(
                            egui::TextEdit::singleline(&mut q.query)
                                .hint_text(tr("search.search_or_ask_a_question"))
                                .font(FontId::proportional(18.0))
                                .frame(false)
                                .desired_width(ui.available_width() - 40.0),
                        );
                        if !ctx.memory(|m| m.any_popup_open()) {
                            r.request_focus();
                        }
                        if r.changed() {
                            q.sel = 0;
                            q.scroll = true;
                        }
                        if !q.query.is_empty()
                            && icons::button(ui, icons::x(), 15.0, p.faint)
                                .on_hover_text(tr("search.clear"))
                                .clicked()
                        {
                            q.query.clear();
                        }
                    });
                },
            );
            ui.scope_builder(
                UiBuilder::new().max_rect(chips.shrink2(Vec2::new(16.0, 6.0))),
                |ui| {
                    if filters(ui, ws, q) {
                        q.sel = 0;
                    }
                },
            );
            ui.painter()
                .hline(full.x_range(), chips.bottom(), Stroke::new(1.0, p.border));

            // Resultados.
            ui.scope_builder(
                UiBuilder::new().max_rect(list.shrink2(Vec2::new(8.0, 6.0))),
                |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("quick-list")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            if lines.is_empty() {
                                ui.add_space(60.0);
                                ui.vertical_centered(|ui| {
                                    ui.add(icons::img(icons::search(), 28.0, p.faint));
                                    ui.add_space(8.0);
                                    ui.label(
                                        RichText::new(tr("search.no_results"))
                                            .size(14.0)
                                            .color(p.muted),
                                    );
                                    ui.label(
                                        RichText::new(tr("search.try_other_words_or_remove"))
                                            .size(12.0)
                                            .color(p.faint),
                                    );
                                });
                            }
                            for line in &lines {
                                match line {
                                    Line::Header(g) => {
                                        ui.add_space(6.0);
                                        let (r, _) = ui.allocate_exact_size(
                                            Vec2::new(ui.available_width(), 24.0),
                                            Sense::hover(),
                                        );
                                        ui.painter().text(
                                            egui::pos2(r.left() + 10.0, r.center().y),
                                            Align2::LEFT_CENTER,
                                            *g,
                                            FontId::new(11.5, theme::semibold()),
                                            p.faint,
                                        );
                                    }
                                    Line::Entry(k) => {
                                        let it = &items[*k];
                                        let h = if it.snippet.is_some() { 52.0 } else { 38.0 };
                                        let (rect, r) = ui.allocate_exact_size(
                                            Vec2::new(ui.available_width(), h),
                                            Sense::click(),
                                        );
                                        if r.hovered() && pointer_moved {
                                            q.sel = *k;
                                        }
                                        let selected = *k == q.sel;
                                        if selected {
                                            ui.painter().rect_filled(rect, 6.0, p.selected);
                                            if q.scroll {
                                                r.scroll_to_me(None);
                                            }
                                        }
                                        let icon =
                                            if it.icon.is_empty() { "📄" } else { &it.icon };
                                        let cy = rect.top() + 19.0;
                                        emoji::paint_icon(
                                            ui,
                                            Rect::from_center_size(
                                                egui::pos2(rect.left() + 20.0, cy),
                                                Vec2::splat(18.0),
                                            ),
                                            icon,
                                            16.0,
                                        );
                                        let tx = rect.left() + 40.0;
                                        let w =
                                            rect.right() - tx - if selected { 34.0 } else { 10.0 };
                                        // Título — ruta, en una línea.
                                        let mut job = highlight(
                                            &it.title,
                                            &ql,
                                            FontId::new(14.0, theme::medium()),
                                            p.text,
                                            w,
                                        );
                                        if !it.path.is_empty() {
                                            job.append(
                                                &format!("  —  {}", it.path),
                                                0.0,
                                                TextFormat {
                                                    font_id: FontId::proportional(12.0),
                                                    color: p.faint,
                                                    valign: egui::Align::Center,
                                                    ..Default::default()
                                                },
                                            );
                                        }
                                        let g = ui.painter().layout_job(job);
                                        ui.painter().galley(
                                            egui::pos2(tx, cy - g.size().y / 2.0),
                                            g,
                                            p.text,
                                        );
                                        if let Some(s) = &it.snippet {
                                            let g = ui.painter().layout_job(highlight(
                                                s,
                                                &ql,
                                                FontId::proportional(12.0),
                                                p.muted,
                                                w,
                                            ));
                                            ui.painter().galley(
                                                egui::pos2(tx, cy + 11.0),
                                                g,
                                                p.muted,
                                            );
                                        }
                                        if selected {
                                            icons::paint(
                                                ui,
                                                icons::corner_down_left(),
                                                Rect::from_center_size(
                                                    egui::pos2(rect.right() - 18.0, cy),
                                                    Vec2::splat(14.0),
                                                ),
                                                p.faint,
                                            );
                                        }
                                        if r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                            out = Out::Open(it.hit);
                                        }
                                    }
                                    Line::Create => {
                                        ui.add_space(6.0);
                                        let k = items.len();
                                        let (rect, r) = ui.allocate_exact_size(
                                            Vec2::new(ui.available_width(), 36.0),
                                            Sense::click(),
                                        );
                                        if r.hovered() && pointer_moved {
                                            q.sel = k;
                                        }
                                        if q.sel == k {
                                            ui.painter().rect_filled(rect, 6.0, p.selected);
                                            if q.scroll {
                                                r.scroll_to_me(None);
                                            }
                                        }
                                        icons::paint(
                                            ui,
                                            icons::plus(),
                                            Rect::from_center_size(
                                                egui::pos2(rect.left() + 20.0, rect.center().y),
                                                Vec2::splat(16.0),
                                            ),
                                            p.muted,
                                        );
                                        ui.painter().text(
                                            egui::pos2(rect.left() + 40.0, rect.center().y),
                                            Align2::LEFT_CENTER,
                                            crate::i18n::tr_args(
                                                "search.new_page",
                                                &[("n0", q.query.trim().to_string())],
                                            ),
                                            FontId::new(13.5, theme::medium()),
                                            p.muted,
                                        );
                                        if r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                            out = Out::Create(q.query.trim().to_string());
                                        }
                                    }
                                }
                            }
                            ui.add_space(8.0);
                        });
                },
            );
            q.scroll = false;

            // Vista previa.
            ui.painter().rect_filled(
                side,
                CornerRadius::ZERO,
                p.sidebar.lerp_to_gamma(p.bg, 0.35),
            );
            ui.painter()
                .vline(side.left(), side.y_range(), Stroke::new(1.0, p.border));
            ui.scope_builder(
                UiBuilder::new().max_rect(side.shrink2(Vec2::new(26.0, 20.0))),
                |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt(("quick-preview", q.sel))
                        .auto_shrink([false, false])
                        .show(ui, |ui| match items.get(q.sel) {
                            Some(it) => {
                                if !it.path.is_empty() {
                                    ui.label(RichText::new(&it.path).size(11.5).color(p.faint));
                                    ui.add_space(8.0);
                                }
                                preview(ui, ws, it.hit, assets);
                            }
                            None => {
                                ui.add_space(size.y * 0.25);
                                ui.vertical_centered(|ui| {
                                    ui.add(icons::img(icons::file_text(), 30.0, p.faint));
                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new(if can_create && q.sel == items.len() {
                                            tr("search.create_a_new_page_with")
                                        } else {
                                            tr("search.select_a_result_to_preview")
                                        })
                                        .size(12.5)
                                        .color(p.faint),
                                    );
                                });
                            }
                        });
                },
            );

            // Pie con atajos.
            ui.painter()
                .hline(full.x_range(), foot.top(), Stroke::new(1.0, p.border));
            let hints = [
                ("↑↓", tr("search.navigate")),
                ("↵", tr("search.open")),
                ("Esc", tr("search.close")),
            ];
            let mut x = foot.left() + 18.0;
            for (k, label) in hints {
                let g = ui.painter().layout_no_wrap(
                    k.into(),
                    FontId::new(11.0, theme::medium()),
                    p.muted,
                );
                let kr = Rect::from_min_size(
                    egui::pos2(x, foot.center().y - 10.0),
                    Vec2::new(g.size().x + 12.0, 20.0),
                );
                ui.painter().rect(
                    kr,
                    4.0,
                    p.selected,
                    Stroke::new(1.0, p.border),
                    egui::StrokeKind::Inside,
                );
                ui.painter()
                    .galley(kr.center() - g.size() / 2.0, g, p.muted);
                let t = ui.painter().text(
                    egui::pos2(kr.right() + 6.0, foot.center().y),
                    Align2::LEFT_CENTER,
                    label,
                    FontId::proportional(12.0),
                    p.faint,
                );
                x = t.right() + 18.0;
            }
            ui.painter().text(
                egui::pos2(foot.right() - 18.0, foot.center().y),
                Align2::RIGHT_CENTER,
                crate::i18n::tr_n_args("search.results", (items.len()) as usize, &[]),
                FontId::proportional(12.0),
                p.faint,
            );
        });
    if matches!(out, Out::Keep) && modal.should_close() {
        out = Out::Close;
    }
    out
}

fn key(ctx: &egui::Context, k: Key) -> bool {
    ctx.input_mut(|i| {
        i.modifiers.matches_exact(Modifiers::NONE) && i.consume_key(Modifiers::NONE, k)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snippet_handles_accents_and_edges() {
        assert_eq!(snippet("hola mundo", "mundo"), "hola mundo");
        let long = format!("{}clave final", "á".repeat(60));
        let s = snippet(&long, "clave");
        assert!(s.contains("clave"));
        let s = snippet(&format!("{}clave", "x".repeat(80)), "clave");
        assert!(s.starts_with('…') && s.ends_with("clave"));
    }

    #[test]
    fn title_beats_content() {
        let body = ["nada", "algo con perro"];
        assert_eq!(
            matches("Perro", body.into_iter(), "perro", false)
                .unwrap()
                .0,
            0
        );
        let m = matches("Gato", body.into_iter(), "perro", false).unwrap();
        assert_eq!(m.0, 1);
        assert!(m.1.unwrap().contains("perro"));
        assert!(matches("Gato", body.into_iter(), "perro", true).is_none());
    }
}
