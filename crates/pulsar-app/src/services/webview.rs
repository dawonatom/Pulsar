//! Ventanita de reproductor: los enlaces de Spotify, YouTube, SoundCloud… se reproducen en
//! una ventana pequeña con WebView2 (el motor web que ya trae Windows), en un proceso
//! aparte: Pulsar sigue siendo nativo, un fallo de la web no lo tumba y al cerrar la
//! ventana se libera toda la memoria.
//!
//! El proceso se lanza como `pulsar.exe --player <url> <título> <ancho> <alto>`.
//! Las cookies (p. ej. la sesión de Spotify, para canciones completas) se guardan en
//! %APPDATA%\Pulsar\webview.

use crate::embed::Player;
use crate::i18n::tr;
use std::collections::HashMap;
use std::process::{Child, Command};
use std::sync::{LazyLock, Mutex};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{Icon, Window, WindowId};
use wry::{NewWindowResponse, WebContext, WebView, WebViewBuilder};

/// Reproductores abiertos (por URL), para no abrir dos veces el mismo.
static OPEN: LazyLock<Mutex<HashMap<String, Child>>> = LazyLock::new(Default::default);

/// Abre (desde Pulsar) la ventanita para este reproductor.
pub fn open(p: &Player) {
    let mut open = OPEN.lock().unwrap();
    open.retain(|_, c| matches!(c.try_wait(), Ok(None)));
    if open.contains_key(&p.url) {
        log::info!("El reproductor de {} ya está abierto", p.service);
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    match Command::new(exe)
        .arg("--player")
        .arg(&p.url)
        .arg(format!("{} · Pulsar", p.service))
        .arg(p.size.0.to_string())
        .arg(p.size.1.to_string())
        .spawn()
    {
        Ok(child) => {
            log::info!("Reproductor de {} abierto: {}", p.service, p.url);
            open.insert(p.url.clone(), child);
        }
        Err(e) => log::error!("No se pudo abrir el reproductor: {e}"),
    }
}

/// Abre una dirección en el navegador del sistema.
fn external(url: &str) {
    let _ = Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", url])
        .spawn();
}

/// Las ventanas emergentes de inicio de sesión se quedan dentro (comparten cookies);
/// el resto de enlaces va al navegador.
fn login_popup(url: &str) -> bool {
    let host = url
        .split("://")
        .nth(1)
        .unwrap_or("")
        .split('/')
        .next()
        .unwrap_or("");
    [
        "accounts.spotify.com",
        "accounts.google.com",
        "secure.soundcloud.com",
    ]
    .iter()
    .any(|h| host.ends_with(h))
}

/// Prepara el WebView de un reproductor. Los de vídeo (YouTube, Vimeo) solo funcionan
/// dentro de una página web: se sirve una mínima desde https://pulsar.localhost con el
/// reproductor dentro. Spotify y el resto se cargan directamente (así su inicio de
/// sesión es de primera parte y se recuerda).
fn builder<'a>(ctx: &'a mut WebContext, url: &str, bg: (u8, u8, u8, u8)) -> WebViewBuilder<'a> {
    let wrap = ["youtube.com/embed/", "player.vimeo.com/"]
        .iter()
        .any(|k| url.contains(k));
    let css = format!("#{:02x}{:02x}{:02x}", bg.0, bg.1, bg.2);
    let page = format!(
        "<!doctype html><html><head><meta charset=utf-8><style>html,body{{margin:0;height:100%;         background:{css};overflow:hidden}}iframe{{border:0;width:100%;height:100%}}</style>         </head><body><iframe src=\"{}\" allow=\"autoplay; encrypted-media; fullscreen;          picture-in-picture; clipboard-write\" allowfullscreen          referrerpolicy=\"strict-origin-when-cross-origin\"></iframe></body></html>",
        url.replace('"', "%22")
    );
    let b = WebViewBuilder::new_with_web_context(ctx);
    let b = if wrap {
        use wry::WebViewBuilderExtWindows;
        b.with_https_scheme(true)
            .with_custom_protocol("pulsar".into(), move |_, _| {
                wry::http::Response::builder()
                    .header("Content-Type", "text/html; charset=utf-8")
                    .body(std::borrow::Cow::Owned(page.clone().into_bytes()))
                    .unwrap_or_default()
            })
            .with_url("https://pulsar.localhost/")
    } else {
        b.with_url(url)
    };
    b.with_background_color(bg)
        .with_autoplay(true)
        .with_new_window_req_handler(|u, _| {
            if login_popup(&u) {
                NewWindowResponse::Allow
            } else {
                external(&u);
                NewWindowResponse::Deny
            }
        })
}

