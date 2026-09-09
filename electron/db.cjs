const Database = require('better-sqlite3');
const fs = require('fs');
const path = require('path');
const crypto = require('crypto');

let db = null;

function init(dbPath) {
  const dir = path.dirname(dbPath);
  if (!fs.existsSync(dir)) {
    fs.mkdirSync(dir, { recursive: true });
  }

  db = new Database(dbPath);
  db.pragma('journal_mode = WAL');
  db.pragma('foreign_keys = ON');

  // Schema creation
  db.exec(`
    CREATE TABLE IF NOT EXISTS pages (
      id TEXT PRIMARY KEY,
      parent_id TEXT,
      title TEXT DEFAULT '',
      icon TEXT,
      sort_order INTEGER DEFAULT 0,
      created_at INTEGER NOT NULL,
      updated_at INTEGER NOT NULL
    );

    CREATE TABLE IF NOT EXISTS blocks (
      id TEXT PRIMARY KEY,
      page_id TEXT NOT NULL REFERENCES pages(id) ON DELETE CASCADE,
      type TEXT NOT NULL,
      value TEXT,
      position INTEGER DEFAULT 0,
      meta TEXT,
      created_at INTEGER NOT NULL,
      updated_at INTEGER NOT NULL
    );

    CREATE TABLE IF NOT EXISTS page_meta (
      page_id TEXT PRIMARY KEY REFERENCES pages(id) ON DELETE CASCADE,
      banner TEXT,
      banner_position INTEGER DEFAULT 50
    );

    CREATE TABLE IF NOT EXISTS assets (
      id TEXT PRIMARY KEY,
      page_id TEXT REFERENCES pages(id) ON DELETE SET NULL,
      filename TEXT NOT NULL,
      mime_type TEXT NOT NULL,
      size_bytes INTEGER NOT NULL,
      data BLOB NOT NULL,
      created_at INTEGER NOT NULL
    );
  `);
}

function getWorkspace() {
  if (!db) return null;
  
  const pagesRows = db.prepare(`
    SELECT p.*, pm.banner, pm.banner_position 
    FROM pages p 
    LEFT JOIN page_meta pm ON p.id = pm.page_id 
    ORDER BY p.sort_order ASC, p.created_at ASC
  `).all();

  if (!pagesRows || pagesRows.length === 0) {
    return null;
  }

  const allBlocks = db.prepare(`
    SELECT * FROM blocks ORDER BY position ASC, created_at ASC
  `).all();

  const blocksByPage = {};
  for (const b of allBlocks) {
    if (!blocksByPage[b.page_id]) blocksByPage[b.page_id] = [];
    let parsedMeta = null;
    if (b.meta) {
      try { parsedMeta = JSON.parse(b.meta); } catch (e) {}
    }
    const blockObj = {
      id: b.id,
      type: b.type,
      value: b.value || '',
      ...(parsedMeta || {})
    };
    blocksByPage[b.page_id].push(blockObj);
  }

  const pageMap = {};
  for (const p of pagesRows) {
    pageMap[p.id] = {
      id: p.id,
      title: p.title || '',
      icon: p.icon || '📄',
      banner: p.banner || null,
      bannerPosition: p.banner_position !== null ? p.banner_position : 50,
      content: blocksByPage[p.id] || [{ id: 'b_' + Math.random().toString(36).substring(2, 9), type: 'text', value: '' }],
      children: [],
      parentId: p.parent_id || null
    };
  }

  const tree = [];
  for (const p of pagesRows) {
    if (p.parent_id && pageMap[p.parent_id]) {
      pageMap[p.parent_id].children.push(pageMap[p.id]);
    } else {
      tree.push(pageMap[p.id]);
    }
  }

  return tree;
}

function saveWorkspace(pagesTree) {
  if (!db || !Array.isArray(pagesTree)) return;

  const now = Date.now();

  const insertPageStmt = db.prepare(`
    INSERT INTO pages (id, parent_id, title, icon, sort_order, created_at, updated_at)
    VALUES (?, ?, ?, ?, ?, ?, ?)
    ON CONFLICT(id) DO UPDATE SET
      parent_id = excluded.parent_id,
      title = excluded.title,
      icon = excluded.icon,
      sort_order = excluded.sort_order,
      updated_at = excluded.updated_at
  `);

  const insertMetaStmt = db.prepare(`
    INSERT INTO page_meta (page_id, banner, banner_position)
    VALUES (?, ?, ?)
    ON CONFLICT(page_id) DO UPDATE SET
      banner = excluded.banner,
      banner_position = excluded.banner_position
  `);

  const deleteBlocksForPage = db.prepare(`DELETE FROM blocks WHERE page_id = ?`);
  const insertBlockStmt = db.prepare(`
    INSERT INTO blocks (id, page_id, type, value, position, meta, created_at, updated_at)
    VALUES (?, ?, ?, ?, ?, ?, ?, ?)
  `);

  const processNode = (nodes, parentId = null) => {
    nodes.forEach((node, index) => {
      insertPageStmt.run(node.id, parentId, node.title || '', node.icon || '📄', index, now, now);
      insertMetaStmt.run(node.id, node.banner || null, node.bannerPosition !== undefined ? node.bannerPosition : 50);

      deleteBlocksForPage.run(node.id);
      if (node.content && Array.isArray(node.content)) {
        node.content.forEach((block, bIdx) => {
          const { id, type, value, ...restMeta } = block;
          const metaStr = Object.keys(restMeta).length > 0 ? JSON.stringify(restMeta) : null;
          insertBlockStmt.run(
            id || ('b_' + Math.random().toString(36).substring(2, 9)),
            node.id,
            type || 'text',
            value || '',
            bIdx,
            metaStr,
            now,
            now
          );
        });
      }

      if (node.children && Array.isArray(node.children)) {
        processNode(node.children, node.id);
      }
    });
  };

  const transaction = db.transaction((tree) => {
    // Delete pages no longer present in tree
    const allTreeIds = new Set();
    const collectIds = (list) => {
      for (const n of list) {
        allTreeIds.add(n.id);
        if (n.children) collectIds(n.children);
      }
    };
    collectIds(tree);

    const existingPages = db.prepare(`SELECT id FROM pages`).all();
    for (const ep of existingPages) {
      if (!allTreeIds.has(ep.id)) {
        db.prepare(`DELETE FROM pages WHERE id = ?`).run(ep.id);
      }
    }

    processNode(tree);
  });

  transaction(pagesTree);
}

function deletePage(pageId) {
  if (!db) return;
  db.prepare(`DELETE FROM pages WHERE id = ?`).run(pageId);
}

function saveAsset(pageId, filename, mimeType, buffer) {
  if (!db) return null;

  const hash = crypto.createHash('sha1').update(buffer).digest('hex');
  const now = Date.now();

  db.prepare(`
    INSERT INTO assets (id, page_id, filename, mime_type, size_bytes, data, created_at)
    VALUES (?, ?, ?, ?, ?, ?, ?)
    ON CONFLICT(id) DO UPDATE SET page_id = excluded.page_id
  `).run(hash, pageId || null, filename, mimeType, buffer.length, buffer, now);

  return hash;
}

function getAssetDataUrl(assetId) {
  if (!db) return null;
  const row = db.prepare(`SELECT mime_type, data FROM assets WHERE id = ?`).get(assetId);
  if (!row) return null;
  const base64 = row.data.toString('base64');
  return `data:${row.mime_type};base64,${base64}`;
}

module.exports = {
  init,
  getWorkspace,
  saveWorkspace,
  deletePage,
  saveAsset,
  getAssetDataUrl
};
