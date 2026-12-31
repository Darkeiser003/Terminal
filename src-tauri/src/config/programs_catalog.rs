//! El catálogo de ajustes de los programas (27-12, Romen: «apenas hay una
//! fracción minúscula… me gustaría hacer algún criterio y aplicarlo»). El
//! criterio, igual para todos (y en `uso/configuracion/programas-cmd-powershell-y-git`):
//!
//! - entra un PROGRAMA que se usa en la terminal y que documenta dónde guarda
//!   sus ajustes (una variable de usuario, su orden `config` o un archivo);
//! - entra un AJUSTE que el programa documenta, que se nota al trabajar (cómo
//!   se escribe, qué enseña, historial, red y descargas, velocidad, memoria,
//!   avisos, telemetría o valores de los proyectos nuevos) y que tiene unos
//!   valores que se pueden comprobar;
//! - NO entra lo que quita seguridad, las claves, lo que solo tiene sentido
//!   en cada proyecto, lo que pide administrador ni las carpetas, que lleva
//!   «Entornos y programas».
//!
//! Un id en MAYÚSCULAS es una variable de usuario; los demás los guarda
//! `programs.rs` o `programs_more.rs` donde los lee cada programa.

use super::programs::{ProgramSection, ProgramSetting, SettingKind, SettingOption};
use super::programs_more::{option, section, setting, toggle};

fn choice(
    id: &str,
    label: &str,
    description: &str,
    default_value: &str,
    options: Vec<SettingOption>,
) -> ProgramSetting {
    setting(
        id,
        label,
        description,
        SettingKind::Choice,
        default_value,
        options,
    )
}

fn text(id: &str, label: &str, description: &str, default_value: &str) -> ProgramSetting {
    setting(
        id,
        label,
        description,
        SettingKind::Text,
        default_value,
        Vec::new(),
    )
}

fn number(
    id: &str,
    label: &str,
    description: &str,
    default_value: &str,
    range: (u32, u32),
) -> ProgramSetting {
    ProgramSetting {
        range: Some(range),
        ..setting(
            id,
            label,
            description,
            SettingKind::Number,
            default_value,
            Vec::new(),
        )
    }
}

