# `src/lib/terminal-scroll.ts`

[Documentación](../../../../README.md) › [Referencia del código](../../README.md) › `src/lib/terminal-scroll.ts`

**Qué es** (del [mapa del código](../../../../arquitectura/mapa-del-codigo/README.md)): Normalización de delta de rueda y desplazamiento.

**Lo que dice el propio archivo:**

> Convierte las unidades DOM de rueda a píxeles CSS para el scroll horizontal.

*TypeScript · 46 líneas*

## Lo que expone

| Nombre | Tipo | Qué hace |
|---|---|---|
| `normalizeWheelDelta` | función | Convierte las unidades DOM de rueda a píxeles CSS para el scroll horizontal. |
| `HorizontalScrollBeforeResize` | interfaz | — |
| `horizontalScrollAfterResize` | función | Dónde dejar el scroll horizontal tras recalcular las columnas. - Barra movida por el usuario: donde la dejó, o en el extremo si lo estaba. - Escribiendo sin gesto: donde estaba; después manda el cursor (`keepCursorHorizontallyVisible`). Llevarla «al extremo» saltaba al final del hueco que se reserva por delante de la línea, lejos del cursor, si el ancho publicado coincidía con el borde del cursor (build 116, 07-12). - Si no: al principio, con el prompt y la salida desde la primera columna. |

## Relaciones

**Lo usan:** [`scripts/test-frontend-logic.mjs`](../../scripts/test-frontend-logic.mjs.md), [`src/components/TerminalPane.svelte`](../components/TerminalPane.svelte.md)
