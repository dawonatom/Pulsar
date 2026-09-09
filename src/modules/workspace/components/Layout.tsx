import React, { useState } from 'react';
import {
  Search, Bell, User, LayoutGrid, Database, List, LayoutTemplate,
  Settings, Plus, ChevronDown, Command, Star, FileText, ChevronRight
} from 'lucide-react';
import { Note } from '../../notes/models/Note';
import { NoteTreeItem } from '../../notes/components/NoteTreeItem';
import { Database as DatabaseModel } from '../../databases/models/Database';

// ── Header ───────────────────────────────────────────────────────────────────

interface HeaderProps {
  searchQuery: string;
  onSearchChange: (q: string) => void;
}

export const Header: React.FC<HeaderProps> = ({ searchQuery, onSearchChange }) => (
  <header className="h-14 border-b border-border bg-background flex items-center justify-between px-6 shrink-0">
    <div className="flex items-center gap-4 flex-1">
      <div className="relative max-w-md w-full">
        <Search size={14} className="absolute left-3 top-1/2 -translate-y-1/2 text-muted-foreground" />
        <input
          type="text"
          value={searchQuery}
          onChange={e => onSearchChange(e.target.value)}
          placeholder="Buscar páginas..."
          className="w-full h-8 pl-9 pr-16 bg-muted/50 border border-border/50 rounded-md text-sm outline-none focus:border-border focus:ring-2 focus:ring-ring focus:ring-offset-1 focus:ring-offset-background transition-all text-foreground placeholder:text-muted-foreground"
        />
        <div className="absolute right-2 top-1/2 -translate-y-1/2 flex items-center gap-1">
          <kbd className="hidden sm:inline-flex items-center justify-center h-5 px-1.5 rounded bg-muted border border-border text-[10px] font-mono text-muted-foreground">⌘</kbd>
          <kbd className="hidden sm:inline-flex items-center justify-center h-5 px-1.5 rounded bg-muted border border-border text-[10px] font-mono text-muted-foreground">K</kbd>
        </div>
      </div>
    </div>
    <div className="flex items-center gap-3">
      <button className="text-muted-foreground hover:text-foreground transition-colors relative">
        <Bell size={18} />
        <span className="absolute top-0 right-0 w-2 h-2 bg-foreground rounded-full ring-2 ring-background" />
      </button>
      <div className="w-px h-4 bg-border mx-1" />
      <button className="w-7 h-7 rounded-full bg-accent border border-border flex items-center justify-center hover:ring-2 ring-ring ring-offset-1 ring-offset-background transition-all">
        <User size={14} className="text-foreground" />
      </button>
    </div>
  </header>
);

// ── Sidebar ───────────────────────────────────────────────────────────────────

type ActiveView = 'dashboard' | 'note' | 'databases' | 'database' | string;

interface SidebarProps {
  notes: Note[];
  databases?: DatabaseModel[];
  activeView: ActiveView;
  activeNoteId: string | null;
  activeDatabaseId?: string | null;
  onNavigate: (view: 'dashboard' | 'databases') => void;
  onSelectNote: (id: string) => void;
  onSelectDatabase?: (id: string) => void;
  onCreateNote: (parentId: string | null) => void;
  onDeleteNote: (id: string) => void;
  onToggleExpand: (id: string) => void;
  onToggleFavorite: (id: string) => void;
}

