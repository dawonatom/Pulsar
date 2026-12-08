//! Ventana para configurar un botón (como la de Notion): nombre e icono arriba y, debajo, la
//! lista de pasos que se ejecutan al pulsarlo. También el diálogo de confirmación.

use crate::i18n::tr;
use crate::icons;
use crate::theme::{self, pal};
use eframe::egui::{self, Align2, Color32, RichText, Sense, Stroke, Ui, Vec2};
use pulsar_core::*;

const W: f32 = 560.0;

/// Lo que la ventana necesita saber del espacio de trabajo.
pub struct Env<'a> {
    pub ws: &'a Workspace,
    /// Hay una fila a la que se refiere «esta página» (propiedad de base de datos).
    pub has_row: bool,
    /// El botón está en una página: puede insertar bloques.
    pub can_insert: bool,
}

fn db_name(ws: &Workspace, id: Option<Id>) -> String {
    id.and_then(|d| ws.databases.get(&d))
        .map(|d| d.display_name().to_string())
        .unwrap_or_else(|| tr("button_ui.pick_database").to_string())
}

fn step_title(s: &Step) -> &'static str {
    match s {
        Step::AddPage { .. } => tr("button_ui.add_page_to"),
        Step::EditPages { .. } => tr("button_ui.edit_pages_in"),
        Step::InsertBlocks { .. } => tr("button_ui.insert_blocks"),
        Step::OpenPage { .. } => tr("button_ui.open"),
        Step::Confirm { .. } => tr("button_ui.confirm_dialog"),
        Step::OpenUrl { .. } => tr("button_ui.open_link"),
    }
}

fn step_icon(s: &Step) -> egui::ImageSource<'static> {
    match s {
        Step::AddPage { .. } => icons::plus(),
        Step::EditPages { .. } => icons::pen(),
        Step::InsertBlocks { .. } => icons::file_text(),
        Step::OpenPage { .. } => icons::arrow_up_right(),
        Step::Confirm { .. } => icons::check(),
        Step::OpenUrl { .. } => icons::link(),
    }
}

/// Botón-menú pequeño con texto atenuado y flecha (para elegir base, propiedad…).
fn drop(ui: &mut Ui, text: &str, add: impl FnOnce(&mut Ui)) {
    let p = pal();
    ui.scope(|ui| {
        crate::database::ghost(ui);
        ui.spacing_mut().button_padding = Vec2::new(6.0, 3.0);
        egui::menu::menu_custom_button(
            ui,
            egui::Button::new(
                RichText::new(format!("{text}  ▾"))
                    .size(13.5)
                    .color(p.muted),
            ),
            add,
        );
    });
}

fn choice(ui: &mut Ui, text: &str, on: bool) -> bool {
    let r = ui.selectable_label(on, text);
    if r.clicked() {
        ui.close_menu();
    }
    r.clicked()
}

/// Valor que se asigna a una propiedad, con el editor que corresponde a su tipo.
fn value_input(ui: &mut Ui, col: &Column, a: &mut Assign) -> bool {
    let p = pal();
    let mut changed = false;
    match col.kind {
        ColumnKind::Checkbox => {
            let on = matches!(a.value.as_str(), "true" | "1");
            drop(
                ui,
                if on {
                    tr("button_ui.checked")
                } else {
                    tr("button_ui.unchecked")
                },
                |ui| {
                    if choice(ui, tr("button_ui.checked"), on) {
                        a.value = "true".into();
                        changed = true;
                    }
                    if choice(ui, tr("button_ui.unchecked"), !on) {
                        a.value = "false".into();
                        changed = true;
                    }
                },
            );
        }
        ColumnKind::Select | ColumnKind::Status | ColumnKind::MultiSelect | ColumnKind::Person => {
            let shown = match a.value.as_str() {
                "@me" => tr("button_ui.me").to_string(),
                "" => tr("button_ui.empty").to_string(),
                v => v.to_string(),
            };
            drop(ui, &shown, |ui| {
                if col.kind == ColumnKind::Person
                    && choice(ui, tr("button_ui.me"), a.value == "@me")
                {
                    a.value = "@me".into();
                    changed = true;
                }
                if choice(ui, tr("button_ui.empty"), a.value.is_empty()) {
                    a.value.clear();
                    changed = true;
                }
                for o in &col.options {
                    if choice(ui, &o.name, a.value == o.name) {
                        a.value = o.name.clone();
                        changed = true;
                    }
                }
            });
        }
        _ => {
            let date = col.kind == ColumnKind::Date;
            changed |= ui
                .add(
                    egui::TextEdit::singleline(&mut a.value)
                        .hint_text(
                            RichText::new(if date { "@today+7" } else { "…" }).color(p.faint),
                        )
                        .desired_width((ui.available_width() - 70.0).max(60.0)),
                )
                .changed();
            // Variables: quien pulsa, hoy, dentro de una semana, ahora.
            drop(ui, "@", |ui| {
                for (label, v) in [
                    (tr("button_ui.var_me"), "@me"),
                    (tr("button_ui.var_today"), "@today"),
                    (tr("button_ui.var_week"), "@today+7"),
                    (tr("button_ui.var_now"), "@now"),
                ] {
                    if choice(ui, label, a.value == v) {
                        a.value = v.into();
                        changed = true;
                    }
                }
            });
        }
    }
    changed
}

