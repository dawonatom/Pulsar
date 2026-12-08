//! Bloque "Insertar enlace o archivo": una tarjeta con la vista previa de una web externa
//! (o un archivo adjunto)
//! (título, descripción, imagen y dominio) y, para vídeos de YouTube, la miniatura grande.
//! Los datos se leen una vez de las etiquetas Open Graph de la página y se guardan en memoria.

use crate::i18n::tr;
use crate::icons;
use crate::theme::{self, pal};
use eframe::egui::{self, Align2, CursorIcon, FontId, Rect, RichText, Sense, Stroke, Ui, Vec2};
use pulsar_core::Block;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

#[derive(Clone, Default)]
struct Meta {
    title: String,
    desc: String,
    image: String,
    site: String,
}

#[derive(Clone)]
enum State {
    Loading,
    Ready(Meta),
    Failed,
}

static FOCUS: Mutex<Option<pulsar_core::Id>> = Mutex::new(None);

/// Pide el foco para el campo del enlace de un bloque recién creado.
pub fn want_focus(block: pulsar_core::Id) {
    *FOCUS.lock().unwrap() = Some(block);
}

static CACHE: LazyLock<Mutex<HashMap<String, State>>> = LazyLock::new(Default::default);

const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Pulsar/0.1";

/// Normaliza lo que pega el usuario: añade https:// si falta.
pub fn normalize(url: &str) -> Option<String> {
    let u = url.trim();
    if u.is_empty() || u.contains(' ') {
        return None;
    }
    let u = if u.starts_with("http://") || u.starts_with("https://") {
        u.to_string()
    } else {
        format!("https://{u}")
    };
    domain(&u).filter(|d| d.contains('.')).map(|_| u)
}

fn domain(url: &str) -> Option<String> {
    let rest = url.split("://").nth(1)?;
    let host = rest.split(['/', '?', '#']).next()?;
    Some(host.trim_start_matches("www.").to_string())
}

/// Id de vídeo de YouTube (youtube.com/watch?v=, youtu.be/, /shorts/, /embed/).
fn youtube_id(url: &str) -> Option<String> {
    let d = domain(url)?;
    let id = if d == "youtu.be" {
        url.split("youtu.be/")
            .nth(1)?
            .split(['?', '&', '#', '/'])
            .next()?
            .to_string()
    } else if d.ends_with("youtube.com") {
        if let Some(v) = url.split(['?', '&']).find_map(|p| p.strip_prefix("v=")) {
            v.split(['&', '#']).next()?.to_string()
        } else {
            url.split(['/'])
                .skip_while(|p| *p != "shorts" && *p != "embed" && *p != "live")
                .nth(1)?
                .split(['?', '#'])
                .next()?
                .to_string()
        }
    } else {
        return None;
    };
    (id.len() >= 6).then_some(id)
}

fn unescape(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ")
}

/// Valor de una etiqueta <meta property|name="key" content="...">.
fn meta_tag(html: &str, key: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    for attr in ["property", "name"] {
        for q in ['"', '\''] {
            let needle = format!("{attr}={q}{key}{q}");
            let mut from = 0;
            while let Some(pos) = lower[from..].find(&needle) {
                let at = from + pos;
                let start = lower[..at].rfind('<').unwrap_or(0);
                let end = at + lower[at..].find('>').unwrap_or(lower.len() - at);
                let tag = &html[start..end];
                let tl = &lower[start..end];
                if let Some(c) = tl.find("content=") {
                    let rest = &tag[c + 8..];
                    let quote = rest.chars().next().unwrap_or('"');
                    if (quote == '"' || quote == '\'')
                        && let Some(close) = rest[1..].find(quote)
                    {
                        return Some(unescape(rest[1..1 + close].trim()));
                    }
                }
                from = end;
            }
        }
    }
    None
}

fn parse(html: &str, url: &str) -> Meta {
    let lower = html.to_ascii_lowercase();
    let title_tag = lower.find("<title").and_then(|s| {
        let open = s + lower[s..].find('>')? + 1;
        let close = open + lower[open..].find("</title>")?;
        Some(unescape(html[open..close].trim()))
    });
    let mut image = meta_tag(html, "og:image")
        .or_else(|| meta_tag(html, "twitter:image"))
        .unwrap_or_default();
    if image.starts_with("//") {
        image = format!("https:{image}");
    } else if image.starts_with('/') {
        let origin: String = url.split('/').take(3).collect::<Vec<_>>().join("/");
        image = format!("{origin}{image}");
    }
    Meta {
        title: meta_tag(html, "og:title").or(title_tag).unwrap_or_default(),
        desc: meta_tag(html, "og:description")
            .or_else(|| meta_tag(html, "description"))
            .unwrap_or_default(),
        image,
        site: meta_tag(html, "og:site_name").unwrap_or_default(),
    }
}

