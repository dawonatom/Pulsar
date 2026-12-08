//! Iconos de página, base de datos y filas: emoji, icono Lucide con color (`lucide:nombre[:#rrggbb]`)
//! o imagen subida (`img:archivo`). Incluye el selector con pestañas Emoji / Iconos / Subir.

use crate::emoji;
use crate::i18n::tr;
use crate::icons;
use crate::theme::{self, pal};
use eframe::egui::{self, Color32, Rect, RichText, Sense, Ui, Vec2};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

pub const LUCIDE: &str = "lucide:";
pub const IMG: &str = "img:";

/// Colores de la paleta (el primero es «sin color»: el del texto).
pub const COLORS: [(&str, &str); 10] = [
    ("", "default"),
    ("#8b8b8b", "gray"),
    ("#a47c5b", "brown"),
    ("#e0862b", "orange"),
    ("#d9a920", "yellow"),
    ("#3fa56a", "green"),
    ("#3b82d6", "blue"),
    ("#8e5fd1", "purple"),
    ("#d9589a", "pink"),
    ("#d9534f", "red"),
];

struct Entry {
    name: &'static str,
    tags: &'static str,
    inner: &'static str,
}

fn all() -> &'static [Entry] {
    static ALL: OnceLock<Vec<Entry>> = OnceLock::new();
    ALL.get_or_init(|| {
        include_str!("../../assets/lucide.txt")
            .lines()
            .filter_map(|l| {
                let mut p = l.splitn(3, '\t');
                Some(Entry {
                    name: p.next()?,
                    tags: p.next()?,
                    inner: p.next()?,
                })
            })
            .collect()
    })
}

/// Valor guardado de un icono Lucide.
pub fn lucide_value(name: &str, color: &str) -> String {
    if color.is_empty() {
        format!("{LUCIDE}{name}")
    } else {
        format!("{LUCIDE}{name}:{color}")
    }
}

/// `lucide:nombre[:#color]` → (nombre, color).
pub fn parse_lucide(s: &str) -> Option<(&str, Option<Color32>)> {
    let rest = s.strip_prefix(LUCIDE)?;
    let (name, color) = match rest.split_once(':') {
        Some((n, c)) => (n, parse_hex(c)),
        None => (rest, None),
    };
    Some((name, color))
}

