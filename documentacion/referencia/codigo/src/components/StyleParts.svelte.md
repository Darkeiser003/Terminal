# `src/components/StyleParts.svelte`

[Documentación](../../../../README.md) › [Referencia del código](../../README.md) › `src/components/StyleParts.svelte`

**Qué es** (del [mapa del código](../../../../arquitectura/mapa-del-codigo/README.md)): «Colores de cada parte» de un estilo: se elige la pieza en la vista previa o en la lista y se le ponen los suyos (`themeParts`, `themeShells`), con aviso si su texto cuesta de leer.

**Lo que dice el propio archivo:**

> Los colores de cada pieza del estilo del usuario: lo mismo que puede dar un
> tema, sobre los colores generales. Se elige la pieza en la vista previa o
> en la lista, y lo que no se toca sigue el color general.

*Svelte 5 · 124 líneas*

## Propiedades del componente

`draft`, `changed`

## Ajustes que lee

Cada uno está explicado, con su valor de fábrica, en [todos los ajustes](../../../../uso/configuracion/todos-los-ajustes-con-su-tipo-y-su-valor-de-fabrica.md).

`themeParts`, `themeShells`, `uiTextColor`

## Relaciones

**Usa:** [`src/components/ColorFields.svelte`](ColorFields.svelte.md), [`src/components/SkinPreview.svelte`](SkinPreview.svelte.md), [`src/components/SkinViews.svelte`](SkinViews.svelte.md), [`src/lib/appState.svelte.ts`](../lib/appState.svelte.ts.md), [`src/lib/skin-labels.ts`](../lib/skin-labels.ts.md), [`src/lib/skin-parts.ts`](../lib/skin-parts.ts.md), [`src/lib/skin.ts`](../lib/skin.ts.md), [`src/lib/theme.ts`](../lib/theme.ts.md), [`src/lib/types.ts`](../lib/types.ts.md)

**Lo usan:** [`src/components/ThemeEditor.svelte`](ThemeEditor.svelte.md)

## Textos traducidos

Usa 10 claves del catálogo (`src-tauri/locales/*.json`).

<details><summary>Ver las claves</summary>

`settings.generalColors` · `settings.partColors` · `settings.partColorsClear` · `settings.partColorsHint` · `settings.themeContrast` · `skin.edit.piece` · `skin.edit.reset` · `skin.edit.shellHint` · `skin.edit.whenActive` · `skin.edit.whenHover`

</details>
