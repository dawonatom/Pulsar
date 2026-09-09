import React, { useState, useRef, useEffect } from 'react';
import { Note } from '../models/Note';
import { 
  Search, Link, Copy, CopyPlus, CornerUpRight, Trash2, 
  Lock, Unlock, Check, ChevronLeft, Type, Maximize2, Minimize2
} from 'lucide-react';
import { useApp } from '../../../app/AppContext';

interface PageMenuProps {
  note: Note;
  onUpdate: (changes: Partial<Note>) => void;
  onDelete: () => void;
  onDuplicate: () => void;
  onClose: () => void;
}

export const PageMenu: React.FC<PageMenuProps> = ({ note, onUpdate, onDelete, onDuplicate, onClose }) => {
  const { notes, moveNote } = useApp();
  const [view, setView] = useState<'main' | 'move'>('main');
  const [search, setSearch] = useState('');
  const [copiedLink, setCopiedLink] = useState(false);
  const [copiedContent, setCopiedContent] = useState(false);
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const handler = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) onClose();
    };
    const keyHandler = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    setTimeout(() => document.addEventListener('mousedown', handler), 10);
    document.addEventListener('keydown', keyHandler);
    return () => {
      document.removeEventListener('mousedown', handler);
      document.removeEventListener('keydown', keyHandler);
    };
  }, [onClose]);

  const handleCopyLink = () => {
    navigator.clipboard.writeText(`${window.location.origin}/note/${note.id}`);
    setCopiedLink(true);
    setTimeout(() => setCopiedLink(false), 2000);
  };

  const handleCopyContent = () => {
    const text = note.blocks.map(b => b.content).join('\n');
    navigator.clipboard.writeText(`${note.title}\n\n${text}`);
    setCopiedContent(true);
    setTimeout(() => setCopiedContent(false), 2000);
  };

  // Nodos para mover (excluyendo la nota actual y sus hijos para evitar ciclos)
  const getMoveTargets = () => {
    const invalidIds = new Set<string>([note.id]);
    const queue = [note.id];
    while(queue.length > 0) {
      const current = queue.shift()!;
      const children = notes.find(n => n.id === current)?.childIds || [];
      children.forEach(c => { invalidIds.add(c); queue.push(c); });
    }
    
    let targets = notes.filter(n => !invalidIds.has(n.id));
    if (search) {
      targets = targets.filter(n => n.title.toLowerCase().includes(search.toLowerCase()));
    }
    return targets;
  };

  if (view === 'move') {
    const targets = getMoveTargets();
    return (
      <div ref={ref} className="absolute z-50 top-full mt-2 right-0 w-64 bg-card border border-border rounded-lg shadow-xl overflow-hidden flex flex-col text-sm">
        <div className="flex items-center gap-2 p-2 border-b border-border">
          <button onClick={() => setView('main')} className="p-1 hover:bg-accent rounded text-muted-foreground hover:text-foreground">
            <ChevronLeft size={16} />
          </button>
          <input
            autoFocus
            type="text"
            placeholder="Search pages..."
            value={search}
            onChange={e => setSearch(e.target.value)}
            className="flex-1 bg-transparent outline-none text-foreground placeholder:text-muted-foreground/60"
          />
        </div>
        <div className="max-h-64 overflow-y-auto p-1 custom-scrollbar">
          <button
            onClick={() => { moveNote(note.id, null); onClose(); }}
            className="w-full flex items-center gap-2 px-2 py-1.5 text-left rounded-md hover:bg-accent text-foreground mb-1"
          >
            <div className="w-5 h-5 flex items-center justify-center shrink-0">🏠</div>
            <span className="truncate">Workspace (Raíz)</span>
          </button>
          {targets.map(target => (
            <button
              key={target.id}
              onClick={() => { moveNote(note.id, target.id); onClose(); }}
              className="w-full flex items-center gap-2 px-2 py-1.5 text-left rounded-md hover:bg-accent text-foreground"
            >
              <div className="w-5 h-5 flex items-center justify-center shrink-0">{target.icon}</div>
              <span className="truncate">{target.title || 'Sin título'}</span>
            </button>
          ))}
          {targets.length === 0 && <div className="p-4 text-center text-muted-foreground text-xs">No pages found</div>}
        </div>
      </div>
    );
  }

  return (
    <div ref={ref} className="absolute z-50 top-full mt-2 right-0 w-64 bg-card border border-border rounded-lg shadow-xl overflow-hidden flex flex-col text-sm py-1 select-none">
      
      {/* Font selector */}
      <div className="flex items-center justify-between p-2 mb-1">
        {(['default', 'serif', 'mono'] as const).map(font => (
          <button
            key={font}
            onClick={() => onUpdate({ fontStyle: font })}
            className={`flex flex-col items-center justify-center w-[30%] py-2 rounded-md border transition-colors ${
              (note.fontStyle || 'default') === font 
                ? 'bg-accent border-foreground/20 text-foreground' 
                : 'border-transparent text-muted-foreground hover:bg-accent/50 hover:text-foreground'
            }`}
          >
            <span className={`text-xl mb-1 ${font === 'serif' ? 'font-serif' : font === 'mono' ? 'font-mono' : 'font-sans'}`}>
              Ag
            </span>
            <span className="text-[10px] capitalize font-medium">{font}</span>
          </button>
        ))}
      </div>

      <div className="h-px bg-border my-1" />

      {/* Actions */}
      <button onClick={handleCopyLink} className="w-full flex items-center gap-3 px-3 py-1.5 hover:bg-accent text-foreground transition-colors">
        {copiedLink ? <Check size={14} className="text-green-500" /> : <Link size={14} className="text-muted-foreground" />}
        <span className="flex-1 text-left">{copiedLink ? 'Copied link' : 'Copy link'}</span>
        <span className="text-[10px] text-muted-foreground font-mono">Ctrl+L</span>
      </button>

      <button onClick={handleCopyContent} className="w-full flex items-center gap-3 px-3 py-1.5 hover:bg-accent text-foreground transition-colors">
        {copiedContent ? <Check size={14} className="text-green-500" /> : <Copy size={14} className="text-muted-foreground" />}
        <span className="flex-1 text-left">{copiedContent ? 'Copied' : 'Copy page contents'}</span>
      </button>

      <button onClick={() => { onDuplicate(); onClose(); }} className="w-full flex items-center gap-3 px-3 py-1.5 hover:bg-accent text-foreground transition-colors">
        <CopyPlus size={14} className="text-muted-foreground" />
        <span className="flex-1 text-left">Duplicate</span>
        <span className="text-[10px] text-muted-foreground font-mono">Ctrl+D</span>
      </button>

      <button onClick={() => setView('move')} className="w-full flex items-center gap-3 px-3 py-1.5 hover:bg-accent text-foreground transition-colors">
        <CornerUpRight size={14} className="text-muted-foreground" />
        <span className="flex-1 text-left">Move to</span>
      </button>

      <button onClick={() => { onDelete(); onClose(); }} className="w-full flex items-center gap-3 px-3 py-1.5 hover:bg-destructive/10 text-destructive transition-colors">
        <Trash2 size={14} />
        <span className="flex-1 text-left">Move to Trash</span>
      </button>

      <div className="h-px bg-border my-1" />

      {/* Toggles */}
      <button onClick={() => onUpdate({ smallText: !note.smallText })} className="w-full flex items-center gap-3 px-3 py-1.5 hover:bg-accent text-foreground transition-colors">
        <Type size={14} className="text-muted-foreground" />
        <span className="flex-1 text-left">Small text</span>
        <div className={`w-7 h-4 rounded-full transition-colors flex items-center px-0.5 ${note.smallText ? 'bg-blue-500' : 'bg-muted-foreground/30'}`}>
          <div className={`w-3 h-3 bg-white rounded-full transition-transform ${note.smallText ? 'translate-x-3' : 'translate-x-0'}`} />
        </div>
      </button>

      <button onClick={() => onUpdate({ fullWidth: !note.fullWidth })} className="w-full flex items-center gap-3 px-3 py-1.5 hover:bg-accent text-foreground transition-colors">
        {note.fullWidth ? <Minimize2 size={14} className="text-muted-foreground" /> : <Maximize2 size={14} className="text-muted-foreground" />}
        <span className="flex-1 text-left">Full width</span>
        <div className={`w-7 h-4 rounded-full transition-colors flex items-center px-0.5 ${note.fullWidth ? 'bg-blue-500' : 'bg-muted-foreground/30'}`}>
          <div className={`w-3 h-3 bg-white rounded-full transition-transform ${note.fullWidth ? 'translate-x-3' : 'translate-x-0'}`} />
        </div>
      </button>

      <div className="h-px bg-border my-1" />

      <button onClick={() => onUpdate({ locked: !note.locked })} className="w-full flex items-center gap-3 px-3 py-1.5 hover:bg-accent text-foreground transition-colors">
        {note.locked ? <Lock size={14} className="text-muted-foreground" /> : <Unlock size={14} className="text-muted-foreground" />}
        <span className="flex-1 text-left">Lock page</span>
        <div className={`w-7 h-4 rounded-full transition-colors flex items-center px-0.5 ${note.locked ? 'bg-blue-500' : 'bg-muted-foreground/30'}`}>
          <div className={`w-3 h-3 bg-white rounded-full transition-transform ${note.locked ? 'translate-x-3' : 'translate-x-0'}`} />
        </div>
      </button>

    </div>
  );
};