fn parse_hex(s: &str) -> Option<Color32> {
    let h = s.strip_prefix('#')?;
    let v = u32::from_str_radix(h, 16).ok()?;
    (h.len() == 6).then(|| Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

/// SVG blanco (se tiñe al pintar) del icono, cacheado.
fn svg(name: &str, px: u32) -> Option<(String, Arc<[u8]>)> {
    static CACHE: OnceLock<Mutex<HashMap<String, Arc<[u8]>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    let mut m = cache.lock().ok()?;
    // egui guarda la textura por dirección, sin tener en cuenta el tamaño: si no se distingue
    // aquí, el primer tamaño en el que se pinta un icono se estira para todos los demás (borroso).
    let uri = format!("bytes://lucide-{name}-{px}.svg");
    if let Some(b) = m.get(name) {
        return Some((uri, b.clone()));
    }
    let e = all().iter().find(|e| e.name == name)?;
    let s = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"#fff\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\">{}</svg>",
        e.inner
    );
    let b: Arc<[u8]> = Arc::from(s.into_bytes());
    m.insert(name.to_string(), b.clone());
    Some((uri, b))
}

/// Pinta un icono Lucide por nombre, teñido con `color`.
pub fn paint_lucide(ui: &Ui, rect: Rect, name: &str, color: Color32) {
    // Se rasteriza al tamaño exacto en píxeles y se coloca sobre la rejilla: así queda nítido.
    let ppp = ui.ctx().pixels_per_point();
    let rect = crate::icons::snap(ppp, rect);
    let px = (rect.width().max(rect.height()) * ppp)
        .round()
        .clamp(8.0, 512.0) as u32;
    if let Some((uri, bytes)) = svg(name, px) {
        egui::Image::new(egui::ImageSource::Bytes {
            uri: uri.into(),
            bytes: egui::load::Bytes::Shared(bytes),
        })
        .fit_to_exact_size(rect.size())
        .tint(color)
        .paint_at(ui, rect);
    }
}

static ASSET_DIR: OnceLock<Mutex<PathBuf>> = OnceLock::new();

pub fn set_asset_dir(p: PathBuf) {
    *ASSET_DIR.get_or_init(Default::default).lock().unwrap() = p;
}

fn asset_dir() -> PathBuf {
    ASSET_DIR
        .get_or_init(Default::default)
        .lock()
        .unwrap()
        .clone()
}

/// Pinta un valor de icono que no es un emoji (Lucide o imagen). `false` si no lo es.
pub fn paint_value(ui: &Ui, rect: Rect, s: &str, default: Color32) -> bool {
    if let Some((name, color)) = parse_lucide(s) {
        paint_lucide(
            ui,
            rect.shrink(rect.width() * 0.06),
            name,
            color.unwrap_or(default),
        );
        return true;
    }
    if let Some(f) = s.strip_prefix(IMG) {
        let uri = format!("file://{}", asset_dir().join(f).display());
        egui::Image::new(uri)
            .corner_radius(4)
            .paint_at(ui, rect.shrink(rect.width() * 0.04));
        return true;
    }
    false
}

// ── Preferencias compartidas con los ajustes ────────────────────────────────────────────────

static ASK: AtomicBool = AtomicBool::new(true);
static CHANGED: AtomicBool = AtomicBool::new(false);
static COLOR: Mutex<String> = Mutex::new(String::new());

/// Copia los ajustes guardados (se llama cada fotograma).
pub fn set_prefs(ask: bool, color: &str) {
    if !CHANGED.load(Ordering::Relaxed) {
        ASK.store(ask, Ordering::Relaxed);
        *COLOR.lock().unwrap() = color.to_string();
    }
}

/// Si el usuario cambió algo en el selector, devuelve (preguntar, color) para guardarlo.
pub fn take_prefs_change() -> Option<(bool, String)> {
    CHANGED
        .swap(false, Ordering::Relaxed)
        .then(|| (ASK.load(Ordering::Relaxed), COLOR.lock().unwrap().clone()))
}

fn color() -> String {
    COLOR.lock().unwrap().clone()
}

fn set_color(c: &str) {
    *COLOR.lock().unwrap() = c.to_string();
    CHANGED.store(true, Ordering::Relaxed);
}

// ── Emojis por grupos (rangos Unicode presentes en la fuente) ────────────────────────────────

enum Row {
    Head(&'static str),
    Emojis(Vec<char>),
}

fn emoji_rows() -> &'static [Row] {
    static ROWS: OnceLock<Vec<Row>> = OnceLock::new();
    ROWS.get_or_init(|| {
        let groups: [(&str, &[(u32, u32)]); 8] = [
            (
                "iconset.people",
                &[
                    (0x1F600, 0x1F64F),
                    (0x1F910, 0x1F92F),
                    (0x1F970, 0x1F97A),
                    (0x1F9D0, 0x1F9D0),
                ],
            ),
            (
                "iconset.gestures",
                &[
                    (0x1F446, 0x1F450),
                    (0x1F64B, 0x1F64F),
                    (0x270A, 0x270D),
                    (0x1F918, 0x1F91F),
                    (0x1F4AA, 0x1F4AA),
                    (0x1F9D1, 0x1F9DD),
                    (0x1F464, 0x1F465),
                ],
            ),
            (
                "iconset.nature",
                &[
                    (0x1F331, 0x1F344),
                    (0x1F400, 0x1F43E),
                    (0x1F980, 0x1F9AE),
                    (0x1F308, 0x1F30F),
                    (0x2600, 0x2614),
                    (0x2744, 0x2744),
                    (0x1F319, 0x1F31F),
                ],
            ),
            (
                "iconset.food",
                &[(0x1F345, 0x1F37F), (0x1F950, 0x1F96B), (0x1F9C0, 0x1F9CB)],
            ),
            (
                "iconset.activities",
                &[
                    (0x1F383, 0x1F3CA),
                    (0x26BD, 0x26BE),
                    (0x1F3AE, 0x1F3B9),
                    (0x1F947, 0x1F94F),
                ],
            ),
            (
                "iconset.travel",
                &[
                    (0x1F680, 0x1F6C5),
                    (0x1F3D4, 0x1F3DF),
                    (0x1F3E0, 0x1F3F0),
                    (0x1F5FA, 0x1F5FF),
                    (0x1F30D, 0x1F30F),
                ],
            ),
            (
                "iconset.objects",
                &[
                    (0x1F4A1, 0x1F4FF),
                    (0x1F4BB, 0x1F4BF),
                    (0x1F5A5, 0x1F5A8),
                    (0x1F50B, 0x1F52E),
                    (0x1F9E0, 0x1F9FF),
                    (0x2692, 0x2699),
                ],
            ),
            (
                "iconset.symbols",
                &[
                    (0x2764, 0x2764),
                    (0x1F493, 0x1F49F),
                    (0x2705, 0x2705),
                    (0x274C, 0x274E),
                    (0x2753, 0x2757),
                    (0x2B50, 0x2B55),
                    (0x2728, 0x2728),
                    (0x26A0, 0x26A1),
                    (0x1F4A5, 0x1F4AF),
                ],
            ),
        ];
        let mut rows = vec![];
        for (name, ranges) in groups {
            let mut list: Vec<char> = vec![];
            for (a, b) in ranges {
                for u in *a..=*b {
                    if let Some(c) = char::from_u32(u)
                        && emoji::is_emoji(c)
                        && !list.contains(&c)
                    {
                        list.push(c);
                    }
                }
            }
            if list.is_empty() {
                continue;
            }
            rows.push(Row::Head(name));
            rows.extend(list.chunks(10).map(|c| Row::Emojis(c.to_vec())));
        }
        rows
    })
}

#[derive(Clone, Default)]
struct St {
    tab: u8,
    search: String,
    /// Icono elegido a la espera de color (modo «preguntar cada vez»).
    pending: Option<String>,
    color_open: bool,
}

const W: f32 = 340.0;

fn tab_btn(ui: &mut Ui, label: &str, on: bool) -> bool {
    let p = pal();
    let g = ui.painter().layout_no_wrap(
        label.into(),
        egui::FontId::new(13.5, theme::medium()),
        p.text,
    );
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(g.size().x + 20.0, 28.0), Sense::click());
    let c = if on || resp.hovered() {
        p.text
    } else {
        p.muted
    };
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::new(13.5, theme::medium()),
        c,
    );
    if on {
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            egui::Stroke::new(2.0, p.text),
        );
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

