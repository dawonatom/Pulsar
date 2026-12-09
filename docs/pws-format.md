# Formato `.pws` (Pulsar Workspace)

Un `.pws` es un archivo **ZIP** (compresión deflate; los adjuntos ya comprimidos —PDF, imágenes,
vídeo…— se guardan sin recomprimir). Sirve para dos cosas:

| `kind`      | Qué es                                                                 |
|-------------|------------------------------------------------------------------------|
| `workspace` | Todo tu espacio de trabajo. Es el archivo que Pulsar mantiene al día.  |
| `bundle`    | Páginas elegidas (con subpáginas, bases de datos y adjuntos) para compartir. |
| `template`  | Como `bundle`, pero se lista en Ajustes → Datos → Plantillas para crear páginas nuevas. |

## Contenido

```
manifest.json          { format, version, kind, title, description, icon, app, created, pages, databases,
                         assets, encrypted, index: [{id, title, icon, parent}], checksums: {entrada: sha256} }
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
  equipo), se **fusiona** con la carpeta de trabajo (ver más abajo).
- **Importar** (Ajustes → Datos, o arrastrar el `.pws` a la ventana, o abrirlo con
  `pulsar.exe archivo.pws`) añade su contenido al espacio actual. Todas las páginas, filas,
  columnas, bloques y bases de datos reciben **ids nuevos** (también dentro de los enlaces
  `pulsar:note/<id>`), de modo que importar dos veces o desde varias personas nunca choca. Las
  páginas de primer nivel quedan al final de la raíz.
- **Exportar** una página: menú «…» de la página → *Exportar página (.pws)*; todo el espacio:
  Ajustes → Datos → *Exportar todo*.

## Contraseña, integridad y vista previa

- **Contraseña (opcional, al exportar):** las entradas se cifran con **AES-256** (ZIP AES). El
  `manifest.json` queda sin cifrar (con `encrypted: true`) para poder pedir la contraseña, pero no
  incluye los títulos de las páginas. Sin contraseña no se puede recuperar el contenido.
- **Integridad:** en los bundles sin cifrar, `checksums` guarda el SHA-256 de cada entrada; al
  importar, si alguna no coincide el archivo se rechaza (dañado o modificado). Con contraseña, el
  propio cifrado autenticado detecta alteraciones. *No es una firma*: no prueba quién lo creó.
- **Vista previa:** `index`, `description` e `icon` permiten mostrar qué contiene un archivo y
  elegir qué páginas importar antes de tocar nada.

## Firmas y miniatura

- **Firma (Ed25519):** `manifest.signature = {author, public_key, sig}`. Se firma el tipo, el título,
  la fecha y las sumas SHA-256 de todas las entradas, así que cualquier cambio en el contenido o
  en el manifiesto invalida la firma; un `.pws` con firma inválida se rechaza al importar.
- **Identidad:** cada instalación genera una clave en `identity.json` (carpeta de trabajo, nunca
  dentro de un `.pws`; no la compartas). La **huella** es el SHA-256 de la clave pública
  (`XXXX-XXXX-XXXX-XXXX`). Al importar, Pulsar muestra el autor y la huella; *Confiar* guarda la
  huella en `trusted.json`. La firma no prueba el nombre real: compara la huella por otro canal.
- **Con contraseña no se firma** (el cifrado autenticado ya detecta cambios, pero no identifica
  al autor) ni lleva miniatura.
- **Miniatura:** `thumbnail.png` (320×200) con la portada y barras que imitan el texto de la
  página; se muestra en la vista previa.

## Fusión al abrir (cuando el `.pws` cambió desde fuera)

Entrada por entrada: si solo cambió fuera, se toma; si solo cambió aquí, se conserva; si cambió en
los dos lados gana lo local y la versión externa se guarda como una copia «(conflicto)» (página o
base de datos nueva). Los borrados externos se aplican solo si aquí no se había tocado.

## Asociación en Windows

Ajustes → Datos → *Abrir archivos .pws con Pulsar* registra la extensión para el usuario actual
(`HKCU\Software\Classes`). Con doble clic, `pulsar.exe archivo.pws` ofrece importarlo.

## Compatibilidad

`version` es el número de formato (ahora 1). Pulsar rechaza archivos de una versión posterior.
Se ignoran las entradas desconocidas y las rutas que intenten salir de la carpeta.
