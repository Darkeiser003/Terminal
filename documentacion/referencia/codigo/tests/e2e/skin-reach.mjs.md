# `tests/e2e/skin-reach.mjs`

[Documentación](../../../../README.md) › [Referencia del código](../../README.md) › `tests/e2e/skin-reach.mjs`

**Qué es** (del [mapa del código](../../../../arquitectura/mapa-del-codigo/README.md)): Mide, dentro de la ventana de verdad, si cada opción que ofrece el editor de temas cambia algo que se vea en cada pieza, también con el ratón encima (recorrido `skin-reach`). `cutTexts` busca en el panel abierto textos cortados, palabras partidas y texto que se sale de su botón; lo usan `visual-tour` y, con cada tema de fábrica y en cada pestaña de los paneles, `installable-themes`.

**Lo que dice el propio archivo:**

> Lo que el editor de temas ofrece, contra la ventana de verdad: cada pieza que
> se ve, con cada opción suya, tiene que cambiar algo que se vea. La vista previa
> es otra copia de la ventana: que allí se vea no dice nada de la de verdad.

*JavaScript (Node) · 220 líneas*

## Funciones

| Nombre | Tipo | Qué hace |
|---|---|---|
| `measureParts` | función | Va entera dentro de la página (`execute/sync`): sin nada de fuera. |
| `hoverTarget` | función | Para «con el ratón encima», que solo se ve con el ratón encima: dónde ponerlo. |
| `hoverMissing` | función | Lo que no ha cambiado con el ratón encima. |
| `cutTexts` | función | Los textos de la ventana abierta que no se leen bien ni al pasar el ratón: cortados, partidos a media palabra o que se salen de su botón. Pone y busca también los suyos de control: si no salen, la búsqueda no mira nada. |

## Relaciones

**Lo usan:** [`tests/e2e/smoke.mjs`](smoke.mjs.md)
