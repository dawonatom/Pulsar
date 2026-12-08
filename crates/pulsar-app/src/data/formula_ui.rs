//! Editor de fórmulas al estilo de Notion: código con colores, vista previa sobre una fila,
//! lista de propiedades y de funciones (con ayuda y ejemplo al pasar el ratón).

use crate::database::DbUi;
use crate::db_props::kind_svg;
use crate::i18n::tr;
use crate::icons;
use crate::theme::{self, pal};
use eframe::egui::{
    self, Align2, Color32, FontFamily, FontId, RichText, Sense, Stroke, Ui, Vec2,
    text::{CCursor, CCursorRange, LayoutJob, TextFormat},
};
use pulsar_core::formula::{self, Value};
use pulsar_core::formula_docs::{CATEGORIES, FUNCTIONS, FnDoc};
use pulsar_core::{ColumnKind, Database, Id};

#[derive(Default)]
pub struct Fx {
    col: Id,
    orig: String,
    draft: String,
    row: usize,
    tab: u8,
    search: String,
    hover: Option<Hover>,
}

#[derive(Clone, PartialEq)]
enum Hover {
    Func(usize),
    Prop(Id),
}

/// Clave temporal con la que el menú de la propiedad pide abrir el editor.
pub fn open_request_id() -> egui::Id {
    egui::Id::new("formula-editor-open")
}

pub fn request_open(ctx: &egui::Context, col: Id) {
    ctx.data_mut(|d| d.insert_temp(open_request_id(), col));
}

// ---------------- texto con estilos (style()) ----------------

pub(crate) fn color_of(name: &str) -> Option<u8> {
    Some(match name {
        "gray" | "grey" | "gris" => 0,
        "brown" | "marrón" | "marron" => 1,
        "orange" | "naranja" => 2,
        "yellow" | "amarillo" => 3,
        "green" | "verde" => 4,
        "blue" | "azul" => 5,
        "purple" | "morado" => 6,
        "pink" | "rosa" => 7,
        "red" | "rojo" => 8,
        _ => return None,
    })
}

/// Texto de una fórmula (con marcas de `style()`) como texto dibujable.
pub fn styled_job(text: &str, size: f32, base: Color32) -> LayoutJob {
    let mut job = LayoutJob::default();
    for (t, args) in formula::style_runs(text) {
        let (mut bold, mut italic, mut under, mut strike, mut code) =
            (false, false, false, false, false);
        let mut color = base;
        let mut bg = Color32::TRANSPARENT;
        for a in &args {
            match a.as_str() {
                "b" => bold = true,
                "i" => italic = true,
                "u" => under = true,
                "s" => strike = true,
                "c" => code = true,
                other => {
                    if let Some(c) = other.strip_suffix("_background").and_then(color_of) {
                        let (b, f) = theme::tag_colors(c);
                        bg = b;
                        color = f;
                    } else if let Some(c) = color_of(other) {
                        color = theme::tag_solid(c);
                    }
                }
            }
        }
        let family = if code {
            FontFamily::Monospace
        } else if bold {
            theme::bold()
        } else {
            FontFamily::Proportional
        };
        let mut f = TextFormat::simple(FontId::new(size, family), color);
        f.italics = italic;
        f.background = bg;
        if under {
            f.underline = Stroke::new(1.0, color);
        }
        if strike {
            f.strikethrough = Stroke::new(1.0, color);
        }
        job.append(&t, 0.0, f);
    }
    job
}

// ---------------- colores del código ----------------

