//! Barra lateral (mismo diseño que la versión React): cabecera del espacio, Workspace,
//! bases de datos, favoritos, árbol de páginas (arrastrable) y Configuración.

use crate::Route;
use crate::i18n::tr;
use crate::icons;
use crate::theme::{self, pal};
use eframe::egui::{self, Align2, CursorIcon, FontId, ImageSource, Rect, Sense, Stroke, Ui, Vec2};
use pulsar_core::{Id, Workspace};

pub enum Ev {
    Go(Route),
    Search,
    NewPage(Option<Id>),
    NewHtml(Option<Id>),
    NewDatabase,
    Toggle(Id),
    Favorite(Id),
    Duplicate(Id),
    Trash(Id),
    Move(Id, Option<Id>),
    /// Orden para ytm-rs (toggle, next, prev…).
    Player(&'static str),
    OpenPlayer,
    HideSidebar,
    ShowSidebar,
    /// Asomar la barra flotante (al pasar por el botón de la barra superior).
    PeekSidebar,
    OpenSettings,
    OpenRow(Id, Id),
    /// Descartar avisos de la campana.
    DismissNotices(Vec<String>),
}

struct NoteDrag(Id);

enum Lead {
    Icon(ImageSource<'static>),
    Emoji(String),
}

struct RowOut {
    main: egui::Response,
    arrow: Option<egui::Response>,
    plus: Option<egui::Response>,
    more: Option<egui::Response>,
}

#[allow(clippy::too_many_arguments)]
fn row(
    ui: &mut Ui,
    key: (&str, Id),
    depth: usize,
    lead: Lead,
    title: &str,
    selected: bool,
    arrow: Option<(bool, bool)>,
    actions: bool,
    small: bool,
    tag: Option<&str>,
) -> RowOut {
    let p = pal();
    let h = if small { 28.0 } else { 32.0 };
    let (rect, main) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), h), Sense::click_and_drag());
    // Con el menú «…» abierto la fila sigue mostrando sus botones aunque el puntero baje al menú;
    // si no, el botón desaparecía y el menú se cerraba antes de llegar a «Eliminar».
    let menu_open = ui.memory(|m| m.is_popup_open(egui::Id::new(("note-menu", key.1))));
    let hovered = ui.rect_contains_pointer(rect) || menu_open;
    let t = theme::hover_t(ui, main.id, hovered && !selected);
    if selected {
        ui.painter().rect_filled(rect, 6.0, p.selected);
    } else if t > 0.0 {
        ui.painter()
            .rect_filled(rect, 6.0, p.hover.gamma_multiply(t));
    }
    let mut x = rect.left() + 8.0 + depth as f32 * 16.0;
    let cy = rect.center().y;
    let arrow_resp = arrow.map(|(open, has_kids)| {
        let r = Rect::from_center_size(egui::pos2(x + 8.0, cy), Vec2::splat(16.0));
        let resp = ui.interact(r, egui::Id::new(("arrow", key.0, key.1)), Sense::click());
        if has_kids || hovered {
            if resp.hovered() {
                ui.painter().rect_filled(r, 4.0, p.selected);
            }
            let src = if open {
                icons::chevron_down()
            } else {
                icons::chevron_right()
            };
            icons::paint(
                ui,
                src,
                Rect::from_center_size(r.center(), Vec2::splat(12.0)),
                p.muted,
            );
        }
        x += 20.0;
        resp
    });
    let icon_rect = Rect::from_center_size(egui::pos2(x + 8.0, cy), Vec2::splat(16.0));
    match lead {
        Lead::Icon(src) => {
            icons::paint(ui, src, icon_rect, if selected { p.text } else { p.muted })
        }
        Lead::Emoji(e) => crate::emoji::paint_icon(ui, icon_rect, &e, 13.0),
    }
    let text_x = x + 24.0;
    let tag_w = if tag.is_some() && !(hovered && actions) {
        44.0
    } else {
        0.0
    };
    let right_limit = if hovered && actions {
        rect.right() - 52.0
    } else {
        rect.right() - 6.0 - tag_w
    };
    let clip = Rect::from_min_max(
        egui::pos2(text_x, rect.top()),
        egui::pos2(right_limit, rect.bottom()),
    );
    let color = if selected || hovered { p.text } else { p.muted };
    ui.painter().with_clip_rect(clip).text(
        egui::pos2(text_x, cy),
        Align2::LEFT_CENTER,
        title,
        FontId::new(
            if small { 12.5 } else { 14.0 },
            if selected {
                theme::semibold()
            } else {
                theme::medium()
            },
        ),
        color,
    );
    if let (Some(t), true) = (tag, tag_w > 0.0) {
        // Etiqueta a la derecha (p. ej. «HTML»).
        let g = ui.painter().layout_no_wrap(
            t.to_string(),
            FontId::new(9.5, theme::semibold()),
            p.muted,
        );
        let pill = Rect::from_center_size(
            egui::pos2(rect.right() - 6.0 - g.size().x / 2.0 - 5.0, cy),
            g.size() + Vec2::new(10.0, 4.0),
        );
        ui.painter()
            .rect_filled(pill, 4.0, p.border.gamma_multiply(0.7));
        ui.painter()
            .galley(pill.center() - g.size() / 2.0, g, p.muted);
    }
    let (mut plus, mut more) = (None, None);
    if hovered && actions {
        for (k, src) in [(0, icons::more()), (1, icons::plus())] {
            let r = Rect::from_center_size(
                egui::pos2(rect.right() - 14.0 - k as f32 * 22.0, cy),
                Vec2::splat(20.0),
            );
            let resp = ui.interact(
                r,
                egui::Id::new(("rowbtn", key.0, key.1, k)),
                Sense::click(),
            );
            if resp.hovered() {
                ui.painter().rect_filled(r, 4.0, p.border);
            }
            icons::paint(
                ui,
                src,
                Rect::from_center_size(r.center(), Vec2::splat(12.0)),
                if resp.hovered() { p.text } else { p.muted },
            );
            if k == 0 {
                more = Some(resp);
            } else {
                plus = Some(resp);
            }
        }
    }
    RowOut {
        main,
        arrow: arrow_resp,
        plus,
        more,
    }
}