fn fetch(ctx: &egui::Context, url: &str) -> State {
    let mut cache = CACHE.lock().unwrap();
    if let Some(s) = cache.get(url) {
        return s.clone();
    }
    cache.insert(url.to_string(), State::Loading);
    let mut req = ehttp::Request::get(url);
    req.headers.insert("User-Agent", UA);
    req.headers.insert("Accept-Language", "es,en;q=0.8");
    let key = url.to_string();
    let ctx = ctx.clone();
    ehttp::fetch(req, move |res| {
        let st = match res {
            Ok(r) if r.ok => {
                let body = &r.bytes[..r.bytes.len().min(600_000)];
                State::Ready(parse(&String::from_utf8_lossy(body), &key))
            }
            _ => State::Failed,
        };
        CACHE.lock().unwrap().insert(key, st);
        ctx.request_repaint();
    });
    State::Loading
}

/// Reproductor web de un enlace: dirección de su versión "insertable", nombre del
/// servicio y tamaño de la ventanita.
#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    pub url: String,
    pub service: &'static str,
    pub size: (u32, u32),
}

/// ¿Tiene este enlace un reproductor (Spotify, YouTube, SoundCloud, Vimeo…)?
pub fn player(url: &str) -> Option<Player> {
    let d = domain(url)?;
    let enc = crate::db_props::url_encode;
    let path: Vec<&str> = url
        .split("://")
        .nth(1)?
        .split(['?', '#'])
        .next()?
        .split('/')
        .skip(1)
        .filter(|s| !s.is_empty())
        .collect();
    let p = |url: String, service, size| Some(Player { url, service, size });
    if let Some(id) = youtube_id(url) {
        let service = if d.starts_with("music.") {
            "YouTube Music"
        } else {
            "YouTube"
        };
        return p(
            format!("https://www.youtube.com/embed/{id}?autoplay=1&rel=0"),
            service,
            (854, 480),
        );
    }
    match d.as_str() {
        "open.spotify.com" => {
            let kinds = ["track", "album", "playlist", "artist", "episode", "show"];
            let k = path.iter().position(|s| kinds.contains(s))?;
            let id = path.get(k + 1)?;
            let compact = matches!(path[k], "track" | "episode");
            p(
                format!("https://open.spotify.com/embed/{}/{id}?theme=0", path[k]),
                "Spotify",
                if compact { (460, 232) } else { (460, 520) },
            )
        }
        "soundcloud.com" | "m.soundcloud.com" if !path.is_empty() => p(
            format!(
                "https://w.soundcloud.com/player/?url={}&auto_play=true&visual=true",
                enc(url)
            ),
            "SoundCloud",
            (520, 460),
        ),
        "vimeo.com" => {
            let id = path
                .iter()
                .find(|s| s.chars().all(|c| c.is_ascii_digit()))?;
            p(
                format!("https://player.vimeo.com/video/{id}?autoplay=1"),
                "Vimeo",
                (854, 480),
            )
        }
        "music.apple.com" => p(
            url.replacen("music.apple.com", "embed.music.apple.com", 1),
            "Apple Music",
            (460, 480),
        ),
        "figma.com" if !path.is_empty() => p(
            format!(
                "https://www.figma.com/embed?embed_host=share&url={}",
                enc(url)
            ),
            "Figma",
            (1100, 720),
        ),
        _ => None,
    }
}

/// Una web cualquiera incrustada tal cual (opción «Embed» de «Pegar como»).
fn web_player(url: &str) -> Player {
    Player {
        url: url.to_string(),
        service: "Web",
        size: (960, 700),
    }
}

impl Player {
    /// Alto del reproductor incrustado para un ancho dado.
    fn inline_height(&self, w: f32) -> f32 {
        match self.service {
            "YouTube" | "YouTube Music" | "Vimeo" => w * 9.0 / 16.0,
            "Spotify" if self.size.1 < 300 => 152.0,
            "Spotify" => 352.0,
            "SoundCloud" => 300.0,
            "Apple Music" => 450.0,
            _ => (w * 0.65).clamp(320.0, 560.0),
        }
    }
}

/// Reproductor dentro de la página: el hueco (lo ocupa el WebView) y debajo una
/// línea fina con el servicio y botones para abrirlo aparte.
fn inline_player(ui: &mut Ui, b: &Block, pl: &Player, url: &str, w: f32) {
    // En vertical: el bloque vive en una fila (margen + cuerpo).
    ui.vertical(|ui| inline_body(ui, b, pl, url, w));
}