/// Lista de propiedades a asignar (columna + valor) y «Editar otra propiedad».
fn props_editor(ui: &mut Ui, cols: &[Column], props: &mut Vec<Assign>) -> bool {
    let p = pal();
    let mut changed = false;
    let mut remove: Option<usize> = None;
    for (k, a) in props.iter_mut().enumerate() {
        let Some(col) = cols.iter().find(|c| c.id == a.col) else {
            remove = Some(k);
            continue;
        };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.allocate_ui(Vec2::new(150.0, 28.0), |ui| {
                ui.horizontal(|ui| {
                    crate::db_props::col_icon(ui, col, 13.0, p.muted);
                    ui.label(RichText::new(&col.name).size(13.5));
                });
            });
            changed |= value_input(ui, col, a);
            if ui.small_button("✕").clicked() {
                remove = Some(k);
            }
        });
    }
    if let Some(k) = remove {
        props.remove(k);
        changed = true;
    }
    let free: Vec<&Column> = cols
        .iter()
        .filter(|c| !c.kind.is_computed() && !props.iter().any(|a| a.col == c.id))
        .collect();
    if !free.is_empty() {
        drop(ui, tr("button_ui.edit_another_property"), |ui| {
            for c in free {
                if ui
                    .add(egui::Button::image_and_text(
                        icons::img(crate::db_props::kind_svg(c.kind), 13.0, p.muted),
                        &c.name,
                    ))
                    .clicked()
                {
                    props.push(Assign {
                        col: c.id,
                        value: String::new(),
                    });
                    changed = true;
                    ui.close_menu();
                }
            }
        });
    }
    changed
}

fn db_picker(ui: &mut Ui, env: &Env, cur: &mut Option<Id>, allow_this: bool) -> bool {
    let mut changed = false;
    let label = if cur.is_none() && allow_this {
        tr("button_ui.this_page").to_string()
    } else {
        db_name(env.ws, *cur)
    };
    drop(ui, &label, |ui| {
        if allow_this && choice(ui, tr("button_ui.this_page"), cur.is_none()) {
            *cur = None;
            changed = true;
        }
        for id in &env.ws.db_order {
            let Some(d) = env.ws.databases.get(id) else {
                continue;
            };
            if choice(ui, d.display_name(), *cur == Some(*id)) {
                *cur = Some(*id);
                changed = true;
            }
        }
    });
    changed
}

