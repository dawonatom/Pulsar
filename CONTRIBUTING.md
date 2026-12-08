# Contribuir a Pulsar

## Antes de abrir un cambio

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

La integración continua ejecuta exactamente esto; un cambio debe pasar los tres.

## Dónde poner cada cosa

- **Lógica que no dibuja nada** (modelo, guardado, fórmulas, markdown) → `crates/pulsar-core`.
  Debe poder usarse y probarse sin interfaz; así la comparten la app y el servidor MCP.
- **Pantallas y widgets** → `crates/pulsar-app/src/`, en el grupo que corresponda
  (ver [docs/architecture.md](docs/architecture.md)).
- **Herramientas para IA** → `crates/pulsar-mcp/src/tools.rs` (y la guía `GUIDE` de ese archivo).

## Convenciones

- **Textos de interfaz**: nunca en el código. Usa `tr("clave")` / `tr_args(...)` y añade la clave
  en `crates/pulsar-app/assets/lang/es.json` **y** `en.json` (claves ordenadas; hay un test que
  comprueba que ambos idiomas tengan las mismas claves y parámetros).
- **MCP**: todo lo relativo al MCP vive en Ajustes → MCP; no añade elementos a la interfaz principal.
- **Datos locales**: nunca pruebes contra tu `%APPDATA%\Pulsar` real. Usa una carpeta temporal
  (`APPDATA=<carpeta>` o `PULSAR_DIR`).
- **egui y ventanas nativas**: los reproductores (WebView2) son ventanas hijas que quedan *encima*
  de egui; cualquier capa de egui que las cruce las oculta. Ver `services/webview.rs`.
- Los widgets que solo aparecen al pasar el ratón no deben depender de `resp.hovered()` si tapan
  el elemento: usa `ui.rect_contains_pointer(rect)`.
- Comentarios y mensajes de commit en español o inglés, pero coherentes dentro de un mismo cambio.

## Pruebas visuales

La app tiene un modo de captura para probar la interfaz sin interacción manual:

```powershell
$env:APPDATA = "$env:TEMP\pulsar-test"        # datos de prueba, no los reales
$env:PULSAR_SHOT = "$env:TEMP\captura.png"    # guarda una captura y cierra
cargo run -p pulsar-app
```

Variables útiles (ver `main.rs`): `PULSAR_ROUTE`, `PULSAR_LANG`, `PULSAR_PDF`, `PULSAR_CLICK`,
`PULSAR_HOVER`… La captura no incluye las ventanas nativas (WebView2).
