#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Pulsar: espacio de trabajo estilo Notion, 100% nativo (Rust + egui, sin navegador).

mod boot;
mod logging;

mod app {
    mod buttons;
    mod handlers;
    mod nav;
    mod overlays;
    mod shot;
}

mod ui {
    pub(crate) mod emoji;
    pub(crate) mod i18n;
    pub(crate) mod icons;
    pub(crate) mod iconset;
    pub(crate) mod theme;
}
mod editing {
    pub(crate) mod button_ui;
    pub(crate) mod editor;
    pub(crate) mod embed;
    pub(crate) mod files;
    pub(crate) mod html_page;
    pub(crate) mod image_block;
    pub(crate) mod markdown;
    pub(crate) mod math;
    pub(crate) mod page;
    pub(crate) mod pdf_view;
}
mod data {
    pub(crate) mod board;
    pub(crate) mod cal_views;
    pub(crate) mod calendar;
    pub(crate) mod database;
    pub(crate) mod db_menus;
    pub(crate) mod db_pickers;
    pub(crate) mod db_props;
    pub(crate) mod db_views;
    pub(crate) mod formula_ui;
    pub(crate) mod geo;
    pub(crate) mod graph_view;
    pub(crate) mod view_settings;
}
mod services {
    pub(crate) mod assoc;
    pub(crate) mod gcal;
    pub(crate) mod player;
    pub(crate) mod thumb;
    pub(crate) mod webview;
    pub(crate) mod ytm;
}
mod screens {
    pub(crate) mod notify;
    pub(crate) mod search;
    pub(crate) mod settings;
    pub(crate) mod settings_mcp;
    pub(crate) mod sidebar;
    pub(crate) mod views;
}

// Los módulos se agrupan en carpetas, pero se importan aquí para poder usar `crate::theme`,
// `crate::editor`, etc. desde cualquier parte sin repetir el grupo.
use data::{
    board, cal_views, calendar, database, db_menus, db_pickers, db_props, db_views, formula_ui,
    geo, graph_view, view_settings,
};
use editing::{
    button_ui, editor, embed, files, html_page, image_block, markdown, math, page, pdf_view,
};
use screens::{notify, search, settings, settings_mcp, sidebar, views};
use services::{gcal, player, webview, ytm};
use ui::{emoji, i18n, icons, iconset, theme};

use crate::i18n::tr;
use boot::Boot;
use eframe::egui::{self, Key, Modifiers, RichText};
use pulsar_core::{Block, ButtonCfg, Cover, Id, Row, Workspace};
use sidebar::Ev;
use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Resultado de una descarga de portada: (nota, bytes o error).
type Downloads = Arc<Mutex<Vec<(Id, Result<Vec<u8>, String>)>>>;

#[derive(Clone, PartialEq, Debug)]
pub enum Route {
    Dashboard,
    Note(Id),
    Databases,
    Database(Id),
    Calendar,
    Trash,
    /// Grafo de relaciones (experimental).
    Graph,
}

/// Dónde vive un botón.
#[derive(Clone, PartialEq)]
enum BtnTarget {
    NoteBlock { note: Id, block: Id },
    RowBlock { db: Id, row: Id, block: Id },
    Column { db: Id, col: Id },
}

/// Importación de un `.pws` pendiente de confirmar (con vista previa de su contenido).
struct ImportDraft {
    path: std::path::PathBuf,
    manifest: pulsar_core::pws::Manifest,
    password: String,
    /// Ya se puede ver el contenido (no está cifrado o se desbloqueó).
    unlocked: bool,
    sig: pulsar_core::pws::SignStatus,
    thumb_png: Option<Vec<u8>>,
    thumb: Option<egui::TextureHandle>,
    pages: Vec<(pulsar_core::pws::PageInfo, bool)>,
    error: Option<String>,
}

/// Exportación pendiente de confirmar (descripción y contraseña opcionales).
struct ExportDraft {
    ids: Vec<Id>,
    title: String,
    path: std::path::PathBuf,
    /// `bundle` o `template`.
    kind: String,
    protect: bool,
    password: String,
    description: String,
    sign: bool,
}

