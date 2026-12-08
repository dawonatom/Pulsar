//! Herramientas MCP de Pulsar. Cada llamada abre el espacio de trabajo desde disco (así ve
//! lo último que guardó la app) y, si escribe, guarda al terminar tras una copia de seguridad.

use pulsar_core::{
    AiNotice, Block, BlockKind, Cell, Column, ColumnKind, Computed, Database, Id, McpCfg, Note,
    Row, SelectOption, View, ViewKind, Workspace, md,
};
use serde_json::{Map, Value, json};
use std::path::Path;

type R = Result<String, String>;

const GUIDE: &str = r#"# Pulsar — guide for AI agents

Pulsar is a local, Notion-like workspace: **pages** (a tree of blocks), **databases** (typed
columns, rows, views, formulas) and links between them. You work on the user's real data:
be careful, prefer small precise edits, and tell the user what you changed.

## Ids
All ids are numeric strings (e.g. "7359531958883153545"). Always pass them as strings.

## Pages
Pages are read and written as Markdown (`read_page`, `create_page`, `update_page`).
Supported: `# ## ###` headings, `- ` bullets (indent 2 spaces per level), `1. ` numbered,
`- [ ]`/`- [x]` tasks, `> ` quotes, fenced ``` code, `---` divider, `$$ latex $$` equations.
Inline: `**bold**`, `*italic*`, `` `code` ``, `~~strike~~`, `[text](https://url)`.
Internal links: `[Title](pulsar:note/ID)` (page) and `[Title](pulsar:db/ID)` (database).
A line that is ONLY an internal link becomes a page / embedded-database block. `![x](file)` is an image.
`update_page` with `markdown` REPLACES the whole body (images lose crop, columns/boards/buttons are
lost). To add content use `append_markdown`. A backup is taken before every change.
To attach a file (PDF, HTML, any file) use `attach_file`: it shows as a small file card on the page; do not paste file contents as code unless asked.

## Databases
`read_database` shows the schema (columns, types, options) and rows. Column types:
text, number, select, multi_select, status, date, checkbox, url, person, files, phone, email,
relation, formula, place. (Computed ones — rollup, button, unique_id, created/edited time/by — can't be set.)
Row values are given by column NAME in an object, e.g. {"Name":"Task","Status":"In progress",
"Tags":["a","b"],"Done":true,"Due":"2026-12-31","Hours":3}. The first column is the title
(alias "title"). Value formats:
- text/url/email/phone/place: string. number: number or numeric string. checkbox: true/false.
- select/status: one option name (new names are added as options automatically).
- multi_select/person/files: array of strings.
- relation: array of row titles or row ids of the related database.
- date: "YYYY-MM-DD", optional time "YYYY-MM-DD HH:MM", range "start/end", reminder "@minutes".
Use `"_content": "markdown"` to fill the row's own page.
Formulas: see `formula_reference`. Properties are read with prop("Name").

## Notifications
`send_notification` puts a coloured tag in the bell at the top of Pulsar (optionally linked to a page or
row, which opens when clicked). Use it sparingly, for things that really need the user's attention.

## Safety model
The user controls access in Pulsar → Settings → MCP: access can be disabled, read-only,
and pages/databases/columns can be hidden or locked. Hidden things do not exist for you.
Every write snapshots the previous version: `list_versions` / `restore_version` undo mistakes.
"#;

fn t(name: &str, desc: &str, props: Value, required: &[&str]) -> Value {
    json!({
        "name": name,
        "description": desc,
        "inputSchema": {"type": "object", "properties": props, "required": required}
    })
}

pub fn list() -> Vec<Value> {
    let id = json!({"type": "string", "description": "Id (numeric string)"});
    let col_spec = json!({
        "type": "object",
        "properties": {
            "name": {"type": "string"},
            "type": {"type": "string", "description": "text, number, select, multi_select, status, date, checkbox, url, person, files, phone, email, relation, formula, place"},
            "options": {"type": "array", "items": {"type": "string"}, "description": "Option names for select/multi_select/status"},
            "formula": {"type": "string"},
            "relation_database": {"type": "string", "description": "Id of the related database (type relation)"},
            "two_way": {"type": "boolean"},
            "icon": {"type": "string"}
        },
        "required": ["name", "type"]
    });
    vec![
        t(
            "pulsar_guide",
            "READ FIRST. How Pulsar's data model, Markdown subset, value formats and permissions work.",
            json!({}),
            &[],
        ),
        t(
            "formula_reference",
            "Reference of every formula function (for formula columns).",
            json!({"category": {"type": "string"}}),
            &[],
        ),
        t(
            "list_pages",
            "Page tree. Without `parent` lists the top-level pages.",
            json!({"parent": id, "depth": {"type": "integer", "description": "Levels to expand (1-5, default 2)"}}),
            &[],
        ),
        t(
            "search",
            "Full-text search over page titles/bodies, database names and database rows.",
            json!({"query": {"type": "string"}, "limit": {"type": "integer"}}),
            &["query"],
        ),
        t(
            "read_page",
            "Read a page: metadata plus its body as Markdown.",
            json!({"id": id}),
            &["id"],
        ),
        t(
            "list_databases",
            "List databases with their columns.",
            json!({}),
            &[],
        ),
        t(
            "read_database",
            "Schema and rows of a database (formula/rollup values included).",
            json!({"id": id, "limit": {"type": "integer"}, "offset": {"type": "integer"}, "query": {"type": "string", "description": "Only rows containing this text"}}),
            &["id"],
        ),
        t(
            "read_row",
            "One database row: all values and its page body as Markdown.",
            json!({"database": id, "row": id}),
            &["database", "row"],
        ),
        t(
            "create_page",
            "Create a page (optionally under `parent`) with a Markdown body.",
            json!({"title": {"type": "string"}, "parent": id, "icon": {"type": "string", "description": "Emoji"}, "markdown": {"type": "string"}}),
            &["title"],
        ),
        t(
            "attach_file",
            "Attach a file to the end of a page as a small file card (PDFs open in Pulsar's viewer). Give either `path` (an absolute path of a file on this computer; it is copied) or `content` + `name` (a new text file). `embed: true` shows a PDF inline in the page.",
            json!({"id": id, "path": {"type": "string"}, "content": {"type": "string"}, "name": {"type": "string", "description": "File name, e.g. notes.html (required with `content`)"}, "embed": {"type": "boolean"}}),
            &["id"],
        ),
        t(
            "update_page",
            "Change title/icon, replace the body (`markdown`) or add to the end (`append_markdown`).",
            json!({"id": id, "title": {"type": "string"}, "icon": {"type": "string"}, "markdown": {"type": "string"}, "append_markdown": {"type": "string"}}),
            &["id"],
        ),
        t(
            "trash_page",
            "Move a page (and its subpages) to the trash. The user can restore it.",
            json!({"id": id}),
            &["id"],
        ),
        t(
            "create_database",
            "Create a database. Columns: the first (title) column always exists; `columns` adds the others. Optionally embed it in a page.",
            json!({"name": {"type": "string"}, "icon": {"type": "string"}, "columns": {"type": "array", "items": col_spec.clone()}, "in_page": id}),
            &["name"],
        ),
        t(
            "add_column",
            "Add a column to a database.",
            json!({"database": id, "column": col_spec}),
            &["database", "column"],
        ),
        t(
            "add_rows",
            "Add rows. Each row is an object {column name: value}.",
            json!({"database": id, "rows": {"type": "array", "items": {"type": "object"}}}),
            &["database", "rows"],
        ),
        t(
            "update_row",
            "Change values of a row ({column name: value}); null clears a value.",
            json!({"database": id, "row": id, "values": {"type": "object"}}),
            &["database", "row", "values"],
        ),
        t(
            "delete_row",
            "Delete a row (recoverable with restore_version).",
            json!({"database": id, "row": id}),
            &["database", "row"],
        ),
        t(
            "send_notification",
            "Raise a notification in Pulsar's bell (top bar) for the user. Use it to flag something that needs their attention. Works even in read-only mode unless the user turned notifications off.",
            json!({
                "message": {"type": "string", "description": "Short text shown as a coloured tag"},
                "detail": {"type": "string", "description": "Second line (default: the date, if any)"},
                "date": {"type": "string", "description": "YYYY-MM-DD"},
                "color": {"type": "string", "description": "Palette name (red, orange, yellow, green, blue, purple, pink, brown, gray) or #rrggbb"},
                "page": id.clone(),
                "database": id.clone(),
                "row": id.clone()
            }),
            &["message"],
        ),
        t(
            "list_notifications",
            "Notifications you sent that the user has not dismissed yet.",
            json!({}),
            &[],
        ),
        t(
            "dismiss_notification",
            "Remove a notification you sent.",
            json!({"id": id.clone()}),
            &["id"],
        ),
        t(
            "list_versions",
            "Saved versions (backups) of a page or database.",
            json!({"kind": {"type": "string", "description": "page or database"}, "id": id}),
            &["kind", "id"],
        ),
        t(
            "restore_version",
            "Restore a saved version (the current state is saved first).",
            json!({"kind": {"type": "string"}, "id": id, "version": {"type": "string"}}),
            &["kind", "id", "version"],
        ),
    ]
}

// ---------- utilidades ----------

fn jid(v: &Value, key: &str) -> Result<Id, String> {
    match v.get(key) {
        Some(Value::String(s)) => s
            .trim()
            .parse()
            .map_err(|_| format!("`{key}` no es un id válido")),
        Some(Value::Number(n)) => n
            .as_u64()
            .ok_or_else(|| format!("`{key}` no es un id válido")),
        _ => Err(format!("falta `{key}`")),
    }
}

fn opt_id(v: &Value, key: &str) -> Result<Option<Id>, String> {
    match v.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(_) => jid(v, key).map(Some),
    }
}

fn sarg<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}

