# Pulsar

Espacio de trabajo local tipo Notion, **nativo y escrito en Rust**: páginas con bloques, bases de
datos (tabla, tablero, galería, calendario…), fórmulas, enlaces entre páginas, visor de PDF y un
servidor MCP para que una IA pueda leer y escribir tu espacio. Sin navegador ni Electron; todo se
guarda como archivos en tu equipo.

## Estructura del repositorio

```
pulsar/
├── Cargo.toml            Workspace de Rust
├── crates/
│   ├── pulsar-core/      Lógica sin interfaz: modelo, almacenamiento, fórmulas, markdown, i18n
│   ├── pulsar-app/       La aplicación de escritorio (egui/eframe)
│   └── pulsar-mcp/       Servidor MCP (stdio) para clientes de IA
├── docs/                 Documentación (arquitectura, guías)
├── scripts/              Lanzadores para Windows (.bat)
└── .github/workflows/    Integración continua (fmt, clippy, tests)
```

Detalles de cada módulo en [docs/architecture.md](docs/architecture.md).

## Compilar y ejecutar

Requisitos: [Rust estable](https://rustup.rs) (edición 2024). En Windows se necesita además
WebView2 (ya viene con Windows 11) para los reproductores incrustados.

```powershell
cargo run --release -p pulsar-app      # abre la aplicación
cargo build --release                  # compila todo: pulsar.exe y pulsar-mcp.exe
cargo test --workspace                 # pruebas
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
```

Los binarios quedan en `target/release/`. En Windows también puedes usar
`scripts/Iniciar-Pulsar.bat` (compila la primera vez y abre la app) o
`scripts/Pulsar-Registro.bat` (además muestra el registro en vivo).

## Archivo .pws (compartir y respaldo)

Tu espacio también vive en **un solo archivo `.pws`** (por defecto `Documentos\Pulsar\Pulsar.pws`)
que Pulsar mantiene al día con páginas, bases de datos y adjuntos. Puedes exportar páginas sueltas
a un `.pws`, compartirlo y quien lo reciba lo importa (o lo arrastra a la ventana). Detalles en
[docs/pws-format.md](docs/pws-format.md).

## Dónde se guardan los datos

`%APPDATA%\Pulsar` es la carpeta de trabajo (se puede cambiar con la variable `PULSAR_DIR`):

| Ruta               | Contenido                                           |
|--------------------|-----------------------------------------------------|
| `workspace.json`   | Ajustes, orden de páginas, permisos del MCP         |
| `notes/<id>.json`  | Una página por archivo                              |
| `databases/<id>.json` | Una base de datos por archivo                    |
| `assets/`          | Imágenes y archivos adjuntos (`assets/files/<id>/`) |
| `history/`         | Copias previas a cada cambio hecho por una IA       |
| `notices.json`     | Notificaciones enviadas por una IA                  |
| `pulsar.log`, `crash.log` | Registros                                    |

## Conectar una IA (MCP)

Todo se configura en **Ajustes → MCP**: activar el acceso, modo solo lectura, páginas y columnas
ocultas o bloqueadas, y el JSON listo para pegar en el cliente (Claude, Kimi Code…). Más en
[docs/mcp.md](docs/mcp.md).

## Contribuir

Lee [CONTRIBUTING.md](CONTRIBUTING.md).
