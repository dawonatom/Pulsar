import { Database, DatabaseRow, ColumnDef, ViewConfig, createDatabase, createRow } from '../models/Database';
import { generateId } from '../../../shared/utils/id';

import { Note } from '../../notes/models/Note';

declare global {
  interface Window {
    pulsarStore?: {
      getAllNotes: () => Promise<Note[]>;
      saveNote: (note: Note) => Promise<boolean>;
      deleteNote: (noteId: string) => Promise<boolean>;
      getAllDatabases?: () => Promise<any[]>;
      saveDatabase?: (database: any) => Promise<boolean>;
      deleteDatabase?: (databaseId: string) => Promise<boolean>;
      saveAsset: (filename: string, mimeType: string, buffer: ArrayBuffer) => Promise<string>;
      getAssetDataUrl: (assetId: string) => Promise<string | null>;
    };
  }
}

let databasesCache: Database[] = [];

export async function loadDatabasesFromDisk(): Promise<Database[]> {
  if (typeof window !== 'undefined' && window.pulsarStore?.getAllDatabases) {
    try {
      const diskDatabases = await window.pulsarStore.getAllDatabases();
      if (diskDatabases && Array.isArray(diskDatabases) && diskDatabases.length > 0) {
        databasesCache = diskDatabases;
        return databasesCache;
      }
    } catch (e) {
      console.error('Error loading databases from disk', e);
    }
  }

  // Si no hay bases de datos en disco, creamos una de ejemplo
  if (databasesCache.length === 0) {
    const demoDb = createDemoDatabase();
    databasesCache = [demoDb];
    persistDatabase(demoDb);
  }

  return databasesCache;
}

export function getAllDatabases(): Database[] {
  return databasesCache;
}

function persistDatabase(db: Database) {
  if (typeof window !== 'undefined' && window.pulsarStore?.saveDatabase) {
    window.pulsarStore.saveDatabase(db).catch(console.error);
  }
}

function persistDeleteDatabase(id: string) {
  if (typeof window !== 'undefined' && window.pulsarStore?.deleteDatabase) {
    window.pulsarStore.deleteDatabase(id).catch(console.error);
  }
}

export function createDatabaseService(name = 'Nueva Base de Datos'): { databases: Database[]; newId: string } {
  const newDb = createDatabase(name);
  databasesCache = [...databasesCache, newDb];
  persistDatabase(newDb);
  return { databases: databasesCache, newId: newDb.id };
}

export function updateDatabase(id: string, changes: Partial<Database>): Database[] {
  let updatedDb: Database | null = null;
  databasesCache = databasesCache.map(d => {
    if (d.id === id) {
      updatedDb = { ...d, ...changes, updatedAt: Date.now() };
      return updatedDb;
    }
    return d;
  });

  if (updatedDb) persistDatabase(updatedDb);
  return databasesCache;
}

export function deleteDatabase(id: string): Database[] {
  databasesCache = databasesCache.filter(d => d.id !== id);
  persistDeleteDatabase(id);
  return databasesCache;
}

export function addRow(dbId: string): Database[] {
  const db = databasesCache.find(d => d.id === dbId);
  if (!db) return databasesCache;

  const newRow = createRow(db.columns);
  const updatedRows = [...db.rows, newRow];
  return updateDatabase(dbId, { rows: updatedRows });
}

export function updateRow(dbId: string, rowId: string, values: Record<string, unknown>): Database[] {
  const db = databasesCache.find(d => d.id === dbId);
  if (!db) return databasesCache;

  const updatedRows = db.rows.map(row => {
    if (row.id === rowId) {
      return { ...row, values: { ...row.values, ...values } };
    }
    return row;
  });

  return updateDatabase(dbId, { rows: updatedRows });
}

export function deleteRow(dbId: string, rowId: string): Database[] {
  const db = databasesCache.find(d => d.id === dbId);
  if (!db) return databasesCache;

  const updatedRows = db.rows.filter(row => row.id !== rowId);
  return updateDatabase(dbId, { rows: updatedRows });
}

export function addColumn(dbId: string, column: ColumnDef): Database[] {
  const db = databasesCache.find(d => d.id === dbId);
  if (!db) return databasesCache;

  const updatedColumns = [...db.columns, column];
  return updateDatabase(dbId, { columns: updatedColumns });
}

