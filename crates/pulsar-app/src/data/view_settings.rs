//! Panel «Ajustes de la vista» al estilo de Notion: una tarjeta flotante con subpáginas
//! (diseño, propiedades, filtro, orden, agrupación, color condicional…) y navegación
//! con flecha atrás y cierre.

use crate::database::{
    ColOp, ViewAct, col_menu, column_menu, filter_editor, group_editor, sort_editor, view_svg,
};
use crate::db_props::{self, ColInfo, kind_svg};
use crate::i18n::tr;
use crate::icons;
use crate::theme::{self, pal};
use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontId, ImageSource, Order, Rect, RichText, Sense, Stroke,
    Ui, Vec2,
};
use pulsar_core::{ColorRule, Column, ColumnKind, Computed, Filter, FilterOp, Id, View, ViewKind};

/// Páginas del panel (la pila se guarda por vista).
#[derive(Clone, PartialEq)]
enum Page {
    Root,
    Layout,
    Visibility,
    Filter,
    Sort,
    Group,
    Color,
    Props,
    Prop(Id),
    NewProp,
    More,
}

pub struct Args<'a> {
    pub columns: &'a mut Vec<Column>,
    pub view: &'a mut View,
    pub locked: &'a mut bool,
    pub n_views: usize,
    pub comp: Option<&'a Computed>,
    pub new_opt: &'a mut String,
    pub type_search: &'a mut String,
}

#[derive(Default)]
pub struct Out {
    pub changed: bool,
    pub act: Option<ViewAct>,
}

fn stack_id(view: Id) -> egui::Id {
    egui::Id::new(("vs-stack", view))
}

// ---------------- piezas ----------------

/// Fila del menú: icono, etiqueta, valor tenue y chevron.
fn item(
    ui: &mut Ui,
    icon: ImageSource<'static>,
    label: &str,
    value: &str,
    chevron: bool,
) -> egui::Response {
    let p = pal();
    let (rect, r) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::click());
    let t = theme::hover_t(ui, r.id, r.hovered());
    if t > 0.0 {
        ui.painter()
            .rect_filled(rect, 6.0, p.selected.gamma_multiply(t));
    }
    icons::paint(
        ui,
        icon,
        Rect::from_center_size(
            egui::pos2(rect.left() + 16.0, rect.center().y),
            Vec2::splat(15.0),
        ),
        p.muted,
    );
    ui.painter().text(
        egui::pos2(rect.left() + 34.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.5),
        p.text,
    );
    let mut x = rect.right() - 10.0;
    if chevron {
        icons::paint(
            ui,
            icons::chevron_right(),
            Rect::from_center_size(egui::pos2(x - 4.0, rect.center().y), Vec2::splat(14.0)),
            p.faint,
        );
        x -= 20.0;
    }
    if !value.is_empty() {
        ui.painter().text(
            egui::pos2(x, rect.center().y),
            Align2::RIGHT_CENTER,
            value,
            FontId::proportional(12.5),
            p.faint,
        );
    }
    r.on_hover_cursor(CursorIcon::PointingHand)
}

fn section(ui: &mut Ui, text: &str) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        ui.label(
            RichText::new(text)
                .size(11.5)
                .color(pal().muted)
                .family(theme::semibold()),
        );
    });
    ui.add_space(2.0);
}

/// Interruptor deslizante.
fn switch(ui: &mut Ui, on: &mut bool) -> bool {
    let p = pal();
    let (rect, r) = ui.allocate_exact_size(Vec2::new(34.0, 20.0), Sense::click());
    let mut changed = false;
    if r.clicked() {
        *on = !*on;
        changed = true;
    }
    let t = {
        let d = theme::anim_time(0.12);
        if d == 0.0 {
            *on as u8 as f32
        } else {
            ui.ctx().animate_bool_with_time(r.id, *on, d)
        }
    };
    let bg = p.border.lerp_to_gamma(p.accent, t);
    ui.painter().rect_filled(rect, 10.0, bg);
    let x = rect.left() + 10.0 + 14.0 * t;
    ui.painter()
        .circle_filled(egui::pos2(x, rect.center().y), 8.0, Color32::WHITE);
    changed
}

fn toggle_row(ui: &mut Ui, label: &str, on: &mut bool) -> bool {
    let p = pal();
    let mut changed = false;
    ui.allocate_ui_with_layout(
        Vec2::new(ui.available_width(), 30.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.add_space(8.0);
            ui.label(RichText::new(label).size(13.5).color(p.text));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(8.0);
                changed = switch(ui, on);
            });
        },
    );
    changed
}

