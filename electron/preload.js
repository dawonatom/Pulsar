const { contextBridge, ipcRenderer } = require('electron');

contextBridge.exposeInMainWorld('electronAPI', {
  platform: process.platform,
});

contextBridge.exposeInMainWorld('pulsarStore', {
  getWorkspacePath: () => ipcRenderer.invoke('pulsar:getWorkspacePath'),
  getAllNotes: () => ipcRenderer.invoke('pulsar:getAllNotes'),
  saveNote: (note) => ipcRenderer.invoke('pulsar:saveNote', note),
  deleteNote: (noteId) => ipcRenderer.invoke('pulsar:deleteNote', noteId),
  getAllDatabases: () => ipcRenderer.invoke('pulsar:getAllDatabases'),
  saveDatabase: (database) => ipcRenderer.invoke('pulsar:saveDatabase', database),
  deleteDatabase: (databaseId) => ipcRenderer.invoke('pulsar:deleteDatabase', databaseId),
  saveAsset: (filename, mimeType, arrayBuffer) => ipcRenderer.invoke('pulsar:saveAsset', filename, mimeType, arrayBuffer),
  getAssetDataUrl: (assetId) => ipcRenderer.invoke('pulsar:getAssetDataUrl', assetId)
});
