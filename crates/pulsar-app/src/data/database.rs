//! Vistas de bases de datos: tabla (virtualizada), tablero, galería y lista. Las demás
//! (calendario, cronograma, gráfico, panel, feed y mapa) viven en `db_views`.

use crate::db_props::{self, ColInfo, kind_svg, plain};
use crate::db_views;
use crate::emoji;
use crate::i18n::tr;
use crate::icons;
use crate::theme::{self, pal};
use chrono::NaiveDate;
use eframe::egui::{
    self, Align2, CursorIcon, FontId, Layout, Rect, RichText, Sense, Stroke, Ui, Vec2,
};
use egui_extras::{Column as TCol, TableBuilder};
use pulsar_core::*;
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Default)]
pub struct DbUi {
    pub open_row: Option<(Id, Id)>,
    /// Menú «…» abierto en el desplegable de plantillas (None = ninguno; Some(None) = «Vacía»).
    pub tpl_actions: Option<Option<Id>>,
    /// La fila abierta es una plantilla de la base.
    pub row_is_template: bool,
    pub new_option: String,
    /// Valores calculados (fórmulas, rollups, relaciones) por base, rellenados antes de dibujar.
    pub comps: HashMap<Id, Computed>,
    pub asset_dir: PathBuf,
    /// Pedido de elegir archivos para la celda (base, fila, columna).
    pub pick_files: Option<(Id, Id, Id)>,
    pub open_path: Option<PathBuf>,
    pub button_press: Option<(Id, Id, Id)>,
    pub type_search: String,
    pub cal_month: HashMap<Id, NaiveDate>,
    pub tl_start: HashMap<Id, NaiveDate>,
    /// Cronograma: escala (0 = mes, 1 = día) y día mostrado, por vista.
    pub tl_scale: HashMap<Id, u8>,
    pub tl_day: HashMap<Id, NaiveDate>,
    /// Cronograma por horas: (ancho de una hora en px, desplazamiento horizontal) por vista.
    pub tl_zoom: HashMap<Id, (f32, f32)>,
    /// Vistas con el cuadro de búsqueda abierto.
    pub search_open: std::collections::HashSet<Id>,
    pub search_focus: bool,
    /// Mapa real (lugares y teselas en caché).
    pub geo: crate::geo::Geo,
    /// Editor de la página de la fila abierta y si ocupa toda la ventana.
    pub row_ed: crate::editor::EditorState,
    pub row_full: bool,
    /// Propiedades visibles en la página de la fila (ocultas por defecto).
    pub row_props_open: bool,
    /// Editor flotante de una propiedad vacía pulsada en una tarjeta: (fila, columna, posición, edad).
    pub card_edit: Option<(Id, Id, egui::Pos2, u32)>,
    /// Pedido de elegir una imagen de portada para (base, fila).
    pub pick_cover: Option<(Id, Id)>,
    /// Editor de fórmulas abierto.
    pub fx: Option<crate::formula_ui::Fx>,
    /// Filas extra reveladas con «Mostrar más», por vista.
    pub extra_rows: HashMap<Id, usize>,
    /// Última fila abierta (para fijar la forma de abrirla según la vista).
    pub last_open: Option<(Id, Id)>,
    /// Operaciones sobre propiedades pedidas desde una celda (renombrar/borrar opciones).
    pub(crate) col_ops: Vec<(Id, ColOp)>,
    /// Páginas nuevas pedidas desde un selector de relación:
    /// (base origen, fila, columna, base relacionada, título).
    pub rel_create: Vec<(Id, Id, Id, Id, String)>,
    /// La celda que se dibuja ajusta su texto (lo fija la tabla antes de cada celda).
    pub wrap_cell: bool,
}

/// Lo que pide la página de una fila al resto de la app.
#[derive(Default)]
pub struct RowOut {
    pub changed: Vec<Id>,
    pub actions: Vec<(Id, Id, crate::editor::Action)>,
}

#[derive(Default)]
pub struct DbOut {
    pub changed: bool,
    pub open: bool,
}

struct RowDrag(Id);

pub(crate) enum ColOp {
    Delete(Id),
    Sort(Id, bool),
    Hide(Id),
    RenameOption(Id, String, String),
    DeleteOption(Id, String),
    /// Añade un filtro vacío sobre la propiedad.
    Filter(Id),
    /// Agrupa por la propiedad (o quita la agrupación si ya lo estaba).
    Group(Id),
    /// Cálculo del pie de la columna (None lo quita).
    Calc(Id, Option<Calc>),
    /// Inserta una propiedad nueva a la derecha (true) o a la izquierda de la dada.
    Insert(Id, bool),
    Duplicate(Id),
    /// Ajusta (o deja de ajustar) el contenido de la propiedad en la vista.
    Wrap(Id),
}

pub fn view_svg(k: ViewKind) -> egui::ImageSource<'static> {
    match k {
        ViewKind::Table => icons::table(),
        ViewKind::Board => icons::kanban(),
        ViewKind::Gallery => icons::layout_grid(),
        ViewKind::List => icons::list(),
        ViewKind::Chart => icons::bar_chart(),
        ViewKind::Dashboard => icons::dashboard(),
        ViewKind::Timeline => icons::timeline(),
        ViewKind::Feed => icons::feed(),
        ViewKind::Map => icons::map(),
        ViewKind::Calendar => icons::calendar(),
    }
}

/// Vista nueva con valores razonables según la base (agrupar, fecha…).
fn new_view(db: &Database, kind: ViewKind) -> View {
    let mut v = View::new(kind);
    match kind {
        ViewKind::Board => {
            v.group_by = db
                .columns
                .iter()
                .find(|c| c.kind.has_options() && !c.kind.is_multi())
                .map(|c| c.id)
        }
        ViewKind::Chart | ViewKind::Dashboard => {
            v.group_by = db.columns.iter().find(|c| c.kind.groupable()).map(|c| c.id)
        }
        ViewKind::Calendar | ViewKind::Timeline => {
            v.date_col = db
                .columns
                .iter()
                .find(|c| c.kind == ColumnKind::Date)
                .map(|c| c.id)
        }
        _ => {}
    }
    v
}

/// Rejilla "Añadir una vista" como la de Notion: 5 × 2 iconos con su nombre.
pub fn view_grid(ui: &mut Ui, current: Option<ViewKind>) -> Option<ViewKind> {
    let p = pal();
    let mut out = None;
    ui.horizontal(|ui| {
        ui.add_space(4.0);
        ui.label(
            RichText::new(if current.is_some() {
                tr("database.change_view_type")
            } else {
                tr("database.add_a_view")
            })
            .size(12.0)
            .color(p.muted)
            .family(theme::semibold()),
        );
    });
    ui.add_space(4.0);
    egui::Grid::new(("view-grid", current.is_some()))
        .spacing([6.0, 6.0])
        .show(ui, |ui| {
            for (k, kind) in ViewKind::ALL.iter().enumerate() {
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(84.0, 66.0), Sense::click());
                let on = current == Some(*kind);
                let fill = if resp.hovered() {
                    p.selected
                } else if on {
                    p.hover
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
                    Rect::from_center_size(rect.center() - Vec2::new(0.0, 10.0), Vec2::splat(20.0)),
                    if resp.hovered() || on {
                        p.text
                    } else {
                        p.muted
                    },
                );
                ui.painter().text(
                    rect.center() + Vec2::new(0.0, 16.0),
                    Align2::CENTER_CENTER,
                    kind.label(),
                    FontId::proportional(12.0),
                    p.text,
                );
                if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    out = Some(*kind);
                }
                if k % 5 == 4 {
                    ui.end_row();
                }
            }
        });
    out
}

/// Fila "+ Nuevo" a todo el ancho, con fondo al pasar el ratón.
pub fn add_row_button(ui: &mut Ui, text: &str) -> egui::Response {
    let p = pal();
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, 4.0, p.hover);
    }
    let c = if resp.hovered() { p.text } else { p.muted };
    icons::paint(
        ui,
        icons::plus(),
        Rect::from_center_size(
            egui::pos2(rect.left() + 16.0, rect.center().y),
            Vec2::splat(14.0),
        ),
        c,
    );
    ui.painter().text(
        egui::pos2(rect.left() + 32.0, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(13.5),
        c,
    );
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

fn ensure_view(db: &mut Database) -> usize {
    if db.views.is_empty() {
        db.views.push(View::new(ViewKind::Table));
    }
    db.active_view = db.active_view.min(db.views.len() - 1);
    db.active_view
}

/// Página completa de una base de datos.
/// Banner a todo el ancho de la página principal (no se usa en vistas ni incrustadas).
pub fn banner(ui: &mut Ui, db: &mut Database, st: &mut DbUi) -> bool {
    let p = pal();
    let mut changed = false;
    let Some(c) = db.cover.clone() else {
        return false;
    };
    let menu = egui::Id::new(("db-cover", db.id));
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 200.0), Sense::hover());
    paint_cover(ui, rect, &c, &st.asset_dir, egui::CornerRadius::ZERO);
    if resp.hovered() || ui.rect_contains_pointer(rect) || ui.memory(|m| m.is_popup_open(menu)) {
        let br = Rect::from_min_size(
            rect.right_bottom() - Vec2::new(150.0, 40.0),
            Vec2::new(136.0, 28.0),
        );
        let b = ui.put(
            br,
            egui::Button::new(RichText::new(tr("database.change_cover")).size(12.5))
                .fill(p.bg)
                .corner_radius(6),
        );
        if b.clicked() {
            ui.memory_mut(|m| m.toggle_popup(menu));
        }
        egui::popup_below_widget(
            ui,
            menu,
            &b,
            egui::PopupCloseBehavior::CloseOnClickOutside,
            |ui| {
                ui.set_width(330.0);
                ui.label(
                    RichText::new(tr("database.gradients"))
                        .size(12.0)
                        .color(p.muted),
                );
                egui::Grid::new(("db-grads", db.id))
                    .spacing([6.0, 6.0])
                    .show(ui, |ui| {
                        for k in 0..theme::GRADIENTS.len() {
                            let (r, resp) =
                                ui.allocate_exact_size(Vec2::new(58.0, 38.0), Sense::click());
                            theme::paint_gradient(&ui.painter_at(r), r, k as u8);
                            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                db.cover = Some(Cover::Gradient(k as u8));
                                changed = true;
                                ui.memory_mut(|m| m.close_popup());
                            }
                            if k % 5 == 4 {
                                ui.end_row();
                            }
                        }
                    });
                ui.add_space(6.0);
                if icons::menu_item(ui, icons::upload(), tr("database.upload_image"), None)
                    .clicked()
                {
                    st.pick_cover = Some((db.id, 0));
                    ui.memory_mut(|m| m.close_popup());
                }
                if icons::menu_item(
                    ui,
                    icons::trash(),
                    tr("database.remove_cover"),
                    Some(p.danger),
                )
                .clicked()
                {
                    db.cover = None;
                    changed = true;
                    ui.memory_mut(|m| m.close_popup());
                }
            },
        );
    }
    changed
}

pub fn page(ui: &mut Ui, db: &mut Database, st: &mut DbUi) -> bool {
    let p = pal();
    let mut changed = false;
    ui.add_space(if db.cover.is_some() { 14.0 } else { 24.0 });
    if db.cover.is_none() {
        let b = ui.add(
            egui::Button::image_and_text(
                icons::img(icons::image(), 14.0, p.faint),
                RichText::new(tr("database.add_cover"))
                    .size(12.5)
                    .color(p.faint),
            )
            .frame(false),
        );
        if b.clicked() {
            db.cover = Some(Cover::Gradient(
                (now_ms() % theme::GRADIENTS.len() as i64) as u8,
            ));
            changed = true;
        }
        ui.add_space(4.0);
    }
    ui.horizontal(|ui| {
        let r = emoji::icon(ui, &db.icon, 34.0, Sense::click());
        let pid = egui::Id::new(("db-icon", db.id));
        if r.clicked() {
            ui.memory_mut(|m| m.toggle_popup(pid));
        }
        egui::popup_below_widget(
            ui,
            pid,
            &r,
            egui::PopupCloseBehavior::CloseOnClickOutside,
            |ui| {
                if let Some(e) = crate::page::emoji_grid(ui) {
                    db.icon = e;
                    changed = true;
                    ui.memory_mut(|m| m.close_popup());
                }
            },
        );
        changed |= ui
            .add(
                egui::TextEdit::singleline(&mut db.name)
                    .font(egui::FontId::new(32.0, theme::bold()))
                    .frame(false)
                    .hint_text(tr("database.untitled"))
                    .desired_width(f32::INFINITY),
            )
            .changed();
    });
    changed |= ui
        .add(
            egui::TextEdit::singleline(&mut db.description)
                .frame(false)
                .hint_text(RichText::new(tr("database.add_a_description")).color(p.faint))
                .desired_width(f32::INFINITY),
        )
        .changed();
    ui.add_space(8.0);
    let r = ui.scope(|ui| {
        changed |= view_bar(ui, db, st, false).0;
        changed |= content(ui, db, st, false);
    });
    ui.ctx()
        .data_mut(|d| d.insert_temp(area_id(db.id), r.response.rect));
    changed | after(ui.ctx(), db, st)
}

/// Tareas tras dibujar: botones pulsados y números de ID de filas nuevas.
fn after(ctx: &egui::Context, db: &mut Database, st: &mut DbUi) -> bool {
    let mut changed = db.ensure_seqs();
    if !st.col_ops.is_empty() {
        let (mine, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut st.col_ops)
            .into_iter()
            .partition(|(d, _)| *d == db.id);
        st.col_ops = rest;
        if !mine.is_empty() && !db.views.is_empty() {
            let vi = db.active_view.min(db.views.len() - 1);
            apply_col_ops(db, vi, mine.into_iter().map(|x| x.1).collect());
            changed = true;
        }
    }
    changed |= crate::formula_ui::show(ctx, db, st);
    changed
}

/// Base de datos incrustada dentro de una página.
pub fn embedded(ui: &mut Ui, db: &mut Database, st: &mut DbUi) -> DbOut {
    let mut out = DbOut::default();
    let hide_title = db.views.get(db.active_view).is_some_and(|v| v.hide_title);
    if !hide_title {
        ui.horizontal(|ui| {
            let r = emoji::label(
                ui,
                RichText::new(format!("{}  {}", db.icon, db.display_name()))
                    .size(18.0)
                    .family(theme::semibold()),
                Sense::click(),
            );
            if r.clicked() {
                out.open = true;
            }
            r.on_hover_text(tr("database.open_as_page"))
                .on_hover_cursor(CursorIcon::PointingHand);
        });
    }
    let r = ui.push_id(db.id, |ui| {
        let (c, open) = view_bar(ui, db, st, true);
        out.changed |= c;
        out.open |= open;
        out.changed |= content(ui, db, st, true);
    });
    ui.ctx()
        .data_mut(|d| d.insert_temp(area_id(db.id), r.response.rect));
    out.changed |= after(ui.ctx(), db, st);
    out
}

