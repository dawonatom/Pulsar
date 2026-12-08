//! Editor de bloques nativo. Cada bloque es un campo de texto propio; el documento es
//! una lista plana con profundidad. Teclado, menú "/", arrastrar y soltar y formato en línea.

use crate::database::{self, DbUi};
use crate::i18n::tr;
use crate::icons;
use crate::markdown;
use crate::theme::{self, pal};
use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontId, Key, Modifiers, Rect, RichText, Sense, Shape,
    Stroke, Ui, Vec2,
    text::{CCursor, CCursorRange},
};
use pulsar_core::{Block, BlockKind, ButtonCfg, Database, Id, Note};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

mod blocks;
mod keys;
mod links;
mod menus;
mod selection;
use self::blocks::*;
use self::keys::*;
use self::links::*;
use self::menus::*;
use self::selection::*;

pub enum Action {
    OpenNote(Id),
    OpenDb(Id),
    NewSubpage(Id),
    NewDatabase(Id),
    PickImage(Id),
    /// Pulsar el botón del bloque / abrir su configuración.
    RunButton(Id),
    EditButton(Id),
}

#[derive(Default)]
pub struct EditorState {
    pub pending_focus: Option<(Id, usize)>,
    slash_sel: usize,
    slash_dismissed: Option<(Id, String)>,
    rows: Option<(Id, usize, usize)>,
    /// Bloques seleccionados enteros (con el rectángulo o arrastrando entre bloques).
    pub sel: Vec<Id>,
    /// Inicio del rectángulo de selección, relativo a la esquina del editor (así
    /// sigue en su sitio aunque la página se desplace).
    marquee: Option<Vec2>,
    /// Bloque de texto donde empezó el arrastre del ratón.
    text_drag: Option<Id>,
    /// El arrastre salió de su bloque: ahora se seleccionan bloques enteros.
    multi: bool,
    /// Menú "Pegar como" tras pegar una dirección web en un bloque de texto.
    paste_link: Option<PasteLink>,
    /// Menú "/" dibujado el fotograma anterior: bloque y rectángulo. Pulsar con el ratón
    /// sobre el menú le quita el foco al texto (y con él el menú); se le devuelve mientras
    /// el botón sigue pulsado para que el clic llegue a soltarse sobre el elemento.
    slash_rect: Option<(Id, Rect)>,
}

/// Una URL recién pegada: dónde está (en caracteres) y dónde abrir el menú.
#[derive(Clone)]
struct PasteLink {
    block: Id,
    url: String,
    start: usize,
    /// Posición del menú relativa a la esquina del editor.
    at: Vec2,
}

/// Vista previa de una página enlazada (tarjeta al pasar el cursor por encima).
pub struct Preview {
    pub icon: String,
    pub title: String,
    pub path: String,
    pub cover: Option<pulsar_core::Cover>,
    pub lines: Vec<String>,
}

pub struct Env<'a> {
    pub titles: &'a HashMap<Id, (String, String)>,
    pub previews: &'a HashMap<Id, Preview>,
    pub databases: &'a mut BTreeMap<Id, Database>,
    pub db_ui: &'a mut DbUi,
    pub changed_dbs: Vec<Id>,
    pub asset_dir: &'a Path,
    pub actions: Vec<Action>,
}

#[derive(Clone)]
enum Cmd {
    Kind(BlockKind),
    NewPage,
    NewDb,
    LinkDb(Id),
    /// Enlace dentro del texto a una página o base de datos (`[título](pulsar:…)`).
    LinkTo(String),
    /// Abre el selector de página o base de datos dentro del menú `/`.
    LinkMenu,
    Image,
    Columns(u8),
    Equation,
    Button,
    /// Tablero: 0 = frame vacío, 1 = mapa mental.
    Board(u8),
}

struct SlashItem {
    icon: egui::ImageSource<'static>,
    group: &'static str,
    label: String,
    desc: String,
    badge: &'static str,
    keys: &'static str,
    cmd: Cmd,
}

enum RowOp {
    Delete(usize),
    /// Color del texto y/o del fondo (`None` = no tocar).
    Color(usize, Option<u8>, Option<u8>),
    Duplicate(usize),
    Move(usize, bool),
    TurnInto(usize, BlockKind),
    InsertSlash(usize),
    Slash(usize, Cmd),
    DividerFrom(usize),
    Uncolumn(usize),
    /// Clic en el espacio vacío bajo el último bloque `i` de una columna.
    ColTail(usize),
}

/// Dónde se suelta un bloque arrastrado.
#[derive(Clone, Copy, Debug, PartialEq)]
enum DropAt {
    Before(usize),
    After(usize),
    /// Al lado de un bloque (derecha = true): crea o amplía columnas.
    Side(usize, bool),
}

/// Rectángulo dibujado de un bloque, para calcular dónde se suelta.
struct Hit {
    i: usize,
    rect: Rect,
    /// Ancho de la columna del asa dentro de `rect` (0 en las columnas que no son la primera:
    /// allí el asa se dibuja fuera, sobre el hueco entre columnas).
    g: f32,
}

