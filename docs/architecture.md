# Arquitectura

## Visión general

```
 ┌────────────┐    ┌────────────┐
 │ pulsar-app │    │ pulsar-mcp │      binarios
 └─────┬──────┘    └─────┬──────┘
       └────────┬────────┘
          ┌─────▼──────┐
          │pulsar-core │                biblioteca (sin interfaz)
          └─────┬──────┘
                │
     %APPDATA%\Pulsar  (JSON + assets)
```

La app y el servidor MCP **no se hablan entre sí**: ambos leen y escriben los mismos archivos a
través de `pulsar-core`. La app vigila el disco cada segundo (`Workspace::reload_external`) y recoge
los cambios externos; si hay cambios sin guardar en la app, estos ganan.

## pulsar-core

| Módulo        | Responsabilidad                                                    |
|---------------|--------------------------------------------------------------------|
| `model`       | Tipos: `Note`, `Block`, `Settings`, `McpCfg`…                      |
| `store`       | `Workspace`: carga/guarda, historial de versiones, avisos de IA    |
| `db`          | Bases de datos: columnas, filas, vistas, filtros, cálculo          |
| `formula`, `formula_docs` | Intérprete de fórmulas y su documentación              |
| `button`      | Botones con pasos automatizados                                    |
| `board`, `graph` | Modelo de tableros y del grafo de relaciones                    |
| `md`          | Bloques ⇄ Markdown (lo usa el MCP)                                 |
| `pws`         | Formato `.pws`: empaquetar/desempaquetar, exportar/importar, sincronización en segundo plano ([pws-format.md](pws-format.md)) |
| `latex`, `dateval` | Fórmulas matemáticas y valores de fecha                       |
| `i18n`        | Traducciones (`tr`, `tr_args`) compartidas por app y MCP           |

## pulsar-app (`crates/pulsar-app/src`)

`main.rs` contiene la aplicación (`App`, rutas, bucle `update`). El resto se agrupa por
responsabilidad:

| Carpeta     | Contenido                                                                  |
|-------------|----------------------------------------------------------------------------|
| `ui/`       | Base visual: `theme`, `icons`, `iconset`, `emoji`, `i18n`                  |
| `screens/`  | Pantallas de nivel superior: `views` (inicio, papelera…), `sidebar`, `search`, `notify`, `settings`, `settings_mcp` |
| `editing/`  | Editor de páginas: `page`, `editor`, `markdown`, `embed`, `image_block`, `math`, `button_ui`, `files` (arrastrar archivos), `pdf_view` (visor de PDF nativo con `hayro`) |
| `data/`     | Interfaz de bases de datos: `database`, `db_views`, `db_props`, `db_menus`, `db_pickers`, `view_settings`, `formula_ui`, `board`, `calendar`, `cal_views`, `geo`, `graph_view` |
| `services/` | Integraciones: `webview` (WebView2), `player`, `ytm`, `gcal`               |
| (raíz)      | `boot` (pantalla de arranque), `logging`                                   |

Los módulos grandes son carpetas con un `mod.rs` y archivos por tema (`editing/editor/`:
`blocks`, `menus`, `selection`, `keys`, `links`; `data/database/`: `view_bar`, `filters`,
`table_view`, `card_views`, `row_peek`; `data/board/`: `paint`, `canvas`, `panels`). Los hijos
usan `use super::*;` y sus funciones son `pub(super)`.

`main.rs` solo define `App` y el bucle `update`; los métodos de `App` viven en `app/`:
`nav` (rutas), `handlers` (eventos de barra lateral, páginas, bases de datos, archivos),
`buttons` (botones automatizados), `overlays` (selector rápido, barra flotante, confirmaciones)
y `shot` (modo captura para pruebas).

Los módulos se declaran en `main.rs` dentro de su grupo y se re-importan en la raíz
(`use editing::{editor, page, …}`), por lo que dentro del código se escribe `crate::editor::…`
sin el nombre del grupo.

### Flujo de una pantalla

egui es de modo inmediato: cada fotograma `App::update` dibuja las vistas y estas devuelven
*eventos/acciones* (`Ev`, `PageAction`, `editor::Action`) que `App` aplica sobre el `Workspace`
(`handle_sidebar`, `handle_page`…). Las vistas no modifican el estado global directamente salvo el
dato que editan; marcan los cambios con `ws.touch_note` / `ws.mark_db` para que se guarden.

### Ventanas nativas

Los reproductores incrustados usan WebView2 como ventana hija (`services/webview.rs`,
módulo `inline`). Se dibujan *por encima* de egui y se ocultan si una capa de egui las cruza.
El visor de PDF **no** usa esto: se dibuja con texturas de egui (renderizado en un hilo aparte).

## pulsar-mcp

Servidor MCP por stdio (JSON-RPC, un mensaje por línea). `main.rs` es el bucle; `tools.rs`
define las herramientas y la guía `GUIDE` que se entrega a la IA. Cada llamada abre el
`Workspace`, comprueba los permisos de `Settings.mcp`, guarda una copia previa en `history/` y
escribe. Ver [mcp.md](mcp.md).
