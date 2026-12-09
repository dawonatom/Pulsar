//! Página HTML: toda la página (sin portada, icono ni título propios) es el código. Se abre en
//! una ventana aparte y encerrada (sin red ni archivos; ver `pulsar_core::html`). Una página
//! HTML no vuelve a ser página normal: se elige al crearla o convirtiendo una página vacía.

use super::page::PageAction;
use crate::i18n::tr;
use crate::theme::pal;
use eframe::egui::{self, RichText, Ui};
use pulsar_core::Note;

/// Contenido completo de una página HTML. Devuelve `true` si el código cambió.
pub fn show(ui: &mut Ui, note: &mut Note, out: &mut Vec<PageAction>) -> bool {
    let p = pal();
    let id = note.id;
    let mut changed = false;
    ui.add_space(14.0);
    ui.horizontal(|ui| {
        ui.add_space(24.0);
        if ui.button(tr("html.open")).clicked() {
            out.push(PageAction::OpenHtml(id));
        }
    });
    ui.horizontal(|ui| {
        ui.add_space(24.0);
        ui.add(
            egui::Label::new(
                RichText::new(tr("html.sandbox_note"))
                    .size(12.0)
                    .color(p.muted),
            )
            .wrap(),
        );
    });
    ui.add_space(8.0);
    let row_h = ui.text_style_height(&egui::TextStyle::Monospace).max(12.0);
    let rows = ((ui.available_height() - 24.0) / row_h).max(12.0) as usize;
    if let Some(src) = note.html.as_mut() {
        ui.horizontal_top(|ui| {
            ui.add_space(24.0);
            let w = ui.available_width() - 24.0;
            changed |= ui
                .add(
                    egui::TextEdit::multiline(src)
                        .code_editor()
                        .desired_rows(rows)
                        .desired_width(w)
                        .lock_focus(true),
                )
                .changed();
        });
        // El título de la página (barra lateral, búsqueda) sale del <title> del documento.
        if changed {
            note.title = pulsar_core::html::title_of(src).unwrap_or_default();
        }
    }
    changed
}