export const Sidebar: React.FC<SidebarProps> = ({
  notes,
  databases = [],
  activeView,
  activeNoteId,
  activeDatabaseId,
  onNavigate,
  onSelectNote,
  onSelectDatabase,
  onCreateNote,
  onDeleteNote,
  onToggleExpand,
  onToggleFavorite,
}) => {
  const rootNotes = notes.filter(n => n.parentId === null);
  const favorites = notes.filter(n => n.isFavorite);

  const getChildren = (parentId: string) => {
    const parent = notes.find(n => n.id === parentId);
    if (!parent) return [];
    return parent.childIds
      .map(cid => notes.find(n => n.id === cid))
      .filter(Boolean) as Note[];
  };

  const renderTree = (parentId: string, depth: number): React.ReactNode => {
    const children = getChildren(parentId);
    return children.map(note => (
      <NoteTreeItem
        key={note.id}
        note={note}
        depth={depth}
        children={getChildren(note.id)}
        isActive={activeNoteId === note.id}
        onSelect={onSelectNote}
        onCreate={onCreateNote}
        onDelete={onDeleteNote}
        onToggleExpand={onToggleExpand}
        onToggleFavorite={onToggleFavorite}
        renderChildren={renderTree}
      />
    ));
  };

  const navItems = [
    { id: 'dashboard', label: 'Dashboard', icon: LayoutGrid },
    { id: 'databases', label: 'Databases', icon: Database },
  ];

  return (
    <div className="w-64 border-r border-border bg-card flex flex-col h-screen shrink-0 text-sm font-medium text-muted-foreground select-none">
      {/* Workspace Header */}
      <div className="h-14 px-4 flex items-center justify-between border-b border-border">
        <div className="flex items-center gap-2 text-foreground font-semibold">
          <div className="w-6 h-6 rounded-md bg-foreground flex items-center justify-center shrink-0">
            <Command size={14} className="text-background" />
          </div>
          <span>Pulsar Team</span>
        </div>
        <button className="text-muted-foreground hover:text-foreground transition-colors p-1 rounded-md hover:bg-accent">
          <ChevronDown size={14} />
        </button>
      </div>

      <div className="flex-1 overflow-y-auto p-3 space-y-5 no-scrollbar">
        {/* Navigation */}
        <div>
          <div className="px-2 mb-1.5 text-[10px] font-semibold text-muted-foreground uppercase tracking-wider">
            Workspace
          </div>
          <div className="space-y-0.5">
            {navItems.map(({ id, label, icon: Icon }) => (
              <button
                key={id}
                onClick={() => {
                  if (id === 'dashboard' || id === 'databases') {
                    onNavigate(id as any);
                  }
                }}
                className={`w-full flex items-center gap-2 px-2 py-1.5 rounded-md transition-colors ${
                  activeView === id && activeNoteId === null && activeDatabaseId === null
                    ? 'bg-accent text-foreground font-semibold'
                    : 'hover:bg-accent/50 hover:text-foreground'
                }`}
              >
                <Icon size={16} />
                <span>{label}</span>
              </button>
            ))}
          </div>
        </div>

        {/* Databases List in Sidebar */}
        {databases.length > 0 && (
          <div>
            <div className="px-2 mb-1.5 text-[10px] font-semibold text-muted-foreground uppercase tracking-wider flex items-center justify-between">
              <span>Bases de datos</span>
              <button
                onClick={() => onNavigate('databases')}
                className="text-[11px] text-muted-foreground hover:text-foreground p-0.5 rounded"
                title="Ver todas"
              >
                <Plus size={12} />
              </button>
            </div>
            <div className="space-y-0.5">
              {databases.map(db => (
                <button
                  key={db.id}
                  onClick={() => onSelectDatabase?.(db.id)}
                  className={`w-full flex items-center gap-2 px-2 py-1.5 rounded-md transition-colors text-left ${
                    activeDatabaseId === db.id
                      ? 'bg-accent text-foreground font-semibold'
                      : 'hover:bg-accent/50 hover:text-foreground'
                  }`}
                >
                  <span className="text-sm shrink-0">{db.icon || '🗃️'}</span>
                  <span className="truncate text-xs">{db.name}</span>
                </button>
              ))}
            </div>
          </div>
        )}

        {/* Favorites */}
        {favorites.length > 0 && (
          <div>
            <div className="px-2 mb-1.5 text-[10px] font-semibold text-muted-foreground uppercase tracking-wider flex items-center gap-1">
              <Star size={10} /> Favoritos
            </div>
            <div className="space-y-0.5">
              {favorites.map(note => (
                <button
                  key={note.id}
                  onClick={() => onSelectNote(note.id)}
                  className={`w-full flex items-center gap-2 px-2 py-1.5 rounded-md transition-colors ${
                    activeNoteId === note.id
                      ? 'bg-accent text-foreground'
                      : 'hover:bg-accent/50 hover:text-foreground'
                  }`}
                >
                  <span className="text-sm">{note.icon}</span>
                  <span className="truncate text-xs">{note.title || 'Sin título'}</span>
                </button>
              ))}
            </div>
          </div>
        )}

        {/* Pages tree */}
        <div>
          <div className="px-2 mb-1.5 text-[10px] font-semibold text-muted-foreground uppercase tracking-wider flex items-center justify-between">
            <span>Páginas</span>
            <button
              className="text-muted-foreground hover:text-foreground transition-colors rounded p-0.5 hover:bg-accent"
              onClick={() => onCreateNote(null)}
              title="Nueva página"
            >
              <Plus size={12} />
            </button>
          </div>
          <div className="space-y-0.5">
            {rootNotes.map(note => (
              <NoteTreeItem
                key={note.id}
                note={note}
                depth={0}
                children={getChildren(note.id)}
                isActive={activeNoteId === note.id}
                onSelect={onSelectNote}
                onCreate={onCreateNote}
                onDelete={onDeleteNote}
                onToggleExpand={onToggleExpand}
                onToggleFavorite={onToggleFavorite}
                renderChildren={renderTree}
              />
            ))}

            {rootNotes.length === 0 && (
              <div className="px-3 py-4 text-center text-xs text-muted-foreground">
                <FileText size={20} className="mx-auto mb-2 opacity-40" />
                <div>Sin páginas aún</div>
                <button
                  className="mt-2 text-foreground font-medium hover:underline"
                  onClick={() => onCreateNote(null)}
                >
                  Crear primera página
                </button>
              </div>
            )}
          </div>
        </div>
      </div>

      {/* Footer */}
      <div className="p-3 border-t border-border">
        <button className="w-full flex items-center gap-2 px-2 py-1.5 rounded-md hover:bg-accent hover:text-foreground transition-colors">
          <Settings size={16} />
          <span>Configuración</span>
        </button>
      </div>
    </div>
  );
};
