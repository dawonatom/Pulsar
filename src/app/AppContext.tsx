import React, { createContext, useContext, useState, useCallback } from 'react';
import { Note, Block } from '../modules/notes/models/Note';
import { useNotes } from '../modules/notes/hooks/useNotes';
import { Database, ColumnDef, ViewConfig } from '../modules/databases/models/Database';
import { useDatabases } from '../modules/databases/hooks/useDatabases';

// ── Types ────────────────────────────────────────────────────────────────────

type ActiveView = 'dashboard' | 'note' | 'databases' | 'database';

interface AppContextValue {
  // Notes state
  notes: Note[];
  isLoading: boolean;
  activeView: ActiveView;
  activeNoteId: string | null;
  activeDatabaseId: string | null;
  searchQuery: string;

  // Databases state
  databases: Database[];
  isDatabasesLoading: boolean;

  // Navigation
  navigateToDashboard: () => void;
  navigateToNote: (id: string) => void;
  navigateToDatabases: () => void;
  navigateToDatabase: (id: string) => void;
  navigateBack: () => void;

  // Note operations
  createNote: (parentId?: string | null) => string;
  updateNote: (id: string, changes: Partial<Note>) => void;
  deleteNote: (id: string) => void;
  duplicateNote: (id: string) => string | null;
  moveNote: (id: string, newParentId: string | null) => void;
  updateBlocks: (noteId: string, blocks: Block[]) => void;
  toggleFavorite: (id: string) => void;
  toggleExpanded: (id: string) => void;

  // Database operations
  createDatabase: (name?: string) => string;
  updateDatabase: (id: string, changes: Partial<Database>) => void;
  deleteDatabase: (id: string) => void;
  addRow: (dbId: string) => void;
  updateRow: (dbId: string, rowId: string, values: Record<string, unknown>) => void;
  deleteRow: (dbId: string, rowId: string) => void;
  addColumn: (dbId: string, column: ColumnDef) => void;
  updateColumn: (dbId: string, columnKey: string, changes: Partial<ColumnDef>) => void;
  deleteColumn: (dbId: string, columnKey: string) => void;
  addView: (dbId: string, view: ViewConfig) => void;
  updateView: (dbId: string, viewId: string, changes: Partial<ViewConfig>) => void;
  deleteView: (dbId: string, viewId: string) => void;

  // Helpers
  getNoteById: (id: string) => Note | null;
  getDatabaseById: (id: string) => Database | null;
  getBreadcrumb: (id: string) => Note[];
  setSearchQuery: (q: string) => void;
}

// ── Context ──────────────────────────────────────────────────────────────────

const AppContext = createContext<AppContextValue | null>(null);

export function useApp(): AppContextValue {
  const ctx = useContext(AppContext);
  if (!ctx) throw new Error('useApp must be used inside AppProvider');
  return ctx;
}

// ── Provider ─────────────────────────────────────────────────────────────────

export const AppProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const notesHook = useNotes();
  const dbHook = useDatabases();
  const [activeView, setActiveView] = useState<ActiveView>('dashboard');
  const [activeNoteId, setActiveNoteId] = useState<string | null>(null);
  const [activeDatabaseId, setActiveDatabaseId] = useState<string | null>(null);
  const [history, setHistory] = useState<string[]>([]); // navigation history
  const [searchQuery, setSearchQuery] = useState('');

  const navigateToDashboard = useCallback(() => {
    setActiveView('dashboard');
    setActiveNoteId(null);
    setActiveDatabaseId(null);
    setHistory([]);
  }, []);

  const navigateToNote = useCallback((id: string) => {
    setActiveNoteId(prev => {
      if (prev) setHistory(h => [...h, prev]);
      return id;
    });
    setActiveDatabaseId(null);
    setActiveView('note');
  }, []);

  const navigateToDatabases = useCallback(() => {
    setActiveView('databases');
    setActiveNoteId(null);
    setActiveDatabaseId(null);
  }, []);

  const navigateToDatabase = useCallback((id: string) => {
    setActiveDatabaseId(id);
    setActiveNoteId(null);
    setActiveView('database');
  }, []);

  const navigateBack = useCallback(() => {
    if (history.length === 0) {
      navigateToDashboard();
      return;
    }
    const prev = history[history.length - 1];
    setHistory(h => h.slice(0, -1));
    setActiveNoteId(prev);
    setActiveView('note');
  }, [history, navigateToDashboard]);

  const createNote = useCallback((parentId: string | null = null) => {
    const newId = notesHook.createNote(parentId);
    return newId;
  }, [notesHook]);

  const getBreadcrumb = useCallback((id: string): Note[] => {
    const result: Note[] = [];
    let current = notesHook.getNoteById(id);
    const visited = new Set<string>();
    while (current && !visited.has(current.id)) {
      visited.add(current.id);
      result.unshift(current);
      if (!current.parentId) break;
      current = notesHook.getNoteById(current.parentId);
    }
    return result;
  }, [notesHook]);

  const value: AppContextValue = {
    notes: notesHook.notes,
    isLoading: notesHook.isLoading || dbHook.isLoading,
    activeView,
    activeNoteId,
    activeDatabaseId,
    searchQuery,
    databases: dbHook.databases,
    isDatabasesLoading: dbHook.isLoading,
    navigateToDashboard,
    navigateToNote,
    navigateToDatabases,
    navigateToDatabase,
    navigateBack,
    createNote,
    updateNote: notesHook.updateNote,
    deleteNote: notesHook.deleteNote,
    duplicateNote: notesHook.duplicateNote,
    moveNote: notesHook.moveNote,
    updateBlocks: notesHook.updateBlocks,
    toggleFavorite: notesHook.toggleFavorite,
    toggleExpanded: notesHook.toggleExpanded,
    createDatabase: dbHook.createDatabase,
    updateDatabase: dbHook.updateDatabase,
    deleteDatabase: dbHook.deleteDatabase,
    addRow: dbHook.addRow,
    updateRow: dbHook.updateRow,
    deleteRow: dbHook.deleteRow,
    addColumn: dbHook.addColumn,
    updateColumn: dbHook.updateColumn,
    deleteColumn: dbHook.deleteColumn,
    addView: dbHook.addView,
    updateView: dbHook.updateView,
    deleteView: dbHook.deleteView,
    getNoteById: notesHook.getNoteById,
    getDatabaseById: dbHook.getDatabaseById,
    getBreadcrumb,
    setSearchQuery,
  };

  return <AppContext.Provider value={value}>{children}</AppContext.Provider>;
};
