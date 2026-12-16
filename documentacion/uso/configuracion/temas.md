# WTerminal · Temas

[WTerminal](../../../README.md) › [Documentación](../../README.md) › [Guía de uso](../README.md) › [Configuración](README.md)

## 8. Temas

Hay 15, agrupados por color y con al menos dos variantes cada uno
(`THEME_FAMILIES` en `config/preferences.rs`, que un test mantiene: cada tema
en una sola familia, cada familia con dos o más y un total múltiplo de cinco):

| Familia | Temas |
|---|---|
| Neutro | Negro y plata, Pizarra |
| Azul | Cian técnico, Océano, Nórdico |
| Turquesa | Turquesa, Menta |
| Verde | Bosque, Fósforo verde |
| Amarillo | Ámbar, Alto contraste |

**Alto contraste es la excepción a «Recolorear toda la interfaz»**
(`FULL_PALETTE_THEMES` en `src/lib/theme.ts` y `effective_palette` en
`preferences.rs`). Con «Recolorear» apagado, los demás temas usan la base negra
de «Cian técnico» y solo cambian el acento y el resaltado; «Alto contraste»
aplica siempre su paleta entera (fondo `#000000`, superficies casi negras,
texto `#ffffff`, bordes grises claros), porque es el tema para baja visión y
sin eso sería un «Ámbar» más. Por eso se ve tan distinto de los otros: los
negros son negro puro. La explicación de «Recolorear» lo dice desde el 13-12.
| Rojo | Carmesí, Rubí |
| Violeta | Violeta, Ciruela |

De fábrica todos comparten la base negra de «Cian técnico» (fondo,
superficies, bordes y texto) y solo cambian el acento, su versión suave y la
selección (`effective_palette` en `config/preferences.rs` y `effectivePalette`
en `src/lib/theme.ts`, con las mismas reglas). «Recolorear toda la interfaz con
el tema» (`themeRecolorAll`) aplica la paleta completa de cada tema; el de alto
contraste la conserva siempre, porque existe por su texto blanco puro. «Guardar
como tema» guarda los colores actuales y la paleta ANSI con un nombre; los
temas propios aparecen junto a los de fábrica, se borran con su ×, la orden
`:theme <id>` también los aplica y, como viven en las preferencias, viajan con
«Exportar perfil». En Apariencia están además los 16 colores ANSI (con su
muestra) y en Terminal la fuente escrita a mano (`terminalFontCustom`), que va
delante de la familia elegida y de los respaldos de símbolos.

**Todo el color es editable (04-12).** Romen: «no puedo cambiar al 100 % los
colores, ese amarillo no se puede quitar» y «todos los temas deben ser 100 %
personalizables». El amarillo era el acento suave de «Alto contraste»
(`#4a3b00`), el fondo de lo activo: pestaña, botón o tema elegidos. Salía fijo
de la paleta del tema, y ningún color de Apariencia lo cambiaba. Ahora:

| Preferencia | Variable CSS | Qué pinta | De fábrica |
|---|---|---|---|
| `accentSoftColor` | `--accent-soft` | Fondo de lo activo | El acento suave del tema (lo rellena elegir un tema) |
| `uiDangerColor` | `--danger` | Errores, marca de orden fallida, pestaña que falló | `#e06c75` |
| `uiWarningColor` | `--warning` | Avisos y precauciones | `#e5c07b` |
| `uiSuccessColor` | `--success` | Correcto, pestaña que terminó bien | `#4ec9b0` |
| `uiFavoriteColor` | `--favorite` | Estrellas de favoritos | `#f2c94c` |
| `uiOnlineColor` | `--online` | Punto de «disponible» del selector | `#54d6b0` |

Los seis están en Apariencia junto a los demás colores. «Guardar como tema»
guarda también el fondo de lo activo, y «Restablecer › Tema y colores» los
devuelve a fábrica. El resaltado de búsqueda de la terminal (`searchDecorations`
en `src/lib/theme.ts`) ya no es un amarillo fijo: sale del acento y del fondo de
la terminal del usuario. Lo mismo vale para los brillos, los degradados y las
barras de desplazamiento, que ahora se calculan con `color-mix()` a partir de
las variables del tema. Una prueba de `test-frontend-logic` falla si un
componente vuelve a pintar con un color fijo. Solo se admiten las sombras y los
velos negros, que no dependen del tema, y los respaldos `var(--x, #…)`.

---

[← Todos los ajustes, con su tipo y su valor de fábrica](todos-los-ajustes-con-su-tipo-y-su-valor-de-fabrica.md) · [Ajustes que no se editan desde la interfaz →](ajustes-que-no-se-editan-desde-la-interfaz.md)
