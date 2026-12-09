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

/// Una página del índice del manifiesto (para mostrar qué contiene un bundle sin abrirlo).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct PageInfo {
    pub id: Id,
    pub title: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub parent: Option<Id>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Manifest {
    pub format: String,
    pub version: u32,
    /// `workspace` (todo el espacio), `bundle` (páginas para compartir) o `template` (plantilla).
    pub kind: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub icon: String,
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
    /// Las entradas están cifradas con contraseña (AES-256); el manifiesto no.
    #[serde(default)]
    pub encrypted: bool,
    /// Páginas incluidas (vacío si está cifrado).
    #[serde(default)]
    pub index: Vec<PageInfo>,
    /// SHA-256 de cada entrada (en bundles sin cifrar) para detectar archivos dañados o alterados.
    #[serde(default)]
    pub checksums: BTreeMap<String, String>,
    /// Hay una miniatura (`thumbnail.png`).
    #[serde(default)]
    pub thumbnail: bool,
    /// Firma digital del autor (solo en bundles sin cifrar).
    #[serde(default)]
    pub signature: Option<Signature>,
}

/// Firma Ed25519 del manifiesto (que a su vez incluye las sumas de todas las entradas).
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Signature {
    pub author: String,
    /// Clave pública (hex).
    pub public_key: String,
    /// Firma (hex).
    pub sig: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SignStatus {
    Unsigned,
    /// Firma correcta: (autor, huella).
    Valid(String, String),
    Invalid,
}

/// Texto que se firma: tipo, título, fecha y la suma de cada entrada, en orden.
fn signed_payload(m: &Manifest) -> Vec<u8> {
    let mut t = format!("pulsar-pws-1\n{}\n{}\n{}\n", m.kind, m.title, m.created);
    for (k, v) in &m.checksums {
        t.push_str(&format!("{k}={v}\n"));
    }
    t.into_bytes()
}

pub fn signature_status(m: &Manifest) -> SignStatus {
    match &m.signature {
        None => SignStatus::Unsigned,
        Some(sig) => {
            if !m.encrypted
                && !m.checksums.is_empty()
                && crate::signing::verify(&sig.public_key, &signed_payload(m), &sig.sig)
            {
                SignStatus::Valid(
                    sig.author.clone(),
                    crate::signing::fingerprint_of(&sig.public_key),
                )
            } else {
                SignStatus::Invalid
            }
        }
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct ImportReport {
    /// Primera página de primer nivel importada (para abrirla).
    pub first: Option<Id>,
    pub pages: usize,
    pub databases: usize,
    pub assets: usize,
}

#[derive(Debug, Clone)]
pub enum PwsError {
    NeedsPassword,
    BadPassword,
    /// El contenido no coincide con sus sumas de verificación.
    Altered(String),
    Other(String),
}

impl std::fmt::Display for PwsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PwsError::NeedsPassword => write!(f, "el archivo está protegido con contraseña"),
            PwsError::BadPassword => write!(f, "contraseña incorrecta"),
            PwsError::Altered(n) => write!(f, "el archivo está dañado o alterado ({n})"),
            PwsError::Other(e) => write!(f, "{e}"),
        }
    }
}

impl From<String> for PwsError {
    fn from(s: String) -> Self {
        PwsError::Other(s)
    }
}

impl From<io::Error> for PwsError {
    fn from(e: io::Error) -> Self {
        PwsError::Other(e.to_string())
    }
}

#[derive(Clone, Debug, Default)]
pub struct ExportOpts {
    pub password: Option<String>,
    /// `bundle` o `template`.
    pub kind: String,
    pub description: String,
    /// Firmar el archivo con esta identidad (no se combina con la contraseña).
    pub sign: Option<crate::signing::Identity>,
    /// Miniatura PNG (no se incluye si hay contraseña).
    pub thumbnail: Option<Vec<u8>>,
}

