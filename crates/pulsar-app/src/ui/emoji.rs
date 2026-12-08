//! Emojis a color: rasteriza los glifos COLR de Segoe UI Emoji (los mismos que usaba
//! WebView2) con swash y los cachea como texturas. egui solo pinta glifos monocromos.

use eframe::egui::{self, Color32, ColorImage, Rect, TextureHandle, TextureOptions, Vec2};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use swash::FontRef;
use swash::scale::{Render, ScaleContext, Source, StrikeWith, image::Content};

const RASTER: f32 = 72.0;

fn font_data() -> Option<&'static [u8]> {
    static DATA: OnceLock<Option<Vec<u8>>> = OnceLock::new();
    DATA.get_or_init(|| {
        let dir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
        std::fs::read(
            std::path::Path::new(&dir)
                .join("Fonts")
                .join("seguiemj.ttf"),
        )
        .ok()
    })
    .as_deref()
}

fn in_ranges(c: char) -> bool {
    matches!(c as u32,
        0x1F000..=0x1FAFF | 0x2600..=0x27BF | 0x2300..=0x23FF | 0x2B05..=0x2B07 | 0x2B1B..=0x2B1C | 0x2B50 | 0x2B55 | 0x3030 | 0x303D | 0x3297 | 0x3299)
}

/// ¿Se dibuja este carácter como emoji a color?
pub fn is_emoji(c: char) -> bool {
    if !in_ranges(c) {
        return false;
    }
    let Some(data) = font_data() else {
        return false;
    };
    FontRef::from_index(data, 0).is_some_and(|f| f.charmap().map(c) != 0)
}

/// Caracteres que acompañan a un emoji y no se dibujan por separado.
pub fn is_modifier(c: char) -> bool {
    matches!(c as u32, 0xFE0F | 0x200D | 0x1F3FB..=0x1F3FF | 0x20E3)
}

fn rasterize(c: char) -> Option<ColorImage> {
    let font = FontRef::from_index(font_data()?, 0)?;
    let gid = font.charmap().map(c);
    if gid == 0 {
        return None;
    }
    let mut ctx = ScaleContext::new();
    let mut scaler = ctx.builder(font).size(RASTER).hint(false).build();
    let img = Render::new(&[
        Source::ColorOutline(0),
        Source::ColorBitmap(StrikeWith::BestFit),
    ])
    .render(&mut scaler, gid)?;
    if img.content != Content::Color || img.placement.width == 0 {
        return None;
    }
    // Centramos el glifo en un lienzo cuadrado para que todos tengan el mismo tamaño.
    let side = (RASTER * 1.25) as usize;
    let (w, h) = (img.placement.width as usize, img.placement.height as usize);
    let ox = side.saturating_sub(w) / 2;
    let oy = side.saturating_sub(h) / 2;
    let mut px = vec![Color32::TRANSPARENT; side * side];
    for y in 0..h.min(side) {
        for x in 0..w.min(side) {
            let i = (y * w + x) * 4;
            let [r, g, b, a] = [
                img.data[i],
                img.data[i + 1],
                img.data[i + 2],
                img.data[i + 3],
            ];
            px[(y + oy) * side + x + ox] = Color32::from_rgba_unmultiplied(r, g, b, a);
        }
    }
    Some(ColorImage {
        size: [side, side],
        pixels: px,
    })
}

/// Textura del emoji (rasterizada una sola vez).
pub fn texture(ctx: &egui::Context, c: char) -> Option<egui::TextureId> {
    static CACHE: OnceLock<Mutex<HashMap<char, Option<TextureHandle>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    let mut map = cache.lock().ok()?;
    map.entry(c)
        .or_insert_with(|| {
            rasterize(c).map(|img| {
                ctx.load_texture(format!("emoji-{:x}", c as u32), img, TextureOptions::LINEAR)
            })
        })
        .as_ref()
        .map(|t| t.id())
}

/// Icono como texto para etiquetas de menú: los iconos vectoriales (`lucide:…`) no se pueden
/// escribir como texto, así que se omiten en vez de mostrar su código.
pub fn as_text(icon: &str) -> &str {
    if icon.starts_with("lucide:") {
        ""
    } else {
        icon
    }
}

/// Primer emoji de un texto (para iconos de páginas).
pub fn first(s: &str) -> Option<char> {
    s.chars().find(|c| is_emoji(*c))
}

