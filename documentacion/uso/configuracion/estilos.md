# WTerminal · Estilos

[WTerminal](../../../README.md) › [Documentación](../../README.md) › [Guía de uso](../README.md) › [Configuración](README.md)

## 8. Estilos

Un **estilo** son los colores de la ventana y de la terminal. Dónde va cada
botón y qué forma tiene lo cambian los [temas](temas-instalables.md), que usan el
estilo que tengas puesto.

Hay 15, agrupados por color y con al menos dos variantes cada uno
(`THEME_FAMILIES` en `config/preferences.rs`, que un test mantiene: cada estilo
en una sola familia, cada familia con dos o más y un total múltiplo de cinco):

| Familia | Estilos |
|---|---|
| Neutro | Negro y plata, Pizarra |
| Azul | Cian técnico, Océano, Nórdico |
| Turquesa | Turquesa, Menta |
| Verde | Bosque, Fósforo verde |
| Amarillo | Ámbar, Amarillo |
| Rojo | Carmesí, Rubí |
| Violeta | Violeta, Ciruela |

### 8.1 De fábrica

De fábrica se usa **Negro y plata** (`themeId = "silver"`), con **Recolorear
toda la interfaz** y **Alto contraste** apagados.

- **Recolorear toda la interfaz** (`themeRecolorAll`) aplica la paleta entera
  de cada estilo: fondo, superficies, bordes y texto. Apagado, todos los estilos
  comparten la base de **Negro y plata** (`NEUTRAL_THEME_ID`) y solo cambian
  el acento, su versión suave y la selección (`effective_palette` en
  `config/preferences.rs` y `effectivePalette` en `src/lib/theme.ts`, con
  las mismas reglas).
- Hasta el 20-12 la base era la de **Cian técnico**, así que ese estilo no
  cambiaba nada al recolorear (Romen: «el tema cian técnico, aun con la opción
  de recolorear toda la interfaz, no la recolorea»). Ahora la base es la
  neutra y Cian técnico tiene su paleta propia, azulada.

### 8.2 Alto contraste, para cualquier estilo

Desde el 20-12 el alto contraste **no es un estilo sino una casilla** de
Personalización (`themeHighContrast`) que vale para cualquier estilo, de fábrica o
propio. Romen: «una checkbox de alto contraste que, al activarla, haga que el
tema que tengas, cualquiera de ellos o custom, se ponga en modo alto
contraste».

Al encenderla, `highContrastPreferences` (`src/lib/theme.ts`) calcula los
colores con los que se pinta: fondos casi negros, texto blanco puro, bordes
claros, y el acento, los estados (error, aviso, correcto…) y los 16 colores
ANSI aclarados hasta leerse bien (7:1 el texto secundario y el acento, 4,5:1
el resto). **Lo guardado no cambia**: Ajustes sigue enseñando los colores del
estilo y al apagar la casilla vuelven tal cual.

El antiguo estilo «Alto contraste» (amarillo sobre negro) desaparece y su hueco
en la familia amarilla lo ocupa **Amarillo** (`gold`), un amarillo dorado
sobre carbón cálido que no es de alto contraste. Quien tenía elegido el
viejo pasa, al abrir la versión nueva, a Negro y plata con la casilla de alto
contraste encendida (`LEGACY_CONTRAST_THEME_ID` en `preferences.rs`): no
pierde la legibilidad que había elegido.

### 8.3 Estilos propios y colores

En Personalización › **Colores** (`ThemeEditor.svelte`) están todos, en tres grupos
(ventana y paneles, terminal, avisos y estados). Cada uno tiene su muestra y su código `#rrggbb`, que
se puede copiar o escribir a mano, y se ve al momento en la vista previa. Si un
texto queda por debajo de 4,5:1 de contraste sobre su fondo, dice cuál.

