# Tablero: herramientas de esquema

Barra inferior: selección, frames, conectores, enlaces, texto, lápiz, goma, formas
(rectángulo, elipse, rombo, triángulo, redondeado, paralelogramo, cilindro, hexágono, documento),
mapa mental, stickers, **Esquemas** e **Imagen**.

- **Organizar** (barra sobre la selección): alinear (6 modos), repartir, agrupar (`Ctrl+G`),
  desagrupar (`Ctrl+Shift+G`), bloquear (`Ctrl+Shift+L`) y auto-organizar en árbol, flujo o
  cuadrícula (sin selección, todo el tablero).
- **Estilo**: conectores punteados, punta al inicio y etiqueta; formas con negrita y tamaño.
- **Guías magnéticas** al arrastrar: los bordes y centros se imantan a los de otros elementos.
- **Esquemas** (panel): plantillas (flujo, organigrama, arquitectura, línea de tiempo), crear un
  esquema desde texto **Mermaid** (`flowchart`/`graph`) o **DOT** simple, y exportar a **SVG**.
- Núcleo: `pulsar-core/src/board_tools.rs` (lógica y pruebas, sin interfaz).

## Texto aceptado

```
flowchart LR
A([Inicio]) --> B{¿Ok?}
B -->|Sí| C[(Base de datos)]
B -.->|No| D{{Reintentar}}
```

Formas: `[ ]` rectángulo, `( )` redondeado, `([ ])` píldora, `{ }` rombo, `(( ))` elipse,
`[( )]` cilindro, `{{ }}` hexágono, `[/ /]` paralelogramo, `>texto]` documento.
Flechas: `-->`, `---`, `-.->`, `==>`, con etiqueta `-->|texto|`. Se ignoran `subgraph`,
`style` y `classDef`. No se soportan diagramas de secuencia, clases ni Gantt.