/// Estado compartido mientras se dibujan los bloques.
struct Rcx {
    /// Esquina del editor y URL pegada en este fotograma (si la hay).
    origin: egui::Pos2,
    pasted: Option<String>,
    base: f32,
    fam: egui::FontFamily,
    bfam: egui::FontFamily,
    locked: bool,
    dragging: Option<Id>,
    /// Ancho reservado a la izquierda del bloque que se está dibujando para el asa.
    gutter: f32,
    ops: Vec<RowOp>,
    hits: Vec<Hit>,
    changed: bool,
    slash: Option<(usize, String)>,
    cmds: Option<Vec<SlashItem>>,
    counters: [u32; 16],
}

const GUTTER: f32 = 46.0;
/// Espacio libre a la derecha de cada columna (salvo la última), donde va el divisor.
/// Espacio clicable bajo cada columna para seguir escribiendo en ella.
const COL_TAIL: f32 = 24.0;
/// El asa de las columnas siguientes a la primera se muestra sobre este hueco al pasar el ratón.
const COL_GAP: f32 = 32.0;

struct BlockDrag(Id);

pub fn tid(id: Id) -> egui::Id {
    egui::Id::new(("blk", id))
}

fn key(ctx: &egui::Context, k: Key, m: Modifiers) -> bool {
    ctx.input_mut(|i| i.modifiers.matches_exact(m) && i.consume_key(m, k))
}

fn byte_idx(s: &str, chars: usize) -> usize {
    s.char_indices()
        .nth(chars)
        .map(|(i, _)| i)
        .unwrap_or(s.len())
}

fn set_cursor(ctx: &egui::Context, id: Id, a: usize, b: usize) {
    let mut s = egui::TextEdit::load_state(ctx, tid(id)).unwrap_or_default();
    s.cursor
        .set_char_range(Some(CCursorRange::two(CCursor::new(a), CCursor::new(b))));
    s.store(ctx, tid(id));
}

fn subtree_end(blocks: &[Block], i: usize) -> usize {
    let d = blocks[i].depth;
    let mut j = i + 1;
    while j < blocks.len() && blocks[j].depth > d {
        j += 1;
    }
    j
}

fn move_range(blocks: &mut Vec<Block>, start: usize, end: usize, to: usize) {
    if to >= start && to <= end {
        return;
    }
    let seg: Vec<Block> = blocks.drain(start..end).collect();
    let to = if to > start { to - (end - start) } else { to };
    blocks.splice(to..to, seg);
}

fn visible_indices(blocks: &[Block]) -> Vec<usize> {
    let mut v = Vec::with_capacity(blocks.len());
    let mut hide: Option<u8> = None;
    for (i, b) in blocks.iter().enumerate() {
        if let Some(d) = hide {
            if b.depth > d {
                continue;
            }
            hide = None;
        }
        v.push(i);
        if b.kind == BlockKind::Toggle && !b.checked {
            hide = Some(b.depth);
        }
    }
    v
}

/// Icono Lucide de cada tipo de bloque.
fn kind_icon(k: BlockKind) -> egui::ImageSource<'static> {
    use BlockKind::*;
    match k {
        Paragraph => icons::pilcrow(),
        H1 => icons::h1(),
        H2 => icons::h2(),
        H3 => icons::h3(),
        Bullet => icons::list(),
        Numbered => icons::list_ordered(),
        Todo => icons::check_square(),
        Toggle => icons::toggle(),
        Quote => icons::quote(),
        Callout => icons::lightbulb(),
        Code => icons::code(),
        Divider => icons::minus(),
        Image => icons::image(),
        Page => icons::file_text(),
        Database => icons::database(),
        Embed => icons::link(),
        Board => icons::frame(),
        Equation => icons::sigma(),
        Button => icons::button_click(),
    }
}

/// Mantiene las columnas coherentes: cada grupo contiguo ordenado por columna, columnas
/// numeradas 0..n sin huecos, y un grupo con una sola columna se deshace.
fn normalize_columns(blocks: &mut [Block]) {
    let mut seen = std::collections::HashSet::new();
    let mut i = 0;
    while i < blocks.len() {
        let g = blocks[i].group;
        if g == 0 {
            blocks[i].col = 0;
            i += 1;
            continue;
        }
        let mut j = i;
        while j < blocks.len() && blocks[j].group == g {
            j += 1;
        }
        let gid = if seen.insert(g) {
            g
        } else {
            pulsar_core::new_id()
        };
        seen.insert(gid);
        blocks[i..j].sort_by_key(|b| b.col);
        let mut cols: Vec<u8> = blocks[i..j].iter().map(|b| b.col).collect();
        cols.dedup();
        // Peso de cada columna: el primero no nulo entre sus bloques.
        let weights: Vec<f32> = cols
            .iter()
            .map(|c| {
                blocks[i..j]
                    .iter()
                    .find(|b| b.col == *c && b.colw > 0.0)
                    .map(|b| b.colw)
                    .unwrap_or(0.0)
            })
            .collect();
        for b in &mut blocks[i..j] {
            if cols.len() <= 1 {
                b.group = 0;
                b.col = 0;
                b.colw = 0.0;
            } else {
                let k = cols.iter().position(|c| *c == b.col).unwrap_or(0);
                b.group = gid;
                b.col = k as u8;
                b.colw = weights[k];
            }
        }
        i = j;
    }
}

