//! Barra superior, inicio (dashboard), lista de bases de datos y papelera,
//! con el mismo aspecto que la versión React (shadcn/zinc).

use crate::Route;
use crate::emoji;
use crate::i18n::tr;
use crate::icons;
use crate::sidebar::Ev;
use crate::theme::{self, pal};
use eframe::egui::{
    self, Align2, CursorIcon, FontId, Layout, Rect, RichText, Sense, Stroke, Ui, Vec2,
};
use pulsar_core::{BlockKind, Id, Workspace};

/// Barra superior: botón de barra lateral (si está oculta), buscador y acciones.
/// Con el puente de ytm-rs activo, el mini reproductor ocupa el sitio del botón de tema.
pub fn header(
    ui: &mut Ui,
    ws: &Workspace,
    sidebar_hidden: bool,
    player: Option<&crate::ytm::Bridge>,
) -> Vec<Ev> {
    let p = pal();
    let mut ev = vec![];
    let full = ui.max_rect();
    ui.painter()
        .hline(full.x_range(), full.bottom(), Stroke::new(1.0, p.border));
    ui.horizontal_centered(|ui| {
        if sidebar_hidden {
            let r = icons::button(ui, icons::panel_open(), 16.0, p.muted)
                .on_hover_text(tr("views.pin_sidebar_ctrl"));
            if r.hovered() {
                ev.push(Ev::PeekSidebar);
            }
            if r.clicked() {
                ev.push(Ev::ShowSidebar);
            }
        }
        // Buscador (input falso que abre la búsqueda rápida).
        let w = 380.0f32.min(ui.available_width() - 120.0).max(160.0);
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 36.0), Sense::click());
        let resp = resp.on_hover_cursor(CursorIcon::Text);
        ui.painter().rect(
            rect,
            6.0,
            if resp.hovered() { p.hover } else { p.bg },
            Stroke::new(1.0, p.border),
            egui::StrokeKind::Inside,
        );
        icons::paint(
            ui,
            icons::search(),
            Rect::from_center_size(
                egui::pos2(rect.left() + 18.0, rect.center().y),
                Vec2::splat(15.0),
            ),
            p.muted,
        );
        ui.painter().text(
            egui::pos2(rect.left() + 34.0, rect.center().y),
            Align2::LEFT_CENTER,
            tr("views.search"),
            FontId::proportional(13.5),
            p.muted,
        );
        let kbd = Rect::from_min_size(
            egui::pos2(rect.right() - 52.0, rect.center().y - 10.0),
            Vec2::new(44.0, 20.0),
        );
        ui.painter().rect(
            kbd,
            4.0,
            p.hover,
            Stroke::new(1.0, p.border),
            egui::StrokeKind::Inside,
        );
        ui.painter().text(
            kbd.center(),
            Align2::CENTER_CENTER,
            "Ctrl K",
            FontId::new(10.5, theme::medium()),
            p.muted,
        );
        if resp.clicked() {
            ev.push(Ev::Search);
        }

        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            // Avatar.
            let (r, _) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 16.0, p.selected);
            icons::paint(
                ui,
                icons::user(),
                Rect::from_center_size(r.center(), Vec2::splat(16.0)),
                p.muted,
            );
            match crate::notify::bell(ui, ws) {
                Some(crate::notify::Out::Open(db, row)) => ev.push(Ev::OpenRow(db, row)),
                Some(crate::notify::Out::OpenPage(p)) => ev.push(Ev::Go(crate::Route::Note(p))),
                Some(crate::notify::Out::Dismiss(keys)) => ev.push(Ev::DismissNotices(keys)),
                None => {}
            }
            if let Some(b) = player {
                crate::player::mini(ui, b, &mut ev);
            }
        });
    });
    ev
}

fn centered(ui: &mut Ui, max: f32, add: impl FnOnce(&mut Ui)) {
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let avail = ui.available_width();
            let w = max.min(avail - 64.0).max(280.0);
            ui.horizontal_top(|ui| {
                ui.add_space(((avail - w) / 2.0).max(0.0));
                ui.vertical(|ui| {
                    ui.set_width(w);
                    ui.add_space(32.0);
                    add(ui);
                    ui.add_space(40.0);
                });
            });
        });
}