/// Texto recortado con «…» para que quepa en `max` píxeles.
fn fit_text(ui: &Ui, text: &str, font: &FontId, max: f32) -> String {
    let w = |t: &str| {
        ui.fonts(|f| {
            f.layout_no_wrap(t.to_string(), font.clone(), Color32::WHITE)
                .size()
                .x
        })
    };
    if w(text) <= max {
        return text.to_string();
    }
    let mut chars: Vec<char> = text.chars().collect();
    while !chars.is_empty() {
        chars.pop();
        let t: String = chars.iter().collect::<String>() + "…";
        if w(&t) <= max {
            return t;
        }
    }
    "…".into()
}

/// Fila con un valor que se elige en un desplegable. El desplegable es un área propia (no un
/// popup de egui: solo cabe uno abierto y cerraría el panel de ajustes).
fn choice_row(ui: &mut Ui, id: egui::Id, label: &str, cur: &str, opts: &[&str]) -> Option<usize> {
    let p = pal();
    let (rect, r) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::click());
    if r.hovered() {
        ui.painter().rect_filled(rect, 6.0, p.hover);
    }
    let lf = FontId::proportional(13.5);
    let vf = FontId::proportional(12.5);
    let label_w = ui.fonts(|f| {
        f.layout_no_wrap(label.to_string(), lf.clone(), p.text)
            .size()
            .x
    });
    ui.painter().text(
        egui::pos2(rect.left() + 8.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        lf,
        p.text,
    );
    icons::paint(
        ui,
        icons::chevron_down(),
        Rect::from_center_size(
            egui::pos2(rect.right() - 12.0, rect.center().y),
            Vec2::splat(13.0),
        ),
        p.faint,
    );
    // El valor ocupa lo que sobra a la derecha; si no cabe, se recorta con «…».
    let room = (rect.width() - 8.0 - label_w - 12.0 - 26.0 - 8.0).max(24.0);
    let shown = fit_text(ui, cur, &vf, room);
    ui.painter().text(
        egui::pos2(rect.right() - 26.0, rect.center().y),
        Align2::RIGHT_CENTER,
        shown,
        vf,
        p.faint,
    );

    let open_id = id.with("open");
    let mut open: bool = ui.data(|d| d.get_temp(open_id)).unwrap_or(false);
    if r.clone()
        .on_hover_cursor(CursorIcon::PointingHand)
        .clicked()
    {
        open = !open;
    }
    let mut pick = None;
    if open {
        let area = egui::Area::new(id.with("drop"))
            .order(Order::Foreground)
            .fixed_pos(rect.left_bottom() + Vec2::new(0.0, 2.0))
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_min_width(rect.width().clamp(170.0, 230.0));
                    for (k, o) in opts.iter().enumerate() {
                        if ui.selectable_label(*o == cur, *o).clicked() {
                            pick = Some(k);
                        }
                    }
                });
            });
        let outside = ui.input(|i| i.pointer.any_click())
            && ui
                .input(|i| i.pointer.interact_pos())
                .is_some_and(|pp| !area.response.rect.contains(pp) && !rect.contains(pp));
        if pick.is_some() || outside || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            open = false;
        }
    }
    ui.data_mut(|d| d.insert_temp(open_id, open));
    pick
}

fn search_box(ui: &mut Ui, text: &mut String, hint: &str) {
    let p = pal();
    egui::Frame::new()
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(7)
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add(icons::img(icons::search(), 14.0, p.faint));
                ui.add(
                    egui::TextEdit::singleline(text)
                        .frame(false)
                        .hint_text(RichText::new(hint).color(p.faint))
                        .desired_width(f32::INFINITY),
                );
            });
        });
    ui.add_space(4.0);
}

/// Cabecera de página: atrás (si no es la raíz), título y cerrar.
fn header(ui: &mut Ui, title: &str, back: bool) -> (bool, bool) {
    let p = pal();
    let (mut b, mut c) = (false, false);
    ui.horizontal(|ui| {
        ui.set_height(26.0);
        if back {
            b = icons::button(ui, icons::arrow_left(), 14.0, p.muted).clicked();
        } else {
            ui.add_space(6.0);
        }
        ui.label(
            RichText::new(title)
                .size(13.0)
                .color(p.muted)
                .family(theme::semibold()),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            c = icons::button(ui, icons::x(), 14.0, p.muted).clicked();
        });
    });
    ui.add_space(4.0);
    (b, c)
}

// ---------------- botón + panel ----------------

