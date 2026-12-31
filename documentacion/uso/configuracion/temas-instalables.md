# WTerminal · Temas

[WTerminal](../../../README.md) › [Documentación](../../README.md) › [Guía de uso](../README.md) › [Configuración](README.md)

Un tema cambia **la ventana entera**: qué botones hay, **dónde van** (barras,
menús, explorador, chat), qué forma tienen y, si los trae, sus colores. Con
«Tus colores» se queda con los de tu [estilo](estilos.md): cualquier tema va con
cualquier estilo.

Se hace con el editor de Ajustes o a mano: es un solo archivo
`.wterminal-theme` que se comparte tal cual. No lleva código, y todas las
funciones siguen ahí. Lo que tengas guardado no se toca y vuelve al quitarlo.

- [Usar uno](#usar-uno) · [Los diez de fábrica](#los-diez-de-fábrica)
- [Colores de un tema](#colores-de-un-tema)
- [Hacer uno con el editor](#hacer-uno-con-el-editor)
- [Plantillas](#plantillas) para copiar
- [El archivo, campo por campo](#el-archivo-campo-por-campo)
- [Qué no puede hacer un tema](#qué-no-puede-hacer-un-tema)

## Usar uno

| Qué | En Ajustes › Personalización › Temas | Escrito en la terminal |
|---|---|---|
| Ver los que hay | La lista | `:theme list` |
| Probarlo | «Probar» | `:theme <id>` |
| Cambiar sus colores, si trae varios | Sus muestras de color | `:theme style <estilo>` |
| Hacer uno | «Crear un tema» | |
| Cambiar uno | «Editar», o «Copiar y editar» en los de fábrica | |
| Instalar un archivo | «Instalar un tema…» | |
| Quitarlo | «Quitar el tema» | `:theme default` |
| Sacar su archivo | «Guardar copia…» | |
| Borrarlo de la lista | «Retirar» | |

Cada uno sale en una tarjeta con la ventana en pequeño. También están en la
paleta de comandos.

Un tema **se prueba antes de guardarse**: sale una barra con «Conservar» y
«Quitar el tema», y si en 20 segundos no se conserva se quita solo. Así, uno
que esconda los botones no te deja sin salida. Si ya lo habías conservado,
`:theme default` funciona aunque no se vea ningún botón.

Los instalados se guardan en `themes`, dentro de la carpeta de datos de
WTerminal, y viajan con «Exportar perfil». Al retirar uno, o al instalar otro
con el mismo `id`, el de antes queda al lado (`<id>.wterminal-theme.bak`).

### Los diez de fábrica

Cada uno trae sus colores y dos combinaciones más.

| Tema | Cómo queda la ventana | Otras combinaciones |
|---|---|---|
| **Esencial** | Solo la terminal, en tonos de tinta: el entorno arriba, las pestañas abajo y lo demás en dos menús. | Niebla, Arcilla |
| **Compacto** | Barras finas, iconos y letra pequeña, en pizarra y turquesa. Para pantallas pequeñas o ventanas a media pantalla. | Cobalto, Lima |
| **Pestañas laterales** | Las pestañas en una columna, con su nombre entero y un punto de color según el tipo de terminal. Para quien tiene muchas abiertas. | Glicina, Grosella |
| **Panorámico** | Los botones a la izquierda y las pestañas a la derecha, en azul marino: la terminal usa todo el alto. Para pantallas anchas. | Laguna, Crepúsculo |
| **Muelle** | Los paneles en un muelle abajo, cada uno de un color, y lo demás en tarjetas redondeadas. | Arrecife, Medianoche |
| **Puesto de mando** | Cada botón con su nombre en una columna y un fondo distinto para cada tipo de terminal. Para empezar sin adivinar iconos. | Radar, Titanio |
| **Editor** | Como un editor de código: las pestañas unidas a la terminal, el explorador a la izquierda y una barra de estado de color abajo. | Índigo, Terracota |
| **Copiloto** | Para trabajar con la IA: el chat a la izquierda, en burbujas, con su botón el primero; el explorador, a la derecha. | Aurora, Brasa |
| **Letra grande** | Negro y amarillo, botones altos con su nombre y letra grande. Fácil de ver y de tocar. | Cielo, Pradera |
| **Consola retro** | Una pantalla de plasma naranja: bordes dobles, líneas de barrido y botones entre corchetes. | Cian, Blanco |

## Colores de un tema

Los de fábrica los traen; en uno hecho a mano o con el editor son **opcionales**,
igual que sus combinaciones (`styles`). Mientras lo usas mandan los suyos, y en
su tarjeta salen «Original», cada combinación y «Tus colores», que deja los de tu
estilo.

| Lo que elijas | Qué se ve |
|---|---|
| **Original** | Los colores del tema, tal cual |
| **Una combinación** | Su acento sobre los colores del tema |
| **Una combinación**, con «Recolorear toda la interfaz con el estilo» | Todos sus colores: fondos, bordes, textos y terminal |
| **Tus colores** | Tu estilo, con sus casillas |
| Cualquiera, con «Alto contraste» | Lo mismo, llevado a negro, blanco y tonos legibles |

El banner se imprime también con el acento que se vea.

## Hacer uno con el editor

En Ajustes › Personalización › Temas, «Crear un tema» empieza de cero, «Copiar y
editar» parte de uno de fábrica y «Editar» sigue con uno tuyo. El editor va en
tres pasos, de arriba abajo:

1. **Elige qué quieres cambiar.** Están agrupados: todo el tema, la ventana, la
   terminal y lo que se abre encima.

   | Parte | Qué se cambia |
   |---|---|
   | Dónde va cada cosa | Todo junto, y en qué lado va cada barra, el explorador y el chat |
   | Barra de botones, Barra de pestañas | Sus botones, de uno en uno |
   | Todas las terminales | El fondo, la letra, el cursor, la selección y los 16 colores de los programas |
   | cmd · PowerShell · WSL, Git Bash y otras · REPL | Lo mismo, solo en esas pestañas, y la forma de su pestaña |
   | Explorador, Chat IA, Paneles | Sus barras, campos y botones, los archivos, los mensajes y las barras de desplazamiento |
   | Menús del clic derecho | Los de la terminal, las pestañas y el explorador: orden, grupos, rayas, textos e iconos |
   | Ventanas emergentes | La paleta de comandos, el historial y la guía |
   | Avisos | Las barras de aviso y sus botones |
   | Colores y estilos | Los colores del tema y sus combinaciones |
   | Datos y CSS | Nombre, autor, versión y CSS propio |
2. **Pulsa una pieza** de la vista previa, o elígela en la lista. Un punto (•)
   marca las que ya has cambiado.
3. **Cámbiala.** Debajo salen sus opciones por grupos (qué se ve, letra, colores,
   tamaño y espacio, borde y esquinas, sitio), y solo las que hacen algo en ella.
   - **Moverla**: arrástrala en la vista previa, o usa las flechas de «Orden», que
     enseña la barra o el menú del primero al último. Una raya separa el
     principio, el centro y el final. Un botón nunca sale de su barra.
   - «En un menú» lo recoge con otros en un botón que los despliega.

«Verlo también en la ventana mientras lo cambio» lo pone en la ventana de
verdad, con un aviso abajo para quitarlo. Al acabar, «Guardar», o «Guardar
copia…» para sacar el archivo y compartirlo.

Vaciar un campo, o «Como siempre», deja esa opción como de fábrica. Cerrar
Ajustes no pierde lo que lleves: sale «Seguir con…» hasta que lo guardes o lo
descartes. Al cerrar WTerminal sí se pierde lo que no hayas guardado.

## Plantillas

Las tres se pueden guardar tal cual como `mi-tema.wterminal-theme` e instalar;
una prueba comprueba que valen. Para partir de algo más trabajado, «Guardar
copia…» de cualquiera de los diez de fábrica.

### Solo colores, con dos estilos

```json
{
  "schemaVersion": 1,
  "id": "mis-colores",
  "name": "Mis colores",
  "version": "1.0.0",
  "colors": {
    "accentColor": "#7aa2f7", "accentSoftColor": "#283457",
    "uiBackgroundColor": "#0f1018", "uiSurfaceColor": "#1a1b26", "uiSurfaceAltColor": "#16161e", "uiBorderColor": "#33364d",
    "uiTextColor": "#dfe3f5", "uiMutedColor": "#9aa3c7",
    "terminalBackground": "#0f1018", "terminalForeground": "#dfe3f5", "terminalCursorColor": "#7aa2f7", "terminalSelectionColor": "#33467c"
  },
  "styles": [
    { "id": "menta", "name": "Menta", "colors": { "accentColor": "#73daca" } },
    {
      "id": "brasa",
      "name": "Brasa",
      "colors": {
        "accentColor": "#ff9e64", "uiBackgroundColor": "#140e0b", "uiSurfaceColor": "#1f1612", "uiSurfaceAltColor": "#1a120e",
        "uiBorderColor": "#4a3428", "terminalBackground": "#120c09"
      }
    }
  ]
}
```

«Menta» solo dice su acento: lo demás sale de los colores del tema.

### Solo colocación

```json
{
  "schemaVersion": 1,
  "id": "mi-colocacion",
  "name": "Mi colocación",
  "version": "1.0.0",
  "layout": { "toolbar": "left", "tabs": "bottom", "explorer": "right", "chat": "left", "buttons": "both" },
  "bars": {
    "toolbar": { "start": ["environment", "projects", "library"], "end": ["settings", "menu:mas"] }
  },
  "menus": {
    "mas": { "label": "Más", "icon": "dots", "items": ["dependencies", "refresh"] }
  }
}
```

### Completa: todos los apartados

```json
{
  "schemaVersion": 1,
  "id": "mi-tema",
  "name": "Mi tema",
  "version": "1.0.0",
  "author": "Tu nombre",
  "description": "Qué cambia, en una frase.",
  "colors": {
    "accentColor": "#c792ea", "accentSoftColor": "#3a2a4d",
    "uiBackgroundColor": "#0e0b14", "uiSurfaceColor": "#1a1523", "uiSurfaceAltColor": "#15111d", "uiBorderColor": "#3b3150",
    "uiTextColor": "#ece6f5", "uiMutedColor": "#a99fbd",
    "uiDangerColor": "#ff7b85", "uiWarningColor": "#f0c674", "uiSuccessColor": "#6fdc9a", "uiFavoriteColor": "#f7d154", "uiOnlineColor": "#5fe0c0",
    "terminalBackground": "#0c0911", "terminalForeground": "#ece6f5", "terminalCursorColor": "#c792ea", "terminalSelectionColor": "#4b3568"
  },
  "ansi": [
    "#241d31", "#ff7b85", "#6fdc9a", "#f0c674", "#82aaff", "#c792ea", "#5fd7e0", "#d5cce2",
    "#6f6485", "#ff9da4", "#92e8b4", "#f7d99a", "#a6c2ff", "#dab4f2", "#8ce5eb", "#ffffff"
  ],
  "styles": [
    { "id": "mar", "name": "Mar", "colors": { "accentColor": "#5fb8ff", "uiBackgroundColor": "#081018", "uiSurfaceColor": "#0f1b28", "uiBorderColor": "#25405c" } }
  ],
  "layout": { "toolbar": "top", "tabs": "bottom", "explorer": "left", "chat": "right", "buttons": "icon" },
  "bars": {
    "toolbar": { "start": ["environment"], "center": ["projects", "library", "dependencies"], "end": ["favorites", "refresh", "settings", "language"] },
    "tabs": { "start": ["tab-list", "new-tab", "running"], "end": ["menu:vista", "chat-toggle"] },
    "terminal-menu": { "start": ["menu-paste", "menu-copy"], "end": ["menu-settings"] }
  },
  "menus": {
    "vista": { "label": "Vista", "icon": "columns", "items": ["explorer-toggle", "split", "unsplit"] }
  },
  "parts": {
    "toolbar": { "size": 48, "background": "uiSurfaceAltColor" },
    "projects": { "content": "both", "icon": "bolt", "label": "Trabajos", "radius": 10, "background": "uiSurfaceColor", "hoverBackground": "accentSoftColor", "activeBackground": "accentColor", "activeColor": "uiBackgroundColor" },
    "settings": { "content": "icon", "icon": "M8 2v12M2 8h12M4 4l8 8M12 4l-8 8", "size": 34, "iconSize": 20 },
    "menu:vista": { "content": "text", "bold": true },
    "tab": { "radius": 8, "uppercase": true, "fontSize": 11 },
    "terminal": { "radius": 10, "borderWidth": 1, "borderColor": "uiBorderColor" },
    "panel": { "radius": 14 },
    "panel-button": { "radius": 8 },
    "tab@cmd": { "italic": true },
    "menu-item": { "radius": 6 },
    "menu-paste": { "icon": "check", "bold": true },
    "notice": { "paddingY": 10 },
    "menu-separator": { "thickness": 2, "background": "accentColor" },
    "scrollbar": { "thickness": 8, "radius": 4, "background": "accentColor" },
    "chat-question": { "background": "accentSoftColor", "paddingX": 8, "radius": 8, "radiusBottomRight": 0 },
    "explorer-item": { "borderBottom": 1, "borderStyle": "dotted" },
    "dialog": { "radius": 14, "shadow": 24, "gradient": "uiBackgroundColor" }
  },
  "shells": {
    "cmd": { "colors": { "terminalBackground": "#101010", "terminalForeground": "#d8d8d8" } },
    "repl": { "colors": { "terminalCursorColor": "#5fe0c0" } }
  },
  "css": "[data-part='panel'], [data-part='menu'] { box-shadow: 0 16px 40px rgb(0 0 0 / 45%); }"
}
```

## El archivo, campo por campo

Solo son obligatorios `schemaVersion` (siempre 1), `id`, `name` y `version`. Lo
que no digas queda como siempre. Si algo no vale, al instalarlo o guardarlo se
dice qué campo es. Instalar otra vez el mismo `id` lo actualiza.

El orden en que se aplica es: `colors` (o el estilo) → `layout` y `bars` →
`parts` → `css`, que manda sobre las fichas.

### `layout`: dónde va cada parte

| Campo | Valores (el primero es el de siempre) |
|---|---|
| `toolbar` | `top`, `bottom`, `left`, `right` |
| `tabs` | `top`, `bottom`, `left`, `right` |
| `explorer` | `left`, `right` |
| `chat` | `right`, `left` |
| `buttons` | `auto` (texto, o icono si no cabe), `icon`, `both`: los de Proyectos, Biblioteca, Entorno y Ajustes |

### `colors` y `ansi`

| Nombre | Qué pinta |
|---|---|
| `accentColor`, `accentSoftColor` | Lo que destaca, y el fondo de lo que está abierto |
| `uiBackgroundColor`, `uiSurfaceColor`, `uiSurfaceAltColor` | Fondo de la ventana, de los paneles y de las barras |
| `uiBorderColor` | Bordes |
| `uiTextColor`, `uiMutedColor` | Texto y texto secundario |
| `uiDangerColor`, `uiWarningColor`, `uiSuccessColor` | Errores, avisos y lo que salió bien |
| `uiFavoriteColor`, `uiOnlineColor` | Favoritos y lo que está en marcha |
| `terminalBackground`, `terminalForeground` | Fondo y letra de la terminal |
| `terminalCursorColor`, `terminalSelectionColor` | Cursor y selección |

Todos en `#rrggbb`. `ansi` son los 16 colores con los que pintan los programas,
en su orden (negro, rojo, verde, amarillo, azul, magenta, cian, blanco y los
mismos en claro), o ninguno.

### `styles`: otros colores para el mismo tema

Una lista de hasta 24. Cada uno lleva `id`, `name` (hasta 40 caracteres) y
`colors`, donde solo es obligatorio `accentColor`; `ansi` es opcional. Lo que un
estilo no diga sale de los `colors` del tema, y el fondo de lo abierto, el
cursor y la selección, de su acento. El `id` no puede ser `user`, que es «Tus
colores».

### `bars`: qué botón va en cada sitio

Cada barra tiene tres sitios, `start`, `center` y `end`. Un botón solo puede ir
en la suya y una vez. Los que no nombres siguen en su sitio de siempre, así que
uno que llegue con otra versión de WTerminal no se pierde.

| Barra | `start` de fábrica | `center` | `end` |
|---|---|---|---|
| `toolbar` | `environment`, `refresh`, `favorites` | — | `projects`, `library`, `dependencies`, `settings`, `language` |
| `tabs` | `explorer-toggle`, `split`, `unsplit`, `tab-list`, `new-tab`, `running` | — | `chat-toggle` |
| `explorer` | `explorer-up`, `explorer-follow`, `explorer-refresh`, `explorer-cd` | — | `explorer-close` |
| `explorer-actions` | `new-folder`, `new-file`, `open-system` | — | — |
| `chat` | `chat-tabs`, `chat-new` | — | `chat-history`, `chat-close` |

Los menús del botón derecho van igual. Sus tres sitios son grupos, con una raya
entre ellos:

| Menú | `start` de fábrica | `end` |
|---|---|---|
| `terminal-menu` | `menu-copy`, `menu-cut`, `menu-delete`, `menu-paste`, `menu-select-all`, `menu-search`, `menu-clear`, `menu-save-output`, `menu-copy-output`, `menu-settings` | `menu-open-directory` |
| `tab-menu` | `tab-rename`, `tab-colors`, `tab-split`, `tab-close` | — |
| `explorer-menu` | `entry-open`, `entry-system`, `entry-size`, `entry-rename`, `entry-copy`, `entry-cut`, `entry-trash`, `entry-paste` | — |

Las opciones de la terminal que tengas apagadas en Ajustes › Terminal siguen sin
salir, las ponga donde las ponga el tema.

### `menus`: varios botones en uno

La clave es su `id`; se coloca en una barra como `menu:<id>`. Lleva `label` (hasta
40 caracteres), `icon` (opcional) e `items`, botones de esa misma barra. No pueden
ir en un menú los que ya despliegan algo o son una lista: `environment`, `favorites`, `language`, `tab-list`, `chat-tabs`.
Los del botón derecho tampoco llevan otros dentro.

### `shells`: colores para una clase de terminal

La clave es `cmd`, `powershell`, `bash` (también WSL, Git Bash, zsh, fish, sh y
Android) o `repl` (Python, Node y los demás). Lleva `colors`, con los cuatro que
empiezan por `terminal`, y `ansi`, con los 16 o ninguno. Lo que no diga es como en
todas. Son colores fijos: se ven en el «Original» sin alto contraste.

### `parts`: cómo se ve cada pieza

La clave es una **zona**, un **botón** (los de la tabla de `bars`) o un **menú**
del tema (`menu:<id>`). `tab` y `terminal` admiten además una clase de terminal
detrás, como `tab@cmd` o `terminal@repl`. Las zonas son también los valores de `data-part` para el CSS:

| Zona | Qué es |
|---|---|
| `toolbar` | La barra con el selector de entorno y los botones |
| `tabs` | La tira de pestañas |
| `tab` | Una pestaña; la activa lleva `aria-selected="true"` |
| `workspace` | Todo lo que hay entre las barras |
| `terminals` | La rejilla de terminales |
| `terminal` | Una casilla de la rejilla |
| `explorer` | El explorador de archivos |
| `explorer-bar` | Su barra de navegación |
| `explorer-actions` | Su fila de carpeta y archivo nuevos |
| `chat` | El chat lateral |
| `chat-bar` | Su barra |
| `chat-tab` | Cada pestaña de los chats |
| `chat-options` | La zona de agente, modelo y permisos |
| `chat-select` | Sus listas (solo en `parts`) |
| `panel` | Proyectos, Biblioteca, Entorno y dependencias, y Ajustes |
| `panel-header` | La cabecera de esos paneles |
| `panel-button` | Sus botones (solo en `parts`) |
| `panel-field` | Sus campos y desplegables (solo en `parts`) |
| `menu` | Los menús: los del botón derecho y los de las barras |
| `menu-item` | Todas sus opciones (solo en `parts`) |
| `menu-separator` | Las rayas de los menús del botón derecho (solo en `parts`) |
| `explorer-path` | La ruta del explorador |
| `explorer-item` | Cada archivo y carpeta |
| `chat-question` | Tus mensajes en el chat |
| `chat-answer` | Sus respuestas |
| `chat-code` | Los bloques de código de una respuesta |
| `chat-footer` | La zona de abajo, con el campo y las casillas |
| `chat-button` | Enviar, Copiar y los demás botones (solo en `parts`) |
| `chat-field` | Donde se le escribe |
| `search` | El buscador de la terminal |
| `scrollbar` | Las barras de desplazamiento, también la de la terminal (solo en `parts`) |
| `notice` | Las barras de aviso, menos las que piden permiso |
| `notice-button` | Sus botones (solo en `parts`) |
| `dialog` | Las ventanas emergentes: paleta, historial y guía |
| `dialog-field` | Su campo de texto (solo en `parts`) |
| `dialog-item` | Sus opciones (solo en `parts`) |

Los números van en píxeles, menos `opacity`:

| Propiedad | Límites | Qué cambia |
|---|---|---|
| `size` | 16 a 72 | Alto; en un botón, también el ancho mínimo. En los de paneles, menús, avisos, ventanas emergentes y chat es el alto mínimo: crecen si su texto ocupa dos líneas |
| `width` | 24 a 480 | Ancho; en una barra puesta en columna, su grosor |
| `fontSize` | 8 a 28 | Tamaño de la letra |
| `iconSize` | 8 a 48 | Tamaño del icono |
| `paddingX` | 0 a 48 | Relleno a los lados |
| `paddingY` | 0 a 32 | Relleno arriba y abajo |
| `marginLeft` | 0 a 120 | Margen izquierdo |
| `marginRight` | 0 a 120 | Margen derecho |
| `marginTop` | 0 a 60 | Margen de arriba |
| `marginBottom` | 0 a 60 | Margen de abajo |
| `gap` | 0 a 48 | Separación entre lo de dentro |
| `radius` | 0 a 36 | Redondez de las esquinas |
| `radiusTopLeft`, `radiusTopRight`, `radiusBottomLeft`, `radiusBottomRight` | 0 a 36 | Una sola esquina |
| `borderWidth` | 0 a 8 | Grosor del borde |
| `borderTop`, `borderBottom`, `borderLeft`, `borderRight` | 0 a 8 | El borde de un solo lado |
| `letterSpacing` | 0 a 8 | Espacio entre letras |
| `shadow` | 0 a 32 | Difuminado de la sombra |
| `opacity` | 40 a 100 | Opacidad, en tanto por ciento |
| `thickness` | 1 a 24 | Grosor de `menu-separator` y de `scrollbar` |

`menu-separator` lleva además `background`, `radius` y sus márgenes; `scrollbar`,
`background`, `hoverBackground` y `radius`.

| Propiedad | Valores | Qué cambia |
|---|---|---|
| `content` | `icon`, `text`, `both` | Qué enseña un botón. Solo con icono, su nombre sale al pasar el ratón |
| `icon` | Uno de la lista de abajo, o un trazado | El dibujo del botón |
| `label` | De 1 a 40 caracteres | El texto del botón, en lugar del suyo (deja de traducirse) |
| `hidden` | `true`, `false` | Quita el botón; la función sigue en la paleta, los atajos y las órdenes `:` |
| `font` | El nombre de una fuente instalada | La letra; si no está, la de la interfaz |
| `bold`, `italic`, `uppercase` | `true`, `false` | Negrita, cursiva y mayúsculas |
| `textAlign` | `left`, `center`, `right` | La alineación de lo de dentro |
| `borderStyle` | `solid`, `dashed`, `dotted`, `double` | El trazo del borde |
| `iconSide` | `left`, `right`, `top`, `bottom` | A qué lado del texto va el icono |
| `color`, `background`, `borderColor` | Un color | En reposo |
| `gradient` | Un color | El de abajo del fondo, que pasa del uno al otro |
| `iconColor`, `shadowColor` | Un color | El del icono y el de la sombra |
| `hoverColor`, `hoverBackground`, `hoverBorderColor` | Un color | Con el ratón encima (botones y pestañas) |
| `activeColor`, `activeBackground`, `activeBorderColor` | Un color | Cuando está abierto (botones y pestañas) |

**Un color** es `#rrggbb`, `transparent` o **el nombre de uno de `colors`**, como
`"accentColor"`. Mejor por su nombre: así la pieza cambia con los estilos, con
«Tus colores» y con el alto contraste. Los `#rrggbb` de una pieza solo se usan en
el «Original» sin alto contraste, porque en los demás desentonarían.

**Los iconos** de la lista:
`folder`, `folder-plus`, `file`, `file-plus`, `book`, `box`, `sliders`, `gear`, `globe`, `refresh`, `terminal`, `columns`, `square`, `grid`, `list`, `menu`, `dots`, `plus`, `minus`, `close`, `check`, `search`, `arrow-up`, `arrow-down`, `arrow-left`, `arrow-right`, `target`, `external`, `clock`, `sparkles`, `chat`, `robot`, `star`, `heart`, `home`, `bolt`, `cloud`, `code`, `wrench`, `play`, `shield`, `moon`, `sun`.

Uno propio es el atributo `d` de un `<path>` de un SVG de 16 × 16, dibujado con
línea: solo sus letras de trazado y números, hasta 4000 caracteres.

### `css`: lo que no cubren las fichas

Las anclas son dos y no cambian entre versiones: `data-part`, con las zonas de
arriba, y `data-control`, con el nombre de cada botón. Las pestañas y las
terminales llevan también `data-shell`, y las barras `toolbar` y `tabs`,
`data-column` cuando van a un lado: así una regla pensada para la columna no
estropea la barra si alguien la pone arriba. Las clases internas
(`.tab-strip`, `.cell`…) sí pueden cambiar.

```css
[data-part='tab'][aria-selected='true'] { box-shadow: inset 0 2px var(--accent); }
[data-control='settings']:hover { transform: rotate(20deg); }
```

Las variables de color (`--app-bg`, `--surface`, `--surface-alt`, `--border`,
`--text`, `--muted`, `--accent`, `--accent-soft`, `--danger`, `--warning`,
`--success`, `--terminal-bg`…) ya llevan los que toquen. Dentro de una pieza con
`color` en su ficha, `--text` y `--muted` son los de esa pieza.

## Qué no puede hacer un tema

Los temas los escribe cualquiera, así que tienen límites
(`src-tauri/src/config/skins.rs` y `src/lib/skin.ts`):

- **Nada de red ni de código.** `@import` se rechaza y `url()` solo admite
  imágenes incrustadas (`data:image/…`). El archivo no pasa de 256 KB, y se
  pueden tener 64 instalados.
- **No toca lo que pide permiso.** Las peticiones de una IA, los avisos de
  administrador, la confirmación de enlaces, los diálogos de restablecer e
  instalar, y las barras de prueba y del editor (`data-protected`) quedan fuera de
  su alcance: se ven con los colores de tu estilo, nunca con los del tema, y por
  encima.
- **No saca un botón de su barra**, ni lo repite.
- **No tapa paneles ni menús**: su `z-index` se limita a 40.
- `!important` se ignora.
- **Solo llega a lo que hay dentro de la ventana**: las reglas para `html`, `body`
  o `main` no hacen nada. Para el fondo general usa `colors`.
- No cambia el tamaño de letra de la terminal ni el de la interfaz: eso es
  tuyo, en Ajustes.

---

[← Estilos](estilos.md) · [Ajustes que no se editan desde la interfaz →](ajustes-que-no-se-editan-desde-la-interfaz.md)
