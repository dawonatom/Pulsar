import React, { useEffect } from 'react';
import { AppProvider, useApp } from './AppContext';
import { Sidebar, Header } from '../modules/workspace/components/Layout';
import { DashboardView } from '../modules/workspace/views/DashboardView';
import { NoteView } from '../modules/notes/views/NoteView';
import { DatabasesListView } from '../modules/databases/views/DatabasesListView';
import { DatabaseView } from '../modules/databases/views/DatabaseView';

// ── Inner App (consumes context) ─────────────────────────────────────────────

const AppInner: React.FC = () => {
  const {
    notes,
    isLoading,
    activeView,
    activeNoteId,
    activeDatabaseId,
    searchQuery,
    databases,
    navigateToDashboard,
    navigateToNote,
    navigateToDatabases,
    navigateToDatabase,
    navigateBack,
    createNote,
    updateNote,
    deleteNote,
    updateBlocks,
    toggleFavorite,
    toggleExpanded,
    createDatabase,
    updateDatabase,
    deleteDatabase,
    addRow,
    updateRow,
    deleteRow,
    addColumn,
    updateColumn,
    deleteColumn,
    addView,
    updateView,
    deleteView,
    getNoteById,
    getDatabaseById,
    getBreadcrumb,
    setSearchQuery,
  } = useApp();

  // Search filter: if there's a search query, open a filtered list
  const filteredNotes = searchQuery
    ? notes.filter(n =>
        n.title.toLowerCase().includes(searchQuery.toLowerCase()) ||
        n.blocks.some(b => b.content?.toLowerCase().includes(searchQuery.toLowerCase()))
      )
    : notes;

  // Handle note creation + auto-navigate
  const handleCreateNote = (parentId: string | null = null) => {
    const newId = createNote(parentId);
    navigateToNote(newId);
    return newId;
  };

  const handleDeleteNote = (id: string) => {
    deleteNote(id);
    if (activeNoteId === id) {
      navigateToDashboard();
    }
  };

  // Keyboard shortcuts
  useEffect(() => {
    const handler = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key === 'k') {
        e.preventDefault();
        // Could focus search bar — for now just a placeholder
      }
    };
    document.addEventListener('keydown', handler);
    return () => document.removeEventListener('keydown', handler);
  }, []);

  const activeNote = activeNoteId ? getNoteById(activeNoteId) : null;
  const activeDatabase = activeDatabaseId ? getDatabaseById(activeDatabaseId) : null;
  const breadcrumb = activeNoteId ? getBreadcrumb(activeNoteId) : [];

  if (isLoading) {
    return (
      <div className="flex h-screen items-center justify-center bg-background text-foreground font-sans">
        <div className="flex flex-col items-center gap-4 opacity-50">
          <div className="w-8 h-8 border-4 border-foreground border-t-transparent rounded-full animate-spin"></div>
          <p className="text-sm font-medium">Loading workspace...</p>
        </div>
      </div>
    );
  }

  return (
    <div className="flex h-screen bg-background text-foreground overflow-hidden font-sans">
      {/* Sidebar */}
      <Sidebar
        notes={filteredNotes}
        databases={databases}
        activeView={activeView}
        activeNoteId={activeNoteId}
        activeDatabaseId={activeDatabaseId}
        onNavigate={(view) => {
          if (view === 'databases') navigateToDatabases();
          else navigateToDashboard();
        }}
        onSelectNote={navigateToNote}
        onSelectDatabase={navigateToDatabase}
        onCreateNote={handleCreateNote}
        onDeleteNote={handleDeleteNote}
        onToggleExpand={toggleExpanded}
        onToggleFavorite={toggleFavorite}
      />

      {/* Main content area */}
      <div className="flex-1 flex flex-col min-w-0 overflow-hidden">
        <Header
          searchQuery={searchQuery}
          onSearchChange={setSearchQuery}
        />

        {/* View router */}
        {searchQuery ? (
          // Search results
          <SearchResults
            notes={filteredNotes}
            query={searchQuery}
            onSelect={id => { setSearchQuery(''); navigateToNote(id); }}
          />
        ) : activeView === 'note' && activeNote ? (
          <NoteView
            key={activeNote.id}
            note={activeNote}
            breadcrumb={breadcrumb}
            onUpdate={updateNote}
            onDelete={handleDeleteNote}
            onToggleFavorite={toggleFavorite}
            onSelectNote={navigateToNote}
            onCreateChild={(parentId) => handleCreateNote(parentId)}
            onBack={navigateBack}
            onGoHome={navigateToDashboard}
          />
        ) : activeView === 'databases' ? (
          <DatabasesListView
            databases={databases}
            onSelectDatabase={navigateToDatabase}
            onCreateDatabase={(name) => {
              const newId = createDatabase(name);
              navigateToDatabase(newId);
            }}
            onDeleteDatabase={deleteDatabase}
          />
        ) : activeView === 'database' && activeDatabase ? (
          <DatabaseView
            key={activeDatabase.id}
            database={activeDatabase}
            onUpdateDatabase={updateDatabase}
            onDeleteDatabase={(id) => {
              deleteDatabase(id);
              navigateToDatabases();
            }}
            onAddRow={addRow}
            onUpdateRow={updateRow}
            onDeleteRow={deleteRow}
            onAddColumn={addColumn}
            onDeleteColumn={deleteColumn}
            onAddView={addView}
            onUpdateView={updateView}
            onDeleteView={deleteView}
            onBack={navigateToDatabases}
          />
        ) : (
          <DashboardView
            notes={notes}
            onSelectNote={navigateToNote}
            onCreateNote={() => handleCreateNote(null)}
          />
        )}
      </div>
    </div>
  );
};

