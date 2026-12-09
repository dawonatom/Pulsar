# Formato `.pws` (Pulsar Workspace)

Un `.pws` es un archivo **ZIP** (compresión deflate; los adjuntos ya comprimidos —PDF, imágenes,
vídeo…— se guardan sin recomprimir). Sirve para dos cosas:

| `kind`      | Qué es                                                                 |
|-------------|------------------------------------------------------------------------|
| `workspace` | Todo tu espacio de trabajo. Es el archivo que Pulsar mantiene al día.  |
| `bundle`    | Páginas elegidas (con subpáginas, bases de datos y adjuntos) para compartir. |

## Contenido

```
manifest.json          { format: "pws", version, kind, title, app, created, pages, databases, assets }
workspace.json         ajustes y orden de páginas/bases de datos (solo en kind = workspace)
pages/<id>.pwp         una página (JSON)
databases/<id>.pwd     una base de datos (JSON)
assets/...             imágenes y archivos adjuntos (misma ruta relativa que usan las páginas)
```

No se incluyen: el historial de versiones de la IA, las notificaciones, las credenciales de
cuentas (`google.json`), cachés (mapas) ni registros.

## Cómo lo usa Pulsar

- Pulsar trabaja sobre una **carpeta de trabajo** (`%APPDATA%\Pulsar`): es rápida y la comparte
  con el servidor MCP. El `.pws` (por defecto `Documentos\Pulsar\Pulsar.pws`) se actualiza solo
  unos segundos después de cada cambio y al cerrar. El empaquetado es **incremental**: las
  entradas que no cambiaron se copian sin recomprimir, y la escritura es atómica (se escribe un
  `.tmp` y se renombra), así que un corte no deja el archivo a medias.
- Al abrir, si el `.pws` cambió desde fuera (por ejemplo una copia sincronizada desde otro
  equipo), se desempaqueta sobre la carpeta de trabajo y antes se guarda lo que había en
  `backup-<marca de tiempo>/`.
- **Importar** (Ajustes → Datos, o arrastrar el `.pws` a la ventana, o abrirlo con
  `pulsar.exe archivo.pws`) añade su contenido al espacio actual. Todas las páginas, filas,
  columnas, bloques y bases de datos reciben **ids nuevos** (también dentro de los enlaces
  `pulsar:note/<id>`), de modo que importar dos veces o desde varias personas nunca choca. Las
  páginas de primer nivel quedan al final de la raíz.
- **Exportar** una página: menú «…» de la página → *Exportar página (.pws)*; todo el espacio:
  Ajustes → Datos → *Exportar todo*.

## Compatibilidad

`version` es el número de formato (ahora 1). Pulsar rechaza archivos de una versión posterior.
Se ignoran las entradas desconocidas y las rutas que intenten salir de la carpeta.
