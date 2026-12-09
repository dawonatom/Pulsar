use crate::i18n::tr;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub type Id = u64;

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// Id único: microsegundos desde epoch * 4096 + contador local.
pub fn new_id() -> Id {
    let micros = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_micros() as u64)
        .unwrap_or(0);
    let c = COUNTER.fetch_add(1, Ordering::Relaxed);
    micros.wrapping_mul(4096).wrapping_add(c % 4096)
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum BlockKind {
    Paragraph,
    H1,
    H2,
    H3,
    Bullet,
    Numbered,
    Todo,
    Toggle,
    Quote,
    Callout,
    Code,
    Divider,
    Image,
    Page,
    Database,
    /// Enlace externo (vídeo, web…) mostrado como tarjeta; la URL va en `src`.
    Embed,
    /// Tablero libre (frames, formas, dibujo…); el contenido va en `board`.
    Board,
    /// Ecuación LaTeX; el código va en `text`.
    Equation,
    /// Botón con acciones (crear páginas, editar, insertar bloques…).
    Button,
}

impl BlockKind {
    /// Bloques con texto editable.
    pub fn is_text(self) -> bool {
        !matches!(
            self,
            BlockKind::Divider
                | BlockKind::Image
                | BlockKind::Page
                | BlockKind::Database
                | BlockKind::Embed
                | BlockKind::Board
                | BlockKind::Equation
                | BlockKind::Button
        )
    }
    pub fn is_list(self) -> bool {
        matches!(
            self,
            BlockKind::Bullet | BlockKind::Numbered | BlockKind::Todo | BlockKind::Toggle
        )
    }
    pub fn label(self) -> &'static str {
        match self {
            BlockKind::Paragraph => tr("model.text"),
            BlockKind::H1 => tr("model.heading_1"),
            BlockKind::H2 => tr("model.heading_2"),
            BlockKind::H3 => tr("model.heading_3"),
            BlockKind::Bullet => tr("model.list"),
            BlockKind::Numbered => tr("model.numbered_list"),
            BlockKind::Todo => tr("model.task"),
            BlockKind::Toggle => tr("model.toggle"),
            BlockKind::Quote => tr("model.quote"),
            BlockKind::Callout => tr("model.callout"),
            BlockKind::Code => tr("model.code"),
            BlockKind::Divider => tr("model.divider"),
            BlockKind::Image => tr("model.image"),
            BlockKind::Page => tr("model.page"),
            BlockKind::Database => tr("model.database"),
            BlockKind::Embed => tr("model.insert_link"),
            BlockKind::Board => tr("model.board"),
            BlockKind::Equation => tr("model.equation"),
            BlockKind::Button => tr("model.button"),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Block {
    pub id: Id,
    pub kind: BlockKind,
    #[serde(default)]
    pub text: String,
    /// Nivel de anidación. El documento es una lista plana + profundidad.
    #[serde(default)]
    pub depth: u8,
    /// Tarea marcada, o desplegable abierto.
    #[serde(default)]
    pub checked: bool,
    /// Página o base de datos referenciada.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<Id>,
    /// Ruta de imagen (relativa a assets) o emoji del destacado.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub src: String,
    /// Ancho relativo de la imagen (0..1).
    #[serde(default = "one")]
    pub width: f32,
    /// Grupo de columnas (0 = sin columnas). Los bloques consecutivos con el mismo grupo
    /// se muestran lado a lado, repartidos según `col`.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub group: Id,
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub col: u8,
    /// Peso relativo del ancho de su columna (0 = por defecto, equivale a 1).
    /// Todos los bloques de una misma columna comparten el valor.
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub colw: f32,
    /// Recorte de una imagen: fracción quitada por [izquierda, arriba, derecha, abajo].
    #[serde(default, skip_serializing_if = "is_no_crop")]
    pub crop: [f32; 4],
    /// Cómo se muestra un enlace (`Embed`): 0 = automático (reproductor si el servicio lo
    /// tiene, si no tarjeta), 1 = marcador (tarjeta), 2 = embed (la página dentro de la nota).
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub mode: u8,
    /// Color del texto del bloque (0 = por defecto, 1..=9 = gris, marrón, naranja, amarillo,
    /// verde, azul, morado, rosa, rojo).
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub color: u8,
    /// Color de fondo del bloque (mismos valores que `color`).
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub bg: u8,
    /// Botón (`Button`): su texto va en `text` y sus pasos aquí.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub button: Option<Box<crate::button::ButtonCfg>>,
    /// Contenido de un tablero (`Board`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub board: Option<Box<crate::board::Board>>,
}

fn is_no_crop(c: &[f32; 4]) -> bool {
    c.iter().all(|v| *v == 0.0)
}

fn is_zero_f32(v: &f32) -> bool {
    *v == 0.0
}

fn is_zero(v: &Id) -> bool {
    *v == 0
}
fn is_zero_u8(v: &u8) -> bool {
    *v == 0
}

fn one() -> f32 {
    1.0
}

impl Block {
    pub fn new(kind: BlockKind) -> Self {
        Self {
            id: new_id(),
            kind,
            text: String::new(),
            depth: 0,
            checked: false,
            target: None,
            src: String::new(),
            width: 1.0,
            group: 0,
            col: 0,
            colw: 0.0,
            crop: [0.0; 4],
            mode: 0,
            color: 0,
            bg: 0,
            button: None,
            board: None,
        }
    }
    /// Bloque nuevo en la misma columna y nivel que `self`.
    pub fn sibling(&self, kind: BlockKind) -> Self {
        let mut b = Self::new(kind);
        b.depth = self.depth;
        b.group = self.group;
        b.col = self.col;
        b.colw = self.colw;
        b
    }
    pub fn text(kind: BlockKind, text: &str) -> Self {
        let mut b = Self::new(kind);
        b.text = text.to_string();
        b
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum Cover {
    Gradient(u8),
    Image(String),
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum FontStyle {
    #[default]
    Default,
    Serif,
    Mono,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Note {
    pub id: Id,
    pub title: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub cover: Option<Cover>,
    /// Posición vertical de la portada (0 arriba, 1 abajo).
    #[serde(default = "half")]
    pub cover_pos: f32,
    #[serde(default = "cover_h")]
    pub cover_height: f32,
    /// Zoom de la portada (1 = ajustada).
    #[serde(default = "one")]
    pub cover_zoom: f32,
    #[serde(default)]
    pub font: FontStyle,
    #[serde(default)]
    pub small_text: bool,
    #[serde(default)]
    pub full_width: bool,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub favorite: bool,
    #[serde(default)]
    pub expanded: bool,
    #[serde(default)]
    pub trashed: bool,
    pub parent: Option<Id>,
    #[serde(default)]
    pub children: Vec<Id>,
    #[serde(default)]
    pub blocks: Vec<Block>,
    /// Página HTML: el código se abre en una ventana encerrada (ver `html.rs`). Los bloques se
    /// conservan por si se vuelve a página normal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub html: Option<String>,
    pub created: i64,
    pub updated: i64,
}

fn half() -> f32 {
    0.5
}
fn cover_h() -> f32 {
    256.0
}

impl Note {
    pub fn new(parent: Option<Id>) -> Self {
        let t = now_ms();
        Self {
            id: new_id(),
            title: String::new(),
            icon: "📄".into(),
            cover: None,
            cover_pos: 0.5,
            cover_height: 256.0,
            cover_zoom: 1.0,
            font: FontStyle::Default,
            small_text: false,
            full_width: false,
            locked: false,
            favorite: false,
            expanded: false,
            trashed: false,
            parent,
            children: Vec::new(),
            blocks: vec![Block::new(BlockKind::Paragraph)],
            html: None,
            created: t,
            updated: t,
        }
    }

    /// Página vacía del todo: sin título, portada, subpáginas ni contenido. Solo estas se
    /// pueden convertir en página HTML.
    pub fn is_blank(&self) -> bool {
        self.html.is_none()
            && self.title.trim().is_empty()
            && self.cover.is_none()
            && self.children.is_empty()
            && self
                .blocks
                .iter()
                .all(|b| b.kind.is_text() && b.text.trim().is_empty() && b.target.is_none())
    }

    pub fn display_title(&self) -> &str {
        if self.title.trim().is_empty() {
            tr("model.untitled")
        } else {
            &self.title
        }
    }

    /// Texto plano de la página (para copiar y buscar).
    pub fn plain_text(&self) -> String {
        let mut out = String::new();
        let mut n = 0;
        for b in &self.blocks {
            if !b.kind.is_text() {
                if b.kind == BlockKind::Divider {
                    out.push_str("---\n");
                }
                if b.kind == BlockKind::Equation && !b.text.trim().is_empty() {
                    out.push_str(&format!("$$ {} $$\n", b.text.trim()));
                }
                continue;
            }
            out.push_str(&"  ".repeat(b.depth as usize));
            match b.kind {
                BlockKind::H1 => out.push_str("# "),
                BlockKind::H2 => out.push_str("## "),
                BlockKind::H3 => out.push_str("### "),
                BlockKind::Bullet | BlockKind::Toggle => out.push_str("- "),
                BlockKind::Numbered => {
                    n += 1;
                    out.push_str(&format!("{n}. "));
                }
                BlockKind::Todo => out.push_str(if b.checked { "[x] " } else { "[ ] " }),
                BlockKind::Quote | BlockKind::Callout => out.push_str("> "),
                _ => {}
            }
            if b.kind != BlockKind::Numbered {
                n = 0;
            }
            out.push_str(&b.text);
            out.push('\n');
        }
        out
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Settings {
    pub dark: bool,
    #[serde(default)]
    pub sidebar_hidden: bool,
    /// Seguir el tema claro/oscuro del sistema.
    #[serde(default)]
    pub follow_system: bool,
    /// Valores por defecto de las páginas nuevas.
    #[serde(default)]
    pub default_font: FontStyle,
    #[serde(default)]
    pub default_small: bool,
    #[serde(default)]
    pub default_full_width: bool,
    /// Avisos de fórmulas (`notify()`) descartados desde la campana.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dismissed_notices: Vec<String>,
    /// Experimental: mini reproductor conectado a ytm-rs en la barra superior.
    #[serde(default)]
    pub ytm_bridge: bool,
    /// Animaciones de la interfaz: 0 sin animaciones, 1 normales, 2 suaves.
    #[serde(default = "motion")]
    pub motion: u8,
    /// Experimental: grafo de relaciones entre páginas y filas.
    #[serde(default)]
    pub exp_graph: bool,
    /// Experimental: bloques de tablero (frames y mapas mentales).
    #[serde(default)]
    pub exp_boards: bool,
    /// Ajustes del grafo (filtros, fuerzas y aspecto).
    #[serde(default)]
    pub graph: crate::graph::GraphCfg,
    /// Idioma de la interfaz: "" = el del sistema, o un código ("es", "en"…).
    #[serde(default)]
    pub language: String,
    /// Tema de color para el modo claro y para el oscuro ("" = el de por defecto).
    #[serde(default)]
    pub theme_light: String,
    #[serde(default)]
    pub theme_dark: String,
    /// Selector de iconos: preguntar el color cada vez, y último color usado.
    #[serde(default = "yes")]
    pub icon_ask_color: bool,
    #[serde(default)]
    pub icon_color: String,
    /// Servidor MCP (acceso de una IA al espacio de trabajo).
    #[serde(default)]
    pub mcp: McpCfg,
}

/// Ajustes del servidor MCP: qué puede ver y hacer una IA conectada.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct McpCfg {
    /// La IA puede conectarse (si no, el servidor rechaza toda petición).
    #[serde(default)]
    pub enabled: bool,
    /// Solo lectura: la IA no puede crear ni modificar nada.
    #[serde(default = "yes")]
    pub read_only: bool,
    /// Páginas y bases de datos ocultas a la IA (con todo lo que cuelga de ellas).
    #[serde(default)]
    pub hidden: Vec<Id>,
    /// Propiedades de solo lectura para la IA.
    #[serde(default)]
    pub locked_cols: Vec<Id>,
    /// Propiedades que la IA no ve.
    #[serde(default)]
    pub hidden_cols: Vec<Id>,
    /// La IA puede lanzar notificaciones en la campana (aunque sea de solo lectura).
    #[serde(default = "yes")]
    pub notify: bool,
}

impl Default for McpCfg {
    fn default() -> Self {
        Self {
            enabled: false,
            read_only: true,
            hidden: vec![],
            locked_cols: vec![],
            hidden_cols: vec![],
            notify: true,
        }
    }
}

fn yes() -> bool {
    true
}

fn motion() -> u8 {
    1
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            dark: false,
            sidebar_hidden: false,
            follow_system: false,
            default_font: FontStyle::Default,
            default_small: false,
            default_full_width: false,
            dismissed_notices: Vec::new(),
            ytm_bridge: false,
            motion: 1,
            exp_graph: false,
            exp_boards: false,
            graph: Default::default(),
            language: String::new(),
            theme_light: String::new(),
            theme_dark: String::new(),
            icon_ask_color: true,
            icon_color: String::new(),
            mcp: McpCfg::default(),
        }
    }
}

#[cfg(test)]
mod color_tests {
    use super::*;

    #[test]
    fn block_colors_roundtrip() {
        let mut b = Block::new(BlockKind::Paragraph);
        assert!(!serde_json::to_string(&b).unwrap().contains("\"bg\""));
        b.color = 6;
        b.bg = 3;
        let back: Block = serde_json::from_str(&serde_json::to_string(&b).unwrap()).unwrap();
        assert_eq!((back.color, back.bg), (6, 3));
        let old: Block =
            serde_json::from_str(&serde_json::to_string(&Block::new(BlockKind::H1)).unwrap())
                .unwrap();
        assert_eq!((old.color, old.bg), (0, 0));
    }
}
