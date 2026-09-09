// ============================================================
// Database.ts — Tipos del módulo de Databases de Pulsar
// Adaptados de obsidian-note-database (MIT License)
// Fuente original: https://github.com/pangy9/obsidian-note-database
// ============================================================

// --- Tipos de celda -----------------------------------------------------------

export type ColumnType =
  | "text"
  | "number"
  | "date"
  | "datetime"
  | "currency"
  | "select"
  | "multi-select"
  | "status"
  | "checkbox";

export type StatusColor =
  | "gray" | "brown" | "orange" | "yellow" | "green"
  | "blue" | "purple" | "pink" | "red" | "slate"
  | "cyan" | "teal" | "lime" | "indigo" | "violet" | "rose";

export interface StatusOptionDef {
  value: string;
  color: StatusColor;
}

// --- Definición de columnas ---------------------------------------------------

export interface ColumnDef {
  key: string;
  label: string;
  type: ColumnType;
  width?: number;
  /** Opciones para columnas tipo select / multi-select / status */
  options?: StatusOptionDef[];
  dateFormat?: string;
  wrap?: boolean;
  hidden?: boolean;
}

// --- Filas (registros) --------------------------------------------------------

/** Un registro es un mapa de claves de columna a valores */
export type RowValues = Record<string, unknown>;

export interface DatabaseRow {
  /** ID único del registro */
  id: string;
  values: RowValues;
  /** Rank para orden manual (base62 string) */
  rank?: string;
}

// --- Reglas de filtrado -------------------------------------------------------

export type FilterOperator =
  | "eq" | "neq" | "contains"
  | "gt" | "lt" | "gte" | "lte"
  | "empty" | "notempty";

export interface FilterRule {
  field: string;
  op: FilterOperator;
  value?: string;
}

// --- Reglas de ordenamiento --------------------------------------------------

export interface SortRule {
  field: string;
  direction: "asc" | "desc";
}

// --- Tipos de vista -----------------------------------------------------------

export type DatabaseViewType = "table" | "board" | "gallery" | "list";

// --- Configuración de una vista -----------------------------------------------

export interface ViewConfig {
  id: string;
  name: string;
  type: DatabaseViewType;
  /** Columnas visibles (en orden). Si está vacío, se muestran todas. */
  visibleColumns?: string[];
  hiddenColumns?: string[];
  columnOrder?: string[];
  columnWidths?: Record<string, number>;
  filters?: FilterRule[];
  filterLogic?: "and" | "or";
  sortRules?: SortRule[];
  groupByField?: string;
}

// --- Base de datos completa ---------------------------------------------------

export interface Database {
  id: string;
  name: string;
  icon?: string;
  description?: string;
  /** Definiciones de columnas */
  columns: ColumnDef[];
  /** Filas de datos */
  rows: DatabaseRow[];
  /** Vistas guardadas */
  views: ViewConfig[];
  /** ID de la vista activa */
  activeViewId?: string;
  createdAt: number;
  updatedAt: number;
}

// --- Helpers ------------------------------------------------------------------

/** Genera un ID único para entidades de la base de datos */
export function generateId(): string {
  return `${Date.now().toString(36)}_${Math.random().toString(36).slice(2, 9)}`;
}

/** Crea una base de datos vacía con valores por defecto */
export function createDatabase(name: string): Database {
  const tableViewId = generateId();
  return {
    id: generateId(),
    name,
    icon: "🗃️",
    columns: [
      { key: "name", label: "Nombre", type: "text", width: 200 },
    ],
    rows: [],
    views: [
      {
        id: tableViewId,
        name: "Vista de tabla",
        type: "table",
        filterLogic: "and",
      }
    ],
    activeViewId: tableViewId,
    createdAt: Date.now(),
    updatedAt: Date.now(),
  };
}

/** Crea una fila vacía */
export function createRow(columns: ColumnDef[]): DatabaseRow {
  const values: RowValues = {};
  for (const col of columns) {
    if (col.type === "checkbox") values[col.key] = false;
    else if (col.type === "number" || col.type === "currency") values[col.key] = null;
    else values[col.key] = "";
  }
  return { id: generateId(), values };
}

/** Devuelve el color de fondo CSS para un color de status */
export const STATUS_COLORS: Record<StatusColor, { bg: string; text: string }> = {
  gray:   { bg: "bg-gray-100 dark:bg-gray-800",     text: "text-gray-600 dark:text-gray-300" },
  brown:  { bg: "bg-amber-100 dark:bg-amber-900",   text: "text-amber-800 dark:text-amber-200" },
  orange: { bg: "bg-orange-100 dark:bg-orange-900", text: "text-orange-700 dark:text-orange-200" },
  yellow: { bg: "bg-yellow-100 dark:bg-yellow-900", text: "text-yellow-700 dark:text-yellow-200" },
  green:  { bg: "bg-green-100 dark:bg-green-900",   text: "text-green-700 dark:text-green-200" },
  blue:   { bg: "bg-blue-100 dark:bg-blue-900",     text: "text-blue-700 dark:text-blue-200" },
  purple: { bg: "bg-purple-100 dark:bg-purple-900", text: "text-purple-700 dark:text-purple-200" },
  pink:   { bg: "bg-pink-100 dark:bg-pink-900",     text: "text-pink-700 dark:text-pink-200" },
  red:    { bg: "bg-red-100 dark:bg-red-900",       text: "text-red-700 dark:text-red-200" },
  slate:  { bg: "bg-slate-100 dark:bg-slate-800",   text: "text-slate-600 dark:text-slate-300" },
  cyan:   { bg: "bg-cyan-100 dark:bg-cyan-900",     text: "text-cyan-700 dark:text-cyan-200" },
  teal:   { bg: "bg-teal-100 dark:bg-teal-900",     text: "text-teal-700 dark:text-teal-200" },
  lime:   { bg: "bg-lime-100 dark:bg-lime-900",     text: "text-lime-700 dark:text-lime-200" },
  indigo: { bg: "bg-indigo-100 dark:bg-indigo-900", text: "text-indigo-700 dark:text-indigo-200" },
  violet: { bg: "bg-violet-100 dark:bg-violet-900", text: "text-violet-700 dark:text-violet-200" },
  rose:   { bg: "bg-rose-100 dark:bg-rose-900",     text: "text-rose-700 dark:text-rose-200" },
};
