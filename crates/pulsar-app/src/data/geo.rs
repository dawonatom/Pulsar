//! Mapa real para la vista Mapa: busca cada lugar en Nominatim (OpenStreetMap) y dibuja
//! las teselas de OSM. Todo se guarda en caché en disco (`assets/map/`), así que cada
//! lugar y cada tesela se descargan una sola vez. Respeta la política de uso de OSM:
//! identificador propio, una búsqueda por segundo y atribución visible.

use crate::icons;
use crate::theme::{self, pal};
use eframe::egui::{self, Color32, CursorIcon, FontId, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use pulsar_core::Id;
use std::collections::HashMap;
use std::f64::consts::PI;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const UA: &str = "Pulsar/0.1 (aplicacion de notas de escritorio)";
const TILE: f64 = 256.0;

type TileKey = (u8, u32, u32);

enum Msg {
    Place(String, Option<(f64, f64)>),
    Tile(TileKey, Option<egui::ColorImage>),
}

enum Tile {
    Loading,
    Ready(egui::TextureHandle),
    Failed,
}

/// Encuadre de un mapa: centro (lat, lon) y zoom entero.
#[derive(Clone, Copy)]
struct Cam {
    lat: f64,
    lon: f64,
    zoom: u8,
}

#[derive(Default)]
pub struct Geo {
    dir: PathBuf,
    loaded: bool,
    places: HashMap<String, Option<(f64, f64)>>,
    asking: Option<String>,
    last_ask: f64,
    inbox: Arc<Mutex<Vec<Msg>>>,
    tiles: HashMap<TileKey, Tile>,
    cams: HashMap<Id, Cam>,
}

/// Una chincheta: fila, título, lugar y color.
pub struct Pin {
    pub id: Id,
    pub title: String,
    pub place: String,
    pub color: Color32,
}

pub enum MapOut {
    None,
    Open(Id),
}

fn world(lat: f64, lon: f64, zoom: u8) -> (f64, f64) {
    let size = TILE * f64::from(1u32 << zoom);
    let lat = lat.clamp(-85.0511, 85.0511).to_radians();
    let x = (lon + 180.0) / 360.0 * size;
    let y = (1.0 - (lat.tan() + 1.0 / lat.cos()).ln() / PI) / 2.0 * size;
    (x, y)
}

fn unworld(x: f64, y: f64, zoom: u8) -> (f64, f64) {
    let size = TILE * f64::from(1u32 << zoom);
    let lon = x / size * 360.0 - 180.0;
    let n = PI - 2.0 * PI * y / size;
    let lat = (0.5 * (n.exp() - (-n).exp())).atan().to_degrees();
    (lat, lon)
}

fn decode(bytes: &[u8]) -> Option<egui::ColorImage> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    Some(egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()))
}

impl Geo {
    pub fn set_dir(&mut self, assets: &std::path::Path) {
        self.dir = assets.join("map");
    }

    fn cache_file(&self) -> PathBuf {
        self.dir.join("places.json")
    }