/// Acciones sobre una vista que requieren tocar la lista de vistas.
pub(crate) enum ViewAct {
    Retype(ViewKind),
    Duplicate,
    Left,
    Right,
    Delete,
    /// Operaciones sobre propiedades (eliminar, ordenar, ocultar…).
    Cols(Vec<ColOp>),
    /// Añadir una propiedad nueva (tipo y nombre sugerido).
    AddCol(ColumnKind, Option<&'static str>),
}

fn apply_view_act(db: &mut Database, k: usize, act: ViewAct) {
    match act {
        ViewAct::Retype(kind) => {
            let fresh = new_view(db, kind);
            let v = &mut db.views[k];
            if ViewKind::ALL.iter().any(|x| x.label() == v.name) {
                v.name = kind.label().into();
            }
            v.kind = kind;
            v.group_by = v.group_by.or(fresh.group_by);
            v.date_col = v.date_col.or(fresh.date_col);
        }
        ViewAct::Duplicate => {
            let mut v = db.views[k].clone();
            v.id = new_id();
            v.name = crate::i18n::tr_args("database.copy", &[("n0", v.name.to_string())]);
            db.views.insert(k + 1, v);
            db.active_view = k + 1;
        }
        ViewAct::Left if k > 0 => {
            db.views.swap(k, k - 1);
            db.active_view = k - 1;
        }
        ViewAct::Right if k + 1 < db.views.len() => {
            db.views.swap(k, k + 1);
            db.active_view = k + 1;
        }
        ViewAct::Delete if db.views.len() > 1 => {
            db.views.remove(k);
            db.active_view = k.saturating_sub(1).min(db.views.len() - 1);
        }
        ViewAct::Cols(ops) => apply_col_ops(db, k, ops),
        ViewAct::AddCol(kind, name) => {
            let base = name.unwrap_or(kind.label());
            let mut n = 1;
            let mut name = base.to_string();
            while db.columns.iter().any(|c| c.name == name) {
                n += 1;
                name = format!("{base} {n}");
            }
            db.columns.push(Column::new(&name, kind));
        }
        _ => {}
    }
}

/// Nombre libre para una vista nueva ("Tablero", "Tablero 2"…).
fn unique_view_name(db: &Database, kind: ViewKind) -> String {
    let base = kind.label();
    (1..)
        .map(|n| {
            if n == 1 {
                base.to_string()
            } else {
                format!("{base} {n}")
            }
        })
        .find(|name| !db.views.iter().any(|v| &v.name == name))
        .unwrap_or_else(|| base.into())
}

/// Menú de una vista: nombre, tipo, duplicar, mover y eliminar.
fn view_menu(ui: &mut Ui, v: &mut View, k: usize, n: usize, changed: &mut bool) -> Option<ViewAct> {
    let p = pal();
    let mut act = None;
    ui.horizontal(|ui| {
        ui.add_space(4.0);
        ui.add(icons::img(view_svg(v.kind), 15.0, p.muted));
        *changed |= ui
            .add(
                egui::TextEdit::singleline(&mut v.name)
                    .desired_width(400.0)
                    .font(FontId::new(13.5, theme::medium())),
            )
            .changed();
    });
    ui.add_space(6.0);
    if let Some(kind) = view_grid(ui, Some(v.kind)) {
        act = Some(ViewAct::Retype(kind));
    }
    ui.add_space(4.0);
    ui.separator();
    if icons::menu_item(ui, icons::copy_plus(), tr("database.duplicate_view"), None).clicked() {
        act = Some(ViewAct::Duplicate);
    }
    if k > 0
        && icons::menu_item(ui, icons::chevron_left(), tr("database.move_left"), None).clicked()
    {
        act = Some(ViewAct::Left);
    }
    if k + 1 < n
        && icons::menu_item(ui, icons::chevron_right(), tr("database.move_right"), None).clicked()
    {
        act = Some(ViewAct::Right);
    }
    if n > 1
        && icons::menu_item(
            ui,
            icons::trash(),
            tr("database.delete_view"),
            Some(p.danger),
        )
        .clicked()
    {
        act = Some(ViewAct::Delete);
    }
    act
}

/// Estilo "ghost": botones sin fondo salvo al pasar el ratón o con el menú abierto.
/// Botón de la cabecera de una columna: icono del tipo (o hueco para el emoji) + nombre.
fn head_button(col: &Column, label: RichText) -> egui::Button<'static> {
    if col.icon.is_empty() {
        egui::Button::image_and_text(icons::img(kind_svg(col.kind), 13.0, pal().muted), label)
    } else {
        // El emoji se pinta encima (head_overlay); se reserva su hueco con espacios.
        egui::Button::new(
            RichText::new(format!("     {}", col.name))
                .color(pal().muted)
                .family(theme::medium())
                .size(13.0),
        )
    }
}

fn head_overlay(ui: &Ui, col: &Column, rect: Rect) {
    if !col.icon.is_empty() {
        db_props::paint_col_icon(
            ui,
            egui::pos2(rect.left() + 6.0 + 7.5, rect.center().y),
            col,
            13.0,
            pal().muted,
        );
    }
}

pub(crate) fn ghost(ui: &mut Ui) {
    let p = pal();
    let w = &mut ui.style_mut().visuals.widgets;
    for s in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
        s.bg_stroke = Stroke::NONE;
        s.corner_radius = egui::CornerRadius::same(6);
        s.expansion = 0.0;
    }
    w.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
    w.hovered.weak_bg_fill = p.selected;
    w.active.weak_bg_fill = p.selected;
    w.open.weak_bg_fill = p.selected;
    ui.spacing_mut().button_padding = Vec2::new(7.0, 7.0);
}

/// Botón de icono que abre un menú (filtro, orden, ajustes…).
fn icon_menu(
    ui: &mut Ui,
    icon: egui::ImageSource<'static>,
    color: egui::Color32,
    tip: &str,
    add: impl FnOnce(&mut Ui),
) {
    ui.scope(|ui| {
        ghost(ui);
        egui::menu::menu_custom_button(ui, egui::Button::image(icons::img(icon, 15.0, color)), add)
            .response
            .on_hover_text(tip);
    });
}

/// Botón de icono que abre un panel propio (Area) bajo él. A diferencia de los menús de egui,
/// el panel no se cierra al mover el ratón hacia él: solo con un clic fuera o con Esc.
fn panel_menu(
    ui: &mut Ui,
    key: &str,
    icon: egui::ImageSource<'static>,
    color: egui::Color32,
    tip: &str,
    add: impl FnOnce(&mut Ui),
) {
    let id = ui.id().with(("panel-menu", key));
    let open: bool = ui.data(|d| d.get_temp(id)).unwrap_or(false);
    let btn = ui
        .scope(|ui| {
            ghost(ui);
            ui.add(egui::Button::image(icons::img(icon, 15.0, color)))
        })
        .inner
        .on_hover_text(tip);
    if btn.clicked() {
        ui.data_mut(|d| d.insert_temp(id, !open));
        return;
    }
    if !open {
        return;
    }
    let area = egui::Area::new(id)
        .order(egui::Order::Foreground)
        .pivot(Align2::RIGHT_TOP)
        .fixed_pos(btn.rect.right_bottom() + Vec2::new(0.0, 4.0))
        .constrain(true)
        .show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, add);
        });
    let ctx = ui.ctx();
    let outside = ctx.input(|i| {
        i.pointer.any_pressed()
            && i.pointer
                .interact_pos()
                .is_some_and(|q| !area.response.rect.contains(q) && !btn.rect.contains(q))
    });
    // Los desplegables internos (menús de egui) viven en capas aparte: no cuentan como «fuera».
    if (outside && !ctx.memory(|m| m.any_popup_open()))
        || ctx.input(|i| i.key_pressed(egui::Key::Escape))
    {
        ui.data_mut(|d| d.insert_temp(id, false));
    }
}

fn tab_font() -> FontId {
    FontId::new(13.5, theme::medium())
}

fn tab_width(ui: &Ui, name: &str) -> f32 {
    ui.fonts(|f| {
        f.layout_no_wrap(name.to_string(), tab_font(), egui::Color32::WHITE)
            .size()
            .x
    }) + 32.0
}

/// Pestaña de vista: icono + nombre; la activa como píldora.
fn view_tab(ui: &mut Ui, kind: ViewKind, name: &str, on: bool) -> egui::Response {
    let p = pal();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(tab_width(ui, name), 28.0), Sense::click());
    let fill = if on {
        Some(p.selected)
    } else if resp.hovered() {
        Some(p.hover)
    } else {
        None
    };
    if let Some(f) = fill {
        ui.painter().rect_filled(rect, 6.0, f);
    }
    let color = if on || resp.hovered() {
        p.text
    } else {
        p.muted
    };
    icons::paint(
        ui,
        view_svg(kind),
        Rect::from_center_size(
            egui::pos2(rect.left() + 14.0, rect.center().y),
            Vec2::splat(14.0),
        ),
        color,
    );
    let font = if on {
        FontId::new(13.5, theme::semibold())
    } else {
        tab_font()
    };
    ui.painter().text(
        egui::pos2(rect.left() + 27.0, rect.center().y),
        Align2::LEFT_CENTER,
        name,
        font,
        color,
    );
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// Barra de vistas estilo Notion: pestañas a la izquierda; filtro, orden, búsqueda,
/// ajustes y "Nuevo" a la derecha; debajo, las píldoras de filtros y órdenes activos.
/// Devuelve (cambiado, abrir como página).
fn view_bar(ui: &mut Ui, db: &mut Database, st: &mut DbUi, embedded: bool) -> (bool, bool) {
    let p = pal();
    let mut changed = false;
    let mut open_page = false;
    let active = ensure_view(db);
    let mut act: Option<(usize, ViewAct)> = None;
    let n = db.views.len();
    let view_id = db.views[active].id;
    let searching = !db.views[active].search.is_empty() || st.search_open.contains(&view_id);

    // Espacio que necesitan los botones de la derecha; si no cabe junto a las pestañas
    // (columna estrecha), pasan a una segunda fila en vez de pisarse.
    let reserve = if searching { 410.0 } else { 230.0 } + 100.0 + if embedded { 30.0 } else { 0.0 };
    let narrow = ui.available_width() < reserve + 130.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        // Qué pestañas caben; la activa siempre se muestra.
        let budget = if narrow {
            (ui.available_width() - 70.0).max(90.0)
        } else {
            (ui.available_width() - reserve).max(130.0)
        };
        let widths: Vec<f32> = db
            .views
            .iter()
            .map(|v| tab_width(ui, &v.name) + 2.0)
            .collect();
        let mut shown: Vec<usize> = Vec::new();
        let mut used = 0.0;
        for (k, w) in widths.iter().enumerate() {
            if used + w > budget && !shown.is_empty() {
                break;
            }
            shown.push(k);
            used += w;
        }
        if !shown.contains(&active) {
            while used + widths[active] > budget && shown.len() > 1 {
                if let Some(r) = shown.pop() {
                    used -= widths[r];
                }
            }
            shown.push(active);
        }

        for &k in &shown {
            let on = k == active;
            let (kind, name) = (db.views[k].kind, db.views[k].name.clone());
            let r = view_tab(ui, kind, &name, on);
            let pid = egui::Id::new(("view-menu", db.views[k].id));
            if r.clicked() {
                if on {
                    ui.memory_mut(|m| m.toggle_popup(pid));
                } else {
                    db.active_view = k;
                    changed = true;
                }
            }
            let v = &mut db.views[k];
            egui::popup_below_widget(
                ui,
                pid,
                &r,
                egui::PopupCloseBehavior::CloseOnClickOutside,
                |ui| {
                    if let Some(a) = view_menu(ui, v, k, n, &mut changed) {
                        act = Some((k, a));
                        ui.memory_mut(|m| m.close_popup());
                    }
                },
            );
            r.context_menu(|ui| {
                if let Some(a) = view_menu(ui, v, k, n, &mut changed) {
                    act = Some((k, a));
                    ui.close_menu();
                }
            });
        }

        // Vistas que no caben.
        let hidden: Vec<usize> = (0..n).filter(|k| !shown.contains(k)).collect();
        if !hidden.is_empty() {
            ui.scope(|ui| {
                ghost(ui);
                egui::menu::menu_custom_button(
                    ui,
                    egui::Button::new(
                        RichText::new(crate::i18n::tr_args(
                            "database.more",
                            &[("n0", (hidden.len()).to_string())],
                        ))
                        .color(p.muted)
                        .size(13.0),
                    ),
                    |ui| {
                        ui.set_min_width(200.0);
                        for &k in &hidden {
                            if icons::menu_item(
                                ui,
                                view_svg(db.views[k].kind),
                                &db.views[k].name,
                                None,
                            )
                            .clicked()
                            {
                                db.active_view = k;
                                changed = true;
                                ui.close_menu();
                            }
                        }
                    },
                );
            });
        }

        // "+" solo con el ratón sobre la base (o con su menú abierto), como en Notion.
        let ctx = ui.ctx().clone();
        let pass = ctx.cumulative_pass_nr();
        let flag = egui::Id::new(("add-view-open", db.id));
        let area: Option<Rect> = ctx.data(|d| d.get_temp(area_id(db.id)));
        let over = ctx.pointer_hover_pos().is_some_and(|pp| {
            crate::theme::pointer_on(ui, pp) && area.is_some_and(|a| a.expand(6.0).contains(pp))
        });
        let open = ctx
            .data(|d| d.get_temp::<u64>(flag))
            .is_some_and(|f| f + 2 >= pass);
        if over || open {
            icon_menu(
                ui,
                icons::plus(),
                p.muted,
                tr("database.add_a_view"),
                |ui| {
                    ctx.data_mut(|d| d.insert_temp(flag, pass));
                    if let Some(kind) = view_grid(ui, None) {
                        let mut v = new_view(db, kind);
                        v.name = unique_view_name(db, kind);
                        db.views.push(v);
                        db.active_view = db.views.len() - 1;
                        changed = true;
                        ui.close_menu();
                    }
                },
            );
        }

        if !narrow {
            let (c, a) = bar_right(ui, db, st, embedded, &mut open_page);
            changed |= c;
            if a.is_some() {
                act = a;
            }
        }
    });
    if narrow {
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            let (c, a) = bar_right(ui, db, st, embedded, &mut open_page);
            changed |= c;
            if a.is_some() {
                act = a;
            }
        });
    }

    if let Some((k, a)) = act {
        apply_view_act(db, k, a);
        changed = true;
    }
    changed |= chips(ui, db);
    ui.add_space(6.0);
    (changed, open_page)
}

/// Botones de la derecha de la barra de vistas: filtro, orden, búsqueda… y "Nuevo".
fn bar_right(
    ui: &mut Ui,
    db: &mut Database,
    st: &mut DbUi,
    embedded: bool,
    open_page: &mut bool,
) -> (bool, Option<(usize, ViewAct)>) {
    let mut changed = false;
    let mut act = None;
    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        changed |= new_button(ui, db, st);
        ui.add_space(6.0);
        let (c, a) = toolbar(ui, db, st, embedded, open_page);
        changed |= c;
        if let Some(a) = a {
            act = Some((db.active_view, a));
        }
    });
    (changed, act)
}

/// Rectángulo de la base del cuadro anterior (para mostrar controles al pasar el ratón).
fn area_id(db: Id) -> egui::Id {
    egui::Id::new(("db-area", db))
}

enum NewAct {
    New { top: bool, open: bool },
    From(Option<Id>),
    NewTemplate,
    Edit(Id),
    Duplicate(Id),
    SetDefault(Option<Id>),
    Delete(Id),
}

/// Botón azul "Nuevo" con desplegable de plantillas.
fn new_button(ui: &mut Ui, db: &mut Database, st: &mut DbUi) -> bool {
    let p = pal();
    let blue = egui::Color32::from_rgb(0x23, 0x83, 0xE2);
    let white = egui::Color32::WHITE;
    let mut pending: Option<NewAct> = None;
    let menu_id = egui::Id::new(("tpl-menu", db.id));
    let open: bool = ui.data(|d| d.get_temp(menu_id)).unwrap_or(false);
    let mut arrow: Option<egui::Response> = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.spacing_mut().button_padding = Vec2::new(8.0, 4.0);
        let w = &mut ui.style_mut().visuals.widgets;
        for s in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
            s.bg_stroke = Stroke::NONE;
            s.expansion = 0.0;
        }
        // En diseño derecha→izquierda, primero la flecha y luego el texto.
        let right = egui::CornerRadius::same(6);
        let a = ui.add(
            egui::Button::image(icons::img(icons::chevron_down(), 17.0, white))
                .fill(blue)
                .corner_radius(right)
                .min_size(Vec2::new(28.0, 30.0)),
        );
        if a.clicked() {
            ui.data_mut(|d| d.insert_temp(menu_id, !open));
        }
        arrow = Some(a);
        let left = egui::CornerRadius::same(6);
        let r = ui.add(
            egui::Button::new(
                RichText::new(tr("database.new"))
                    .color(white)
                    .family(theme::semibold())
                    .size(13.5),
            )
            .fill(blue)
            .corner_radius(left)
            .min_size(Vec2::new(0.0, 30.0)),
        );
        if r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            pending = Some(NewAct::New {
                top: false,
                open: true,
            });
        }
    });
    if let (true, Some(arrow)) = (open, arrow) {
        let area = egui::Area::new(menu_id)
            .order(egui::Order::Foreground)
            .pivot(Align2::RIGHT_TOP)
            .fixed_pos(arrow.rect.right_bottom() + Vec2::new(0.0, 4.0))
            .constrain(true)
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_width(280.0);
                    ui.spacing_mut().item_spacing.y = 1.0;
                    if icons::menu_item(ui, icons::plus(), tr("database.new_entry"), None).clicked()
                    {
                        pending = Some(NewAct::New {
                            top: false,
                            open: true,
                        });
                    }
                    if icons::menu_item(
                        ui,
                        icons::arrow_up(),
                        tr("database.new_entry_at_the_top"),
                        None,
                    )
                    .clicked()
                    {
                        pending = Some(NewAct::New {
                            top: true,
                            open: true,
                        });
                    }
                    if icons::menu_item(ui, icons::list(), tr("database.add_without_opening"), None)
                        .clicked()
                    {
                        pending = Some(NewAct::New {
                            top: false,
                            open: false,
                        });
                    }
                    ui.separator();
                    menu_title(
                        ui,
                        &tr("database.templates_of").replace("{}", db.display_name()),
                    );
                    egui::ScrollArea::vertical()
                        .max_height(320.0)
                        .show(ui, |ui| {
                            template_rows(ui, db, st, &mut pending);
                        });
                    ui.separator();
                    if icons::menu_item(ui, icons::plus(), tr("database.new_template"), None)
                        .clicked()
                    {
                        pending = Some(NewAct::NewTemplate);
                    }
                });
            });
        let ctx = ui.ctx();
        let outside = ctx.input(|i| {
            i.pointer.any_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|q| !area.response.rect.contains(q) && !arrow.rect.contains(q))
        });
        if outside || ctx.input(|i| i.key_pressed(egui::Key::Escape)) || pending.is_some() {
            ui.data_mut(|d| d.insert_temp(menu_id, false));
            st.tpl_actions = None;
        }
    }
    let Some(act) = pending else { return false };
    match act {
        NewAct::New { top, open } => {
            let row = db.new_row();
            if open {
                st.open_row = Some((db.id, row.id));
            }
            if top {
                db.rows.insert(0, row);
            } else {
                db.rows.push(row);
            }
        }
        NewAct::From(t) => {
            let row = db.new_row_from(t);
            st.open_row = Some((db.id, row.id));
            db.rows.push(row);
        }
        NewAct::NewTemplate => {
            let id = db.add_template();
            st.open_row = Some((db.id, id));
        }
        NewAct::Edit(id) => st.open_row = Some((db.id, id)),
        NewAct::Duplicate(id) => {
            db.duplicate_template(id);
        }
        NewAct::SetDefault(t) => db.default_template = t,
        NewAct::Delete(id) => {
            db.delete_template(id);
            if st.open_row == Some((db.id, id)) {
                st.open_row = None;
            }
        }
    }
    let _ = p;
    true
}

