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

fn commands(
    q: &str,
    dbs: &BTreeMap<Id, Database>,
    titles: &HashMap<Id, (String, String)>,
) -> Vec<SlashItem> {
    use BlockKind::*;
    let base: [(&str, BlockKind, &str, &str, &str); 12] = [
        (
            tr("editor.headings"),
            H1,
            tr("editor.large_section_heading"),
            "#",
            tr("editor.titulo_t_tulo_heading_h1"),
        ),
        (
            tr("editor.headings"),
            H2,
            tr("editor.medium_section_heading"),
            "##",
            tr("editor.titulo_t_tulo_heading_h2"),
        ),
        (
            tr("editor.headings"),
            H3,
            tr("editor.small_section_heading"),
            "###",
            tr("editor.titulo_t_tulo_heading_h3"),
        ),
        (
            tr("editor.basic_blocks"),
            Paragraph,
            tr("editor.start_writing_with_plain_text"),
            "",
            tr("editor.texto_paragraph_text_parrafo_p"),
        ),
        (
            tr("editor.basic_blocks"),
            Bullet,
            tr("editor.simple_bulleted_list"),
            "-",
            tr("editor.lista_vi_etas_bullet_list"),
        ),
        (
            tr("editor.basic_blocks"),
            Numbered,
            tr("editor.numbered_list"),
            "1.",
            tr("editor.lista_numerada_numbered_ordered"),
        ),
        (
            tr("editor.basic_blocks"),
            Todo,
            tr("editor.track_tasks_with_checkboxes"),
            "[]",
            tr("editor.tarea_todo_checkbox_check_pendiente"),
        ),
        (
            tr("editor.basic_blocks"),
            Toggle,
            tr("editor.hide_and_show_content_inside"),
            ">",
            tr("editor.desplegable_toggle_plegable"),
        ),
        (
            tr("editor.basic_blocks"),
            Quote,
            tr("editor.quote_a_text"),
            "\"",
            tr("editor.cita_quote"),
        ),
        (
            tr("editor.basic_blocks"),
            Callout,
            tr("editor.highlight_a_notice_or_a"),
            "",
            tr("editor.destacado_callout_aviso_nota"),
        ),
        (
            tr("editor.basic_blocks"),
            Code,
            tr("editor.code_snippet"),
            "```",
            tr("editor.codigo_c_digo_code"),
        ),
        (
            tr("editor.basic_blocks"),
            Divider,
            tr("editor.visually_separate_blocks"),
            "---",
            tr("editor.divisor_divider_separador_linea_l"),
        ),
    ];
    let mut items: Vec<SlashItem> = base
        .iter()
        .map(|(group, k, desc, badge, keys)| SlashItem {
            icon: kind_icon(*k),
            group,
            label: k.label().into(),
            desc: (*desc).into(),
            badge,
            keys,
            cmd: Cmd::Kind(*k),
        })
        .collect();
    let mut add = |icon, group, label: &str, desc: &str, keys, cmd| {
        items.push(SlashItem {
            icon,
            group,
            label: label.into(),
            desc: desc.into(),
            badge: "",
            keys,
            cmd,
        });
    };
    add(
        icons::image(),
        tr("editor.media"),
        tr("editor.image"),
        tr("editor.upload_an_image_from_your"),
        tr("editor.imagen_image_foto_picture"),
        Cmd::Image,
    );
    add(
        icons::link(),
        tr("editor.media"),
        tr("editor.insert_link_or_file"),
        tr("editor.youtube_video_web_page_figma"),
        tr("editor.insertar_embed_enlace_link_url"),
        Cmd::Kind(BlockKind::Embed),
    );
    add(
        icons::sigma(),
        tr("editor.advanced"),
        tr("editor.equation"),
        tr("editor.math_formula_in_latex"),
        tr("editor.ecuacion_ecuaci_n_equation_latex"),
        Cmd::Equation,
    );
    add(
        icons::button_click(),
        tr("editor.advanced"),
        tr("editor.button"),
        tr("editor.button_desc"),
        tr("editor.button_keywords"),
        Cmd::Button,
    );
    if crate::board::enabled() {
        add(
            icons::frame(),
            tr("editor.board_experimental"),
            tr("editor.frame"),
            tr("editor.free_canvas_with_a_blank"),
            tr("editor.frame_marco_tablero_board_lienzo"),
            Cmd::Board(0),
        );
        add(
            icons::mind_map(),
            tr("editor.board_experimental"),
            tr("editor.mind_map"),
            tr("editor.central_idea_with_branches_on"),
            tr("editor.mapa_mental_mind_map_mindmap"),
            Cmd::Board(1),
        );
    }
    add(
        icons::columns2(),
        tr("editor.layout"),
        tr("editor.2_columns"),
        tr("editor.two_blocks_side_by_side"),
        tr("editor.columnas_columns_layout_dos_2"),
        Cmd::Columns(2),
    );
    add(
        icons::columns3(),
        tr("editor.layout"),
        tr("editor.3_columns"),
        tr("editor.three_columns_side_by_side"),
        tr("editor.columnas_columns_layout_tres_3"),
        Cmd::Columns(3),
    );
    add(
        icons::file_text(),
        tr("editor.pages_and_data"),
        tr("editor.page"),
        tr("editor.create_a_sub_page_inside"),
        tr("editor.pagina_p_gina_page_subpagina"),
        Cmd::NewPage,
    );
    add(
        icons::database(),
        tr("editor.pages_and_data"),
        tr("editor.database"),
        tr("editor.new_table_board_gallery_or"),
        tr("editor.base_datos_database_tabla_table"),
        Cmd::NewDb,
    );
    for db in dbs.values() {
        items.push(SlashItem {
            icon: icons::link(),
            group: tr("editor.link_database"),
            label: db.display_name().to_string(),
            desc: crate::i18n::tr_n_args("editor.rows_linked_view", db.rows.len(), &[]),
            badge: "",
            keys: tr("editor.vincular_base_datos_database_link"),
            cmd: Cmd::LinkDb(db.id),
        });
    }
    // «Enlace»: un único comando; al elegirlo el menú pasa a listar páginas y bases de datos.
    if let Some(rest) = q.strip_prefix("enlace ") {
        let rest = rest.trim();
        let mut targets: Vec<(&str, String, String, String)> = titles
            .iter()
            .map(|(id, (ic, t))| {
                (
                    "note",
                    t.clone(),
                    id.to_string(),
                    if ic.is_empty() {
                        "📄".to_string()
                    } else {
                        ic.clone()
                    },
                )
            })
            .collect();
        targets.sort();
        targets.extend(dbs.values().map(|d| {
            (
                "db",
                d.display_name().to_string(),
                d.id.to_string(),
                if d.icon.is_empty() {
                    "🗄️".to_string()
                } else {
                    d.icon.clone()
                },
            )
        }));
        return targets
            .into_iter()
            .map(|(kind, title, id, ic)| {
                let title = if title.trim().is_empty() {
                    tr("main.new_page").to_string()
                } else {
                    title
                };
                (kind, title, id, ic)
            })
            .filter(|(_, t, _, _)| rest.is_empty() || t.to_lowercase().contains(rest))
            .map(|(kind, title, id, _ic)| SlashItem {
                icon: if kind == "db" {
                    icons::database()
                } else {
                    icons::file_text()
                },
                group: tr("editor.link_to_page"),
                label: title.clone(),
                desc: tr(if kind == "db" {
                    "editor.link_to_db_desc"
                } else {
                    "editor.link_to_page_desc"
                })
                .into(),
                badge: "",
                keys: "",
                cmd: Cmd::LinkTo(format!(
                    "[{LINK_GAP} {}](pulsar:{kind}/{id})",
                    title.replace(['[', ']'], "")
                )),
            })
            .collect();
    }
    // Dentro de «Bloques básicos», justo tras el último bloque básico.
    items.insert(
        base.len(),
        SlashItem {
            icon: icons::link(),
            group: tr("editor.basic_blocks"),
            label: tr("editor.add_link").into(),
            desc: tr("editor.add_link_desc").into(),
            badge: "",
            keys: tr("editor.link_to_page_keys"),
            cmd: Cmd::LinkMenu,
        },
    );
    if q.is_empty() {
        return items;
    }
    items
        .into_iter()
        .filter(|it| it.label.to_lowercase().contains(q) || it.keys.contains(q))
        .collect()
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

/// Parte del bloque sin la columna del asa.
fn sel_body(r: Rect) -> Rect {
    Rect::from_min_max(egui::pos2(r.left() + GUTTER, r.top()), r.max)
}

/// Desplaza la página si el puntero está cerca del borde mientras se selecciona.
fn autoscroll(ui: &Ui, q: egui::Pos2) {
    let ctx = ui.ctx();
    // Solo si el arrastre es real (no un clic que se movió un pelo) y el ratón sigue pulsado.
    let moved = ctx
        .input(|i| i.pointer.press_origin().map(|o| o.distance(q)))
        .is_some_and(|d| d > 8.0);
    if !moved || !ctx.input(|i| i.pointer.primary_down()) {
        return;
    }
    let clip = ui.clip_rect();
    const BAND: f32 = 36.0;
    // Velocidad proporcional a lo cerca que está del borde, y independiente de los fps.
    let dt = ctx.input(|i| i.stable_dt).min(0.05);
    let speed = |depth: f32| (depth / BAND).clamp(0.0, 1.5) * 600.0 * dt;
    let dy = if q.y < clip.top() + BAND {
        speed(clip.top() + BAND - q.y)
    } else if q.y > clip.bottom() - BAND {
        -speed(q.y - (clip.bottom() - BAND))
    } else {
        return;
    };
    ui.scroll_with_delta(Vec2::new(0.0, dy));
    ctx.request_repaint();
}

/// Rectángulo de selección (arrastrando desde un hueco) y paso de selección de texto a
/// selección de bloques cuando el arrastre sale del bloque, hacia arriba o hacia abajo.
fn mouse_selection(
    ui: &Ui,
    st: &mut EditorState,
    hits: &[SelHit],
    bg: Option<&egui::Response>,
    origin: egui::Pos2,
) {
    let ctx = ui.ctx();
    let p = pal();
    let (pressed, down, pos, press) = ctx.input(|i| {
        (
            i.pointer.primary_pressed(),
            i.pointer.primary_down(),
            i.pointer.interact_pos(),
            i.pointer.press_origin(),
        )
    });
    let surrender = |ctx: &egui::Context| {
        ctx.memory_mut(|m| {
            if let Some(f) = m.focused() {
                m.surrender_focus(f);
            }
        })
    };

    if pressed {
        st.text_drag = None;
        st.multi = false;
        // Cualquier clic en la página quita la selección de bloques.
        if pos.is_some_and(|q| ui.clip_rect().contains(q)) {
            st.sel.clear();
        }
        // Si en realidad empieza un rectángulo (hueco), `drag_started` lo cancela abajo.
        if let Some(pp) = press
            && let Some(h) = hits.iter().find(|h| sel_body(h.rect).contains(pp))
            && h.text
        {
            st.text_drag = Some(h.id);
        }
    }

    // Rectángulo, como en el escritorio.
    if let Some(b) = bg {
        if b.drag_started()
            && let Some(pp) = press
        {
            st.marquee = Some(pp - origin);
            st.text_drag = None;
            st.sel.clear();
            surrender(ctx);
        }
        if b.clicked() {
            st.sel.clear();
        }
    }
    if let Some(start) = st.marquee {
        match pos {
            Some(q) if down => {
                let rect = Rect::from_two_pos(origin + start, q);
                st.sel = hits
                    .iter()
                    .filter(|h| sel_body(h.rect).intersects(rect))
                    .map(|h| h.id)
                    .collect();
                let painter = ui.painter();
                painter.rect_filled(rect, 3.0, p.accent.gamma_multiply(0.10));
                painter.rect_stroke(
                    rect,
                    3.0,
                    Stroke::new(1.0, p.accent.gamma_multiply(0.55)),
                    egui::StrokeKind::Inside,
                );
                autoscroll(ui, q);
            }
            _ => st.marquee = None,
        }
    }

    // Arrastre que empezó en un texto y sale de su bloque.
    if let Some(oid) = st.text_drag {
        match (pos, hits.iter().find(|h| h.id == oid)) {
            (Some(q), Some(o)) if down => {
                let ob = sel_body(o.rect);
                if !st.multi && !ob.y_range().contains(q.y) {
                    st.multi = true;
                    // El cuadro de texto deja de arrastrar y pierde su selección.
                    ctx.stop_dragging();
                    let tid = tid(oid);
                    if let Some(mut state) = egui::TextEdit::load_state(ctx, tid) {
                        state.cursor.set_char_range(None);
                        state.store(ctx, tid);
                    }
                }
                if st.multi {
                    let (y0, y1) = (ob.top().min(q.y), ob.bottom().max(q.y));
                    st.sel = hits
                        .iter()
                        .filter(|h| h.rect.top() < y1 && h.rect.bottom() > y0)
                        .map(|h| h.id)
                        .collect();
                    surrender(ctx);
                    autoscroll(ui, q);
                }
            }
            _ => {
                st.text_drag = None;
                st.multi = false;
            }
        }
    }

    // Resaltado de los bloques seleccionados.
    for h in hits.iter().filter(|h| st.sel.contains(&h.id)) {
        ui.painter().rect_filled(
            sel_body(h.rect).expand2(Vec2::new(4.0, 1.0)),
            4.0,
            p.accent.gamma_multiply(0.16),
        );
    }
}

/// Teclas sobre los bloques seleccionados: borrar, copiar, cortar, sangría, Esc, Ctrl+A.
fn selection_keys(
    ctx: &egui::Context,
    note: &mut Note,
    st: &mut EditorState,
    no_focus: bool,
) -> bool {
    st.sel.retain(|id| note.blocks.iter().any(|b| b.id == *id));
    if !no_focus {
        return false;
    }
    if key(ctx, Key::A, Modifiers::COMMAND) {
        st.sel = note.blocks.iter().map(|b| b.id).collect();
        return false;
    }
    if st.sel.is_empty() {
        return false;
    }
    if key(ctx, Key::Escape, Modifiers::NONE) {
        st.sel.clear();
        return false;
    }
    let (copy, cut) = ctx.input(|i| {
        (
            i.events.iter().any(|e| matches!(e, egui::Event::Copy)),
            i.events.iter().any(|e| matches!(e, egui::Event::Cut)),
        )
    });
    if copy || cut {
        let mut tmp = Note::new(None);
        tmp.blocks = note
            .blocks
            .iter()
            .filter(|b| st.sel.contains(&b.id))
            .cloned()
            .collect();
        ctx.copy_text(tmp.plain_text().trim_end().to_string());
    }
    if note.locked {
        return false;
    }
    let delete =
        cut || key(ctx, Key::Delete, Modifiers::NONE) || key(ctx, Key::Backspace, Modifiers::NONE);
    if delete {
        let first = note.blocks.iter().position(|b| st.sel.contains(&b.id));
        note.blocks.retain(|b| !st.sel.contains(&b.id));
        st.sel.clear();
        if note.blocks.is_empty() {
            note.blocks.push(Block::new(BlockKind::Paragraph));
        }
        // El foco queda en el bloque de texto más cercano a lo borrado.
        let at = first.unwrap_or(0).min(note.blocks.len() - 1);
        if let Some(b) = note.blocks[..=at].iter().rev().find(|b| b.kind.is_text()) {
            st.pending_focus = Some((b.id, b.text.chars().count()));
        }
        return true;
    }
    let tab = key(ctx, Key::Tab, Modifiers::NONE);
    let untab = key(ctx, Key::Tab, Modifiers::SHIFT);
    if tab || untab {
        // Cada bloque arrastra a sus hijos: no se mueve dos veces un hijo seleccionado.
        let mut changed = false;
        let mut covered = 0;
        for i in 0..note.blocks.len() {
            if i < covered || !st.sel.contains(&note.blocks[i].id) {
                continue;
            }
            covered = subtree_end(&note.blocks, i);
            changed |= indent(note, i, tab);
        }
        return changed;
    }
    false
}

/// Decide dónde caería el bloque arrastrado según la posición del puntero.
fn drop_target(hits: &[Hit], pp: egui::Pos2) -> Option<DropAt> {
    if let Some(h) = hits.iter().find(|h| h.rect.contains(pp)) {
        let body_left = h.rect.left() + h.g;
        return Some(if pp.x > h.rect.right() - 56.0 {
            DropAt::Side(h.i, true)
        } else if pp.x < body_left + 20.0 {
            DropAt::Side(h.i, false)
        } else if pp.y < h.rect.center().y {
            DropAt::Before(h.i)
        } else {
            DropAt::After(h.i)
        });
    }
    // Entre bloques: buscamos en la columna que está bajo el puntero.
    let in_col: Vec<&Hit> = hits
        .iter()
        .filter(|h| h.rect.x_range().contains(pp.x))
        .collect();
    let pool: Vec<&Hit> = if in_col.is_empty() {
        hits.iter().collect()
    } else {
        in_col
    };
    match pool.iter().find(|h| pp.y < h.rect.top()) {
        Some(h) => Some(DropAt::Before(h.i)),
        None => pool.last().map(|h| DropAt::After(h.i)),
    }
}

/// Dibuja un bloque con su columna de asa (+ y ⠿) a la izquierda.
fn render_block(
    ui: &mut Ui,
    b: &mut Block,
    i: usize,
    env: &mut Env,
    st: &mut EditorState,
    r: &mut Rcx,
) {
    let ctx = ui.ctx().clone();
    let p = pal();
    let d = (b.depth as usize).min(15);
    if b.kind == BlockKind::Numbered {
        r.counters[d] += 1;
    } else {
        r.counters[d] = 0;
    }
    for c in r.counters.iter_mut().skip(d + 1) {
        *c = 0;
    }
    let num = r.counters[d];
    let base = r.base;
    let size = match b.kind {
        BlockKind::H1 => base * 1.9,
        BlockKind::H2 => base * 1.5,
        BlockKind::H3 => base * 1.25,
        BlockKind::Code => base * 0.88,
        _ => base,
    };
    let line_h = size * 1.45 + 6.0;
    let top_pad = match b.kind {
        BlockKind::H1 => 18.0,
        BlockKind::H2 => 12.0,
        BlockKind::H3 => 8.0,
        _ => 1.0,
    };
    ui.add_space(top_pad);

    let row = ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let (gut, _) = ui.allocate_exact_size(Vec2::new(r.gutter, line_h), Sense::hover());
        ui.add_space(b.depth as f32 * 26.0);
        block_body(
            ui,
            b,
            i,
            num,
            size,
            line_h,
            &r.fam,
            &r.bfam,
            r.locked,
            env,
            st,
            &mut r.ops,
            &mut r.changed,
            r.slash.as_ref(),
            r.cmds.as_deref(),
            r.pasted.clone(),
            r.origin,
        );
        gut
    });
    let gut = row.inner;
    let row_rect = row.response.rect;
    let g = r.gutter;
    r.hits.push(Hit {
        i,
        rect: row_rect,
        g,
    });

    if r.locked {
        return;
    }
    // Sin columna propia para el asa (columnas posteriores), el asa queda fuera del bloque.
    let (plus_x, handle_x, plus_w) = if g > 0.0 {
        (13.0, 34.0, 22.0)
    } else {
        (-29.0, -10.0, 20.0)
    };
    let hover_rect = if g > 0.0 {
        row_rect
    } else {
        row_rect.with_min_x(row_rect.left() - 40.0)
    };
    let hovered = ui.rect_contains_pointer(hover_rect) && r.dragging.is_none();
    let cy = gut.top() + line_h / 2.0;
    let plus_rect =
        Rect::from_center_size(egui::pos2(gut.left() + plus_x, cy), Vec2::new(plus_w, 22.0));
    let handle_rect =
        Rect::from_center_size(egui::pos2(gut.left() + handle_x, cy), Vec2::new(18.0, 24.0));
    let plus = ui
        .interact(plus_rect, egui::Id::new(("plus", b.id)), Sense::click())
        .on_hover_text(tr("editor.click_to_add_a_block"));
    let handle = ui
        .interact(
            handle_rect,
            egui::Id::new(("handle", b.id)),
            Sense::click_and_drag(),
        )
        .on_hover_text(tr("editor.drag_to_move_click_to"));
    if hovered || plus.hovered() || handle.hovered() {
        for (rc, resp, icon) in [
            (plus_rect, &plus, icons::plus()),
            (handle_rect, &handle, icons::grip()),
        ] {
            if resp.hovered() {
                ui.painter().rect_filled(rc, 4.0, p.hover);
            }
            icons::paint(
                ui,
                icon,
                Rect::from_center_size(rc.center(), Vec2::splat(16.0)),
                p.faint,
            );
        }
    }
    if handle.hovered() {
        ctx.set_cursor_icon(CursorIcon::Grab);
    }
    if plus.clicked() {
        r.ops.push(RowOp::InsertSlash(i));
    }
    if handle.drag_started() {
        egui::DragAndDrop::set_payload(&ctx, BlockDrag(b.id));
    }
    let popup_id = egui::Id::new(("bmenu", b.id));
    if handle.clicked() {
        ui.memory_mut(|m| m.toggle_popup(popup_id));
    }
    let (kind, in_cols) = (b.kind, b.group != 0);
    let colors = (b.color, b.bg);
    let stats = (b.text.split_whitespace().count(), b.text.chars().count());
    if handle.clicked() || handle.secondary_clicked() {
        ctx.data_mut(|d| d.remove::<String>(egui::Id::new("bm-search")));
        ctx.data_mut(|d| d.remove::<bool>(egui::Id::new("bm-color-open")));
    }
    let ops = &mut r.ops;
    egui::popup_below_widget(
        ui,
        popup_id,
        &handle,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            if block_menu(ui, kind, in_cols, i, stats, colors, ops) {
                ui.memory_mut(|m| m.close_popup());
            }
        },
    );
    handle.context_menu(|ui| {
        if block_menu(ui, kind, in_cols, i, stats, colors, ops) {
            ui.close_menu();
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn block_body(
    ui: &mut Ui,
    b: &mut Block,
    i: usize,
    num: u32,
    size: f32,
    line_h: f32,
    fam: &egui::FontFamily,
    bfam: &egui::FontFamily,
    locked: bool,
    env: &mut Env,
    st: &mut EditorState,
    ops: &mut Vec<RowOp>,
    changed: &mut bool,
    slash: Option<&(usize, String)>,
    cmds: Option<&[SlashItem]>,
    r_pasted: Option<String>,
    r_origin: egui::Pos2,
) {
    let p = pal();
    let ctx = ui.ctx().clone();
    match b.kind {
        BlockKind::Divider => {
            let (r, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), line_h), Sense::hover());
            ui.painter()
                .hline(r.x_range(), r.center().y, Stroke::new(1.0, p.border));
            return;
        }
        BlockKind::Embed => {
            *changed |= crate::embed::show(ui, b, locked, env.asset_dir);
            return;
        }
        BlockKind::Equation => {
            *changed |= crate::math::block(ui, b, locked, size);
            return;
        }
        BlockKind::Button => {
            if crate::button_ui::take_want(b.id) {
                env.actions.push(Action::EditButton(b.id));
            }
            let (run, edit) = crate::button_ui::block(ui, b, locked);
            if run {
                env.actions.push(Action::RunButton(b.id));
            }
            if edit {
                env.actions.push(Action::EditButton(b.id));
            }
            return;
        }
        BlockKind::Board => {
            let out = crate::board::block(ui, b, locked, env.titles);
            *changed |= out.changed;
            if let Some(t) = out.open {
                env.actions.push(Action::OpenNote(t));
            }
            return;
        }
        BlockKind::Image => {
            if b.src.is_empty() {
                match crate::embed::image_empty(ui, b, locked) {
                    crate::embed::ImagePick::Upload => env.actions.push(Action::PickImage(b.id)),
                    crate::embed::ImagePick::Url(u) => {
                        b.src = u;
                        *changed = true;
                    }
                    crate::embed::ImagePick::Nothing => {}
                }
            } else {
                // Imagen subida (archivo en assets/) o de la web: escalar y recortar.
                // En vertical: el bloque vive dentro de una fila (margen + cuerpo).
                *changed |= ui
                    .vertical(|ui| crate::image_block::show(ui, b, env.asset_dir, locked))
                    .inner;
            }
            return;
        }
        BlockKind::Page => {
            let (icon, title) = b
                .target
                .and_then(|t| env.titles.get(&t).cloned())
                .unwrap_or_else(|| {
                    (
                        "📄".into(),
                        if b.target.is_some() {
                            tr("editor.page_deleted").into()
                        } else {
                            tr("editor.creating").into()
                        },
                    )
                });
            let icon = if icon.is_empty() {
                "📄".to_string()
            } else {
                icon
            };
            let gap = 6.0;
            let iw = size * 1.3;
            let galley = ui.painter().layout_no_wrap(
                title,
                egui::FontId::new(size, crate::theme::medium()),
                p.text,
            );
            let total = Vec2::new(iw + gap + galley.size().x, galley.size().y.max(size));
            let (rect, r) = ui.allocate_exact_size(total, Sense::click());
            let hov = r.hovered();
            let col = if hov {
                if ui.visuals().dark_mode {
                    Color32::WHITE
                } else {
                    Color32::BLACK
                }
            } else {
                p.text
            };
            let ic = Rect::from_min_size(rect.min, Vec2::new(iw, rect.height()));
            crate::emoji::paint_icon(ui, ic, &icon, size);
            let tpos = egui::pos2(
                rect.left() + iw + gap,
                rect.center().y - galley.size().y / 2.0,
            );
            ui.painter().galley(tpos, galley.clone(), col);
            // Subrayado una línea más arriba que el del texto por defecto.
            let y = (tpos.y + galley.size().y - 2.0).round();
            ui.painter().line_segment(
                [
                    egui::pos2(tpos.x, y),
                    egui::pos2(tpos.x + galley.size().x, y),
                ],
                egui::Stroke::new(1.0, col),
            );
            if r.clicked()
                && let Some(t) = b.target
            {
                env.actions.push(Action::OpenNote(t));
            }
            if r.hovered()
                && let Some(pv) = b.target.and_then(|t| env.previews.get(&t))
                && let Some(pp) = ui.input(|i| i.pointer.hover_pos())
            {
                preview_card(ui, pp, pv, env.asset_dir);
            }
            r.on_hover_cursor(CursorIcon::PointingHand);
            return;
        }
        BlockKind::Database => {
            if let Some(t) = b.target
                && env.databases.contains_key(&t)
            {
                let comp = pulsar_core::compute(env.databases, t);
                env.db_ui.comps.insert(t, comp);
            }
            match b.target.and_then(|t| env.databases.get_mut(&t)) {
                Some(db) => {
                    let clip: Rect = ui
                        .data(|d| d.get_temp(egui::Id::new("editor-view")))
                        .unwrap_or_else(|| ui.clip_rect());
                    ui.vertical(|ui| {
                        let top = ui.cursor().top();
                        let out = database::embedded(ui, db, env.db_ui);
                        if out.changed {
                            env.changed_dbs.push(db.id);
                        }
                        if out.open {
                            env.actions.push(Action::OpenDb(db.id));
                        }
                        // Las tablas/galerías solo dibujan lo que se ve y fuera de pantalla miden
                        // menos: sin esto el alto de la página cambia al desplazarse, el
                        // desplazamiento se recorta y salta. Se recuerda el alto medido a la vista.
                        let key = egui::Id::new(("db-block-h", b.id));
                        let h = ui.cursor().top() - top;
                        let off = top < clip.top() || top > clip.bottom();
                        let last: Option<f32> = ui.data(|d| d.get_temp(key));
                        match last {
                            Some(l) if off && l > h => {
                                ui.add_space(l - h);
                            }
                            _ => ui.data_mut(|d| d.insert_temp(key, h)),
                        }
                    });
                }
                None => {
                    ui.label(
                        RichText::new(if b.target.is_some() {
                            tr("editor.database_deleted")
                        } else {
                            tr("editor.creating_database")
                        })
                        .color(p.muted),
                    );
                }
            }
            return;
        }
        _ => {}
    }

    // Marcador a la izquierda.
    match b.kind {
        BlockKind::Bullet => {
            let (r, _) = ui.allocate_exact_size(Vec2::new(24.0, line_h), Sense::hover());
            let c = r.center();
            match b.depth % 3 {
                0 => ui.painter().circle_filled(c, 2.8, p.text),
                1 => ui.painter().circle_stroke(c, 2.8, Stroke::new(1.2, p.text)),
                _ => ui.painter().rect_filled(
                    Rect::from_center_size(c, Vec2::splat(5.0)),
                    0.0,
                    p.text,
                ),
            };
        }
        BlockKind::Numbered => {
            let (r, _) = ui.allocate_exact_size(Vec2::new(26.0, line_h), Sense::hover());
            ui.painter().text(
                egui::pos2(r.right() - 5.0, r.center().y),
                Align2::RIGHT_CENTER,
                format!("{num}."),
                FontId::new(size, fam.clone()),
                p.text,
            );
        }
        BlockKind::Todo => {
            let (r, resp) = ui.allocate_exact_size(Vec2::new(26.0, line_h), Sense::click());
            let bx = Rect::from_center_size(r.center(), Vec2::splat(16.0));
            if b.checked {
                ui.painter().rect_filled(bx, 3.0, p.accent);
                ui.painter().text(
                    bx.center(),
                    Align2::CENTER_CENTER,
                    "✔",
                    FontId::proportional(12.0),
                    Color32::WHITE,
                );
            } else {
                ui.painter().rect_stroke(
                    bx,
                    3.0,
                    Stroke::new(1.5, p.muted),
                    egui::StrokeKind::Inside,
                );
            }
            if resp.clicked() && !locked {
                b.checked = !b.checked;
                *changed = true;
            }
        }
        BlockKind::Toggle => {
            let (r, resp) = ui.allocate_exact_size(Vec2::new(24.0, line_h), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(
                    Rect::from_center_size(r.center(), Vec2::splat(20.0)),
                    3.0,
                    p.hover,
                );
            }
            let c = r.center();
            let pts = if b.checked {
                vec![
                    egui::pos2(c.x - 5.0, c.y - 3.0),
                    egui::pos2(c.x + 5.0, c.y - 3.0),
                    egui::pos2(c.x, c.y + 4.0),
                ]
            } else {
                vec![
                    egui::pos2(c.x - 3.0, c.y - 5.0),
                    egui::pos2(c.x + 4.0, c.y),
                    egui::pos2(c.x - 3.0, c.y + 5.0),
                ]
            };
            ui.painter()
                .add(Shape::convex_polygon(pts, p.text, Stroke::NONE));
            if resp.clicked() {
                b.checked = !b.checked;
                *changed = true;
            }
        }
        BlockKind::Quote => {
            ui.add_space(14.0);
        }
        _ => {}
    }

    let heading = matches!(b.kind, BlockKind::H1 | BlockKind::H2 | BlockKind::H3);
    let style = markdown::Style {
        size,
        family: if heading { bfam.clone() } else { fam.clone() },
        bold_family: bfam.clone(),
        color: if b.kind == BlockKind::Todo && b.checked {
            p.muted
        } else {
            color_pair(b.color).map(|c| c.0).unwrap_or(p.text)
        },
        strike_all: b.kind == BlockKind::Todo && b.checked,
        mono: b.kind == BlockKind::Code,
    };
    let id = tid(b.id);
    let has_focus = ctx.memory(|m| m.has_focus(id));
    let hint = match b.kind {
        BlockKind::Paragraph if has_focus => tr("editor.type_for_commands"),
        BlockKind::H1 => tr("editor.heading_1"),
        BlockKind::H2 => tr("editor.heading_2"),
        BlockKind::H3 => tr("editor.heading_3"),
        BlockKind::Bullet | BlockKind::Numbered => tr("editor.list"),
        BlockKind::Todo => tr("editor.task"),
        BlockKind::Toggle => tr("editor.toggle"),
        BlockKind::Quote => tr("editor.quote"),
        BlockKind::Code => tr("editor.code"),
        _ => "",
    };

    let edit = |ui: &mut Ui, b: &mut Block| -> egui::text_edit::TextEditOutput {
        let mut layouter = |ui: &Ui, text: &str, wrap: f32| {
            let mut job = markdown::job(text, &style, has_focus, &p);
            job.wrap.max_width = wrap;
            ui.fonts(|f| f.layout_job(job))
        };
        let out = egui::TextEdit::multiline(&mut b.text)
            .id(id)
            .frame(false)
            .desired_rows(1)
            .desired_width(f32::INFINITY)
            .lock_focus(true)
            .interactive(!locked)
            .font(FontId::new(size, style.family.clone()))
            .hint_text(RichText::new(hint).color(p.faint))
            .margin(egui::Margin::symmetric(0, 3))
            .layouter(&mut layouter)
            .show(ui);
        crate::emoji::overlay(ui, &out.galley, out.galley_pos);
        out
    };

    let out = match b.kind {
        BlockKind::Code => {
            theme::frame(color_pair(b.bg).map(|c| c.1).unwrap_or(p.code_bg), 12, 4)
                .show(ui, |ui| edit(ui, b))
                .inner
        }
        BlockKind::Callout => {
            theme::frame(color_pair(b.bg).map(|c| c.1).unwrap_or(p.callout_bg), 12, 4)
                .show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        let r = crate::emoji::icon(ui, &b.src, size * 1.1, Sense::click());
                        let pid = egui::Id::new(("callout-icon", b.id));
                        if r.clicked() && !locked {
                            ui.memory_mut(|m| m.toggle_popup(pid));
                        }
                        egui::popup_below_widget(
                            ui,
                            pid,
                            &r,
                            egui::PopupCloseBehavior::CloseOnClickOutside,
                            |ui| {
                                if let Some(e) = crate::page::emoji_grid(ui) {
                                    b.src = e;
                                    *changed = true;
                                    ui.memory_mut(|m| m.close_popup());
                                }
                            },
                        );
                        edit(ui, b)
                    })
                    .inner
                })
                .inner
        }
        _ => match color_pair(b.bg) {
            Some((_, bg)) => {
                egui::Frame::new()
                    .fill(bg)
                    .corner_radius(4)
                    .inner_margin(egui::Margin::symmetric(4, 0))
                    .show(ui, |ui| edit(ui, b))
                    .inner
            }
            None => edit(ui, b),
        },
    };

    link_clicks(ui, b, &out, has_focus, env);
    link_icons(ui, b, &out, env);
    selection_bar(ui, b, i, &out, ops, changed);
    if let Some(url) = r_pasted
        && out.response.has_focus()
        && out.response.changed()
        && let Some(cr) = out.cursor_range
    {
        let end = cr.primary.ccursor.index;
        let start = end.saturating_sub(url.chars().count());
        if b.text.chars().skip(start).take(end - start).eq(url.chars()) {
            let c = out
                .galley
                .pos_from_cursor(&out.galley.from_ccursor(cr.primary.ccursor));
            let at = out.galley_pos + c.left_bottom().to_vec2() + Vec2::new(0.0, 6.0);
            st.paste_link = Some(PasteLink {
                block: b.id,
                url,
                start,
                at: at - r_origin,
            });
        }
    }

    if b.kind == BlockKind::Quote {
        let r = out.response.rect;
        ui.painter()
            .vline(r.left() - 10.0, r.y_range(), Stroke::new(3.0, p.text));
    }

    if out.response.changed() {
        *changed = true;
        if apply_shortcut(b) {
            if b.kind == BlockKind::Divider {
                ops.push(RowOp::DividerFrom(i));
            } else {
                st.pending_focus = Some((b.id, 0));
            }
        }
    }
    if out.response.has_focus() {
        let rows = &out.galley.rows;
        if let (Some(first), Some(last)) = (rows.first(), rows.last()) {
            let total = b.text.chars().count();
            let first_end = first.char_count_excluding_newline();
            let last_start = total.saturating_sub(last.char_count_excluding_newline());
            st.rows = Some((b.id, first_end, last_start));
        }
    }

    // Menú "/" junto al bloque con foco.
    if let (Some((si, _)), Some(cmds)) = (slash, cmds)
        && *si == i
    {
        slash_menu(&ctx, out.response.rect, cmds, st, i, b.id, ops);
    }
}

