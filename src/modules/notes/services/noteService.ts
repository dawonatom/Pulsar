import { Note, Block, BlockType, createNote, createBlock, migrateNoteToTiptap } from '../models/Note';
import { generateId } from '../../../shared/utils/id';

declare global {
  interface Window {
    pulsarStore?: {
      getAllNotes: () => Promise<Note[]>;
      saveNote: (note: Note) => Promise<boolean>;
      deleteNote: (noteId: string) => Promise<boolean>;
      getAllDatabases?: () => Promise<any[]>;
      saveDatabase?: (database: any) => Promise<boolean>;
      deleteDatabase?: (databaseId: string) => Promise<boolean>;
      saveAsset: (filename: string, mimeType: string, buffer: ArrayBuffer) => Promise<string>;
      getAssetDataUrl: (assetId: string) => Promise<string | null>;
    };
  }
}

// In-memory cache for synchronous React state updates
let notesCache: Note[] = [];

// ── Inicialización Asíncrona ─────────────────────────────────────────────────

export async function loadNotesFromDisk(): Promise<Note[]> {
  if (typeof window !== 'undefined' && window.pulsarStore) {
    try {
      const diskNotes = await window.pulsarStore.getAllNotes();
      if (diskNotes && diskNotes.length > 0) {
        notesCache = diskNotes.map(migrateNoteToTiptap);
        return notesCache;
      }
    } catch (e) {
      console.error("Error loading notes from disk", e);
    }
  }
  
  // Fallback to default notes if empty or error
  const defaults = getDefaultNotes();
  notesCache = defaults;
  // Save defaults to disk so they exist for next time
  if (typeof window !== 'undefined' && window.pulsarStore) {
    defaults.forEach(note => window.pulsarStore.saveNote(note));
  }
  return defaults;
}

export function getAllNotes(): Note[] {
  return notesCache;
}

function persistNote(note: Note) {
  if (typeof window !== 'undefined' && window.pulsarStore) {
    window.pulsarStore.saveNote(note).catch(console.error);
  }
}

function persistDelete(noteId: string) {
  if (typeof window !== 'undefined' && window.pulsarStore) {
    window.pulsarStore.deleteNote(noteId).catch(console.error);
  }
}

// ── CRUD ─────────────────────────────────────────────────────────────────────

export function createNoteService(parentId: string | null = null): { notes: Note[]; newId: string } {
  const newId = generateId();
  const newNote = createNote(parentId, newId);
  
  let updatedParent: Note | null = null;
  
  notesCache = notesCache.map(n => {
    if (n.id === parentId) {
      updatedParent = { ...n, childIds: [...n.childIds, newId], isExpanded: true };
      return updatedParent;
    }
    return n;
  });
  
  notesCache = [...notesCache, newNote];
  
  persistNote(newNote);
  if (updatedParent) persistNote(updatedParent);
  
  return { notes: notesCache, newId };
}

export function updateNote(id: string, changes: Partial<Note>): Note[] {
  let updatedNote: Note | null = null;
  notesCache = notesCache.map(n => {
    if (n.id === id) {
      updatedNote = { ...n, ...changes, updatedAt: Date.now() };
      return updatedNote;
    }
    return n;
  });
  
  if (updatedNote) persistNote(updatedNote);
  return notesCache;
}

export function duplicateNote(id: string): { notes: Note[]; newId: string | null } {
  const original = notesCache.find(n => n.id === id);
  if (!original) return { notes: notesCache, newId: null };

  const newId = generateId();
  const newNote: Note = {
    ...original,
    id: newId,
    title: `${original.title} (Copia)`,
    childIds: [], // Las subnotas no se duplican en esta versión
    blocks: original.blocks.map(b => ({ ...b, id: generateId() })),
    createdAt: Date.now(),
    updatedAt: Date.now()
  };

  let updatedParent: Note | null = null;
  notesCache = notesCache.map(n => {
    if (n.id === original.parentId) {
      updatedParent = { ...n, childIds: [...n.childIds, newId] };
      return updatedParent;
    }
    return n;
  });

  notesCache = [...notesCache, newNote];
  
  persistNote(newNote);
  if (updatedParent) persistNote(updatedParent);

  return { notes: notesCache, newId };
}

export function deleteNote(id: string): Note[] {
  const note = notesCache.find(n => n.id === id);
  if (!note) return notesCache;

  const idsToDelete = collectDescendantIds(notesCache, id);
  idsToDelete.add(id);

  let updatedParent: Note | null = null;

  notesCache = notesCache
    .filter(n => !idsToDelete.has(n.id))
    .map(n => {
      if (n.childIds.some(cid => idsToDelete.has(cid))) {
        updatedParent = {
          ...n,
          childIds: n.childIds.filter(cid => !idsToDelete.has(cid))
        };
        return updatedParent;
      }
      return n;
    });

  idsToDelete.forEach(deletedId => persistDelete(deletedId));
  if (updatedParent) persistNote(updatedParent);

  return notesCache;
}

export function updateBlocks(noteId: string, blocks: Block[]): Note[] {
  return updateNote(noteId, { blocks });
}

