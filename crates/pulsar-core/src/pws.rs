//! Formato `.pws` (Pulsar Workspace): un espacio de trabajo en un solo archivo.
//!
//! Es un contenedor ZIP con esta estructura:
//!
//! ```text
//! manifest.json          formato, versión, tipo (workspace | bundle), título, recuentos
//! workspace.json         ajustes y orden de páginas / bases de datos (solo kind = workspace)
//! pages/<id>.pwp         una página por entrada (JSON)
//! databases/<id>.pwd     una base de datos por entrada (JSON)
//! assets/...             imágenes y archivos adjuntos
//! ```
//!
//! La app trabaja sobre una carpeta de trabajo (rápida y cómoda para el MCP) y esta capa la
//! empaqueta/desempaqueta. Un `bundle` es lo mismo pero con solo las páginas elegidas, pensado
//! para compartir: al importarlo se reasignan los ids para no chocar con lo que ya hay.

use crate::db::Database;
use crate::model::{Id, Note, new_id};
use crate::store::Workspace;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

pub const EXT: &str = "pws";
pub const FORMAT_VERSION: u32 = 1;
const INDEX_FILE: &str = ".pws-index.json";

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Manifest {
    pub format: String,
    pub version: u32,
    /// `workspace` (todo el espacio) o `bundle` (páginas sueltas para compartir).
    pub kind: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub app: String,
    #[serde(default)]
    pub created: i64,
    #[serde(default)]
    pub pages: usize,
    #[serde(default)]
    pub databases: usize,
    #[serde(default)]
    pub assets: usize,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct ImportReport {
    /// Primera página de primer nivel importada (para abrirla).
    pub first: Option<Id>,
    pub pages: usize,
    pub databases: usize,
    pub assets: usize,
}

fn err<E: std::fmt::Display>(e: E) -> io::Error {
    io::Error::other(e.to_string())
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn mtime_ms(p: &Path) -> Option<i64> {
    let t = fs::metadata(p).and_then(|m| m.modified()).ok()?;
    t.duration_since(UNIX_EPOCH)
        .ok()
        .map(|d| d.as_millis() as i64)
}

/// Ruta relativa de la carpeta de trabajo → nombre de la entrada dentro del `.pws`.
fn entry_name(rel: &str) -> Option<String> {
    if rel == "workspace.json" {
        return Some(rel.into());
    }
    if let Some(n) = rel.strip_prefix("notes/") {
        return n.strip_suffix(".json").map(|s| format!("pages/{s}.pwp"));
    }
    if let Some(n) = rel.strip_prefix("databases/") {
        return n
            .strip_suffix(".json")
            .map(|s| format!("databases/{s}.pwd"));
    }
    // `assets/map` es una caché de mapas: se vuelve a generar.
    if rel.starts_with("assets/") && !rel.starts_with("assets/map/") {
        return Some(rel.into());
    }
    None
}

/// Inverso de `entry_name`; rechaza rutas que se salgan de la carpeta.
fn file_name(entry: &str) -> Option<String> {
    let safe = Path::new(entry)
        .components()
        .all(|c| matches!(c, Component::Normal(_)));
    if !safe {
        return None;
    }
    if entry == "workspace.json" {
        return Some(entry.into());
    }
    if let Some(n) = entry.strip_prefix("pages/") {
        return n.strip_suffix(".pwp").map(|s| format!("notes/{s}.json"));
    }
    if let Some(n) = entry.strip_prefix("databases/") {
        return n
            .strip_suffix(".pwd")
            .map(|s| format!("databases/{s}.json"));
    }
    entry.starts_with("assets/").then(|| entry.to_string())
}

fn method_for(name: &str) -> CompressionMethod {
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "pdf" | "zip" | "mp3" | "mp4" | "mkv"
        | "webm" | "7z" | "rar" | "gz" | "docx" | "xlsx" | "pptx" | "ogg" | "flac" | "m4a" => {
            CompressionMethod::Stored
        }
        _ => CompressionMethod::Deflated,
    }
}

fn walk(dir: &Path, base: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(&p, base, out);
        } else if let Ok(rel) = p.strip_prefix(base) {
            let rel = rel.to_string_lossy().replace('\\', "/");
            if let Some(name) = entry_name(&rel) {
                out.push((name, p));
            }
        }
    }
}

