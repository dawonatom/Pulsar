//! Esquemas del tablero: plantillas, importar texto Mermaid/DOT, exportar SVG, insertar
//! imágenes y el menú «Organizar» (alinear, distribuir, agrupar, bloquear, auto-organizar).

use super::*;
use pulsar_core::board_tools::{Align, Axis, Layout};

/// Panel sobre la barra: plantillas de esquema, texto a esquema y exportación.
pub(super) fn diagram_panel(
    ui: &mut Ui,
    board: &mut Board,
    st: &mut Full,
    canvas: Rect,
    top: f32,
    v: &View,
    out: &mut BlockOut,
) {
    let p = pal();
    let center = v.w(canvas.center());
    let a = egui::Area::new(egui::Id::new("board-diagram"))
        .order(egui::Order::Foreground)
        .pivot(Align2::CENTER_BOTTOM)
        .fixed_pos(pos2(canvas.center().x, top))
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(p.sidebar)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(12)
                .inner_margin(10)
                .show(ui, |ui| {
                    ui.set_width(420.0);
                    ui.label(
                        RichText::new(tr("board.templates"))
                            .size(11.5)
                            .color(p.muted),
                    );
                    ui.horizontal_wrapped(|ui| {
                        for (k, key) in [
                            "board.tpl_flow",
                            "board.tpl_org",
                            "board.tpl_arch",
                            "board.tpl_timeline",
                        ]
                        .into_iter()
                        .enumerate()
                        {
                            if ui.button(tr(key)).clicked() {
                                st.snapshot(board);
                                let t = Board::diagram_template(k);
                                insert(board, st, t, center);
                                st.tool = Tool::Select;
                                st.panel = Panel::None;
                                out.changed = true;
                            }
                        }
                    });
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(tr("board.from_text"))
                            .size(11.5)
                            .color(p.muted),
                    );
                    ui.add(
                        egui::TextEdit::multiline(&mut st.diagram_text)
                            .font(egui::TextStyle::Monospace)
                            .hint_text("flowchart LR\nA[Inicio] --> B{¿Ok?}\nB -->|Sí| C[Fin]")
                            .desired_rows(5)
                            .desired_width(f32::INFINITY),
                    );
                    ui.horizontal(|ui| {
                        let ok = !st.diagram_text.trim().is_empty();
                        if ui
                            .add_enabled(ok, egui::Button::new(tr("board.create_diagram")))
                            .clicked()
                        {
                            st.snapshot(board);
                            let mut t = Board::default();
                            t.import_text(&st.diagram_text, [0.0, 0.0]);
                            insert(board, st, t, center);
                            st.panel = Panel::None;
                            st.tool = Tool::Select;
                            out.changed = true;
                        }
                        if ui.button(tr("board.export_svg")).clicked() {
                            export_svg(board);
                        }
                    });
                });
        });
    ui.ctx().move_to_top(a.response.layer_id);
}

/// Copia los elementos de `t` al tablero, centrados en `center`, y los deja seleccionados.
fn insert(board: &mut Board, st: &mut Full, t: Board, center: [f32; 2]) {
    let Some(b) = t.content_bounds() else { return };
    let (dx, dy) = (
        center[0] - (b[0] + b[2]) / 2.0,
        center[1] - (b[1] + b[3]) / 2.0,
    );
    let ids: Vec<Id> = t.elements.iter().map(|e| e.id).collect();
    board.elements.extend(t.elements);
    for e in &mut board.elements {
        if ids.contains(&e.id) {
            e.x += dx;
            e.y += dy;
            if let Elem::Connector { from, to, .. } = &mut e.kind {
                for end in [from, to] {
                    if end.elem.is_none() {
                        end.x += dx;
                        end.y += dy;
                    }
                }
            }
        }
    }
    st.sel = ids;
}

fn export_svg(board: &Board) {
    let dialog = rfd::FileDialog::new()
        .add_filter("SVG", &["svg"])
        .set_file_name("esquema.svg")
        .save_file();
    if let Some(path) = dialog {
        let _ = std::fs::write(path, board.to_svg());
    }
}

/// Elige una imagen, la copia a `assets/` y la coloca en el centro de la vista.
pub(super) fn add_image(board: &mut Board, st: &mut Full, center: [f32; 2], out: &mut BlockOut) {
    let Some(src) = rfd::FileDialog::new()
        .add_filter("Imágenes", &["png", "jpg", "jpeg", "webp", "gif"])
        .pick_file()
    else {
        return;
    };
    let dir = assets_dir();
    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("png")
        .to_lowercase();
    let name = format!("{}.{ext}", pulsar_core::model::new_id());
    if std::fs::create_dir_all(&dir).is_err() || std::fs::copy(&src, dir.join(&name)).is_err() {
        return;
    }
    let (w, h) = image::image_dimensions(&src).unwrap_or((320, 200));
    let k = (360.0 / w.max(1) as f32).min(1.0);
    let (w, h) = (w as f32 * k, h as f32 * k);
    st.snapshot(board);
    let e = Element::new(
        center[0] - w / 2.0,
        center[1] - h / 2.0,
        w,
        h,
        Elem::Image { path: name },
    );
    st.sel = vec![e.id];
    board.elements.push(e);
    out.changed = true;
}

