import { Extension } from '@tiptap/core';
import Suggestion from '@tiptap/suggestion';
import { PluginKey } from '@tiptap/pm/state';
import { ReactRenderer } from '@tiptap/react';
import tippy, { Instance as TippyInstance } from 'tippy.js';
import React, { forwardRef, useEffect, useImperativeHandle, useState } from 'react';

// ── UI Component ─────────────────────────────────────────────────────────────

interface SlashMenuProps {
  items: CommandItem[];
  command: (item: CommandItem) => void;
}

const SlashMenuReact = forwardRef((props: SlashMenuProps, ref) => {
  const [selectedIndex, setSelectedIndex] = useState(0);

  useEffect(() => {
    setSelectedIndex(0);
  }, [props.items]);

  useImperativeHandle(ref, () => ({
    onKeyDown: ({ event }: { event: KeyboardEvent }) => {
      if (event.key === 'ArrowUp') {
        event.preventDefault();
        setSelectedIndex((selectedIndex + props.items.length - 1) % props.items.length);
        return true;
      }
      if (event.key === 'ArrowDown') {
        event.preventDefault();
        setSelectedIndex((selectedIndex + 1) % props.items.length);
        return true;
      }
      if (event.key === 'Enter') {
        event.preventDefault();
        const item = props.items[selectedIndex];
        if (item) {
          props.command(item);
        }
        return true;
      }
      return false;
    },
  }));

  if (!props.items.length) {
    return null;
  }

  return (
    <div className="z-50 w-64 bg-card border border-border rounded-lg shadow-xl overflow-hidden py-1 max-h-60 overflow-y-auto">
      <div className="px-2 py-1 text-[10px] font-semibold text-muted-foreground uppercase tracking-wider">
        Bloques
      </div>
      {props.items.map((item, index) => (
        <button
          key={index}
          onClick={() => props.command(item)}
          className={`w-full flex items-center gap-3 px-3 py-1.5 text-sm transition-colors ${
            index === selectedIndex ? 'bg-accent text-foreground' : 'text-muted-foreground hover:bg-accent/60 hover:text-foreground'
          }`}
        >
          <span className="font-mono text-[11px] bg-muted px-1.5 py-0.5 rounded text-muted-foreground shrink-0 w-10 text-center">
            /{item.shortcut}
          </span>
          <div className="text-left min-w-0">
            <div className="font-medium truncate text-xs leading-tight">{item.title}</div>
            <div className="text-[10px] text-muted-foreground truncate">{item.description}</div>
          </div>
        </button>
      ))}
    </div>
  );
});

// ── Tiptap Extension ─────────────────────────────────────────────────────────

export interface CommandItem {
  title: string;
  description: string;
  shortcut: string;
  command: (props: { editor: any; range: any }) => void;
}