export function toggleFavorite(id: string): Note[] {
  const note = notesCache.find(n => n.id === id);
  if (!note) return notesCache;
  return updateNote(id, { isFavorite: !note.isFavorite });
}

export function toggleExpanded(id: string): Note[] {
  const note = notesCache.find(n => n.id === id);
  if (!note) return notesCache;
  return updateNote(id, { isExpanded: !note.isExpanded });
}

export function moveNote(id: string, newParentId: string | null): Note[] {
  const note = notesCache.find(n => n.id === id);
  if (!note) return notesCache;

  const oldParentId = note.parentId;
  let updatedOldParent: Note | null = null;
  let updatedNewParent: Note | null = null;
  let updatedMovedNote: Note | null = null;

  notesCache = notesCache.map(n => {
    if (n.id === oldParentId) {
      updatedOldParent = { ...n, childIds: n.childIds.filter(c => c !== id) };
      return updatedOldParent;
    }
    if (n.id === newParentId) {
      updatedNewParent = { ...n, childIds: [...n.childIds, id], isExpanded: true };
      return updatedNewParent;
    }
    if (n.id === id) {
      updatedMovedNote = { ...n, parentId: newParentId };
      return updatedMovedNote;
    }
    return n;
  });

  if (updatedOldParent) persistNote(updatedOldParent);
  if (updatedNewParent) persistNote(updatedNewParent);
  if (updatedMovedNote) persistNote(updatedMovedNote);

  return notesCache;
}

// ── Block helpers ─────────────────────────────────────────────────────────────

export function createBlockItem(type: BlockType = 'text'): Block {
  return createBlock(generateId(), type);
}

// ── Helpers internos ──────────────────────────────────────────────────────────

function collectDescendantIds(notes: Note[], parentId: string): Set<string> {
  const result = new Set<string>();
  const queue = [...(notes.find(n => n.id === parentId)?.childIds ?? [])];
  while (queue.length) {
    const cid = queue.shift()!;
    result.add(cid);
    const child = notes.find(n => n.id === cid);
    if (child) queue.push(...child.childIds);
  }
  return result;
}

// ── Datos de ejemplo ──────────────────────────────────────────────────────────

function getDefaultNotes(): Note[] {
  const id1 = 'welcome';
  const id2 = 'getting-started';
  const id3 = 'roadmap';

  const note1: Note = {
    id: id1,
    title: 'Bienvenido a Pulsar',
    icon: '🚀',
    parentId: null,
    childIds: [id2, id3],
    isFavorite: true,
    isExpanded: true,
    createdAt: Date.now() - 86400000 * 3,
    updatedAt: Date.now(),
    blocks: [
      { id: 'b1', type: 'h1', content: 'Bienvenido a Pulsar' },
      { id: 'b2', type: 'text', content: 'Este es tu espacio de trabajo. Puedes crear notas, organizarlas en jerarquías y editar su contenido aquí mismo.' },
      { id: 'b3', type: 'h2', content: 'Cómo usar el editor' },
      { id: 'b4', type: 'bullet', content: 'Escribe normalmente para agregar texto' },
      { id: 'b5', type: 'bullet', content: 'Escribe / para abrir el menú de bloques' },
      { id: 'b6', type: 'bullet', content: 'Presiona Enter para crear un nuevo bloque' },
      { id: 'b7', type: 'bullet', content: 'Presiona Backspace en un bloque vacío para eliminarlo' },
      { id: 'b8', type: 'divider', content: '' },
      { id: 'b9', type: 'quote', content: 'Organiza tu trabajo, no tu estrés.' },
    ],
  };

  const note2: Note = {
    id: id2,
    title: 'Primeros Pasos',
    icon: '📖',
    parentId: id1,
    childIds: [],
    isFavorite: false,
    isExpanded: false,
    createdAt: Date.now() - 86400000 * 2,
    updatedAt: Date.now(),
    blocks: [
      { id: 'c1', type: 'h1', content: 'Primeros Pasos' },
      { id: 'c2', type: 'todo', content: 'Crear mi primera nota', checked: true },
      { id: 'c3', type: 'todo', content: 'Explorar el editor de bloques', checked: false },
      { id: 'c4', type: 'todo', content: 'Organizar mi workspace', checked: false },
    ],
  };

  const note3: Note = {
    id: id3,
    title: 'Roadmap Q3',
    icon: '🗺️',
    parentId: id1,
    childIds: [],
    isFavorite: false,
    isExpanded: false,
    createdAt: Date.now() - 86400000,
    updatedAt: Date.now(),
    blocks: [
      { id: 'd1', type: 'h1', content: 'Roadmap Q3' },
      { id: 'd2', type: 'h2', content: 'Julio' },
      { id: 'd3', type: 'numbered', content: 'Rediseño de la interfaz principal' },
      { id: 'd4', type: 'numbered', content: 'Editor de bloques tipo Notion' },
      { id: 'd5', type: 'h2', content: 'Agosto' },
      { id: 'd6', type: 'numbered', content: 'Integración con base de datos local' },
      { id: 'd7', type: 'numbered', content: 'Sincronización en la nube' },
      { id: 'd8', type: 'code', content: 'npm run build:exe' },
    ],
  };

  return [note1, note2, note3];
}