/// Fila de una plantilla en el menú: clic = crear con ella; «…» = sus acciones.
#[allow(clippy::too_many_arguments)]
fn template_row(
    ui: &mut Ui,
    db: &Database,
    st: &mut DbUi,
    key: Option<Id>,
    icon: &str,
    name: &str,
    is_default: bool,
    pending: &mut Option<NewAct>,
) {
    let p = pal();
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::click());
    let more_rect = Rect::from_center_size(
        egui::pos2(rect.right() - 16.0, rect.center().y),
        Vec2::splat(24.0),
    );
    let more = ui.interact(more_rect, ui.id().with(("tpl-more", key)), Sense::click());
    if resp.hovered() || more.hovered() {
        ui.painter().rect_filled(rect, 4.0, p.hover);
    }
    let (ir, _) = (
        Rect::from_center_size(
            egui::pos2(rect.left() + 16.0, rect.center().y),
            Vec2::splat(16.0),
        ),
        (),
    );
    if icon.is_empty() {
        icons::paint(ui, icons::file_text(), ir, p.muted);
    } else {
        emoji::paint_icon(ui, ir, icon, 14.0);
    }
    let name_x = rect.left() + 32.0;
    let galley_w = rect.right() - name_x - 36.0;
    let shown = ui.fonts(|f| {
        f.layout(
            name.to_string(),
            FontId::proportional(13.5),
            p.text,
            galley_w,
        )
    });
    let mut y = rect.center().y - 8.0;
    if is_default {
        y = rect.center().y - 14.0;
    }
    ui.painter()
        .with_clip_rect(Rect::from_min_max(
            egui::pos2(name_x, rect.top()),
            egui::pos2(name_x + galley_w, rect.bottom()),
        ))
        .galley(egui::pos2(name_x, y.max(rect.top() + 2.0)), shown, p.text);
    if is_default {
        ui.painter().text(
            egui::pos2(name_x, rect.center().y + 8.0),
            Align2::LEFT_CENTER,
            tr("database.template_default"),
            FontId::proportional(11.0),
            p.faint,
        );
    }
    icons::paint(
        ui,
        icons::more(),
        Rect::from_center_size(more_rect.center(), Vec2::splat(15.0)),
        p.muted,
    );
    if more.clicked() {
        st.tpl_actions = if st.tpl_actions == Some(key) {
            None
        } else {
            Some(key)
        };
    } else if resp.clicked() {
        *pending = Some(NewAct::From(key));
    }
    let _ = db;
}

fn template_rows(ui: &mut Ui, db: &Database, st: &mut DbUi, pending: &mut Option<NewAct>) {
    let p = pal();
    let default = db.default_template;
    // «Vacía» siempre está primera.
    let mut entries: Vec<(Option<Id>, String, String)> =
        vec![(None, String::new(), tr("database.template_empty").into())];
    for t in &db.templates {
        entries.push((Some(t.id), t.icon.clone(), db.template_name(t)));
    }
    for (key, icon, name) in entries {
        let is_default = default == key;
        template_row(ui, db, st, key, &icon, &name, is_default, pending);
        if st.tpl_actions == Some(key) {
            ui.indent(("tpl-actions", key), |ui| {
                if let Some(id) = key {
                    if icons::menu_item(ui, icons::file_text(), tr("database.template_edit"), None)
                        .clicked()
                    {
                        *pending = Some(NewAct::Edit(id));
                    }
                    if icons::menu_item(
                        ui,
                        icons::copy_plus(),
                        tr("database.template_duplicate"),
                        None,
                    )
                    .clicked()
                    {
                        *pending = Some(NewAct::Duplicate(id));
                    }
                }
                if !is_default
                    && icons::menu_item(
                        ui,
                        icons::check(),
                        tr("database.template_set_default"),
                        None,
                    )
                    .clicked()
                {
                    *pending = Some(NewAct::SetDefault(key));
                }
                if let Some(id) = key
                    && icons::menu_item(
                        ui,
                        icons::trash(),
                        tr("database.template_delete"),
                        Some(p.danger),
                    )
                    .clicked()
                {
                    *pending = Some(NewAct::Delete(id));
                }
            });
        }
    }
}

fn col_name(db_cols: &[Column], id: Id) -> String {
    db_cols
        .iter()
        .find(|c| c.id == id)
        .map(|c| c.name.clone())
        .unwrap_or_else(|| "?".into())
}

fn menu_title(ui: &mut Ui, t: &str) {
    ui.add_space(2.0);
    ui.label(
        RichText::new(t)
            .size(11.5)
            .color(pal().muted)
            .family(theme::semibold()),
    );
    ui.add_space(2.0);
}

/// Iconos de la derecha (en orden inverso por el diseño derecha→izquierda).
fn toolbar(
    ui: &mut Ui,
    db: &mut Database,
    st: &mut DbUi,
    embedded: bool,
    open_page: &mut bool,
) -> (bool, Option<ViewAct>) {
    let p = pal();
    let mut changed = false;
    let mut act = None;
    let vi = ensure_view(db);
    let n = db.views.len();
    let db_id = db.id;
    let Database {
        columns,
        views,
        locked,
        ..
    } = db;
    let view = &mut views[vi];

    // Ajustes de la vista (panel con subpáginas).
    let o = crate::view_settings::button(
        ui,
        crate::view_settings::Args {
            columns: &mut *columns,
            view: &mut *view,
            locked: &mut *locked,
            n_views: n,
            comp: st.comps.get(&db_id),
            new_opt: &mut st.new_option,
            type_search: &mut st.type_search,
        },
    );
    changed |= o.changed;
    if o.act.is_some() {
        act = o.act;
    }

    // Abrir la base incrustada como página completa.
    if embedded
        && icons::button(ui, icons::maximize(), 15.0, p.muted)
            .on_hover_text(tr("database.open_as_full_page"))
            .clicked()
    {
        *open_page = true;
    }

    // Búsqueda.
    let open = !view.search.is_empty() || st.search_open.contains(&view.id);
    if open {
        if icons::button(ui, icons::x(), 13.0, p.muted)
            .on_hover_text(tr("database.close_search"))
            .clicked()
        {
            view.search.clear();
            st.search_open.remove(&view.id);
            ui.ctx()
                .animate_bool_with_time(egui::Id::new(("search-w", view.id)), false, 0.0);
            changed = true;
        }
        // El campo se despliega con una animación corta, dentro de un recuadro.
        let w = ui
            .ctx()
            .animate_bool_with_time(egui::Id::new(("search-w", view.id)), true, 0.12)
            * 170.0;
        let r = egui::Frame::new()
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(6)
            .inner_margin(egui::Margin::symmetric(8, 3))
            .show(ui, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut view.search)
                        .desired_width(w)
                        .frame(false)
                        .hint_text(RichText::new(tr("database.type_to_search")).color(p.faint)),
                )
            })
            .inner;
        if st.search_focus {
            r.request_focus();
            st.search_focus = false;
        }
        if r.lost_focus() && view.search.is_empty() {
            st.search_open.remove(&view.id);
        }
        ui.add(icons::img(icons::search(), 15.0, p.text));
    } else if icons::button(ui, icons::search(), 15.0, p.muted)
        .on_hover_text(tr("database.search"))
        .clicked()
    {
        st.search_open.insert(view.id);
        st.search_focus = true;
    }

    // Ordenar y filtrar (azules si están activos).
    let sort_c = if view.sorts.is_empty() {
        p.muted
    } else {
        p.accent
    };
    panel_menu(
        ui,
        "sort",
        icons::sort(),
        sort_c,
        tr("database.sort"),
        |ui| {
            changed |= sort_editor(ui, columns, view);
        },
    );
    let filt_c = if view.filters.is_empty() {
        p.muted
    } else {
        p.accent
    };
    panel_menu(
        ui,
        "filter",
        icons::list_filter(),
        filt_c,
        tr("database.filter"),
        |ui| {
            changed |= filter_editor(ui, columns, view);
        },
    );
    (changed, act)
}

/// Píldoras de órdenes y filtros activos bajo la barra, como en Notion.
fn chips(ui: &mut Ui, db: &mut Database) -> bool {
    let vi = ensure_view(db);
    let Database { columns, views, .. } = db;
    let view = &mut views[vi];
    if view.hide_chips || (view.sorts.is_empty() && view.filters.is_empty()) {
        return false;
    }
    let p = pal();
    let mut changed = false;
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
        let chip = |ui: &mut Ui,
                    icon: egui::ImageSource<'static>,
                    text: String,
                    add: &mut dyn FnMut(&mut Ui)| {
            ui.scope(|ui| {
                ghost(ui);
                let w = &mut ui.style_mut().visuals.widgets;
                w.inactive.weak_bg_fill = p.accent.gamma_multiply(0.12);
                w.hovered.weak_bg_fill = p.accent.gamma_multiply(0.2);
                w.open.weak_bg_fill = p.accent.gamma_multiply(0.2);
                for s in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
                    s.corner_radius = egui::CornerRadius::same(7);
                    s.bg_stroke = Stroke::new(1.0, p.accent.gamma_multiply(0.35));
                }
                ui.spacing_mut().button_padding = Vec2::new(9.0, 3.0);
                egui::menu::menu_custom_button(
                    ui,
                    egui::Button::image_and_text(
                        icons::img(icon, 13.0, p.accent),
                        RichText::new(format!("{text}  ▾"))
                            .color(p.accent)
                            .size(12.5)
                            .family(theme::medium()),
                    ),
                    |ui| add(ui),
                );
            });
        };
        if !view.sorts.is_empty() {
            let text = if view.sorts.len() == 1 {
                format!(
                    "{} {}",
                    col_name(columns, view.sorts[0].col),
                    if view.sorts[0].desc { "↓" } else { "↑" }
                )
            } else {
                crate::i18n::tr_n_args("database.sorts", view.sorts.len(), &[])
            };
            chip(ui, icons::sort(), text, &mut |ui| {
                changed |= sort_editor(ui, columns, view)
            });
        }
        for k in 0..view.filters.len() {
            let f = &view.filters[k];
            let mut text = format!(
                "{}: {}",
                col_name(columns, f.col),
                f.op.label().to_lowercase()
            );
            if f.op.needs_value() && !f.value.is_empty() {
                text.push_str(&format!(" {}", f.value));
            }
            chip(ui, icons::list_filter(), text, &mut |ui| {
                changed |= filter_editor(ui, columns, view)
            });
        }
        if ui
            .add(
                egui::Button::new(
                    RichText::new(tr("database.reset"))
                        .color(p.muted)
                        .size(12.5),
                )
                .frame(false),
            )
            .on_hover_cursor(CursorIcon::PointingHand)
            .clicked()
        {
            view.sorts.clear();
            view.filters.clear();
            changed = true;
        }
    });
    changed
}

fn pick_col(
    ui: &mut Ui,
    columns: &[Column],
    target: &mut Option<Id>,
    ok: &dyn Fn(&Column) -> bool,
    none: Option<&str>,
) -> bool {
    let p = pal();
    let mut changed = false;
    if let Some(n) = none
        && ui.selectable_label(target.is_none(), n).clicked()
    {
        *target = None;
        changed = true;
    }
    for c in columns.iter().filter(|c| ok(c)) {
        let r = ui.horizontal(|ui| {
            db_props::col_icon(ui, c, 13.0, p.muted);
            ui.selectable_label(*target == Some(c.id), &c.name)
        });
        if r.inner.clicked() {
            *target = Some(c.id);
            changed = true;
        }
    }
    changed
}

/// Agrupación (tablero, gráficos) o columnas de fecha (calendario, cronograma).
pub(crate) fn group_editor(ui: &mut Ui, columns: &[Column], view: &mut View) -> bool {
    ui.set_min_width(220.0);
    let mut changed = false;
    match view.kind {
        ViewKind::Board => {
            menu_title(ui, tr("database.group_by"));
            changed |= pick_col(
                ui,
                columns,
                &mut view.group_by,
                &|c| c.kind.has_options() && !c.kind.is_multi(),
                None,
            );
        }
        ViewKind::Chart | ViewKind::Dashboard => {
            menu_title(ui, tr("database.group_charts_by"));
            changed |= pick_col(
                ui,
                columns,
                &mut view.group_by,
                &|c| c.kind.groupable(),
                None,
            );
        }
        ViewKind::Calendar | ViewKind::Timeline => {
            menu_title(
                ui,
                if view.kind == ViewKind::Calendar {
                    tr("database.show_the_calendar_by")
                } else {
                    tr("database.start_date")
                },
            );
            changed |= pick_col(
                ui,
                columns,
                &mut view.date_col,
                &|c| {
                    matches!(
                        c.kind,
                        ColumnKind::Date | ColumnKind::CreatedTime | ColumnKind::EditedTime
                    )
                },
                None,
            );
            if view.kind == ViewKind::Timeline {
                ui.separator();
                menu_title(ui, tr("database.end_date"));
                changed |= pick_col(
                    ui,
                    columns,
                    &mut view.end_col,
                    &|c| c.kind == ColumnKind::Date,
                    Some(tr("database.none_one_day")),
                );
            }
        }
        _ => {}
    }
    changed
}

/// Selector de propiedad con su icono.
pub(crate) fn col_menu(ui: &mut Ui, columns: &[Column], col: &mut Id) -> bool {
    let p = pal();
    let mut changed = false;
    let cur = columns.iter().find(|c| c.id == *col);
    let icon = cur.map(|c| kind_svg(c.kind)).unwrap_or_else(icons::type_);
    ui.menu_image_text_button(
        icons::img(icon, 13.0, p.muted),
        col_name(columns, *col),
        |ui| {
            ui.set_min_width(200.0);
            for c in columns {
                if icons::menu_item(ui, kind_svg(c.kind), &c.name, None).clicked() {
                    *col = c.id;
                    changed = true;
                    ui.close_menu();
                }
            }
        },
    );
    changed
}

pub(crate) fn sort_editor(ui: &mut Ui, columns: &[Column], view: &mut View) -> bool {
    let p = pal();
    let mut changed = false;
    ui.set_min_width(320.0);
    menu_title(ui, tr("database.sort"));
    let mut remove = None;
    for (k, s) in view.sorts.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            changed |= col_menu(ui, columns, &mut s.col);
            ui.menu_button(
                if s.desc {
                    tr("database.descending")
                } else {
                    tr("database.ascending")
                },
                |ui| {
                    for (desc, t) in [
                        (false, tr("database.ascending")),
                        (true, tr("database.descending")),
                    ] {
                        if ui.selectable_label(s.desc == desc, t).clicked() {
                            s.desc = desc;
                            changed = true;
                            ui.close_menu();
                        }
                    }
                },
            );
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                if icons::button(ui, icons::x(), 12.0, p.muted)
                    .on_hover_text(tr("database.remove"))
                    .clicked()
                {
                    remove = Some(k);
                }
            });
        });
    }
    if let Some(k) = remove {
        view.sorts.remove(k);
        changed = true;
    }
    if view.sorts.is_empty() {
        ui.label(
            RichText::new(tr("database.no_sorts_rows_are_shown"))
                .color(p.faint)
                .size(12.0),
        );
    }
    ui.add_space(2.0);
    if icons::menu_item(ui, icons::plus(), tr("database.add_sort"), None).clicked() {
        let next = columns
            .iter()
            .find(|c| !view.sorts.iter().any(|s| s.col == c.id))
            .unwrap_or(&columns[0])
            .id;
        view.sorts.push(Sort {
            col: next,
            desc: false,
        });
        changed = true;
    }
    if !view.sorts.is_empty()
        && icons::menu_item(
            ui,
            icons::trash(),
            tr("database.remove_sort"),
            Some(p.danger),
        )
        .clicked()
    {
        view.sorts.clear();
        changed = true;
    }
    changed
}

