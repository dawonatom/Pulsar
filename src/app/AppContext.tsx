import React, { createContext, useContext, useState, useCallback } from 'react';
import { Note, Block } from '../modules/notes/models/Note';
import { useNotes } from '../modules/notes/hooks/useNotes';

// ── Types ────────────────────────────────────────────────────────────────────

type ActiveView = 'dashboard' | 'note';

interface AppContextValue {
  // Notes state
  notes: Note[];
  isLoading: boolean;
  activeView: ActiveView;
  activeNoteId: string | null;
  searchQuery: string;

  // Navigation
  navigateToDashboard: () => void;
  navigateToNote: (id: string) => void;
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

  // Helpers
  getNoteById: (id: string) => Note | null;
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
  const [activeView, setActiveView] = useState<ActiveView>('dashboard');
  const [activeNoteId, setActiveNoteId] = useState<string | null>(null);
  const [history, setHistory] = useState<string[]>([]); // navigation history
  const [searchQuery, setSearchQuery] = useState('');

  const navigateToDashboard = useCallback(() => {
    setActiveView('dashboard');
    setActiveNoteId(null);
    setHistory([]);
  }, []);

  const navigateToNote = useCallback((id: string) => {
    setActiveNoteId(prev => {
      if (prev) setHistory(h => [...h, prev]);
      return id;
    });
    setActiveView('note');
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
    isLoading: notesHook.isLoading,
    activeView,
    activeNoteId,
    searchQuery,
    navigateToDashboard,
    navigateToNote,
    navigateBack,
    createNote,
    updateNote: notesHook.updateNote,
    deleteNote: notesHook.deleteNote,
    duplicateNote: notesHook.duplicateNote,
    moveNote: notesHook.moveNote,
    updateBlocks: notesHook.updateBlocks,
    toggleFavorite: notesHook.toggleFavorite,
    toggleExpanded: notesHook.toggleExpanded,
    getNoteById: notesHook.getNoteById,
    getBreadcrumb,
    setSearchQuery,
  };

  return <AppContext.Provider value={value}>{children}</AppContext.Provider>;
};
