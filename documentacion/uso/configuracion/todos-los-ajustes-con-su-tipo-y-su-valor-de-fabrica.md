# WTerminal · Todos los ajustes, con su tipo y su valor de fábrica

[WTerminal](../../../README.md) › [Documentación](../../README.md) › [Guía de uso](../README.md) › [Configuración](README.md)

## 7. Todos los ajustes, con su tipo y su valor de fábrica

| Clave | Tipo · rango | Por defecto |
|---|---|---|
| `language` | `auto` \| 15 idiomas disponibles | `auto` |
| `defaultEnvironmentId` | id de entorno | `""` (automático) |
| `themeId` | `silver`, `winslim`, `ocean`, `forest`, `amber`, `violet`, `nordic`, `crimson`, `matrix`, `contrast`, `slate`, `plum`, `teal` o el id `custom-…` de un tema propio | `silver` |
| `themeRecolorAll` | booleano: el tema recolorea fondos, superficies y texto y no solo el acento | `false` |
| `customThemes` | hasta 24 temas propios (`id`, `label`, `palette` con los 11 colores, `ansi` opcional) | `[]` |
| `accentColor` | `#rrggbb` | `#b8bec6` |
| `terminalBackground` | `#rrggbb` | `#0d0d0d` |
| `terminalForeground` | `#rrggbb` | `#d4d4d4` |
| `terminalAnsiColors` | 16 colores `#rrggbb` (negro… blanco brillante) o vacío para los de xterm | `[]` |
| `terminalFontCustom` | nombre de una fuente instalada (letras, números, espacios y `-_.`), delante de la familia elegida | `""` |
| `terminalFontFamily` | Sistema, JetBrains Mono, Fira Code, Hack, Source Code Pro, IBM Plex Mono, Iosevka, Victor Mono, Ubuntu Mono, Inconsolata, Monaspace, Meslo o monoespaciada genérica | `ubuntu-mono` |
| `terminalFontSize` | 10–24 | `12` |
| `terminalLineHeight` | 0.9–5 | `1.2` |
| `terminalLetterSpacing` | −1–3 | `0` |
| `terminalCursorStyle` | `block`, `bar`, `underline`, `beam`, `underline-thick` | `block` |
| `terminalFontWeight` | `light`, `normal`, `medium`, `semibold`, `bold` | `normal` |
| `terminalCursorBlink` | booleano | `true` |
| `terminalLinks` | booleano: URL y OSC 8 clicables con Ctrl+clic | `true` |
| `terminalLinksConfirm` | booleano: confirmar con el destino a la vista antes de abrir | `true` |
| `pythonReplVisibleWidth` | booleano, solo Windows: el REPL de Python (su pestaña o `python`/`py` tecleado en la shell) usa el ancho visible y no la reserva de 1024 columnas. Se nota siempre: sus líneas largas (`print`, `help()`) se parten en el borde en vez de seguir hacia la derecha. Con `pyreadline3` además evita que teclear vaya a 2-3 letras por segundo ([Problemas conocidos](../problemas-conocidos/README.md#problemas-conocidos)) | `true` |
| `actionCommandsAtOnce` | booleano: la orden de una acción (instalar, actualizar…) aparece entera de una vez, en vez de verse escribir como la repinta la shell | `true` |
| `keepActionCommandLine` | booleano: la línea que teclea una acción se queda a la vista (de fábrica se borra porque la orden ya sale en la cabecera; 22-11). Desde el 13-12 vale también para las órdenes internas (`:theme`, `:banner`…): encendido, la orden se queda en su línea detrás del prompt, como una escrita a mano; apagado, se repite atenuada encima de su respuesta | `false` |
| `aiKeyOffer` | booleano, en Windows y en Linux con `secret-tool`: si una IA (Grok, Codex…) acaba al abrirse pidiendo su clave de API, la pestaña ofrece meterla y la guarda cifrada (`environments/ai_keys.rs`) | `true` |
| `agentChat` | booleano: el chat lateral con los agentes de IA (`:chat`, paleta, atajo) | `true` |
| `agentChatAdvisor` | booleano, modo consejero: al fallar una orden, la pestaña ofrece preguntar al agente con la orden y su salida; solo deja la pregunta escrita en el chat, nunca la manda sola. No vale en todas las shells, porque depende de las marcas OSC 133 (`terminalCommandMarks`): sí en PowerShell y bash (Git Bash, WSL con bash); en cmd solo cuando la orden no existe (mensaje 9009 de Windows, `terminal/cmd_failure.rs`); no en zsh, fish ni sh (WSL con zsh, como Kali) salvo que la shell emita las marcas por su cuenta, ni dentro de un REPL (Python, Node…) o una IA de terminal | `true` |
| `agentChatCanEdit` | booleano: el chat deja elegir los modos que editan («Aceptar ediciones», que pasa a ser el de fábrica, y «Auto»). Apagado, solo leen (Manual y Plan) | `false` |
| `agentGuideLanguage` | `en` (de fábrica), `es` o `auto`: el idioma de la guía que WTerminal da a las IA (no el de su respuesta: la guía le dice el idioma del usuario y que conteste en él). En inglés la siguen mejor y gasta menos; `auto` la da en español si la interfaz lo está (13-12) | `"en"` |
| `agentTabGuide` | booleano: al abrir la pestaña de una IA, su guía de WTerminal, una vez (Claude Code y Codex como instrucciones de arranque; Gemini y Qwen como primer mensaje) | `true` |
| `agentControl` | booleano: las IA que lanza WTerminal pueden manejarlo con `wterminal --ctl` (órdenes internas y acciones del catálogo; lo que cambia el equipo o los ajustes pide permiso; nunca los permisos del chat ni la seguridad). Se aplica al reiniciar | `true` |
| `offerGsudo` | booleano: si hay NSudo y WTerminal no puede abrirlo, un aviso ofrece instalar gsudo | `true` |
| `offerShellAssist` | booleano: si a la pestaña activa le falta su ayudante de sugerencias (Clink, PSReadLine, ble.sh), un aviso ofrece instalarlo | `true` |
| `agentChatGuide` | booleano: con cada pregunta del chat va, oculta, la guía corta de WTerminal para el agente (que proponga sus funciones antes que winget, apt o pip a pelo, y cómo pedir la guía entera con `wterminal --agent-guide`). Ollama no la recibe | `true` |
| `agentChatAllowBypass` | booleano: el chat deja elegir «Omitir permisos» (el agente hace todo sin preguntar, órdenes incluidas). Pide también `agentChatCanEdit`; nunca es el modo de fábrica | `false` |
| `agentChatRemember` | booleano: el chat manda con cada pregunta las últimas 6 vueltas de la conversación, para que el agente la recuerde; «Nueva conversación» la borra | `true` |
| `showAgentChatButton` | booleano: el botón ✦ al final de la fila de pestañas, que abre y cierra el chat de agentes (sin él, `:chat`, la paleta o su atajo) | `true` |
| `terminalScrollSensitivity` | 1–10 | `3` |
| `copyOnSelect` | booleano | `true` |
| `terminalPadding` | 4–24 | `10` |
| `terminalScrollback` | 1000–100000. Con presupuesto de memoria (`scrollbackForColumns`, unos 20M celdas ≈ 240 MB): xterm guarda cada fila al ancho de la rejilla, así que con la reserva horizontal por encima de 2048 columnas se conservan menos líneas (5120 a 4096, 1280 a 16384, nunca menos de 500). Se fija antes de cada cambio de ancho; sin él, compilar con cargo en modo detallado (órdenes de rustc de miles de columnas) dejaba la interfaz sin memoria (28-11). Con 40M celdas aún llegaba a 2,9 GB: cada cambio de ancho tiene a la vez el búfer viejo y el nuevo | `10000` |
| `fastfetchColor` | `#rrggbb` | color del banner de información del sistema |
| `terminalCursorColor` | `#rrggbb` | color del cursor |
| `uiDensity` | `comfortable`, `compact`: separaciones y margen mínimo de cada control respecto al borde de su panel (`--space-min`: 8 px en cómoda, 4 px en compacta, nunca 0) | `comfortable` |
| `uiScale` | 80–500 (%), escrito en un cuadro numérico (se aplica con Intro o al salir de él): tamaño de barra, pestañas, explorador, avisos, paleta y contenido de los paneles; las casillas de terminal no se escalan. Por encima del 200 % se aplica como mucho lo que deja la interfaz en 480 px de ancho (`effectiveUiScale`) y Ajustes lo avisa. Con la barra estrecha (640 px de CSS o menos: una ventana pequeña o el 137 % en una de 800), Proyectos, Biblioteca, Dependencias y Ajustes pasan a icono, con su nombre en un aviso propio que sale enseguida bajo el botón al pasar el ratón o llegar con el teclado (`data-tip`; el `title` nativo de WebView2 tardaba, a veces no salía y se perdía entre botones pegados, 14-11; lo llevan también ⟳ y el de idioma), y el selector de entorno recupera el sitio (antes se quedaba en «(»). Lo comprueba `test:toolbar-layout`. Atajos `Ctrl+Alt+=`, `Ctrl+Alt+-` (pasos de 10), `Ctrl+Alt+0` y paleta | `100` |
| `githubSessionMode` | `onExhausted`, `always`, `never`: cuándo usar la sesión de `gh` en Explorar GitHub | `onExhausted` |
| `suggestRepositoryImport` | booleano: sugerir importar el repositorio de GitHub de la carpeta de una pestaña | `true` |
| `externalControl` | booleano: otros programas (el Explorador, el sistema, `wterminal open`) abren pestañas en la ventana abierta por su tubería de control. Apagado, la tubería contesta `disabled` y cada petición abre su propia ventana | `true` |
| `externalOpenTarget` | `tab` (pestaña nueva en la ventana abierta) o `window` (ventana nueva): dónde cae lo que se abre desde fuera sin `--window` | `tab` |
| `associationEditor` | orden del verbo «Abrir con WTerminal» de los scripts, con `{file}` (la ruta, citada para la shell); hasta 400 caracteres, una línea. Vacía: solo una pestaña en su carpeta | `""` |
| `scriptRunCommands` | cómo ejecuta «Ejecutar en WTerminal» las extensiones que WTerminal no conoce o que se quieren de otra forma: una línea `ext=orden {file}` por extensión (hasta 32; las que no se entienden se descartan) | `mysh=mysh {file}` |
| `lowPowerMode` | booleano: modo de bajo consumo. La precarga del catálogo de Dependencias no se hace al arrancar (se construye al abrir el panel), la comprobación de actualizaciones de WinGet espera dos minutos y las sondas de ecosistema van de una en una. Se aplica en el siguiente arranque | `false` |
| `probeLowPriority` | booleano: las sondas de detección (versiones de lenguajes, IA, gestores de paquetes, WinGet) corren con prioridad baja para ceder el paso a las pestañas. 26-11: con todas a la vez y prioridad normal, cmd sacaba 49 líneas por segundo durante la detección del arranque y 153 después. Solo las sondas (`run_with_timeout` y `output_text_probe`), nunca los programas que abre el usuario. Casilla: General › «Detectar entornos con prioridad baja» | `true` |
| `probeMaxParallel` | número de 0 a 64: cuántas sondas corren a la vez. 0 es automático (`process::probe_parallel_limit`): una con el modo de bajo consumo y, si no, la mitad de los hilos de la CPU. El límite se lee en cada sonda: un cambio vale sin reiniciar. Su plazo cuenta desde que le toca, no desde la cola. Lo que pide el usuario (Mi GitHub, Git de Proyectos, la sugerencia de importar) no hace cola (`process::interactive`). Va con la prioridad baja: sola, con la CPU ocupada en un equipo de 2 núcleos, la detección casi no avanzaba (por eso `configure_background_command` deja la prioridad normal al resto de procesos ocultos) | `0` |
| `lowPowerSuggest` | booleano: sugerir abajo el modo de bajo consumo cuando el equipo tiene 2 hilos de CPU o menos, menos de 8 GB de memoria, o la primera pestaña tarda más de 8 s en dar el prompt (una vez por sesión; «No volver a sugerir» lo apaga). Casilla: General › «Sugerir el modo de bajo consumo» | `true` |
| `checkUpdatesOnStartup` | booleano: buscar una versión nueva de WTerminal en GitHub al arrancar ([Privacidad y red](privacidad-y-red.md#11-privacidad-y-red)) | `true` |
| `checkPackageUpdatesOnStartup` | booleano: preguntar al gestor de paquetes por actualizaciones al arrancar | `true` |
| `webview2Missing` | `ask`, `download`, `never`: qué hace el arranque de Windows si falta WebView2 | `ask` |
| `showSystemBanner` | booleano | `true` |
| `bannerHiddenItems` | lista de campos, guardada siempre en el orden del banner: ocultar y volver a mostrar un campo deja el ajuste como estaba | `host,kernel,environment,motherboard,gpu,storage,datetime` (**Solo esencial**, 5–8 líneas) |
| `bannerImage` | booleano: imagen a la izquierda del banner | `true` |
| `bannerImageColumns` | 8–40: columnas de la imagen (más 2 de separación) | `20` |
| `bannerImagePath` | ruta absoluta de una imagen propia; vacío = logo de la app | `""` |
| `scriptsHereDepth` | 0–10 | `3` |
| `autoStartDocker` | booleano | `true` |
| `exclusiveAccordionGroups` | booleano | `true` |
| `autoOpenFirstGroup` | booleano | `false` |
| `fileManagerId` | id de gestor | `""` |
| `viewportCols` | 20–1000 | `80` |
| `viewportRows` | 5–500 | `24` |
| `defaultScriptEnvironmentId` | id de entorno | `""` (automático) |
| `shellAssistSuggestionColor`, `shellAssistCommandColor`, `shellAssistArgumentColor`, `shellAssistErrorColor` | `#rrggbb` o vacío (el de cada herramienta) | `""` |
| `shellAssistSuggestionItalic` | booleano | `false` |
| `shellAssistSyntax` | booleano: colorear órdenes y argumentos | `true` |
| `shellAssistListView` | booleano: predicciones en lista en PowerShell (sin PSReadLine 2.2+ no hace nada) | `true` |
| `toolchainStoreEnabled` | booleano: carpeta propia `entornos` | `true` |
| `toolchainStoreDir` | ruta absoluta o vacía (la de fábrica) | `""` |
| `toolchainStoreDownloads`, `toolchainStoreAiModels` | booleanos: categorías activas de la carpeta propia | `true` |
| `toolchainStoreTools`, `toolchainStoreReplHistory` | booleanos: herramientas nuevas (con sus `bin` en el PATH) e historial de los REPL en la carpeta propia | `true` |
| `toolchainStoreToolchains` | booleano: toolchains completas (rustup, cargo, GOPATH, Gradle, .NET, Android) en la carpeta propia, solo si no estaban instaladas | `true` |
| `clearReprintBanner` | booleano: `clear`/`cls` vuelve a pintar el mismo banner (fastfetch) tras limpiar la pantalla | `true` |
| `showDependenciesPanel` | booleano: botón de Entorno y dependencias en la barra | `true` |
| `showProjectsPanel` | booleano: botón de Proyectos en la barra | `true` |
| `showScriptsPanel` | booleano: botón de la Biblioteca en la barra | `true` |
| `showQuickActions` | booleano: acciones rápidas bajo el banner | `true` |
| `ltoolsEnabled` | booleano: integración experimental de LTools en la Biblioteca | `false` |
| `showExplorerPanel` | booleano: explorador de archivos lateral | `true` |
| `showTabBar` | booleano: fila de pestañas | `true` |
| `showEnvironmentSelector` | booleano: selector de entorno de la barra | `true` |
| `showRefreshButton` | booleano: botón ⟳ de volver a detectar entornos | `true` |
| `showLanguageButton` | booleano: botón de idioma de la barra | `true` |
| `terminalOnlyMode` | booleano: modo de pantalla limpia: solo la terminal, sin barras (se sale con su atajo o `:settings`) | `false` |
| `showTerminalOnlyGuide` | booleano: la guía del modo de pantalla limpia con su atajo de salida; su «No volver a mostrar» la apaga y se vuelve a encender con su casilla («Guía visible en pantalla limpia») o desde Ajustes › Avisos | `true` |
| `startMaximized` | booleano: la ventana arranca maximizada | `false` |
| `startAsAdmin` | booleano: solo Windows: al arrancar sin permisos de administrador, se relanza con el UAC; si se cancela, sigue sin elevar | `false` |
| `manualAliasesText` | texto: alias propios, uno por línea (`nombre=orden`) | `""` |
| `favoriteReplIds` | ids de REPL separados por comas que salen arriba en el selector | `""` |
| `hiddenEnvironmentIds` | ids de entorno separados por comas que no salen en el selector | `""` |
| `shortcutCommandPalette` | atajo: Abrir la paleta de comandos (vacío = sin tecla; ver [Atajos de teclado](../atajos/README.md#atajos-de-teclado)) | `Ctrl+Shift+P` |
| `shortcutNewTab` | atajo: Nueva pestaña (vacío = sin tecla; ver [Atajos de teclado](../atajos/README.md#atajos-de-teclado)) | `Ctrl+Shift+T` |
| `shortcutNextTab` | atajo: Pestaña siguiente (vacío = sin tecla; ver [Atajos de teclado](../atajos/README.md#atajos-de-teclado)) | `Ctrl+Tab` |
| `shortcutPreviousTab` | atajo: Pestaña anterior (vacío = sin tecla; ver [Atajos de teclado](../atajos/README.md#atajos-de-teclado)) | `Ctrl+Shift+Tab` |
| `shortcutCyclePanes` | atajo: Dividir terminales (vacío = sin tecla; ver [Atajos de teclado](../atajos/README.md#atajos-de-teclado)) | `Ctrl+Shift+Backslash` |
| `shortcutToggleExplorer` | atajo: Mostrar explorador (vacío = sin tecla; ver [Atajos de teclado](../atajos/README.md#atajos-de-teclado)) | `Ctrl+Shift+E` |
| `shortcutToggleTerminalOnly` | atajo: Modo terminal limpia (vacío = sin tecla; ver [Atajos de teclado](../atajos/README.md#atajos-de-teclado)) | `Ctrl+Shift+M` |
| `shortcutPaneLeft` | atajo: Foco a la izquierda (vacío = sin tecla; ver [Atajos de teclado](../atajos/README.md#atajos-de-teclado)) | `Ctrl+Alt+ArrowLeft` |
| `shortcutPaneRight` | atajo: Foco a la derecha (vacío = sin tecla; ver [Atajos de teclado](../atajos/README.md#atajos-de-teclado)) | `Ctrl+Alt+ArrowRight` |
| `shortcutPaneUp` | atajo: Foco arriba (vacío = sin tecla; ver [Atajos de teclado](../atajos/README.md#atajos-de-teclado)) | `Ctrl+Alt+ArrowUp` |
| `shortcutPaneDown` | atajo: Foco abajo (vacío = sin tecla; ver [Atajos de teclado](../atajos/README.md#atajos-de-teclado)) | `Ctrl+Alt+ArrowDown` |
| `shortcutOpenSettings` | atajo: Abrir ajustes (vacío = sin tecla; ver [Atajos de teclado](../atajos/README.md#atajos-de-teclado)) | `Ctrl+Comma` |
| `shortcutOpenProjects` | atajo: Abrir proyectos (vacío = sin tecla; ver [Atajos de teclado](../atajos/README.md#atajos-de-teclado)) | `""` |
| `shortcutOpenScripts` | atajo: Abrir biblioteca (vacío = sin tecla; ver [Atajos de teclado](../atajos/README.md#atajos-de-teclado)) | `""` |
| `shortcutOpenDependencies` | atajo: Abrir entorno y dependencias (vacío = sin tecla; ver [Atajos de teclado](../atajos/README.md#atajos-de-teclado)) | `""` |
| `shortcutClosePanel` | atajo: Cerrar panel (vacío = sin tecla; ver [Atajos de teclado](../atajos/README.md#atajos-de-teclado)) | `""` |
| `shortcutRefreshEnvironments` | atajo: Volver a detectar entornos (vacío = sin tecla; ver [Atajos de teclado](../atajos/README.md#atajos-de-teclado)) | `""` |
| `shortcutExplorerFollow` | atajo: Seguir la ruta de la terminal (vacío = sin tecla; ver [Atajos de teclado](../atajos/README.md#atajos-de-teclado)) | `""` |
| `shortcutExplorerCd` | atajo: Llevar la terminal a esta carpeta (vacío = sin tecla; ver [Atajos de teclado](../atajos/README.md#atajos-de-teclado)) | `""` |
| `shortcutClearTerminal` | atajo: Limpiar terminal (vacío = sin tecla; ver [Atajos de teclado](../atajos/README.md#atajos-de-teclado)) | `""` |
| `shortcutSearchTerminal` | atajo: Buscar en el historial de la terminal (vacío = sin tecla; ver [Atajos de teclado](../atajos/README.md#atajos-de-teclado)) | `Ctrl+Shift+F` |
| `shortcutSearchHistory` | atajo: Buscar en las órdenes escritas (vacío = sin tecla; ver [Atajos de teclado](../atajos/README.md#atajos-de-teclado)) | `Ctrl+Shift+R` |
| `shortcutPreviousCommand` | atajo: Ir a la orden anterior (vacío = sin tecla; ver [Atajos de teclado](../atajos/README.md#atajos-de-teclado)) | `Ctrl+Shift+ArrowUp` |
| `shortcutNextCommand` | atajo: Ir a la orden siguiente (vacío = sin tecla; ver [Atajos de teclado](../atajos/README.md#atajos-de-teclado)) | `Ctrl+Shift+ArrowDown` |
| `shortcutUiScaleUp` | atajo: Aumentar el tamaño de la interfaz (vacío = sin tecla; ver [Atajos de teclado](../atajos/README.md#atajos-de-teclado)) | `Ctrl+Alt+Equal` |
| `shortcutUiScaleDown` | atajo: Reducir el tamaño de la interfaz (vacío = sin tecla; ver [Atajos de teclado](../atajos/README.md#atajos-de-teclado)) | `Ctrl+Alt+Minus` |
| `shortcutUiScaleReset` | atajo: Tamaño de la interfaz al 100 % (vacío = sin tecla; ver [Atajos de teclado](../atajos/README.md#atajos-de-teclado)) | `Ctrl+Alt+0` |
| `shortcutOpenSystemExplorer` | atajo: Abrir en el explorador del sistema (vacío = sin tecla; ver [Atajos de teclado](../atajos/README.md#atajos-de-teclado)) | `""` |
| `shortcutCloseTab` | atajo: Cerrar la pestaña (vacío = sin tecla; ver [Atajos de teclado](../atajos/README.md#atajos-de-teclado)) | `Ctrl+Shift+W` |
| `shortcutRenameTab` | atajo: Renombrar la pestaña (vacío = sin tecla; ver [Atajos de teclado](../atajos/README.md#atajos-de-teclado)) | `""` |
| `shortcutCopyLastOutput` | atajo: Copiar la salida de la última orden (vacío = sin tecla; ver [Atajos de teclado](../atajos/README.md#atajos-de-teclado)) | `""` |
| `shortcutSaveTerminalOutput` | atajo: Guardar la salida en un archivo (vacío = sin tecla; ver [Atajos de teclado](../atajos/README.md#atajos-de-teclado)) | `""` |
| `shortcutTerminalFontUp` | atajo: Agrandar la letra de la terminal (vacío = sin tecla; ver [Atajos de teclado](../atajos/README.md#atajos-de-teclado)) | `Ctrl+Equal` |
| `shortcutTerminalFontDown` | atajo: Achicar la letra de la terminal (vacío = sin tecla; ver [Atajos de teclado](../atajos/README.md#atajos-de-teclado)) | `Ctrl+Minus` |
| `shortcutTerminalFontReset` | atajo: Letra de la terminal a su tamaño de fábrica (vacío = sin tecla; ver [Atajos de teclado](../atajos/README.md#atajos-de-teclado)) | `Ctrl+0` |
| `shortcutToggleAgentChat` | atajo: Mostrar u ocultar el chat de agentes (vacío = sin tecla; ver [Atajos de teclado](../atajos/README.md#atajos-de-teclado)) | `Ctrl+Shift+A` |
| `shortcutGoToTab` | atajo: Ir a la pestaña 1; con los mismos modificadores, 2…9 van a las pestañas 2 a 9 y 0 a la 10 (vacío = sin tecla) | `Ctrl+Shift+1` |
| `uiBackgroundColor` | `#rrggbb`: fondo de la interfaz (lo rellena el tema; se puede retocar) | `#0d0d0d` |
| `uiSurfaceColor` | `#rrggbb`: superficie de paneles y barras | `#1e1e1e` |
| `uiSurfaceAltColor` | `#rrggbb`: superficie alternativa (filas, cajas) | `#161616` |
| `uiBorderColor` | `#rrggbb`: bordes | `#333333` |
| `uiTextColor` | `#rrggbb`: texto | `#d4d4d4` |
| `uiMutedColor` | `#rrggbb`: texto secundario | `#888888` |
| `terminalSelectionColor` | `#rrggbb`: fondo de la selección en la terminal | `#4b5056` |
| `suggestMissingTools` | booleano: si una orden no existe y WTerminal sabe instalarla, un aviso abajo lo ofrece (nunca instala solo); su «No volver a mostrar» lo apaga. Casilla: Terminal › «Ofrecer instalar las órdenes que faltan» | `true` |
| `offerPortableProfile` | booleano: si hay ajustes propios y ningún perfil en `<carpeta propia>/configuracion/perfiles`, un aviso sugiere guardar uno ([Perfiles portables](../perfiles-y-plugins/perfiles-portables.md#1-perfiles-portables)) | `true` |
| `terminalAdminByDefault` | booleano: solo Windows: pide el UAC al iniciar para que las shells, intérpretes y herramientas hereden permisos de administrador | `false` |
| `toolchainStorePrograms` | booleano: categoría «Programas» (WinGet con `--location`) dentro de la carpeta propia | `true` |
| `toolchainStoreProjects` | booleano: categoría «Proyectos de GitHub» dentro de la carpeta propia | `false` |
| `toolchainStoreConfig` | booleano: categoría «Configuración» (REPL como IPython y Jupyter, y los perfiles portables en `configuracion/perfiles`) | `true` |
| `toolchainStorePlugins` | booleano: categoría «Plugins» de las shells (caché de starship y el perfil de Clink propio) | `true` |
| `toolchainStoreCategoryDirs` | texto: carpeta propia de cada categoría, `categoría=carpeta` por línea; las que no salen van en la carpeta propia | `""` |
| `toolchainStoreDisabled` | ids de entradas apagadas una a una (separados por comas) aunque su categoría siga activa | `""` |
| `shellAssist` | booleano: sugerencias del historial y colores en la línea de órdenes (Clink, PSReadLine, ble.sh o plugins de zsh) si están instalados | `true` |
| `shellAssistCmd` | booleano: lo mismo, solo en cmd (Clink) | `true` |
| `shellAssistPowershell` | booleano: lo mismo, solo en PowerShell (PSReadLine) | `true` |
| `shellAssistBash` | booleano: lo mismo, solo en bash (ble.sh) | `true` |
| `shellAssistZsh` | booleano: lo mismo, solo en zsh (sus plugins) | `true` |

---

[← Metadatos del paquete](metadatos-del-paquete.md) · [Temas →](temas.md)