export function updateColumn(dbId: string, columnKey: string, changes: Partial<ColumnDef>): Database[] {
  const db = databasesCache.find(d => d.id === dbId);
  if (!db) return databasesCache;

  const updatedColumns = db.columns.map(col => {
    if (col.key === columnKey) {
      return { ...col, ...changes };
    }
    return col;
  });

  return updateDatabase(dbId, { columns: updatedColumns });
}

export function deleteColumn(dbId: string, columnKey: string): Database[] {
  const db = databasesCache.find(d => d.id === dbId);
  if (!db) return databasesCache;

  const updatedColumns = db.columns.filter(col => col.key !== columnKey);
  const updatedRows = db.rows.map(row => {
    const nextVals = { ...row.values };
    delete nextVals[columnKey];
    return { ...row, values: nextVals };
  });

  return updateDatabase(dbId, { columns: updatedColumns, rows: updatedRows });
}

export function addView(dbId: string, view: ViewConfig): Database[] {
  const db = databasesCache.find(d => d.id === dbId);
  if (!db) return databasesCache;

  const views = [...db.views, view];
  return updateDatabase(dbId, { views, activeViewId: view.id });
}

export function updateView(dbId: string, viewId: string, changes: Partial<ViewConfig>): Database[] {
  const db = databasesCache.find(d => d.id === dbId);
  if (!db) return databasesCache;

  const views = db.views.map(v => (v.id === viewId ? { ...v, ...changes } : v));
  return updateDatabase(dbId, { views });
}

export function deleteView(dbId: string, viewId: string): Database[] {
  const db = databasesCache.find(d => d.id === dbId);
  if (!db || db.views.length <= 1) return databasesCache;

  const views = db.views.filter(v => v.id !== viewId);
  const nextActive = db.activeViewId === viewId ? views[0]?.id : db.activeViewId;
  return updateDatabase(dbId, { views, activeViewId: nextActive });
}

function createDemoDatabase(): Database {
  const id = generateId();
  const tableViewId = generateId();
  const boardViewId = generateId();

  const columns: ColumnDef[] = [
    { key: 'title', label: 'Tarea', type: 'text', width: 240 },
    {
      key: 'status',
      label: 'Estado',
      type: 'status',
      width: 140,
      options: [
        { value: 'Por hacer', color: 'gray' },
        { value: 'En progreso', color: 'blue' },
        { value: 'Completado', color: 'green' }
      ]
    },
    {
      key: 'priority',
      label: 'Prioridad',
      type: 'select',
      width: 130,
      options: [
        { value: 'Baja', color: 'slate' },
        { value: 'Media', color: 'yellow' },
        { value: 'Alta', color: 'red' }
      ]
    },
    { key: 'dueDate', label: 'Fecha límite', type: 'date', width: 140 },
    { key: 'done', label: 'Listo', type: 'checkbox', width: 80 }
  ];

  const rows: DatabaseRow[] = [
    {
      id: generateId(),
      values: {
        title: 'Diseñar interfaz de tablas',
        status: 'Completado',
        priority: 'Alta',
        dueDate: '2026-09-10',
        done: true
      }
    },
    {
      id: generateId(),
      values: {
        title: 'Integrar vistas Kanban y Galería',
        status: 'En progreso',
        priority: 'Media',
        dueDate: '2026-09-12',
        done: false
      }
    },
    {
      id: generateId(),
      values: {
        title: 'Comando /database en BlockNote',
        status: 'Por hacer',
        priority: 'Alta',
        dueDate: '2026-09-15',
        done: false
      }
    }
  ];

  return {
    id,
    name: 'Tareas del Proyecto',
    icon: '📊',
    description: 'Gestión de backlog y entregables de Pulsar',
    columns,
    rows,
    views: [
      { id: tableViewId, name: 'Tabla', type: 'table' },
      { id: boardViewId, name: 'Tablero', type: 'board', groupByField: 'status' }
    ],
    activeViewId: tableViewId,
    createdAt: Date.now(),
    updatedAt: Date.now()
  };
}
