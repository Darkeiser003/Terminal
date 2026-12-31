# `src/lib/skin-labels.ts`

[Documentación](../../../../README.md) › [Referencia del código](../../README.md) › `src/lib/skin-labels.ts`

**Qué es** (del [mapa del código](../../../../arquitectura/mapa-del-codigo/README.md)): El nombre de cada pieza de un tema en el idioma de la interfaz (`partLabel`).

**Lo que dice el propio archivo:**

> Cómo se llama cada pieza de la ventana en el editor de temas. Los botones usan
> el mismo texto que llevan en la ventana.

*TypeScript · 176 líneas*

## Lo que expone

| Nombre | Tipo | Qué hace |
|---|---|---|
| `SKIN_GROUPS` | constante | Lo que se elige en la barra de arriba del editor: cada parte de la terminal con su propia vista previa. Las que se llaman como una clase de terminal (`SHELLS`) son las suyas. |
| `SkinView` | tipo | — |
| `SKIN_VIEWS` | constante | — |
| `VIEW_AREAS` | constante | Las zonas de cada parte; sus botones salen de sus barras. |
| `VIEW_BARS` | constante | — |
| `viewOf` | constante | La parte donde se cambia una pieza. |
| `barLabel` | constante | — |
| `piecesOf` | constante | Las piezas de una parte: sus zonas y lo de cada una de sus barras. |
| `colorNames` | constante | Los colores generales, por el nombre de su ajuste. |
| `groupLabel` | función | — |
| `viewLabel` | función | — |
| `partLabel` | función | — |

## Relaciones

**Usa:** [`src/lib/skin-parts.ts`](skin-parts.ts.md), [`src/lib/terminal-menu.ts`](terminal-menu.ts.md), [`src/lib/types.ts`](types.ts.md)

**Lo usan:** [`scripts/test-frontend-logic.mjs`](../../scripts/test-frontend-logic.mjs.md), [`src/components/ColorFields.svelte`](../components/ColorFields.svelte.md), [`src/components/ExplorerSidebar.svelte`](../components/ExplorerSidebar.svelte.md), [`src/components/SkinEditor.svelte`](../components/SkinEditor.svelte.md), [`src/components/SkinPreview.svelte`](../components/SkinPreview.svelte.md), [`src/components/SkinViews.svelte`](../components/SkinViews.svelte.md), [`src/components/StyleParts.svelte`](../components/StyleParts.svelte.md)

## Textos traducidos

Usa 101 claves del catálogo (`src-tauri/locales/*.json`).

<details><summary>Ver las claves</summary>

`agentChat.chats` · `agentChat.history` · `agentChat.newChat` · `common.close` · `env.refresh` · `explorer.addFile` · `explorer.addFolder` · `explorer.cd` · `explorer.copy` · `explorer.cut` · `explorer.follow` · `explorer.open` · `explorer.openInSystem` · `explorer.paste` · `explorer.refresh` · `explorer.rename` · `explorer.size` · `explorer.trash` · `explorer.up` · `firstSteps.tabs.title` · `palette.group.panels` · `settings.accent` · `settings.accentSoft` · `settings.cursorColor` · `settings.notices` · `settings.showTabBar` · `settings.terminal` · `settings.terminalBg` · `settings.terminalFg` · `settings.terminalSelection` · `settings.uiBackground` · `settings.uiBorder` · `settings.uiDanger` · `settings.uiFavorite` · `settings.uiMuted` · `settings.uiOnline` · `settings.uiSuccess` · `settings.uiSurface` · `settings.uiSurfaceAlt` · `settings.uiText` · `settings.uiWarning` · `skin.control.new-tab` · `skin.control.split` · `skin.control.unsplit` · `skin.edit.groupAbove` · `skin.edit.groupTheme` · `skin.edit.groupWindow` · `skin.edit.viewColors` · `skin.edit.viewFile` · `skin.edit.viewWindow` · `skin.edit.zones` · `skin.part.chat` · `skin.part.chat-answer` · `skin.part.chat-bar` · `skin.part.chat-button` · `skin.part.chat-code` · `skin.part.chat-field` · `skin.part.chat-footer` · `skin.part.chat-options` · `skin.part.chat-question` · `skin.part.chat-select` · `skin.part.chat-tab` · `skin.part.dialog` · `skin.part.dialog-field` · `skin.part.dialog-item` · `skin.part.explorer-actions` · `skin.part.explorer-bar` · `skin.part.explorer-item` · `skin.part.explorer-path` · `skin.part.favorites` · `skin.part.menu` · `skin.part.menu-item` · `skin.part.menu-separator` · `skin.part.notice` · `skin.part.notice-button` · `skin.part.panel-button` · `skin.part.panel-field` · `skin.part.panel-header` · `skin.part.running` · `skin.part.scrollbar` · `skin.part.search` · `skin.part.tab` · `skin.part.terminals` · `skin.part.toolbar` · `skin.part.workspace` · `skin.view.bash` · `skin.view.menus` · `skin.view.popups` · `skin.view.terminal` · `tabs.close` · `tabs.menuAddToSplit` · `tabs.menuColor` · `tabs.menuRename` · `toolbar.agentChat` · `toolbar.deps` · `toolbar.env` · `toolbar.explorer` · `toolbar.language` · `toolbar.projects` · `toolbar.scripts` · `toolbar.settings`

</details>