/// Mueve el bloque `src` (con sus hijos) a la posición indicada.
fn drop_block(blocks: &mut Vec<Block>, src: usize, at: DropAt) -> bool {
    if src >= blocks.len() {
        return false;
    }
    let end = subtree_end(blocks, src);
    let (DropAt::Before(t) | DropAt::After(t) | DropAt::Side(t, _)) = at;
    if t >= blocks.len() || (src..end).contains(&t) {
        return false;
    }
    let mut seg: Vec<Block> = blocks.drain(src..end).collect();
    let t = if t > src { t - (end - src) } else { t };
    let (g, c, d) = (blocks[t].group, blocks[t].col, blocks[t].depth);
    match at {
        DropAt::Before(_) | DropAt::After(_) => {
            let shift = d as i16 - seg[0].depth as i16;
            for b in &mut seg {
                b.depth = (b.depth as i16 + shift).clamp(0, 8) as u8;
                b.group = g;
                b.col = c;
                b.colw = 0.0;
            }
            let pos = if matches!(at, DropAt::Before(_)) {
                t
            } else {
                subtree_end(blocks, t)
            };
            blocks.splice(pos..pos, seg);
        }
        DropAt::Side(_, right) => {
            let t_end = subtree_end(blocks, t);
            let g = if g == 0 {
                let ng = pulsar_core::new_id();
                for b in &mut blocks[t..t_end] {
                    b.group = ng;
                    b.col = 0;
                }
                ng
            } else {
                g
            };
            let newc = if right { c + 1 } else { c };
            for b in blocks.iter_mut().filter(|b| b.group == g && b.col >= newc) {
                b.col += 1;
            }
            let base = seg[0].depth;
            for b in &mut seg {
                b.depth -= base.min(b.depth);
                b.group = g;
                b.col = newc;
                b.colw = 0.0;
            }
            let pos = if right { t_end } else { t };
            blocks.splice(pos..pos, seg);
        }
    }
    normalize_columns(blocks);
    true
}

/// Tramos a dibujar: un bloque suelto o un grupo de columnas.
enum Seg {
    One(usize),
    Cols(Vec<usize>),
}

fn segments(blocks: &[Block], visible: &[usize]) -> Vec<Seg> {
    let mut out: Vec<Seg> = vec![];
    for &i in visible {
        let g = blocks[i].group;
        if g != 0
            && let Some(Seg::Cols(v)) = out.last_mut()
            && blocks[v[0]].group == g
        {
            v.push(i);
            continue;
        }
        out.push(if g == 0 {
            Seg::One(i)
        } else {
            Seg::Cols(vec![i])
        });
    }
    out
}

fn slash_state(note: &Note, fi: Option<usize>, st: &EditorState) -> Option<(usize, String)> {
    let i = fi?;
    let b = note.blocks.get(i)?;
    let ok = !note.locked
        && b.kind.is_text()
        && b.kind != BlockKind::Code
        && b.text.starts_with('/')
        && !b.text.contains('\n')
        && b.text.chars().count() < 40
        && st.slash_dismissed.as_ref() != Some(&(b.id, b.text.clone()));
    ok.then(|| (i, b.text[1..].to_lowercase()))
}

fn apply_shortcut(b: &mut Block) -> bool {
    if b.kind != BlockKind::Paragraph {
        return false;
    }
    use BlockKind::*;
    if b.text == "---" {
        b.text.clear();
        b.kind = Divider;
        return true;
    }
    let rules: [(&str, BlockKind, bool); 12] = [
        ("### ", H3, false),
        ("## ", H2, false),
        ("# ", H1, false),
        ("- ", Bullet, false),
        ("* ", Bullet, false),
        ("1. ", Numbered, false),
        ("[] ", Todo, false),
        ("[ ] ", Todo, false),
        ("[x] ", Todo, true),
        ("> ", Toggle, false),
        ("\" ", Quote, false),
        ("``` ", Code, false),
    ];
    for (p, k, checked) in rules {
        if let Some(rest) = b.text.strip_prefix(p) {
            b.text = rest.to_string();
            b.kind = k;
            b.checked = checked || k == Toggle;
            return true;
        }
    }
    false
}

