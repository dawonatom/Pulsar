//! Página de nota: barra de migas, portada (galería/subir/enlace/Unsplash, reposicionar,
//! zoom y altura), icono, título, editor y subpáginas. Mismo diseño que la versión React.

use crate::database::DbUi;
use crate::editor::{self, EditorState, Env};
use crate::emoji;
use crate::i18n::tr;
use crate::icons;
use crate::theme::{self, pal};
use eframe::egui::{
    self, Align2, CursorIcon, FontId, Layout, Rect, RichText, Sense, Stroke, Ui, Vec2,
};
use pulsar_core::{Cover, FontStyle, Id, Workspace};
use std::collections::HashMap;

pub enum PageAction {
    Open(Id),
    Home,
    NewChild(Id),
    Duplicate(Id),
    /// Exportar la página (con sus subpáginas) a un `.pws` para compartir.
    Export(Id),
    /// Abrir la página HTML en su ventana encerrada.
    OpenHtml(Id),
    /// Convertir una página vacía en página HTML (no tiene vuelta).
    ToHtml(Id),
    /// Guardar la página como plantilla en la carpeta de plantillas.
    SaveTemplate(Id),
    Trash(Id),
    Restore(Id),
    DeleteForever(Id),
    MoveTo(Id, Option<Id>),
    PickCover(Id),
    CoverUrl(Id, String),
    DbChanged(Id),
    Editor(Id, editor::Action),
}

#[derive(Default)]
pub struct PageUi {
    repositioning: Option<Id>,
    overflow: Vec2,
    cover_tab: u8,
    link: String,
}

/// Las mismas texturas de la galería anterior (Unsplash).
pub const TEXTURES: [&str; 6] = [
    "https://images.unsplash.com/photo-1550684848-fac1c5b4e853",
    "https://images.unsplash.com/photo-1579546929518-9e396f3cc809",
    "https://images.unsplash.com/photo-1557672172-298e090bd0f1",
    "https://images.unsplash.com/photo-1558591710-4b4a1ae0f04d",
    "https://images.unsplash.com/photo-1618005182384-a83a8bd57fbe",
    "https://images.unsplash.com/photo-1604076913837-52ab5629fba9",
];

const EMOJI_GROUPS: [(&str, &str); 5] = [
    ("page.frequent", "📄🚀📝✅💡🗂🎯🔥⭐📌"),
    (
        "page.objects",
        "📁📂📋📊📈📉🗒📓📔📒📃📑🗃🗄🗑🔒🔓🔑🔐🔨⚙🔧🔩💻🖥🖨⌨🖱📱📡",
    ),
    (
        "page.symbols",
        "✅❌⚠💬💭🗨📣🔔🔕💡🔦🕯🏷🎫🎟📌📍🗺🧭⭐🌟✨💫🎉🎊🎈🎯🏆🥇",
    ),
    ("page.nature", "🌱🌿🍃🌳🌲🌵🌺🌸🌼🌻🌞🌝🌙⭐🌈⚡🔥❄🌊🌪"),
    ("page.people", "👤👥🧑👩👨🤝👋💪🧠👀❤💙💚💛🧡💜🖤🤍🙌👍"),
];

/// Selector de emojis (a color, por grupos). Devuelve el emoji elegido.
pub fn emoji_grid(ui: &mut Ui) -> Option<String> {
    crate::iconset::picker(ui, true)
}

#[allow(dead_code)]
fn emoji_grid_old(ui: &mut Ui) -> Option<String> {
    let p = pal();
    let mut out = None;
    ui.set_width(320.0);
    egui::ScrollArea::vertical()
        .max_height(300.0)
        .show(ui, |ui| {
            for (name, set) in EMOJI_GROUPS {
                ui.label(theme::section_label(tr(name)));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(2.0);
                    for c in set.chars() {
                        let s = c.to_string();
                        if emoji::icon(ui, &s, 20.0, Sense::click()).clicked() {
                            out = Some(s);
                        }
                    }
                });
                ui.add_space(6.0);
            }
        });
    let _ = p;
    out
}

fn tab(ui: &mut Ui, label: &str, active: bool) -> bool {
    let p = pal();
    let font = FontId::new(13.5, theme::medium());
    let galley =
        ui.painter()
            .layout_no_wrap(label.into(), font, if active { p.text } else { p.muted });
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(galley.size().x + 24.0, 36.0), Sense::click());
    let color = if active || resp.hovered() {
        p.text
    } else {
        p.muted
    };
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::new(13.5, theme::medium()),
        color,
    );
    if active {
        ui.painter().hline(
            rect.x_range(),
            rect.bottom() - 1.0,
            Stroke::new(2.0, p.text),
        );
    }
    resp.clicked()
}

