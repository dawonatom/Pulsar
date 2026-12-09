//! Miniatura de una página para las vistas previas de `.pws` (PNG, dibujada con píxeles:
//! portada y barras que imitan los títulos y párrafos).

use crate::ui::theme::GRADIENTS;
use image::{ImageEncoder, Rgba, RgbaImage};
use pulsar_core::model::{BlockKind, Cover, Note};

const W: u32 = 320;
const H: u32 = 200;

fn fill(img: &mut RgbaImage, x: u32, y: u32, w: u32, h: u32, c: [u8; 4]) {
    for yy in y..(y + h).min(H) {
        for xx in x..(x + w).min(W) {
            img.put_pixel(xx, yy, Rgba(c));
        }
    }
}

fn lerp(a: u32, b: u32, t: f32) -> [u8; 4] {
    let ch = |s: u32| [(s >> 16) as f32, ((s >> 8) & 255) as f32, (s & 255) as f32];
    let (a, b) = (ch(a), ch(b));
    let m = |i: usize| (a[i] + (b[i] - a[i]) * t) as u8;
    [m(0), m(1), m(2), 255]
}

pub fn page_png(note: &Note) -> Option<Vec<u8>> {
    let mut img = RgbaImage::from_pixel(W, H, Rgba([255, 255, 255, 255]));
    let mut y = 14;
    if let Some(cover) = &note.cover {
        let stops = match cover {
            Cover::Gradient(k) => GRADIENTS[*k as usize % GRADIENTS.len()],
            Cover::Image(_) => &[0xC3CFE2, 0xC3CFE2],
        };
        for x in 0..W {
            let f = x as f32 / (W - 1) as f32 * (stops.len() - 1) as f32;
            let k = (f.floor() as usize).min(stops.len() - 2);
            let c = lerp(stops[k], stops[k + 1], f - k as f32);
            fill(&mut img, x, 0, 1, 56, c);
        }
        y = 70;
    }
    // Título.
    fill(&mut img, 20, y, 150, 14, [40, 40, 40, 255]);
    y += 32;
    for b in &note.blocks {
        if y + 8 > H {
            break;
        }
        let len = (b.text.chars().count() as u32 * 4).clamp(24, 280);
        let (h, w, c) = match b.kind {
            BlockKind::H1 | BlockKind::H2 | BlockKind::H3 => (9, len.min(190), [70, 70, 70, 255]),
            BlockKind::Divider => (1, 280, [210, 210, 210, 255]),
            BlockKind::Image | BlockKind::Board | BlockKind::Database | BlockKind::Embed => {
                (30, 280, [232, 232, 236, 255])
            }
            _ if b.text.trim().is_empty() => continue,
            _ => (5, len, [190, 190, 196, 255]),
        };
        let x = 20 + b.depth as u32 * 10;
        fill(&mut img, x, y, w.min(W - x - 20), h, c);
        y += h + 9;
    }
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(img.as_raw(), W, H, image::ExtendedColorType::Rgba8)
        .ok()?;
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_a_decodable_png() {
        let mut n = Note::new(None);
        n.cover = Some(Cover::Gradient(2));
        let png = page_png(&n).unwrap();
        let img = image::load_from_memory(&png).unwrap();
        assert_eq!((img.width(), img.height()), (W, H));
    }
}
