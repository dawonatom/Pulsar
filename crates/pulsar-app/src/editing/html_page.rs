//! Página HTML: toda la página (sin portada, icono ni título propios) es el código, con dos
//! modos que se eligen en el menú «…»: **Editor** (el código) y **Vista** (el resultado dentro
//! de la misma página, en un WebView encerrado: sin red ni archivos; ver `pulsar_core::html`).
//! Una página HTML no vuelve a ser página normal: se elige al crearla o convirtiendo una
//! página vacía.

use super::page::PageAction;
use crate::i18n::tr;
use crate::theme::{self, pal};
use eframe::egui::{self, Align2, FontId, RichText, Sense, Stroke, Ui, Vec2};
use pulsar_core::{Id, Note};

fn mode_id(note: Id) -> egui::Id {
    egui::Id::new(("html-view-mode", note))
}

fn viewing(ctx: &egui::Context, note: Id) -> bool {
    ctx.data(|d| d.get_temp::<bool>(mode_id(note)))
        .unwrap_or(false)
}

/// Botones Editor / Vista del menú de la página (sustituyen al selector de fuente).
pub fn mode_selector(ui: &mut Ui, note: Id) {
    let p = pal();
    let view = viewing(ui.ctx(), note);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for (is_view, label, glyph) in [
            (false, tr("html.editor"), "</>"),
            (true, tr("html.view"), "▶"),
        ] {
            let active = view == is_view;
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(113.0, 56.0), Sense::click());
            if active {
                ui.painter().rect(
                    rect,
                    6.0,
                    p.selected,
                    Stroke::new(1.0, p.text.gamma_multiply(0.2)),
                    egui::StrokeKind::Inside,
                );
            } else if resp.hovered() {
                ui.painter().rect_filled(rect, 6.0, p.hover);
            }
            let c = if active { p.text } else { p.muted };
            ui.painter().text(
                rect.center() - Vec2::new(0.0, 8.0),
                Align2::CENTER_CENTER,
                glyph,
                FontId::new(18.0, egui::FontFamily::Monospace),
                c,
            );
            ui.painter().text(
                rect.center() + Vec2::new(0.0, 16.0),
                Align2::CENTER_CENTER,
                label,
                FontId::new(10.5, theme::medium()),
                c,
            );
            if resp.clicked() {
                ui.ctx().data_mut(|d| d.insert_temp(mode_id(note), is_view));
            }
        }
    });
}

/// Contenido completo de una página HTML. Devuelve `true` si el código cambió.
pub fn show(ui: &mut Ui, note: &mut Note, out: &mut Vec<PageAction>) -> bool {
    let p = pal();
    let id = note.id;
    let mut changed = false;
    if viewing(ui.ctx(), id) {
        let Some(src) = note.html.as_deref() else {
            return false;
        };
        let (rect, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
        if crate::webview::inline::available() {
            ui.painter().rect_filled(rect, 0.0, egui::Color32::WHITE);
            crate::webview::inline::place_html(id, src, rect, ui.clip_rect());
        } else {
            // Sin WebView integrado (otros sistemas): ventana aparte, también encerrada.
            ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink(24.0)), |ui| {
                ui.label(RichText::new(tr("html.no_inline")).color(p.muted));
                if ui.button(tr("html.open")).clicked() {
                    out.push(PageAction::OpenHtml(id));
                }
            });
        }
        return false;
    }
    ui.add_space(12.0);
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