/// Muestra el editor. Devuelve true si la nota cambió.
pub fn show(ui: &mut Ui, note: &mut Note, env: &mut Env, st: &mut EditorState) -> bool {
    let ctx = ui.ctx().clone();
    let mut changed = false;
    if note.blocks.is_empty() {
        note.blocks.push(Block::new(BlockKind::Paragraph));
        changed = true;
    }

    // Esquina del editor (se mueve con el desplazamiento) y fondo para el rectángulo de
    // selección: se registra antes que los bloques para que estos tengan prioridad.
    let origin = ui.cursor().min;
    let clip = ui.clip_rect();
    let bg_top = origin.y.max(clip.top());
    let bg = (bg_top < clip.bottom()).then(|| {
        ui.interact(
            Rect::from_min_max(egui::pos2(clip.left(), bg_top), clip.right_bottom()),
            egui::Id::new(("editor-marquee", note.id)),
            Sense::click_and_drag(),
        )
    });

    if let Some((bid, rect)) = st.slash_rect.take()
        && ctx.input(|i| {
            (i.pointer.any_down() || i.pointer.any_released())
                && i.pointer.latest_pos().is_some_and(|p| rect.contains(p))
        })
    {
        ctx.memory_mut(|m| m.request_focus(tid(bid)));
    }

    // --- teclado del bloque con foco (antes de que el TextEdit consuma las teclas) ---
    let focused = ctx.memory(|m| m.focused());
    changed |= selection_keys(&ctx, note, st, focused.is_none());
    let visible = visible_indices(&note.blocks);
    let fi = visible
        .iter()
        .copied()
        .find(|&i| Some(tid(note.blocks[i].id)) == focused);
    let slash = slash_state(note, fi, st);
    if slash.is_none() {
        st.slash_sel = 0;
    }
    if let Some(i) = fi
        && !note.locked
    {
        let cmds = slash
            .as_ref()
            .map(|(_, q)| commands(q, env.databases, env.titles));
        changed |= handle_keys(&ctx, note, i, &visible, st, cmds.as_deref(), env);
    }

    if changed {
        normalize_columns(&mut note.blocks);
    }

    // --- render ---
    let visible = visible_indices(&note.blocks);
    let fi = visible
        .iter()
        .copied()
        .find(|&i| Some(tid(note.blocks[i].id)) == focused);
    let slash = slash_state(note, fi, st);
    let cmds = slash
        .as_ref()
        .map(|(_, q)| commands(q, env.databases, env.titles));
    if let Some(c) = &cmds {
        st.slash_sel = st.slash_sel.min(c.len().saturating_sub(1));
    }

    let (fam, bfam) = theme::families(note.font);
    // ¿Se pegó una dirección web sola en un bloque de texto?
    let pasted = fi.filter(|_| !note.locked).and_then(|_| {
        ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Paste(t) => markdown::bare_url(t).filter(|u| u == t),
                _ => None,
            })
        })
    });
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("editor-view"), clip));
    let mut r = Rcx {
        origin,
        pasted,
        base: if note.small_text { 14.5 } else { 16.0 },
        fam,
        bfam,
        locked: note.locked,
        dragging: egui::DragAndDrop::payload::<BlockDrag>(&ctx).map(|p| p.0),
        gutter: GUTTER,
        ops: vec![],
        hits: Vec::with_capacity(visible.len()),
        changed,
        slash,
        cmds,
        counters: [0; 16],
    };

    for seg in segments(&note.blocks, &visible) {
        match seg {
            Seg::One(i) => {
                r.gutter = GUTTER;
                render_block(ui, &mut note.blocks[i], i, env, st, &mut r)
            }
            Seg::Cols(idx) => {
                let ncol = idx.iter().map(|&i| note.blocks[i].col).max().unwrap_or(0) as usize + 1;
                // Peso de cada columna (todas sus filas comparten `colw`; 0 = 1).
                let mut weights = vec![1.0f32; ncol];
                for &i in &idx {
                    let b = &note.blocks[i];
                    if b.colw > 0.0 {
                        weights[b.col as usize] = b.colw;
                    }
                }
                let sum: f32 = weights.iter().sum();
                let total = ui.available_width();
                let widths: Vec<f32> = weights.iter().map(|w| total * w / sum).collect();
                ui.add_space(4.0);
                // Por columna: dónde empieza, cuánto mide su contenido y su último bloque.
                let mut tails: Vec<(egui::Pos2, f32, f32, Option<usize>)> = Vec::new();
                let group_rect = ui
                    .horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        #[allow(clippy::needless_range_loop)]
                        for c in 0..ncol {
                            let colw = widths[c];
                            // Cada columna mide exactamente su ancho: lo que no cabe (una
                            // tabla, una imagen grande) se recorta en vez de invadir a la vecina.
                            let start = ui.cursor().min;
                            // Margen a la derecha (salvo la última) para el divisor: el
                            // contenido nunca llega hasta la línea.
                            // Nunca menos que el asa (solo la primera) más un trozo de contenido.
                            let min_w = if c == 0 { GUTTER + 60.0 } else { 60.0 };
                            let inner_w = if c + 1 < ncol {
                                (colw - COL_GAP).max(min_w)
                            } else {
                                colw.max(min_w)
                            };
                            let col_rect =
                                Rect::from_min_size(start, Vec2::new(inner_w, 100_000.0));
                            let mut col_ui = ui.new_child(
                                egui::UiBuilder::new()
                                    .max_rect(col_rect)
                                    .layout(egui::Layout::top_down(egui::Align::Min)),
                            );
                            // Las columnas posteriores dibujan su asa en el hueco de la izquierda.
                            let clip_l = if c == 0 { 0.0 } else { COL_GAP + 8.0 };
                            col_ui.set_clip_rect(
                                Rect::from_min_max(
                                    egui::pos2(col_rect.left() - clip_l, col_rect.top()),
                                    col_rect.max,
                                )
                                .intersect(ui.clip_rect()),
                            );
                            r.gutter = if c == 0 { GUTTER } else { 0.0 };
                            r.counters = [0; 16];
                            let in_col: Vec<usize> = idx
                                .iter()
                                .copied()
                                .filter(|&i| note.blocks[i].col as usize == c)
                                .collect();
                            let last_in_col = in_col.last().copied();
                            for i in in_col {
                                render_block(&mut col_ui, &mut note.blocks[i], i, env, st, &mut r);
                            }
                            let used = col_ui.min_rect().height();
                            tails.push((start, colw, used, last_in_col));
                            ui.allocate_rect(
                                Rect::from_min_size(start, Vec2::new(colw, used + COL_TAIL)),
                                Sense::hover(),
                            );
                        }
                    })
                    .response
                    .rect;

                // Clic bajo el último bloque de una columna: enfoca o crea un párrafo ahí.
                if !r.locked && r.dragging.is_none() {
                    let gid = note.blocks[idx[0]].group;
                    for (c, (start, colw, used, last)) in tails.iter().enumerate() {
                        let zone = Rect::from_min_max(
                            egui::pos2(start.x, start.y + used),
                            egui::pos2(start.x + colw - COL_GAP / 2.0, group_rect.bottom()),
                        );
                        if let Some(last) = last
                            && zone.height() > 2.0
                        {
                            let resp = ui.interact(
                                zone,
                                egui::Id::new(("col-tail", gid, c)),
                                Sense::click(),
                            );
                            if resp.hovered() {
                                ctx.set_cursor_icon(CursorIcon::Text);
                            }
                            if resp.clicked() {
                                r.ops.push(RowOp::ColTail(*last));
                            }
                        }
                    }
                }

                // Divisores entre columnas: arrastrar cambia el ancho, doble clic lo iguala.
                if !r.locked && r.dragging.is_none() {
                    let gid = note.blocks[idx[0]].group;
                    let p = pal();
                    let mut x = group_rect.left();
                    for c in 0..ncol - 1 {
                        x += widths[c];
                        // Zona estrecha centrada en la propia línea: así no pisa las asas (+ y ⠿)
                        // de la columna siguiente y la línea solo aparece al pasar justo encima.
                        let lx0 = x - COL_GAP / 2.0;
                        let hr = Rect::from_min_max(
                            egui::pos2(lx0 - 4.0, group_rect.top()),
                            egui::pos2(lx0 + 4.0, group_rect.bottom()),
                        );
                        let resp = ui
                            .interact(
                                hr,
                                egui::Id::new(("col-resize", gid, c)),
                                Sense::click_and_drag(),
                            )
                            .on_hover_cursor(CursorIcon::ResizeHorizontal)
                            .on_hover_text(tr("editor.drag_to_change_the_width"));
                        let lx = x - COL_GAP / 2.0;
                        if resp.hovered() || resp.dragged() {
                            ui.painter().vline(
                                lx,
                                group_rect.y_range(),
                                Stroke::new(3.0, p.accent.gamma_multiply(0.7)),
                            );
                        }
                        let mut new_w: Option<Vec<f32>> = None;
                        if resp.double_clicked() {
                            new_w = Some(vec![0.0; ncol]);
                        } else if resp.dragged() && resp.drag_delta().x != 0.0 {
                            let d = resp.drag_delta().x * sum / total;
                            let pair = weights[c] + weights[c + 1];
                            // Al menos ~160 px por columna (y nunca más de la mitad del par).
                            let min = (sum * 0.12).max(sum * 160.0 / total).min(pair * 0.5);
                            let left = (weights[c] + d).clamp(min, (pair - min).max(min));
                            let mut w = weights.clone();
                            w[c] = left;
                            w[c + 1] = pair - left;
                            new_w = Some(w);
                        }
                        if let Some(w) = new_w {
                            for b in note.blocks.iter_mut().filter(|b| b.group == gid) {
                                b.colw = w.get(b.col as usize).copied().unwrap_or(0.0);
                            }
                            r.changed = true;
                        }
                    }
                }
                ui.add_space(4.0);
                r.counters = [0; 16];
            }
        }
    }

    // --- selección de bloques con el ratón ---
    let sel_hits: Vec<SelHit> = r
        .hits
        .iter()
        .map(|h| SelHit {
            id: note.blocks[h.i].id,
            // `sel_body` quita siempre GUTTER por la izquierda: se compensa en las columnas sin asa.
            rect: h.rect.with_min_x(h.rect.left() - (GUTTER - h.g)),
            text: note.blocks[h.i].kind.is_text(),
        })
        .collect();
    mouse_selection(ui, st, &sel_hits, bg.as_ref(), origin);

    // --- arrastrar y soltar: encima/debajo de un bloque o a un lado (columnas) ---
    if let Some(drag_id) = r.dragging {
        ctx.set_cursor_icon(CursorIcon::Grabbing);
        if let Some(pp) = ctx.pointer_interact_pos()
            && let Some(at) = drop_target(&r.hits, pp)
        {
            let rect_of = |i: usize| {
                r.hits
                    .iter()
                    .find(|h| h.i == i)
                    .map(|h| (h.rect, h.g))
                    .unwrap_or((Rect::NOTHING, 0.0))
            };
            let color = pal().accent.gamma_multiply(0.75);
            match at {
                DropAt::Before(i) => {
                    let (rc, g) = rect_of(i);
                    ui.painter().hline(
                        rc.left() + g..=rc.right(),
                        rc.top() - 1.0,
                        Stroke::new(3.0, color),
                    );
                }
                DropAt::After(i) => {
                    let (rc, g) = rect_of(i);
                    ui.painter().hline(
                        rc.left() + g..=rc.right(),
                        rc.bottom() + 1.0,
                        Stroke::new(3.0, color),
                    );
                }
                DropAt::Side(i, right) => {
                    let (rc, g) = rect_of(i);
                    let x = if right {
                        rc.right() - 2.0
                    } else {
                        rc.left() + g - 6.0
                    };
                    ui.painter().vline(x, rc.y_range(), Stroke::new(3.0, color));
                }
            }
            if ctx.input(|i| i.pointer.any_released()) {
                egui::DragAndDrop::clear_payload(&ctx);
                if let Some(src) = note.blocks.iter().position(|b| b.id == drag_id) {
                    r.changed |= drop_block(&mut note.blocks, src, at);
                }
            }
        }
    }

    // --- operaciones diferidas ---
    let locked = r.locked;
    let mut changed = r.changed;
    for op in r.ops {
        changed = true;
        apply_op(&ctx, note, op, st, env);
    }
    if changed {
        normalize_columns(&mut note.blocks);
    }

    changed |= paste_menu(&ctx, note, st, origin);

    // Clic en el espacio vacío del final: enfoca o crea un párrafo.
    let (_, tail) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 120.0), Sense::click());
    if tail.clicked() && !locked {
        match note.blocks.last() {
            Some(last) if last.kind.is_text() && last.text.is_empty() && last.group == 0 => {
                st.pending_focus = Some((last.id, 0))
            }
            _ => {
                let nb = Block::new(BlockKind::Paragraph);
                st.pending_focus = Some((nb.id, 0));
                note.blocks.push(nb);
                changed = true;
            }
        }
    }
    if tail.hovered() && !locked {
        ctx.set_cursor_icon(CursorIcon::Text);
    }

    if let Some((id, pos)) = st.pending_focus.take() {
        ctx.memory_mut(|m| m.request_focus(tid(id)));
        set_cursor(&ctx, id, pos, pos);
        ctx.request_repaint();
    }
    changed
}

