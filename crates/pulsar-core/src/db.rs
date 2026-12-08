//! Bases de datos estilo Notion: propiedades tipadas, filas, vistas, filtros y orden,
//! más propiedades calculadas (fórmula, rollup, relación, ID, fechas y autores automáticos).

use crate::button::ButtonCfg;
use crate::formula::{self, Value};
use crate::i18n::tr;
use crate::model::{Id, new_id, now_ms};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum ColumnKind {
    Text,
    Number,
    Date,
    Checkbox,
    Select,
    MultiSelect,
    Status,
    Url,
    Person,
    Files,
    Phone,
    Email,
    Relation,
    Rollup,
    Formula,
    Button,
    UniqueId,
    Place,
    CreatedTime,
    EditedTime,
    CreatedBy,
    EditedBy,
}

impl ColumnKind {
    /// Tipos agrupados como en el selector de Notion: básicos, avanzados y automáticos.
    pub const GROUPS: [(&'static str, &'static [ColumnKind]); 3] = [
        (
            "db.basic",
            &[
                ColumnKind::Text,
                ColumnKind::Number,
                ColumnKind::Select,
                ColumnKind::MultiSelect,
                ColumnKind::Status,
                ColumnKind::Date,
                ColumnKind::Person,
                ColumnKind::Files,
                ColumnKind::Checkbox,
                ColumnKind::Url,
                ColumnKind::Phone,
                ColumnKind::Email,
            ],
        ),
        (
            "db.advanced",
            &[
                ColumnKind::Relation,
                ColumnKind::Rollup,
                ColumnKind::Formula,
                ColumnKind::Button,
                ColumnKind::UniqueId,
                ColumnKind::Place,
            ],
        ),
        (
            "db.automatic",
            &[
                ColumnKind::CreatedTime,
                ColumnKind::EditedTime,
                ColumnKind::CreatedBy,
                ColumnKind::EditedBy,
            ],
        ),
    ];

    pub fn all() -> impl Iterator<Item = ColumnKind> {
        Self::GROUPS.iter().flat_map(|(_, k)| k.iter().copied())
    }

