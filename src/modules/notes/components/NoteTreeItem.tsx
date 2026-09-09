import React, { useState, useRef } from 'react';
import { Note } from '../models/Note';
import { ChevronRight, Plus, MoreHorizontal, Trash2, Star, StarOff, FileText } from 'lucide-react';

interface NoteTreeItemProps {
  note: Note;
  depth: number;
  children: Note[];
  isActive: boolean;
  onSelect: (id: string) => void;
  onCreate: (parentId: string) => void;
  onDelete: (id: string) => void;
  onToggleExpand: (id: string) => void;
  onToggleFavorite: (id: string) => void;
  renderChildren: (parentId: string, depth: number) => React.ReactNode;
}

export const NoteTreeItem: React.FC<NoteTreeItemProps> = ({
  note,
  depth,
  children,
  isActive,
  onSelect,
  onCreate,
  onDelete,
  onToggleExpand,
  onToggleFavorite,
  renderChildren,
}) => {
  const [showMenu, setShowMenu] = useState(false);
  const menuRef = useRef<HTMLDivElement>(null);
  const hasChildren = children.length > 0;

  const indentStyle = { paddingLeft: `${8 + depth * 16}px` };

  return (
    <div>
      <div
        className={`group/item flex items-center gap-1 pr-1 py-0.5 rounded-md cursor-pointer transition-colors select-none ${
          isActive ? 'bg-accent text-foreground' : 'text-muted-foreground hover:bg-accent/50 hover:text-foreground'
        }`}
        style={indentStyle}
        onClick={() => onSelect(note.id)}
      >
        {/* Expand/collapse chevron */}
        <button
          className={`w-4 h-4 flex items-center justify-center rounded hover:bg-muted transition-colors shrink-0 ${
            !hasChildren ? 'opacity-0 pointer-events-none' : ''
          }`}
          onClick={e => { e.stopPropagation(); onToggleExpand(note.id); }}
        >
          <ChevronRight
            size={12}
            className={`transition-transform duration-150 ${note.isExpanded ? 'rotate-90' : ''}`}
          />
        </button>

        {/* Icon */}
        <span className="text-sm leading-none shrink-0">{note.icon}</span>

        {/* Title */}
        <span className="flex-1 text-xs font-medium truncate">{note.title || 'Sin título'}</span>

        {/* Action buttons — visible on hover */}
        <div className="hidden group-hover/item:flex items-center gap-0.5 shrink-0">
          <button
            className="w-5 h-5 flex items-center justify-center rounded hover:bg-muted transition-colors text-muted-foreground hover:text-foreground"
            onClick={e => { e.stopPropagation(); onCreate(note.id); }}
            title="Nueva sub-página"
          >
            <Plus size={11} />
          </button>
          <div className="relative">
            <button
              className="w-5 h-5 flex items-center justify-center rounded hover:bg-muted transition-colors text-muted-foreground hover:text-foreground"
              onClick={e => { e.stopPropagation(); setShowMenu(v => !v); }}
              title="Más opciones"
            >
              <MoreHorizontal size={11} />
            </button>
            {showMenu && (
              <div
                ref={menuRef}
                className="absolute right-0 top-full mt-1 w-44 bg-card border border-border rounded-lg shadow-xl z-50 py-1 overflow-hidden"
                onMouseLeave={() => setShowMenu(false)}
              >
                <button
                  className="w-full flex items-center gap-2 px-3 py-2 text-xs text-muted-foreground hover:bg-accent hover:text-foreground transition-colors"
                  onClick={e => { e.stopPropagation(); onCreate(note.id); setShowMenu(false); }}
                >
                  <Plus size={13} /> Nueva sub-página
                </button>
                <button
                  className="w-full flex items-center gap-2 px-3 py-2 text-xs text-muted-foreground hover:bg-accent hover:text-foreground transition-colors"
                  onClick={e => { e.stopPropagation(); onToggleFavorite(note.id); setShowMenu(false); }}
                >
                  {note.isFavorite ? <StarOff size={13} /> : <Star size={13} />}
                  {note.isFavorite ? 'Quitar de favoritos' : 'Agregar a favoritos'}
                </button>
                <div className="h-px bg-border mx-2 my-1" />
                <button
                  className="w-full flex items-center gap-2 px-3 py-2 text-xs text-destructive hover:bg-destructive/10 transition-colors"
                  onClick={e => {
                    e.stopPropagation();
                    setShowMenu(false);
                    onDelete(note.id);
                  }}
                >
                  <Trash2 size={13} /> Eliminar
                </button>
              </div>
            )}
          </div>
        </div>
      </div>

      {/* Children (recursive) */}
      {note.isExpanded && hasChildren && (
        <div>
          {renderChildren(note.id, depth + 1)}
        </div>
      )}
    </div>
  );
};