/// Bloques ↔ texto (una línea por bloque, con prefijos: «# », «## », «- », «[] », «> »).
pub fn blocks_to_text(blocks: &[Block]) -> String {
    blocks
        .iter()
        .map(|b| {
            let pre = match b.kind {
                BlockKind::H1 => "# ",
                BlockKind::H2 => "## ",
                BlockKind::H3 => "### ",
                BlockKind::Bullet => "- ",
                BlockKind::Numbered => "1. ",
                BlockKind::Todo => "[] ",
                BlockKind::Quote => "> ",
                _ => "",
            };
            format!("{pre}{}", b.text)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn text_to_blocks(t: &str) -> Vec<Block> {
    t.lines()
        .map(|l| {
            let (kind, rest) = if let Some(r) = l.strip_prefix("### ") {
                (BlockKind::H3, r)
            } else if let Some(r) = l.strip_prefix("## ") {
                (BlockKind::H2, r)
            } else if let Some(r) = l.strip_prefix("# ") {
                (BlockKind::H1, r)
            } else if let Some(r) = l.strip_prefix("- ") {
                (BlockKind::Bullet, r)
            } else if let Some(r) = l.strip_prefix("1. ") {
                (BlockKind::Numbered, r)
            } else if let Some(r) = l.strip_prefix("[] ") {
                (BlockKind::Todo, r)
            } else if let Some(r) = l.strip_prefix("> ") {
                (BlockKind::Quote, r)
            } else {
                (BlockKind::Paragraph, l)
            };
            Block::text(kind, rest)
        })
        .collect()
}

/// Acciones del menú «…» de un paso.
enum StepAct {
    Up,
    Down,
    Delete,
}

fn open_page_label(env: &Env, page: &PageRef) -> String {
    match page {
        PageRef::Created => tr("button_ui.page_created").to_string(),
        PageRef::This => tr("button_ui.this_page").to_string(),
        PageRef::Note { id } => env
            .ws
            .notes
            .get(id)
            .map(|n| n.title.clone())
            .unwrap_or_else(|| tr("button_ui.pick_page").to_string()),
        PageRef::Row { db, row } => env
            .ws
            .databases
            .get(db)
            .and_then(|d| d.rows.iter().find(|r| r.id == *row).map(|r| d.row_title(r)))
            .unwrap_or_else(|| tr("button_ui.pick_page").to_string()),
    }
}

fn step_card(ui: &mut Ui, env: &Env, step: &mut Step) -> (bool, Option<StepAct>) {
    let p = pal();
    let mut changed = false;
    let mut act: Option<StepAct> = None;
    egui::Frame::new()
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(8)
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(W - 48.0);
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                let tint = if matches!(step, Step::AddPage { .. }) {
                    p.accent
                } else {
                    p.muted
                };
                ui.painter().rect_filled(r, 6.0, tint.gamma_multiply(0.14));
                icons::paint(
                    ui,
                    step_icon(step),
                    egui::Rect::from_center_size(r.center(), Vec2::splat(16.0)),
                    tint,
                );
                ui.label(
                    RichText::new(step_title(step))
                        .size(14.0)
                        .family(theme::medium()),
                );
                // Selector propio de cada paso, junto al título.
                match step {
                    Step::AddPage { db, .. } => changed |= db_picker(ui, env, db, false),
                    Step::EditPages {
                        db, filters, props, ..
                    } => {
                        if db_picker(ui, env, db, env.has_row) {
                            filters.clear();
                            props.clear();
                            changed = true;
                        }
                    }
                    Step::OpenPage { page, .. } => {
                        let label = open_page_label(env, page);
                        drop(ui, &label, |ui| {
                            ui.set_min_width(220.0);
                            if choice(ui, tr("button_ui.page_created"), *page == PageRef::Created) {
                                *page = PageRef::Created;
                                changed = true;
                            }
                            if choice(ui, tr("button_ui.this_page"), *page == PageRef::This) {
                                *page = PageRef::This;
                                changed = true;
                            }
                            ui.separator();
                            ui.label(
                                RichText::new(tr("button_ui.pages"))
                                    .size(11.5)
                                    .color(p.muted),
                            );
                            egui::ScrollArea::vertical()
                                .max_height(200.0)
                                .show(ui, |ui| {
                                    for (id, n) in
                                        env.ws.notes.iter().filter(|(_, n)| !n.trashed).take(60)
                                    {
                                        let t = if n.title.is_empty() {
                                            tr("button_ui.untitled")
                                        } else {
                                            &n.title
                                        };
                                        if choice(ui, t, *page == (PageRef::Note { id: *id })) {
                                            *page = PageRef::Note { id: *id };
                                            changed = true;
                                        }
                                    }
                                });
                        });
                    }
                    _ => {}
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.scope(|ui| {
                        crate::database::ghost(ui);
                        egui::menu::menu_custom_button(
                            ui,
                            egui::Button::image(icons::img(icons::more(), 14.0, p.muted)),
                            |ui| {
                                if choice(ui, tr("button_ui.move_up"), false) {
                                    act = Some(StepAct::Up);
                                }
                                if choice(ui, tr("button_ui.move_down"), false) {
                                    act = Some(StepAct::Down);
                                }
                                if choice(ui, tr("button_ui.delete_step"), false) {
                                    act = Some(StepAct::Delete);
                                }
                            },
                        );
                    });
                });
            });
            match step {
                Step::AddPage { db, props } => {
                    if let Some(d) = db.and_then(|d| env.ws.databases.get(&d)) {
                        changed |= props_editor(ui, &d.columns, props);
                    }
                }
                Step::EditPages {
                    db, filters, props, ..
                } => {
                    let cols: Vec<Column> = match db {
                        Some(d) => env
                            .ws
                            .databases
                            .get(d)
                            .map(|d| d.columns.clone())
                            .unwrap_or_default(),
                        // «Esta página»: se ofrecen las propiedades de todas las bases.
                        None => env
                            .ws
                            .databases
                            .values()
                            .flat_map(|d| d.columns.clone())
                            .collect(),
                    };
                    if db.is_some() {
                        ui.label(
                            RichText::new(tr("button_ui.filter_pages"))
                                .size(11.5)
                                .color(p.muted),
                        );
                        let mut rm = None;
                        for (k, f) in filters.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                                let cn = cols
                                    .iter()
                                    .find(|c| c.id == f.col)
                                    .map(|c| c.name.clone())
                                    .unwrap_or_default();
                                drop(ui, &cn, |ui| {
                                    for c in &cols {
                                        if choice(ui, &c.name, c.id == f.col) {
                                            f.col = c.id;
                                            changed = true;
                                        }
                                    }
                                });
                                drop(ui, &f.op.label().to_lowercase(), |ui| {
                                    for op in FilterOp::ALL {
                                        if choice(ui, op.label(), f.op == op) {
                                            f.op = op;
                                            changed = true;
                                        }
                                    }
                                });
                                if f.op.needs_value() {
                                    changed |= ui
                                        .add(
                                            egui::TextEdit::singleline(&mut f.value)
                                                .desired_width(140.0),
                                        )
                                        .changed();
                                }
                                if ui.small_button("✕").clicked() {
                                    rm = Some(k);
                                }
                            });
                        }
                        if let Some(k) = rm {
                            filters.remove(k);
                            changed = true;
                        }
                        if !cols.is_empty() && ui.small_button(tr("button_ui.add_filter")).clicked()
                        {
                            filters.push(Filter {
                                col: cols[0].id,
                                op: FilterOp::Eq,
                                value: String::new(),
                            });
                            changed = true;
                        }
                        ui.separator();
                    }
                    changed |= props_editor(ui, &cols, props);
                }
                Step::InsertBlocks { blocks, above } => {
                    if !env.can_insert {
                        ui.label(
                            RichText::new(tr("button_ui.insert_only_pages"))
                                .size(12.0)
                                .color(p.faint),
                        );
                    }
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(tr("button_ui.insert_where")).size(13.5));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            drop(
                                ui,
                                if *above {
                                    tr("button_ui.insert_above")
                                } else {
                                    tr("button_ui.insert_below")
                                },
                                |ui| {
                                    if choice(ui, tr("button_ui.insert_below"), !*above) {
                                        *above = false;
                                        changed = true;
                                    }
                                    if choice(ui, tr("button_ui.insert_above"), *above) {
                                        *above = true;
                                        changed = true;
                                    }
                                },
                            );
                        });
                    });
                    let mut text = blocks_to_text(blocks);
                    let r = ui.add(
                        egui::TextEdit::multiline(&mut text)
                            .desired_rows(4)
                            .desired_width(f32::INFINITY)
                            .hint_text(RichText::new(tr("button_ui.blocks_hint")).color(p.faint)),
                    );
                    if r.changed() {
                        *blocks = text_to_blocks(&text);
                        changed = true;
                    }
                }
                Step::OpenPage { full, .. } => {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(tr("button_ui.open_page_in")).size(13.5));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            drop(
                                ui,
                                if *full {
                                    tr("button_ui.full_page")
                                } else {
                                    tr("button_ui.center_peek")
                                },
                                |ui| {
                                    if choice(ui, tr("button_ui.center_peek"), !*full) {
                                        *full = false;
                                        changed = true;
                                    }
                                    if choice(ui, tr("button_ui.full_page"), *full) {
                                        *full = true;
                                        changed = true;
                                    }
                                },
                            );
                        });
                    });
                }
                Step::Confirm { text } => {
                    changed |= ui
                        .add(
                            egui::TextEdit::multiline(text)
                                .desired_rows(2)
                                .desired_width(f32::INFINITY)
                                .hint_text(
                                    RichText::new(tr("button_ui.confirm_hint")).color(p.faint),
                                ),
                        )
                        .changed();
                }
                Step::OpenUrl { url } => {
                    changed |= ui
                        .add(
                            egui::TextEdit::singleline(url)
                                .hint_text(RichText::new("https://…").color(p.faint))
                                .desired_width(f32::INFINITY),
                        )
                        .changed();
                }
            }
        });
    (changed, act)
}