/// Confirmación pendiente de un paso de botón.
struct BtnConfirm {
    target: BtnTarget,
    row: Option<Id>,
    text: String,
    next: usize,
}

struct App {
    ws: Workspace,
    route: Route,
    back: Vec<Route>,
    fwd: Vec<Route>,
    ed: editor::EditorState,
    settings_tab: Option<settings::Tab>,
    /// Última pestaña de ajustes vista (para el fundido de salida).
    settings_last: settings::Tab,
    /// Ruta dibujada el fotograma anterior y cuándo empezó (transición entre páginas).
    last_route: Route,
    route_since: f64,
    db_ui: database::DbUi,
    cal: calendar::GlobalCal,
    graph: graph_view::GraphUi,
    page_ui: page::PageUi,
    quick: Option<search::Quick>,
    /// Barra lateral flotante abierta (con la barra oculta).
    float_sidebar: bool,
    /// El botón de la barra superior solo asoma la barra tras salir y volver a entrar
    /// (al ocultarla, el ratón queda justo encima).
    peek_armed: bool,
    /// Puente experimental con ytm-rs (vivo solo si está activado en ajustes).
    ytm: Option<ytm::Bridge>,
    player_open: bool,
    confirm_delete_db: Option<Id>,
    confirm_empty_trash: bool,
    save_error: Option<String>,
    /// Botón cuya configuración está abierta, y confirmación pendiente de un paso.
    btn_edit: Option<BtnTarget>,
    btn_confirm: Option<BtnConfirm>,
    open_url: Option<String>,
    /// Archivo .pws del espacio de trabajo (se mantiene al día en segundo plano).
    pws: pulsar_core::pws::Syncer,
    /// Importación de un .pws pendiente de confirmar.
    pending_import: Option<ImportDraft>,
    pending_export: Option<ExportDraft>,
    /// ¿Los .pws se abren con Pulsar? (se consulta al registro solo cuando hace falta)
    assoc: Option<bool>,
    identity: Option<pulsar_core::signing::Identity>,
    /// PDF abierto en el visor (ruta e id de su ventana nativa).
    pdf: Option<(std::path::PathBuf, Option<String>)>,
    /// Portadas que se están descargando y los resultados que llegan del hilo de red.
    pending_covers: HashSet<Id>,
    downloads: Downloads,
    /// Modo de captura para pruebas: PULSAR_SHOT=<ruta.png> guarda una captura y cierra.
    shot: Option<(String, u32)>,
}

/// Si algo falla, deja el detalle en %APPDATA%\Pulsar\crash.log y avisa al usuario
/// (la app no tiene consola, así que si no el cierre sería silencioso).
fn install_crash_log() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        default(info);
        log::error!("Pánico: {info} (detalle en crash.log)");
        let dir = Workspace::default_dir();
        let _ = std::fs::create_dir_all(&dir);
        let text = format!(
            "[{}] {info}\n{}\n\n",
            chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
            std::backtrace::Backtrace::force_capture()
        );
        let path = dir.join("crash.log");
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
        {
            let _ = f.write_all(text.as_bytes());
        }
        let _ = rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title(tr("main.pulsar_closed_unexpectedly"))
            .set_description(crate::i18n::tr_args(
                "main.the_details_were_saved_to",
                &[
                    ("info", info.to_string()),
                    ("n1", (path.display()).to_string()),
                ],
            ))
            .show();
    }));
}