/// Enlaces del texto: al pasar se ve la dirección; un clic los abre (con el bloque
/// sin foco, o con Ctrl pulsado mientras se edita).
/// Barra flotante al seleccionar texto: muestra el tipo del bloque (y lo cambia) y da formato.
fn selection_bar(
    ui: &mut Ui,
    b: &mut Block,
    i: usize,
    out: &egui::text_edit::TextEditOutput,
    ops: &mut Vec<RowOp>,
    changed: &mut bool,
) {
    if !b.kind.is_text() || b.kind == BlockKind::Code {
        return;
    }
    let ctx = ui.ctx().clone();
    let p = pal();
    let eid = tid(b.id);
    let pin_id = egui::Id::new(("selbar-pin", b.id));
    let focused = out.response.has_focus();
    let r = &out.response;
    if r.dragged() || r.drag_stopped() {
        ctx.data_mut(|d| d.insert_temp(pin_id, true));
    }
    let pinned: bool = ctx.data(|d| d.get_temp(pin_id)).unwrap_or(false);
    if pinned && !focused {
        // un clic fuera del texto y de la barra suelta el anclaje
        let bar_rect: Option<egui::Rect> =
            ctx.memory(|m| m.area_rect(egui::Id::new(("selbar", b.id))));
        let clicked_out = ctx.input(|i| i.pointer.any_pressed())
            && ctx
                .input(|i| i.pointer.interact_pos())
                .is_some_and(|p| !r.rect.contains(p) && !bar_rect.is_some_and(|b| b.contains(p)));
        if clicked_out {
            ctx.data_mut(|d| d.insert_temp(pin_id, false));
            return;
        }
    }
    if !focused && !pinned {
        return;
    }
    let Some(range) = egui::TextEdit::load_state(&ctx, eid).and_then(|s| s.cursor.char_range())
    else {
        return;
    };
    let (lo, hi) = (
        range.primary.index.min(range.secondary.index),
        range.primary.index.max(range.secondary.index),
    );
    if lo == hi {
        ctx.data_mut(|d| d.insert_temp(pin_id, false));
        return;
    }
    let top = out
        .galley
        .pos_from_cursor(&out.galley.from_ccursor(egui::text::CCursor::new(lo)));
    let anchor = out.galley_pos + top.left_top().to_vec2();
    let menu_id = egui::Id::new(("selbar-types", b.id));
    let menu_open: bool = ctx.data(|d| d.get_temp(menu_id)).unwrap_or(false);
    let mut act: Option<BlockKind> = None;
    let mut wrap: Option<&'static str> = None;
    let area = egui::Area::new(egui::Id::new(("selbar", b.id)))
        .order(egui::Order::Foreground)
        .pivot(egui::Align2::LEFT_BOTTOM)
        .fixed_pos(anchor + Vec2::new(0.0, -6.0))
        .constrain(true)
        .show(&ctx, |ui| {
            egui::Frame::popup(ui.style())
                .inner_margin(egui::Margin::symmetric(6, 4))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        let r = ui.add(
                            egui::Button::image_and_text(
                                icons::img(kind_icon(b.kind), 14.0, p.muted),
                                RichText::new(format!("{}  ▾", b.kind.label())).size(13.0),
                            )
                            .frame(false),
                        );
                        if r.clicked() {
                            ctx.data_mut(|d| d.insert_temp(menu_id, !menu_open));
                        }
                        ui.separator();
                        for (label, marker) in [("B", "**"), ("I", "*"), ("<>", "`"), ("S", "~~")] {
                            let rt = match label {
                                "B" => RichText::new(label).strong(),
                                "I" => RichText::new(label).italics(),
                                "S" => RichText::new(label).strikethrough(),
                                _ => RichText::new(label).monospace(),
                            };
                            if ui
                                .add(egui::Button::new(rt.size(13.0)).frame(false))
                                .clicked()
                            {
                                wrap = Some(marker);
                            }
                        }
                    });
                });
        });
    let bar_rect = area.response.rect;
    // Lista de tipos (panel propio bajo la barra).
    let mut list_rect = None;
    if menu_open {
        let la = egui::Area::new(egui::Id::new(("selbar-list", b.id)))
            .order(egui::Order::Foreground)
            .fixed_pos(bar_rect.left_bottom() + Vec2::new(0.0, 4.0))
            .constrain(true)
            .show(&ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_min_width(190.0);
                    for k in [
                        BlockKind::Paragraph,
                        BlockKind::H1,
                        BlockKind::H2,
                        BlockKind::H3,
                        BlockKind::Bullet,
                        BlockKind::Numbered,
                        BlockKind::Todo,
                        BlockKind::Toggle,
                        BlockKind::Quote,
                        BlockKind::Code,
                        BlockKind::Callout,
                    ] {
                        let on = k == b.kind;
                        if menu_row(ui, kind_icon(k), k.label(), if on { "✓" } else { "" }, None)
                            .clicked()
                        {
                            act = Some(k);
                        }
                    }
                });
            });
        list_rect = Some(la.response.rect);
    }
    // Mientras se pulsa la barra, el texto pierde el foco: se mantiene visible hasta actuar.
    let pressed_in = ctx.input(|i| {
        i.pointer.any_pressed()
            && i.pointer
                .interact_pos()
                .is_some_and(|q| bar_rect.contains(q) || list_rect.is_some_and(|r| r.contains(q)))
    });
    let pressed_out = ctx.input(|i| {
        i.pointer.any_pressed()
            && i.pointer.interact_pos().is_some_and(|q| {
                !bar_rect.contains(q)
                    && !list_rect.is_some_and(|r| r.contains(q))
                    && !out.response.rect.contains(q)
            })
    });
    if pressed_in {
        ctx.data_mut(|d| d.insert_temp(pin_id, true));
    }
    if pressed_out || ctx.input(|i| i.key_pressed(Key::Escape)) {
        ctx.data_mut(|d| {
            d.insert_temp(pin_id, false);
            d.insert_temp(menu_id, false);
        });
    }
    if let Some(m) = wrap {
        let t = &mut b.text;
        let (a, z) = (byte_idx(t, lo), byte_idx(t, hi));
        t.insert_str(z, m);
        t.insert_str(a, m);
        let n = m.chars().count();
        set_cursor(&ctx, b.id, lo + n, hi + n);
        ctx.memory_mut(|mem| mem.request_focus(eid));
        ctx.data_mut(|d| d.insert_temp(pin_id, false));
        *changed = true;
    }
    if let Some(k) = act {
        ops.push(RowOp::TurnInto(i, k));
        ctx.data_mut(|d| {
            d.insert_temp(menu_id, false);
            d.insert_temp(pin_id, false);
        });
        ctx.memory_mut(|mem| mem.request_focus(eid));
    }
}

