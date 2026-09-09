const fs = require('fs');
let content = fs.readFileSync('src/main.tsx', 'utf8');

// We will use a regex to find // comments that run into code.
// Code usually starts with common JS keywords, identifiers with (, or JSX tags.
// Note: Some comments might legitimately contain these words, but we have to risk it.
const regex = /(\/\/[^\n]*?)(const |let |var |function |return |if \(|for \(|export |<div|<button|<span|<input|<svg|<path|<h[1-6]|=>|; \}|setTimeout\(|console\.|Math\.|set[A-Z]\w*\(|window\.|document\.)/g;

content = content.replace(regex, "$1\n$2");

// Some manual fixes based on what we saw:
content = content.replace(/\/\/ sync setNewOptionText\(\'\'\); \}/g, "// sync\nsetNewOptionText(''); }");
content = content.replace(/\} \/\/ --- NOTION-STYLE/g, "}\n// --- NOTION-STYLE");

fs.writeFileSync('src/main.tsx', content);
console.log("Applied newline injections to src/main.tsx.");
