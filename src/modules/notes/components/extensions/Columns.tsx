import { mergeAttributes, Node } from '@tiptap/core';

/**
 * ColumnGroup — a CSS Grid wrapper whose children are Column nodes.
 *
 * KEY ARCHITECTURE DECISION:
 * We use a **vanilla ProseMirror NodeView** (not ReactNodeViewRenderer).
 * ReactNodeViewRenderer only supports a SINGLE <NodeViewContent/> hole,
 * but we need N editable columns.  With a vanilla NodeView whose
 * `contentDOM === dom`, ProseMirror renders every Column child node
 * directly inside the grid container, making ALL columns editable.
 */
export const ColumnGroup = Node.create({
  name: 'columnGroup',
  group: 'block',
  content: 'column{2,6}',
  isolating: true,
  defining: true,

  addAttributes() {
    return {
      columns: {
        default: 2,
        parseHTML: (el: HTMLElement) => parseInt(el.getAttribute('data-columns') || '2', 10),
        renderHTML: (attrs: Record<string, any>) => ({ 'data-columns': attrs.columns }),
      },
    };
  },

  parseHTML() {
    return [{ tag: 'div[data-type="columnGroup"]' }];
  },

  renderHTML({ node }) {
    const cols = node.attrs.columns || 2;
    return [
      'div',
      {
        'data-type': 'columnGroup',
        'data-columns': cols,
        style: `display:grid; grid-template-columns:repeat(${cols},1fr); gap:1rem;`,
        class: 'column-group',
      },
      0,
    ];
  },

  addNodeView() {
    return ({ node }) => {
      const dom = document.createElement('div');
      dom.classList.add('column-group');
      dom.setAttribute('data-type', 'columnGroup');

      const cols = node.attrs.columns || 2;
      dom.style.display = 'grid';
      dom.style.gridTemplateColumns = `repeat(${cols}, 1fr)`;
      dom.style.gap = '1rem';

      // contentDOM === dom  →  ProseMirror renders Column children inside
      return { dom, contentDOM: dom };
    };
  },
});

/**
 * Column — each individual column inside a ColumnGroup.
 * Uses plain renderHTML so ProseMirror owns the editable content natively.
 */
export const Column = Node.create({
  name: 'column',
  content: 'block+',
  isolating: true,
  defining: true,

  parseHTML() {
    return [{ tag: 'div[data-type="column"]' }];
  },

  renderHTML({ HTMLAttributes }) {
    return [
      'div',
      mergeAttributes(HTMLAttributes, {
        'data-type': 'column',
        class: 'editor-column',
      }),
      0,
    ];
  },
});