/// Lo que se suma a los programas que ya estaban en `programs.rs` y
/// `programs_more.rs`.
pub fn more_settings(program: &str) -> Vec<ProgramSetting> {
    match program {
        "cmd" => vec![
            choice("DIRCMD", "Cómo lista dir", "Las opciones que dir usa siempre (la variable DIRCMD).", "", vec![option("/OGN", "Carpetas primero, por nombre"), option("/O-D", "Lo más reciente primero"), option("/W", "En columnas"), option("/A", "También lo oculto")]),
            choice("COPYCMD", "Al copiar encima de un archivo", "Si copy, move y xcopy preguntan antes de sobrescribir (la variable COPYCMD).", "", vec![option("/-Y", "Preguntar siempre"), option("/Y", "Sobrescribir sin preguntar")]),
        ],
        "powershell" => vec![
            choice("tabCompletion", "Tecla Tab", "Cómo completa nombres y parámetros.", "TabCompleteNext", vec![option("TabCompleteNext", "Ir pasando por las opciones"), option("MenuComplete", "Un menú para elegir con las flechas"), option("Complete", "Hasta donde coincidan, como bash")]),
            toggle("historySearchArrows", "Buscar en el historial con ↑ y ↓", "Escribe el principio de una orden y ↑ trae las que empiezan igual.", "false"),
            toggle("historySearchCursorMovesToEnd", "Cursor al final al traer una orden", "Al buscar en el historial.", "false"),
            choice("historySaveStyle", "Cuándo guarda el historial", "El que comparten todas las sesiones.", "SaveIncrementally", vec![option("SaveIncrementally", "Tras cada orden"), option("SaveAtExit", "Al cerrar"), option("SaveNothing", "No guardarlo")]),
            toggle("showToolTips", "Ayuda de cada opción al completar", "La descripción que sale bajo el menú.", "true"),
            choice("predictionSource", "Sugerencias de PSReadLine", "De dónde salen las que escribe en gris (PSReadLine 2.2 o posterior).", "", vec![option("None", "Ninguna"), option("History", "Del historial"), option("HistoryAndPlugin", "Del historial y los complementos")]),
            choice("predictionViewStyle", "Cómo se ven las sugerencias", "Se cambia también con F2.", "InlineView", vec![option("InlineView", "En la misma línea"), option("ListView", "En una lista debajo")]),
            toggle("hideProgress", "Sin barras de progreso", "En Windows PowerShell 5, las descargas con Invoke-WebRequest van mucho más rápido.", "false"),
        ],
        "pwsh" => vec![
            choice("tabCompletion", "Tecla Tab", "Cómo completa nombres y parámetros.", "TabCompleteNext", vec![option("TabCompleteNext", "Ir pasando por las opciones"), option("MenuComplete", "Un menú para elegir con las flechas"), option("Complete", "Hasta donde coincidan, como bash")]),
            toggle("historySearchArrows", "Buscar en el historial con ↑ y ↓", "Escribe el principio de una orden y ↑ trae las que empiezan igual.", "false"),
            toggle("historySearchCursorMovesToEnd", "Cursor al final al traer una orden", "Al buscar en el historial.", "false"),
            choice("historySaveStyle", "Cuándo guarda el historial", "El que comparten todas las sesiones.", "SaveIncrementally", vec![option("SaveIncrementally", "Tras cada orden"), option("SaveAtExit", "Al cerrar"), option("SaveNothing", "No guardarlo")]),
            toggle("showToolTips", "Ayuda de cada opción al completar", "La descripción que sale bajo el menú.", "true"),
            choice("predictionSource", "Sugerencias de PSReadLine", "De dónde salen las que escribe en gris (PSReadLine 2.2 o posterior).", "", vec![option("None", "Ninguna"), option("History", "Del historial"), option("HistoryAndPlugin", "Del historial y los complementos")]),
            choice("predictionViewStyle", "Cómo se ven las sugerencias", "Se cambia también con F2.", "InlineView", vec![option("InlineView", "En la misma línea"), option("ListView", "En una lista debajo")]),
            toggle("hideProgress", "Sin barras de progreso", "En Windows PowerShell 5, las descargas con Invoke-WebRequest van mucho más rápido.", "false"),
            choice("errorView", "Cómo enseña los errores", "Cortos o con todo el detalle.", "ConciseView", vec![option("ConciseView", "Cortos"), option("NormalView", "Como en PowerShell 5"), option("DetailedView", "Con todo el detalle")]),
            toggle("POWERSHELL_TELEMETRY_OPTOUT", "Sin telemetría", "PowerShell 7 no envía datos de uso a Microsoft.", "false"),
            choice("POWERSHELL_UPDATECHECK", "Avisar de versiones nuevas de PowerShell", "Al abrir una sesión.", "Default", vec![option("Default", "De todas"), option("LTS", "Solo las de soporte largo"), option("Off", "No avisar")]),
        ],
        "gitbash" => vec![
            number("historyFileSize", "Historial guardado en disco", "Cuántas órdenes conserva .bash_history (HISTFILESIZE).", "500", (100, 1000000)),
            toggle("historyAppend", "Sumar el historial de todas las pestañas", "Al cerrar, cada pestaña añade sus órdenes en vez de borrar las de las demás (histappend).", "false"),
            toggle("historyTime", "Guardar la hora de cada orden", "history enseña el día y la hora (HISTTIMEFORMAT).", "false"),
            toggle("autocd", "Entrar en una carpeta con solo su nombre", "Sin escribir cd delante (autocd).", "false"),
            toggle("showAllIfAmbiguous", "Enseñar las opciones al primer Tab", "Sin tener que pulsar Tab dos veces.", "false"),
            toggle("coloredStats", "Colores al completar", "Carpetas, ejecutables y enlaces, cada uno con su color.", "false"),
            toggle("historySearchArrows", "Buscar en el historial con ↑ y ↓", "Escribe el principio de una orden y ↑ trae las que empiezan igual.", "false"),
        ],
        "git" => vec![
            choice("merge.conflictStyle", "Cómo enseña un conflicto", "Con «zdiff3» se ve también cómo estaba antes el trozo en conflicto.", "merge", vec![option("merge", "Tu versión y la otra"), option("diff3", "Las dos y la original"), option("zdiff3", "Las dos y la original, sin lo repetido")]),
            choice("merge.ff", "Mezclar avanzando", "Qué hace git merge cuando basta con avanzar la rama.", "true", vec![option("true", "Avanzar si se puede"), option("false", "Crear siempre un commit de mezcla"), option("only", "Solo avanzar; si no se puede, parar")]),
            toggle("rerere.enabled", "Recordar cómo resolviste un conflicto", "Si vuelve a salir el mismo, Git repite tu solución.", "false"),
            choice("diff.algorithm", "Cómo compara archivos", "«histogram» suele dar diferencias más fáciles de leer.", "myers", vec![option("myers", "myers"), option("minimal", "minimal"), option("patience", "patience"), option("histogram", "histogram")]),
            choice("diff.colorMoved", "Marcar lo que solo cambió de sitio", "Pinta de otro color las líneas movidas en git diff.", "no", vec![option("no", "No"), option("default", "Sí"), option("zebra", "Sí, alternando colores")]),
            toggle("diff.mnemonicPrefix", "Decir de dónde sale cada lado", "git diff escribe i/, w/ o c/ (índice, carpeta, commit) en vez de a/ y b/.", "false"),
            toggle("commit.verbose", "Ver los cambios al escribir el commit", "El editor del mensaje enseña debajo lo que vas a confirmar.", "false"),
            toggle("rebase.autoStash", "Guardar lo pendiente al hacer rebase", "Aparta tus cambios sin confirmar y los devuelve al terminar.", "false"),
            toggle("rebase.autoSquash", "Unir los commits «fixup!» al hacer rebase", "Coloca cada arreglo junto al commit que corrige en git rebase -i.", "false"),
            toggle("rebase.updateRefs", "Mover las ramas intermedias al hacer rebase", "Si varias ramas van una sobre otra, las actualiza todas.", "false"),
            choice("push.default", "Qué sube git push", "Cuando no dices qué rama.", "simple", vec![option("simple", "La actual, a la del mismo nombre"), option("current", "La actual, creándola si no existe"), option("upstream", "La actual, a la que sigue"), option("nothing", "Nada: hay que decirlo")]),
            toggle("push.followTags", "Subir también las etiquetas", "git push envía las etiquetas anotadas de los commits que subes.", "false"),
            toggle("fetch.pruneTags", "Limpiar etiquetas borradas al traer", "git fetch quita las etiquetas que ya no están en el servidor, también las tuyas sin subir.", "false"),
            number("fetch.parallel", "Descargas a la vez", "De cuántos remotos o submódulos trae a la vez (0: los que convengan).", "1", (0, 64)),
            toggle("submodule.recurse", "Llevar los submódulos al día", "checkout, pull y switch actualizan también los submódulos.", "false"),
            toggle("status.showStash", "Recordar lo apartado en git status", "Dice cuántos cambios tienes guardados con git stash.", "false"),
            choice("status.showUntrackedFiles", "Archivos sin seguir en git status", "Cuánto detalle enseña de lo que Git aún no controla.", "normal", vec![option("normal", "Carpetas y archivos"), option("all", "Todos los archivos, uno a uno"), option("no", "Ninguno")]),
            choice("branch.sort", "Orden de las ramas", "Cómo las lista git branch.", "refname", vec![option("refname", "Por nombre"), option("-committerdate", "Las últimas usadas primero")]),
            choice("tag.sort", "Orden de las etiquetas", "Cómo las lista git tag.", "refname", vec![option("refname", "Por nombre"), option("version:refname", "Por número de versión"), option("-creatordate", "Las más recientes primero")]),
            choice("column.ui", "Ramas y etiquetas en columnas", "Aprovecha el ancho de la terminal.", "never", vec![option("never", "No"), option("auto", "Sí")]),
            choice("log.date", "Fechas de git log", "Cómo se escriben.", "default", vec![option("default", "Las de Git"), option("relative", "Relativas («hace 2 días»)"), option("iso", "ISO (2026-12-27 19:05)"), option("local", "En tu hora"), option("human", "Cortas")]),
            choice("help.autoCorrect", "Órdenes mal escritas", "Qué hace si escribes «git stauts».", "0", vec![option("0", "Sugerir la correcta"), option("prompt", "Preguntar si la ejecuta"), option("never", "Solo avisar del error")]),
            toggle("core.fsmonitor", "Vigilar los cambios de la carpeta", "git status va mucho más rápido en repositorios grandes; deja un proceso de Git abierto por repositorio.", "false"),
            toggle("core.untrackedCache", "Recordar los archivos sin seguir", "Acelera git status guardando qué carpetas no han cambiado.", "false"),
            toggle("core.quotePath", "Escribir las tildes como códigos", "Apagado, git status enseña «canción.txt» en vez de «canci\\303\\263n.txt».", "true"),
            toggle("grep.lineNumber", "Número de línea en git grep", "Cada resultado dice en qué línea está.", "false"),
        ],
        "npm" => vec![
            toggle("save-exact", "Guardar la versión exacta", "npm install apunta «1.2.3» en vez de «^1.2.3» en package.json.", "false"),
            choice("loglevel", "Cuánto cuenta npm", "El detalle de sus mensajes.", "notice", vec![option("error", "Solo errores"), option("warn", "Errores y avisos"), option("notice", "Lo normal"), option("http", "También cada descarga"), option("verbose", "Todo")]),
            toggle("progress", "Barra de progreso de npm", "Mientras instala.", "true"),
            toggle("engine-strict", "Respetar la versión de Node que pide cada paquete", "Con un paquete que no la admite, se para en vez de avisar.", "false"),
            toggle("ignore-scripts", "No ejecutar scripts al instalar", "Más seguro, pero algunos paquetes no terminan de instalarse sin ellos.", "false"),
            number("min-release-age", "Días de espera antes de instalar una versión nueva", "Evita versiones recién publicadas, por si resultan maliciosas.", "", (0, 365)),
            toggle("prefer-offline", "Usar antes la caché", "Descarga solo lo que no tenga guardado.", "false"),
            number("maxsockets", "Conexiones a la vez", "A cada servidor.", "15", (1, 100)),
            number("fetch-retries", "Reintentos de descarga", "Si la red falla.", "2", (0, 20)),
            text("init-author-name", "Autor de los proyectos nuevos", "Lo que npm init escribe en package.json.", ""),
            text("init-license", "Licencia de los proyectos nuevos", "Lo que npm init escribe en package.json (por ejemplo MIT).", "ISC"),
            choice("init-type", "Módulos de los proyectos nuevos", "Si usan import o require.", "commonjs", vec![option("commonjs", "CommonJS (require)"), option("module", "Módulos ES (import)")]),
        ],
        "node" => vec![
            choice("NODE_REPL_MODE", "Modo del REPL", "Con «strict», el REPL avisa de más errores.", "sloppy", vec![option("sloppy", "sloppy"), option("strict", "strict")]),
            toggle("NODE_NO_WARNINGS", "Sin avisos de Node", "Oculta los de funciones obsoletas o experimentales.", "false"),
            toggle("NODE_USE_SYSTEM_CA", "Usar los certificados de Windows", "Para redes de empresa con su propio certificado (Node 23.8 o posterior).", "false"),
        ],
        "pip" => vec![
            toggle("global.require-virtualenv", "Instalar solo dentro de un entorno virtual", "Fuera de uno, pip se para y no toca el Python del sistema.", "false"),
            choice("global.progress-bar", "Barra de progreso de pip", "Durante las descargas.", "on", vec![option("on", "Sí"), option("off", "No"), option("raw", "Solo números")]),
            number("global.retries", "Reintentos de conexión", "Si la red falla.", "5", (0, 50)),
            choice("install.upgrade-strategy", "Al actualizar un paquete", "Qué hace con las dependencias que ya tiene.", "only-if-needed", vec![option("only-if-needed", "Cambiarlas solo si hace falta"), option("eager", "Actualizarlas también")]),
            toggle("global.prefer-binary", "Preferir paquetes ya compilados", "Aunque haya una versión más nueva que habría que compilar.", "false"),
        ],
        "python" => vec![
            toggle("PYTHONUNBUFFERED", "Escribir la salida al momento", "Lo que imprime un script sale línea a línea, también por una tubería.", "false"),
            toggle("PYTHONDEVMODE", "Modo de desarrollo", "Más comprobaciones y avisos al ejecutar; va más lento.", "false"),
            choice("PYTHONWARNINGS", "Avisos", "Los de funciones obsoletas y similares.", "", vec![option("ignore", "Ocultarlos"), option("default", "Enseñar cada uno una vez"), option("always", "Enseñarlos siempre"), option("error", "Tratarlos como errores")]),
            toggle("PYTHONFAULTHANDLER", "Decir dónde se rompió", "Si Python se cierra de golpe, enseña en qué línea estaba.", "false"),
            toggle("PYTHONNOUSERSITE", "Ignorar los paquetes del usuario", "No carga lo instalado con pip install --user.", "false"),
        ],
        "winget" => vec![
            number("source.autoUpdateIntervalInMinutes", "Minutos entre actualizaciones del catálogo", "0: solo cuando lo pidas.", "5", (0, 43200)),
            choice("network.downloader", "Con qué descarga", "Si las descargas fallan o van lentas, prueba el otro.", "default", vec![option("default", "El que elija WinGet"), option("do", "Optimización de distribución"), option("wininet", "Descarga directa")]),
            toggle("installBehavior.disableInstallNotes", "Sin notas al terminar", "Oculta los mensajes que deja cada paquete tras instalarse.", "false"),
            toggle("uninstallBehavior.purgePortablePackage", "Borrar también los datos de los programas portables", "Al desinstalarlos, quita toda su carpeta.", "false"),
            toggle("visual.anonymizeDisplayedPaths", "Ocultar tu carpeta en las rutas", "Escribe %LOCALAPPDATA% en vez de tu nombre de usuario.", "true"),
            toggle("visual.enableSixels", "Iconos de los paquetes", "Los enseña como imágenes en la terminal (WTerminal las admite).", "false"),
            choice("logging.level", "Detalle del registro", "El que guarda en sus archivos.", "info", vec![option("verbose", "Todo"), option("info", "Lo normal"), option("warning", "Avisos y errores"), option("error", "Solo errores")]),
        ],
        "claude" => vec![
            choice("effortLevel", "Esfuerzo", "Cuánto piensa antes de contestar.", "", vec![option("low", "Bajo"), option("medium", "Medio"), option("high", "Alto"), option("xhigh", "Muy alto")]),
            text("language", "Idioma en el que contesta", "Por ejemplo «spanish». Vacío: el que uses tú.", ""),
            choice("outputStyle", "Estilo de las respuestas", "Cómo explica lo que hace.", "default", vec![option("default", "Normal"), option("Explanatory", "Explicando el porqué"), option("Learning", "Para aprender: te deja partes a ti")]),
            choice("editorMode", "Teclas al escribir", "Las de siempre o las de Vim.", "normal", vec![option("normal", "Normales"), option("vim", "Vim")]),
            choice("tui", "Pantalla", "A pantalla completa no parpadea y tiene su propio desplazamiento.", "default", vec![option("default", "Clásica"), option("fullscreen", "Completa")]),
            choice("viewMode", "Detalle de lo que hace", "Cuánto se ve de cada herramienta que usa.", "default", vec![option("default", "Lo normal"), option("verbose", "Todo"), option("focus", "Solo lo principal")]),
            choice("autoUpdatesChannel", "Versiones que recibe", "La estable va una semana por detrás y se salta las que dan problemas.", "latest", vec![option("latest", "La última"), option("stable", "La estable")]),
            toggle("autoCompactEnabled", "Resumir la conversación cuando se llena", "Sigue trabajando sin que tengas que pedirlo.", "true"),
            toggle("spinnerTipsEnabled", "Consejos mientras trabaja", "Los que salen junto a la animación.", "true"),
            toggle("showTurnDuration", "Decir cuánto ha tardado", "Al final de cada respuesta.", "true"),
            toggle("prefersReducedMotion", "Menos animaciones", "Quita los brillos y los giros.", "false"),
            toggle("syntaxHighlightingDisabled", "Código sin colores", "En los cambios, los bloques de código y las vistas de archivos.", "false"),
            toggle("respectGitignore", "Respetar .gitignore al citar archivos", "Con @ no salen los archivos ignorados.", "true"),
        ],
        "codex" => vec![
            choice("model_verbosity", "Longitud de las respuestas", "Cuánto escribe al contestar.", "", vec![option("low", "Corta"), option("medium", "Media"), option("high", "Larga")]),
            choice("model_reasoning_summary", "Resumen de lo que piensa", "Lo que enseña mientras razona.", "auto", vec![option("auto", "Automático"), option("concise", "Breve"), option("detailed", "Detallado"), option("none", "Ninguno")]),
            toggle("hide_agent_reasoning", "Ocultar el razonamiento", "Solo se ven las respuestas y las órdenes.", "false"),
            choice("web_search", "Buscar en Internet", "«Guardadas» usa páginas ya recogidas, sin visitar la web en directo.", "", vec![option("disabled", "No"), option("cached", "Guardadas"), option("live", "En directo")]),
            choice("file_opener", "Abrir los archivos citados con", "Los nombres de archivo de sus respuestas son enlaces.", "vscode", vec![option("vscode", "VS Code"), option("cursor", "Cursor"), option("windsurf", "Windsurf"), option("none", "Sin enlaces")]),
            toggle("check_for_update_on_startup", "Avisar de versiones nuevas de Codex", "Al arrancar.", "true"),
        ],
        _ => Vec::new(),
    }
}