fn main() -> eframe::Result {
    // Proceso de la ventanita de reproductor (Spotify, YouTube…): ver webview.rs.
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).is_some_and(|a| a == "--player") {
        webview::run(&args[2..]);
        return Ok(());
    }
    if args.get(1).is_some_and(|a| a == "--html") {
        webview::run_html(&args[2..]);
        return Ok(());
    }
    logging::init(&Workspace::default_dir());
    i18n::init(&std::env::var("PULSAR_LANG").unwrap_or_default());
    install_crash_log();
    let height = if std::env::var("PULSAR_TALL").is_ok() {
        1500.0
    } else {
        820.0
    };
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([
                if std::env::var("PULSAR_WIDE").is_ok() {
                    1900.0
                } else {
                    1280.0
                },
                height,
            ])
            .with_min_inner_size([720.0, 480.0])
            .with_title("Pulsar")
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
                    .unwrap_or_default(),
            ),
        ..Default::default()
    };
    eframe::run_native(
        "Pulsar",
        opts,
        Box::new(|cc| {
            egui_extras::install_image_loaders(&cc.egui_ctx);
            theme::setup_fonts(&cc.egui_ctx);
            Ok(Box::new(Boot::start(&cc.egui_ctx)))
        }),
    )
}

impl App {
    fn new(ws: Workspace, pws: pulsar_core::pws::Syncer) -> Self {
        let asset_dir = ws.root.join("assets");
        let first = ws
            .root_order
            .iter()
            .copied()
            .find(|id| ws.notes.get(id).is_some_and(|n| !n.trashed));
        let mut app = App {
            pws,
            pending_import: None,
            pending_export: None,
            assoc: None,
            identity: None,
            route: first.map(Route::Note).unwrap_or(Route::Dashboard),
            ws,
            back: vec![],
            fwd: vec![],
            ed: Default::default(),
            settings_tab: None,
            settings_last: Default::default(),
            last_route: Route::Dashboard,
            route_since: 0.0,
            db_ui: database::DbUi {
                asset_dir,
                ..Default::default()
            },
            cal: Default::default(),
            graph: Default::default(),
            page_ui: Default::default(),
            quick: None,
            float_sidebar: false,
            peek_armed: true,
            ytm: None,
            player_open: false,
            confirm_delete_db: None,
            confirm_empty_trash: false,
            save_error: None,
            btn_edit: None,
            btn_confirm: None,
            open_url: None,
            pending_covers: HashSet::new(),
            downloads: Default::default(),
            pdf: std::env::var("PULSAR_PDF")
                .ok()
                .map(|p| (p.into(), Some("Demo".to_string()))),
            shot: std::env::var("PULSAR_SHOT").ok().map(|p| (p, 0)),
        };
        // `pulsar.exe archivo.pws` (p. ej. con doble clic) propone importarlo.
        if let Some(a) = std::env::args().nth(1)
            && a.to_lowercase().ends_with(".pws")
        {
            app.begin_import(std::path::PathBuf::from(a));
        }
        app
    }
}

fn key(ctx: &egui::Context, k: Key, m: Modifiers) -> bool {
    ctx.input_mut(|i| i.modifiers.matches_exact(m) && i.consume_key(m, k))
}

impl App {
    fn global_keys(&mut self, ctx: &egui::Context) {
        if key(ctx, Key::K, Modifiers::COMMAND) || key(ctx, Key::P, Modifiers::COMMAND) {
            self.quick = if self.quick.is_some() {
                None
            } else {
                Some(search::Quick::default())
            };
        }
        if key(ctx, Key::N, Modifiers::COMMAND) {
            self.new_page(None);
        }
        if key(ctx, Key::Backslash, Modifiers::COMMAND) {
            self.ws.settings.sidebar_hidden = !self.ws.settings.sidebar_hidden;
            self.float_sidebar = false;
            self.peek_armed = false;
            self.ws.mark_meta();
        }
        if key(ctx, Key::ArrowLeft, Modifiers::ALT) {
            self.go_back();
        }
        if key(ctx, Key::ArrowRight, Modifiers::ALT) {
            self.go_forward();
        }
        if key(ctx, Key::S, Modifiers::COMMAND) {
            self.save(true);
        }
    }

    fn save(&mut self, force: bool) {
        match self.ws.flush(force, Duration::from_millis(700)) {
            Ok(()) => {
                if self.save_error.take().is_some() {
                    log::info!("Guardado recuperado");
                }
            }
            Err(e) => {
                let msg = e.to_string();
                if self.save_error.as_deref() != Some(msg.as_str()) {
                    log::error!("No se pudo guardar: {msg}");
                }
                self.save_error = Some(msg);
            }
        }
    }
}