fn highlight(text: &str, size: f32) -> LayoutJob {
    let p = pal();
    let dark = theme::is_dark();
    let mono = FontId::monospace(size);
    let c_str = if dark {
        Color32::from_rgb(0x86, 0xEF, 0xAC)
    } else {
        Color32::from_rgb(0x15, 0x80, 0x3D)
    };
    let c_num = if dark {
        Color32::from_rgb(0xFD, 0xBA, 0x74)
    } else {
        Color32::from_rgb(0xC2, 0x41, 0x0C)
    };
    let c_fn = if dark {
        Color32::from_rgb(0x93, 0xC5, 0xFD)
    } else {
        Color32::from_rgb(0x1D, 0x4E, 0xD8)
    };
    let c_kw = if dark {
        Color32::from_rgb(0xD8, 0xB4, 0xFE)
    } else {
        Color32::from_rgb(0x7E, 0x22, 0xCE)
    };
    let c_prop = if dark {
        Color32::from_rgb(0xFC, 0xD3, 0x4D)
    } else {
        Color32::from_rgb(0xA1, 0x62, 0x07)
    };
    let fmt = |c: Color32| TextFormat::simple(mono.clone(), c);
    let mut job = LayoutJob::default();
    let c: Vec<char> = text.chars().collect();
    let mut i = 0;
    let mut after_prop = false;
    let push = |job: &mut LayoutJob, from: usize, to: usize, f: TextFormat| {
        job.append(&c[from..to].iter().collect::<String>(), 0.0, f);
    };
    while i < c.len() {
        let ch = c[i];
        if ch == '"' || ch == '\'' || ch == '“' {
            let close = if ch == '“' { '”' } else { ch };
            let s = i;
            i += 1;
            while i < c.len() && c[i] != close {
                if c[i] == '\\' {
                    i += 1;
                }
                i += 1;
            }
            i = (i + 1).min(c.len());
            if after_prop {
                let mut f = fmt(c_prop);
                f.background = c_prop.gamma_multiply(0.16);
                push(&mut job, s, i, f);
            } else {
                push(&mut job, s, i, fmt(c_str));
            }
            after_prop = false;
        } else if ch.is_ascii_digit() {
            let s = i;
            while i < c.len() && (c[i].is_ascii_digit() || c[i] == '.') {
                i += 1;
            }
            push(&mut job, s, i, fmt(c_num));
        } else if ch.is_alphabetic() || ch == '_' {
            let s = i;
            while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_') {
                i += 1;
            }
            let w: String = c[s..i].iter().collect();
            let lw = w.to_lowercase();
            let call = c.get(i) == Some(&'(');
            after_prop = call && lw == "prop";
            let col = if call {
                c_fn
            } else if matches!(
                lw.as_str(),
                "true" | "false" | "and" | "or" | "not" | "current" | "index"
            ) {
                c_kw
            } else {
                p.text
            };
            push(&mut job, s, i, fmt(col));
        } else {
            let s = i;
            i += 1;
            push(
                &mut job,
                s,
                i,
                fmt(if "()[],".contains(ch) {
                    p.faint
                } else {
                    p.muted
                }),
            );
        }
    }
    job
}

// ---------------- ventana ----------------

fn type_name(v: &Value) -> &'static str {
    match v {
        Value::Empty => tr("formula_ui.empty"),
        Value::Num(_) => tr("formula_ui.number"),
        Value::Str(_) => tr("formula_ui.type_text"),
        Value::Bool(_) => tr("formula_ui.type_boolean"),
        Value::Date(..) | Value::Range(..) => tr("formula_ui.type_date"),
        Value::List(_) => tr("formula_ui.type_list"),
    }
}

fn insert_at_cursor(
    ctx: &egui::Context,
    eid: egui::Id,
    draft: &mut String,
    ins: &str,
    back: usize,
) {
    let mut state = egui::TextEdit::load_state(ctx, eid).unwrap_or_default();
    let n = draft.chars().count();
    let idx = state
        .cursor
        .char_range()
        .map(|r| r.primary.index.min(n))
        .unwrap_or(n);
    let byte = draft
        .char_indices()
        .nth(idx)
        .map(|(b, _)| b)
        .unwrap_or(draft.len());
    draft.insert_str(byte, ins);
    let at = idx + ins.chars().count() - back;
    state
        .cursor
        .set_char_range(Some(CCursorRange::one(CCursor::new(at))));
    state.store(ctx, eid);
    ctx.memory_mut(|m| m.request_focus(eid));
}

