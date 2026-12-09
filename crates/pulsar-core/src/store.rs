//! Workspace: carga, guardado incremental (solo lo modificado) y operaciones sobre el árbol.

use crate::db::{Column, ColumnKind, Database, Row, View, ViewKind};
use crate::i18n::tr;
use crate::model::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

#[derive(Serialize, Deserialize, Default)]
struct Meta {
    #[serde(default)]
    root_order: Vec<Id>,
    #[serde(default)]
    db_order: Vec<Id>,
    #[serde(default)]
    settings: Settings,
}

/// Notificación lanzada por una IA (por MCP). Se guarda aparte, en `notices.json`.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct AiNotice {
    pub id: String,
    pub message: String,
    #[serde(default)]
    pub detail: Option<String>,
    /// Fecha asociada (`AAAA-MM-DD`).
    #[serde(default)]
    pub date: Option<String>,
    /// Color de la etiqueta: nombre de la paleta o `#rrggbb`.
    #[serde(default)]
    pub color: Option<String>,
    /// Página que se abre al pulsar el aviso.
    #[serde(default)]
    pub page: Option<Id>,
    /// Fila (de `database`) que se abre al pulsar el aviso.
    #[serde(default)]
    pub database: Option<Id>,
    #[serde(default)]
    pub row: Option<Id>,
    #[serde(default)]
    pub created: i64,
}

pub struct Workspace {
    pub root: PathBuf,
    pub ai_notices: Vec<AiNotice>,
    pub notes: BTreeMap<Id, Note>,
    pub root_order: Vec<Id>,
    pub databases: BTreeMap<Id, Database>,
    pub db_order: Vec<Id>,
    pub settings: Settings,
    dirty_notes: HashSet<Id>,
    dirty_dbs: HashSet<Id>,
    removed_notes: Vec<Id>,
    removed_dbs: Vec<Id>,
    dirty_meta: bool,
    last_change: Option<Instant>,
    /// Última modificación conocida de cada archivo (para detectar cambios hechos desde fuera).
    stamps: std::collections::HashMap<PathBuf, std::time::SystemTime>,
}

fn mtime(p: &Path) -> Option<std::time::SystemTime> {
    fs::metadata(p).and_then(|m| m.modified()).ok()
}

fn atomic_write(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, data)?;
    fs::rename(&tmp, path)
}

fn load_dir<T: for<'de> Deserialize<'de>>(dir: &Path) -> Vec<T> {
    let Ok(entries) = fs::read_dir(dir) else {
        return vec![];
    };
    entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("json"))
        .filter_map(|p| fs::read(&p).ok())
        .filter_map(|bytes| serde_json::from_slice(&bytes).ok())
        .collect()
}

