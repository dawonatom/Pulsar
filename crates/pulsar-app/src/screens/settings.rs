//! Ventana de Configuración (modal con menú lateral, al estilo de AFFiNE).

use crate::i18n::tr;
use crate::icons;
use crate::theme::{self, pal};
use eframe::egui::{
    self, Align2, CursorIcon, FontId, Layout, Rect, RichText, Sense, Stroke, Ui, Vec2,
};
use pulsar_core::{FontStyle, Workspace};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Default)]
pub enum Tab {
    #[default]
    Appearance,
    Editor,
    Shortcuts,
    Data,
    Accounts,
    Mcp,
    Experimental,
    About,
}

impl Tab {
    const ALL: [Tab; 8] = [
        Tab::Appearance,
        Tab::Editor,
        Tab::Shortcuts,
        Tab::Data,
        Tab::Accounts,
        Tab::Mcp,
        Tab::Experimental,
        Tab::About,
    ];
    fn label(self) -> &'static str {
        match self {
            Tab::Appearance => tr("settings.appearance"),
            Tab::Editor => tr("settings.editor"),
            Tab::Shortcuts => tr("settings.keyboard_shortcuts"),
            Tab::Data => tr("settings.data_and_storage"),
            Tab::Accounts => tr("settings.accounts"),
            Tab::Mcp => tr("settings.mcp"),
            Tab::Experimental => tr("settings.experimental_features"),
            Tab::About => tr("settings.about_pulsar"),
        }
    }
    fn icon(self) -> egui::ImageSource<'static> {
        match self {
            Tab::Appearance => icons::sun(),
            Tab::Editor => icons::type_(),
            Tab::Shortcuts => icons::command(),
            Tab::Data => icons::database(),
            Tab::Accounts => icons::user(),
            Tab::Mcp => icons::sparkles(),
            Tab::Experimental => icons::flask(),
            Tab::About => icons::lightbulb(),
        }
    }
}

/// Estado del archivo `.pws` del espacio de trabajo, para mostrarlo en Ajustes.
pub struct PwsInfo {
    pub path: PathBuf,
    pub size: Option<u64>,
    pub error: Option<String>,
    pub busy: bool,
    pub saved_secs: Option<u64>,
    /// Fusión hecha al abrir: (elementos recogidos, conflictos).
    pub merged: Option<(usize, usize)>,
    /// Plantillas disponibles: (archivo, título, descripción).
    pub templates: Vec<(PathBuf, String, String)>,
    pub associated: bool,
    /// Nombre y huella de tu identidad de firma.
    pub identity: Option<(String, String)>,
    /// Autores de confianza: (huella, nombre).
    pub trusted: Vec<(String, String)>,
}

#[derive(Clone, PartialEq)]
pub enum PwsReq {
    SetName(String),
    Untrust(String),
    Associate,
    OpenTemplates,
    UseTemplate(PathBuf),
    SaveNow,
    Reveal,
    Move,
    Import,
    ExportAll,
}

/// Peticiones de la ventana al resto de la app.
#[derive(Default)]
pub struct Out {
    pub pws: Option<PwsReq>,
    pub changed: bool,
    pub close: bool,
    pub open_folder: Option<PathBuf>,
    pub clear_map_cache: bool,
}

/// Interruptor redondeado (como los de AFFiNE / iOS).
pub fn switch(ui: &mut Ui, on: &mut bool) -> bool {
    let p = pal();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(40.0, 22.0), Sense::click());
    let t = ui.ctx().animate_bool_responsive(resp.id, *on);
    let fill = if *on {
        egui::Color32::from_rgb(0x1E, 0x96, 0xEB)
    } else {
        p.selected.lerp_to_gamma(p.faint, 0.35)
    };
    ui.painter().rect_filled(rect, 11.0, fill);
    let x = egui::lerp(rect.left() + 11.0..=rect.right() - 11.0, t);
    ui.painter()
        .circle_filled(egui::pos2(x, rect.center().y), 8.5, egui::Color32::WHITE);
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if resp.clicked() {
        *on = !*on;
        return true;
    }
    false
}

/// Control segmentado ("Sistema | Claro | Oscuro").
fn segmented(ui: &mut Ui, options: &[&str], current: usize) -> Option<usize> {
    let p = pal();
    let w = 82.0;
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(w * options.len() as f32 + 6.0, 34.0),
        Sense::hover(),
    );
    ui.painter()
        .rect_filled(rect, 8.0, p.selected.gamma_multiply(0.7));
    let mut out = None;
    for (k, label) in options.iter().enumerate() {
        let r = Rect::from_min_size(
            rect.min + Vec2::new(3.0 + k as f32 * w, 3.0),
            Vec2::new(w, 28.0),
        );
        let resp = ui
            .interact(
                r,
                ui.id().with(("seg", options.join("|"), k)),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand);
        if k == current {
            ui.painter().rect_filled(r, 6.0, p.bg);
            ui.painter()
                .rect_stroke(r, 6.0, Stroke::new(1.0, p.border), egui::StrokeKind::Inside);
        }
        let c = if k == current || resp.hovered() {
            p.text
        } else {
            p.muted
        };
        let font = if k == current {
            FontId::new(13.0, theme::semibold())
        } else {
            FontId::new(13.0, theme::medium())
        };
        ui.painter()
            .text(r.center(), Align2::CENTER_CENTER, *label, font, c);
        if resp.clicked() && k != current {
            out = Some(k);
        }
    }
    out
}