fn page_title(ui: &mut Ui, title: &str, subtitle: &str) {
    let p = pal();
    ui.vertical(|ui| {
        ui.label(RichText::new(title).font(FontId::new(30.0, theme::bold())));
        ui.label(RichText::new(subtitle).color(p.muted).size(14.5));
    });
}

/// Tarjeta de estadística (Card con título pequeño, icono y número grande).
fn stat(
    ui: &mut Ui,
    w: f32,
    icon: egui::ImageSource<'static>,
    label: &str,
    value: String,
    hint: &str,
) {
    let p = pal();
    theme::card(20).show(ui, |ui| {
        ui.set_width(w - 42.0);
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(label).size(13.5).family(theme::medium()));
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add(icons::img(icon, 15.0, p.muted));
                });
            });
            ui.add_space(4.0);
            ui.label(RichText::new(value).font(FontId::new(26.0, theme::bold())));
            ui.label(RichText::new(hint).size(12.0).color(p.muted));
        });
    });
}

/// Fila clicable con icono emoji, título y texto a la derecha.
fn list_row(ui: &mut Ui, id: egui::Id, icon: &str, title: &str, right: &str) -> egui::Response {
    let p = pal();
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 40.0), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let _ = id;
    if resp.hovered() {
        ui.painter().rect_filled(rect, 6.0, p.hover);
    }
    let icon = if icon.is_empty() { "📄" } else { icon };
    emoji::paint_icon(
        ui,
        Rect::from_center_size(
            egui::pos2(rect.left() + 20.0, rect.center().y),
            Vec2::splat(20.0),
        ),
        icon,
        17.0,
    );
    ui.painter().text(
        egui::pos2(rect.left() + 42.0, rect.center().y),
        Align2::LEFT_CENTER,
        title,
        FontId::new(14.0, theme::medium()),
        p.text,
    );
    ui.painter().text(
        egui::pos2(rect.right() - 12.0, rect.center().y),
        Align2::RIGHT_CENTER,
        right,
        FontId::proportional(12.0),
        p.muted,
    );
    resp
}

fn card_header(ui: &mut Ui, title: &str, desc: &str) {
    let p = pal();
    ui.label(RichText::new(title).font(FontId::new(17.0, theme::semibold())));
    ui.label(RichText::new(desc).size(13.0).color(p.muted));
    ui.add_space(10.0);
}

