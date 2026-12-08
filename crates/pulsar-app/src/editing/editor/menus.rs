use super::*;

/// Menú "Pegar como" (Enlace · Mención · Marcador) junto a una URL recién pegada.
pub(super) fn paste_menu(
    ctx: &egui::Context,
    note: &mut Note,
    st: &mut EditorState,
    origin: egui::Pos2,
) -> bool {
    let Some(pl) = st.paste_link.clone() else {
        return false;
    };
    let n = pl.url.chars().count();
    let Some(bi) = note.blocks.iter().position(|b| b.id == pl.block) else {
        st.paste_link = None;
        return false;
    };
    // Si el texto ya no está donde se pegó (se siguió escribiendo), el menú sobra.
    let still = note.blocks[bi]
        .text
        .chars()
        .skip(pl.start)
        .take(n)
        .eq(pl.url.chars())
        && note.blocks[bi].kind.is_text();
    if !still || ctx.input(|i| i.key_pressed(Key::Escape)) {
        st.paste_link = None;
        return false;
    }
    let p = pal();
    let playable = crate::embed::player(&pl.url).map(|p| p.service);
    let title = crate::embed::title(ctx, &pl.url);
    let mut pick: Option<u8> = None;
    let area = egui::Area::new(egui::Id::new("paste-as"))
        .order(egui::Order::Foreground)
        .fixed_pos(origin + pl.at)
        .constrain(true)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style())
                .fill(p.bg)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(10)
                .inner_margin(egui::Margin::same(6))
                .show(ui, |ui| {
                    ui.set_width(220.0);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.horizontal(|ui| {
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(tr("editor.paste_as"))
                                .size(11.5)
                                .color(p.muted),
                        );
                    });
                    ui.add_space(4.0);
                    let mention = match &title {
                        Some(t) => crate::i18n::tr_args("editor.mention", &[("t", t.to_string())]),
                        None => tr("editor.mention_loading_title").to_string(),
                    };
                    let items: [(u8, egui::ImageSource<'static>, String); 4] = [
                        (1, icons::at(), mention),
                        (2, icons::feed(), tr("editor.bookmark").to_string()),
                        (
                            3,
                            icons::layout_grid(),
                            match playable {
                                Some(s) => {
                                    crate::i18n::tr_args("editor.embed", &[("s", s.to_string())])
                                }
                                None => tr("editor.embed_2").to_string(),
                            },
                        ),
                        (0, icons::link(), "URL".to_string()),
                    ];
                    for (k, icon, label) in items {
                        let (rect, resp) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 32.0),
                            Sense::click(),
                        );
                        if resp.hovered() {
                            ui.painter().rect_filled(rect, 6.0, p.hover);
                        }
                        icons::paint(
                            ui,
                            icon,
                            Rect::from_center_size(
                                egui::pos2(rect.left() + 18.0, rect.center().y),
                                Vec2::splat(15.0),
                            ),
                            p.muted,
                        );
                        let g =
                            ui.painter()
                                .layout_no_wrap(label, FontId::proportional(13.5), p.text);
                        let clip = rect.shrink2(Vec2::new(8.0, 0.0));
                        ui.painter().with_clip_rect(clip).galley(
                            egui::pos2(rect.left() + 36.0, rect.center().y - g.size().y / 2.0),
                            g,
                            p.text,
                        );
                        if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                            pick = Some(k);
                        }
                    }
                });
        });
    let outside = ctx.input(|i| i.pointer.any_pressed())
        && ctx
            .pointer_interact_pos()
            .is_some_and(|pp| !area.response.rect.contains(pp));
    let Some(k) = pick else {
        if outside {
            st.paste_link = None;
        }
        return false;
    };
    st.paste_link = None;
    let b = &mut note.blocks[bi];
    match k {
        1 => {
            let label = title
                .or_else(|| crate::embed::host(&pl.url))
                .unwrap_or_else(|| pl.url.clone())
                .replace(['[', ']'], "");
            let md = format!("[{label}]({})", pl.url);
            replace_chars(&mut b.text, pl.start, pl.start + n, &md);
            st.pending_focus = Some((b.id, pl.start + md.chars().count()));
        }
        2 | 3 => {
            // 2 = marcador (tarjeta), 3 = embed (la página dentro de la nota).
            let mode = if k == 2 { 1 } else { 2 };
            replace_chars(&mut b.text, pl.start, pl.start + n, "");
            if b.text.trim().is_empty() {
                b.kind = BlockKind::Embed;
                b.text.clear();
                b.src = pl.url;
                b.mode = mode;
            } else {
                let mut e = Block::new(BlockKind::Embed);
                e.src = pl.url;
                e.mode = mode;
                e.depth = b.depth;
                e.group = b.group;
                e.col = b.col;
                e.colw = b.colw;
                note.blocks.insert(bi + 1, e);
            }
            ctx.memory_mut(|m| m.surrender_focus(tid(pl.block)));
        }
        _ => {
            st.pending_focus = Some((b.id, pl.start + n));
        }
    }
    true
}