fn theme_name(id: &str) -> &'static str {
    match id {
        "light" => tr("settings.theme_light"),
        "notion-light" => tr("settings.theme_notion_light"),
        "sepia" => tr("settings.theme_sepia"),
        "notion-dark" => tr("settings.theme_notion_dark"),
        "zinc-dark" => tr("settings.theme_zinc_dark"),
        _ => tr("settings.theme_midnight"),
    }
}

/// Cuadrícula de temas de color: tarjetas pequeñas con una vista previa de cada paleta.
fn theme_grid(ui: &mut Ui, s: &mut pulsar_core::Settings) -> bool {
    let p = pal();
    let mut changed = false;
    let (w, h) = (150.0, 78.0);
    ui.spacing_mut().item_spacing = Vec2::new(12.0, 12.0);
    ui.horizontal_wrapped(|ui| {
        for t in theme::THEMES.iter() {
            let chosen = if t.dark {
                &s.theme_dark
            } else {
                &s.theme_light
            };
            let default = if t.dark { "notion-dark" } else { "light" };
            let selected =
                s.dark == t.dark && (chosen == t.id || (chosen.is_empty() && t.id == default));
            let (rect, r) = ui.allocate_exact_size(Vec2::new(w, h + 40.0), Sense::click());
            let r = r.on_hover_cursor(CursorIcon::PointingHand);
            let prev = Rect::from_min_size(rect.min, Vec2::new(w, h));
            let q = t.pal;
            let pt = ui.painter();
            pt.rect_filled(prev, 9.0, q.bg);
            // Barra lateral, líneas de texto y un botón de acento.
            let side = Rect::from_min_size(prev.min, Vec2::new(36.0, h));
            pt.rect_filled(
                side,
                egui::CornerRadius {
                    nw: 9,
                    sw: 9,
                    ne: 0,
                    se: 0,
                },
                q.sidebar,
            );
            pt.line_segment(
                [side.right_top(), side.right_bottom()],
                Stroke::new(1.0, q.border),
            );
            for k in 0..4 {
                let y = prev.top() + 14.0 + k as f32 * 11.0;
                let col = if k == 0 { q.selected } else { q.hover };
                pt.rect_filled(
                    Rect::from_min_size(egui::pos2(prev.left() + 7.0, y), Vec2::new(22.0, 5.0)),
                    2.5,
                    col,
                );
            }
            let x0 = prev.left() + 48.0;
            pt.rect_filled(
                Rect::from_min_size(egui::pos2(x0, prev.top() + 12.0), Vec2::new(60.0, 7.0)),
                3.5,
                q.text,
            );
            pt.rect_filled(
                Rect::from_min_size(egui::pos2(x0, prev.top() + 26.0), Vec2::new(88.0, 5.0)),
                2.5,
                q.muted,
            );
            pt.rect_filled(
                Rect::from_min_size(egui::pos2(x0, prev.top() + 36.0), Vec2::new(74.0, 5.0)),
                2.5,
                q.faint,
            );
            pt.rect_filled(
                Rect::from_min_size(egui::pos2(x0, prev.top() + 52.0), Vec2::new(34.0, 12.0)),
                4.0,
                q.primary,
            );
            pt.circle_filled(
                egui::pos2(prev.right() - 14.0, prev.top() + 16.0),
                4.0,
                q.accent,
            );
            let stroke = if selected {
                Stroke::new(2.0, p.accent)
            } else if r.hovered() {
                Stroke::new(1.0, p.muted)
            } else {
                Stroke::new(1.0, p.border)
            };
            pt.rect_stroke(prev, 9.0, stroke, egui::StrokeKind::Inside);
            pt.text(
                egui::pos2(rect.left() + 2.0, prev.bottom() + 8.0),
                Align2::LEFT_TOP,
                theme_name(t.id),
                FontId::new(13.5, theme::semibold()),
                p.text,
            );
            pt.text(
                egui::pos2(rect.left() + 2.0, prev.bottom() + 25.0),
                Align2::LEFT_TOP,
                if t.dark {
                    tr("settings.dark")
                } else {
                    tr("settings.light")
                },
                FontId::new(12.0, theme::medium()),
                p.muted,
            );
            if r.clicked() {
                if t.dark {
                    s.theme_dark = t.id.to_string();
                } else {
                    s.theme_light = t.id.to_string();
                }
                // Elegir un tema fija su modo, salvo que se siga al sistema.
                if !s.follow_system {
                    s.dark = t.dark;
                }
                changed = true;
            }
        }
    });
    changed
}