fn swatch(ui: &mut Ui, w: f32, paint: impl FnOnce(&Ui, Rect)) -> egui::Response {
    let p = pal();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 64.0), Sense::click());
    paint(ui, rect);
    ui.painter().rect_stroke(
        rect,
        6.0,
        Stroke::new(1.0, p.border),
        egui::StrokeKind::Inside,
    );
    if resp.hovered() {
        ui.painter().rect_stroke(
            rect.expand(2.0),
            7.0,
            Stroke::new(2.0, p.text),
            egui::StrokeKind::Outside,
        );
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// Selector de portada con pestañas Galería / Subir / Enlace / Unsplash.
fn cover_picker(
    ui: &mut Ui,
    pui: &mut PageUi,
    cover: &mut Option<Cover>,
    id: Id,
    out: &mut Vec<PageAction>,
    changed: &mut bool,
) {
    let p = pal();
    ui.set_width(480.0);
    let mut close = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for (k, label) in [
            tr("page.gallery"),
            tr("page.upload"),
            tr("page.link"),
            "Unsplash",
        ]
        .iter()
        .enumerate()
        {
            if tab(ui, label, pui.cover_tab == k as u8) {
                pui.cover_tab = k as u8;
            }
        }
        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
            if cover.is_some()
                && ui
                    .add(
                        egui::Button::new(
                            RichText::new(tr("page.remove"))
                                .color(p.muted)
                                .family(theme::medium()),
                        )
                        .frame(false),
                    )
                    .clicked()
            {
                *cover = None;
                *changed = true;
                close = true;
            }
        });
    });
    ui.add(egui::Separator::default().spacing(0.0));
    ui.add_space(10.0);
    let w = (480.0 - 3.0 * 8.0) / 4.0;
    egui::ScrollArea::vertical()
        .max_height(340.0)
        .show(ui, |ui| match pui.cover_tab {
            0 => {
                ui.label(
                    RichText::new(tr("page.color_and_gradient"))
                        .size(12.0)
                        .color(p.muted)
                        .family(theme::medium()),
                );
                ui.add_space(4.0);
                egui::Grid::new("gradients")
                    .spacing([8.0, 8.0])
                    .show(ui, |ui| {
                        for k in 0..theme::GRADIENTS.len() {
                            if swatch(ui, w, |ui, r| {
                                theme::paint_gradient(ui.painter(), r, k as u8)
                            })
                            .clicked()
                            {
                                *cover = Some(Cover::Gradient(k as u8));
                                *changed = true;
                                close = true;
                            }
                            if k % 4 == 3 {
                                ui.end_row();
                            }
                        }
                    });
                ui.add_space(12.0);
                ui.label(
                    RichText::new("Texturelabs")
                        .size(12.0)
                        .color(p.muted)
                        .family(theme::medium()),
                );
                ui.add_space(4.0);
                egui::Grid::new("textures")
                    .spacing([8.0, 8.0])
                    .show(ui, |ui| {
                        for (k, url) in TEXTURES.iter().enumerate() {
                            let thumb = format!("{url}?w=400&q=60");
                            let r = swatch(ui, w, |ui, r| {
                                egui::Image::new(thumb)
                                    .corner_radius(6)
                                    .fit_to_exact_size(r.size())
                                    .maintain_aspect_ratio(false)
                                    .show_loading_spinner(true)
                                    .paint_at(ui, r);
                            });
                            if r.clicked() {
                                out.push(PageAction::CoverUrl(id, format!("{url}?w=1500&q=80")));
                                close = true;
                            }
                            if k % 4 == 3 {
                                ui.end_row();
                            }
                        }
                    });
            }
            1 => {
                ui.add_space(10.0);
                let (rect, resp) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 150.0), Sense::click());
                ui.painter().rect(
                    rect,
                    8.0,
                    if resp.hovered() { p.selected } else { p.hover },
                    Stroke::new(1.0, p.border),
                    egui::StrokeKind::Inside,
                );
                icons::paint(
                    ui,
                    icons::upload(),
                    Rect::from_center_size(rect.center() - Vec2::new(0.0, 26.0), Vec2::splat(24.0)),
                    if resp.hovered() { p.text } else { p.muted },
                );
                ui.painter().text(
                    rect.center() + Vec2::new(0.0, 6.0),
                    Align2::CENTER_CENTER,
                    tr("page.upload_file"),
                    FontId::new(14.0, theme::medium()),
                    p.text,
                );
                ui.painter().text(
                    rect.center() + Vec2::new(0.0, 28.0),
                    Align2::CENTER_CENTER,
                    tr("page.images_wider_than_1500_px"),
                    FontId::proportional(12.0),
                    p.muted,
                );
                if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    out.push(PageAction::PickCover(id));
                    close = true;
                }
            }
            2 => {
                ui.add_space(6.0);
                let r = ui.add(
                    egui::TextEdit::singleline(&mut pui.link)
                        .hint_text(tr("page.paste_an_image_link"))
                        .desired_width(f32::INFINITY)
                        .margin(egui::Margin::symmetric(10, 8)),
                );
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                ui.add_space(8.0);
                let ok = pui.link.trim().starts_with("http");
                let b = ui.add_enabled_ui(ok, |ui| {
                    ui.add_sized(
                        [ui.available_width(), 36.0],
                        egui::Button::new(
                            RichText::new(tr("page.submit"))
                                .color(p.primary_fg)
                                .family(theme::medium()),
                        )
                        .fill(p.primary),
                    )
                });
                if ok && (b.inner.clicked() || enter) {
                    out.push(PageAction::CoverUrl(id, pui.link.trim().to_string()));
                    pui.link.clear();
                    close = true;
                }
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new(tr("page.works_with_any_image_on"))
                            .size(12.0)
                            .color(p.muted),
                    )
                });
            }
            _ => {
                ui.vertical_centered(|ui| {
                    ui.add_space(16.0);
                    ui.add(icons::img(icons::image(), 32.0, p.faint));
                    ui.label(
                        RichText::new(tr("page.unsplash_integration")).family(theme::medium()),
                    );
                    ui.label(
                        RichText::new(tr("page.random_high_quality_images"))
                            .size(12.0)
                            .color(p.muted),
                    );
                    ui.add_space(8.0);
                    if theme::outline_button(
                        ui,
                        Some(icons::shuffle()),
                        tr("page.get_a_random_image"),
                    )
                    .clicked()
                    {
                        let seed = pulsar_core::new_id();
                        out.push(PageAction::CoverUrl(
                            id,
                            format!("https://picsum.photos/seed/{seed}/1500/500"),
                        ));
                        close = true;
                    }
                    ui.add_space(16.0);
                });
            }
        });
    if close {
        ui.memory_mut(|m| m.close_popup());
    }
}