fn pretty(v: &Value) -> R {
    serde_json::to_string_pretty(v).map_err(|e| e.to_string())
}

fn kind_name(k: ColumnKind) -> String {
    let d = format!("{k:?}");
    let mut out = String::new();
    for (i, c) in d.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            out.push('_');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

fn parse_kind(s: &str) -> Option<ColumnKind> {
    let norm = |x: &str| x.to_lowercase().replace(['_', ' ', '-'], "");
    let want = norm(s);
    ColumnKind::all().find(|k| norm(&format!("{k:?}")) == want)
}

fn snippet(text: &str, q: &str) -> String {
    let lower = text.to_lowercase();
    let start = lower
        .find(q)
        .map(|i| lower[..i].chars().count())
        .unwrap_or(0);
    let from = start.saturating_sub(50);
    let s: String = text.chars().skip(from).take(160).collect();
    s.replace('\n', " ")
}

struct Ctx {
    ws: Workspace,
    cfg: McpCfg,
}

impl Ctx {
    fn open(dir: &Path) -> Result<Self, String> {
        let ws = Workspace::open(dir.to_path_buf());
        pulsar_core::i18n::set_language(&ws.settings.language);
        let cfg = ws.settings.mcp.clone();
        if !cfg.enabled {
            return Err(
                "El acceso por MCP está desactivado. Actívalo en Pulsar → Ajustes → MCP.".into(),
            );
        }
        Ok(Self { ws, cfg })
    }
    fn writable(&self) -> Result<(), String> {
        if self.cfg.read_only {
            Err("Pulsar está en modo solo lectura para la IA. El usuario puede cambiarlo en Ajustes → MCP.".into())
        } else {
            Ok(())
        }
    }
    fn note_hidden(&self, id: Id) -> bool {
        self.ws
            .breadcrumb(id)
            .iter()
            .any(|c| self.cfg.hidden.contains(c))
    }
    fn note(&self, id: Id) -> Result<&Note, String> {
        self.ws
            .notes
            .get(&id)
            .filter(|n| !n.trashed && !self.note_hidden(id))
            .ok_or_else(|| "esa página no existe o no es accesible".to_string())
    }
    fn db(&self, id: Id) -> Result<&Database, String> {
        self.ws
            .databases
            .get(&id)
            .filter(|_| !self.cfg.hidden.contains(&id))
            .ok_or_else(|| "esa base de datos no existe o no es accesible".to_string())
    }
    fn title_of(&self, id: Id) -> String {
        if let Some(n) = self.ws.notes.get(&id) {
            return n.display_title().to_string();
        }
        if let Some(d) = self.ws.databases.get(&id) {
            return d.display_name().to_string();
        }
        "?".into()
    }
    fn path_of(&self, id: Id) -> String {
        self.ws
            .breadcrumb(id)
            .iter()
            .filter_map(|c| self.ws.notes.get(c).map(|n| n.display_title().to_string()))
            .collect::<Vec<_>>()
            .join(" / ")
    }
    fn save(&mut self) {
        let _ = self.ws.flush(true, std::time::Duration::ZERO);
    }
    fn col_hidden(&self, col: Id) -> bool {
        self.cfg.hidden_cols.contains(&col)
    }
}

fn find_col<'a>(db: &'a Database, key: &str) -> Option<&'a Column> {
    let k = key.trim().to_lowercase();
    db.columns
        .iter()
        .find(|c| c.name.to_lowercase() == k || c.id.to_string() == k)
        .or_else(|| (k == "title").then(|| &db.columns[0]))
}