// ── Search Results ────────────────────────────────────────────────────────────

import { Search, FileText, ArrowUpRight } from 'lucide-react';
import { Note, extractNoteText } from '../modules/notes/models/Note';

const SearchResults: React.FC<{ notes: Note[]; query: string; onSelect: (id: string) => void }> = ({
  notes, query, onSelect
}) => (
  <div className="flex-1 overflow-y-auto p-8">
    <div className="max-w-2xl mx-auto">
      <div className="text-xs text-muted-foreground mb-4 font-medium">
        {notes.length} resultado{notes.length !== 1 ? 's' : ''} para "{query}"
      </div>
      <div className="space-y-2">
        {notes.length === 0 ? (
          <div className="text-center py-16 text-muted-foreground">
            <Search size={32} className="mx-auto mb-3 opacity-30" />
            <div className="font-medium">Sin resultados</div>
            <p className="text-xs mt-1">Intenta con otras palabras clave</p>
          </div>
        ) : (
          notes.map(note => (
            <button
              key={note.id}
              onClick={() => onSelect(note.id)}
              className="w-full flex items-center gap-3 p-4 bg-card border border-border rounded-lg hover:bg-accent transition-colors text-left group"
            >
              <span className="text-xl shrink-0">{note.icon}</span>
              <div className="flex-1 min-w-0">
                <div className="text-sm font-medium truncate">{note.title || 'Sin título'}</div>
                <div className="text-xs text-muted-foreground mt-0.5 truncate">
                  {extractNoteText(note).toLowerCase().includes(query.toLowerCase())
                    ? extractNoteText(note).slice(0, 100)
                    : ''}
                </div>
              </div>
              <ArrowUpRight size={14} className="text-muted-foreground opacity-0 group-hover:opacity-100 transition-opacity shrink-0" />
            </button>
          ))
        )}
      </div>
    </div>
  </div>
);

// ── Root App ─────────────────────────────────────────────────────────────────

export const App: React.FC = () => (
  <AppProvider>
    <AppInner />
  </AppProvider>
);