/// Botón de la barra y panel desplegable.
pub fn button(ui: &mut Ui, a: Args) -> Out {
    let p = pal();
    let ctx = ui.ctx().clone();
    let pid = egui::Id::new(("view-settings", a.view.id));
    let open = ui.memory(|m| m.is_popup_open(pid));
    let resp = ui
        .scope(|ui| {
            let w = &mut ui.style_mut().visuals.widgets;
            for s in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
                s.bg_stroke = Stroke::NONE;
                s.corner_radius = egui::CornerRadius::same(6);
            }
            w.inactive.weak_bg_fill = Color32::TRANSPARENT;
            w.hovered.weak_bg_fill = p.selected;
            ui.spacing_mut().button_padding = Vec2::new(7.0, 7.0);
            ui.add(egui::Button::image(icons::img(
                icons::sliders(),
                15.0,
                if open { p.text } else { p.muted },
            )))
        })
        .inner
        .on_hover_text(tr("view_settings.view_settings"));
    if resp.clicked() {
        ui.memory_mut(|m| m.toggle_popup(pid));
    }
    let open = ui.memory(|m| m.is_popup_open(pid));
    let t = theme::pop_anim(&ctx, pid, open);
    let mut out = Out::default();
    if t <= 0.0 {
        return out;
    }
    let sid = stack_id(a.view.id);
    let mut stack: Vec<Page> = ctx.data(|d| d.get_temp(sid)).unwrap_or_default();
    if *a.locked {
        stack.clear();
    }
    let page = stack.last().cloned().unwrap_or(Page::Root);
    let mut nav: Option<Nav> = None;

    let pos = resp.rect.right_bottom() + Vec2::new(4.0, 6.0 + (1.0 - t) * -6.0);
    let screen_h = ctx.screen_rect().height();
    let area = egui::Area::new(pid.with("area"))
        .order(Order::Foreground)
        .pivot(Align2::RIGHT_TOP)
        .fixed_pos(pos)
        .show(&ctx, |ui| {
            ui.set_opacity(t);
            egui::Frame::new()
                .fill(p.card)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(12)
                .shadow(egui::Shadow {
                    offset: [0, 10],
                    blur: 32,
                    spread: 0,
                    color: Color32::from_black_alpha(60),
                })
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    body(ui, &page, a, &mut out, &mut nav, screen_h);
                });
        });

    match nav {
        Some(Nav::Push(pg)) => stack.push(pg),
        Some(Nav::Back) => {
            stack.pop();
        }
        Some(Nav::Close) => {
            ui.memory_mut(|m| m.close_popup());
            stack.clear();
        }
        None => {}
    }
    ctx.data_mut(|d| d.insert_temp(sid, stack));

    let area_rect = area.response.rect;
    let clicked_out = ctx.input(|i| i.pointer.any_click())
        && ctx.input(|i| i.pointer.interact_pos()).is_some_and(|pp| {
            !resp.rect.contains(pp)
                && !area_rect.contains(pp)
                && ctx
                    .layer_id_at(pp)
                    .is_none_or(|l| matches!(l.order, Order::Background | Order::Middle))
        });
    if open && (clicked_out || ctx.input(|i| i.key_pressed(egui::Key::Escape))) {
        ui.memory_mut(|m| m.close_popup());
    }
    if matches!(
        out.act,
        Some(ViewAct::Duplicate | ViewAct::Delete | ViewAct::Retype(_))
    ) && !matches!(out.act, Some(ViewAct::Retype(_)))
    {
        ui.memory_mut(|m| m.close_popup());
    }
    out
}

enum Nav {
    Push(Page),
    Back,
    Close,
}