/// Los programas que solo están aquí.
pub fn more_sections() -> Vec<ProgramSection> {
    vec![
        section(
            "gh",
            "GitHub CLI",
            "gh config set (%APPDATA%\\GitHub CLI\\config.yml)",
            None,
            vec![
                choice("git_protocol", "Cómo clona y sube", "La dirección que pone a los repositorios.", "https", vec![option("https", "HTTPS"), option("ssh", "SSH (con tu clave)")]),
                text("editor", "Editor de gh", "Con el que escribes issues y pull requests (por ejemplo «code --wait»). Vacío: el de Git.", ""),
                choice("prompt", "Preguntas en la terminal", "Si pregunta lo que falta o termina con un error.", "enabled", vec![option("enabled", "Preguntar"), option("disabled", "No preguntar")]),
                choice("prefer_editor_prompt", "Escribir los textos en el editor", "Abre el editor directamente al crear issues y pull requests.", "disabled", vec![option("disabled", "No"), option("enabled", "Sí")]),
                text("pager", "Paginador de gh", "El programa que enseña las salidas largas (por ejemplo «less -R»).", ""),
                choice("spinner", "Animación mientras espera", "El indicador que gira durante las consultas.", "enabled", vec![option("enabled", "Sí"), option("disabled", "No")]),
                choice("color_labels", "Etiquetas con su color de GitHub", "En las listas de issues y pull requests.", "disabled", vec![option("disabled", "No"), option("enabled", "Sí")]),
                choice("telemetry", "Telemetría de gh", "Los datos de uso que envía a GitHub.", "enabled", vec![option("enabled", "Enviar"), option("disabled", "No enviar")]),
            ],
        ),
        section(
            "wsl",
            "WSL",
            "~\\.wslconfig",
            Some("Vale para todas las distribuciones WSL 2, tras cerrarlas con «wsl --shutdown»."),
            vec![
                choice("wsl2.memory", "Memoria", "La máxima que puede usar WSL. De fábrica, la mitad de la del equipo.", "", vec![option("2GB", "2GB"), option("4GB", "4GB"), option("6GB", "6GB"), option("8GB", "8GB"), option("12GB", "12GB"), option("16GB", "16GB"), option("24GB", "24GB"), option("32GB", "32GB")]),
                number("wsl2.processors", "Procesadores", "Cuántos puede usar. De fábrica, todos.", "", (1, 256)),
                choice("wsl2.swap", "Memoria de intercambio", "Disco que usa cuando falta memoria. De fábrica, un cuarto de la del equipo.", "", vec![option("0", "Ninguna"), option("2GB", "2GB"), option("4GB", "4GB"), option("8GB", "8GB"), option("16GB", "16GB")]),
                choice("experimental.autoMemoryReclaim", "Devolver la memoria que no usa", "Qué hace WSL con la caché cuando está parado.", "dropCache", vec![option("dropCache", "Toda de golpe"), option("gradual", "Poco a poco"), option("disabled", "No devolverla")]),
                choice("wsl2.networkingMode", "Red", "Con «Reflejada», WSL comparte las conexiones de Windows (VPN, IPv6 y localhost en los dos sentidos).", "nat", vec![option("nat", "Propia (NAT)"), option("mirrored", "Reflejada"), option("none", "Sin red")]),
                toggle("wsl2.localhostForwarding", "Ver en Windows lo que escucha en WSL", "Con la red propia, localhost:puerto llega a WSL.", "true"),
                toggle("wsl2.dnsTunneling", "Resolver nombres a través de Windows", "Mejora la compatibilidad con VPN.", "true"),
                toggle("wsl2.autoProxy", "Usar el proxy de Windows", "Si Windows sale a Internet por uno.", "true"),
                toggle("wsl2.guiApplications", "Programas con ventana", "Permite abrir aplicaciones gráficas de Linux.", "true"),
                toggle("wsl2.nestedVirtualization", "Máquinas virtuales dentro de WSL", "Necesario para KVM y emuladores.", "true"),
                toggle("experimental.sparseVhd", "Discos que encogen", "Los discos de las distribuciones nuevas devuelven el espacio que liberan.", "false"),
                toggle("wsl2.telemetry", "Telemetría de WSL", "Los datos de diagnóstico que envía a Microsoft.", "true"),
            ],
        ),
        section(
            "docker",
            "Docker",
            "Variables de usuario de Windows",
            Some("Vale en las pestañas nuevas."),
            vec![
                toggle("DOCKER_CLI_HINTS", "Consejos al terminar", "Los «What’s next» que salen tras cada orden.", "true"),
                choice("BUILDKIT_PROGRESS", "Cómo enseña docker build", "«Texto seguido» deja ver entera la salida de cada paso.", "auto", vec![option("auto", "Automático"), option("tty", "Pasos que se pliegan"), option("plain", "Texto seguido"), option("quiet", "Nada")]),
                choice("COMPOSE_PROGRESS", "Cómo enseña docker compose", "El progreso al levantar o parar servicios.", "auto", vec![option("auto", "Automático"), option("tty", "Pasos que se pliegan"), option("plain", "Texto seguido"), option("quiet", "Nada")]),
                number("COMPOSE_PARALLEL_LIMIT", "Operaciones de compose a la vez", "Bájalo si tu red o tu disco van justos.", "", (1, 256)),
                toggle("COMPOSE_REMOVE_ORPHANS", "Quitar los contenedores que sobran", "Los de servicios que ya no están en el archivo de compose.", "false"),
                toggle("COMPOSE_MENU", "Menú de teclas en compose up", "La línea de atajos que sale debajo.", "true"),
                choice("DOCKER_DEFAULT_PLATFORM", "Plataforma de las imágenes", "Para qué procesador las descarga y construye.", "", vec![option("linux/amd64", "linux/amd64"), option("linux/arm64", "linux/arm64")]),
            ],
        ),
        section(
            "uv",
            "uv (Python)",
            "Variables de usuario de Windows",
            Some("Vale en las pestañas nuevas."),
            vec![
                choice("UV_PYTHON_PREFERENCE", "Qué Python usa", "El que descarga uv o el instalado en el equipo.", "managed", vec![option("managed", "Mejor el de uv"), option("only-managed", "Solo el de uv"), option("system", "Mejor el del equipo"), option("only-system", "Solo el del equipo")]),
                choice("UV_PYTHON_DOWNLOADS", "Descargar Python", "Si falta la versión que pide un proyecto.", "automatic", vec![option("automatic", "Sin preguntar"), option("manual", "Solo con uv python install"), option("never", "Nunca")]),
                choice("UV_LINK_MODE", "Cómo pone los paquetes en cada entorno", "Enlazar ahorra disco; copia si la caché está en otra unidad.", "hardlink", vec![option("hardlink", "Enlazar"), option("copy", "Copiar"), option("clone", "Clonar")]),
                toggle("UV_COMPILE_BYTECODE", "Compilar al instalar", "Instala más despacio y arranca más rápido.", "false"),
                number("UV_CONCURRENT_DOWNLOADS", "Descargas de uv a la vez", "Bájalo si tu red va justa.", "50", (1, 200)),
                number("UV_HTTP_TIMEOUT", "Tiempo máximo de cada petición", "En segundos.", "30", (5, 600)),
                toggle("UV_SYSTEM_CERTS", "Usar los certificados del sistema", "Para redes de empresa con su propio certificado.", "false"),
                toggle("UV_NO_PROGRESS", "Sin barras de progreso", "Útil para guardar la salida en un archivo.", "false"),
            ],
        ),
        section(
            "cargo",
            "Rust (Cargo)",
            "Variables de usuario de Windows",
            Some("Vale en las pestañas nuevas."),
            vec![
                number("CARGO_BUILD_JOBS", "Compilaciones a la vez", "De fábrica, tantas como procesadores. Menos deja el equipo más suelto.", "", (1, 256)),
                toggle("CARGO_BUILD_INCREMENTAL", "Compilación incremental", "Vuelve a compilar solo lo que cambia; ocupa más disco.", "true"),
                choice("RUST_BACKTRACE", "Rastro al fallar un programa", "Qué enseña un panic.", "0", vec![option("0", "Solo el mensaje"), option("1", "El rastro"), option("full", "El rastro completo")]),
                choice("CARGO_TERM_COLOR", "Colores de cargo", "En su salida.", "auto", vec![option("auto", "Automático"), option("always", "Siempre"), option("never", "Nunca")]),
                toggle("CARGO_TERM_VERBOSE", "Enseñar cada orden de rustc", "Como cargo build -v.", "false"),
                number("CARGO_NET_RETRY", "Reintentos de red", "Si una descarga falla.", "3", (0, 50)),
                toggle("CARGO_NET_GIT_FETCH_WITH_CLI", "Descargar con tu Git", "Para repositorios privados que ya funcionan con git.", "false"),
                toggle("CARGO_NET_OFFLINE", "Trabajar sin red", "Usa solo lo que ya está descargado.", "false"),
                toggle("CARGO_HTTP_MULTIPLEXING", "Descargas por HTTP/2", "Apágalo si un proxy las corta.", "true"),
                choice("CARGO_CACHE_AUTO_CLEAN_FREQUENCY", "Limpiar la caché", "Cada cuánto borra lo descargado que ya no usas.", "1 day", vec![option("1 day", "Cada día"), option("1 week", "Cada semana"), option("never", "Nunca")]),
            ],
        ),
        section(
            "go",
            "Go",
            "Variables de usuario de Windows",
            Some("Vale en las pestañas nuevas."),
            vec![
                choice("GOTOOLCHAIN", "Otras versiones de Go", "Si un proyecto pide una más nueva.", "auto", vec![option("auto", "Descargarla"), option("local", "Usar siempre la instalada")]),
                text("GOPROXY", "De dónde descarga los módulos", "Uno o varios, separados por comas; «direct» va al repositorio.", "https://proxy.golang.org,direct"),
                text("GOFLAGS", "Opciones de siempre", "Las que añade a cada orden (por ejemplo «-mod=mod»).", ""),
                toggle("CGO_ENABLED", "Usar código en C", "Apagado, los programas no dependen de bibliotecas en C ni piden compilador.", "true"),
            ],
        ),
        section(
            "dotnet",
            ".NET",
            "Variables de usuario de Windows",
            Some("Vale en las pestañas nuevas."),
            vec![
                toggle("DOTNET_CLI_TELEMETRY_OPTOUT", "Sin telemetría", "dotnet no envía datos de uso a Microsoft.", "false"),
                toggle("DOTNET_NOLOGO", "Sin mensaje de bienvenida", "El que sale la primera vez que se usa cada versión.", "false"),
                choice("DOTNET_CLI_UI_LANGUAGE", "Idioma de dotnet", "El de sus mensajes. De fábrica, el de Windows.", "", vec![option("es", "Español"), option("en", "Inglés"), option("fr", "Francés"), option("de", "Alemán"), option("it", "Italiano"), option("pt-BR", "Portugués"), option("pl", "Polaco"), option("ru", "Ruso"), option("ja", "Japonés"), option("ko", "Coreano"), option("zh-Hans", "Chino")]),
                choice("DOTNET_ROLL_FORWARD", "Si falta la versión que pide un programa", "Hasta dónde puede subir para arrancarlo.", "", vec![option("Minor", "Otra de la misma versión principal"), option("Major", "La siguiente versión principal"), option("LatestMajor", "La más nueva instalada"), option("Disable", "Ninguna otra")]),
                toggle("DOTNET_CLI_WORKLOAD_UPDATE_NOTIFY_DISABLE", "No avisar de cargas de trabajo nuevas", "Quita el aviso de actualizaciones de los workloads.", "false"),
                choice("DOTNET_NEW_PREFERRED_LANG", "Lenguaje de los proyectos nuevos", "El que usa dotnet new.", "C#", vec![option("C#", "C#"), option("F#", "F#"), option("VB", "VB")]),
            ],
        ),
        section(
            "gradle",
            "Gradle",
            "~\\.gradle\\gradle.properties",
            Some("Vale para todos tus proyectos; lo que diga cada proyecto manda."),
            vec![
                choice("org.gradle.jvmargs", "Memoria de Gradle", "La máxima para compilar. De fábrica, 512 MB.", "", vec![option("-Xmx1g", "1 GB"), option("-Xmx2g", "2 GB"), option("-Xmx4g", "4 GB"), option("-Xmx8g", "8 GB")]),
                toggle("org.gradle.parallel", "Compilar módulos a la vez", "En proyectos con varios módulos.", "false"),
                toggle("org.gradle.caching", "Reutilizar resultados", "Guarda lo compilado y no lo repite.", "false"),
                toggle("org.gradle.configuration-cache", "Recordar la configuración", "Arranca antes; algunos complementos antiguos no lo admiten.", "false"),
                toggle("org.gradle.daemon", "Dejar Gradle en marcha", "Las siguientes compilaciones empiezan antes, a cambio de memoria.", "true"),
                number("org.gradle.workers.max", "Trabajos a la vez", "De fábrica, tantos como procesadores.", "", (1, 256)),
                choice("org.gradle.console", "Aspecto de la salida", "Con barra de progreso o texto seguido.", "auto", vec![option("auto", "Automático"), option("rich", "Con progreso"), option("plain", "Texto seguido"), option("verbose", "Cada tarea en su línea")]),
                choice("org.gradle.warning.mode", "Avisos de Gradle", "Los de funciones que se van a quitar.", "summary", vec![option("summary", "Un resumen"), option("all", "Todos"), option("none", "Ninguno")]),
                toggle("org.gradle.java.installations.auto-download", "Descargar el JDK que falte", "Si un proyecto pide otra versión de Java.", "true"),
            ],
        ),
        section(
            "aws",
            "AWS CLI",
            "~\\.aws\\config ([default])",
            None,
            vec![
                text("region", "Región", "Donde trabaja si no dices otra (por ejemplo eu-west-1).", ""),
                choice("output", "Formato de salida", "Cómo enseña los resultados.", "json", vec![option("json", "JSON"), option("yaml", "YAML"), option("table", "Tabla"), option("text", "Texto")]),
                choice("cli_auto_prompt", "Ayuda para completar órdenes", "Pregunta los parámetros que faltan, con sus opciones.", "off", vec![option("off", "No"), option("on-partial", "Si la orden está incompleta"), option("on", "Siempre")]),
                choice("cli_timestamp_format", "Fechas", "Tal como llegan o en formato ISO.", "iso8601", vec![option("iso8601", "ISO 8601"), option("wire", "Tal como llegan")]),
                choice("retry_mode", "Cómo reintenta", "Si AWS no contesta o pide ir más despacio.", "standard", vec![option("standard", "Lo normal"), option("adaptive", "Adaptándose al servicio"), option("legacy", "Como la versión 1")]),
                number("max_attempts", "Intentos", "Cuántas veces prueba cada petición.", "3", (1, 20)),
            ],
        ),
        section(
            "az",
            "Azure CLI",
            "Variables de usuario de Windows",
            Some("Vale en las pestañas nuevas."),
            vec![
                choice("AZURE_CORE_OUTPUT", "Formato de salida", "Cómo enseña los resultados.", "json", vec![option("json", "JSON"), option("jsonc", "JSON en color"), option("table", "Tabla"), option("tsv", "Texto con tabuladores"), option("yaml", "YAML")]),
                toggle("AZURE_CORE_COLLECT_TELEMETRY", "Telemetría de Azure CLI", "Los datos de uso que envía a Microsoft.", "true"),
                toggle("AZURE_CORE_ONLY_SHOW_ERRORS", "Enseñar solo los errores", "Sin avisos.", "false"),
                toggle("AZURE_CORE_NO_COLOR", "Sin colores", "Toda la salida en el color del texto.", "false"),
            ],
        ),
        section(
            "ollama",
            "Ollama",
            "Variables de usuario de Windows",
            Some("Vale al reiniciar Ollama."),
            vec![
                choice("OLLAMA_CONTEXT_LENGTH", "Contexto", "Cuánto texto recuerda cada conversación. Más contexto ocupa más memoria.", "", vec![option("4096", "4.096 tokens"), option("8192", "8.192 tokens"), option("16384", "16.384 tokens"), option("32768", "32.768 tokens"), option("65536", "65.536 tokens"), option("131072", "131.072 tokens")]),
                choice("OLLAMA_KEEP_ALIVE", "Dejar el modelo cargado", "Tras la última pregunta. Contesta antes, a cambio de memoria.", "5m", vec![option("0", "Descargarlo al momento"), option("5m", "5 minutos"), option("30m", "30 minutos"), option("1h", "1 hora"), option("-1", "Siempre")]),
                number("OLLAMA_MAX_LOADED_MODELS", "Modelos cargados a la vez", "Por tarjeta gráfica.", "", (1, 32)),
                number("OLLAMA_NUM_PARALLEL", "Preguntas a la vez", "A un mismo modelo.", "", (1, 64)),
                toggle("OLLAMA_FLASH_ATTENTION", "Atención rápida", "Gasta menos memoria con contextos largos.", "false"),
                choice("OLLAMA_KV_CACHE_TYPE", "Precisión de la memoria del contexto", "Con menos precisión cabe más contexto (necesita la atención rápida).", "f16", vec![option("f16", "Completa"), option("q8_0", "La mitad"), option("q4_0", "Un cuarto")]),
                toggle("OLLAMA_NO_CLOUD", "Sin funciones en la nube", "Solo modelos en tu equipo.", "false"),
            ],
        ),
        section(
            "gemini",
            "Gemini CLI",
            "~\\.gemini\\settings.json",
            Some("Lo usan su pestaña y el chat lateral. Lo de fuera de estos ajustes no se toca."),
            vec![
                choice("general.defaultApprovalMode", "Modo de permisos", "Qué puede hacer sin preguntar.", "default", vec![option("default", "Preguntar"), option("auto_edit", "Aceptar ediciones"), option("plan", "Solo planear")]),
                text("model.name", "Modelo", "El modelo con el que arranca (vacío = el suyo de fábrica).", ""),
                toggle("general.vimMode", "Teclas de Vim", "Al escribir los mensajes.", "false"),
                toggle("general.enableAutoUpdate", "Actualizarse solo", "WTerminal lo apaga en sus pestañas para que no abra otra consola.", "true"),
                toggle("ui.hideTips", "Sin consejos al arrancar", "Oculta los de la pantalla inicial.", "false"),
                toggle("ui.hideBanner", "Sin el logotipo", "Arranca directamente en la conversación.", "false"),
                toggle("ui.showLineNumbers", "Números de línea en el código", "En los bloques que enseña.", "true"),
                toggle("privacy.usageStatisticsEnabled", "Enviar estadísticas de uso", "A Google.", "true"),
            ],
        ),
        section(
            "deno",
            "Deno",
            "Variables de usuario de Windows",
            Some("Vale en las pestañas nuevas."),
            vec![
                toggle("DENO_NO_UPDATE_CHECK", "No avisar de versiones nuevas de Deno", "Quita el aviso al arrancar.", "false"),
                toggle("DENO_NO_PROMPT", "No preguntar por los permisos", "Lo que no se haya permitido con --allow se rechaza sin preguntar.", "false"),
                number("DENO_JOBS", "Pruebas a la vez", "Las de deno test --parallel.", "", (1, 256)),
            ],
        ),
        section(
            "bat",
            "bat",
            "Variables de usuario de Windows",
            Some("Vale en las pestañas nuevas."),
            vec![
                choice("BAT_THEME", "Colores del código", "El tema con el que pinta los archivos.", "", vec![option("ansi", "Los de tu terminal"), option("Catppuccin Mocha", "Catppuccin Mocha"), option("Dracula", "Dracula"), option("GitHub", "GitHub"), option("Monokai Extended", "Monokai Extended"), option("Nord", "Nord"), option("OneHalfDark", "OneHalfDark"), option("OneHalfLight", "OneHalfLight"), option("Solarized (dark)", "Solarized (dark)"), option("Solarized (light)", "Solarized (light)"), option("gruvbox-dark", "gruvbox-dark"), option("gruvbox-light", "gruvbox-light"), option("zenburn", "zenburn")]),
                choice("BAT_STYLE", "Qué enseña junto al código", "Números, cambios de Git, el nombre del archivo…", "", vec![option("full", "Todo"), option("numbers,changes,header", "Nombre, números y cambios"), option("numbers", "Solo los números"), option("plain", "Solo el código")]),
                choice("BAT_PAGING", "Paginar", "Si un archivo no cabe en la pantalla.", "auto", vec![option("auto", "Si no cabe"), option("never", "Nunca"), option("always", "Siempre")]),
                number("BAT_TABS", "Ancho del tabulador", "En espacios (0: tal cual).", "", (0, 16)),
            ],
        ),
        section(
            "eza",
            "eza",
            "Variables de usuario de Windows",
            Some("Vale en las pestañas nuevas."),
            vec![
                toggle("EZA_ICONS_AUTO", "Iconos", "Uno por tipo de archivo (WTerminal incluye los símbolos).", "false"),
                choice("TIME_STYLE", "Fechas de eza", "En la vista detallada.", "", vec![option("long-iso", "2026-12-27 19:05"), option("iso", "12-27 19:05"), option("relative", "Relativas")]),
                number("EZA_GRID_ROWS", "Filas mínimas para usar columnas", "En eza --long --grid.", "", (1, 1000)),
            ],
        ),
        section(
            "fzf",
            "fzf",
            "Variables de usuario de Windows",
            Some("Vale en las pestañas nuevas."),
            vec![
                choice("FZF_DEFAULT_OPTS", "Aspecto", "Dónde y cómo se abre la búsqueda.", "", vec![option("--height=40% --layout=reverse", "Debajo del prompt"), option("--height=40% --layout=reverse --border", "Debajo del prompt, con marco"), option("--layout=reverse --border", "Pantalla completa, con marco")]),
                choice("FZF_DEFAULT_COMMAND", "Qué archivos busca", "Si no le llega una lista. Necesita el programa que se nombra.", "", vec![option("fd --type f --hidden --exclude .git", "Los de fd: sin lo que ignora Git"), option("rg --files --hidden --glob !.git", "Los de ripgrep: sin lo que ignora Git")]),
            ],
        ),
        section(
            "zoxide",
            "zoxide",
            "Variables de usuario de Windows",
            Some("Vale en las pestañas nuevas."),
            vec![
                toggle("_ZO_ECHO", "Decir a qué carpeta salta", "Antes de entrar en ella.", "false"),
                number("_ZO_MAXAGE", "Cuántas carpetas recuerda", "Al pasarse, olvida las menos usadas.", "10000", (100, 1000000)),
            ],
        ),
    ]
}