/// Menú de comandos "/" al estilo Notion/BlockNote: grupos, icono en caja, título,
/// descripción y atajo de markdown a la derecha.
pub(super) fn slash_menu(
    ctx: &egui::Context,
    anchor: Rect,
    cmds: &[SlashItem],
    st: &mut EditorState,
    i: usize,
    block: Id,
    ops: &mut Vec<RowOp>,
) {
    let p = pal();
    let w = 330.0;
    let max_h = 360.0;
    let screen = ctx.screen_rect();
    let below = anchor.bottom() + max_h + 16.0 < screen.bottom();
    let (pos, pivot) = if below {
        (anchor.left_bottom() + Vec2::new(0.0, 6.0), Align2::LEFT_TOP)
    } else {
        (anchor.left_top() - Vec2::new(0.0, 6.0), Align2::LEFT_BOTTOM)
    };
    let pos = egui::pos2(pos.x.min(screen.right() - w - 16.0), pos.y);
    let area = egui::Area::new(egui::Id::new("slash-menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .pivot(pivot)
        .constrain(true)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style())
                .fill(p.bg)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(10)
                .inner_margin(egui::Margin::same(6))
                .show(ui, |ui| {
                    ui.set_width(w);
                    if cmds.is_empty() {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(tr("editor.no_results"))
                                .color(p.muted)
                                .size(13.5),
                        );
                        ui.add_space(6.0);
                        return;
                    }
                    egui::ScrollArea::vertical()
                        .max_height(max_h)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            let mut last_group = "";
                            for (k, c) in cmds.iter().enumerate() {
                                if c.group != last_group {
                                    last_group = c.group;
                                    ui.add_space(if k == 0 { 2.0 } else { 8.0 });
                                    ui.horizontal(|ui| {
                                        ui.add_space(8.0);
                                        ui.label(
                                            RichText::new(c.group)
                                                .size(11.5)
                                                .color(p.muted)
                                                .family(theme::semibold()),
                                        );
                                    });
                                    ui.add_space(4.0);
                                }
                                let (rect, resp) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 46.0),
                                    Sense::click(),
                                );
                                let sel = k == st.slash_sel;
                                if resp.hovered() && ui.input(|i| i.pointer.delta() != Vec2::ZERO) {
                                    st.slash_sel = k;
                                }
                                if sel {
                                    ui.painter().rect_filled(rect, 6.0, p.selected);
                                    resp.scroll_to_me(None);
                                }
                                let bx = Rect::from_min_size(
                                    egui::pos2(rect.left() + 6.0, rect.center().y - 18.0),
                                    Vec2::splat(36.0),
                                );
                                ui.painter().rect(
                                    bx,
                                    6.0,
                                    p.bg,
                                    Stroke::new(1.0, p.border),
                                    egui::StrokeKind::Inside,
                                );
                                icons::paint(
                                    ui,
                                    c.icon.clone(),
                                    Rect::from_center_size(bx.center(), Vec2::splat(18.0)),
                                    p.text,
                                );
                                let tx = bx.right() + 12.0;
                                ui.painter().text(
                                    egui::pos2(tx, rect.center().y - 8.0),
                                    Align2::LEFT_CENTER,
                                    &c.label,
                                    FontId::new(14.0, theme::medium()),
                                    p.text,
                                );
                                ui.painter().text(
                                    egui::pos2(tx, rect.center().y + 9.0),
                                    Align2::LEFT_CENTER,
                                    &c.desc,
                                    FontId::proportional(12.0),
                                    p.muted,
                                );
                                if !c.badge.is_empty() {
                                    let g = ui.painter().layout_no_wrap(
                                        c.badge.to_string(),
                                        FontId::monospace(11.0),
                                        p.muted,
                                    );
                                    let br = Rect::from_min_size(
                                        egui::pos2(
                                            rect.right() - 10.0 - g.size().x - 10.0,
                                            rect.center().y - 10.0,
                                        ),
                                        Vec2::new(g.size().x + 10.0, 20.0),
                                    );
                                    ui.painter().rect(
                                        br,
                                        4.0,
                                        p.hover,
                                        Stroke::new(1.0, p.border),
                                        egui::StrokeKind::Inside,
                                    );
                                    ui.painter()
                                        .galley(br.center() - g.size() / 2.0, g, p.muted);
                                }
                                if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                    ops.push(RowOp::Slash(i, c.cmd.clone()));
                                }
                            }
                            ui.add_space(2.0);
                        });
                });
        });
    st.slash_rect = Some((block, area.response.rect));
}