/// Botón translúcido sobre la portada (`bg-background/80 border`).
fn cover_button(
    ui: &mut Ui,
    rect: Rect,
    text: &str,
    icon: Option<egui::ImageSource<'static>>,
) -> egui::Response {
    let p = pal();
    let resp = ui.interact(rect, egui::Id::new(("cover-btn", text)), Sense::click());
    let fill = if resp.hovered() {
        p.bg
    } else {
        p.bg.gamma_multiply(0.85)
    };
    ui.painter().rect(
        rect,
        6.0,
        fill,
        Stroke::new(1.0, p.border.gamma_multiply(0.6)),
        egui::StrokeKind::Inside,
    );
    let mut x = rect.center().x;
    if let Some(src) = icon {
        x += 8.0;
        let galley_w = ui
            .painter()
            .layout_no_wrap(text.into(), FontId::new(12.0, theme::medium()), p.text)
            .size()
            .x;
        icons::paint(
            ui,
            src,
            Rect::from_center_size(
                egui::pos2(x - galley_w / 2.0 - 12.0, rect.center().y),
                Vec2::splat(13.0),
            ),
            p.text,
        );
    }
    ui.painter().text(
        egui::pos2(x, rect.center().y),
        Align2::CENTER_CENTER,
        text,
        FontId::new(12.0, theme::medium()),
        p.text,
    );
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// Botón "fantasma" con icono y texto, como "Add cover".
fn ghost(ui: &mut Ui, icon: egui::ImageSource<'static>, text: &str) -> egui::Response {
    let p = pal();
    ui.add(
        egui::Button::image_and_text(
            icons::img(icon, 14.0, p.muted),
            RichText::new(text)
                .color(p.muted)
                .family(theme::medium())
                .size(13.5),
        )
        .frame(false),
    )
}

pub fn show(
    ui: &mut Ui,
    ws: &mut Workspace,
    id: Id,
    ed: &mut EditorState,
    db_ui: &mut DbUi,
    pui: &mut PageUi,
    loading_cover: bool,
) -> Vec<PageAction> {
    let p = pal();
    let mut out: Vec<PageAction> = vec![];
    let Some(note) = ws.notes.get(&id) else {
        ui.label(tr("page.page_not_found"));
        return out;
    };

    // Datos de solo lectura, antes de tomar la nota en mutable.
    let crumbs: Vec<(Id, String, String)> = ws
        .breadcrumb(id)
        .into_iter()
        .filter_map(|c| {
            ws.notes
                .get(&c)
                .map(|n| (c, n.icon.clone(), n.display_title().to_string()))
        })
        .collect();
    let titles: HashMap<Id, (String, String)> = ws
        .notes
        .values()
        .filter(|n| !n.trashed)
        .map(|n| (n.id, (n.icon.clone(), n.display_title().to_string())))
        .collect();
    // Vistas previas de las páginas enlazadas desde esta (texto o bloque «página»).
    let previews: HashMap<Id, editor::Preview> = {
        let mut ids: Vec<Id> = vec![];
        for b in &note.blocks {
            if let Some(t) = b.target {
                ids.push(t);
            }
            for part in b
                .text
                .split("pulsar:note/")
                .chain(b.text.split("pulsar:db/"))
                .skip(1)
            {
                let num: String = part.chars().take_while(|c| c.is_ascii_digit()).collect();
                if let Ok(i) = num.parse::<Id>() {
                    ids.push(i);
                }
            }
        }
        ids.sort_unstable();
        ids.dedup();
        ids.into_iter()
            .filter_map(|i| {
                if let Some(d) = ws.databases.get(&i) {
                    let mut lines = vec![];
                    if !d.description.trim().is_empty() {
                        lines.push(d.description.clone());
                    }
                    lines.push(
                        d.columns
                            .iter()
                            .take(6)
                            .map(|c| c.name.clone())
                            .collect::<Vec<_>>()
                            .join(" · "),
                    );
                    lines.push(crate::i18n::tr_n_args(
                        "editor.rows_linked_view",
                        d.rows.len(),
                        &[],
                    ));
                    return Some((
                        i,
                        editor::Preview {
                            icon: if d.icon.is_empty() {
                                "🗄️".into()
                            } else {
                                d.icon.clone()
                            },
                            title: d.display_name().to_string(),
                            path: tr("editor.database").to_string(),
                            cover: d.cover.clone(),
                            lines,
                        },
                    ));
                }
                let n = ws.notes.get(&i).filter(|n| !n.trashed)?;
                let path = ws
                    .breadcrumb(i)
                    .into_iter()
                    .filter(|c| *c != i)
                    .filter_map(|c| ws.notes.get(&c).map(|x| x.display_title().to_string()))
                    .collect::<Vec<_>>()
                    .join(" / ");
                let lines = n
                    .blocks
                    .iter()
                    .filter(|b| b.kind.is_text() && !b.text.trim().is_empty())
                    .take(4)
                    .map(|b| b.text.replace('\n', " "))
                    .collect();
                Some((
                    i,
                    editor::Preview {
                        icon: n.icon.clone(),
                        title: n.display_title().to_string(),
                        path,
                        cover: n.cover.clone(),
                        lines,
                    },
                ))
            })
            .collect()
    };
    let children: Vec<Id> = note
        .children
        .iter()
        .copied()
        .filter(|c| ws.notes.get(c).is_some_and(|n| !n.trashed))
        .collect();
    let move_targets: Vec<(Id, String, String)> = ws
        .notes
        .values()
        .filter(|n| !n.trashed && n.id != id && !ws.is_descendant(n.id, id))
        .map(|n| (n.id, n.icon.clone(), n.display_title().to_string()))
        .collect();
    let cover_path = match &note.cover {
        Some(Cover::Image(name)) => Some(ws.asset_path(name)),
        _ => None,
    };
    let asset_dir = ws.root.join("assets");

    let Workspace {
        notes, databases, ..
    } = ws;
    let note = notes.get_mut(&id).unwrap();
    let mut changed = false;

    // ---------- barra de migas (sticky, border-b, text-xs) ----------
    egui::TopBottomPanel::top(egui::Id::new("page-bar"))
        .frame(
            egui::Frame::new()
                .fill(p.bg)
                .inner_margin(egui::Margin {
                    left: 32,
                    right: 24,
                    top: 6,
                    bottom: 6,
                })
                .stroke(Stroke::NONE),
        )
        .show_separator_line(true)
        .show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let home = ui.add(
                    egui::Button::image_and_text(
                        icons::img(icons::arrow_left(), 12.0, p.muted),
                        RichText::new(tr("page.home")).size(12.0).color(p.muted),
                    )
                    .frame(false),
                );
                if home.clicked() {
                    out.push(PageAction::Home);
                }
                for (k, (cid, icon, title)) in crumbs.iter().enumerate() {
                    ui.add(icons::img(icons::chevron_right(), 12.0, p.faint));
                    let last = k + 1 == crumbs.len();
                    // El icono puede ser un emoji o un icono vectorial (`lucide:…`): se pinta aparte.
                    let icon_clicked = !icon.is_empty()
                        && emoji::icon(ui, icon, 12.0, Sense::click())
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked();
                    let text = RichText::new(title.clone())
                        .size(12.0)
                        .color(if last { p.text } else { p.muted })
                        .family(if last {
                            theme::medium()
                        } else {
                            egui::FontFamily::Proportional
                        });
                    if (emoji::label(ui, text, Sense::click())
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                        || icon_clicked)
                        && !last
                    {
                        out.push(PageAction::Open(*cid));
                    }
                }
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    let more = icons::button(ui, icons::more(), 14.0, p.muted);
                    let mid = egui::Id::new(("page-menu", id));
                    if more.clicked() {
                        ui.memory_mut(|m| m.toggle_popup(mid));
                    }
                    egui::popup_below_widget(
                        ui,
                        mid,
                        &more,
                        egui::PopupCloseBehavior::CloseOnClickOutside,
                        |ui| {
                            page_menu(ui, note, &move_targets, &mut out, &mut changed);
                        },
                    );
                    if icons::button(ui, icons::plus(), 14.0, p.muted)
                        .on_hover_text(tr("page.new_sub_page"))
                        .clicked()
                    {
                        out.push(PageAction::NewChild(id));
                    }
                    let star_color = if note.favorite {
                        egui::Color32::from_rgb(251, 191, 36)
                    } else {
                        p.muted
                    };
                    let star = icons::button(ui, icons::star(), 14.0, star_color).on_hover_text(
                        if note.favorite {
                            tr("page.remove_from_favorites")
                        } else {
                            tr("page.add_to_favorites")
                        },
                    );
                    if note.favorite {
                        let c = star.rect.center();
                        let pts: Vec<egui::Pos2> = (0..10)
                            .map(|k| {
                                let a = std::f32::consts::PI * (k as f32 / 5.0)
                                    - std::f32::consts::FRAC_PI_2;
                                let r = if k % 2 == 0 { 6.0 } else { 2.6 };
                                c + Vec2::new(a.cos(), a.sin()) * r
                            })
                            .collect();
                        ui.painter()
                            .add(egui::Shape::Path(egui::epaint::PathShape::closed_line(
                                pts.clone(),
                                Stroke::NONE,
                            )));
                        for k in 0..5 {
                            let tri = vec![c, pts[(k * 2 + 9) % 10], pts[k * 2], pts[k * 2 + 1]];
                            ui.painter().add(egui::Shape::convex_polygon(
                                tri,
                                star_color,
                                Stroke::NONE,
                            ));
                        }
                    }
                    if star.clicked() {
                        note.favorite = !note.favorite;
                        changed = true;
                    }
                    ui.label(
                        RichText::new(crate::i18n::tr_args(
                            "page.edited",
                            &[("n0", theme::ago(note.updated).to_string())],
                        ))
                        .size(11.0)
                        .color(p.faint),
                    );
                });
            });
        });

    if note.trashed {
        egui::TopBottomPanel::top(egui::Id::new("trash-banner"))
            .frame(
                egui::Frame::new()
                    .fill(p.danger)
                    .inner_margin(egui::Margin::symmetric(16, 8)),
            )
            .show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(tr("page.this_page_is_in_the"))
                            .color(egui::Color32::WHITE)
                            .family(theme::medium()),
                    );
                    if theme::outline_button(ui, None, tr("page.restore")).clicked() {
                        out.push(PageAction::Restore(id));
                    }
                    if theme::outline_button(ui, None, tr("page.delete_forever")).clicked() {
                        out.push(PageAction::DeleteForever(id));
                    }
                });
            });
    }

    let scroll_out = egui::ScrollArea::vertical()
        .id_salt(("page", id))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // Una página HTML es toda ella código: sin portada, icono, título ni bloques.
            if note.html.is_some() {
                changed |= crate::html_page::show(ui, note, &mut out);
                return;
            }
            // ---------- portada ----------
            let repositioning = pui.repositioning == Some(id);
            let cover_menu_id = egui::Id::new(("cover-menu", id));
            if let Some(cover) = note.cover.clone() {
                let full = ui.available_width();
                let (rect, cover_resp) = ui.allocate_exact_size(
                    Vec2::new(full, note.cover_height),
                    Sense::click_and_drag(),
                );
                match &cover {
                    Cover::Gradient(k) => theme::paint_gradient(ui.painter(), rect, *k),
                    Cover::Image(_) => {
                        let uri = format!(
                            "file://{}",
                            cover_path
                                .as_ref()
                                .map(|p| p.display().to_string())
                                .unwrap_or_default()
                        );
                        match egui::Image::new(uri).load_for_size(ui.ctx(), rect.size()) {
                            Ok(egui::load::TexturePoll::Ready { texture }) => {
                                let ts = texture.size;
                                let zoom = note.cover_zoom.clamp(1.0, 5.0);
                                let scale = (rect.width() / ts.x).max(rect.height() / ts.y) * zoom;
                                let shown = ts * scale;
                                let uv = Vec2::new(rect.width() / shown.x, rect.height() / shown.y);
                                let u0 = (1.0 - uv.x) / 2.0;
                                let v0 = (1.0 - uv.y) * note.cover_pos.clamp(0.0, 1.0);
                                pui.overflow = Vec2::new(
                                    (shown.x - rect.width()).max(1.0),
                                    (shown.y - rect.height()).max(1.0),
                                );
                                ui.painter().image(
                                    texture.id,
                                    rect,
                                    Rect::from_min_size(egui::pos2(u0, v0), uv),
                                    egui::Color32::WHITE,
                                );
                            }
                            _ => {
                                ui.painter().rect_filled(rect, 0.0, p.selected);
                            }
                        }
                    }
                }
                if loading_cover {
                    ui.painter()
                        .rect_filled(rect, 0.0, egui::Color32::from_black_alpha(90));
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        tr("page.downloading_cover"),
                        FontId::new(14.0, theme::medium()),
                        egui::Color32::WHITE,
                    );
                }
                if cover_resp.hovered() && !repositioning {
                    ui.painter()
                        .rect_filled(rect, 0.0, egui::Color32::from_black_alpha(18));
                }
                if repositioning {
                    ui.painter().text(
                        rect.center() - Vec2::new(0.0, 10.0),
                        Align2::CENTER_CENTER,
                        tr("page.drag_the_image_to_reposition"),
                        FontId::new(14.0, theme::medium()),
                        egui::Color32::WHITE,
                    );
                    ui.painter().text(
                        rect.center() + Vec2::new(0.0, 12.0),
                        Align2::CENTER_CENTER,
                        tr("page.wheel_to_zoom_drag_the"),
                        FontId::proportional(12.0),
                        egui::Color32::from_white_alpha(200),
                    );
                    if cover_resp.dragged() {
                        note.cover_pos = (note.cover_pos
                            - cover_resp.drag_delta().y / pui.overflow.y)
                            .clamp(0.0, 1.0);
                        changed = true;
                    }
                    if cover_resp.hovered() {
                        ui.ctx().set_cursor_icon(if cover_resp.dragged() {
                            CursorIcon::Grabbing
                        } else {
                            CursorIcon::Grab
                        });
                        let scroll = ui.input(|i| i.raw_scroll_delta.y);
                        if scroll != 0.0 {
                            note.cover_zoom = (note.cover_zoom + scroll * 0.002).clamp(1.0, 5.0);
                            changed = true;
                            ui.input_mut(|i| {
                                i.raw_scroll_delta = Vec2::ZERO;
                                i.smooth_scroll_delta = Vec2::ZERO;
                            });
                        }
                    }
                    // Asa inferior para ajustar la altura.
                    let handle = Rect::from_min_max(
                        egui::pos2(rect.left(), rect.bottom() - 16.0),
                        rect.right_bottom(),
                    );
                    let h = ui
                        .interact(handle, egui::Id::new(("cover-h", id)), Sense::drag())
                        .on_hover_cursor(CursorIcon::ResizeVertical);
                    ui.painter().rect_filled(
                        handle,
                        0.0,
                        egui::Color32::from_white_alpha(if h.hovered() { 90 } else { 50 }),
                    );
                    ui.painter().rect_filled(
                        Rect::from_center_size(
                            handle.center(),
                            Vec2::new(if h.hovered() { 80.0 } else { 64.0 }, 6.0),
                        ),
                        3.0,
                        egui::Color32::from_white_alpha(200),
                    );
                    if h.dragged() {
                        note.cover_height =
                            (note.cover_height + h.drag_delta().y).clamp(100.0, 3000.0);
                        changed = true;
                    }
                }
                let menu_open = ui.memory(|m| m.is_popup_open(cover_menu_id));
                if (ui.rect_contains_pointer(rect) || repositioning || menu_open) && !note.locked {
                    let y = rect.bottom() - 16.0 - 28.0;
                    let mut x = rect.right() - 32.0;
                    let mut slot = |w: f32| {
                        x -= w;
                        let r = Rect::from_min_size(egui::pos2(x, y), Vec2::new(w, 28.0));
                        x -= 8.0;
                        r
                    };
                    if repositioning {
                        let r = slot(150.0);
                        if cover_button(ui, r, tr("page.save_position"), Some(icons::check()))
                            .clicked()
                        {
                            pui.repositioning = None;
                        }
                    } else {
                        if matches!(cover, Cover::Image(_)) {
                            let r = slot(104.0);
                            if cover_button(ui, r, tr("page.reposition"), None).clicked() {
                                pui.repositioning = Some(id);
                            }
                        }
                        let r = slot(124.0);
                        let b = cover_button(ui, r, tr("page.change_cover"), None);
                        if b.clicked() {
                            ui.memory_mut(|m| m.toggle_popup(cover_menu_id));
                        }
                        egui::popup_below_widget(
                            ui,
                            cover_menu_id,
                            &b,
                            egui::PopupCloseBehavior::CloseOnClickOutside,
                            |ui| {
                                cover_picker(ui, pui, &mut note.cover, id, &mut out, &mut changed);
                            },
                        );
                    }
                }
            }

            // ---------- columna central (max-w-3xl) ----------
            let avail = ui.available_width();
            let w = if note.full_width {
                (avail - 128.0).max(320.0)
            } else {
                720.0f32.min(avail - 64.0).max(280.0)
            };
            let side = ((avail - w) / 2.0).max(0.0);
            ui.horizontal_top(|ui| {
                ui.add_space((side - 46.0).max(0.0));
                ui.vertical(|ui| {
                    ui.set_width(w + 46.0);
                    ui.horizontal(|ui| {
                        ui.add_space(46.0);
                        ui.vertical(|ui| {
                            ui.add_space(if note.cover.is_some() { 12.0 } else { 48.0 });
                            if note.locked {
                                theme::frame(p.selected, 6, 6).show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.add(icons::img(icons::lock(), 12.0, p.muted));
                                        ui.label(
                                            RichText::new(tr("page.page_locked"))
                                                .size(12.0)
                                                .color(p.muted)
                                                .family(theme::medium()),
                                        );
                                    });
                                });
                                ui.add_space(8.0);
                            }
                            // Controles "Añadir icono / Añadir portada" (aparecen al pasar el ratón).
                            let ctrl_h = 30.0;
                            let (ctrl_rect, _) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), ctrl_h),
                                Sense::hover(),
                            );
                            let header_hover =
                                ui.rect_contains_pointer(ctrl_rect.expand2(Vec2::new(0.0, 90.0)));
                            let cover_picker_open = ui
                                .memory(|m| m.is_popup_open(egui::Id::new(("cover-menu-add", id))));
                            if !note.locked
                                && (header_hover || cover_picker_open)
                                && (note.icon.is_empty() || note.cover.is_none())
                            {
                                let mut child = ui.new_child(
                                    egui::UiBuilder::new()
                                        .max_rect(ctrl_rect)
                                        .layout(Layout::left_to_right(egui::Align::Center)),
                                );
                                if note.icon.is_empty()
                                    && ghost(&mut child, icons::smile(), tr("page.add_icon"))
                                        .clicked()
                                {
                                    note.icon = "📄".into();
                                    changed = true;
                                }
                                if note.cover.is_none() {
                                    let b = ghost(&mut child, icons::image(), tr("page.add_cover"));
                                    let pid = egui::Id::new(("cover-menu-add", id));
                                    if b.clicked() {
                                        child.memory_mut(|m| m.toggle_popup(pid));
                                    }
                                    egui::popup_below_widget(
                                        &child,
                                        pid,
                                        &b,
                                        egui::PopupCloseBehavior::CloseOnClickOutside,
                                        |ui| {
                                            cover_picker(
                                                ui,
                                                pui,
                                                &mut note.cover,
                                                id,
                                                &mut out,
                                                &mut changed,
                                            );
                                        },
                                    );
                                }
                            }

                            // Icono (text-5xl), superpuesto a la portada si la hay.
                            if !note.icon.is_empty() {
                                if note.cover.is_some() {
                                    ui.add_space(-70.0);
                                }
                                let r = emoji::icon(ui, &note.icon, 54.0, Sense::click());
                                let pid = egui::Id::new(("icon-menu", id));
                                if r.clicked() && !note.locked {
                                    ui.memory_mut(|m| m.toggle_popup(pid));
                                }
                                egui::popup_below_widget(
                                    ui,
                                    pid,
                                    &r,
                                    egui::PopupCloseBehavior::CloseOnClickOutside,
                                    |ui| {
                                        if let Some(e) = emoji_grid(ui) {
                                            note.icon = e;
                                            changed = true;
                                            ui.memory_mut(|m| m.close_popup());
                                        }
                                        ui.separator();
                                        if icons::menu_item(
                                            ui,
                                            icons::x(),
                                            tr("page.remove_icon"),
                                            None,
                                        )
                                        .clicked()
                                        {
                                            note.icon.clear();
                                            changed = true;
                                            ui.memory_mut(|m| m.close_popup());
                                        }
                                    },
                                );
                                ui.add_space(4.0);
                            }

                            // Título (text-4xl font-bold).
                            let title_id = egui::Id::new(("title", id));
                            if ui.memory(|m| m.has_focus(title_id))
                                && ui.input_mut(|i| {
                                    i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                                })
                                && let Some(first) = note.blocks.iter().find(|b| b.kind.is_text())
                            {
                                ed.pending_focus = Some((first.id, 0));
                            }
                            let (_, bfam) = theme::families(note.font);
                            let size = if note.small_text { 30.0 } else { 36.0 };
                            let tfont = FontId::new(size, bfam.clone());
                            let tcolor = p.text;
                            let mut layouter = |ui: &Ui, s: &str, wrap: f32| {
                                ui.fonts(|f| {
                                    f.layout_job(emoji::plain_job(s, tfont.clone(), tcolor, wrap))
                                })
                            };
                            let title_out = egui::TextEdit::multiline(&mut note.title)
                                .layouter(&mut layouter)
                                .id(title_id)
                                .font(FontId::new(size, bfam))
                                .frame(false)
                                .desired_rows(1)
                                .desired_width(f32::INFINITY)
                                .interactive(!note.locked)
                                .hint_text(
                                    RichText::new(tr("page.untitled"))
                                        .color(p.faint.gamma_multiply(0.7)),
                                )
                                .show(ui);
                            emoji::overlay(ui, &title_out.galley, title_out.galley_pos);
                            changed |= title_out.response.changed();
                            if note.title.contains('\n') {
                                note.title = note.title.replace('\n', " ");
                            }
                            ui.add_space(8.0);
                        });
                    });

                    // Editor de bloques (con la columna del asa a la izquierda).
                    let mut env = Env {
                        titles: &titles,
                        previews: &previews,
                        databases,
                        db_ui,
                        changed_dbs: vec![],
                        asset_dir: &asset_dir,
                        actions: vec![],
                    };
                    changed |= editor::show(ui, note, &mut env, ed);
                    for a in env.actions {
                        out.push(PageAction::Editor(id, a));
                    }
                    for d in env.changed_dbs {
                        out.push(PageAction::DbChanged(d));
                    }

                    // Sub-páginas (tarjetas en dos columnas).
                    if !children.is_empty() {
                        ui.horizontal(|ui| {
                            ui.add_space(46.0);
                            ui.vertical(|ui| {
                                ui.add(egui::Separator::default().spacing(24.0));
                                ui.label(theme::section_label(tr("page.sub_pages")));
                                ui.add_space(6.0);
                                let cw = (ui.available_width() - 8.0) / 2.0;
                                egui::Grid::new(("subpages", id)).spacing([8.0, 8.0]).show(
                                    ui,
                                    |ui| {
                                        for (k, c) in children.iter().enumerate() {
                                            if let Some((icon, title)) = titles.get(c) {
                                                let r = theme::card(12)
                                                    .show(ui, |ui| {
                                                        ui.set_width(cw - 26.0);
                                                        ui.horizontal(|ui| {
                                                            emoji::icon(
                                                                ui,
                                                                icon,
                                                                16.0,
                                                                Sense::hover(),
                                                            );
                                                            ui.label(
                                                                RichText::new(title)
                                                                    .size(13.0)
                                                                    .family(theme::medium()),
                                                            );
                                                        });
                                                    })
                                                    .response;
                                                let resp = ui
                                                    .interact(
                                                        r.rect,
                                                        egui::Id::new(("subpage", *c)),
                                                        Sense::click(),
                                                    )
                                                    .on_hover_cursor(CursorIcon::PointingHand);
                                                if resp.hovered() {
                                                    ui.painter().rect_filled(
                                                        r.rect,
                                                        8.0,
                                                        p.selected.gamma_multiply(0.5),
                                                    );
                                                }
                                                if resp.clicked() {
                                                    out.push(PageAction::Open(*c));
                                                }
                                            }
                                            if k % 2 == 1 {
                                                ui.end_row();
                                            }
                                        }
                                    },
                                );
                                ui.add_space(48.0);
                            });
                        });
                    }
                });
            });
        });
    log_scroll(ui.ctx(), id, &scroll_out);

    if changed {
        ws.touch_note(id);
    }
    out
}