/// Ventana encerrada para una página HTML: el documento corre con su HTML, CSS y JavaScript,
/// pero sin red ni archivos (política CSP, ver `pulsar_core::html`), sin navegar fuera del
/// documento, sin ventanas nuevas, sin descargas, sin herramientas de desarrollo y con un
/// perfil temporal (nada se guarda: ni cookies ni almacenamiento).
fn html_builder<'a>(ctx: &'a mut WebContext, source: &str) -> WebViewBuilder<'a> {
    let b = WebViewBuilder::new_with_web_context(ctx);
    // Defensa en profundidad: aunque la política CSP y el filtro de navegación fallaran (un
    // `location = "http://…"` cancelado aun así llegó a enviar la petición), todo el tráfico
    // del motor va a un proxy que no existe, también el de «localhost» (`<-loopback>`).
    #[cfg(windows)]
    let b = {
        use wry::WebViewBuilderExtWindows;
        b.with_additional_browser_args(
            "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection              --proxy-server=http://127.0.0.1:9 --proxy-bypass-list=<-loopback>",
        )
    };
    b.with_html(pulsar_core::html::sandboxed(source))
        .with_incognito(true)
        .with_devtools(false)
        .with_clipboard(false)
        .with_navigation_handler(|u| pulsar_core::html::allowed_url(&u))
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_download_started_handler(|_, _| false)
}

fn data_dir() -> std::path::PathBuf {
    pulsar_core::Workspace::default_dir().join("webview")
}

struct PlayerApp {
    url: String,
    title: String,
    size: (f64, f64),
    ctx: WebContext,
    /// Código de una página HTML (en vez de una dirección).
    html: Option<String>,
    window: Option<Window>,
    view: Option<WebView>,
}

fn icon() -> Option<Icon> {
    let img = image::load_from_memory(include_bytes!("../../assets/icon.png"))
        .ok()?
        .resize(64, 64, image::imageops::FilterType::Triangle)
        .to_rgba8();
    let (w, h) = img.dimensions();
    Icon::from_rgba(img.into_raw(), w, h).ok()
}

impl ApplicationHandler for PlayerApp {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title(&self.title)
            .with_inner_size(LogicalSize::new(self.size.0, self.size.1))
            .with_min_inner_size(LogicalSize::new(240.0, 120.0))
            .with_window_icon(icon());
        let window = match el.create_window(attrs) {
            Ok(w) => w,
            Err(e) => {
                log::error!("Reproductor: no se pudo crear la ventana: {e}");
                el.exit();
                return;
            }
        };
        let view = match &self.html {
            Some(doc) => html_builder(&mut self.ctx, doc).build(&window),
            None => builder(&mut self.ctx, &self.url, (0x19, 0x19, 0x19, 255)).build(&window),
        };
        match view {
            Ok(v) => self.view = Some(v),
            Err(e) => {
                log::error!("Reproductor: WebView2 no disponible: {e}");
                let _ = rfd::MessageDialog::new()
                    .set_level(rfd::MessageLevel::Error)
                    .set_title(tr("webview.could_not_open_the_player"))
                    .set_description(crate::i18n::tr_args(
                        "webview.microsoft_edge_webview2_is_required",
                        &[("e", e.to_string())],
                    ))
                    .show();
                el.exit();
            }
        }
        self.window = Some(window);
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, ev: WindowEvent) {
        match ev {
            WindowEvent::CloseRequested => {
                self.view = None;
                el.exit();
            }
            WindowEvent::Resized(size) => {
                if let Some(v) = &self.view {
                    let _ = v.set_bounds(wry::Rect {
                        position: wry::dpi::PhysicalPosition::new(0, 0).into(),
                        size: wry::dpi::PhysicalSize::new(size.width, size.height).into(),
                    });
                }
            }
            _ => {}
        }
    }
}