/// Pinta el icono real de la página o base de datos enlazada en el hueco (un espacio ancho)
/// que deja el comienzo del texto del enlace.
fn link_icons(ui: &Ui, b: &Block, out: &egui::text_edit::TextEditOutput, env: &Env) {
    if !b.text.contains("](pulsar:") {
        return;
    }
    for l in markdown::link_spans(&b.text) {
        let Some(target) = l.url.strip_prefix("pulsar:") else {
            continue;
        };
        if !b.text[l.label.clone()].starts_with(LINK_GAP) {
            continue;
        }
        let Some((kind, id)) = target.split_once('/') else {
            continue;
        };
        let Ok(id) = id.parse::<Id>() else { continue };
        let icon = match kind {
            "note" => env
                .titles
                .get(&id)
                .map(|t| t.0.clone())
                .filter(|i| !i.is_empty())
                .unwrap_or_else(|| "📄".into()),
            _ => env
                .databases
                .get(&id)
                .map(|d| d.icon.clone())
                .filter(|i| !i.is_empty())
                .unwrap_or_else(|| "🗄️".into()),
        };
        let idx = b.text[..l.label.start].chars().count();
        let cur = out.galley.from_ccursor(egui::text::CCursor::new(idx));
        let r = out
            .galley
            .pos_from_cursor(&cur)
            .translate(out.galley_pos.to_vec2());
        let size = (r.height() * 0.76).min(20.0);
        let rect = Rect::from_min_size(
            egui::pos2(r.left() + 1.0, r.center().y - size / 2.0 + 1.0),
            Vec2::splat(size),
        );
        crate::emoji::paint_icon(ui, rect, &icon, size);
    }
}