fn note_menu(ui: &mut Ui, ws: &Workspace, id: Id, ev: &mut Vec<Ev>) {
    ui.set_min_width(190.0);
    let fav = ws.notes.get(&id).is_some_and(|n| n.favorite);
    if icons::menu_item(ui, icons::plus(), tr("sidebar.new_sub_page"), None).clicked() {
        ev.push(Ev::NewPage(Some(id)));
        ui.close_menu();
    }
    if icons::menu_item(ui, icons::code(), tr("sidebar.new_html_sub_page"), None).clicked() {
        ev.push(Ev::NewHtml(Some(id)));
        ui.close_menu();
    }
    if icons::menu_item(
        ui,
        icons::star(),
        if fav {
            tr("sidebar.remove_from_favorites")
        } else {
            tr("sidebar.add_to_favorites")
        },
        None,
    )
    .clicked()
    {
        ev.push(Ev::Favorite(id));
        ui.close_menu();
    }
    if icons::menu_item(ui, icons::copy_plus(), tr("sidebar.duplicate"), None).clicked() {
        ev.push(Ev::Duplicate(id));
        ui.close_menu();
    }
    if icons::menu_item(ui, icons::move_to(), tr("sidebar.move_to_root"), None).clicked() {
        ev.push(Ev::Move(id, None));
        ui.close_menu();
    }
    ui.separator();
    if icons::menu_item(ui, icons::trash(), tr("sidebar.delete"), Some(pal().danger)).clicked() {
        ev.push(Ev::Trash(id));
        ui.close_menu();
    }
}