/// Cuentas: conexión con Google Calendar (OAuth con las credenciales del propio usuario).
fn accounts_tab(ui: &mut Ui) {
    let p = pal();
    let g = crate::gcal::get();
    let ctx = ui.ctx().clone();
    heading(
        ui,
        tr("settings.accounts"),
        tr("settings.connect_external_services_credentials_are"),
    );
    group(ui, tr("settings.google_calendar"));
    let busy = g.busy();
    if g.connected() {
        row(
            ui,
            tr("settings.google_account_connected"),
            tr("settings.your_google_calendars_appear_in"),
            |ui| {
                if theme::outline_button(ui, None, tr("settings.disconnect")).clicked() {
                    g.disconnect();
                }
                if ui
                    .add_enabled(!busy, egui::Button::new(tr("settings.sync_now")))
                    .clicked()
                {
                    g.sync(&ctx);
                }
            },
        );
        let cals = g.calendars();
        if cals.is_empty() {
            ui.label(
                RichText::new(if busy {
                    tr("settings.loading_calendars")
                } else {
                    tr("settings.no_calendars_loaded_yet")
                })
                .size(12.5)
                .color(p.muted),
            );
        }
        for c in cals {
            let mut on = g.is_visible(&c.id);
            row(
                ui,
                &c.name,
                if c.writable {
                    tr("settings.can_be_edited")
                } else {
                    tr("settings.read_only")
                },
                |ui| {
                    if switch(ui, &mut on) {
                        g.set_visible(&c.id, on);
                    }
                },
            );
        }
    } else {
        egui::Frame::new()
            .fill(p.sidebar)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(8)
            .inner_margin(14)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 5.0;
                ui.label(
                    RichText::new(tr("settings.how_to_connect_it"))
                        .size(13.0)
                        .family(theme::semibold()),
                );
                for (n, t) in [
                    tr("settings.go_to_console_cloud_google"),
                    tr("settings.enable_the_google_calendar_api"),
                    tr("settings.under_oauth_consent_screen_choose"),
                    tr("settings.under_credentials_create_an_oauth"),
                    tr("settings.copy_the_id_and_secret"),
                ]
                .iter()
                .enumerate()
                {
                    ui.label(
                        RichText::new(format!("{}. {t}", n + 1))
                            .size(12.5)
                            .color(p.muted),
                    );
                }
            });
        ui.add_space(12.0);
        let creds = g.creds();
        let (id_k, sec_k) = (egui::Id::new("gc-id"), egui::Id::new("gc-secret"));
        let mut id: String = ui
            .data_mut(|d| d.get_temp(id_k))
            .unwrap_or(creds.client_id.clone());
        let mut sec: String = ui
            .data_mut(|d| d.get_temp(sec_k))
            .unwrap_or(creds.client_secret.clone());
        ui.label(
            RichText::new(tr("settings.client_id"))
                .size(12.5)
                .color(p.muted),
        );
        ui.add(
            egui::TextEdit::singleline(&mut id)
                .desired_width(f32::INFINITY)
                .hint_text("123456-abc.apps.googleusercontent.com"),
        );
        ui.add_space(6.0);
        ui.label(
            RichText::new(tr("settings.client_secret"))
                .size(12.5)
                .color(p.muted),
        );
        ui.add(
            egui::TextEdit::singleline(&mut sec)
                .password(true)
                .desired_width(f32::INFINITY),
        );
        ui.data_mut(|d| {
            d.insert_temp(id_k, id.clone());
            d.insert_temp(sec_k, sec.clone());
        });
        g.set_app(&id, &sec);
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if g.waiting() {
                ui.add(egui::Spinner::new());
                ui.label(RichText::new(tr("settings.waiting_for_the_browser")).color(p.muted));
                if theme::outline_button(ui, None, tr("settings.cancel")).clicked() {
                    g.cancel();
                }
            } else if theme::primary_button(ui, None, tr("settings.connect_with_google")).clicked()
            {
                g.connect(&ctx);
            }
        });
    }
    if let Some(e) = g.error() {
        ui.add_space(8.0);
        ui.label(RichText::new(e).size(12.5).color(p.danger));
    }
    if g.waiting() || busy {
        ctx.request_repaint_after(std::time::Duration::from_millis(400));
    }
}

/// Fila de ajuste: título y descripción a la izquierda, control a la derecha.
pub(crate) fn row(ui: &mut Ui, title: &str, desc: &str, control: impl FnOnce(&mut Ui)) {
    let p = pal();
    ui.horizontal(|ui| {
        ui.set_min_height(48.0);
        ui.vertical(|ui| {
            ui.set_max_width(ui.available_width() - 260.0);
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.label(RichText::new(title).size(14.0).family(theme::semibold()));
            if !desc.is_empty() {
                ui.label(RichText::new(desc).size(12.5).color(p.muted));
            }
        });
        ui.with_layout(Layout::right_to_left(egui::Align::Center), control);
    });
    ui.add_space(12.0);
}

pub(crate) fn heading(ui: &mut Ui, title: &str, sub: &str) {
    let p = pal();
    ui.label(RichText::new(title).size(17.0).family(theme::bold()));
    ui.label(RichText::new(sub).size(12.5).color(p.muted));
    ui.add_space(14.0);
    divider(ui);
}