pub fn paint(ctx: &egui::Context, painter: &egui::Painter, rect: Rect, c: char) -> bool {
    match texture(ctx, c) {
        Some(tex) => {
            painter.image(
                tex,
                rect,
                Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            true
        }
        None => false,
    }
}

/// Pinta un icono (emoji a color si existe; si no, el texto tal cual).
pub fn paint_icon(ui: &egui::Ui, rect: Rect, s: &str, size: f32) {
    if crate::iconset::paint_value(
        ui,
        Rect::from_center_size(rect.center(), Vec2::splat(size * 1.1)),
        s,
        ui.visuals().text_color(),
    ) {
        return;
    }
    let drawn = first(s).is_some_and(|c| {
        paint(
            ui.ctx(),
            ui.painter(),
            Rect::from_center_size(rect.center(), Vec2::splat(size * 1.25)),
            c,
        )
    });
    if !drawn && !s.is_empty() {
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            s,
            egui::FontId::proportional(size),
            ui.visuals().text_color(),
        );
    }
}

/// Icono de emoji como widget. Devuelve la respuesta (clicable si `sense` lo es).
pub fn icon(ui: &mut egui::Ui, s: &str, size: f32, sense: egui::Sense) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size * 1.3), sense);
    if resp.hovered() && sense.senses_click() {
        ui.painter()
            .rect_filled(rect, 6.0, crate::theme::pal().hover);
    }
    paint_icon(ui, rect, s, size);
    resp
}

/// Superpone emojis a color sobre un texto ya dibujado cuyos emojis se pintaron transparentes.
pub fn overlay(ui: &egui::Ui, galley: &egui::Galley, origin: egui::Pos2) {
    for row in &galley.rows {
        for g in &row.glyphs {
            if is_emoji(g.chr) {
                let r = g.logical_rect().translate(origin.to_vec2());
                let s = r.height().min(r.width().max(r.height() * 0.9)) * 1.05;
                paint(
                    ui.ctx(),
                    ui.painter(),
                    Rect::from_center_size(r.center(), Vec2::splat(s)),
                    g.chr,
                );
            }
        }
    }
}

/// LayoutJob de texto plano con los emojis transparentes (para `overlay`).
pub fn plain_job(
    text: &str,
    font: egui::FontId,
    color: Color32,
    wrap: f32,
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = wrap;
    let normal = egui::TextFormat::simple(font.clone(), color);
    let hidden = egui::TextFormat::simple(font, Color32::TRANSPARENT);
    let mut start = 0;
    for (i, c) in text.char_indices() {
        if is_emoji(c) || is_modifier(c) {
            if start < i {
                job.append(&text[start..i], 0.0, normal.clone());
            }
            job.append(&text[i..i + c.len_utf8()], 0.0, hidden.clone());
            start = i + c.len_utf8();
        }
    }
    if start < text.len() {
        job.append(&text[start..], 0.0, normal);
    }
    job
}

/// Etiqueta con emojis a color (para títulos y textos de UI).
pub fn label(
    ui: &mut egui::Ui,
    text: impl Into<egui::WidgetText>,
    sense: egui::Sense,
) -> egui::Response {
    let wt: egui::WidgetText = text.into();
    let raw = wt.text().to_string();
    if !raw.chars().any(is_emoji) {
        return ui.add(egui::Label::new(wt).sense(sense).selectable(false));
    }
    let galley = wt.into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        egui::TextStyle::Body,
    );
    let (rect, resp) = ui.allocate_exact_size(galley.size(), sense);
    // Re-dibujamos el texto con los emojis transparentes y los superponemos a color.
    let mut job = (*galley.job).clone();
    hide(&mut job);
    let color = ui.visuals().text_color();
    let g2 = ui.fonts(|f| f.layout_job(job));
    ui.painter().galley(rect.min, g2.clone(), color);
    overlay(ui, &g2, rect.min);
    resp
}

/// Vuelve transparentes los emojis de un LayoutJob (sin cambiar la medida del texto).
pub fn hide(job: &mut egui::text::LayoutJob) {
    if !job.text.chars().any(is_emoji) {
        return;
    }
    let mut sections = Vec::new();
    for s in &job.sections {
        let text = &job.text[s.byte_range.clone()];
        let mut start = s.byte_range.start;
        for (i, c) in text.char_indices() {
            if is_emoji(c) || is_modifier(c) {
                let abs = s.byte_range.start + i;
                if start < abs {
                    sections.push(egui::text::LayoutSection {
                        byte_range: start..abs,
                        ..s.clone()
                    });
                }
                let mut f = s.format.clone();
                f.color = Color32::TRANSPARENT;
                sections.push(egui::text::LayoutSection {
                    leading_space: 0.0,
                    byte_range: abs..abs + c.len_utf8(),
                    format: f,
                });
                start = abs + c.len_utf8();
            }
        }
        if start < s.byte_range.end {
            sections.push(egui::text::LayoutSection {
                byte_range: start..s.byte_range.end,
                ..s.clone()
            });
        }
    }
    job.sections = sections;
}