fn body(ui: &mut Ui, page: &Page, a: Args, out: &mut Out, nav: &mut Option<Nav>, screen_h: f32) {
    let p = pal();
    let Args {
        columns,
        view,
        locked,
        n_views,
        comp,
        new_opt,
        type_search,
    } = a;
    let title = match page {
        Page::Root => tr("view_settings.view_settings"),
        Page::Layout => tr("view_settings.layout"),
        Page::Visibility => tr("view_settings.property_visibility"),
        Page::Filter => tr("view_settings.filter"),
        Page::Sort => tr("view_settings.sort"),
        Page::Group => match view.kind {
            ViewKind::Calendar | ViewKind::Timeline => tr("view_settings.dates"),
            _ => tr("view_settings.group"),
        },
        Page::Color => tr("view_settings.conditional_color"),
        Page::Props | Page::NewProp => tr("view_settings.properties"),
        Page::Prop(_) => tr("view_settings.property"),
        Page::More => tr("view_settings.more_settings"),
    };
    let width = match page {
        Page::Filter => 440.0,
        Page::Sort | Page::Color | Page::Prop(_) => 340.0,
        _ => 292.0,
    };
    ui.set_width(width);
    let (back, close) = header(ui, title, *page != Page::Root);
    if back {
        *nav = Some(Nav::Back);
    }
    if close {
        *nav = Some(Nav::Close);
    }
    let max_h = (screen_h - 140.0).clamp(260.0, 620.0);
    let search_id = egui::Id::new(("vs-search", view.id));
    let mut search: String = ui.data(|d| d.get_temp(search_id)).unwrap_or_default();
    let infos: Vec<ColInfo> = columns
        .iter()
        .map(|c| (c.id, c.name.clone(), c.kind, c.relation))
        .collect();

    let scrolls = matches!(
        page,
        Page::Visibility | Page::Props | Page::Prop(_) | Page::Color | Page::NewProp
    );
    let mut run = |ui: &mut Ui| match page {
        Page::Root => {
            ui.add_enabled_ui(!*locked, |ui| {
                // Nombre de la vista.
                egui::Frame::new()
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(7)
                    .inner_margin(egui::Margin::symmetric(8, 4))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.add(icons::img(view_svg(view.kind), 15.0, p.muted));
                            out.changed |= ui
                                .add(
                                    egui::TextEdit::singleline(&mut view.name)
                                        .frame(false)
                                        .desired_width(f32::INFINITY),
                                )
                                .changed();
                        });
                    });
                ui.add_space(4.0);
                let shown = columns
                    .iter()
                    .skip(1)
                    .filter(|c| !view.hidden.contains(&c.id))
                    .count()
                    + 1;
                if item(
                    ui,
                    view_svg(view.kind),
                    tr("view_settings.layout"),
                    view.kind.label(),
                    true,
                )
                .clicked()
                {
                    *nav = Some(Nav::Push(Page::Layout));
                }
                if item(
                    ui,
                    icons::eye(),
                    tr("view_settings.property_visibility"),
                    &shown.to_string(),
                    true,
                )
                .clicked()
                {
                    *nav = Some(Nav::Push(Page::Visibility));
                }
                let nf = view.filters.len();
                if item(
                    ui,
                    icons::list_filter(),
                    tr("view_settings.filter"),
                    &if nf > 0 {
                        nf.to_string()
                    } else {
                        String::new()
                    },
                    true,
                )
                .clicked()
                {
                    *nav = Some(Nav::Push(Page::Filter));
                }
                let ns = view.sorts.len();
                if item(
                    ui,
                    icons::sort(),
                    tr("view_settings.sort"),
                    &if ns > 0 {
                        ns.to_string()
                    } else {
                        String::new()
                    },
                    true,
                )
                .clicked()
                {
                    *nav = Some(Nav::Push(Page::Sort));
                }
                let group_label = match view.kind {
                    ViewKind::Board | ViewKind::Chart | ViewKind::Dashboard => {
                        Some(tr("view_settings.group"))
                    }
                    ViewKind::Calendar | ViewKind::Timeline => Some(tr("view_settings.dates")),
                    _ => None,
                };
                if let Some(l) = group_label
                    && item(ui, icons::layout_grid(), l, "", true).clicked()
                {
                    *nav = Some(Nav::Push(Page::Group));
                }
                let nc = view.colors.len();
                if item(
                    ui,
                    icons::paint_roller(),
                    tr("view_settings.conditional_color"),
                    &if nc > 0 {
                        nc.to_string()
                    } else {
                        String::new()
                    },
                    true,
                )
                .clicked()
                {
                    *nav = Some(Nav::Push(Page::Color));
                }
                ui.add_space(4.0);
                ui.separator();
                section(ui, tr("view_settings.data_source_settings"));
                if item(
                    ui,
                    icons::list(),
                    tr("view_settings.edit_properties"),
                    "",
                    true,
                )
                .clicked()
                {
                    *nav = Some(Nav::Push(Page::Props));
                }
                if item(
                    ui,
                    icons::more(),
                    tr("view_settings.more_settings"),
                    "",
                    true,
                )
                .clicked()
                {
                    *nav = Some(Nav::Push(Page::More));
                }
            });
            ui.add_space(4.0);
            ui.separator();
            ui.add_space(2.0);
            let mut lock = *locked;
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                icons::paint(
                    ui,
                    if lock { icons::lock() } else { icons::unlock() },
                    Rect::from_min_size(ui.cursor().min + Vec2::new(0.0, 7.0), Vec2::splat(15.0)),
                    p.muted,
                );
                ui.add_space(26.0);
                ui.label(RichText::new(tr("view_settings.lock_views")).size(13.5));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(8.0);
                    if switch(ui, &mut lock) {
                        *locked = lock;
                        out.changed = true;
                    }
                });
            });
        }
        Page::Layout => {
            layout_page(ui, view, out);
        }
        Page::Visibility => {
            search_box(ui, &mut search, tr("view_settings.search_for_a_property"));
            let q = search.trim().to_lowercase();
            let matches = |c: &Column| q.is_empty() || c.name.to_lowercase().contains(&q);
            let vis_ids: Vec<Id> = columns
                .iter()
                .skip(1)
                .filter(|c| !view.hidden.contains(&c.id) && matches(c))
                .map(|c| c.id)
                .collect();
            let hid_ids: Vec<Id> = columns
                .iter()
                .skip(1)
                .filter(|c| view.hidden.contains(&c.id) && matches(c))
                .map(|c| c.id)
                .collect();
            let kind_word = if view.kind == ViewKind::Table {
                tr("view_settings.the_table")
            } else {
                tr("view_settings.the_view")
            };
            let ren_id = egui::Id::new("vs-rename");
            let mut ren: Option<(Id, String)> = ui.data(|d| d.get_temp(ren_id));
            let mut commit: Option<(Id, String)> = None;
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(
                    RichText::new(crate::i18n::tr_args(
                        "view_settings.shown_in",
                        &[("kind_word", kind_word.to_string())],
                    ))
                    .size(11.5)
                    .color(p.muted)
                    .family(theme::semibold()),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if !vis_ids.is_empty()
                        && ui
                            .add(
                                egui::Button::new(
                                    RichText::new(tr("view_settings.hide_all"))
                                        .size(12.0)
                                        .color(p.accent),
                                )
                                .frame(false),
                            )
                            .clicked()
                    {
                        view.hidden.extend(vis_ids.iter().copied());
                        out.changed = true;
                    }
                });
            });
            if let Some(c) = columns.first().filter(|c| matches(c)) {
                vis_row(ui, c, true, true, view, out, &mut ren, &mut commit);
            }
            for id in &vis_ids {
                if let Some(c) = columns.iter().find(|c| c.id == *id) {
                    vis_row(ui, c, true, false, view, out, &mut ren, &mut commit);
                }
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(
                    RichText::new(crate::i18n::tr_args(
                        "view_settings.hidden_in",
                        &[("kind_word", kind_word.to_string())],
                    ))
                    .size(11.5)
                    .color(p.muted)
                    .family(theme::semibold()),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if !hid_ids.is_empty()
                        && ui
                            .add(
                                egui::Button::new(
                                    RichText::new(tr("view_settings.show_all"))
                                        .size(12.0)
                                        .color(p.accent),
                                )
                                .frame(false),
                            )
                            .clicked()
                    {
                        view.hidden.retain(|h| !hid_ids.contains(h));
                        out.changed = true;
                    }
                });
            });
            for id in &hid_ids {
                if let Some(c) = columns.iter().find(|c| c.id == *id) {
                    vis_row(ui, c, false, false, view, out, &mut ren, &mut commit);
                }
            }
            if hid_ids.is_empty() {
                ui.label(
                    RichText::new(tr("view_settings.none_hidden"))
                        .size(12.0)
                        .color(p.faint),
                );
            }
            if let Some((id, name)) = commit
                && let Some(c) = columns.iter_mut().find(|c| c.id == id)
                && c.name != name
            {
                c.name = name;
                out.changed = true;
            }
            ui.data_mut(|d| match ren {
                Some(v) => d.insert_temp(ren_id, v),
                None => d.remove::<(Id, String)>(ren_id),
            });
        }
        Page::Filter => out.changed |= filter_editor(ui, columns, view),
        Page::Sort => out.changed |= sort_editor(ui, columns, view),
        Page::Group => out.changed |= group_editor(ui, columns, view),
        Page::Color => color_page(ui, columns, view, out),
        Page::Props => {
            search_box(ui, &mut search, tr("view_settings.search_for_a_property"));
            let q = search.trim().to_lowercase();
            let list: Vec<(Id, String, ColumnKind)> = columns
                .iter()
                .filter(|c| q.is_empty() || c.name.to_lowercase().contains(&q))
                .map(|c| (c.id, c.name.clone(), c.kind))
                .collect();
            for (id, name, kind) in list {
                if item(ui, kind_svg(kind), &name, "", true).clicked() {
                    if kind == ColumnKind::Formula && columns.first().map(|c| c.id) != Some(id) {
                        crate::formula_ui::request_open(ui.ctx(), id);
                        *nav = Some(Nav::Close);
                    } else {
                        *nav = Some(Nav::Push(Page::Prop(id)));
                    }
                }
            }
            ui.add_space(4.0);
            ui.separator();
            if item(
                ui,
                icons::plus(),
                tr("view_settings.new_property"),
                "",
                false,
            )
            .clicked()
            {
                *nav = Some(Nav::Push(Page::NewProp));
            }
        }
        Page::NewProp => {
            if let Some((k, name)) = db_props::type_picker(ui, None, type_search) {
                out.act = Some(ViewAct::AddCol(k, name));
                out.changed = true;
                *nav = Some(Nav::Back);
            }
        }
        Page::Prop(id) => {
            let first = columns.first().map(|c| c.id);
            let Some(ci) = columns.iter().position(|c| c.id == *id) else {
                *nav = Some(Nav::Back);
                return;
            };
            let mut ops: Vec<ColOp> = vec![];
            let mut changed = false;
            column_menu(
                ui,
                &mut columns[ci],
                first == Some(*id),
                &mut ops,
                (new_opt, type_search),
                &infos,
                comp,
                &mut changed,
            );
            out.changed |= changed;
            if !ops.is_empty() {
                if ops.iter().any(|o| matches!(o, ColOp::Delete(_))) {
                    *nav = Some(Nav::Back);
                }
                out.act = Some(ViewAct::Cols(ops));
                out.changed = true;
            }
        }
        Page::More => {
            if item(
                ui,
                icons::copy_plus(),
                tr("view_settings.duplicate_view"),
                "",
                false,
            )
            .clicked()
            {
                out.act = Some(ViewAct::Duplicate);
                out.changed = true;
            }
            ui.add_enabled_ui(n_views > 1, |ui| {
                let (rect, r) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::click());
                if r.hovered() {
                    ui.painter()
                        .rect_filled(rect, 6.0, p.danger.gamma_multiply(0.12));
                }
                icons::paint(
                    ui,
                    icons::trash(),
                    Rect::from_center_size(
                        egui::pos2(rect.left() + 16.0, rect.center().y),
                        Vec2::splat(15.0),
                    ),
                    p.danger,
                );
                ui.painter().text(
                    egui::pos2(rect.left() + 34.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    tr("view_settings.delete_view"),
                    FontId::proportional(13.5),
                    p.danger,
                );
                if r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    out.act = Some(ViewAct::Delete);
                    out.changed = true;
                }
            });
            if n_views <= 1 {
                ui.label(
                    RichText::new(tr("view_settings.at_least_one_view_must"))
                        .size(12.0)
                        .color(p.faint),
                );
            }
        }
    };
    if scrolls {
        egui::ScrollArea::vertical()
            .id_salt(("vs-scroll", page_key(page)))
            .max_height(max_h)
            .auto_shrink([true, true])
            .show(ui, run);
    } else {
        run(ui);
    }
    ui.data_mut(|d| d.insert_temp(search_id, search));
}

