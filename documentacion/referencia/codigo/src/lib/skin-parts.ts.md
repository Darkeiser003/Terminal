# `src/lib/skin-parts.ts`

[Documentación](../../../../README.md) › [Referencia del código](../../README.md) › `src/lib/skin-parts.ts`

**Qué es** (del [mapa del código](../../../../arquitectura/mapa-del-codigo/README.md)): Las fichas de un tema instalable: orden de cada barra, menús, qué propiedades admite cada pieza y su CSS. Nombres, límites e iconos salen de `src-tauri/resources/theme-parts.json`, que también lee Rust.

**Lo que dice el propio archivo:**

> Las fichas de un tema instalable (`bars`, `menus` y `parts` en su archivo):
> qué botón va en cada sitio de SU barra y cómo se ve cada pieza. Lo usan la
> ventana, para pintar, y el editor de temas, para su vista previa. Los nombres,
> los límites y los iconos salen de `theme-parts.json`, que también lee Rust.

*TypeScript · 468 líneas*

## Lo que expone

| Nombre | Tipo | Qué hace |
|---|---|---|
| `BarId` | tipo | — |
| `BarSide` | tipo | — |
| `NumberKey` | tipo | — |
| `BAR_IDS` | constante | — |
| `BAR_SIDES` | constante | — |
| `AREAS` | constante | — |
| `ICONS` | constante | — |
| `NUMBER_LIMITS` | constante | — |
| `isContextMenu` | constante | Los menús del botón derecho: sus opciones se ordenan como los botones de una barra, y sus tres lados son grupos con una raya en medio. |
| `canGroup` | constante | — |
| `SHELLS` | constante | Las clases de terminal que un tema puede pintar aparte. |
| `shellFamily` | constante | — |
| `isMenu` | constante | — |
| `menuItem` | constante | — |
| `menuId` | constante | — |
| `barControls` | constante | Los botones de una barra, en su orden de fábrica. |
| `COLOR_VARS` | constante | Los colores del tema, por el nombre de su ajuste, en la variable que usa la ventana. Una pieza que los nombra cambia con el estilo y el alto contraste. |
| `arrangeBar` | función | Qué va en cada lado de la barra. Un botón que el tema no nombra sigue en su sitio de siempre: uno añadido en otra versión no puede quedar perdido. |
| `moveItem` | función | Lleva un elemento a otro sitio de su barra. `index` cuenta sin él. |
| `stepItem` | función | Lo adelanta o atrasa un puesto; al acabar un lado, pasa al siguiente. |
| `menuGroups` | constante | Los grupos de un menú del botón derecho, sin lo que no toca enseñar. |
| `locate` | función | El sitio de un botón o menú en su barra; el de uno agrupado, el de su menú. |
| `barOf` | constante | — |
| `putInMenu` | función | Mete un botón en un menú de su barra, en uno nuevo que ocupa su sitio (`new`), o lo deja suelto al lado del suyo (`null`). Un menú vacío se va. Devuelve el menú en el que queda. |
| `setPart` | función | Cambia una propiedad de una pieza; `undefined` la deja como siempre. |
| `PART_COLORS` | constante | Las propiedades de una pieza que son un color: lo que da también un estilo. |
| `PartColorKey` | tipo | — |
| `isArea` | constante | Una zona es un sitio de la ventana; también la de una sola clase de terminal (`tab@cmd`). Lo demás son botones y opciones. |
| `partKeys` | función | Las propiedades que hacen algo en esa pieza: el editor no ofrece otras. |
| `showsText` | función | Si de fábrica, o por el tema, se ve el texto de un botón. |
| `showsIcon` | constante | Si de fábrica, o por el tema, se ve el icono de un botón. |
| `FACTORY_ICONS` | constante | El icono de fábrica de cada botón, para la vista previa. |
| `iconPath` | constante | El dibujo de un icono: uno de la lista o el trazado propio del tema. |
| `partDeclarations` | función | Las propiedades CSS de una ficha, para el elemento en sí. |
| `partColors` | función | Los colores van aparte: los de reposo no pueden tapar los de pasar el ratón ni los de lo que está abierto, que dicen dónde se está. Con `fixed` apagado no salen los `#rrggbb`, que no siguen ni al estilo ni al alto contraste. |
| `withBorders` | constante | Con el color de borde de un estilo, que no lleva grosores: la pieza que ni de fábrica ni por el tema tiene borde saca uno fino, o no se vería nada. |
| `inlineStyle` | constante | — |
| `isPressable` | constante | Lo que responde al ratón o puede estar abierto; una zona, no. |
| `selectorOf` | función | — |
| `isColumn` | constante | — |
| `partsCss` | función | Las fichas como CSS. Va antes que el del autor, que puede afinarlo. |
| `barSizes` | función | El grosor de cada barra, que necesitan los paneles y los menús. |
| `PLAIN_LAYOUT` | constante | La ventana de siempre, sin tema. |
| `skinDraft` | función | Un tema en blanco, o la copia de uno que ya hay, para el editor. |

## Ajustes que lee

Cada uno está explicado, con su valor de fábrica, en [todos los ajustes](../../../../uso/configuracion/todos-los-ajustes-con-su-tipo-y-su-valor-de-fabrica.md).

`accentSoftColor`

## Relaciones

**Usa:** [`src/lib/types.ts`](types.ts.md)

**Lo usan:** [`scripts/test-frontend-logic.mjs`](../../scripts/test-frontend-logic.mjs.md), [`src/App.svelte`](../App.svelte.md), [`src/components/BarItems.svelte`](../components/BarItems.svelte.md), [`src/components/BarMenu.svelte`](../components/BarMenu.svelte.md), [`src/components/ColorFields.svelte`](../components/ColorFields.svelte.md), [`src/components/ControlFace.svelte`](../components/ControlFace.svelte.md), [`src/components/MenuItems.svelte`](../components/MenuItems.svelte.md), [`src/components/SkinEditor.svelte`](../components/SkinEditor.svelte.md), [`src/components/SkinPreview.svelte`](../components/SkinPreview.svelte.md), [`src/components/StyleParts.svelte`](../components/StyleParts.svelte.md), [`src/components/TabBar.svelte`](../components/TabBar.svelte.md), [`src/components/TerminalPane.svelte`](../components/TerminalPane.svelte.md), [`src/components/Toolbar.svelte`](../components/Toolbar.svelte.md), [`src/lib/appState.svelte.ts`](appState.svelte.ts.md), [`src/lib/skin-labels.ts`](skin-labels.ts.md), [`src/lib/skin.ts`](skin.ts.md)
