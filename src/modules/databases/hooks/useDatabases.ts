import { useState, useCallback, useEffect } from 'react';
import { Database, ColumnDef, ViewConfig } from '../models/Database';
import * as dbService from '../services/databaseService';

export function useDatabases() {
  const [databases, setDatabases] = useState<Database[]>([]);
  const [isLoading, setIsLoading] = useState(true);

  useEffect(() => {
    dbService.loadDatabasesFromDisk().then(loaded => {
      setDatabases([...loaded]);
      setIsLoading(false);
    });
  }, []);

  const refresh = useCallback((updated: Database[]) => {
    setDatabases([...updated]);
  }, []);

  const createDatabase = useCallback((name?: string) => {
    const { databases: updated, newId } = dbService.createDatabaseService(name);
    refresh(updated);
    return newId;
  }, [refresh]);

  const updateDatabase = useCallback((id: string, changes: Partial<Database>) => {
    refresh(dbService.updateDatabase(id, changes));
  }, [refresh]);

  const deleteDatabase = useCallback((id: string) => {
    refresh(dbService.deleteDatabase(id));
  }, [refresh]);

  const addRow = useCallback((dbId: string) => {
    refresh(dbService.addRow(dbId));
  }, [refresh]);

  const updateRow = useCallback((dbId: string, rowId: string, values: Record<string, unknown>) => {
    refresh(dbService.updateRow(dbId, rowId, values));
  }, [refresh]);

  const deleteRow = useCallback((dbId: string, rowId: string) => {
    refresh(dbService.deleteRow(dbId, rowId));
  }, [refresh]);

  const addColumn = useCallback((dbId: string, column: ColumnDef) => {
    refresh(dbService.addColumn(dbId, column));
  }, [refresh]);

  const updateColumn = useCallback((dbId: string, columnKey: string, changes: Partial<ColumnDef>) => {
    refresh(dbService.updateColumn(dbId, columnKey, changes));
  }, [refresh]);

  const deleteColumn = useCallback((dbId: string, columnKey: string) => {
    refresh(dbService.deleteColumn(dbId, columnKey));
  }, [refresh]);

  const addView = useCallback((dbId: string, view: ViewConfig) => {
    refresh(dbService.addView(dbId, view));
  }, [refresh]);

  const updateView = useCallback((dbId: string, viewId: string, changes: Partial<ViewConfig>) => {
    refresh(dbService.updateView(dbId, viewId, changes));
  }, [refresh]);

  const deleteView = useCallback((dbId: string, viewId: string) => {
    refresh(dbService.deleteView(dbId, viewId));
  }, [refresh]);

  const getDatabaseById = useCallback((id: string) => {
    return databases.find(d => d.id === id) ?? null;
  }, [databases]);

  return {
    databases,
    isLoading,
    createDatabase,
    updateDatabase,
    deleteDatabase,
    addRow,
    updateRow,
    deleteRow,
    addColumn,
    updateColumn,
    deleteColumn,
    addView,
    updateView,
    deleteView,
    getDatabaseById
  };
}
