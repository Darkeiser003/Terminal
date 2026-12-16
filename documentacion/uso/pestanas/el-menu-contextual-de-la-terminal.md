# WTerminal · El menú contextual de la terminal

[WTerminal](../../../README.md) › [Documentación](../../README.md) › [Guía de uso](../README.md) › [Pestañas y vista dividida](README.md)

## 8. El menú contextual de la terminal

El menú contextual de la terminal (clic derecho) ofrece copiar, cortar
entrada, borrar entrada, pegar, **buscar**, **guardar la salida**, **copiar la
salida de la última orden** y Ajustes, cada uno con su atajo a la vista
(Ctrl+Shift+C, Ctrl+Shift+X, Supr, Ctrl+Shift+V, el de buscar de Ajustes), para
que nadie tenga que sabérselos:

- **Guardar la salida…** escribe todo el historial de la pestaña en el archivo
  que se elija en el diálogo del sistema, con las líneas partidas unidas. Con
  una IA o un editor a pantalla completa se guarda la terminal normal, no esa
  pantalla.
- **Copiar la salida de la última orden** copia solo lo que escribió, sin el
  prompt ni la orden. Hace falta que la shell marque sus órdenes (ver
  [Marcas de orden](../marcas-de-orden.md#marcas-de-orden)).

- **Buscar «…»**: con texto seleccionado abre la búsqueda de la terminal con
  esa selección ya escrita (la primera línea con texto, hasta 200 caracteres)
  y resalta las coincidencias; sin selección abre la búsqueda vacía.
- **Cortar / borrar entrada** actúan sobre cualquier parte de lo que se está
  escribiendo, no solo sobre lo que toca el cursor: en `echo "Hola, soy Romen"`
  se puede seleccionar `Hola, soy Romen` y cortarlo. La app reconoce dónde
  acaba el prompt (cmd, PowerShell, bash/zsh, starship…; si no, desde donde
  empezó a teclearse), lleva el cursor de la shell al final de la selección
  con flechas y manda un retroceso por carácter (`src/lib/input-selection.ts`,
  `inputSelectionEdit`): cuenta caracteres, no celdas, para que un emoji o un
  carácter CJK no descoloquen la edición. El cursor de la shell queda donde
  estaba la selección, así que lo que se escriba después entra ahí. Con una
  selección así, **Retroceso** y **Supr** también la borran, como en un
  editor. En programas sin prompt reconocible (nano, un REPL) basta con que la
  selección toque el cursor. La salida histórica no se puede reescribir, solo
  copiar o buscar.

---

[← Desplazarse: vertical y horizontal](desplazarse-vertical-y-horizontal.md) · [Sin el menú del navegador →](sin-el-menu-del-navegador.md)