/// Tarjeta flotante con portada, ruta, título y el comienzo del contenido de una página.
fn preview_card(ui: &Ui, at: egui::Pos2, pv: &Preview, assets: &Path) {
    let p = pal();
    let ctx = ui.ctx();
    // Pequeño retardo para que no salte al cruzar el cursor por encima.
    let id = egui::Id::new("link-preview");
    let now = ctx.input(|i| i.time);
    let key = (pv.title.clone(), at.x as i32 / 40, at.y as i32 / 40);
    let since: f64 = ctx.data_mut(|d| {
        let prev: Option<((String, i32, i32), f64)> = d.get_temp(id);
        match prev {
            Some((k, t)) if k == key => t,
            _ => {
                d.insert_temp(id, (key, now));
                now
            }
        }
    });
    ctx.data_mut(|d| {
        d.insert_temp(
            id,
            (
                (pv.title.clone(), at.x as i32 / 40, at.y as i32 / 40),
                since,
            ),
        )
    });
    if now - since < 0.35 {
        ctx.request_repaint_after(std::time::Duration::from_millis(60));
        return;
    }
    let w = 300.0;
    let screen = ctx.screen_rect();
    let h_est = 150.0;
    let x = (at.x + 14.0)
        .min(screen.right() - w - 8.0)
        .max(screen.left() + 8.0);
    // Si no cabe debajo, la tarjeta se ancla por su borde inferior (sin hueco con el cursor).
    let above = at.y + 22.0 + h_est > screen.bottom();
    let (pos, pivot) = if above {
        (egui::pos2(x, at.y - 8.0), egui::Align2::LEFT_BOTTOM)
    } else {
        (egui::pos2(x, at.y + 22.0), egui::Align2::LEFT_TOP)
    };
    egui::Area::new(egui::Id::new("link-preview-area"))
        .order(egui::Order::Tooltip)
        .pivot(pivot)
        .fixed_pos(pos)
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(p.card)
                .stroke(egui::Stroke::new(1.0, p.border))
                .corner_radius(10)
                .shadow(egui::epaint::Shadow {
                    offset: [0, 4],
                    blur: 16,
                    spread: 0,
                    color: Color32::from_black_alpha(90),
                })
                .show(ui, |ui| {
                    ui.set_width(w);
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                    if let Some(c) = &pv.cover {
                        let (r, _) = ui.allocate_exact_size(Vec2::new(w, 56.0), Sense::hover());
                        crate::database::paint_cover(
                            ui,
                            r,
                            c,
                            assets,
                            egui::CornerRadius {
                                nw: 10,
                                ne: 10,
                                sw: 0,
                                se: 0,
                            },
                        );
                    }
                    egui::Frame::new()
                        .inner_margin(egui::Margin::symmetric(14, 10))
                        .show(ui, |ui| {
                            ui.set_width(w - 28.0);
                            let (ir, _) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
                            crate::emoji::paint_icon(ui, ir, &pv.icon, 20.0);
                            if !pv.path.is_empty() {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&pv.path).size(11.5).color(p.faint),
                                    )
                                    .truncate(),
                                );
                            }
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&pv.title)
                                        .size(15.0)
                                        .family(crate::theme::medium())
                                        .color(p.text),
                                )
                                .truncate(),
                            );
                            if !pv.lines.is_empty() {
                                ui.add_space(4.0);
                                for l in &pv.lines {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(l).size(12.0).color(p.muted),
                                        )
                                        .truncate(),
                                    );
                                }
                            }
                        });
                });
        });
    ctx.request_repaint();
}