struct SelHit {
    id: Id,
    rect: Rect,
    text: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(blocks: Vec<Block>) -> Note {
        let mut n = Note::new(None);
        n.blocks = blocks;
        n
    }
    fn texts(n: &Note) -> Vec<(BlockKind, String, u8)> {
        n.blocks
            .iter()
            .map(|b| (b.kind, b.text.clone(), b.depth))
            .collect()
    }

    /// Aplica cada comando del menú «/» sobre un párrafo «/…» y comprueba el bloque que
    /// resulta y la acción que se pide a la app (imagen, subpágina, base…).
    #[test]
    fn every_slash_command_applies() {
        let mut dbs = BTreeMap::new();
        let db = Database::new("Tareas");
        let db_id = db.id;
        dbs.insert(db_id, db);
        // Con los tableros activados aparecen también Frame y Mapa mental.
        crate::board::set_enabled(true);
        let items = commands("", &dbs, &HashMap::new());
        assert!(items.len() >= 18, "faltan comandos: {}", items.len());
        let titles = HashMap::new();
        let previews = HashMap::new();
        let mut db_ui = DbUi::default();
        for it in items {
            let mut n = note(vec![Block::text(BlockKind::Paragraph, "/algo")]);
            let mut st = EditorState::default();
            let mut env = Env {
                titles: &titles,
                previews: &previews,
                databases: &mut dbs,
                db_ui: &mut db_ui,
                changed_dbs: vec![],
                asset_dir: Path::new("."),
                actions: vec![],
            };
            apply_cmd(&mut n, 0, it.cmd.clone(), &mut st, &mut env);
            let b = &n.blocks[0];
            if matches!(it.cmd, Cmd::LinkMenu) {
                assert!(b.text.starts_with("/enlace"));
                continue;
            }
            if matches!(it.cmd, Cmd::LinkTo(_)) {
                assert!(
                    b.text.starts_with('[') && b.text.contains("](pulsar:"),
                    "{}",
                    it.label
                );
                assert!(
                    !markdown::link_spans(&b.text).is_empty(),
                    "{}: enlace no válido",
                    it.label
                );
                continue;
            }
            assert!(
                b.text.is_empty(),
                "{}: queda el texto del comando",
                it.label
            );
            assert!(st.pending_focus.is_some(), "{}: sin foco", it.label);
            match it.cmd {
                Cmd::Kind(k) => {
                    assert_eq!(b.kind, k, "{}", it.label);
                    assert!(env.actions.is_empty());
                }
                Cmd::Image => {
                    // La ventanita Subir / Enlace se abre en el propio bloque.
                    assert_eq!(b.kind, BlockKind::Image);
                    assert!(env.actions.is_empty());
                }
                Cmd::NewPage => {
                    assert_eq!(b.kind, BlockKind::Page);
                    assert!(matches!(env.actions[..], [Action::NewSubpage(id)] if id == b.id));
                }
                Cmd::NewDb => {
                    assert_eq!(b.kind, BlockKind::Database);
                    assert!(matches!(env.actions[..], [Action::NewDatabase(id)] if id == b.id));
                }
                Cmd::LinkDb(d) => {
                    assert_eq!((b.kind, b.target), (BlockKind::Database, Some(d)));
                }
                Cmd::Columns(c) => {
                    let g = b.group;
                    assert_ne!(g, 0);
                    assert_eq!(n.blocks.iter().filter(|x| x.group == g).count(), c as usize);
                }
                Cmd::Equation => {
                    assert_eq!(b.kind, BlockKind::Equation);
                    assert!(env.actions.is_empty());
                }
                Cmd::LinkTo(_) | Cmd::LinkMenu => {}
                Cmd::Button => {
                    assert_eq!(b.kind, BlockKind::Button);
                    assert!(b.button.is_some());
                }
                Cmd::Board(t) => {
                    assert_eq!(b.kind, BlockKind::Board);
                    let board = b.board.as_ref().expect("tablero inicial");
                    // Frame: un frame vacío; mapa mental: centro, 3 ramas y 3 conectores.
                    assert_eq!(board.elements.len(), if t == 0 { 1 } else { 7 });
                }
            }
        }
    }

