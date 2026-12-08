#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Pulsar: espacio de trabajo estilo Notion, 100% nativo (Rust + egui, sin navegador).

mod boot;
mod logging;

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
    pub(crate) mod gcal;
    pub(crate) mod player;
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
use editing::{button_ui, editor, embed, files, image_block, markdown, math, page, pdf_view};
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
    fn new(ws: Workspace) -> Self {
        let asset_dir = ws.root.join("assets");
        let first = ws
            .root_order
            .iter()
            .copied()
            .find(|id| ws.notes.get(id).is_some_and(|n| !n.trashed));
        App {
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
        }
    }
}

fn key(ctx: &egui::Context, k: Key, m: Modifiers) -> bool {
    ctx.input_mut(|i| i.modifiers.matches_exact(m) && i.consume_key(m, k))
}

impl App {
    /// Archivos arrastrados a la ventana y PDF pedidos desde las tarjetas.
    fn handle_files(&mut self, ctx: &egui::Context) {
        if let Some(p) = files::take_pdf() {
            let from = match self.route {
                Route::Note(id) => self
                    .ws
                    .notes
                    .get(&id)
                    .map(|n| n.display_title().to_string()),
                _ => None,
            };
            self.pdf = Some((p, from));
        }
        let page = match self.route {
            Route::Note(id) if self.pdf.is_none() => Some(id),
            _ => None,
        };
        files::hover_overlay(ctx, page.is_some());
        let dropped: Vec<std::path::PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        let Some(id) = page else { return };
        if dropped.is_empty() {
            return;
        }
        let new = files::blocks_for(&self.ws, &dropped);
        if new.is_empty() {
            return;
        }
        if let Some(n) = self.ws.notes.get_mut(&id) {
            let at = match n.blocks.last() {
                Some(b) if b.kind == pulsar_core::BlockKind::Paragraph && b.text.is_empty() => {
                    n.blocks.len() - 1
                }
                _ => n.blocks.len(),
            };
            n.blocks.splice(at..at, new);
            self.ws.touch_note(id);
        }
    }

    fn go(&mut self, r: Route) {
        if r != self.route {
            self.back.push(std::mem::replace(&mut self.route, r));
            self.fwd.clear();
            self.page_ui = Default::default();
            self.pdf = None;
        }
    }

    fn go_back(&mut self) {
        while let Some(r) = self.back.pop() {
            if self.route_valid(&r) {
                self.fwd.push(std::mem::replace(&mut self.route, r));
                return;
            }
        }
    }

    fn go_forward(&mut self) {
        while let Some(r) = self.fwd.pop() {
            if self.route_valid(&r) {
                self.back.push(std::mem::replace(&mut self.route, r));
                return;
            }
        }
    }

    fn route_valid(&self, r: &Route) -> bool {
        match r {
            Route::Note(id) => self.ws.notes.contains_key(id),
            Route::Database(id) => self.ws.databases.contains_key(id),
            Route::Graph => self.ws.settings.exp_graph,
            _ => true,
        }
    }

    fn new_page(&mut self, parent: Option<Id>) {
        let id = self.ws.create_note(parent);
        self.go(Route::Note(id));
        self.ed.pending_focus = None;
    }

    fn new_database(&mut self) {
        let id = self.ws.create_database(tr("main.new_database"));
        self.go(Route::Database(id));
    }

    fn pick_image(&self) -> Option<String> {
        log::info!("Eligiendo imagen…");
        let Some(path) = rfd::FileDialog::new()
            .add_filter(tr("main.images"), &["png", "jpg", "jpeg", "webp", "gif"])
            .pick_file()
        else {
            log::info!("Selector de imagen cerrado sin elegir archivo");
            return None;
        };
        match self.ws.import_asset(&path) {
            Ok(name) => Some(name),
            Err(e) => {
                log::error!("No se pudo importar la imagen {}: {e}", path.display());
                None
            }
        }
    }

    /// Configuración del botón al que apunta `t`.
    fn btn_cfg(&mut self, t: &BtnTarget) -> Option<&mut ButtonCfg> {
        match *t {
            BtnTarget::NoteBlock { note, block } => self
                .ws
                .notes
                .get_mut(&note)?
                .blocks
                .iter_mut()
                .find(|b| b.id == block)
                .map(|b| &mut **b.button.get_or_insert_with(Default::default)),
            BtnTarget::RowBlock { db, row, block } => self
                .ws
                .databases
                .get_mut(&db)?
                .rows
                .iter_mut()
                .find(|r| r.id == row)?
                .blocks
                .iter_mut()
                .find(|b| b.id == block)
                .map(|b| &mut **b.button.get_or_insert_with(Default::default)),
            BtnTarget::Column { db, col } => self
                .ws
                .databases
                .get_mut(&db)?
                .columns
                .iter_mut()
                .find(|c| c.id == col)
                .map(|c| c.button.get_or_insert_with(Default::default)),
        }
    }

    /// Marca como modificado lo que contiene el botón `t`.
    fn btn_touch(&mut self, t: &BtnTarget) {
        match *t {
            BtnTarget::NoteBlock { note, .. } => self.ws.touch_note(note),
            BtnTarget::RowBlock { db, .. } | BtnTarget::Column { db, .. } => self.ws.mark_db(db),
        }
    }

    /// Ejecuta los pasos del botón desde el paso `from`.
    fn btn_run(&mut self, t: BtnTarget, row: Option<Id>, from: usize) {
        let Some(cfg) = self.btn_cfg(&t).map(|c| c.clone()) else {
            return;
        };
        let mut ctx = pulsar_core::RunCtx {
            me: pulsar_core::user_name(),
            ..Default::default()
        };
        match t {
            BtnTarget::NoteBlock { note, block } => {
                let at = self
                    .ws
                    .notes
                    .get(&note)
                    .and_then(|n| n.blocks.iter().position(|b| b.id == block));
                ctx.note = at.map(|a| (note, a));
            }
            BtnTarget::RowBlock { db, .. } | BtnTarget::Column { db, .. } => {
                ctx.row = row.map(|r| (db, r));
            }
        }
        let out = self.ws.run_button(&cfg, &ctx, from);
        if let Some((text, next)) = out.confirm {
            self.btn_confirm = Some(BtnConfirm {
                target: t,
                row,
                text,
                next,
            });
            return;
        }
        match out.open {
            Some((pulsar_core::Open::Note(id), _)) => self.go(Route::Note(id)),
            Some((pulsar_core::Open::Row(d, r), full)) => {
                if full {
                    self.go(Route::Database(d));
                }
                self.db_ui.open_row = Some((d, r));
            }
            None => {}
        }
        if let Some(u) = out.url {
            let u = if u.contains("://") {
                u
            } else {
                format!("https://{u}")
            };
            self.open_url = Some(u);
        }
    }

    /// Ventana de configuración de un botón y diálogo de confirmación.
    fn button_windows(&mut self, ctx: &egui::Context) {
        if let Some(u) = self.open_url.take() {
            ctx.open_url(egui::OpenUrl::new_tab(u));
        }
        // Clic en un enlace interno del texto (`pulsar:note/ID` o `pulsar:db/ID`).
        if let Some(u) = ctx.data_mut(|d| d.remove_temp::<String>(egui::Id::new("nav-link"))) {
            let t = u.trim_start_matches("pulsar:");
            if let Some((k, id)) = t.split_once('/')
                && let Ok(id) = id.parse::<u64>()
            {
                match k {
                    "note" if self.ws.notes.contains_key(&id) => self.go(Route::Note(id)),
                    "db" if self.ws.databases.contains_key(&id) => self.go(Route::Database(id)),
                    _ => {}
                }
            }
        }
        // Una propiedad Botón pide su configuración desde el menú de la columna.
        if let Some(col) = ctx.data_mut(|d| d.remove_temp::<Id>(egui::Id::new("btn-edit-req")))
            && let Some(db) = self
                .ws
                .databases
                .values()
                .find(|d| d.column(col).is_some())
                .map(|d| d.id)
        {
            self.btn_edit = Some(BtnTarget::Column { db, col });
        }
        if let Some(t) = self.btn_edit.clone() {
            let Some(mut cfg) = self.btn_cfg(&t).map(|c| c.clone()) else {
                self.btn_edit = None;
                return;
            };
            let env = button_ui::Env {
                ws: &self.ws,
                has_row: matches!(t, BtnTarget::Column { .. } | BtnTarget::RowBlock { .. }),
                can_insert: matches!(t, BtnTarget::NoteBlock { .. }),
            };
            let (open, changed) = button_ui::window(ctx, &env, &mut cfg);
            if changed {
                let label = cfg.label.clone();
                if let Some(c) = self.btn_cfg(&t) {
                    *c = cfg;
                }
                // El bloque muestra el nombre del botón.
                if let BtnTarget::NoteBlock { note, block } = t {
                    self.with_block(note, block, |b| b.text = label);
                } else {
                    self.btn_touch(&t);
                }
            }
            if !open {
                self.btn_edit = None;
            }
        }
        if let Some(c) = self.btn_confirm.take() {
            match button_ui::confirm_dialog(ctx, &c.text) {
                Some(true) => self.btn_run(c.target, c.row, c.next),
                Some(false) => {}
                None => self.btn_confirm = Some(c),
            }
        }
    }