    fn load(&mut self) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        if let Ok(s) = std::fs::read_to_string(self.cache_file()) {
            self.places = serde_json::from_str(&s).unwrap_or_default();
        }
    }

    fn save(&self) {
        let _ = std::fs::create_dir_all(&self.dir);
        if let Ok(s) = serde_json::to_string(&self.places) {
            let _ = std::fs::write(self.cache_file(), s);
        }
    }

    fn pump(&mut self, ctx: &egui::Context) {
        let msgs: Vec<Msg> = std::mem::take(&mut *self.inbox.lock().unwrap());
        let mut save = false;
        for m in msgs {
            match m {
                Msg::Place(q, r) => {
                    self.places.insert(q.clone(), r);
                    if self.asking.as_deref() == Some(q.as_str()) {
                        self.asking = None;
                    }
                    save = true;
                }
                Msg::Tile(k, img) => {
                    let t = match img {
                        Some(img) => Tile::Ready(ctx.load_texture(
                            format!("tile-{}-{}-{}", k.0, k.1, k.2),
                            img,
                            egui::TextureOptions::LINEAR,
                        )),
                        None => Tile::Failed,
                    };
                    self.tiles.insert(k, t);
                }
            }
        }
        if save {
            self.save();
        }
    }

    /// Coordenadas de un lugar; si aún no se conocen, lo pide (una búsqueda por segundo).
    fn locate(&mut self, ctx: &egui::Context, place: &str) -> Option<(f64, f64)> {
        let key = place.trim().to_lowercase();
        if let Some(r) = self.places.get(&key) {
            return *r;
        }
        let now = ctx.input(|i| i.time);
        if self.asking.is_none() && now - self.last_ask > 1.1 {
            self.asking = Some(key.clone());
            self.last_ask = now;
            let url = format!(
                "https://nominatim.openstreetmap.org/search?format=json&limit=1&q={}",
                crate::db_props::url_encode(place.trim())
            );
            let mut req = ehttp::Request::get(url);
            req.headers.insert("User-Agent", UA);
            let inbox = self.inbox.clone();
            let ctx = ctx.clone();
            ehttp::fetch(req, move |res| {
                let found = res.ok().filter(|r| r.ok).and_then(|r| {
                    let v: serde_json::Value = serde_json::from_slice(&r.bytes).ok()?;
                    let first = v.as_array()?.first()?;
                    let lat = first.get("lat")?.as_str()?.parse().ok()?;
                    let lon = first.get("lon")?.as_str()?.parse().ok()?;
                    Some((lat, lon))
                });
                inbox.lock().unwrap().push(Msg::Place(key, found));
                ctx.request_repaint();
            });
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(400));
        None
    }

    fn tile(&mut self, ctx: &egui::Context, k: TileKey) -> Option<&egui::TextureHandle> {
        if let std::collections::hash_map::Entry::Vacant(e) = self.tiles.entry(k) {
            e.insert(Tile::Loading);
            let path = self
                .dir
                .join("tiles")
                .join(format!("{}/{}/{}.png", k.0, k.1, k.2));
            let inbox = self.inbox.clone();
            let ctx = ctx.clone();
            if let Ok(bytes) = std::fs::read(&path) {
                std::thread::spawn(move || {
                    inbox.lock().unwrap().push(Msg::Tile(k, decode(&bytes)));
                    ctx.request_repaint();
                });
            } else {
                let mut req = ehttp::Request::get(format!(
                    "https://tile.openstreetmap.org/{}/{}/{}.png",
                    k.0, k.1, k.2
                ));
                req.headers.insert("User-Agent", UA);
                ehttp::fetch(req, move |res| {
                    let img = res.ok().filter(|r| r.ok).and_then(|r| {
                        let img = decode(&r.bytes)?;
                        if let Some(parent) = path.parent() {
                            let _ = std::fs::create_dir_all(parent);
                        }
                        let _ = std::fs::write(&path, &r.bytes);
                        Some(img)
                    });
                    inbox.lock().unwrap().push(Msg::Tile(k, img));
                    ctx.request_repaint();
                });
            }
        }
        match self.tiles.get(&k) {
            Some(Tile::Ready(t)) => Some(t),
            _ => None,
        }
    }

    /// Lugares de la lista que aún se están buscando o que no se encontraron.
    pub fn status(&self, places: &[String]) -> (usize, usize) {
        let mut pending = 0;
        let mut missing = 0;
        for p in places {
            match self.places.get(&p.trim().to_lowercase()) {
                None => pending += 1,
                Some(None) => missing += 1,
                Some(Some(_)) => {}
            }
        }
        (pending, missing)
    }

    /// Mapa interactivo: arrastrar para moverse, rueda o botones para el zoom.
    pub fn map(&mut self, ui: &mut Ui, key: Id, pins: &[Pin], height: f32) -> MapOut {
        let ctx = ui.ctx().clone();
        self.load();
        self.pump(&ctx);
        let p = pal();
        let located: Vec<(&Pin, (f64, f64))> = pins
            .iter()
            .filter_map(|pin| self.locate(&ctx, &pin.place).map(|c| (pin, c)))
            .collect();

        let (rect, resp) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), height),
            Sense::click_and_drag(),
        );
        // Encuadre inicial: todas las chinchetas a la vista. Se recalcula mientras llegan lugares
        // nuevos, hasta que el usuario mueve el mapa.
        let fit = |pts: &[(f64, f64)]| -> Cam {
            if pts.is_empty() {
                return Cam {
                    lat: 25.0,
                    lon: 0.0,
                    zoom: 2,
                };
            }
            let (mut a, mut b) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
            for &(lat, lon) in pts {
                a = (a.0.min(lat), a.1.min(lon));
                b = (b.0.max(lat), b.1.max(lon));
            }
            let (lat, lon) = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
            let mut zoom = 14u8;
            while zoom > 1 {
                let (x0, y0) = world(b.0, a.1, zoom);
                let (x1, y1) = world(a.0, b.1, zoom);
                if (x1 - x0) < f64::from(rect.width()) - 120.0
                    && (y1 - y0) < f64::from(rect.height()) - 120.0
                {
                    break;
                }
                zoom -= 1;
            }
            Cam { lat, lon, zoom }
        };
        let moved_id = egui::Id::new(("map-moved", key));
        let moved: bool = ctx.data(|d| d.get_temp(moved_id)).unwrap_or(false);
        let pts: Vec<(f64, f64)> = located.iter().map(|(_, c)| *c).collect();
        let mut cam = if moved {
            self.cams.get(&key).copied().unwrap_or_else(|| fit(&pts))
        } else {
            fit(&pts)
        };

        // Arrastrar y hacer zoom.
        if resp.dragged() {
            let (x, y) = world(cam.lat, cam.lon, cam.zoom);
            let d = resp.drag_delta();
            (cam.lat, cam.lon) = unworld(x - f64::from(d.x), y - f64::from(d.y), cam.zoom);
            ctx.data_mut(|dd| dd.insert_temp(moved_id, true));
            ctx.set_cursor_icon(CursorIcon::Grabbing);
        } else if resp.hovered() {
            ctx.set_cursor_icon(CursorIcon::Grab);
        }
        let zoom_by = |cam: &mut Cam, dz: i32| {
            let z = (i32::from(cam.zoom) + dz).clamp(2, 18) as u8;
            if z != cam.zoom {
                cam.zoom = z;
                ctx.data_mut(|dd| dd.insert_temp(moved_id, true));
            }
        };
        if resp.hovered() {
            let scroll = ui.input(|i| i.raw_scroll_delta.y);
            if scroll.abs() > 0.5 {
                zoom_by(&mut cam, if scroll > 0.0 { 1 } else { -1 });
            }
            // Que la página no se desplace mientras se hace zoom en el mapa.
            ui.input_mut(|i| {
                i.smooth_scroll_delta = Vec2::ZERO;
                i.raw_scroll_delta = Vec2::ZERO;
            });
        }
        if resp.double_clicked() {
            zoom_by(&mut cam, 1);
        }

        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 10.0, p.selected);
        let (cx, cy) = world(cam.lat, cam.lon, cam.zoom);
        let origin = (
            cx - f64::from(rect.width()) / 2.0,
            cy - f64::from(rect.height()) / 2.0,
        );
        let n = 1u32 << cam.zoom;
        let tx0 = (origin.0 / TILE).floor() as i64;
        let ty0 = (origin.1 / TILE).floor() as i64;
        let tx1 = ((origin.0 + f64::from(rect.width())) / TILE).floor() as i64;
        let ty1 = ((origin.1 + f64::from(rect.height())) / TILE).floor() as i64;
        let to_screen = |x: f64, y: f64| {
            Pos2::new(
                rect.left() + (x - origin.0) as f32,
                rect.top() + (y - origin.1) as f32,
            )
        };
        for ty in ty0..=ty1 {
            if ty < 0 || ty >= i64::from(n) {
                continue;
            }
            for tx in tx0..=tx1 {
                let wx = tx.rem_euclid(i64::from(n)) as u32;
                let tr = Rect::from_min_size(
                    to_screen(tx as f64 * TILE, ty as f64 * TILE),
                    Vec2::splat(TILE as f32),
                );
                match self.tile(&ctx, (cam.zoom, wx, ty as u32)) {
                    Some(t) => {
                        painter.image(
                            t.id(),
                            tr,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    }
                    None => {
                        painter.rect_stroke(
                            tr,
                            0.0,
                            Stroke::new(1.0, p.border),
                            egui::StrokeKind::Inside,
                        );
                    }
                }
            }
        }

        // Chinchetas.
        let mut out = MapOut::None;
        let hover = ctx.pointer_hover_pos().filter(|pp| rect.contains(*pp));
        let mut tip: Option<(Pos2, &str)> = None;
        for (pin, (lat, lon)) in &located {
            let (x, y) = world(*lat, *lon, cam.zoom);
            let at = to_screen(x, y);
            if !rect.expand(20.0).contains(at) {
                continue;
            }
            let head = at - Vec2::new(0.0, 22.0);
            let near = hover.is_some_and(|h| h.distance(head) < 14.0);
            painter.circle_filled(at, 4.0, Color32::from_black_alpha(60));
            painter.add(egui::Shape::convex_polygon(
                vec![head + Vec2::new(-9.0, 4.0), at, head + Vec2::new(9.0, 4.0)],
                pin.color,
                Stroke::NONE,
            ));
            painter.circle(
                head,
                if near { 13.0 } else { 11.0 },
                pin.color,
                Stroke::new(2.0, Color32::WHITE),
            );
            painter.circle_filled(head, 4.0, Color32::WHITE);
            if near {
                tip = Some((head, pin.title.as_str()));
                ctx.set_cursor_icon(CursorIcon::PointingHand);
                if resp.clicked() {
                    out = MapOut::Open(pin.id);
                }
            }
        }
        if let Some((at, title)) = tip {
            let g = painter.layout_no_wrap(
                title.to_string(),
                FontId::new(13.0, theme::semibold()),
                p.text,
            );
            let r =
                Rect::from_center_size(at - Vec2::new(0.0, 30.0), g.size() + Vec2::new(20.0, 12.0));
            painter.rect(
                r,
                6.0,
                p.card,
                Stroke::new(1.0, p.border),
                egui::StrokeKind::Inside,
            );
            painter.galley(r.min + Vec2::new(10.0, 6.0), g, p.text);
        }

        // Zoom (+/−) y atribución obligatoria de OpenStreetMap.
        let zr = Rect::from_min_size(
            rect.right_top() + Vec2::new(-44.0, 12.0),
            Vec2::new(32.0, 64.0),
        );
        painter.rect(
            zr,
            8.0,
            p.card,
            Stroke::new(1.0, p.border),
            egui::StrokeKind::Inside,
        );
        painter.hline(zr.x_range(), zr.center().y, Stroke::new(1.0, p.border));
        for (k, (icon, dz)) in [(icons::plus(), 1), (icons::minus(), -1)]
            .into_iter()
            .enumerate()
        {
            let br =
                Rect::from_min_size(zr.min + Vec2::new(0.0, k as f32 * 32.0), Vec2::splat(32.0));
            let b = ui.interact(br, egui::Id::new(("map-zoom", key, k)), Sense::click());
            icons::paint(
                ui,
                icon,
                Rect::from_center_size(br.center(), Vec2::splat(14.0)),
                if b.hovered() { p.text } else { p.muted },
            );
            if b.clicked() {
                zoom_by(&mut cam, dz);
            }
        }
        let attr = "© OpenStreetMap";
        let g = painter.layout_no_wrap(attr.into(), FontId::proportional(10.5), p.muted);
        let ar = Rect::from_min_size(
            rect.right_bottom() - g.size() - Vec2::new(14.0, 8.0),
            g.size() + Vec2::new(10.0, 4.0),
        );
        painter.rect_filled(ar, 4.0, p.card.gamma_multiply(0.85));
        painter.galley(ar.min + Vec2::new(5.0, 2.0), g, p.muted);
        if ui
            .interact(ar, egui::Id::new(("map-attr", key)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .clicked()
        {
            ctx.open_url(egui::OpenUrl::new_tab(
                "https://www.openstreetmap.org/copyright",
            ));
        }
        painter.rect_stroke(
            rect,
            10.0,
            Stroke::new(1.0, p.border),
            egui::StrokeKind::Inside,
        );
        self.cams.insert(key, cam);
        out
    }

    /// Centra el mapa en un lugar ya localizado.
    pub fn focus(&mut self, ctx: &egui::Context, key: Id, place: &str) {
        if let Some(Some((lat, lon))) = self.places.get(&place.trim().to_lowercase()).copied() {
            self.cams.insert(key, Cam { lat, lon, zoom: 14 });
            ctx.data_mut(|d| d.insert_temp(egui::Id::new(("map-moved", key)), true));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mercator_round_trip() {
        for &(lat, lon) in &[(40.4168, -3.7038), (-33.86, 151.2), (0.0, 0.0)] {
            let (x, y) = world(lat, lon, 10);
            let (a, b) = unworld(x, y, 10);
            assert!((a - lat).abs() < 1e-6 && (b - lon).abs() < 1e-6);
        }
    }
}
