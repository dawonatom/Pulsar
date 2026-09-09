import { mergeAttributes, Node } from '@tiptap/core';
import { ReactNodeViewRenderer, NodeViewWrapper, NodeViewProps } from '@tiptap/react';
import React, { useRef, useState, useEffect } from 'react';
import { Maximize2, Image as ImageIcon, Upload } from 'lucide-react';

const ResizableImageComponent: React.FC<NodeViewProps> = ({ node, updateAttributes, selected }) => {
  const containerRef = useRef<HTMLDivElement>(null);
  const fileInputRef = useRef<HTMLInputElement>(null);
  const [isResizing, setIsResizing] = useState(false);

  const handleFileUpload = (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;

    const reader = new FileReader();
    reader.onload = (event) => {
      if (event.target?.result) {
        updateAttributes({ src: event.target.result as string });
      }
    };
    reader.readAsDataURL(file);
  };

  const startResize = (e: React.PointerEvent) => {
    e.preventDefault();
    e.stopPropagation();
    setIsResizing(true);
    
    const container = containerRef.current;
    if (!container) return;

    const startX = e.clientX;
    const startW = container.offsetWidth;
    const parentW = container.parentElement?.offsetWidth || 1000;

    (e.target as HTMLElement).setPointerCapture(e.pointerId);

    let animationFrameId: number;
    let latestWidth = startW;

    const onPointerMove = (moveEvent: PointerEvent) => {
      const deltaX = moveEvent.clientX - startX;
      latestWidth = Math.max(100, Math.min(startW + deltaX, parentW));
      
      if (animationFrameId) cancelAnimationFrame(animationFrameId);
      animationFrameId = requestAnimationFrame(() => {
        container.style.width = `${latestWidth}px`;
      });
    };

    const onPointerUp = (upEvent: PointerEvent) => {
      (upEvent.target as HTMLElement).releasePointerCapture(upEvent.pointerId);
      window.removeEventListener('pointermove', onPointerMove);
      window.removeEventListener('pointerup', onPointerUp);
      setIsResizing(false);
      
      if (animationFrameId) cancelAnimationFrame(animationFrameId);
      updateAttributes({ width: `${latestWidth}px` });
    };

    window.addEventListener('pointermove', onPointerMove);
    window.addEventListener('pointerup', onPointerUp);
  };

  if (!node.attrs.src) {
    return (
      <NodeViewWrapper className={`relative py-4 ${selected ? 'ProseMirror-selectednode' : ''}`}>
        <div 
          onClick={() => fileInputRef.current?.click()}
          className="w-full h-32 border-2 border-dashed border-border rounded-lg bg-accent/20 hover:bg-accent/40 transition-colors flex flex-col items-center justify-center cursor-pointer group"
        >
          <div className="p-3 bg-background rounded-full shadow-sm mb-2 group-hover:scale-110 transition-transform text-primary">
            <ImageIcon size={24} />
          </div>
          <span className="text-sm font-medium text-muted-foreground">Añadir una imagen</span>
          <span className="text-xs text-muted-foreground/70 mt-1">Haz clic para subir un archivo</span>
          <input 
            type="file" 
            ref={fileInputRef} 
            className="hidden" 
            accept="image/*" 
            onChange={handleFileUpload} 
          />
        </div>
      </NodeViewWrapper>
    );
  }

  return (
    <NodeViewWrapper as="div" className={`relative flex justify-center py-2 ${selected ? 'ProseMirror-selectednode' : ''}`}>
      <div 
        ref={containerRef}
        className="relative group/img" 
        style={{ width: node.attrs.width || '100%' }}
      >
        <img 
          src={node.attrs.src} 
          alt={node.attrs.alt} 
          className="w-full h-auto rounded-lg shadow-sm border border-border/50 block"
          style={{ objectFit: 'contain' }}
        />
        
        {/* Resize Handle - Right Edge */}
        <div
          onPointerDown={startResize}
          className="absolute top-0 right-0 w-3 h-full cursor-ew-resize opacity-0 group-hover/img:opacity-100 transition-opacity flex items-center justify-center z-10"
        >
          <div className="w-1 h-10 rounded-full bg-primary/60 hover:bg-primary transition-colors" />
        </div>

        {/* Resize Handle - Corner */}
        <div
          onPointerDown={startResize}
          className="absolute bottom-0 right-0 w-6 h-6 cursor-nwse-resize opacity-0 group-hover/img:opacity-100 transition-opacity flex items-end justify-end pb-1 pr-1 z-10 text-primary/80 hover:text-primary"
        >
          <Maximize2 size={14} />
        </div>
      </div>
    </NodeViewWrapper>
  );
};

export const ResizableImageExtension = Node.create({
  name: 'resizableImage',
  group: 'block',
  atom: true,

  addAttributes() {
    return {
      src: { default: null },
      alt: { default: null },
      width: { default: '100%' },
    };
  },

  parseHTML() {
    return [{ tag: 'img[src]' }];
  },

  renderHTML({ HTMLAttributes }) {
    return ['img', mergeAttributes(HTMLAttributes)];
  },

  addNodeView() {
    return ReactNodeViewRenderer(ResizableImageComponent);
  },
});