fn load_notices(root: &Path) -> Vec<AiNotice> {
    fs::read(root.join("notices.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

impl Workspace {
    pub fn default_dir() -> PathBuf {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Pulsar")
    }

    pub fn open(root: PathBuf) -> Self {
        for sub in ["notes", "databases", "assets"] {
            let _ = fs::create_dir_all(root.join(sub));
        }
        let meta: Meta = fs::read(root.join("workspace.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let notes: BTreeMap<Id, Note> = load_dir::<Note>(&root.join("notes"))
            .into_iter()
            .map(|n| (n.id, n))
            .collect();
        let databases: BTreeMap<Id, Database> = load_dir::<Database>(&root.join("databases"))
            .into_iter()
            .map(|d| (d.id, d))
            .collect();

        let ai_notices = load_notices(&root);
        let mut ws = Self {
            root,
            ai_notices,
            notes,
            root_order: meta.root_order,
            databases,
            db_order: meta.db_order,
            settings: meta.settings,
            dirty_notes: HashSet::new(),
            dirty_dbs: HashSet::new(),
            removed_notes: vec![],
            removed_dbs: vec![],
            dirty_meta: false,
            last_change: None,
            stamps: Default::default(),
        };
        ws.scan_stamps();
        ws.repair();
        if ws.notes.is_empty() && ws.databases.is_empty() {
            ws.seed();
        }
        ws
    }

    /// Mantiene coherentes los órdenes y las relaciones padre/hijo tras cargar.
    fn repair(&mut self) {
        let ids: HashSet<Id> = self.notes.keys().copied().collect();
        for n in self.notes.values_mut() {
            n.children.retain(|c| ids.contains(c));
            if n.parent.is_some_and(|p| !ids.contains(&p)) {
                n.parent = None;
            }
        }
        self.root_order
            .retain(|id| self.notes.get(id).is_some_and(|n| n.parent.is_none()));
        let roots: Vec<Id> = self
            .notes
            .values()
            .filter(|n| n.parent.is_none())
            .map(|n| n.id)
            .collect();
        for id in roots {
            if !self.root_order.contains(&id) {
                self.root_order.push(id);
            }
        }
        let orphan_children: Vec<(Id, Id)> = self
            .notes
            .values()
            .filter_map(|n| n.parent.map(|p| (p, n.id)))
            .filter(|(p, c)| !self.notes[p].children.contains(c))
            .collect();
        for (p, c) in orphan_children {
            self.notes.get_mut(&p).unwrap().children.push(c);
        }
        self.db_order.retain(|id| self.databases.contains_key(id));
        let dbs: Vec<Id> = self.databases.keys().copied().collect();
        for id in dbs {
            if !self.db_order.contains(&id) {
                self.db_order.push(id);
            }
        }
    }

    fn seed(&mut self) {
        let mut db = Database::new(tr("store.tasks"));
        let status = db.columns[1].id;
        let date = db.columns[3].id;
        let hours = Column::new(tr("store.hours"), ColumnKind::Number);
        let who = Column::new(tr("store.assignee"), ColumnKind::Person);
        let place = Column::new(tr("store.place"), ColumnKind::Place);
        let (hours_id, who_id, place_id) = (hours.id, who.id, place.id);
        let me = who
            .options
            .first()
            .map(|o| o.name.clone())
            .unwrap_or_default();
        db.columns.extend([hours, who, place]);
        let today = chrono::Local::now().date_naive();
        for (name, st, days, h, at) in [
            (
                tr("store.design_the_cover"),
                tr("store.done"),
                -2,
                "3",
                tr("store.madrid"),
            ),
            (
                tr("store.write_the_documentation"),
                tr("store.in_progress"),
                1,
                "5",
                "",
            ),
            (
                tr("store.planning_meeting"),
                tr("store.not_started"),
                3,
                "1.5",
                tr("store.barcelona"),
            ),
            (
                tr("store.publish_version_1_0"),
                tr("store.not_started"),
                9,
                "2",
                "",
            ),
        ] {
            let mut r = Row::new();
            *r.text_mut(db.title_col()) = name.into();
            *r.text_mut(status) = st.into();
            *r.text_mut(date) = (today + chrono::Duration::days(days))
                .format("%Y-%m-%d")
                .to_string();
            *r.text_mut(hours_id) = h.into();
            r.tags_mut(who_id).push(me.clone());
            *r.text_mut(place_id) = at.into();
            db.rows.push(r);
        }
        let mut cal = View::new(ViewKind::Calendar);
        cal.date_col = Some(date);
        db.views.push(cal);
        db.ensure_seqs();
        let db_id = db.id;
        self.db_order.push(db_id);
        self.mark_db(db_id);
        self.databases.insert(db_id, db);

        let id = self.create_note(None);
        let n = self.notes.get_mut(&id).unwrap();
        n.title = tr("store.welcome_to_pulsar").into();
        n.icon = "👋".into();
        n.cover = Some(Cover::Gradient(4));
        let mut blocks = vec![
            Block::text(
                BlockKind::Paragraph,
                tr("store.pulsar_is_a_native_workspace"),
            ),
            Block::text(BlockKind::H2, tr("store.how_to_use_it")),
            Block::text(BlockKind::Bullet, tr("store.type_at_the_start_of")),
            Block::text(BlockKind::Bullet, tr("store.markdown_shortcuts_1")),
            Block::text(BlockKind::Bullet, tr("store.ctrl_b_bold_ctrl_i")),
            Block::text(BlockKind::Bullet, tr("store.tab_shift_tab_to_nest")),
            Block::text(BlockKind::Bullet, tr("store.drag_the_handle_to_the")),
            Block::text(BlockKind::Bullet, tr("store.ctrl_k_opens_quick_search")),
            Block::text(BlockKind::Todo, tr("store.try_a_task")),
            Block::text(BlockKind::Toggle, tr("store.a_toggle")),
        ];
        let mut child = Block::text(
            BlockKind::Paragraph,
            tr("store.hidden_content_inside_the_toggle"),
        );
        child.depth = 1;
        blocks.push(child);
        let mut callout = Block::text(
            BlockKind::Callout,
            tr("store.changes_are_saved_automatically_in"),
        );
        callout.src = "💡".into();
        blocks.push(callout);
        // Ejemplo de columnas.
        let g = new_id();
        for (col, kind, text) in [
            (0, BlockKind::H3, tr("store.left_column")),
            (0, BlockKind::Paragraph, tr("store.blocks_can_sit_side_by")),
            (1, BlockKind::H3, tr("store.right_column")),
            (1, BlockKind::Paragraph, tr("store.use_columns_or_drag_a")),
        ] {
            let mut b = Block::text(kind, text);
            b.group = g;
            b.col = col;
            b.colw = if col == 0 { 1.5 } else { 1.0 };
            blocks.push(b);
        }
        blocks.push(Block::text(BlockKind::H2, tr("store.built_in_database")));
        let mut dbb = Block::new(BlockKind::Database);
        dbb.target = Some(db_id);
        blocks.push(dbb);
        blocks.push(Block::new(BlockKind::Paragraph));
        n.blocks = blocks;
        self.touch_note(id);
    }

    // ---------- seguimiento de cambios ----------

    pub fn touch_note(&mut self, id: Id) {
        if let Some(n) = self.notes.get_mut(&id) {
            n.updated = now_ms();
            self.dirty_notes.insert(id);
            self.last_change = Some(Instant::now());
        }
    }

    pub fn mark_db(&mut self, id: Id) {
        if let Some(d) = self.databases.get_mut(&id) {
            d.updated = now_ms();
        }
        self.dirty_dbs.insert(id);
        self.last_change = Some(Instant::now());
        self.sync_relations(id);
    }

    /// Mantiene las relaciones bidireccionales de la base `id`: crea la propiedad pareja en la
    /// otra base al activarlas, la separa al desactivarlas y copia los vínculos de un lado al otro.
    pub fn sync_relations(&mut self, id: Id) {
        let Some(db) = self.databases.get(&id) else {
            return;
        };
        type RelCol = (Id, Option<Id>, bool, Option<Id>);
        let cols: Vec<RelCol> = db
            .columns
            .iter()
            .filter(|c| c.kind == ColumnKind::Relation)
            .map(|c| (c.id, c.relation, c.rel_two_way, c.rel_back))
            .collect();
        for (cid, target, on, back) in cols {
            // ¿Sigue existiendo la pareja y apunta a esta base?
            let partner = back.and_then(|b| {
                let t = target?;
                let tdb = self.databases.get(&t)?;
                let bc = tdb.column(b)?;
                (bc.relation == Some(id) && bc.rel_back == Some(cid)).then_some((t, b))
            });
            if back.is_some() && (!on || partner.is_none()) {
                // Desactivada, o la pareja desapareció / cambió de destino: se separan.
                if let Some(b) = back {
                    let dbs: Vec<Id> = self.databases.keys().copied().collect();
                    for d in dbs {
                        if let Some(c) = self
                            .databases
                            .get_mut(&d)
                            .and_then(|x| x.columns.iter_mut().find(|c| c.id == b))
                            && c.rel_back == Some(cid)
                        {
                            c.rel_back = None;
                            c.rel_two_way = false;
                            self.dirty_dbs.insert(d);
                        }
                    }
                }
                if let Some(c) = self
                    .databases
                    .get_mut(&id)
                    .and_then(|d| d.columns.iter_mut().find(|c| c.id == cid))
                {
                    c.rel_back = None;
                    c.rel_two_way = false;
                }
                continue;
            }
            if !on {
                continue;
            }
            let Some(t) = target.filter(|t| self.databases.contains_key(t) && *t != id) else {
                continue;
            };
            let b = match partner {
                Some((_, b)) => b,
                None => {
                    // Crea la propiedad pareja en la otra base.
                    let name = self.databases[&id].display_name().to_string();
                    let tdb = self.databases.get_mut(&t).unwrap();
                    let mut n = 1;
                    let mut nm = name.clone();
                    while tdb.columns.iter().any(|c| c.name == nm) {
                        n += 1;
                        nm = format!("{name} {n}");
                    }
                    let mut bc = Column::new(&nm, ColumnKind::Relation);
                    bc.relation = Some(id);
                    bc.rel_two_way = true;
                    bc.rel_back = Some(cid);
                    let b = bc.id;
                    tdb.columns.push(bc);
                    self.dirty_dbs.insert(t);
                    if let Some(c) = self
                        .databases
                        .get_mut(&id)
                        .and_then(|d| d.columns.iter_mut().find(|c| c.id == cid))
                    {
                        c.rel_back = Some(b);
                    }
                    b
                }
            };
            // Copia los vínculos: para cada fila de la otra base, las filas de esta que la citan.
            let links: Vec<(Id, Id)> = self.databases[&id]
                .rows
                .iter()
                .flat_map(|r| r.related(cid).into_iter().map(move |x| (r.id, x)))
                .collect();
            let tdb = self.databases.get_mut(&t).unwrap();
            let mut changed = false;
            for row in &mut tdb.rows {
                let want: Vec<Id> = links
                    .iter()
                    .filter(|l| l.1 == row.id)
                    .map(|l| l.0)
                    .collect();
                let have = row.related(b);
                let mut next: Vec<Id> = have.iter().copied().filter(|h| want.contains(h)).collect();
                next.extend(want.iter().copied().filter(|w| !have.contains(w)));
                if next != have {
                    *row.tags_mut(b) = next.iter().map(|x| x.to_string()).collect();
                    row.touch();
                    changed = true;
                }
            }
            if changed {
                self.dirty_dbs.insert(t);
            }
        }
    }

    pub fn mark_meta(&mut self) {
        self.dirty_meta = true;
        self.last_change = Some(Instant::now());
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty_meta
            || !self.dirty_notes.is_empty()
            || !self.dirty_dbs.is_empty()
            || !self.removed_notes.is_empty()
            || !self.removed_dbs.is_empty()
    }

    /// Escribe a disco lo pendiente si pasó `debounce` desde el último cambio (o siempre si `force`).
    pub fn flush(&mut self, force: bool, debounce: std::time::Duration) -> std::io::Result<()> {
        if !self.is_dirty() {
            return Ok(());
        }
        if !force && self.last_change.is_some_and(|t| t.elapsed() < debounce) {
            return Ok(());
        }
        for id in std::mem::take(&mut self.dirty_notes) {
            if let Some(n) = self.notes.get(&id) {
                let path = self.root.join("notes").join(format!("{id}.json"));
                atomic_write(&path, &serde_json::to_vec(n)?)?;
                self.stamp(path);
            }
        }
        for id in std::mem::take(&mut self.dirty_dbs) {
            if let Some(d) = self.databases.get(&id) {
                let path = self.root.join("databases").join(format!("{id}.json"));
                atomic_write(&path, &serde_json::to_vec(d)?)?;
                self.stamp(path);
            }
        }
        for id in std::mem::take(&mut self.removed_notes) {
            let path = self.root.join("notes").join(format!("{id}.json"));
            let _ = fs::remove_file(&path);
            self.stamps.remove(&path);
        }
        for id in std::mem::take(&mut self.removed_dbs) {
            let path = self.root.join("databases").join(format!("{id}.json"));
            let _ = fs::remove_file(&path);
            self.stamps.remove(&path);
        }
        if self.dirty_meta {
            let meta = Meta {
                root_order: self.root_order.clone(),
                db_order: self.db_order.clone(),
                settings: self.settings.clone(),
            };
            let path = self.root.join("workspace.json");
            atomic_write(&path, &serde_json::to_vec_pretty(&meta)?)?;
            self.stamp(path);
            self.dirty_meta = false;
        }
        Ok(())
    }

    fn stamp(&mut self, path: PathBuf) {
        if let Some(m) = mtime(&path) {
            self.stamps.insert(path, m);
        }
    }

    fn scan_stamps(&mut self) {
        let mut paths = vec![
            self.root.join("workspace.json"),
            self.root.join("notices.json"),
        ];
        for sub in ["notes", "databases"] {
            paths.extend(
                fs::read_dir(self.root.join(sub))
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("json")),
            );
        }
        for p in paths {
            self.stamp(p);
        }
    }

    /// Recoge los cambios que otro proceso (p. ej. el servidor MCP) escribió en disco.
    /// Lo que la app tiene sin guardar manda sobre lo de fuera. Devuelve true si algo cambió.
    pub fn reload_external(&mut self) -> bool {
        let mut changed = false;
        for (sub, is_note) in [("notes", true), ("databases", false)] {
            let dir = self.root.join(sub);
            let mut seen = HashSet::new();
            for e in fs::read_dir(&dir).into_iter().flatten().flatten() {
                let p = e.path();
                if p.extension().and_then(|x| x.to_str()) != Some("json") {
                    continue;
                }
                let Some(m) = mtime(&p) else { continue };
                seen.insert(p.clone());
                if self.stamps.get(&p) == Some(&m) {
                    continue;
                }
                let Some(id) = p
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .and_then(|s| s.parse::<Id>().ok())
                else {
                    continue;
                };
                let dirty = if is_note {
                    self.dirty_notes.contains(&id)
                } else {
                    self.dirty_dbs.contains(&id)
                };
                if dirty {
                    continue;
                }
                let Ok(bytes) = fs::read(&p) else { continue };
                let ok = if is_note {
                    serde_json::from_slice::<Note>(&bytes)
                        .map(|n| self.notes.insert(id, n))
                        .is_ok()
                } else {
                    serde_json::from_slice::<Database>(&bytes)
                        .map(|d| self.databases.insert(id, d))
                        .is_ok()
                };
                if ok {
                    self.stamps.insert(p, m);
                    changed = true;
                }
            }
            let gone: Vec<PathBuf> = self
                .stamps
                .keys()
                .filter(|p| p.parent() == Some(dir.as_path()) && !seen.contains(*p))
                .cloned()
                .collect();
            for p in gone {
                self.stamps.remove(&p);
                let Some(id) = p
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .and_then(|s| s.parse::<Id>().ok())
                else {
                    continue;
                };
                if is_note && !self.dirty_notes.contains(&id) {
                    changed |= self.notes.remove(&id).is_some();
                } else if !is_note && !self.dirty_dbs.contains(&id) {
                    changed |= self.databases.remove(&id).is_some();
                }
            }
        }
        let notices_path = self.root.join("notices.json");
        if self.stamps.get(&notices_path) != mtime(&notices_path).as_ref() {
            self.ai_notices = load_notices(&self.root);
            self.stamp(notices_path);
            changed = true;
        }
        let meta_path = self.root.join("workspace.json");
        if let Some(m) = mtime(&meta_path)
            && self.stamps.get(&meta_path) != Some(&m)
            && !self.dirty_meta
        {
            if let Some(meta) = fs::read(&meta_path)
                .ok()
                .and_then(|b| serde_json::from_slice::<Meta>(&b).ok())
            {
                self.root_order = meta.root_order;
                self.db_order = meta.db_order;
                // Los ajustes del MCP los cambia la app, pero se releen por si se editó a mano.
                self.settings.mcp = meta.settings.mcp;
                changed = true;
            }
            self.stamps.insert(meta_path, m);
        }
        if changed {
            self.repair();
        }
        changed
    }

    // ---------- notificaciones de la IA ----------

    fn write_notices(&mut self) -> std::io::Result<()> {
        let path = self.root.join("notices.json");
        atomic_write(&path, &serde_json::to_vec(&self.ai_notices)?)?;
        self.stamp(path);
        Ok(())
    }

    /// Añade una notificación (conserva las 100 últimas). Se escribe al momento.
    pub fn push_notice(&mut self, n: AiNotice) -> std::io::Result<()> {
        self.ai_notices = load_notices(&self.root);
        self.ai_notices.push(n);
        let extra = self.ai_notices.len().saturating_sub(100);
        self.ai_notices.drain(..extra);
        self.write_notices()
    }

    /// Quita notificaciones por id (se vuelve a leer el archivo por si otro proceso añadió).
    pub fn dismiss_notices(&mut self, ids: &[String]) -> std::io::Result<()> {
        self.ai_notices = load_notices(&self.root);
        self.ai_notices.retain(|n| !ids.contains(&n.id));
        self.write_notices()
    }

    // ---------- historial de versiones ----------

    fn history_dir(&self, kind: &str, id: Id) -> PathBuf {
        self.root.join("history").join(kind).join(id.to_string())
    }

    /// Guarda una copia del archivo actual de una página (`notes`) o base (`databases`)
    /// antes de que `author` ("ia", "usuario"…) lo modifique. Conserva las 30 últimas.
    pub fn snapshot(&self, kind: &str, id: Id, author: &str) {
        let src = self.root.join(kind).join(format!("{id}.json"));
        if !src.exists() {
            return;
        }
        let dir = self.history_dir(kind, id);
        if fs::create_dir_all(&dir).is_err() {
            return;
        }
        let name = format!(
            "{}-{}.json",
            now_ms(),
            author.replace(['-', '/', '\\'], "_")
        );
        let _ = fs::copy(&src, dir.join(name));
        let mut files: Vec<PathBuf> = fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .collect();
        files.sort();
        while files.len() > 30 {
            let _ = fs::remove_file(files.remove(0));
        }
    }

    /// Versiones guardadas, de la más reciente a la más antigua: (nombre, fecha ms, autor).
    pub fn versions(&self, kind: &str, id: Id) -> Vec<(String, i64, String)> {
        let mut out: Vec<(String, i64, String)> = fs::read_dir(self.history_dir(kind, id))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let stem = e.path().file_stem()?.to_str()?.to_string();
                let (ts, who) = stem.split_once('-')?;
                Some((stem.clone(), ts.parse().ok()?, who.to_string()))
            })
            .collect();
        out.sort_by(|a, b| b.1.cmp(&a.1));
        out
    }

    /// Vuelve a una versión guardada (antes guarda el estado actual como «restaurar»).
    pub fn restore_version(&mut self, kind: &str, id: Id, version: &str) -> Result<(), String> {
        if version.contains(['/', '\\', '.']) {
            return Err("versión no válida".into());
        }
        let file = self.history_dir(kind, id).join(format!("{version}.json"));
        let bytes = fs::read(&file).map_err(|_| "no existe esa versión".to_string())?;
        self.snapshot(kind, id, "restaurar");
        match kind {
            "notes" => {
                let n: Note = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
                self.notes.insert(id, n);
                self.touch_note(id);
            }
            "databases" => {
                let d: Database = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
                self.databases.insert(id, d);
                self.mark_db(id);
            }
            _ => return Err("tipo desconocido".into()),
        }
        Ok(())
    }

    // ---------- páginas ----------

    /// Página HTML nueva (el título sale del `<title>` del documento).
    pub fn create_html_note(&mut self, parent: Option<Id>) -> Id {
        let id = self.create_note(parent);
        if let Some(n) = self.notes.get_mut(&id) {
            n.html = Some(crate::html::blank_template());
            n.title = "Página HTML".into();
            n.icon = String::new();
        }
        self.touch_note(id);
        id
    }

    pub fn create_note(&mut self, parent: Option<Id>) -> Id {
        let mut note = Note::new(parent);
        note.font = self.settings.default_font;
        note.small_text = self.settings.default_small;
        note.full_width = self.settings.default_full_width;
        let id = note.id;
        self.notes.insert(id, note);
        match parent {
            Some(p) => {
                if let Some(pn) = self.notes.get_mut(&p) {
                    pn.children.push(id);
                    pn.expanded = true;
                }
                self.touch_note(p);
            }
            None => {
                self.root_order.push(id);
                self.mark_meta();
            }
        }
        self.touch_note(id);
        id
    }

    pub fn siblings(&self, parent: Option<Id>) -> &Vec<Id> {
        match parent.and_then(|p| self.notes.get(&p)) {
            Some(p) => &p.children,
            None => &self.root_order,
        }
    }

    fn siblings_mut(&mut self, parent: Option<Id>) -> &mut Vec<Id> {
        match parent {
            Some(p) if self.notes.contains_key(&p) => &mut self.notes.get_mut(&p).unwrap().children,
            _ => &mut self.root_order,
        }
    }

    fn detach(&mut self, id: Id) {
        let parent = self.notes.get(&id).and_then(|n| n.parent);
        self.siblings_mut(parent).retain(|c| *c != id);
        match parent {
            Some(p) => self.touch_note(p),
            None => self.mark_meta(),
        }
    }

    pub fn is_descendant(&self, id: Id, ancestor: Id) -> bool {
        let mut cur = self.notes.get(&id).and_then(|n| n.parent);
        let mut guard = 0;
        while let Some(p) = cur {
            if p == ancestor {
                return true;
            }
            guard += 1;
            if guard > 10_000 {
                break;
            }
            cur = self.notes.get(&p).and_then(|n| n.parent);
        }
        false
    }

    /// Mueve una página bajo `new_parent` (None = raíz). Rechaza ciclos.
    pub fn move_note(&mut self, id: Id, new_parent: Option<Id>) -> bool {
        if let Some(p) = new_parent
            && (p == id || self.is_descendant(p, id) || !self.notes.contains_key(&p))
        {
            return false;
        }
        self.detach(id);
        if let Some(n) = self.notes.get_mut(&id) {
            n.parent = new_parent;
        }
        self.siblings_mut(new_parent).push(id);
        match new_parent {
            Some(p) => {
                self.notes.get_mut(&p).unwrap().expanded = true;
                self.touch_note(p);
            }
            None => self.mark_meta(),
        }
        self.touch_note(id);
        true
    }

    pub fn duplicate_note(&mut self, id: Id) -> Option<Id> {
        let src = self.notes.get(&id)?.clone();
        let mut copy = src.clone();
        copy.id = new_id();
        copy.title =
            crate::i18n::tr_args("store.copy", &[("n0", (src.display_title()).to_string())]);
        copy.children.clear();
        copy.favorite = false;
        copy.created = now_ms();
        for b in &mut copy.blocks {
            b.id = new_id();
        }
        let new = copy.id;
        self.notes.insert(new, copy);
        let sibs = self.siblings_mut(src.parent);
        let pos = sibs
            .iter()
            .position(|c| *c == id)
            .map(|p| p + 1)
            .unwrap_or(sibs.len());
        sibs.insert(pos, new);
        match src.parent {
            Some(p) => self.touch_note(p),
            None => self.mark_meta(),
        }
        self.touch_note(new);
        Some(new)
    }

    fn subtree(&self, id: Id) -> Vec<Id> {
        let mut out = vec![id];
        let mut i = 0;
        while i < out.len() {
            if let Some(n) = self.notes.get(&out[i]) {
                out.extend(n.children.iter().copied());
            }
            i += 1;
        }
        out
    }

    /// La página y todas sus subpáginas.
    pub fn subtree_ids(&self, id: Id) -> Vec<Id> {
        self.subtree(id)
    }

    /// Añade páginas y bases de datos importadas (ya con ids nuevos). Las páginas cuyo padre
    /// no viene en el lote quedan al final de la raíz.
    pub fn insert_imported(&mut self, notes: Vec<Note>, dbs: Vec<Database>) {
        let present: HashSet<Id> = notes.iter().map(|n| n.id).collect();
        for mut n in notes {
            n.children.retain(|c| present.contains(c));
            let top = n.parent.is_none_or(|p| !present.contains(&p));
            if top {
                n.parent = None;
                self.root_order.push(n.id);
            }
            let id = n.id;
            self.notes.insert(id, n);
            self.touch_note(id);
        }
        for d in dbs {
            let id = d.id;
            self.db_order.push(id);
            self.databases.insert(id, d);
            self.mark_db(id);
        }
        self.mark_meta();
    }

    pub fn trash_note(&mut self, id: Id) {
        for sid in self.subtree(id) {
            if let Some(n) = self.notes.get_mut(&sid) {
                n.trashed = true;
            }
            self.touch_note(sid);
        }
    }

    pub fn restore_note(&mut self, id: Id) {
        let parent_trashed = self
            .notes
            .get(&id)
            .and_then(|n| n.parent)
            .and_then(|p| self.notes.get(&p))
            .is_some_and(|p| p.trashed);
        if parent_trashed {
            self.move_note(id, None);
        }
        for sid in self.subtree(id) {
            if let Some(n) = self.notes.get_mut(&sid) {
                n.trashed = false;
            }
            self.touch_note(sid);
        }
    }

    pub fn delete_note_forever(&mut self, id: Id) {
        self.detach(id);
        for sid in self.subtree(id) {
            self.notes.remove(&sid);
            self.dirty_notes.remove(&sid);
            self.removed_notes.push(sid);
        }
        self.last_change = Some(Instant::now());
    }

    /// Páginas en la papelera cuyo padre no está también en la papelera.
    pub fn trash_roots(&self) -> Vec<Id> {
        self.notes
            .values()
            .filter(|n| {
                n.trashed
                    && !n
                        .parent
                        .and_then(|p| self.notes.get(&p))
                        .is_some_and(|p| p.trashed)
            })
            .map(|n| n.id)
            .collect()
    }

    pub fn breadcrumb(&self, id: Id) -> Vec<Id> {
        let mut out = vec![];
        let mut cur = Some(id);
        while let Some(c) = cur {
            if out.contains(&c) || out.len() > 64 {
                break;
            }
            out.push(c);
            cur = self.notes.get(&c).and_then(|n| n.parent);
        }
        out.reverse();
        out
    }

    pub fn search(&self, query: &str) -> Vec<Id> {
        let q = query.trim().to_lowercase();
        let mut hits: Vec<(u8, i64, Id)> = self
            .notes
            .values()
            .filter(|n| !n.trashed)
            .filter_map(|n| {
                if q.is_empty() {
                    return Some((1, n.updated, n.id));
                }
                if n.title.to_lowercase().contains(&q) {
                    Some((0, n.updated, n.id))
                } else if n.blocks.iter().any(|b| b.text.to_lowercase().contains(&q)) {
                    Some((1, n.updated, n.id))
                } else {
                    None
                }
            })
            .collect();
        hits.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
        hits.into_iter().map(|h| h.2).collect()
    }

    // ---------- bases de datos ----------

    pub fn create_database(&mut self, name: &str) -> Id {
        let db = Database::new(name);
        let id = db.id;
        self.databases.insert(id, db);
        self.db_order.push(id);
        self.mark_db(id);
        self.mark_meta();
        id
    }

    pub fn delete_database(&mut self, id: Id) {
        self.databases.remove(&id);
        self.dirty_dbs.remove(&id);
        self.db_order.retain(|d| *d != id);
        self.removed_dbs.push(id);
        self.mark_meta();
    }

    /// Copia una imagen a assets/ y devuelve el nombre de archivo.
    pub fn import_asset(&self, src: &Path) -> std::io::Result<String> {
        let ext = src
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("png")
            .to_lowercase();
        let name = format!("{}.{ext}", new_id());
        let dir = self.root.join("assets");
        fs::create_dir_all(&dir)?;
        fs::copy(src, dir.join(&name))?;
        Ok(name)
    }

    /// Copia un archivo adjunto a assets/files/<id>/<nombre original> y devuelve la ruta relativa.
    pub fn import_file(&self, src: &Path) -> std::io::Result<String> {
        let name = src
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("archivo")
            .to_string();
        let rel = format!("files/{}/{name}", new_id());
        let dest = self.root.join("assets").join(&rel);
        fs::create_dir_all(dest.parent().unwrap_or(&self.root))?;
        fs::copy(src, dest)?;
        Ok(rel)
    }

    /// Guarda bytes (p. ej. una imagen descargada) en assets/ y devuelve el nombre.
    pub fn import_asset_bytes(&self, bytes: &[u8], ext: &str) -> std::io::Result<String> {
        let name = format!("{}.{ext}", new_id());
        let dir = self.root.join("assets");
        fs::create_dir_all(&dir)?;
        fs::write(dir.join(&name), bytes)?;
        Ok(name)
    }

    pub fn asset_path(&self, name: &str) -> PathBuf {
        self.root.join("assets").join(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp() -> PathBuf {
        let p = std::env::temp_dir().join(format!("pulsar-test-{}", new_id()));
        let _ = fs::remove_dir_all(&p);
        p
    }

    #[test]
    fn external_changes_are_picked_up_and_versioned() {
        let dir = tmp();
        let mut app = Workspace::open(dir.clone());
        let id = app.create_note(None);
        app.flush(true, std::time::Duration::ZERO).unwrap();
        // Otro proceso (el servidor MCP) abre el mismo espacio, guarda copia y escribe.
        let mut other = Workspace::open(dir.clone());
        other.snapshot("notes", id, "ia");
        other.notes.get_mut(&id).unwrap().title = "Hecho por la IA".into();
        std::thread::sleep(std::time::Duration::from_millis(30));
        other.touch_note(id);
        other.flush(true, std::time::Duration::ZERO).unwrap();
        assert!(app.reload_external());
        assert_eq!(app.notes[&id].title, "Hecho por la IA");
        assert!(!app.reload_external(), "sin cambios nuevos no recarga");
        // Lo que la app tiene sin guardar manda sobre lo de fuera.
        app.notes.get_mut(&id).unwrap().title = "Local".into();
        app.touch_note(id);
        other.notes.get_mut(&id).unwrap().title = "Otra vez".into();
        std::thread::sleep(std::time::Duration::from_millis(30));
        other.touch_note(id);
        other.flush(true, std::time::Duration::ZERO).unwrap();
        app.reload_external();
        assert_eq!(app.notes[&id].title, "Local");
        // La copia guardada se puede restaurar.
        let v = app.versions("notes", id);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].2, "ia");
        app.restore_version("notes", id, &v[0].0).unwrap();
        assert_ne!(app.notes[&id].title, "Local");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn two_way_relation_mirrors_links() {
        let dir = tmp();
        let mut ws = Workspace::open(dir.clone());
        let (a, b) = (ws.create_database("Tareas"), ws.create_database("Clases"));
        let rb = Row::new();
        let rb_id = rb.id;
        ws.databases.get_mut(&b).unwrap().rows.push(rb);
        let mut rel = Column::new("Clase", ColumnKind::Relation);
        rel.relation = Some(b);
        rel.rel_two_way = true;
        let cid = rel.id;
        let ra = Row::new();
        let ra_id = ra.id;
        {
            let da = ws.databases.get_mut(&a).unwrap();
            da.columns.push(rel);
            da.rows.push(ra);
            da.rows[0].tags_mut(cid).push(rb_id.to_string());
        }
        ws.mark_db(a);
        let back = ws.databases[&a]
            .column(cid)
            .unwrap()
            .rel_back
            .expect("pareja creada");
        assert_eq!(ws.databases[&b].rows[0].related(back), vec![ra_id]);
        // Desde el otro lado: quitar el vínculo en la pareja lo quita aquí.
        ws.databases.get_mut(&b).unwrap().rows[0]
            .tags_mut(back)
            .clear();
        ws.mark_db(b);
        assert!(ws.databases[&a].rows[0].related(cid).is_empty());
        // Desactivar separa las dos propiedades sin borrarlas.
        ws.databases
            .get_mut(&a)
            .unwrap()
            .columns
            .last_mut()
            .unwrap()
            .rel_two_way = false;
        ws.mark_db(a);
        assert!(ws.databases[&a].column(cid).unwrap().rel_back.is_none());
        assert!(!ws.databases[&b].column(back).unwrap().rel_two_way);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn tree_ops_and_persistence() {
        let dir = tmp();
        let mut ws = Workspace::open(dir.clone());
        let a = ws.create_note(None);
        let b = ws.create_note(Some(a));
        assert!(!ws.move_note(a, Some(b)), "no debe permitir ciclos");
        assert!(ws.move_note(b, None));
        assert!(ws.notes[&a].children.is_empty());
        ws.trash_note(a);
        assert!(ws.trash_roots().contains(&a));
        ws.flush(true, Default::default()).unwrap();
        let ws2 = Workspace::open(dir.clone());
        assert!(ws2.notes[&a].trashed);
        assert!(ws2.root_order.contains(&b));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn boards_and_equations_persist() {
        let dir = tmp();
        let mut ws = Workspace::open(dir.clone());
        let id = ws.create_note(None);
        let mut board = crate::board::Board::default();
        board.add_mind_map([0.0, 0.0], crate::board::MindMap::Balanced);
        let mut b = Block::new(BlockKind::Board);
        b.board = Some(Box::new(board.clone()));
        let eq = Block::text(BlockKind::Equation, r"rac{a}{b}");
        ws.notes.get_mut(&id).unwrap().blocks = vec![b, eq];
        ws.settings.exp_boards = true;
        ws.settings.graph.repel = 0.9;
        ws.mark_meta();
        ws.touch_note(id);
        ws.flush(true, Default::default()).unwrap();
        let ws2 = Workspace::open(dir.clone());
        let blocks = &ws2.notes[&id].blocks;
        assert_eq!(blocks[0].board.as_deref(), Some(&board));
        assert_eq!(blocks[1].kind, BlockKind::Equation);
        assert_eq!(blocks[1].text, r"rac{a}{b}");
        assert!(ws2.settings.exp_boards);
        assert_eq!(ws2.settings.graph.repel, 0.9);
        let _ = fs::remove_dir_all(dir);
    }
}