/// Diagnóstico del desplazamiento de la página: deja en el log los saltos raros (el alto del
/// contenido cambia entre fotogramas, o la posición retrocede mientras se baja con la rueda).
fn log_scroll(
    ctx: &egui::Context,
    id: Id,
    o: &egui::containers::scroll_area::ScrollAreaOutput<()>,
) {
    let key = egui::Id::new(("scroll-dbg", id));
    let (prev_h, prev_off): (f32, f32) = ctx.data(|d| d.get_temp(key)).unwrap_or((0.0, 0.0));
    let (h, off) = (o.content_size.y, o.state.offset.y);
    let wheel = ctx.input(|i| i.smooth_scroll_delta.y);
    let pos = ctx.input(|i| i.pointer.hover_pos());
    if prev_h > 0.0 && ((h - prev_h).abs() > 2.0 || (wheel < -0.5 && off < prev_off - 1.0)) {
        log::info!(
            "scroll: alto {prev_h:.0} -> {h:.0}, offset {prev_off:.0} -> {off:.0}, rueda {wheel:.1}, visible {:.0}, ratón {pos:?}",
            o.inner_rect.height()
        );
    }
    ctx.data_mut(|d| d.insert_temp(key, (h, off)));
}

pub(crate) fn toggle_row(
    ui: &mut Ui,
    icon: egui::ImageSource<'static>,
    text: &str,
    value: &mut bool,
) -> bool {
    let p = pal();
    let r = icons::menu_item(ui, icon, text, None);
    let sw = Rect::from_center_size(
        egui::pos2(r.rect.right() - 22.0, r.rect.center().y),
        Vec2::new(28.0, 16.0),
    );
    ui.painter().rect_filled(
        sw,
        8.0,
        if *value {
            p.accent
        } else {
            p.faint.gamma_multiply(0.6)
        },
    );
    let knob_x = if *value {
        sw.right() - 8.0
    } else {
        sw.left() + 8.0
    };
    ui.painter()
        .circle_filled(egui::pos2(knob_x, sw.center().y), 6.0, egui::Color32::WHITE);
    if r.clicked() {
        *value = !*value;
        true
    } else {
        false
    }
}

