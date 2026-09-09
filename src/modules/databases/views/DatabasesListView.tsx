import React, { useState } from 'react';
import { Database as DatabaseIcon, Plus, Trash2, ArrowUpRight, Calendar, Layers } from 'lucide-react';
import { Database } from '../models/Database';

interface DatabasesListViewProps {
  databases: Database[];
  onSelectDatabase: (id: string) => void;
  onCreateDatabase: (name?: string) => void;
  onDeleteDatabase: (id: string) => void;
}

export const DatabasesListView: React.FC<DatabasesListViewProps> = ({
  databases,
  onSelectDatabase,
  onCreateDatabase,
  onDeleteDatabase,
}) => {
  const [newDbName, setNewDbName] = useState('');
  const [isCreating, setIsCreating] = useState(false);

  const handleCreate = () => {
    if (!newDbName.trim()) {
      onCreateDatabase('Nueva Base de Datos');
    } else {
      onCreateDatabase(newDbName.trim());
    }
    setNewDbName('');
    setIsCreating(false);
  };

  return (
    <div className="flex-1 overflow-y-auto p-8 bg-background">
      <div className="max-w-5xl mx-auto space-y-8">
        {/* Header */}
        <div className="flex items-end justify-between">
          <div>
            <h1 className="text-3xl font-semibold tracking-tight text-foreground flex items-center gap-3">
              <DatabaseIcon size={28} className="text-foreground" />
              <span>Bases de Datos</span>
            </h1>
            <p className="text-muted-foreground mt-1 text-sm">
              Gestiona todas tus colecciones, tablas y modelos estructurados del proyecto.
            </p>
          </div>
          <button
            onClick={() => setIsCreating(true)}
            className="h-9 px-4 bg-foreground text-background font-medium text-sm rounded-md hover:bg-foreground/90 active:scale-[0.98] transition-all flex items-center gap-2 shadow-sm"
          >
            <Plus size={16} />
            <span>Nueva Base de Datos</span>
          </button>
        </div>

        {/* Modal/Input de creación rápida */}
        {isCreating && (
          <div className="bg-card border border-border p-4 rounded-xl shadow-sm flex items-center gap-3">
            <input
              type="text"
              placeholder="Nombre de la base de datos..."
              value={newDbName}
              onChange={(e) => setNewDbName(e.target.value)}
              onKeyDown={(e) => e.key === 'Enter' && handleCreate()}
              autoFocus
              className="flex-1 h-9 px-3 bg-muted/40 border border-border rounded-md text-sm outline-none focus:ring-1 focus:ring-ring text-foreground"
            />
            <button
              onClick={handleCreate}
              className="h-9 px-4 bg-foreground text-background text-xs font-semibold rounded-md hover:bg-foreground/90 transition-colors"
            >
              Crear
            </button>
            <button
              onClick={() => setIsCreating(false)}
              className="h-9 px-3 text-xs text-muted-foreground hover:bg-accent rounded-md transition-colors"
            >
              Cancelar
            </button>
          </div>
        )}

        {/* Grid de Bases de datos */}
        <div className="grid grid-cols-1 sm:grid-cols-2 md:grid-cols-3 gap-4">
          {databases.map((db) => (
            <div
              key={db.id}
              onClick={() => onSelectDatabase(db.id)}
              className="group bg-card border border-border rounded-xl p-5 shadow-sm hover:shadow-md transition-all cursor-pointer flex flex-col justify-between h-44 relative"
            >
              <div>
                <div className="flex items-start justify-between">
                  <span className="text-3xl mb-3 block">{db.icon || '🗃️'}</span>
                  <button
                    onClick={(e) => {
                      e.stopPropagation();
                      onDeleteDatabase(db.id);
                    }}
                    className="opacity-0 group-hover:opacity-100 text-muted-foreground hover:text-destructive p-1 rounded transition-opacity"
                    title="Eliminar"
                  >
                    <Trash2 size={15} />
                  </button>
                </div>
                <h3 className="font-semibold text-foreground text-base tracking-tight group-hover:text-primary transition-colors line-clamp-1">
                  {db.name}
                </h3>
                <p className="text-xs text-muted-foreground mt-1 line-clamp-2">
                  {db.description || 'Sin descripción'}
                </p>
              </div>

              <div className="flex items-center justify-between text-xs text-muted-foreground border-t border-border/60 pt-3">
                <div className="flex items-center gap-1.5">
                  <Layers size={13} />
                  <span>{db.rows.length} registros</span>
                </div>
                <ArrowUpRight size={14} className="opacity-0 group-hover:opacity-100 transition-opacity" />
              </div>
            </div>
          ))}

          {databases.length === 0 && !isCreating && (
            <div className="col-span-full py-16 text-center text-muted-foreground border border-dashed border-border rounded-xl">
              <DatabaseIcon size={36} className="mx-auto mb-3 opacity-30" />
              <div className="font-medium text-foreground">No tienes bases de datos creadas</div>
              <p className="text-xs mt-1 text-muted-foreground">Crea tu primera base de datos para organizar registros y tareas.</p>
              <button
                onClick={() => setIsCreating(true)}
                className="mt-4 h-8 px-4 bg-foreground text-background text-xs font-semibold rounded-md hover:bg-foreground/90 transition-all inline-flex items-center gap-1.5"
              >
                <Plus size={14} /> Crear Base de Datos
              </button>
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
