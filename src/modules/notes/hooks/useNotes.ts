import { useState, useCallback, useEffect } from 'react';
import { Note, Block, BlockType } from '../models/Note';
import * as noteService from '../services/noteService';

export function useNotes() {
  const [notes, setNotes] = useState<Note[]>([]);
  const [isLoading, setIsLoading] = useState(true);

  useEffect(() => {
    noteService.loadNotesFromDisk().then(loadedNotes => {
      setNotes([...loadedNotes]);
      setIsLoading(false);
    });
  }, []);

  const refresh = useCallback((updated: Note[]) => {
    setNotes([...updated]);
  }, []);

  const createNote = useCallback((parentId: string | null = null) => {
    const { notes: updated, newId } = noteService.createNoteService(parentId);
    refresh(updated);
    return newId;
  }, [refresh]);

  const updateNote = useCallback((id: string, changes: Partial<Note>) => {
    refresh(noteService.updateNote(id, changes));
  }, [refresh]);

  const deleteNote = useCallback((id: string) => {
    refresh(noteService.deleteNote(id));
  }, [refresh]);

  const duplicateNote = useCallback((id: string) => {
    const { notes: updated, newId } = noteService.duplicateNote(id);
    if (newId) refresh(updated);
    return newId;
  }, [refresh]);

  const updateBlocks = useCallback((noteId: string, blocks: Block[]) => {
    refresh(noteService.updateBlocks(noteId, blocks));
  }, [refresh]);

  const toggleFavorite = useCallback((id: string) => {
    refresh(noteService.toggleFavorite(id));
  }, [refresh]);

  const toggleExpanded = useCallback((id: string) => {
    refresh(noteService.toggleExpanded(id));
  }, [refresh]);

  const moveNote = useCallback((id: string, newParentId: string | null) => {
    refresh(noteService.moveNote(id, newParentId));
  }, [refresh]);

  const createBlock = useCallback((type: BlockType = 'text') => {
    return noteService.createBlockItem(type);
  }, []);

  const getRootNotes = useCallback(() => {
    return notes.filter(n => n.parentId === null);
  }, [notes]);

  const getChildren = useCallback((parentId: string) => {
    const parent = notes.find(n => n.id === parentId);
    if (!parent) return [];
    return parent.childIds.map(cid => notes.find(n => n.id === cid)).filter(Boolean) as Note[];
  }, [notes]);

  const getNoteById = useCallback((id: string) => {
    return notes.find(n => n.id === id) ?? null;
  }, [notes]);

  const getFavorites = useCallback(() => {
    return notes.filter(n => n.isFavorite);
  }, [notes]);

  return {
    notes,
    isLoading,
    createNote,
    updateNote,
    deleteNote,
    duplicateNote,
    updateBlocks,
    toggleFavorite,
    toggleExpanded,
    moveNote,
    createBlock,
    getRootNotes,
    getChildren,
    getNoteById,
    getFavorites,
  };
}
