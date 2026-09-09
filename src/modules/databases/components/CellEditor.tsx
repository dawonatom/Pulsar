import React, { useState, useEffect } from 'react';
import { ColumnDef, STATUS_COLORS } from '../models/Database';

interface CellEditorProps {
  column: ColumnDef;
  value: unknown;
  onChange: (val: unknown) => void;
}

export const CellEditor: React.FC<CellEditorProps> = ({ column, value, onChange }) => {
  const [localVal, setLocalVal] = useState<any>(value ?? '');

  useEffect(() => {
    setLocalVal(value ?? '');
  }, [value]);

  if (column.type === 'checkbox') {
    return (
      <div className="flex items-center justify-center h-full w-full">
        <input
          type="checkbox"
          checked={Boolean(value)}
          onChange={e => onChange(e.target.checked)}
          className="h-4 w-4 rounded border-border text-primary focus:ring-ring cursor-pointer accent-foreground"
        />
      </div>
    );
  }

  if (column.type === 'status' || column.type === 'select') {
    const stringVal = String(value || '');
    const option = column.options?.find(o => o.value.toLowerCase() === stringVal.toLowerCase());
    const colorStyle = option ? STATUS_COLORS[option.color] : null;

    return (
      <div className="relative w-full h-full flex items-center">
        <select
          value={stringVal}
          onChange={e => onChange(e.target.value)}
          className={`w-full text-xs px-2 py-1 rounded bg-transparent border-0 outline-none cursor-pointer font-medium ${
            colorStyle ? `${colorStyle.bg} ${colorStyle.text}` : 'text-foreground'
          }`}
        >
          <option value="" className="bg-card text-foreground">Seleccionar...</option>
          {column.options?.map(opt => (
            <option key={opt.value} value={opt.value} className="bg-card text-foreground">
              {opt.value}
            </option>
          ))}
        </select>
      </div>
    );
  }

  if (column.type === 'date' || column.type === 'datetime') {
    return (
      <input
        type={column.type === 'datetime' ? 'datetime-local' : 'date'}
        value={String(value || '')}
        onChange={e => onChange(e.target.value)}
        className="w-full h-full bg-transparent px-2 py-1 text-xs outline-none text-foreground"
      />
    );
  }

  if (column.type === 'number' || column.type === 'currency') {
    return (
      <input
        type="number"
        value={localVal}
        onChange={e => setLocalVal(e.target.value)}
        onBlur={() => {
          onChange(localVal === '' ? null : Number(localVal));
        }}
        onKeyDown={e => {
          if (e.key === 'Enter') {
            (e.target as HTMLInputElement).blur();
          }
        }}
        className="w-full h-full bg-transparent px-2 py-1 text-xs outline-none text-foreground"
      />
    );
  }

  return (
    <input
      type="text"
      value={localVal}
      onChange={e => setLocalVal(e.target.value)}
      onBlur={() => {
        onChange(localVal);
      }}
      onKeyDown={e => {
        if (e.key === 'Enter') {
          (e.target as HTMLInputElement).blur();
        }
      }}
      className="w-full h-full bg-transparent px-2 py-1 text-xs outline-none text-foreground placeholder:text-muted-foreground/40"
      placeholder="Vacío"
    />
  );
};
