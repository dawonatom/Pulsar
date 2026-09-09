const { app, BrowserWindow, ipcMain } = require('electron');
const path = require('path');
const fs = require('fs');
const storage = require('./storage.cjs');

// Suppress Chromium GPU cache lock warning & console noise on Windows
app.commandLine.appendSwitch('disable-gpu-shader-disk-cache');
app.commandLine.appendSwitch('log-level', '3');

let mainWindow;
let activeWorkspacePath = '';

function getWorkspacePath() {
  const defaultDir = path.join(app.getPath('appData'), 'Pulsar Workspace');
  if (!fs.existsSync(defaultDir)) {
    fs.mkdirSync(defaultDir, { recursive: true });
  }
  return defaultDir;
}

function createWindow() {
  activeWorkspacePath = getWorkspacePath();
  storage.init(activeWorkspacePath);

  mainWindow = new BrowserWindow({
    width: 1280,
    height: 800,
    minWidth: 800,
    minHeight: 600,
    title: `Pulsar Workspace`,
    backgroundColor: '#000000',
    darkTheme: true,
    autoHideMenuBar: true,
    webPreferences: {
      preload: path.join(__dirname, 'preload.js'),
      nodeIntegration: false,
      contextIsolation: true,
      webSecurity: true,
    },
  });

  mainWindow.setMenuBarVisibility(false);

  const isDev = process.env.NODE_ENV === 'development' || !app.isPackaged;

  if (isDev && process.env.VITE_DEV_SERVER_URL) {
    mainWindow.loadURL(process.env.VITE_DEV_SERVER_URL);
  } else if (isDev) {
    mainWindow.loadURL('http://localhost:5173');
  } else {
    mainWindow.loadFile(path.join(__dirname, '../dist/index.html'));
  }

  mainWindow.on('closed', () => {
    mainWindow = null;
  });
}

// Single Instance Lock
const gotTheLock = app.requestSingleInstanceLock();
if (!gotTheLock) {
  app.quit();
} else {
  app.on('second-instance', () => {
    if (mainWindow) {
      if (mainWindow.isMinimized()) mainWindow.restore();
      mainWindow.focus();
    }
  });
}

// Register IPC handlers
ipcMain.handle('pulsar:getWorkspacePath', () => activeWorkspacePath);

ipcMain.handle('pulsar:getAllNotes', () => {
  return storage.getAllNotes();
});

ipcMain.handle('pulsar:saveNote', (e, note) => {
  storage.saveNote(note);
  return true;
});

ipcMain.handle('pulsar:deleteNote', (e, noteId) => {
  storage.deleteNote(noteId);
  return true;
});

ipcMain.handle('pulsar:getAllDatabases', () => {
  return storage.getAllDatabases();
});

ipcMain.handle('pulsar:saveDatabase', (e, database) => {
  storage.saveDatabase(database);
  return true;
});

ipcMain.handle('pulsar:deleteDatabase', (e, databaseId) => {
  storage.deleteDatabase(databaseId);
  return true;
});

ipcMain.handle('pulsar:saveAsset', (e, filename, mimeType, arrayBuffer) => {
  const buffer = Buffer.from(arrayBuffer);
  return storage.saveAsset(filename, mimeType, buffer);
});

ipcMain.handle('pulsar:getAssetDataUrl', (e, assetId) => {
  return storage.getAssetDataUrl(assetId);
});

app.whenReady().then(() => {
  createWindow();

  app.on('activate', () => {
    if (BrowserWindow.getAllWindows().length === 0) {
      createWindow();
    }
  });
});

app.on('window-all-closed', () => {
  if (process.platform !== 'darwin') {
    app.quit();
  }
});