    fn press(k: Key, modifiers: Modifiers) -> egui::RawInput {
        egui::RawInput {
            events: vec![egui::Event::Key {
                key: k,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            }],
            modifiers,
            ..Default::default()
        }
    }

    #[test]
    fn selected_blocks_delete_and_indent() {
        let ctx = egui::Context::default();
        let mut n = note(vec![
            Block::text(BlockKind::Bullet, "a"),
            Block::text(BlockKind::Bullet, "b"),
            Block::text(BlockKind::Bullet, "c"),
            Block::text(BlockKind::Bullet, "d"),
        ]);
        let mut st = EditorState {
            sel: vec![n.blocks[1].id, n.blocks[2].id],
            ..Default::default()
        };
        let mut changed = false;
        let _ = ctx.run(press(Key::Tab, Modifiers::NONE), |ctx| {
            changed = selection_keys(ctx, &mut n, &mut st, true);
        });
        assert!(changed);
        assert_eq!(
            n.blocks.iter().map(|b| b.depth).collect::<Vec<_>>(),
            [0, 1, 1, 0]
        );
        let _ = ctx.run(press(Key::Delete, Modifiers::NONE), |ctx| {
            changed = selection_keys(ctx, &mut n, &mut st, true);
        });
        assert!(changed && st.sel.is_empty());
        assert_eq!(
            texts(&n).iter().map(|t| t.1.as_str()).collect::<Vec<_>>(),
            ["a", "d"]
        );
        // Con un texto enfocado no se toca nada.
        st.sel = vec![n.blocks[0].id];
        let _ = ctx.run(press(Key::Delete, Modifiers::NONE), |ctx| {
            changed = selection_keys(ctx, &mut n, &mut st, false);
        });
        assert!(!changed && n.blocks.len() == 2);
    }

