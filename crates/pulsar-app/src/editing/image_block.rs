//! Bloque de imagen: se ajusta al ancho de la columna (o a la fracción elegida), se
//! escala arrastrando el asa del borde derecho y se recorta con la herramienta «Recortar».
//! El original nunca se toca: el recorte es solo un sub-rectángulo (`Block::crop`).

use crate::i18n::tr;
use crate::icons;
use crate::theme::pal;
use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontId, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2,
};
use pulsar_core::Block;
use std::path::Path;

/// Menor ancho (fracción de la columna) al escalar.
const MIN_W: f32 = 0.1;
/// Lo mínimo que se deja visible al recortar (fracción de cada lado).
const MIN_KEEP: f32 = 0.08;

/// Rectángulo (uv) de la parte visible según el recorte [izq, arriba, der, abajo].
pub fn visible_uv(c: [f32; 4]) -> Rect {
    Rect::from_min_max(Pos2::new(c[0], c[1]), Pos2::new(1.0 - c[2], 1.0 - c[3]))
}

/// Mueve un borde del recorte sin dejar menos de `MIN_KEEP` visible.
/// `edge`: 0 izq, 1 arriba, 2 der, 3 abajo; `frac`: posición del puntero en 0..1.
pub fn drag_edge(c: &mut [f32; 4], edge: usize, frac: f32) {
    let f = frac.clamp(0.0, 1.0);
    match edge {
        0 => c[0] = f.min(1.0 - c[2] - MIN_KEEP).max(0.0),
        1 => c[1] = f.min(1.0 - c[3] - MIN_KEEP).max(0.0),
        2 => c[2] = (1.0 - f).min(1.0 - c[0] - MIN_KEEP).max(0.0),
        _ => c[3] = (1.0 - f).min(1.0 - c[1] - MIN_KEEP).max(0.0),
    }
}

fn uri_of(b: &Block, assets: &Path) -> String {
    if b.src.contains("://") {
        b.src.clone()
    } else {
        format!("file://{}", assets.join(&b.src).display())
    }
}

