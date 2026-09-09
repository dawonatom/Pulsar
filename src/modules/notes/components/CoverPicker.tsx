import React, { useState, useRef, useEffect } from 'react';
import { Upload, Link as LinkIcon, Image as ImageIcon, X } from 'lucide-react';

interface CoverPickerProps {
  onSelect: (url: string) => void;
  onRemove: () => void;
  onClose: () => void;
  hasCover: boolean;
  align?: 'left' | 'right';
}

const GRADIENTS = [
  'linear-gradient(to right, #ff7e5f, #feb47b)',
  'linear-gradient(to right, #00c6ff, #0072ff)',
  'linear-gradient(to right, #f85032, #e73827)',
  'linear-gradient(to right, #4facfe, #00f2fe)',
  'linear-gradient(to right, #43e97b, #38f9d7)',
  'linear-gradient(to right, #fa709a, #fee140)',
  'linear-gradient(to right, #f6d365, #fda085)',
  'linear-gradient(to right, #c3cfe2, #c3cfe2)',
  'linear-gradient(to right, #8a2387, #e94057, #f27121)',
  'linear-gradient(to bottom right, #111, #333)',
];

const TEXTURES = [
  'https://images.unsplash.com/photo-1550684848-fac1c5b4e853?w=1500&q=80',
  'https://images.unsplash.com/photo-1579546929518-9e396f3cc809?w=1500&q=80',
  'https://images.unsplash.com/photo-1557672172-298e090bd0f1?w=1500&q=80',
  'https://images.unsplash.com/photo-1558591710-4b4a1ae0f04d?w=1500&q=80',
  'https://images.unsplash.com/photo-1618005182384-a83a8bd57fbe?w=1500&q=80',
  'https://images.unsplash.com/photo-1604076913837-52ab5629fba9?w=1500&q=80',
];

type Tab = 'gallery' | 'upload' | 'link' | 'unsplash';