pub(crate) fn group(ui: &mut Ui, title: &str) {
    ui.add_space(16.0);
    ui.label(
        RichText::new(title)
            .size(13.5)
            .family(theme::semibold())
            .color(pal().muted),
    );
    ui.add_space(12.0);
}

pub(crate) fn divider(ui: &mut Ui) {
    let r = ui.available_rect_before_wrap();
    ui.painter()
        .hline(r.x_range(), r.top(), Stroke::new(1.0, pal().border));
    ui.add_space(2.0);
}

fn kbd(ui: &mut Ui, keys: &[&str]) {
    let p = pal();
    for k in keys.iter().rev() {
        let g =
            ui.painter()
                .layout_no_wrap(k.to_string(), FontId::new(11.5, theme::medium()), p.text);
        let (r, _) =
            ui.allocate_exact_size(Vec2::new(g.size().x.max(14.0) + 14.0, 24.0), Sense::hover());
        ui.painter().rect(
            r,
            5.0,
            p.selected,
            Stroke::new(1.0, p.border),
            egui::StrokeKind::Inside,
        );
        ui.painter().galley(r.center() - g.size() / 2.0, g, p.text);
    }
}

fn dir_size(path: &Path) -> u64 {
    let Ok(rd) = std::fs::read_dir(path) else {
        return 0;
    };
    rd.flatten()
        .map(|e| match e.metadata() {
            Ok(m) if m.is_dir() => dir_size(&e.path()),
            Ok(m) => m.len(),
            Err(_) => 0,
        })
        .sum()
}

fn human(bytes: u64) -> String {
    match bytes {
        0..1024 => format!("{bytes} B"),
        1024..1_048_576 => format!("{:.1} KB", bytes as f64 / 1024.0),
        _ => format!("{:.1} MB", bytes as f64 / 1_048_576.0),
    }
}

/// `t` es la aparición de la ventana (0 a 1) para el fundido de entrada y salida.
pub fn show(
    ctx: &egui::Context,
    ws: &mut Workspace,
    tab: &mut Tab,
    assets: &Path,
    t: f32,
    pws: &PwsInfo,
) -> Out {
    let p = pal();
    let mut out = Out::default();
    let screen = ctx.screen_rect();
    let size = Vec2::new(
        (screen.width() - 80.0).min(1080.0),
        (screen.height() - 60.0).min(760.0),
    );
    let frame = egui::Frame::new()
        .fill(p.bg.gamma_multiply(t))
        .stroke(Stroke::new(1.0, p.border.gamma_multiply(t)))
        .corner_radius(12)
        .shadow(egui::Shadow {
            offset: [0, 12],
            blur: 40,
            spread: 0,
            color: egui::Color32::from_black_alpha((70.0 * t) as u8),
        });
    let modal = egui::Modal::new(egui::Id::new("settings"))
        .frame(frame)
        .backdrop_color(egui::Color32::from_black_alpha((120.0 * t) as u8))
        .show(ctx, |ui| {
            ui.set_opacity(t);
            ui.set_width(size.x);
            ui.set_height(size.y);
            let full = ui.max_rect();
            let side = Rect::from_min_size(full.min, Vec2::new(250.0, size.y));
            ui.painter().rect_filled(
                side,
                egui::CornerRadius {
                    nw: 12,
                    sw: 12,
                    ne: 0,
                    se: 0,
                },
                p.sidebar.lerp_to_gamma(p.selected, 0.45),
            );
            ui.painter()
                .vline(side.right(), side.y_range(), Stroke::new(1.0, p.border));

            // Menú lateral.
            ui.scope_builder(
                egui::UiBuilder::new().max_rect(side.shrink2(Vec2::new(12.0, 18.0))),
                |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.label(
                        RichText::new(tr("settings.settings"))
                            .size(19.0)
                            .family(theme::bold()),
                    );
                    ui.add_space(14.0);
                    // Tarjeta "cuenta": Pulsar es local.
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
                        ui.painter().circle_filled(r.center(), 17.0, p.text);
                        icons::paint(
                            ui,
                            icons::command(),
                            Rect::from_center_size(r.center(), Vec2::splat(16.0)),
                            p.bg,
                        );
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.label(
                                RichText::new(tr("settings.local_space"))
                                    .size(13.5)
                                    .family(theme::semibold()),
                            );
                            ui.label(
                                RichText::new(tr("settings.your_data_is_stored_on"))
                                    .size(11.5)
                                    .color(p.muted),
                            );
                        });
                    });
                    ui.add_space(18.0);
                    ui.label(
                        RichText::new(tr("settings.general"))
                            .size(12.5)
                            .color(p.muted)
                            .family(theme::medium()),
                    );
                    ui.add_space(6.0);
                    for t in Tab::ALL {
                        let (r, resp) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 32.0),
                            Sense::click(),
                        );
                        let on = *tab == t;
                        if on || resp.hovered() {
                            ui.painter()
                                .rect_filled(r, 6.0, if on { p.selected } else { p.hover });
                        }
                        let c = if on { p.text } else { p.muted };
                        icons::paint(
                            ui,
                            t.icon(),
                            Rect::from_center_size(
                                egui::pos2(r.left() + 16.0, r.center().y),
                                Vec2::splat(15.0),
                            ),
                            c,
                        );
                        ui.painter().text(
                            egui::pos2(r.left() + 34.0, r.center().y),
                            Align2::LEFT_CENTER,
                            t.label(),
                            FontId::new(13.5, theme::medium()),
                            if on {
                                p.text
                            } else {
                                p.text.gamma_multiply(0.85)
                            },
                        );
                        if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                            *tab = t;
                        }
                    }
                },
            );

            // Contenido.
            let content = Rect::from_min_max(egui::pos2(side.right() + 1.0, full.top()), full.max);
            ui.scope_builder(egui::UiBuilder::new().max_rect(content), |ui| {
                egui::ScrollArea::vertical()
                    .id_salt(("settings-scroll", *tab as u8))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let w = 560.0f32.min(ui.available_width() - 80.0);
                        ui.horizontal_top(|ui| {
                            ui.add_space(((ui.available_width() - w) / 2.0).max(40.0));
                            ui.vertical(|ui| {
                                ui.set_width(w);
                                ui.add_space(36.0);
                                page(ui, ws, *tab, assets, pws, &mut out);
                                ui.add_space(40.0);
                            });
                        });
                    });
            });

            // Cerrar.
            let xr = Rect::from_center_size(
                full.right_top() + Vec2::new(-24.0, 24.0),
                Vec2::splat(28.0),
            );
            let xb = ui
                .interact(xr, egui::Id::new("settings-close"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            if xb.hovered() {
                ui.painter().rect_filled(xr, 6.0, p.selected);
            }
            icons::paint(
                ui,
                icons::x(),
                Rect::from_center_size(xr.center(), Vec2::splat(16.0)),
                if xb.hovered() { p.text } else { p.muted },
            );
            if xb.clicked() {
                out.close = true;
            }
        });
    if modal.should_close() {
        out.close = true;
    }
    out
}