/// Dibuja la imagen. Devuelve true si cambió el tamaño o el recorte.
pub fn show(ui: &mut Ui, b: &mut Block, assets: &Path, locked: bool) -> bool {
    let p = pal();
    let ctx = ui.ctx().clone();
    let uri = uri_of(b, assets);
    let avail = ui.available_width();
    let w = (avail * b.width.clamp(MIN_W, 1.0)).max(40.0);
    let crop_id = egui::Id::new(("img-crop", b.id));

    // Tamaño original de la imagen (cuando ya cargó).
    let loaded = egui::Image::new(uri.clone()).load_for_size(&ctx, Vec2::splat(4096.0));
    let orig = loaded.as_ref().ok().and_then(|t| t.size());
    let Some(orig) = orig else {
        // Cargando (o con error): hueco con el aviso.
        // Si ya se midió antes, se conserva ese alto: así la página no cambia de tamaño (y no
        // salta el desplazamiento) cuando la imagen sale de pantalla y se recarga.
        let last: Option<f32> = ui.data(|d| d.get_temp(egui::Id::new(("img-h", b.id, w as i32))));
        let (rect, _) = ui.allocate_exact_size(
            Vec2::new(w, last.unwrap_or((w * 0.5).min(240.0))),
            Sense::hover(),
        );
        ui.painter().rect_filled(rect, 6.0, p.code_bg);
        let msg = match &loaded {
            Err(e) => crate::i18n::tr_args(
                "image_block.could_not_load_the_image",
                &[("e", e.to_string())],
            ),
            _ => tr("image_block.loading_image").to_string(),
        };
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            msg,
            FontId::proportional(12.5),
            p.muted,
        );
        if loaded.is_ok() {
            ctx.request_repaint();
        }
        return false;
    };

    let mut changed = false;
    let cropping: Option<[f32; 4]> = ui.data(|d| d.get_temp(crop_id));
    if let Some(c) = cropping {
        let (done, new) = crop_editor(ui, b, &uri, orig, w, c);
        match done {
            Some(true) => {
                b.crop = new;
                changed = true;
                ui.data_mut(|d| d.remove::<[f32; 4]>(crop_id));
            }
            Some(false) => ui.data_mut(|d| d.remove::<[f32; 4]>(crop_id)),
            None => ui.data_mut(|d| d.insert_temp(crop_id, new)),
        }
        return changed;
    }

    // Imagen (con su recorte): alto según la proporción de lo que se ve.
    let uv = visible_uv(b.crop);
    let aspect = (orig.x * uv.width()) / (orig.y * uv.height()).max(1.0);
    let h = (w / aspect.max(0.05)).min(4000.0);
    ui.data_mut(|d| d.insert_temp(egui::Id::new(("img-h", b.id, w as i32)), h));
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    egui::Image::new(uri.clone())
        .uv(uv)
        .corner_radius(4)
        .paint_at(ui, rect);

    if locked {
        return false;
    }

    // Asa del borde derecho: arrastrar escala; doble clic vuelve al ancho completo.
    let handle_id = egui::Id::new(("img-resize", b.id));
    let hr = Rect::from_center_size(
        Pos2::new(rect.right() - 9.0, rect.center().y),
        Vec2::new(18.0, 56.0),
    );
    let hresp = ui
        .interact(hr, handle_id, Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::ResizeHorizontal);
    // Los botones de la barra tapan la imagen: al pasar sobre ellos `resp.hovered()` es falso y
    // desaparecerían antes de recibir el clic. Por eso se mira el puntero contra el rectángulo.
    let active =
        resp.hovered() || hresp.hovered() || hresp.dragged() || ui.rect_contains_pointer(rect);
    if hresp.dragged()
        && let Some(pp) = ctx.pointer_interact_pos()
    {
        let nw = ((pp.x - rect.left() + 4.0) / avail).clamp(MIN_W, 1.0);
        if (nw - b.width).abs() > 0.001 {
            b.width = nw;
            changed = true;
        }
    }
    if hresp.double_clicked() && b.width != 1.0 {
        b.width = 1.0;
        changed = true;
    }
    if active {
        let pill = Rect::from_center_size(
            Pos2::new(rect.right() - 9.0, rect.center().y),
            Vec2::new(6.0, 40.0),
        );
        ui.painter().rect(
            pill,
            3.0,
            Color32::from_black_alpha(190),
            Stroke::new(1.0, Color32::from_white_alpha(170)),
            egui::StrokeKind::Inside,
        );

        // Barra de herramientas arriba a la derecha.
        let mut x = rect.right() - 8.0;
        let top = rect.top() + 8.0;
        let mut tool = |ui: &mut Ui, icon: egui::ImageSource<'static>, tip: &str, id: &str| {
            let r = Rect::from_min_size(Pos2::new(x - 28.0, top), Vec2::splat(28.0));
            x -= 32.0;
            let rs = ui
                .interact(r, egui::Id::new((id, b.id)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(tip);
            ui.painter().rect_filled(
                r,
                6.0,
                if rs.hovered() {
                    Color32::from_black_alpha(230)
                } else {
                    Color32::from_black_alpha(170)
                },
            );
            icons::paint(
                ui,
                icon,
                Rect::from_center_size(r.center(), Vec2::splat(15.0)),
                Color32::WHITE,
            );
            rs.clicked()
        };
        if tool(ui, icons::crop(), tr("image_block.crop"), "img-tool-crop") {
            ui.data_mut(|d| d.insert_temp(crop_id, b.crop));
        }
        let modified = b.crop != [0.0; 4] || b.width != 1.0;
        if modified
            && tool(
                ui,
                icons::reset(),
                tr("image_block.original_size_and_crop"),
                "img-tool-reset",
            )
        {
            b.crop = [0.0; 4];
            b.width = 1.0;
            changed = true;
        }
    }
    changed
}