// ---------- lectura ----------

fn tree(c: &Ctx, ids: &[Id], depth: u32) -> Vec<Value> {
    ids.iter()
        .filter_map(|id| c.ws.notes.get(id))
        .filter(|n| !n.trashed && !c.note_hidden(n.id))
        .map(|n| {
            let mut o = json!({"id": n.id.to_string(), "title": n.display_title(), "icon": n.icon});
            if depth > 1 {
                o["children"] = Value::Array(tree(c, &n.children, depth - 1));
            } else if !n.children.is_empty() {
                o["children_count"] = json!(n.children.len());
            }
            o
        })
        .collect()
}

fn list_pages(c: &Ctx, a: &Value) -> R {
    let depth = a
        .get("depth")
        .and_then(Value::as_u64)
        .unwrap_or(2)
        .clamp(1, 5) as u32;
    let items = match opt_id(a, "parent")? {
        Some(p) => {
            let n = c.note(p)?;
            tree(c, &n.children, depth)
        }
        None => tree(c, &c.ws.root_order, depth),
    };
    pretty(&Value::Array(items))
}

fn cell_json(c: &Ctx, r: &Row, col: &Column, comp: &Computed) -> Value {
    match col.kind {
        ColumnKind::Checkbox => json!(matches!(r.cells.get(&col.id), Some(Cell::Bool(true)))),
        ColumnKind::Relation => {
            let titles: Vec<String> = r
                .related(col.id)
                .iter()
                .map(|rid| {
                    col.relation
                        .and_then(|d| c.ws.databases.get(&d))
                        .and_then(|d| d.rows.iter().find(|x| x.id == *rid).map(|x| d.row_title(x)))
                        .unwrap_or_else(|| rid.to_string())
                })
                .collect();
            json!(titles)
        }
        k if k.is_multi() => json!(r.tags(col.id)),
        ColumnKind::UniqueId => json!(if col.prefix.is_empty() {
            r.seq.to_string()
        } else {
            format!("{}-{}", col.prefix, r.seq)
        }),
        k if k.is_computed() => comp
            .get(r.id, col.id)
            .map(|s| json!(s))
            .unwrap_or(Value::Null),
        _ => json!(r.text(col.id)),
    }
}

fn row_json(c: &Ctx, db: &Database, r: &Row, comp: &Computed) -> Value {
    let mut o = Map::new();
    o.insert("id".into(), json!(r.id.to_string()));
    for col in &db.columns {
        if !c.col_hidden(col.id) {
            o.insert(col.name.clone(), cell_json(c, r, col, comp));
        }
    }
    Value::Object(o)
}