pub(crate) fn filter_editor(ui: &mut Ui, columns: &[Column], view: &mut View) -> bool {
    let p = pal();
    let mut changed = false;
    ui.set_min_width(420.0);
    menu_title(ui, tr("database.filters"));
    let mut remove = None;
    let count = view.filters.len();
    for (k, f) in view.filters.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            let lead = match (k, view.match_any) {
                (0, _) => tr("database.where"),
                (_, false) => "Y",
                (_, true) => "O",
            };
            ui.add_sized(
                Vec2::new(46.0, 20.0),
                egui::Label::new(RichText::new(lead).color(p.muted).size(12.5)),
            );
            changed |= col_menu(ui, columns, &mut f.col);
            ui.menu_button(f.op.label(), |ui| {
                for op in FilterOp::ALL {
                    if ui.selectable_label(f.op == op, op.label()).clicked() {
                        f.op = op;
                        changed = true;
                        ui.close_menu();
                    }
                }
            });
            if f.op.needs_value() {
                changed |= ui
                    .add(
                        egui::TextEdit::singleline(&mut f.value)
                            .desired_width(110.0)
                            .hint_text(tr("database.value")),
                    )
                    .changed();
            }
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                if icons::button(ui, icons::x(), 12.0, p.muted)
                    .on_hover_text(tr("database.remove"))
                    .clicked()
                {
                    remove = Some(k);
                }
            });
        });
    }
    if let Some(k) = remove {
        view.filters.remove(k);
        changed = true;
    }
    if count == 0 {
        ui.label(
            RichText::new(tr("database.no_filters_add_one_to"))
                .color(p.faint)
                .size(12.0),
        );
    }
    if view.filters.len() > 1 {
        ui.horizontal(|ui| {
            changed |= ui
                .radio_value(&mut view.match_any, false, tr("database.match_all_and"))
                .changed();
            changed |= ui
                .radio_value(&mut view.match_any, true, tr("database.match_any_or"))
                .changed();
        });
    }
    ui.add_space(2.0);
    // «Añadir filtro» abre primero la lista de propiedades (como Notion) en vez de crear un
    // filtro ya hecho sobre la primera columna.
    let adding_id = ui.id().with("filter-adding");
    let adding: bool = ui.data_mut(|d| d.get_temp(adding_id)).unwrap_or(false);
    if adding {
        ui.label(
            RichText::new(tr("database.filter_by"))
                .size(11.5)
                .color(p.muted),
        );
        for c in columns {
            let r = icons::menu_item(ui, kind_svg(c.kind), &c.name, None);
            if r.clicked() {
                let (op, value) = match c.kind {
                    ColumnKind::Checkbox => (FilterOp::Eq, "true".to_string()),
                    k if k.is_multi() || matches!(k, ColumnKind::Select | ColumnKind::Status) => {
                        (FilterOp::Eq, String::new())
                    }
                    _ => (FilterOp::Contains, String::new()),
                };
                view.filters.push(Filter {
                    col: c.id,
                    op,
                    value,
                });
                changed = true;
                ui.data_mut(|d| d.insert_temp(adding_id, false));
            }
        }
    } else if icons::menu_item(ui, icons::plus(), tr("database.add_filter"), None).clicked() {
        ui.data_mut(|d| d.insert_temp(adding_id, true));
    }
    if !view.filters.is_empty() || !view.sorts.is_empty() {
        let (ic, txt) = if view.hide_chips {
            (icons::eye(), tr("database.show_active_filters"))
        } else {
            (icons::eye_off(), tr("database.hide_active_filters"))
        };
        if icons::menu_item(ui, ic, txt, None).clicked() {
            view.hide_chips = !view.hide_chips;
            changed = true;
        }
    }
    if !view.filters.is_empty()
        && icons::menu_item(
            ui,
            icons::trash(),
            tr("database.remove_filters"),
            Some(p.danger),
        )
        .clicked()
    {
        view.filters.clear();
        changed = true;
    }
    changed
}

fn content(ui: &mut Ui, db: &mut Database, st: &mut DbUi, embedded: bool) -> bool {
    let vi = ensure_view(db);
    let mut view = db.views[vi].clone();
    let changed = match view.kind {
        ViewKind::Table => return table(ui, db, st, embedded),
        ViewKind::Gallery => {
            let c = gallery(ui, db, st);
            return card_editor(ui, db, st) | c;
        }
        ViewKind::List => {
            let c = list(ui, db, st);
            return card_editor(ui, db, st) | c;
        }
        ViewKind::Board => {
            let c = board(ui, db, st);
            return card_editor(ui, db, st) | c;
        }
        ViewKind::Calendar => db_views::calendar_view(ui, db, st, &view, embedded),
        ViewKind::Timeline => db_views::timeline(ui, db, st, &view),
        ViewKind::Chart => db_views::chart(ui, db, st, &mut view),
        ViewKind::Dashboard => db_views::dashboard(ui, db, st, &view),
        ViewKind::Feed => db_views::feed(ui, db, st, &view),
        ViewKind::Map => db_views::map(ui, db, st, &view),
    };
    if db.views[vi].chart != view.chart {
        db.views[vi].chart = view.chart;
        return true;
    }
    changed
}

/// Columna de la tabla que se está arrastrando.
struct ColDrag(Id);
/// Fila de la tabla que se está arrastrando por su asa.
struct TableRowDrag(Id);

/// Etiqueta flotante que sigue al puntero mientras se arrastra algo.
fn drag_ghost(ctx: &egui::Context, text: &str) {
    let Some(pp) = ctx.pointer_interact_pos() else {
        return;
    };
    let p = pal();
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Tooltip,
        egui::Id::new("drag-ghost"),
    ));
    let galley =
        painter.layout_no_wrap(text.to_string(), FontId::new(13.5, theme::medium()), p.text);
    let rect = Rect::from_min_size(
        pp + Vec2::new(14.0, -16.0),
        Vec2::new(galley.size().x + 28.0, 32.0),
    );
    painter.add(
        egui::Shadow {
            offset: [0, 4],
            blur: 14,
            spread: 0,
            color: egui::Color32::from_black_alpha(50),
        }
        .as_shape(rect, 8),
    );
    painter.rect(
        rect,
        8.0,
        p.card,
        Stroke::new(1.0, p.border),
        egui::StrokeKind::Inside,
    );
    painter.rect_filled(
        Rect::from_min_size(rect.min + Vec2::new(0.0, 6.0), Vec2::new(3.0, 20.0)),
        2.0,
        p.accent,
    );
    painter.galley(
        egui::pos2(rect.left() + 14.0, rect.center().y - galley.size().y / 2.0),
        galley,
        p.text,
    );
    ctx.set_cursor_icon(CursorIcon::Grabbing);
}