#[derive(Clone, Debug, Default)]
pub struct ImportOpts {
    pub password: Option<String>,
    /// Si se indica, solo estas páginas (con sus subpáginas); ids tal como vienen en el archivo.
    pub only: Option<HashSet<Id>>,
}

/// Resultado de fusionar un `.pws` modificado desde fuera con la carpeta de trabajo.
#[derive(Debug, Default, Clone, Copy)]
pub struct MergeReport {
    pub updated: usize,
    pub added: usize,
    pub conflicts: usize,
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
        ..Default::default()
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

fn sha_hex(data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let d = Sha256::digest(data);
    d.iter().map(|b| format!("{b:02x}")).collect()
}

/// Exporta las páginas `ids` (con sus subpáginas), las bases de datos que usan y los adjuntos
/// que referencian a un archivo `.pws` listo para compartir (opcionalmente con contraseña).
pub fn export_bundle(
    ws: &Workspace,
    ids: &[Id],
    out: &Path,
    title: &str,
    opts: &ExportOpts,
) -> io::Result<()> {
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
    let mut index: Vec<PageInfo> = Vec::new();
    for id in &notes {
        let Some(n) = ws.notes.get(id) else { continue };
        if n.trashed {
            continue;
        }
        for b in &n.blocks {
            if let Some(t) = b.target
                && ws.databases.contains_key(&t)
                && !dbs.contains(&t)
            {
                dbs.push(t);
            }
        }
        index.push(PageInfo {
            id: *id,
            title: n.display_title().to_string(),
            icon: n.icon.clone(),
            parent: n.parent.filter(|p| notes.contains(p)),
        });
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
    let encrypted = opts.password.as_deref().is_some_and(|p| !p.is_empty());
    let mut checksums = BTreeMap::new();
    if !encrypted {
        for (name, text) in &docs {
            checksums.insert(name.clone(), sha_hex(text.as_bytes()));
        }
        for (name, path) in &assets {
            checksums.insert(name.clone(), sha_hex(&fs::read(path)?));
        }
    }
    let thumb = opts.thumbnail.as_ref().filter(|_| !encrypted);
    if let Some(t) = thumb {
        checksums.insert("thumbnail.png".into(), sha_hex(t));
    }
    let first = index.iter().find(|p| p.parent.is_none());
    let mut manifest = Manifest {
        format: "pws".into(),
        version: FORMAT_VERSION,
        kind: if opts.kind.is_empty() {
            "bundle".into()
        } else {
            opts.kind.clone()
        },
        title: title.into(),
        description: opts.description.clone(),
        icon: first.map(|p| p.icon.clone()).unwrap_or_default(),
        app: format!("Pulsar {}", env!("CARGO_PKG_VERSION")),
        created: now_ms(),
        pages: notes.len(),
        databases: dbs.len(),
        assets: assets.len(),
        encrypted,
        index: if encrypted { Vec::new() } else { index },
        checksums,
        thumbnail: thumb.is_some(),
        signature: None,
    };
    if let Some(id) = opts.sign.as_ref().filter(|_| !encrypted) {
        manifest.signature = Some(Signature {
            author: id.name.clone(),
            public_key: id.public_hex(),
            sig: id.sign(&signed_payload(&manifest)),
        });
    }
    let tmp = out.with_extension("pws.tmp");
    let mut zw = ZipWriter::new(fs::File::create(&tmp)?);
    let plain = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    zw.start_file("manifest.json", plain).map_err(err)?;
    zw.write_all(&serde_json::to_vec_pretty(&manifest).map_err(err)?)?;
    if let Some(t) = thumb {
        zw.start_file(
            "thumbnail.png",
            SimpleFileOptions::default().compression_method(CompressionMethod::Stored),
        )
        .map_err(err)?;
        zw.write_all(t)?;
    }
    let pw = opts.password.clone().unwrap_or_default();
    let entry_opts = |method: CompressionMethod| {
        let o = SimpleFileOptions::default().compression_method(method);
        if encrypted {
            o.with_aes_encryption(zip::AesMode::Aes256, &pw)
        } else {
            o
        }
    };
    for (name, text) in &docs {
        zw.start_file(name, entry_opts(CompressionMethod::Deflated))
            .map_err(err)?;
        zw.write_all(text.as_bytes())?;
    }
    for (name, path) in &assets {
        zw.start_file(name, entry_opts(method_for(name)))
            .map_err(err)?;
        zw.write_all(&fs::read(path)?)?;
    }
    zw.finish().map_err(err)?;
    fs::rename(&tmp, out)
}

/// Lee una entrada (descifrándola si hace falta).
fn read_entry(
    z: &mut ZipArchive<fs::File>,
    i: usize,
    password: Option<&str>,
) -> Result<Vec<u8>, PwsError> {
    let mut buf = Vec::new();
    let r = match password {
        Some(p) => z.by_index_decrypt(i, p.as_bytes()),
        None => z.by_index(i),
    };
    let mut e = r.map_err(|e| match e {
        zip::result::ZipError::InvalidPassword => PwsError::BadPassword,
        e => PwsError::Other(e.to_string()),
    })?;
    // Con contraseña errónea los datos descifrados fallan la autenticación al leerlos.
    e.read_to_end(&mut buf).map_err(|_| {
        if password.is_some() {
            PwsError::BadPassword
        } else {
            PwsError::Other("no se pudo leer el archivo".into())
        }
    })?;
    Ok(buf)
}

fn entry_list(z: &mut ZipArchive<fs::File>) -> Vec<(usize, String)> {
    let mut v = Vec::new();
    for i in 0..z.len() {
        if let Ok(e) = z.by_index_raw(i) {
            let name = e.name().map(|c| c.into_owned()).unwrap_or_default();
            if file_name(&name).is_some() && !e.is_dir() {
                v.push((i, name));
            }
        }
    }
    v
}

/// Miniatura PNG de un `.pws` (si la tiene y no está alterada).
pub fn read_thumbnail(path: &Path) -> Option<Vec<u8>> {
    let m = read_manifest(path).ok()?;
    if !m.thumbnail || m.encrypted {
        return None;
    }
    let mut z = ZipArchive::new(fs::File::open(path).ok()?).ok()?;
    let mut e = z.by_name("thumbnail.png").ok()?;
    let mut b = Vec::new();
    e.read_to_end(&mut b).ok()?;
    match m.checksums.get("thumbnail.png") {
        Some(h) if *h != sha_hex(&b) => None,
        _ => Some(b),
    }
}

/// Contenido de un `.pws` para mostrarlo antes de importar. Si está cifrado hace falta la
/// contraseña para ver las páginas.
pub fn preview(path: &Path, password: Option<&str>) -> Result<Manifest, PwsError> {
    let mut m = read_manifest(path)?;
    if m.encrypted && password.is_none() {
        return Err(PwsError::NeedsPassword);
    }
    if m.index.is_empty() && m.pages > 0 {
        let mut z = ZipArchive::new(fs::File::open(path)?).map_err(|e| e.to_string())?;
        for (i, name) in entry_list(&mut z) {
            if name.starts_with("pages/") {
                let bytes = read_entry(&mut z, i, password)?;
                if let Ok(n) = serde_json::from_slice::<Note>(&bytes) {
                    m.index.push(PageInfo {
                        id: n.id,
                        title: n.display_title().to_string(),
                        icon: n.icon.clone(),
                        parent: n.parent,
                    });
                }
            }
        }
    }
    Ok(m)
}

/// Importa un `.pws` (espacio completo, bundle o plantilla) dentro del espacio actual. Las
/// páginas y bases de datos reciben ids nuevos (los enlaces entre ellas se conservan); las
/// páginas de primer nivel quedan al final de la raíz.
pub fn import_bundle(
    ws: &mut Workspace,
    path: &Path,
    opts: &ImportOpts,
) -> Result<ImportReport, PwsError> {
    let m = read_manifest(path)?;
    let pw = opts.password.as_deref();
    if m.encrypted && pw.is_none() {
        return Err(PwsError::NeedsPassword);
    }
    if signature_status(&m) == SignStatus::Invalid {
        return Err(PwsError::Altered("firma no válida".into()));
    }
    let mut z = ZipArchive::new(fs::File::open(path)?).map_err(|e| e.to_string())?;
    let entries = entry_list(&mut z);
    let check = !m.encrypted && !m.checksums.is_empty();
    let verify = |name: &str, data: &[u8]| -> Result<(), PwsError> {
        if check && m.checksums.get(name).is_some_and(|h| *h != sha_hex(data)) {
            return Err(PwsError::Altered(name.to_string()));
        }
        Ok(())
    };
    let mut pages: Vec<(Note, String)> = Vec::new();
    let mut dbs: Vec<(Id, String)> = Vec::new();
    let mut asset_idx: Vec<(usize, String)> = Vec::new();
    for (i, name) in &entries {
        if name.starts_with("pages/") || name.starts_with("databases/") {
            let bytes = read_entry(&mut z, *i, pw)?;
            verify(name, &bytes)?;
            let text = String::from_utf8(bytes).map_err(|e| e.to_string())?;
            if name.starts_with("pages/") {
                let n: Note = serde_json::from_str(&text).map_err(|e| e.to_string())?;
                pages.push((n, text));
            } else {
                let v: serde_json::Value =
                    serde_json::from_str(&text).map_err(|e| e.to_string())?;
                let id = v.get("id").and_then(|x| x.as_u64()).unwrap_or(0);
                dbs.push((id, text));
            }
        } else if name.starts_with("assets/") {
            asset_idx.push((*i, name.clone()));
        }
    }
    // Selección de páginas (y sus subpáginas).
    if let Some(only) = &opts.only {
        pages.retain(|(n, _)| only.contains(&n.id));
        // Solo las bases de datos que usan las páginas elegidas (y las relacionadas con ellas).
        let mut text: String = pages.iter().map(|(_, t)| t.as_str()).collect();
        let mut kept: HashSet<Id> = HashSet::new();
        loop {
            let before = kept.len();
            for (id, t) in &dbs {
                if !kept.contains(id)
                    && digit_runs(&text)
                        .iter()
                        .any(|(a, b)| text[*a..*b] == id.to_string())
                {
                    kept.insert(*id);
                    text.push_str(t);
                }
            }
            if kept.len() == before {
                break;
            }
        }
        dbs.retain(|(id, _)| kept.contains(id));
    }
    let mut ids = HashSet::new();
    for t in pages
        .iter()
        .map(|(_, t)| t)
        .chain(dbs.iter().map(|(_, t)| t))
    {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(t) {
            collect_ids(&v, &mut ids);
        }
    }
    let map: HashMap<u64, u64> = ids.into_iter().map(|id| (id, new_id())).collect();
    let mut new_notes: Vec<Note> = Vec::new();
    for (_, t) in &pages {
        let n: Note = serde_json::from_str(&remap_text(t, &map)).map_err(|e| e.to_string())?;
        if !n.trashed {
            new_notes.push(n);
        }
    }
    let mut new_dbs: Vec<Database> = Vec::new();
    for (_, t) in &dbs {
        let d: Database = serde_json::from_str(&remap_text(t, &map)).map_err(|e| e.to_string())?;
        new_dbs.push(d);
    }
    // Adjuntos: primero se comprueban todos, luego se copian.
    let mut staged: Vec<(PathBuf, Vec<u8>)> = Vec::new();
    for (i, name) in &asset_idx {
        let Some(rel) = file_name(name) else { continue };
        let dest = ws.root.join(&rel);
        if dest.exists() {
            continue;
        }
        let bytes = read_entry(&mut z, *i, pw)?;
        verify(name, &bytes)?;
        staged.push((dest, bytes));
    }
    let present: HashSet<Id> = new_notes.iter().map(|n| n.id).collect();
    let first = new_notes
        .iter()
        .find(|n| n.parent.is_none_or(|p| !present.contains(&p)))
        .map(|n| n.id);
    let report = ImportReport {
        first,
        pages: new_notes.len(),
        databases: new_dbs.len(),
        assets: staged.len(),
    };
    for (dest, bytes) in staged {
        if let Some(d) = dest.parent() {
            fs::create_dir_all(d)?;
        }
        fs::write(dest, bytes)?;
    }
    ws.insert_imported(new_notes, new_dbs);
    Ok(report)
}

/// Carpeta donde se guardan las plantillas (`Documentos\Pulsar\Plantillas`).
pub fn templates_dir() -> PathBuf {
    default_path()
        .parent()
        .map(|p| p.join("Plantillas"))
        .unwrap_or_else(|| PathBuf::from("Plantillas"))
}

/// Plantillas disponibles en una carpeta.
pub fn list_templates(dir: &Path) -> Vec<(PathBuf, Manifest)> {
    let mut v = Vec::new();
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) == Some(EXT)
                && let Ok(m) = read_manifest(&p)
            {
                v.push((p, m));
            }
        }
    }
    v.sort_by(|a, b| a.1.title.to_lowercase().cmp(&b.1.title.to_lowercase()));
    v
}