fn schema_json(c: &Ctx, db: &Database) -> Value {
    let cols: Vec<Value> = db
        .columns
        .iter()
        .filter(|col| !c.col_hidden(col.id))
        .map(|col| {
            let mut o = json!({
                "id": col.id.to_string(),
                "name": col.name,
                "type": kind_name(col.kind),
                "access": if col.kind.is_computed() || c.cfg.locked_cols.contains(&col.id) { "read_only" } else { "read_write" },
            });
            if col.kind.has_options() {
                o["options"] = json!(col.options.iter().map(|x| x.name.clone()).collect::<Vec<_>>());
            }
            if !col.formula.is_empty() {
                o["formula"] = json!(col.formula);
            }
            if let Some(r) = col.relation {
                o["relation_database"] = json!(r.to_string());
            }
            o
        })
        .collect();
    json!({
        "id": db.id.to_string(),
        "name": db.display_name(),
        "icon": db.icon,
        "description": db.description,
        "columns": cols,
        "views": db.views.iter().map(|v| json!({"name": v.name, "type": format!("{:?}", v.kind).to_lowercase()})).collect::<Vec<_>>(),
    })
}

fn read_page(c: &Ctx, a: &Value) -> R {
    let id = jid(a, "id")?;
    let n = c.note(id)?;
    let children: Vec<Value> = n
        .children
        .iter()
        .filter_map(|k| c.ws.notes.get(k))
        .filter(|k| !k.trashed && !c.note_hidden(k.id))
        .map(|k| json!({"id": k.id.to_string(), "title": k.display_title()}))
        .collect();
    pretty(&json!({
        "id": id.to_string(),
        "title": n.display_title(),
        "icon": n.icon,
        "path": c.path_of(id),
        "children": children,
        "updated": n.updated,
        "markdown": md::blocks_to_markdown(&n.blocks, &|t| c.title_of(t)),
    }))
}

fn list_databases(c: &Ctx) -> R {
    let items: Vec<Value> = c
        .ws
        .db_order
        .iter()
        .filter_map(|id| c.ws.databases.get(id))
        .filter(|d| !c.cfg.hidden.contains(&d.id))
        .map(|d| {
            json!({
                "id": d.id.to_string(), "name": d.display_name(), "icon": d.icon, "rows": d.rows.len(),
                "columns": d.columns.iter().filter(|x| !c.col_hidden(x.id)).map(|x| x.name.clone()).collect::<Vec<_>>(),
            })
        })
        .collect();
    pretty(&Value::Array(items))
}

fn read_database(c: &Ctx, a: &Value) -> R {
    let db = c.db(jid(a, "id")?)?;
    let limit = a
        .get("limit")
        .and_then(Value::as_u64)
        .unwrap_or(50)
        .clamp(1, 200) as usize;
    let offset = a.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize;
    let q = sarg(a, "query").map(str::to_lowercase);
    let comp = pulsar_core::compute(&c.ws.databases, db.id);
    let matching: Vec<&Row> = db
        .rows
        .iter()
        .filter(|r| match &q {
            Some(q) => db
                .columns
                .iter()
                .filter(|col| !c.col_hidden(col.id))
                .any(|col| {
                    cell_json(c, r, col, &comp)
                        .to_string()
                        .to_lowercase()
                        .contains(q.as_str())
                }),
            None => true,
        })
        .collect();
    let rows: Vec<Value> = matching
        .iter()
        .skip(offset)
        .take(limit)
        .map(|r| row_json(c, db, r, &comp))
        .collect();
    let mut out = schema_json(c, db);
    out["total_rows"] = json!(matching.len());
    out["offset"] = json!(offset);
    out["rows"] = Value::Array(rows);
    pretty(&out)
}

fn read_row(c: &Ctx, a: &Value) -> R {
    let db = c.db(jid(a, "database")?)?;
    let rid = jid(a, "row")?;
    let r = db
        .rows
        .iter()
        .find(|r| r.id == rid)
        .ok_or("esa fila no existe")?;
    let comp = pulsar_core::compute(&c.ws.databases, db.id);
    let mut o = row_json(c, db, r, &comp);
    o["_content"] = json!(md::blocks_to_markdown(&r.blocks, &|t| c.title_of(t)));
    pretty(&o)
}

fn search(c: &Ctx, a: &Value) -> R {
    let q = sarg(a, "query")
        .ok_or("falta `query`")?
        .trim()
        .to_lowercase();
    if q.is_empty() {
        return Err("`query` está vacío".into());
    }
    let limit = a
        .get("limit")
        .and_then(Value::as_u64)
        .unwrap_or(20)
        .clamp(1, 100) as usize;
    let mut out: Vec<Value> = vec![];
    for n in
        c.ws.notes
            .values()
            .filter(|n| !n.trashed && !c.note_hidden(n.id))
    {
        if out.len() >= limit {
            break;
        }
        let in_title = n.title.to_lowercase().contains(&q);
        let body = n.blocks.iter().find(|b| b.text.to_lowercase().contains(&q));
        if in_title || body.is_some() {
            out.push(json!({
                "kind": "page", "id": n.id.to_string(), "title": n.display_title(), "path": c.path_of(n.id),
                "snippet": body.map(|b| snippet(&b.text, &q)).unwrap_or_default(),
            }));
        }
    }
    for d in
        c.ws.databases
            .values()
            .filter(|d| !c.cfg.hidden.contains(&d.id))
    {
        if out.len() >= limit {
            break;
        }
        if d.display_name().to_lowercase().contains(&q) {
            out.push(
                json!({"kind": "database", "id": d.id.to_string(), "title": d.display_name()}),
            );
        }
        for r in &d.rows {
            if out.len() >= limit {
                break;
            }
            let hit = d
                .columns
                .iter()
                .filter(|col| {
                    !c.col_hidden(col.id)
                        && !col.kind.is_computed()
                        && col.kind != ColumnKind::Relation
                })
                .map(|col| r.cells.get(&col.id).map(Cell::as_text).unwrap_or_default())
                .find(|t| t.to_lowercase().contains(&q))
                .or_else(|| {
                    r.blocks
                        .iter()
                        .find(|b| b.text.to_lowercase().contains(&q))
                        .map(|b| b.text.clone())
                });
            if let Some(h) = hit {
                out.push(json!({
                    "kind": "row", "database": d.display_name(), "database_id": d.id.to_string(),
                    "id": r.id.to_string(), "title": d.row_title(r), "snippet": snippet(&h, &q),
                }));
            }
        }
    }
    pretty(&Value::Array(out))
}

