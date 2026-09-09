import React from 'react';
import { useEditor, EditorContent, JSONContent } from '@tiptap/react';
import StarterKit from '@tiptap/starter-kit';
import Placeholder from '@tiptap/extension-placeholder';
import TaskList from '@tiptap/extension-task-list';
import TaskItem from '@tiptap/extension-task-item';
import { ResizableImageExtension } from './extensions/ResizableImage';
import { Column, ColumnGroup } from './extensions/Columns';
import { SlashMenu } from './extensions/SlashMenu';
import { DragHandle } from './extensions/DragHandle';
import Dropcursor from '@tiptap/extension-dropcursor';
import Link from '@tiptap/extension-link';
import './BlockEditor.css';

interface BlockEditorProps {
  content?: JSONContent;
  onChange: (content: JSONContent) => void;
}

export const BlockEditor: React.FC<BlockEditorProps> = ({ content, onChange }) => {
  const editor = useEditor({
    extensions: [
      StarterKit.configure({
        heading: { levels: [1, 2, 3] },
        dropcursor: false, // we configure our own below
      }),
      Placeholder.configure({
        placeholder: ({ node }) => {
          if (node.type.name === 'heading') return 'Encabezado';
          return 'Escribe algo, o usa / para comandos...';
        },
      }),
      TaskList,
      TaskItem.configure({ nested: true }),
      Column,
      ColumnGroup,
      SlashMenu,
      ResizableImageExtension,
      DragHandle,
      Dropcursor.configure({ color: 'hsl(var(--primary))', width: 2 }),
      Link.configure({ openOnClick: false }),
    ],
    content: content || { type: 'doc', content: [{ type: 'paragraph' }] },
    onUpdate: ({ editor }) => {
      onChange(editor.getJSON());
    },
    editorProps: {
      attributes: {
        class: 'prose prose-sm dark:prose-invert max-w-none focus:outline-none min-h-[500px]',
      },
    },
  });

  if (!editor) {
    return null;
  }

  return (
    <div className="w-full relative py-2 pl-8">
      <EditorContent editor={editor} />
    </div>
  );
};