fn table(ui: &mut Ui, db: &mut Database, st: &mut DbUi, embedded: bool) -> bool {
    let p = pal();
    let mut changed = false;
    let vi = ensure_view(db);
    let view = db.views[vi].clone();
    let mut rows_idx = visible(db, st, &view);
    // Cálculos del pie de columnas (sobre todas las filas visibles de la vista).
    let calc_vals: Vec<(Id, Calc, String)> = {
        let empty = Computed::default();
        let comp = st.comps.get(&db.id).unwrap_or(&empty);
        view.calcs
            .iter()
            .filter(|(c, _)| db.column(*c).is_some())
            .map(|(c, f)| (*c, *f, db.calc(*c, &rows_idx, *f, comp)))
            .collect()
    };
    // Límite de carga: se muestran las primeras filas y un botón para ver más.
    let total_rows = rows_idx.len();
    if view.limit > 0 {
        let shown = view.limit as usize + st.extra_rows.get(&view.id).copied().unwrap_or(0);
        rows_idx.truncate(shown);
    }
    // Color condicional por fila.
    let row_bg: HashMap<Id, egui::Color32> = match st.comps.get(&db.id) {
        Some(comp) if !view.colors.is_empty() => rows_idx
            .iter()
            .filter_map(|&ri| {
                let row = &db.rows[ri];
                db.row_color(row, &view, comp)
                    .map(|c| (row.id, theme::tag_colors(c).0))
            })
            .collect(),
        _ => HashMap::new(),
    };
    let locked = db.locked;
    let vlines = view.v_lines;
    let vis_cols: Vec<usize> = (0..db.columns.len())
        .filter(|&c| c == 0 || !view.hidden.contains(&db.columns[c].id))
        .collect();
    let db_id = db.id;
    let infos = col_infos(db);
    let mut ops: Vec<ColOp> = vec![];
    let mut delete_row: Option<Id> = None;
    let mut add_col: Option<(ColumnKind, Option<&'static str>)> = None;
    let ctx = ui.ctx().clone();
    let col_drag = egui::DragAndDrop::payload::<ColDrag>(&ctx).map(|d| d.0);
    let row_drag = egui::DragAndDrop::payload::<TableRowDrag>(&ctx).map(|d| d.0);
    // Con un orden activo, mover filas a mano no tendría efecto visible.
    let can_move_rows = view.sorts.is_empty();
    let mut head_rects: Vec<(usize, Rect)> = vec![];
    let mut row_rects: Vec<(Id, Rect)> = vec![];
    let Database {
        columns,
        rows,
        templates,
        default_template,
        ..
    } = db;

    // Solo líneas horizontales, como pidió el usuario; la fila se resalta al pasar.
    let line = Stroke::new(1.0, p.border);
    let grid = move |ui: &Ui, top: bool| {
        let r = ui.max_rect();
        let row_hover = ui.input(|i| i.pointer.hover_pos()).is_some_and(|pp| {
            crate::theme::pointer_on(ui, pp)
                && r.y_range().contains(pp.y)
                && ui.clip_rect().expand2(Vec2::new(2000.0, 0.0)).contains(pp)
        });
        if row_hover && !top {
            ui.painter().rect_filled(r, 0.0, p.hover);
        }
        if top {
            ui.painter().hline(r.x_range(), r.top() + 0.5, line);
        }
        ui.painter().hline(r.x_range(), r.bottom() - 0.5, line);
        if vlines {
            ui.painter().vline(r.right() - 0.5, r.y_range(), line);
        }
        row_hover
    };
    ui.push_id(("tbl", db_id, view.id), |ui| {
        egui::ScrollArea::horizontal().id_salt("h").show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            // Sin líneas verticales: el asa para redimensionar solo se ve al pasar el ratón.
            ui.visuals_mut().widgets.noninteractive.bg_stroke = Stroke::NONE;
            // Alto de cada fila: crece si hay columnas con el contenido ajustado.
            let widths: HashMap<usize, f32> = ctx
                .data(|d| d.get_temp::<Vec<(usize, f32)>>(egui::Id::new(("tbl-w", view.id))))
                .unwrap_or_default()
                .into_iter()
                .collect();
            let body_font = egui::TextStyle::Body.resolve(&ctx.style());
            let heights: Vec<f32> = rows_idx
                .iter()
                .map(|&ri| {
                    let row = &rows[ri];
                    let mut h = 36.0_f32;
                    for &c in &vis_cols {
                        let col = &columns[c];
                        if !col.kind.wrappable() || !view.wraps(col.id) {
                            continue;
                        }
                        let text = if col.kind == ColumnKind::Formula {
                            st.comps
                                .get(&db_id)
                                .and_then(|x| x.get(row.id, col.id))
                                .unwrap_or("")
                                .to_string()
                        } else {
                            row.text(col.id)
                        };
                        let extra = if c == 0 && !row.icon.is_empty() {
                            40.0
                        } else {
                            26.0
                        };
                        let saved = view
                            .col_widths
                            .iter()
                            .find(|(id, _)| *id == col.id)
                            .map(|x| x.1);
                        let w = (widths.get(&c).copied().or(saved).unwrap_or(if c == 0 {
                            280.0
                        } else {
                            180.0
                        }) - extra)
                            .max(40.0);
                        let g = ctx.fonts(|f| f.layout(text, body_font.clone(), p.text, w));
                        h = h.max(g.size().y + 16.0);
                    }
                    h
                })
                .collect();
            let mut tb = TableBuilder::new(ui)
                .striped(false)
                .resizable(true)
                .vscroll(!embedded)
                .auto_shrink([false, true])
                .cell_layout(Layout::left_to_right(egui::Align::Center));
            tb = tb.column(TCol::exact(24.0).resizable(false));
            for (k, &c) in vis_cols.iter().enumerate() {
                let saved = view
                    .col_widths
                    .iter()
                    .find(|(id, _)| *id == columns[c].id)
                    .map(|x| x.1);
                tb = tb.column(
                    TCol::initial(saved.unwrap_or(if k == 0 { 280.0 } else { 180.0 }))
                        .at_least(80.0)
                        .clip(true),
                );
            }
            tb = tb.column(TCol::exact(44.0).resizable(false));
            tb.header(36.0, |mut h| {
                h.col(|_| {});
                for &c in &vis_cols {
                    h.col(|ui| {
                        grid(ui, true);
                        let rect = ui.max_rect();
                        head_rects.push((c, rect));
                        let col = &mut columns[c];
                        // Arrastrar la cabecera mueve la columna (el título se queda primero).
                        if c != 0 {
                            let d = ui.interact(
                                rect,
                                egui::Id::new(("col-drag", col.id)),
                                Sense::drag(),
                            );
                            if d.drag_started() {
                                egui::DragAndDrop::set_payload(&ctx, ColDrag(col.id));
                            }
                            if d.hovered() && col_drag.is_none() {
                                ui.ctx().set_cursor_icon(CursorIcon::Grab);
                            }
                        }
                        if col_drag == Some(col.id) {
                            ui.painter()
                                .rect_filled(rect, 0.0, p.accent.gamma_multiply(0.08));
                        }
                        ui.add_space(2.0);
                        let label = RichText::new(&col.name)
                            .color(p.muted)
                            .family(theme::medium())
                            .size(13.0);
                        let comp = st.comps.get(&db_id);
                        ui.scope(|ui| {
                            ghost(ui);
                            ui.spacing_mut().button_padding = Vec2::new(6.0, 4.0);
                            // Las fórmulas abren directamente su editor.
                            if col.kind == ColumnKind::Formula && c != 0 {
                                let b = ui.add(head_button(col, label.clone()));
                                head_overlay(ui, col, b.rect);
                                if b.clicked() {
                                    crate::formula_ui::request_open(ui.ctx(), col.id);
                                }
                                return;
                            }
                            let hb = head_button(col, label);
                            let m = egui::menu::menu_custom_button(ui, hb, |ui| {
                                crate::db_menus::header_menu(
                                    ui,
                                    col,
                                    c == 0,
                                    &view,
                                    &mut ops,
                                    (&mut st.new_option, &mut st.type_search),
                                    &infos,
                                    comp,
                                    &mut changed,
                                )
                            });
                            head_overlay(ui, col, m.response.rect);
                        });
                    });
                }
                h.col(|ui| {
                    grid(ui, true);
                    ui.add_space(6.0);
                    if locked {
                        return;
                    }
                    icon_menu(
                        ui,
                        icons::plus(),
                        p.muted,
                        tr("database.add_property"),
                        |ui| {
                            if let Some(k) = db_props::type_picker(ui, None, &mut st.type_search) {
                                add_col = Some(k);
                                ui.close_menu();
                            }
                        },
                    );
                });
            })
            .body(|body| {
                body.heterogeneous_rows(heights.iter().copied(), |mut trow| {
                    let ri = rows_idx[trow.index()];
                    let row = &mut rows[ri];
                    // Asa para arrastrar la fila (fuera de la cuadrícula, como en Notion).
                    trow.col(|ui| {
                        let r = ui.max_rect();
                        row_rects.push((row.id, r));
                        if !can_move_rows {
                            return;
                        }
                        let resp =
                            ui.interact(r, egui::Id::new(("row-grip", row.id)), Sense::drag());
                        let row_hover = ui.input(|i| i.pointer.hover_pos()).is_some_and(|pp| {
                            crate::theme::pointer_on(ui, pp)
                                && r.y_range().contains(pp.y)
                                && ui.clip_rect().expand2(Vec2::new(2000.0, 0.0)).contains(pp)
                        });
                        if (row_hover && row_drag.is_none()) || row_drag == Some(row.id) {
                            let c = if resp.hovered() { p.text } else { p.faint };
                            if resp.hovered() {
                                ui.painter().rect_filled(
                                    Rect::from_center_size(r.center(), Vec2::new(18.0, 24.0)),
                                    4.0,
                                    p.selected,
                                );
                            }
                            icons::paint(
                                ui,
                                icons::grip(),
                                Rect::from_center_size(r.center(), Vec2::splat(14.0)),
                                c,
                            );
                        }
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::Grab);
                        }
                        if resp.drag_started() {
                            egui::DragAndDrop::set_payload(&ctx, TableRowDrag(row.id));
                        }
                    });
                    for &c in &vis_cols {
                        trow.col(|ui| {
                            if let Some(bg) = row_bg.get(&row.id) {
                                ui.painter().rect_filled(
                                    ui.max_rect(),
                                    0.0,
                                    bg.gamma_multiply(0.6),
                                );
                            }
                            let hover = grid(ui, false);
                            if row_drag == Some(row.id) {
                                ui.painter().rect_filled(
                                    ui.max_rect(),
                                    0.0,
                                    p.accent.gamma_multiply(0.08),
                                );
                            }
                            ui.add_space(8.0);
                            let rect = ui.max_rect();
                            if c == 0 && !view.hide_icon && !row.icon.is_empty() {
                                emoji::icon(ui, &row.icon, 15.0, Sense::hover());
                                ui.add_space(4.0);
                            }
                            st.wrap_cell = columns[c].kind.wrappable() && view.wraps(columns[c].id);
                            changed |= db_props::cell(ui, db_id, &mut columns[c], row, st);
                            st.wrap_cell = false;
                            // Botón "Abrir" sobre el título al pasar el ratón, como en Notion.
                            if c == 0 && hover && row_drag.is_none() {
                                let br = Rect::from_min_size(
                                    egui::pos2(rect.right() - 80.0, rect.center().y - 12.0),
                                    Vec2::new(72.0, 24.0),
                                );
                                let b = ui.put(
                                    br,
                                    egui::Button::image_and_text(
                                        icons::img(icons::arrow_up_right(), 12.0, p.muted),
                                        RichText::new(tr("database.open"))
                                            .size(11.5)
                                            .color(p.muted)
                                            .family(theme::medium()),
                                    )
                                    .fill(p.bg)
                                    .stroke(Stroke::new(1.0, p.border))
                                    .corner_radius(4),
                                );
                                if b.clicked() {
                                    st.open_row = Some((db_id, row.id));
                                }
                            }
                        });
                    }
                    trow.col(|ui| {
                        let hover = grid(ui, false);
                        ui.add_space(8.0);
                        // El botón sigue mientras su menú está abierto: si no, al bajar hacia
                        // el menú se sale de la fila, el botón desaparece y el menú se cierra.
                        let open_id = egui::Id::new(("row-menu-open", row.id));
                        let was_open = ui.data(|d| d.get_temp::<bool>(open_id).unwrap_or(false));
                        if hover || was_open {
                            // Id propio por fila: egui guarda el estado del menú por contenedor y,
                            // si todas las filas comparten id, al pasar por el «…» de otra fila
                            // el menú salta a ella y se cierra.
                            ui.push_id(("row-more", row.id), |ui| {
                                let mut shown = false;
                                ui.menu_image_button(
                                    icons::img(icons::more(), 14.0, p.faint),
                                    |ui| {
                                        // Solo se ejecuta mientras el menú está abierto.
                                        shown = true;
                                        if icons::menu_item(
                                            ui,
                                            icons::arrow_up_right(),
                                            tr("database.open"),
                                            None,
                                        )
                                        .clicked()
                                        {
                                            st.open_row = Some((db_id, row.id));
                                            ui.close_menu();
                                        }
                                        if icons::menu_item(
                                            ui,
                                            icons::trash(),
                                            tr("database.delete_row"),
                                            Some(p.danger),
                                        )
                                        .clicked()
                                        {
                                            delete_row = Some(row.id);
                                            ui.close_menu();
                                        }
                                    },
                                );
                                ui.data_mut(|d| d.insert_temp(open_id, shown));
                            });
                        }
                    });
                });
            });
        });
    });

    // Guarda los anchos que el usuario dio a las columnas (al soltar el ratón).
    if !head_rects.is_empty() && !ctx.input(|i| i.pointer.primary_down()) {
        let mut upd: Vec<(Id, f32)> = vec![];
        for (c, r) in &head_rects {
            let id = columns[*c].id;
            let default = if *c == 0 { 280.0 } else { 180.0 };
            let cur = view
                .col_widths
                .iter()
                .find(|(i, _)| *i == id)
                .map(|x| x.1)
                .unwrap_or(default);
            if (r.width() - cur).abs() > 2.0 {
                upd.push((id, r.width().round()));
            }
        }
        if !upd.is_empty() {
            let v = &mut db.views[vi];
            for (id, w) in upd {
                match v.col_widths.iter_mut().find(|(i, _)| *i == id) {
                    Some(e) => e.1 = w,
                    None => v.col_widths.push((id, w)),
                }
            }
            changed = true;
        }
    }
    ctx.data_mut(|d| {
        d.insert_temp(
            egui::Id::new(("tbl-w", view.id)),
            head_rects
                .iter()
                .map(|(c, r)| (*c, r.width()))
                .collect::<Vec<_>>(),
        )
    });

    // Soltar una columna: se inserta delante de la cabecera bajo el puntero.
    if let Some(src) = col_drag
        && let Some(pp) = ctx.pointer_interact_pos()
    {
        let name = columns
            .iter()
            .find(|c| c.id == src)
            .map(|c| c.name.clone())
            .unwrap_or_default();
        drag_ghost(&ctx, &name);
        let movable: Vec<&(usize, Rect)> = head_rects.iter().filter(|(c, _)| *c != 0).collect();
        let bottom = row_rects.last().map(|(_, r)| r.bottom()).unwrap_or(0.0);
        let target = movable
            .iter()
            .find(|(_, r)| pp.x < r.center().x)
            .map(|(c, r)| (*c, r.left()));
        let target = target.or_else(|| movable.last().map(|(c, r)| (*c + 1, r.right())));
        if let Some((t, x)) = target
            && let Some((_, top)) = head_rects.first()
        {
            ui.painter().with_clip_rect(ctx.screen_rect()).vline(
                x,
                top.top()..=bottom.max(top.bottom()),
                Stroke::new(2.0, p.accent),
            );
            if ctx.input(|i| i.pointer.any_released())
                && let Some(s) = columns.iter().position(|c| c.id == src)
            {
                {
                    let col = columns.remove(s);
                    let t = if s < t { t - 1 } else { t }.clamp(1, columns.len());
                    columns.insert(t, col);
                    changed = true;
                }
            }
        }
        if ctx.input(|i| i.pointer.any_released()) {
            egui::DragAndDrop::clear_payload(&ctx);
        }
    }

    // Soltar una fila: se coloca encima o debajo de la fila bajo el puntero.
    if let Some(src) = row_drag
        && let Some(pp) = ctx.pointer_interact_pos()
    {
        let title = rows
            .iter()
            .find(|r| r.id == src)
            .map(|r| r.text(columns[0].id))
            .unwrap_or_default();
        drag_ghost(
            &ctx,
            if title.trim().is_empty() {
                tr("database.untitled")
            } else {
                &title
            },
        );
        let left = head_rects.first().map(|(_, r)| r.left()).unwrap_or(0.0);
        let right = head_rects.last().map(|(_, r)| r.right()).unwrap_or(0.0);
        let hit = row_rects
            .iter()
            .find(|(_, r)| pp.y < r.center().y)
            .map(|(id, r)| (*id, false, r.top()));
        let hit = hit.or_else(|| row_rects.last().map(|(id, r)| (*id, true, r.bottom())));
        if let Some((target, after, y)) = hit {
            ui.painter().with_clip_rect(ctx.screen_rect()).hline(
                left..=right,
                y,
                Stroke::new(2.0, p.accent),
            );
            if ctx.input(|i| i.pointer.any_released())
                && target != src
                && let Some(s) = rows.iter().position(|r| r.id == src)
            {
                let row = rows.remove(s);
                let t = rows
                    .iter()
                    .position(|r| r.id == target)
                    .map(|t| if after { t + 1 } else { t })
                    .unwrap_or(rows.len());
                rows.insert(t, row);
                changed = true;
            }
        }
        if ctx.input(|i| i.pointer.any_released()) {
            egui::DragAndDrop::clear_payload(&ctx);
        }
    }

    ui.add_space(2.0);
    if add_row_button(ui, tr("database.new_row")).clicked() {
        let tpl = default_template.and_then(|t| templates.iter().find(|r| r.id == t));
        rows.push(tpl.map(|t| t.instantiate()).unwrap_or_default());
        changed = true;
    }
    if view.limit > 0 && total_rows > rows_idx.len() {
        let rest = total_rows - rows_idx.len();
        let more = (view.limit as usize).min(rest);
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            if ui
                .add(
                    egui::Button::new(
                        RichText::new(crate::i18n::tr_args(
                            "database.show_more",
                            &[("more", more.to_string())],
                        ))
                        .size(12.5)
                        .color(p.muted),
                    )
                    .frame(false),
                )
                .clicked()
            {
                *st.extra_rows.entry(view.id).or_insert(0) += more;
            }
        });
    }
    if !calc_vals.is_empty() {
        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 26.0), Sense::hover());
        for (c, f, v) in &calc_vals {
            let Some(idx) = columns.iter().position(|x| x.id == *c) else {
                continue;
            };
            let Some((_, hr)) = head_rects.iter().find(|(i, _)| *i == idx) else {
                continue;
            };
            ui.painter()
                .with_clip_rect(Rect::from_x_y_ranges(hr.x_range(), r.y_range()))
                .text(
                    egui::pos2(hr.right() - 8.0, r.center().y),
                    egui::Align2::RIGHT_CENTER,
                    if v.is_empty() {
                        f.label().to_string()
                    } else {
                        format!("{}  {}", f.label(), v)
                    },
                    FontId::new(12.0, theme::medium()),
                    p.muted,
                );
        }
    }
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        ui.label(
            RichText::new(crate::i18n::tr_args(
                "database.count",
                &[("total_rows", total_rows.to_string())],
            ))
            .size(11.5)
            .color(p.faint)
            .family(theme::medium()),
        );
    });

    if let Some((k, name)) = add_col {
        let base = name.unwrap_or(k.label());
        let mut n = 1;
        let mut name = base.to_string();
        while columns.iter().any(|c| c.name == name) {
            n += 1;
            name = format!("{base} {n}");
        }
        columns.push(Column::new(&name, k));
        changed = true;
    }
    if let Some(id) = delete_row {
        rows.retain(|r| r.id != id);
        changed = true;
    }
    if !ops.is_empty() {
        changed = true;
        apply_col_ops(db, vi, ops);
    }
    changed
}

pub(crate) fn apply_col_ops(db: &mut Database, vi: usize, ops: Vec<ColOp>) {
    for op in ops {
        match op {
            ColOp::Wrap(id) => {
                let v = &mut db.views[vi];
                if v.wrap_all {
                    // Con «ajustar todo», cada columna se puede soltar: pasa a lista explícita.
                    v.wrap_all = false;
                    v.wrap_cols = db
                        .columns
                        .iter()
                        .map(|c| c.id)
                        .filter(|c| *c != id)
                        .collect();
                } else if v.wrap_cols.contains(&id) {
                    v.wrap_cols.retain(|c| *c != id);
                } else {
                    v.wrap_cols.push(id);
                }
            }
            ColOp::Delete(id) => {
                db.columns.retain(|c| c.id != id);
                for r in &mut db.rows {
                    r.cells.remove(&id);
                }
                for v in &mut db.views {
                    v.filters.retain(|f| f.col != id);
                    v.sorts.retain(|s| s.col != id);
                    if v.group_by == Some(id) {
                        v.group_by = None;
                    }
                }
            }
            ColOp::Sort(id, desc) => db.views[vi].sorts = vec![Sort { col: id, desc }],
            ColOp::Hide(id) => db.views[vi].hidden.push(id),
            ColOp::RenameOption(col, old, new) => {
                for r in &mut db.rows {
                    match r.cells.get_mut(&col) {
                        Some(Cell::Text(s)) if *s == old => *s = new.clone(),
                        Some(Cell::Tags(t)) => t
                            .iter_mut()
                            .filter(|x| **x == old)
                            .for_each(|x| *x = new.clone()),
                        _ => {}
                    }
                }
            }
            ColOp::Filter(id) => {
                let v = &mut db.views[vi];
                if !v.filters.iter().any(|f| f.col == id) {
                    v.filters.push(Filter {
                        col: id,
                        op: FilterOp::Contains,
                        value: String::new(),
                    });
                }
            }
            ColOp::Group(id) => {
                let v = &mut db.views[vi];
                v.group_by = if v.group_by == Some(id) {
                    None
                } else {
                    Some(id)
                };
            }
            ColOp::Calc(id, f) => {
                let v = &mut db.views[vi];
                v.calcs.retain(|c| c.0 != id);
                if let Some(f) = f {
                    v.calcs.push((id, f));
                }
            }
            ColOp::Insert(id, right) => {
                if let Some(i) = db.columns.iter().position(|c| c.id == id) {
                    let base = tr("database.new_property");
                    let mut n = 1;
                    let mut name = base.to_string();
                    while db.columns.iter().any(|c| c.name == name) {
                        n += 1;
                        name = format!("{base} {n}");
                    }
                    let at = if right { i + 1 } else { i.max(1) };
                    db.columns.insert(at, Column::new(&name, ColumnKind::Text));
                }
            }
            ColOp::Duplicate(id) => {
                if let Some(i) = db.columns.iter().position(|c| c.id == id) {
                    let mut c = db.columns[i].clone();
                    c.id = new_id();
                    c.rel_back = None;
                    c.rel_two_way = false;
                    let base = crate::i18n::tr_args("database.copy", &[("n0", c.name.to_string())]);
                    let mut name = base.clone();
                    let mut n = 1;
                    while db.columns.iter().any(|x| x.name == name) {
                        n += 1;
                        name = format!("{base} {n}");
                    }
                    c.name = name;
                    for r in &mut db.rows {
                        if let Some(v) = r.cells.get(&id).cloned() {
                            r.cells.insert(c.id, v);
                        }
                    }
                    db.columns.insert(i + 1, c);
                }
            }
            ColOp::DeleteOption(col, name) => {
                if let Some(c) = db.columns.iter_mut().find(|c| c.id == col) {
                    c.options.retain(|o| o.name != name);
                }
                for r in &mut db.rows {
                    match r.cells.get_mut(&col) {
                        Some(Cell::Text(s)) if *s == name => s.clear(),
                        Some(Cell::Tags(t)) => t.retain(|x| *x != name),
                        _ => {}
                    }
                }
            }
        }
    }
}

/// Filas visibles usando los valores calculados (para filtrar/ordenar por fórmulas).
fn visible(db: &Database, st: &DbUi, view: &View) -> Vec<usize> {
    match st.comps.get(&db.id) {
        Some(c) => db.visible_rows_with(view, c),
        None => db.visible_rows(view),
    }
}

fn col_infos(db: &Database) -> Vec<ColInfo> {
    db.columns
        .iter()
        .map(|c| (c.id, c.name.clone(), c.kind, c.relation))
        .collect()
}

