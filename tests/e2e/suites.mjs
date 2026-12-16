// Catálogo único de las validaciones E2E estandarizadas de WTerminal.
//
// Cada suite agrupa escenarios de `tests/e2e/smoke.mjs` (seleccionados por
// sus variables E2E_*) con un tiempo límite propio. Lo usan
// `scripts/run-e2e-suite.mjs`, el build de Windows (`-FullTests`,
// `-ReleaseValidation`) y la documentación: añadir aquí un escenario lo
// incorpora a todos ellos a la vez.

const MINUTE = 60_000;

const NEW_TAB_ECHO = {
    E2E_NEW_TAB_ECHO_ONLY: '1',
    E2E_NEW_TAB_ECHO_ROTATE: '1',
    E2E_NEW_TAB_ECHO_SWITCH: '1',
};

export const SUITES = {
    focused: {
        title: 'Regresiones enfocadas',
        description: 'Escenarios que reproducen fallos ya corregidos: eco despegado, filas tras redimensionar, entrada larga y scroll horizontal, estilos ANSI, cursor, selección, Ajustes, PATH y cachés.',
        scenarios: [
            { id: 'settings-footer', title: 'Pie de Ajustes sin huecos a 800x600', env: { E2E_SETTINGS_FOOTER_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'toolchain-store', title: 'Entornos y descargas: lista, variable en la terminal y vaciado', env: { E2E_TOOLCHAIN_STORE_ONLY: '1' }, timeoutMs: 15 * MINUTE },
            { id: 'path-integration', title: 'Invocar desde el PATH sin alterar el registro del usuario', env: { E2E_PATH_INTEGRATION_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'external-open', title: 'Contrato público (11-12): wterminal ping y open abren una pestaña con carpeta, shell, nombre y orden en la ventana abierta, una URL wterminal:// no ejecuta nada y una consola de verdad se traspasa a una pestaña (handoff-launch) y se cierra con su programa', env: { E2E_EXTERNAL_OPEN_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'resize-type', title: 'Escribir justo tras redimensionar (visible y oculta)', env: { E2E_RESIZE_TYPE_ONLY: '1' }, timeoutMs: 15 * MINUTE },
            { id: 'queued-input', title: 'Entrada en cola antes del prompt y filas tras redimensionar', env: { E2E_QUEUED_INPUT_RESIZE_ONLY: '1' }, timeoutMs: 15 * MINUTE },
            { id: 'new-tab-echo', title: 'Primera orden en pestañas nacidas en casillas diminutas', env: NEW_TAB_ECHO, timeoutMs: 15 * MINUTE, repeat: 3 },
            { id: 'new-tab-echo-forced-race', title: 'Primera orden con geometría heredada obsoleta y banner tardío (carrera forzada)', env: { ...NEW_TAB_ECHO, E2E_NEW_TAB_ECHO_FORCED_RACE: '1' }, timeoutMs: 15 * MINUTE },
            { id: 'tiny-grow', title: 'Casilla de 1-2 filas que crece tras desplazar el historial', env: { E2E_TINY_GROW_ONLY: '1' }, timeoutMs: 15 * MINUTE },
            { id: 'input-follow', title: 'Entrada larga: el cursor sigue a la vista (tecleo, scroll manual, rueda, Inicio/Fin, ventana, >1024 columnas, Intro)', env: { E2E_INPUT_FOLLOW_ONLY: '1' }, timeoutMs: 15 * MINUTE },
            { id: 'long-input', title: 'Entrada larga con comillas: integridad y reserva horizontal', env: { E2E_LONG_INPUT_ONLY: '1' }, timeoutMs: 15 * MINUTE },
            { id: 'scrollback-output', title: 'Leer el historial mientras llega salida: la vista no baja sola, ni al cambiar de foco o de pestaña, y teclear vuelve al final', env: { E2E_SCROLLBACK_OUTPUT_ONLY: '1' }, timeoutMs: 8 * MINUTE },
            { id: 'unsplit', title: 'Separar pestañas divididas: botón y :panes 1 vuelven a una sola vista sin cerrar ni abrir pestañas, el menú de la pestaña saca una sola y la vuelve a poner, y aviso mientras arranca WSL', env: { E2E_UNSPLIT_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'horizontal', title: 'Integridad horizontal y reflujo de órdenes largas', env: { E2E_HORIZONTAL_ONLY: '1' }, timeoutMs: 20 * MINUTE },
            { id: 'ansi-styles', title: 'Colores ANSI, negrita, subrayado y cursiva (hojas dinámicas de xterm bajo la CSP)', env: { E2E_ANSI_STYLES_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'cursor', title: 'Parpadeo del cursor enfocado y desenfocado', env: { E2E_CURSOR_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'mouse-selection', title: 'Selección de texto con arrastre real del ratón', env: { E2E_MOUSE_SELECTION_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'unicode-widths', title: 'Anchos de emoji y CJK alineados con ConPTY al editar una línea', env: { E2E_UNICODE_WIDTHS_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'inline-images', title: 'Imágenes Sixel e iTerm2: paso por ConPTY, pintado y eco alineado después', env: { E2E_INLINE_IMAGES_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'shell-assist', title: 'Sugerencia del historial con el color elegido en Ajustes en PowerShell 7, Windows PowerShell, cmd (Clink) y bash de WSL (ble.sh)', env: { E2E_SHELL_ASSIST_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'ai-environments', title: 'Asistentes de IA y modelos locales simulados: selector, Claude Code de la app de escritorio, pestaña, Dependencias y acción de cmd en una sola línea', env: { E2E_AI_ENVIRONMENTS_ONLY: '1' }, timeoutMs: 12 * MINUTE },
            { id: 'ai-tui', title: 'IA de terminal a pantalla completa (simulador): ancho visible en su pestaña y al encoger la ventana, desde cmd en pantalla alternativa y en línea, sin parpadeo, sin bloqueo y la shell sigue bien al salir', env: { E2E_AI_TUI_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'ai-real', title: 'IA de terminal reales instaladas sin iniciar sesión: Claude Code, Gemini, Codex, OpenCode, Qwen y Amp al ancho visible, sin barra ni parpadeo, y claude tecleado en cmd con la shell intacta al salir; además, TODAS las demás del catálogo que estén instaladas se abren sin teclear nada y no pueden acabar con error (si piden clave, la pestaña ofrece configurarla)', env: { E2E_AI_REAL_ONLY: '1' }, timeoutMs: 20 * MINUTE },
            { id: 'appearance', title: 'Temas sobre la base neutra, recolorear todo, tema propio, paleta ANSI y Biblioteca abierta al marcar', env: { E2E_APPEARANCE_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'terminal-links', title: 'Enlaces: Ctrl+clic con confirmación, OSC 8, file:// sin ejecutar, rechazos del backend y desactivación (sin abrir el navegador)', env: { E2E_TERMINAL_LINKS_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'first-start', title: 'Primer arranque: la guía de primeros pasos sale la primera, nada más abrir y sin abrir Ajustes; se ve entera, resalta el botón +, el teclado la mueve sin llegar a la terminal y al cerrarla queda apagada', env: { E2E_FIRST_START_ONLY: '1' }, timeoutMs: 8 * MINUTE },
            { id: 'command-palette', title: 'Paleta de comandos: Ctrl+Shift+P, flechas y Escape, filtrado, Ajustes, comandos `:` con eco pegado al prompt, :keys y :ui-scale, aviso con texto sin enviar, limpiar y nueva pestaña', env: { E2E_COMMAND_PALETTE_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'command-marks', title: 'Marcas de orden OSC 133 en cmd, PowerShell y Git Bash: fin de orden, código de salida, marca de fallo, Intro vacío, eco pegado al prompt, copiar la salida, saltos con el teclado, aviso de orden larga y aviso del consejero aunque la orden falle antes de detectarse las IA', env: { E2E_COMMAND_MARKS_ONLY: '1', LTERMINAL_E2E_DETECTION_DELAY_MS: '20000' }, timeoutMs: 10 * MINUTE },
            { id: 'internal-set', title: ':set desde la terminal: sí/no, nombre con guiones, valor no válido, fuera de rango, lista filtrada y ajuste desconocido', env: { E2E_INTERNAL_SET_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            // 12-12: el escenario existía en smoke.mjs, pero ninguna suite lo
            // lanzaba.
            { id: 'internal-commands', title: 'Órdenes internas tecleadas: help y clear, :shell, :panel, :theme, :font, :language, :terminal, :panes, :keys, :ui-scale y :default-terminal, sin que la shell las reciba', env: { E2E_INTERNAL_COMMANDS_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'hidden-enter', title: 'Intro con la ventana minimizada: una orden larga y una corta de PowerShell se ejecutan aunque la ventana no se vea (el fallo intermitente de tab-tools en las builds 56 y 58)', env: { E2E_HIDDEN_ENTER_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'output-speed', title: 'Velocidad de la salida: 2000 líneas en cmd y PowerShell, cuánto tardan y en cuántos trozos llegan', env: { E2E_OUTPUT_SPEED_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'busy-tabs', title: 'Pestañas ocupadas: una orden larga pone su nombre y color a la pestaña, avisa al terminar desde otra pestaña con «Ir a la pestaña» y el botón «En marcha» junta las que siguen y suelta la que termina', env: { E2E_BUSY_TABS_ONLY: '1' }, timeoutMs: 8 * MINUTE },
            { id: 'tab-tools', title: 'Pestañas y salida: renombrar con doble clic y paleta, Escape, nombre vacío, el nombre sobrevive al cambio de shell, color desde el menú de la pestaña, guardar el historial en un archivo y buscar una orden escrita para volver a escribirla sin ejecutarla', env: { E2E_TAB_TOOLS_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'context-menu-edit', title: 'Menú contextual: cortar y Supr sobre una parte interior de lo escrito (cmd, PowerShell, Git Bash), portapapeles, cursor de la shell donde estaba la selección y «Buscar» con la selección', env: { E2E_CONTEXT_MENU_EDIT_ONLY: '1' }, timeoutMs: 15 * MINUTE },
            { id: 'github-account', title: 'Mi GitHub con un gh simulado: sin sesión, gh auth login en una pestaña, cuenta y repositorios, crear, visibilidad, archivar y desarchivar, renombrar, borrar escribiendo el nombre y pidiendo delete_repo, y cerrar sesión', env: { E2E_GITHUB_ACCOUNT_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'settings-search', title: 'Ajustes: índice de apartados, búsqueda en todas las secciones (sin tildes), aviso sin coincidencias, Esc que vacía sin cerrar y explicación de cada fila al pasar el ratón', env: { E2E_SETTINGS_SEARCH_ONLY: '1', LTERMINAL_E2E_SETTINGS_SAVE_DELAY_MS: '3000' }, timeoutMs: 6 * MINUTE },
            { id: 'settings-nav', title: 'Ajustes de arriba abajo: todas las pestañas en dos tamaños, los desplegables de Programas (abrir de arriba abajo, cerrar de abajo arriba y a medias), la rueda en los dos sentidos y un cambio deshecho, con el pie pegado abajo en el DOM y en la captura', env: { E2E_SETTINGS_NAV_ONLY: '1' }, timeoutMs: 20 * MINUTE },
            { id: 'banner-image', title: 'Imagen a la izquierda del banner: logo de fábrica encima del margen, eco alineado, imagen propia validada, archivo ilegible con aviso, 12 columnas, apagada y restaurada', env: { E2E_BANNER_IMAGE_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'import-suggestion', title: 'Importar repositorios: sugerencia al entrar con cd, importar sin mover, estado de Git del importado, quitar de la lista, no volver a sugerir y apagarla en Ajustes', env: { E2E_IMPORT_SUGGESTION_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'ui-scale', title: 'Tamaño de la interfaz al 80, 100, 150 y 200 %: márgenes, nada fuera de la ventana, la terminal sin escalar, atajos y valor guardado', env: { E2E_UI_SCALE_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'low-power', title: 'Modo de bajo consumo: sugerencia en un equipo de 2 hilos (simulado), activar, reflejo en Ajustes y apagar', env: { E2E_LOW_POWER_ONLY: '1' }, timeoutMs: 5 * MINUTE },
            { id: 'python-width', title: 'Python tecleado en cmd: ancho visible mientras corre (pyreadline3 repinta la ventana a cada tecla), tiempo de una línea, vuelta a la reserva al salir y opción de Ajustes', env: { E2E_PYTHON_WIDTH_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'fastfetch-matrix', title: 'Banner y fastfetch en cmd, PowerShell y Git Bash: al abrir, tras cls y tras redimensionar, con y sin imagen, sin líneas cortadas', env: { E2E_FASTFETCH_MATRIX_ONLY: '1' }, timeoutMs: 20 * MINUTE },
            { id: 'admin-real', title: 'Shells de administrador de verdad: gsudo y NSudo (cmd y PowerShell) abren con permisos de administrador según Windows (sin simular), pulsadas en un menú de entornos que no se mueve cuando llega el resto del inventario', env: { E2E_ADMIN_REAL_ONLY: '1', LTERMINAL_E2E_DETECTION_DELAY_MS: '15000' }, timeoutMs: 25 * MINUTE },
            { id: 'stale-catalog', title: 'Al actualizar desde otra build: el catálogo guardado por ella (con sus órdenes viejas) se tira y se rehace (la 82 instaló VirtualBox con la orden vieja)', env: { E2E_STALE_CATALOG_ONLY: '1' }, timeoutMs: 8 * MINUTE },
            { id: 'visual-tour', title: 'Recorrido visual: capturas de Ajustes, Proyectos, Biblioteca y Dependencias, y márgenes mínimos en ambas densidades', env: { E2E_VISUAL_TOUR_ONLY: '1' }, timeoutMs: 15 * MINUTE },
            { id: 'admin-permissions', title: 'Permisos de administrador: sección igual al backend, arranque elevado apagado y persistente, NSudo deshabilitado con motivo o a través de gsudo (simulado), sin RUNASADMIN y sin pedir nunca el UAC', env: { E2E_WINDOWS_ADMIN_ONLY: '1' }, timeoutMs: 10 * MINUTE },
        ],
    },
    full: {
        title: 'Recorrido completo',
        description: 'El E2E completo: ventana, shells y REPL, paneles, menús, ajustes, idiomas, dependencias y redimensionado.',
        scenarios: [
            { id: 'full', title: 'Recorrido completo', env: {}, timeoutMs: 40 * MINUTE },
        ],
    },
    video: {
        title: 'Recorrido completo con vídeo',
        description: 'El mismo recorrido completo grabando vídeo para revisión visual.',
        scenarios: [
            { id: 'full-video', title: 'Recorrido completo con vídeo', env: { E2E_CAPTURE_VIDEO: '1' }, timeoutMs: 45 * MINUTE },
        ],
    },
    downloads: {
        title: 'Descargas reales',
        description: 'pip, npm, Deno, Bun y Go descargan desde la terminal a la carpeta propia y «Vaciar cachés» lo borra (necesita red).',
        network: true,
        scenarios: [
            { id: 'toolchain-downloads', title: 'Descargas reales en la carpeta de cachés', env: { E2E_TOOLCHAIN_STORE_ONLY: '1', E2E_TOOLCHAIN_STORE_DOWNLOAD: '1' }, timeoutMs: 25 * MINUTE },
        ],
    },
    'dependency-audit': {
        title: 'Auditoría del catálogo de dependencias',
        description: 'Recorre todas las secciones, grupos y acciones sin instalar nada, con capturas y vídeo.',
        scenarios: [
            {
                id: 'dependency-audit',
                title: 'Auditoría completa del catálogo',
                env: {
                    E2E_DEPENDENCY_AUDIT_ONLY: '1',
                    E2E_CAPTURE_SCREENSHOTS: '1',
                    E2E_CAPTURE_VIDEO: '1',
                    E2E_FULL_VISUAL_AUDIT: '1',
                    E2E_DEPENDENCY_CAPTURE_EACH_ACTION: '1',
                    E2E_VIDEO_FPS: '15',
                    E2E_VIDEO_NATIVE_SEGMENTS: '1',
                    E2E_DEPENDENCY_TIMEOUT_MS: '900000',
                },
                // La codificación del vídeo va al final y también cuenta: en la
                // build 35 el límite de 75 min cortó una auditoría ya aprobada.
                // 26-11: el catálogo pasó de 686 a 786 acciones (una captura
                // por acción) y la 87 y la 89 llegaron al último paso a los
                // 90 min; 120 deja margen sin esconder un cuelgue.
                timeoutMs: 120 * MINUTE,
                quick: {
                    env: {
                        E2E_DEPENDENCY_FIRST_PASS_COUNT_ONLY: '1',
                        E2E_VIDEO_FPS: '8',
                        E2E_VIDEO_NATIVE_SEGMENTS: '0',
                    },
                    timeoutMs: 50 * MINUTE,
                },
            },
        ],
    },
    // Modo reducido: el recorrido completo se hace una vez, sobre la carpeta
    // desempaquetada. El portable y lo instalado llevan los mismos archivos (el
    // build y el instalador lo comprueban por hash): a ellos solo se les prueba
    // lo que cambia, que es arrancar desde su sitio, abrir shells y paneles e
    // invocarlos desde el PATH. Cada forma de distribución deja su vídeo.
    distribution: {
        title: 'Comprobación de la forma de distribución',
        description: 'Prueba corta del portable o de lo instalado: shells, un REPL, paneles y PATH, con vídeo.',
        scenarios: [
            {
                id: 'distribution-shells',
                title: 'Shells y un REPL',
                env: {
                    E2E_SHELL_MATRIX_ONLY: '1',
                    E2E_SHELL_MATRIX_IDS: 'powershell,pwsh,gitbash,wsl:Ubuntu,lang:python',
                    E2E_SHELL_MATRIX_KNOWN_ONLY: '1',
                    E2E_CAPTURE_VIDEO: '1',
                },
                timeoutMs: 10 * MINUTE,
            },
            { id: 'distribution-panels', title: 'Paneles y márgenes', env: { E2E_VISUAL_TOUR_ONLY: '1', E2E_CAPTURE_VIDEO: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'distribution-path', title: 'Invocar desde el PATH', env: { E2E_PATH_INTEGRATION_ONLY: '1' }, timeoutMs: 10 * MINUTE },
        ],
    },
    // 12-11 (visto por Romen): casi todo se prueba con las sugerencias de la
    // línea de órdenes apagadas, porque cambian el eco. Esta suite repite los
    // escenarios de eco e integridad CON Clink y PSReadLine, como los tiene el
    // usuario. Aún no entra en la release: primero en las dirigidas.
    components: {
        title: 'Con los componentes del usuario',
        description: 'Eco, entrada larga, reflujo horizontal y marcas de orden con Clink y PSReadLine encendidos.',
        scenarios: [
            { id: 'components-horizontal', title: 'Integridad horizontal con Clink y PSReadLine', env: { E2E_HORIZONTAL_ONLY: '1', E2E_WITH_COMPONENTS: '1' }, timeoutMs: 20 * MINUTE },
            { id: 'components-long-input', title: 'Entrada larga con comillas con Clink y PSReadLine', env: { E2E_LONG_INPUT_ONLY: '1', E2E_WITH_COMPONENTS: '1' }, timeoutMs: 15 * MINUTE },
            { id: 'components-input-follow', title: 'El cursor sigue a la vista con Clink y PSReadLine', env: { E2E_INPUT_FOLLOW_ONLY: '1', E2E_WITH_COMPONENTS: '1' }, timeoutMs: 15 * MINUTE },
            { id: 'components-command-marks', title: 'Marcas de orden OSC 133 con Clink y PSReadLine', env: { E2E_COMMAND_MARKS_ONLY: '1', E2E_WITH_COMPONENTS: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'components-action-at-once', title: 'Órdenes de las acciones de una vez (actionCommandsAtOnce) con Clink', env: { E2E_ACTION_AT_ONCE_ONLY: '1', E2E_WITH_COMPONENTS: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'components-library-at-once', title: 'Scripts de la Biblioteca de una vez (actionCommandsAtOnce) con Clink y PSReadLine', env: { E2E_LIBRARY_AT_ONCE_ONLY: '1', E2E_WITH_COMPONENTS: '1' }, timeoutMs: 10 * MINUTE },
        ],
    },
    // 22-11 (Romen: «haz pruebas reales… que instale todas las aplicaciones no
    // instaladas o actualizaciones, con mensajes de error claros»). CAMBIA EL
    // EQUIPO: instala de verdad en la carpeta propia (E:\WTerminal\entornos).
    // No entra en ningún nivel de validación; se lanza a mano.
    // 22-11 noche: pruebas nuevas que aún no han pasado nunca. Fuera de la
    // larga hasta que pasen (si tuvieran un fallo propio, tumbarían la larga).
    nuevas: {
        title: 'Pruebas nuevas en rodaje',
        description: 'Atajos, casillas de Ajustes y avisos emergentes; pasan a focused cuando salgan verdes varias veces.',
        scenarios: [
            { id: 'shortcuts-all', title: 'Atajos de teclado pulsados de verdad: paleta, búsquedas, paneles (con atajos asignados a los que vienen vacíos), pestañas nueva/anterior/siguiente/cerrar, explorador y terminal limpia; todo vuelve como estaba', env: { E2E_SHORTCUTS_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'notices', title: 'Avisos emergentes (gsudo, ayudante de la shell, perfil portable, actualizaciones de la app y de los programas, consejero de IA): Ahora no, No volver a mostrar guardado y Restaurar desde Ajustes', env: { E2E_NOTICES_ONLY: '1' }, timeoutMs: 8 * MINUTE },
            // 13-12: los 15 idiomas, cada pestaña de Ajustes y la ventana.
            { id: 'language-sweep', title: 'Barrido de los 15 idiomas: cada pestaña y subpestaña de Ajustes y la ventana, sin textos del catálogo español, palabras en -ción, claves ni {marcadores} a la vista', env: { E2E_LANGUAGE_SWEEP_ONLY: '1' }, timeoutMs: 25 * MINUTE },
            { id: 'settings-roundtrip', title: 'Todas las casillas de Ajustes una a una: se guarda, cambia su ajuste y al desmarcarla todo queda como estaba (sin las que tocan Windows)', env: { E2E_SETTINGS_ROUNDTRIP_ONLY: '1' }, timeoutMs: 25 * MINUTE },
        ],
    },
    // 05-12 (Romen: «no probaste las acciones elevadas, pese a que en esta
    // sesión no pedirá UAC y se podrían ejecutar, así como que la terminal
    // tiene gsudo»). CAMBIA EL EQUIPO, pero lo deja como estaba: actualiza de
    // verdad lo que necesita administrador y quita y vuelve a poner Ant y
    // Maven. Solo donde elevar no pregunta (la VM de pruebas); la pipeline de
    // la VM la pasa como etapa propia.
    'admin-actions': {
        title: 'Acciones de administrador de verdad',
        description: 'gsudo tecleado en cmd y PowerShell, y cada acción de Dependencias que necesita administrador pulsada desde su botón con WTerminal sin elevar: la app la eleva con gsudo sin UAC, su salida llega a la pestaña, acaba con ✔ y la comprobación de la herramienta lo ve. «Desinstalar cliente SSH» solo con la capacidad de Windows instalada. Lo que no se ejecuta sale con su motivo.',
        machineChange: true,
        scenarios: [
            { id: 'admin-actions', title: 'Acciones de administrador de verdad: gsudo tecleado, todas las actualizaciones y quitar y volver a poner Ant y Maven, sin UAC y sin elevar WTerminal', env: { E2E_ADMIN_ACTIONS_ONLY: '1' }, timeoutMs: 150 * MINUTE },
        ],
    },
    'real-install': {
        title: 'Instalación real del catálogo',
        description: 'Pulsa Instalar en todo lo que falta y Actualizar en lo pendiente, espera el resultado, guarda la salida y comprueba con una detección nueva que lo instalado se ve instalado.',
        machineChange: true,
        scenarios: [
            { id: 'real-install', title: 'Instalar y actualizar de verdad todo el catálogo', env: { E2E_REAL_INSTALL_ONLY: '1', E2E_CAPTURE_SCREENSHOTS: '1' }, timeoutMs: 12 * 60 * MINUTE },
        ],
    },
    installer: {
        title: 'Instalador NSIS',
        description: 'Instala (un solo UAC), verifica archivos, registro y accesos directos, ejecuta el recorrido completo sobre lo instalado y desinstala comprobando que no queda nada.',
        machineChange: true,
        scenarios: [],
    },
    // 06-12 (Romen: «añade la suite destructiva opcional»). OPCIONAL y CAMBIA
    // EL EQUIPO: quita y vuelve a poner lo que admin-actions deja fuera
    // (grande o usado por otras suites) y activa Hyper-V, que pide reiniciar.
    // Coste en la VM: ~1 h de descargas e instaladores, y un reinicio por
    // Hyper-V. Si una reinstalación falla, esa herramienta queda quitada y las
    // suites que la usan fallarán hasta ponerla de nuevo desde el panel.
    destructiva: {
        title: 'Acciones destructivas (opcional)',
        description: 'Quita y vuelve a poner desde sus botones Dart, Gradle, Elixir y Scala (Chocolatey con gsudo) y MariaDB, PostgreSQL, R y QEMU (WinGet; OpenVPN no, porque reinstalar su controlador de red puede pedir reiniciar): tras cada paso, la tarjeta del panel enseña lo que toca y, tras ponerlo, su «Ver versión» acaba con ✔. Después pulsa «Activar Hyper-V», que deja Windows pendiente de reiniciar (se comprueba con destructiva-tras-reinicio). Solo donde elevar no pregunta.',
        machineChange: true,
        optional: true,
        scenarios: [
            { id: 'destructive', title: 'Quitar y volver a poner 8 herramientas desde sus botones y activar Hyper-V', env: { E2E_ADMIN_ACTIONS_ONLY: '1', E2E_DESTRUCTIVE: '1', E2E_DESTRUCTIVE_HYPERV: 'activar' }, timeoutMs: 4 * 60 * MINUTE },
        ],
    },
    'destructiva-tras-reinicio': {
        title: 'Acciones destructivas, tras el reinicio (opcional)',
        description: 'Tras el reinicio que pide «Activar Hyper-V»: Windows lo tiene activado, el panel ya no ofrece activarlo y «Comprobar Hyper-V» acaba con ✔. Unos 2 min.',
        machineChange: false,
        optional: true,
        scenarios: [
            { id: 'destructive-after-reboot', title: 'Hyper-V activado tras el reinicio', env: { E2E_ADMIN_ACTIONS_ONLY: '1', E2E_DESTRUCTIVE: '1', E2E_DESTRUCTIVE_IDS: 'none', E2E_DESTRUCTIVE_HYPERV: 'comprobar' }, timeoutMs: 20 * MINUTE },
        ],
    },
    // 06-12 (Romen: «añade los omitidos, aunque la ganancia sea poca, indica
    // que son opcionales, y el coste»). OPCIONAL: los entornos que el
    // recorrido completo omite. Coste en la VM: ~10 min (gsudo y NSudo ~10 s
    // cada uno, cada asistente de IA 30–90 s con red, cada cliente de base de
    // datos 15–60 s, k9s ~20 s). Ganancia pequeña: gsudo y NSudo ya los prueba
    // admin-real, y los asistentes sin sesión solo pueden enseñar su inicio.
    'entornos-opcionales': {
        title: 'Entornos que el recorrido omite (opcional)',
        description: 'Abre uno a uno gsudo y NSudo (comprueba que son administrador y TrustedInstaller), los asistentes de IA (arrancan y enseñan algo; no se escribe nada ni se guarda su pantalla), los clientes de bases de datos sin servidor (prompt, contraseña o «no conecta», sin colgarse) y k9s sin clúster. Docker solo con E2E_OPTIONAL_DOCKER=1.',
        optional: true,
        scenarios: [
            { id: 'optional-environments', title: 'Abrir los entornos omitidos del recorrido completo', env: { E2E_OPTIONAL_ENVIRONMENTS_ONLY: '1', LTERMINAL_E2E_ALLOW_NSUDO: '1' }, timeoutMs: 40 * MINUTE },
        ],
    },
};

/** Suites que componen cada nivel de validación del build. */
export const VALIDATION_LEVELS = {
    // -FullTests: el recorrido completo ya lo ejecuta el build sobre el
    // ejecutable y el portable; aquí se añaden las regresiones enfocadas.
    full: ['focused'],
    // -ReleaseValidation: todo lo necesario para dar una release por buena.
    release: ['focused', 'video', 'downloads', 'dependency-audit', 'installer'],
    // -QuickValidation: lo mismo sin repetir. La carpeta desempaquetada graba el
    // único recorrido completo (por eso no hay suite `video`), el portable y el
    // instalador pasan `distribution` y cada escenario usa su bloque `quick`.
    quick: ['focused', 'downloads', 'dependency-audit', 'installer'],
};

/** Las pruebas que alguna vez fallaron a ratos (22-11). La suite
 *  `intermitentes` las repite tres veces cada una (eran cinco hasta el 05-12:
 *  ~1 h 30 por build) para saber si un arreglo aguanta. Solo se pasa en las
 *  builds de release que ya salieron verdes en todo lo demás. Se sacan de
 *  focused y components, así que siempre son las mismas que en la release. */
export const INTERMITTENT_SCENARIOS = [
    'tab-tools', 'hidden-enter', 'ai-environments', 'ai-real', 'ai-tui', 'command-marks', 'horizontal',
    'new-tab-echo', 'new-tab-echo-forced-race', 'queued-input', 'input-follow', 'resize-type', 'long-input',
    'scrollback-output', 'context-menu-edit', 'settings-search', 'command-palette', 'python-width',
    'unicode-widths', 'shell-assist', 'fastfetch-matrix', 'admin-real', 'stale-catalog',
    'components-horizontal', 'components-input-follow', 'components-command-marks',
    'components-action-at-once', 'components-library-at-once',
];
/** Repeticiones de cada intermitente: 28 pruebas × 3 = 84 pasadas, ~55 min. */
export const INTERMITTENT_REPEAT = 3;
SUITES.intermitentes = {
    title: 'Las que alguna vez fallaron, tres veces cada una',
    description: 'Repite las pruebas que han fallado a ratos en alguna build para confirmar un arreglo antes de una larga.',
    scenarios: [...SUITES.focused.scenarios, ...SUITES.components.scenarios]
        .filter((scenario) => INTERMITTENT_SCENARIOS.includes(scenario.id))
        .map((scenario) => ({ ...scenario, repeat: INTERMITTENT_REPEAT })),
};

/** Expande los escenarios (con sus repeticiones) de las suites pedidas. Con
 *  `quick` cada escenario aplica su bloque `quick`, si lo tiene. */
export function planSuites(names, { quick = false } = {}) {
    const plan = [];
    for (const name of names) {
        const suite = SUITES[name];
        if (!suite) throw new Error(`Suite desconocida: ${name}. Disponibles: ${Object.keys(SUITES).join(', ')}`);
        for (const scenario of suite.scenarios) {
            const repeat = Math.max(1, scenario.repeat ?? 1);
            for (let index = 1; index <= repeat; index += 1) {
                plan.push({
                    suite: name,
                    id: repeat > 1 ? `${scenario.id}-${index}` : scenario.id,
                    scenario: scenario.id,
                    title: repeat > 1 ? `${scenario.title} (${index}/${repeat})` : scenario.title,
                    env: { ...scenario.env, ...(quick ? scenario.quick?.env : undefined) },
                    timeoutMs: (quick ? scenario.quick?.timeoutMs : undefined) ?? scenario.timeoutMs,
                });
            }
        }
    }
    return plan;
}
