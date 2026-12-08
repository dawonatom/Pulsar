//! Grafo de relaciones (como el Graph view de Obsidian): páginas, bases de datos y filas
//! como nodos; enlaces entre ellos como aristas.

use crate::db::ColumnKind;
use crate::model::{Block, BlockKind, Id};
use crate::store::Workspace;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Filtros, fuerzas y aspecto del grafo (se guardan con los ajustes).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct GraphCfg {
    pub search: String,
    /// Mostrar filas de bases de datos.
    pub rows: bool,
    /// Mostrar las bases de datos como nodos.
    pub databases: bool,
    /// Unir cada sub-página con su página madre.
    pub hierarchy: bool,
    /// Mostrar nodos sin enlaces.
    pub orphans: bool,
    pub arrows: bool,
    /// Zoom a partir del que aparecen los nombres (0..1 en la barra).
    pub text_fade: f32,
    pub node_size: f32,
    pub line_width: f32,
    pub center: f32,
    pub repel: f32,
    pub link: f32,
    pub distance: f32,
}

impl Default for GraphCfg {
    fn default() -> Self {
        Self {
            search: String::new(),
            rows: true,
            databases: true,
            hierarchy: true,
            orphans: true,
            arrows: false,
            text_fade: 0.5,
            node_size: 1.0,
            line_width: 1.0,
            center: 0.5,
            repel: 0.5,
            link: 0.5,
            distance: 0.5,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum NodeRef {
    Note(Id),
    Db(Id),
    /// Fila: (base de datos, fila).
    Row(Id, Id),
}

#[derive(Clone, Debug)]
pub struct GraphNode {
    pub key: NodeRef,
    pub title: String,
    pub icon: String,
}

#[derive(Default, Debug)]
pub struct Graph {
    pub nodes: Vec<GraphNode>,
    /// Aristas dirigidas (origen, destino) sin duplicados ni bucles.
    pub edges: Vec<(usize, usize)>,
}

impl Graph {
    pub fn degree(&self) -> Vec<usize> {
        let mut d = vec![0; self.nodes.len()];
        for &(a, b) in &self.edges {
            d[a] += 1;
            d[b] += 1;
        }
        d
    }
}

/// Destinos que enlazan los bloques de una página.
fn block_links(blocks: &[Block], out: &mut Vec<NodeRef>) {
    for b in blocks {
        match b.kind {
            BlockKind::Page => {
                if let Some(t) = b.target {
                    out.push(NodeRef::Note(t));
                }
            }
            BlockKind::Database => {
                if let Some(t) = b.target {
                    out.push(NodeRef::Db(t));
                }
            }
            BlockKind::Board => {
                if let Some(board) = &b.board {
                    out.extend(board.links().map(NodeRef::Note));
                }
            }
            _ => {}
        }
    }
}

pub fn build(ws: &Workspace, cfg: &GraphCfg) -> Graph {
    let mut g = Graph::default();
    let mut index: HashMap<NodeRef, usize> = HashMap::new();
    let mut add = |g: &mut Graph, key: NodeRef, title: String, icon: String| {
        index.insert(key, g.nodes.len());
        g.nodes.push(GraphNode { key, title, icon });
    };
    for n in ws.notes.values().filter(|n| !n.trashed) {
        add(
            &mut g,
            NodeRef::Note(n.id),
            n.display_title().to_string(),
            n.icon.clone(),
        );
    }
    for id in &ws.db_order {
        let Some(db) = ws.databases.get(id) else {
            continue;
        };
        if cfg.databases {
            add(
                &mut g,
                NodeRef::Db(db.id),
                db.display_name().to_string(),
                db.icon.clone(),
            );
        }
        if cfg.rows {
            for r in &db.rows {
                add(
                    &mut g,
                    NodeRef::Row(db.id, r.id),
                    db.row_title(r),
                    r.icon.clone(),
                );
            }
        }
    }

    let mut raw: Vec<(NodeRef, NodeRef)> = vec![];
    let mut links = vec![];
    for n in ws.notes.values().filter(|n| !n.trashed) {
        links.clear();
        block_links(&n.blocks, &mut links);
        raw.extend(links.iter().map(|t| (NodeRef::Note(n.id), *t)));
        if cfg.hierarchy
            && let Some(p) = n.parent
        {
            raw.push((NodeRef::Note(p), NodeRef::Note(n.id)));
        }
    }
    for db in ws.databases.values() {
        let rels: Vec<(Id, Id)> = db
            .columns
            .iter()
            .filter(|c| c.kind == ColumnKind::Relation)
            .filter_map(|c| c.relation.map(|t| (c.id, t)))
            .collect();
        for r in &db.rows {
            let me = NodeRef::Row(db.id, r.id);
            if cfg.hierarchy {
                raw.push((NodeRef::Db(db.id), me));
            }
            links.clear();
            block_links(&r.blocks, &mut links);
            raw.extend(links.iter().map(|t| (me, *t)));
            for (col, target) in &rels {
                for rid in r.related(*col) {
                    raw.push((me, NodeRef::Row(*target, rid)));
                }
            }
        }
    }
    // Con las bases ocultas, una página que contiene una base enlaza con sus filas.
    if !cfg.databases && cfg.rows {
        let extra: Vec<(NodeRef, NodeRef)> = raw
            .iter()
            .filter_map(|(a, b)| match b {
                NodeRef::Db(d) => ws.databases.get(d).map(|db| (*a, db)),
                _ => None,
            })
            .flat_map(|(a, db)| db.rows.iter().map(move |r| (a, NodeRef::Row(db.id, r.id))))
            .collect();
        raw.extend(extra);
    }

    let mut seen = HashSet::new();
    for (a, b) in raw {
        let (Some(&i), Some(&j)) = (index.get(&a), index.get(&b)) else {
            continue;
        };
        if i != j && seen.insert((i.min(j), i.max(j))) {
            g.edges.push((i, j));
        }
    }

    // Búsqueda y huérfanos: se quitan nodos y se renumeran las aristas.
    let q = cfg.search.trim().to_lowercase();
    let deg = g.degree();
    let keep: Vec<bool> = g
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| {
            (cfg.orphans || deg[i] > 0) && (q.is_empty() || n.title.to_lowercase().contains(&q))
        })
        .collect();
    if keep.iter().all(|k| *k) {
        return g;
    }
    let mut remap = vec![usize::MAX; g.nodes.len()];
    let mut nodes = vec![];
    for (i, n) in g.nodes.into_iter().enumerate() {
        if keep[i] {
            remap[i] = nodes.len();
            nodes.push(n);
        }
    }
    let edges = g
        .edges
        .into_iter()
        .filter(|(a, b)| keep[*a] && keep[*b])
        .map(|(a, b)| (remap[a], remap[b]))
        .collect();
    Graph { nodes, edges }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::{Board, Elem, Element};

    #[test]
    fn edges_from_pages_hierarchy_and_boards() {
        let dir = std::env::temp_dir().join(format!("pulsar-graph-{}", crate::new_id()));
        let mut ws = Workspace::open(dir.clone());
        let a = ws.create_note(None);
        let b = ws.create_note(Some(a));
        let c = ws.create_note(None);
        let lonely = ws.create_note(None);
        let mut board = Board::default();
        board
            .elements
            .push(Element::new(0.0, 0.0, 10.0, 10.0, Elem::Link { target: c }));
        let mut blk = Block::new(BlockKind::Board);
        blk.board = Some(Box::new(board));
        ws.notes.get_mut(&b).unwrap().blocks.push(blk);

        let cfg = GraphCfg::default();
        let g = build(&ws, &cfg);
        let idx = |k| g.nodes.iter().position(|n| n.key == k).unwrap();
        let has = |x, y| g.edges.contains(&(idx(x), idx(y)));
        assert!(has(NodeRef::Note(a), NodeRef::Note(b)), "jerarquía");
        assert!(
            has(NodeRef::Note(b), NodeRef::Note(c)),
            "enlace del tablero"
        );
        assert!(g.nodes.iter().any(|n| n.key == NodeRef::Note(lonely)));

        let cfg = GraphCfg {
            orphans: false,
            hierarchy: false,
            ..GraphCfg::default()
        };
        let g = build(&ws, &cfg);
        assert!(!g.nodes.iter().any(|n| n.key == NodeRef::Note(lonely)));
        assert!(!g.nodes.iter().any(|n| n.key == NodeRef::Note(a)));
        assert_eq!(g.edges.len(), g.edges.iter().collect::<HashSet<_>>().len());
        let _ = std::fs::remove_dir_all(dir);
    }
}