/// Selector de fuente (Default / Serif / Mono). Devuelve true si cambió.
pub(crate) fn font_selector(ui: &mut Ui, font: &mut FontStyle) -> bool {
    let p = pal();
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for (style, label, fam) in [
            (
                FontStyle::Default,
                "Default",
                egui::FontFamily::Proportional,
            ),
            (
                FontStyle::Serif,
                "Serif",
                egui::FontFamily::Name("serif".into()),
            ),
            (FontStyle::Mono, "Mono", egui::FontFamily::Monospace),
        ] {
            let active = *font == style;
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(74.0, 56.0), Sense::click());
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
                "Ag",
                FontId::new(20.0, fam),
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
                *font = style;
                changed = true;
            }
        }
    });
    changed
}

fn page_menu(
    ui: &mut Ui,
    note: &mut pulsar_core::Note,
    targets: &[(Id, String, String)],
    out: &mut Vec<PageAction>,
    changed: &mut bool,
) {
    let p = pal();
    ui.set_width(250.0);
    let moving_id = egui::Id::new(("moving", note.id));
    let moving = ui.data(|d| d.get_temp::<bool>(moving_id).unwrap_or(false));
    if moving {
        let search_id = egui::Id::new(("move-search", note.id));
        let mut q = ui.data(|d| d.get_temp::<String>(search_id).unwrap_or_default());
        ui.horizontal(|ui| {
            if icons::button(ui, icons::arrow_left(), 14.0, p.muted).clicked() {
                ui.data_mut(|d| d.insert_temp(moving_id, false));
            }
            ui.add(
                egui::TextEdit::singleline(&mut q)
                    .hint_text(tr("page.search_pages"))
                    .frame(false)
                    .desired_width(f32::INFINITY),
            )
            .request_focus();
        });
        ui.separator();
        egui::ScrollArea::vertical()
            .max_height(260.0)
            .show(ui, |ui| {
                if icons::menu_item(ui, icons::home(), tr("page.workspace_root"), None).clicked() {
                    out.push(PageAction::MoveTo(note.id, None));
                    ui.memory_mut(|m| m.close_popup());
                }
                let ql = q.to_lowercase();
                for (tid, icon, title) in
                    targets.iter().filter(|t| t.2.to_lowercase().contains(&ql))
                {
                    let r = ui.horizontal(|ui| {
                        ui.set_width(ui.available_width());
                        emoji::icon(ui, icon, 14.0, Sense::hover());
                        ui.label(title)
                    });
                    let resp = ui.interact(
                        r.response.rect,
                        egui::Id::new(("move-target", *tid)),
                        Sense::click(),
                    );
                    if resp.hovered() {
                        ui.painter().rect_filled(
                            r.response.rect,
                            6.0,
                            p.selected.gamma_multiply(0.6),
                        );
                    }
                    if resp.clicked() {
                        out.push(PageAction::MoveTo(note.id, Some(*tid)));
                        ui.memory_mut(|m| m.close_popup());
                    }
                }
            });
        ui.data_mut(|d| d.insert_temp(search_id, q));
        return;
    }

    // Selector de fuente.
    if note.html.is_some() {
        crate::html_page::mode_selector(ui, note.id);
    } else {
        *changed |= font_selector(ui, &mut note.font);
    }
    ui.separator();
    if icons::menu_item(ui, icons::copy(), tr("page.copy_content"), None).clicked() {
        ui.ctx()
            .copy_text(format!("{}\n\n{}", note.display_title(), note.plain_text()));
        ui.memory_mut(|m| m.close_popup());
    }
    if icons::menu_item(ui, icons::copy_plus(), tr("page.duplicate"), None).clicked() {
        out.push(PageAction::Duplicate(note.id));
        ui.memory_mut(|m| m.close_popup());
    }
    if icons::menu_item(ui, icons::upload(), tr("pws.export_page"), None).clicked() {
        out.push(PageAction::Export(note.id));
        ui.memory_mut(|m| m.close_popup());
    }
    if note.is_blank() && icons::menu_item(ui, icons::code(), tr("html.convert"), None).clicked() {
        out.push(PageAction::ToHtml(note.id));
        ui.memory_mut(|m| m.close_popup());
    }
    if icons::menu_item(ui, icons::copy_plus(), tr("pws.save_template"), None).clicked() {
        out.push(PageAction::SaveTemplate(note.id));
        ui.memory_mut(|m| m.close_popup());
    }
    if icons::menu_item(ui, icons::move_to(), tr("page.move_to"), None).clicked() {
        ui.data_mut(|d| d.insert_temp(moving_id, true));
    }
    if icons::menu_item(ui, icons::trash(), tr("page.move_to_trash"), Some(p.danger)).clicked() {
        out.push(PageAction::Trash(note.id));
        ui.memory_mut(|m| m.close_popup());
    }
    ui.separator();
    *changed |= toggle_row(
        ui,
        icons::type_(),
        tr("page.small_text"),
        &mut note.small_text,
    );
    let full_icon = if note.full_width {
        icons::minimize()
    } else {
        icons::maximize()
    };
    *changed |= toggle_row(ui, full_icon, tr("page.full_width"), &mut note.full_width);
    ui.separator();
    let lock_icon = if note.locked {
        icons::lock()
    } else {
        icons::unlock()
    };
    *changed |= toggle_row(ui, lock_icon, tr("page.lock_page"), &mut note.locked);
}
