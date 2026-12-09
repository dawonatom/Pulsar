# Páginas HTML

Una página HTML se crea desde el «+» de **Páginas** (Nueva página HTML) o desde «Nueva subpágina
HTML» en el menú de una página. También se puede convertir una página **vacía del todo** (sin
título, contenido, portada ni subpáginas) con «Convertir a página HTML» del menú «…». **No hay
camino de vuelta**: una página HTML es un tipo aparte, así no se pierde contenido por error.

Toda la página es el código (sin portada, icono ni título propios; el título sale del `<title>`
del documento) y en la barra lateral lleva la etiqueta **HTML**. En el menú «…», los botones
**Editor** / **Vista** (donde las demás páginas eligen la fuente) cambian entre el código y el
resultado, que se muestra **dentro de la misma página** en un WebView integrado (`wry`, con
su propio perfil temporal). En sistemas sin WebView integrado se ofrece abrirlo en una ventana
aparte (`pulsar.exe --html`), también encerrada. El código se guarda en `Note::html` y viaja
dentro de los `.pws`.

## Encierro (el HTML, CSS y JavaScript funcionan con normalidad)

| Capa | Qué hace |
|---|---|
| CSP insertada al inicio del documento | `default-src 'none'`; scripts y estilos *en línea* permitidos; imágenes, fuentes y medios solo `data:`/`blob:`; sin `connect`, iframes, formularios, `<base>` ni plugins |
| Filtro de navegación | solo `about:`, `data:` y `blob:`; el resto se cancela |
| Ventanas nuevas, descargas, DevTools, portapapeles | denegados |
| Perfil | temporal y en modo incógnito: no se guarda nada y se borra al cerrar |
| **Proxy inexistente** (Windows) | todo el tráfico del motor, también `localhost`, va a un proxy cerrado |

La última capa existe porque la prueba mostró que un `location = "http://…"` cancelado por el
filtro **aun así envía la petición**; con el proxy ya no sale ninguna. Prueba hecha con un
servidor local: la misma página cargada sin encerrar hizo 9 peticiones; encerrada, 0, con el
JavaScript y el CSS ejecutándose.

Limitaciones: Windows (en Linux/macOS falta aplicar el equivalente del proxy y probar
WebKitGTK/WKWebView); las páginas que cargan recursos de internet (CDN, fuentes web) no
funcionarán; los permisos del motor (cámara, ubicación) no tienen hook propio, aunque sin red y
con CSP no hay a dónde enviarlos.