/// Acción del menú de un bloque.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum BAct {
    Duplicate,
    Up,
    Down,
    Uncolumn,
    Delete,
    Turn(BlockKind),
    Columns(u8),
    Equation,
}

pub(super) fn push_act(ops: &mut Vec<RowOp>, i: usize, a: BAct) {
    ops.push(match a {
        BAct::Duplicate => RowOp::Duplicate(i),
        BAct::Up => RowOp::Move(i, true),
        BAct::Down => RowOp::Move(i, false),
        BAct::Uncolumn => RowOp::Uncolumn(i),
        BAct::Delete => RowOp::Delete(i),
        BAct::Turn(k) => RowOp::TurnInto(i, k),
        BAct::Columns(n) => RowOp::Slash(i, Cmd::Columns(n)),
        BAct::Equation => RowOp::Slash(i, Cmd::Equation),
    });
}

/// Fila del menú con icono, texto y, a la derecha, un atajo o una marca.
pub(super) fn menu_row(
    ui: &mut Ui,
    icon: egui::ImageSource<'static>,
    text: &str,
    right: &str,
    color: Option<egui::Color32>,
) -> egui::Response {
    let p = pal();
    let mut b = egui::Button::image_and_text(
        icons::img(icon, 15.0, color.unwrap_or(p.muted)),
        RichText::new(text)
            .size(13.5)
            .color(color.unwrap_or(p.text)),
    )
    .frame(true)
    .min_size(Vec2::new(ui.available_width().max(238.0), 30.0));
    if !right.is_empty() {
        b = b.shortcut_text(RichText::new(right).size(12.5).color(p.faint));
    }
    ui.add(b).on_hover_cursor(CursorIcon::PointingHand)
}

pub(super) const COLOR_KEYS: [&str; 10] = [
    "editor.color_default",
    "editor.color_gray",
    "editor.color_brown",
    "editor.color_orange",
    "editor.color_yellow",
    "editor.color_green",
    "editor.color_blue",
    "editor.color_purple",
    "editor.color_pink",
    "editor.color_red",
];

/// Colores de un bloque: (texto, fondo). `None` = el de por defecto.
pub(super) fn color_pair(idx: u8) -> Option<(egui::Color32, egui::Color32)> {
    (idx != 0)
        .then(|| theme::tag_colors(idx - 1))
        .map(|(bg, fg)| (fg, bg))
}