fn formula_reference(a: &Value) -> R {
    let cat = sarg(a, "category").map(str::to_lowercase);
    let mut out = String::from(
        "Formulas are written like prop(\"Column\") + 1. Strings use double quotes; operators: + - * / ^ == != < > and or not.\n\n",
    );
    for c in pulsar_core::formula_docs::CATEGORIES {
        if cat.as_deref().is_some_and(|w| w != c.to_lowercase()) {
            continue;
        }
        out.push_str(&format!("## {c}\n"));
        for f in pulsar_core::formula_docs::FUNCTIONS
            .iter()
            .filter(|f| f.cat == c)
        {
            out.push_str(&format!("- `{}` — {}\n", f.sig, f.desc));
        }
        out.push('\n');
    }
    Ok(out)
}

// ---------- escritura ----------

fn create_page(c: &mut Ctx, a: &Value) -> R {
    c.writable()?;
    let parent = opt_id(a, "parent")?;
    if let Some(p) = parent {
        c.note(p)?;
        c.ws.snapshot("notes", p, "ia");
    }
    let id = c.ws.create_note(parent);
    let n = c.ws.notes.get_mut(&id).ok_or("no se pudo crear")?;
    n.title = sarg(a, "title").unwrap_or("").to_string();
    if let Some(i) = sarg(a, "icon") {
        n.icon = i.to_string();
    }
    if let Some(m) = sarg(a, "markdown") {
        n.blocks = md::markdown_to_blocks(m);
    }
    c.ws.touch_note(id);
    c.save();
    pretty(&json!({"id": id.to_string(), "title": sarg(a, "title").unwrap_or("")}))
}

fn update_page(c: &mut Ctx, a: &Value) -> R {
    c.writable()?;
    let id = jid(a, "id")?;
    c.note(id)?;
    c.ws.snapshot("notes", id, "ia");
    let n = c.ws.notes.get_mut(&id).ok_or("no existe")?;
    if let Some(t) = sarg(a, "title") {
        n.title = t.to_string();
    }
    if let Some(i) = sarg(a, "icon") {
        n.icon = i.to_string();
    }
    if let Some(m) = sarg(a, "markdown") {
        n.blocks = md::markdown_to_blocks(m);
    }
    if let Some(m) = sarg(a, "append_markdown") {
        // Si la página acaba en un párrafo vacío, se aprovecha ese hueco.
        while n
            .blocks
            .last()
            .is_some_and(|b| b.kind == BlockKind::Paragraph && b.text.is_empty())
            && n.blocks.len() > 1
        {
            n.blocks.pop();
        }
        n.blocks.extend(md::markdown_to_blocks(m));
    }
    c.ws.touch_note(id);
    c.save();
    Ok("página actualizada".into())
}

fn attach_file(c: &mut Ctx, a: &Value) -> R {
    c.writable()?;
    let id = jid(a, "id")?;
    c.note(id)?;
    let src = if let Some(p) = sarg(a, "path") {
        std::path::PathBuf::from(p)
    } else if let Some(content) = sarg(a, "content") {
        let name = sarg(a, "name").ok_or("con `content` hace falta `name`")?;
        let name = std::path::Path::new(name)
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("nombre de archivo no válido")?
            .to_string();
        let dir = std::env::temp_dir().join(format!("pulsar-attach-{}", pulsar_core::new_id()));
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let p = dir.join(name);
        std::fs::write(&p, content).map_err(|e| e.to_string())?;
        p
    } else {
        return Err("indica `path` o `content`".into());
    };
    if !src.is_file() {
        return Err(format!("no existe el archivo {}", src.display()));
    }
    let rel = c.ws.import_file(&src).map_err(|e| e.to_string())?;
    if sarg(a, "path").is_none()
        && let Some(d) = src.parent()
    {
        let _ = std::fs::remove_dir_all(d);
    }
    c.ws.snapshot("notes", id, "ia");
    let n = c.ws.notes.get_mut(&id).ok_or("no existe")?;
    let mut b = pulsar_core::Block::new(BlockKind::Embed);
    let pdf = rel.to_lowercase().ends_with(".pdf");
    if pdf && a.get("embed").and_then(|v| v.as_bool()).unwrap_or(false) {
        b.mode = 2;
    }
    b.src = rel;
    while n
        .blocks
        .last()
        .is_some_and(|b| b.kind == BlockKind::Paragraph && b.text.is_empty())
        && n.blocks.len() > 1
    {
        n.blocks.pop();
    }
    n.blocks.push(b);
    c.ws.touch_note(id);
    c.save();
    Ok("archivo adjuntado a la página".into())
}

