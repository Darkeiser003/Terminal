# `src/lib/theme.ts`

[Documentación](../../../../README.md) › [Referencia del código](../../README.md) › `src/lib/theme.ts`

**Qué es** (del [mapa del código](../../../../arquitectura/mapa-del-codigo/README.md)): Conversión de preferencias a tema, fuente y cursor xterm. `effectivePalette` (base neutra de «Cian técnico» salvo `themeRecolorAll`, mismas reglas que `effective_palette` en Rust), `themePreferencePatch` (lo que cambia elegir un tema, en Ajustes y en `:theme`), los 16 colores ANSI (`ANSI_COLOR_KEYS`, `DEFAULT_ANSI_COLORS`) y la fuente escrita a mano delante de la familia.

**Lo que dice el propio archivo:**

> Traduce las preferencias a variables CSS y a la configuración de xterm.
>
> La versión Electron hacía esto en `applyPreferences` dentro de renderer.js.
> Se mantiene la misma lista de variables (`--app-bg`, `--surface`, ...) para
> que el CSS de la aplicación siga siendo el mismo.

*TypeScript · 289 líneas*

## Lo que expone

| Nombre | Tipo | Qué hace |
|---|---|---|
| `cursorOptions` | función | xterm solo admite tres estilos de cursor. Los dos extra que ofrece Ajustes ("Barra gruesa" y "Subrayado grueso") son esos mismos con más grosor, así que se traducen aquí en vez de llegar a xterm como un valor que rechaza. |
| `cursorInactiveStyle` | función | El cursor no debe desaparecer al cambiar el foco entre paneles. xterm usa un estilo distinto para terminales inactivas y su valor por defecto puede ser demasiado tenue sobre algunas paletas/WebView. Reutilizamos la forma elegida por el usuario para que activo e inactivo sean coherentes. |
| `terminalFontWeight` | función | xterm acepta pesos numéricos, mientras que la preferencia usa nombres legibles. Mantener la conversión aquí hace que los cinco valores se apliquen de verdad en vez de enviar etiquetas CSS que xterm no reconoce. |
| `NEUTRAL_THEME_ID` | constante | El tema cuya base neutra comparten los demás (ver `effective_palette` en preferences.rs; las dos reglas tienen que coincidir). |
| `effectivePalette` | función | Los colores que aplica un tema: uno propio tal cual; uno de fábrica solo con su acento sobre la base de «Cian técnico», salvo que se pida recolorear toda la interfaz. |
| `themePreferencePatch` | función | Las preferencias que cambia elegir un tema: sus colores (según el modo) y, si es propio, su paleta ANSI. Lo usan Ajustes y la orden `:theme`. |
| `searchDecorations` | función | El resaltado de las búsquedas en la terminal (04-12): sale del acento y del fondo de la terminal del usuario, no de un amarillo fijo. xterm solo admite `#rrggbb` aquí. |
| `applyTheme` | función | — |
| `TERMINAL_FONT_MIN` | constante | Tamaño de la letra de la terminal: los límites que valida el backend (`terminal_font_size`, 10–24) y el de `default_settings.toml`. |
| `TERMINAL_FONT_MAX` | constante | — |
| `TERMINAL_FONT_DEFAULT` | constante | — |
| `UI_SCALE_MIN` | constante | Límites del tamaño de la interfaz, los mismos que valida el backend. |
| `UI_SCALE_MAX` | constante | — |
| `UI_SCALE_STEP` | constante | — |
| `clampUiScale` | función | Un valor escrito a mano, redondeado y dentro de los límites. |
| `effectiveUiScale` | función | La escala que de verdad se aplica. Por encima del 200 %, la interfaz escalada no puede quedar más estrecha que la ventana mínima: al 500 % en una pantalla de 1920 px la barra quedaría en 384 px y se saldría. Entonces se aplica la mayor que cabe, y vuelve sola a la pedida al ensanchar. |
| `terminalTheme` | función | La parte de las preferencias que entiende xterm. |
| `ANSI_COLOR_KEYS` | constante | Orden de los 16 colores ANSI, el mismo que guarda `terminalAnsiColors`. |
| `DEFAULT_ANSI_COLORS` | constante | La paleta de 16 colores que xterm usa de fábrica: es el punto de partida al editar los colores ANSI en Ajustes. |
| `terminalFont` | función | — |

## Ajustes que lee

Cada uno está explicado, con su valor de fábrica, en [todos los ajustes](../../../../uso/configuracion/todos-los-ajustes-con-su-tipo-y-su-valor-de-fabrica.md).

`accentColor`, `accentSoftColor`, `customThemes`, `terminalAnsiColors`, `terminalBackground`, `terminalCursorColor`, `terminalCursorStyle`, `terminalFontCustom`, `terminalFontFamily`, `terminalFontWeight`, `terminalForeground`, `terminalPadding`, `terminalSelectionColor`, `themeId`, `themeRecolorAll`, `uiBackgroundColor`, `uiBorderColor`, `uiDangerColor`, `uiDensity`, `uiFavoriteColor`, `uiMutedColor`, `uiOnlineColor`, `uiScale`, `uiSuccessColor`, `uiSurfaceAltColor`, `uiSurfaceColor`, `uiTextColor`, `uiWarningColor`

## Relaciones

**Usa:** [`src/lib/types.ts`](types.ts.md)

**Lo usan:** [`scripts/test-frontend-logic.mjs`](../../scripts/test-frontend-logic.mjs.md), [`src/App.svelte`](../App.svelte.md), [`src/components/SettingsPanel.svelte`](../components/SettingsPanel.svelte.md), [`src/components/TerminalPane.svelte`](../components/TerminalPane.svelte.md), [`src/lib/appState.svelte.ts`](appState.svelte.ts.md)