fn page_key(p: &Page) -> u8 {
    match p {
        Page::Root => 0,
        Page::Layout => 1,
        Page::Visibility => 2,
        Page::Filter => 3,
        Page::Sort => 4,
        Page::Group => 5,
        Page::Color => 6,
        Page::Props => 7,
        Page::Prop(_) => 8,
        Page::NewProp => 9,
        Page::More => 10,
    }
}

#[allow(clippy::too_many_arguments)]
fn vis_row(
    ui: &mut Ui,
    c: &Column,
    visible: bool,
    is_title: bool,
    view: &mut View,
    out: &mut Out,
    ren: &mut Option<(Id, String)>,
    commit: &mut Option<(Id, String)>,
) {
    let p = pal();
    let (rect, r) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 28.0), Sense::click());
    let hovered = ui.rect_contains_pointer(rect);
    if hovered {
        ui.painter().rect_filled(rect, 6.0, p.hover);
    }
    db_props::paint_col_icon(
        ui,
        egui::pos2(rect.left() + 16.0, rect.center().y),
        c,
        14.0,
        p.muted,
    );
    let eye = Rect::from_center_size(
        egui::pos2(rect.right() - 14.0, rect.center().y),
        Vec2::splat(14.0),
    );
    let editing = ren.as_ref().is_some_and(|(id, _)| *id == c.id);
    if editing {
        let name = &mut ren.as_mut().unwrap().1;
        let field = Rect::from_min_max(
            egui::pos2(rect.left() + 30.0, rect.top() + 2.0),
            egui::pos2(rect.right() - 54.0, rect.bottom() - 2.0),
        );
        let te = ui.put(
            field,
            egui::TextEdit::singleline(name)
                .font(FontId::proportional(13.5))
                .desired_width(field.width()),
        );
        if !te.has_focus() && !te.lost_focus() {
            te.request_focus();
        }
        let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
        let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
        if esc {
            *ren = None;
        } else if enter || te.lost_focus() {
            let n = name.trim().to_string();
            if !n.is_empty() {
                *commit = Some((c.id, n));
            }
            *ren = None;
        }
        return;
    }
    ui.painter().text(
        egui::pos2(rect.left() + 34.0, rect.center().y),
        Align2::LEFT_CENTER,
        &c.name,
        FontId::proportional(13.5),
        if visible { p.text } else { p.muted },
    );
    // Lápiz al pasar el ratón: cambiar el nombre.
    let pen = Rect::from_center_size(
        egui::pos2(rect.right() - 38.0, rect.center().y),
        Vec2::splat(18.0),
    );
    let pr = ui.interact(pen, egui::Id::new(("vs-pen", c.id)), Sense::click());
    if hovered {
        icons::paint(
            ui,
            icons::pen(),
            Rect::from_center_size(pen.center(), Vec2::splat(13.0)),
            if pr.hovered() { p.text } else { p.faint },
        );
    }
    icons::paint(
        ui,
        if visible {
            icons::eye()
        } else {
            icons::eye_off()
        },
        eye,
        if is_title {
            p.faint.gamma_multiply(0.6)
        } else if visible {
            p.muted
        } else {
            p.faint
        },
    );
    let mut start = pr
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(tr("view_settings.rename"))
        .clicked();
    r.context_menu(|ui| {
        if ui.button(tr("view_settings.rename")).clicked() {
            start = true;
            ui.close_menu();
        }
    });
    if r.double_clicked() {
        start = true;
    }
    if start {
        *ren = Some((c.id, c.name.clone()));
        return;
    }
    // El título no se puede ocultar.
    if !is_title && r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
        if visible {
            view.hidden.push(c.id);
        } else {
            view.hidden.retain(|h| *h != c.id);
        }
        out.changed = true;
    }
}

