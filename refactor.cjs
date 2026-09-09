const fs = require('fs');

let content = fs.readFileSync('src/main.tsx', 'utf8');

// 1. Remove NODD_STYLES block
content = content.replace(/const NODD_STYLES = `[\s\S]*?`;/, '');

// 2. Remove style injection useEffect
content = content.replace(/const styleSheet = document\.createElement\("style"\);\s*styleSheet\.type = "text\/css";\s*styleSheet\.innerText = NODD_STYLES;\s*document\.head\.appendChild\(styleSheet\);\s*return \(\) => \{\s*document\.head\.removeChild\(styleSheet\);\s*\};/g, '');
content = content.replace(/useLayoutEffect\(\(\) => \{\s*\}, \[\]\);/g, ''); // in case it leaves an empty effect

// 3. Add import './index.css' at the top
if (!content.includes("import './index.css';")) {
  content = content.replace(/import React[^;]*;/, "$&\nimport './index.css';");
}

// 4. Replace classes
const replacements = {
  'bg-black': 'bg-background',
  'text-white': 'text-foreground',
  'text-white/70': 'text-muted-foreground',
  'text-white/50': 'text-muted-foreground',
  'text-white/40': 'text-muted-foreground',
  'text-zinc-300': 'text-muted-foreground',
  'text-zinc-400': 'text-muted-foreground',
  'text-zinc-500': 'text-muted-foreground',
  'bg-white/5': 'bg-muted',
  'bg-white/10': 'bg-card',
  'bg-zinc-800': 'bg-card',
  'bg-zinc-900': 'bg-muted',
  'border-white/5': 'border-border',
  'border-white/10': 'border-border',
  'border-zinc-800': 'border-border',
  'hover:bg-white/5': 'hover:bg-accent',
  'hover:bg-white/10': 'hover:bg-accent hover:text-accent-foreground',
  'hover:text-white': 'hover:text-foreground',
  'rounded-2xl': 'rounded-lg',
  'rounded-3xl': 'rounded-lg',
  'rounded-xl': 'rounded-md',
  'shadow-2xl': 'shadow-sm',
  'shadow-lg': 'shadow-sm',
  'shadow-xl': 'shadow-sm',
  'nodd-glass': 'bg-card border border-border shadow-sm',
  'backdrop-blur-md': '',
  'backdrop-blur-lg': '',
  'backdrop-blur-xl': '',
  'backdrop-blur-2xl': '',
  'backdrop-blur-3xl': '',
};

for (const [oldClass, newClass] of Object.entries(replacements)) {
  const regex = new RegExp(`(?<=[ "'\`])` + oldClass.replace(/[.*+?^${}()|[\]\\]/g, '\\$&') + `(?=[ "'\`])`, 'g');
  content = content.replace(regex, newClass);
}

// Also fix extra spaces left by empty replacements
content = content.replace(/className=(['"`])\s+/g, 'className=$1');
content = content.replace(/\s+(['"`])/g, '$1');
content = content.replace(/\s{2,}/g, ' '); // simple space cleanup (might affect some strings but generally fine for JSX classNames)

fs.writeFileSync('src/main.tsx', content);
console.log('Refactoring complete.');