pub fn dashboard(ui: &mut Ui, ws: &Workspace) -> Vec<Ev> {
    let p = pal();
    let mut ev = vec![];
    centered(ui, 1024.0, |ui| {
        ui.horizontal(|ui| {
            page_title(
                ui,
                tr("views.dashboard"),
                tr("views.welcome_back_to_your_workspace"),
            );
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::primary_button(ui, Some(icons::plus()), tr("views.new_page")).clicked() {
                    ev.push(Ev::NewPage(None));
                }
                if theme::outline_button(ui, Some(icons::database()), tr("views.new_database"))
                    .clicked()
                {
                    ev.push(Ev::NewDatabase);
                }
            });
        });
        ui.add_space(24.0);

        let live: Vec<_> = ws.notes.values().filter(|n| !n.trashed).collect();
        let todos = live
            .iter()
            .flat_map(|n| n.blocks.iter())
            .filter(|b| b.kind == BlockKind::Todo);
        let (done, total) = todos.fold((0, 0), |(d, t), b| (d + b.checked as usize, t + 1));
        let day_ago = pulsar_core::now_ms() - 86_400_000;
        let today = live.iter().filter(|n| n.updated > day_ago).count();
        let w = (ui.available_width() - 3.0 * 16.0) / 4.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            stat(
                ui,
                w,
                icons::file_text(),
                tr("views.total_pages"),
                live.len().to_string(),
                tr("views.in_your_workspace"),
            );
            stat(
                ui,
                w,
                icons::star(),
                tr("views.favorites"),
                live.iter().filter(|n| n.favorite).count().to_string(),
                tr("views.featured_pages"),
            );
            stat(
                ui,
                w,
                icons::database(),
                tr("views.databases"),
                ws.databases.len().to_string(),
                tr("views.tables_boards_and_more"),
            );
            stat(
                ui,
                w,
                icons::activity(),
                tr("views.activity"),
                today.to_string(),
                &crate::i18n::tr_args(
                    "views.edited_today_tasks",
                    &[("done", done.to_string()), ("total", total.to_string())],
                ),
            );
        });

        ui.add_space(24.0);
        let mut recent = live.clone();
        recent.sort_by(|a, b| b.updated.cmp(&a.updated));
        let favs: Vec<_> = recent.iter().filter(|n| n.favorite).copied().collect();
        let full = ui.available_width();
        let (lw, rw) = if favs.is_empty() {
            (full, 0.0)
        } else {
            ((full - 16.0) * 0.62, (full - 16.0) * 0.38)
        };
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            theme::card(20).show(ui, |ui| {
                ui.set_width(lw - 42.0);
                ui.vertical(|ui| {
                    card_header(
                        ui,
                        tr("views.recent_pages"),
                        tr("views.your_recently_edited_pages"),
                    );
                    if recent.is_empty() {
                        ui.label(RichText::new(tr("views.there_are_no_pages_yet")).color(p.muted));
                    }
                    for n in recent.iter().take(8) {
                        if list_row(
                            ui,
                            egui::Id::new(("recent", n.id)),
                            &n.icon,
                            n.display_title(),
                            &theme::ago(n.updated),
                        )
                        .clicked()
                        {
                            ev.push(Ev::Go(Route::Note(n.id)));
                        }
                    }
                });
            });
            if !favs.is_empty() {
                theme::card(20).show(ui, |ui| {
                    ui.set_width(rw - 42.0);
                    ui.vertical(|ui| {
                        card_header(
                            ui,
                            tr("views.favorites"),
                            tr("views.quick_access_to_what_matters"),
                        );
                        for n in favs.iter().take(8) {
                            if list_row(
                                ui,
                                egui::Id::new(("fav", n.id)),
                                &n.icon,
                                n.display_title(),
                                "",
                            )
                            .clicked()
                            {
                                ev.push(Ev::Go(Route::Note(n.id)));
                            }
                        }
                    });
                });
            }
        });
    });
    ev
}