/// Ventana de edición. Devuelve (sigue abierta, hubo cambios).
pub fn window(ctx: &egui::Context, env: &Env, cfg: &mut ButtonCfg) -> (bool, bool) {
    let p = pal();
    let mut open = true;
    let mut changed = false;
    // Fondo que oscurece la página, como un diálogo modal.
    egui::Area::new(egui::Id::new("btn-modal-bg"))
        .order(egui::Order::Middle)
        .fixed_pos(egui::Pos2::ZERO)
        .show(ctx, |ui| {
            let r = ctx.screen_rect();
            ui.painter()
                .rect_filled(r, 0.0, Color32::from_black_alpha(90));
            if ui.allocate_rect(r, Sense::click()).clicked() {
                open = false;
            }
        });
    egui::Area::new(egui::Id::new("btn-editor"))
        .order(egui::Order::Foreground)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(p.card)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(12)
                .shadow(egui::Shadow {
                    offset: [0, 10],
                    blur: 40,
                    spread: 0,
                    color: Color32::from_black_alpha(80),
                })
                .inner_margin(egui::Margin::same(14))
                .show(ui, |ui| {
                    ui.set_width(W);
                    egui::ScrollArea::vertical()
                        .max_height((ctx.screen_rect().height() - 120.0).max(200.0))
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                            // Icono + nombre + Listo.
                            ui.horizontal(|ui| {
                                let (r, resp) =
                                    ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
                                ui.painter().rect_stroke(
                                    r,
                                    7.0,
                                    Stroke::new(
                                        1.0,
                                        if resp.hovered() { p.accent } else { p.border },
                                    ),
                                    egui::StrokeKind::Inside,
                                );
                                if cfg.icon.is_empty() {
                                    icons::paint(
                                        ui,
                                        icons::button_click(),
                                        egui::Rect::from_center_size(r.center(), Vec2::splat(16.0)),
                                        p.muted,
                                    );
                                } else {
                                    crate::emoji::paint_icon(
                                        ui,
                                        egui::Rect::from_center_size(r.center(), Vec2::splat(18.0)),
                                        &cfg.icon,
                                        17.0,
                                    );
                                }
                                let pid = egui::Id::new("btn-icon-pop");
                                if resp
                                    .clone()
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    ui.memory_mut(|m| m.toggle_popup(pid));
                                }
                                egui::popup_below_widget(
                                    ui,
                                    pid,
                                    &resp,
                                    egui::PopupCloseBehavior::CloseOnClickOutside,
                                    |ui| {
                                        if let Some(e) = crate::page::emoji_grid(ui) {
                                            cfg.icon = e;
                                            changed = true;
                                            ui.memory_mut(|m| m.close_popup());
                                        }
                                    },
                                );
                                changed |= ui
                                    .add(
                                        egui::TextEdit::singleline(&mut cfg.label)
                                            .hint_text(
                                                RichText::new(tr("button_ui.button_name"))
                                                    .color(p.faint),
                                            )
                                            .font(egui::FontId::new(15.0, theme::medium()))
                                            .desired_width(W - 34.0 - 80.0 - 40.0),
                                    )
                                    .changed();
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(tr("button_ui.done"))
                                                .color(Color32::WHITE)
                                                .family(theme::semibold()),
                                        )
                                        .fill(Color32::from_rgb(0x23, 0x83, 0xE2))
                                        .min_size(Vec2::new(70.0, 32.0)),
                                    )
                                    .clicked()
                                {
                                    open = false;
                                }
                            });
                            ui.label(
                                RichText::new(tr("button_ui.when_clicked"))
                                    .size(13.0)
                                    .color(p.muted),
                            );

                            let n = cfg.steps.len();
                            let mut act: Option<(usize, StepAct)> = None;
                            for k in 0..n {
                                let (c, a) = step_card(ui, env, &mut cfg.steps[k]);
                                changed |= c;
                                if let Some(a) = a {
                                    act = Some((k, a));
                                }
                            }
                            if let Some((k, a)) = act {
                                match a {
                                    StepAct::Up if k > 0 => cfg.steps.swap(k, k - 1),
                                    StepAct::Down if k + 1 < cfg.steps.len() => {
                                        cfg.steps.swap(k, k + 1)
                                    }
                                    StepAct::Delete => {
                                        cfg.steps.remove(k);
                                    }
                                    _ => {}
                                }
                                changed = true;
                            }
                            // + Agregar otro paso.
                            let first_db = env.ws.db_order.first().copied();
                            drop(ui, &format!("+  {}", tr("button_ui.add_step")), |ui| {
                                ui.set_min_width(230.0);
                                let items: Vec<(egui::ImageSource<'static>, &str, Step)> = vec![
                                    (
                                        icons::plus(),
                                        tr("button_ui.step_add_page"),
                                        Step::AddPage {
                                            db: first_db,
                                            props: vec![],
                                        },
                                    ),
                                    (
                                        icons::pen(),
                                        tr("button_ui.step_edit_pages"),
                                        Step::EditPages {
                                            db: if env.has_row { None } else { first_db },
                                            filters: vec![],
                                            match_any: false,
                                            props: vec![],
                                        },
                                    ),
                                    (
                                        icons::file_text(),
                                        tr("button_ui.step_insert_blocks"),
                                        Step::InsertBlocks {
                                            blocks: vec![],
                                            above: false,
                                        },
                                    ),
                                    (
                                        icons::arrow_up_right(),
                                        tr("button_ui.step_open_page"),
                                        Step::OpenPage {
                                            page: PageRef::Created,
                                            full: false,
                                        },
                                    ),
                                    (
                                        icons::check(),
                                        tr("button_ui.step_confirm"),
                                        Step::Confirm {
                                            text: tr("button_ui.confirm_default").into(),
                                        },
                                    ),
                                    (
                                        icons::link(),
                                        tr("button_ui.step_open_link"),
                                        Step::OpenUrl { url: String::new() },
                                    ),
                                ];
                                for (ic, label, step) in items {
                                    if ui
                                        .add(egui::Button::image_and_text(
                                            icons::img(ic, 14.0, p.muted),
                                            label,
                                        ))
                                        .clicked()
                                    {
                                        cfg.steps.push(step);
                                        changed = true;
                                        ui.close_menu();
                                    }
                                }
                            });
                        });
                });
        });
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        open = false;
    }
    (open, changed)
}