/// Espacio ancho con el que empieza el texto de un enlace interno: ahí se pinta su icono.
const LINK_GAP: char = '\u{2003}';

fn link_clicks(
    ui: &Ui,
    b: &Block,
    out: &egui::text_edit::TextEditOutput,
    had_focus: bool,
    env: &Env,
) {
    // Clic en un enlace interno: lleva a la página tras un instante, salvo que llegue un
    // segundo clic (doble clic = editar el enlace).
    let pend_id = egui::Id::new("link-pending");
    let pending: Option<(String, f64)> = ui.ctx().data(|d| d.get_temp(pend_id));
    if let Some((url, t)) = pending {
        let now = ui.input(|i| i.time);
        if now - t > 0.28 {
            ui.ctx().data_mut(|d| {
                d.remove::<(String, f64)>(pend_id);
                d.insert_temp(egui::Id::new("nav-link"), url);
            });
        } else {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(40));
        }
    }
    let Some(pp) = out.response.hover_pos() else {
        return;
    };
    let spans = markdown::link_spans(&b.text);
    if spans.is_empty() {
        return;
    }
    let rel = pp - out.galley_pos;
    if !out.galley.rect.expand(2.0).contains(rel.to_pos2()) {
        return;
    }
    let cur = out.galley.cursor_from_pos(rel);
    let mut k = cur.ccursor.index;
    if rel.x < out.galley.pos_from_cursor(&cur).left() {
        k = k.saturating_sub(1);
    }
    let byte = byte_idx(&b.text, k);
    let Some(l) = spans.iter().find(|l| l.label.contains(&byte)) else {
        return;
    };
    let ctrl = ui.input(|i| i.modifiers.command);
    if !had_focus || ctrl {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let internal = l.url.starts_with("pulsar:");
    let tip = if internal {
        String::new()
    } else if had_focus {
        crate::i18n::tr_args("editor.ctrl_click_to_open", &[("n0", l.url.to_string())])
    } else {
        l.url.clone()
    };
    if !internal {
        out.response.clone().on_hover_text_at_pointer(tip);
    } else if let Some(pv) = l
        .url
        .strip_prefix("pulsar:note/")
        .or_else(|| l.url.strip_prefix("pulsar:db/"))
        .and_then(|i| i.parse::<Id>().ok())
        .and_then(|i| env.previews.get(&i))
    {
        preview_card(ui, pp, pv, env.asset_dir);
    }
    let dragged = ui
        .input(|i| i.pointer.press_origin().zip(i.pointer.interact_pos()))
        .is_some_and(|(a, z)| a.distance(z) > 4.0);
    if internal && out.response.double_clicked() {
        ui.ctx().data_mut(|d| d.remove::<(String, f64)>(pend_id));
    } else if internal && out.response.clicked() && !dragged {
        let now = ui.input(|i| i.time);
        ui.ctx()
            .data_mut(|d| d.insert_temp(pend_id, (l.url.clone(), now)));
        if !had_focus {
            ui.ctx().memory_mut(|m| m.surrender_focus(out.response.id));
        }
    } else if out.response.clicked() && !dragged && (!had_focus || ctrl) {
        if internal {
            ui.ctx()
                .data_mut(|d| d.insert_temp(egui::Id::new("nav-link"), l.url.clone()));
        } else {
            ui.ctx().open_url(egui::OpenUrl::new_tab(&l.url));
        }
        if !had_focus {
            ui.ctx().memory_mut(|m| m.surrender_focus(out.response.id));
        }
    }
}

/// Reemplaza los caracteres `[start, end)` de `s`.
fn replace_chars(s: &mut String, start: usize, end: usize, with: &str) {
    let (a, z) = (byte_idx(s, start), byte_idx(s, end));
    s.replace_range(a..z, with);
}

/// Menú "Pegar como" (Enlace · Mención · Marcador) junto a una URL recién pegada.
fn paste_menu(
    ctx: &egui::Context,
    note: &mut Note,
    st: &mut EditorState,
    origin: egui::Pos2,
) -> bool {
    let Some(pl) = st.paste_link.clone() else {
        return false;
    };
    let n = pl.url.chars().count();
    let Some(bi) = note.blocks.iter().position(|b| b.id == pl.block) else {
        st.paste_link = None;
        return false;
    };
    // Si el texto ya no está donde se pegó (se siguió escribiendo), el menú sobra.
    let still = note.blocks[bi]
        .text
        .chars()
        .skip(pl.start)
        .take(n)
        .eq(pl.url.chars())
        && note.blocks[bi].kind.is_text();
    if !still || ctx.input(|i| i.key_pressed(Key::Escape)) {
        st.paste_link = None;
        return false;
    }
    let p = pal();
    let playable = crate::embed::player(&pl.url).map(|p| p.service);
    let title = crate::embed::title(ctx, &pl.url);
    let mut pick: Option<u8> = None;
    let area = egui::Area::new(egui::Id::new("paste-as"))
        .order(egui::Order::Foreground)
        .fixed_pos(origin + pl.at)
        .constrain(true)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style())
                .fill(p.bg)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(10)
                .inner_margin(egui::Margin::same(6))
                .show(ui, |ui| {
                    ui.set_width(220.0);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.horizontal(|ui| {
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(tr("editor.paste_as"))
                                .size(11.5)
                                .color(p.muted),
                        );
                    });
                    ui.add_space(4.0);
                    let mention = match &title {
                        Some(t) => crate::i18n::tr_args("editor.mention", &[("t", t.to_string())]),
                        None => tr("editor.mention_loading_title").to_string(),
                    };
                    let items: [(u8, egui::ImageSource<'static>, String); 4] = [
                        (1, icons::at(), mention),
                        (2, icons::feed(), tr("editor.bookmark").to_string()),
                        (
                            3,
                            icons::layout_grid(),
                            match playable {
                                Some(s) => {
                                    crate::i18n::tr_args("editor.embed", &[("s", s.to_string())])
                                }
                                None => tr("editor.embed_2").to_string(),
                            },
                        ),
                        (0, icons::link(), "URL".to_string()),
                    ];
                    for (k, icon, label) in items {
                        let (rect, resp) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 32.0),
                            Sense::click(),
                        );
                        if resp.hovered() {
                            ui.painter().rect_filled(rect, 6.0, p.hover);
                        }
                        icons::paint(
                            ui,
                            icon,
                            Rect::from_center_size(
                                egui::pos2(rect.left() + 18.0, rect.center().y),
                                Vec2::splat(15.0),
                            ),
                            p.muted,
                        );
                        let g =
                            ui.painter()
                                .layout_no_wrap(label, FontId::proportional(13.5), p.text);
                        let clip = rect.shrink2(Vec2::new(8.0, 0.0));
                        ui.painter().with_clip_rect(clip).galley(
                            egui::pos2(rect.left() + 36.0, rect.center().y - g.size().y / 2.0),
                            g,
                            p.text,
                        );
                        if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                            pick = Some(k);
                        }
                    }
                });
        });
    let outside = ctx.input(|i| i.pointer.any_pressed())
        && ctx
            .pointer_interact_pos()
            .is_some_and(|pp| !area.response.rect.contains(pp));
    let Some(k) = pick else {
        if outside {
            st.paste_link = None;
        }
        return false;
    };
    st.paste_link = None;
    let b = &mut note.blocks[bi];
    match k {
        1 => {
            let label = title
                .or_else(|| crate::embed::host(&pl.url))
                .unwrap_or_else(|| pl.url.clone())
                .replace(['[', ']'], "");
            let md = format!("[{label}]({})", pl.url);
            replace_chars(&mut b.text, pl.start, pl.start + n, &md);
            st.pending_focus = Some((b.id, pl.start + md.chars().count()));
        }
        2 | 3 => {
            // 2 = marcador (tarjeta), 3 = embed (la página dentro de la nota).
            let mode = if k == 2 { 1 } else { 2 };
            replace_chars(&mut b.text, pl.start, pl.start + n, "");
            if b.text.trim().is_empty() {
                b.kind = BlockKind::Embed;
                b.text.clear();
                b.src = pl.url;
                b.mode = mode;
            } else {
                let mut e = Block::new(BlockKind::Embed);
                e.src = pl.url;
                e.mode = mode;
                e.depth = b.depth;
                e.group = b.group;
                e.col = b.col;
                e.colw = b.colw;
                note.blocks.insert(bi + 1, e);
            }
            ctx.memory_mut(|m| m.surrender_focus(tid(pl.block)));
        }
        _ => {
            st.pending_focus = Some((b.id, pl.start + n));
        }
    }
    true
}

