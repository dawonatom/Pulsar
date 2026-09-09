import React from 'react';
import { Plus, Trash2 } from 'lucide-react';
import { Database, DatabaseRow, ColumnDef, STATUS_COLORS } from '../models/Database';

interface DatabaseBoardViewProps {
  database: Database;
  rows: DatabaseRow[];
  groupByField?: string;
  onUpdateRow: (rowId: string, values: Record<string, unknown>) => void;
  onDeleteRow: (rowId: string) => void;
  onAddRow: () => void;
}

export const DatabaseBoardView: React.FC<DatabaseBoardViewProps> = ({
  database,
  rows,
  groupByField,
  onUpdateRow,
  onDeleteRow,
  onAddRow,
}) => {
  // Detectar columna para agrupar (por defecto status o select)
  const groupColumn = database.columns.find(
    c => c.key === groupByField || c.type === 'status' || c.type === 'select'
  ) || database.columns[0];

  const titleColumn = database.columns.find(c => c.type === 'text') || database.columns[0];

  // Agrupaciones
  const columnsGroups = React.useMemo(() => {
    if (groupColumn?.options && groupColumn.options.length > 0) {
      return groupColumn.options.map(opt => ({
        key: opt.value,
        label: opt.value,
        color: opt.color,
        rows: rows.filter(r => String(r.values[groupColumn.key] || '') === opt.value),
      }));
    }

    // Si no tiene opciones definidas
    const values = Array.from(new Set(rows.map(r => String(r.values[groupColumn.key] || 'Sin valor'))));
    return values.map(val => ({
      key: val,
      label: val,
      color: 'slate' as const,
      rows: rows.filter(r => String(r.values[groupColumn.key] || 'Sin valor') === val),
    }));
  }, [rows, groupColumn]);

  return (
    <div className="w-full flex gap-4 overflow-x-auto pb-4 pt-1">
      {columnsGroups.map(group => {
        const colorStyle = STATUS_COLORS[group.color] || STATUS_COLORS.slate;
        return (
          <div
            key={group.key}
            className="flex-1 min-w-[260px] max-w-[320px] bg-muted/30 border border-border/70 rounded-xl p-3 flex flex-col gap-3"
          >
            {/* Header de columna */}
            <div className="flex items-center justify-between px-1">
              <div className="flex items-center gap-2">
                <span className={`px-2 py-0.5 rounded-full text-xs font-semibold ${colorStyle.bg} ${colorStyle.text}`}>
                  {group.label}
                </span>
                <span className="text-xs text-muted-foreground font-mono">{group.rows.length}</span>
              </div>
              <button
                onClick={onAddRow}
                className="p-1 hover:bg-accent rounded text-muted-foreground hover:text-foreground transition-colors"
                title="Nueva fila"
              >
                <Plus size={14} />
              </button>
            </div>

            {/* Tarjetas */}
            <div className="flex flex-col gap-2.5 flex-1 overflow-y-auto">
              {group.rows.map(row => (
                <div
                  key={row.id}
                  className="bg-card border border-border p-3.5 rounded-lg shadow-sm hover:shadow transition-shadow group/card relative flex flex-col gap-2"
                >
                  <div className="flex items-start justify-between gap-2">
                    <span className="text-xs font-semibold text-foreground leading-snug">
                      {String(row.values[titleColumn.key] || 'Sin título')}
                    </span>
                    <button
                      onClick={() => onDeleteRow(row.id)}
                      className="opacity-0 group-hover/card:opacity-100 text-muted-foreground hover:text-destructive p-1 rounded transition-opacity"
                      title="Eliminar tarjeta"
                    >
                      <Trash2 size={12} />
                    </button>
                  </div>

                  {/* Propiedades secundarias */}
                  <div className="flex flex-wrap gap-1.5 pt-1">
                    {database.columns
                      .filter(c => c.key !== titleColumn.key && c.key !== groupColumn.key && row.values[c.key] !== undefined && row.values[c.key] !== null && row.values[c.key] !== '')
                      .slice(0, 3)
                      .map(c => (
                        <span key={c.key} className="text-[10px] bg-muted px-1.5 py-0.5 rounded text-muted-foreground font-medium">
                          {c.label}: {String(row.values[c.key])}
                        </span>
                      ))}
                  </div>
                </div>
              ))}
            </div>
          </div>
        );
      })}
    </div>
  );
};
