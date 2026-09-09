import React, { useState, useCallback } from 'react';
import { Note, Block } from '../models/Note';
import { BlockNoteEditor } from '../components/BlockNoteEditor';
import { IconPicker } from '../components/IconPicker';
import { CoverPicker } from '../components/CoverPicker';
import { PageMenu } from '../components/PageMenu';
import { ChevronRight, Star, StarOff, MoreHorizontal, Trash2, Plus, ArrowLeft, Image as ImageIcon, Check, Lock } from 'lucide-react';
import { useApp } from '../../../app/AppContext';

interface NoteViewProps {
  note: Note;
  breadcrumb: Note[];
  onUpdate: (id: string, changes: Partial<Note>) => void;
  onDelete: (id: string) => void;
  onToggleFavorite: (id: string) => void;
  onSelectNote: (id: string) => void;
  onCreateChild: (parentId: string) => string;
  onBack: () => void;
  onGoHome: () => void;
}

export const NoteView: React.FC<NoteViewProps> = ({
  note,
  breadcrumb,
  onUpdate,
  onDelete,
  onToggleFavorite,
  onSelectNote,
  onCreateChild,
  onBack,
  onGoHome,
}) => {
  const { duplicateNote, navigateToNote } = useApp();
  const [showIconPicker, setShowIconPicker] = useState(false);
  const [showCoverPicker, setShowCoverPicker] = useState(false);
  const [showMenu, setShowMenu] = useState(false);
  const [isRepositioning, setIsRepositioning] = useState(false);
  const [tempPos, setTempPos] = useState<number | null>(null);
  const [tempZoom, setTempZoom] = useState<number | null>(null);
  const [tempHeight, setTempHeight] = useState<number | null>(null);

  // Resetear estados temporales al cambiar de nota
  React.useEffect(() => {
    setTempPos(null);
    setTempZoom(null);
    setTempHeight(null);
    setIsRepositioning(false);
    setShowCoverPicker(false);
  }, [note.id]);

  const handleTitleChange = useCallback((e: React.ChangeEvent<HTMLTextAreaElement>) => {
    onUpdate(note.id, { title: e.target.value });
    e.target.style.height = 'auto';
    e.target.style.height = e.target.scrollHeight + 'px';
  }, [note.id, onUpdate]);

  const handleContentChange = useCallback((blockNoteContent: any[]) => {
    onUpdate(note.id, { blockNoteContent });
  }, [note.id, onUpdate]);

  const handleCreateChild = () => {
    const newId = onCreateChild(note.id);
    onSelectNote(newId);
  };

  const handleRepositionStart = (e: React.MouseEvent) => {
    e.preventDefault();
    setIsRepositioning(true);
    const startY = e.clientY;
    const startPos = tempPos !== null ? tempPos : (note.coverPosition ?? 50);
    
    const handleMove = (ev: MouseEvent) => {
      const deltaY = ev.clientY - startY;
      // 0.3 es un factor de velocidad. Ajustable.
      const newPos = Math.max(0, Math.min(100, startPos - (deltaY * 0.3))); 
      setTempPos(newPos);
    };
    
    const handleUp = () => {
      window.removeEventListener('mousemove', handleMove);
      window.removeEventListener('mouseup', handleUp);
      setTempPos(latestPos => {
        if (latestPos !== null) {
          onUpdate(note.id, { coverPosition: latestPos });
        }
        return latestPos;
      });
    };
    
    window.addEventListener('mousemove', handleMove);
    window.addEventListener('mouseup', handleUp);
  };

  const saveReposition = () => {
    const changes: Partial<Note> = {};
    if (tempPos !== null) changes.coverPosition = tempPos;
    if (tempZoom !== null) changes.coverZoom = tempZoom;
    if (tempHeight !== null) changes.coverHeight = tempHeight;
    
    if (Object.keys(changes).length > 0) {
      onUpdate(note.id, changes);
    }
    
    setIsRepositioning(false);
    setTempPos(null);
    setTempZoom(null);
    setTempHeight(null);
  };

  const handleWheel = (e: React.WheelEvent) => {
    if (!isRepositioning) return;
    const startZoom = tempZoom !== null ? tempZoom : (note.coverZoom ?? 1);
    // deltaY < 0 (scroll up) -> zoom in. deltaY > 0 -> zoom out.
    const newZoom = Math.max(1, Math.min(5, startZoom - e.deltaY * 0.002));
    setTempZoom(newZoom);
    onUpdate(note.id, { coverZoom: newZoom });
  };

  const handleHeightResizeStart = (e: React.MouseEvent) => {
    e.preventDefault();
    e.stopPropagation();
    setIsRepositioning(true);
    const startY = e.clientY;
    const startHeight = tempHeight !== null ? tempHeight : (note.coverHeight ?? 256);
    
    const handleMove = (ev: MouseEvent) => {
      const deltaY = ev.clientY - startY;
      // Relación 1 a 1 para que el borde siga exactamente al ratón
      const newHeight = Math.max(100, Math.min(3000, startHeight + deltaY));
      setTempHeight(newHeight);
    };
    
    const handleUp = () => {
      window.removeEventListener('mousemove', handleMove);
      window.removeEventListener('mouseup', handleUp);
      setTempHeight(latestHeight => {
        if (latestHeight !== null) {
          onUpdate(note.id, { coverHeight: latestHeight });
        }
        return latestHeight;
      });
    };
    
    window.addEventListener('mousemove', handleMove);
    window.addEventListener('mouseup', handleUp);
  };

  const currentCoverPos = tempPos !== null ? tempPos : (note.coverPosition ?? 50);
  const currentCoverZoom = tempZoom !== null ? tempZoom : (note.coverZoom ?? 1);
  const currentCoverHeight = tempHeight !== null ? tempHeight : (note.coverHeight ?? 256);

  return (
    <div className="flex-1 flex flex-col min-w-0 h-full overflow-y-auto">
      {/* Breadcrumb / top bar */}
      <div className="sticky top-0 z-10 bg-background/80 backdrop-blur-sm border-b border-border px-8 py-2 flex items-center gap-2 text-xs text-muted-foreground shrink-0">
        {breadcrumb.length > 0 ? (
          <>
            <button
              className="hover:text-foreground transition-colors flex items-center gap-1"
              onClick={onGoHome}
            >
              <ArrowLeft size={12} />
              Inicio
            </button>
            {breadcrumb.map((b, i) => (
              <React.Fragment key={b.id}>
                <ChevronRight size={12} className="text-muted-foreground/40" />
                <button
                  className={`hover:text-foreground transition-colors ${i === breadcrumb.length - 1 ? 'text-foreground font-medium' : ''}`}
                  onClick={() => i < breadcrumb.length - 1 && onSelectNote(b.id)}
                >
                  {b.icon} {b.title}
                </button>
              </React.Fragment>
            ))}
          </>
        ) : (
          <span className="font-medium text-foreground">{note.icon} {note.title}</span>
        )}

        {/* Right actions */}
        <div className="ml-auto flex items-center gap-1">
          <button
            className="p-1.5 rounded-md hover:bg-accent transition-colors text-muted-foreground hover:text-foreground"
            onClick={() => onToggleFavorite(note.id)}
            title={note.isFavorite ? 'Quitar de favoritos' : 'Agregar a favoritos'}
          >
            {note.isFavorite
              ? <Star size={14} className="fill-amber-400 text-amber-400" />
              : <Star size={14} />
            }
          </button>
          <button
            className="p-1.5 rounded-md hover:bg-accent transition-colors text-muted-foreground hover:text-foreground"
            onClick={handleCreateChild}
            title="Nueva sub-página"
          >
            <Plus size={14} />
          </button>
          <div className="relative">
            <button
              className="p-1.5 rounded-md hover:bg-accent transition-colors text-muted-foreground hover:text-foreground"
              onClick={() => setShowMenu(v => !v)}
            >
              <MoreHorizontal size={14} />
            </button>
            {showMenu && (
              <PageMenu
                note={note}
                onUpdate={(changes) => onUpdate(note.id, changes)}
                onDelete={() => { onDelete(note.id); onBack(); }}
                onDuplicate={() => {
                  const newId = duplicateNote(note.id);
                  if (newId) navigateToNote(newId);
                }}
                onClose={() => setShowMenu(false)}
              />
            )}
          </div>
        </div>
      </div>

      {/* Cover Image */}
      {note.cover && (
        <div 
          key={note.id}
          className="relative w-full group/cover bg-transparent shrink-0"
          onMouseDown={isRepositioning ? handleRepositionStart : undefined}
          onWheel={handleWheel}
          style={{ 
            height: `${currentCoverHeight}px`,
            cursor: isRepositioning ? 'grab' : 'default' 
          }}
        >
          {/* Inner container con overflow-hidden para la imagen escalada */}
          <div className="absolute inset-0 overflow-hidden pointer-events-none">
            <div 
              className="w-full h-full origin-center"
              style={{
                background: note.cover.startsWith('linear-gradient') ? note.cover : `url(${note.cover})`,
                backgroundSize: 'cover',
                backgroundPosition: `50% ${currentCoverPos}%`,
                backgroundRepeat: 'no-repeat',
                transform: `scale(${currentCoverZoom})`
              }}
            />
          </div>
          
          {/* Overlay gradient para mejor lectura de botones si hace falta */}
          <div className="absolute inset-0 bg-black/10 opacity-0 group-hover/cover:opacity-100 transition-opacity pointer-events-none" />

          {/* Botones de acción del cover */}
          <div className={`absolute bottom-4 right-8 z-50 flex items-center gap-2 ${isRepositioning || showCoverPicker ? 'opacity-100' : 'opacity-0 group-hover/cover:opacity-100'} transition-opacity`}>
            {isRepositioning ? (
              <button 
                onClick={saveReposition}
                className="h-7 px-3 bg-foreground text-background text-xs font-medium rounded-md hover:bg-foreground/90 transition-colors shadow-sm flex items-center gap-1.5"
              >
                <Check size={14} /> Save position
              </button>
            ) : (
              <>
                <div className="relative">
                  <button 
                    onClick={() => setShowCoverPicker(v => !v)}
                    className="h-7 px-3 bg-background/80 backdrop-blur-sm border border-border/50 text-foreground text-xs font-medium rounded-md hover:bg-background transition-colors shadow-sm"
                  >
                    Change cover
                  </button>
                  {showCoverPicker && (
                    <CoverPicker
                      hasCover={true}
                      align="right"
                      onSelect={(url) => { setTempPos(null); setTempZoom(null); setTempHeight(null); onUpdate(note.id, { cover: url, coverPosition: 50, coverZoom: 1 }); }}
                      onRemove={() => { setTempPos(null); setTempZoom(null); setTempHeight(null); onUpdate(note.id, { cover: undefined, coverPosition: 50, coverZoom: 1, coverHeight: 256 }); }}
                      onClose={() => setShowCoverPicker(false)}
                    />
                  )}
                </div>
                {!note.cover.startsWith('linear-gradient') && (
                  <button 
                    onClick={() => setIsRepositioning(true)}
                    className="h-7 px-3 bg-background/80 backdrop-blur-sm border border-border/50 text-foreground text-xs font-medium rounded-md hover:bg-background transition-colors shadow-sm"
                  >
                    Reposition
                  </button>
                )}
              </>
            )}
          </div>

          {/* Handle de resize vertical (solo se muestra al hacer clic en Reposition) */}
          {isRepositioning && (
            <div 
              className="absolute bottom-0 left-0 right-0 h-4 bg-foreground/20 hover:bg-foreground/40 cursor-ns-resize transition-all z-20 flex justify-center items-center group/handle"
              onMouseDown={handleHeightResizeStart}
            >
              <div className="w-16 h-1.5 bg-white/70 rounded-full group-hover/handle:bg-white group-hover/handle:w-20 transition-all shadow-sm" />
            </div>
          )}

          {/* Instrucciones durante reposition */}
          {isRepositioning && (
            <div className="absolute inset-0 flex flex-col items-center justify-center pointer-events-none text-white/90 drop-shadow-md font-medium text-sm">
              <span>Arrastra la imagen para reubicar</span>
              <span className="text-xs opacity-75 mt-1">Scroll para zoom • Arrastra el borde inferior para ajustar altura</span>
            </div>
          )}
        </div>
      )}

      {/* Page content */}
      <div 
        className={`mx-auto w-full px-16 ${note.cover ? 'pb-12' : 'py-12'} space-y-4 ${
          note.fullWidth ? 'max-w-full' : 'max-w-3xl'
        } ${
          note.fontStyle === 'serif' ? 'font-serif' : note.fontStyle === 'mono' ? 'font-mono' : 'font-sans'
        } ${
          note.smallText ? 'text-sm' : 'text-base'
        }`}
      >
        
        {/* Banner de locked */}
        {note.locked && (
          <div className="flex items-center gap-2 px-3 py-2 bg-muted/50 text-muted-foreground text-xs font-medium rounded-md mb-4 w-fit">
            <Lock size={12} /> Page is locked
          </div>
        )}

        {/* Controls row: Add Icon / Add Cover */}
        <div className={`flex items-center gap-4 text-sm font-medium text-muted-foreground transition-opacity ${note.cover ? 'mt-4' : ''} ${note.locked ? 'hidden' : 'opacity-0 hover:opacity-100'}`} style={{ opacity: (!note.icon || !note.cover) ? undefined : 0 }}>
          {!note.cover && (
            <div className="relative">
              <button 
                className="flex items-center gap-1.5 hover:bg-accent px-2 py-1 rounded-md transition-colors"
                onClick={() => setShowCoverPicker(v => !v)}
              >
                <ImageIcon size={14} /> Add cover
              </button>
              {showCoverPicker && (
                <CoverPicker
                  hasCover={false}
                  align="left"
                  onSelect={(url) => { setTempPos(null); setTempZoom(null); setTempHeight(null); onUpdate(note.id, { cover: url, coverPosition: 50, coverZoom: 1 }); }}
                  onRemove={() => { setTempPos(null); setTempZoom(null); setTempHeight(null); onUpdate(note.id, { cover: undefined, coverPosition: 50, coverZoom: 1, coverHeight: 256 }); }}
                  onClose={() => setShowCoverPicker(false)}
                />
              )}
            </div>
          )}
        </div>

        {/* Icon */}
        <div className={`relative w-fit ${note.cover ? '-mt-20 z-10' : ''}`}>
          <button
            className={`text-5xl transition-opacity leading-none ${note.locked ? 'cursor-default' : 'hover:opacity-80'}`}
            onClick={() => !note.locked && setShowIconPicker(v => !v)}
            title={note.locked ? undefined : "Cambiar ícono"}
          >
            {note.icon}
          </button>
          {showIconPicker && (
            <IconPicker
              currentIcon={note.icon}
              onSelect={icon => onUpdate(note.id, { icon })}
              onClose={() => setShowIconPicker(false)}
            />
          )}
        </div>

        {/* Title */}
        <textarea
          value={note.title}
          onChange={handleTitleChange}
          readOnly={note.locked}
          placeholder="Sin título"
          rows={1}
          className={`w-full bg-transparent outline-none text-foreground font-bold tracking-tight resize-none placeholder:text-muted-foreground/30 leading-tight overflow-hidden ${note.smallText ? 'text-3xl' : 'text-4xl'}`}
          style={{ minHeight: '1.2em' }}
          onFocus={e => {
            e.target.style.height = 'auto';
            e.target.style.height = e.target.scrollHeight + 'px';
          }}
        />

        {/* Block Editor */}
        <div className={`pt-2 ${note.locked ? 'pointer-events-none opacity-90' : ''}`}>
          <BlockNoteEditor
            content={note.blockNoteContent}
            onChange={handleContentChange}
          />
        </div>

        {/* Sub-pages */}
        {note.childIds.length > 0 && (
          <div className="pt-6 border-t border-border">
            <div className="text-xs font-semibold text-muted-foreground uppercase tracking-wider mb-3">
              Sub-páginas
            </div>
            <div className="grid grid-cols-1 sm:grid-cols-2 gap-2">
              {note.childIds.map(cid => (
                <SubPageCard
                  key={cid}
                  noteId={cid}
                  onSelect={onSelectNote}
                />
              ))}
            </div>
          </div>
        )}
      </div>
    </div>
  );
};

// Small card shown at bottom of page for sub-pages
const SubPageCard: React.FC<{ noteId: string; onSelect: (id: string) => void }> = ({ noteId, onSelect }) => {
  // We don't have access to note data here directly — we'll render a placeholder
  // that will be hydrated by the parent via context
  return (
    <button
      onClick={() => onSelect(noteId)}
      className="flex items-center gap-2 px-4 py-3 bg-card border border-border rounded-lg hover:bg-accent transition-colors text-sm text-left group"
    >
      <span className="text-lg">📄</span>
      <span className="text-muted-foreground group-hover:text-foreground transition-colors text-xs font-medium truncate">
        {noteId}
      </span>
      <ChevronRight size={14} className="ml-auto text-muted-foreground opacity-0 group-hover:opacity-100 transition-opacity" />
    </button>
  );
};