/// Menú de comandos "/" al estilo Notion/BlockNote: grupos, icono en caja, título,
/// descripción y atajo de markdown a la derecha.
fn slash_menu(
    ctx: &egui::Context,
    anchor: Rect,
    cmds: &[SlashItem],
    st: &mut EditorState,
    i: usize,
    block: Id,
    ops: &mut Vec<RowOp>,
) {
    let p = pal();
    let w = 330.0;
    let max_h = 360.0;
    let screen = ctx.screen_rect();
    let below = anchor.bottom() + max_h + 16.0 < screen.bottom();
    let (pos, pivot) = if below {
        (anchor.left_bottom() + Vec2::new(0.0, 6.0), Align2::LEFT_TOP)
    } else {
        (anchor.left_top() - Vec2::new(0.0, 6.0), Align2::LEFT_BOTTOM)
    };
    let pos = egui::pos2(pos.x.min(screen.right() - w - 16.0), pos.y);
    let area = egui::Area::new(egui::Id::new("slash-menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .pivot(pivot)
        .constrain(true)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style())
                .fill(p.bg)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(10)
                .inner_margin(egui::Margin::same(6))
                .show(ui, |ui| {
                    ui.set_width(w);
                    if cmds.is_empty() {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(tr("editor.no_results"))
                                .color(p.muted)
                                .size(13.5),
                        );
                        ui.add_space(6.0);
                        return;
                    }
                    egui::ScrollArea::vertical()
                        .max_height(max_h)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            let mut last_group = "";
                            for (k, c) in cmds.iter().enumerate() {
                                if c.group != last_group {
                                    last_group = c.group;
                                    ui.add_space(if k == 0 { 2.0 } else { 8.0 });
                                    ui.horizontal(|ui| {
                                        ui.add_space(8.0);
                                        ui.label(
                                            RichText::new(c.group)
                                                .size(11.5)
                                                .color(p.muted)
                                                .family(theme::semibold()),
                                        );
                                    });
                                    ui.add_space(4.0);
                                }
                                let (rect, resp) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 46.0),
                                    Sense::click(),
                                );
                                let sel = k == st.slash_sel;
                                if resp.hovered() && ui.input(|i| i.pointer.delta() != Vec2::ZERO) {
                                    st.slash_sel = k;
                                }
                                if sel {
                                    ui.painter().rect_filled(rect, 6.0, p.selected);
                                    resp.scroll_to_me(None);
                                }
                                let bx = Rect::from_min_size(
                                    egui::pos2(rect.left() + 6.0, rect.center().y - 18.0),
                                    Vec2::splat(36.0),
                                );
                                ui.painter().rect(
                                    bx,
                                    6.0,
                                    p.bg,
                                    Stroke::new(1.0, p.border),
                                    egui::StrokeKind::Inside,
                                );
                                icons::paint(
                                    ui,
                                    c.icon.clone(),
                                    Rect::from_center_size(bx.center(), Vec2::splat(18.0)),
                                    p.text,
                                );
                                let tx = bx.right() + 12.0;
                                ui.painter().text(
                                    egui::pos2(tx, rect.center().y - 8.0),
                                    Align2::LEFT_CENTER,
                                    &c.label,
                                    FontId::new(14.0, theme::medium()),
                                    p.text,
                                );
                                ui.painter().text(
                                    egui::pos2(tx, rect.center().y + 9.0),
                                    Align2::LEFT_CENTER,
                                    &c.desc,
                                    FontId::proportional(12.0),
                                    p.muted,
                                );
                                if !c.badge.is_empty() {
                                    let g = ui.painter().layout_no_wrap(
                                        c.badge.to_string(),
                                        FontId::monospace(11.0),
                                        p.muted,
                                    );
                                    let br = Rect::from_min_size(
                                        egui::pos2(
                                            rect.right() - 10.0 - g.size().x - 10.0,
                                            rect.center().y - 10.0,
                                        ),
                                        Vec2::new(g.size().x + 10.0, 20.0),
                                    );
                                    ui.painter().rect(
                                        br,
                                        4.0,
                                        p.hover,
                                        Stroke::new(1.0, p.border),
                                        egui::StrokeKind::Inside,
                                    );
                                    ui.painter()
                                        .galley(br.center() - g.size() / 2.0, g, p.muted);
                                }
                                if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                    ops.push(RowOp::Slash(i, c.cmd.clone()));
                                }
                            }
                            ui.add_space(2.0);
                        });
                });
        });
    st.slash_rect = Some((block, area.response.rect));
}

/// Acción del menú de un bloque.
#[derive(Clone, Copy, PartialEq)]
enum BAct {
    Duplicate,
    Up,
    Down,
    Uncolumn,
    Delete,
    Turn(BlockKind),
    Columns(u8),
    Equation,
}

fn push_act(ops: &mut Vec<RowOp>, i: usize, a: BAct) {
    ops.push(match a {
        BAct::Duplicate => RowOp::Duplicate(i),
        BAct::Up => RowOp::Move(i, true),
        BAct::Down => RowOp::Move(i, false),
        BAct::Uncolumn => RowOp::Uncolumn(i),
        BAct::Delete => RowOp::Delete(i),
        BAct::Turn(k) => RowOp::TurnInto(i, k),
        BAct::Columns(n) => RowOp::Slash(i, Cmd::Columns(n)),
        BAct::Equation => RowOp::Slash(i, Cmd::Equation),
    });
}

/// Fila del menú con icono, texto y, a la derecha, un atajo o una marca.
fn menu_row(
    ui: &mut Ui,
    icon: egui::ImageSource<'static>,
    text: &str,
    right: &str,
    color: Option<egui::Color32>,
) -> egui::Response {
    let p = pal();
    let mut b = egui::Button::image_and_text(
        icons::img(icon, 15.0, color.unwrap_or(p.muted)),
        RichText::new(text)
            .size(13.5)
            .color(color.unwrap_or(p.text)),
    )
    .frame(true)
    .min_size(Vec2::new(ui.available_width().max(238.0), 30.0));
    if !right.is_empty() {
        b = b.shortcut_text(RichText::new(right).size(12.5).color(p.faint));
    }
    ui.add(b).on_hover_cursor(CursorIcon::PointingHand)
}

const COLOR_KEYS: [&str; 10] = [
    "editor.color_default",
    "editor.color_gray",
    "editor.color_brown",
    "editor.color_orange",
    "editor.color_yellow",
    "editor.color_green",
    "editor.color_blue",
    "editor.color_purple",
    "editor.color_pink",
    "editor.color_red",
];

/// Colores de un bloque: (texto, fondo). `None` = el de por defecto.
fn color_pair(idx: u8) -> Option<(egui::Color32, egui::Color32)> {
    (idx != 0)
        .then(|| theme::tag_colors(idx - 1))
        .map(|(bg, fg)| (fg, bg))
}

