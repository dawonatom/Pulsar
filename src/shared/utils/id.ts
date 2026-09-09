// Genera un ID único corto y legible
export const generateId = (): string => {
  return Math.random().toString(36).slice(2, 9) + Date.now().toString(36);
};
