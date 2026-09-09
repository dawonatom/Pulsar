import React, { useMemo } from 'react';
import { BlockNoteSchema, defaultBlockSpecs, filterSuggestionItems } from '@blocknote/core';
import {
  useCreateBlockNote,
  SuggestionMenuController,
  getDefaultReactSlashMenuItems,
} from '@blocknote/react';
import { BlockNoteView } from '@blocknote/ariakit';
import { withMultiColumn, multiColumnDropCursor } from '@blocknote/xl-multi-column';
import { DatabaseBlock } from '../../databases/components/DatabaseBlock';
import { Database } from 'lucide-react';
import '@blocknote/core/fonts/inter.css';
import '@blocknote/ariakit/style.css';

interface BlockNoteEditorProps {
  content?: any[];
  onChange: (content: any[]) => void;
}

export const BlockNoteEditor: React.FC<BlockNoteEditorProps> = ({ content, onChange }) => {
  // Create schema with multi-column support and custom DatabaseBlock
  const schema = useMemo(() => {
    return withMultiColumn(
      BlockNoteSchema.create({
        blockSpecs: {
          ...defaultBlockSpecs,
          database: DatabaseBlock(),
        },
      })
    );
  }, []);

  // Initialize the editor
  const editor = useCreateBlockNote({
    schema,
    initialContent: content && content.length > 0 ? content : undefined,
    dropCursor: multiColumnDropCursor,
  });

  return (
    <div className="w-full relative py-2 -ml-8">
      {/* We add -ml-8 because BlockNote has its own internal padding for the drag handle,
          so we want it to align with our title which doesn't have left padding. */}
      <BlockNoteView
        editor={editor}
        onChange={() => {
          onChange(editor.document);
        }}
        slashMenu={false}
        theme="light"
        className="blocknote-pulsar-theme"
      >
        <SuggestionMenuController
          triggerCharacter="/"
          getItems={async (query) => {
            const defaultItems = getDefaultReactSlashMenuItems(editor);
            const databaseItem = {
              title: 'Base de Datos',
              onItemClick: () => {
                (editor as any).insertBlocks(
                  [
                    {
                      type: 'database',
                      props: { databaseId: '' },
                    },
                  ],
                  editor.getTextCursorPosition().block,
                  'after'
                );
              },
              aliases: ['database', 'tabla', 'base de datos', 'db'],
              group: 'Avanzado',
              icon: <Database size={16} />,
              subtext: 'Incrustar o crear una base de datos interactiva',
            };

            return filterSuggestionItems([...defaultItems, databaseItem as any], query);
          }}
        />
      </BlockNoteView>
    </div>
  );
};
