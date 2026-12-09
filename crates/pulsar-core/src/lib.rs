//! Núcleo de Pulsar: modelo de datos, persistencia y lógica, sin dependencias de UI.

pub mod board;
pub mod board_tools;
pub mod button;
pub mod dateval;
pub mod db;
pub mod formula;
pub mod formula_docs;
pub mod graph;
pub mod html;
pub mod i18n;
pub mod latex;
pub mod md;
pub mod model;
pub mod pws;
pub mod signing;
pub mod store;

pub use button::{Assign, ButtonCfg, Open, PageRef, RunCtx, RunOut, Step};
pub use dateval::DateVal;
pub use db::*;
pub use formula::Value;
pub use model::*;
pub use store::{AiNotice, Workspace};