export const CoverPicker: React.FC<CoverPickerProps> = ({ onSelect, onRemove, onClose, hasCover, align = 'right' }) => {
  const [activeTab, setActiveTab] = useState<Tab>('gallery');
  const [linkInput, setLinkInput] = useState('');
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

  const handleFileUpload = (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    
    // Comprimir la imagen antes de guardarla para no saturar el localStorage
    const url = URL.createObjectURL(file);
    const img = new Image();
    img.onload = () => {
      const canvas = document.createElement('canvas');
      let width = img.width;
      let height = img.height;
      
      const MAX_WIDTH = 1200; // Suficiente para un banner
      if (width > MAX_WIDTH) {
        height = Math.round(height * (MAX_WIDTH / width));
        width = MAX_WIDTH;
      }
      
      canvas.width = width;
      canvas.height = height;
      const ctx = canvas.getContext('2d');
      if (ctx) {
        ctx.drawImage(img, 0, 0, width, height);
        // Comprimir a JPEG con calidad 80% (reduce enormemente el tamaño base64)
        const compressedBase64 = canvas.toDataURL('image/jpeg', 0.8);
        onSelect(compressedBase64);
        onClose();
      }
      URL.revokeObjectURL(url);
    };
    img.src = url;
  };

  const handleLinkSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (linkInput.trim()) {
      onSelect(linkInput.trim());
      onClose();
    }
  };

  return (
    <div
      ref={ref}
      className="absolute z-50 top-full mt-2 w-[480px] bg-card border border-border rounded-lg shadow-xl overflow-hidden flex flex-col"
      style={align === 'left' ? { left: 0 } : { right: 0 }}
    >
      {/* Tabs */}
      <div className="flex items-center px-4 pt-2 border-b border-border/50 text-sm overflow-x-auto no-scrollbar">
        {[
          { id: 'gallery', label: 'Gallery' },
          { id: 'upload', label: 'Upload' },
          { id: 'link', label: 'Link' },
          { id: 'unsplash', label: 'Unsplash' },
        ].map((tab) => (
          <button
            key={tab.id}
            onClick={() => setActiveTab(tab.id as Tab)}
            className={`px-3 py-2 font-medium border-b-2 transition-colors whitespace-nowrap ${
              activeTab === tab.id
                ? 'border-foreground text-foreground'
                : 'border-transparent text-muted-foreground hover:text-foreground'
            }`}
          >
            {tab.label}
          </button>
        ))}
        <div className="flex-1" />
        {hasCover && (
          <button
            onClick={() => { onRemove(); onClose(); }}
            className="px-3 py-2 text-muted-foreground hover:text-destructive transition-colors font-medium whitespace-nowrap"
          >
            Remove
          </button>
        )}
      </div>

      {/* Content */}
      <div className="p-4 max-h-[360px] overflow-y-auto custom-scrollbar">
        {activeTab === 'gallery' && (
          <div className="space-y-6">
            <div>
              <div className="text-xs font-medium text-muted-foreground mb-3">Color & Gradient</div>
              <div className="grid grid-cols-4 gap-2">
                {GRADIENTS.map((grad, i) => (
                  <button
                    key={i}
                    onClick={() => { onSelect(grad); onClose(); }}
                    className="h-16 rounded-md w-full border border-border hover:ring-2 ring-ring ring-offset-1 ring-offset-background transition-all"
                    style={{ background: grad }}
                  />
                ))}
              </div>
            </div>
            <div>
              <div className="text-xs font-medium text-muted-foreground mb-3">Texturelabs</div>
              <div className="grid grid-cols-4 gap-2">
                {TEXTURES.map((url, i) => (
                  <button
                    key={i}
                    onClick={() => { onSelect(url); onClose(); }}
                    className="h-16 rounded-md w-full border border-border hover:ring-2 ring-ring ring-offset-1 ring-offset-background transition-all bg-cover bg-center"
                    style={{ backgroundImage: `url(${url})` }}
                  />
                ))}
              </div>
            </div>
          </div>
        )}

        {activeTab === 'upload' && (
          <div className="py-6 px-4">
            <label className="w-full flex flex-col items-center justify-center border border-border rounded-lg bg-muted/30 hover:bg-muted/50 transition-colors cursor-pointer py-10 group">
              <input type="file" accept="image/*" className="hidden" onChange={handleFileUpload} />
              <Upload size={24} className="text-muted-foreground group-hover:text-foreground transition-colors mb-2" />
              <div className="font-medium text-sm text-foreground">Upload file</div>
              <div className="text-xs text-muted-foreground mt-2">Images wider than 1500 pixels work best.</div>
            </label>
          </div>
        )}

        {activeTab === 'link' && (
          <div className="py-4">
            <form onSubmit={handleLinkSubmit} className="space-y-3">
              <input
                autoFocus
                type="url"
                placeholder="Paste an image link..."
                value={linkInput}
                onChange={(e) => setLinkInput(e.target.value)}
                className="w-full h-9 px-3 bg-muted/50 border border-border rounded-md text-sm outline-none focus:border-ring text-foreground placeholder:text-muted-foreground"
              />
              <button
                type="submit"
                disabled={!linkInput.trim()}
                className="w-full h-9 bg-foreground text-background font-medium rounded-md text-sm disabled:opacity-50 transition-opacity hover:bg-foreground/90"
              >
                Submit
              </button>
              <div className="text-center text-xs text-muted-foreground mt-2">Works with any image from the web.</div>
            </form>
          </div>
        )}

        {activeTab === 'unsplash' && (
          <div className="py-8 text-center text-muted-foreground">
            <ImageIcon size={32} className="mx-auto mb-3 opacity-30" />
            <div className="text-sm font-medium text-foreground">Unsplash Integration</div>
            <p className="text-xs mt-1">Random high-quality images</p>
            <button
              onClick={() => { onSelect(`https://picsum.photos/seed/${Math.random()}/1500/500`); onClose(); }}
              className="mt-4 px-4 py-2 bg-accent text-foreground text-sm font-medium rounded-md hover:bg-accent/80 transition-colors"
            >
              Get a random image
            </button>
          </div>
        )}
      </div>
    </div>
  );
};