/// Una opción de color: muestra («A» con el color o cuadro de fondo), nombre y marca.
fn color_row(ui: &mut Ui, idx: u8, is_bg: bool, on: bool, label: &str) -> bool {
    let p = pal();
    let (r, resp) = ui.allocate_exact_size(
        Vec2::new(ui.available_width().max(210.0), 28.0),
        Sense::click(),
    );
    if resp.hovered() {
        ui.painter().rect_filled(r, 4.0, p.hover);
    }
    let sw = Rect::from_center_size(egui::pos2(r.left() + 18.0, r.center().y), Vec2::splat(20.0));
    let (fg, bg) = color_pair(idx).unwrap_or((p.text, p.card));
    if is_bg {
        ui.painter().rect_filled(sw, 4.0, bg);
        ui.painter().rect_stroke(
            sw,
            4.0,
            Stroke::new(1.0, p.border),
            egui::StrokeKind::Inside,
        );
    } else {
        ui.painter().rect_stroke(
            sw,
            4.0,
            Stroke::new(1.0, p.border),
            egui::StrokeKind::Inside,
        );
    }
    let a = if is_bg { p.text } else { fg };
    ui.painter().text(
        sw.center(),
        Align2::CENTER_CENTER,
        "A",
        FontId::proportional(13.0),
        a,
    );
    ui.painter().text(
        egui::pos2(r.left() + 36.0, r.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.5),
        p.text,
    );
    if on {
        ui.painter().text(
            egui::pos2(r.right() - 10.0, r.center().y),
            Align2::RIGHT_CENTER,
            "✓",
            FontId::proportional(13.0),
            p.accent,
        );
    }
    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// Submenú «Color»: últimos usados, color del texto y color del fondo.
fn color_menu(ui: &mut Ui, i: usize, (cur_fg, cur_bg): (u8, u8), ops: &mut Vec<RowOp>) -> bool {
    let p = pal();
    ui.set_width(220.0);
    ui.spacing_mut().item_spacing = Vec2::new(0.0, 1.0);
    let lid = egui::Id::new("bm-last-colors");
    let last: Vec<(bool, u8)> = ui.data(|d| d.get_temp(lid)).unwrap_or_default();
    let mut pick: Option<(bool, u8)> = None;
    let head = |ui: &mut Ui, t: &str| {
        ui.label(
            RichText::new(t)
                .size(11.5)
                .color(p.muted)
                .family(theme::semibold()),
        );
    };
    if !last.is_empty() {
        head(ui, tr("editor.color_last"));
        for (is_bg, idx) in &last {
            let name = tr(COLOR_KEYS[*idx as usize % 10]);
            let label = if *is_bg {
                crate::i18n::tr_args("editor.color_bg_named", &[("c", name.to_string())])
            } else {
                crate::i18n::tr_args("editor.color_text_named", &[("c", name.to_string())])
            };
            let on = if *is_bg {
                cur_bg == *idx
            } else {
                cur_fg == *idx
            };
            if color_row(ui, *idx, *is_bg, on, &label) {
                pick = Some((*is_bg, *idx));
            }
        }
        ui.add_space(4.0);
    }
    head(ui, tr("editor.color_text"));
    for idx in 0..10u8 {
        if color_row(ui, idx, false, cur_fg == idx, tr(COLOR_KEYS[idx as usize])) {
            pick = Some((false, idx));
        }
    }
    ui.add_space(4.0);
    head(ui, tr("editor.color_background"));
    for idx in 0..10u8 {
        if color_row(ui, idx, true, cur_bg == idx, tr(COLOR_KEYS[idx as usize])) {
            pick = Some((true, idx));
        }
    }
    let Some((is_bg, idx)) = pick else {
        return false;
    };
    ops.push(if is_bg {
        RowOp::Color(i, None, Some(idx))
    } else {
        RowOp::Color(i, Some(idx), None)
    });
    if idx != 0 {
        let mut l = last;
        l.retain(|x| *x != (is_bg, idx));
        l.insert(0, (is_bg, idx));
        l.truncate(3);
        ui.data_mut(|d| d.insert_temp(lid, l));
    }
    true
}

/// Menú del asa de un bloque (como el de Notion): buscador, «Convertir en», acciones y
/// el recuento de palabras. Devuelve `true` si se eligió algo (hay que cerrarlo).
fn block_menu(
    ui: &mut Ui,
    kind: BlockKind,
    in_cols: bool,
    i: usize,
    stats: (usize, usize),
    colors: (u8, u8),
    ops: &mut Vec<RowOp>,
) -> bool {
    let p = pal();
    ui.set_min_width(250.0);
    ui.spacing_mut().button_padding = Vec2::new(8.0, 5.0);
    ui.spacing_mut().item_spacing = Vec2::new(0.0, 1.0);
    let qid = egui::Id::new("bm-search");
    let mut q: String = ui.data(|d| d.get_temp(qid)).unwrap_or_default();
    let mut chosen = false;

    // Buscador de acciones.
    let sr = egui::Frame::new()
        .stroke(Stroke::new(1.0, p.accent.gamma_multiply(0.8)))
        .corner_radius(6)
        .inner_margin(egui::Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut q)
                    .frame(false)
                    .hint_text(tr("editor.search_actions"))
                    .desired_width(f32::INFINITY),
            )
        })
        .inner;
    if ui.memory(|m| m.focused().is_none()) {
        sr.request_focus();
    }
    let enter = sr.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    ui.add_space(4.0);

    // Opciones de «Convertir en» (solo en bloques de texto).
    let mut turn: Vec<(egui::ImageSource<'static>, String, BAct)> = Vec::new();
    if kind.is_text() {
        use BlockKind::*;
        for k in [
            Paragraph, H1, H2, H3, Bullet, Numbered, Todo, Toggle, Code, Quote, Callout,
        ] {
            turn.push((kind_icon(k), k.label().to_string(), BAct::Turn(k)));
        }
        turn.push((
            icons::sigma(),
            tr("editor.block_equation").to_string(),
            BAct::Equation,
        ));
        for n in 2u8..=5 {
            let ic = if n == 2 {
                icons::columns2()
            } else {
                icons::columns3()
            };
            turn.push((
                ic,
                crate::i18n::tr_args("editor.n_columns", &[("n", n.to_string())]),
                BAct::Columns(n),
            ));
        }
    }
    let mut acts: Vec<(
        egui::ImageSource<'static>,
        String,
        &'static str,
        Option<egui::Color32>,
        BAct,
    )> = vec![
        (
            icons::copy_plus(),
            tr("editor.duplicate").to_string(),
            "Ctrl+D",
            None,
            BAct::Duplicate,
        ),
        (
            icons::arrow_up(),
            tr("editor.move_up").to_string(),
            "",
            None,
            BAct::Up,
        ),
        (
            icons::arrow_down(),
            tr("editor.move_down").to_string(),
            "",
            None,
            BAct::Down,
        ),
    ];
    if in_cols {
        acts.push((
            icons::columns2(),
            tr("editor.take_out_of_columns").to_string(),
            "",
            None,
            BAct::Uncolumn,
        ));
    }
    acts.push((
        icons::trash(),
        tr("editor.delete").to_string(),
        "",
        Some(p.danger),
        BAct::Delete,
    ));

    let needle = q.trim().to_lowercase();
    if needle.is_empty() {
        ui.label(
            RichText::new(kind.label())
                .size(11.5)
                .color(p.muted)
                .family(theme::semibold()),
        );
        if !turn.is_empty() {
            crate::db_menus::submenu(ui, icons::shuffle(), tr("editor.turn_into_sub"), "", |ui| {
                ui.set_min_width(210.0);
                for (ic, label, a) in &turn {
                    let on = *a == BAct::Turn(kind);
                    if menu_row(ui, ic.clone(), label, if on { "✓" } else { "" }, None).clicked()
                    {
                        push_act(ops, i, *a);
                        chosen = true;
                        ui.close_menu();
                    }
                }
            });
        }
        if kind.is_text() {
            // Panel lateral propio: los submenús de egui no abren dentro de un popup.
            let oid = egui::Id::new("bm-color-open");
            let open: bool = ui.data(|d| d.get_temp(oid)).unwrap_or(false);
            let r = menu_row(ui, icons::paint_roller(), tr("editor.color"), "›", None);
            if r.clicked() || (r.hovered() && !open) {
                ui.data_mut(|d| d.insert_temp(oid, true));
            } else if !r.hovered() && !open {
                ui.data_mut(|d| d.insert_temp(oid, false));
            }
            if open {
                let area = egui::Area::new(egui::Id::new("bm-color-area"))
                    .order(egui::Order::Foreground)
                    .fixed_pos(egui::pos2(r.rect.right() + 8.0, r.rect.top() - 6.0))
                    .show(ui.ctx(), |ui| {
                        egui::Frame::popup(ui.style())
                            .show(ui, |ui| color_menu(ui, i, colors, ops))
                            .inner
                    });
                chosen |= area.inner;
                // Se cierra al mover el ratón a otra fila del menú principal.
                let on_panel = area.response.rect.expand(4.0);
                if let Some(pp) = ui.ctx().pointer_hover_pos()
                    && !r.hovered()
                    && !on_panel.contains(pp)
                    && ui.min_rect().contains(pp)
                {
                    ui.data_mut(|d| d.insert_temp(oid, false));
                }
            }
        }
        ui.add(egui::Separator::default().spacing(5.0));
        for (ic, label, key, color, a) in &acts {
            if menu_row(ui, ic.clone(), label, key, *color).clicked() {
                push_act(ops, i, *a);
                chosen = true;
            }
        }
    } else {
        // Con búsqueda: una sola lista con todo lo que coincide.
        let found: Vec<(
            egui::ImageSource<'static>,
            String,
            &str,
            Option<egui::Color32>,
            BAct,
        )> = turn
            .iter()
            .map(|(ic, l, a)| (ic.clone(), l.clone(), "", None, *a))
            .chain(acts.iter().cloned())
            .filter(|(_, l, ..)| l.to_lowercase().contains(&needle))
            .collect();
        if found.is_empty() {
            ui.label(
                RichText::new(tr("editor.no_actions"))
                    .size(12.5)
                    .color(p.faint),
            );
        }
        for (n, (ic, label, key, color, a)) in found.iter().enumerate() {
            if menu_row(ui, ic.clone(), label, key, *color).clicked() || (enter && n == 0) {
                push_act(ops, i, *a);
                chosen = true;
            }
        }
    }

    // Pie: tamaño del bloque.
    if kind.is_text() {
        ui.add(egui::Separator::default().spacing(5.0));
        ui.label(
            RichText::new(crate::i18n::tr_args(
                "editor.block_stats",
                &[("w", stats.0.to_string()), ("c", stats.1.to_string())],
            ))
            .size(11.5)
            .color(p.faint),
        );
    }
    ui.data_mut(|d| d.insert_temp(qid, q));
    chosen
}

fn first_text_before(note: &Note, visible: &[usize], i: usize) -> Option<usize> {
    let pos = visible.iter().position(|&v| v == i)?;
    visible[..pos]
        .iter()
        .rev()
        .copied()
        .find(|&j| note.blocks[j].kind.is_text())
}

fn first_text_after(note: &Note, visible: &[usize], i: usize) -> Option<usize> {
    let pos = visible.iter().position(|&v| v == i)?;
    visible[pos + 1..]
        .iter()
        .copied()
        .find(|&j| note.blocks[j].kind.is_text())
}

fn handle_keys(
    ctx: &egui::Context,
    note: &mut Note,
    i: usize,
    visible: &[usize],
    st: &mut EditorState,
    slash: Option<&[SlashItem]>,
    env: &mut Env,
) -> bool {
    let b = &note.blocks[i];
    let bid = b.id;
    let range = egui::TextEdit::load_state(ctx, tid(bid)).and_then(|s| s.cursor.char_range());
    let len = b.text.chars().count();
    let (cur, sel_lo, sel_hi) = match range {
        Some(r) => {
            let (a, z) = (r.primary.index.min(len), r.secondary.index.min(len));
            (a, a.min(z), a.max(z))
        }
        None => (len, len, len),
    };
    let has_sel = sel_lo != sel_hi;
    let none = Modifiers::NONE;
    let cmd = Modifiers::COMMAND;
    let cmd_shift = Modifiers {
        shift: true,
        ..Modifiers::COMMAND
    };

    if let Some(items) = slash {
        let n = items.len().max(1);
        if key(ctx, Key::ArrowDown, none) {
            st.slash_sel = (st.slash_sel + 1) % n;
            return false;
        }
        if key(ctx, Key::ArrowUp, none) {
            st.slash_sel = (st.slash_sel + n - 1) % n;
            return false;
        }
        if key(ctx, Key::Escape, none) {
            st.slash_dismissed = Some((bid, b.text.clone()));
            return false;
        }
        if key(ctx, Key::Enter, none) || key(ctx, Key::Tab, none) {
            if let Some(it) = items.get(st.slash_sel) {
                apply_cmd(note, i, it.cmd.clone(), st, env);
                return true;
            }
            st.slash_dismissed = Some((bid, b.text.clone()));
            return false;
        }
    }

    let kind = b.kind;
    if kind != BlockKind::Code && key(ctx, Key::Enter, none) {
        split(note, i, cur, st);
        return true;
    }
    if kind == BlockKind::Code && key(ctx, Key::Enter, cmd) {
        let nb = b.sibling(BlockKind::Paragraph);
        st.pending_focus = Some((nb.id, 0));
        note.blocks.insert(i + 1, nb);
        return true;
    }
    if !has_sel && cur == 0 && key(ctx, Key::Backspace, none) {
        return backspace(note, i, visible, st);
    }
    if !has_sel
        && cur == len
        && let Some(n) = first_text_after(note, visible, i)
        && key(ctx, Key::Delete, none)
    {
        let next = note.blocks.remove(n);
        note.blocks[i].text.push_str(&next.text);
        st.pending_focus = Some((bid, len));
        return true;
    }
    if key(ctx, Key::Tab, none) {
        return indent(note, i, true);
    }
    if key(ctx, Key::Tab, Modifiers::SHIFT) {
        return indent(note, i, false);
    }
    let rows = st.rows.filter(|r| r.0 == bid);
    let on_first = rows.map(|r| cur <= r.1).unwrap_or(cur == 0);
    let on_last = rows.map(|r| cur >= r.2).unwrap_or(cur == len);
    if on_first
        && !has_sel
        && let Some(p) = first_text_before(note, visible, i)
        && key(ctx, Key::ArrowUp, none)
    {
        st.pending_focus = Some((note.blocks[p].id, note.blocks[p].text.chars().count()));
        return false;
    }
    if on_last
        && !has_sel
        && let Some(n) = first_text_after(note, visible, i)
        && key(ctx, Key::ArrowDown, none)
    {
        st.pending_focus = Some((note.blocks[n].id, 0));
        return false;
    }
    if cur == 0
        && !has_sel
        && let Some(p) = first_text_before(note, visible, i)
        && key(ctx, Key::ArrowLeft, none)
    {
        st.pending_focus = Some((note.blocks[p].id, note.blocks[p].text.chars().count()));
        return false;
    }
    if cur == len
        && !has_sel
        && let Some(n) = first_text_after(note, visible, i)
        && key(ctx, Key::ArrowRight, none)
    {
        st.pending_focus = Some((note.blocks[n].id, 0));
        return false;
    }
    for (k, m, marker) in [
        (Key::B, cmd, "**"),
        (Key::I, cmd, "*"),
        (Key::E, cmd, "`"),
        (Key::X, cmd_shift, "~~"),
    ] {
        if kind != BlockKind::Code && key(ctx, k, m) {
            let t = &mut note.blocks[i].text;
            let (a, z) = (byte_idx(t, sel_lo), byte_idx(t, sel_hi));
            t.insert_str(z, marker);
            t.insert_str(a, marker);
            let m = marker.chars().count();
            set_cursor(ctx, bid, sel_lo + m, sel_hi + m);
            return true;
        }
    }
    if key(ctx, Key::D, cmd) {
        duplicate(note, i, st);
        return true;
    }
    if key(ctx, Key::ArrowUp, cmd_shift) {
        return move_block(note, i, true);
    }
    if key(ctx, Key::ArrowDown, cmd_shift) {
        return move_block(note, i, false);
    }
    false
}