fn trash_page(c: &mut Ctx, a: &Value) -> R {
    c.writable()?;
    let id = jid(a, "id")?;
    c.note(id)?;
    c.ws.trash_note(id);
    c.save();
    Ok("página movida a la papelera".into())
}

fn build_column(c: &Ctx, spec: &Value) -> Result<Column, String> {
    let name = sarg(spec, "name").ok_or("la columna necesita `name`")?;
    let tname = sarg(spec, "type").ok_or("la columna necesita `type`")?;
    let kind = parse_kind(tname).ok_or_else(|| format!("tipo desconocido: {tname}"))?;
    if matches!(
        kind,
        ColumnKind::Rollup | ColumnKind::Button | ColumnKind::CreatedBy | ColumnKind::EditedBy
    ) {
        return Err(format!(
            "el tipo `{tname}` no se puede crear por MCP todavía"
        ));
    }
    let mut col = Column::new(name, kind);
    if let Some(opts) = spec.get("options").and_then(Value::as_array)
        && kind.has_options()
        && kind != ColumnKind::Person
    {
        col.options = opts
            .iter()
            .filter_map(Value::as_str)
            .map(|n| SelectOption {
                name: n.to_string(),
                color: 0,
            })
            .collect();
    }
    if let Some(f) = sarg(spec, "formula") {
        col.formula = f.to_string();
    }
    if let Some(i) = sarg(spec, "icon") {
        col.icon = i.to_string();
    }
    if kind == ColumnKind::Relation {
        let target = jid(spec, "relation_database")?;
        c.db(target)?;
        col.relation = Some(target);
        col.rel_two_way = spec
            .get("two_way")
            .and_then(Value::as_bool)
            .unwrap_or(false);
    }
    Ok(col)
}

fn create_database(c: &mut Ctx, a: &Value) -> R {
    c.writable()?;
    let name = sarg(a, "name").ok_or("falta `name`")?;
    let page = opt_id(a, "in_page")?;
    if let Some(p) = page {
        c.note(p)?;
    }
    let mut cols = vec![];
    for spec in a
        .get("columns")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        cols.push(build_column(c, spec)?);
    }
    let id = c.ws.create_database(name);
    {
        let db = c.ws.databases.get_mut(&id).ok_or("no se pudo crear")?;
        if let Some(i) = sarg(a, "icon") {
            db.icon = i.to_string();
        }
        if !cols.is_empty() {
            db.columns.truncate(1);
            db.columns.extend(cols);
            db.views = vec![View::new(ViewKind::Table)];
            if let Some(sc) = db
                .columns
                .iter()
                .find(|x| matches!(x.kind, ColumnKind::Status | ColumnKind::Select))
            {
                let mut board = View::new(ViewKind::Board);
                board.group_by = Some(sc.id);
                db.views.push(board);
            }
        }
    }
    c.ws.mark_db(id);
    if let Some(p) = page {
        c.ws.snapshot("notes", p, "ia");
        let mut b = Block::new(BlockKind::Database);
        b.target = Some(id);
        if let Some(n) = c.ws.notes.get_mut(&p) {
            n.blocks.push(b);
        }
        c.ws.touch_note(p);
    }
    c.save();
    pretty(&json!({"id": id.to_string(), "name": name}))
}

fn add_column(c: &mut Ctx, a: &Value) -> R {
    c.writable()?;
    let id = jid(a, "database")?;
    c.db(id)?;
    let col = build_column(c, a.get("column").ok_or("falta `column`")?)?;
    c.ws.snapshot("databases", id, "ia");
    let cid = col.id;
    c.ws.databases
        .get_mut(&id)
        .ok_or("no existe")?
        .columns
        .push(col);
    c.ws.mark_db(id);
    c.save();
    Ok(format!("columna creada (id {cid})"))
}

enum Cv {
    Text(String),
    Bool(bool),
    Tags(Vec<String>),
}

fn as_strings(v: &Value) -> Vec<String> {
    match v {
        Value::Array(a) => a
            .iter()
            .map(|x| {
                x.as_str()
                    .map(str::to_string)
                    .unwrap_or_else(|| x.to_string())
            })
            .collect(),
        Value::Null => vec![],
        Value::String(s) => vec![s.clone()],
        other => vec![other.to_string()],
    }
}

/// Traduce `{columna: valor}` a valores de celda, validando permisos y formatos.
type Resolved = (Vec<(Id, Cv)>, Option<String>);