fn tree(
    ui: &mut Ui,
    ws: &Workspace,
    ids: &[Id],
    depth: usize,
    route: &Route,
    ev: &mut Vec<Ev>,
    drops: &mut Vec<(Rect, Option<Id>)>,
) {
    for &id in ids {
        let Some(n) = ws.notes.get(&id) else { continue };
        if n.trashed {
            continue;
        }
        let kids: Vec<Id> = n
            .children
            .iter()
            .copied()
            .filter(|c| ws.notes.get(c).is_some_and(|c| !c.trashed))
            .collect();
        let selected = matches!(route, Route::Note(r) if *r == id);
        let lead = Lead::Emoji(if n.icon.is_empty() {
            "📄".into()
        } else {
            n.icon.clone()
        });
        let r = row(
            ui,
            ("tree", id),
            depth,
            lead,
            n.display_title(),
            selected,
            Some((n.expanded, !kids.is_empty())),
            true,
            true,
            n.html.is_some().then_some("HTML"),
        );
        drops.push((r.main.rect, Some(id)));
        if r.arrow.as_ref().is_some_and(|a| a.clicked()) {
            ev.push(Ev::Toggle(id));
        } else if r.plus.as_ref().is_some_and(|a| a.clicked()) {
            ev.push(Ev::NewPage(Some(id)));
        } else if r.main.clicked() && !r.more.as_ref().is_some_and(|m| m.hovered()) {
            ev.push(Ev::Go(Route::Note(id)));
        }
        if r.main.drag_started() {
            egui::DragAndDrop::set_payload(ui.ctx(), NoteDrag(id));
        }
        if let Some(more) = &r.more {
            let pid = egui::Id::new(("note-menu", id));
            if more.clicked() {
                ui.memory_mut(|m| m.toggle_popup(pid));
            }
            egui::popup_below_widget(
                ui,
                pid,
                more,
                egui::PopupCloseBehavior::CloseOnClick,
                |ui| note_menu(ui, ws, id, ev),
            );
        }
        r.main.context_menu(|ui| note_menu(ui, ws, id, ev));
        if n.expanded && !kids.is_empty() {
            tree(ui, ws, &kids, depth + 1, route, ev, drops);
        }
    }
}

/// Encabezado de sección con "+" opcional a la derecha.
fn section(ui: &mut Ui, title: &str, add: bool) -> (egui::Response, Option<egui::Response>) {
    let p = pal();
    ui.add_space(14.0);
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 20.0), Sense::hover());
    let galley = ui.painter().layout_no_wrap(
        title.to_uppercase(),
        FontId::new(10.5, theme::semibold()),
        p.muted,
    );
    ui.painter().galley(
        egui::pos2(rect.left() + 8.0, rect.center().y - galley.size().y / 2.0),
        galley,
        p.muted,
    );
    let plus = add.then(|| {
        let r = Rect::from_center_size(
            egui::pos2(rect.right() - 12.0, rect.center().y),
            Vec2::splat(18.0),
        );
        let b = ui.interact(r, egui::Id::new(("sec-plus", title)), Sense::click());
        if b.hovered() {
            ui.painter().rect_filled(r, 4.0, p.selected);
        }
        icons::paint(
            ui,
            icons::plus(),
            Rect::from_center_size(r.center(), Vec2::splat(12.0)),
            if b.hovered() { p.text } else { p.muted },
        );
        b
    });
    ui.add_space(2.0);
    (resp, plus)
}