/// Punto de entrada del proceso del reproductor.
pub fn run(args: &[String]) {
    let [url, title, w, h, ..] = args else {
        return;
    };
    let data = data_dir();
    let mut app = PlayerApp {
        url: url.clone(),
        title: title.clone(),
        size: (w.parse().unwrap_or(480.0), h.parse().unwrap_or(400.0)),
        ctx: WebContext::new(Some(data)),
        html: None,
        window: None,
        view: None,
    };
    match EventLoop::new() {
        Ok(el) => {
            let _ = el.run_app(&mut app);
        }
        Err(e) => log::error!("Reproductor: {e}"),
    }
}

/// Páginas HTML abiertas (por página), para no abrir dos ventanas de la misma.
static OPEN_HTML: LazyLock<Mutex<HashMap<String, Child>>> = LazyLock::new(Default::default);

/// Abre una página HTML en su ventana encerrada (otro proceso: `pulsar.exe --html <archivo>`).
pub fn open_html(key: &str, title: &str, source: &str) {
    let mut open = OPEN_HTML.lock().unwrap();
    open.retain(|_, c| matches!(c.try_wait(), Ok(None)));
    if open.contains_key(key) {
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let file = std::env::temp_dir().join(format!("pulsar-html-{}-{key}.html", std::process::id()));
    if std::fs::write(&file, source).is_err() {
        return;
    }
    match Command::new(exe)
        .arg("--html")
        .arg(&file)
        .arg(format!("{title} · Pulsar"))
        .spawn()
    {
        Ok(child) => {
            open.insert(key.to_string(), child);
        }
        Err(e) => log::error!("No se pudo abrir la página HTML: {e}"),
    }
}

/// Punto de entrada del proceso de una página HTML: lee el archivo (y lo borra) y abre la
/// ventana encerrada. El perfil del WebView es una carpeta temporal que se borra al salir.
pub fn run_html(args: &[String]) {
    let [file, title, ..] = args else { return };
    let source = std::fs::read_to_string(file).unwrap_or_default();
    let _ = std::fs::remove_file(file);
    let profile = std::env::temp_dir().join(format!("pulsar-html-profile-{}", std::process::id()));
    let mut app = PlayerApp {
        url: String::new(),
        title: title.clone(),
        size: (980.0, 700.0),
        ctx: WebContext::new(Some(profile.clone())),
        html: Some(source),
        window: None,
        view: None,
    };
    match EventLoop::new() {
        Ok(el) => {
            let _ = el.run_app(&mut app);
        }
        Err(e) => log::error!("Página HTML: {e}"),
    }
    drop(app);
    let _ = std::fs::remove_dir_all(profile);
}

/// Reproductores incrustados en la página (como los iframes de Notion).
///
/// Cada uno es un WebView2 dentro de una ventana hija "anfitriona" de la ventana de
/// Pulsar. La anfitriona ocupa solo la parte visible (recorta lo que queda bajo la
/// barra superior al desplazarse) y el WebView se coloca dentro con su tamaño real.
/// Como es una ventana nativa, egui no puede pintar encima: si un menú o ventana de
/// Pulsar la tapa, se oculta mientras tanto. Los que no se dibujan en un fotograma
/// (otra página) se destruyen, así la música se para y se libera la memoria.
#[cfg(windows)]
pub mod inline {
    use super::{builder, data_dir};
    use eframe::egui;
    use pulsar_core::Id;
    use raw_window_handle::{
        HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle,
    };
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::num::NonZeroIsize;
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::Graphics::Gdi::{CreateRectRgn, SetWindowRgn};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, SW_HIDE, SWP_NOACTIVATE,
        SWP_SHOWWINDOW, SetWindowPos, ShowWindow, WNDCLASSW, WS_CHILD, WS_CLIPCHILDREN,
        WS_CLIPSIBLINGS,
    };
    use wry::{WebContext, WebView};

    struct Host(isize);

    impl HasWindowHandle for Host {
        fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
            let h =
                Win32WindowHandle::new(NonZeroIsize::new(self.0).ok_or(HandleError::Unavailable)?);
            // Seguridad: la ventana vive mientras viva `View`.
            Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::Win32(h)) })
        }
    }

    struct Want {
        url: String,
        /// Código de una página HTML (vista encerrada) en vez de una dirección.
        html: Option<String>,
        rect: egui::Rect,
        clip: egui::Rect,
        bg: egui::Color32,
    }

    struct View {
        web: WebView,
        host: isize,
        url: String,
        /// Última posición de la anfitriona y del WebView dentro (píxeles), para no
        /// mover ventanas si nada cambió.
        host_at: Option<[i32; 4]>,
        rgn_at: [i32; 4],
        web_at: [i32; 4],
    }

    impl Drop for View {
        fn drop(&mut self) {
            unsafe { DestroyWindow(self.host as HWND) };
        }
    }

    #[derive(Default)]
    struct State {
        ctx: Option<WebContext>,
        /// Perfil temporal de las páginas HTML (con otros argumentos del motor).
        html_ctx: Option<WebContext>,
        views: HashMap<Id, View>,
        want: HashMap<Id, Want>,
        failed: bool,
        class: bool,
    }

    thread_local! {
        static ST: RefCell<State> = RefCell::new(State::default());
    }

    /// ¿Se pueden incrustar reproductores? (Falso si WebView2 no está disponible.)
    pub fn available() -> bool {
        ST.with(|s| !s.borrow().failed)
    }

    /// Pide un reproductor en `rect` (coordenadas de egui), visible solo dentro de `clip`.
    pub fn place(block: Id, url: &str, rect: egui::Rect, clip: egui::Rect, bg: egui::Color32) {
        ST.with(|s| {
            s.borrow_mut().want.insert(
                block,
                Want {
                    url: url.to_string(),
                    html: None,
                    rect,
                    clip,
                    bg,
                },
            )
        });
    }

    /// Pide la vista encerrada de una página HTML dentro de `rect` (ver `pulsar_core::html`).
    pub fn place_html(page: Id, source: &str, rect: egui::Rect, clip: egui::Rect) {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        source.hash(&mut h);
        ST.with(|s| {
            s.borrow_mut().want.insert(
                page,
                Want {
                    url: format!("html:{:x}", h.finish()),
                    html: Some(source.to_string()),
                    rect,
                    clip,
                    bg: egui::Color32::WHITE,
                },
            )
        });
    }

    /// Borra el perfil temporal de las páginas HTML (al cerrar Pulsar).
    pub fn cleanup() {
        ST.with(|s| {
            let st = &mut *s.borrow_mut();
            st.views.clear();
            st.html_ctx = None;
        });
        let _ = std::fs::remove_dir_all(html_profile());
    }

    fn html_profile() -> std::path::PathBuf {
        std::env::temp_dir().join(format!("pulsar-html-view-{}", std::process::id()))
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    fn create_host(st: &mut State, parent: isize) -> Option<isize> {
        let class = wide("PulsarEmbedHost");
        unsafe {
            let inst = GetModuleHandleW(std::ptr::null());
            if !st.class {
                let wc = WNDCLASSW {
                    lpfnWndProc: Some(DefWindowProcW),
                    hInstance: inst,
                    lpszClassName: class.as_ptr(),
                    ..std::mem::zeroed()
                };
                RegisterClassW(&wc);
                st.class = true;
            }
            let h = CreateWindowExW(
                0,
                class.as_ptr(),
                std::ptr::null(),
                WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
                0,
                0,
                1,
                1,
                parent as HWND,
                std::ptr::null_mut(),
                inst,
                std::ptr::null(),
            );
            (!h.is_null()).then_some(h as isize)
        }
    }

    fn px(r: egui::Rect, ppp: f32) -> [i32; 4] {
        let x0 = (r.min.x * ppp).round() as i32;
        let y0 = (r.min.y * ppp).round() as i32;
        let x1 = (r.max.x * ppp).round() as i32;
        let y1 = (r.max.y * ppp).round() as i32;
        [x0, y0, x1 - x0, y1 - y0]
    }

    /// Parte visible del reproductor. Lo que lo tapa por un lado entero (la barra
    /// lateral flotante, un panel) lo recorta; lo que queda en medio (un menú) obliga
    /// a ocultarlo, porque una ventana nativa no puede tener un agujero.
    fn visible_part(mut vis: egui::Rect, blockers: &[egui::Rect]) -> (egui::Rect, bool) {
        for b in blockers {
            if !b.intersects(vis) {
                continue;
            }
            // Lo que toca un borde (aunque no lo cubra entero) recorta esa franja;
            // el trozo de más que se pierde solo deja ver el fondo del bloque.
            if b.min.x <= vis.min.x && b.max.x < vis.max.x {
                vis.min.x = b.max.x;
            } else if b.max.x >= vis.max.x && b.min.x > vis.min.x {
                vis.max.x = b.min.x;
            } else if b.min.y <= vis.min.y && b.max.y < vis.max.y {
                vis.min.y = b.max.y;
            } else if b.max.y >= vis.max.y && b.min.y > vis.min.y {
                vis.max.y = b.min.y;
            } else {
                return (vis, true);
            }
        }
        (vis, false)
    }

    #[cfg(test)]
    #[test]
    fn clips_side_panels() {
        let r =
            |a: f32, b: f32, c: f32, d: f32| egui::Rect::from_min_max([a, b].into(), [c, d].into());
        let vis = r(100.0, 100.0, 500.0, 300.0);
        // Barra lateral a la izquierda, más alta que el reproductor: recorta.
        let (v, hid) = visible_part(vis, &[r(0.0, 50.0, 200.0, 800.0)]);
        assert!(!hid);
        assert_eq!(v.min.x, 200.0);
        // Menú en medio: oculta.
        assert!(visible_part(vis, &[r(200.0, 150.0, 300.0, 200.0)]).1);
        // Nada encima: igual.
        assert_eq!(visible_part(vis, &[]), (vis, false));
    }

    /// Al final de cada fotograma: crea, mueve, oculta o destruye los reproductores.
    pub fn end_frame(ctx: &egui::Context, parent: Option<isize>) {
        // Lo que egui dibuja por encima de la página: menús, ventanas, avisos…
        let blockers: Vec<egui::Rect> = ctx.memory(|m| {
            m.areas()
                .visible_layer_ids()
                .into_iter()
                .filter(|l| l.order != egui::Order::Background)
                .filter_map(|l| m.area_rect(l.id))
                .collect()
        });
        let ppp = ctx.pixels_per_point();
        // Un reproductor incrustado se queda con el foco del teclado al usarlo; si luego se
        // hace clic en la interfaz de egui, el foco vuelve a la ventana principal para poder escribir.
        if let Some(parent) = parent
            && ctx.input(|i| i.pointer.any_pressed())
        {
            unsafe {
                use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetFocus};
                if GetFocus() != parent as HWND {
                    SetFocus(parent as HWND);
                }
            }
        }
        ST.with(|s| {
            let st = &mut *s.borrow_mut();
            let want = std::mem::take(&mut st.want);
            st.views
                .retain(|id, v| want.get(id).is_some_and(|w| w.url == v.url));
            let Some(parent) = parent else {
                return;
            };
            for (id, w) in want {
                if !st.views.contains_key(&id) {
                    if st.failed {
                        continue;
                    }
                    let Some(host) = create_host(st, parent) else {
                        st.failed = true;
                        log::error!("No se pudo crear la ventana del reproductor incrustado");
                        continue;
                    };
                    let bg = (w.bg.r(), w.bg.g(), w.bg.b(), 255);
                    let built = match &w.html {
                        Some(src) => {
                            let wctx = st
                                .html_ctx
                                .get_or_insert_with(|| WebContext::new(Some(html_profile())));
                            super::html_builder(wctx, src).build_as_child(&Host(host))
                        }
                        None => {
                            let wctx = st
                                .ctx
                                .get_or_insert_with(|| WebContext::new(Some(data_dir())));
                            builder(wctx, &w.url, bg).build_as_child(&Host(host))
                        }
                    };
                    match built {
                        Ok(web) => {
                            log::info!("Reproductor incrustado: {}", w.url);
                            st.views.insert(
                                id,
                                View {
                                    web,
                                    host,
                                    url: w.url.clone(),
                                    host_at: None,
                                    rgn_at: [0; 4],
                                    web_at: [0; 4],
                                },
                            );
                        }
                        Err(e) => {
                            unsafe { DestroyWindow(host as HWND) };
                            st.failed = true;
                            log::error!("Reproductor incrustado no disponible (WebView2): {e}");
                            continue;
                        }
                    }
                }
                let Some(v) = st.views.get_mut(&id) else {
                    continue;
                };
                let (vis, covered) = visible_part(w.rect.intersect(w.clip), &blockers);
                if !vis.is_positive() || vis.width() < 2.0 || vis.height() < 2.0 || covered {
                    if v.host_at.is_some() {
                        unsafe { ShowWindow(v.host as HWND, SW_HIDE) };
                        v.host_at = None;
                    }
                    continue;
                }
                // La anfitriona ocupa el reproductor entero (Windows recorta solo lo que
                // sale de la ventana) y una región deja ver únicamente la parte visible.
                let full = px(w.rect, ppp);
                let vpx = px(vis, ppp);
                let rgn = [vpx[0] - full[0], vpx[1] - full[1], vpx[2], vpx[3]];
                if v.host_at != Some(full) {
                    unsafe {
                        SetWindowPos(
                            v.host as HWND,
                            std::ptr::null_mut(),
                            full[0],
                            full[1],
                            full[2],
                            full[3],
                            SWP_NOACTIVATE | SWP_SHOWWINDOW,
                        )
                    };
                    v.host_at = Some(full);
                }
                if v.rgn_at != rgn {
                    unsafe {
                        let r = CreateRectRgn(rgn[0], rgn[1], rgn[0] + rgn[2], rgn[1] + rgn[3]);
                        // La ventana se queda con la región (no hay que liberarla).
                        SetWindowRgn(v.host as HWND, r, 1);
                    }
                    v.rgn_at = rgn;
                }
                let inner = [0, 0, full[2], full[3]];
                if v.web_at != inner {
                    let _ = v.web.set_bounds(wry::Rect {
                        position: wry::dpi::PhysicalPosition::new(0, 0).into(),
                        size: wry::dpi::PhysicalSize::new(full[2] as u32, full[3] as u32).into(),
                    });
                    v.web_at = inner;
                }
            }
        });
    }
}

/// Fuera de Windows no hay reproductores incrustados: se muestran como tarjeta.
#[cfg(not(windows))]
pub mod inline {
    use eframe::egui;
    pub fn available() -> bool {
        false
    }
    pub fn place(_: pulsar_core::Id, _: &str, _: egui::Rect, _: egui::Rect, _: egui::Color32) {}
    pub fn place_html(_: pulsar_core::Id, _: &str, _: egui::Rect, _: egui::Rect) {}
    pub fn cleanup() {}
    pub fn end_frame(_: &egui::Context, _: Option<isize>) {}
}
