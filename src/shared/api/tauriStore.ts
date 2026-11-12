import { invoke } from '@tauri-apps/api/core';
import { Note } from '../../modules/notes/models/Note';

export interface PulsarStore {
  getWorkspacePath: () => Promise<string>;
  getAllNotes: () => Promise<Note[]>;
  saveNote: (note: Note) => Promise<void>;
  deleteNote: (noteId: string) => Promise<void>;
  getAllDatabases: () => Promise<any[]>;
  saveDatabase: (database: any) => Promise<void>;
  deleteDatabase: (databaseId: string) => Promise<void>;
  saveAsset: (filename: string, mimeType: string, buffer: ArrayBuffer) => Promise<string>;
  getAssetDataUrl: (assetId: string) => Promise<string | null>;
}

export const pulsarStore: PulsarStore = {
  getWorkspacePath: () => invoke<string>('get_workspace_path'),

  getAllNotes: () => invoke<Note[]>('get_all_notes'),

  saveNote: (note) => invoke<void>('save_note', { note }),

  deleteNote: (noteId) => invoke<void>('delete_note', { noteId }),

  getAllDatabases: () => invoke<any[]>('get_all_databases'),

  saveDatabase: (database) => invoke<void>('save_database', { database }),

  deleteDatabase: (databaseId) => invoke<void>('delete_database', { databaseId }),

  saveAsset: (filename, mimeType, buffer) => {
    const bytes = Array.from(new Uint8Array(buffer));
    return invoke<string>('save_asset', { filename, mimeType, buffer: bytes });
  },

  getAssetDataUrl: (assetId) => invoke<string | null>('get_asset_data_url', { assetId }),
};
