# Servidor MCP

`pulsar-mcp.exe` (junto a `pulsar.exe`) permite que un cliente de IA lea y edite tu espacio.

1. En Pulsar: **Ajustes → MCP** → activar. Por defecto es **solo lectura**.
2. Copia el JSON de configuración que muestra esa pestaña en el cliente:
   - Claude Desktop: *Ajustes → Desarrollador → Editar configuración* (`claude_desktop_config.json`).
   - Kimi Code: `~/.kimi-code/mcp.json`.
3. Reinicia el cliente. La primera herramienta que debe llamar la IA es `pulsar_guide`.

Formato de la configuración:

```json
{ "mcpServers": { "pulsar": { "command": "<ruta>\\pulsar-mcp.exe", "args": [], "env": {} } } }
```

Opciones: `--dir <carpeta>` o la variable `PULSAR_DIR` apuntan a otro espacio de trabajo.

## Qué puede hacer

Páginas (leer, crear, editar, adjuntar archivos con `attach_file`, papelera), bases de datos (leer,
crear, añadir columnas y filas, editar, borrar), búsqueda, historial de versiones con restauración
y notificaciones (`send_notification`, que aparecen en la campana de Pulsar).

## Seguridad

- Páginas y columnas pueden ocultarse o bloquearse por IA desde Ajustes → MCP.
- Antes de cada escritura se guarda una copia en `history/<tipo>/<id>/` (se conservan 30).
- Un servidor `pulsar-mcp.exe` en ejecución bloquea la recompilación de ese binario en Windows:
  cierra el cliente de IA antes de ejecutar `cargo build --release`.
