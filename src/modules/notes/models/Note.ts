// ============================================================
// Note — Tipos de datos del módulo de notas
// ============================================================
import { JSONContent } from '@tiptap/react';

export type BlockType =
  | 'text'
  | 'h1'
  | 'h2'
  | 'h3'
  | 'bullet'
  | 'numbered'
  | 'todo'
  | 'code'
  | 'quote'
  | 'divider'
  | 'image';

export interface Block {
  id: string;
  type: BlockType;
  content: string;
  checked?: boolean; // solo para 'todo'
  indent?: number;   // nivel de indentación (0-3)
  url?: string;            // URL o base64 para bloques tipo 'image'
  columnGroupId?: string;  // ID de la fila de sección multi-columna
  columnId?: string;       // ID de la columna específica dentro de la sección
  imageWidth?: number;     // Ancho de la imagen en píxeles definido por el usuario
  imageHeight?: number;    // Alto de la imagen en píxeles definido por el usuario
  imageFit?: 'contain' | 'cover' | 'fill'; // Modo de ajuste de la imagen
}

export interface Note {
  id: string;
  title: string;
  icon: string;        // emoji o string de ícono
  cover?: string;      // URL o base64 de la imagen de portada
  coverPosition?: number; // 0 a 100 para background-position-y
  coverZoom?: number;     // Escala de zoom (ej. 1, 1.5, 2)
  coverHeight?: number;   // Altura en píxeles del banner
  fontStyle?: 'default' | 'serif' | 'mono';
  smallText?: boolean;
  fullWidth?: boolean;
  locked?: boolean;
  parentId: string | null;
  childIds: string[];  // IDs de notas hijas en orden
  blocks?: Block[];    // (Legado) Formato antiguo de bloques planos
  content?: JSONContent; // (Tiptap Custom) AST de Tiptap
  blockNoteContent?: any[]; // (BlockNote) Arreglo de bloques PartialBlock[]
  columnWidths?: Record<string, number[]>; // sectionId -> array de proporciones (ej. [60, 40])
  isFavorite: boolean;
  isExpanded: boolean; // estado del árbol en sidebar
  createdAt: number;
  updatedAt: number;
}

// Crea una nota vacía con valores por defecto
export function createNote(parentId: string | null = null, id: string): Note {
  return {
    id,
    title: 'Sin título',
    icon: '📄',
    parentId,
    childIds: [],
    content: {
      type: 'doc',
      content: [{ type: 'paragraph' }]
    },
    isFavorite: false,
    isExpanded: false,
    createdAt: Date.now(),
    updatedAt: Date.now(),
  };
}

// Crea un bloque vacío
export function createBlock(id: string, type: BlockType = 'text'): Block {
  return { id, type, content: '', checked: false, indent: 0 };
}

// Metadatos de cada tipo de bloque para el menú de comandos
export const BLOCK_TYPE_META: Record<
  BlockType,
  { label: string; description: string; shortcut: string }
> = {
  text:     { label: 'Texto',           description: 'Párrafo normal',           shortcut: 'p'    },
  h1:       { label: 'Encabezado 1',    description: 'Título grande',            shortcut: 'h1'   },
  h2:       { label: 'Encabezado 2',    description: 'Título mediano',           shortcut: 'h2'   },
  h3:       { label: 'Encabezado 3',    description: 'Título pequeño',           shortcut: 'h3'   },
  bullet:   { label: 'Lista',           description: 'Lista con viñetas',        shortcut: '-'    },
  numbered: { label: 'Lista numerada',  description: 'Lista ordenada',           shortcut: '1.'   },
  todo:     { label: 'Tarea',           description: 'Casilla de verificación',  shortcut: '[]'   },
  code:     { label: 'Código',          description: 'Bloque de código',         shortcut: '`'    },
  quote:    { label: 'Cita',            description: 'Bloque de cita',           shortcut: '"'    },
  divider:  { label: 'Divisor',         description: 'Línea horizontal',         shortcut: '---'  },
  image:    { label: 'Imagen',          description: 'Insertar o subir una imagen', shortcut: 'img' },
};

export function migrateNoteToTiptap(note: Note): Note {
  if (note.content) return note; // Already migrated

  const contentNodes: JSONContent[] = [];
  
  if (note.blocks && note.blocks.length > 0) {
    note.blocks.forEach(b => {
      let node: JSONContent | null = null;
      
      const textContent = b.content ? [{ type: 'text', text: b.content }] : undefined;

      switch (b.type) {
        case 'h1': node = { type: 'heading', attrs: { level: 1 }, content: textContent }; break;
        case 'h2': node = { type: 'heading', attrs: { level: 2 }, content: textContent }; break;
        case 'h3': node = { type: 'heading', attrs: { level: 3 }, content: textContent }; break;
        case 'image': node = { type: 'image', attrs: { src: b.url, alt: b.content } }; break;
        case 'divider': node = { type: 'horizontalRule' }; break;
        case 'todo': 
          node = { 
            type: 'taskList', 
            content: [{ 
              type: 'taskItem', 
              attrs: { checked: b.checked }, 
              content: [{ type: 'paragraph', content: textContent }] 
            }] 
          }; 
          break;
        case 'bullet':
          node = {
            type: 'bulletList',
            content: [{
              type: 'listItem',
              content: [{ type: 'paragraph', content: textContent }]
            }]
          };
          break;
        case 'numbered':
          node = {
            type: 'orderedList',
            content: [{
              type: 'listItem',
              content: [{ type: 'paragraph', content: textContent }]
            }]
          };
          break;
        case 'quote':
          node = { type: 'blockquote', content: [{ type: 'paragraph', content: textContent }] }; break;
        case 'code':
          node = { type: 'codeBlock', content: textContent }; break;
        default: 
          node = { type: 'paragraph', content: textContent }; break;
      }
      
      if (node) contentNodes.push(node);
    });
  } else {
    contentNodes.push({ type: 'paragraph' });
  }

  const migratedNote = { ...note, content: { type: 'doc', content: contentNodes } };
  delete migratedNote.blocks;
  return migratedNote;
}

export function extractNoteText(note: Note): string {
  if (note.blocks && note.blocks.length > 0) {
    return note.blocks.map(b => b.content).filter(Boolean).join(' ');
  }
  
  if (note.content) {
    let text = '';
    const extractText = (node: JSONContent) => {
      if (node.text) text += node.text + ' ';
      if (node.content) node.content.forEach(extractText);
    };
    extractText(note.content);
    return text.trim();
  }
  
  return '';
}