/// Dibuja el editor si está abierto (o si el menú de una propiedad de `db` lo pidió).
/// Devuelve `true` si cambió la fórmula.
pub fn show(ctx: &egui::Context, db: &mut Database, st: &mut DbUi) -> bool {
    if st.fx.is_none()
        && let Some(cid) = ctx.data(|d| d.get_temp::<Id>(open_request_id()))
        && let Some(col) = db
            .columns
            .iter()
            .find(|c| c.id == cid && c.kind == ColumnKind::Formula)
    {
        ctx.data_mut(|d| d.remove::<Id>(open_request_id()));
        st.fx = Some(Fx {
            col: cid,
            orig: col.formula.clone(),
            draft: col.formula.clone(),
            ..Default::default()
        });
    }
    let Some(mut fx) = st.fx.take() else {
        return false;
    };
    let Some(ci) = db.columns.iter().position(|c| c.id == fx.col) else {
        // La fórmula es de otra base de datos: se devuelve para que la dibuje la suya.
        st.fx = Some(fx);
        return false;
    };
    let p = pal();
    let mut changed = false;
    let mut close = false;
    let mut op: Option<crate::database::ColOp> = None;
    let mut name = db.columns[ci].name.clone();
    let eid = egui::Id::new(("fx-edit", fx.col));

    // Vista previa con la fila elegida.
    let row_i = fx.row.min(db.rows.len().saturating_sub(1));
    let preview = db
        .rows
        .get(row_i)
        .map(|r| pulsar_core::preview_formula(db, r, &fx.draft));
    let titles: Vec<String> = db.rows.iter().take(200).map(|r| db.row_title(r)).collect();
    let props: Vec<(Id, String, ColumnKind)> = db
        .columns
        .iter()
        .filter(|c| c.id != fx.col)
        .map(|c| (c.id, c.name.clone(), c.kind))
        .collect();
    let prop_value = |id: Id| -> Option<String> {
        let col = db.columns.iter().find(|c| c.id == id)?;
        let row = db.rows.get(row_i)?;
        let t = row.text(col.id);
        Some(if t.is_empty() { String::new() } else { t })
    };

    let screen = ctx.screen_rect();
    // Fondo atenuado.
    egui::Area::new(egui::Id::new("fx-backdrop"))
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, r) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter()
                .rect_filled(rect, 0.0, Color32::from_black_alpha(90));
            if r.clicked() {
                close = true;
            }
        });

    let width = 700.0f32.min(screen.width() - 40.0);
    let height = 640.0f32.min(screen.height() - 40.0);
    egui::Window::new(tr("formula_ui.edit_formula"))
        .id(egui::Id::new(("fx-window", fx.col)))
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .order(egui::Order::Foreground)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(width, height))
        .frame(
            egui::Frame::new()
                .fill(p.card)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(14)
                .shadow(egui::Shadow {
                    offset: [0, 12],
                    blur: 40,
                    spread: 0,
                    color: Color32::from_black_alpha(80),
                })
                .inner_margin(egui::Margin::same(16)),
        )
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut name)
                        .font(FontId::new(17.0, theme::bold()))
                        .frame(false)
                        .hint_text(tr("formula_ui.property_name"))
                        .desired_width(260.0),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icons::button(ui, icons::x(), 15.0, p.muted)
                        .on_hover_text(tr("formula_ui.close_esc"))
                        .clicked()
                    {
                        close = true;
                    }
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(tr("formula_ui.discard_changes"))
                                    .size(12.5)
                                    .color(p.muted),
                            )
                            .frame(false),
                        )
                        .clicked()
                    {
                        fx.draft = fx.orig.clone();
                        close = true;
                    }
                });
            });

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let btn = |ui: &mut Ui, t: &str, c: Color32| {
                    ui.add(
                        egui::Button::new(RichText::new(t).size(12.0).color(c))
                            .fill(p.hover)
                            .corner_radius(6),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                };
                if btn(ui, tr("formula_ui.sort_ascending"), p.muted) {
                    op = Some(crate::database::ColOp::Sort(fx.col, false));
                }
                if btn(ui, tr("formula_ui.sort_descending"), p.muted) {
                    op = Some(crate::database::ColOp::Sort(fx.col, true));
                }
                if btn(ui, tr("db_menus.filter"), p.muted) {
                    op = Some(crate::database::ColOp::Filter(fx.col));
                }
                if btn(ui, tr("db_menus.duplicate"), p.muted) {
                    op = Some(crate::database::ColOp::Duplicate(fx.col));
                    close = true;
                }
                if btn(ui, tr("db_menus.insert_right"), p.muted) {
                    op = Some(crate::database::ColOp::Insert(fx.col, true));
                    close = true;
                }
                if btn(ui, tr("formula_ui.hide"), p.muted) {
                    op = Some(crate::database::ColOp::Hide(fx.col));
                    close = true;
                }
                if btn(ui, tr("formula_ui.delete_property"), p.danger) {
                    op = Some(crate::database::ColOp::Delete(fx.col));
                    close = true;
                }
            });

            // ---- código ----
            egui::Frame::new()
                .fill(p.code_bg)
                .corner_radius(8)
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    let mut layouter = |ui: &Ui, text: &str, wrap: f32| {
                        let mut job = highlight(text, 13.5);
                        job.wrap.max_width = wrap;
                        ui.fonts(|f| f.layout_job(job))
                    };
                    let out = egui::TextEdit::multiline(&mut fx.draft)
                        .id(eid)
                        .frame(false)
                        .desired_rows(7)
                        .desired_width(f32::INFINITY)
                        .hint_text(
                            RichText::new(tr("formula_ui.write_a_formula_e_g")).color(p.faint),
                        )
                        .layouter(&mut layouter)
                        .show(ui);
                    if fx.draft.is_empty()
                        && !out.response.has_focus()
                        && ui.ctx().memory(|m| m.focused().is_none())
                    {
                        out.response.request_focus();
                    }
                });

            // ---- vista previa ----
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(tr("formula_ui.preview_with"))
                        .size(12.5)
                        .color(p.muted),
                );
                if titles.is_empty() {
                    ui.label(
                        RichText::new(tr("formula_ui.no_rows"))
                            .size(12.5)
                            .color(p.faint),
                    );
                } else {
                    egui::ComboBox::from_id_salt("fx-row")
                        .width(240.0)
                        .selected_text(titles.get(row_i).cloned().unwrap_or_default())
                        .show_ui(ui, |ui| {
                            for (k, t) in titles.iter().enumerate() {
                                if ui.selectable_label(k == row_i, t).clicked() {
                                    fx.row = k;
                                }
                            }
                        });
                }
                if let Some(Ok((v, _))) = &preview {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        theme::pill(
                            ui,
                            &crate::i18n::tr_args(
                                "formula_ui.type",
                                &[("n0", (type_name(v)).to_string())],
                            ),
                            0,
                        );
                    });
                }
            });
            egui::Frame::new()
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(8)
                .inner_margin(egui::Margin::symmetric(12, 9))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_min_height(20.0);
                    match &preview {
                        None => {
                            ui.label(
                                RichText::new(tr("formula_ui.add_a_row_to_see")).color(p.faint),
                            );
                        }
                        Some(Err(e)) => {
                            ui.label(RichText::new(e).size(13.0).color(p.danger));
                        }
                        Some(Ok((v, notes))) => {
                            let t = v.text();
                            if fx.draft.trim().is_empty() {
                                ui.label(RichText::new(tr("formula_ui.no_result")).color(p.faint));
                            } else if t.is_empty() && notes.is_empty() {
                                ui.label(RichText::new(tr("formula_ui.empty_2")).color(p.faint));
                            } else if !t.is_empty() {
                                let mut job = styled_job(&t, 14.0, p.text);
                                job.wrap.max_width = ui.available_width();
                                ui.label(job);
                            }
                            for n in notes {
                                ui.horizontal(|ui| {
                                    ui.add(icons::img(icons::bell(), 13.0, theme::tag_solid(2)));
                                    ui.label(
                                        RichText::new(crate::i18n::tr_args(
                                            "formula_ui.alert",
                                            &[("n0", n.message.to_string())],
                                        ))
                                        .size(12.5)
                                        .color(theme::tag_solid(2)),
                                    );
                                });
                            }
                        }
                    }
                });

            // ---- listas y ayuda ----
            ui.add_space(2.0);
            let avail = ui.available_size();
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                let left_w = 250.0;
                ui.vertical(|ui| {
                    ui.set_width(left_w);
                    ui.horizontal(|ui| {
                        for (k, name) in [tr("formula_ui.properties"), tr("formula_ui.functions")]
                            .iter()
                            .enumerate()
                        {
                            let on = fx.tab as usize == k;
                            let r = ui.add(
                                egui::Button::new(RichText::new(*name).size(12.5).color(if on {
                                    p.text
                                } else {
                                    p.muted
                                }))
                                .fill(if on { p.selected } else { Color32::TRANSPARENT })
                                .corner_radius(6),
                            );
                            if r.clicked() {
                                fx.tab = k as u8;
                            }
                        }
                    });
                    if fx.tab == 1 {
                        ui.add(
                            egui::TextEdit::singleline(&mut fx.search)
                                .hint_text(tr("formula_ui.search_function"))
                                .desired_width(left_w),
                        );
                    }
                    egui::ScrollArea::vertical()
                        .id_salt("fx-left")
                        .max_height((avail.y - 40.0).max(120.0))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_width(left_w - 8.0);
                            ui.spacing_mut().item_spacing.y = 1.0;
                            if fx.tab == 0 {
                                for (id, name, kind) in &props {
                                    let (rect, r) = ui.allocate_exact_size(
                                        Vec2::new(ui.available_width(), 26.0),
                                        Sense::click(),
                                    );
                                    if r.hovered() || fx.hover == Some(Hover::Prop(*id)) {
                                        ui.painter().rect_filled(rect, 6.0, p.hover);
                                    }
                                    let ic = egui::Rect::from_center_size(
                                        egui::pos2(rect.left() + 14.0, rect.center().y),
                                        Vec2::splat(14.0),
                                    );
                                    icons::img(kind_svg(*kind), 14.0, p.muted)
                                        .paint_at(ui, icons::snap(ui.ctx().pixels_per_point(), ic));
                                    ui.painter().text(
                                        egui::pos2(rect.left() + 30.0, rect.center().y),
                                        Align2::LEFT_CENTER,
                                        name,
                                        FontId::proportional(13.0),
                                        p.text,
                                    );
                                    if r.hovered() {
                                        fx.hover = Some(Hover::Prop(*id));
                                    }
                                    if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                        insert_at_cursor(
                                            ui.ctx(),
                                            eid,
                                            &mut fx.draft,
                                            &format!("prop(\"{name}\")"),
                                            0,
                                        );
                                    }
                                }
                                if props.is_empty() {
                                    ui.label(
                                        RichText::new(tr("formula_ui.this_database_has_no_more"))
                                            .size(12.0)
                                            .color(p.faint),
                                    );
                                }
                            } else {
                                let q = fx.search.trim().to_lowercase();
                                for cat in CATEGORIES {
                                    let list: Vec<(usize, &FnDoc)> = FUNCTIONS
                                        .iter()
                                        .enumerate()
                                        .filter(|(_, f)| {
                                            f.cat == cat
                                                && (q.is_empty()
                                                    || f.name.to_lowercase().contains(&q))
                                        })
                                        .collect();
                                    if list.is_empty() {
                                        continue;
                                    }
                                    ui.add_space(4.0);
                                    ui.label(theme::section_label(
                                        pulsar_core::formula_docs::category_label(cat),
                                    ));
                                    for (k, f) in list {
                                        let (rect, r) = ui.allocate_exact_size(
                                            Vec2::new(ui.available_width(), 24.0),
                                            Sense::click(),
                                        );
                                        if r.hovered() || fx.hover == Some(Hover::Func(k)) {
                                            ui.painter().rect_filled(rect, 6.0, p.hover);
                                        }
                                        ui.painter().text(
                                            egui::pos2(rect.left() + 8.0, rect.center().y),
                                            Align2::LEFT_CENTER,
                                            f.name,
                                            FontId::monospace(12.5),
                                            p.text,
                                        );
                                        if r.hovered() {
                                            fx.hover = Some(Hover::Func(k));
                                        }
                                        if r.on_hover_cursor(egui::CursorIcon::PointingHand)
                                            .clicked()
                                        {
                                            let has_args =
                                                f.sig.contains("(") && !f.sig.ends_with("()");
                                            insert_at_cursor(
                                                ui.ctx(),
                                                eid,
                                                &mut fx.draft,
                                                &format!("{}()", f.name),
                                                if has_args { 1 } else { 0 },
                                            );
                                        }
                                    }
                                }
                            }
                        });
                });

                // Ayuda a la derecha.
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width());
                    ui.add_space(4.0);
                    match fx.hover.clone() {
                        Some(Hover::Func(k)) => {
                            let f = &FUNCTIONS[k];
                            ui.label(RichText::new(f.name).size(15.0).family(theme::bold()));
                            ui.label(RichText::new(f.desc()).size(12.5).color(p.muted));
                            ui.add_space(4.0);
                            code_box(ui, f.sig(), p.text);
                            ui.label(theme::section_label(tr("formula_ui.example")));
                            let ex = ui.scope(|ui| code_box(ui, f.example, p.text)).response;
                            if ex
                                .interact(Sense::click())
                                .on_hover_text(tr("formula_ui.insert_the_example"))
                                .clicked()
                            {
                                insert_at_cursor(ui.ctx(), eid, &mut fx.draft, f.example, 0);
                            }
                            let none = |_: &str| Value::Empty;
                            if let Ok(v) = formula::eval(f.example, &none) {
                                let t = formula::strip_style(&v.text());
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(tr("formula_ui.result"))
                                            .size(12.0)
                                            .color(p.muted),
                                    );
                                    let shown = if f.name == "now"
                                        || f.name == "today"
                                        || f.name == "notify"
                                    {
                                        "…".to_string()
                                    } else {
                                        t
                                    };
                                    ui.label(
                                        RichText::new(shown).size(13.0).family(theme::semibold()),
                                    );
                                });
                            }
                        }
                        Some(Hover::Prop(id)) => {
                            if let Some((_, name, kind)) = props.iter().find(|x| x.0 == id) {
                                ui.label(RichText::new(name).size(15.0).family(theme::bold()));
                                ui.label(
                                    RichText::new(crate::i18n::tr_args(
                                        "formula_ui.property_of_type",
                                        &[("n0", (kind.label().to_lowercase()).to_string())],
                                    ))
                                    .size(12.5)
                                    .color(p.muted),
                                );
                                ui.add_space(4.0);
                                code_box(ui, &format!("prop(\"{name}\")"), p.text);
                                if *kind == ColumnKind::Checkbox {
                                    code_box(ui, &format!("not prop(\"{name}\")"), p.text);
                                }
                                if let Some(v) = prop_value(id) {
                                    ui.label(
                                        RichText::new(crate::i18n::tr_args(
                                            "formula_ui.value_in_the_preview_row",
                                            &[(
                                                "n0",
                                                if v.is_empty() {
                                                    tr("formula_ui.empty").to_string()
                                                } else {
                                                    v
                                                },
                                            )],
                                        ))
                                        .size(12.0)
                                        .color(p.muted),
                                    );
                                }
                            }
                        }
                        None => {
                            ui.label(
                                RichText::new(tr("formula_ui.help"))
                                    .size(15.0)
                                    .family(theme::bold()),
                            );
                            ui.label(
                                RichText::new(tr("formula_ui.hover_over_a_property_or"))
                                    .size(12.5)
                                    .color(p.muted),
                            );
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(tr("formula_ui.alerts"))
                                    .size(13.0)
                                    .family(theme::semibold()),
                            );
                            ui.label(
                                RichText::new(tr("formula_ui.use_notify_condition_message_so"))
                                    .size(12.5)
                                    .color(p.muted),
                            );
                            code_box(ui, "notify(prop(\"Fecha\") < today(), \"Vencida\")", p.text);
                        }
                    }
                });
            });
        });

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        close = true;
    }
    if let Some(op) = op {
        let vi = db.active_view.min(db.views.len().saturating_sub(1));
        if !db.views.is_empty() {
            crate::database::apply_col_ops(db, vi, vec![op]);
        }
        if !close {
            st.fx = Some(fx);
        }
        return true;
    }
    if db.columns[ci].name != name {
        db.columns[ci].name = name;
        changed = true;
    }
    if db.columns[ci].formula != fx.draft {
        db.columns[ci].formula = fx.draft.clone();
        changed = true;
    }
    if !close {
        st.fx = Some(fx);
    }
    changed
}

fn code_box(ui: &mut Ui, code: &str, _c: Color32) {
    let p = pal();
    egui::Frame::new()
        .fill(p.code_bg)
        .corner_radius(6)
        .inner_margin(egui::Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let mut job = highlight(code, 12.5);
            job.wrap.max_width = ui.available_width();
            ui.label(job);
        });
}