/// Fusiona un `.pws` modificado desde fuera con la carpeta de trabajo, entrada por entrada:
/// lo que solo cambió fuera se toma; lo que solo cambió aquí se conserva; si cambió en los
/// dos lados gana lo local y la versión externa se guarda como una copia «(conflicto)».
pub fn merge_external(root: &Path, pws: &Path) -> io::Result<MergeReport> {
    let idx = read_index(root);
    let mut z = ZipArchive::new(fs::File::open(pws)?).map_err(err)?;
    let mut rep = MergeReport::default();
    let mut remote: HashSet<String> = HashSet::new();
    for i in 0..z.len() {
        let name = {
            let e = z.by_index_raw(i).map_err(err)?;
            e.name().map(|c| c.into_owned()).unwrap_or_default()
        };
        let Some(rel) = file_name(&name) else {
            continue;
        };
        remote.insert(name.clone());
        let local = root.join(&rel);
        let is_asset = rel.starts_with("assets/");
        if !local.exists() {
            // Si se borró aquí desde el último guardado, se respeta el borrado.
            if idx.files.contains_key(&name) {
                continue;
            }
            extract_to(&mut z, i, &local)?;
            rep.added += 1;
            continue;
        }
        if is_asset {
            continue;
        }
        let remote_crc = z.by_index_raw(i).map_err(err)?.crc32();
        let local_bytes = fs::read(&local)?;
        if crc32fast::hash(&local_bytes) == remote_crc {
            continue;
        }
        let local_changed = idx.files.get(&name) != file_stamp(&local).as_ref();
        if !local_changed {
            extract_to(&mut z, i, &local)?;
            rep.updated += 1;
        } else if rel != "workspace.json" {
            let mut bytes = Vec::new();
            z.by_index(i).map_err(err)?.read_to_end(&mut bytes)?;
            if write_conflict_copy(root, &rel, &bytes).is_ok() {
                rep.conflicts += 1;
            }
        }
    }
    // Borrado externo: se quita lo que no cambió aquí.
    for (name, stamp) in &idx.files {
        if remote.contains(name) || name.starts_with("assets/") {
            continue;
        }
        if let Some(rel) = file_name(name) {
            let local = root.join(&rel);
            if file_stamp(&local).as_ref() == Some(stamp) {
                let _ = fs::remove_file(local);
                rep.updated += 1;
            }
        }
    }
    Ok(rep)
}

