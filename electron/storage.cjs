const fs = require('fs');
const path = require('path');
const crypto = require('crypto');

let workspacePath = '';

function init(pwsFilePath) {
  workspacePath = pwsFilePath;
  if (!fs.existsSync(workspacePath)) {
    fs.mkdirSync(workspacePath, { recursive: true });
  }
}

function getAllNotes() {
  if (!workspacePath || !fs.existsSync(workspacePath)) return [];
  
  const files = fs.readdirSync(workspacePath);
  const notes = [];
  
  for (const file of files) {
    if (file.endsWith('.pwn')) {
      try {
        const raw = fs.readFileSync(path.join(workspacePath, file), 'utf8');
        notes.push(JSON.parse(raw));
      } catch (e) {
        console.error(`Error reading ${file}:`, e);
      }
    }
  }
  return notes;
}

function saveNote(note) {
  if (!workspacePath) return;
  try {
    const filePath = path.join(workspacePath, `${note.id}.pwn`);
    const tempPath = `${filePath}.tmp`;
    fs.writeFileSync(tempPath, JSON.stringify(note, null, 2), 'utf8');
    fs.renameSync(tempPath, filePath);
  } catch (err) {
    console.error(`Error writing note ${note.id}:`, err);
  }
}

function deleteNote(noteId) {
  if (!workspacePath) return;
  try {
    const filePath = path.join(workspacePath, `${noteId}.pwn`);
    if (fs.existsSync(filePath)) {
      fs.unlinkSync(filePath);
    }
  } catch (err) {
    console.error(`Error deleting note ${noteId}:`, err);
  }
}

function getAllDatabases() {
  if (!workspacePath || !fs.existsSync(workspacePath)) return [];
  
  const files = fs.readdirSync(workspacePath);
  const databases = [];
  
  for (const file of files) {
    if (file.endsWith('.pdb')) {
      try {
        const raw = fs.readFileSync(path.join(workspacePath, file), 'utf8');
        databases.push(JSON.parse(raw));
      } catch (e) {
        console.error(`Error reading database ${file}:`, e);
      }
    }
  }
  return databases;
}

function saveDatabase(database) {
  if (!workspacePath) return;
  try {
    const filePath = path.join(workspacePath, `${database.id}.pdb`);
    const tempPath = `${filePath}.tmp`;
    fs.writeFileSync(tempPath, JSON.stringify(database, null, 2), 'utf8');
    fs.renameSync(tempPath, filePath);
  } catch (err) {
    console.error(`Error writing database ${database.id}:`, err);
  }
}

function deleteDatabase(databaseId) {
  if (!workspacePath) return;
  try {
    const filePath = path.join(workspacePath, `${databaseId}.pdb`);
    if (fs.existsSync(filePath)) {
      fs.unlinkSync(filePath);
    }
  } catch (err) {
    console.error(`Error deleting database ${databaseId}:`, err);
  }
}

// Keep assets logic if needed for very large items, but store in an /assets subfolder
function saveAsset(filename, mimeType, buffer) {
  if (!workspacePath) return null;
  const assetsDir = path.join(workspacePath, 'assets');
  if (!fs.existsSync(assetsDir)) fs.mkdirSync(assetsDir, { recursive: true });

  const hash = crypto.createHash('sha1').update(buffer).digest('hex');
  const ext = path.extname(filename) || '';
  const assetFilename = `${hash}${ext}`;
  const assetPath = path.join(assetsDir, assetFilename);
  
  if (!fs.existsSync(assetPath)) {
    fs.writeFileSync(assetPath, buffer);
  }
  return assetFilename;
}

function getAssetDataUrl(assetFilename) {
  if (!workspacePath) return null;
  const assetPath = path.join(workspacePath, 'assets', assetFilename);
  if (fs.existsSync(assetPath)) {
    const buffer = fs.readFileSync(assetPath);
    const ext = path.extname(assetFilename).toLowerCase();
    const mime = ext === '.png' ? 'image/png' : ext === '.jpg' || ext === '.jpeg' ? 'image/jpeg' : 'application/octet-stream';
    return `data:${mime};base64,${buffer.toString('base64')}`;
  }
  return null;
}

module.exports = {
  init,
  getAllNotes,
  saveNote,
  deleteNote,
  getAllDatabases,
  saveDatabase,
  deleteDatabase,
  saveAsset,
  getAssetDataUrl
};