/// `floating`: la barra se muestra como panel flotante (con la barra oculta); su botón
/// la fija en vez de ocultarla.
pub fn show(
    ui: &mut Ui,
    ws: &Workspace,
    route: &Route,
    save_error: Option<&str>,
    floating: bool,
) -> Vec<Ev> {
    let p = pal();
    let mut ev = vec![];

    // Cabecera del espacio de trabajo (h-14 con borde inferior).
    let (head, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 56.0), Sense::hover());
    let logo = Rect::from_center_size(
        egui::pos2(head.left() + 28.0, head.center().y),
        Vec2::splat(24.0),
    );
    ui.painter().rect_filled(logo, 6.0, p.primary);
    icons::paint(
        ui,
        icons::command(),
        Rect::from_center_size(logo.center(), Vec2::splat(14.0)),
        p.primary_fg,
    );
    ui.painter().text(
        egui::pos2(logo.right() + 10.0, head.center().y),
        Align2::LEFT_CENTER,
        "Pulsar",
        FontId::new(14.5, theme::semibold()),
        p.text,
    );
    // En el panel flotante no hay botón: se fija con el de la barra superior.
    if !floating {
        let collapse = Rect::from_center_size(
            egui::pos2(head.right() - 22.0, head.center().y),
            Vec2::splat(24.0),
        );
        let c = ui
            .interact(collapse, egui::Id::new("collapse-sidebar"), Sense::click())
            .on_hover_text(tr("sidebar.hide_sidebar_ctrl"));
        let t = theme::hover_t(ui, c.id, c.hovered());
        if t > 0.0 {
            ui.painter()
                .rect_filled(collapse, 6.0, p.selected.gamma_multiply(t));
        }
        icons::paint(
            ui,
            icons::panel_close(),
            Rect::from_center_size(collapse.center(), Vec2::splat(15.0)),
            p.muted,
        );
        if c.clicked() {
            ev.push(Ev::HideSidebar);
        }
    }
    ui.painter().hline(
        ui.max_rect().x_range(),
        head.bottom(),
        Stroke::new(1.0, p.border),
    );

    let mut drops: Vec<(Rect, Option<Id>)> = vec![];
    let footer_h = 56.0;
    let scroll_h = (ui.available_height() - footer_h).max(80.0);
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(12, 0))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .max_height(scroll_h)
                .auto_shrink([false, false])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    section(ui, "Workspace", false);
                    let trash_n = ws.trash_roots().len();
                    // La búsqueda está en la barra superior (Ctrl+K): aquí no se repite.
                    let mut nav: Vec<(ImageSource<'static>, String, Option<Route>)> = vec![
                        (
                            icons::layout_grid(),
                            tr("sidebar.dashboard").into(),
                            Some(Route::Dashboard),
                        ),
                        (
                            icons::calendar(),
                            tr("sidebar.calendar").into(),
                            Some(Route::Calendar),
                        ),
                        (
                            icons::trash(),
                            if trash_n > 0 {
                                crate::i18n::tr_args(
                                    "sidebar.trash",
                                    &[("trash_n", trash_n.to_string())],
                                )
                            } else {
                                tr("sidebar.trash_2").into()
                            },
                            Some(Route::Trash),
                        ),
                    ];
                    nav.insert(
                        2,
                        (
                            icons::database(),
                            tr("sidebar.databases").into(),
                            Some(Route::Databases),
                        ),
                    );
                    if ws.settings.exp_graph {
                        nav.insert(
                            3,
                            (
                                icons::graph(),
                                tr("sidebar.graph").into(),
                                Some(Route::Graph),
                            ),
                        );
                    }
                    for (k, (src, label, target)) in nav.into_iter().enumerate() {
                        let selected = target.as_ref() == Some(route)
                            || (target == Some(Route::Databases)
                                && matches!(route, Route::Database(_)));
                        let r = row(
                            ui,
                            ("nav", k as Id),
                            0,
                            Lead::Icon(src),
                            &label,
                            selected,
                            None,
                            false,
                            false,
                            None,
                        );
                        if r.main.clicked() {
                            match target {
                                Some(t) => ev.push(Ev::Go(t)),
                                None => ev.push(Ev::Search),
                            }
                        }
                    }

                    let favs: Vec<Id> = ws
                        .notes
                        .values()
                        .filter(|n| n.favorite && !n.trashed)
                        .map(|n| n.id)
                        .collect();
                    if !favs.is_empty() {
                        section(ui, tr("sidebar.favorites"), false);
                        for id in favs {
                            let n = &ws.notes[&id];
                            let selected = matches!(route, Route::Note(r) if *r == id);
                            if row(
                                ui,
                                ("fav", id),
                                0,
                                Lead::Emoji(n.icon.clone()),
                                n.display_title(),
                                selected,
                                None,
                                false,
                                true,
                                n.html.is_some().then_some("HTML"),
                            )
                            .main
                            .clicked()
                            {
                                ev.push(Ev::Go(Route::Note(id)));
                            }
                        }
                    }

                    let (hdr, plus) = section(ui, tr("sidebar.pages"), true);
                    drops.push((hdr.rect, None));
                    if let Some(pl) = &plus {
                        let pid = egui::Id::new("new-page-menu");
                        if pl.clicked() {
                            ui.memory_mut(|m| m.toggle_popup(pid));
                        }
                        egui::popup_below_widget(
                            ui,
                            pid,
                            pl,
                            egui::PopupCloseBehavior::CloseOnClick,
                            |ui| {
                                ui.set_min_width(170.0);
                                if icons::menu_item(ui, icons::plus(), tr("sidebar.new_page"), None)
                                    .clicked()
                                {
                                    ev.push(Ev::NewPage(None));
                                }
                                if icons::menu_item(
                                    ui,
                                    icons::code(),
                                    tr("sidebar.new_html_page"),
                                    None,
                                )
                                .clicked()
                                {
                                    ev.push(Ev::NewHtml(None));
                                }
                            },
                        );
                    }
                    let roots: Vec<Id> = ws
                        .root_order
                        .iter()
                        .copied()
                        .filter(|id| ws.notes.get(id).is_some_and(|n| !n.trashed))
                        .collect();
                    if roots.is_empty() {
                        ui.vertical_centered(|ui| {
                            ui.add_space(10.0);
                            ui.add(icons::img(icons::file_text(), 20.0, p.faint));
                            ui.label(
                                egui::RichText::new(tr("sidebar.no_pages_yet"))
                                    .size(12.0)
                                    .color(p.muted),
                            );
                            if ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new(tr("sidebar.create_first_page"))
                                            .size(12.0)
                                            .family(theme::medium()),
                                    )
                                    .frame(false),
                                )
                                .clicked()
                            {
                                ev.push(Ev::NewPage(None));
                            }
                        });
                    }
                    tree(ui, ws, &roots, 0, route, &mut ev, &mut drops);
                    if let Some(err) = save_error {
                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new(crate::i18n::tr_args(
                                "sidebar.save_error",
                                &[("err", err.to_string())],
                            ))
                            .small()
                            .color(p.danger),
                        );
                    }
                    ui.add_space(12.0);
                });
        });

    // Pie: Configuración.
    let bottom = ui.max_rect().bottom();
    let foot = Rect::from_min_max(
        egui::pos2(ui.max_rect().left(), bottom - footer_h),
        egui::pos2(ui.max_rect().right(), bottom),
    );
    ui.painter()
        .hline(foot.x_range(), foot.top(), Stroke::new(1.0, p.border));
    let btn_rect = foot.shrink2(Vec2::new(12.0, 12.0));
    let settings = ui.interact(btn_rect, egui::Id::new("settings-btn"), Sense::click());
    if settings.hovered() {
        ui.painter().rect_filled(btn_rect, 6.0, p.selected);
    }
    icons::paint(
        ui,
        icons::settings(),
        Rect::from_center_size(
            egui::pos2(btn_rect.left() + 16.0, btn_rect.center().y),
            Vec2::splat(16.0),
        ),
        p.muted,
    );
    ui.painter().text(
        egui::pos2(btn_rect.left() + 32.0, btn_rect.center().y),
        Align2::LEFT_CENTER,
        tr("sidebar.settings"),
        FontId::new(14.0, theme::medium()),
        if settings.hovered() { p.text } else { p.muted },
    );
    if settings.on_hover_cursor(CursorIcon::PointingHand).clicked() {
        ev.push(Ev::OpenSettings);
    }

    // Arrastrar páginas para moverlas dentro de otra (o a la raíz soltando en "Páginas").
    if let Some(payload) = egui::DragAndDrop::payload::<NoteDrag>(ui.ctx()) {
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        if let Some(pp) = ui.ctx().pointer_interact_pos() {
            let hit = drops
                .iter()
                .find(|(r, t)| r.contains(pp) && *t != Some(payload.0))
                .copied();
            if let Some((r, _)) = hit {
                ui.painter().rect_stroke(
                    r,
                    6.0,
                    Stroke::new(1.5, p.accent),
                    egui::StrokeKind::Inside,
                );
            }
            if ui.input(|i| i.pointer.any_released()) {
                egui::DragAndDrop::clear_payload(ui.ctx());
                if let Some((_, target)) = hit {
                    ev.push(Ev::Move(payload.0, target));
                }
            }
        }
    }
    ev
}
