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

mod card_views;
mod filters;
mod row_peek;
mod table_view;
mod view_bar;
use self::card_views::*;
use self::filters::*;
pub(crate) use self::row_peek::*;
use self::table_view::*;
use self::view_bar::*;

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

/// Columna del tablero que se está arrastrando (valor de la opción).
struct GroupDrag(String);
