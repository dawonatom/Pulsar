import React, { useState } from 'react';
import {
  Table as TableIcon,
  Kanban,
  LayoutGrid,
  List as ListIcon,
  Plus,
  Filter,
  ArrowUpDown,
  Trash2,
  ArrowLeft,
  Settings,
} from 'lucide-react';
import { Database, ColumnDef, ViewConfig, DatabaseViewType } from '../models/Database';
import { DatabaseTableView } from '../components/DatabaseTableView';
import { DatabaseBoardView } from '../components/DatabaseBoardView';
import { DatabaseGalleryView } from '../components/DatabaseGalleryView';
import { filterAndSortRows } from '../utils/dataUtils';

interface DatabaseViewProps {
  database: Database;
  onUpdateDatabase: (id: string, changes: Partial<Database>) => void;
  onDeleteDatabase: (id: string) => void;
  onAddRow: (dbId: string) => void;
  onUpdateRow: (dbId: string, rowId: string, values: Record<string, unknown>) => void;
  onDeleteRow: (dbId: string, rowId: string) => void;
  onAddColumn: (dbId: string, col: ColumnDef) => void;
  onDeleteColumn: (dbId: string, colKey: string) => void;
  onAddView: (dbId: string, view: ViewConfig) => void;
  onUpdateView: (dbId: string, viewId: string, changes: Partial<ViewConfig>) => void;
  onDeleteView: (dbId: string, viewId: string) => void;
  onBack: () => void;
}