/// Menú «Organizar» de la barra contextual (se muestra con la selección actual).
pub(super) fn arrange_menu(ui: &mut Ui, board: &mut Board, st: &mut Full, out: &mut BlockOut) {
    let many = st.sel.len() >= 2;
    let sel = st.sel.clone();
    let mut run = |board: &mut Board, st: &mut Full, f: &dyn Fn(&mut Board, &[Id])| {
        st.snapshot(board);
        f(board, &sel);
        out.changed = true;
    };
    if !many {
        ui.label(
            RichText::new(tr("board.select_several"))
                .size(11.5)
                .color(pal().muted),
        );
    }
    ui.add_enabled_ui(many, |ui| {
        ui.label(
            RichText::new(tr("board.align"))
                .size(11.5)
                .color(pal().muted),
        );
        ui.horizontal(|ui| {
            for (how, key) in [
                (Align::Left, "board.align_left"),
                (Align::CenterH, "board.align_center_h"),
                (Align::Right, "board.align_right"),
                (Align::Top, "board.align_top"),
                (Align::CenterV, "board.align_center_v"),
                (Align::Bottom, "board.align_bottom"),
            ] {
                if ui.small_button(tr(key)).clicked() {
                    run(board, st, &|b, ids| b.align(ids, how));
                }
            }
        });
        ui.horizontal(|ui| {
            if ui.small_button(tr("board.distribute_h")).clicked() {
                run(board, st, &|b, ids| b.distribute(ids, Axis::Horizontal));
            }
            if ui.small_button(tr("board.distribute_v")).clicked() {
                run(board, st, &|b, ids| b.distribute(ids, Axis::Vertical));
            }
        });
        ui.separator();
        ui.horizontal(|ui| {
            if ui.small_button(tr("board.group")).clicked() {
                run(board, st, &|b, ids| {
                    b.group(ids);
                });
            }
            if ui.small_button(tr("board.ungroup")).clicked() {
                run(board, st, &|b, ids| b.ungroup(ids));
            }
        });
    });
    ui.separator();
    ui.label(
        RichText::new(tr("board.auto_layout"))
            .size(11.5)
            .color(pal().muted),
    );
    ui.horizontal(|ui| {
        for (how, key) in [
            (Layout::Tree, "board.layout_tree"),
            (Layout::Flow, "board.layout_flow"),
            (Layout::Grid, "board.layout_grid"),
        ] {
            if ui.small_button(tr(key)).clicked() {
                // Con una sola cosa seleccionada se organiza todo el tablero.
                let ids = if many { sel.clone() } else { Vec::new() };
                st.snapshot(board);
                board.auto_layout(&ids, how);
                out.changed = true;
            }
        }
    });
    ui.separator();
    let locked = st
        .sel
        .iter()
        .filter_map(|i| board.get(*i))
        .all(|e| e.locked);
    if ui
        .button(if locked {
            tr("board.unlock")
        } else {
            tr("board.lock")
        })
        .clicked()
    {
        st.snapshot(board);
        board.toggle_lock(&sel);
        out.changed = true;
    }
}

/// Opciones de estilo de formas y conectores en el menú: punteado, punta inicial, etiqueta,
/// negrita y tamaño del texto.
pub(super) fn style_menu(ui: &mut Ui, board: &mut Board, st: &mut Full, out: &mut BlockOut) {
    let Some(first) = st.sel.first().and_then(|i| board.get(*i)).cloned() else {
        return;
    };
    let sel = st.sel.clone();
    match first.kind {
        Elem::Connector { .. } => {
            let mut dashed = first.dashed;
            let mut tail = first.tail;
            let mut label = first.label.clone();
            let mut changed = ui.checkbox(&mut dashed, tr("board.dashed")).changed();
            changed |= ui.checkbox(&mut tail, tr("board.arrow_start")).changed();
            ui.label(
                RichText::new(tr("board.label"))
                    .size(11.5)
                    .color(pal().muted),
            );
            changed |= ui
                .add(egui::TextEdit::singleline(&mut label).desired_width(160.0))
                .changed();
            if changed {
                st.snapshot(board);
                for id in &sel {
                    if let Some(e) = board.get_mut(*id) {
                        e.dashed = dashed;
                        e.tail = tail;
                        e.label = label.clone();
                    }
                }
                out.changed = true;
            }
        }
        Elem::Shape { .. } => {
            let mut bold = first.bold;
            let mut size = if first.font > 0.0 { first.font } else { 18.0 };
            let mut changed = ui.checkbox(&mut bold, tr("board.bold")).changed();
            ui.label(
                RichText::new(tr("board.text_size"))
                    .size(11.5)
                    .color(pal().muted),
            );
            changed |= ui
                .add(egui::Slider::new(&mut size, 10.0..=48.0).integer())
                .changed();
            if changed {
                st.snapshot(board);
                for id in &sel {
                    if let Some(e) = board.get_mut(*id)
                        && matches!(e.kind, Elem::Shape { .. })
                    {
                        e.bold = bold;
                        e.font = size;
                    }
                }
                out.changed = true;
            }
        }
        _ => {}
    }
}