fn inline_body(ui: &mut Ui, b: &Block, pl: &Player, url: &str, w: f32) {
    let p = pal();
    let h = pl.inline_height(w);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    // Se ve mientras carga o si un menú lo tapa.
    ui.painter().rect_filled(rect, 12.0, p.code_bg);
    play_badge(ui, rect.center() - Vec2::new(0.0, 10.0), 20.0, false);
    ui.painter().text(
        rect.center() + Vec2::new(0.0, 24.0),
        Align2::CENTER_CENTER,
        crate::i18n::tr_args("embed.player", &[("n0", pl.service.to_string())]),
        FontId::proportional(12.5),
        p.muted,
    );
    // Mientras se arrastra un bloque la ventana nativa taparía la línea de destino: se oculta
    // (sigue cargada) y queda el marcador.
    let clip = if egui::DragAndDrop::has_any_payload(ui.ctx()) {
        Rect::NOTHING
    } else {
        ui.clip_rect()
    };
    crate::webview::inline::place(b.id, &pl.url, rect, clip, p.bg);

    ui.horizontal(|ui| {
        ui.set_width(w);
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.add(icons::img(icons::play(), 11.0, p.faint));
        let host = domain(url).unwrap_or_default();
        let label = ui.add(
            egui::Label::new(
                RichText::new(format!("{} · {host}", pl.service))
                    .size(11.5)
                    .color(p.faint),
            )
            .truncate()
            .sense(Sense::click()),
        );
        card_menu(&label, url, Some(pl));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if icons::button(ui, icons::external(), 13.0, p.faint)
                .on_hover_text(tr("embed.open_in_the_browser"))
                .clicked()
            {
                ui.ctx().open_url(egui::OpenUrl::new_tab(url));
            }
            if icons::button(ui, icons::maximize(), 13.0, p.faint)
                .on_hover_text(tr("embed.open_in_a_separate_window"))
                .clicked()
            {
                crate::webview::open(pl);
            }
        });
    });
}

/// Botón redondo de reproducir dibujado en `c`.
fn play_badge(ui: &Ui, c: egui::Pos2, r: f32, hot: bool) {
    ui.painter().circle_filled(
        c,
        r,
        if hot {
            egui::Color32::from_rgb(0x1D, 0xB9, 0x54)
        } else {
            egui::Color32::from_black_alpha(190)
        },
    );
    let k = r * 0.42;
    ui.painter().add(egui::Shape::convex_polygon(
        vec![
            c + Vec2::new(-k * 0.75, -k),
            c + Vec2::new(k * 1.1, 0.0),
            c + Vec2::new(-k * 0.75, k),
        ],
        egui::Color32::WHITE,
        Stroke::NONE,
    ));
}

/// Menú del clic derecho de una tarjeta de enlace.
fn card_menu(resp: &egui::Response, url: &str, pl: Option<&Player>) {
    resp.context_menu(|ui| {
        if let Some(pl) = pl
            && icons::menu_item(
                ui,
                icons::play(),
                &crate::i18n::tr_args("embed.play", &[("n0", pl.service.to_string())]),
                None,
            )
            .clicked()
        {
            crate::webview::open(pl);
            ui.close_menu();
        }
        if icons::menu_item(ui, icons::external(), tr("embed.open_in_the_browser"), None).clicked()
        {
            ui.ctx().open_url(egui::OpenUrl::new_tab(url));
            ui.close_menu();
        }
        if icons::menu_item(ui, icons::copy(), tr("embed.copy_link"), None).clicked() {
            ui.ctx().copy_text(url.to_string());
            ui.close_menu();
        }
    });
}

/// Dominio sin "www.".
pub fn host(url: &str) -> Option<String> {
    domain(url)
}

/// Título de la página (pide la vista previa si hace falta). `None` mientras carga;
/// si falla, el dominio.
pub fn title(ctx: &egui::Context, url: &str) -> Option<String> {
    match fetch(ctx, url) {
        State::Loading => None,
        State::Ready(m) if !m.title.is_empty() => Some(m.title),
        _ => domain(url),
    }
}

/// Archivo local adjunto (ruta relativa a assets/), no una web.
fn is_file(src: &str) -> bool {
    !src.contains("://")
}

const IMAGE_EXT: [&str; 5] = ["png", "jpg", "jpeg", "webp", "gif"];

