const { contextBridge, ipcRenderer } = require('electron');

contextBridge.exposeInMainWorld('electronAPI', {
  platform: process.platform,
});

contextBridge.exposeInMainWorld('pulsarStore', {
  getWorkspacePath: () => ipcRenderer.invoke('pulsar:getWorkspacePath'),
  getAllNotes: () => ipcRenderer.invoke('pulsar:getAllNotes'),
  saveNote: (note) => ipcRenderer.invoke('pulsar:saveNote', note),
  deleteNote: (noteId) => ipcRenderer.invoke('pulsar:deleteNote', noteId),
  saveAsset: (filename, mimeType, arrayBuffer) => ipcRenderer.invoke('pulsar:saveAsset', filename, mimeType, arrayBuffer),
  getAssetDataUrl: (assetId) => ipcRenderer.invoke('pulsar:getAssetDataUrl', assetId)
});