fn layout_page(ui: &mut Ui, view: &mut View, out: &mut Out) {
    let p = pal();
    egui::Grid::new("vs-layout-grid")
        .spacing([6.0, 6.0])
        .show(ui, |ui| {
            for (k, kind) in ViewKind::ALL.iter().enumerate() {
                let (rect, r) = ui.allocate_exact_size(Vec2::new(88.0, 62.0), Sense::click());
                let on = view.kind == *kind;
                let fill = if r.hovered() {
                    p.selected
                } else {
                    p.sidebar.gamma_multiply(0.6)
                };
                ui.painter().rect_filled(rect, 8.0, fill);
                if on {
                    ui.painter().rect_stroke(
                        rect,
                        8.0,
                        Stroke::new(1.5, p.accent),
                        egui::StrokeKind::Inside,
                    );
                }
                icons::paint(
                    ui,
                    view_svg(*kind),
                    Rect::from_center_size(rect.center() - Vec2::new(0.0, 9.0), Vec2::splat(19.0)),
                    if on { p.accent } else { p.muted },
                );
                ui.painter().text(
                    rect.center() + Vec2::new(0.0, 16.0),
                    Align2::CENTER_CENTER,
                    kind.label(),
                    FontId::proportional(12.0),
                    if on { p.accent } else { p.text },
                );
                if r.on_hover_cursor(CursorIcon::PointingHand).clicked() && !on {
                    out.act = Some(ViewAct::Retype(*kind));
                    out.changed = true;
                }
                if k % 3 == 2 {
                    ui.end_row();
                }
            }
        });
    ui.add_space(8.0);
    let mut show_title = !view.hide_title;
    if toggle_row(ui, tr("view_settings.show_source_title"), &mut show_title) {
        view.hide_title = !show_title;
        out.changed = true;
    }
    if view.kind == ViewKind::Table {
        out.changed |= toggle_row(
            ui,
            tr("view_settings.show_vertical_lines"),
            &mut view.v_lines,
        );
        // «Ajustar todo el contenido»: activarlo ajusta todas; desactivarlo, ninguna.
        let mut all = view.wrap_all;
        if toggle_row(ui, tr("view_settings.wrap_all"), &mut all) {
            view.wrap_all = all;
            if !all {
                view.wrap_cols.clear();
            }
            out.changed = true;
        }
    }
    let mut show_icon = !view.hide_icon;
    if toggle_row(ui, tr("view_settings.show_page_icon"), &mut show_icon) {
        view.hide_icon = !show_icon;
        out.changed = true;
    }
    let open_cur = if view.open_full {
        tr("view_settings.full_page")
    } else {
        tr("view_settings.center_preview")
    };
    if let Some(k) = choice_row(
        ui,
        egui::Id::new(("vs-open", view.id)),
        tr("view_settings.open_pages_in"),
        open_cur,
        &[
            tr("view_settings.center_preview"),
            tr("view_settings.full_page"),
        ],
    ) {
        view.open_full = k == 1;
        out.changed = true;
    }
    let limits = [0u32, 25, 50, 100, 250];
    let cur = if view.limit == 0 {
        tr("view_settings.all").to_string()
    } else {
        view.limit.to_string()
    };
    let names: Vec<String> = limits
        .iter()
        .map(|l| {
            if *l == 0 {
                tr("view_settings.all").into()
            } else {
                l.to_string()
            }
        })
        .collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    if let Some(k) = choice_row(
        ui,
        egui::Id::new(("vs-limit", view.id)),
        tr("view_settings.load_limit"),
        &cur,
        &refs,
    ) {
        view.limit = limits[k];
        out.changed = true;
    }
    // Tarjetas (galería y tablero): vista previa y, en la galería, tamaño.
    if matches!(view.kind, ViewKind::Gallery | ViewKind::Board) {
        ui.add(egui::Separator::default().spacing(8.0));
        let prev = [
            tr("view_settings.preview_cover"),
            tr("view_settings.preview_none"),
        ];
        if let Some(k) = choice_row(
            ui,
            egui::Id::new(("vs-preview", view.id)),
            tr("view_settings.card_preview"),
            prev[(view.card_preview as usize).min(1)],
            &prev,
        ) {
            view.card_preview = k as u8;
            out.changed = true;
        }
        if view.kind == ViewKind::Gallery {
            let sizes = [
                tr("view_settings.size_small"),
                tr("view_settings.size_medium"),
                tr("view_settings.size_large"),
            ];
            if let Some(k) = choice_row(
                ui,
                egui::Id::new(("vs-card-size", view.id)),
                tr("view_settings.card_size"),
                sizes[(view.card_size as usize).min(2)],
                &sizes,
            ) {
                view.card_size = k as u8;
                out.changed = true;
            }
        }
    }
}