    fn with_block(&mut self, note: Id, block: Id, f: impl FnOnce(&mut Block)) {
        if let Some(b) = self
            .ws
            .notes
            .get_mut(&note)
            .and_then(|n| n.blocks.iter_mut().find(|b| b.id == block))
        {
            f(b);
            self.ws.touch_note(note);
        }
    }

    /// Acciones del editor dentro de la página de una fila de base de datos.
    fn row_action(&mut self, db: Id, row: Id, a: editor::Action) {
        let set = |ws: &mut Workspace, block: Id, f: &mut dyn FnMut(&mut Block)| {
            if let Some(b) = ws
                .databases
                .get_mut(&db)
                .and_then(|d| d.rows.iter_mut().find(|r| r.id == row))
                .and_then(|r| r.blocks.iter_mut().find(|b| b.id == block))
            {
                f(b);
                ws.mark_db(db);
            }
        };
        match a {
            editor::Action::OpenNote(id) => {
                self.db_ui.open_row = None;
                self.go(Route::Note(id));
            }
            editor::Action::OpenDb(id) => {
                self.db_ui.open_row = None;
                self.go(Route::Database(id));
            }
            editor::Action::NewSubpage(block) => {
                let child = self.ws.create_note(None);
                if let Some(n) = self.ws.notes.get_mut(&child) {
                    n.title = tr("main.new_page").into();
                }
                set(&mut self.ws, block, &mut |b| b.target = Some(child));
            }
            editor::Action::NewDatabase(block) => {
                let new = self.ws.create_database(tr("main.new_database"));
                set(&mut self.ws, block, &mut |b| b.target = Some(new));
            }
            editor::Action::PickImage(block) => {
                if let Some(name) = self.pick_image() {
                    set(&mut self.ws, block, &mut |b| b.src = name.clone());
                }
            }
            editor::Action::RunButton(block) => {
                self.btn_run(BtnTarget::RowBlock { db, row, block }, Some(row), 0);
            }
            editor::Action::EditButton(block) => {
                self.btn_edit = Some(BtnTarget::RowBlock { db, row, block });
            }
        }
    }

    fn handle_sidebar(&mut self, events: Vec<Ev>) {
        for e in events {
            match e {
                Ev::Go(r) => self.go(r),
                Ev::Search => self.quick = Some(search::Quick::default()),
                Ev::NewPage(parent) => self.new_page(parent),
                Ev::NewDatabase => self.new_database(),
                Ev::Toggle(id) => {
                    if let Some(n) = self.ws.notes.get_mut(&id) {
                        n.expanded = !n.expanded;
                        self.ws.touch_note(id);
                    }
                }
                Ev::Favorite(id) => {
                    if let Some(n) = self.ws.notes.get_mut(&id) {
                        n.favorite = !n.favorite;
                        self.ws.touch_note(id);
                    }
                }
                Ev::Duplicate(id) => {
                    if let Some(new) = self.ws.duplicate_note(id) {
                        self.go(Route::Note(new));
                    }
                }
                Ev::Trash(id) => self.trash(id),
                Ev::Move(id, parent) => {
                    self.ws.move_note(id, parent);
                }
                Ev::Player(cmd) => {
                    if let Some(b) = &self.ytm {
                        b.send(cmd);
                    }
                }
                Ev::OpenPlayer => self.player_open = !self.player_open,
                Ev::OpenSettings => self.settings_tab = Some(self.settings_tab.unwrap_or_default()),
                Ev::OpenRow(db, row) => self.db_ui.open_row = Some((db, row)),
                Ev::DismissNotices(keys) => {
                    // Las notificaciones de la IA se borran; las demás se recuerdan como descartadas.
                    let (ai, keys): (Vec<String>, Vec<String>) =
                        keys.into_iter().partition(|k| k.starts_with("ai:"));
                    if !ai.is_empty() {
                        let ids: Vec<String> = ai
                            .iter()
                            .filter_map(|k| k.strip_prefix("ai:").map(str::to_string))
                            .collect();
                        let _ = self.ws.dismiss_notices(&ids);
                    }
                    let d = &mut self.ws.settings.dismissed_notices;
                    d.extend(keys);
                    // Se conservan los 500 más recientes.
                    let extra = d.len().saturating_sub(500);
                    d.drain(..extra);
                    self.ws.mark_meta();
                }
                Ev::PeekSidebar => {
                    if self.peek_armed {
                        self.float_sidebar = true;
                    }
                }
                Ev::HideSidebar | Ev::ShowSidebar => {
                    self.float_sidebar = false;
                    self.peek_armed = false;
                    self.ws.settings.sidebar_hidden = matches!(e, Ev::HideSidebar);
                    self.ws.mark_meta();
                }
            }
        }
    }

    fn trash(&mut self, id: Id) {
        self.ws.trash_note(id);
        if let Route::Note(cur) = self.route
            && (cur == id || self.ws.is_descendant(cur, id))
        {
            self.route = Route::Dashboard;
        }
    }

    /// Descarga una imagen de portada en segundo plano; al llegar se guarda en assets/.
    fn download_cover(&mut self, ctx: &egui::Context, id: Id, url: String) {
        if !self.pending_covers.insert(id) {
            return;
        }
        let sink = self.downloads.clone();
        let ctx = ctx.clone();
        ehttp::fetch(ehttp::Request::get(url), move |res| {
            let r = match res {
                Ok(resp) if resp.ok => Ok(resp.bytes),
                Ok(resp) => Err(format!("HTTP {}", resp.status)),
                Err(e) => Err(e),
            };
            sink.lock().unwrap().push((id, r));
            ctx.request_repaint();
        });
    }

    fn finish_downloads(&mut self) {
        let done: Vec<_> = std::mem::take(&mut *self.downloads.lock().unwrap());
        for (id, r) in done {
            self.pending_covers.remove(&id);
            let saved = r.and_then(|bytes| {
                let ext = match image::guess_format(&bytes) {
                    Ok(image::ImageFormat::Png) => "png",
                    Ok(image::ImageFormat::WebP) => "webp",
                    Ok(image::ImageFormat::Gif) => "gif",
                    Ok(image::ImageFormat::Jpeg) => "jpg",
                    _ => return Err(tr("main.the_link_is_not_an").to_string()),
                };
                self.ws
                    .import_asset_bytes(&bytes, ext)
                    .map_err(|e| e.to_string())
            });
            match saved {
                Ok(name) => {
                    if let Some(n) = self.ws.notes.get_mut(&id) {
                        n.cover = Some(Cover::Image(name));
                        n.cover_pos = 0.5;
                        n.cover_zoom = 1.0;
                        self.ws.touch_note(id);
                    }
                }
                Err(e) => {
                    self.save_error = Some(crate::i18n::tr_args(
                        "main.could_not_download_the_cover",
                        &[("e", e.to_string())],
                    ))
                }
            }
        }
    }