/// Modo recorte: la imagen entera con lo que se descarta oscurecido, asas en los bordes y
/// esquinas, y «Listo» / «Cancelar». Devuelve (Some(true) = aplicar, Some(false) =
/// cancelar, None = seguir) y el recorte actual.
fn crop_editor(
    ui: &mut Ui,
    b: &Block,
    uri: &str,
    orig: Vec2,
    w: f32,
    mut c: [f32; 4],
) -> (Option<bool>, [f32; 4]) {
    let h = (w * orig.y / orig.x.max(1.0)).min(4000.0);
    let (full, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    egui::Image::new(uri.to_string())
        .corner_radius(4)
        .paint_at(ui, full);

    let at = |c: [f32; 4]| {
        Rect::from_min_max(
            Pos2::new(full.left() + c[0] * w, full.top() + c[1] * h),
            Pos2::new(full.right() - c[2] * w, full.bottom() - c[3] * h),
        )
    };
    let keep = at(c);
    let dim = Color32::from_black_alpha(150);
    let painter = ui.painter();
    painter.rect_filled(
        Rect::from_min_max(full.min, Pos2::new(full.right(), keep.top())),
        0.0,
        dim,
    );
    painter.rect_filled(
        Rect::from_min_max(Pos2::new(full.left(), keep.bottom()), full.max),
        0.0,
        dim,
    );
    painter.rect_filled(
        Rect::from_min_max(
            Pos2::new(full.left(), keep.top()),
            Pos2::new(keep.left(), keep.bottom()),
        ),
        0.0,
        dim,
    );
    painter.rect_filled(
        Rect::from_min_max(
            Pos2::new(keep.right(), keep.top()),
            Pos2::new(full.right(), keep.bottom()),
        ),
        0.0,
        dim,
    );
    painter.rect_stroke(
        keep,
        0.0,
        Stroke::new(1.5, Color32::WHITE),
        egui::StrokeKind::Outside,
    );
    // Cuadrícula de tercios, como en un editor de fotos.
    for k in 1..3 {
        let t = k as f32 / 3.0;
        let line = Stroke::new(1.0, Color32::from_white_alpha(70));
        painter.vline(keep.left() + keep.width() * t, keep.y_range(), line);
        painter.hline(keep.x_range(), keep.top() + keep.height() * t, line);
    }

    // Asas: (borde horizontal, borde vertical) que mueve cada una; -1 = ninguno.
    // Esquinas y lados: izq=0 arriba=1 der=2 abajo=3.
    let (l, r, t, bt) = (keep.left(), keep.right(), keep.top(), keep.bottom());
    let (cx, cy) = (keep.center().x, keep.center().y);
    let handles: [(Pos2, [i8; 2], CursorIcon); 8] = [
        (Pos2::new(l, t), [0, 1], CursorIcon::ResizeNwSe),
        (Pos2::new(cx, t), [-1, 1], CursorIcon::ResizeVertical),
        (Pos2::new(r, t), [2, 1], CursorIcon::ResizeNeSw),
        (Pos2::new(r, cy), [2, -1], CursorIcon::ResizeHorizontal),
        (Pos2::new(r, bt), [2, 3], CursorIcon::ResizeNwSe),
        (Pos2::new(cx, bt), [-1, 3], CursorIcon::ResizeVertical),
        (Pos2::new(l, bt), [0, 3], CursorIcon::ResizeNeSw),
        (Pos2::new(l, cy), [0, -1], CursorIcon::ResizeHorizontal),
    ];
    let ctx = ui.ctx().clone();
    for (k, (pos, edges, cursor)) in handles.iter().enumerate() {
        let hr = Rect::from_center_size(*pos, Vec2::splat(22.0));
        let rs = ui
            .interact(hr, egui::Id::new(("img-crop-h", b.id, k)), Sense::drag())
            .on_hover_cursor(*cursor);
        if rs.dragged()
            && let Some(pp) = ctx.pointer_interact_pos()
        {
            let fx = (pp.x - full.left()) / w;
            let fy = (pp.y - full.top()) / h;
            for e in edges.iter().filter(|e| **e >= 0) {
                let e = *e as usize;
                drag_edge(&mut c, e, if e.is_multiple_of(2) { fx } else { fy });
            }
        }
        ui.painter().rect(
            Rect::from_center_size(*pos, Vec2::splat(10.0)),
            2.0,
            Color32::WHITE,
            Stroke::new(1.0, Color32::from_black_alpha(160)),
            egui::StrokeKind::Outside,
        );
    }

    // Botones debajo de la imagen.
    let mut result = None;
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        let ok = ui.add(
            egui::Button::new(RichText::new(tr("image_block.done")).color(Color32::WHITE))
                .fill(Color32::from_rgb(0x23, 0x83, 0xE2)),
        );
        if ok.clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            result = Some(true);
        }
        if ui.button(tr("image_block.cancel")).clicked()
            || ui.input(|i| i.key_pressed(egui::Key::Escape))
        {
            result = Some(false);
        }
        if ui.button(tr("image_block.reset")).clicked() {
            c = [0.0; 4];
        }
        let kept = visible_uv(c);
        ui.label(
            RichText::new(format!(
                "{} × {} px",
                (orig.x * kept.width()).round(),
                (orig.y * kept.height()).round()
            ))
            .size(12.0)
            .color(pal().faint),
        );
    });
    (result, c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crop_edges_keep_something() {
        let mut c = [0.0; 4];
        drag_edge(&mut c, 0, 0.3);
        drag_edge(&mut c, 2, 0.8); // der: se quita 0.2
        assert_eq!(c[0], 0.3);
        assert!((c[2] - 0.2).abs() < 1e-6);
        // No se puede cruzar el otro borde: queda MIN_KEEP visible.
        drag_edge(&mut c, 0, 0.99);
        assert!((1.0 - c[0] - c[2] - MIN_KEEP).abs() < 1e-6);
        // Fuera de la imagen: se recorta a 0..1.
        let mut d = [0.0; 4];
        drag_edge(&mut d, 1, -2.0);
        drag_edge(&mut d, 3, 5.0);
        assert_eq!(d[1], 0.0);
        assert_eq!(d[3], 0.0);
        let uv = visible_uv([0.1, 0.2, 0.3, 0.0]);
        assert!((uv.width() - 0.6).abs() < 1e-6 && (uv.height() - 0.8).abs() < 1e-6);
    }
}