/// Copia el archivo elegido a assets/. Las imágenes convierten el bloque en imagen;
/// el resto queda como archivo adjunto (en assets/files/<id>/<nombre>).
fn upload(b: &mut Block, assets: &std::path::Path) -> bool {
    let Some(path) = rfd::FileDialog::new().pick_file() else {
        return false;
    };
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("archivo")
        .to_string();
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let id = pulsar_core::new_id();
    let (rel, image) = if IMAGE_EXT.contains(&ext.as_str()) {
        (format!("{id}.{ext}"), true)
    } else {
        (format!("files/{id}/{name}"), false)
    };
    let dest = assets.join(&rel);
    if let Some(dir) = dest.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(e) = std::fs::copy(&path, &dest) {
        log::error!("No se pudo adjuntar {}: {e}", path.display());
        return false;
    }
    if image {
        b.kind = pulsar_core::BlockKind::Image;
    }
    b.src = rel;
    b.text.clear();
    true
}

fn size_label(bytes: u64) -> String {
    match bytes {
        b if b >= 1 << 20 => format!("{:.1} MB", b as f64 / (1u64 << 20) as f64),
        b if b >= 1 << 10 => format!("{:.0} KB", b as f64 / 1024.0),
        b => format!("{b} B"),
    }
}

/// Tarjeta de un archivo adjunto: icono, nombre y tamaño; clic para abrirlo.
fn file_card(ui: &mut Ui, b: &mut Block, assets: &std::path::Path) -> bool {
    let mut changed = false;
    let p = pal();
    let path = assets.join(&b.src);
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let size = std::fs::metadata(&path).map(|m| m.len()).ok();
    let id = egui::Id::new(("file", b.id));
    let hovered = ui.ctx().read_response(id).is_some_and(|r| r.hovered());
    let r = egui::Frame::new()
        .fill(if hovered {
            p.hover
        } else {
            egui::Color32::TRANSPARENT
        })
        .corner_radius(6)
        .inner_margin(egui::Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.add(icons::img(icons::paperclip(), 16.0, p.muted));
                ui.add(egui::Label::new(RichText::new(&name).size(14.5)).truncate());
                let info = match size {
                    Some(s) => size_label(s),
                    None => tr("embed.file_not_found").to_string(),
                };
                ui.label(RichText::new(info).size(12.5).color(p.faint));
            });
        })
        .response;
    let resp = ui
        .interact(r.rect, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(tr("embed.open_file"));
    if resp.clicked() && size.is_some() {
        if crate::files::is_pdf(&path) {
            crate::files::want_pdf(path.clone());
        } else {
            let _ = std::process::Command::new("explorer").arg(&path).spawn();
        }
    }
    if crate::files::is_pdf(&path) && size.is_some() {
        resp.context_menu(|ui| {
            if ui.button(tr("pdf.view_link")).clicked() {
                b.mode = 0;
                changed = true;
                ui.close_menu();
            }
            if ui.button(tr("pdf.view_embed")).clicked() {
                b.mode = 2;
                changed = true;
                ui.close_menu();
            }
            if ui.button(tr("pdf.view_open")).clicked() {
                crate::files::want_pdf(path.clone());
                ui.close_menu();
            }
        });
    }
    changed
}

static IMG_FOCUS: Mutex<Option<pulsar_core::Id>> = Mutex::new(None);

/// Abre la ventanita de un bloque de imagen recién creado.
pub fn want_image_picker(block: pulsar_core::Id) {
    *IMG_FOCUS.lock().unwrap() = Some(block);
}

/// Qué eligió el usuario en la ventanita de imagen vacía.
pub enum ImagePick {
    Nothing,
    /// Subir un archivo del equipo (lo abre la app con el selector de archivos).
    Upload,
    /// Imagen en la web: se muestra directamente desde su dirección.
    Url(String),
}

/// Dirección de una imagen web (http/https), sin espacios.
pub fn image_url(s: &str) -> Option<String> {
    let t = s.trim();
    (t.starts_with("http://") || t.starts_with("https://"))
        .then_some(t)
        .filter(|t| !t.contains(char::is_whitespace) && t.len() > 10)
        .map(str::to_string)
}

