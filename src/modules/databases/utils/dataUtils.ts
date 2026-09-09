import { DatabaseRow, ColumnDef, FilterRule, SortRule } from '../models/Database';

export function filterAndSortRows(
  rows: DatabaseRow[],
  columns: ColumnDef[],
  filters?: FilterRule[],
  filterLogic: 'and' | 'or' = 'and',
  sortRules?: SortRule[]
): DatabaseRow[] {
  let result = [...rows];

  // 1. Filtrado
  if (filters && filters.length > 0) {
    result = result.filter(row => {
      const matchResults = filters.map(filter => {
        const value = row.values[filter.field];
        const stringVal = value !== undefined && value !== null ? String(value).toLowerCase() : '';
        const targetVal = (filter.value || '').toLowerCase();

        switch (filter.op) {
          case 'eq':
            return stringVal === targetVal;
          case 'neq':
            return stringVal !== targetVal;
          case 'contains':
            return stringVal.includes(targetVal);
          case 'empty':
            return value === undefined || value === null || stringVal.trim() === '';
          case 'notempty':
            return value !== undefined && value !== null && stringVal.trim() !== '';
          case 'gt':
            return Number(value) > Number(filter.value);
          case 'lt':
            return Number(value) < Number(filter.value);
          case 'gte':
            return Number(value) >= Number(filter.value);
          case 'lte':
            return Number(value) <= Number(filter.value);
          default:
            return true;
        }
      });

      return filterLogic === 'or'
        ? matchResults.some(Boolean)
        : matchResults.every(Boolean);
    });
  }

  // 2. Ordenamiento
  if (sortRules && sortRules.length > 0) {
    result.sort((a, b) => {
      for (const rule of sortRules) {
        const valA = a.values[rule.field];
        const valB = b.values[rule.field];

        if (valA === valB) continue;
        if (valA === undefined || valA === null) return 1;
        if (valB === undefined || valB === null) return -1;

        const isAsc = rule.direction === 'asc';
        if (typeof valA === 'number' && typeof valB === 'number') {
          return isAsc ? valA - valB : valB - valA;
        }

        const strA = String(valA);
        const strB = String(valB);
        const comparison = strA.localeCompare(strB);
        return isAsc ? comparison : -comparison;
      }
      return 0;
    });
  }

  return result;
}
