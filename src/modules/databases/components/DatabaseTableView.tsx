import React, { useState } from 'react';
import { Plus, Trash2, Hash, Type, Calendar, CheckSquare, ListFilter } from 'lucide-react';
import { Database, DatabaseRow, ColumnDef, ColumnType } from '../models/Database';
import { CellEditor } from './CellEditor';

interface DatabaseTableViewProps {
  database: Database;
  rows: DatabaseRow[];
  onUpdateRow: (rowId: string, values: Record<string, unknown>) => void;
  onDeleteRow: (rowId: string) => void;
  onAddRow: () => void;
  onAddColumn: (col: ColumnDef) => void;
  onDeleteColumn: (key: string) => void;
}

export const DatabaseTableView: React.FC<DatabaseTableViewProps> = ({
  database,
  rows,
  onUpdateRow,
  onDeleteRow,
  onAddRow,
  onAddColumn,
  onDeleteColumn,
}) => {
  const [showAddCol, setShowAddCol] = useState(false);
  const [newColLabel, setNewColLabel] = useState('');
  const [newColType, setNewColType] = useState<ColumnType>('text');

  const getColumnIcon = (type: ColumnType) => {
    switch (type) {
      case 'number':
      case 'currency':
        return <Hash size={13} className="text-muted-foreground" />;
      case 'date':
      case 'datetime':
        return <Calendar size={13} className="text-muted-foreground" />;
      case 'checkbox':
        return <CheckSquare size={13} className="text-muted-foreground" />;
      case 'select':
      case 'status':
        return <ListFilter size={13} className="text-muted-foreground" />;
      default:
        return <Type size={13} className="text-muted-foreground" />;
    }
  };

  const handleCreateColumn = () => {
    if (!newColLabel.trim()) return;
    const key = newColLabel.toLowerCase().replace(/\s+/g, '_') + '_' + Date.now().toString(36).slice(-3);
    const newCol: ColumnDef = {
      key,
      label: newColLabel.trim(),
      type: newColType,
      width: 150,
      options:
        newColType === 'status'
          ? [
              { value: 'Por hacer', color: 'gray' },
              { value: 'En progreso', color: 'blue' },
              { value: 'Listo', color: 'green' },
            ]
          : newColType === 'select'
          ? [
              { value: 'Opción 1', color: 'blue' },
              { value: 'Opción 2', color: 'yellow' },
            ]
          : undefined,
    };
    onAddColumn(newCol);
    setNewColLabel('');
    setShowAddCol(false);
  };

  return (
    <div className="w-full flex flex-col overflow-hidden border border-border rounded-lg bg-card shadow-sm text-sm">
      <div className="overflow-x-auto">
        <table className="w-full border-collapse text-left text-xs">
          <thead>
            <tr className="border-b border-border bg-muted/40 divide-x divide-border">
              {database.columns.map((colDef) => (
                <th
                  key={colDef.key}
                  className="p-0 font-normal select-none"
                  style={{ minWidth: colDef.width || 140 }}
                >
                  <div className="flex items-center justify-between group/colHeader py-1.5 px-3 text-xs font-medium text-muted-foreground">
                    <div className="flex items-center gap-1.5 truncate">
                      {getColumnIcon(colDef.type)}
                      <span className="truncate">{colDef.label}</span>
                    </div>
                    {database.columns.length > 1 && (
                      <button
                        onClick={() => onDeleteColumn(colDef.key)}
                        className="opacity-0 group-hover/colHeader:opacity-100 text-muted-foreground hover:text-destructive p-0.5 rounded transition-opacity"
                        title="Eliminar columna"
                      >
                        <Trash2 size={12} />
                      </button>
                    )}
                  </div>
                </th>
              ))}

              {/* Botón añadir columna */}
              <th className="w-10 p-0 text-center">
                <div className="relative inline-block">
                  <button
                    onClick={() => setShowAddCol(true)}
                    className="p-1.5 text-muted-foreground hover:text-foreground hover:bg-accent rounded transition-colors"
                    title="Agregar columna"
                  >
                    <Plus size={14} />
                  </button>
                  {showAddCol && (
                    <div className="absolute top-8 right-0 z-30 w-64 bg-card border border-border shadow-xl rounded-lg p-3 space-y-3 text-left">
                      <div className="text-xs font-semibold text-foreground">Nueva propiedad</div>
                      <input
                        type="text"
                        placeholder="Nombre de columna..."
                        value={newColLabel}
                        onChange={(e) => setNewColLabel(e.target.value)}
                        className="w-full h-8 px-2.5 bg-muted/50 border border-border rounded text-xs outline-none focus:ring-1 focus:ring-ring text-foreground"
                        autoFocus
                        onKeyDown={(e) => e.key === 'Enter' && handleCreateColumn()}
                      />
                      <div className="space-y-1">
                        <label className="text-[10px] uppercase font-semibold text-muted-foreground">Tipo</label>
                        <select
                          value={newColType}
                          onChange={(e) => setNewColType(e.target.value as ColumnType)}
                          className="w-full h-8 px-2 bg-muted/50 border border-border rounded text-xs text-foreground outline-none cursor-pointer"
                        >
                          <option value="text">Texto</option>
                          <option value="number">Número</option>
                          <option value="select">Selección</option>
                          <option value="status">Estado</option>
                          <option value="date">Fecha</option>
                          <option value="checkbox">Casilla</option>
                        </select>
                      </div>
                      <div className="flex justify-end gap-2 pt-1">
                        <button
                          onClick={() => setShowAddCol(false)}
                          className="px-2.5 py-1 text-xs text-muted-foreground hover:bg-accent rounded"
                        >
                          Cancelar
                        </button>
                        <button
                          onClick={handleCreateColumn}
                          className="px-2.5 py-1 text-xs bg-foreground text-background font-medium rounded hover:bg-foreground/90"
                        >
                          Guardar
                        </button>
                      </div>
                    </div>
                  )}
                </div>
              </th>

              {/* Columna de acciones de fila */}
              <th className="w-10 p-0" />
            </tr>
          </thead>
          <tbody className="divide-y divide-border">
            {rows.map((row) => (
              <tr
                key={row.id}
                className="group/row hover:bg-accent/40 divide-x divide-border transition-colors h-9"
              >
                {database.columns.map((colDef) => (
                  <td key={colDef.key} className="p-0 h-9">
                    <CellEditor
                      column={colDef}
                      value={row.values[colDef.key]}
                      onChange={(newVal) => {
                        onUpdateRow(row.id, { [colDef.key]: newVal });
                      }}
                    />
                  </td>
                ))}

                <td className="w-10 p-0" />

                <td className="w-10 p-0 text-center">
                  <button
                    onClick={() => onDeleteRow(row.id)}
                    className="opacity-0 group-hover/row:opacity-100 text-muted-foreground hover:text-destructive p-1 rounded transition-opacity"
                    title="Eliminar fila"
                  >
                    <Trash2 size={13} />
                  </button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>

      {/* Botón inferior para agregar fila */}
      <button
        onClick={onAddRow}
        className="flex items-center gap-2 px-4 py-2 text-xs font-medium text-muted-foreground hover:text-foreground hover:bg-accent/50 transition-colors border-t border-border w-full text-left"
      >
        <Plus size={14} />
        <span>Nueva fila</span>
      </button>
    </div>
  );
};