    #[test]
    fn split_keeps_list_kind_and_moves_tail() {
        let mut n = note(vec![Block::text(BlockKind::Bullet, "holamundo")]);
        let mut st = EditorState::default();
        split(&mut n, 0, 4, &mut st);
        assert_eq!(
            texts(&n),
            vec![
                (BlockKind::Bullet, "hola".into(), 0),
                (BlockKind::Bullet, "mundo".into(), 0)
            ]
        );
        assert_eq!(st.pending_focus, Some((n.blocks[1].id, 0)));
    }

    #[test]
    fn split_heading_at_start_inserts_paragraph_above() {
        let mut n = note(vec![Block::text(BlockKind::H1, "Título")]);
        let mut st = EditorState::default();
        split(&mut n, 0, 0, &mut st);
        assert_eq!(
            texts(&n),
            vec![
                (BlockKind::Paragraph, "".into(), 0),
                (BlockKind::H1, "Título".into(), 0)
            ]
        );
    }

    #[test]
    fn enter_on_empty_list_item_exits_list() {
        let mut b = Block::new(BlockKind::Todo);
        b.depth = 1;
        let mut n = note(vec![Block::text(BlockKind::Todo, "a"), b]);
        let mut st = EditorState::default();
        split(&mut n, 1, 0, &mut st);
        assert_eq!(n.blocks[1].depth, 0);
        split(&mut n, 1, 0, &mut st);
        assert_eq!(n.blocks[1].kind, BlockKind::Paragraph);
    }

    #[test]
    fn backspace_converts_then_merges() {
        let mut n = note(vec![
            Block::text(BlockKind::Paragraph, "uno"),
            Block::text(BlockKind::Bullet, "dos"),
        ]);
        let mut st = EditorState::default();
        let vis = visible_indices(&n.blocks);
        assert!(backspace(&mut n, 1, &vis, &mut st));
        assert_eq!(n.blocks[1].kind, BlockKind::Paragraph);
        assert!(backspace(&mut n, 1, &vis, &mut st));
        assert_eq!(texts(&n), vec![(BlockKind::Paragraph, "unodos".into(), 0)]);
        assert_eq!(st.pending_focus, Some((n.blocks[0].id, 3)));
    }

    #[test]
    fn indent_moves_subtree_and_respects_parent() {
        let mut c = Block::text(BlockKind::Bullet, "c");
        c.depth = 1;
        let mut n = note(vec![
            Block::text(BlockKind::Bullet, "a"),
            Block::text(BlockKind::Bullet, "b"),
            c,
        ]);
        assert!(!indent(&mut n, 0, true), "el primero no se puede anidar");
        assert!(indent(&mut n, 1, true));
        assert_eq!(
            n.blocks.iter().map(|b| b.depth).collect::<Vec<_>>(),
            vec![0, 1, 2]
        );
        assert!(!indent(&mut n, 1, true), "no más hondo que el padre + 1");
    }

