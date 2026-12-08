//! Archivos arrastrados a la ventana: cada uno se copia al espacio de trabajo y queda
//! como una tarjeta pequeña (bloque «Embed» con archivo local). Los PDF se abren en un
//! visor propio (el visor de PDF de WebView2: miniaturas de páginas, zoom, resaltado…).
use crate::i18n::{tr, tr_args};
use crate::icons;
use crate::theme::pal;
use eframe::egui::{self, Align2, Color32, FontId, Order, Rect, RichText, Sense, Stroke, Ui, Vec2};
use pulsar_core::{Block, BlockKind, Workspace};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

static OPEN_PDF: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Una tarjeta de archivo pide abrir este PDF en el visor.
pub fn want_pdf(path: PathBuf) {
    *OPEN_PDF.lock().unwrap() = Some(path);
}

pub fn take_pdf() -> Option<PathBuf> {
    OPEN_PDF.lock().unwrap().take()
}

pub fn is_pdf(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
}

/// Aviso mientras se arrastran archivos sobre la ventana. `accepts`: hay una página abierta.
pub fn hover_overlay(ctx: &egui::Context, accepts: bool) {
    let n = ctx.input(|i| i.raw.hovered_files.len());
    if n == 0 {
        return;
    }
    let p = pal();
    let screen = ctx.screen_rect();
    let card = Rect::from_center_size(screen.center(), Vec2::new(340.0, 120.0));
    egui::Area::new(egui::Id::new("file-drop"))
        .order(Order::Foreground)
        .fixed_pos(screen.min)
        .interactable(false)
        .show(ctx, |ui| {
            let painter = ui.painter();
            painter.rect_filled(screen, 0.0, Color32::from_black_alpha(90));
            painter.rect(
                card,
                14.0,
                p.card,
                Stroke::new(1.5, if accepts { p.primary } else { p.border }),
                egui::StrokeKind::Inside,
            );
            let (icon, title) = if accepts {
                (
                    icons::upload(),
                    tr_args("files.drop_here", &[("n0", n.to_string())]),
                )
            } else {
                (icons::lock(), tr("files.drop_needs_page").to_string())
            };
            let color = if accepts { p.primary } else { p.muted };
            let at =
                Rect::from_center_size(card.center() - Vec2::new(0.0, 22.0), Vec2::splat(26.0));
            icons::paint(ui, icon, at, color);
            ui.painter().text(
                card.center() + Vec2::new(0.0, 22.0),
                Align2::CENTER_CENTER,
                title,
                FontId::proportional(15.0),
                p.text,
            );
        });
}

/// Copia los archivos soltados y devuelve un bloque por cada uno.
pub fn blocks_for(ws: &Workspace, paths: &[PathBuf]) -> Vec<Block> {
    let mut out = Vec::new();
    for path in paths {
        if !path.is_file() {
            continue;
        }
        match ws.import_file(path) {
            Ok(rel) => {
                let mut b = Block::new(BlockKind::Embed);
                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_lowercase();
                if ["png", "jpg", "jpeg", "webp", "gif"].contains(&ext.as_str()) {
                    b.kind = BlockKind::Image;
                }
                b.src = rel;
                out.push(b);
            }
            Err(e) => log::error!("No se pudo copiar {}: {e}", path.display()),
        }
    }
    out
}

/// Visor de PDF a pantalla completa: barra superior (centrada en vertical) y el visor nativo.
/// Devuelve `true` al cerrarlo. `from` es la página desde la que se abrió.
pub fn viewer(ui: &mut Ui, path: &Path, from: Option<&str>) -> bool {
    let p = pal();
    let mut close = false;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let w = ui.available_width();
    let (bar, _) = ui.allocate_exact_size(Vec2::new(w, 44.0), Sense::hover());
    ui.painter().line_segment(
        [bar.left_bottom(), bar.right_bottom()],
        Stroke::new(1.0, p.border),
    );
    let mut bui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(bar.shrink2(Vec2::new(14.0, 0.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    bui.spacing_mut().item_spacing.x = 10.0;
    if icons::button(&mut bui, icons::arrow_left(), 16.0, p.muted)
        .on_hover_text(tr("files.close_viewer"))
        .clicked()
    {
        close = true;
    }
    bui.add(icons::img(icons::file_text(), 16.0, p.muted));
    bui.label(RichText::new(name).size(15.0).strong());
    if let Some(from) = from {
        bui.label(RichText::new(format!("· {from}")).size(13.0).color(p.faint));
    }
    bui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if icons::button(ui, icons::x(), 16.0, p.muted)
            .on_hover_text(tr("files.close_viewer"))
            .clicked()
        {
            close = true;
        }
        if icons::button(ui, icons::external(), 16.0, p.muted)
            .on_hover_text(tr("files.open_system"))
            .clicked()
        {
            let _ = std::process::Command::new("explorer").arg(path).spawn();
        }
    });
    crate::pdf_view::viewer(ui, path);
    close
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_pdf() {
        assert!(is_pdf(Path::new("X.PDF")));
        assert!(!is_pdf(Path::new("x.txt")));
    }
}