fn swatch(ui: &mut Ui, hex: &str, selected: bool) -> bool {
    let p = pal();
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
    let fill = parse_hex(hex).unwrap_or(p.text);
    let r = rect.shrink(3.0);
    ui.painter()
        .circle_filled(r.center(), r.width() / 2.0, fill);
    if hex.is_empty() {
        ui.painter().circle_stroke(
            r.center(),
            r.width() / 2.0,
            egui::Stroke::new(1.0, p.border),
        );
    }
    if selected {
        ui.painter()
            .circle_stroke(rect.center(), 10.5, egui::Stroke::new(1.5, p.accent));
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

/// Selector de icono. `rich`: con color y subida de imagen (las propiedades de una base no los llevan).
/// Devuelve el valor a guardar.
pub fn picker(ui: &mut Ui, rich: bool) -> Option<String> {
    let p = pal();
    let sid = ui.id().with("iconset-picker");
    let mut st: St = ui.data_mut(|d| d.get_temp(sid)).unwrap_or_else(|| St {
        // Capturas: PULSAR_TAB=1 abre la pestaña de iconos (y PULSAR_PENDING un icono a la espera de color).
        tab: std::env::var("PULSAR_TAB")
            .ok()
            .and_then(|t| t.parse().ok())
            .unwrap_or(0),
        pending: std::env::var("PULSAR_PENDING").ok(),
        ..Default::default()
    });
    let mut out = None;
    ui.set_width(W);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let mut tabs = vec![tr("iconset.emoji"), tr("iconset.icons")];
        if rich {
            tabs.push(tr("iconset.upload"));
        }
        for (k, t) in tabs.iter().enumerate() {
            if tab_btn(ui, t, st.tab as usize == k) {
                st.tab = k as u8;
            }
        }
    });
    ui.add(egui::Separator::default().spacing(4.0));

    if st.tab == 2 && rich {
        ui.add_space(6.0);
        ui.vertical_centered(|ui| {
            if ui
                .add_sized(
                    [W - 20.0, 56.0],
                    egui::Button::image_and_text(
                        icons::img(icons::image(), 16.0, p.muted),
                        RichText::new(tr("iconset.upload_image")).color(p.muted),
                    ),
                )
                .clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("img", &["png", "jpg", "jpeg", "webp", "gif", "svg"])
                    .pick_file()
            {
                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("png")
                    .to_lowercase();
                let name = format!("icon-{}.{ext}", pulsar_core::new_id());
                let dir = asset_dir();
                let _ = std::fs::create_dir_all(&dir);
                if std::fs::copy(&path, dir.join(&name)).is_ok() {
                    out = Some(format!("{IMG}{name}"));
                }
            }
            ui.add_space(4.0);
            ui.label(
                RichText::new(tr("iconset.upload_hint"))
                    .size(11.5)
                    .color(p.faint),
            );
        });
        ui.add_space(6.0);
        ui.data_mut(|d| d.insert_temp(sid, st));
        return out;
    }

    // Buscador (+ aleatorio, + color en la pestaña de iconos).
    let mut random = false;
    let mut color_btn: Option<Rect> = None;
    ui.horizontal(|ui| {
        egui::Frame::new()
            .stroke(egui::Stroke::new(1.0, p.border))
            .corner_radius(6)
            .inner_margin(egui::Margin::symmetric(6, 3))
            .show(ui, |ui| {
                ui.add(icons::img(icons::search(), 13.0, p.faint));
                ui.add(
                    egui::TextEdit::singleline(&mut st.search)
                        .frame(false)
                        .hint_text(tr("iconset.filter"))
                        .desired_width(if rich && st.tab == 1 {
                            W - 120.0
                        } else {
                            W - 90.0
                        }),
                );
            });
        let (r, resp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(r, 6.0, p.hover);
        }
        icons::paint(
            ui,
            icons::shuffle(),
            Rect::from_center_size(r.center(), Vec2::splat(14.0)),
            p.muted,
        );
        random = resp
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked();
        if rich && st.tab == 1 {
            let (r, resp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
            let cur = color();
            let fill = parse_hex(&cur).unwrap_or(p.muted);
            ui.painter().rect_stroke(
                r,
                6.0,
                egui::Stroke::new(1.0, if resp.hovered() { p.accent } else { p.border }),
                egui::StrokeKind::Inside,
            );
            ui.painter().circle_filled(r.center(), 6.0, fill);
            color_btn = Some(r);
            if resp
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                st.color_open = !st.color_open;
            }
        }
    });

    // Paleta de color (y «preguntar cada vez»): ventanita aparte junto al botón de color. Queda
    // dentro del recuadro del selector para que un clic en ella no lo cierre.
    let mut commit_color: Option<String> = None;
    if rich && st.tab == 1 && (st.color_open || st.pending.is_some()) {
        let anchor = color_btn
            .map(|r| r.right_bottom() + Vec2::new(0.0, 6.0))
            .unwrap_or(ui.cursor().min);
        let area = egui::Area::new(sid.with("color-pop"))
            .order(egui::Order::Foreground)
            .pivot(egui::Align2::RIGHT_TOP)
            .fixed_pos(anchor)
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style())
                    .inner_margin(egui::Margin::same(12))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 10.0);
                        if st.pending.is_some() {
                            ui.label(
                                RichText::new(tr("iconset.pick_color"))
                                    .size(12.0)
                                    .color(p.muted),
                            );
                        } else {
                            ui.label(RichText::new(tr("iconset.color")).size(12.0).color(p.muted));
                        }
                        let cur = color();
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                            ui.set_max_width(5.0 * 28.0);
                            for (hex, _) in COLORS {
                                if swatch(ui, hex, cur == hex) {
                                    commit_color = Some(hex.to_string());
                                }
                            }
                        });
                        let mut ask = ASK.load(Ordering::Relaxed);
                        ui.horizontal(|ui| {
                            if crate::settings::switch(ui, &mut ask) {
                                ASK.store(ask, Ordering::Relaxed);
                                CHANGED.store(true, Ordering::Relaxed);
                            }
                            ui.label(RichText::new(tr("iconset.ask_every_time")).size(12.5));
                        });
                    });
            });
        // Un clic fuera de la ventanita (y del botón) la cierra.
        if st.pending.is_none()
            && ui.input(|i| i.pointer.any_pressed())
            && let Some(pp) = ui.input(|i| i.pointer.interact_pos())
            && !area.response.rect.contains(pp)
            && !color_btn.is_some_and(|r| r.contains(pp))
        {
            st.color_open = false;
        }
    }
    if let Some(c) = commit_color {
        set_color(&c);
        if let Some(name) = st.pending.take() {
            out = Some(lucide_value(&name, &c));
        }
    }

    let q = st.search.trim().to_lowercase();
    if st.tab == 0 {
        if random {
            let rows = emoji_rows();
            let all: Vec<char> = rows
                .iter()
                .filter_map(|r| {
                    if let Row::Emojis(v) = r {
                        Some(v.clone())
                    } else {
                        None
                    }
                })
                .flatten()
                .collect();
            if !all.is_empty() {
                let k = (pulsar_core::new_id() as usize) % all.len();
                out = Some(all[k].to_string());
            }
        }
        let rows = emoji_rows();
        egui::ScrollArea::vertical()
            .max_height(300.0)
            .auto_shrink([false, true])
            .show_rows(ui, 30.0, rows.len(), |ui, range| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for r in &rows[range] {
                    match r {
                        Row::Head(h) => {
                            let (rect, _) =
                                ui.allocate_exact_size(Vec2::new(W - 12.0, 30.0), Sense::hover());
                            ui.painter().text(
                                egui::pos2(rect.left() + 4.0, rect.bottom() - 6.0),
                                egui::Align2::LEFT_BOTTOM,
                                tr(h).to_uppercase(),
                                egui::FontId::new(10.5, theme::semibold()),
                                p.muted,
                            );
                        }
                        Row::Emojis(v) => {
                            let (rect, _) =
                                ui.allocate_exact_size(Vec2::new(W - 12.0, 30.0), Sense::hover());
                            for (k, c) in v.iter().enumerate() {
                                let cell = Rect::from_min_size(
                                    rect.min + Vec2::new(k as f32 * 30.0, 0.0),
                                    Vec2::splat(30.0),
                                );
                                let resp =
                                    ui.interact(cell, ui.id().with(("emo", *c)), Sense::click());
                                if resp.hovered() {
                                    ui.painter().rect_filled(cell, 6.0, p.hover);
                                }
                                emoji::paint_icon(ui, cell, &c.to_string(), 20.0);
                                if resp
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    out = Some(c.to_string());
                                }
                            }
                        }
                    }
                }
            });
    } else {
        let list: Vec<&Entry> = all()
            .iter()
            .filter(|e| q.is_empty() || e.name.contains(&q) || e.tags.contains(&q))
            .collect();
        if random && !list.is_empty() {
            let name = list[(pulsar_core::new_id() as usize) % list.len()].name;
            if rich && ASK.load(Ordering::Relaxed) {
                st.pending = Some(name.to_string());
            } else {
                out = Some(lucide_value(
                    name,
                    &if rich { color() } else { String::new() },
                ));
            }
        }
        const COLS: usize = 9;
        let nrows = list.len().div_ceil(COLS);
        let cur = color();
        let tint = if rich {
            parse_hex(&cur).unwrap_or(p.text)
        } else {
            p.text
        };
        egui::ScrollArea::vertical()
            .max_height(300.0)
            .auto_shrink([false, true])
            .show_rows(ui, 34.0, nrows.max(1), |ui, range| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for r in range {
                    let (row, _) =
                        ui.allocate_exact_size(Vec2::new(W - 12.0, 34.0), Sense::hover());
                    for (k, e) in list.iter().skip(r * COLS).take(COLS).enumerate() {
                        let rect = Rect::from_min_size(
                            row.min + Vec2::new(k as f32 * 36.0, 0.0),
                            Vec2::splat(34.0),
                        );
                        let resp = ui.interact(rect, ui.id().with(("ico", e.name)), Sense::click());
                        let sel = st.pending.as_deref() == Some(e.name);
                        if resp.hovered() || sel {
                            ui.painter().rect_filled(
                                rect,
                                6.0,
                                if sel { p.selected } else { p.hover },
                            );
                        }
                        paint_lucide(
                            ui,
                            Rect::from_center_size(rect.center(), Vec2::splat(19.0)),
                            e.name,
                            tint,
                        );
                        if resp
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text(e.name)
                            .clicked()
                        {
                            if rich && ASK.load(Ordering::Relaxed) {
                                st.pending = Some(e.name.to_string());
                            } else {
                                out = Some(lucide_value(
                                    e.name,
                                    &if rich { cur.clone() } else { String::new() },
                                ));
                            }
                        }
                    }
                }
                if list.is_empty() {
                    ui.add_space(8.0);
                    ui.label(RichText::new(tr("iconset.no_results")).color(p.faint));
                }
            });
    }
    if out.is_some() {
        st.pending = None;
        st.search.clear();
    }
    ui.data_mut(|d| d.insert_temp(sid, st));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lucide_values_roundtrip() {
        assert!(all().len() > 1000);
        let v = lucide_value("house", "#3b82d6");
        assert_eq!(
            parse_lucide(&v),
            Some(("house", Some(Color32::from_rgb(0x3b, 0x82, 0xd6))))
        );
        assert_eq!(parse_lucide("lucide:star"), Some(("star", None)));
        assert_eq!(parse_lucide("📄"), None);
        assert!(svg("house", 24).is_some());
    }
}