«Guardar como estilo» guarda **todos** esos colores y los 16 ANSI con un nombre.
Los estilos propios aparecen junto a los de fábrica y se borran con su ×. Si
retocas uno, «Guardar los cambios en …» lo actualiza. La orden `:style <id>`
también los aplica y, como viven en las preferencias, viajan con «Exportar
perfil».

**Colores de los programas (ANSI).** Un programa no pide un color exacto, pide
«rojo» o «azul brillante», y la terminal decide cuál es. Con «Usar mis colores»
se elige cada uno de los 8 colores y su versión brillante. La tabla dice para
qué se usa cada uno, y se puede partir de una paleta conocida (WTerminal,
Campbell, One Half Dark, Dracula, Nord, Gruvbox o Tokyo Night).

**Colores de cada parte.** Debajo están los de cada pieza, para que la barra, una
pestaña, el chat, el explorador, los menús, los avisos o la terminal de una sola
clase (cmd, PowerShell, WSL…) lleven el suyo. Se elige la parte y se pulsa la
pieza en la vista previa o en la lista; salen solo los colores que en esa pieza
cambian algo: texto, fondo, degradado, borde, icono y sombra, y los de cuando el
ratón está encima o está abierta. Lo que no se toca sigue los colores generales.
Son los mismos que puede dar un tema (`theme-parts.json`, `skin-parts.ts`), se
pintan encima de los suyos y viajan con el estilo propio y con el perfil
(`themeParts` y `themeShells`; `StyleParts.svelte`, `ColorFields.svelte`). Si un
fondo deja su texto por debajo de 4,5:1, lo avisa. La prueba `style-parts` elige
cada color de cada pieza y comprueba que se guarda y se ve.

En Terminal está la fuente escrita a mano (`terminalFontCustom`), que va
delante de la familia elegida y de los respaldos de símbolos. La **letra de la interfaz** (`uiFontFamily`, 20-12)
puede ser la misma que la de la terminal o la del sistema (Segoe UI en
Windows).

### 8.4 Todo el color es editable

**04-12.** Romen: «no puedo cambiar al 100 % los
colores, ese amarillo no se puede quitar» y «todos los temas deben ser 100 %
personalizables». El amarillo era el acento suave del antiguo estilo «Alto
contraste» (`#4a3b00`), el fondo de lo activo: pestaña, botón o estilo elegidos. Salía fijo
de la paleta del estilo, y ningún color de Ajustes lo cambiaba. Ahora:

| Preferencia | Variable CSS | Qué pinta | De fábrica |
|---|---|---|---|
| `accentSoftColor` | `--accent-soft` | Fondo de lo activo | El acento suave del estilo (lo rellena elegir uno) |
| `uiDangerColor` | `--danger` | Errores, marca de orden fallida, pestaña que falló | `#e06c75` |
| `uiWarningColor` | `--warning` | Avisos y precauciones | `#e5c07b` |
| `uiSuccessColor` | `--success` | Correcto, pestaña que terminó bien | `#4ec9b0` |
| `uiFavoriteColor` | `--favorite` | Estrellas de favoritos | `#f2c94c` |
| `uiOnlineColor` | `--online` | Punto de «disponible» del selector | `#54d6b0` |

Los seis están en Personalización junto a los demás colores. «Guardar como estilo»
los guarda también, y «Restablecer › Tema y colores» los
devuelve a fábrica. El resaltado de búsqueda de la terminal (`searchDecorations`
en `src/lib/theme.ts`) ya no es un amarillo fijo: sale del acento y del fondo de
la terminal del usuario. Lo mismo vale para los brillos, los degradados y las
barras de desplazamiento, que ahora se calculan con `color-mix()` a partir de
las variables del estilo. Una prueba de `test-frontend-logic` falla si un
componente vuelve a pintar con un color fijo. Solo se admiten las sombras y los
velos negros, que no dependen del estilo, y los respaldos `var(--x, #…)`.

---

[← Todos los ajustes, con su tipo y su valor de fábrica](todos-los-ajustes-con-su-tipo-y-su-valor-de-fabrica.md) · [Temas →](temas-instalables.md)
