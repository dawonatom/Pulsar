import { Extension } from '@tiptap/core';
import { Plugin, PluginKey, NodeSelection } from '@tiptap/pm/state';
import { EditorView } from '@tiptap/pm/view';

export const DragHandle = Extension.create({
  name: 'dragHandle',

  addProseMirrorPlugins() {
    let handle: HTMLElement | null = null;
    let currentBlockPos: number | null = null;
    let currentBlockNode: HTMLElement | null = null;

    const GRIP_SVG = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 16" fill="currentColor">
      <circle cx="3" cy="2" r="1.2"/><circle cx="7" cy="2" r="1.2"/>
      <circle cx="3" cy="6" r="1.2"/><circle cx="7" cy="6" r="1.2"/>
      <circle cx="3" cy="10" r="1.2"/><circle cx="7" cy="10" r="1.2"/>
      <circle cx="3" cy="14" r="1.2"/><circle cx="7" cy="14" r="1.2"/>
    </svg>`;

    return [
      new Plugin({
        key: new PluginKey('dragHandle'),

        view(editorView) {
          handle = document.createElement('div');
          handle.className = 'drag-handle';
          handle.innerHTML = GRIP_SVG;
          handle.style.display = 'none';

          // When we press down on the handle, we select the block and make it draggable
          handle.addEventListener('mousedown', (e) => {
            e.preventDefault();
            if (currentBlockPos === null || !currentBlockNode) return;

            const tr = editorView.state.tr.setSelection(NodeSelection.create(editorView.state.doc, currentBlockPos));
            editorView.dispatch(tr);

            currentBlockNode.setAttribute('draggable', 'true');
            // Editor needs to know we are about to drag
          });

          // Cleanup draggable on mouseup
          window.addEventListener('mouseup', () => {
            if (currentBlockNode) {
              currentBlockNode.removeAttribute('draggable');
            }
          });

          if (editorView.dom.parentElement) {
            editorView.dom.parentElement.style.position = 'relative';
            editorView.dom.parentElement.appendChild(handle);
          }

          return {
            destroy() {
              handle?.remove();
            },
          };
        },

        props: {
          handleDOMEvents: {
            mousemove(view, event) {
              if (!handle) return false;

              // Find block under cursor
              const editorRect = view.dom.getBoundingClientRect();
              const pos = view.posAtCoords({ left: editorRect.left + 10, top: event.clientY });

              if (!pos) {
                handle.style.display = 'none';
                return false;
              }

              const resolved = view.state.doc.resolve(pos.pos);
              const depth = Math.min(resolved.depth, 1);
              const blockPos = resolved.before(depth);

              if (blockPos < 0) {
                handle.style.display = 'none';
                return false;
              }

              const blockNode = view.nodeDOM(blockPos) as HTMLElement;
              if (!blockNode || !blockNode.getBoundingClientRect) {
                handle.style.display = 'none';
                return false;
              }

              currentBlockPos = blockPos;
              currentBlockNode = blockNode;

              const blockRect = blockNode.getBoundingClientRect();
              const parentRect = view.dom.parentElement!.getBoundingClientRect();

              handle.style.display = 'flex';
              handle.style.top = `${blockRect.top - parentRect.top + 2}px`;
              handle.style.left = '-28px';

              return false;
            },
          },
        },
      }),
    ];
  },
});
