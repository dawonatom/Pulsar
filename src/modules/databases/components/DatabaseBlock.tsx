import React, { useState } from 'react';
import { createReactBlockSpec } from '@blocknote/react';
import { Database as DatabaseIcon, ExternalLink, ChevronDown } from 'lucide-react';
import { useApp } from '../../../app/AppContext';
import { DatabaseTableView } from './DatabaseTableView';
import { DatabaseBoardView } from './DatabaseBoardView';
import { DatabaseGalleryView } from './DatabaseGalleryView';
import { filterAndSortRows } from '../utils/dataUtils';

export const DatabaseBlock = createReactBlockSpec(
  {
    type: 'database',
    propSchema: {
      databaseId: {
        default: '',
      },
    },
    content: 'none',
  },
  {
    render: (props) => {
      const {
        databases,
        getDatabaseById,
        updateDatabase,
        addRow,
        updateRow,
        deleteRow,
        addColumn,
        deleteColumn,
        createDatabase,
        navigateToDatabase,
      } = useApp();

      const [selectedDbId, setSelectedDbId] = useState<string>(props.block.props.databaseId || '');
      const currentDb = selectedDbId ? getDatabaseById(selectedDbId) : null;

      const handleSelectDb = (id: string) => {
        setSelectedDbId(id);
        props.editor.updateBlock(props.block, {
          type: 'database',
          props: { databaseId: id },
        });
      };

      const handleCreateNewAndLink = () => {
        const newId = createDatabase('Base de Datos Incrustada');
        handleSelectDb(newId);
      };

      // Si aún no hay base de datos vinculada o fue eliminada
      if (!currentDb) {
        return (
          <div className="w-full my-3 p-4 border border-dashed border-border rounded-xl bg-card/60 flex flex-col items-center justify-center gap-3 text-center">
            <div className="flex items-center gap-2 text-foreground font-semibold text-sm">
              <DatabaseIcon size={18} />
              <span>Incrustar Base de Datos</span>
            </div>
            <p className="text-xs text-muted-foreground max-w-sm">
              Selecciona una base de datos existente de tu proyecto o crea una nueva para gestionarla directamente en esta nota.
            </p>

            <div className="flex flex-wrap items-center justify-center gap-2 pt-1">
              {databases.length > 0 && (
                <div className="relative">
                  <select
                    onChange={(e) => e.target.value && handleSelectDb(e.target.value)}
                    defaultValue=""
                    className="h-8 px-3 text-xs bg-muted border border-border rounded-md text-foreground outline-none cursor-pointer"
                  >
                    <option value="" disabled>
                      Seleccionar existente...
                    </option>
                    {databases.map((db) => (
                      <option key={db.id} value={db.id}>
                        {db.icon || '🗃️'} {db.name}
                      </option>
                    ))}
                  </select>
                </div>
              )}

              <button
                onClick={handleCreateNewAndLink}
                className="h-8 px-3 bg-foreground text-background text-xs font-semibold rounded-md hover:bg-foreground/90 transition-colors"
              >
                + Crear nueva
              </button>
            </div>
          </div>
        );
      }

      const activeView = currentDb.views.find((v) => v.id === currentDb.activeViewId) || currentDb.views[0];
      const processedRows = filterAndSortRows(
        currentDb.rows,
        currentDb.columns,
        activeView?.filters,
        activeView?.filterLogic,
        activeView?.sortRules
      );

      return (
        <div className="w-full my-4 border border-border rounded-xl bg-card shadow-sm p-3.5 space-y-3">
          {/* Header del bloque incrustado */}
          <div className="flex items-center justify-between pb-1 border-b border-border/70">
            <div className="flex items-center gap-2">
              <span className="text-lg">{currentDb.icon || '🗃️'}</span>
              <span className="text-xs font-bold text-foreground">{currentDb.name}</span>
              <span className="text-[10px] text-muted-foreground bg-muted px-1.5 py-0.5 rounded">
                {currentDb.rows.length} registros
              </span>
            </div>

            <div className="flex items-center gap-1.5">
              <button
                onClick={() => navigateToDatabase(currentDb.id)}
                className="text-xs text-muted-foreground hover:text-foreground hover:bg-accent p-1.5 rounded transition-colors flex items-center gap-1"
                title="Abrir como página completa"
              >
                <span className="text-[11px] font-medium hidden sm:inline">Abrir como página</span>
                <ExternalLink size={13} />
              </button>
            </div>
          </div>

          {/* Renderizado de la vista de la base de datos */}
          <div>
            {activeView?.type === 'board' ? (
              <DatabaseBoardView
                database={currentDb}
                rows={processedRows}
                groupByField={activeView.groupByField}
                onUpdateRow={(rowId, vals) => updateRow(currentDb.id, rowId, vals)}
                onDeleteRow={(rowId) => deleteRow(currentDb.id, rowId)}
                onAddRow={() => addRow(currentDb.id)}
              />
            ) : activeView?.type === 'gallery' ? (
              <DatabaseGalleryView
                database={currentDb}
                rows={processedRows}
                onUpdateRow={(rowId, vals) => updateRow(currentDb.id, rowId, vals)}
                onDeleteRow={(rowId) => deleteRow(currentDb.id, rowId)}
                onAddRow={() => addRow(currentDb.id)}
              />
            ) : (
              <DatabaseTableView
                database={currentDb}
                rows={processedRows}
                onUpdateRow={(rowId, vals) => updateRow(currentDb.id, rowId, vals)}
                onDeleteRow={(rowId) => deleteRow(currentDb.id, rowId)}
                onAddRow={() => addRow(currentDb.id)}
                onAddColumn={(col) => addColumn(currentDb.id, col)}
                onDeleteColumn={(colKey) => deleteColumn(currentDb.id, colKey)}
              />
            )}
          </div>
        </div>
      );
    },
  }
);