fn page(ui: &mut Ui, ws: &mut Workspace, tab: Tab, assets: &Path, pws: &PwsInfo, out: &mut Out) {
    let p = pal();
    let s = &mut ws.settings;
    match tab {
        Tab::Appearance => {
            heading(
                ui,
                tr("settings.appearance"),
                tr("settings.customize_how_pulsar_looks"),
            );
            group(ui, tr("settings.theme"));
            row(
                ui,
                tr("settings.color_mode"),
                tr("settings.choose_the_light_theme_the"),
                |ui| {
                    let cur = if s.follow_system {
                        0
                    } else if s.dark {
                        2
                    } else {
                        1
                    };
                    if let Some(k) = segmented(
                        ui,
                        &[
                            tr("settings.system"),
                            tr("settings.light"),
                            tr("settings.dark"),
                        ],
                        cur,
                    ) {
                        s.follow_system = k == 0;
                        if k > 0 {
                            s.dark = k == 2;
                        } else if let Some(t) = ui.ctx().system_theme() {
                            s.dark = t == egui::Theme::Dark;
                        }
                        out.changed = true;
                    }
                },
            );
            divider(ui);
            group(ui, tr("settings.color_themes"));
            ui.label(
                RichText::new(tr("settings.color_themes_desc"))
                    .size(12.5)
                    .color(p.muted),
            );
            ui.add_space(8.0);
            out.changed |= theme_grid(ui, s);
            divider(ui);
            group(ui, tr("settings.language"));
            row(
                ui,
                tr("settings.interface_language"),
                tr("settings.language_desc"),
                |ui| {
                    let langs = crate::i18n::languages();
                    let mut opts: Vec<&str> = vec![tr("settings.system")];
                    opts.extend(langs.iter().map(|(_, n)| *n));
                    let cur = langs
                        .iter()
                        .position(|(c, _)| *c == s.language)
                        .map_or(0, |i| i + 1);
                    if let Some(k) = segmented(ui, &opts, cur) {
                        s.language = if k == 0 {
                            String::new()
                        } else {
                            langs[k - 1].0.to_string()
                        };
                        out.changed = true;
                    }
                },
            );
            divider(ui);
            group(ui, tr("settings.animations"));
            row(
                ui,
                tr("settings.interface_motion"),
                tr("settings.sidebar_windows_menus_and_buttons"),
                |ui| {
                    let cur = s.motion.min(2) as usize;
                    if let Some(k) = segmented(
                        ui,
                        &[
                            tr("settings.none"),
                            tr("settings.normal"),
                            tr("settings.smooth"),
                        ],
                        cur,
                    ) {
                        s.motion = k as u8;
                        out.changed = true;
                    }
                },
            );
            divider(ui);
            group(ui, tr("settings.sidebar"));
            row(
                ui,
                tr("settings.show_the_sidebar"),
                tr("settings.also_with_ctrl_from_any"),
                |ui| {
                    let mut shown = !s.sidebar_hidden;
                    if switch(ui, &mut shown) {
                        s.sidebar_hidden = !shown;
                        out.changed = true;
                    }
                },
            );
            divider(ui);
            group(ui, tr("settings.notifications"));
            row(
                ui,
                tr("settings.formula_alerts"),
                tr("settings.the_bell_shows_what_your"),
                |ui| {
                    let n = s.dismissed_notices.len();
                    if n > 0
                        && ui
                            .button(crate::i18n::tr_args(
                                "settings.show_the_dismissed",
                                &[("n", n.to_string())],
                            ))
                            .clicked()
                    {
                        s.dismissed_notices.clear();
                        out.changed = true;
                    }
                },
            );
        }
        Tab::Editor => {
            heading(
                ui,
                tr("settings.editor"),
                tr("settings.default_values_for_new_pages"),
            );
            group(ui, tr("settings.new_pages"));
            row(
                ui,
                tr("settings.font"),
                tr("settings.typeface_new_pages_start_with"),
                |ui| {
                    let cur = match s.default_font {
                        FontStyle::Default => 0,
                        FontStyle::Serif => 1,
                        FontStyle::Mono => 2,
                    };
                    if let Some(k) = segmented(
                        ui,
                        &[
                            tr("settings.default"),
                            tr("settings.serif"),
                            tr("settings.mono"),
                        ],
                        cur,
                    ) {
                        s.default_font = [FontStyle::Default, FontStyle::Serif, FontStyle::Mono][k];
                        out.changed = true;
                    }
                },
            );
            row(
                ui,
                tr("settings.small_text"),
                tr("settings.use_a_more_compact_font"),
                |ui| {
                    out.changed |= switch(ui, &mut s.default_small);
                },
            );
            row(
                ui,
                tr("settings.full_width"),
                tr("settings.pages_take_up_the_whole"),
                |ui| {
                    out.changed |= switch(ui, &mut s.default_full_width);
                },
            );
            divider(ui);
            group(ui, tr("settings.writing"));
            ui.label(
                RichText::new(tr("settings.type_in_any_block_to"))
                    .size(12.5)
                    .color(p.muted),
            );
        }
        Tab::Shortcuts => {
            heading(
                ui,
                tr("settings.keyboard_shortcuts"),
                tr("settings.look_up_the_shortcuts_quickly"),
            );
            let section = |ui: &mut Ui, title: &str, items: &[(&str, &[&str])]| {
                group(ui, title);
                for (label, keys) in items {
                    ui.horizontal(|ui| {
                        ui.set_min_height(36.0);
                        ui.label(RichText::new(*label).size(14.0));
                        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            kbd(ui, keys);
                        });
                    });
                    ui.add_space(4.0);
                }
                divider(ui);
            };
            section(
                ui,
                tr("settings.general"),
                &[
                    (tr("settings.cancel_close"), &["Esc"]),
                    (tr("settings.quick_search"), &["Ctrl", "K"]),
                    (tr("settings.new_page"), &["Ctrl", "N"]),
                    (tr("settings.show_or_hide_the_sidebar"), &["Ctrl", "\\"]),
                    (tr("settings.back"), &["Alt", "←"]),
                    (tr("settings.forward"), &["Alt", "→"]),
                    (tr("settings.save_now"), &["Ctrl", "S"]),
                ],
            );
            section(
                ui,
                tr("settings.page"),
                &[
                    (tr("settings.bold"), &["Ctrl", "B"]),
                    (tr("settings.italic"), &["Ctrl", "I"]),
                    (tr("settings.inline_code"), &["Ctrl", "E"]),
                    (tr("settings.strikethrough"), &["Ctrl", "Shift", "X"]),
                    (tr("settings.duplicate_block"), &["Ctrl", "D"]),
                    (tr("settings.move_block_up"), &["Ctrl", "Shift", "↑"]),
                    (tr("settings.move_block_down"), &["Ctrl", "Shift", "↓"]),
                    (tr("settings.increase_indent"), &["Tab"]),
                    (tr("settings.decrease_indent"), &["Shift", "Tab"]),
                    (tr("settings.block_menu"), &["/"]),
                ],
            );
        }
        Tab::Data => {
            heading(
                ui,
                tr("settings.data_and_storage"),
                tr("settings.where_pulsar_keeps_your_information"),
            );
            group(ui, tr("pws.group"));
            let mut status = if let Some(e) = &pws.error {
                crate::i18n::tr_args("pws.error", &[("n0", e.clone())])
            } else if pws.busy {
                tr("pws.saving").to_string()
            } else if let Some(s) = pws.saved_secs {
                crate::i18n::tr_args("pws.saved_ago", &[("n0", s.to_string())])
            } else {
                tr("pws.up_to_date").to_string()
            };
            if let Some((n, c)) = pws.merged {
                status.push_str(&crate::i18n::tr_args(
                    "pws.merged",
                    &[("n0", n.to_string()), ("n1", c.to_string())],
                ));
            }
            let size = pws
                .size
                .map(|b| format!(" · {:.1} MB", b as f64 / 1_048_576.0));
            let file = pws
                .path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            row(
                ui,
                tr("pws.file"),
                &format!("{file}\n{status}{}", size.unwrap_or_default()),
                |ui| {
                    if theme::outline_button(ui, None, tr("pws.save_now")).clicked() {
                        out.pws = Some(PwsReq::SaveNow);
                    }
                    if theme::outline_button(ui, Some(icons::external()), tr("pws.show")).clicked()
                    {
                        out.pws = Some(PwsReq::Reveal);
                    }
                    if theme::outline_button(ui, None, tr("pws.move")).clicked() {
                        out.pws = Some(PwsReq::Move);
                    }
                },
            );
            row(ui, tr("pws.share"), tr("pws.share_desc"), |ui| {
                if theme::outline_button(ui, Some(icons::upload()), tr("pws.export_all")).clicked()
                {
                    out.pws = Some(PwsReq::ExportAll);
                }
                if theme::outline_button(ui, None, tr("pws.import")).clicked() {
                    out.pws = Some(PwsReq::Import);
                }
            });
            row(ui, tr("pws.templates"), tr("pws.templates_desc"), |ui| {
                if theme::outline_button(ui, Some(icons::external()), tr("pws.open_templates"))
                    .clicked()
                {
                    out.pws = Some(PwsReq::OpenTemplates);
                }
            });
            for (path, title, desc) in &pws.templates {
                row(ui, title, desc, |ui| {
                    if theme::outline_button(ui, Some(icons::copy_plus()), tr("pws.use")).clicked()
                    {
                        out.pws = Some(PwsReq::UseTemplate(path.clone()));
                    }
                });
            }
            if let Some((name, fp)) = &pws.identity {
                row(
                    ui,
                    tr("pws.identity"),
                    &format!("{}\n{fp}", tr("pws.identity_desc")),
                    |ui| {
                        let mut n = name.clone();
                        if ui
                            .add(egui::TextEdit::singleline(&mut n).desired_width(150.0))
                            .changed()
                        {
                            out.pws = Some(PwsReq::SetName(n));
                        }
                    },
                );
            }
            for (fp, name) in &pws.trusted {
                row(ui, name, fp, |ui| {
                    if theme::outline_button(ui, None, tr("pws.untrust")).clicked() {
                        out.pws = Some(PwsReq::Untrust(fp.clone()));
                    }
                });
            }
            row(
                ui,
                tr("pws.associate"),
                if pws.associated {
                    tr("pws.associated")
                } else {
                    tr("pws.associate_desc")
                },
                |ui| {
                    if !pws.associated
                        && theme::outline_button(ui, None, tr("pws.associate_btn")).clicked()
                    {
                        out.pws = Some(PwsReq::Associate);
                    }
                },
            );
            divider(ui);
            group(ui, tr("settings.data_folder"));
            let root = ws.root.clone();
            row(
                ui,
                tr("settings.location"),
                &root.display().to_string(),
                |ui| {
                    if theme::outline_button(
                        ui,
                        Some(icons::external()),
                        tr("settings.open_folder"),
                    )
                    .clicked()
                    {
                        out.open_folder = Some(root.clone());
                    }
                },
            );
            row(
                ui,
                tr("settings.app_log"),
                tr("settings.startup_shutdowns_errors_and_crashes"),
                |ui| {
                    if theme::outline_button(ui, Some(icons::external()), tr("settings.open_log"))
                        .clicked()
                    {
                        out.open_folder = Some(crate::logging::log_path(&root));
                    }
                },
            );
            divider(ui);
            group(ui, tr("settings.content"));
            let pages = ws.notes.values().filter(|n| !n.trashed).count();
            let trashed = ws.notes.values().filter(|n| n.trashed).count();
            let rows: usize = ws.databases.values().map(|d| d.rows.len()).sum();
            row(
                ui,
                tr("settings.pages"),
                &crate::i18n::tr_args("settings.in_the_trash", &[("trashed", trashed.to_string())]),
                |ui| {
                    ui.label(
                        RichText::new(pages.to_string())
                            .size(15.0)
                            .family(theme::semibold()),
                    );
                },
            );
            row(
                ui,
                tr("settings.databases"),
                &crate::i18n::tr_n_args("settings.rows_in_total", rows, &[]),
                |ui| {
                    ui.label(
                        RichText::new(ws.databases.len().to_string())
                            .size(15.0)
                            .family(theme::semibold()),
                    );
                },
            );
            let files = dir_size(assets) - dir_size(&assets.join("map"));
            row(
                ui,
                tr("settings.images_and_files"),
                tr("settings.covers_images_and_attached_files"),
                |ui| {
                    ui.label(
                        RichText::new(human(files))
                            .size(15.0)
                            .family(theme::semibold()),
                    );
                },
            );
            divider(ui);
            group(ui, tr("settings.map"));
            let map = dir_size(&assets.join("map"));
            row(
                ui,
                tr("settings.map_cache"),
                &crate::i18n::tr_args(
                    "settings.of_openstreetmap_tiles_and_places",
                    &[("n0", human(map).to_string())],
                ),
                |ui| {
                    if theme::outline_button(ui, Some(icons::trash()), tr("settings.clear"))
                        .clicked()
                    {
                        out.clear_map_cache = true;
                    }
                },
            );
        }
        Tab::Accounts => accounts_tab(ui),
        Tab::Mcp => crate::settings_mcp::tab(ui, ws, out),
        Tab::Experimental => {
            heading(
                ui,
                tr("settings.experimental_features"),
                tr("settings.features_under_testing_they_may"),
            );
            ui.add_space(14.0);
            egui::Frame::new()
                .fill(egui::Color32::from_rgb(0xF5, 0x9E, 0x0B).gamma_multiply(0.12))
                .stroke(Stroke::new(
                    1.0,
                    egui::Color32::from_rgb(0xF5, 0x9E, 0x0B).gamma_multiply(0.45),
                ))
                .corner_radius(8)
                .inner_margin(12)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_top(|ui| {
                        ui.add(icons::img(
                            icons::flask(),
                            15.0,
                            egui::Color32::from_rgb(0xD9, 0x77, 0x06),
                        ));
                        ui.add(
                            egui::Label::new(
                                RichText::new(tr("settings.these_features_are_not_finished"))
                                    .size(12.5),
                            )
                            .wrap(),
                        );
                    });
                });
            group(ui, tr("settings.views_and_blocks"));
            let mut graph = ws.settings.exp_graph;
            row(
                ui,
                tr("settings.relationship_graph"),
                tr("settings.adds_graph_to_the_sidebar"),
                |ui| {
                    if switch(ui, &mut graph) {
                        ws.settings.exp_graph = graph;
                        out.changed = true;
                    }
                },
            );
            let mut boards = ws.settings.exp_boards;
            row(
                ui,
                tr("settings.boards_frame_and_mind_map"),
                tr("settings.adds_the_frame_and_mind"),
                |ui| {
                    if switch(ui, &mut boards) {
                        ws.settings.exp_boards = boards;
                        out.changed = true;
                    }
                },
            );
            group(ui, tr("settings.integrations"));
            let mut on = ws.settings.ytm_bridge;
            row(
                ui,
                tr("settings.ytm_rs_bridge"),
                tr("settings.replaces_the_theme_button_in"),
                |ui| {
                    if switch(ui, &mut on) {
                        ws.settings.ytm_bridge = on;
                        out.changed = true;
                    }
                },
            );
            egui::Frame::new()
                .fill(p.sidebar)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(8)
                .inner_margin(14)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 5.0;
                    ui.label(
                        RichText::new(tr("settings.how_to_connect_it"))
                            .size(13.0)
                            .family(theme::semibold()),
                    );
                    for (n, t) in [
                        tr("settings.open_ytm_rs"),
                        tr("settings.go_to_settings_connections_and"),
                        tr("settings.turn_the_bridge_on_here"),
                    ]
                    .iter()
                    .enumerate()
                    {
                        ui.label(
                            RichText::new(format!("{}. {t}", n + 1))
                                .size(12.5)
                                .color(p.muted),
                        );
                    }
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(tr("settings.the_connection_is_local_this"))
                            .size(11.5)
                            .color(p.faint),
                    );
                });
        }
        Tab::About => {
            heading(
                ui,
                tr("settings.about_pulsar"),
                tr("settings.application_information"),
            );
            group(ui, tr("settings.version"));
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(52.0), Sense::hover());
                ui.painter().rect_filled(r, 12.0, p.text);
                icons::paint(
                    ui,
                    icons::command(),
                    Rect::from_center_size(r.center(), Vec2::splat(24.0)),
                    p.bg,
                );
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.add_space(6.0);
                    ui.label(RichText::new("Pulsar").size(15.0).family(theme::bold()));
                    ui.label(
                        RichText::new(env!("CARGO_PKG_VERSION"))
                            .size(12.5)
                            .color(p.muted),
                    );
                });
            });
            ui.add_space(16.0);
            row(
                ui,
                tr("settings.built_natively"),
                tr("settings.rust_and_egui_no_browser"),
                |_| {},
            );
            divider(ui);
            group(ui, tr("settings.credits"));
            let link = |ui: &mut Ui, text: &str, url: &str| {
                let r = ui.add(
                    egui::Button::image_and_text(
                        icons::img(icons::external(), 12.0, p.muted),
                        RichText::new(text).size(14.0).family(theme::semibold()),
                    )
                    .frame(false),
                );
                if r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                }
                ui.add_space(6.0);
            };
            link(ui, tr("settings.icons_by_lucide"), "https://lucide.dev");
            link(
                ui,
                tr("settings.maps_openstreetmap_contributors"),
                "https://www.openstreetmap.org/copyright",
            );
            link(
                ui,
                tr("settings.interface_built_with_egui"),
                "https://github.com/emilk/egui",
            );
        }
    }
}
