import React from 'react';
import { Block } from '../models/Note';

interface BlockRendererProps {
  block: Block;
  index: number;
  isActive?: boolean;
}

export const BlockRenderer: React.FC<BlockRendererProps> = ({ block }) => {
  const { type, content, checked } = block;

  const baseText = "text-foreground leading-relaxed";

  switch (type) {
    case 'h1':
      return <h1 className="text-3xl font-bold tracking-tight text-foreground mt-6 mb-1">{content}</h1>;
    case 'h2':
      return <h2 className="text-xl font-semibold text-foreground mt-5 mb-0.5">{content}</h2>;
    case 'h3':
      return <h3 className="text-base font-semibold text-foreground mt-4 mb-0.5">{content}</h3>;
    case 'bullet':
      return (
        <div className="flex items-start gap-2 py-0.5">
          <span className="text-muted-foreground mt-1.5 shrink-0 text-xs">•</span>
          <span className={baseText}>{content}</span>
        </div>
      );
    case 'numbered':
      return (
        <div className="flex items-start gap-2 py-0.5">
          <span className="text-muted-foreground shrink-0 text-sm tabular-nums">1.</span>
          <span className={baseText}>{content}</span>
        </div>
      );
    case 'todo':
      return (
        <div className="flex items-start gap-2 py-0.5">
          <input
            type="checkbox"
            checked={!!checked}
            readOnly
            className="mt-1 rounded border-border accent-foreground cursor-pointer"
          />
          <span className={`${baseText} ${checked ? 'line-through text-muted-foreground' : ''}`}>
            {content}
          </span>
        </div>
      );
    case 'code':
      return (
        <pre className="bg-muted border border-border rounded-md px-4 py-3 text-sm font-mono text-foreground overflow-x-auto my-1">
          <code>{content}</code>
        </pre>
      );
    case 'quote':
      return (
        <blockquote className="border-l-2 border-muted-foreground pl-4 py-0.5 my-1 text-muted-foreground italic">
          {content}
        </blockquote>
      );
    case 'divider':
      return <hr className="border-t border-border my-4" />;
    default:
      return <p className={`${baseText} py-0.5 min-h-[1.5rem]`}>{content || '\u00A0'}</p>;
  }
};
