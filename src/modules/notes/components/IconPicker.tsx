import React, { useState, useRef, useEffect } from 'react';

const EMOJI_GROUPS = [
  {
    label: 'Recientes',
    emojis: ['📄', '🚀', '📝', '✅', '💡', '🗂️', '🎯', '🔥', '⭐', '📌'],
  },
  {
    label: 'Objetos',
    emojis: ['📁', '📂', '📋', '📊', '📈', '📉', '🗒️', '📓', '📔', '📒', '📃', '📑', '🗃️', '🗄️', '🗑️', '🔒', '🔓', '🔑', '🔐', '🔨', '⚙️', '🔧', '🔩', '💻', '🖥️', '🖨️', '⌨️', '🖱️', '📱', '📡'],
  },
  {
    label: 'Símbolos',
    emojis: ['✅', '❌', '⚠️', '💬', '💭', '🗨️', '📣', '🔔', '🔕', '💡', '🔦', '🕯️', '🏷️', '🎫', '🎟️', '📌', '📍', '🗺️', '🧭', '⭐', '🌟', '✨', '💫', '🎉', '🎊', '🎈', '🎯', '🏆', '🥇'],
  },
  {
    label: 'Naturaleza',
    emojis: ['🌱', '🌿', '🍃', '🌳', '🌲', '🌵', '🌺', '🌸', '🌼', '🌻', '🌞', '🌝', '🌙', '⭐', '🌈', '⚡', '🔥', '❄️', '🌊', '🌪️'],
  },
  {
    label: 'Personas',
    emojis: ['👤', '👥', '🧑', '👩', '👨', '🧑‍💻', '👩‍💻', '👨‍💻', '🧑‍🎨', '👩‍🎨', '🤝', '👋', '💪', '🧠', '👀', '❤️', '💙', '💚', '💛', '🧡'],
  },
];

interface IconPickerProps {
  currentIcon: string;
  onSelect: (icon: string) => void;
  onClose: () => void;
}

export const IconPicker: React.FC<IconPickerProps> = ({ currentIcon, onSelect, onClose }) => {
  const [search, setSearch] = useState('');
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

  const allEmojis = EMOJI_GROUPS.flatMap(g => g.emojis);
  const filtered = search
    ? allEmojis.filter(e => e.includes(search))
    : null;

  return (
    <div
      ref={ref}
      className="absolute z-50 top-full left-0 mt-1 w-72 bg-card border border-border rounded-lg shadow-xl overflow-hidden"
    >
      <div className="p-2 border-b border-border">
        <input
          autoFocus
          type="text"
          placeholder="Buscar emoji..."
          value={search}
          onChange={e => setSearch(e.target.value)}
          className="w-full h-7 px-2 bg-muted text-sm rounded-md outline-none border border-transparent focus:border-border text-foreground placeholder:text-muted-foreground"
        />
      </div>
      <div className="overflow-y-auto max-h-56 p-2 space-y-3">
        {filtered ? (
          <div className="flex flex-wrap gap-0.5">
            {filtered.map((emoji, i) => (
              <button
                key={i}
                onClick={() => { onSelect(emoji); onClose(); }}
                className={`w-8 h-8 flex items-center justify-center text-lg rounded hover:bg-accent transition-colors ${currentIcon === emoji ? 'bg-accent' : ''}`}
              >
                {emoji}
              </button>
            ))}
          </div>
        ) : (
          EMOJI_GROUPS.map(group => (
            <div key={group.label}>
              <div className="text-[10px] font-semibold text-muted-foreground uppercase tracking-wider px-1 mb-1">
                {group.label}
              </div>
              <div className="flex flex-wrap gap-0.5">
                {group.emojis.map((emoji, i) => (
                  <button
                    key={i}
                    onClick={() => { onSelect(emoji); onClose(); }}
                    className={`w-8 h-8 flex items-center justify-center text-lg rounded hover:bg-accent transition-colors ${currentIcon === emoji ? 'bg-accent' : ''}`}
                  >
                    {emoji}
                  </button>
                ))}
              </div>
            </div>
          ))
        )}
      </div>
    </div>
  );
};