fn resolve(c: &Ctx, db: &Database, obj: &Map<String, Value>) -> Result<Resolved, String> {
    let mut vals = vec![];
    let mut content = None;
    for (k, v) in obj {
        if k == "_content" {
            content = v.as_str().map(str::to_string);
            continue;
        }
        if k == "id" {
            continue;
        }
        let col = find_col(db, k)
            .filter(|col| !c.col_hidden(col.id))
            .ok_or_else(|| {
                let names: Vec<&str> = db
                    .columns
                    .iter()
                    .filter(|x| !c.col_hidden(x.id))
                    .map(|x| x.name.as_str())
                    .collect();
                format!("no existe la columna `{k}`. Columnas: {}", names.join(", "))
            })?;
        if col.kind.is_computed() {
            return Err(format!(
                "`{}` es una propiedad calculada: no se puede escribir",
                col.name
            ));
        }
        if c.cfg.locked_cols.contains(&col.id) {
            return Err(format!(
                "`{}` es de solo lectura para la IA (Ajustes → MCP)",
                col.name
            ));
        }
        let cv = match col.kind {
            ColumnKind::Checkbox => Cv::Bool(match v {
                Value::Bool(b) => *b,
                Value::String(s) => matches!(
                    s.to_lowercase().as_str(),
                    "true" | "sí" | "si" | "yes" | "1" | "x"
                ),
                _ => false,
            }),
            ColumnKind::Relation => {
                let target = col
                    .relation
                    .and_then(|t| {
                        c.ws.databases
                            .get(&t)
                            .filter(|_| !c.cfg.hidden.contains(&t))
                    })
                    .ok_or_else(|| {
                        format!("la relación `{}` apunta a una base no accesible", col.name)
                    })?;
                let mut ids = vec![];
                for item in as_strings(v) {
                    let found = target.rows.iter().find(|r| {
                        r.id.to_string() == item.trim()
                            || target.row_title(r).to_lowercase() == item.trim().to_lowercase()
                    });
                    match found {
                        Some(r) => ids.push(r.id.to_string()),
                        None => {
                            return Err(format!(
                                "`{item}` no es una fila de `{}`",
                                target.display_name()
                            ));
                        }
                    }
                }
                Cv::Tags(ids)
            }
            k if k.is_multi() => Cv::Tags(as_strings(v)),
            ColumnKind::Number => match v {
                Value::Null => Cv::Text(String::new()),
                Value::Number(n) => Cv::Text(n.to_string()),
                Value::String(s) if s.trim().is_empty() || s.trim().parse::<f64>().is_ok() => {
                    Cv::Text(s.trim().to_string())
                }
                _ => return Err(format!("`{}` espera un número", col.name)),
            },
            ColumnKind::Date => match v {
                Value::Null => Cv::Text(String::new()),
                Value::String(s)
                    if s.is_empty() || pulsar_core::DateVal::parse(s).start.is_some() =>
                {
                    Cv::Text(s.clone())
                }
                _ => {
                    return Err(format!(
                        "`{}` espera una fecha AAAA-MM-DD (opcional HH:MM, rango inicio/fin)",
                        col.name
                    ));
                }
            },
            _ => Cv::Text(match v {
                Value::Null => String::new(),
                Value::String(s) => s.clone(),
                other => other.to_string(),
            }),
        };
        vals.push((col.id, cv));
    }
    Ok((vals, content))
}

fn apply(db: &mut Database, ri: usize, vals: Vec<(Id, Cv)>, content: Option<String>) {
    for (col, v) in vals {
        if let Some(cd) = db.columns.iter_mut().find(|x| x.id == col)
            && cd.kind.has_options()
        {
            let names = match &v {
                Cv::Text(t) if !t.is_empty() => vec![t.clone()],
                Cv::Tags(t) => t.clone(),
                _ => vec![],
            };
            for n in names {
                if !cd.options.iter().any(|o| o.name == n) {
                    cd.options.push(SelectOption { name: n, color: 0 });
                }
            }
        }
        let row = &mut db.rows[ri];
        match v {
            Cv::Text(t) => *row.text_mut(col) = t,
            Cv::Bool(b) => *row.bool_mut(col) = b,
            Cv::Tags(t) => *row.tags_mut(col) = t,
        }
    }
    let row = &mut db.rows[ri];
    if let Some(m) = content {
        row.blocks = md::markdown_to_blocks(&m);
    }
    row.touch();
}

fn add_rows(c: &mut Ctx, a: &Value) -> R {
    c.writable()?;
    let id = jid(a, "database")?;
    let rows = a
        .get("rows")
        .and_then(Value::as_array)
        .ok_or("`rows` debe ser una lista")?;
    if rows.len() > 500 {
        return Err("máximo 500 filas por llamada".into());
    }
    let db = c.db(id)?;
    // Validar todo antes de tocar nada.
    let mut resolved = vec![];
    for (i, r) in rows.iter().enumerate() {
        let obj = r
            .as_object()
            .ok_or_else(|| format!("la fila {} no es un objeto", i + 1))?;
        resolved.push(resolve(c, db, obj).map_err(|e| format!("fila {}: {e}", i + 1))?);
    }
    c.ws.snapshot("databases", id, "ia");
    let mut ids = vec![];
    {
        let db = c.ws.databases.get_mut(&id).ok_or("no existe")?;
        for (vals, content) in resolved {
            let row = db.new_row();
            ids.push(row.id.to_string());
            db.rows.push(row);
            let ri = db.rows.len() - 1;
            apply(db, ri, vals, content);
        }
        db.ensure_seqs();
    }
    c.ws.mark_db(id);
    c.save();
    pretty(&json!({"added": ids.len(), "ids": ids}))
}

fn update_row(c: &mut Ctx, a: &Value) -> R {
    c.writable()?;
    let id = jid(a, "database")?;
    let rid = jid(a, "row")?;
    let db = c.db(id)?;
    let ri = db
        .rows
        .iter()
        .position(|r| r.id == rid)
        .ok_or("esa fila no existe")?;
    let obj = a
        .get("values")
        .and_then(Value::as_object)
        .ok_or("`values` debe ser un objeto")?;
    let (vals, content) = resolve(c, db, obj)?;
    c.ws.snapshot("databases", id, "ia");
    apply(
        c.ws.databases.get_mut(&id).ok_or("no existe")?,
        ri,
        vals,
        content,
    );
    c.ws.mark_db(id);
    c.save();
    Ok("fila actualizada".into())
}