fn extract_to(z: &mut ZipArchive<fs::File>, i: usize, dest: &Path) -> io::Result<()> {
    if let Some(d) = dest.parent() {
        fs::create_dir_all(d)?;
    }
    let mut e = z.by_index(i).map_err(err)?;
    let mut out = fs::File::create(dest)?;
    io::copy(&mut e, &mut out)?;
    Ok(())
}

/// Guarda la versión externa de una página o base de datos como un elemento nuevo.
fn write_conflict_copy(root: &Path, rel: &str, bytes: &[u8]) -> io::Result<()> {
    let text = String::from_utf8_lossy(bytes).into_owned();
    let mut v: serde_json::Value = serde_json::from_str(&text).map_err(err)?;
    let mut ids = HashSet::new();
    collect_ids(&v, &mut ids);
    let map: HashMap<u64, u64> = ids.into_iter().map(|id| (id, new_id())).collect();
    v = serde_json::from_str(&remap_text(&text, &map)).map_err(err)?;
    let new = v
        .get("id")
        .and_then(|x| x.as_u64())
        .ok_or_else(|| err("sin id"))?;
    if let Some(o) = v.as_object_mut() {
        for key in ["title", "name"] {
            if let Some(t) = o.get_mut(key)
                && let Some(s) = t.as_str()
            {
                *t = serde_json::Value::String(format!("{s} (conflicto)"));
            }
        }
        if rel.starts_with("notes/") {
            o.insert("parent".into(), serde_json::Value::Null);
            o.insert("children".into(), serde_json::json!([]));
        }
    }
    let dir = if rel.starts_with("notes/") {
        "notes"
    } else {
        "databases"
    };
    fs::write(
        root.join(dir).join(format!("{new}.json")),
        serde_json::to_vec(&v).map_err(err)?,
    )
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
    /// Resultado de la fusión hecha al abrir (si el `.pws` había cambiado fuera).
    pub merged: Option<MergeReport>,
}