/// Bloque de imagen vacío: marcador «Añadir una imagen» que abre una ventanita con
/// las pestañas Subir / Enlace (como Notion).
pub fn image_empty(ui: &mut Ui, b: &mut Block, locked: bool) -> ImagePick {
    let p = pal();
    let mut out = ImagePick::Nothing;
    let id = egui::Id::new(("img-empty", b.id));
    let pop = egui::Id::new(("img-pop", b.id));
    let hovered = ui.ctx().read_response(id).is_some_and(|r| r.hovered());
    let r = egui::Frame::new()
        .fill(if hovered { p.hover } else { p.code_bg })
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(12, 14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.add(icons::img(icons::image(), 16.0, p.muted));
                ui.label(
                    RichText::new(tr("embed.add_an_image"))
                        .size(14.0)
                        .color(p.muted),
                );
            });
        })
        .response;
    let resp = ui.interact(r.rect, id, Sense::click());
    let resp = if locked {
        resp
    } else {
        resp.on_hover_cursor(CursorIcon::PointingHand)
    };
    let mut focus_url = false;
    {
        let mut f = IMG_FOCUS.lock().unwrap();
        if *f == Some(b.id) {
            *f = None;
            if !locked {
                ui.memory_mut(|m| m.open_popup(pop));
            }
        }
    }
    // Se abre en el fotograma siguiente al clic: si no, el propio clic (que cae fuera de la
    // ventanita) la cerraba en el mismo fotograma y no había forma de volver a abrirla.
    if ui
        .data_mut(|d| d.remove_temp::<bool>(pop.with("re")))
        .is_some()
        && !locked
    {
        ui.memory_mut(|m| m.open_popup(pop));
        focus_url = true;
    }
    if resp.clicked() && !locked {
        ui.data_mut(|d| d.insert_temp(pop.with("re"), true));
        ui.ctx().request_repaint();
    }
    let tab_id = egui::Id::new(("img-tab", b.id));
    let pw = r.rect.width().min(440.0);
    let anchor = ui.interact(
        Rect::from_center_size(
            egui::pos2(r.rect.center().x, r.rect.bottom() - 1.0),
            Vec2::new(pw, 2.0),
        ),
        id.with("anchor"),
        Sense::hover(),
    );
    egui::popup_below_widget(
        ui,
        pop,
        &anchor,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            ui.set_width(pw - 12.0);
            let mut tab: u8 = ui.data(|d| d.get_temp(tab_id).unwrap_or(0));
            ui.horizontal(|ui| {
                for (k, label) in [(0u8, tr("embed.upload")), (1, tr("embed.link"))] {
                    let on = tab == k;
                    let t =
                        RichText::new(label)
                            .size(13.5)
                            .color(if on { p.text } else { p.muted });
                    let r = ui.add(egui::Label::new(t).sense(Sense::click()));
                    if on {
                        ui.painter().hline(
                            r.rect.x_range(),
                            r.rect.bottom() + 5.0,
                            Stroke::new(2.0, p.text),
                        );
                    }
                    if r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        tab = k;
                    }
                    ui.add_space(8.0);
                }
            });
            ui.add_space(6.0);
            ui.separator();
            ui.add_space(4.0);
            let full = ui.available_width();
            let blue = |t: &str| {
                egui::Button::new(RichText::new(t).color(egui::Color32::WHITE))
                    .fill(egui::Color32::from_rgb(0x23, 0x83, 0xE2))
                    .min_size(Vec2::new(full, 30.0))
            };
            if tab == 0 {
                if ui.add(blue(tr("embed.upload_file"))).clicked() {
                    out = ImagePick::Upload;
                    ui.memory_mut(|m| m.close_popup());
                }
                ui.add_space(2.0);
                ui.label(
                    RichText::new(tr("embed.png_jpg_webp_or_gif"))
                        .size(11.5)
                        .color(p.faint),
                );
            } else {
                let r = ui.add(
                    egui::TextEdit::singleline(&mut b.text)
                        .id(egui::Id::new(("img-url", b.id)))
                        .desired_width(f32::INFINITY)
                        .margin(egui::Margin::symmetric(8, 6))
                        .hint_text(RichText::new(tr("embed.paste_an_image_link")).color(p.faint)),
                );
                if focus_url {
                    r.request_focus();
                }
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                ui.add_space(6.0);
                let ok = image_url(&b.text);
                if (ui
                    .add_enabled(ok.is_some(), blue(tr("embed.insert_image")))
                    .clicked()
                    || enter)
                    && let Some(u) = ok
                {
                    out = ImagePick::Url(u);
                    b.text.clear();
                    ui.memory_mut(|m| m.close_popup());
                }
            }
            ui.data_mut(|d| d.insert_temp(tab_id, tab));
        },
    );
    out
}

