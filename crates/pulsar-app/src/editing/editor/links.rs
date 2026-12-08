use super::*;

/// Pinta el icono real de la página o base de datos enlazada en el hueco (un espacio ancho)
/// que deja el comienzo del texto del enlace.
pub(super) fn link_icons(ui: &Ui, b: &Block, out: &egui::text_edit::TextEditOutput, env: &Env) {
    if !b.text.contains("](pulsar:") {
        return;
    }
    for l in markdown::link_spans(&b.text) {
        let Some(target) = l.url.strip_prefix("pulsar:") else {
            continue;
        };
        if !b.text[l.label.clone()].starts_with(LINK_GAP) {
            continue;
        }
        let Some((kind, id)) = target.split_once('/') else {
            continue;
        };
        let Ok(id) = id.parse::<Id>() else { continue };
        let icon = match kind {
            "note" => env
                .titles
                .get(&id)
                .map(|t| t.0.clone())
                .filter(|i| !i.is_empty())
                .unwrap_or_else(|| "📄".into()),
            _ => env
                .databases
                .get(&id)
                .map(|d| d.icon.clone())
                .filter(|i| !i.is_empty())
                .unwrap_or_else(|| "🗄️".into()),
        };
        let idx = b.text[..l.label.start].chars().count();
        let cur = out.galley.from_ccursor(egui::text::CCursor::new(idx));
        let r = out
            .galley
            .pos_from_cursor(&cur)
            .translate(out.galley_pos.to_vec2());
        let size = (r.height() * 0.76).min(20.0);
        let rect = Rect::from_min_size(
            egui::pos2(r.left() + 1.0, r.center().y - size / 2.0 + 1.0),
            Vec2::splat(size),
        );
        crate::emoji::paint_icon(ui, rect, &icon, size);
    }
}

/// Tarjeta flotante con portada, ruta, título y el comienzo del contenido de una página.
pub(super) fn preview_card(ui: &Ui, at: egui::Pos2, pv: &Preview, assets: &Path) {
    let p = pal();
    let ctx = ui.ctx();
    // Pequeño retardo para que no salte al cruzar el cursor por encima.
    let id = egui::Id::new("link-preview");
    let now = ctx.input(|i| i.time);
    let key = (pv.title.clone(), at.x as i32 / 40, at.y as i32 / 40);
    let since: f64 = ctx.data_mut(|d| {
        let prev: Option<((String, i32, i32), f64)> = d.get_temp(id);
        match prev {
            Some((k, t)) if k == key => t,
            _ => {
                d.insert_temp(id, (key, now));
                now
            }
        }
    });
    ctx.data_mut(|d| {
        d.insert_temp(
            id,
            (
                (pv.title.clone(), at.x as i32 / 40, at.y as i32 / 40),
                since,
            ),
        )
    });
    if now - since < 0.35 {
        ctx.request_repaint_after(std::time::Duration::from_millis(60));
        return;
    }
    let w = 300.0;
    let screen = ctx.screen_rect();
    let h_est = 150.0;
    let x = (at.x + 14.0)
        .min(screen.right() - w - 8.0)
        .max(screen.left() + 8.0);
    // Si no cabe debajo, la tarjeta se ancla por su borde inferior (sin hueco con el cursor).
    let above = at.y + 22.0 + h_est > screen.bottom();
    let (pos, pivot) = if above {
        (egui::pos2(x, at.y - 8.0), egui::Align2::LEFT_BOTTOM)
    } else {
        (egui::pos2(x, at.y + 22.0), egui::Align2::LEFT_TOP)
    };
    egui::Area::new(egui::Id::new("link-preview-area"))
        .order(egui::Order::Tooltip)
        .pivot(pivot)
        .fixed_pos(pos)
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(p.card)
                .stroke(egui::Stroke::new(1.0, p.border))
                .corner_radius(10)
                .shadow(egui::epaint::Shadow {
                    offset: [0, 4],
                    blur: 16,
                    spread: 0,
                    color: Color32::from_black_alpha(90),
                })
                .show(ui, |ui| {
                    ui.set_width(w);
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                    if let Some(c) = &pv.cover {
                        let (r, _) = ui.allocate_exact_size(Vec2::new(w, 56.0), Sense::hover());
                        crate::database::paint_cover(
                            ui,
                            r,
                            c,
                            assets,
                            egui::CornerRadius {
                                nw: 10,
                                ne: 10,
                                sw: 0,
                                se: 0,
                            },
                        );
                    }
                    egui::Frame::new()
                        .inner_margin(egui::Margin::symmetric(14, 10))
                        .show(ui, |ui| {
                            ui.set_width(w - 28.0);
                            let (ir, _) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
                            crate::emoji::paint_icon(ui, ir, &pv.icon, 20.0);
                            if !pv.path.is_empty() {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&pv.path).size(11.5).color(p.faint),
                                    )
                                    .truncate(),
                                );
                            }
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&pv.title)
                                        .size(15.0)
                                        .family(crate::theme::medium())
                                        .color(p.text),
                                )
                                .truncate(),
                            );
                            if !pv.lines.is_empty() {
                                ui.add_space(4.0);
                                for l in &pv.lines {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(l).size(12.0).color(p.muted),
                                        )
                                        .truncate(),
                                    );
                                }
                            }
                        });
                });
        });
    ctx.request_repaint();
}