/// Ajustes de la propiedad (tipo, configuración propia y opciones), sin acciones de vista.
#[allow(clippy::too_many_arguments)]
pub(crate) fn column_edit(
    ui: &mut Ui,
    col: &mut Column,
    is_title: bool,
    with_head: bool,
    ops: &mut Vec<ColOp>,
    (new_opt, type_search): (&mut String, &mut String),
    infos: &[ColInfo],
    comp: Option<&Computed>,
    changed: &mut bool,
) {
    let p = pal();
    ui.set_min_width(260.0);
    if with_head {
        *changed |= ui
            .add(egui::TextEdit::singleline(&mut col.name).hint_text(tr("database.property_name")))
            .changed();
    }
    if with_head && !is_title {
        ui.add_space(2.0);
        ui.menu_image_text_button(
            icons::img(kind_svg(col.kind), 14.0, p.muted),
            RichText::new(crate::i18n::tr_args(
                "database.type",
                &[("n0", (col.kind.label()).to_string())],
            )),
            |ui| {
                if let Some((k, _)) = db_props::type_picker(ui, Some(col.kind), type_search) {
                    if col.kind != k {
                        col.kind = k;
                        col.init_kind();
                        *changed = true;
                    }
                    ui.close_menu();
                }
            },
        );
    }
    if !is_title {
        let others: Vec<ColInfo> = infos.iter().filter(|c| c.0 != col.id).cloned().collect();
        if matches!(
            col.kind,
            ColumnKind::Relation
                | ColumnKind::Rollup
                | ColumnKind::Formula
                | ColumnKind::Button
                | ColumnKind::UniqueId
        ) {
            ui.separator();
            *changed |= db_props::kind_settings(ui, col, &others, comp);
        }
    }
    if col.kind.has_options() {
        ui.separator();
        ui.label(RichText::new(tr("database.options")).small().color(p.muted));
        let mut del = None;
        for o in col.options.iter_mut() {
            ui.horizontal(|ui| {
                let (bg, _) = theme::tag_colors(o.color);
                let (r, resp) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::click());
                ui.painter().rect_filled(r, 3.0, bg);
                if resp.on_hover_text(tr("database.change_color")).clicked() {
                    o.color = (o.color + 1) % theme::TAG_COUNT;
                    *changed = true;
                }
                let old = o.name.clone();
                if ui
                    .add(egui::TextEdit::singleline(&mut o.name).desired_width(140.0))
                    .changed()
                {
                    ops.push(ColOp::RenameOption(col.id, old, o.name.clone()));
                    *changed = true;
                }
                if ui.small_button("✕").clicked() {
                    del = Some(o.name.clone());
                }
            });
        }
        if let Some(n) = del {
            ops.push(ColOp::DeleteOption(col.id, n));
        }
        ui.horizontal(|ui| {
            let r = ui.add(
                egui::TextEdit::singleline(new_opt)
                    .desired_width(150.0)
                    .hint_text(tr("database.new_option")),
            );
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (ui.button(tr("database.add")).clicked() || enter) && !new_opt.trim().is_empty() {
                let color = col.options.len() as u8 % theme::TAG_COUNT;
                col.options.push(SelectOption {
                    name: new_opt.trim().to_string(),
                    color,
                });
                new_opt.clear();
                *changed = true;
            }
        });
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn column_menu(
    ui: &mut Ui,
    col: &mut Column,
    is_title: bool,
    ops: &mut Vec<ColOp>,
    texts: (&mut String, &mut String),
    infos: &[ColInfo],
    comp: Option<&Computed>,
    changed: &mut bool,
) {
    let p = pal();
    column_edit(ui, col, is_title, true, ops, texts, infos, comp, changed);
    ui.separator();
    if icons::menu_item(ui, icons::arrow_up(), tr("database.sort_ascending"), None).clicked() {
        ops.push(ColOp::Sort(col.id, false));
        ui.close_menu();
    }
    if icons::menu_item(
        ui,
        icons::arrow_down(),
        tr("database.sort_descending"),
        None,
    )
    .clicked()
    {
        ops.push(ColOp::Sort(col.id, true));
        ui.close_menu();
    }
    if !is_title {
        if icons::menu_item(ui, icons::eye_off(), tr("database.hide"), None).clicked() {
            ops.push(ColOp::Hide(col.id));
            ui.close_menu();
        }
        if icons::menu_item(
            ui,
            icons::trash(),
            tr("database.delete_property"),
            Some(p.danger),
        )
        .clicked()
        {
            ops.push(ColOp::Delete(col.id));
            ui.close_menu();
        }
    }
}

/// Propiedades no vacías de una fila (excepto el título), para tarjetas.
/// Hueco de una propiedad visible sin contenido: icono y nombre atenuados. Al pulsarlo se abre
/// su editor allí mismo (ver `card_editor`).
fn empty_slot(ui: &mut Ui, c: &Column, row: &Row) {
    let p = pal();
    let r = ui
        .horizontal(|ui| {
            db_props::col_icon(ui, c, 11.0, p.faint.gamma_multiply(0.7));
            ui.label(
                RichText::new(&c.name)
                    .size(12.0)
                    .color(p.faint.gamma_multiply(0.7)),
            );
        })
        .response;
    let hover = ui.rect_contains_pointer(r.rect);
    if hover {
        ui.painter()
            .rect_filled(r.rect.expand(2.0), 4.0, p.hover.gamma_multiply(0.6));
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let key = egui::Id::new("card-slots");
    ui.ctx().data_mut(|d| {
        d.get_temp_mut_or_default::<Vec<(Id, Id, Rect)>>(key)
            .push((row.id, c.id, r.rect));
    });
}

/// Registra el rectángulo de una propiedad con valor: pulsarla también abre su editor en línea.
fn register_slot(ui: &Ui, c: &Column, row: &Row, rect: Rect) {
    if ui.rect_contains_pointer(rect) {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    ui.ctx().data_mut(|d| {
        d.get_temp_mut_or_default::<Vec<(Id, Id, Rect)>>(egui::Id::new("card-slots"))
            .push((row.id, c.id, rect));
    });
}

/// Clic en una tarjeta: abre la fila, salvo que caiga sobre el hueco de una propiedad vacía
/// (entonces se pide su editor en línea).
fn card_click(ui: &Ui, resp: &egui::Response) -> bool {
    if !resp.clicked() {
        return false;
    }
    let Some(pos) = ui.ctx().pointer_interact_pos() else {
        return true;
    };
    let slots: Vec<(Id, Id, Rect)> = ui
        .ctx()
        .data(|d| d.get_temp(egui::Id::new("card-slots")))
        .unwrap_or_default();
    if let Some((r, c, rect)) = slots.iter().find(|s| s.2.contains(pos)) {
        ui.ctx().data_mut(|d| {
            d.insert_temp(egui::Id::new("card-edit-req"), (*r, *c, rect.left_bottom()))
        });
        return false;
    }
    true
}

/// Editor flotante de la propiedad pulsada en una tarjeta: se cambia sin abrir la fila.
fn card_editor(ui: &mut Ui, db: &mut Database, st: &mut DbUi) -> bool {
    let ctx = ui.ctx().clone();
    ctx.data_mut(|d| d.remove_temp::<Vec<(Id, Id, Rect)>>(egui::Id::new("card-slots")));
    if let Some((r, c, pos)) =
        ctx.data_mut(|d| d.remove_temp::<(Id, Id, egui::Pos2)>(egui::Id::new("card-edit-req")))
    {
        st.card_edit = Some((r, c, pos, 0));
    }
    let Some((rid, cid, pos, age)) = st.card_edit else {
        return false;
    };
    let db_id = db.id;
    let Database { columns, rows, .. } = db;
    let (Some(ci), Some(ri)) = (
        columns.iter().position(|c| c.id == cid),
        rows.iter().position(|r| r.id == rid),
    ) else {
        st.card_edit = None;
        return false;
    };
    let kind = columns[ci].kind;
    let tag = match kind {
        ColumnKind::Date => Some("date"),
        ColumnKind::Select | ColumnKind::Status | ColumnKind::MultiSelect | ColumnKind::Person => {
            Some("sel")
        }
        ColumnKind::Relation => Some("rel"),
        _ => None,
    };
    let mut changed = false;
    let mut pid_out: Option<egui::Id> = None;
    let area = egui::Area::new(egui::Id::new("card-editor"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos + Vec2::new(0.0, 4.0))
        .constrain(true)
        .show(&ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_width(220.0);
                let col = &mut columns[ci];
                ui.label(RichText::new(&col.name).size(11.5).color(pal().muted));
                if let Some(t) = tag {
                    let pid = ui.make_persistent_id((t, rid, cid));
                    pid_out = Some(pid);
                    if age == 0 {
                        ui.memory_mut(|m| m.open_popup(pid));
                    }
                }
                changed |= db_props::cell(ui, db_id, col, &mut rows[ri], st);
            });
        });
    let outside = ctx.input(|i| {
        i.pointer.any_pressed()
            && i.pointer
                .interact_pos()
                .is_some_and(|q| !area.response.rect.contains(q))
    });
    let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    if let Some(pid) = pid_out {
        close |= age > 2 && !ctx.memory(|m| m.is_popup_open(pid));
    } else {
        close |= age > 2 && outside;
    }
    if close {
        st.card_edit = None;
    } else if let Some(e) = st.card_edit.as_mut() {
        e.3 = age + 1;
        ctx.request_repaint();
    }
    changed
}

fn card_props(
    ui: &mut Ui,
    db: &Database,
    row: &Row,
    view: &View,
    skip: Option<Id>,
    max: usize,
    comp: Option<&Computed>,
) {
    let p = pal();
    let mut shown = 0;
    for c in db.columns.iter().skip(1) {
        if shown >= max || view.hidden.contains(&c.id) || Some(c.id) == skip {
            continue;
        }
        match c.kind {
            ColumnKind::Select
            | ColumnKind::Status
            | ColumnKind::MultiSelect
            | ColumnKind::Person => {
                let vals = row.tags(c.id);
                if vals.is_empty() {
                    empty_slot(ui, c, row);
                    shown += 1;
                    continue;
                }
                let wr = ui.horizontal_wrapped(|ui| {
                    for v in vals {
                        if c.kind == ColumnKind::Person {
                            db_props::person_pill(ui, &v, c.option_color(&v));
                        } else {
                            theme::pill(ui, &v, c.option_color(&v));
                        }
                    }
                });
                register_slot(ui, c, row, wr.response.rect);
            }
            // Los automáticos no aportan en una tarjeta pequeña.
            ColumnKind::Button
            | ColumnKind::CreatedBy
            | ColumnKind::EditedBy
            | ColumnKind::CreatedTime
            | ColumnKind::EditedTime => continue,
            _ => {
                let t = plain(db, c, row, comp);
                if t.trim().is_empty() || (t == "false" && c.kind != ColumnKind::Checkbox) {
                    empty_slot(ui, c, row);
                    shown += 1;
                    continue;
                }
                let hr = ui.horizontal(|ui| {
                    db_props::col_icon(ui, c, 11.0, p.faint);
                    ui.label(RichText::new(t).size(12.0).color(p.muted));
                });
                if !matches!(
                    c.kind,
                    ColumnKind::Formula | ColumnKind::Rollup | ColumnKind::UniqueId
                ) {
                    register_slot(ui, c, row, hr.response.rect);
                }
            }
        }
        shown += 1;
    }
}

/// Tarjeta de fila (tablero y galería). `preview` añade arriba la vista previa del contenido.
#[allow(clippy::too_many_arguments)]
fn card(
    ui: &mut Ui,
    db: &Database,
    row: &Row,
    view: &View,
    skip: Option<Id>,
    width: f32,
    preview: Option<&std::path::Path>,
    comp: Option<&Computed>,
) -> egui::Response {
    let p = pal();
    let id = egui::Id::new(("card", row.id));
    let hovered = ui.ctx().read_response(id).is_some_and(|r| r.hovered());
    let tint = comp
        .and_then(|c| db.row_color(row, view, c))
        .map(|c| theme::tag_colors(c).0);
    let r = egui::Frame::new()
        .fill(if let Some(t) = tint {
            t
        } else if hovered {
            p.hover
        } else {
            p.card
        })
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(egui::CornerRadius::same(10))
        .shadow(egui::Shadow {
            offset: [0, 2],
            blur: if hovered { 10 } else { 6 },
            spread: 0,
            color: egui::Color32::from_black_alpha(if hovered { 26 } else { 12 }),
        })
        .inner_margin(egui::Margin::ZERO)
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing.y = 0.0;
                // Miniatura solo si la fila tiene portada o alguna imagen (como en Notion).
                if let Some(assets) = preview
                    && let Some(cover) = row.thumbnail()
                {
                    let ph = match view.card_size {
                        0 => 100.0,
                        2 => 210.0,
                        _ => 150.0,
                    };
                    let (pr, _) = ui.allocate_exact_size(Vec2::new(width, ph), Sense::hover());
                    let pr = pr.shrink(1.0);
                    paint_cover(
                        ui,
                        pr,
                        &cover,
                        assets,
                        egui::CornerRadius {
                            nw: 9,
                            ne: 9,
                            sw: 0,
                            se: 0,
                        },
                    );
                    ui.painter()
                        .hline(pr.x_range(), pr.bottom(), Stroke::new(1.0, p.border));
                }
                egui::Frame::new()
                    .inner_margin(egui::Margin {
                        left: 14,
                        right: 14,
                        top: 12,
                        bottom: 12,
                    })
                    .show(ui, |ui| {
                        ui.set_width(width - 28.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 7.0;
                            ui.horizontal(|ui| {
                                if view.hide_icon {
                                } else if row.icon.is_empty() {
                                    ui.add(icons::img(icons::file_text(), 14.0, p.muted));
                                } else {
                                    emoji::icon(ui, &row.icon, 15.0, Sense::hover());
                                }
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(db.row_title(row))
                                            .family(theme::semibold())
                                            .size(14.0),
                                    )
                                    .wrap(),
                                );
                            });
                            card_props(ui, db, row, view, skip, 4, comp);
                        });
                    });
            })
        })
        .response;
    ui.interact(r.rect, id, Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::PointingHand)
}

/// Columna del tablero que se está arrastrando (valor de la opción).
struct GroupDrag(String);