    #[test]
    fn move_block_carries_children() {
        let mut child = Block::text(BlockKind::Paragraph, "hijo");
        child.depth = 1;
        let mut n = note(vec![
            Block::text(BlockKind::Paragraph, "x"),
            Block::text(BlockKind::Toggle, "t"),
            child,
        ]);
        assert!(move_block(&mut n, 1, true));
        let t: Vec<String> = n.blocks.iter().map(|b| b.text.clone()).collect();
        assert_eq!(t, vec!["t", "hijo", "x"]);
        assert!(move_block(&mut n, 0, false));
        let t: Vec<String> = n.blocks.iter().map(|b| b.text.clone()).collect();
        assert_eq!(t, vec!["x", "t", "hijo"]);
    }

    #[test]
    fn collapsed_toggle_hides_children() {
        let t = Block::text(BlockKind::Toggle, "t");
        let mut child = Block::text(BlockKind::Paragraph, "oculto");
        child.depth = 1;
        let blocks = vec![t, child, Block::text(BlockKind::Paragraph, "fuera")];
        assert_eq!(visible_indices(&blocks), vec![0, 2]);
    }

    #[test]
    fn markdown_shortcuts() {
        for (input, kind, rest) in [
            ("# hola", BlockKind::H1, "hola"),
            ("- x", BlockKind::Bullet, "x"),
            ("[] y", BlockKind::Todo, "y"),
            ("> z", BlockKind::Toggle, "z"),
        ] {
            let mut b = Block::text(BlockKind::Paragraph, input);
            assert!(apply_shortcut(&mut b));
            assert_eq!((b.kind, b.text.as_str()), (kind, rest));
        }
        let mut b = Block::text(BlockKind::Paragraph, "---");
        assert!(apply_shortcut(&mut b));
        assert_eq!(b.kind, BlockKind::Divider);
    }

    fn layout(n: &Note) -> Vec<(String, bool, u8)> {
        n.blocks
            .iter()
            .map(|b| (b.text.clone(), b.group != 0, b.col))
            .collect()
    }

    #[test]
    fn drop_to_side_creates_and_dissolves_columns() {
        let mut n = note(vec![
            Block::text(BlockKind::Paragraph, "a"),
            Block::text(BlockKind::Paragraph, "b"),
            Block::text(BlockKind::Paragraph, "c"),
        ]);
        // "c" a la derecha de "a" → dos columnas.
        assert!(drop_block(&mut n.blocks, 2, DropAt::Side(0, true)));
        assert_eq!(
            layout(&n),
            vec![
                ("a".into(), true, 0),
                ("c".into(), true, 1),
                ("b".into(), false, 0)
            ]
        );
        // "b" a la izquierda de "a" → tres columnas, ordenadas.
        assert!(drop_block(&mut n.blocks, 2, DropAt::Side(0, false)));
        assert_eq!(
            layout(&n),
            vec![
                ("b".into(), true, 0),
                ("a".into(), true, 1),
                ("c".into(), true, 2)
            ]
        );
        // "a" debajo de "c" → se une a esa columna; quedan dos columnas.
        assert!(drop_block(&mut n.blocks, 1, DropAt::After(2)));
        assert_eq!(
            layout(&n),
            vec![
                ("b".into(), true, 0),
                ("c".into(), true, 1),
                ("a".into(), true, 1)
            ]
        );
        // Sacar "b" de la primera columna deja una sola → el grupo se deshace.
        let last = n.blocks.len();
        n.blocks.push(Block::text(BlockKind::Paragraph, "z"));
        assert!(drop_block(&mut n.blocks, 0, DropAt::After(last)));
        assert!(n.blocks.iter().all(|b| b.group == 0));
    }

    #[test]
    fn column_width_is_shared_and_survives_moves() {
        let g = 9;
        let mk = |t: &str, col: u8, w: f32| {
            let mut b = Block::text(BlockKind::Paragraph, t);
            b.group = g;
            b.col = col;
            b.colw = w;
            b
        };
        // La columna 0 tiene peso 2 (solo en su primer bloque), la 1 el de por defecto.
        let mut n = note(vec![mk("a", 0, 2.0), mk("b", 0, 0.0), mk("c", 1, 0.0)]);
        normalize_columns(&mut n.blocks);
        assert_eq!(
            n.blocks.iter().map(|b| b.colw).collect::<Vec<_>>(),
            vec![2.0, 2.0, 0.0]
        );
        // Mover "c" encima de "a" lo une a la columna ancha y deshace el grupo (una sola columna).
        assert!(drop_block(&mut n.blocks, 2, DropAt::Before(0)));
        assert!(n.blocks.iter().all(|b| b.group == 0 && b.colw == 0.0));
    }

    #[test]
    fn enter_inside_column_stays_in_column() {
        let g = 7;
        let mut a = Block::text(BlockKind::Paragraph, "uno");
        a.group = g;
        let mut b = Block::text(BlockKind::Paragraph, "dos");
        b.group = g;
        b.col = 1;
        let mut n = note(vec![a, b]);
        let mut st = EditorState::default();
        split(&mut n, 0, 3, &mut st);
        normalize_columns(&mut n.blocks);
        assert_eq!(
            layout(&n),
            vec![
                ("uno".into(), true, 0),
                ("".into(), true, 0),
                ("dos".into(), true, 1)
            ]
        );
    }

    #[test]
    fn slash_filter() {
        crate::i18n::init("es");
        let dbs = BTreeMap::new();
        assert!(
            commands("titu", &dbs, &HashMap::new())
                .iter()
                .all(|c| c.label.starts_with("Título"))
        );
        assert!(commands("", &dbs, &HashMap::new()).len() >= 15);
    }
}