fn color_page(ui: &mut Ui, columns: &[Column], view: &mut View, out: &mut Out) {
    let p = pal();
    if view.colors.is_empty() {
        egui::Frame::new()
            .fill(p.sidebar.gamma_multiply(0.7))
            .corner_radius(8)
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                for (k, c) in [4u8, 4, 3, 8].iter().enumerate() {
                    let (bg, _) = theme::tag_colors(*c);
                    let (r, _) = ui
                        .allocate_exact_size(Vec2::new(ui.available_width(), 14.0), Sense::hover());
                    ui.painter().rect_filled(
                        r,
                        3.0,
                        bg.gamma_multiply(if k == 1 { 0.5 } else { 1.0 }),
                    );
                    ui.add_space(3.0);
                }
            });
        ui.add_space(8.0);
        ui.label(
            RichText::new(tr("view_settings.customize_row_colors_to_tell"))
                .size(12.5)
                .color(p.muted),
        );
        ui.add_space(8.0);
    }
    let mut remove = None;
    for (k, rule) in view.colors.iter_mut().enumerate() {
        egui::Frame::new()
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(8)
            .inner_margin(egui::Margin::same(8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(tr("view_settings.if"))
                            .size(12.5)
                            .color(p.muted),
                    );
                    out.changed |= col_menu(ui, columns, &mut rule.filter.col);
                    ui.menu_button(rule.filter.op.label(), |ui| {
                        for op in FilterOp::ALL {
                            if ui
                                .selectable_label(rule.filter.op == op, op.label())
                                .clicked()
                            {
                                rule.filter.op = op;
                                out.changed = true;
                                ui.close_menu();
                            }
                        }
                    });
                    if rule.filter.op.needs_value() {
                        out.changed |= ui
                            .add(
                                egui::TextEdit::singleline(&mut rule.filter.value)
                                    .desired_width(90.0)
                                    .hint_text(tr("view_settings.value")),
                            )
                            .changed();
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(tr("view_settings.paint"))
                            .size(12.5)
                            .color(p.muted),
                    );
                    for c in 0..9u8 {
                        let (rect, r) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
                        ui.painter()
                            .circle_filled(rect.center(), 7.0, theme::tag_solid(c));
                        if rule.color == c {
                            ui.painter().circle_stroke(
                                rect.center(),
                                9.0,
                                Stroke::new(1.5, p.text),
                            );
                        }
                        if r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                            rule.color = c;
                            out.changed = true;
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icons::button(ui, icons::trash(), 13.0, p.muted)
                            .on_hover_text(tr("view_settings.remove_rule"))
                            .clicked()
                        {
                            remove = Some(k);
                        }
                    });
                });
            });
        ui.add_space(4.0);
    }
    if let Some(k) = remove {
        view.colors.remove(k);
        out.changed = true;
    }
    let (rect, r) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 32.0), Sense::click());
    let blue = Color32::from_rgb(0x23, 0x83, 0xE2);
    ui.painter().rect_filled(
        rect,
        7.0,
        if r.hovered() {
            blue.gamma_multiply(0.88)
        } else {
            blue
        },
    );
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        tr("view_settings.new_color_rule"),
        FontId::new(13.0, theme::semibold()),
        Color32::WHITE,
    );
    if r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
        let col = columns
            .iter()
            .find(|c| c.kind.has_options() && !c.options.is_empty())
            .or(columns.first());
        if let Some(col) = col {
            let value = col
                .options
                .first()
                .map(|o| o.name.clone())
                .unwrap_or_default();
            view.colors.push(ColorRule {
                filter: Filter {
                    col: col.id,
                    op: if value.is_empty() {
                        FilterOp::NotEmpty
                    } else {
                        FilterOp::Eq
                    },
                    value,
                },
                color: 4,
            });
            out.changed = true;
        }
    }
}

/// Para las capturas de prueba: abre el panel en la página indicada.
pub fn shot_open(ctx: &egui::Context, view: Id, page: &str) {
    let pg = match page {
        "layout" => Some(Page::Layout),
        "vis" => Some(Page::Visibility),
        "filter" => Some(Page::Filter),
        "sort" => Some(Page::Sort),
        "group" => Some(Page::Group),
        "color" => Some(Page::Color),
        "props" => Some(Page::Props),
        "more" => Some(Page::More),
        _ => None,
    };
    ctx.data_mut(|d| d.insert_temp(stack_id(view), pg.into_iter().collect::<Vec<Page>>()));
    ctx.memory_mut(|m| m.open_popup(egui::Id::new(("view-settings", view))));
}