    fn handle_page(&mut self, ctx: &egui::Context, actions: Vec<page::PageAction>) {
        use page::PageAction as A;
        for a in actions {
            match a {
                A::Open(id) => self.go(Route::Note(id)),
                A::Home => self.go(Route::Dashboard),
                A::CoverUrl(id, url) => self.download_cover(ctx, id, url),
                A::NewChild(id) => self.new_page(Some(id)),
                A::Duplicate(id) => {
                    if let Some(new) = self.ws.duplicate_note(id) {
                        self.go(Route::Note(new));
                    }
                }
                A::Trash(id) => self.trash(id),
                A::Restore(id) => self.ws.restore_note(id),
                A::DeleteForever(id) => {
                    self.ws.delete_note_forever(id);
                    self.route = Route::Trash;
                }
                A::MoveTo(id, parent) => {
                    self.ws.move_note(id, parent);
                }
                A::PickCover(id) => {
                    if let Some(name) = self.pick_image()
                        && let Some(n) = self.ws.notes.get_mut(&id)
                    {
                        n.cover = Some(Cover::Image(name));
                        n.cover_pos = 0.5;
                        n.cover_zoom = 1.0;
                        self.ws.touch_note(id);
                    }
                }
                A::DbChanged(db) => self.ws.mark_db(db),
                A::Editor(note, ea) => match ea {
                    editor::Action::OpenNote(id) => self.go(Route::Note(id)),
                    editor::Action::OpenDb(id) => self.go(Route::Database(id)),
                    editor::Action::NewSubpage(block) => {
                        let child = self.ws.create_note(Some(note));
                        if let Some(n) = self.ws.notes.get_mut(&child) {
                            n.title = tr("main.new_page").into();
                        }
                        self.with_block(note, block, |b| b.target = Some(child));
                    }
                    editor::Action::NewDatabase(block) => {
                        let db = self.ws.create_database(tr("main.new_database"));
                        self.with_block(note, block, |b| b.target = Some(db));
                    }
                    editor::Action::PickImage(block) => {
                        if let Some(name) = self.pick_image() {
                            self.with_block(note, block, |b| b.src = name);
                        }
                    }
                    editor::Action::RunButton(block) => {
                        self.btn_run(BtnTarget::NoteBlock { note, block }, None, 0);
                    }
                    editor::Action::EditButton(block) => {
                        self.btn_edit = Some(BtnTarget::NoteBlock { note, block });
                    }
                },
            }
        }
    }

    /// Peticiones de las bases de datos que necesitan diálogos o el sistema.
    fn db_requests(&mut self) {
        // Fila 0 = banner de la propia base de datos.
        if let Some((d, 0)) = self.db_ui.pick_cover
            && let Some(name) = self.pick_image()
            && let Some(db) = self.ws.databases.get_mut(&d)
        {
            db.cover = Some(Cover::Image(name));
            self.ws.mark_db(d);
        }
        if matches!(self.db_ui.pick_cover, Some((_, 0))) {
            self.db_ui.pick_cover = None;
        }
        if let Some((d, r)) = self.db_ui.pick_cover.take()
            && let Some(name) = self.pick_image()
            && let Some(row) = self
                .ws
                .databases
                .get_mut(&d)
                .and_then(|db| db.rows.iter_mut().find(|x| x.id == r))
        {
            row.cover = Some(Cover::Image(name));
            row.touch();
            self.ws.mark_db(d);
        }
        if let Some((d, r, c)) = self.db_ui.pick_files.take()
            && let Some(paths) = rfd::FileDialog::new()
                .set_title(tr("main.add_files"))
                .pick_files()
        {
            let names: Vec<String> = paths
                .iter()
                .filter_map(|p| self.ws.import_file(p).ok())
                .collect();
            if let Some(row) = self
                .ws
                .databases
                .get_mut(&d)
                .and_then(|db| db.rows.iter_mut().find(|x| x.id == r))
            {
                row.tags_mut(c).extend(names);
                row.touch();
                self.ws.mark_db(d);
            }
        }
        if let Some((d, r, c)) = self.db_ui.button_press.take() {
            self.btn_run(BtnTarget::Column { db: d, col: c }, Some(r), 0);
        }
        for (src, row, col, target, title) in std::mem::take(&mut self.db_ui.rel_create) {
            let new_id = self.ws.databases.get_mut(&target).map(|db| {
                let mut r = Row::new();
                if let Some(c0) = db.columns.first().map(|c| c.id) {
                    *r.text_mut(c0) = title;
                }
                let id = r.id;
                db.rows.push(r);
                db.ensure_seqs();
                id
            });
            if let Some(id) = new_id {
                self.ws.mark_db(target);
                let limit = self
                    .ws
                    .databases
                    .get(&src)
                    .and_then(|d| d.column(col))
                    .map_or(0, |c| c.rel_limit);
                if let Some(r) = self
                    .ws
                    .databases
                    .get_mut(&src)
                    .and_then(|db| db.rows.iter_mut().find(|x| x.id == row))
                {
                    if limit > 0 {
                        r.tags_mut(col).clear();
                    }
                    r.tags_mut(col).push(id.to_string());
                    r.touch();
                    self.ws.mark_db(src);
                }
            }
        }
        if let Some(path) = self.db_ui.open_path.take() {
            if path.exists() {
                let _ = std::process::Command::new("explorer").arg(&path).spawn();
            } else {
                self.save_error = Some(crate::i18n::tr_args(
                    "main.file_not_found",
                    &[("n0", (path.display()).to_string())],
                ));
            }
        }
    }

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

    fn quick_switcher(&mut self, ctx: &egui::Context) {
        let Some(q) = &mut self.quick else { return };
        match search::show(ctx, &self.ws, q, &self.db_ui.asset_dir) {
            search::Out::Keep => {}
            search::Out::Close => self.quick = None,
            search::Out::Open(hit) => {
                self.quick = None;
                match hit {
                    search::Hit::Note(id) => self.go(Route::Note(id)),
                    search::Hit::Db(id) => self.go(Route::Database(id)),
                    // Las filas se abren como página flotante, sin salir de donde estás.
                    search::Hit::Row(d, r) => self.db_ui.open_row = Some((d, r)),
                }
            }
            search::Out::Create(title) => {
                self.quick = None;
                self.new_page(None);
                if let Route::Note(id) = self.route
                    && let Some(n) = self.ws.notes.get_mut(&id)
                {
                    n.title = title;
                    self.ws.touch_note(id);
                }
            }
        }
    }

    /// Con la barra oculta, acercar el ratón al borde izquierdo asoma una barra flotante
    /// que se vuelve a esconder al salir de ella.
    fn floating_sidebar(&mut self, ctx: &egui::Context) {
        let p = theme::pal();
        let screen = ctx.screen_rect();
        let pointer = ctx.input(|i| i.pointer.hover_pos());
        let near_edge =
            pointer.is_some_and(|q| q.x <= screen.left() + 6.0 && q.y > screen.top() + 48.0);
        let blocked =
            self.quick.is_some() || self.settings_tab.is_some() || self.db_ui.open_row.is_some();
        if near_edge && !blocked {
            self.float_sidebar = true;
        }
        let dur = theme::anim_time(0.18);
        let t = if dur == 0.0 {
            if self.float_sidebar { 1.0 } else { 0.0 }
        } else {
            ctx.animate_bool_with_time(egui::Id::new("float-sidebar-anim"), self.float_sidebar, dur)
        };
        if t <= 0.0 {
            return;
        }
        // Curva suave: entra rápido y frena al final; se desliza poco y se funde.
        let e = egui::emath::easing::cubic_out(t);
        let w = 264.0;
        let top = 60.0;
        let h = (screen.height() - top - 14.0).max(200.0);
        let x = screen.left() + 8.0 - (1.0 - e) * 56.0;
        let area = egui::Area::new(egui::Id::new("float-sidebar"))
            .order(egui::Order::Foreground)
            .fade_in(false)
            .constrain(false)
            .fixed_pos(egui::pos2(x, top))
            .show(ctx, |ui| {
                ui.multiply_opacity(e);
                egui::Frame::new()
                    .fill(p.sidebar)
                    .stroke(egui::Stroke::new(1.0, p.border))
                    .corner_radius(10)
                    .shadow(egui::Shadow {
                        offset: [0, 8],
                        blur: 28,
                        spread: 0,
                        color: egui::Color32::from_black_alpha(60),
                    })
                    .show(ui, |ui| {
                        ui.set_width(w);
                        ui.set_height(h);
                        sidebar::show(ui, &self.ws, &self.route, self.save_error.as_deref(), true)
                    })
                    .inner
            });
        let zone = area.response.rect.expand(28.0);
        let busy = ctx.memory(|m| m.any_popup_open()) || ctx.dragged_id().is_some();
        if self.float_sidebar
            && self.shot.is_none()
            && !near_edge
            && !busy
            && pointer.is_none_or(|q| !zone.contains(q))
            && !ctx.input(|i| i.pointer.any_down())
        {
            self.float_sidebar = false;
        }
        if t < 1.0 {
            ctx.request_repaint();
        }
        self.handle_sidebar(area.inner);
    }

