// Catálogo único de las validaciones E2E estandarizadas de WTerminal.
//
// Cada suite agrupa escenarios de `tests/e2e/smoke.mjs` (seleccionados por
// sus variables E2E_*) con un tiempo límite propio. Lo usan
// `scripts/run-e2e-suite.mjs`, el build de Windows (`-FullTests`,
// `-ReleaseValidation`) y la documentación: añadir aquí un escenario lo
// incorpora a todos ellos a la vez.
//
// `together`: la prueba solo usa su propia ventana (ni portapapeles, ni registro,
// ni foco de Windows, ni mide tiempos) y puede ir a la vez que otra igual.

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
            { id: 'external-open', title: 'Contrato público: wterminal ping y open abren una pestaña con carpeta, shell, nombre y orden en la ventana abierta, una URL wterminal:// no ejecuta nada y una consola de verdad se traspasa a una pestaña (handoff-launch) y se cierra con su programa. WTerminal como terminal predeterminada: las consolas nuevas de cmd y PowerShell llegan a su pestaña con el banner delante y su primera línea entera, también si el banner choca con la shell y hay que rehacerlo, y sin el ejecutable registrado se siguen abriendo. Varias ventanas abiertas en el mismo instante se ven todas, y varias peticiones a la vez sin ninguna abierta van a una sola ventana', env: { E2E_EXTERNAL_OPEN_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'resize-type', title: 'Escribir justo tras redimensionar (visible y oculta)', env: { E2E_RESIZE_TYPE_ONLY: '1' }, timeoutMs: 15 * MINUTE },
            { id: 'queued-input', title: 'Entrada en cola antes del prompt y filas tras redimensionar', env: { E2E_QUEUED_INPUT_RESIZE_ONLY: '1' }, timeoutMs: 15 * MINUTE },
            { id: 'new-tab-echo', title: 'Primera orden en pestañas nacidas en casillas diminutas', env: NEW_TAB_ECHO, timeoutMs: 15 * MINUTE, repeat: 3 },
            { id: 'new-tab-echo-forced-race', title: 'Primera orden con geometría heredada obsoleta y banner tardío (carrera forzada)', env: { ...NEW_TAB_ECHO, E2E_NEW_TAB_ECHO_FORCED_RACE: '1' }, timeoutMs: 15 * MINUTE },
            { id: 'tiny-grow', title: 'Casilla de 1-2 filas que crece tras desplazar el historial', env: { E2E_TINY_GROW_ONLY: '1' }, timeoutMs: 15 * MINUTE },
            { id: 'input-follow', title: 'Entrada larga: el cursor sigue a la vista (tecleo, scroll manual, rueda, Inicio/Fin, ventana, >1024 columnas, Intro)', env: { E2E_INPUT_FOLLOW_ONLY: '1' }, timeoutMs: 15 * MINUTE },
            { id: 'long-input', title: 'Entrada larga con comillas: integridad y reserva horizontal', env: { E2E_LONG_INPUT_ONLY: '1' }, timeoutMs: 15 * MINUTE },
            { id: 'scrollback-output', title: 'Leer el historial mientras llega salida: la vista no baja sola, ni al cambiar de foco o de pestaña, y teclear vuelve al final; al agrandar la ventana con salida en marcha no se pierde nada y la orden sale en la fila de su prompt', env: { E2E_SCROLLBACK_OUTPUT_ONLY: '1' }, timeoutMs: 8 * MINUTE },
            { id: 'unsplit', title: 'Separar pestañas divididas: botón y :panes 1 vuelven a una sola vista sin cerrar ni abrir pestañas, el menú de la pestaña saca una sola y la vuelve a poner, y aviso mientras arranca WSL', env: { E2E_UNSPLIT_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'horizontal', title: 'Integridad horizontal y reflujo de órdenes largas', env: { E2E_HORIZONTAL_ONLY: '1' }, timeoutMs: 20 * MINUTE },
            { id: 'horizontal-read', title: 'Leer una línea larga con la barra horizontal: la vista no vuelve sola a la izquierda ni se queda en blanco mientras la app vuelve a medir la salida o al volver a la ventana, al escribir no se mueve y, de vuelta de una línea larga del historial, la barra se va', env: { E2E_HORIZONTAL_READ_ONLY: '1' }, timeoutMs: 8 * MINUTE },
            { id: 'ansi-styles', title: 'Colores ANSI, negrita, subrayado y cursiva (hojas dinámicas de xterm bajo la CSP)', env: { E2E_ANSI_STYLES_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'cursor', title: 'Parpadeo del cursor enfocado y desenfocado', env: { E2E_CURSOR_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'mouse-selection', title: 'Selección de texto con arrastre real del ratón', env: { E2E_MOUSE_SELECTION_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'unicode-widths', title: 'Anchos de emoji y CJK alineados con ConPTY al editar una línea', env: { E2E_UNICODE_WIDTHS_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'inline-images', title: 'Imágenes Sixel e iTerm2: paso por ConPTY, pintado y eco alineado después', env: { E2E_INLINE_IMAGES_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'shell-assist', title: 'Sugerencia del historial con el color elegido en Ajustes en PowerShell 7, Windows PowerShell, cmd (Clink) y bash de WSL (ble.sh)', env: { E2E_SHELL_ASSIST_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'ai-environments', title: 'Asistentes de IA y modelos locales simulados: selector, Claude Code de la app de escritorio, pestaña, Dependencias y acción de cmd en una sola línea', env: { E2E_AI_ENVIRONMENTS_ONLY: '1' }, timeoutMs: 12 * MINUTE },
            { id: 'ai-tui', title: 'IA de terminal a pantalla completa (simulador): ancho visible en su pestaña y al encoger la ventana, desde cmd en pantalla alternativa y en línea, sin parpadeo, sin bloqueo y la shell sigue bien al salir', env: { E2E_AI_TUI_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'ai-real', title: 'IA de terminal reales instaladas sin iniciar sesión: Claude Code, Gemini, Codex, OpenCode, Qwen y Amp al ancho visible, sin barra ni parpadeo, y claude tecleado en cmd con la shell intacta al salir; además, TODAS las demás del catálogo que estén instaladas se abren sin teclear nada y no pueden acabar con error (si piden clave, la pestaña ofrece configurarla)', env: { E2E_AI_REAL_ONLY: '1' }, timeoutMs: 20 * MINUTE },
            { id: 'settings-walkthrough', title: 'Recorrido de Ajustes: cambia cada ajuste desde su control, comprueba su efecto (densidad, letra, alto contraste, copiar al seleccionar, menú del clic derecho y qué hace), lo restaura y comprueba que todo queda como al principio; y que cambiar de pestaña vuelve arriba', env: { E2E_SETTINGS_WALKTHROUGH_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'appearance', title: 'Ajustes se usa sin esperar a la integración con Windows; estilos sobre la base neutra, recolorear todo, editor de estilos (códigos, contraste, estilo propio retocado), paletas ANSI y Biblioteca abierta al marcar', env: { E2E_APPEARANCE_ONLY: '1', LTERMINAL_E2E_INTEGRATION_DELAY_MS: '5000' }, timeoutMs: 10 * MINUTE },
            { id: 'install-queue', title: 'Lo elegido en el instalador: empieza solo al abrir, en su pestaña y de uno en uno, sin mezclarse con lo que se teclea; un fallo no lo para, se puede saltar, otra ventana no lo repite, y al cerrar a medias pregunta y otro día sigue por ahí', env: { E2E_INSTALL_QUEUE_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'keep-work', title: 'No perder el trabajo: pregunta antes de pegar varias líneas (atajo, menú y navegador) y enseña cuáles, en cmd y en bash, que espera al Intro; pregunta antes de cerrar una pestaña o la ventana con órdenes en marcha y dice cuáles; la última pestaña cerrada vuelve en su carpeta, y al abrir otra vez vuelven todas con su nombre, color, orden, carpeta y división sin repetir órdenes', env: { E2E_KEEP_WORK_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'accessibility', title: 'Accesibilidad: cada texto de la terminal llega al contraste elegido y el que ya se leía no cambia, el lector de pantalla recibe la salida solo cuando toca, y con un tema de contraste de Windows toda la ventana usa sus colores y al quitarlo vuelven los de antes', env: { E2E_ACCESSIBILITY_ONLY: '1' }, together: true, timeoutMs: 8 * MINUTE },
            { id: 'style-parts', title: 'Colores de cada parte de un estilo: cada pieza ofrece los suyos y todos se guardan, la ventana cambia, una clase de terminal lleva otro fondo, se quitan de golpe y viajan con el estilo propio', env: { E2E_STYLE_PARTS_ONLY: '1' }, together: true, timeoutMs: 10 * MINUTE },
            { id: 'installable-themes', title: 'Temas: se prueban, se quitan solos y se conservan; con cada uno de los diez de fábrica se usan barra, pestañas, paneles, menús, explorador, chat y terminal, con sus colores, cada combinación (con y sin «Recolorear» y en alto contraste), los del usuario y dos estilos más; cada texto e icono a la vista se lee contra su fondo, las listas de la barra se abren dos veces dentro de la ventana, los iconos van centrados y los textos caben, también en cada pestaña de los paneles; uno hostil no tapa los avisos ni su salida, y los ajustes del usuario no cambian', env: { E2E_SKINS_ONLY: '1' }, together: true, timeoutMs: 20 * MINUTE },
            { id: 'skin-reach', title: 'Alcance de los temas: cada pieza de la ventana de verdad (chat con conversación, explorador, paneles, menús, ventanas emergentes y avisos) con cada opción que ofrece el editor; todas tienen que cambiar lo que se ve', env: { E2E_SKIN_REACH_ONLY: '1' }, together: true, timeoutMs: 15 * MINUTE },
            { id: 'skin-editor', title: 'Editor de temas: cada parte de la terminal con su vista previa y sin nada cortado, también con los temas de fábrica; se elige una pieza pulsándola y cada opción (tamaños, letra, bordes, sombras, colores, icono, texto) cambia lo suyo y se deshace; menús del clic derecho, colores por shell, barras de desplazamiento y ventanas emergentes iguales en la terminal de verdad; orden, arrastre y menús sin salir de su barra; las 16 combinaciones de barras en la ventana de verdad; estilos, y el archivo exportado se vuelve a instalar igual', env: { E2E_SKIN_EDITOR_ONLY: '1' }, together: true, timeoutMs: 10 * MINUTE },
            { id: 'terminal-links', title: 'Enlaces: Ctrl+clic con confirmación, OSC 8, file:// sin ejecutar, rechazos del backend y desactivación (sin abrir el navegador)', env: { E2E_TERMINAL_LINKS_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'first-start', title: 'Primer arranque: la guía de primeros pasos sale la primera, nada más abrir y sin abrir Ajustes; se ve entera, resalta el botón +, el teclado la mueve sin llegar a la terminal y al cerrarla queda apagada', env: { E2E_FIRST_START_ONLY: '1' }, timeoutMs: 8 * MINUTE },
            { id: 'command-palette', title: 'Paleta de comandos: Ctrl+Shift+P, flechas y Escape, filtrado, Ajustes, comandos `:` con eco pegado al prompt, :keys y :ui-scale, aviso con texto sin enviar, limpiar y nueva pestaña', env: { E2E_COMMAND_PALETTE_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'command-marks', title: 'Marcas de orden OSC 133 en cmd, PowerShell y Git Bash: fin de orden, código de salida, marca de fallo, Intro vacío, eco pegado al prompt, copiar la salida, saltos con el teclado, aviso de orden larga y aviso del consejero aunque la orden falle antes de detectarse las IA', env: { E2E_COMMAND_MARKS_ONLY: '1', LTERMINAL_E2E_DETECTION_DELAY_MS: '20000' }, timeoutMs: 10 * MINUTE },
            { id: 'internal-set', title: ':set desde la terminal: sí/no, nombre con guiones, valor no válido, fuera de rango, lista filtrada, ajuste desconocido y varias órdenes escritas de golpe', env: { E2E_INTERNAL_SET_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            // 12-12: el escenario existía en smoke.mjs, pero ninguna suite lo
            // lanzaba.
            { id: 'internal-commands', title: 'Órdenes internas tecleadas: help y clear, :shell, :panel, :style, :theme, :font, :language, :terminal, :panes, :keys, :ui-scale y :default-terminal, sin que la shell las reciba', env: { E2E_INTERNAL_COMMANDS_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'hidden-enter', title: 'Intro con la ventana minimizada: una orden larga y una corta de PowerShell se ejecutan aunque la ventana no se vea', env: { E2E_HIDDEN_ENTER_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'output-speed', title: 'Velocidad de la salida: 2000 líneas en cmd y PowerShell, cuánto tardan y en cuántos trozos llegan', env: { E2E_OUTPUT_SPEED_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'busy-tabs', title: 'Pestañas ocupadas: una orden larga pone su nombre y color a la pestaña, avisa al terminar desde otra pestaña con «Ir a la pestaña» y el botón «En marcha» junta las que siguen y suelta la que termina', env: { E2E_BUSY_TABS_ONLY: '1' }, timeoutMs: 8 * MINUTE },
            { id: 'tab-tools', title: 'Pestañas y salida: renombrar con doble clic y paleta, Escape, nombre vacío, el nombre sobrevive al cambio de shell, color desde el menú de la pestaña, guardar el historial en un archivo y buscar una orden escrita para volver a escribirla sin ejecutarla', env: { E2E_TAB_TOOLS_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'context-menu-edit', title: 'Menú contextual: cortar y Supr sobre una parte interior de lo escrito (cmd, PowerShell, Git Bash), portapapeles, cursor de la shell donde estaba la selección y «Buscar» con la selección', env: { E2E_CONTEXT_MENU_EDIT_ONLY: '1' }, timeoutMs: 15 * MINUTE },
            { id: 'github-account', title: 'Mi GitHub con un gh simulado: sin sesión, gh auth login en una pestaña, cuenta y repositorios, crear, visibilidad, archivar y desarchivar, renombrar, borrar escribiendo el nombre y pidiendo delete_repo, y cerrar sesión', env: { E2E_GITHUB_ACCOUNT_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'settings-search', title: 'Ajustes: índice de apartados, búsqueda en todas las secciones (sin tildes), aviso sin coincidencias, Esc que vacía sin cerrar, explicación de cada fila al pasar el ratón y vistas previas de los temas dibujadas al llegar a ellas', env: { E2E_SETTINGS_SEARCH_ONLY: '1', LTERMINAL_E2E_SETTINGS_SAVE_DELAY_MS: '3000' }, timeoutMs: 6 * MINUTE },
            { id: 'settings-nav', title: 'Ajustes de arriba abajo: todas las pestañas en dos tamaños, los desplegables de Programas (abrir de arriba abajo, cerrar de abajo arriba y a medias), la rueda en los dos sentidos y un cambio deshecho, con el pie pegado abajo en el DOM y en la captura', env: { E2E_SETTINGS_NAV_ONLY: '1' }, together: true, timeoutMs: 20 * MINUTE },
            { id: 'startup-input', title: 'Una pestaña nueva acepta teclas en cuanto enseña su prompt: en los 15 idiomas, con filas del banner ocultas, sin imagen y en una carpeta llamada como la app', env: { E2E_STARTUP_INPUT_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'banner-image', title: 'Imagen a la izquierda del banner: logo de fábrica encima del margen, eco alineado, imagen propia validada, archivo ilegible con aviso, 12 columnas, apagada y restaurada', env: { E2E_BANNER_IMAGE_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'import-suggestion', title: 'Importar repositorios: sugerencia al entrar con cd, importar sin mover, estado de Git del importado, quitar de la lista, no volver a sugerir y apagarla en Ajustes', env: { E2E_IMPORT_SUGGESTION_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'ui-scale', title: 'Tamaño de la interfaz del 80 al 500 % y ventana mínima: márgenes, nada fuera de la ventana, un control entero a la vista en cada panel, la cabecera en su sitio con el teclado, la terminal sin escalar, atajos y valor guardado', env: { E2E_UI_SCALE_ONLY: '1' }, together: true, timeoutMs: 10 * MINUTE },
            { id: 'low-power', title: 'Modo de bajo consumo: sugerencia en un equipo de 2 hilos (simulado), activar, reflejo en Ajustes y apagar', env: { E2E_LOW_POWER_ONLY: '1' }, timeoutMs: 5 * MINUTE },
            { id: 'python-width', title: 'Python tecleado en cmd: ancho visible mientras corre (pyreadline3 repinta la ventana a cada tecla), tiempo de una línea, vuelta a la reserva al salir y opción de Ajustes', env: { E2E_PYTHON_WIDTH_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'fastfetch-matrix', title: 'Banner y fastfetch en cmd, PowerShell y Git Bash: al abrir, tras cls y tras redimensionar, con y sin imagen, sin líneas cortadas', env: { E2E_FASTFETCH_MATRIX_ONLY: '1' }, timeoutMs: 20 * MINUTE },
            { id: 'admin-real', title: 'Shells de administrador de verdad: gsudo y NSudo (cmd y PowerShell) abren con permisos de administrador según Windows (sin simular), pulsadas en un menú de entornos que no se mueve cuando llega el resto del inventario', env: { E2E_ADMIN_REAL_ONLY: '1', LTERMINAL_E2E_DETECTION_DELAY_MS: '15000' }, timeoutMs: 25 * MINUTE },
            { id: 'stale-catalog', title: 'Al actualizar desde otra build: el catálogo guardado por ella (con sus órdenes viejas) se tira y se rehace (la 82 instaló VirtualBox con la orden vieja)', env: { E2E_STALE_CATALOG_ONLY: '1' }, timeoutMs: 8 * MINUTE },
            { id: 'visual-tour', title: 'Recorrido visual: todas las pestañas de Ajustes, Proyectos, Biblioteca y Dependencias de arriba abajo, sin controles que desentonen y con márgenes mínimos en ambas densidades', env: { E2E_VISUAL_TOUR_ONLY: '1' }, together: true, timeoutMs: 15 * MINUTE },
            { id: 'admin-permissions', title: 'Permisos de administrador: sección igual al backend, arranque elevado apagado y persistente, NSudo deshabilitado con motivo o a través de gsudo (simulado), sin RUNASADMIN y sin pedir nunca el UAC', env: { E2E_WINDOWS_ADMIN_ONLY: '1' }, timeoutMs: 10 * MINUTE },
        ],
    },
    full: {
        title: 'Recorrido completo',
        skipReason: 'Ya se pasa dentro de «compilar», sobre el mismo ejecutable.',
        description: 'El E2E completo: ventana, shells y REPL, paneles, menús, ajustes, idiomas, dependencias y redimensionado.',
        scenarios: [
            { id: 'full', title: 'Recorrido completo', env: {}, timeoutMs: 40 * MINUTE },
        ],
    },
    // 23-12 (Romen): las distros en WSL1, aparte y solo a mano. Sin
    // E2E_ALLOW_WSL1 los E2E omiten WSL si hay alguna en WSL1, porque su
    // controlador (LXCORE.SYS) tumbó la VM de pruebas siete veces con un
    // pantallazo azul 0x1E (minidump del 22-12). PUEDE TUMBAR WINDOWS: guardar
    // el trabajo antes. En la VM con la distro en WSL2 no hace falta.
    wsl1: {
        title: 'Distros en WSL1 (opcional, aparte)',
        skipReason: 'No es por tiempo: con distros en WSL1, Windows puede caerse con un pantallazo azul (LXCORE.SYS). El recorrido completo prueba las distros en WSL2.',
        description: 'El recorrido completo con las distros en WSL1 incluidas. Puede tumbar Windows con un pantallazo azul 0x1E (LXCORE.SYS): no entra en ningún nivel y se lanza solo a mano.',
        optional: true,
        scenarios: [
            { id: 'wsl1-full', title: 'Recorrido completo con las distros en WSL1', env: { E2E_ALLOW_WSL1: '1' }, timeoutMs: 40 * MINUTE },
        ],
    },
    video: {
        title: 'Recorrido completo con vídeo',
        skipReason: 'Por tiempo: es el mismo recorrido que «compilar» ya pasa y graba.',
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
    'dependency-catalog': {
        title: 'Catálogo de Entorno y dependencias',
        description: 'Lee todas las secciones, grupos y acciones sin instalar nada, comprueba que cada una se ve y se lee entera, y repite la detección para comparar. Se desplaza y hace captura de una muestra por grupo.',
        scenarios: [
            {
                id: 'dependency-catalog',
                title: 'Catálogo completo de dependencias: cada acción se lee, se ve y no cambia al repetir la detección; familias anidadas, acciones confirmadas y comprobar la actualización',
                env: { E2E_DEPENDENCY_AUDIT_ONLY: '1', E2E_DEPENDENCY_SAMPLE_WALK: '1', E2E_DEPENDENCY_TIMEOUT_MS: '900000' },
                timeoutMs: 30 * MINUTE,
            },
        ],
    },
    'dependency-audit': {
        title: 'Auditoría del catálogo tarjeta a tarjeta (opcional)',
        skipReason: 'Por tiempo: tarda más de hora y media. `dependency-catalog` comprueba el mismo catálogo en unos minutos.',
        description: 'Recorre dos veces todas las secciones, grupos y acciones sin instalar nada, con una captura por acción y vídeo. Tarda más de hora y media: se lanza a mano; en las builds va `dependency-catalog`.',
        optional: true,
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
        skipReason: 'Por tiempo: `installer` pasa la misma comprobación sobre lo instalado.',
        description: 'Prueba corta del portable o de lo instalado: shells, un REPL y PATH, con vídeo. La pasa `installer` sobre lo instalado.',
        scenarios: [
            { id: 'distribution-path', title: 'Invocar desde el PATH', env: { E2E_PATH_INTEGRATION_ONLY: '1' }, timeoutMs: 10 * MINUTE },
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
        ],
    },
    // 12-11 (visto por Romen): casi todo se prueba con las sugerencias de la
    // línea de órdenes apagadas, porque cambian el eco. Esta suite repite los
    // escenarios de eco e integridad CON Clink y PSReadLine, como los tiene el
    // usuario. Desde el 21-12 entra en la release (EXTRA_RELEASE_SUITES).
    components: {
        title: 'Con los componentes del usuario',
        description: 'Eco, entrada larga, reflujo horizontal y marcas de orden con Clink y PSReadLine encendidos.',
        scenarios: [
            { id: 'components-horizontal', title: 'Integridad horizontal con Clink y PSReadLine', env: { E2E_HORIZONTAL_ONLY: '1', E2E_WITH_COMPONENTS: '1' }, timeoutMs: 20 * MINUTE },
            { id: 'components-horizontal-read', title: 'Leer una línea larga con la barra horizontal con Clink y PSReadLine', env: { E2E_HORIZONTAL_READ_ONLY: '1', E2E_WITH_COMPONENTS: '1' }, timeoutMs: 8 * MINUTE },
            { id: 'components-long-input', title: 'Entrada larga con comillas con Clink y PSReadLine', env: { E2E_LONG_INPUT_ONLY: '1', E2E_WITH_COMPONENTS: '1' }, timeoutMs: 15 * MINUTE },
            { id: 'components-input-follow', title: 'El cursor sigue a la vista con Clink y PSReadLine', env: { E2E_INPUT_FOLLOW_ONLY: '1', E2E_WITH_COMPONENTS: '1' }, timeoutMs: 15 * MINUTE },
            { id: 'components-command-marks', title: 'Marcas de orden OSC 133 con Clink y PSReadLine', env: { E2E_COMMAND_MARKS_ONLY: '1', E2E_WITH_COMPONENTS: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'components-action-at-once', title: 'Órdenes de las acciones de una vez (actionCommandsAtOnce) con Clink', env: { E2E_ACTION_AT_ONCE_ONLY: '1', E2E_WITH_COMPONENTS: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'components-library-at-once', title: 'Scripts de la Biblioteca de una vez (actionCommandsAtOnce) con Clink y PSReadLine, también si la terminal cambia de alto a media orden', env: { E2E_LIBRARY_AT_ONCE_ONLY: '1', E2E_WITH_COMPONENTS: '1' }, timeoutMs: 10 * MINUTE },
        ],
    },
    // 22-11 (Romen: «haz pruebas reales… que instale todas las aplicaciones no
    // instaladas o actualizaciones, con mensajes de error claros»). CAMBIA EL
    // EQUIPO: instala de verdad en la carpeta propia (E:\WTerminal\entornos).
    // No entra en ningún nivel de validación; se lanza a mano.
    // 22-11 noche: pruebas nuevas en rodaje. Desde el 21-12 la release las
    // pasa también (EXTRA_RELEASE_SUITES): un fallo suyo sale en el resumen.
    nuevas: {
        title: 'Pruebas en rodaje',
        description: 'Atajos, casillas de Ajustes y avisos emergentes; pasan a focused cuando salgan verdes varias veces.',
        scenarios: [
            {
                id: 'banner-before-prompt',
                title: 'Cabecera siempre encima del prompt en las distros que no ven el disco de Windows, aunque se prepare tarde (carrera forzada)',
                env: {
                    E2E_SHELL_MATRIX_ONLY: '1',
                    E2E_SHELL_MATRIX_IDS: 'wsl:WTerminal-CI,wsl:WTerminal-CI:sh',
                    E2E_SHELL_MATRIX_KNOWN_ONLY: '1',
                    LTERMINAL_E2E_BANNER_DELAY_MS: '700',
                },
                timeoutMs: 10 * MINUTE,
            },
            { id: 'shortcuts-all', title: 'Atajos de teclado pulsados de verdad: paleta, búsquedas, paneles (con atajos asignados a los que vienen vacíos), pestañas nueva/anterior/siguiente/cerrar, explorador y terminal limpia; todo vuelve como estaba', env: { E2E_SHORTCUTS_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            // 26-12: la Biblioteca y la Ruta actual, con la tabla común de tipos.
            { id: 'library-types', title: 'Tipos de archivo de la Biblioteca y la Ruta actual: los de la tabla común, una herramienta de Rust y una orden propia ejecutadas desde el panel, y el código fuente de un proyecto sin ofrecer', env: { E2E_LIBRARY_TYPES_ONLY: '1' }, timeoutMs: 8 * MINUTE },
            { id: 'notices', title: 'Avisos emergentes (gsudo, ayudante de la shell, perfil portable, actualizaciones de la app y de los programas, consejero de IA): Ahora no, No volver a mostrar guardado y Restaurar desde Ajustes', env: { E2E_NOTICES_ONLY: '1' }, timeoutMs: 8 * MINUTE },
            // 13-12: los 15 idiomas, cada pestaña de Ajustes y la ventana.
            { id: 'language-sweep', title: 'Barrido de los 15 idiomas: cada pestaña y subpestaña de Ajustes y la ventana, sin textos del catálogo español, palabras en -ción, claves ni {marcadores} a la vista', env: { E2E_LANGUAGE_SWEEP_ONLY: '1' }, together: true, timeoutMs: 25 * MINUTE },
            { id: 'settings-effects', title: 'Cada ajuste que se ve hace su efecto en pantalla y al devolverlo vuelve a como estaba: botones de la barra, colores, letra, cursor, márgenes, entorno oculto y entorno predeterminado', env: { E2E_SETTINGS_EFFECTS_ONLY: '1' }, together: true, timeoutMs: 10 * MINUTE },
            { id: 'settings-roundtrip', title: 'Todas las casillas y números de Ajustes: se guarda, cambia su ajuste y al desmarcarla todo queda como estaba (sin las que tocan Windows)', env: { E2E_SETTINGS_ROUNDTRIP_ONLY: '1' }, together: true, timeoutMs: 25 * MINUTE },
            // 28-12: existían, pero ninguna suite las lanzaba.
            { id: 'maximized-tab', title: 'La ventana sigue maximizada al abrir una pestaña y un REPL', env: { E2E_MAXIMIZED_TAB_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'maximized-preference', title: 'Iniciar maximizada se guarda y sigue así al reabrir Ajustes', env: { E2E_WINDOWS_MAXIMIZED_PREFERENCE_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'max-window', title: 'Ventana al máximo configurado tras rotar paneles: sigue respondiendo', env: { E2E_MAX_WINDOW_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'pane-matrix', title: 'Todas las divisiones de paneles, con varios entornos', env: { E2E_PANE_MATRIX_ONLY: '1' }, timeoutMs: 15 * MINUTE },
            { id: 'terminal-only', title: 'Modo de terminal limpia: se entra, se sale y todo vuelve', env: { E2E_TERMINAL_ONLY_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'progress-layout', title: 'Avance de una acción: la barra no mueve ni tapa la salida', env: { E2E_PROGRESS_LAYOUT_ONLY: '1' }, timeoutMs: 10 * MINUTE },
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
        skipReason: 'Instala y actualiza de verdad todo el catálogo en el equipo, durante horas. `admin-actions` y `downloads` instalan de verdad una muestra.',
        description: 'Pulsa Instalar en todo lo que falta y Actualizar en lo pendiente, espera el resultado, guarda la salida y comprueba con una detección nueva que lo instalado se ve instalado.',
        machineChange: true,
        scenarios: [
            { id: 'real-install', title: 'Instalar y actualizar de verdad todo el catálogo', env: { E2E_REAL_INSTALL_ONLY: '1', E2E_CAPTURE_SCREENSHOTS: '1' }, timeoutMs: 12 * 60 * MINUTE },
        ],
    },
    installer: {
        title: 'Instalador NSIS',
        description: 'Instala (un solo UAC), verifica archivos, registro y accesos directos, ejecuta el recorrido completo sobre lo instalado, desinstala comprobando que no queda nada y recorre a la vista las páginas de los dos asistentes.',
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
        skipReason: 'Cambia el equipo: desinstala programas en uso y deja Windows pendiente de reiniciar. `admin-actions` quita y vuelve a poner otros más pequeños.',
        description: 'Quita y vuelve a poner desde sus botones Dart, Gradle, Elixir y Scala (Chocolatey con gsudo) y MariaDB, PostgreSQL, R y QEMU (WinGet; OpenVPN no, porque reinstalar su controlador de red puede pedir reiniciar): tras cada paso, la tarjeta del panel enseña lo que toca y, tras ponerlo, su «Ver versión» acaba con ✔. Después pulsa «Activar Hyper-V», que deja Windows pendiente de reiniciar (se comprueba con destructiva-tras-reinicio). Solo donde elevar no pregunta.',
        machineChange: true,
        optional: true,
        scenarios: [
            { id: 'destructive', title: 'Quitar y volver a poner 8 herramientas desde sus botones y activar Hyper-V', env: { E2E_ADMIN_ACTIONS_ONLY: '1', E2E_DESTRUCTIVE: '1', E2E_DESTRUCTIVE_HYPERV: 'activar' }, timeoutMs: 4 * 60 * MINUTE },
        ],
    },
    'destructiva-tras-reinicio': {
        title: 'Acciones destructivas, tras el reinicio (opcional)',
        skipReason: 'Necesita reiniciar Windows después de la suite anterior.',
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
    // 30-12 (Romen: «no borramos, quitamos de las suites default, y creamos las
    // nuevas sustitutas»). Lo que ahora comprueba otra prueba en menos tiempo.
    'a-fondo': {
        title: 'Lo mismo, paso a paso (opcional)',
        skipReason: 'Por tiempo: otras pruebas de esta build comprueban lo mismo más deprisa.',
        description: 'Las pruebas largas que las builds ya no pasan porque otra comprueba lo mismo en menos tiempo: Ajustes en cada paso de la rueda, cada casilla por separado, Dependencias con una detección por prueba y el recorrido visual con vídeo. Unos 20 minutos.',
        optional: true,
        scenarios: [
            { id: 'settings-nav-in-depth', title: 'Ajustes de arriba abajo, mirando el pie en cada paso de la rueda', env: { E2E_SETTINGS_NAV_ONLY: '1', E2E_IN_DEPTH: '1' }, together: true, timeoutMs: 20 * MINUTE },
            { id: 'settings-roundtrip-in-depth', title: 'Cada casilla y número de Ajustes por separado', env: { E2E_SETTINGS_ROUNDTRIP_ONLY: '1', E2E_IN_DEPTH: '1' }, together: true, timeoutMs: 25 * MINUTE },
            { id: 'update-retry', title: 'Reintentar la comprobación de actualizaciones no culpa a las claves', env: { E2E_UPDATE_RETRY_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'framework-categories', title: 'Frameworks agrupados por familia en Entorno y dependencias', env: { E2E_FRAMEWORK_CATEGORIES_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'dependency-detection', title: 'Entorno y dependencias termina de detectar', env: { E2E_DEPENDENCY_DETECTION_ONLY: '1' }, timeoutMs: 15 * MINUTE },
            { id: 'dependency-actions', title: 'Una familia de dependencias enseña sus acciones reales sin auditar el resto', env: { E2E_DEPENDENCY_ACTIONS_ONLY: '1' }, timeoutMs: 10 * MINUTE },
            { id: 'distribution-panels', title: 'Paneles y márgenes', env: { E2E_VISUAL_TOUR_ONLY: '1', E2E_CAPTURE_VIDEO: '1' }, timeoutMs: 10 * MINUTE },
        ],
    },
    'entornos-opcionales': {
        title: 'Entornos que el recorrido omite (opcional)',
        description: 'Abre uno a uno gsudo y NSudo (comprueba que son administrador y TrustedInstaller), los asistentes de IA (arrancan y enseñan algo; no se escribe nada ni se guarda su pantalla), los clientes de bases de datos sin servidor (prompt, contraseña o «no conecta», sin colgarse) y k9s sin clúster. Docker solo con E2E_OPTIONAL_DOCKER=1.',
        optional: true,
        scenarios: [
            { id: 'optional-environments', title: 'Abrir los entornos omitidos del recorrido completo', env: { E2E_OPTIONAL_ENVIRONMENTS_ONLY: '1', LTERMINAL_E2E_ALLOW_NSUDO: '1' }, timeoutMs: 40 * MINUTE },
        ],
    },
};

/** Suites que antes no corría ningún nivel y que la release pasa ahora (el
 *  build las añade con -ExtraSuites, que -ReleaseValidation enciende). */
export const EXTRA_RELEASE_SUITES = ['components', 'nuevas', 'intermitentes', 'entornos-opcionales', 'admin-actions'];

/** Suites que no entran en ningún nivel: cambian el equipo para siempre o lo
 *  reinician, preparan la máquina, pueden tumbar Windows (wsl1) o repiten con
 *  más detalle lo que otra ya comprueba (dependency-audit, a-fondo). Se lanzan a mano. */
export const MANUAL_ONLY_SUITES = ['a-fondo', 'dependency-audit', 'destructiva', 'destructiva-tras-reinicio', 'real-install', 'wsl1'];

/** Suites que componen cada nivel de validación del build. */
export const VALIDATION_LEVELS = {
    // -FullTests: el recorrido completo ya lo ejecuta el build sobre el
    // ejecutable y el portable; aquí se añaden las regresiones enfocadas.
    full: ['focused'],
    // -ReleaseValidation: todo lo necesario para dar una release por buena.
    // 21-12 (Romen: «añade las que no corren en ningún nivel… y que las pase
    // todas»): también las suites que antes iban a mano y no cambian el equipo
    // para siempre. admin-actions va la última porque quita y vuelve a poner
    // Ant y Maven. Fuera de todo nivel quedan solo destructiva,
    // destructiva-tras-reinicio (reinicia por Hyper-V) y real-install (prepara
    // la máquina, horas).
    // Sin `video`: ese recorrido lo graba el build sobre la carpeta desempaquetada.
    release: ['focused', 'downloads', 'dependency-catalog', 'installer', ...EXTRA_RELEASE_SUITES],
    // -QuickValidation: lo mismo sin repetir. La carpeta desempaquetada graba el
    // único recorrido completo y cada escenario usa su bloque `quick`.
    quick: ['focused', 'downloads', 'dependency-catalog', 'installer'],
};

/** Dos tandas: las que pueden ir a la vez, de más a menos larga para que las dos
 *  ventanas acaben juntas, y las demás, una a una y en su orden. */
export function splitPlan(plan, windows) {
    const together = windows > 1 ? plan.filter((item) => item.together).sort((a, b) => b.timeoutMs - a.timeoutMs) : [];
    return { together, alone: plan.filter((item) => !together.includes(item)) };
}

/** Las pruebas que han fallado a ratos. La suite `intermitentes` las repite
 *  tres veces cada una para saber si un arreglo aguanta, y la pasa toda
 *  release (EXTRA_RELEASE_SUITES). Se sacan de focused y components, así que
 *  siempre son las mismas que en la release. Entra la que falle; sale tras
 *  cinco builds seguidas bien y sigue pasando una vez en su suite. El 29-12
 *  salieron 26 de 30: 24 sin un fallo desde la build 14 y dos con uno antiguo. */
export const INTERMITTENT_SCENARIOS = [
    'scrollback-output', // falló en la 41
    'settings-search', 'components-command-marks', 'components-action-at-once', // fallaron en la 39
];
/** Repeticiones de cada intermitente. */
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
                    together: scenario.together === true,
                });
            }
        }
    }
    return plan;
}