/// Una opción de color: muestra («A» con el color o cuadro de fondo), nombre y marca.
pub(super) fn color_row(ui: &mut Ui, idx: u8, is_bg: bool, on: bool, label: &str) -> bool {
    let p = pal();
    let (r, resp) = ui.allocate_exact_size(
        Vec2::new(ui.available_width().max(210.0), 28.0),
        Sense::click(),
    );
    if resp.hovered() {
        ui.painter().rect_filled(r, 4.0, p.hover);
    }
    let sw = Rect::from_center_size(egui::pos2(r.left() + 18.0, r.center().y), Vec2::splat(20.0));
    let (fg, bg) = color_pair(idx).unwrap_or((p.text, p.card));
    if is_bg {
        ui.painter().rect_filled(sw, 4.0, bg);
        ui.painter().rect_stroke(
            sw,
            4.0,
            Stroke::new(1.0, p.border),
            egui::StrokeKind::Inside,
        );
    } else {
        ui.painter().rect_stroke(
            sw,
            4.0,
            Stroke::new(1.0, p.border),
            egui::StrokeKind::Inside,
        );
    }
    let a = if is_bg { p.text } else { fg };
    ui.painter().text(
        sw.center(),
        Align2::CENTER_CENTER,
        "A",
        FontId::proportional(13.0),
        a,
    );
    ui.painter().text(
        egui::pos2(r.left() + 36.0, r.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.5),
        p.text,
    );
    if on {
        ui.painter().text(
            egui::pos2(r.right() - 10.0, r.center().y),
            Align2::RIGHT_CENTER,
            "✓",
            FontId::proportional(13.0),
            p.accent,
        );
    }
    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// Submenú «Color»: últimos usados, color del texto y color del fondo.
pub(super) fn color_menu(
    ui: &mut Ui,
    i: usize,
    (cur_fg, cur_bg): (u8, u8),
    ops: &mut Vec<RowOp>,
) -> bool {
    let p = pal();
    ui.set_width(220.0);
    ui.spacing_mut().item_spacing = Vec2::new(0.0, 1.0);
    let lid = egui::Id::new("bm-last-colors");
    let last: Vec<(bool, u8)> = ui.data(|d| d.get_temp(lid)).unwrap_or_default();
    let mut pick: Option<(bool, u8)> = None;
    let head = |ui: &mut Ui, t: &str| {
        ui.label(
            RichText::new(t)
                .size(11.5)
                .color(p.muted)
                .family(theme::semibold()),
        );
    };
    if !last.is_empty() {
        head(ui, tr("editor.color_last"));
        for (is_bg, idx) in &last {
            let name = tr(COLOR_KEYS[*idx as usize % 10]);
            let label = if *is_bg {
                crate::i18n::tr_args("editor.color_bg_named", &[("c", name.to_string())])
            } else {
                crate::i18n::tr_args("editor.color_text_named", &[("c", name.to_string())])
            };
            let on = if *is_bg {
                cur_bg == *idx
            } else {
                cur_fg == *idx
            };
            if color_row(ui, *idx, *is_bg, on, &label) {
                pick = Some((*is_bg, *idx));
            }
        }
        ui.add_space(4.0);
    }
    head(ui, tr("editor.color_text"));
    for idx in 0..10u8 {
        if color_row(ui, idx, false, cur_fg == idx, tr(COLOR_KEYS[idx as usize])) {
            pick = Some((false, idx));
        }
    }
    ui.add_space(4.0);
    head(ui, tr("editor.color_background"));
    for idx in 0..10u8 {
        if color_row(ui, idx, true, cur_bg == idx, tr(COLOR_KEYS[idx as usize])) {
            pick = Some((true, idx));
        }
    }
    let Some((is_bg, idx)) = pick else {
        return false;
    };
    ops.push(if is_bg {
        RowOp::Color(i, None, Some(idx))
    } else {
        RowOp::Color(i, Some(idx), None)
    });
    if idx != 0 {
        let mut l = last;
        l.retain(|x| *x != (is_bg, idx));
        l.insert(0, (is_bg, idx));
        l.truncate(3);
        ui.data_mut(|d| d.insert_temp(lid, l));
    }
    true
}

/// Menú del asa de un bloque (como el de Notion): buscador, «Convertir en», acciones y
/// el recuento de palabras. Devuelve `true` si se eligió algo (hay que cerrarlo).
pub(super) fn block_menu(
    ui: &mut Ui,
    kind: BlockKind,
    in_cols: bool,
    i: usize,
    stats: (usize, usize),
    colors: (u8, u8),
    ops: &mut Vec<RowOp>,
) -> bool {
    let p = pal();
    ui.set_min_width(250.0);
    ui.spacing_mut().button_padding = Vec2::new(8.0, 5.0);
    ui.spacing_mut().item_spacing = Vec2::new(0.0, 1.0);
    let qid = egui::Id::new("bm-search");
    let mut q: String = ui.data(|d| d.get_temp(qid)).unwrap_or_default();
    let mut chosen = false;

    // Buscador de acciones.
    let sr = egui::Frame::new()
        .stroke(Stroke::new(1.0, p.accent.gamma_multiply(0.8)))
        .corner_radius(6)
        .inner_margin(egui::Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut q)
                    .frame(false)
                    .hint_text(tr("editor.search_actions"))
                    .desired_width(f32::INFINITY),
            )
        })
        .inner;
    if ui.memory(|m| m.focused().is_none()) {
        sr.request_focus();
    }
    let enter = sr.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    ui.add_space(4.0);

    // Opciones de «Convertir en» (solo en bloques de texto).
    let mut turn: Vec<(egui::ImageSource<'static>, String, BAct)> = Vec::new();
    if kind.is_text() {
        use BlockKind::*;
        for k in [
            Paragraph, H1, H2, H3, Bullet, Numbered, Todo, Toggle, Code, Quote, Callout,
        ] {
            turn.push((kind_icon(k), k.label().to_string(), BAct::Turn(k)));
        }
        turn.push((
            icons::sigma(),
            tr("editor.block_equation").to_string(),
            BAct::Equation,
        ));
        for n in 2u8..=5 {
            let ic = if n == 2 {
                icons::columns2()
            } else {
                icons::columns3()
            };
            turn.push((
                ic,
                crate::i18n::tr_args("editor.n_columns", &[("n", n.to_string())]),
                BAct::Columns(n),
            ));
        }
    }
    let mut acts: Vec<(
        egui::ImageSource<'static>,
        String,
        &'static str,
        Option<egui::Color32>,
        BAct,
    )> = vec![
        (
            icons::copy_plus(),
            tr("editor.duplicate").to_string(),
            "Ctrl+D",
            None,
            BAct::Duplicate,
        ),
        (
            icons::arrow_up(),
            tr("editor.move_up").to_string(),
            "",
            None,
            BAct::Up,
        ),
        (
            icons::arrow_down(),
            tr("editor.move_down").to_string(),
            "",
            None,
            BAct::Down,
        ),
    ];
    if in_cols {
        acts.push((
            icons::columns2(),
            tr("editor.take_out_of_columns").to_string(),
            "",
            None,
            BAct::Uncolumn,
        ));
    }
    acts.push((
        icons::trash(),
        tr("editor.delete").to_string(),
        "",
        Some(p.danger),
        BAct::Delete,
    ));

    let needle = q.trim().to_lowercase();
    if needle.is_empty() {
        ui.label(
            RichText::new(kind.label())
                .size(11.5)
                .color(p.muted)
                .family(theme::semibold()),
        );
        if !turn.is_empty() {
            crate::db_menus::submenu(ui, icons::shuffle(), tr("editor.turn_into_sub"), "", |ui| {
                ui.set_min_width(210.0);
                for (ic, label, a) in &turn {
                    let on = *a == BAct::Turn(kind);
                    if menu_row(ui, ic.clone(), label, if on { "✓" } else { "" }, None).clicked()
                    {
                        push_act(ops, i, *a);
                        chosen = true;
                        ui.close_menu();
                    }
                }
            });
        }
        if kind.is_text() {
            // Panel lateral propio: los submenús de egui no abren dentro de un popup.
            let oid = egui::Id::new("bm-color-open");
            let open: bool = ui.data(|d| d.get_temp(oid)).unwrap_or(false);
            let r = menu_row(ui, icons::paint_roller(), tr("editor.color"), "›", None);
            if r.clicked() || (r.hovered() && !open) {
                ui.data_mut(|d| d.insert_temp(oid, true));
            } else if !r.hovered() && !open {
                ui.data_mut(|d| d.insert_temp(oid, false));
            }
            if open {
                let area = egui::Area::new(egui::Id::new("bm-color-area"))
                    .order(egui::Order::Foreground)
                    .fixed_pos(egui::pos2(r.rect.right() + 8.0, r.rect.top() - 6.0))
                    .show(ui.ctx(), |ui| {
                        egui::Frame::popup(ui.style())
                            .show(ui, |ui| color_menu(ui, i, colors, ops))
                            .inner
                    });
                chosen |= area.inner;
                // Se cierra al mover el ratón a otra fila del menú principal.
                let on_panel = area.response.rect.expand(4.0);
                if let Some(pp) = ui.ctx().pointer_hover_pos()
                    && !r.hovered()
                    && !on_panel.contains(pp)
                    && ui.min_rect().contains(pp)
                {
                    ui.data_mut(|d| d.insert_temp(oid, false));
                }
            }
        }
        ui.add(egui::Separator::default().spacing(5.0));
        for (ic, label, key, color, a) in &acts {
            if menu_row(ui, ic.clone(), label, key, *color).clicked() {
                push_act(ops, i, *a);
                chosen = true;
            }
        }
    } else {
        // Con búsqueda: una sola lista con todo lo que coincide.
        let found: Vec<(
            egui::ImageSource<'static>,
            String,
            &str,
            Option<egui::Color32>,
            BAct,
        )> = turn
            .iter()
            .map(|(ic, l, a)| (ic.clone(), l.clone(), "", None, *a))
            .chain(acts.iter().cloned())
            .filter(|(_, l, ..)| l.to_lowercase().contains(&needle))
            .collect();
        if found.is_empty() {
            ui.label(
                RichText::new(tr("editor.no_actions"))
                    .size(12.5)
                    .color(p.faint),
            );
        }
        for (n, (ic, label, key, color, a)) in found.iter().enumerate() {
            if menu_row(ui, ic.clone(), label, key, *color).clicked() || (enter && n == 0) {
                push_act(ops, i, *a);
                chosen = true;
            }
        }
    }

    // Pie: tamaño del bloque.
    if kind.is_text() {
        ui.add(egui::Separator::default().spacing(5.0));
        ui.label(
            RichText::new(crate::i18n::tr_args(
                "editor.block_stats",
                &[("w", stats.0.to_string()), ("c", stats.1.to_string())],
            ))
            .size(11.5)
            .color(p.faint),
        );
    }
    ui.data_mut(|d| d.insert_temp(qid, q));
    chosen
}

