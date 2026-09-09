import React from 'react';
import { Plus, Trash2, LayoutGrid } from 'lucide-react';
import { Database, DatabaseRow, STATUS_COLORS } from '../models/Database';

interface DatabaseGalleryViewProps {
  database: Database;
  rows: DatabaseRow[];
  onUpdateRow: (rowId: string, values: Record<string, unknown>) => void;
  onDeleteRow: (rowId: string) => void;
  onAddRow: () => void;
}

export const DatabaseGalleryView: React.FC<DatabaseGalleryViewProps> = ({
  database,
  rows,
  onDeleteRow,
  onAddRow,
}) => {
  const titleColumn = database.columns.find(c => c.type === 'text') || database.columns[0];

  return (
    <div className="w-full space-y-4">
      <div className="grid grid-cols-1 sm:grid-cols-2 md:grid-cols-3 lg:grid-cols-4 gap-4">
        {rows.map(row => (
          <div
            key={row.id}
            className="group/card bg-card border border-border rounded-xl p-4 shadow-sm hover:shadow-md transition-all flex flex-col justify-between min-h-[140px] relative"
          >
            <div>
              <div className="flex items-start justify-between gap-2 mb-2">
                <span className="text-sm font-semibold text-foreground line-clamp-2">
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

              {/* Campos en preview */}
              <div className="space-y-1.5 pt-1">
                {database.columns
                  .filter(c => c.key !== titleColumn.key && row.values[c.key] !== undefined && row.values[c.key] !== null && row.values[c.key] !== '')
                  .slice(0, 4)
                  .map(c => {
                    const val = row.values[c.key];
                    const opt = c.options?.find(o => o.value === val);
                    const colorStyle = opt ? STATUS_COLORS[opt.color] : null;

                    return (
                      <div key={c.key} className="flex items-center justify-between text-xs">
                        <span className="text-muted-foreground">{c.label}</span>
                        {colorStyle ? (
                          <span className={`px-1.5 py-0.5 rounded text-[10px] font-semibold ${colorStyle.bg} ${colorStyle.text}`}>
                            {String(val)}
                          </span>
                        ) : (
                          <span className="text-foreground font-medium truncate max-w-[120px]">
                            {typeof val === 'boolean' ? (val ? 'Sí' : 'No') : String(val)}
                          </span>
                        )}
                      </div>
                    );
                  })}
              </div>
            </div>
          </div>
        ))}

        {/* Botón tarjeta para nueva fila */}
        <button
          onClick={onAddRow}
          className="border-2 border-dashed border-border rounded-xl p-6 flex flex-col items-center justify-center gap-2 text-muted-foreground hover:text-foreground hover:border-foreground/50 transition-colors min-h-[140px]"
        >
          <Plus size={20} />
          <span className="text-xs font-medium">Nueva tarjeta</span>
        </button>
      </div>
    </div>
  );
};