/// Diálogo de un paso de confirmación. `Some(true)` acepta, `Some(false)` cancela.
pub fn confirm_dialog(ctx: &egui::Context, text: &str) -> Option<bool> {
    let p = pal();
    let mut res = None;
    egui::Area::new(egui::Id::new("btn-confirm-bg"))
        .order(egui::Order::Middle)
        .fixed_pos(egui::Pos2::ZERO)
        .show(ctx, |ui| {
            let r = ctx.screen_rect();
            ui.painter()
                .rect_filled(r, 0.0, Color32::from_black_alpha(90));
            ui.allocate_rect(r, Sense::click());
        });
    egui::Area::new(egui::Id::new("btn-confirm"))
        .order(egui::Order::Foreground)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(p.card)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(12)
                .inner_margin(egui::Margin::same(18))
                .show(ui, |ui| {
                    ui.set_width(380.0);
                    ui.label(RichText::new(text).size(14.5));
                    ui.add_space(12.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(tr("button_ui.continue")).color(Color32::WHITE),
                                )
                                .fill(Color32::from_rgb(0x23, 0x83, 0xE2))
                                .min_size(Vec2::new(90.0, 30.0)),
                            )
                            .clicked()
                        {
                            res = Some(true);
                        }
                        if ui
                            .add(
                                egui::Button::new(tr("button_ui.cancel"))
                                    .min_size(Vec2::new(80.0, 30.0)),
                            )
                            .clicked()
                        {
                            res = Some(false);
                        }
                    });
                });
        });
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        res = Some(false);
    }
    res
}