    fn confirm_modals(&mut self, ctx: &egui::Context) {
        let p = theme::pal();
        if let Some(id) = self.confirm_delete_db {
            let name = self
                .ws
                .databases
                .get(&id)
                .map(|d| d.display_name().to_string())
                .unwrap_or_default();
            let mut decision = None;
            let m = egui::Modal::new(egui::Id::new("confirm-db")).show(ctx, |ui| {
                ui.set_width(380.0);
                ui.label(
                    RichText::new(crate::i18n::tr_args(
                        "main.delete",
                        &[("name", name.to_string())],
                    ))
                    .strong()
                    .size(17.0),
                );
                ui.label(tr("main.all_its_rows_will_be"));
                ui.horizontal(|ui| {
                    if ui
                        .button(RichText::new(tr("main.delete_2")).color(p.danger))
                        .clicked()
                    {
                        decision = Some(true);
                    }
                    if ui.button(tr("main.cancel")).clicked() {
                        decision = Some(false);
                    }
                });
            });
            if decision == Some(true) {
                self.ws.delete_database(id);
                if self.route == Route::Database(id) {
                    self.route = Route::Databases;
                }
            }
            if decision.is_some() || m.should_close() {
                self.confirm_delete_db = None;
            }
        }
        if self.confirm_empty_trash {
            let mut decision = None;
            let m = egui::Modal::new(egui::Id::new("confirm-trash")).show(ctx, |ui| {
                ui.set_width(380.0);
                ui.label(
                    RichText::new(tr("main.empty_the_trash"))
                        .strong()
                        .size(17.0),
                );
                ui.label(tr("main.pages_are_deleted_forever"));
                ui.horizontal(|ui| {
                    if ui
                        .button(RichText::new(tr("main.empty")).color(p.danger))
                        .clicked()
                    {
                        decision = Some(true);
                    }
                    if ui.button(tr("main.cancel")).clicked() {
                        decision = Some(false);
                    }
                });
            });
            if decision == Some(true) {
                for id in self.ws.trash_roots() {
                    self.ws.delete_note_forever(id);
                }
            }
            if decision.is_some() || m.should_close() {
                self.confirm_empty_trash = false;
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
        let s_open = self.settings_tab.is_some();
        if let Some(t) = self.settings_tab {
            self.settings_last = t;
        }
        let s_t = theme::pop_anim(ctx, egui::Id::new("settings-anim"), s_open);
        if s_t > 0.0 {
            let mut tab = self.settings_tab.unwrap_or(self.settings_last);
            let assets = self.db_ui.asset_dir.clone();
            let out = settings::show(ctx, &mut self.ws, &mut tab, &assets, s_t);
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
        }

        if let Some((path, frame)) = &mut self.shot {
            *frame += 1;
            match std::env::var("PULSAR_ROUTE").as_deref() {
                // Base de ejemplo con propiedades de todos los tipos que tienen selector
                // (menús de cabecera y selectores de celda). Ver PULSAR_DRAG/PULSAR_CLICK.
                Ok("menus" | "menus:cal") if *frame == 1 => {
                    use pulsar_core::{Column, ColumnKind as CK, Row};
                    let classes = self.ws.create_database("Clases");
                    {
                        let db = self.ws.databases.get_mut(&classes).unwrap();
                        let t = db.title_col();
                        for n in [
                            "Calculo Integral",
                            "Computer Elements",
                            "Algebra Lineal",
                            "Korean",
                            "Biology",
                            "Physics",
                            "Maths",
                        ] {
                            let mut r = Row::new();
                            *r.text_mut(t) = n.into();
                            r.icon = "📒".into();
                            db.rows.push(r);
                        }
                        db.ensure_seqs();
                    }
                    let tasks = self.ws.create_database("Tareas");
                    let ids: Vec<_> = self.ws.databases[&classes]
                        .rows
                        .iter()
                        .map(|r| r.id)
                        .collect();
                    let db = self.ws.databases.get_mut(&tasks).unwrap();
                    let mut kind = Column::new("Tipo", CK::Select);
                    kind.options = vec![
                        pulsar_core::SelectOption {
                            name: "Exam".into(),
                            color: 8,
                        },
                        pulsar_core::SelectOption {
                            name: "Assignment".into(),
                            color: 0,
                        },
                    ];
                    let mut class = Column::new("Clase", CK::Relation);
                    class.relation = Some(classes);
                    let mut score = Column::new("Nota", CK::Number);
                    score.name = "Nota".into();
                    let mut fx = Column::new("Doble", CK::Formula);
                    fx.formula = "prop(\"Nota\") * 2".into();
                    let (kind_id, class_id, score_id, date_id, tags_id) = (
                        kind.id,
                        class.id,
                        score.id,
                        db.columns[3].id,
                        db.columns[2].id,
                    );
                    db.columns.extend([kind, class, score, fx]);
                    // Orden de las capturas: título, clase, tipo, fecha, estado, etiquetas…
                    let cols = std::mem::take(&mut db.columns);
                    let mut cols: Vec<Option<Column>> = cols.into_iter().map(Some).collect();
                    for i in [0usize, 5, 4, 3, 1, 2, 6, 7] {
                        if let Some(c) = cols[i].take() {
                            db.columns.push(c);
                        }
                    }
                    let t = db.title_col();
                    let today = chrono::Local::now().date_naive();
                    for (k, n) in ["Parcial 1", "Tarea semanal", "Informe de lab"]
                        .iter()
                        .enumerate()
                    {
                        let mut r = Row::new();
                        *r.text_mut(t) = (*n).into();
                        *r.text_mut(kind_id) = if k == 0 { "Exam" } else { "Assignment" }.into();
                        *r.text_mut(score_id) = format!("{}", 5 + k * 2);
                        *r.text_mut(date_id) =
                            format!("{}", today + chrono::Duration::days(k as i64 * 3));
                        r.tags_mut(class_id).push(ids[k].to_string());
                        r.tags_mut(tags_id).push("Clase".into());
                        db.rows.push(r);
                    }
                    db.ensure_seqs();
                    if let Some(c) = db.columns.iter_mut().find(|c| c.id == tags_id) {
                        c.options.push(pulsar_core::SelectOption {
                            name: "Clase".into(),
                            color: 5,
                        });
                    }
                    db.views[0].calcs.push((score_id, pulsar_core::Calc::Sum));
                    if let Ok(e) = std::env::var("PULSAR_ROWICON") {
                        let id = db.add_template();
                        let tc = db.title_col();
                        let t = db.templates.last_mut().unwrap();
                        t.icon = e;
                        t.cover = Some(pulsar_core::Cover::Gradient(3));
                        *t.text_mut(tc) = "Entrega de clase".into();
                        t.blocks
                            .push(pulsar_core::Block::new(pulsar_core::BlockKind::Paragraph));
                        t.blocks[0].text = "Objetivos de la sesión".into();
                        db.default_template = Some(id);
                        let id2 = db.add_template();
                        db.templates.last_mut().unwrap().icon = "📝".into();
                        *db.templates.last_mut().unwrap().text_mut(tc) = "Apuntes".into();
                        let _ = id2;
                    }
                    if let Ok(e) = std::env::var("PULSAR_COLICON") {
                        db.columns[1].icon = e;
                    }
                    if let Ok(v) = std::env::var("PULSAR_DATE") {
                        *db.rows[0].text_mut(date_id) = v;
                    }
                    if let Ok(scale) = std::env::var("PULSAR_TL") {
                        let today = chrono::Local::now()
                            .date_naive()
                            .format("%Y-%m-%d")
                            .to_string();
                        for (k, t) in ["09:30/%d 11:00", "13:00/%d 14:30", "16:00/%d 17:00"]
                            .iter()
                            .enumerate()
                        {
                            *db.rows[k].text_mut(date_id) =
                                format!("{today} {}", t.replace("%d", &today));
                        }
                        let mut v = pulsar_core::View::new(pulsar_core::ViewKind::Timeline);
                        v.date_col = Some(date_id);
                        self.db_ui.tl_scale.insert(v.id, u8::from(scale == "day"));
                        db.views.push(v);
                        db.active_view = db.views.len() - 1;
                    }
                    self.ws.mark_db(classes);
                    self.ws.mark_db(tasks);
                    // PULSAR_TPLMENU=menu abre el desplegable de plantillas; =edit edita la primera.
                    match std::env::var("PULSAR_TPLMENU").as_deref() {
                        Ok("menu") => ctx
                            .data_mut(|d| d.insert_temp(egui::Id::new(("tpl-menu", tasks)), true)),
                        Ok("edit") => {
                            if let Some(t) = self.ws.databases[&tasks].templates.first() {
                                self.db_ui.open_row = Some((tasks, t.id));
                            }
                        }
                        _ => {}
                    }
                    self.route = if std::env::var("PULSAR_ROUTE").as_deref() == Ok("menus:cal") {
                        Route::Calendar
                    } else {
                        Route::Database(tasks)
                    };
                }
                // Textos largos en la primera columna (PULSAR_WRAP=1 los ajusta en varias líneas).
                Ok("wrap") if *frame == 1 => {
                    if let Some(d) = self.ws.db_order.first().copied() {
                        let db = self.ws.databases.get_mut(&d).unwrap();
                        let t = db.title_col();
                        for (k, r) in db.rows.iter_mut().enumerate() {
                            if k % 2 == 0 {
                                *r.text_mut(t) =
                                    "Una tarea con un título muy largo que no cabe en la columna"
                                        .into();
                            }
                        }
                        if std::env::var("PULSAR_WRAP").is_ok() {
                            let v = db.active_view;
                            db.views[v].wrap_cols.push(t);
                        }
                        self.route = Route::Database(d);
                    }
                }
                Ok("dashboard") if *frame == 1 => self.route = Route::Dashboard,
                Ok("db") if *frame == 1 => {
                    self.route = self
                        .ws
                        .db_order
                        .first()
                        .map(|d| Route::Database(*d))
                        .unwrap_or(Route::Dashboard)
                }
                Ok("board") if *frame == 1 => {
                    if let Some(d) = self.ws.db_order.first().copied() {
                        self.ws.databases.get_mut(&d).unwrap().active_view = 1;
                        self.route = Route::Database(d);
                    }
                }
                Ok("viewmenu" | "viewchips") if *frame == 1 => {
                    if let Some(d) = self.ws.db_order.first().copied() {
                        let db = self.ws.databases.get_mut(&d).unwrap();
                        let (c_name, c_state) = (db.columns[0].id, db.columns[1].id);
                        use pulsar_core::{Filter, FilterOp, Sort, View, ViewKind};
                        for k in [
                            ViewKind::Gallery,
                            ViewKind::List,
                            ViewKind::Timeline,
                            ViewKind::Chart,
                            ViewKind::Feed,
                        ] {
                            db.views.push(View::new(k));
                        }
                        let v = &mut db.views[0];
                        v.sorts.push(Sort {
                            col: c_name,
                            desc: false,
                        });
                        v.filters.push(Filter {
                            col: c_state,
                            op: FilterOp::Neq,
                            value: "Listo".into(),
                        });
                        v.search = "e".into();
                        self.route = Route::Database(d);
                    }
                }
                // Selecciona texto del primer párrafo para ver la barra flotante.
                Ok("selbar") if *frame == 5 => {
                    if let Route::Note(id) = self.route
                        && let Some(b) = self.ws.notes[&id]
                            .blocks
                            .iter()
                            .find(|b| b.kind.is_text() && b.text.chars().count() > 12)
                    {
                        let eid = editor::tid(b.id);
                        let mut st = egui::TextEdit::load_state(ctx, eid).unwrap_or_default();
                        st.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                            egui::text::CCursor::new(0),
                            egui::text::CCursor::new(9),
                        )));
                        st.store(ctx, eid);
                        ctx.memory_mut(|m| m.request_focus(eid));
                    }
                }
                // Galería con portadas en degradado en las tarjetas.
                Ok("gallerycover") if *frame == 1 => {
                    if let Some(d) = self.ws.db_order.first().copied() {
                        use pulsar_core::{Cover, View, ViewKind};
                        let db = self.ws.databases.get_mut(&d).unwrap();
                        db.views.push(View::new(ViewKind::Gallery));
                        db.active_view = db.views.len() - 1;
                        for (k, r) in db.rows.iter_mut().enumerate() {
                            r.cover = Some(Cover::Gradient((k as u8 * 3) % 10));
                        }
                        self.route = Route::Database(d);
                    }
                }
                // Colores de ejemplo en los primeros bloques de texto (menú Color del asa).
                Ok("blockmenu") if *frame == 1 => {
                    if let Route::Note(id) = self.route
                        && let Some(n) = self.ws.notes.get_mut(&id)
                    {
                        let mut k = 0u8;
                        for b in n
                            .blocks
                            .iter_mut()
                            .filter(|b| b.kind.is_text() && !b.text.is_empty())
                        {
                            k += 1;
                            match k {
                                1 => b.color = 6,
                                2 => b.bg = 4,
                                3 => (b.color, b.bg) = (9, 2),
                                _ => {}
                            }
                        }
                    }
                }
                Ok("blockmenu") if *frame == 3 => {
                    if let Route::Note(id) = self.route
                        && let Some(n) = self.ws.notes.get(&id)
                        && let Some(b) = n
                            .blocks
                            .iter()
                            .find(|b| b.kind.is_text() && !b.text.is_empty())
                    {
                        ctx.memory_mut(|m| m.open_popup(egui::Id::new(("bmenu", b.id))));
                    }
                }
                Ok("viewmenu") if *frame == 3 => {
                    if let Some(d) = self.ws.db_order.first() {
                        let vid = self.ws.databases[d].views[0].id;
                        ctx.memory_mut(|m| m.open_popup(egui::Id::new(("view-menu", vid))));
                    }
                }
                Ok("calendar") if *frame == 1 => self.route = Route::Calendar,
                Ok(v) if *frame == 1 && v.starts_with("calv:") => {
                    use cal_views::CalView;
                    self.route = Route::Calendar;
                    self.cal.view = match &v[5..] {
                        "day" => CalView::Day,
                        "4" => CalView::Days4,
                        "week" => CalView::Week,
                        "year" => CalView::Year,
                        "agenda" => CalView::Agenda,
                        _ => CalView::Month,
                    };
                    if let Some(d) = self.ws.db_order.first().copied() {
                        let db = self.ws.databases.get_mut(&d).unwrap();
                        if let Some(col) = db
                            .columns
                            .iter()
                            .find(|c| c.kind == pulsar_core::ColumnKind::Date)
                            .map(|c| c.id)
                        {
                            let today = chrono::Local::now()
                                .date_naive()
                                .format("%Y-%m-%d")
                                .to_string();
                            for (k, t) in ["09:00", "14:30", "14:45"].iter().enumerate() {
                                if let Some(r) = db.rows.get_mut(k) {
                                    *r.text_mut(col) = format!("{today} {t}");
                                }
                            }
                        }
                    }
                }
                Ok(v) if *frame == 1 && v.starts_with("view:") => {
                    let kind = pulsar_core::ViewKind::ALL
                        .into_iter()
                        .find(|k| format!("view:{:?}", k).eq_ignore_ascii_case(v));
                    if let (Some(kind), Some(d)) = (kind, self.ws.db_order.first().copied()) {
                        let db = self.ws.databases.get_mut(&d).unwrap();
                        match db.views.iter().position(|x| x.kind == kind) {
                            Some(k) => db.active_view = k,
                            None => {
                                let mut nv = pulsar_core::View::new(kind);
                                nv.group_by =
                                    db.columns.iter().find(|c| c.kind.groupable()).map(|c| c.id);
                                db.views.push(nv);
                                db.active_view = db.views.len() - 1;
                            }
                        }
                        self.route = Route::Database(d);
                    }
                }
                Ok("search") if *frame == 1 => {
                    self.quick = Some(search::Quick::with_query(
                        &std::env::var("PULSAR_QUERY").unwrap_or_default(),
                    ))
                }
                Ok("slash") if *frame == 3 => {
                    if let Route::Note(id) = self.route
                        && let Some(n) = self.ws.notes.get_mut(&id)
                        && let Some(b) = n
                            .blocks
                            .iter_mut()
                            .find(|b| b.kind == pulsar_core::BlockKind::Todo)
                    {
                        b.kind = pulsar_core::BlockKind::Paragraph;
                        // PULSAR_SLASH="imagen": filtra el menú (para probar clics en él).
                        b.text = format!("/{}", std::env::var("PULSAR_SLASH").unwrap_or_default());
                        self.ed.pending_focus = Some((b.id, b.text.chars().count()));
                    }
                }
                Ok("gallery") if *frame == 1 => {
                    if let Some(d) = self.ws.db_order.first().copied() {
                        let db = self.ws.databases.get_mut(&d).unwrap();
                        if let Some(k) = db
                            .views
                            .iter()
                            .position(|v| v.kind == pulsar_core::ViewKind::Gallery)
                        {
                            db.active_view = k;
                        } else {
                            db.views
                                .push(pulsar_core::View::new(pulsar_core::ViewKind::Gallery));
                            db.active_view = db.views.len() - 1;
                        }
                        self.route = Route::Database(d);
                    }
                }
                Ok("float") if *frame == 1 => {
                    self.ws.settings.sidebar_hidden = true;
                    self.float_sidebar = true;
                }
                Ok("settings") if *frame == 1 => {
                    self.settings_tab = Some(settings::Tab::Appearance)
                }
                Ok("mcp") if *frame == 1 => {
                    self.ws.settings.mcp.enabled = true;
                    self.settings_tab = Some(settings::Tab::Mcp)
                }
                Ok("accounts") if *frame == 1 => self.settings_tab = Some(settings::Tab::Accounts),
                Ok("shortcuts") if *frame == 1 => {
                    self.settings_tab = Some(settings::Tab::Shortcuts)
                }
                Ok("experimental") if *frame == 1 => {
                    self.settings_tab = Some(settings::Tab::Experimental)
                }
                Ok("player") if *frame == 1 => {
                    self.ws.settings.ytm_bridge = true;
                    self.player_open = true;
                }
                Ok("datatab") if *frame == 1 => self.settings_tab = Some(settings::Tab::Data),
                Ok("fx" | "fxnotif") if *frame == 1 => {
                    if let Some(d) = self.ws.db_order.first().copied() {
                        self.route = Route::Database(d);
                        let db = self.ws.databases.get_mut(&d).unwrap();
                        let mut a =
                            pulsar_core::Column::new("Plazo", pulsar_core::ColumnKind::Formula);
                        a.formula =
                            r#"if(prop("Fecha") < today(), style("Vencida", "red"), "En plazo")"#
                                .into();
                        let mut b =
                            pulsar_core::Column::new("Aviso", pulsar_core::ColumnKind::Formula);
                        b.formula = r#"notify(prop("Fecha") < today() + 0, "Vencida: " + prop("Nombre"), prop("Fecha"))"#.into();
                        db.columns.extend([a, b]);
                    }
                }
                Ok("fx") if *frame == 4 => {
                    if let Some(d) = self.ws.db_order.first().copied()
                        && let Some(c) = self.ws.databases[&d]
                            .columns
                            .iter()
                            .find(|c| c.name == "Plazo")
                    {
                        formula_ui::request_open(ctx, c.id);
                    }
                }
                Ok("fxnotif") if *frame == 6 => {
                    ctx.memory_mut(|m| m.open_popup(egui::Id::new("notifications")))
                }
                Ok("notifx") if *frame == 3 => {
                    ctx.data_mut(|d| d.insert_temp(egui::Id::new("notify-how"), true));
                    ctx.memory_mut(|m| m.open_popup(egui::Id::new("notifications")))
                }
                Ok("vs") if *frame == 1 => {
                    if let Some(d) = self.ws.db_order.first().copied() {
                        self.route = Route::Database(d);
                        self.ws.databases.get_mut(&d).unwrap().active_view = 0;
                        if std::env::var("PULSAR_VS_PAGE").as_deref() == Ok("apply") {
                            let db = self.ws.databases.get_mut(&d).unwrap();
                            let status = db.columns[1].id;
                            let v = &mut db.views[0];
                            v.v_lines = true;
                            v.limit = 3;
                            v.colors.push(pulsar_core::ColorRule {
                                filter: pulsar_core::Filter {
                                    col: status,
                                    op: pulsar_core::FilterOp::Eq,
                                    value: "Listo".into(),
                                },
                                color: 4,
                            });
                        }
                    }
                }
                Ok("vs") if *frame == 4 => {
                    if let Some(d) = self.ws.db_order.first().copied()
                        && let Some(v) = self.ws.databases[&d].views.first()
                    {
                        let page = std::env::var("PULSAR_VS_PAGE").unwrap_or_default();
                        view_settings::shot_open(ctx, v.id, &page);
                    }
                }
                Ok("notif") if *frame == 3 => {
                    ctx.memory_mut(|m| m.open_popup(egui::Id::new("notifications")))
                }
                Ok("blocks") if *frame == 1 => {
                    if let Route::Note(id) = self.route
                        && let Some(n) = self.ws.notes.get_mut(&id)
                    {
                        use pulsar_core::BlockKind as K;
                        let mut yt = Block::new(K::Embed);
                        yt.src = "https://www.youtube.com/watch?v=dQw4w9WgXcQ".into();
                        let mut web = Block::new(K::Embed);
                        web.src = "https://www.rust-lang.org/".into();
                        let mut img = Block::new(K::Image);
                        img.src = "test.png".into();
                        img.width = 0.5;
                        n.cover = None;
                        n.blocks = vec![
                            Block::text(K::H2, "Insertados"),
                            web,
                            {
                                let mut sp = Block::new(K::Embed);
                                sp.src = "https://open.spotify.com/playlist/0vvXsWCC9xrXsKd4FyS8kM"
                                    .into();
                                sp
                            },
                            yt,
                            img,
                        ];
                    }
                }
                Ok("colbug") if *frame == 1 => {
                    if let Route::Note(id) = self.route
                        && let Some(n) = self.ws.notes.get_mut(&id)
                        && let Some(d) = self.ws.db_order.first().copied()
                    {
                        use pulsar_core::BlockKind as K;
                        n.cover = None;
                        let g = pulsar_core::new_id();
                        let mut db = Block::new(K::Database);
                        db.target = Some(d);
                        let mut img = Block::new(K::Image);
                        img.src = "small150.png".into();
                        img.width = 0.6;
                        let mut card = Block::new(K::Embed);
                        card.src = "https://indify.co/".into();
                        for (b, col, w) in [
                            (&mut db, 0u8, 0.15f32),
                            (&mut img, 1, 0.85),
                            (&mut card, 1, 0.85),
                        ] {
                            b.group = g;
                            b.col = col;
                            b.colw = w;
                        }
                        n.blocks = vec![Block::text(K::H2, "Columnas"), db, img, card];
                    }
                }
                Ok("col3") if *frame == 1 => {
                    if let Route::Note(id) = self.route
                        && let Some(n) = self.ws.notes.get_mut(&id)
                        && let Some(d) = self.ws.db_order.first().copied()
                    {
                        use pulsar_core::BlockKind as K;
                        n.cover = None;
                        let g = pulsar_core::new_id();
                        let mut left =
                            Block::text(K::Paragraph, "Columna izquierda con texto de ejemplo");
                        let mut db = Block::new(K::Database);
                        db.target = Some(d);
                        let mut right =
                            Block::text(K::Paragraph, "Columna derecha con texto de ejemplo");
                        for (b, col, w) in [
                            (&mut left, 0u8, 1.0f32),
                            (&mut db, 1, 2.0),
                            (&mut right, 2, 1.0),
                        ] {
                            b.group = g;
                            b.col = col;
                            b.colw = w;
                        }
                        n.blocks = vec![Block::text(K::H2, "Tres columnas"), left, db, right];
                        if std::env::var("PULSAR_HIDETITLE").is_ok()
                            && let Some(d) = self.ws.databases.get_mut(&d)
                            && let Some(v) = d.views.get_mut(d.active_view)
                        {
                            v.hide_title = true;
                        }
                    }
                }
                Ok("imgs") if *frame == 1 => {
                    if let Route::Note(id) = self.route
                        && let Some(n) = self.ws.notes.get_mut(&id)
                    {
                        use pulsar_core::BlockKind as K;
                        n.cover = None;
                        let mut a = Block::new(K::Image);
                        a.src = "small150.png".into();
                        a.width = 0.4;
                        let mut b = Block::new(K::Image);
                        b.src = "small150.png".into();
                        b.width = 0.45;
                        b.crop = [0.15, 0.2, 0.15, 0.1];
                        if std::env::var("PULSAR_CROP").is_ok() {
                            ctx.data_mut(|d| {
                                d.insert_temp(
                                    egui::Id::new(("img-crop", a.id)),
                                    [0.1f32, 0.15, 0.2, 0.1],
                                )
                            });
                        }
                        n.blocks = vec![Block::text(K::H2, "Imágenes"), a, b];
                    }
                }
                Ok("imgempty") if *frame == 1 => {
                    if let Route::Note(id) = self.route
                        && let Some(n) = self.ws.notes.get_mut(&id)
                    {
                        use pulsar_core::BlockKind as K;
                        n.cover = None;
                        let img = Block::new(K::Image);
                        if std::env::var("PULSAR_OPEN_PICKER").is_ok() {
                            crate::embed::want_image_picker(img.id);
                        }
                        n.blocks = vec![Block::text(K::H2, "Imagen"), img];
                        if std::env::var("PULSAR_WITH_PLAYER").is_ok() {
                            let mut sp = Block::new(K::Embed);
                            sp.src =
                                "https://open.spotify.com/playlist/0vvXsWCC9xrXsKd4FyS8kM".into();
                            n.blocks.push(sp);
                        }
                    }
                }
                Ok("links" | "paste") if *frame == 1 => {
                    if let Route::Note(id) = self.route
                        && let Some(n) = self.ws.notes.get_mut(&id)
                    {
                        use pulsar_core::BlockKind as K;
                        let mut file = Block::new(K::Embed);
                        file.src = "files/x/Informe trimestral.pdf".into();
                        let empty = Block::new(K::Embed);
                        let para = Block::text(K::Paragraph, "Lista: ");
                        if std::env::var("PULSAR_ROUTE").as_deref() == Ok("paste") {
                            self.ed.pending_focus = Some((para.id, 7));
                        } else {
                            crate::embed::want_focus(empty.id);
                        }
                        n.cover = None;
                        n.blocks = vec![
                            Block::text(K::H2, "Enlaces"),
                            Block::text(
                                K::Paragraph,
                                "Docs en https://www.rust-lang.org/learn y la [guía de egui](https://docs.rs/egui) para leer.",
                            ),
                            para,
                            file,
                            empty,
                        ];
                    }
                }
                Ok("gallery") if *frame == 2 => {
                    if let Some(d) = self.ws.db_order.first().copied() {
                        let db = self.ws.databases.get_mut(&d).unwrap();
                        db.rows[0].cover = Some(Cover::Image("test.png".into()));
                        db.rows[2].cover = Some(Cover::Gradient(4));
                        // PULSAR_GALSIZE=0|1|2 y PULSAR_GALPREV=1: tamaño y vista previa de las tarjetas.
                        if let Some(v) = db
                            .views
                            .iter_mut()
                            .find(|v| v.kind == pulsar_core::ViewKind::Gallery)
                        {
                            if let Ok(k) = std::env::var("PULSAR_GALSIZE") {
                                v.card_size = k.parse().unwrap_or(1);
                            }
                            if std::env::var("PULSAR_GALPREV").is_ok() {
                                v.card_preview = 1;
                            }
                        }
                    }
                }
                Ok("peek") if *frame == 1 => {
                    if let Some(d) = self.ws.db_order.first().copied() {
                        let db = self.ws.databases.get_mut(&d).unwrap();
                        let row = &mut db.rows[1];
                        row.icon = "📝".into();
                        row.blocks = vec![
                            Block::text(
                                pulsar_core::BlockKind::Callout,
                                "Entregar el borrador antes del viernes · revisar con el equipo.",
                            ),
                            Block::text(pulsar_core::BlockKind::H2, "Temario"),
                            Block::text(pulsar_core::BlockKind::Bullet, "Introducción y objetivos"),
                            Block::text(
                                pulsar_core::BlockKind::Bullet,
                                "Instalación y primeros pasos",
                            ),
                            Block::text(pulsar_core::BlockKind::Todo, "Capturas de pantalla"),
                        ];
                        row.cover = Some(Cover::Gradient(2));
                        self.db_ui.open_row = Some((d, row.id));
                        self.route = Route::Database(d);
                    }
                }
                Ok("graph") if *frame == 1 => {
                    self.ws.settings.exp_graph = true;
                    // Unas cuantas páginas enlazadas para que el grafo tenga forma.
                    use pulsar_core::BlockKind as K;
                    let root = self.ws.create_note(None);
                    self.ws.notes.get_mut(&root).unwrap().title = "Proyecto Pulsar".into();
                    let mut kids = vec![];
                    for t in [
                        "Diseño",
                        "Ideas",
                        "Reuniones",
                        "Hoja de ruta",
                        "Investigación",
                    ] {
                        let k = self.ws.create_note(Some(root));
                        self.ws.notes.get_mut(&k).unwrap().title = t.into();
                        kids.push(k);
                    }
                    for (i, t) in [
                        "Paleta de colores",
                        "Tipografía",
                        "Iconos",
                        "Lluvia de ideas",
                        "Acta 1",
                        "Acta 2",
                        "Q1",
                        "Q2",
                        "Fuentes",
                    ]
                    .iter()
                    .enumerate()
                    {
                        let k = self.ws.create_note(Some(kids[i * kids.len() / 9]));
                        self.ws.notes.get_mut(&k).unwrap().title = (*t).into();
                    }
                    let welcome = self.ws.root_order[0];
                    for (from, to) in [
                        (kids[1], kids[0]),
                        (kids[3], kids[2]),
                        (kids[4], welcome),
                        (kids[1], welcome),
                    ] {
                        let mut b = Block::new(K::Page);
                        b.target = Some(to);
                        self.ws.notes.get_mut(&from).unwrap().blocks.push(b);
                    }
                    if let Some(d) = self.ws.db_order.first().copied() {
                        let mut b = Block::new(K::Database);
                        b.target = Some(d);
                        self.ws.notes.get_mut(&kids[3]).unwrap().blocks.push(b);
                    }
                    self.route = Route::Graph;
                }
                Ok("boards" | "boardfull" | "frame") if *frame == 1 => {
                    self.ws.settings.exp_boards = true;
                    if let Route::Note(id) = self.route {
                        use pulsar_core::BlockKind as K;
                        let mut mm = Block::new(K::Board);
                        mm.board = Some(Box::new(board::template(1)));
                        let mut demo = Block::new(K::Board);
                        demo.board = Some(Box::new(board::shot_demo(Some(id))));
                        let n = self.ws.notes.get_mut(&id).unwrap();
                        n.cover = None;
                        n.blocks = if std::env::var("PULSAR_ROUTE").as_deref() == Ok("frame") {
                            vec![Block::text(K::H2, "Frame"), demo, Block::new(K::Paragraph)]
                        } else {
                            vec![
                                Block::text(K::H2, "Mapa mental"),
                                mm,
                                Block::text(K::H2, "Frame"),
                                demo,
                                Block::new(K::Paragraph),
                            ]
                        };
                    }
                }
                Ok("boardfull") if *frame == 3 => {
                    if let Route::Note(id) = self.route
                        && let Some(b) = self.ws.notes[&id]
                            .blocks
                            .iter()
                            .filter(|b| b.kind == pulsar_core::BlockKind::Board)
                            .nth(1)
                    {
                        board::shot_open(b.id, &std::env::var("PULSAR_TOOL").unwrap_or_default());
                    }
                }
                // Bloque botón con pasos: PULSAR_BTN=edit abre su editor, =run lo ejecuta.
                Ok("button") if *frame == 1 => {
                    if let Route::Note(id) = self.route {
                        use pulsar_core::{Assign, BlockKind as K, ButtonCfg, PageRef, Step};
                        let tasks = self.ws.db_order.first().copied();
                        let mut b = Block::new(K::Button);
                        b.button = Some(Box::new(ButtonCfg {
                            label: "Reportar un error".into(),
                            icon: "🐞".into(),
                            steps: vec![
                                Step::AddPage {
                                    db: tasks,
                                    props: Vec::<Assign>::new(),
                                },
                                Step::OpenPage {
                                    page: PageRef::Created,
                                    full: false,
                                },
                                Step::Confirm {
                                    text: "¿Seguro?".into(),
                                },
                            ],
                        }));
                        let bid = b.id;
                        let n = self.ws.notes.get_mut(&id).unwrap();
                        n.cover = None;
                        n.blocks = vec![Block::text(K::H2, "Botones"), b, Block::new(K::Paragraph)];
                        match std::env::var("PULSAR_BTN").as_deref() {
                            Ok("edit") => {
                                self.btn_edit = Some(BtnTarget::NoteBlock {
                                    note: id,
                                    block: bid,
                                })
                            }
                            Ok("run") => {
                                self.btn_confirm = Some(BtnConfirm {
                                    target: BtnTarget::NoteBlock {
                                        note: id,
                                        block: bid,
                                    },
                                    row: None,
                                    text: "¿Seguro?".into(),
                                    next: 2,
                                })
                            }
                            _ => {}
                        }
                    }
                }
                // Demo: imagen a la izquierda en 2 columnas y, debajo, un botón que crea una tarea.
                Ok("buttondemo") if *frame == 1 => {
                    if let Route::Note(id) = self.route {
                        use pulsar_core::{Assign, BlockKind as K, ButtonCfg, PageRef, Step};
                        self.db_ui.row_props_open = std::env::var("PULSAR_PROPS").is_ok();
                        let assets = self.db_ui.asset_dir.clone();
                        let _ = std::fs::create_dir_all(&assets);
                        let _ = std::fs::copy(
                            concat!(env!("CARGO_MANIFEST_DIR"), "/assets/icon.png"),
                            assets.join("demo.png"),
                        );
                        let tasks = self.ws.db_order.first().copied();
                        let title = tasks
                            .and_then(|d| self.ws.databases.get(&d))
                            .map(|d| d.title_col());
                        let g = pulsar_core::new_id();
                        let mut img = Block::new(K::Image);
                        img.src = "demo.png".into();
                        let mut btn = Block::new(K::Button);
                        btn.button = Some(Box::new(ButtonCfg {
                            label: "Crear tarea".into(),
                            icon: "✅".into(),
                            steps: vec![
                                Step::AddPage {
                                    db: tasks,
                                    props: title
                                        .map(|c| Assign {
                                            col: c,
                                            value: "Revisar la imagen @today".into(),
                                        })
                                        .into_iter()
                                        .collect(),
                                },
                                Step::InsertBlocks {
                                    blocks: vec![Block::text(
                                        K::Paragraph,
                                        "Bloque insertado por el botón",
                                    )],
                                    above: std::env::var("PULSAR_ABOVE").is_ok(),
                                },
                                Step::OpenPage {
                                    page: PageRef::Created,
                                    full: false,
                                },
                            ],
                        }));
                        let mut left = [img, btn];
                        for b in &mut left {
                            b.group = g;
                            b.col = 0;
                        }
                        let mut right = Block::text(K::Paragraph, "Texto a la derecha");
                        right.group = g;
                        right.col = 1;
                        let n = self.ws.notes.get_mut(&id).unwrap();
                        n.cover = None;
                        let [a, b] = left;
                        n.blocks = vec![
                            Block::text(K::H2, "Demo"),
                            a,
                            b,
                            right,
                            Block::new(K::Paragraph),
                        ];
                    }
                }
                Ok("equation") if *frame == 1 => {
                    if let Route::Note(id) = self.route {
                        use pulsar_core::BlockKind as K;
                        let eq = |t: &str| Block::text(K::Equation, t);
                        let editing = eq(r"\int_0^\infty e^{-x^2}\,dx = \frac{\sqrt{\pi}}{2}");
                        math::want_edit(editing.id);
                        let n = self.ws.notes.get_mut(&id).unwrap();
                        n.cover = None;
                        n.blocks = vec![
                            Block::text(K::H2, "Ecuaciones"),
                            editing,
                            Block::text(K::Paragraph, "Fórmula general de segundo grado:"),
                            eq(r"x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}"),
                            eq(
                                r"\sum_{k=1}^{n} k^2 = \frac{n(n+1)(2n+1)}{6} \qquad \lim_{x \to 0} \frac{\sin x}{x} = 1",
                            ),
                            eq(
                                r"A = \begin{pmatrix} a_{11} & a_{12} \\ a_{21} & a_{22} \end{pmatrix}, \quad |x| = \begin{cases} x & x \geq 0 \\ -x & \text{si no} \end{cases}",
                            ),
                            eq(
                                r"\left( \vec{F} \cdot \hat{n} \right) \in \mathbb{R}, \quad \binom{n}{k} = \frac{n!}{k!\,(n-k)!}, \quad \sqrt[3]{\alpha + \beta}",
                            ),
                            Block::new(K::Paragraph),
                        ];
                    }
                }
                Ok("dblist") if *frame == 2 => self.route = Route::Databases,
                Ok("cover") if *frame == 3 => {
                    if let Route::Note(id) = self.route {
                        ctx.memory_mut(|m| m.open_popup(egui::Id::new(("cover-menu", id))));
                    }
                }
                _ => {}
            }
            if std::env::var("PULSAR_ROUTE").as_deref() == Ok("iconpick") {
                egui::Window::new("iconos")
                    .fixed_pos([300.0, 70.0])
                    .show(ctx, |ui| {
                        if *frame == 2 {
                            let sid = ui.id().with("iconset-picker");
                            let _ = sid;
                        }
                        iconset::picker(ui, std::env::var("PULSAR_RICH").is_ok());
                    });
            }
            if std::env::var("PULSAR_ROUTE").as_deref() == Ok("picker") {
                egui::Window::new(tr("main.property_type"))
                    .fixed_pos([300.0, 70.0])
                    .show(ctx, |ui| {
                        db_props::type_picker(ui, None, &mut self.db_ui.type_search);
                    });
                egui::Window::new(tr("main.add_a_view"))
                    .fixed_pos([740.0, 70.0])
                    .show(ctx, |ui| {
                        database::view_grid(ui, None);
                    });
            }
            if *frame
                == std::env::var("PULSAR_SHOT_FRAME")
                    .ok()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(40)
            {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
            }
            let path = path.clone();
            let shot = ctx.input(|i| {
                i.raw.events.iter().find_map(|e| match e {
                    egui::Event::Screenshot { image, .. } => Some(image.clone()),
                    _ => None,
                })
            });
            if let Some(img) = shot {
                let [w, h] = img.size;
                let bytes: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
                let _ =
                    image::save_buffer(&path, &bytes, w as u32, h as u32, image::ColorType::Rgba8);
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            ctx.request_repaint();
        }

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
            logging::clean_exit(&self.ws.root);
        } else {
            self.save(false);
            if self.ws.is_dirty() {
                ctx.request_repaint_after(Duration::from_millis(750));
            }
        }
    }
}
