import React, { useMemo } from 'react';
import { BlockNoteSchema, defaultBlockSpecs } from '@blocknote/core';
import { useCreateBlockNote } from '@blocknote/react';
import { BlockNoteView } from '@blocknote/ariakit';
import { withMultiColumn, multiColumnDropCursor } from '@blocknote/xl-multi-column';
import '@blocknote/core/fonts/inter.css';
import '@blocknote/ariakit/style.css';

interface BlockNoteEditorProps {
  content?: any[];
  onChange: (content: any[]) => void;
}

export const BlockNoteEditor: React.FC<BlockNoteEditorProps> = ({ content, onChange }) => {
  // Create schema with multi-column support
  const schema = useMemo(() => {
    return withMultiColumn(
      BlockNoteSchema.create({
        blockSpecs: {
          ...defaultBlockSpecs,
        },
      })
    );
  }, []);

  // Initialize the editor
  const editor = useCreateBlockNote({
    schema,
    initialContent: (content && content.length > 0) ? content : undefined,
    dropCursor: multiColumnDropCursor,
  });

  // Since useCreateBlockNote doesn't have an onChange directly in the config object
  // in newer versions, we use the onChange prop of BlockNoteView.

  return (
    <div className="w-full relative py-2 -ml-8">
      {/* We add -ml-8 because BlockNote has its own internal padding for the drag handle,
          so we want it to align with our title which doesn't have left padding. */}
      <BlockNoteView
        editor={editor}
        onChange={() => {
          onChange(editor.document);
        }}
        theme="light"
        className="blocknote-pulsar-theme"
      />
    </div>
  );
};