// ---------- bloque botón del editor ----------

static WANT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Pide abrir la configuración del botón recién creado.
pub fn want_edit(id: Id) {
    WANT.store(id, std::sync::atomic::Ordering::Relaxed);
}

pub fn take_want(id: Id) -> bool {
    WANT.compare_exchange(
        id,
        0,
        std::sync::atomic::Ordering::Relaxed,
        std::sync::atomic::Ordering::Relaxed,
    )
    .is_ok()
}

/// Dibuja el bloque botón. Devuelve (pulsado, abrir configuración).
pub fn block(ui: &mut Ui, b: &Block, locked: bool) -> (bool, bool) {
    let p = pal();
    let cfg_icon = b
        .button
        .as_ref()
        .map(|c| c.icon.clone())
        .unwrap_or_default();
    let cfg_label = b.button.as_ref().map(|c| c.label.as_str()).unwrap_or("");
    let label = if cfg_label.trim().is_empty() {
        tr("editor.button")
    } else {
        cfg_label
    };
    let mut run = false;
    let mut edit = false;
    ui.horizontal(|ui| {
        let size = ui.fonts(|f| {
            f.layout_no_wrap(
                label.to_string(),
                egui::FontId::new(14.5, theme::medium()),
                p.text,
            )
            .size()
        });
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(size.x + 54.0, 34.0), Sense::click());
        let fill = if resp.hovered() { p.hover } else { p.card };
        ui.painter().rect_filled(rect, 7.0, fill);
        ui.painter().rect_stroke(
            rect,
            7.0,
            Stroke::new(1.0, p.border),
            egui::StrokeKind::Inside,
        );
        let ic = egui::Rect::from_center_size(
            egui::pos2(rect.left() + 20.0, rect.center().y),
            Vec2::splat(17.0),
        );
        if cfg_icon.is_empty() {
            icons::paint(ui, icons::button_click(), ic, p.muted);
        } else {
            crate::emoji::paint_icon(ui, ic, &cfg_icon, 16.0);
        }
        ui.painter().text(
            egui::pos2(rect.left() + 36.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            egui::FontId::new(14.5, theme::medium()),
            p.text,
        );
        if resp
            .clone()
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            run = true;
        }
        if !locked {
            // Engranaje junto al botón para configurarlo.
            let g = ui.add(
                egui::Button::image(icons::img(icons::settings(), 14.0, p.faint)).frame(false),
            );
            if g.on_hover_text(tr("button_ui.configure")).clicked() {
                edit = true;
            }
        }
    });
    (run, edit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_text_roundtrip() {
        let t = "# Título\n- uno\n[] tarea\nlibre";
        let b = text_to_blocks(t);
        assert_eq!(b.len(), 4);
        assert_eq!(b[0].kind, BlockKind::H1);
        assert_eq!(b[2].kind, BlockKind::Todo);
        assert_eq!(blocks_to_text(&b), t);
    }
}