pub(super) fn commands(
    q: &str,
    dbs: &BTreeMap<Id, Database>,
    titles: &HashMap<Id, (String, String)>,
) -> Vec<SlashItem> {
    use BlockKind::*;
    let base: [(&str, BlockKind, &str, &str, &str); 12] = [
        (
            tr("editor.headings"),
            H1,
            tr("editor.large_section_heading"),
            "#",
            tr("editor.titulo_t_tulo_heading_h1"),
        ),
        (
            tr("editor.headings"),
            H2,
            tr("editor.medium_section_heading"),
            "##",
            tr("editor.titulo_t_tulo_heading_h2"),
        ),
        (
            tr("editor.headings"),
            H3,
            tr("editor.small_section_heading"),
            "###",
            tr("editor.titulo_t_tulo_heading_h3"),
        ),
        (
            tr("editor.basic_blocks"),
            Paragraph,
            tr("editor.start_writing_with_plain_text"),
            "",
            tr("editor.texto_paragraph_text_parrafo_p"),
        ),
        (
            tr("editor.basic_blocks"),
            Bullet,
            tr("editor.simple_bulleted_list"),
            "-",
            tr("editor.lista_vi_etas_bullet_list"),
        ),
        (
            tr("editor.basic_blocks"),
            Numbered,
            tr("editor.numbered_list"),
            "1.",
            tr("editor.lista_numerada_numbered_ordered"),
        ),
        (
            tr("editor.basic_blocks"),
            Todo,
            tr("editor.track_tasks_with_checkboxes"),
            "[]",
            tr("editor.tarea_todo_checkbox_check_pendiente"),
        ),
        (
            tr("editor.basic_blocks"),
            Toggle,
            tr("editor.hide_and_show_content_inside"),
            ">",
            tr("editor.desplegable_toggle_plegable"),
        ),
        (
            tr("editor.basic_blocks"),
            Quote,
            tr("editor.quote_a_text"),
            "\"",
            tr("editor.cita_quote"),
        ),
        (
            tr("editor.basic_blocks"),
            Callout,
            tr("editor.highlight_a_notice_or_a"),
            "",
            tr("editor.destacado_callout_aviso_nota"),
        ),
        (
            tr("editor.basic_blocks"),
            Code,
            tr("editor.code_snippet"),
            "```",
            tr("editor.codigo_c_digo_code"),
        ),
        (
            tr("editor.basic_blocks"),
            Divider,
            tr("editor.visually_separate_blocks"),
            "---",
            tr("editor.divisor_divider_separador_linea_l"),
        ),
    ];
    let mut items: Vec<SlashItem> = base
        .iter()
        .map(|(group, k, desc, badge, keys)| SlashItem {
            icon: kind_icon(*k),
            group,
            label: k.label().into(),
            desc: (*desc).into(),
            badge,
            keys,
            cmd: Cmd::Kind(*k),
        })
        .collect();
    let mut add = |icon, group, label: &str, desc: &str, keys, cmd| {
        items.push(SlashItem {
            icon,
            group,
            label: label.into(),
            desc: desc.into(),
            badge: "",
            keys,
            cmd,
        });
    };
    add(
        icons::image(),
        tr("editor.media"),
        tr("editor.image"),
        tr("editor.upload_an_image_from_your"),
        tr("editor.imagen_image_foto_picture"),
        Cmd::Image,
    );
    add(
        icons::link(),
        tr("editor.media"),
        tr("editor.insert_link_or_file"),
        tr("editor.youtube_video_web_page_figma"),
        tr("editor.insertar_embed_enlace_link_url"),
        Cmd::Kind(BlockKind::Embed),
    );
    add(
        icons::sigma(),
        tr("editor.advanced"),
        tr("editor.equation"),
        tr("editor.math_formula_in_latex"),
        tr("editor.ecuacion_ecuaci_n_equation_latex"),
        Cmd::Equation,
    );
    add(
        icons::button_click(),
        tr("editor.advanced"),
        tr("editor.button"),
        tr("editor.button_desc"),
        tr("editor.button_keywords"),
        Cmd::Button,
    );
    if crate::board::enabled() {
        add(
            icons::frame(),
            tr("editor.board_experimental"),
            tr("editor.frame"),
            tr("editor.free_canvas_with_a_blank"),
            tr("editor.frame_marco_tablero_board_lienzo"),
            Cmd::Board(0),
        );
        add(
            icons::mind_map(),
            tr("editor.board_experimental"),
            tr("editor.mind_map"),
            tr("editor.central_idea_with_branches_on"),
            tr("editor.mapa_mental_mind_map_mindmap"),
            Cmd::Board(1),
        );
    }
    add(
        icons::columns2(),
        tr("editor.layout"),
        tr("editor.2_columns"),
        tr("editor.two_blocks_side_by_side"),
        tr("editor.columnas_columns_layout_dos_2"),
        Cmd::Columns(2),
    );
    add(
        icons::columns3(),
        tr("editor.layout"),
        tr("editor.3_columns"),
        tr("editor.three_columns_side_by_side"),
        tr("editor.columnas_columns_layout_tres_3"),
        Cmd::Columns(3),
    );
    add(
        icons::file_text(),
        tr("editor.pages_and_data"),
        tr("editor.page"),
        tr("editor.create_a_sub_page_inside"),
        tr("editor.pagina_p_gina_page_subpagina"),
        Cmd::NewPage,
    );
    add(
        icons::database(),
        tr("editor.pages_and_data"),
        tr("editor.database"),
        tr("editor.new_table_board_gallery_or"),
        tr("editor.base_datos_database_tabla_table"),
        Cmd::NewDb,
    );
    for db in dbs.values() {
        items.push(SlashItem {
            icon: icons::link(),
            group: tr("editor.link_database"),
            label: db.display_name().to_string(),
            desc: crate::i18n::tr_n_args("editor.rows_linked_view", db.rows.len(), &[]),
            badge: "",
            keys: tr("editor.vincular_base_datos_database_link"),
            cmd: Cmd::LinkDb(db.id),
        });
    }
    // «Enlace»: un único comando; al elegirlo el menú pasa a listar páginas y bases de datos.
    if let Some(rest) = q.strip_prefix("enlace ") {
        let rest = rest.trim();
        let mut targets: Vec<(&str, String, String, String)> = titles
            .iter()
            .map(|(id, (ic, t))| {
                (
                    "note",
                    t.clone(),
                    id.to_string(),
                    if ic.is_empty() {
                        "📄".to_string()
                    } else {
                        ic.clone()
                    },
                )
            })
            .collect();
        targets.sort();
        targets.extend(dbs.values().map(|d| {
            (
                "db",
                d.display_name().to_string(),
                d.id.to_string(),
                if d.icon.is_empty() {
                    "🗄️".to_string()
                } else {
                    d.icon.clone()
                },
            )
        }));
        return targets
            .into_iter()
            .map(|(kind, title, id, ic)| {
                let title = if title.trim().is_empty() {
                    tr("main.new_page").to_string()
                } else {
                    title
                };
                (kind, title, id, ic)
            })
            .filter(|(_, t, _, _)| rest.is_empty() || t.to_lowercase().contains(rest))
            .map(|(kind, title, id, _ic)| SlashItem {
                icon: if kind == "db" {
                    icons::database()
                } else {
                    icons::file_text()
                },
                group: tr("editor.link_to_page"),
                label: title.clone(),
                desc: tr(if kind == "db" {
                    "editor.link_to_db_desc"
                } else {
                    "editor.link_to_page_desc"
                })
                .into(),
                badge: "",
                keys: "",
                cmd: Cmd::LinkTo(format!(
                    "[{LINK_GAP} {}](pulsar:{kind}/{id})",
                    title.replace(['[', ']'], "")
                )),
            })
            .collect();
    }
    // Dentro de «Bloques básicos», justo tras el último bloque básico.
    items.insert(
        base.len(),
        SlashItem {
            icon: icons::link(),
            group: tr("editor.basic_blocks"),
            label: tr("editor.add_link").into(),
            desc: tr("editor.add_link_desc").into(),
            badge: "",
            keys: tr("editor.link_to_page_keys"),
            cmd: Cmd::LinkMenu,
        },
    );
    if q.is_empty() {
        return items;
    }
    items
        .into_iter()
        .filter(|it| it.label.to_lowercase().contains(q) || it.keys.contains(q))
        .collect()
}