fn board(ui: &mut Ui, db: &mut Database, st: &mut DbUi) -> bool {
    const COL_W: f32 = 272.0;
    let p = pal();
    let mut changed = false;
    let vi = ensure_view(db);
    let view = db.views[vi].clone();
    let Some(gcol) = db.group_col(&view) else {
        ui.label(RichText::new(tr("database.add_a_status_or_select")).color(p.muted));
        return false;
    };
    let rows_idx = visible(db, st, &view);
    let comp = st.comps.get(&db.id);
    let options = db
        .column(gcol)
        .map(|c| c.options.clone())
        .unwrap_or_default();
    let mut groups: Vec<(String, String, u8)> =
        vec![(String::new(), tr("database.no_value").into(), 0)];
    groups.extend(
        options
            .iter()
            .map(|o| (o.name.clone(), o.name.clone(), o.color)),
    );
    let names: Vec<&String> = options.iter().map(|o| &o.name).collect();

    let ctx = ui.ctx().clone();
    let card_drag = egui::DragAndDrop::payload::<RowDrag>(&ctx).map(|d| d.0);
    let group_drag = egui::DragAndDrop::payload::<GroupDrag>(&ctx).map(|d| d.0.clone());
    let mut rects: Vec<(String, Rect)> = vec![];
    let mut cards: Vec<(Id, String, Rect)> = vec![];
    let mut new_in: Option<String> = None;
    ui.add_space(6.0);
    egui::ScrollArea::horizontal()
        .id_salt(("board", db.id, view.id))
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                for (value, label, color) in &groups {
                    let members: Vec<usize> = rows_idx
                        .iter()
                        .copied()
                        .filter(|&i| {
                            let v = db.rows[i].text(gcol);
                            if value.is_empty() {
                                !names.contains(&&v)
                            } else {
                                &v == value
                            }
                        })
                        .collect();
                    if value.is_empty() && members.is_empty() {
                        continue;
                    }
                    // Columna teñida con el color de la opción, como en Notion.
                    let tint = if value.is_empty() {
                        p.sidebar.lerp_to_gamma(p.selected, 0.5)
                    } else {
                        theme::tag_colors(*color).0.gamma_multiply(0.35)
                    };
                    let moving = group_drag.as_deref() == Some(value.as_str());
                    let r = ui
                        .scope(|ui| {
                            if moving {
                                ui.set_opacity(0.45);
                            }
                            egui::Frame::new()
                                .fill(tint)
                                .corner_radius(egui::CornerRadius::same(12))
                                .inner_margin(egui::Margin::same(10))
                                .show(ui, |ui| {
                                    ui.vertical(|ui| {
                                        ui.set_width(COL_W);
                                        ui.spacing_mut().item_spacing.y = 10.0;
                                        // Cabecera: se arrastra para mover la columna.
                                        let hr = ui
                                            .horizontal(|ui| {
                                                ui.set_min_height(26.0);
                                                theme::pill(ui, label, *color);
                                                ui.label(
                                                    RichText::new(members.len().to_string())
                                                        .color(p.muted)
                                                        .family(theme::medium()),
                                                );
                                            })
                                            .response;
                                        let hr = Rect::from_min_size(
                                            hr.rect.min,
                                            Vec2::new(COL_W, hr.rect.height()),
                                        );
                                        if !value.is_empty() {
                                            let d = ui.interact(
                                                hr,
                                                egui::Id::new(("group-drag", db.id, value)),
                                                Sense::drag(),
                                            );
                                            if d.hovered() && group_drag.is_none() {
                                                ui.ctx().set_cursor_icon(CursorIcon::Grab);
                                            }
                                            if d.drag_started() {
                                                egui::DragAndDrop::set_payload(
                                                    &ctx,
                                                    GroupDrag(value.clone()),
                                                );
                                            }
                                        }
                                        for &i in &members {
                                            let row = &db.rows[i];
                                            let resp = ui
                                                .scope(|ui| {
                                                    if card_drag == Some(row.id) {
                                                        ui.set_opacity(0.4);
                                                    }
                                                    card(
                                                        ui,
                                                        db,
                                                        row,
                                                        &view,
                                                        Some(gcol),
                                                        COL_W,
                                                        None,
                                                        comp,
                                                    )
                                                })
                                                .inner;
                                            cards.push((row.id, value.clone(), resp.rect));
                                            if resp.drag_started() {
                                                egui::DragAndDrop::set_payload(
                                                    &ctx,
                                                    RowDrag(row.id),
                                                );
                                            }
                                            if card_click(ui, &resp) {
                                                st.open_row = Some((db.id, row.id));
                                            }
                                        }
                                        if add_row_button(ui, tr("database.new")).clicked() {
                                            new_in = Some(value.clone());
                                        }
                                    });
                                })
                        })
                        .inner
                        .response;
                    rects.push((value.clone(), r.rect));
                }
            });
        });

    let released = ctx.input(|i| i.pointer.any_released());
    // Soltar una tarjeta: cambia de columna y se coloca junto a la tarjeta bajo el puntero.
    if let Some(src) = card_drag
        && let Some(pp) = ctx.pointer_interact_pos()
    {
        let title = db
            .rows
            .iter()
            .find(|r| r.id == src)
            .map(|r| db.row_title(r))
            .unwrap_or_default();
        drag_ghost(&ctx, &title);
        let hit = rects
            .iter()
            .find(|(_, r)| r.x_range().contains(pp.x))
            .cloned();
        if let Some((value, col_rect)) = &hit {
            ui.painter().rect_stroke(
                *col_rect,
                12.0,
                Stroke::new(2.0, p.accent),
                egui::StrokeKind::Inside,
            );
            let in_col: Vec<&(Id, String, Rect)> = cards
                .iter()
                .filter(|(id, v, _)| v == value && *id != src)
                .collect();
            let before = in_col
                .iter()
                .find(|(_, _, r)| pp.y < r.center().y)
                .map(|(id, _, r)| (*id, r.top() - 5.0));
            let y = before
                .map(|b| b.1)
                .or_else(|| in_col.last().map(|(_, _, r)| r.bottom() + 5.0));
            if let Some(y) = y {
                ui.painter().hline(
                    col_rect.left() + 10.0..=col_rect.right() - 10.0,
                    y,
                    Stroke::new(2.0, p.accent),
                );
            }
            if released && let Some(s) = db.rows.iter().position(|r| r.id == src) {
                let mut row = db.rows.remove(s);
                *row.text_mut(gcol) = value.clone();
                row.touch();
                let t = match before {
                    Some((b, _)) => db
                        .rows
                        .iter()
                        .position(|r| r.id == b)
                        .unwrap_or(db.rows.len()),
                    None => in_col
                        .last()
                        .and_then(|(l, _, _)| db.rows.iter().position(|r| r.id == *l))
                        .map(|t| t + 1)
                        .unwrap_or(db.rows.len()),
                };
                db.rows.insert(t, row);
                changed = true;
            }
        }
        if released {
            egui::DragAndDrop::clear_payload(&ctx);
        }
    }
    // Soltar una columna: reordena las opciones del grupo.
    if let Some(src) = group_drag
        && let Some(pp) = ctx.pointer_interact_pos()
    {
        drag_ghost(&ctx, &src);
        let movable: Vec<&(String, Rect)> = rects.iter().filter(|(v, _)| !v.is_empty()).collect();
        let target = movable
            .iter()
            .find(|(_, r)| pp.x < r.center().x)
            .map(|(v, r)| (Some(v.clone()), r.left() - 7.0));
        let target = target.or_else(|| movable.last().map(|(_, r)| (None, r.right() + 7.0)));
        if let Some((before, x)) = target {
            if let Some((_, r)) = movable.first() {
                ui.painter()
                    .vline(x, r.y_range(), Stroke::new(2.0, p.accent));
            }
            if released
                && before.as_deref() != Some(src.as_str())
                && let Some(col) = db.columns.iter_mut().find(|c| c.id == gcol)
                && let Some(s) = col.options.iter().position(|o| o.name == src)
            {
                let opt = col.options.remove(s);
                let t = before
                    .and_then(|b| col.options.iter().position(|o| o.name == b))
                    .unwrap_or(col.options.len());
                col.options.insert(t, opt);
                changed = true;
            }
        }
        if released {
            egui::DragAndDrop::clear_payload(&ctx);
        }
    }
    if let Some(v) = new_in {
        let mut row = db.new_row();
        *row.text_mut(gcol) = v;
        st.open_row = Some((db.id, row.id));
        db.rows.push(row);
        changed = true;
    }
    changed
}

fn gallery(ui: &mut Ui, db: &mut Database, st: &mut DbUi) -> bool {
    const GAP: f32 = 18.0;
    let p = pal();
    let vi = ensure_view(db);
    let view = db.views[vi].clone();
    let rows_idx = visible(db, st, &view);
    let comp = st.comps.get(&db.id);
    let mut changed = false;
    ui.add_space(10.0);
    // Ancho mínimo de la tarjeta según su tamaño.
    let min_w = match view.card_size {
        0 => 190.0,
        2 => 360.0,
        _ => 260.0,
    };
    let cols = ((ui.available_width() + GAP) / (min_w + GAP))
        .floor()
        .max(1.0) as usize;
    let w = ((ui.available_width() - (cols as f32 - 1.0) * GAP) / cols as f32 - 2.0).floor();
    // Filas manuales: `horizontal_wrapped` no sabe partir marcos (Frame) de ancho fijo.
    let mut items: Vec<Option<usize>> = rows_idx.iter().map(|&i| Some(i)).collect();
    items.push(None);
    ui.spacing_mut().item_spacing.y = GAP;
    // Alto de la última tarjeta: el botón «Nuevo» mide lo mismo que ellas.
    let mut card_h = 46.0_f32;
    for chunk in items.chunks(cols) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for item in chunk {
                if let Some(i) = *item {
                    let resp = card(
                        ui,
                        db,
                        &db.rows[i],
                        &view,
                        None,
                        w,
                        (view.card_preview == 0).then_some(st.asset_dir.as_path()),
                        comp,
                    );
                    card_h = resp.rect.height();
                    if card_click(ui, &resp) {
                        st.open_row = Some((db.id, db.rows[i].id));
                    }
                    continue;
                }
                let (rect, resp) =
                    ui.allocate_exact_size(Vec2::new(w + 2.0, card_h), Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(rect, 10.0, p.hover);
                }
                ui.painter().rect_stroke(
                    rect,
                    10.0,
                    Stroke::new(1.0, p.border),
                    egui::StrokeKind::Inside,
                );
                icons::paint(
                    ui,
                    icons::plus(),
                    Rect::from_center_size(rect.center() - Vec2::new(30.0, 0.0), Vec2::splat(16.0)),
                    p.muted,
                );
                ui.painter().text(
                    rect.center() + Vec2::new(8.0, 0.0),
                    Align2::CENTER_CENTER,
                    tr("database.new"),
                    FontId::proportional(14.0),
                    p.muted,
                );
                if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    changed = true;
                }
            }
        });
    }
    if changed {
        let row = db.new_row();
        st.open_row = Some((db.id, row.id));
        db.rows.push(row);
    }
    ui.add_space(8.0);
    changed
}

fn list(ui: &mut Ui, db: &mut Database, st: &mut DbUi) -> bool {
    let p = pal();
    let vi = ensure_view(db);
    let view = db.views[vi].clone();
    let rows_idx = visible(db, st, &view);
    let comp = st.comps.get(&db.id);
    ui.add_space(4.0);
    for &i in &rows_idx {
        let row = &db.rows[i];
        let id = egui::Id::new(("list", row.id));
        let hovered = ui.ctx().read_response(id).is_some_and(|r| r.hovered());
        let r = egui::Frame::new()
            .fill(if hovered {
                p.hover
            } else {
                egui::Color32::TRANSPARENT
            })
            .corner_radius(6)
            .inner_margin(egui::Margin::symmetric(8, 6))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.set_min_width(ui.available_width());
                    ui.add(icons::img(icons::file_text(), 15.0, p.muted));
                    ui.label(
                        RichText::new(db.row_title(row))
                            .family(theme::medium())
                            .size(14.0),
                    );
                    ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                        card_props(ui, db, row, &view, None, 3, comp);
                    });
                });
            })
            .response;
        let resp = ui
            .interact(r.rect, id, Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        if card_click(ui, &resp) {
            st.open_row = Some((db.id, row.id));
        }
        ui.painter().hline(
            r.rect.x_range(),
            r.rect.bottom() + 0.5,
            Stroke::new(1.0, p.border.gamma_multiply(0.6)),
        );
    }
    if add_row_button(ui, tr("database.new")).clicked() {
        let row = db.new_row();
        st.open_row = Some((db.id, row.id));
        db.rows.push(row);
        return true;
    }
    false
}

/// Pinta una portada (degradado o imagen recortada al centro, sin deformar).
pub fn paint_cover(
    ui: &Ui,
    rect: Rect,
    cover: &Cover,
    assets: &std::path::Path,
    radius: egui::CornerRadius,
) {
    match cover {
        Cover::Gradient(k) => {
            let painter = ui.painter_at(rect);
            if radius.nw > 0 || radius.ne > 0 {
                theme::paint_gradient_top_rounded(
                    &painter,
                    rect,
                    *k,
                    radius.nw.max(radius.ne) as f32,
                );
            } else {
                theme::paint_gradient(&painter, rect, *k);
            }
        }
        Cover::Image(name) => {
            let uri = format!("file://{}", assets.join(name).display());
            if !paint_image_cropped(ui, rect, uri, radius) {
                ui.painter().rect_filled(rect, radius, pal().selected);
            }
        }
    }
}

/// Dibuja una imagen recortada al centro para llenar `rect` (como object-fit: cover).
/// Devuelve false mientras no está cargada (o si falla).
pub fn paint_image_cropped(ui: &Ui, rect: Rect, uri: String, radius: egui::CornerRadius) -> bool {
    match egui::Image::new(uri).load_for_size(ui.ctx(), rect.size()) {
        Ok(egui::load::TexturePoll::Ready { texture }) => {
            let ts = texture.size;
            let scale = (rect.width() / ts.x).max(rect.height() / ts.y);
            let uv = Vec2::new(
                rect.width() / (ts.x * scale),
                rect.height() / (ts.y * scale),
            );
            let min = egui::pos2((1.0 - uv.x) / 2.0, (1.0 - uv.y) / 2.0);
            egui::Image::from_texture(egui::load::SizedTexture::new(texture.id, ts))
                .uv(Rect::from_min_size(min, uv))
                .corner_radius(radius)
                .paint_at(ui, rect);
            true
        }
        _ => false,
    }
}

/// Ventana de fila. Si la fila abierta es una plantilla, se pasa un momento a `rows`
/// para reutilizar el mismo editor y luego se devuelve a `templates`.
pub fn row_window(
    ctx: &egui::Context,
    dbs: &mut std::collections::BTreeMap<Id, Database>,
    st: &mut DbUi,
    titles: &HashMap<Id, (String, String)>,
    t: f32,
) -> RowOut {
    let Some((db_id, row_id)) = st.open_row else {
        st.row_is_template = false;
        return row_window_inner(ctx, dbs, st, titles, t);
    };
    let tpl_idx = dbs
        .get(&db_id)
        .and_then(|d| d.templates.iter().position(|r| r.id == row_id));
    st.row_is_template = tpl_idx.is_some();
    let Some(ti) = tpl_idx else {
        return row_window_inner(ctx, dbs, st, titles, t);
    };
    let db = dbs.get_mut(&db_id).unwrap();
    let tpl = db.templates.remove(ti);
    db.rows.push(tpl);
    let n = db.rows.len() - 1;
    let out = row_window_inner(ctx, dbs, st, titles, t);
    let db = dbs.get_mut(&db_id).unwrap();
    let mut back: Vec<Row> = db.rows.split_off(n.min(db.rows.len()));
    // Primero la plantilla (si no se borró); lo demás son copias hechas desde su menú.
    if !back.is_empty() {
        let at = ti.min(db.templates.len());
        for (k, r) in back.drain(..).enumerate() {
            db.templates.insert(at + k, r);
        }
    }
    out
}