/// Espacio ancho con el que empieza el texto de un enlace interno: ahí se pinta su icono.
pub(super) const LINK_GAP: char = '\u{2003}';

pub(super) fn link_clicks(
    ui: &Ui,
    b: &Block,
    out: &egui::text_edit::TextEditOutput,
    had_focus: bool,
    env: &Env,
) {
    // Clic en un enlace interno: lleva a la página tras un instante, salvo que llegue un
    // segundo clic (doble clic = editar el enlace).
    let pend_id = egui::Id::new("link-pending");
    let pending: Option<(String, f64)> = ui.ctx().data(|d| d.get_temp(pend_id));
    if let Some((url, t)) = pending {
        let now = ui.input(|i| i.time);
        if now - t > 0.28 {
            ui.ctx().data_mut(|d| {
                d.remove::<(String, f64)>(pend_id);
                d.insert_temp(egui::Id::new("nav-link"), url);
            });
        } else {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(40));
        }
    }
    let Some(pp) = out.response.hover_pos() else {
        return;
    };
    let spans = markdown::link_spans(&b.text);
    if spans.is_empty() {
        return;
    }
    let rel = pp - out.galley_pos;
    if !out.galley.rect.expand(2.0).contains(rel.to_pos2()) {
        return;
    }
    let cur = out.galley.cursor_from_pos(rel);
    let mut k = cur.ccursor.index;
    if rel.x < out.galley.pos_from_cursor(&cur).left() {
        k = k.saturating_sub(1);
    }
    let byte = byte_idx(&b.text, k);
    let Some(l) = spans.iter().find(|l| l.label.contains(&byte)) else {
        return;
    };
    let ctrl = ui.input(|i| i.modifiers.command);
    if !had_focus || ctrl {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let internal = l.url.starts_with("pulsar:");
    let tip = if internal {
        String::new()
    } else if had_focus {
        crate::i18n::tr_args("editor.ctrl_click_to_open", &[("n0", l.url.to_string())])
    } else {
        l.url.clone()
    };
    if !internal {
        out.response.clone().on_hover_text_at_pointer(tip);
    } else if let Some(pv) = l
        .url
        .strip_prefix("pulsar:note/")
        .or_else(|| l.url.strip_prefix("pulsar:db/"))
        .and_then(|i| i.parse::<Id>().ok())
        .and_then(|i| env.previews.get(&i))
    {
        preview_card(ui, pp, pv, env.asset_dir);
    }
    let dragged = ui
        .input(|i| i.pointer.press_origin().zip(i.pointer.interact_pos()))
        .is_some_and(|(a, z)| a.distance(z) > 4.0);
    if internal && out.response.double_clicked() {
        ui.ctx().data_mut(|d| d.remove::<(String, f64)>(pend_id));
    } else if internal && out.response.clicked() && !dragged {
        let now = ui.input(|i| i.time);
        ui.ctx()
            .data_mut(|d| d.insert_temp(pend_id, (l.url.clone(), now)));
        if !had_focus {
            ui.ctx().memory_mut(|m| m.surrender_focus(out.response.id));
        }
    } else if out.response.clicked() && !dragged && (!had_focus || ctrl) {
        if internal {
            ui.ctx()
                .data_mut(|d| d.insert_temp(egui::Id::new("nav-link"), l.url.clone()));
        } else {
            ui.ctx().open_url(egui::OpenUrl::new_tab(&l.url));
        }
        if !had_focus {
            ui.ctx().memory_mut(|m| m.surrender_focus(out.response.id));
        }
    }
}

/// Reemplaza los caracteres `[start, end)` de `s`.
pub(super) fn replace_chars(s: &mut String, start: usize, end: usize, with: &str) {
    let (a, z) = (byte_idx(s, start), byte_idx(s, end));
    s.replace_range(a..z, with);
}