impl eframe::App for App {
    /// Solo en modo captura: simula un arrastre del ratón para probar la selección
    /// (PULSAR_DRAG="x0,y0,x1,y1").
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
        let Some((_, frame)) = &self.shot else { return };
        // PULSAR_HOVER="x,y": deja el puntero quieto ahí (resaltados al pasar el ratón).
        if let Ok(spec) = std::env::var("PULSAR_HOVER") {
            let v: Vec<f32> = spec
                .split(',')
                .filter_map(|x| x.trim().parse().ok())
                .collect();
            if let [x, y] = v[..]
                && *frame >= 5
            {
                raw.events.push(egui::Event::PointerMoved(egui::pos2(x, y)));
            }
        }
        // PULSAR_WHEEL="dy": rueda del ratón (fotogramas 30 a 40) sobre el puntero (PULSAR_HOVER).
        if let Ok(dy) = std::env::var("PULSAR_WHEEL")
            && let Ok(dy) = dy.parse::<f32>()
            && (30..40).contains(frame)
        {
            raw.events.push(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, dy),
                modifiers: Default::default(),
            });
        }
        // PULSAR_CLICK2="x,y": segundo clic (fotogramas 50 y 51), p. ej. para abrir un submenú.
        if let Ok(spec) = std::env::var("PULSAR_CLICK2") {
            let v: Vec<f32> = spec
                .split(',')
                .filter_map(|x| x.trim().parse().ok())
                .collect();
            if let [x, y] = v[..] {
                let pos = egui::pos2(x, y);
                let btn = |pressed| egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                };
                match *frame {
                    49 => raw.events.push(egui::Event::PointerMoved(pos)),
                    50 => raw.events.push(btn(true)),
                    51 => raw.events.push(btn(false)),
                    _ => {}
                }
            }
        }
        // PULSAR_CLICK3="x,y": tercer clic (fotogramas 69 a 71).
        if let Ok(spec) = std::env::var("PULSAR_CLICK3") {
            let v: Vec<f32> = spec
                .split(',')
                .filter_map(|x| x.trim().parse().ok())
                .collect();
            if let [x, y] = v[..] {
                let pos = egui::pos2(x, y);
                let btn = |pressed| egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                };
                match *frame {
                    69 => raw.events.push(egui::Event::PointerMoved(pos)),
                    70 => raw.events.push(btn(true)),
                    71 => raw.events.push(btn(false)),
                    _ => {}
                }
            }
        }
        // PULSAR_PASTE="texto": pega ese texto en el bloque con foco (en el fotograma
        // PULSAR_PASTE_FRAME, 12 por defecto).
        let paste_at = std::env::var("PULSAR_PASTE_FRAME")
            .ok()
            .and_then(|f| f.parse().ok())
            .unwrap_or(12);
        if *frame == paste_at
            && let Ok(t) = std::env::var("PULSAR_PASTE")
        {
            raw.events.push(egui::Event::Paste(t));
        }
        let Ok(spec) = std::env::var("PULSAR_DRAG") else {
            return;
        };
        let v: Vec<f32> = spec
            .split(',')
            .filter_map(|x| x.trim().parse().ok())
            .collect();
        let [x0, y0, x1, y1] = v[..] else { return };
        let f = *frame as f32;
        let at = |t: f32| egui::pos2(x0 + (x1 - x0) * t, y0 + (y1 - y0) * t);
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        // PULSAR_CLICK=1: clic (pulsar y soltar) y luego mover sin botón.
        let click = std::env::var("PULSAR_CLICK").is_ok();
        match *frame {
            20 => raw.events.push(egui::Event::PointerMoved(at(0.0))),
            21 => raw.events.push(button(at(0.0), true)),
            22 if click => raw.events.push(button(at(0.0), false)),
            22..=33 => raw
                .events
                .push(egui::Event::PointerMoved(at((f - 21.0) / 12.0))),
            40 if std::env::var("PULSAR_DRAG_RELEASE").is_ok() => {
                raw.events.push(button(at(1.0), false))
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.ws.settings.follow_system
            && let Some(t) = ctx.system_theme()
        {
            self.ws.settings.dark = t == egui::Theme::Dark;
        }
        let themed = theme::choose(&self.ws.settings.theme_light, &self.ws.settings.theme_dark);
        if themed || theme::is_dark() != self.ws.settings.dark {
            theme::apply(ctx, self.ws.settings.dark);
        }
        theme::set_motion(ctx, self.ws.settings.motion);
        match (&self.shot, std::env::var("PULSAR_LANG")) {
            // En el modo captura PULSAR_LANG fuerza el idioma sin tocar los ajustes.
            (Some(_), Ok(l)) => i18n::apply(&l),
            _ => i18n::apply(&self.ws.settings.language),
        }
        board::set_enabled(self.ws.settings.exp_boards);
        iconset::set_prefs(
            self.ws.settings.icon_ask_color,
            &self.ws.settings.icon_color,
        );
        iconset::set_asset_dir(self.db_ui.asset_dir.clone());
        if let Some((ask, color)) = iconset::take_prefs_change() {
            self.ws.settings.icon_ask_color = ask;
            self.ws.settings.icon_color = color;
            self.ws.mark_meta();
        }
        self.global_keys(ctx);
        if !self.route_valid(&self.route.clone()) {
            self.route = Route::Dashboard;
        }
        let p = theme::pal();
        self.finish_downloads();

        // La barra fija se pliega y despliega animada (según el ajuste de animaciones).
        {
            let shown = !self.ws.settings.sidebar_hidden;
            let events = egui::SidePanel::left("sidebar")
                .resizable(true)
                .default_width(256.0)
                .width_range(200.0..=420.0)
                .frame(
                    egui::Frame::new()
                        .fill(p.sidebar)
                        .stroke(egui::Stroke::new(1.0, p.border)),
                )
                .show_separator_line(false)
                .show_animated(ctx, shown, |ui| {
                    sidebar::show(ui, &self.ws, &self.route, self.save_error.as_deref(), false)
                })
                .map(|r| r.inner)
                .unwrap_or_default();
            self.handle_sidebar(events);
        }

        // Puente con ytm-rs: se conecta al activarlo y se suelta al desactivarlo.
        if self.ws.settings.ytm_bridge != self.ytm.is_some() {
            self.ytm = self
                .ws
                .settings
                .ytm_bridge
                .then(|| ytm::Bridge::start(ctx.clone()));
            if self.ytm.is_none() {
                self.player_open = false;
            }
        }

        // Barra superior (h-14, border-b): buscador, tema y perfil.
        let hidden = self.ws.settings.sidebar_hidden;
        let header = egui::TopBottomPanel::top("header")
            .exact_height(56.0)
            .frame(
                egui::Frame::new()
                    .fill(p.bg)
                    .inner_margin(egui::Margin::symmetric(24, 0)),
            )
            .show(ctx, |ui| {
                views::header(ui, &self.ws, hidden, self.ytm.as_ref())
            })
            .inner;
        if !header.iter().any(|e| matches!(e, Ev::PeekSidebar)) {
            self.peek_armed = true;
        }
        self.handle_sidebar(header);
        if hidden {
            self.floating_sidebar(ctx);
        }

        self.handle_files(ctx);
        pdf_view::gc(ctx);
        let route = self.route.clone();
        // Transición entre páginas: aparece con un fundido y un leve ascenso.
        let now = ctx.input(|i| i.time);
        if self.route != self.last_route {
            self.last_route = self.route.clone();
            self.route_since = now;
        }
        let dur = theme::anim_time(0.26) as f64;
        let k = if dur <= 0.0 || self.shot.is_some() {
            1.0
        } else {
            ((now - self.route_since) / dur).clamp(0.0, 1.0)
        } as f32;
        if k < 1.0 {
            ctx.request_repaint();
        }
        let fade = egui::emath::easing::cubic_out(k);
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(p.bg))
            .show(ctx, |ui| {
                ui.set_opacity(fade);
                ui.add_space((1.0 - fade) * 14.0);
                if let Some((path, from)) = &self.pdf {
                    if files::viewer(ui, path, from.as_deref()) {
                        self.pdf = None;
                    }
                    return;
                }
                match route {
                    Route::Dashboard => {
                        let ev = views::dashboard(ui, &self.ws);
                        self.handle_sidebar(ev);
                    }
                    Route::Databases => {
                        let ev = views::databases(ui, &self.ws, &mut self.confirm_delete_db);
                        self.handle_sidebar(ev);
                    }
                    Route::Trash => {
                        let ev = views::trash(ui, &mut self.ws, &mut self.confirm_empty_trash);
                        self.handle_sidebar(ev);
                    }
                    Route::Graph => {
                        let mut changed = false;
                        let mut c = self.ws.settings.graph.clone();
                        let out =
                            graph_view::show(ui, &self.ws, &mut c, &mut self.graph, &mut changed);
                        if changed {
                            self.ws.settings.graph = c;
                            self.ws.mark_meta();
                        }
                        if let graph_view::Out::Open(k) = out {
                            use pulsar_core::graph::NodeRef;
                            match k {
                                NodeRef::Note(id) => self.go(Route::Note(id)),
                                NodeRef::Db(id) => self.go(Route::Database(id)),
                                NodeRef::Row(d, r) => self.db_ui.open_row = Some((d, r)),
                            }
                        }
                    }
                    Route::Calendar => {
                        let mut out = None;
                        egui::ScrollArea::vertical()
                            .id_salt("calendar")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.horizontal_top(|ui| {
                                    ui.add_space(48.0);
                                    ui.vertical(|ui| {
                                        ui.set_width((ui.available_width() - 48.0).max(300.0));
                                        out = Some(calendar::global_page(
                                            ui,
                                            &mut self.ws.databases,
                                            &mut self.cal,
                                        ));
                                    });
                                });
                            });
                        if let Some(out) = out {
                            if let Some(d) = out.changed {
                                self.ws.mark_db(d);
                            }
                            if out.open.is_some() {
                                self.db_ui.open_row = out.open;
                            }
                            if let Some(d) = out.open_db {
                                self.go(Route::Database(d));
                            }
                        }
                    }
                    Route::Database(id) => {
                        let mut changed = false;
                        let comp = pulsar_core::compute(&self.ws.databases, id);
                        self.db_ui.comps.insert(id, comp);
                        if let Some(db) = self.ws.databases.get_mut(&id) {
                            egui::ScrollArea::vertical()
                                .id_salt(("dbpage", id))
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    changed |= database::banner(ui, db, &mut self.db_ui);
                                    ui.horizontal_top(|ui| {
                                        ui.add_space(48.0);
                                        ui.vertical(|ui| {
                                            ui.set_width((ui.available_width() - 48.0).max(300.0));
                                            changed |= database::page(ui, db, &mut self.db_ui);
                                        });
                                    });
                                });
                        }
                        if changed {
                            self.ws.mark_db(id);
                        }
                    }
                    Route::Note(id) => {
                        let loading = self.pending_covers.contains(&id);
                        let actions = page::show(
                            ui,
                            &mut self.ws,
                            id,
                            &mut self.ed,
                            &mut self.db_ui,
                            &mut self.page_ui,
                            loading,
                        );
                        self.handle_page(ctx, actions);
                    }
                }
            });

        if let Some((d, _)) = self.db_ui.open_row
            && self.ws.databases.contains_key(&d)
        {
            let comp = pulsar_core::compute(&self.ws.databases, d);
            self.db_ui.comps.insert(d, comp);
        }
        // Se consulta siempre (abierta o no) para que la apertura se anime.
        let row_t = theme::pop_anim(
            ctx,
            egui::Id::new("row-peek-anim"),
            self.db_ui.open_row.is_some(),
        );
        if self.db_ui.open_row.is_some() {
            let titles: std::collections::HashMap<Id, (String, String)> = self
                .ws
                .notes
                .values()
                .filter(|n| !n.trashed)
                .map(|n| (n.id, (n.icon.clone(), n.display_title().to_string())))
                .collect();
            let out =
                database::row_window(ctx, &mut self.ws.databases, &mut self.db_ui, &titles, row_t);
            for db in out.changed {
                self.ws.mark_db(db);
            }
            for (db, row, a) in out.actions {
                self.row_action(db, row, a);
            }
        }
        self.db_requests();
        self.button_windows(ctx);
        board::end_frame(ctx);
        if self.player_open
            && let Some(b) = &self.ytm
        {
            player::window(ctx, b, &mut self.player_open);
        }
        self.quick_switcher(ctx);
        self.confirm_modals(ctx);
        self.import_modal(ctx);
        self.export_modal(ctx);
        let s_open = self.settings_tab.is_some();
        if let Some(t) = self.settings_tab {
            self.settings_last = t;
        }
        let s_t = theme::pop_anim(ctx, egui::Id::new("settings-anim"), s_open);
        if s_t > 0.0 {
            let mut tab = self.settings_tab.unwrap_or(self.settings_last);
            let assets = self.db_ui.asset_dir.clone();
            let on_data = tab == settings::Tab::Data;
            if on_data && self.assoc.is_none() {
                self.assoc = Some(services::assoc::is_registered());
            }
            if on_data && self.identity.is_none() {
                self.identity = Some(pulsar_core::signing::Identity::load_or_create(
                    &self.ws.root,
                ));
            }
            let info = settings::PwsInfo {
                identity: self
                    .identity
                    .as_ref()
                    .map(|i| (i.name.clone(), i.fingerprint())),
                trusted: if on_data {
                    pulsar_core::signing::load_trusted(&self.ws.root)
                        .into_iter()
                        .map(|t| (t.fingerprint, t.name))
                        .collect()
                } else {
                    Vec::new()
                },
                path: self.pws.path.clone(),
                size: self.pws.size(),
                error: self.pws.error(),
                busy: self.pws.busy(),
                saved_secs: self.pws.last_ok().map(|d| d.as_secs()),
                merged: self.pws.merged.map(|m| (m.updated + m.added, m.conflicts)),
                templates: if on_data {
                    pulsar_core::pws::list_templates(&pulsar_core::pws::templates_dir())
                        .into_iter()
                        .map(|(p, m)| (p, m.title, m.description))
                        .collect()
                } else {
                    Vec::new()
                },
                associated: self.assoc.unwrap_or(false),
            };
            let out = settings::show(ctx, &mut self.ws, &mut tab, &assets, s_t, &info);
            if s_open {
                self.settings_tab = (!out.close).then_some(tab);
            }
            if out.changed {
                self.ws.mark_meta();
            }
            if let Some(dir) = out.open_folder {
                let _ = std::process::Command::new("explorer").arg(dir).spawn();
            }
            if out.clear_map_cache {
                let _ = std::fs::remove_dir_all(assets.join("map"));
                self.db_ui.geo = Default::default();
            }
            if let Some(req) = out.pws {
                self.pws_request(req);
            }
        }

        self.shot_frame(ctx);

        // Cambios hechos desde fuera (p. ej. una IA por MCP): se recogen cada segundo.
        {
            let id = egui::Id::new("ext-check");
            let now = ctx.input(|i| i.time);
            let last: f64 = ctx.data(|d| d.get_temp(id)).unwrap_or(0.0);
            if now - last >= 1.0 {
                ctx.data_mut(|d| d.insert_temp(id, now));
                if self.ws.reload_external() {
                    ctx.request_repaint();
                }
            }
            ctx.request_repaint_after(Duration::from_millis(1000));
        }

        // Guardado: solo lo modificado, con espera corta para agrupar escrituras.
        if ctx.input(|i| i.viewport().close_requested()) {
            self.save(true);
            if let Err(e) = self.pws.flush_now() {
                log::error!("No se pudo guardar el .pws: {e}");
            }
            webview::inline::cleanup();
            logging::clean_exit(&self.ws.root);
        } else {
            self.save(false);
            self.pws.tick();
            if self.ws.is_dirty() {
                ctx.request_repaint_after(Duration::from_millis(750));
            }
        }
    }
}
