import React from 'react';
import {
  LayoutGrid, CheckCircle2, Circle, MoreHorizontal, ArrowUpRight, Plus,
  FileText, Star, TrendingUp, Activity
} from 'lucide-react';
import { Note, extractNoteText } from '../../notes/models/Note';

interface DashboardViewProps {
  notes: Note[];
  onSelectNote: (id: string) => void;
  onCreateNote: () => void;
}

export const DashboardView: React.FC<DashboardViewProps> = ({
  notes,
  onSelectNote,
  onCreateNote,
}) => {
  const totalNotes = notes.length;
  const favoriteNotes = notes.filter(n => n.isFavorite);
  const recentNotes = [...notes].sort((a, b) => b.updatedAt - a.updatedAt).slice(0, 5);

  const formatRelative = (ts: number) => {
    const diff = Date.now() - ts;
    if (diff < 60_000) return 'ahora mismo';
    if (diff < 3_600_000) return `${Math.floor(diff / 60_000)}m ago`;
    if (diff < 86_400_000) return `${Math.floor(diff / 3_600_000)}h ago`;
    return `${Math.floor(diff / 86_400_000)}d ago`;
  };

  return (
    <div className="flex-1 overflow-y-auto p-8">
      <div className="max-w-5xl mx-auto space-y-8">
        {/* Page header */}
        <div className="flex items-end justify-between">
          <div>
            <h1 className="text-3xl font-semibold tracking-tight text-foreground">Dashboard</h1>
            <p className="text-muted-foreground mt-1 text-sm">
              Bienvenido a tu workspace. Tienes {totalNotes} {totalNotes === 1 ? 'página' : 'páginas'}.
            </p>
          </div>
          <button
            onClick={onCreateNote}
            className="h-9 px-4 bg-foreground text-background font-medium text-sm rounded-md hover:bg-foreground/90 active:scale-[0.98] transition-all flex items-center gap-2 shadow-sm"
          >
            <Plus size={16} />
            <span>Nueva Página</span>
          </button>
        </div>

        {/* Stats */}
        <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
          {[
            {
              label: 'Total de Páginas',
              value: String(totalNotes),
              trend: `${notes.filter(n => n.parentId === null).length} en raíz`,
              icon: FileText,
            },
            {
              label: 'Favoritos',
              value: String(favoriteNotes.length),
              trend: 'páginas marcadas',
              icon: Star,
            },
            {
              label: 'Actividad',
              value: recentNotes[0] ? formatRelative(recentNotes[0].updatedAt) : '—',
              trend: 'última edición',
              icon: Activity,
            },
          ].map((stat, i) => (
            <div key={i} className="bg-card border border-border rounded-lg p-5 shadow-sm hover:shadow transition-shadow">
              <div className="flex items-center justify-between mb-3">
                <div className="text-sm font-medium text-muted-foreground">{stat.label}</div>
                <stat.icon size={16} className="text-muted-foreground" />
              </div>
              <div className="text-3xl font-semibold tracking-tight">{stat.value}</div>
              <div className="text-xs text-muted-foreground mt-2 font-medium">{stat.trend}</div>
            </div>
          ))}
        </div>

        {/* Recent Pages */}
        <div className="border border-border rounded-lg bg-card shadow-sm overflow-hidden">
          <div className="px-5 py-4 border-b border-border flex items-center justify-between bg-muted/20">
            <h2 className="font-semibold text-sm">Páginas Recientes</h2>
            <button className="text-muted-foreground hover:text-foreground">
              <MoreHorizontal size={16} />
            </button>
          </div>
          <div className="divide-y divide-border">
            {recentNotes.length > 0 ? recentNotes.map((note) => (
              <div
                key={note.id}
                className="px-5 py-4 flex items-center gap-4 hover:bg-accent/50 transition-colors cursor-pointer group"
                onClick={() => onSelectNote(note.id)}
              >
                <span className="text-xl shrink-0">{note.icon}</span>
                <div className="flex-1 min-w-0">
                  <div className="text-sm font-medium truncate group-hover:text-foreground transition-colors">
                    {note.title || 'Sin título'}
                  </div>
                  <div className="text-xs text-muted-foreground mt-0.5 truncate">
                    {extractNoteText(note).slice(0, 80) || 'Sin contenido'}
                  </div>
                </div>
                <div className="text-xs text-muted-foreground flex items-center gap-2 shrink-0">
                  {note.isFavorite && <Star size={12} className="fill-amber-400 text-amber-400" />}
                  <span>{formatRelative(note.updatedAt)}</span>
                  <ArrowUpRight size={14} className="opacity-0 group-hover:opacity-100 transition-opacity" />
                </div>
              </div>
            )) : (
              <div className="px-5 py-10 text-center text-muted-foreground text-sm">
                <FileText size={32} className="mx-auto mb-3 opacity-30" />
                <div className="font-medium">No hay páginas todavía</div>
                <p className="text-xs mt-1">Crea tu primera página para empezar</p>
                <button
                  onClick={onCreateNote}
                  className="mt-4 h-8 px-4 bg-foreground text-background text-xs font-medium rounded-md hover:bg-foreground/90 transition-all inline-flex items-center gap-1.5"
                >
                  <Plus size={14} /> Nueva Página
                </button>
              </div>
            )}
          </div>
        </div>

        {/* Favorites quick access */}
        {favoriteNotes.length > 0 && (
          <div>
            <h2 className="text-sm font-semibold mb-3 flex items-center gap-1.5">
              <Star size={14} className="fill-amber-400 text-amber-400" />
              Favoritos
            </h2>
            <div className="grid grid-cols-1 sm:grid-cols-2 md:grid-cols-3 gap-3">
              {favoriteNotes.map(note => (
                <button
                  key={note.id}
                  onClick={() => onSelectNote(note.id)}
                  className="flex items-start gap-3 p-4 bg-card border border-border rounded-lg hover:bg-accent transition-colors text-left group"
                >
                  <span className="text-2xl shrink-0">{note.icon}</span>
                  <div className="min-w-0">
                    <div className="text-sm font-medium truncate group-hover:text-foreground transition-colors">
                      {note.title || 'Sin título'}
                    </div>
                    <div className="text-xs text-muted-foreground mt-0.5">
                      {note.childIds.length > 0
                        ? `${note.childIds.length} sub-páginas`
                        : 'Sin sub-páginas'}
                    </div>
                  </div>
                  <ArrowUpRight size={14} className="ml-auto shrink-0 text-muted-foreground opacity-0 group-hover:opacity-100 transition-opacity" />
                </button>
              ))}
            </div>
          </div>
        )}
      </div>
    </div>
  );
};