impl Syncer {
    /// Al abrir: si el `.pws` cambió desde fuera (p. ej. una copia sincronizada desde otro
    /// equipo), se fusiona con la carpeta de trabajo (ver `merge_external`).
    pub fn open(root: &Path, path: &Path) -> Syncer {
        let idx = read_index(root);
        let mut merged = None;
        if path.exists() && idx.pws.is_some() && idx.pws != file_stamp(path) {
            match merge_external(root, path) {
                Ok(r) => merged = Some(r),
                Err(e) => eprintln!("No se pudo fusionar {}: {e}", path.display()),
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
            packed_at: if path.exists() && merged.is_none() {
                idx.packed_at
            } else {
                0
            },
            merged,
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
        export_bundle(&ws, &[page], &bundle, "Informe", &ExportOpts::default()).unwrap();
        let m = read_manifest(&bundle).unwrap();
        assert_eq!(
            (m.kind.as_str(), m.pages, m.databases, m.assets),
            ("bundle", 2, 1, 1)
        );

        let b = tmp();
        let mut other = Workspace::open(b.clone());
        let before = other.notes.len();
        let r = import_bundle(&mut other, &bundle, &ImportOpts::default()).unwrap();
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
    fn external_change_is_merged_and_conflicts_keep_both() {
        let a = tmp();
        let (_ws, page, sub, _d) = sample(&a);
        let pws = a.join("sync").join("w.pws");
        let mut s = Syncer::open(&a, &pws);
        s.flush_now().unwrap();
        // Otro equipo cambia el título de `page` y de `sub`, y reemplaza el archivo.
        let other = tmp();
        unpack(&pws, &other).unwrap();
        let mut ws = Workspace::open(other.clone());
        ws.notes.get_mut(&page).unwrap().title = "Cambiado fuera".into();
        ws.notes.get_mut(&sub).unwrap().title = "Sub fuera".into();
        ws.touch_note(page);
        ws.touch_note(sub);
        ws.flush(true, Default::default()).unwrap();
        std::thread::sleep(Duration::from_millis(30));
        pack_workspace(&other, &pws, "x").unwrap();
        // Aquí solo se cambia `sub` (conflicto) y `page` queda sin tocar (se toma lo externo).
        std::thread::sleep(Duration::from_millis(30));
        let f = a.join("notes").join(format!("{sub}.json"));
        let t = fs::read_to_string(&f)
            .unwrap()
            .replace("\"Sub\"", "\"Sub local\"");
        fs::write(&f, t).unwrap();
        let s2 = Syncer::open(&a, &pws);
        let m = s2.merged.expect("fusión");
        assert_eq!(m.conflicts, 1, "{m:?}");
        let reopened = Workspace::open(a.clone());
        assert_eq!(reopened.notes[&page].title, "Cambiado fuera");
        assert_eq!(reopened.notes[&sub].title, "Sub local", "gana lo local");
        assert!(
            reopened
                .notes
                .values()
                .any(|n| n.title == "Sub fuera (conflicto)"),
            "copia de conflicto"
        );
        let _ = fs::remove_dir_all(a);
        let _ = fs::remove_dir_all(other);
    }

    #[test]
    fn password_protected_bundle() {
        let a = tmp();
        let (ws, page, _s, _d) = sample(&a);
        let f = a.join("secret.pws");
        let opts = ExportOpts {
            password: Some("clave-123".into()),
            ..Default::default()
        };
        export_bundle(&ws, &[page], &f, "Secreto", &opts).unwrap();
        let m = read_manifest(&f).unwrap();
        assert!(m.encrypted && m.index.is_empty());
        let raw = fs::read(&f).unwrap();
        assert!(
            !raw.windows(7).any(|w| w == b"Informe"),
            "el contenido no va en claro"
        );
        assert!(matches!(preview(&f, None), Err(PwsError::NeedsPassword)));
        let b = tmp();
        let mut other = Workspace::open(b.clone());
        let r = import_bundle(&mut other, &f, &ImportOpts::default());
        assert!(matches!(r, Err(PwsError::NeedsPassword)));
        let bad = ImportOpts {
            password: Some("otra".into()),
            ..Default::default()
        };
        assert!(matches!(
            import_bundle(&mut other, &f, &bad),
            Err(PwsError::BadPassword)
        ));
        let good = ImportOpts {
            password: Some("clave-123".into()),
            ..Default::default()
        };
        let pv = preview(&f, Some("clave-123")).unwrap();
        assert!(pv.index.iter().any(|p| p.title == "Informe"));
        let r = import_bundle(&mut other, &f, &good).unwrap();
        assert_eq!(r.pages, 2);
        let _ = fs::remove_dir_all(a);
        let _ = fs::remove_dir_all(b);
    }

    #[test]
    fn selection_checksums_and_templates() {
        let a = tmp();
        let (ws, page, sub, _d) = sample(&a);
        let f = a.join("t").join("plantilla.pws");
        let opts = ExportOpts {
            kind: "template".into(),
            description: "Para informes".into(),
            ..Default::default()
        };
        export_bundle(&ws, &[page], &f, "Plantilla informe", &opts).unwrap();
        let m = read_manifest(&f).unwrap();
        assert_eq!(
            (m.kind.as_str(), m.description.as_str()),
            ("template", "Para informes")
        );
        assert_eq!(m.index.len(), 2);
        assert!(m.checksums.len() >= 4);
        let list = list_templates(&a.join("t"));
        assert_eq!(list.len(), 1);
        // Solo la subpágina (sin su padre ni la base de datos que usa el padre).
        let b = tmp();
        let mut other = Workspace::open(b.clone());
        let only = ImportOpts {
            only: Some([sub].into_iter().collect()),
            ..Default::default()
        };
        let r = import_bundle(&mut other, &f, &only).unwrap();
        assert_eq!((r.pages, r.databases), (1, 0));
        assert!(other.notes.values().any(|n| n.title == "Sub"));
        assert!(!other.notes.values().any(|n| n.title == "Informe"));
        // Un archivo alterado se rechaza.
        let tampered = a.join("t").join("alterado.pws");
        {
            let mut zr = ZipArchive::new(fs::File::open(&f).unwrap()).unwrap();
            let mut zw = ZipWriter::new(fs::File::create(&tampered).unwrap());
            for i in 0..zr.len() {
                let mut e = zr.by_index(i).unwrap();
                let name = e.name().unwrap().into_owned();
                let mut data = Vec::new();
                e.read_to_end(&mut data).unwrap();
                if name.starts_with("pages/") {
                    data = String::from_utf8(data)
                        .unwrap()
                        .replace("Informe", "Hackeado")
                        .into_bytes();
                }
                zw.start_file(&name, SimpleFileOptions::default()).unwrap();
                zw.write_all(&data).unwrap();
            }
            zw.finish().unwrap();
        }
        let b2 = tmp();
        let mut w2 = Workspace::open(b2.clone());
        let r = import_bundle(&mut w2, &tampered, &ImportOpts::default());
        assert!(matches!(r, Err(PwsError::Altered(_))), "{r:?}");
        for d in [a, b, b2] {
            let _ = fs::remove_dir_all(d);
        }
    }

    #[test]
    fn signed_bundle_and_thumbnail() {
        let a = tmp();
        let (ws, page, _s, _d) = sample(&a);
        let me = crate::signing::Identity::load_or_create(&a.join("id"));
        let f = a.join("firmado.pws");
        let opts = ExportOpts {
            sign: Some(me.clone()),
            thumbnail: Some(b"\x89PNG-demo".to_vec()),
            ..Default::default()
        };
        export_bundle(&ws, &[page], &f, "Firmado", &opts).unwrap();
        let m = read_manifest(&f).unwrap();
        assert!(m.thumbnail);
        assert_eq!(read_thumbnail(&f).unwrap(), b"\x89PNG-demo");
        match signature_status(&m) {
            SignStatus::Valid(author, fp) => {
                assert_eq!(author, me.name);
                assert_eq!(fp, me.fingerprint());
            }
            other => panic!("{other:?}"),
        }
        // Cambiar el título del manifiesto invalida la firma.
        let mut forged = m.clone();
        forged.title = "Otro".into();
        assert_eq!(signature_status(&forged), SignStatus::Invalid);
        // Cambiar una suma (para esconder una alteración) también.
        let mut forged = m.clone();
        let k = forged.checksums.keys().next().unwrap().clone();
        forged.checksums.insert(k, "00".into());
        assert_eq!(signature_status(&forged), SignStatus::Invalid);
        // Sin firma.
        let g = a.join("sin.pws");
        export_bundle(&ws, &[page], &g, "Sin", &ExportOpts::default()).unwrap();
        assert_eq!(
            signature_status(&read_manifest(&g).unwrap()),
            SignStatus::Unsigned
        );
        // Con contraseña no se firma ni lleva miniatura.
        let h = a.join("cif.pws");
        let o = ExportOpts {
            password: Some("x".into()),
            ..opts.clone()
        };
        export_bundle(&ws, &[page], &h, "Cif", &o).unwrap();
        let hm = read_manifest(&h).unwrap();
        assert!(hm.signature.is_none() && !hm.thumbnail);
        // Una firma válida permite importar.
        let b = tmp();
        let mut other = Workspace::open(b.clone());
        import_bundle(&mut other, &f, &ImportOpts::default()).unwrap();
        for d in [a, b] {
            let _ = fs::remove_dir_all(d);
        }
    }
}