    pub fn label(self) -> &'static str {
        match self {
            ColumnKind::Text => tr("db.text"),
            ColumnKind::Number => tr("db.number"),
            ColumnKind::Date => tr("db.date"),
            ColumnKind::Checkbox => tr("db.checkbox"),
            ColumnKind::Select => tr("db.select"),
            ColumnKind::MultiSelect => tr("db.multi_select"),
            ColumnKind::Status => tr("db.status"),
            ColumnKind::Url => tr("db.url"),
            ColumnKind::Person => tr("db.person"),
            ColumnKind::Files => tr("db.files_media"),
            ColumnKind::Phone => tr("db.phone"),
            ColumnKind::Email => tr("db.email"),
            ColumnKind::Relation => tr("db.relation"),
            ColumnKind::Rollup => tr("db.rollup"),
            ColumnKind::Formula => tr("db.formula"),
            ColumnKind::Button => tr("db.button"),
            ColumnKind::UniqueId => tr("db.id"),
            ColumnKind::Place => tr("db.place"),
            ColumnKind::CreatedTime => tr("db.created_time"),
            ColumnKind::EditedTime => tr("db.last_edited"),
            ColumnKind::CreatedBy => tr("db.created_by"),
            ColumnKind::EditedBy => tr("db.edited_by"),
        }
    }
    /// Tiene una lista de opciones (etiquetas de colores o personas).
    pub fn has_options(self) -> bool {
        matches!(
            self,
            ColumnKind::Select | ColumnKind::MultiSelect | ColumnKind::Status | ColumnKind::Person
        )
    }
    /// Guarda varios valores (etiquetas, personas, archivos, filas relacionadas).
    pub fn is_multi(self) -> bool {
        matches!(
            self,
            ColumnKind::MultiSelect | ColumnKind::Person | ColumnKind::Files | ColumnKind::Relation
        )
    }
    /// El valor lo calcula Pulsar; el usuario no lo edita en la celda.
    pub fn is_computed(self) -> bool {
        matches!(
            self,
            ColumnKind::Rollup
                | ColumnKind::Formula
                | ColumnKind::Button
                | ColumnKind::UniqueId
                | ColumnKind::CreatedTime
                | ColumnKind::EditedTime
                | ColumnKind::CreatedBy
                | ColumnKind::EditedBy
        )
    }
    /// Se puede usar para agrupar un tablero o un gráfico.
    pub fn groupable(self) -> bool {
        matches!(
            self,
            ColumnKind::Select
                | ColumnKind::Status
                | ColumnKind::Person
                | ColumnKind::MultiSelect
                | ColumnKind::Checkbox
        )
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SelectOption {
    pub name: String,
    pub color: u8,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum RollupFn {
    #[default]
    ShowAll,
    Count,
    CountValues,
    Sum,
    Average,
    Min,
    Max,
    PercentChecked,
}

impl RollupFn {
    pub const ALL: [RollupFn; 8] = [
        RollupFn::ShowAll,
        RollupFn::Count,
        RollupFn::CountValues,
        RollupFn::Sum,
        RollupFn::Average,
        RollupFn::Min,
        RollupFn::Max,
        RollupFn::PercentChecked,
    ];
    pub fn label(self) -> &'static str {
        match self {
            RollupFn::ShowAll => tr("db.show_all"),
            RollupFn::Count => tr("db.count_rows"),
            RollupFn::CountValues => tr("db.count_values"),
            RollupFn::Sum => tr("db.sum"),
            RollupFn::Average => tr("db.average"),
            RollupFn::Min => tr("db.minimum"),
            RollupFn::Max => tr("db.maximum"),
            RollupFn::PercentChecked => tr("db.checked"),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct RollupCfg {
    /// Columna de relación de esta base.
    pub relation: Id,
    /// Propiedad de la base relacionada que se agrega.
    pub target: Id,
    #[serde(default)]
    pub func: RollupFn,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Column {
    pub id: Id,
    pub name: String,
    pub kind: ColumnKind,
    #[serde(default)]
    pub options: Vec<SelectOption>,
    /// Relación: base de datos enlazada.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relation: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rollup: Option<RollupCfg>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub formula: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub button: Option<ButtonCfg>,
    /// Prefijo del ID único (p. ej. "TAREA").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub prefix: String,
    /// Fecha: formato en que se muestra (índice de `DATE_FORMATS`).
    #[serde(default, skip_serializing_if = "is_zero8")]
    pub date_fmt: u8,
    /// Icono propio de la propiedad (emoji); vacío = el icono del tipo.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub icon: String,
    /// Relación: máximo de páginas enlazadas por fila (0 = sin límite).
    #[serde(default, skip_serializing_if = "is_zero8")]
    pub rel_limit: u8,
    /// Relación bidireccional: la otra base tiene una propiedad que refleja esta.
    #[serde(default, skip_serializing_if = "is_false")]
    pub rel_two_way: bool,
    /// Propiedad de la otra base que forma pareja con esta (la crea `Workspace::sync_relations`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rel_back: Option<Id>,
}

impl Column {
    pub fn new(name: &str, kind: ColumnKind) -> Self {
        let mut c = Self {
            id: new_id(),
            name: name.into(),
            kind,
            options: Vec::new(),
            relation: None,
            rollup: None,
            formula: String::new(),
            button: None,
            prefix: String::new(),
            date_fmt: 0,
            icon: String::new(),
            rel_limit: 0,
            rel_two_way: false,
            rel_back: None,
        };
        c.init_kind();
        c
    }
    /// Configuración por defecto al crear la columna o cambiarla de tipo.
    pub fn init_kind(&mut self) {
        match self.kind {
            ColumnKind::Status if self.options.is_empty() => {
                self.options = vec![
                    SelectOption {
                        name: tr("db.not_started").into(),
                        color: 0,
                    },
                    SelectOption {
                        name: tr("db.in_progress").into(),
                        color: 5,
                    },
                    SelectOption {
                        name: tr("db.done").into(),
                        color: 4,
                    },
                ];
            }
            ColumnKind::Person if self.options.is_empty() => {
                self.options = vec![SelectOption {
                    name: user_name(),
                    color: 5,
                }];
            }
            ColumnKind::Button if self.button.is_none() => {
                self.button = Some(ButtonCfg {
                    label: tr("db.done_2").into(),
                    ..Default::default()
                });
            }
            ColumnKind::Rollup if self.rollup.is_none() => self.rollup = Some(RollupCfg::default()),
            _ => {}
        }
    }
    pub fn option_color(&self, name: &str) -> u8 {
        self.options
            .iter()
            .find(|o| o.name == name)
            .map(|o| o.color)
            .unwrap_or(0)
    }
}

/// Nombre del usuario de Windows (la app es local y de un solo usuario).
pub fn user_name() -> String {
    std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_else(|_| tr("db.me").into())
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(untagged)]
pub enum Cell {
    Bool(bool),
    Tags(Vec<String>),
    Text(String),
}

impl Cell {
    pub fn as_text(&self) -> String {
        match self {
            Cell::Bool(b) => {
                if *b {
                    "true".into()
                } else {
                    String::new()
                }
            }
            Cell::Tags(t) => t.join(", "),
            Cell::Text(s) => s.clone(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Row {
    pub id: Id,
    #[serde(default)]
    pub cells: BTreeMap<Id, Cell>,
    pub created: i64,
    /// Última edición (0 en archivos antiguos: se usa `created`).
    #[serde(default)]
    pub updated: i64,
    /// Número para la propiedad ID (se asigna solo).
    #[serde(default)]
    pub seq: u64,
    /// Cada fila es también una página: icono y contenido en bloques.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub icon: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocks: Vec<crate::Block>,
    /// Portada de la página de la fila (también es la miniatura en la galería).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<crate::Cover>,
    /// Ajustes de la página de la fila (los mismos que los de una página normal).
    #[serde(default, skip_serializing_if = "is_default_font")]
    pub font: crate::FontStyle,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub small_text: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub full_width: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
}

fn is_default_font(f: &crate::FontStyle) -> bool {
    *f == crate::FontStyle::default()
}

impl Row {
    pub fn new() -> Self {
        let t = now_ms();
        Self {
            id: new_id(),
            cells: BTreeMap::new(),
            created: t,
            updated: t,
            seq: 0,
            icon: String::new(),
            blocks: Vec::new(),
            cover: None,
            font: Default::default(),
            small_text: false,
            full_width: false,
            locked: false,
        }
    }
    /// Imagen para la miniatura: la portada, o si no, la primera imagen del contenido.
    pub fn thumbnail(&self) -> Option<crate::Cover> {
        self.cover.clone().or_else(|| {
            self.blocks
                .iter()
                .find(|b| b.kind == crate::BlockKind::Image && !b.src.is_empty())
                .map(|b| crate::Cover::Image(b.src.clone()))
        })
    }
    /// Primeras líneas de texto del contenido (vista previa de tarjetas).
    pub fn preview(&self, max: usize) -> Vec<String> {
        self.blocks
            .iter()
            .filter(|b| b.kind.is_text() && !b.text.trim().is_empty())
            .take(max)
            .map(|b| b.text.clone())
            .collect()
    }
    /// Copia de una plantilla como fila nueva: ids nuevos, sin número de ID.
    pub fn instantiate(&self) -> Row {
        let mut r = self.clone();
        let t = now_ms();
        r.id = new_id();
        r.created = t;
        r.updated = t;
        r.seq = 0;
        for b in &mut r.blocks {
            b.id = new_id();
        }
        r
    }
    pub fn touch(&mut self) {
        self.updated = now_ms();
    }
    pub fn edited(&self) -> i64 {
        if self.updated > 0 {
            self.updated
        } else {
            self.created
        }
    }
    pub fn text(&self, col: Id) -> String {
        self.cells.get(&col).map(Cell::as_text).unwrap_or_default()
    }
    /// Acceso mutable como texto (convierte la celda si cambió de tipo).
    pub fn text_mut(&mut self, col: Id) -> &mut String {
        let cell = self
            .cells
            .entry(col)
            .or_insert_with(|| Cell::Text(String::new()));
        if !matches!(cell, Cell::Text(_)) {
            *cell = Cell::Text(cell.as_text());
        }
        match cell {
            Cell::Text(s) => s,
            _ => unreachable!(),
        }
    }
    pub fn bool_mut(&mut self, col: Id) -> &mut bool {
        let cell = self.cells.entry(col).or_insert(Cell::Bool(false));
        if !matches!(cell, Cell::Bool(_)) {
            let v = !cell.as_text().trim().is_empty();
            *cell = Cell::Bool(v);
        }
        match cell {
            Cell::Bool(b) => b,
            _ => unreachable!(),
        }
    }
    pub fn tags_mut(&mut self, col: Id) -> &mut Vec<String> {
        let cell = self
            .cells
            .entry(col)
            .or_insert_with(|| Cell::Tags(Vec::new()));
        if !matches!(cell, Cell::Tags(_)) {
            let t = cell.as_text();
            *cell = Cell::Tags(if t.is_empty() { vec![] } else { vec![t] });
        }
        match cell {
            Cell::Tags(t) => t,
            _ => unreachable!(),
        }
    }
    pub fn tags(&self, col: Id) -> Vec<String> {
        match self.cells.get(&col) {
            Some(Cell::Tags(t)) => t.clone(),
            Some(c) => {
                let t = c.as_text();
                if t.is_empty() { vec![] } else { vec![t] }
            }
            None => vec![],
        }
    }
    /// Ids de filas enlazadas en una columna de relación.
    pub fn related(&self, col: Id) -> Vec<Id> {
        self.tags(col)
            .iter()
            .filter_map(|s| s.parse().ok())
            .collect()
    }
}

impl Default for Row {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum ViewKind {
    Table,
    Board,
    Gallery,
    List,
    Chart,
    Dashboard,
    Timeline,
    Feed,
    Map,
    Calendar,
}

impl ViewKind {
    pub const ALL: [ViewKind; 10] = [
        ViewKind::Table,
        ViewKind::Board,
        ViewKind::Gallery,
        ViewKind::List,
        ViewKind::Chart,
        ViewKind::Dashboard,
        ViewKind::Timeline,
        ViewKind::Feed,
        ViewKind::Map,
        ViewKind::Calendar,
    ];
    pub fn label(self) -> &'static str {
        match self {
            ViewKind::Table => tr("db.table"),
            ViewKind::Board => tr("db.board"),
            ViewKind::Gallery => tr("db.gallery"),
            ViewKind::List => tr("db.list"),
            ViewKind::Chart => tr("db.chart"),
            ViewKind::Dashboard => tr("db.dashboard"),
            ViewKind::Timeline => tr("db.timeline"),
            ViewKind::Feed => tr("db.feed"),
            ViewKind::Map => tr("db.map"),
            ViewKind::Calendar => tr("db.calendar"),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum FilterOp {
    Contains,
    NotContains,
    Eq,
    Neq,
    Empty,
    NotEmpty,
    Gt,
    Lt,
}

impl FilterOp {
    pub const ALL: [FilterOp; 8] = [
        FilterOp::Contains,
        FilterOp::NotContains,
        FilterOp::Eq,
        FilterOp::Neq,
        FilterOp::Empty,
        FilterOp::NotEmpty,
        FilterOp::Gt,
        FilterOp::Lt,
    ];
    pub fn label(self) -> &'static str {
        match self {
            FilterOp::Contains => tr("db.contains"),
            FilterOp::NotContains => tr("db.does_not_contain"),
            FilterOp::Eq => tr("db.is"),
            FilterOp::Neq => tr("db.is_not"),
            FilterOp::Empty => tr("db.is_empty"),
            FilterOp::NotEmpty => tr("db.is_not_empty"),
            FilterOp::Gt => tr("db.greater_than"),
            FilterOp::Lt => tr("db.less_than"),
        }
    }
    pub fn needs_value(self) -> bool {
        !matches!(self, FilterOp::Empty | FilterOp::NotEmpty)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Filter {
    pub col: Id,
    pub op: FilterOp,
    #[serde(default)]
    pub value: String,
}

/// Color condicional: las filas que cumplen el filtro se pintan del color indicado.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ColorRule {
    pub filter: Filter,
    pub color: u8,
}

fn is_false(b: &bool) -> bool {
    !*b
}

fn is_zero8(n: &u8) -> bool {
    *n == 0
}

fn is_zero32(n: &u32) -> bool {
    *n == 0
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Sort {
    pub col: Id,
    pub desc: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct View {
    pub id: Id,
    pub name: String,
    pub kind: ViewKind,
    #[serde(default)]
    pub filters: Vec<Filter>,
    #[serde(default)]
    pub match_any: bool,
    #[serde(default)]
    pub sorts: Vec<Sort>,
    #[serde(default)]
    pub group_by: Option<Id>,
    #[serde(default)]
    pub hidden: Vec<Id>,
    /// Calendario y cronograma: fecha de inicio y (opcional) de fin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date_col: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_col: Option<Id>,
    /// Gráfico: tipo (0 barras, 1 dona, 2 barras horizontales).
    #[serde(default)]
    pub chart: u8,
    /// Color condicional (la primera regla que se cumple).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub colors: Vec<ColorRule>,
    /// Tabla: mostrar líneas verticales entre columnas.
    #[serde(default, skip_serializing_if = "is_false")]
    pub v_lines: bool,
    /// Ocultar el icono de la página junto al título.
    #[serde(default, skip_serializing_if = "is_false")]
    pub hide_icon: bool,
    /// Bases incrustadas: ocultar el título de la fuente de datos y dejar solo la vista.
    #[serde(default, skip_serializing_if = "is_false")]
    pub hide_title: bool,
    /// Máximo de filas que se cargan de una vez (0 = todas).
    #[serde(default, skip_serializing_if = "is_zero32")]
    pub limit: u32,
    /// Abrir las filas a pantalla completa en vez de en vista previa central.
    #[serde(default, skip_serializing_if = "is_false")]
    pub open_full: bool,
    /// Galería: tamaño de las tarjetas (0 pequeño, 1 mediano, 2 grande).
    #[serde(default = "mid_size", skip_serializing_if = "is_mid_size")]
    pub card_size: u8,
    /// Galería y tablero: vista previa de la tarjeta (0 portada de la página, 1 ninguna).
    #[serde(default, skip_serializing_if = "is_zero8")]
    pub card_preview: u8,
    /// Tabla: ajustar el texto de todas las celdas en vez de recortarlo.
    #[serde(default, skip_serializing_if = "is_false")]
    pub wrap_all: bool,
    /// Tabla: columnas cuyo contenido se ajusta (varias líneas) en vez de recortarse.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wrap_cols: Vec<Id>,
    /// Tabla: ancho (px) que el usuario dio a cada columna arrastrando su borde.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub col_widths: Vec<(Id, f32)>,
    /// No mostrar bajo la barra las píldoras de filtros y orden activos.
    #[serde(default, skip_serializing_if = "is_false")]
    pub hide_chips: bool,
    /// Tabla: cálculo que se muestra al pie de cada columna.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub calcs: Vec<(Id, Calc)>,
    /// Texto de búsqueda de la barra (no se guarda).
    #[serde(skip)]
    pub search: String,
}

fn mid_size() -> u8 {
    1
}

fn is_mid_size(v: &u8) -> bool {
    *v == 1
}

impl View {
    /// ¿Se ajusta (varias líneas) el contenido de esta propiedad en la vista?
    pub fn wraps(&self, col: Id) -> bool {
        self.wrap_all || self.wrap_cols.contains(&col)
    }
}

impl ColumnKind {
    /// Tipos cuyo contenido es texto y puede ocupar varias líneas.
    pub fn wrappable(self) -> bool {
        matches!(
            self,
            ColumnKind::Text
                | ColumnKind::Url
                | ColumnKind::Email
                | ColumnKind::Phone
                | ColumnKind::Place
                | ColumnKind::Formula
        )
    }
}

impl View {
    pub fn new(kind: ViewKind) -> Self {
        Self {
            id: new_id(),
            name: kind.label().into(),
            kind,
            filters: vec![],
            match_any: false,
            sorts: vec![],
            group_by: None,
            hidden: vec![],
            date_col: None,
            end_col: None,
            chart: 0,
            colors: vec![],
            v_lines: false,
            hide_icon: false,
            hide_title: false,
            limit: 0,
            open_full: false,
            card_size: 1,
            card_preview: 0,
            wrap_all: false,
            wrap_cols: vec![],
            col_widths: vec![],
            hide_chips: false,
            calcs: vec![],
            search: String::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Database {
    pub id: Id,
    pub name: String,
    #[serde(default)]
    pub icon: String,
    /// Plantillas de fila: páginas prediseñadas (título = nombre de la plantilla).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub templates: Vec<Row>,
    /// Plantilla que usa «Nuevo» (None = fila vacía).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_template: Option<Id>,
    #[serde(default)]
    pub description: String,
    pub columns: Vec<Column>,
    #[serde(default)]
    pub rows: Vec<Row>,
    pub views: Vec<View>,
    #[serde(default)]
    pub active_view: usize,
    /// Vistas bloqueadas: no se pueden cambiar sus ajustes.
    #[serde(default, skip_serializing_if = "is_false")]
    pub locked: bool,
    pub created: i64,
    pub updated: i64,
    /// Siguiente número de la propiedad ID.
    #[serde(default)]
    pub next_seq: u64,
    /// Banner de la página principal de la base (no se ve en las vistas ni al incrustarla).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<crate::Cover>,
}

/// Valores calculados de una base para dibujarla: fórmulas, rollups, relaciones.
#[derive(Default)]
pub struct Computed {
    /// (fila, columna) → texto ya calculado.
    pub values: HashMap<(Id, Id), String>,
    /// Texto con estilos de `style()` (solo cuando lo hay).
    pub styled: HashMap<(Id, Id), String>,
    /// (fila, columna) → error de fórmula.
    pub errors: HashMap<(Id, Id), String>,
    /// Filas de las bases relacionadas: base → [(fila, título)].
    pub rel_rows: HashMap<Id, Vec<(Id, String)>>,
    /// Icono (emoji) de las filas de las bases relacionadas: (base, fila) → icono.
    pub rel_icons: HashMap<(Id, Id), String>,
    /// Nombre de las bases relacionadas.
    pub rel_names: HashMap<Id, String>,
    /// Todas las bases (id, icono, nombre) para elegir el destino de una relación.
    pub all_dbs: Vec<(Id, String, String)>,
    /// Propiedades de las bases relacionadas: base → [(columna, nombre, tipo)].
    pub rel_cols: HashMap<Id, Vec<(Id, String, ColumnKind)>>,
}

impl Computed {
    pub fn get(&self, row: Id, col: Id) -> Option<&str> {
        self.values.get(&(row, col)).map(String::as_str)
    }
    pub fn get_styled(&self, row: Id, col: Id) -> Option<&str> {
        self.styled.get(&(row, col)).map(String::as_str)
    }
    pub fn rel_icon(&self, db: Id, row: Id) -> &str {
        self.rel_icons
            .get(&(db, row))
            .map(String::as_str)
            .unwrap_or("")
    }
    pub fn rel_title(&self, db: Id, row: Id) -> Option<&str> {
        self.rel_rows
            .get(&db)?
            .iter()
            .find(|r| r.0 == row)
            .map(|r| r.1.as_str())
    }
}

impl Database {
    pub fn new(name: &str) -> Self {
        let t = now_ms();
        let title = Column::new(tr("db.name"), ColumnKind::Text);
        let status = Column::new(tr("db.status"), ColumnKind::Status);
        let tags = Column::new(tr("db.tags"), ColumnKind::MultiSelect);
        let date = Column::new(tr("db.date"), ColumnKind::Date);
        let mut board = View::new(ViewKind::Board);
        board.group_by = Some(status.id);
        Self {
            id: new_id(),
            name: name.into(),
            icon: "🗃".into(),
            templates: vec![],
            default_template: None,
            description: String::new(),
            columns: vec![title, status, tags, date],
            rows: vec![],
            views: vec![View::new(ViewKind::Table), board],
            active_view: 0,
            locked: false,
            created: t,
            updated: t,
            next_seq: 0,
            cover: None,
        }
    }

    /// Fila nueva a partir de la plantilla predeterminada (o vacía).
    pub fn new_row(&self) -> Row {
        self.new_row_from(self.default_template)
    }

    /// Fila nueva copiando una plantilla (icono, portada, propiedades y bloques).
    pub fn new_row_from(&self, template: Option<Id>) -> Row {
        match template.and_then(|t| self.templates.iter().find(|r| r.id == t)) {
            Some(t) => t.instantiate(),
            None => Row::new(),
        }
    }

    /// Añade una plantilla vacía y devuelve su id.
    pub fn add_template(&mut self) -> Id {
        let t = Row::new();
        let id = t.id;
        self.templates.push(t);
        id
    }

    pub fn duplicate_template(&mut self, id: Id) -> Option<Id> {
        let i = self.templates.iter().position(|t| t.id == id)?;
        let mut c = self.templates[i].instantiate();
        let col = self.title_col();
        let name = c.text(col);
        if !name.is_empty() {
            *c.text_mut(col) = format!("{name} (2)");
        }
        let nid = c.id;
        self.templates.insert(i + 1, c);
        Some(nid)
    }

    pub fn delete_template(&mut self, id: Id) {
        self.templates.retain(|t| t.id != id);
        if self.default_template == Some(id) {
            self.default_template = None;
        }
    }

    /// Nombre de una plantilla (su título, o «sin título»).
    pub fn template_name(&self, t: &Row) -> String {
        self.row_title(t)
    }

    pub fn display_name(&self) -> &str {
        if self.name.trim().is_empty() {
            tr("db.untitled")
        } else {
            &self.name
        }
    }

    /// Id de la primera columna: el título de cada fila.
    pub fn title_col(&self) -> Id {
        self.columns[0].id
    }

    pub fn row_title(&self, row: &Row) -> String {
        let t = row.text(self.title_col());
        if t.trim().is_empty() {
            tr("db.untitled").into()
        } else {
            t
        }
    }

    pub fn column(&self, id: Id) -> Option<&Column> {
        self.columns.iter().find(|c| c.id == id)
    }

    /// Asigna número de ID a las filas que aún no lo tienen.
    pub fn ensure_seqs(&mut self) -> bool {
        let mut changed = false;
        let max = self.rows.iter().map(|r| r.seq).max().unwrap_or(0);
        self.next_seq = self.next_seq.max(max);
        for r in self.rows.iter_mut().filter(|r| r.seq == 0) {
            self.next_seq += 1;
            r.seq = self.next_seq;
            changed = true;
        }
        changed
    }

    /// Columna usada para agrupar el tablero.
    pub fn group_col(&self, view: &View) -> Option<Id> {
        view.group_by
            .filter(|g| {
                self.column(*g)
                    .map(|c| c.kind.has_options())
                    .unwrap_or(false)
            })
            .or_else(|| {
                self.columns
                    .iter()
                    .find(|c| matches!(c.kind, ColumnKind::Status | ColumnKind::Select))
                    .map(|c| c.id)
            })
    }

    /// Columna para agrupar un gráfico (acepta también casillas y personas).
    pub fn chart_col(&self, view: &View) -> Option<Id> {
        view.group_by
            .filter(|g| self.column(*g).is_some_and(|c| c.kind.groupable()))
            .or_else(|| {
                self.columns
                    .iter()
                    .find(|c| c.kind.groupable())
                    .map(|c| c.id)
            })
    }

    /// Columna de fecha de la vista (o la primera de tipo fecha).
    pub fn date_col(&self, view: &View) -> Option<Id> {
        let ok = |id: Id| {
            self.column(id).is_some_and(|c| {
                matches!(
                    c.kind,
                    ColumnKind::Date | ColumnKind::CreatedTime | ColumnKind::EditedTime
                )
            })
        };
        view.date_col.filter(|d| ok(*d)).or_else(|| {
            self.columns
                .iter()
                .find(|c| c.kind == ColumnKind::Date)
                .map(|c| c.id)
        })
    }

    /// Fecha (AAAA-MM-DD) de una fila en una columna de fecha, incluidas las automáticas.
    pub fn row_date(&self, row: &Row, col: Id) -> Option<String> {
        match self.column(col)?.kind {
            ColumnKind::CreatedTime => Some(fmt_ms(row.created, false)),
            ColumnKind::EditedTime => Some(fmt_ms(row.edited(), false)),
            _ => {
                let t = row.text(col);
                (t.len() >= 10).then(|| t[..10].to_string())
            }
        }
    }

    /// Color condicional de una fila en esta vista.
    pub fn row_color(&self, row: &Row, view: &View, comp: &Computed) -> Option<u8> {
        view.colors
            .iter()
            .find(|r| self.matches(row, &r.filter, comp))
            .map(|r| r.color)
    }

    fn matches(&self, row: &Row, f: &Filter, comp: &Computed) -> bool {
        let raw = comp
            .get(row.id, f.col)
            .map(str::to_string)
            .unwrap_or_else(|| row.text(f.col));
        let v = raw.to_lowercase();
        let target = f.value.to_lowercase();
        let num = |s: &str| s.trim().parse::<f64>().ok();
        match f.op {
            FilterOp::Contains => v.contains(&target),
            FilterOp::NotContains => !v.contains(&target),
            FilterOp::Eq => match self.column(f.col).map(|c| c.kind) {
                Some(k) if k.is_multi() => {
                    row.tags(f.col).iter().any(|t| t.to_lowercase() == target)
                }
                Some(ColumnKind::Checkbox) => {
                    (v == "true") == matches!(target.as_str(), "true" | "sí" | "si" | "1" | "x")
                }
                _ => v == target,
            },
            FilterOp::Neq => v != target,
            FilterOp::Empty => v.trim().is_empty(),
            FilterOp::NotEmpty => !v.trim().is_empty(),
            FilterOp::Gt => match (num(&v), num(&target)) {
                (Some(a), Some(b)) => a > b,
                _ => !v.is_empty() && v > target,
            },
            FilterOp::Lt => match (num(&v), num(&target)) {
                (Some(a), Some(b)) => a < b,
                _ => !v.is_empty() && v < target,
            },
        }
    }

    /// Índices de filas visibles en la vista, filtradas y ordenadas.
    pub fn visible_rows(&self, view: &View) -> Vec<usize> {
        self.visible_rows_with(view, &Computed::default())
    }

    /// Igual que `visible_rows`, pero filtra y ordena también por valores calculados.
    pub fn visible_rows_with(&self, view: &View, comp: &Computed) -> Vec<usize> {
        let valid: Vec<&Filter> = view
            .filters
            .iter()
            .filter(|f| self.column(f.col).is_some())
            .collect();
        let needle = view.search.trim().to_lowercase();
        let mut idx: Vec<usize> = (0..self.rows.len())
            .filter(|&i| {
                let row = &self.rows[i];
                if !needle.is_empty()
                    && !self.columns.iter().any(|c| {
                        let t = comp
                            .get(row.id, c.id)
                            .map(str::to_string)
                            .unwrap_or_else(|| row.text(c.id));
                        t.to_lowercase().contains(&needle)
                    })
                    && !row
                        .blocks
                        .iter()
                        .any(|b| b.text.to_lowercase().contains(&needle))
                {
                    return false;
                }
                if valid.is_empty() {
                    return true;
                }
                if view.match_any {
                    valid.iter().any(|f| self.matches(row, f, comp))
                } else {
                    valid.iter().all(|f| self.matches(row, f, comp))
                }
            })
            .collect();
        let text = |i: usize, col: Id| {
            comp.get(self.rows[i].id, col)
                .map(str::to_string)
                .unwrap_or_else(|| self.sort_text(&self.rows[i], col))
        };
        if !view.sorts.is_empty() {
            idx.sort_by(|&a, &b| {
                for s in &view.sorts {
                    let (va, vb) = (text(a, s.col), text(b, s.col));
                    let ord = match (va.is_empty(), vb.is_empty()) {
                        (true, true) => std::cmp::Ordering::Equal,
                        (true, false) => return std::cmp::Ordering::Greater,
                        (false, true) => return std::cmp::Ordering::Less,
                        _ => match (va.trim().parse::<f64>(), vb.trim().parse::<f64>()) {
                            (Ok(x), Ok(y)) => {
                                x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal)
                            }
                            _ => va.to_lowercase().cmp(&vb.to_lowercase()),
                        },
                    };
                    let ord = if s.desc { ord.reverse() } else { ord };
                    if ord != std::cmp::Ordering::Equal {
                        return ord;
                    }
                }
                std::cmp::Ordering::Equal
            });
        }
        idx
    }

    fn sort_text(&self, row: &Row, col: Id) -> String {
        match self.column(col).map(|c| c.kind) {
            Some(ColumnKind::CreatedTime) => row.created.to_string(),
            Some(ColumnKind::EditedTime) => row.edited().to_string(),
            Some(ColumnKind::UniqueId) => row.seq.to_string(),
            _ => row.text(col),
        }
    }
}

/// Fecha local de una marca de tiempo en milisegundos.
pub fn fmt_ms(ms: i64, with_time: bool) -> String {
    use chrono::TimeZone;
    match chrono::Local.timestamp_millis_opt(ms).single() {
        Some(d) if with_time => d.format("%Y-%m-%d %H:%M").to_string(),
        Some(d) => d.format("%Y-%m-%d").to_string(),
        None => String::new(),
    }
}

/// Función `prop("Nombre")` de las fórmulas de una fila.
fn formula_prop<'a>(
    dbs: &'a BTreeMap<Id, Database>,
    db: &'a Database,
    row: &'a Row,
    depth: u8,
) -> impl Fn(&str) -> Value + 'a {
    move |name: &str| {
        if name == "\u{1}id" {
            return Value::Str(row.id.to_string());
        }
        db.columns
            .iter()
            .find(|c| c.name.eq_ignore_ascii_case(name.trim()))
            .map(|c| value_of(dbs, db, row, c, depth + 1).unwrap_or(Value::Empty))
            .unwrap_or(Value::Empty)
    }
}

/// Evalúa un borrador de fórmula sobre una fila (vista previa del editor; sin relaciones).
pub fn preview_formula(
    db: &Database,
    row: &Row,
    src: &str,
) -> Result<(Value, Vec<formula::Notice>), String> {
    let none = BTreeMap::new();
    formula::eval_notices(src, &formula_prop(&none, db, row, 0))
}

/// Aviso lanzado por una fórmula `notify()` de una fila.
#[derive(Clone, Debug)]
pub struct RowNotice {
    pub db: Id,
    pub row: Id,
    pub col: Id,
    pub notice: formula::Notice,
}

/// Recorre todas las fórmulas que usan `notify(` y reúne los avisos que se cumplen ahora.
pub fn formula_notices(dbs: &BTreeMap<Id, Database>) -> Vec<RowNotice> {
    let mut out = vec![];
    for db in dbs.values() {
        for col in db.columns.iter().filter(|c| {
            c.kind == ColumnKind::Formula && {
                let f = c.formula.to_lowercase();
                f.contains("notify(") || f.contains("avisar(") || f.contains("notificar(")
            }
        }) {
            for row in &db.rows {
                if let Ok((_, notes)) =
                    formula::eval_notices(&col.formula, &formula_prop(dbs, db, row, 0))
                {
                    out.extend(notes.into_iter().map(|notice| RowNotice {
                        db: db.id,
                        row: row.id,
                        col: col.id,
                        notice,
                    }));
                }
            }
        }
    }
    out
}

/// Valor de una propiedad para fórmulas y rollups.
pub fn value_of(
    dbs: &BTreeMap<Id, Database>,
    db: &Database,
    row: &Row,
    col: &Column,
    depth: u8,
) -> Result<Value, String> {
    if depth > 8 {
        return Err(tr("db.circular_reference_between_formulas").into());
    }
    Ok(match col.kind {
        ColumnKind::Number => row
            .text(col.id)
            .trim()
            .parse()
            .map(Value::Num)
            .unwrap_or(Value::Empty),
        ColumnKind::Checkbox => Value::Bool(row.text(col.id) == "true"),
        ColumnKind::Formula => formula::eval(&col.formula, &formula_prop(dbs, db, row, depth))?,
        ColumnKind::Date => match row
            .text(col.id)
            .split(['/', '@'])
            .next()
            .unwrap_or("")
            .trim()
        {
            "" => Value::Empty,
            t => formula::parse_date_value(t),
        },
        ColumnKind::MultiSelect | ColumnKind::Person | ColumnKind::Files => {
            let tags = row.tags(col.id);
            if tags.is_empty() {
                Value::Empty
            } else {
                Value::List(tags.into_iter().map(Value::Str).collect())
            }
        }
        ColumnKind::Rollup => rollup(dbs, db, row, col, depth)?,
        ColumnKind::Relation => {
            let target = col.relation.and_then(|t| dbs.get(&t));
            let names: Vec<String> = row
                .related(col.id)
                .iter()
                .filter_map(|rid| {
                    target
                        .and_then(|t| t.rows.iter().find(|r| r.id == *rid))
                        .map(|r| target.unwrap().row_title(r))
                })
                .collect();
            if names.is_empty() {
                Value::Empty
            } else {
                Value::Str(names.join(", "))
            }
        }
        ColumnKind::UniqueId => {
            if col.prefix.is_empty() {
                Value::Num(row.seq as f64)
            } else {
                Value::Str(format!("{}-{}", col.prefix, row.seq))
            }
        }
        ColumnKind::CreatedTime => Value::Str(fmt_ms(row.created, true)),
        ColumnKind::EditedTime => Value::Str(fmt_ms(row.edited(), true)),
        ColumnKind::CreatedBy | ColumnKind::EditedBy => Value::Str(user_name()),
        ColumnKind::Button => Value::Empty,
        _ => {
            let t = row.text(col.id);
            if t.is_empty() {
                Value::Empty
            } else {
                Value::Str(t)
            }
        }
    })
}

fn rollup(
    dbs: &BTreeMap<Id, Database>,
    db: &Database,
    row: &Row,
    col: &Column,
    depth: u8,
) -> Result<Value, String> {
    let Some(cfg) = &col.rollup else {
        return Ok(Value::Empty);
    };
    let Some(rel) = db
        .column(cfg.relation)
        .filter(|c| c.kind == ColumnKind::Relation)
    else {
        return Err(tr("db.pick_a_relation").into());
    };
    let Some(target) = rel.relation.and_then(|t| dbs.get(&t)) else {
        return Err(tr("db.the_relation_does_not_point").into());
    };
    let rows: Vec<&Row> = row
        .related(rel.id)
        .iter()
        .filter_map(|rid| target.rows.iter().find(|r| r.id == *rid))
        .collect();
    if cfg.func == RollupFn::Count {
        return Ok(Value::Num(rows.len() as f64));
    }
    let Some(tcol) = target.column(cfg.target) else {
        return Err(tr("db.pick_a_property").into());
    };
    let vals: Vec<Value> = rows
        .iter()
        .map(|r| value_of(dbs, target, r, tcol, depth + 1))
        .collect::<Result<_, _>>()?;
    let nums: Vec<f64> = vals.iter().filter_map(Value::num).collect();
    Ok(match cfg.func {
        RollupFn::ShowAll => {
            let t: Vec<String> = vals
                .iter()
                .filter(|v| !v.is_empty())
                .map(Value::text)
                .collect();
            if t.is_empty() {
                Value::Empty
            } else {
                Value::Str(t.join(", "))
            }
        }
        RollupFn::Count => unreachable!(),
        RollupFn::CountValues => Value::Num(vals.iter().filter(|v| !v.is_empty()).count() as f64),
        RollupFn::Sum => Value::Num(nums.iter().sum()),
        RollupFn::Average if nums.is_empty() => Value::Empty,
        RollupFn::Average => Value::Num(nums.iter().sum::<f64>() / nums.len() as f64),
        RollupFn::Min => nums
            .iter()
            .cloned()
            .reduce(f64::min)
            .map(Value::Num)
            .unwrap_or(Value::Empty),
        RollupFn::Max => nums
            .iter()
            .cloned()
            .reduce(f64::max)
            .map(Value::Num)
            .unwrap_or(Value::Empty),
        RollupFn::PercentChecked if vals.is_empty() => Value::Empty,
        RollupFn::PercentChecked => Value::Str(format!(
            "{}%",
            formula::fmt_num(
                (vals.iter().filter(|v| v.truthy()).count() as f64 * 100.0 / vals.len() as f64)
                    .round()
            )
        )),
    })
}

/// Calcula fórmulas, rollups y relaciones de la base `db_id` para dibujarla.
pub fn compute(dbs: &BTreeMap<Id, Database>, db_id: Id) -> Computed {
    let mut out = Computed {
        all_dbs: dbs
            .values()
            .map(|d| (d.id, d.icon.clone(), d.display_name().to_string()))
            .collect(),
        ..Default::default()
    };
    let Some(db) = dbs.get(&db_id) else {
        return out;
    };
    for col in &db.columns {
        if let Some(t) = col.relation.and_then(|t| dbs.get(&t)) {
            out.rel_rows
                .entry(t.id)
                .or_insert_with(|| t.rows.iter().map(|r| (r.id, t.row_title(r))).collect());
            out.rel_names.insert(t.id, t.display_name().to_string());
            for r in &t.rows {
                if !r.icon.is_empty() {
                    out.rel_icons.insert((t.id, r.id), r.icon.clone());
                }
            }
            out.rel_cols.insert(
                t.id,
                t.columns
                    .iter()
                    .map(|c| (c.id, c.name.clone(), c.kind))
                    .collect(),
            );
        }
    }
    let derived: Vec<&Column> = db
        .columns
        .iter()
        .filter(|c| {
            matches!(
                c.kind,
                ColumnKind::Formula | ColumnKind::Rollup | ColumnKind::Relation
            )
        })
        .collect();
    if derived.is_empty() {
        return out;
    }
    for row in &db.rows {
        for col in &derived {
            match value_of(dbs, db, row, col, 0) {
                Ok(v) => {
                    let t = v.text();
                    let plain = formula::strip_style(&t);
                    if plain != t {
                        out.styled.insert((row.id, col.id), t);
                    }
                    out.values.insert((row.id, col.id), plain);
                }
                Err(e) => {
                    out.errors.insert((row.id, col.id), e);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_and_sort() {
        let mut db = Database::new("t");
        let num = Column::new("n", ColumnKind::Number);
        let nid = num.id;
        db.columns.push(num);
        for (name, n) in [("b", "10"), ("a", "2"), ("c", "")] {
            let mut r = Row::new();
            *r.text_mut(db.title_col()) = name.into();
            *r.text_mut(nid) = n.into();
            db.rows.push(r);
        }
        let mut v = View::new(ViewKind::Table);
        v.sorts.push(Sort {
            col: nid,
            desc: false,
        });
        let order: Vec<String> = db
            .visible_rows(&v)
            .iter()
            .map(|&i| db.row_title(&db.rows[i]))
            .collect();
        assert_eq!(order, ["a", "b", "c"]);
        v.filters.push(Filter {
            col: nid,
            op: FilterOp::Gt,
            value: "5".into(),
        });
        assert_eq!(db.visible_rows(&v).len(), 1);
    }

    #[test]
    fn cell_roundtrip() {
        let mut r = Row::new();
        r.tags_mut(1).push("x".into());
        r.bool_mut(2);
        let s = serde_json::to_string(&r).unwrap();
        let back: Row = serde_json::from_str(&s).unwrap();
        assert_eq!(back.tags(1), vec!["x".to_string()]);
        assert_eq!(back.cells.get(&2), Some(&Cell::Bool(false)));
    }

    #[test]
    fn formula_relation_and_rollup() {
        // Proyectos ← tareas (con horas). Cada proyecto suma las horas de sus tareas.
        let mut tasks = Database::new("Tareas");
        let hours = Column::new("Horas", ColumnKind::Number);
        let hid = hours.id;
        tasks.columns.push(hours);
        let mut ids = vec![];
        for h in ["3", "4.5"] {
            let mut r = Row::new();
            *r.text_mut(hid) = h.into();
            ids.push(r.id);
            tasks.rows.push(r);
        }
        let mut projects = Database::new("Proyectos");
        let mut rel = Column::new("Tareas", ColumnKind::Relation);
        rel.relation = Some(tasks.id);
        let mut roll = Column::new("Total", ColumnKind::Rollup);
        roll.rollup = Some(RollupCfg {
            relation: rel.id,
            target: hid,
            func: RollupFn::Sum,
        });
        let mut f = Column::new("Días", ColumnKind::Formula);
        f.formula = "round(prop(\"Total\") / 8, 2)".into();
        let (rel_id, roll_id, f_id) = (rel.id, roll.id, f.id);
        projects.columns.extend([rel, roll, f]);
        let mut p = Row::new();
        *p.tags_mut(rel_id) = ids.iter().map(|i| i.to_string()).collect();
        let pid = p.id;
        projects.rows.push(p);
        let proj_id = projects.id;

        let mut dbs = BTreeMap::new();
        dbs.insert(tasks.id, tasks);
        dbs.insert(proj_id, projects);
        let c = compute(&dbs, proj_id);
        assert_eq!(c.get(pid, roll_id), Some("7.5"));
        assert_eq!(c.get(pid, f_id), Some("0.94"));
        assert_eq!(c.get(pid, rel_id), Some("Sin título, Sin título"));
    }

    #[test]
    fn formulas_can_notify() {
        let mut db = Database::new("Tareas");
        let date = db
            .columns
            .iter()
            .find(|c| c.kind == ColumnKind::Date)
            .unwrap()
            .id;
        let mut f = Column::new("Aviso", ColumnKind::Formula);
        f.formula = "notify(prop(\"Fecha\") < today(), \"Vencida\", prop(\"Fecha\"))".into();
        db.columns.push(f);
        for d in ["2000-01-01", "2999-01-01"] {
            let mut r = Row::new();
            *r.text_mut(date) = d.into();
            db.rows.push(r);
        }
        let mut dbs = BTreeMap::new();
        dbs.insert(db.id, db);
        let n = formula_notices(&dbs);
        assert_eq!(n.len(), 1);
        assert_eq!(n[0].notice.message, "Vencida");
    }

    #[test]
    fn notify_can_skip_done_rows() {
        let mut db = Database::new("Tareas");
        let date = db
            .columns
            .iter()
            .find(|c| c.kind == ColumnKind::Date)
            .unwrap()
            .id;
        let st = db
            .columns
            .iter()
            .find(|c| c.kind == ColumnKind::Status)
            .unwrap();
        let (st_id, st_name) = (st.id, st.name.clone());
        let mut f = Column::new("Aviso", ColumnKind::Formula);
        f.formula = format!(
            "notify(prop(\"Fecha\") < today() and prop(\"{st_name}\") != \"Listo\", \"Vencida\", prop(\"Fecha\"), \"#411DC2\", \"gray\", \"Aviso propio\")"
        );
        db.columns.push(f);
        for state in ["En curso", "Listo"] {
            let mut r = Row::new();
            *r.text_mut(date) = "2000-01-01".into();
            *r.text_mut(st_id) = state.into();
            db.rows.push(r);
        }
        let mut dbs = BTreeMap::new();
        dbs.insert(db.id, db);
        let n = formula_notices(&dbs);
        assert_eq!(n.len(), 1, "la fila en «Listo» no debe avisar");
        assert_eq!(n[0].notice.title_color.as_deref(), Some("#411dc2"));
        assert_eq!(n[0].notice.sub_color.as_deref(), Some("gray"));
        assert_eq!(n[0].notice.detail.as_deref(), Some("Aviso propio"));
    }

    #[test]
    fn ids_are_assigned_once() {
        let mut db = Database::new("x");
        db.rows.push(Row::new());
        db.rows.push(Row::new());
        assert!(db.ensure_seqs());
        assert_eq!(
            db.rows.iter().map(|r| r.seq).collect::<Vec<_>>(),
            vec![1, 2]
        );
        db.rows.push(Row::new());
        db.ensure_seqs();
        assert_eq!(db.rows[2].seq, 3);
        assert!(!db.ensure_seqs());
    }
}

/// Cálculo del pie de una columna de tabla.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Calc {
    CountAll,
    CountEmpty,
    CountNotEmpty,
    PercentEmpty,
    PercentNotEmpty,
    Sum,
    Average,
    Median,
    Min,
    Max,
    Range,
}

impl Calc {
    pub const ALL: [Calc; 11] = [
        Calc::CountAll,
        Calc::CountEmpty,
        Calc::CountNotEmpty,
        Calc::PercentEmpty,
        Calc::PercentNotEmpty,
        Calc::Sum,
        Calc::Average,
        Calc::Median,
        Calc::Min,
        Calc::Max,
        Calc::Range,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Calc::CountAll => tr("db.calc_count_all"),
            Calc::CountEmpty => tr("db.calc_count_empty"),
            Calc::CountNotEmpty => tr("db.calc_count_not_empty"),
            Calc::PercentEmpty => tr("db.calc_percent_empty"),
            Calc::PercentNotEmpty => tr("db.calc_percent_not_empty"),
            Calc::Sum => tr("db.calc_sum"),
            Calc::Average => tr("db.calc_average"),
            Calc::Median => tr("db.calc_median"),
            Calc::Min => tr("db.calc_min"),
            Calc::Max => tr("db.calc_max"),
            Calc::Range => tr("db.calc_range"),
        }
    }
    pub fn numeric(self) -> bool {
        matches!(
            self,
            Calc::Sum | Calc::Average | Calc::Median | Calc::Min | Calc::Max | Calc::Range
        )
    }
}

fn fmt_num(x: f64) -> String {
    if (x - x.round()).abs() < 1e-9 {
        format!("{}", x.round() as i64)
    } else {
        let s = format!("{x:.2}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

impl Database {
    /// Valor de una celda como texto (usa el valor calculado si lo hay).
    fn cell_text(&self, row: &Row, col: Id, comp: &Computed) -> String {
        comp.get(row.id, col)
            .map(str::to_string)
            .unwrap_or_else(|| row.text(col))
    }

    /// Resultado de un cálculo de pie de columna sobre las filas `rows` (índices).
    pub fn calc(&self, col: Id, rows: &[usize], f: Calc, comp: &Computed) -> String {
        let multi = self.column(col).is_some_and(|c| c.kind.is_multi());
        let vals: Vec<String> = rows
            .iter()
            .map(|&i| {
                let r = &self.rows[i];
                if multi {
                    r.tags(col).join(",")
                } else {
                    self.cell_text(r, col, comp)
                }
            })
            .collect();
        let total = vals.len();
        let filled = vals
            .iter()
            .filter(|v| !v.trim().is_empty() && v.trim() != "false")
            .count();
        let pct = |n: usize| {
            if total == 0 {
                "0%".to_string()
            } else {
                format!("{}%", (n as f64 * 100.0 / total as f64).round() as i64)
            }
        };
        match f {
            Calc::CountAll => total.to_string(),
            Calc::CountNotEmpty => filled.to_string(),
            Calc::CountEmpty => (total - filled).to_string(),
            Calc::PercentNotEmpty => pct(filled),
            Calc::PercentEmpty => pct(total - filled),
            _ => {
                let mut n: Vec<f64> = vals.iter().filter_map(|v| v.trim().parse().ok()).collect();
                if n.is_empty() {
                    return String::new();
                }
                n.sort_by(|a, b| a.total_cmp(b));
                let sum: f64 = n.iter().sum();
                fmt_num(match f {
                    Calc::Sum => sum,
                    Calc::Average => sum / n.len() as f64,
                    Calc::Median => {
                        let m = n.len() / 2;
                        if n.len() % 2 == 1 {
                            n[m]
                        } else {
                            (n[m - 1] + n[m]) / 2.0
                        }
                    }
                    Calc::Min => n[0],
                    Calc::Max => n[n.len() - 1],
                    _ => n[n.len() - 1] - n[0],
                })
            }
        }
    }
}

#[cfg(test)]
mod calc_tests {
    use super::*;

    #[test]
    fn calcs() {
        let mut db = Database::new("t");
        let num = Column::new("n", ColumnKind::Number);
        let nid = num.id;
        db.columns.push(num);
        for v in ["1", "4", "", "10"] {
            let mut r = Row::new();
            *r.text_mut(nid) = v.into();
            db.rows.push(r);
        }
        let all: Vec<usize> = (0..4).collect();
        let c = Computed::default();
        assert_eq!(db.calc(nid, &all, Calc::Sum, &c), "15");
        assert_eq!(db.calc(nid, &all, Calc::Average, &c), "5");
        assert_eq!(db.calc(nid, &all, Calc::Median, &c), "4");
        assert_eq!(db.calc(nid, &all, Calc::Range, &c), "9");
        assert_eq!(db.calc(nid, &all, Calc::CountEmpty, &c), "1");
        assert_eq!(db.calc(nid, &all, Calc::PercentNotEmpty, &c), "75%");
    }
}

#[cfg(test)]
mod icon_tests {
    use super::*;

    #[test]
    fn column_icon_survives_save_and_duplicate() {
        let mut c = Column::new("x", ColumnKind::Text);
        assert!(!serde_json::to_string(&c).unwrap().contains("icon"));
        c.icon = "🔥".into();
        let back: Column = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(back.icon, "🔥");
        assert_eq!(c.clone().icon, "🔥");
    }
}

#[cfg(test)]
mod template_tests {
    use super::*;

    #[test]
    fn new_row_uses_default_template() {
        let mut db = Database::new("T");
        assert!(db.new_row().icon.is_empty());
        let id = db.add_template();
        let tc = db.title_col();
        let sc = db.columns[1].id;
        let t = db.templates.last_mut().unwrap();
        t.icon = "📚".into();
        t.cover = Some(crate::Cover::Gradient(2));
        *t.text_mut(tc) = "Reunión".into();
        *t.text_mut(sc) = "Hecho".into();
        t.blocks
            .push(crate::Block::new(crate::BlockKind::Paragraph));
        let bid = t.blocks[0].id;
        assert!(db.new_row().icon.is_empty());
        db.default_template = Some(id);
        let r = db.new_row();
        assert_eq!(r.icon, "📚");
        assert!(r.cover.is_some());
        assert_eq!(r.text(tc), "Reunión");
        assert_eq!(r.text(sc), "Hecho");
        assert_eq!(r.blocks.len(), 1);
        assert_ne!(r.blocks[0].id, bid);
        assert_ne!(r.id, id);
        assert!(db.new_row_from(None).icon.is_empty());
    }

    #[test]
    fn duplicate_and_delete_templates() {
        let mut db = Database::new("T");
        let a = db.add_template();
        let tc = db.title_col();
        *db.templates[0].text_mut(tc) = "Tarea".into();
        db.default_template = Some(a);
        let b = db.duplicate_template(a).unwrap();
        assert_eq!(db.templates.len(), 2);
        assert_eq!(db.templates[1].text(tc), "Tarea (2)");
        db.delete_template(a);
        assert_eq!(db.templates.len(), 1);
        assert_eq!(db.templates[0].id, b);
        assert_eq!(db.default_template, None);
    }

    #[test]
    fn templates_roundtrip_and_old_files_load() {
        let mut db = Database::new("T");
        let a = db.add_template();
        db.default_template = Some(a);
        let s = serde_json::to_string(&db).unwrap();
        let back: Database = serde_json::from_str(&s).unwrap();
        assert_eq!(back.templates.len(), 1);
        assert_eq!(back.default_template, Some(a));
        let plain = serde_json::to_string(&Database::new("U")).unwrap();
        assert!(!plain.contains("templates"));
        let old: Database = serde_json::from_str(&plain).unwrap();
        assert!(old.templates.is_empty());
    }
}