fn split(note: &mut Note, i: usize, cur: usize, st: &mut EditorState) {
    let b = &mut note.blocks[i];
    let (kind, depth) = (b.kind, b.depth);
    if b.text.is_empty() && kind != BlockKind::Paragraph {
        if kind.is_list() && depth > 0 {
            b.depth -= 1;
        } else {
            b.kind = BlockKind::Paragraph;
            b.checked = false;
        }
        return;
    }
    if cur == 0 && !b.text.is_empty() {
        let mut nb = b.sibling(if kind.is_list() {
            kind
        } else {
            BlockKind::Paragraph
        });
        if kind == BlockKind::Toggle {
            nb.checked = true;
        }
        note.blocks.insert(i, nb);
        st.pending_focus = Some((note.blocks[i + 1].id, 0));
        return;
    }
    let at = byte_idx(&b.text, cur);
    let tail = b.text.split_off(at);
    let open_toggle = kind == BlockKind::Toggle && b.checked;
    let new_kind = match kind {
        BlockKind::Bullet | BlockKind::Numbered | BlockKind::Todo => kind,
        BlockKind::Toggle if !open_toggle => BlockKind::Toggle,
        _ => BlockKind::Paragraph,
    };
    let mut nb = b.sibling(new_kind);
    nb.text = tail;
    nb.depth = if open_toggle { depth + 1 } else { depth };
    let pos = if kind == BlockKind::Toggle && !open_toggle {
        subtree_end(&note.blocks, i)
    } else {
        i + 1
    };
    st.pending_focus = Some((nb.id, 0));
    note.blocks.insert(pos, nb);
}

fn backspace(note: &mut Note, i: usize, visible: &[usize], st: &mut EditorState) -> bool {
    let b = &mut note.blocks[i];
    if b.kind != BlockKind::Paragraph {
        b.kind = BlockKind::Paragraph;
        b.checked = false;
        return true;
    }
    if b.depth > 0 {
        let end = subtree_end(&note.blocks, i);
        for x in &mut note.blocks[i..end] {
            x.depth = x.depth.saturating_sub(1);
        }
        return true;
    }
    let pos = visible.iter().position(|&v| v == i).unwrap_or(0);
    let Some(p) = pos.checked_sub(1).map(|k| visible[k]) else {
        return false;
    };
    if note.blocks[p].kind.is_text() {
        let removed = note.blocks.remove(i);
        let pb = &mut note.blocks[p];
        let at = pb.text.chars().count();
        pb.text.push_str(&removed.text);
        st.pending_focus = Some((pb.id, at));
        true
    } else if note.blocks[i].text.is_empty() {
        let target = first_text_before(note, visible, i)
            .map(|j| (note.blocks[j].id, note.blocks[j].text.chars().count()));
        if target.is_some() {
            note.blocks.remove(i);
            st.pending_focus = target;
            true
        } else {
            false
        }
    } else {
        false
    }
}

fn indent(note: &mut Note, i: usize, deeper: bool) -> bool {
    let end = subtree_end(&note.blocks, i);
    if deeper {
        if i == 0 || note.blocks[i].depth > note.blocks[i - 1].depth || note.blocks[i].depth >= 8 {
            return false;
        }
        for b in &mut note.blocks[i..end] {
            b.depth += 1;
        }
    } else {
        if note.blocks[i].depth == 0 {
            return false;
        }
        for b in &mut note.blocks[i..end] {
            b.depth = b.depth.saturating_sub(1);
        }
    }
    true
}

fn duplicate(note: &mut Note, i: usize, st: &mut EditorState) {
    let end = subtree_end(&note.blocks, i);
    let copy: Vec<Block> = note.blocks[i..end]
        .iter()
        .map(|b| {
            let mut c = b.clone();
            c.id = pulsar_core::new_id();
            c
        })
        .collect();
    st.pending_focus = Some((copy[0].id, 0));
    note.blocks.splice(end..end, copy);
}

fn move_block(note: &mut Note, i: usize, up: bool) -> bool {
    let end = subtree_end(&note.blocks, i);
    let d = note.blocks[i].depth;
    if up {
        let mut k = i;
        while k > 0 {
            k -= 1;
            if note.blocks[k].depth <= d {
                break;
            }
        }
        if k == i {
            return false;
        }
        move_range(&mut note.blocks, i, end, k);
    } else {
        if end >= note.blocks.len() {
            return false;
        }
        let next_end = subtree_end(&note.blocks, end);
        move_range(&mut note.blocks, i, end, next_end);
    }
    true
}

fn apply_cmd(note: &mut Note, i: usize, cmd: Cmd, st: &mut EditorState, env: &mut Env) {
    let b = &mut note.blocks[i];
    b.text.clear();
    st.slash_sel = 0;
    let follow = match cmd {
        Cmd::Kind(k) => {
            b.kind = k;
            if k == BlockKind::Callout && b.src.is_empty() {
                b.src = "💡".into();
            }
            if k == BlockKind::Toggle {
                b.checked = true;
            }
            if k == BlockKind::Embed {
                b.src.clear();
                crate::embed::want_focus(b.id);
            }
            k == BlockKind::Divider || k == BlockKind::Embed
        }
        Cmd::NewPage => {
            b.kind = BlockKind::Page;
            env.actions.push(Action::NewSubpage(b.id));
            true
        }
        Cmd::NewDb => {
            b.kind = BlockKind::Database;
            env.actions.push(Action::NewDatabase(b.id));
            true
        }
        Cmd::LinkDb(d) => {
            b.kind = BlockKind::Database;
            b.target = Some(d);
            true
        }
        Cmd::LinkMenu => {
            b.kind = BlockKind::Paragraph;
            b.text = "/enlace ".into();
            st.pending_focus = Some((b.id, 8));
            return;
        }
        Cmd::LinkTo(t) => {
            b.kind = BlockKind::Paragraph;
            b.text = t;
            false
        }
        Cmd::Image => {
            // Se abre la ventanita Subir / Enlace en el propio bloque.
            b.kind = BlockKind::Image;
            b.text.clear();
            crate::embed::want_image_picker(b.id);
            true
        }
        Cmd::Equation => {
            b.kind = BlockKind::Equation;
            crate::math::want_edit(b.id);
            true
        }
        Cmd::Button => {
            b.kind = BlockKind::Button;
            b.text.clear();
            b.button = Some(Box::new(ButtonCfg {
                label: tr("editor.button").into(),
                ..Default::default()
            }));
            crate::button_ui::want_edit(b.id);
            true
        }
        Cmd::Board(t) => {
            b.kind = BlockKind::Board;
            b.board = Some(Box::new(crate::board::template(t)));
            true
        }
        Cmd::Columns(n) => {
            // El bloque actual pasa a ser la primera columna; se añaden las demás vacías.
            let g = pulsar_core::new_id();
            b.kind = BlockKind::Paragraph;
            b.depth = 0;
            b.group = g;
            b.col = 0;
            b.colw = 0.0;
            let mut rest: Vec<Block> = (1..n)
                .map(|c| {
                    let mut nb = Block::new(BlockKind::Paragraph);
                    nb.group = g;
                    nb.col = c;
                    nb
                })
                .collect();
            let end = subtree_end(&note.blocks, i);
            for b in &mut note.blocks[i + 1..end] {
                b.group = g;
            }
            // Un párrafo normal debajo para poder seguir escribiendo fuera de las columnas.
            if end >= note.blocks.len() {
                rest.push(Block::new(BlockKind::Paragraph));
            }
            note.blocks.splice(end..end, rest);
            st.pending_focus = Some((note.blocks[i].id, 0));
            return;
        }
    };
    if follow {
        let nb = note.blocks[i].sibling(BlockKind::Paragraph);
        st.pending_focus = Some((nb.id, 0));
        note.blocks.insert(i + 1, nb);
    } else {
        st.pending_focus = Some((note.blocks[i].id, 0));
    }
}

fn apply_op(ctx: &egui::Context, note: &mut Note, op: RowOp, st: &mut EditorState, env: &mut Env) {
    let _ = ctx;
    match op {
        RowOp::Delete(i) if i < note.blocks.len() => {
            note.blocks.remove(i);
            if note.blocks.is_empty() {
                note.blocks.push(Block::new(BlockKind::Paragraph));
            }
        }
        RowOp::Color(i, fg, bg) if i < note.blocks.len() => {
            let b = &mut note.blocks[i];
            if let Some(c) = fg {
                b.color = c;
            }
            if let Some(c) = bg {
                b.bg = c;
            }
        }
        RowOp::Duplicate(i) if i < note.blocks.len() => duplicate(note, i, st),
        RowOp::Move(i, up) if i < note.blocks.len() => {
            move_block(note, i, up);
        }
        RowOp::TurnInto(i, k) if i < note.blocks.len() => {
            let b = &mut note.blocks[i];
            b.kind = k;
            if k == BlockKind::Callout && b.src.is_empty() {
                b.src = "💡".into();
            }
            st.pending_focus = Some((b.id, b.text.chars().count()));
        }
        RowOp::InsertSlash(i) if i < note.blocks.len() => {
            let end = subtree_end(&note.blocks, i);
            let mut nb = note.blocks[i].sibling(BlockKind::Paragraph);
            nb.text = "/".into();
            st.pending_focus = Some((nb.id, 1));
            note.blocks.insert(end, nb);
        }
        RowOp::Slash(i, cmd) if i < note.blocks.len() => apply_cmd(note, i, cmd, st, env),
        RowOp::ColTail(i) if i < note.blocks.len() => {
            let last = &note.blocks[i];
            if last.kind.is_text() && last.text.is_empty() {
                st.pending_focus = Some((last.id, 0));
            } else {
                let mut nb = last.sibling(BlockKind::Paragraph);
                nb.depth = 0;
                st.pending_focus = Some((nb.id, 0));
                let at = subtree_end(&note.blocks, i);
                note.blocks.insert(at, nb);
            }
        }
        RowOp::DividerFrom(i) if i < note.blocks.len() => {
            let nb = note.blocks[i].sibling(BlockKind::Paragraph);
            st.pending_focus = Some((nb.id, 0));
            note.blocks.insert(i + 1, nb);
        }
        RowOp::Uncolumn(i) if i < note.blocks.len() => {
            // Saca el bloque (y sus hijos) de las columnas y lo coloca debajo del grupo.
            let g = note.blocks[i].group;
            let end = subtree_end(&note.blocks, i);
            let mut seg: Vec<Block> = note.blocks.drain(i..end).collect();
            for b in &mut seg {
                b.group = 0;
                b.col = 0;
                b.colw = 0.0;
            }
            let mut pos = i;
            while pos < note.blocks.len() && note.blocks[pos].group == g {
                pos += 1;
            }
            note.blocks.splice(pos..pos, seg);
        }
        _ => {}
    }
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