/// Dibuja el bloque. Devuelve true si cambió.
pub fn show(ui: &mut Ui, b: &mut Block, locked: bool, assets: &std::path::Path) -> bool {
    let p = pal();
    let mut changed = false;
    if b.src.is_empty() {
        // Marcador de posición; al hacer clic se abre la ventanita Enlace / Subir.
        let id = egui::Id::new(("embed-empty", b.id));
        let pop = egui::Id::new(("embed-pop", b.id));
        let hovered = ui.ctx().read_response(id).is_some_and(|r| r.hovered());
        let r = egui::Frame::new()
            .fill(if hovered { p.hover } else { p.code_bg })
            .corner_radius(8)
            .inner_margin(egui::Margin::symmetric(12, 11))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.add(icons::img(icons::link(), 15.0, p.muted));
                    ui.label(
                        RichText::new(tr("embed.insert_a_link_or_upload"))
                            .size(14.0)
                            .color(p.muted),
                    );
                });
            })
            .response;
        let resp = ui.interact(r.rect, id, Sense::click());
        let resp = if locked {
            resp
        } else {
            resp.on_hover_cursor(CursorIcon::PointingHand)
        };
        let mut focus_url = false;
        {
            let mut focus = FOCUS.lock().unwrap();
            if *focus == Some(b.id) {
                *focus = None;
                if !locked {
                    ui.memory_mut(|m| m.open_popup(pop));
                    focus_url = true;
                }
            }
        }
        if ui
            .data_mut(|d| d.remove_temp::<bool>(pop.with("re")))
            .is_some()
            && !locked
        {
            ui.memory_mut(|m| m.open_popup(pop));
            focus_url = true;
        }
        if resp.clicked() && !locked {
            ui.data_mut(|d| d.insert_temp(pop.with("re"), true));
            ui.ctx().request_repaint();
        }
        let tab_id = egui::Id::new(("embed-tab", b.id));
        // Ventanita centrada bajo el marcador, más estrecha que el bloque.
        let pw = r.rect.width().min(420.0);
        let anchor = ui.interact(
            Rect::from_center_size(
                egui::pos2(r.rect.center().x, r.rect.bottom() - 1.0),
                Vec2::new(pw, 2.0),
            ),
            id.with("anchor"),
            Sense::hover(),
        );
        egui::popup_below_widget(
            ui,
            pop,
            &anchor,
            egui::PopupCloseBehavior::CloseOnClickOutside,
            |ui| {
                ui.set_width(pw - 12.0);
                let mut tab: u8 = ui.data(|d| d.get_temp(tab_id).unwrap_or(0));
                ui.horizontal(|ui| {
                    for (k, label) in [(0u8, tr("embed.link")), (1, tr("embed.upload"))] {
                        let on = tab == k;
                        let t = RichText::new(label).size(13.5).color(if on {
                            p.text
                        } else {
                            p.muted
                        });
                        let r = ui.add(egui::Label::new(t).sense(Sense::click()));
                        if on {
                            ui.painter().hline(
                                r.rect.x_range(),
                                r.rect.bottom() + 5.0,
                                Stroke::new(2.0, p.text),
                            );
                        }
                        if r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                            tab = k;
                        }
                        ui.add_space(8.0);
                    }
                });
                ui.add_space(6.0);
                ui.separator();
                ui.add_space(4.0);
                let full = ui.available_width();
                let blue = |t: &str| {
                    egui::Button::new(RichText::new(t).color(egui::Color32::WHITE))
                        .fill(egui::Color32::from_rgb(0x23, 0x83, 0xE2))
                        .min_size(Vec2::new(full, 30.0))
                };
                if tab == 0 {
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut b.text)
                            .id(egui::Id::new(("embed-url", b.id)))
                            .desired_width(f32::INFINITY)
                            .margin(egui::Margin::symmetric(8, 6))
                            .hint_text(
                                RichText::new(tr("embed.paste_a_link_youtube_spotify"))
                                    .color(p.faint),
                            ),
                    );
                    if focus_url {
                        r.request_focus();
                    }
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    ui.add_space(6.0);
                    let ok = normalize(&b.text);
                    if (ui
                        .add_enabled(ok.is_some(), blue(tr("embed.insert_link")))
                        .clicked()
                        || enter)
                        && let Some(u) = ok
                    {
                        b.src = u;
                        b.text.clear();
                        changed = true;
                        ui.memory_mut(|m| m.close_popup());
                    }
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(tr("embed.youtube_videos_show_their_thumbnail"))
                            .size(11.5)
                            .color(p.faint),
                    );
                } else {
                    if ui.add(blue(tr("embed.choose_a_file"))).clicked() && upload(b, assets) {
                        changed = true;
                        ui.memory_mut(|m| m.close_popup());
                    }
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(tr("embed.images_are_inserted_as_images"))
                            .size(11.5)
                            .color(p.faint),
                    );
                }
                ui.data_mut(|d| d.insert_temp(tab_id, tab));
            },
        );
        return changed;
    }

    if is_file(&b.src) {
        let path = assets.join(&b.src);
        if b.mode == 2 && crate::files::is_pdf(&path) && path.exists() {
            // Incrustado: el visor sustituye a la tarjeta.
            let w = (ui.available_width() * b.width.clamp(0.3, 1.0)).min(ui.available_width());
            let h = (w * 1.25).clamp(360.0, 720.0);
            let rect = crate::pdf_view::embedded(ui, &path, &format!("blk{:?}", b.id), w, h);
            let resp = ui.interact(rect, egui::Id::new(("pdf-embed", b.id)), Sense::click());
            resp.context_menu(|ui| {
                if ui.button(tr("pdf.view_link")).clicked() {
                    b.mode = 0;
                    changed = true;
                    ui.close_menu();
                }
                if ui.button(tr("pdf.view_open")).clicked() {
                    crate::files::want_pdf(path.clone());
                    ui.close_menu();
                }
            });
        } else {
            changed |= file_card(ui, b, assets);
        }
        return changed;
    }

    let url = b.src.clone();
    let host = domain(&url).unwrap_or_default();
    let open = |ui: &Ui| ui.ctx().open_url(egui::OpenUrl::new_tab(&url));
    let w = (ui.available_width() * b.width.clamp(0.3, 1.0)).min(ui.available_width());

    // Reproductor / página incrustada (Spotify, YouTube… o cualquier web con «Embed»).
    // Con «Marcador» (modo 1) se queda como tarjeta aunque el servicio tenga reproductor.
    let known = player(&url);
    let live = match b.mode {
        1 => None,
        2 => known.clone().or_else(|| Some(web_player(&url))),
        _ => known.clone(),
    };
    if let Some(pl) = live
        && crate::webview::inline::available()
    {
        inline_player(ui, b, &pl, &url, w);
        return changed;
    }

    // Vídeo de YouTube: miniatura grande 16:9 con botón de reproducir.
    if let Some(id) = youtube_id(&url) {
        let meta = match fetch(ui.ctx(), &url) {
            State::Ready(m) => m,
            _ => Meta::default(),
        };
        let h = w * 9.0 / 16.0;
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
        ui.painter().rect_filled(rect, 10.0, egui::Color32::BLACK);
        egui::Image::new(format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"))
            .corner_radius(10)
            .paint_at(ui, rect);
        let hov = resp.hovered();
        let c = rect.center();
        ui.painter().rect_filled(
            Rect::from_center_size(c, Vec2::new(68.0, 48.0)),
            12.0,
            if hov {
                egui::Color32::from_rgb(0xFF, 0x00, 0x00)
            } else {
                egui::Color32::from_black_alpha(200)
            },
        );
        ui.painter().add(egui::Shape::convex_polygon(
            vec![
                c + Vec2::new(-9.0, -12.0),
                c + Vec2::new(14.0, 0.0),
                c + Vec2::new(-9.0, 12.0),
            ],
            egui::Color32::WHITE,
            Stroke::NONE,
        ));
        if !meta.title.is_empty() {
            let band =
                Rect::from_min_max(rect.left_top(), egui::pos2(rect.right(), rect.top() + 44.0));
            ui.painter().rect_filled(
                band,
                egui::CornerRadius {
                    nw: 10,
                    ne: 10,
                    sw: 0,
                    se: 0,
                },
                egui::Color32::from_black_alpha(140),
            );
            let g = ui.painter().layout(
                meta.title.clone(),
                FontId::new(14.0, theme::semibold()),
                egui::Color32::WHITE,
                w - 28.0,
            );
            ui.painter().with_clip_rect(band).galley(
                band.left_top() + Vec2::new(14.0, 12.0),
                g,
                egui::Color32::WHITE,
            );
        }
        let pl = player(&url);
        let resp = resp
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(tr("embed.play_here_right_click_for"));
        if resp.clicked() {
            match &pl {
                Some(pl) => crate::webview::open(pl),
                None => open(ui),
            }
        }
        card_menu(&resp, &url, pl.as_ref());
        return changed;
    }

    // Marcador de web: texto a la izquierda, imagen a la derecha.
    let state = fetch(ui.ctx(), &url);
    let meta = match &state {
        State::Ready(m) => m.clone(),
        _ => Meta::default(),
    };
    let id = egui::Id::new(("embed", b.id));
    let hovered = ui.ctx().read_response(id).is_some_and(|r| r.hovered());
    let has_img = !meta.image.is_empty();
    let r = egui::Frame::new()
        .fill(if hovered { p.hover } else { p.card })
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(10)
        .show(ui, |ui| {
            ui.set_width(w);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let text_w = if has_img { w - 170.0 } else { w };
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(16, 14))
                    .show(ui, |ui| {
                        ui.set_width(text_w - 32.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 4.0;
                            let title = match &state {
                                State::Loading => tr("embed.loading_preview").to_string(),
                                _ if meta.title.is_empty() => host.clone(),
                                _ => meta.title.clone(),
                            };
                            ui.add(
                                egui::Label::new(
                                    RichText::new(title).size(14.5).family(theme::semibold()),
                                )
                                .truncate(),
                            );
                            if !meta.desc.is_empty() {
                                let mut d = meta.desc.clone();
                                if d.chars().count() > 160 {
                                    d = d.chars().take(160).collect::<String>() + "…";
                                }
                                ui.label(RichText::new(d).size(12.5).color(p.muted));
                            }
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                ui.add(icons::img(icons::link(), 12.0, p.muted));
                                let site = if meta.site.is_empty() {
                                    host.clone()
                                } else {
                                    format!("{} · {host}", meta.site)
                                };
                                ui.add(
                                    egui::Label::new(RichText::new(site).size(12.0).color(p.muted))
                                        .truncate(),
                                );
                            });
                        });
                    });
                if has_img {
                    let (ir, _) = ui.allocate_exact_size(Vec2::new(170.0, 108.0), Sense::hover());
                    egui::Image::new(meta.image.as_str())
                        .fit_to_exact_size(ir.size())
                        .maintain_aspect_ratio(false)
                        .corner_radius(egui::CornerRadius {
                            nw: 0,
                            sw: 0,
                            ne: 9,
                            se: 9,
                        })
                        .paint_at(ui, ir);
                }
            });
        })
        .response;
    let pl = player(&url);
    let resp = ui
        .interact(r.rect, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(match &pl {
            Some(pl) => crate::i18n::tr_args(
                "embed.play_with_right_click_for",
                &[("n0", pl.service.to_string())],
            ),
            None => url.clone(),
        });
    if pl.is_some() {
        // Botón de reproducir sobre la imagen (o a la derecha si no hay).
        let c = if has_img {
            egui::pos2(r.rect.right() - 85.0, r.rect.center().y)
        } else {
            egui::pos2(r.rect.right() - 34.0, r.rect.center().y)
        };
        play_badge(ui, c, if has_img { 22.0 } else { 17.0 }, resp.hovered());
    }
    if resp.clicked() {
        match &pl {
            Some(pl) => crate::webview::open(pl),
            None => open(ui),
        }
    }
    card_menu(&resp, &url, pl.as_ref());
    if matches!(state, State::Failed) {
        ui.painter().text(
            r.rect.right_bottom() - Vec2::new(10.0, 8.0),
            Align2::RIGHT_BOTTOM,
            tr("embed.no_preview"),
            FontId::proportional(10.5),
            p.faint,
        );
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls() {
        assert_eq!(
            normalize("github.com/x").as_deref(),
            Some("https://github.com/x")
        );
        assert_eq!(normalize("hola"), None);
        assert_eq!(
            youtube_id("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=1").as_deref(),
            Some("dQw4w9WgXcQ")
        );
        assert_eq!(
            youtube_id("https://youtu.be/dQw4w9WgXcQ?si=a").as_deref(),
            Some("dQw4w9WgXcQ")
        );
        assert_eq!(
            youtube_id("https://youtube.com/shorts/abcdefgh").as_deref(),
            Some("abcdefgh")
        );
    }

    #[test]
    fn players() {
        let sp = player("https://open.spotify.com/intl-es/playlist/0vvXsWCC9xrXsKd4FyS8kM?si=4b5")
            .unwrap();
        assert_eq!(
            sp.url,
            "https://open.spotify.com/embed/playlist/0vvXsWCC9xrXsKd4FyS8kM?theme=0"
        );
        assert_eq!(sp.service, "Spotify");
        assert_eq!(
            player("https://youtu.be/dQw4w9WgXcQ").unwrap().url,
            "https://www.youtube.com/embed/dQw4w9WgXcQ?autoplay=1&rel=0"
        );
        assert_eq!(
            player("https://vimeo.com/76979871").unwrap().service,
            "Vimeo"
        );
        assert!(player("https://www.rust-lang.org/").is_none());
        assert!(player("https://open.spotify.com/").is_none());
    }

    #[test]
    fn og() {
        let html = r#"<html><head><title>T &amp; x</title><meta property="og:title" content="Hola"><meta name='description' content='Desc'></head>"#;
        let m = parse(html, "https://a.com/b");
        assert_eq!(m.title, "Hola");
        assert_eq!(m.desc, "Desc");
    }
}
