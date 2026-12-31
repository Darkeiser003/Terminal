# `src/lib/keep-inside.ts`

[Documentación](../../../../README.md) › [Referencia del código](../../README.md) › `src/lib/keep-inside.ts`

**Qué es** (del [mapa del código](../../../../arquitectura/mapa-del-codigo/README.md)): Acción que deja un menú entero dentro de la ventana.

**Lo que dice el propio archivo:**

> Hasta dónde llega lo que no tapan los avisos de abajo.

*TypeScript · 11 líneas*

## Lo que expone

| Nombre | Tipo | Qué hace |
|---|---|---|
| `frameBottom` | constante | Hasta dónde llega lo que no tapan los avisos de abajo. |
| `keepInside` | función | Un menú que se abre junto al ratón: si no cabe, se aparta del borde. |

## Relaciones

**Lo usan:** [`src/components/BarMenu.svelte`](../components/BarMenu.svelte.md), [`src/components/ExplorerSidebar.svelte`](../components/ExplorerSidebar.svelte.md), [`src/components/TabBar.svelte`](../components/TabBar.svelte.md), [`src/components/TerminalPane.svelte`](../components/TerminalPane.svelte.md), [`src/components/Toolbar.svelte`](../components/Toolbar.svelte.md)