/// Página de una fila en vista previa central (como Notion): título, propiedades y contenido.
fn row_window_inner(
    ctx: &egui::Context,
    dbs: &mut std::collections::BTreeMap<Id, Database>,
    st: &mut DbUi,
    titles: &HashMap<Id, (String, String)>,
    t: f32,
) -> RowOut {
    let mut out = RowOut::default();
    let Some((db_id, row_id)) = st.open_row else {
        st.last_open = None;
        return out;
    };
    // Al abrir una fila nueva, la vista decide si se abre a pantalla completa.
    if st.last_open != Some((db_id, row_id)) {
        st.last_open = Some((db_id, row_id));
        if let Some(db) = dbs.get(&db_id) {
            st.row_full = db.views.get(db.active_view).is_some_and(|v| v.open_full);
        }
    }
    let Some(ri) = dbs
        .get(&db_id)
        .and_then(|db| db.rows.iter().position(|r| r.id == row_id))
    else {
        st.open_row = None;
        return out;
    };
    let p = pal();
    let mut changed = false;
    let mut delete = false;
    let mut duplicate = false;
    let mut close = false;

    // El contenido se edita como una nota temporal con los bloques de la fila.
    let mut note = Note::new(None);
    note.id = row_id;
    note.blocks = std::mem::take(&mut dbs.get_mut(&db_id).unwrap().rows[ri].blocks);
    let had_blocks = !note.blocks.is_empty();
    {
        let r = &dbs[&db_id].rows[ri];
        note.font = r.font;
        note.small_text = r.small_text;
        note.full_width = r.full_width;
        note.locked = r.locked;
    }
    let row_title = dbs[&db_id].rows[ri].text(dbs[&db_id].title_col());
    let mut ed = std::mem::take(&mut st.row_ed);

    let screen = ctx.screen_rect();
    let size = if st.row_full {
        screen.size() - Vec2::splat(32.0)
    } else {
        Vec2::new(
            (screen.width() - 120.0).min(960.0),
            (screen.height() - 80.0).min(screen.height() * 0.9),
        )
    };
    let frame = egui::Frame::new()
        .fill(p.bg.gamma_multiply(t))
        .stroke(Stroke::new(1.0, p.border.gamma_multiply(t)))
        .corner_radius(12)
        .shadow(egui::Shadow {
            offset: [0, 12],
            blur: 40,
            spread: 0,
            color: egui::Color32::from_black_alpha((70.0 * t) as u8),
        })
        .inner_margin(egui::Margin::same(0));
    let modal = egui::Modal::new(egui::Id::new("row-peek"))
        .frame(frame)
        .backdrop_color(egui::Color32::from_black_alpha((120.0 * t) as u8))
        .show(ctx, |ui| {
            ui.set_opacity(t);
            ui.set_width(size.x);
            ui.set_height(size.y);
            ui.spacing_mut().item_spacing.y = 0.0;
            // Barra superior: ampliar, ruta y acciones.
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.set_width(size.x - 24.0);
                        let (ic, tip) = if st.row_full {
                            (icons::minimize(), tr("database.center_preview"))
                        } else {
                            (icons::maximize(), tr("database.expand_to_full_window"))
                        };
                        if icons::button(ui, ic, 15.0, p.muted)
                            .on_hover_text(tip)
                            .clicked()
                        {
                            st.row_full = !st.row_full;
                        }
                        if let Some(db) = dbs.get(&db_id) {
                            ui.add_space(4.0);
                            let (ir, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                            emoji::paint_icon(ui, ir, &db.icon, 15.0);
                            emoji::label(
                                ui,
                                RichText::new(db.display_name()).size(13.0).color(p.muted),
                                Sense::hover(),
                            );
                            if st.row_is_template {
                                ui.label(
                                    RichText::new(format!("· {}", tr("database.template_editing")))
                                        .size(12.5)
                                        .color(p.accent)
                                        .family(theme::semibold()),
                                );
                            }
                        }
                        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                            if icons::button(ui, icons::x(), 15.0, p.muted)
                                .on_hover_text(tr("database.close_esc"))
                                .clicked()
                            {
                                close = true;
                            }
                            icon_menu(ui, icons::more(), p.muted, tr("database.more_2"), |ui| {
                                ui.set_min_width(240.0);
                                if crate::page::font_selector(ui, &mut note.font) {
                                    changed = true;
                                }
                                ui.separator();
                                if icons::menu_item(
                                    ui,
                                    icons::copy(),
                                    tr("page.copy_content"),
                                    None,
                                )
                                .clicked()
                                {
                                    ui.ctx().copy_text(format!(
                                        "{}

{}",
                                        row_title,
                                        note.plain_text()
                                    ));
                                    ui.close_menu();
                                }
                                if icons::menu_item(
                                    ui,
                                    icons::copy_plus(),
                                    tr("page.duplicate"),
                                    None,
                                )
                                .clicked()
                                {
                                    duplicate = true;
                                    ui.close_menu();
                                }
                                if icons::menu_item(
                                    ui,
                                    icons::trash(),
                                    tr("page.move_to_trash"),
                                    Some(p.danger),
                                )
                                .clicked()
                                {
                                    delete = true;
                                    ui.close_menu();
                                }
                                ui.separator();
                                changed |= crate::page::toggle_row(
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
                                changed |= crate::page::toggle_row(
                                    ui,
                                    full_icon,
                                    tr("page.full_width"),
                                    &mut note.full_width,
                                );
                                ui.separator();
                                let lock_icon = if note.locked {
                                    icons::lock()
                                } else {
                                    icons::unlock()
                                };
                                changed |= crate::page::toggle_row(
                                    ui,
                                    lock_icon,
                                    tr("page.lock_page"),
                                    &mut note.locked,
                                );
                            });
                        });
                    });
                });
            const SIDE_FULL: f32 = 290.0;
            let side_t = {
                let dur = theme::anim_time(0.18);
                let id = egui::Id::new(("row-props-anim", row_id));
                if dur == 0.0 {
                    if st.row_props_open { 1.0 } else { 0.0 }
                } else {
                    egui::emath::easing::cubic_out(ui.ctx().animate_bool_with_time(
                        id,
                        st.row_props_open,
                        dur,
                    ))
                }
            };
            let side_w = SIDE_FULL * side_t;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let main_w = ui.available_width() - side_w;
                let main_h = ui.available_height();
                ui.allocate_ui_with_layout(
                    Vec2::new(main_w, main_h),
                    Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        egui::ScrollArea::vertical()
                            .id_salt(("row-peek-scroll", row_id))
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                // Portada a todo el ancho.
                                let cover_menu = egui::Id::new(("row-cover", row_id));
                                let cover = dbs.get(&db_id).and_then(|d| d.rows[ri].cover.clone());
                                let mut cover_anchor: Option<egui::Response> = None;
                                if let Some(c) = &cover {
                                    let (rect, resp) = ui.allocate_exact_size(
                                        Vec2::new(ui.available_width(), 200.0),
                                        Sense::hover(),
                                    );
                                    paint_cover(
                                        ui,
                                        rect,
                                        c,
                                        &st.asset_dir,
                                        egui::CornerRadius::ZERO,
                                    );
                                    if resp.hovered()
                                        || ui.rect_contains_pointer(rect)
                                        || ui.memory(|m| m.is_popup_open(cover_menu))
                                    {
                                        let br = Rect::from_min_size(
                                            rect.right_bottom() - Vec2::new(150.0, 40.0),
                                            Vec2::new(136.0, 28.0),
                                        );
                                        let b = ui.put(
                                            br,
                                            egui::Button::new(
                                                RichText::new(tr("database.change_cover"))
                                                    .size(12.5),
                                            )
                                            .fill(p.bg)
                                            .corner_radius(6),
                                        );
                                        if b.clicked() {
                                            ui.memory_mut(|m| m.toggle_popup(cover_menu));
                                        }
                                        cover_anchor = Some(b);
                                    }
                                }
                                let pad = if note.full_width {
                                    48.0
                                } else {
                                    ((ui.available_width() - 760.0) / 2.0).max(40.0)
                                };
                                ui.horizontal_top(|ui| {
                                    ui.add_space(pad);
                                    ui.vertical(|ui| {
                                        ui.set_width(ui.available_width() - pad);
                                        ui.spacing_mut().item_spacing.y = 6.0;
                                        if let Some(db) = dbs.get_mut(&db_id) {
                                            let title_col = db.columns[0].id;
                                            let Database { rows, .. } = db;
                                            let row = &mut rows[ri];
                                            ui.add_space(if row.cover.is_some() {
                                                12.0
                                            } else {
                                                28.0
                                            });
                                            // Icono y portada (opcionales).
                                            let pid = egui::Id::new(("row-icon", row_id));
                                            let mut add_cover = None;
                                            let anchor = if row.icon.is_empty() {
                                                ui.horizontal(|ui| {
                                                    let r = ui.add(
                                                        egui::Button::image_and_text(
                                                            icons::img(
                                                                icons::smile(),
                                                                14.0,
                                                                p.faint,
                                                            ),
                                                            RichText::new(tr("database.add_icon"))
                                                                .size(12.5)
                                                                .color(p.faint),
                                                        )
                                                        .frame(false),
                                                    );
                                                    if row.cover.is_none() {
                                                        add_cover = Some(
                                                            ui.add(
                                                                egui::Button::image_and_text(
                                                                    icons::img(
                                                                        icons::image(),
                                                                        14.0,
                                                                        p.faint,
                                                                    ),
                                                                    RichText::new(tr(
                                                                        "database.add_cover",
                                                                    ))
                                                                    .size(12.5)
                                                                    .color(p.faint),
                                                                )
                                                                .frame(false),
                                                            ),
                                                        );
                                                    }
                                                    r
                                                })
                                                .inner
                                            } else {
                                                let r = emoji::icon(
                                                    ui,
                                                    &row.icon,
                                                    54.0,
                                                    Sense::click(),
                                                );
                                                if row.cover.is_none() {
                                                    add_cover = Some(
                                                        ui.add(
                                                            egui::Button::image_and_text(
                                                                icons::img(
                                                                    icons::image(),
                                                                    14.0,
                                                                    p.faint,
                                                                ),
                                                                RichText::new(tr(
                                                                    "database.add_cover",
                                                                ))
                                                                .size(12.5)
                                                                .color(p.faint),
                                                            )
                                                            .frame(false),
                                                        ),
                                                    );
                                                }
                                                r
                                            };
                                            if let Some(ac) = add_cover
                                                && ac.clicked()
                                            {
                                                // Como en Notion: una portada al azar que luego se cambia.
                                                row.cover = Some(Cover::Gradient(
                                                    (now_ms() % theme::GRADIENTS.len() as i64)
                                                        as u8,
                                                ));
                                                changed = true;
                                            }
                                            if let Some(ca) = &cover_anchor {
                                                egui::popup_below_widget(
                                                    ui,
                                                    cover_menu,
                                                    ca,
                                                    egui::PopupCloseBehavior::CloseOnClickOutside,
                                                    |ui| {
                                                        ui.set_width(330.0);
                                                        ui.label(
                                                            RichText::new(tr("database.gradients"))
                                                                .size(12.0)
                                                                .color(p.muted),
                                                        );
                                                        egui::Grid::new(("row-grads", row_id))
                                                            .spacing([6.0, 6.0])
                                                            .show(ui, |ui| {
                                                                for k in 0..theme::GRADIENTS.len() {
                                                                    let (r, resp) = ui
                                                                        .allocate_exact_size(
                                                                            Vec2::new(58.0, 38.0),
                                                                            Sense::click(),
                                                                        );
                                                                    theme::paint_gradient(
                                                                        &ui.painter_at(r),
                                                                        r,
                                                                        k as u8,
                                                                    );
                                                                    if resp
                                                            .on_hover_cursor(
                                                                CursorIcon::PointingHand,
                                                            )
                                                            .clicked()
                                                        {
                                                            row.cover =
                                                                Some(Cover::Gradient(k as u8));
                                                            changed = true;
                                                            ui.memory_mut(|m| m.close_popup());
                                                        }
                                                                    if k % 5 == 4 {
                                                                        ui.end_row();
                                                                    }
                                                                }
                                                            });
                                                        ui.add_space(6.0);
                                                        if icons::menu_item(
                                                            ui,
                                                            icons::upload(),
                                                            tr("database.upload_image"),
                                                            None,
                                                        )
                                                        .clicked()
                                                        {
                                                            st.pick_cover = Some((db_id, row_id));
                                                            ui.memory_mut(|m| m.close_popup());
                                                        }
                                                        if icons::menu_item(
                                                            ui,
                                                            icons::trash(),
                                                            tr("database.remove_cover"),
                                                            Some(p.danger),
                                                        )
                                                        .clicked()
                                                        {
                                                            row.cover = None;
                                                            changed = true;
                                                            ui.memory_mut(|m| m.close_popup());
                                                        }
                                                    },
                                                );
                                            }
                                            if anchor.clicked() {
                                                ui.memory_mut(|m| m.toggle_popup(pid));
                                            }
                                            egui::popup_below_widget(
                                                ui,
                                                pid,
                                                &anchor,
                                                egui::PopupCloseBehavior::CloseOnClickOutside,
                                                |ui| {
                                                    if !row.icon.is_empty()
                                                        && ui
                                                            .button(tr("database.remove_icon"))
                                                            .clicked()
                                                    {
                                                        row.icon.clear();
                                                        changed = true;
                                                        ui.memory_mut(|m| m.close_popup());
                                                    }
                                                    if let Some(e) = crate::page::emoji_grid(ui) {
                                                        row.icon = e;
                                                        changed = true;
                                                        ui.memory_mut(|m| m.close_popup());
                                                    }
                                                },
                                            );
                                            ui.add_space(6.0);
                                            changed |= ui
                                                .add(
                                                    egui::TextEdit::multiline(
                                                        row.text_mut(title_col),
                                                    )
                                                    .font(FontId::new(34.0, theme::bold()))
                                                    .frame(false)
                                                    .desired_rows(1)
                                                    .hint_text(
                                                        RichText::new(tr("database.untitled"))
                                                            .color(p.faint),
                                                    )
                                                    .desired_width(f32::INFINITY),
                                                )
                                                .changed();
                                            if row.text(title_col).contains('\n') {
                                                *row.text_mut(title_col) =
                                                    row.text(title_col).replace('\n', " ");
                                            }
                                            ui.add_space(10.0);
                                            // «Ver propiedades»: abre una zona lateral con las propiedades de la fila.
                                            let label = if st.row_props_open {
                                                tr("database.hide_properties")
                                            } else {
                                                tr("database.view_properties")
                                            };
                                            if ui
                                                .add(
                                                    egui::Button::image_and_text(
                                                        icons::img(
                                                            icons::panel_open(),
                                                            13.0,
                                                            p.muted,
                                                        ),
                                                        RichText::new(label)
                                                            .size(12.5)
                                                            .color(p.muted),
                                                    )
                                                    .frame(false),
                                                )
                                                .clicked()
                                            {
                                                st.row_props_open = !st.row_props_open;
                                            }
                                            ui.add_space(12.0);
                                            ui.add(egui::Separator::default().spacing(1.0));
                                            ui.add_space(14.0);
                                        }
                                        // Contenido de la página.
                                        if !had_blocks && note.blocks.len() <= 1 {
                                            ui.label(
                                                RichText::new(tr(
                                                    "database.type_something_or_press_to",
                                                ))
                                                .size(12.5)
                                                .color(p.faint),
                                            );
                                            ui.add_space(4.0);
                                        }
                                        let asset_dir = st.asset_dir.clone();
                                        let no_previews = HashMap::new();
                                        let mut env = crate::editor::Env {
                                            titles,
                                            previews: &no_previews,
                                            databases: dbs,
                                            db_ui: st,
                                            changed_dbs: vec![],
                                            asset_dir: &asset_dir,
                                            actions: vec![],
                                        };
                                        let body_changed =
                                            crate::editor::show(ui, &mut note, &mut env, &mut ed);
                                        out.changed.extend(env.changed_dbs);
                                        out.actions.extend(
                                            env.actions.into_iter().map(|a| (db_id, row_id, a)),
                                        );
                                        // Una página vacía sin tocar no se guarda.
                                        if body_changed
                                            && (had_blocks
                                                || note.blocks.iter().any(|b| {
                                                    !b.text.is_empty() || !b.kind.is_text()
                                                }))
                                        {
                                            changed = true;
                                        }
                                        ui.add_space(80.0);
                                    });
                                });
                            });
                    },
                );
                if side_w > 1.0 {
                    let (sep, _) = ui.allocate_exact_size(Vec2::new(1.0, main_h), Sense::hover());
                    ui.painter()
                        .vline(sep.center().x, sep.y_range(), Stroke::new(1.0, p.border));
                    ui.allocate_ui_with_layout(
                        Vec2::new(side_w - 1.0, main_h),
                        Layout::top_down(egui::Align::Min),
                        |ui| {
                            let clip = ui.max_rect();
                            ui.set_clip_rect(ui.clip_rect().intersect(clip));
                            let side_w = SIDE_FULL;
                            egui::ScrollArea::vertical()
                                .id_salt(("row-props-scroll", row_id))
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.add_space(16.0);
                                    ui.horizontal(|ui| {
                                        ui.add_space(16.0);
                                        ui.label(
                                            RichText::new(tr("database.properties"))
                                                .size(12.5)
                                                .color(p.muted)
                                                .family(theme::semibold()),
                                        );
                                    });
                                    ui.add_space(8.0);
                                    let Some(db) = dbs.get_mut(&db_id) else {
                                        return;
                                    };
                                    let Database { columns, rows, .. } = db;
                                    let row = &mut rows[ri];
                                    for col in columns.iter_mut().skip(1) {
                                        ui.horizontal(|ui| {
                                            ui.add_space(16.0);
                                            ui.vertical(|ui| {
                                                ui.set_width(side_w - 40.0);
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 6.0;
                                                    let (ir, _) = ui.allocate_exact_size(
                                                        Vec2::splat(16.0),
                                                        Sense::hover(),
                                                    );
                                                    db_props::paint_col_icon(
                                                        ui,
                                                        ir.center(),
                                                        col,
                                                        14.0,
                                                        p.muted,
                                                    );
                                                    ui.label(
                                                        RichText::new(&col.name)
                                                            .size(13.0)
                                                            .color(p.muted),
                                                    );
                                                });
                                                let blank = !matches!(
                                                    col.kind,
                                                    ColumnKind::Checkbox | ColumnKind::Button
                                                ) && !col.kind.is_computed()
                                                    && row.text(col.id).trim().is_empty()
                                                    && row.tags(col.id).is_empty();
                                                if blank {
                                                    let at = ui.cursor().min;
                                                    ui.painter().text(
                                                        egui::pos2(at.x + 4.0, at.y + 16.0),
                                                        Align2::LEFT_CENTER,
                                                        tr("button_ui.empty"),
                                                        FontId::proportional(13.5),
                                                        p.faint,
                                                    );
                                                }
                                                ui.allocate_ui(
                                                    Vec2::new(side_w - 40.0, 32.0),
                                                    |ui| {
                                                        changed |=
                                                            db_props::cell(ui, db_id, col, row, st);
                                                    },
                                                );
                                            });
                                        });
                                        ui.add_space(6.0);
                                    }
                                    ui.horizontal(|ui| {
                                        ui.add_space(12.0);
                                        ui.menu_image_text_button(
                                            icons::img(icons::plus(), 13.0, p.faint),
                                            RichText::new(tr("database.add_property"))
                                                .size(13.0)
                                                .color(p.faint),
                                            |ui| {
                                                if let Some((k, name)) = db_props::type_picker(
                                                    ui,
                                                    None,
                                                    &mut st.type_search,
                                                ) {
                                                    let base = name.unwrap_or(k.label());
                                                    let mut n = 1;
                                                    let mut nm = base.to_string();
                                                    while columns.iter().any(|c| c.name == nm) {
                                                        n += 1;
                                                        nm = format!("{base} {n}");
                                                    }
                                                    columns.push(Column::new(&nm, k));
                                                    changed = true;
                                                    ui.close_menu();
                                                }
                                            },
                                        );
                                    });
                                });
                        },
                    );
                }
            });
        });
    st.row_ed = ed;
    if let Some(db) = dbs.get_mut(&db_id) {
        // Siempre se devuelven los bloques: si no, el párrafo vacío se recrearía en cada
        // cuadro con otro id y se perdería el foco (no se podía escribir).
        if let Some(row) = db.rows.get_mut(ri) {
            row.blocks = note.blocks;
            (row.font, row.small_text, row.full_width, row.locked) =
                (note.font, note.small_text, note.full_width, note.locked);
            if changed {
                row.touch();
            }
        }
        if duplicate {
            let mut copy = db.rows[ri].clone();
            copy.id = new_id();
            copy.seq = 0;
            copy.created = now_ms();
            copy.touch();
            db.rows.insert(ri + 1, copy);
            changed = true;
        }
        if delete {
            db.rows.remove(ri);
            close = true;
            changed = true;
        }
    }
    if modal.should_close() || close {
        st.open_row = None;
        st.row_full = false;
    }
    if changed {
        out.changed.push(db_id);
    }
    out
}