pub fn databases(ui: &mut Ui, ws: &Workspace, confirm_delete: &mut Option<Id>) -> Vec<Ev> {
    let p = pal();
    let mut ev = vec![];
    centered(ui, 1024.0, |ui| {
        ui.horizontal(|ui| {
            ui.set_width(ui.available_width());
            page_title(
                ui,
                tr("views.databases"),
                tr("views.tables_boards_galleries_and_calendars"),
            );
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                let r = theme::primary_button(ui, Some(icons::plus()), tr("views.new_database"));
                if r.hovered() {
                    ui.painter().rect_stroke(
                        r.rect.expand(1.5),
                        8.0,
                        Stroke::new(1.5, egui::Color32::WHITE.gamma_multiply(0.7)),
                        egui::StrokeKind::Outside,
                    );
                }
                if r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    ev.push(Ev::NewDatabase);
                }
            });
        });
        ui.add_space(24.0);
        // Cuadrícula de 3 columnas: la cuarta base pasa a la fila de abajo.
        const COLS: usize = 3;
        let gap = 16.0;
        let cw = (ui.available_width() - (COLS as f32 - 1.0) * gap) / COLS as f32;
        let ids: Vec<Id> = ws
            .db_order
            .iter()
            .copied()
            .filter(|i| ws.databases.contains_key(i))
            .collect();
        ui.spacing_mut().item_spacing.y = gap;
        for chunk in ids.chunks(COLS) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for id in chunk {
                    let db = &ws.databases[id];
                    let hovered = ui
                        .ctx()
                        .read_response(egui::Id::new(("dbcard", *id)))
                        .is_some_and(|r| r.hovered());
                    let r = theme::card(20)
                        .fill(if hovered { p.hover } else { p.card })
                        .show(ui, |ui| {
                            ui.set_width(cw - 42.0);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 6.0;
                                let (ir, _) =
                                    ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                                emoji::paint_icon(ui, ir, &db.icon, 26.0);
                                ui.label(
                                    RichText::new(db.display_name())
                                        .font(FontId::new(15.0, theme::semibold())),
                                );
                                ui.label(
                                    RichText::new(format!(
                                        "{} · {}",
                                        crate::i18n::tr_n("count.rows", db.rows.len()),
                                        crate::i18n::tr_n("count.properties", db.columns.len())
                                    ))
                                    .size(12.5)
                                    .color(p.muted),
                                );
                            });
                        })
                        .response;
                    let resp = ui
                        .interact(r.rect, egui::Id::new(("dbcard", *id)), Sense::click())
                        .on_hover_cursor(CursorIcon::PointingHand);
                    if resp.hovered() {
                        ui.painter().rect_stroke(
                            r.rect,
                            8.0,
                            Stroke::new(1.5, p.accent.gamma_multiply(0.8)),
                            egui::StrokeKind::Inside,
                        );
                    }
                    if resp.clicked() {
                        ev.push(Ev::Go(Route::Database(*id)));
                    }
                    resp.context_menu(|ui| {
                        if icons::menu_item(ui, icons::trash(), tr("views.delete"), Some(p.danger))
                            .clicked()
                        {
                            *confirm_delete = Some(*id);
                            ui.close_menu();
                        }
                    });
                }
            });
        }
        if ws.databases.is_empty() {
            ui.label(RichText::new(tr("views.there_are_no_databases_yet")).color(p.muted));
        }
    });
    ev
}

pub fn trash(ui: &mut Ui, ws: &mut Workspace, confirm_empty: &mut bool) -> Vec<Ev> {
    let p = pal();
    let mut ev = vec![];
    let roots = ws.trash_roots();
    let mut restore = None;
    let mut delete = None;
    centered(ui, 800.0, |ui| {
        ui.horizontal(|ui| {
            page_title(
                ui,
                tr("views.trash"),
                tr("views.deleted_pages_can_be_restored"),
            );
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                if !roots.is_empty()
                    && theme::outline_button(ui, Some(icons::trash()), tr("views.empty_trash"))
                        .clicked()
                {
                    *confirm_empty = true;
                }
            });
        });
        ui.add_space(20.0);
        theme::card(12).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical(|ui| {
                if roots.is_empty() {
                    ui.vertical_centered(|ui| {
                        ui.add_space(24.0);
                        ui.add(icons::img(icons::trash(), 28.0, p.faint));
                        ui.label(RichText::new(tr("views.the_trash_is_empty")).color(p.muted));
                        ui.add_space(24.0);
                    });
                }
                for id in &roots {
                    let Some(n) = ws.notes.get(id) else { continue };
                    ui.horizontal(|ui| {
                        let icon = if n.icon.is_empty() {
                            "📄"
                        } else {
                            n.icon.as_str()
                        };
                        emoji::icon(ui, icon, 16.0, Sense::hover());
                        if ui
                            .add(
                                egui::Label::new(
                                    RichText::new(n.display_title()).family(theme::medium()),
                                )
                                .sense(Sense::click()),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            ev.push(Ev::Go(Route::Note(*id)));
                        }
                        ui.label(
                            RichText::new(theme::ago(n.updated))
                                .size(12.0)
                                .color(p.faint),
                        );
                        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                            if icons::button(ui, icons::trash(), 15.0, p.danger)
                                .on_hover_text(tr("views.delete_forever"))
                                .clicked()
                            {
                                delete = Some(*id);
                            }
                            if theme::outline_button(ui, None, tr("views.restore")).clicked() {
                                restore = Some(*id);
                            }
                        });
                    });
                }
            });
        });
    });
    if let Some(id) = restore {
        ws.restore_note(id);
    }
    if let Some(id) = delete {
        ws.delete_note_forever(id);
    }
    ev
}
