//! Botones con acciones encadenadas, como los de Notion: una lista de pasos que se ejecutan en
//! orden (crear página, editar páginas, insertar bloques, abrir página, confirmar, abrir enlace).
//!
//! Los valores que se asignan a una propiedad pueden llevar variables: `@me` (quien pulsa),
//! `@today`, `@today+7`, `@today-1` y `@now`.

use crate::db::{Column, ColumnKind, Filter, View, ViewKind};
use crate::model::{Block, Id, new_id};
use crate::store::Workspace;
use chrono::{Duration, Local};
use serde::{Deserialize, Serialize};

/// Valor que se asigna a una propiedad.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Assign {
    pub col: Id,
    #[serde(default)]
    pub value: String,
}

/// Página a la que apunta un paso «Abrir página».
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PageRef {
    /// La última página creada por un paso anterior.
    Created,
    /// La página donde está el botón (la fila, si es una propiedad de base de datos).
    This,
    Note {
        id: Id,
    },
    Row {
        db: Id,
        row: Id,
    },
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Step {
    /// Crea una página (fila) en una base de datos con propiedades ya rellenadas.
    AddPage {
        #[serde(default)]
        db: Option<Id>,
        #[serde(default)]
        props: Vec<Assign>,
    },
    /// Edita propiedades de las páginas de una base que cumplan los filtros, o de esta
    /// página (`db: None`).
    EditPages {
        #[serde(default)]
        db: Option<Id>,
        #[serde(default)]
        filters: Vec<Filter>,
        #[serde(default)]
        match_any: bool,
        #[serde(default)]
        props: Vec<Assign>,
    },
    /// Inserta bloques justo debajo (o encima) del botón (solo en botones de una página).
    InsertBlocks {
        #[serde(default)]
        blocks: Vec<Block>,
        /// `true`: encima del botón; `false`: debajo.
        #[serde(default)]
        above: bool,
    },
    OpenPage {
        page: PageRef,
        /// `true`: página completa; `false`: vista previa central.
        #[serde(default)]
        full: bool,
    },
    /// Pide confirmación antes de seguir con los pasos siguientes.
    Confirm {
        #[serde(default)]
        text: String,
    },
    OpenUrl {
        #[serde(default)]
        url: String,
    },
}

impl Step {
    pub fn new_add_page() -> Self {
        Step::AddPage {
            db: None,
            props: vec![],
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct ButtonCfg {
    pub label: String,
    /// Emoji del botón (vacío = el icono por defecto).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub icon: String,
    #[serde(default)]
    pub steps: Vec<Step>,
}

/// Dónde se pulsó el botón.
#[derive(Clone, Debug, Default)]
pub struct RunCtx {
    /// Nombre de quien pulsa (para `@me`).
    pub me: String,
    /// Nota y posición del bloque botón.
    pub note: Option<(Id, usize)>,
    /// Base y fila cuando es una propiedad de base de datos.
    pub row: Option<(Id, Id)>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Open {
    Note(Id),
    Row(Id, Id),
}

#[derive(Debug, Default)]
pub struct RunOut {
    /// Bases modificadas.
    pub dbs: Vec<Id>,
    /// Alguna nota (la del botón) cambió.
    pub note_changed: bool,
    /// Página que hay que abrir y si es a pantalla completa.
    pub open: Option<(Open, bool)>,
    /// Hay que confirmar: texto y paso desde el que seguir si se acepta.
    pub confirm: Option<(String, usize)>,
    pub url: Option<String>,
}

/// Sustituye las variables de un valor.
pub fn resolve(value: &str, me: &str) -> String {
    let v = value.trim();
    let today = Local::now().date_naive();
    if v == "@me" {
        return me.to_string();
    }
    if v == "@now" {
        return Local::now().format("%Y-%m-%d %H:%M").to_string();
    }
    if let Some(rest) = v.strip_prefix("@today") {
        let days: i64 = rest.trim().trim_start_matches('+').parse().unwrap_or(0);
        return (today + Duration::days(days))
            .format("%Y-%m-%d")
            .to_string();
    }
    // Variables dentro de un texto: «Revisar @today», «Hecho por @me».
    let mut out = String::new();
    let mut rest = value;
    while let Some(i) = rest.find('@') {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        let tok = ["@today", "@now", "@me"]
            .into_iter()
            .find(|t| tail.starts_with(t));
        match tok {
            Some("@me") => out.push_str(me),
            Some("@now") => out.push_str(&Local::now().format("%Y-%m-%d %H:%M").to_string()),
            Some(_) => {
                let after = &tail[6..];
                let digits: String = after
                    .strip_prefix('+')
                    .map(|a| a.chars().take_while(char::is_ascii_digit).collect())
                    .unwrap_or_default();
                let used = if digits.is_empty() {
                    0
                } else {
                    1 + digits.len()
                };
                let days: i64 = digits.parse().unwrap_or(0);
                out.push_str(
                    &(today + Duration::days(days))
                        .format("%Y-%m-%d")
                        .to_string(),
                );
                rest = &after[used..];
                continue;
            }
            None => {
                out.push('@');
                rest = &tail[1..];
                continue;
            }
        }
        rest = &tail[tok.map_or(1, str::len)..];
    }
    out.push_str(rest);
    out
}

/// Escribe `value` en la celda según el tipo de la propiedad.
pub fn set_cell(row: &mut crate::db::Row, col: &Column, value: &str, me: &str) {
    let v = resolve(value, me);
    match col.kind {
        ColumnKind::Checkbox => {
            *row.bool_mut(col.id) = matches!(v.trim(), "true" | "1" | "sí" | "si")
        }
        ColumnKind::MultiSelect | ColumnKind::Person | ColumnKind::Relation | ColumnKind::Files => {
            let tags = row.tags_mut(col.id);
            tags.clear();
            tags.extend(
                v.split(',')
                    .map(|t| t.trim().to_string())
                    .filter(|t| !t.is_empty()),
            );
        }
        k if k.is_computed() => {}
        _ => *row.text_mut(col.id) = v,
    }
}

impl Workspace {
    /// Ejecuta los pasos del botón desde `from`. Se detiene en un paso de confirmación
    /// (devuelve `confirm`); al aceptar se vuelve a llamar con el índice siguiente.
    pub fn run_button(&mut self, cfg: &ButtonCfg, ctx: &RunCtx, from: usize) -> RunOut {
        let mut out = RunOut::default();
        let mut created: Option<(Id, Id)> = None;
        for (k, step) in cfg.steps.iter().enumerate().skip(from) {
            match step {
                Step::Confirm { text } => {
                    out.confirm = Some((text.clone(), k + 1));
                    return out;
                }
                Step::AddPage { db: Some(d), props } => {
                    let Some(db) = self.databases.get_mut(d) else {
                        continue;
                    };
                    let mut row = db.new_row();
                    for a in props {
                        if let Some(c) = db.column(a.col) {
                            set_cell(&mut row, c, &a.value, &ctx.me);
                        }
                    }
                    created = Some((*d, row.id));
                    db.rows.push(row);
                    db.ensure_seqs();
                    out.dbs.push(*d);
                }
                Step::EditPages {
                    db,
                    filters,
                    match_any,
                    props,
                } => {
                    let target = db.or(ctx.row.map(|r| r.0));
                    let Some(d) = target else { continue };
                    let Some(dbm) = self.databases.get_mut(&d) else {
                        continue;
                    };
                    let idx: Vec<usize> = if db.is_none() {
                        ctx.row
                            .and_then(|(_, r)| dbm.rows.iter().position(|x| x.id == r))
                            .into_iter()
                            .collect()
                    } else {
                        let mut v = View::new(ViewKind::Table);
                        v.filters = filters.clone();
                        v.match_any = *match_any;
                        dbm.visible_rows(&v)
                    };
                    let cols: Vec<Column> = props
                        .iter()
                        .filter_map(|a| dbm.column(a.col).cloned())
                        .collect();
                    for i in idx {
                        let row = &mut dbm.rows[i];
                        for (a, c) in props.iter().zip(cols.iter()) {
                            if a.col == c.id {
                                set_cell(row, c, &a.value, &ctx.me);
                            }
                        }
                        row.touch();
                    }
                    out.dbs.push(d);
                }
                Step::InsertBlocks { blocks, above } => {
                    if let Some((n, at)) = ctx.note
                        && let Some(note) = self.notes.get_mut(&n)
                    {
                        // Los bloques nuevos heredan la columna y el nivel del botón, para que
                        // se queden en su sitio (en una columna no sacan a los demás de ella).
                        let (group, col, colw, depth) = note
                            .blocks
                            .get(at)
                            .map(|b| (b.group, b.col, b.colw, b.depth))
                            .unwrap_or_default();
                        let mut at = if *above {
                            at
                        } else {
                            (at + 1).min(note.blocks.len())
                        };
                        while !*above && at < note.blocks.len() && note.blocks[at].depth > depth {
                            at += 1;
                        }
                        let fresh: Vec<Block> = blocks
                            .iter()
                            .cloned()
                            .map(|mut b| {
                                b.id = new_id();
                                b.group = group;
                                b.col = col;
                                b.colw = colw;
                                b.depth += depth;
                                b
                            })
                            .collect();
                        for (j, b) in fresh.into_iter().enumerate() {
                            note.blocks.insert(at + j, b);
                        }
                        out.note_changed = true;
                    }
                }
                Step::OpenPage { page, full } => {
                    let target = match page {
                        PageRef::Created => created.map(|(d, r)| Open::Row(d, r)),
                        PageRef::This => ctx
                            .row
                            .map(|(d, r)| Open::Row(d, r))
                            .or(ctx.note.map(|n| Open::Note(n.0))),
                        PageRef::Note { id } => Some(Open::Note(*id)),
                        PageRef::Row { db, row } => Some(Open::Row(*db, *row)),
                    };
                    if let Some(t) = target {
                        out.open = Some((t, *full));
                    }
                }
                Step::OpenUrl { url } => {
                    if !url.trim().is_empty() {
                        out.url = Some(url.clone());
                    }
                }
                Step::AddPage { db: None, .. } => {}
            }
        }
        for d in out.dbs.clone() {
            self.mark_db(d);
        }
        if out.note_changed
            && let Some((n, _)) = ctx.note
        {
            self.touch_note(n);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{Cell, Column, ColumnKind, FilterOp, Row};

    fn two_dbs() -> (Workspace, Id, Id, Id) {
        let dir = std::env::temp_dir().join(format!("pulsar-btn-{}", new_id()));
        let mut ws = Workspace::open(dir);
        let a = ws.create_database("Bugs");
        let status = ws.databases[&a].columns[1].id;
        let title = ws_title(&ws, a);
        (ws, a, status, title)
    }

    fn ws_title(ws: &Workspace, d: Id) -> Id {
        ws.databases[&d].title_col()
    }

    #[test]
    fn variables() {
        assert_eq!(resolve("@me", "Ana"), "Ana");
        let t = Local::now().date_naive();
        assert_eq!(resolve("@today", ""), t.format("%Y-%m-%d").to_string());
        assert_eq!(
            resolve("@today+7", ""),
            (t + Duration::days(7)).format("%Y-%m-%d").to_string()
        );
        assert_eq!(resolve("hola", ""), "hola");
        let d = t.format("%Y-%m-%d").to_string();
        assert_eq!(
            resolve("Revisar @today, por @me. a@b", "Ana"),
            format!("Revisar {d}, por Ana. a@b")
        );
        assert_eq!(
            resolve("Vence @today+3 fin", ""),
            format!("Vence {} fin", (t + Duration::days(3)).format("%Y-%m-%d"))
        );
    }

    #[test]
    fn add_page_then_open_created_and_edit_filtered() {
        let (mut ws, db, _status, title) = two_dbs();
        let mut done = Column::new("Hecho", ColumnKind::Checkbox);
        done.id = new_id();
        let done_id = done.id;
        ws.databases.get_mut(&db).unwrap().columns.push(done);
        let cfg = ButtonCfg {
            label: "Nuevo".into(),
            icon: String::new(),
            steps: vec![
                Step::AddPage {
                    db: Some(db),
                    props: vec![Assign {
                        col: title,
                        value: "Bug nuevo".into(),
                    }],
                },
                Step::OpenPage {
                    page: PageRef::Created,
                    full: false,
                },
            ],
        };
        let ctx = RunCtx {
            me: "Ana".into(),
            ..Default::default()
        };
        let out = ws.run_button(&cfg, &ctx, 0);
        let rows = &ws.databases[&db].rows;
        assert_eq!(rows.last().unwrap().text(title), "Bug nuevo");
        assert_eq!(
            out.open,
            Some((Open::Row(db, rows.last().unwrap().id), false))
        );

        // Editar solo las páginas que cumplen el filtro.
        ws.databases.get_mut(&db).unwrap().rows.push(Row::new());
        let edit = ButtonCfg {
            label: "x".into(),
            icon: String::new(),
            steps: vec![Step::EditPages {
                db: Some(db),
                filters: vec![Filter {
                    col: title,
                    op: FilterOp::Contains,
                    value: "Bug".into(),
                }],
                match_any: false,
                props: vec![Assign {
                    col: done_id,
                    value: "true".into(),
                }],
            }],
        };
        ws.run_button(&edit, &ctx, 0);
        let rows = &ws.databases[&db].rows;
        assert!(rows.iter().any(|r| r.text(title) == "Bug nuevo"
            && matches!(r.cells.get(&done_id), Some(Cell::Bool(true)))));
        assert!(
            rows.last()
                .map(|r| !matches!(r.cells.get(&done_id), Some(Cell::Bool(true))))
                .unwrap()
        );
    }

    #[test]
    fn insert_blocks_stay_in_the_button_column() {
        use crate::model::BlockKind as K;
        let (mut ws, ..) = two_dbs();
        let n = ws.create_note(None);
        let g = new_id();
        let mk = |k, col| {
            let mut b = Block::new(k);
            b.group = g;
            b.col = col;
            b
        };
        let (img, btn, right) = (mk(K::Image, 0), mk(K::Button, 0), mk(K::Paragraph, 1));
        let (bid, rid) = (btn.id, right.id);
        ws.notes.get_mut(&n).unwrap().blocks = vec![img, btn, right];
        let cfg = ButtonCfg {
            steps: vec![Step::InsertBlocks {
                blocks: vec![Block::text(K::Paragraph, "nuevo")],
                above: false,
            }],
            ..Default::default()
        };
        let ctx = RunCtx {
            note: Some((n, 1)),
            ..Default::default()
        };
        ws.run_button(&cfg, &ctx, 0);
        let bl = &ws.notes[&n].blocks;
        assert_eq!(bl.len(), 4);
        assert_eq!(bl[0].kind, K::Image);
        assert_eq!(bl[1].id, bid);
        assert_eq!(
            (bl[2].text.as_str(), bl[2].group, bl[2].col),
            ("nuevo", g, 0)
        );
        assert_eq!(bl[3].id, rid);
    }

    #[test]
    fn insert_blocks_above_the_button() {
        use crate::model::BlockKind as K;
        let (mut ws, ..) = two_dbs();
        let n = ws.create_note(None);
        let btn = Block::new(K::Button);
        let bid = btn.id;
        ws.notes.get_mut(&n).unwrap().blocks = vec![Block::new(K::Paragraph), btn];
        let cfg = ButtonCfg {
            steps: vec![Step::InsertBlocks {
                blocks: vec![Block::text(K::Paragraph, "arriba")],
                above: true,
            }],
            ..Default::default()
        };
        ws.run_button(
            &cfg,
            &RunCtx {
                note: Some((n, 1)),
                ..Default::default()
            },
            0,
        );
        let bl = &ws.notes[&n].blocks;
        assert_eq!((bl[1].text.as_str(), bl[2].id), ("arriba", bid));
    }

    #[test]
    fn confirm_stops_and_resumes() {
        let (mut ws, db, _s, title) = two_dbs();
        let cfg = ButtonCfg {
            label: "x".into(),
            icon: String::new(),
            steps: vec![
                Step::Confirm {
                    text: "¿Seguro?".into(),
                },
                Step::AddPage {
                    db: Some(db),
                    props: vec![Assign {
                        col: title,
                        value: "A".into(),
                    }],
                },
            ],
        };
        let before = ws.databases[&db].rows.len();
        let out = ws.run_button(&cfg, &RunCtx::default(), 0);
        assert_eq!(out.confirm, Some(("¿Seguro?".into(), 1)));
        assert_eq!(ws.databases[&db].rows.len(), before);
        ws.run_button(&cfg, &RunCtx::default(), 1);
        assert_eq!(ws.databases[&db].rows.len(), before + 1);
    }
}