const COMMAND_ITEMS: CommandItem[] = [
  {
    title: 'Texto',
    description: 'Párrafo normal',
    shortcut: 'p',
    command: ({ editor, range }) => {
      editor.chain().focus().deleteRange(range).setNode('paragraph').run();
    },
  },
  {
    title: 'Encabezado 1',
    description: 'Título grande',
    shortcut: 'h1',
    command: ({ editor, range }) => {
      editor.chain().focus().deleteRange(range).setNode('heading', { level: 1 }).run();
    },
  },
  {
    title: 'Encabezado 2',
    description: 'Título mediano',
    shortcut: 'h2',
    command: ({ editor, range }) => {
      editor.chain().focus().deleteRange(range).setNode('heading', { level: 2 }).run();
    },
  },
  {
    title: 'Encabezado 3',
    description: 'Título pequeño',
    shortcut: 'h3',
    command: ({ editor, range }) => {
      editor.chain().focus().deleteRange(range).setNode('heading', { level: 3 }).run();
    },
  },
  {
    title: 'Lista',
    description: 'Lista con viñetas',
    shortcut: '-',
    command: ({ editor, range }) => {
      editor.chain().focus().deleteRange(range).toggleBulletList().run();
    },
  },
  {
    title: 'Lista numerada',
    description: 'Lista ordenada',
    shortcut: '1.',
    command: ({ editor, range }) => {
      editor.chain().focus().deleteRange(range).toggleOrderedList().run();
    },
  },
  {
    title: 'Tarea',
    description: 'Casilla de verificación',
    shortcut: '[]',
    command: ({ editor, range }) => {
      editor.chain().focus().deleteRange(range).toggleTaskList().run();
    },
  },
  {
    title: 'Cita',
    description: 'Bloque de cita',
    shortcut: '"',
    command: ({ editor, range }) => {
      editor.chain().focus().deleteRange(range).toggleBlockquote().run();
    },
  },
  {
    title: 'Código',
    description: 'Bloque de código',
    shortcut: '`',
    command: ({ editor, range }) => {
      editor.chain().focus().deleteRange(range).toggleCodeBlock().run();
    },
  },
  {
    title: 'Divisor',
    description: 'Línea horizontal',
    shortcut: '---',
    command: ({ editor, range }) => {
      editor.chain().focus().deleteRange(range).setHorizontalRule().run();
    },
  },
  {
    title: 'Imagen',
    description: 'Insertar una imagen',
    shortcut: 'img',
    command: ({ editor, range }) => {
      editor.chain().focus().deleteRange(range).insertContent({ type: 'resizableImage' }).run();
    },
  },
  {
    title: '2 Columnas',
    description: 'Dividir en 2 columnas',
    shortcut: '2c',
    command: ({ editor, range }) => {
      editor.chain().focus().deleteRange(range).insertContent({
        type: 'columnGroup',
        attrs: { columns: 2 },
        content: [
          { type: 'column', content: [{ type: 'paragraph' }] },
          { type: 'column', content: [{ type: 'paragraph' }] },
        ],
      }).run();
    },
  },
  {
    title: '3 Columnas',
    description: 'Dividir en 3 columnas',
    shortcut: '3c',
    command: ({ editor, range }) => {
      editor.chain().focus().deleteRange(range).insertContent({
        type: 'columnGroup',
        attrs: { columns: 3 },
        content: [
          { type: 'column', content: [{ type: 'paragraph' }] },
          { type: 'column', content: [{ type: 'paragraph' }] },
          { type: 'column', content: [{ type: 'paragraph' }] },
        ],
      }).run();
    },
  },
  {
    title: '4 Columnas',
    description: 'Dividir en 4 columnas',
    shortcut: '4c',
    command: ({ editor, range }) => {
      editor.chain().focus().deleteRange(range).insertContent({
        type: 'columnGroup',
        attrs: { columns: 4 },
        content: [
          { type: 'column', content: [{ type: 'paragraph' }] },
          { type: 'column', content: [{ type: 'paragraph' }] },
          { type: 'column', content: [{ type: 'paragraph' }] },
          { type: 'column', content: [{ type: 'paragraph' }] },
        ],
      }).run();
    },
  },
  {
    title: '5 Columnas',
    description: 'Dividir en 5 columnas',
    shortcut: '5c',
    command: ({ editor, range }) => {
      editor.chain().focus().deleteRange(range).insertContent({
        type: 'columnGroup',
        attrs: { columns: 5 },
        content: [
          { type: 'column', content: [{ type: 'paragraph' }] },
          { type: 'column', content: [{ type: 'paragraph' }] },
          { type: 'column', content: [{ type: 'paragraph' }] },
          { type: 'column', content: [{ type: 'paragraph' }] },
          { type: 'column', content: [{ type: 'paragraph' }] },
        ],
      }).run();
    },
  },
  {
    title: '6 Columnas',
    description: 'Dividir en 6 columnas',
    shortcut: '6c',
    command: ({ editor, range }) => {
      editor.chain().focus().deleteRange(range).insertContent({
        type: 'columnGroup',
        attrs: { columns: 6 },
        content: [
          { type: 'column', content: [{ type: 'paragraph' }] },
          { type: 'column', content: [{ type: 'paragraph' }] },
          { type: 'column', content: [{ type: 'paragraph' }] },
          { type: 'column', content: [{ type: 'paragraph' }] },
          { type: 'column', content: [{ type: 'paragraph' }] },
          { type: 'column', content: [{ type: 'paragraph' }] },
        ],
      }).run();
    },
  },
];

const slashMenuPluginKey = new PluginKey('slashMenu');

export const SlashMenu = Extension.create({
  name: 'slashMenu',

  addOptions() {
    return {
      suggestion: {
        char: '/',
        command: ({ editor, range, props }: any) => {
          props.command({ editor, range });
        },
      },
    };
  },

  addProseMirrorPlugins() {
    return [
      Suggestion({
        pluginKey: slashMenuPluginKey,
        editor: this.editor,
        ...this.options.suggestion,
        items: ({ query }) => {
          return COMMAND_ITEMS.filter(item =>
            item.title.toLowerCase().includes(query.toLowerCase()) ||
            item.shortcut.toLowerCase().includes(query.toLowerCase())
          );
        },
        render: () => {
          let component: ReactRenderer<any>;
          let popup: TippyInstance[];

          return {
            onStart: (props) => {
              component = new ReactRenderer(SlashMenuReact, {
                props,
                editor: props.editor,
              });

              if (!props.clientRect) {
                return;
              }

              popup = tippy('body', {
                getReferenceClientRect: props.clientRect as () => DOMRect,
                appendTo: () => document.body,
                content: component.element,
                showOnCreate: true,
                interactive: true,
                trigger: 'manual',
                placement: 'bottom-start',
              });
            },

            onUpdate(props) {
              component.updateProps(props);

              if (!props.clientRect) {
                return;
              }

              popup[0].setProps({
                getReferenceClientRect: props.clientRect as () => DOMRect,
              });
            },

            onKeyDown(props) {
              if (props.event.key === 'Escape') {
                popup[0].hide();
                return true;
              }
              return component.ref?.onKeyDown(props);
            },

            onExit() {
              popup[0].destroy();
              component.destroy();
            },
          };
        },
      }),
    ];
  },
});