fn delete_row(c: &mut Ctx, a: &Value) -> R {
    c.writable()?;
    let id = jid(a, "database")?;
    let rid = jid(a, "row")?;
    let db = c.db(id)?;
    let ri = db
        .rows
        .iter()
        .position(|r| r.id == rid)
        .ok_or("esa fila no existe")?;
    c.ws.snapshot("databases", id, "ia");
    c.ws.databases
        .get_mut(&id)
        .ok_or("no existe")?
        .rows
        .remove(ri);
    c.ws.mark_db(id);
    c.save();
    Ok("fila eliminada (se puede deshacer con restore_version)".into())
}

fn kind_dir(a: &Value) -> Result<(&'static str, Id), String> {
    let k = match sarg(a, "kind") {
        Some("page") => "notes",
        Some("database") => "databases",
        _ => return Err("`kind` debe ser page o database".into()),
    };
    Ok((k, jid(a, "id")?))
}

fn list_versions(c: &Ctx, a: &Value) -> R {
    let (k, id) = kind_dir(a)?;
    if k == "notes" {
        c.note(id)?;
    } else {
        c.db(id)?;
    }
    let v: Vec<Value> =
        c.ws.versions(k, id)
            .into_iter()
            .map(|(name, ts, who)| json!({"version": name, "saved_ms": ts, "author": who}))
            .collect();
    pretty(&Value::Array(v))
}

fn restore_version(c: &mut Ctx, a: &Value) -> R {
    c.writable()?;
    let (k, id) = kind_dir(a)?;
    if k == "notes" {
        c.note(id)?;
    } else {
        c.db(id)?;
    }
    c.ws.restore_version(k, id, sarg(a, "version").ok_or("falta `version`")?)?;
    c.save();
    Ok("versión restaurada".into())
}

fn send_notification(c: &mut Ctx, a: &Value) -> R {
    if !c.cfg.notify {
        return Err("El usuario no permite que la IA envíe notificaciones (Ajustes → MCP).".into());
    }
    let message = sarg(a, "message")
        .map(str::trim)
        .filter(|m| !m.is_empty())
        .ok_or("falta `message`")?;
    if message.chars().count() > 200 {
        return Err("`message` es demasiado largo (máximo 200 caracteres)".into());
    }
    let date = sarg(a, "date").map(str::to_string);
    if let Some(d) = &date
        && pulsar_core::DateVal::parse(d).start.is_none()
    {
        return Err("`date` debe ser AAAA-MM-DD".into());
    }
    let page = opt_id(a, "page")?;
    if let Some(p) = page {
        c.note(p)?;
    }
    let (database, row) = (opt_id(a, "database")?, opt_id(a, "row")?);
    if let (Some(d), Some(r)) = (database, row)
        && !c.db(d)?.rows.iter().any(|x| x.id == r)
    {
        return Err("esa fila no existe".into());
    }
    let id = pulsar_core::new_id().to_string();
    let n = AiNotice {
        id: id.clone(),
        message: message.to_string(),
        detail: sarg(a, "detail").map(str::to_string),
        date,
        color: sarg(a, "color").map(str::to_string),
        page,
        database,
        row,
        created: pulsar_core::now_ms(),
    };
    c.ws.push_notice(n).map_err(|e| e.to_string())?;
    pretty(&json!({"id": id, "sent": true}))
}

fn list_notifications(c: &Ctx) -> R {
    let v: Vec<Value> =
        c.ws.ai_notices
            .iter()
            .map(|n| json!({"id": n.id, "message": n.message, "detail": n.detail, "date": n.date}))
            .collect();
    pretty(&Value::Array(v))
}

fn dismiss_notification(c: &mut Ctx, a: &Value) -> R {
    let id = jid(a, "id")?.to_string();
    if !c.ws.ai_notices.iter().any(|n| n.id == id) {
        return Err("no existe esa notificación".into());
    }
    c.ws.dismiss_notices(&[id]).map_err(|e| e.to_string())?;
    Ok("notificación retirada".into())
}

pub fn call(dir: &Path, name: &str, a: &Value) -> R {
    match name {
        "pulsar_guide" => return Ok(GUIDE.to_string()),
        "formula_reference" => return formula_reference(a),
        _ => {}
    }
    let mut c = Ctx::open(dir)?;
    match name {
        "list_pages" => list_pages(&c, a),
        "search" => search(&c, a),
        "read_page" => read_page(&c, a),
        "list_databases" => list_databases(&c),
        "read_database" => read_database(&c, a),
        "read_row" => read_row(&c, a),
        "create_page" => create_page(&mut c, a),
        "update_page" => update_page(&mut c, a),
        "attach_file" => attach_file(&mut c, a),
        "trash_page" => trash_page(&mut c, a),
        "create_database" => create_database(&mut c, a),
        "add_column" => add_column(&mut c, a),
        "add_rows" => add_rows(&mut c, a),
        "update_row" => update_row(&mut c, a),
        "delete_row" => delete_row(&mut c, a),
        "send_notification" => send_notification(&mut c, a),
        "list_notifications" => list_notifications(&c),
        "dismiss_notification" => dismiss_notification(&mut c, a),
        "list_versions" => list_versions(&c, a),
        "restore_version" => restore_version(&mut c, a),
        _ => Err(format!("herramienta desconocida: {name}")),
    }
}