/// Archivos de una carpeta de trabajo que van al `.pws`: (entrada, ruta).
fn collect(root: &Path) -> Vec<(String, PathBuf)> {
    let mut v = Vec::new();
    walk(root, root, &mut v);
    v.sort();
    v
}

#[derive(Serialize, Deserialize, Default)]
struct Index {
    /// entrada → (tamaño, modificación en ms) del archivo cuando se empaquetó.
    files: BTreeMap<String, (u64, i64)>,
    /// Estado del `.pws` tras el último empaquetado: (tamaño, modificación en ms).
    pws: Option<(u64, i64)>,
    packed_at: i64,
}

fn read_index(root: &Path) -> Index {
    fs::read(root.join(INDEX_FILE))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn file_stamp(p: &Path) -> Option<(u64, i64)> {
    let m = fs::metadata(p).ok()?;
    Some((m.len(), mtime_ms(p)?))
}

fn count_kinds(files: &[(String, PathBuf)]) -> (usize, usize, usize) {
    let c = |p: &str| files.iter().filter(|(n, _)| n.starts_with(p)).count();
    (c("pages/"), c("databases/"), c("assets/"))
}

/// Empaqueta la carpeta de trabajo en `out` (de forma atómica). Reutiliza sin recomprimir las
/// entradas que no han cambiado desde el empaquetado anterior.
pub fn pack_workspace(root: &Path, out: &Path, title: &str) -> io::Result<()> {
    if let Some(dir) = out.parent() {
        fs::create_dir_all(dir)?;
    }
    let files = collect(root);
    let old = read_index(root);
    let mut prev = fs::File::open(out)
        .ok()
        .and_then(|f| ZipArchive::new(f).ok());
    let tmp = out.with_extension("pws.tmp");
    let mut zw = ZipWriter::new(fs::File::create(&tmp)?);
    let (pages, databases, assets) = count_kinds(&files);
    let manifest = Manifest {
        format: "pws".into(),
        version: FORMAT_VERSION,
        kind: "workspace".into(),
        title: title.into(),
        app: format!("Pulsar {}", env!("CARGO_PKG_VERSION")),
        created: now_ms(),
        pages,
        databases,
        assets,
    };
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    zw.start_file("manifest.json", opts).map_err(err)?;
    zw.write_all(&serde_json::to_vec_pretty(&manifest).map_err(err)?)?;
    let mut index = Index::default();
    for (name, path) in &files {
        let Some(stamp) = file_stamp(path) else {
            continue;
        };
        let unchanged = old.files.get(name) == Some(&stamp);
        let mut copied = false;
        if unchanged
            && let Some(p) = prev.as_mut()
            && let Ok(f) = p.by_name_raw(name.as_bytes())
        {
            copied = zw.raw_copy_file(f).is_ok();
        }
        if !copied {
            let data = fs::read(path)?;
            let o = SimpleFileOptions::default()
                .compression_method(method_for(name))
                .large_file(data.len() as u64 > u32::MAX as u64 / 2);
            zw.start_file(name, o).map_err(err)?;
            zw.write_all(&data)?;
        }
        index.files.insert(name.clone(), stamp);
    }
    zw.finish().map_err(err)?;
    drop(prev);
    fs::rename(&tmp, out)?;
    index.pws = file_stamp(out);
    index.packed_at = now_ms();
    fs::write(
        root.join(INDEX_FILE),
        serde_json::to_vec(&index).map_err(err)?,
    )?;
    Ok(())
}

pub fn read_manifest(path: &Path) -> Result<Manifest, String> {
    let f = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut z = ZipArchive::new(f).map_err(|_| "no es un archivo .pws válido".to_string())?;
    let mut e = z
        .by_name("manifest.json")
        .map_err(|_| "falta manifest.json".to_string())?;
    let mut s = String::new();
    e.read_to_string(&mut s).map_err(|e| e.to_string())?;
    let m: Manifest = serde_json::from_str(&s).map_err(|e| e.to_string())?;
    if m.format != "pws" {
        return Err("formato desconocido".into());
    }
    if m.version > FORMAT_VERSION {
        return Err("este archivo es de una versión más nueva de Pulsar".into());
    }
    Ok(m)
}

/// Extrae un `.pws` a una carpeta de trabajo.
pub fn unpack(pws: &Path, root: &Path) -> io::Result<()> {
    let mut z = ZipArchive::new(fs::File::open(pws)?).map_err(err)?;
    for i in 0..z.len() {
        let mut e = z.by_index(i).map_err(err)?;
        let name = e.name().map(|c| c.into_owned()).unwrap_or_default();
        let Some(rel) = file_name(&name) else {
            continue;
        };
        let dest = root.join(&rel);
        if let Some(d) = dest.parent() {
            fs::create_dir_all(d)?;
        }
        let mut out = fs::File::create(&dest)?;
        io::copy(&mut e, &mut out)?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Exportar / importar (compartir)
// ---------------------------------------------------------------------------------------------

/// Todos los números de 15 cifras o más (los ids son micros·4096 ≈ 19 cifras).
fn digit_runs(s: &str) -> Vec<(usize, usize)> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_digit() {
            let st = i;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            if i - st >= 15 {
                out.push((st, i));
            }
        } else {
            i += 1;
        }
    }
    out
}

fn collect_ids(v: &serde_json::Value, out: &mut HashSet<u64>) {
    match v {
        serde_json::Value::Object(m) => {
            for (k, x) in m {
                if k == "id"
                    && let Some(n) = x.as_u64()
                    && n >= 1 << 53
                {
                    out.insert(n);
                }
                collect_ids(x, out);
            }
        }
        serde_json::Value::Array(a) => a.iter().for_each(|x| collect_ids(x, out)),
        _ => {}
    }
}

fn remap_text(s: &str, map: &HashMap<u64, u64>) -> String {
    let runs = digit_runs(s);
    if runs.is_empty() {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut last = 0;
    for (a, b) in runs {
        out.push_str(&s[last..a]);
        match s[a..b].parse::<u64>().ok().and_then(|n| map.get(&n)) {
            Some(n) => out.push_str(&n.to_string()),
            None => out.push_str(&s[a..b]),
        }
        last = b;
    }
    out.push_str(&s[last..]);
    out
}

/// Exporta las páginas `ids` (con sus subpáginas), las bases de datos que usan y los adjuntos
/// que referencian a un `bundle` listo para compartir.
pub fn export_bundle(ws: &Workspace, ids: &[Id], out: &Path, title: &str) -> io::Result<()> {
    let mut notes: Vec<Id> = Vec::new();
    for id in ids {
        for n in ws.subtree_ids(*id) {
            if !notes.contains(&n) {
                notes.push(n);
            }
        }
    }
    let mut dbs: Vec<Id> = Vec::new();
    let mut docs: Vec<(String, String)> = Vec::new();
    for id in &notes {
        let Some(n) = ws.notes.get(id) else { continue };
        for b in &n.blocks {
            if let Some(t) = b.target
                && ws.databases.contains_key(&t)
                && !dbs.contains(&t)
            {
                dbs.push(t);
            }
        }
        docs.push((
            format!("pages/{id}.pwp"),
            serde_json::to_string(n).map_err(err)?,
        ));
    }
    // Bases de datos relacionadas con las incluidas.
    let mut i = 0;
    while i < dbs.len() {
        if let Some(d) = ws.databases.get(&dbs[i]) {
            let text = serde_json::to_string(d).map_err(err)?;
            for (a, b) in digit_runs(&text) {
                if let Ok(n) = text[a..b].parse::<u64>()
                    && ws.databases.contains_key(&n)
                    && !dbs.contains(&n)
                {
                    dbs.push(n);
                }
            }
        }
        i += 1;
    }
    for id in &dbs {
        if let Some(d) = ws.databases.get(id) {
            docs.push((
                format!("databases/{id}.pwd"),
                serde_json::to_string(d).map_err(err)?,
            ));
        }
    }
    // Adjuntos referenciados.
    let mut assets: Vec<(String, PathBuf)> = Vec::new();
    for (name, path) in collect(&ws.root) {
        if let Some(rel) = name.strip_prefix("assets/")
            && docs.iter().any(|(_, t)| t.contains(rel))
        {
            assets.push((name, path));
        }
    }
    if let Some(dir) = out.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = out.with_extension("pws.tmp");
    let mut zw = ZipWriter::new(fs::File::create(&tmp)?);
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let manifest = Manifest {
        format: "pws".into(),
        version: FORMAT_VERSION,
        kind: "bundle".into(),
        title: title.into(),
        app: format!("Pulsar {}", env!("CARGO_PKG_VERSION")),
        created: now_ms(),
        pages: notes.len(),
        databases: dbs.len(),
        assets: assets.len(),
    };
    zw.start_file("manifest.json", opts).map_err(err)?;
    zw.write_all(&serde_json::to_vec_pretty(&manifest).map_err(err)?)?;
    for (name, text) in &docs {
        zw.start_file(name, opts).map_err(err)?;
        zw.write_all(text.as_bytes())?;
    }
    for (name, path) in &assets {
        zw.start_file(
            name,
            SimpleFileOptions::default().compression_method(method_for(name)),
        )
        .map_err(err)?;
        zw.write_all(&fs::read(path)?)?;
    }
    zw.finish().map_err(err)?;
    fs::rename(&tmp, out)
}

/// Importa un `.pws` (espacio completo o bundle) dentro del espacio actual. Las páginas y
/// bases de datos reciben ids nuevos (los enlaces entre ellas se conservan); las páginas
/// de primer nivel quedan al final de la raíz.
pub fn import_bundle(ws: &mut Workspace, path: &Path) -> Result<ImportReport, String> {
    read_manifest(path)?;
    let f = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut z = ZipArchive::new(f).map_err(|e| e.to_string())?;
    let mut pages: Vec<String> = Vec::new();
    let mut dbs: Vec<String> = Vec::new();
    let mut asset_names: Vec<String> = Vec::new();
    for i in 0..z.len() {
        let mut e = z.by_index(i).map_err(|e| e.to_string())?;
        let name = e.name().map(|c| c.into_owned()).unwrap_or_default();
        let Some(_) = file_name(&name) else { continue };
        if name.starts_with("pages/") || name.starts_with("databases/") {
            let mut s = String::new();
            e.read_to_string(&mut s).map_err(|e| e.to_string())?;
            if name.starts_with("pages/") {
                pages.push(s);
            } else {
                dbs.push(s);
            }
        } else if name.starts_with("assets/") && !e.is_dir() {
            asset_names.push(name);
        }
    }
    let mut ids = HashSet::new();
    for t in pages.iter().chain(dbs.iter()) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(t) {
            collect_ids(&v, &mut ids);
        }
    }
    let map: HashMap<u64, u64> = ids.into_iter().map(|id| (id, new_id())).collect();
    let mut new_notes: Vec<Note> = Vec::new();
    for t in &pages {
        let n: Note = serde_json::from_str(&remap_text(t, &map)).map_err(|e| e.to_string())?;
        if !n.trashed {
            new_notes.push(n);
        }
    }
    let mut new_dbs: Vec<Database> = Vec::new();
    for t in &dbs {
        let d: Database = serde_json::from_str(&remap_text(t, &map)).map_err(|e| e.to_string())?;
        new_dbs.push(d);
    }
    let present: HashSet<Id> = new_notes.iter().map(|n| n.id).collect();
    let first = new_notes
        .iter()
        .find(|n| n.parent.is_none_or(|p| !present.contains(&p)))
        .map(|n| n.id);
    let mut report = ImportReport {
        first,
        pages: new_notes.len(),
        databases: new_dbs.len(),
        assets: 0,
    };
    for name in &asset_names {
        let Some(rel) = file_name(name) else { continue };
        let dest = ws.root.join(&rel);
        if dest.exists() {
            continue;
        }
        let mut e = z.by_name(name).map_err(|e| e.to_string())?;
        if let Some(d) = dest.parent() {
            fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        let mut out = fs::File::create(&dest).map_err(|e| e.to_string())?;
        io::copy(&mut e, &mut out).map_err(|e| e.to_string())?;
        report.assets += 1;
    }
    ws.insert_imported(new_notes, new_dbs);
    Ok(report)
}

// ---------------------------------------------------------------------------------------------
// Sincronización en segundo plano
// ---------------------------------------------------------------------------------------------

/// Última modificación de los datos de la carpeta de trabajo (sin contar el índice ni el .pws).
fn latest_change(root: &Path) -> i64 {
    let mut newest = mtime_ms(&root.join("workspace.json")).unwrap_or(0);
    for sub in ["notes", "databases"] {
        if let Ok(rd) = fs::read_dir(root.join(sub)) {
            for e in rd.flatten() {
                newest = newest.max(mtime_ms(&e.path()).unwrap_or(0));
            }
        }
    }
    newest
}

#[derive(Default)]
struct Shared {
    error: Option<String>,
    last_ok: Option<Instant>,
}

/// Mantiene el `.pws` al día con la carpeta de trabajo.
pub struct Syncer {
    pub path: PathBuf,
    root: PathBuf,
    title: String,
    shared: Arc<Mutex<Shared>>,
    running: Arc<AtomicBool>,
    last_check: Instant,
    packed_at: i64,
}

impl Syncer {
    /// Al abrir: si el `.pws` cambió desde fuera (p. ej. otra copia sincronizada), se
    /// desempaqueta sobre la carpeta de trabajo, guardando antes una copia de lo que había.
    pub fn open(root: &Path, path: &Path) -> Syncer {
        let idx = read_index(root);
        if path.exists() && idx.pws.is_some() && idx.pws != file_stamp(path) {
            let stamp = now_ms();
            let backup = root.join(format!("backup-{stamp}"));
            let _ = fs::create_dir_all(&backup);
            let _ = fs::copy(root.join("workspace.json"), backup.join("workspace.json"));
            for sub in ["notes", "databases"] {
                let _ = fs::create_dir_all(backup.join(sub));
                if let Ok(rd) = fs::read_dir(root.join(sub)) {
                    for e in rd.flatten() {
                        let _ = fs::rename(e.path(), backup.join(sub).join(e.file_name()));
                    }
                }
            }
            if let Err(e) = unpack(path, root) {
                eprintln!("No se pudo abrir {}: {e}", path.display());
            }
        }
        let idx = read_index(root);
        Syncer {
            path: path.to_path_buf(),
            root: root.to_path_buf(),
            title: "Pulsar".into(),
            shared: Arc::default(),
            running: Arc::default(),
            last_check: Instant::now(),
            packed_at: if path.exists() { idx.packed_at } else { 0 },
        }
    }

    fn due(&self) -> bool {
        let latest = latest_change(&self.root);
        // Un margen para no empaquetar mientras aún se está escribiendo.
        latest > self.packed_at && now_ms() - latest > 2500 || !self.path.exists()
    }

    fn spawn(&mut self) {
        if self.running.swap(true, Ordering::SeqCst) {
            return;
        }
        let (root, path, title) = (self.root.clone(), self.path.clone(), self.title.clone());
        let (shared, running) = (self.shared.clone(), self.running.clone());
        self.packed_at = now_ms();
        std::thread::spawn(move || {
            let r = pack_workspace(&root, &path, &title);
            let mut s = shared.lock().unwrap();
            match r {
                Ok(()) => {
                    s.error = None;
                    s.last_ok = Some(Instant::now());
                }
                Err(e) => s.error = Some(e.to_string()),
            }
            running.store(false, Ordering::SeqCst);
        });
    }

    /// Llamar con frecuencia (p. ej. cada fotograma): empaqueta cuando hay cambios estables.
    pub fn tick(&mut self) {
        if self.last_check.elapsed() < Duration::from_secs(3) {
            return;
        }
        self.last_check = Instant::now();
        if self.due() {
            self.spawn();
        }
    }

    /// Empaqueta ya, esperando a que termine (al cerrar la app o desde un botón).
    pub fn flush_now(&mut self) -> io::Result<()> {
        while self.running.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(20));
        }
        self.packed_at = now_ms();
        let r = pack_workspace(&self.root, &self.path, &self.title);
        let mut s = self.shared.lock().unwrap();
        match &r {
            Ok(()) => {
                s.error = None;
                s.last_ok = Some(Instant::now());
            }
            Err(e) => s.error = Some(e.to_string()),
        }
        r
    }

    /// Cambia la ubicación del `.pws` (el archivo se crea de nuevo allí).
    pub fn move_to(&mut self, path: PathBuf) -> io::Result<()> {
        let old = std::mem::replace(&mut self.path, path);
        let r = self.flush_now();
        if r.is_ok() && old != self.path {
            let _ = fs::remove_file(&old);
        }
        r
    }

    pub fn error(&self) -> Option<String> {
        self.shared.lock().unwrap().error.clone()
    }

    pub fn busy(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    /// Hace cuánto se guardó por última vez en esta sesión.
    pub fn last_ok(&self) -> Option<Duration> {
        self.shared.lock().unwrap().last_ok.map(|t| t.elapsed())
    }

    pub fn size(&self) -> Option<u64> {
        fs::metadata(&self.path).ok().map(|m| m.len())
    }
}

/// Ubicación predeterminada: `Documentos\Pulsar\Pulsar.pws`.
pub fn default_path() -> PathBuf {
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join("Documents")
        .join("Pulsar")
        .join(format!("Pulsar.{EXT}"))
}

/// Dónde se recuerda la ubicación elegida (fuera del propio espacio de trabajo).
fn config_file(root: &Path) -> PathBuf {
    root.join("pws.json")
}

pub fn configured_path(root: &Path) -> PathBuf {
    fs::read(config_file(root))
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .and_then(|v| v.get("path").and_then(|p| p.as_str()).map(PathBuf::from))
        .unwrap_or_else(default_path)
}

pub fn save_configured_path(root: &Path, path: &Path) {
    let v = serde_json::json!({ "path": path.to_string_lossy() });
    let _ = fs::write(config_file(root), v.to_string());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::BlockKind;

    fn tmp() -> PathBuf {
        let p = std::env::temp_dir().join(format!("pulsar-pws-{}", new_id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    fn sample(dir: &Path) -> (Workspace, Id, Id, Id) {
        let mut ws = Workspace::open(dir.to_path_buf());
        let page = ws.create_note(None);
        let sub = ws.create_note(Some(page));
        let db = ws.create_database("Tareas");
        {
            let n = ws.notes.get_mut(&page).unwrap();
            n.title = "Informe".into();
            let mut b = crate::model::Block::new(BlockKind::Embed);
            b.src = "files/123/doc.pdf".into();
            n.blocks.push(b);
            let mut d = crate::model::Block::new(BlockKind::Database);
            d.target = Some(db);
            n.blocks.push(d);
            n.blocks
                .push(crate::model::Block::new(BlockKind::Paragraph));
            n.blocks.last_mut().unwrap().text =
                format!("ver [Sub](pulsar:note/{sub}) y 1234567890123456 (no es un id)");
        }
        ws.notes.get_mut(&sub).unwrap().title = "Sub".into();
        let f = dir.join("assets/files/123");
        fs::create_dir_all(&f).unwrap();
        fs::write(f.join("doc.pdf"), b"%PDF-demo").unwrap();
        ws.touch_note(page);
        ws.touch_note(sub);
        ws.mark_db(db);
        ws.flush(true, Default::default()).unwrap();
        (ws, page, sub, db)
    }

    #[test]
    fn pack_and_unpack_roundtrip() {
        let a = tmp();
        let (_ws, page, _sub, _db) = sample(&a);
        let pws = a.join("out").join("x.pws");
        pack_workspace(&a, &pws, "Prueba").unwrap();
        let m = read_manifest(&pws).unwrap();
        assert_eq!(m.kind, "workspace");
        assert!(m.pages >= 2 && m.databases >= 1 && m.assets >= 1);
        // Segundo empaquetado (incremental) sigue siendo válido.
        pack_workspace(&a, &pws, "Prueba").unwrap();
        let b = tmp();
        unpack(&pws, &b).unwrap();
        let ws2 = Workspace::open(b.clone());
        assert_eq!(ws2.notes[&page].title, "Informe");
        assert_eq!(
            fs::read(b.join("assets/files/123/doc.pdf")).unwrap(),
            b"%PDF-demo"
        );
        let _ = fs::remove_dir_all(a);
        let _ = fs::remove_dir_all(b);
    }

    #[test]
    fn bundle_import_remaps_ids_and_keeps_links() {
        let a = tmp();
        let (ws, page, sub, db) = sample(&a);
        let bundle = a.join("share.pws");
        export_bundle(&ws, &[page], &bundle, "Informe").unwrap();
        let m = read_manifest(&bundle).unwrap();
        assert_eq!(
            (m.kind.as_str(), m.pages, m.databases, m.assets),
            ("bundle", 2, 1, 1)
        );

        let b = tmp();
        let mut other = Workspace::open(b.clone());
        let before = other.notes.len();
        let r = import_bundle(&mut other, &bundle).unwrap();
        assert_eq!((r.pages, r.databases, r.assets), (2, 1, 1));
        assert_eq!(other.notes.len(), before + 2);
        let imp = other
            .notes
            .values()
            .find(|n| n.title == "Informe")
            .expect("página importada");
        assert_ne!(imp.id, page, "id nuevo");
        assert!(other.root_order.contains(&imp.id));
        let imp_id = imp.id;
        let child_id = other.notes.values().find(|n| n.title == "Sub").unwrap().id;
        let child = other.notes.values().find(|n| n.title == "Sub").unwrap();
        assert_eq!(child.parent, Some(imp_id));
        assert_ne!(child_id, sub);
        let text = imp.blocks.last().unwrap().text.clone();
        assert!(text.contains(&format!("pulsar:note/{child_id}")), "{text}");
        assert!(
            text.contains("1234567890123456"),
            "no toca números que no son ids"
        );
        let dbid = imp.blocks.iter().find_map(|b| b.target).unwrap();
        assert_ne!(dbid, db);
        assert!(other.databases.contains_key(&dbid));
        assert!(b.join("assets/files/123/doc.pdf").exists());
        // Persistencia tras importar.
        other.flush(true, Default::default()).unwrap();
        let again = Workspace::open(b.clone());
        assert!(again.notes.contains_key(&imp_id));
        let _ = fs::remove_dir_all(a);
        let _ = fs::remove_dir_all(b);
    }

    #[test]
    fn rejects_invalid_files_and_unsafe_paths() {
        let d = tmp();
        let bad = d.join("bad.pws");
        fs::write(&bad, b"no soy un zip").unwrap();
        assert!(read_manifest(&bad).is_err());
        assert_eq!(file_name("../evil.json"), None);
        assert_eq!(file_name("assets/../../evil"), None);
        assert_eq!(file_name("pages/1.pwp").as_deref(), Some("notes/1.json"));
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn external_pws_change_is_unpacked_with_backup() {
        let a = tmp();
        let (_ws, page, _s, _d) = sample(&a);
        let pws = a.join("sync").join("w.pws");
        let mut s = Syncer::open(&a, &pws);
        s.flush_now().unwrap();
        // Otro equipo cambia el título y reemplaza el archivo.
        let other = tmp();
        unpack(&pws, &other).unwrap();
        let mut ws = Workspace::open(other.clone());
        ws.notes.get_mut(&page).unwrap().title = "Cambiado fuera".into();
        ws.touch_note(page);
        ws.flush(true, Default::default()).unwrap();
        std::thread::sleep(Duration::from_millis(30));
        pack_workspace(&other, &pws, "x").unwrap();
        let _ = Syncer::open(&a, &pws);
        let reopened = Workspace::open(a.clone());
        assert_eq!(reopened.notes[&page].title, "Cambiado fuera");
        assert!(
            fs::read_dir(&a)
                .unwrap()
                .flatten()
                .any(|e| e.file_name().to_string_lossy().starts_with("backup-"))
        );
        let _ = fs::remove_dir_all(a);
        let _ = fs::remove_dir_all(other);
    }
}