export const DatabaseView: React.FC<DatabaseViewProps> = ({
  database,
  onUpdateDatabase,
  onDeleteDatabase,
  onAddRow,
  onUpdateRow,
  onDeleteRow,
  onAddColumn,
  onDeleteColumn,
  onAddView,
  onUpdateView,
  onDeleteView,
  onBack,
}) => {
  const activeView =
    database.views.find((v) => v.id === database.activeViewId) || database.views[0];

  const processedRows = React.useMemo(() => {
    return filterAndSortRows(
      database.rows,
      database.columns,
      activeView?.filters,
      activeView?.filterLogic,
      activeView?.sortRules
    );
  }, [database.rows, database.columns, activeView]);

  const getViewIcon = (type: DatabaseViewType) => {
    switch (type) {
      case 'board':
        return <Kanban size={14} />;
      case 'gallery':
        return <LayoutGrid size={14} />;
      default:
        return <TableIcon size={14} />;
    }
  };

  const handleCreateView = (type: DatabaseViewType) => {
    const id = Date.now().toString(36);
    const names = {
      table: 'Tabla',
      board: 'Tablero',
      gallery: 'Galería',
      list: 'Lista',
    };
    const newView: ViewConfig = {
      id,
      name: names[type] || 'Nueva vista',
      type,
      groupByField: type === 'board' ? 'status' : undefined,
    };
    onAddView(database.id, newView);
  };

  return (
    <div className="flex-1 flex flex-col min-w-0 h-full overflow-y-auto bg-background">
      {/* Top Header */}
      <div className="sticky top-0 z-10 bg-background/80 backdrop-blur-sm border-b border-border px-8 py-3 flex items-center justify-between shrink-0">
        <div className="flex items-center gap-2">
          <button
            onClick={onBack}
            className="p-1 text-muted-foreground hover:text-foreground hover:bg-accent rounded-md transition-colors flex items-center gap-1 text-xs"
          >
            <ArrowLeft size={14} />
            <span>Bases de datos</span>
          </button>
        </div>
        <div className="flex items-center gap-2">
          <button
            onClick={() => onDeleteDatabase(database.id)}
            className="p-1.5 text-muted-foreground hover:text-destructive hover:bg-destructive/10 rounded-md transition-colors"
            title="Eliminar base de datos"
          >
            <Trash2 size={15} />
          </button>
        </div>
      </div>

      <div className="mx-auto w-full max-w-6xl px-8 py-8 space-y-6">
        {/* Title & Icon */}
        <div className="space-y-2">
          <div className="text-4xl">{database.icon || '🗃️'}</div>
          <input
            type="text"
            value={database.name}
            onChange={(e) => onUpdateDatabase(database.id, { name: e.target.value })}
            placeholder="Base de datos sin título"
            className="text-3xl font-bold bg-transparent outline-none w-full text-foreground tracking-tight"
          />
          <input
            type="text"
            value={database.description || ''}
            onChange={(e) => onUpdateDatabase(database.id, { description: e.target.value })}
            placeholder="Añadir una descripción..."
            className="text-sm text-muted-foreground bg-transparent outline-none w-full"
          />
        </div>

        {/* View Tabs & Tools */}
        <div className="flex items-center justify-between border-b border-border pb-1">
          {/* Tabs */}
          <div className="flex items-center gap-1 overflow-x-auto">
            {database.views.map((view) => {
              const isActive = view.id === activeView?.id;
              return (
                <button
                  key={view.id}
                  onClick={() => onUpdateDatabase(database.id, { activeViewId: view.id })}
                  className={`flex items-center gap-1.5 px-3 py-1.5 rounded-t-md text-xs font-medium transition-colors border-b-2 ${
                    isActive
                      ? 'border-foreground text-foreground bg-accent/40 font-semibold'
                      : 'border-transparent text-muted-foreground hover:text-foreground hover:bg-accent/20'
                  }`}
                >
                  {getViewIcon(view.type)}
                  <span>{view.name}</span>
                </button>
              );
            })}

            {/* Añadir vista */}
            <div className="relative group/addView">
              <button
                className="p-1.5 text-muted-foreground hover:text-foreground hover:bg-accent rounded transition-colors"
                title="Nueva vista"
              >
                <Plus size={14} />
              </button>
              <div className="absolute left-0 top-full hidden group-hover/addView:flex flex-col bg-card border border-border rounded-lg shadow-lg p-1 z-20 min-w-[130px]">
                <button
                  onClick={() => handleCreateView('table')}
                  className="flex items-center gap-2 px-2.5 py-1.5 text-xs text-foreground hover:bg-accent rounded text-left"
                >
                  <TableIcon size={13} />
                  <span>Tabla</span>
                </button>
                <button
                  onClick={() => handleCreateView('board')}
                  className="flex items-center gap-2 px-2.5 py-1.5 text-xs text-foreground hover:bg-accent rounded text-left"
                >
                  <Kanban size={13} />
                  <span>Tablero</span>
                </button>
                <button
                  onClick={() => handleCreateView('gallery')}
                  className="flex items-center gap-2 px-2.5 py-1.5 text-xs text-foreground hover:bg-accent rounded text-left"
                >
                  <LayoutGrid size={13} />
                  <span>Galería</span>
                </button>
              </div>
            </div>
          </div>

          {/* Tools */}
          <div className="flex items-center gap-2">
            <button
              onClick={() => onAddRow(database.id)}
              className="h-7 px-2.5 bg-foreground text-background text-xs font-medium rounded-md hover:bg-foreground/90 transition-colors flex items-center gap-1 shadow-sm"
            >
              <Plus size={13} />
              <span>Nuevo</span>
            </button>
          </div>
        </div>

        {/* View Component */}
        <div className="pt-2">
          {activeView?.type === 'board' ? (
            <DatabaseBoardView
              database={database}
              rows={processedRows}
              groupByField={activeView.groupByField}
              onUpdateRow={(rowId, vals) => onUpdateRow(database.id, rowId, vals)}
              onDeleteRow={(rowId) => onDeleteRow(database.id, rowId)}
              onAddRow={() => onAddRow(database.id)}
            />
          ) : activeView?.type === 'gallery' ? (
            <DatabaseGalleryView
              database={database}
              rows={processedRows}
              onUpdateRow={(rowId, vals) => onUpdateRow(database.id, rowId, vals)}
              onDeleteRow={(rowId) => onDeleteRow(database.id, rowId)}
              onAddRow={() => onAddRow(database.id)}
            />
          ) : (
            <DatabaseTableView
              database={database}
              rows={processedRows}
              onUpdateRow={(rowId, vals) => onUpdateRow(database.id, rowId, vals)}
              onDeleteRow={(rowId) => onDeleteRow(database.id, rowId)}
              onAddRow={() => onAddRow(database.id)}
              onAddColumn={(col) => onAddColumn(database.id, col)}
              onDeleteColumn={(colKey) => onDeleteColumn(database.id, colKey)}
            />
          )}
        </div>
      </div>
    </div>
  );
};
