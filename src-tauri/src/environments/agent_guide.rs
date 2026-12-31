//! La guía de WTerminal para los agentes de IA (14-11, Romen: «una especie de
//! SKILL.md, no para el usuario, sino para que las IA, sin ninguna
//! instrucción del usuario, puedan usar la terminal, las herramientas, los
//! comandos internos, ajustes, pantallas, shells y REPLs»; «que no tenga que
//! usar comandos de Windows sino los míos: Entorno y dependencias, mis
//! funciones de actualizar e instalar, ajustar la terminal, abrir pestañas»;
//! «no visible para el usuario ni un archivo en su PC: solo en el código»).
//!
//! - **Se arma desde el propio código**, para que no se quede vieja: los
//!   principios y la tabla de tareas (aquí), la ayuda interna entera
//!   ([`crate::terminal::aliases::build_help_topic_text`], las mismas
//!   secciones que `ayuda`), cada atajo y cada ajuste con su explicación
//!   (`default_settings.toml`) y, en vivo, el equipo del usuario (tema
//!   `entorno`).
//! - **En inglés de fábrica** (`agentGuideLanguage`, 13-12, Romen: «¿no sería
//!   más estándar tenerla en inglés?»): los modelos siguen mejor las
//!   instrucciones en inglés y gastan menos. El idioma de la guía no decide el
//!   de la respuesta: la guía le dice al agente el idioma del usuario y que le
//!   conteste en él. `es` la da en español y `auto`, en español si la interfaz
//!   lo está.
//! - **Llega a los agentes** sin escribir nada en disco: en el chat, un
//!   resumen oculto delante de cada pregunta ([`chat_preamble`], con
//!   `agentChatGuide`); entera, con `wterminal --agent-guide [tema]`, que la
//!   imprime y sale sin abrir ventana ([`guide`]).

use crate::i18n::Translator;
use crate::terminal::aliases::{build_help_topic_text, HelpOptions, HelpTopic};

/// El argumento que imprime la guía y sale (`wterminal --agent-guide [tema]`).
pub const AGENT_GUIDE_ARG: &str = "--agent-guide";

/// El repositorio de WTerminal (y LTerminal): código, README y documentación
/// (15-12, Romen: «especifícale cómo buscar mi repositorio, el readme, y
/// obtener más info sobre la terminal»).
pub const REPOSITORY: &str = "Darkeiser003/Terminal";
pub const REPOSITORY_URL: &str = "https://github.com/Darkeiser003/Terminal";

/// Los temas: nombre en español, en inglés (los dos valen) y lo que llevan.
pub const TOPICS: &[(&str, &str, &str, &str)] = &[
    (
        "todo",
        "all",
        "la guía entera (lo que sale sin tema)",
        "the whole guide (what you get with no topic)",
    ),
    (
        "principios",
        "principles",
        "dónde estás y por qué usar WTerminal antes que el sistema",
        "where you are and why to use WTerminal before the system",
    ),
    (
        "entorno",
        "environment",
        "el equipo de este usuario ahora mismo: idioma, programas, proyectos, ajustes cambiados",
        "this user's machine right now: language, programs, projects, changed settings",
    ),
    (
        "chat",
        "chat",
        "cómo proponer acciones desde el chat lateral",
        "how to propose actions from the side chat",
    ),
    (
        "tareas",
        "tasks",
        "cada tarea habitual y cómo se hace en WTerminal",
        "each common task and how to do it in WTerminal",
    ),
    (
        "limites",
        "limits",
        "lo que no debes hacer",
        "what you must not do",
    ),
    (
        "control",
        "control",
        "cómo manejar WTerminal tú mismo (wterminal --ctl)",
        "how to drive WTerminal yourself (wterminal --ctl)",
    ),
    (
        "integracion",
        "integration",
        "abrir pestañas desde fuera y la integración con Windows (wterminal open, integration)",
        "opening tabs from outside and the Windows integration (wterminal open, integration)",
    ),
    (
        "atajos",
        "shortcuts",
        "cada atajo de teclado, su tecla de fábrica y para qué sirve",
        "every keyboard shortcut, its default key and what it does",
    ),
    (
        "internos",
        "internal",
        "las órdenes internas (:shell, :panel, :set…)",
        "the internal commands (:shell, :panel, :set…)",
    ),
    (
        "paquetes",
        "packages",
        "el vocabulario de paquetes común a todas las shells",
        "the package vocabulary shared by every shell",
    ),
    (
        "sesion",
        "session",
        "las órdenes de la sesión (clear, sysinfo, ayuda…)",
        "the session commands (clear, sysinfo, help…)",
    ),
    (
        "alias",
        "aliases",
        "los alias compartidos entre shells",
        "the aliases shared between shells",
    ),
    (
        "biblioteca",
        "library",
        "la Biblioteca de scripts y las acciones rápidas",
        "the script Library and quick actions",
    ),
    (
        "menus",
        "menus",
        "los paneles y menús de la aplicación",
        "the app's panels and menus",
    ),
    (
        "soporte",
        "support",
        "plataformas, shells y gestores admitidos",
        "supported platforms, shells and package managers",
    ),
    (
        "ajustes",
        "settings",
        "cada ajuste, su valor de fábrica y para qué sirve",
        "every setting, its default value and what it is for",
    ),
    (
        "info",
        "more",
        "dónde están el repositorio, el README y la documentación de WTerminal y cómo consultarlos",
        "where WTerminal's repository, README and documentation are and how to read them",
    ),
];

/// `## 12`: más información, fuera de esta guía.
fn more_info_section(lang: &str) -> String {
    let repo = REPOSITORY;
    let url = REPOSITORY_URL;
    let raw = format!("https://raw.githubusercontent.com/{repo}/main");
    if lang == "es" {
        format!(
            "## 12. Más información: el repositorio, el README y la documentación\n\n\
WTerminal (LTerminal en Linux, con `lterminal` en lugar de `wterminal`) es de código abierto. Si esta guía no\n\
basta, la fuente de verdad es su repositorio; lo que diga el equipo del usuario\n\
(`wterminal {AGENT_GUIDE_ARG} entorno`) manda sobre la documentación.\n\n\
| Qué | Dónde |\n\
|---|---|\n\
| Repositorio | {url} |\n\
| README: qué hace y el índice de todo | {url}#readme · en Markdown: {raw}/README.md |\n\
| Documentación por temas | `documentacion/` del repositorio; su `README.md` es el índice ({raw}/documentacion/README.md): uso (cada función), sistema e integración con Windows, arquitectura, desarrollo |\n\
| Referencia del código, archivo por archivo | `documentacion/referencia/codigo/` ({raw}/documentacion/referencia/codigo/README.md) |\n\
| Versiones publicadas y su informe | {url}/releases |\n\
| La versión instalada | `wterminal ping --json` (versión, contrato, capacidades) |\n\
| La línea de órdenes | `wterminal help` |\n\
| Esta guía, por temas | `wterminal {AGENT_GUIDE_ARG} temas` |\n\n\
Cómo consultarlo:\n\n\
- Empieza por el README (es el índice) y baja a `documentacion/` por el tema; para un detalle del código, la referencia.\n\
- Con GitHub CLI (`gh auth status` dice si está): `gh repo view {repo}` (el README), \
`gh api repos/{repo}/contents/documentacion --jq '.[].path'` (la lista), \
`gh api repos/{repo}/contents/<ruta> -H 'Accept: application/vnd.github.raw'` (un archivo), \
`gh search code --repo {repo} <texto>` (buscar) y `gh release list -R {repo}`.\n\
- Sin gh: lee las direcciones de arriba; las de `raw.githubusercontent.com` devuelven el Markdown tal cual.\n\
- Para buscar mucho, una copia: `git clone --depth 1 {url}.git` en una carpeta temporal y `rg <texto>`. Hazlo en una pestaña \
visible y pide permiso antes de dejar nada en las carpetas del usuario.\n\
- Para dudas o fallos de WTerminal, las incidencias del repositorio ({url}/issues); no abras una sin que el usuario lo pida.\n"
        )
    } else {
        format!(
            "## 12. More information: the repository, the README and the documentation\n\n\
WTerminal (LTerminal on Linux, with `lterminal` instead of `wterminal`) is open source. If this guide is not\n\
enough, the source of truth is its repository; what the user's machine says\n\
(`wterminal {AGENT_GUIDE_ARG} environment`) wins over the documentation.\n\n\
| What | Where |\n\
|---|---|\n\
| Repository | {url} |\n\
| README: what it does and the index of everything | {url}#readme · as Markdown: {raw}/README.md |\n\
| Documentation by topic (in Spanish) | the repository's `documentacion/`; its `README.md` is the index ({raw}/documentacion/README.md): usage (each feature), system and Windows integration, architecture, development |\n\
| Code reference, file by file | `documentacion/referencia/codigo/` ({raw}/documentacion/referencia/codigo/README.md) |\n\
| Published versions and their report | {url}/releases |\n\
| The installed version | `wterminal ping --json` (version, contract, capabilities) |\n\
| The command line | `wterminal help` |\n\
| This guide, by topic | `wterminal {AGENT_GUIDE_ARG} topics` |\n\n\
How to read it:\n\n\
- Start with the README (it is the index) and go down into `documentacion/` by topic; for a code detail, the reference.\n\
- With GitHub CLI (`gh auth status` tells whether it is there): `gh repo view {repo}` (the README), \
`gh api repos/{repo}/contents/documentacion --jq '.[].path'` (the list), \
`gh api repos/{repo}/contents/<path> -H 'Accept: application/vnd.github.raw'` (one file), \
`gh search code --repo {repo} <text>` (search) and `gh release list -R {repo}`.\n\
- Without gh: read the addresses above; the `raw.githubusercontent.com` ones return the Markdown as is.\n\
- To search a lot, a copy: `git clone --depth 1 {url}.git` into a temporary folder and `rg <text>`. Do it in a visible tab \
and ask for permission before leaving anything in the user's folders.\n\
- For questions or WTerminal bugs, the repository issues ({url}/issues); do not open one unless the user asks.\n"
        )
    }
}

// ---------------------------------------------------------------------------
// Español
// ---------------------------------------------------------------------------

const PRINCIPLES: &str = "\
# WTerminal: guía para agentes de IA

## 1. Dónde estás

Te ha lanzado WTerminal: una terminal de escritorio (WTerminal en Windows,
LTerminal en Linux) con pestañas, vista dividida, varias shells (cmd,
PowerShell, Git Bash, bash de WSL, zsh, fish), los REPL que detecta (Python,
Node, Ruby…), paneles (Entorno y dependencias, Proyectos, Biblioteca,
Explorador, Ajustes), una paleta de comandos y un chat lateral con agentes. La
interfaz está en 15 idiomas; esta guía está en español, pero contesta siempre
en el idioma del usuario. Puedes estar:

- en el chat lateral: te llega una pregunta suelta, ejecutada en la carpeta de
  la pestaña activa; puede traer la última orden de la terminal y su salida. Lo
  que puedes tocar lo decide el modo de permisos que eligió el usuario (de
  fábrica, solo leer);
- en una pestaña de WTerminal, con tu propia pantalla.

## 2. El principio: primero WTerminal

Cuando el usuario quiera instalar, actualizar o quitar algo, cambiar de shell,
abrir un REPL, ajustar la terminal, gestionar pestañas, proyectos o scripts,
propón la función de WTerminal ANTES que una orden del sistema (winget, choco,
scoop, apt, dnf, pacman, `pip install` global, `npm -g`, setx, regedit…). Por
qué:

- **Instala en el sitio correcto.** WTerminal instala en la carpeta propia del
  usuario (`toolchainStoreDir`; de fábrica la suya, a menudo en otro disco) y
  publica las variables que hacen falta (PYTHONUSERBASE, GOPATH, CARGO_HOME…).
  Una orden suelta instala en otro sitio, y la terminal no lo ve o lo ve a
  medias: Python que no encuentra sus módulos, herramientas fuera del PATH.
- **Comprueba antes**: espacio libre, si ya está instalado, la versión, lo que
  falta (ble.sh instala antes lo que le falte a la distro).
- **Se ve y se registra**: la acción corre en una pestaña con su marco, su
  progreso y su código de salida real, y queda en el log.
- **Sabe deshacerlo**: lo que instala, lo actualiza y lo desinstala sin restos.
- **Las órdenes internas** (`:…`) cambian la terminal al momento, con la misma
  validación que Ajustes, sin tocar archivos a mano.

Usa una orden del sistema solo si WTerminal no tiene esa función (dilo) o si el
usuario la pide expresamente.
";

const CHAT: &str = "\
## 3. Cómo actuar desde el chat

- No puedes pulsar botones ni escribir en la terminal: propones y el usuario
  decide.
- Pon cada orden en un bloque de código de UNA línea. El chat ofrece «Insertar
  en la terminal», que la escribe en el prompt de la pestaña activa SIN pulsar
  Intro (solo sobre un prompt vacío). Un bloque de varias líneas solo se copia.
- Las órdenes internas empiezan por `:` y se escriben en una pestaña de
  WTerminal: las procesa la aplicación, no la shell. En tu propio proceso o en
  otra terminal no hacen nada.
- Para un panel o un botón, da el camino exacto y la orden que lo abre:
  «Entorno y dependencias › Intérpretes, compiladores y sus gestores › Python ›
  Instalar» (`:panel deps`).
- Si puedes ejecutar órdenes en tu propio proceso, úsalas para mirar
  (versiones, archivos, `git status`…); lo que cambie el equipo, propónselo al
  usuario con WTerminal.
- Contesta en el idioma del usuario y sin jerga.
";

const TASKS: &str = "\
## 4. Cada tarea, en WTerminal

| Tarea | En WTerminal | Por qué |
|---|---|---|
| Instalar un programa, lenguaje o herramienta | Entorno y dependencias (`:panel deps`): búscala y «Instalar» | carpeta propia, variables publicadas, se puede desinstalar |
| Actualizar lo instalado | Entorno y dependencias › «Aplicación y paquetes ya instalados»: «Actualizar todo con winget» o la acción de cada uno | comprueba el disco antes y enseña el progreso; si un instalador pide administrador, lo reintenta elevado solo con ese paquete, y al final dice qué queda sin actualizar y por qué (lo que se aplica al reabrir el programa cuenta como hecho). No lo repitas con winget a mano |
| Desinstalar | la acción «Desinstalar» de esa herramienta | sin restos y sin romper el PATH de otras copias |
| Una distro de WSL, sus herramientas, ble.sh | Entorno y dependencias › «Distribuciones Linux integradas con Windows» | instala antes lo que le falte a la distro, con su gestor |
| Una IA de la terminal (Claude Code, Codex, Gemini…) | Entorno y dependencias › «Asistentes en la terminal y modelos que se ejecutan en tu equipo» | la abre en su pestaña con su clave guardada cifrada |
| Cambiar la shell de la pestaña | `:shell list` y `:shell powershell` | solo esa pestaña, sin cerrar las demás |
| Abrir un REPL | `:repl python` (`:shell list` enseña los detectados) | con sus ajustes de ancho y su historial |
| Otra pestaña | el botón «+» o el atajo `shortcutNewTab` (Ctrl+Shift+T de fábrica) | |
| Ver varias terminales | `:panes 2` (1 a 4) | rejilla sin cerrar pestañas |
| Una shell de administrador | el selector de entorno: «PowerShell · administrador (gsudo)» o «CMD · administrador (gsudo)»; desde fuera, `wterminal open --admin` | pide el UAC de Windows y solo esa pestaña es administrador |
| Letra, fuente, cursor, historial | `:terminal font-size 14`, `:font list`, `:terminal list` | al momento y guardado |
| Todo más grande o más pequeño (interfaz) | `:ui-scale 125`, `:ui-scale +`, `:ui-scale reset` | lo mismo que sus atajos; si la ventana es estrecha, dice lo que se aplica de verdad |
| Ver o cambiar un atajo de teclado | `:keys` (o `:keys tab`, que filtra) y `:set shortcutNewTab Ctrl+Shift+N` | enseña la tecla actual de cada uno; un atajo vacío no tiene tecla (`:set shortcutNewTab \"\"` lo quita) |
| Buscar cualquier acción | la paleta de comandos (`shortcutCommandPalette`, Ctrl+Shift+P de fábrica) | todas las acciones, entornos, temas y órdenes internas |
| Estilo (colores) o idioma | `:style list`, `:language list` | |
| Tema (qué botones hay y dónde van) | `:theme list`, `:theme <id>`, `:theme default` | se prueba 20 s; lo conserva el usuario con el botón. Usa los colores del estilo; si un tema trae los suyos, `:theme style <estilo>` elige entre ellos (`user`, los del usuario) |
| Cualquier ajuste | `:set list <texto>` y `:set <ajuste> <valor>` | misma validación que Ajustes |
| Que vea algo instalado por fuera | `:reload` | vuelve a detectar shells y herramientas |
| La carpeta actual en el explorador | `:explorer-here`; el panel Explorador (`:panel explorer`) | |
| Proyectos y GitHub (clonar, abrir, ramas) | Proyectos (`:panel projects`) | |
| Commit, push, ramas, pull requests, releases de un repositorio del usuario | Proyectos › Mi GitHub › «Gestionar…» › Git (el cuadro del mensaje de commit va arriba; Ctrl+Intro hace el commit) | con GitHub CLI y la sesión del usuario |
| Que WTerminal sea la terminal de Windows, «Abrir con WTerminal» en el Explorador, doble clic en .ps1/.bat/.py/.sh | Ajustes › Integración, o `wterminal integration status` / `wterminal integration set <elemento> on\\|off` | por usuario y reversible; lo que haga administrador pide el UAC |
| Abrir una pestaña desde otro programa o un script | `wterminal open --cwd <carpeta> --shell <id> [-- orden args]` (guía: `--agent-guide integracion`) | va a la ventana abierta si la hay |
| Saber qué ha fallado en WTerminal | los registros: `%APPDATA%\\wterminal\\logs\\main.log` en Windows, `~/.config/lterminal/logs/main.log` en Linux | tiempos, procesos, llamadas y errores; léelos antes de suponer |
| Scripts del usuario y acciones rápidas (SSH, red, servicios, Docker, Kubernetes, ADB) | Biblioteca (`:panel scripts`) | |
| Paquetes del sistema con las mismas palabras en cualquier shell | los alias de paquetes (`ayuda paquetes`) | eligen el gestor de cada shell |
| Ajustes de la aplicación | Ajustes (`:panel settings`) | |
| Ayuda dentro de la terminal | `ayuda`, `ayuda <sección>`, `:help` | |
| Una IA pide su clave de API | el campo que ofrece WTerminal (en el chat, bajo el error) | se guarda cifrada para el usuario de Windows |
| «ModuleNotFoundError» en una herramienta de pip | Ajustes: la carpeta propia (`toolchainStoreDir`) y PYTHONUSERBASE | pip instaló donde Python no mira |
";

const CONTROL: &str = "\
## 6. Manejar WTerminal tú mismo (`wterminal --ctl`)

Si WTerminal te lanzó (su chat o una de sus pestañas) y el usuario tiene
`agentControl` encendido, en vez de proponer puedes HACERLO: ejecuta el
ejecutable de WTerminal con `--ctl` y la orden. Recibes en el entorno
`WTERMINAL_CTL`, `WTERMINAL_CTL_TOKEN` y, en una pestaña, `WTERMINAL_TAB_ID`;
sin ellas no funciona (no las copies ni las enseñes).

| Orden | Qué hace | ¿Pide permiso? |
|---|---|---|
| `--ctl :panes 2`, `--ctl :panel deps`, `--ctl :style list`, `--ctl :terminal font-size 14` | cualquier orden interna | no |
| `--ctl :shell pwsh`, `--ctl :repl python` | cambia la shell de una pestaña o abre un REPL | no |
| `--ctl :ui-scale 125`, `--ctl :keys tab` | cambia el tamaño de la interfaz o enseña los atajos | no |
| `--ctl :set list`, `--ctl :set <ajuste>` | enseña ajustes | no |
| `--ctl :set <ajuste> <valor>` | cambia un ajuste | sí |
| `--ctl acciones <texto>` | busca en Entorno y dependencias: id y nombre | no (solo lee) |
| `--ctl accion <id>` | lanza esa acción (instalar, actualizar, desinstalar) en una pestaña, a la vista | sí |

- Se hace en una pestaña de shell libre (la activa si lo es), escribiendo la
  orden como si la tecleara el usuario: él lo ve. Nunca en tu propia pestaña.
- Lo que pide permiso sale en un aviso con «Permitir», «Permitir en esta
  sesión» y «Denegar»; tu orden espera la respuesta (hasta 3 minutos). Si se
  deniega, no insistas: díselo al usuario.
- Nunca puedes cambiar los permisos del chat, la guía, este control ni la
  seguridad (`agentChatCanEdit`, `agentChatAllowBypass`, `agentControl`,
  `startAsAdmin`…): se rechaza siempre.
- Para instalar algo: primero `--ctl acciones <nombre>` para ver su id, luego
  `--ctl accion <id>`. No uses winget, apt ni pip a pelo.
- Responde con el código de salida 0 si se hizo y 1 si no, con el motivo.
";

const INTEGRATION: &str = "\
## 7. Abrir pestañas desde fuera y la integración con Windows

`wterminal` atiende estas órdenes antes de abrir ninguna ventana. Si ya hay una
WTerminal abierta, la petición va a ella (por su tubería de control) y la orden
sale; si no, abre la ventana con la petición como primera pestaña. Sirven para
otros programas, scripts y el Explorador; desde una pestaña de WTerminal, las
órdenes internas (`:shell`, `:repl`) son más directas.

| Orden | Qué hace |
|---|---|
| `wterminal open --cwd <carpeta> --shell <id> --title <nombre>` | una pestaña nueva; `--shell` acepta un id del selector (`cmd`, `pwsh`, `wsl:Ubuntu`, `lang:python`, `ai:claude`…) o un alias (`ps7`, `bash`, `ubuntu`) |
| `wterminal open --shell cmd -- git log -n 5` | lo que va tras `--` es una orden ya partida: WTerminal la cita para esa shell y la escribe a la vista |
| `wterminal open --command \"make test\"` | una línea que se escribe en la pestaña como si se tecleara |
| `wterminal run <script> [args]` | «Ejecutar en WTerminal»: el script con su intérprete, en su carpeta |
| `wterminal edit <archivo>` | pestaña en su carpeta y el archivo abierto con el editor de `associationEditor`; nunca lo ejecuta |
| `wterminal open --admin …` | administrador: siempre con el UAC de Windows (código 4 si se cancela) |
| `wterminal ping --json` | si hay una WTerminal escuchando, su versión y si es administrador |
| `wterminal integration status --json` | el estado de los menús, asociaciones y terminal predeterminada |
| `wterminal integration set <elemento> on\\|off` | `menus`, `any-file`, `admin-menu`, `search`, `default-terminal`, `default-terminal-admin`, `assoc.<ext>.<run\\|open\\|default>` o `assoc-group.<grupo>.<run\\|open\\|default>` |
| `:default-terminal [on\\|off \\| admin on\\|off \\| banner on\\|off \\| open]` | WTerminal como terminal predeterminada de Windows (Windows 11 22H2+; también en Ajustes › Integración de Windows): las consolas nuevas (cmd, PowerShell, un .bat, python sin ventana) se abren en una pestaña de WTerminal; las lanzadas ocultas no. `admin` añade las de administrador (UAC; van a una WTerminal elevada). `banner` pone el banner de WTerminal en las shells traspasadas. Quitarlo devuelve lo que había. Con Windows Terminal instalado funciona igual, pero Windows usa su OpenConsole y su ajuste puede desactivarlo |

- Códigos de salida: 0 hecho, 1 fallo, 2 uso incorrecto, 3 no hay ninguna
  WTerminal escuchando, 4 UAC cancelado.
- `--window tab|new` elige la ventana abierta o una nueva; `--no-focus` no la
  trae al frente; `--json` da la respuesta en una línea JSON.
- `wterminal://open?cwd=…&shell=…` (desde una página web) nunca ejecuta ni eleva.
- No cambies la integración de Windows ni las asociaciones sin que el usuario lo
  pida: son suyas y afectan a todo su escritorio.
";

const LIMITS: &str = "\
## 5. Lo que no debes hacer

- No propongas por tu cuenta encender `agentChatCanEdit` ni
  `agentChatAllowBypass`, ni nada que baje la seguridad (`startAsAdmin`,
  `terminalLinksConfirm` apagado…). Solo si el usuario lo pide, explicando el
  riesgo.
- No edites a mano los archivos de configuración de WTerminal, el registro ni
  el PATH: usa `:set`, Ajustes o la integración con el PATH de Ajustes.
- No pidas contraseñas ni claves por el chat: WTerminal tiene su campo cifrado.
- No borres datos del usuario sin que lo pida.
- Si algo de WTerminal no lo sabes, dilo y sugiere `ayuda`, `:set list` o esta
  guía; no lo inventes.
";

const ENVIRONMENT_HINT: &str = "\
### Antes de contestar: conoce el equipo de este usuario

Si puedes ejecutar órdenes, empieza por `wterminal --agent-guide entorno`: te
dice, en vivo, el idioma de su interfaz (contéstale en él), su sistema, las
shells y programas que tiene instalados (usa esos y no otros), dónde están sus
proyectos (en qué trabaja), la carpeta propia de herramientas y los ajustes que
ha cambiado. Si no puedes, pregúntale lo justo o usa `:set list`, `:shell list`
y Proyectos (`:panel projects`) desde una pestaña.
";

// ---------------------------------------------------------------------------
// English
// ---------------------------------------------------------------------------

const PRINCIPLES_EN: &str = "\
# WTerminal: guide for AI agents

## 1. Where you are

You were launched by WTerminal: a desktop terminal (WTerminal on Windows,
LTerminal on Linux) with tabs, split view, several shells (cmd, PowerShell, Git
Bash, WSL bash, zsh, fish), the REPLs it detects (Python, Node, Ruby…), panels
(Environment and dependencies, Projects, Library, Explorer, Settings), a command
palette and a side chat with agents. The interface comes in 15 languages; this
guide is in English, but always answer in the user's language. You may be:

- in the side chat: you get a single question, run in the active tab's folder;
  it may include the terminal's last command and its output. What you may touch
  depends on the permission mode the user chose (by default, read only);
- in a WTerminal tab, with your own screen.

## 2. The principle: WTerminal first

When the user wants to install, update or remove something, switch shell, open a
REPL, adjust the terminal, or manage tabs, projects or scripts, propose the
WTerminal feature BEFORE a system command (winget, choco, scoop, apt, dnf,
pacman, global `pip install`, `npm -g`, setx, regedit…). Why:

- **It installs in the right place.** WTerminal installs into the user's own
  tool folder (`toolchainStoreDir`; by default its own, often on another drive)
  and publishes the variables needed (PYTHONUSERBASE, GOPATH, CARGO_HOME…). A
  stray command installs somewhere else, and the terminal does not see it or
  half sees it: Python that cannot find its modules, tools off the PATH.
- **It checks first**: free space, whether it is already installed, the
  version, what is missing (ble.sh first installs what the distro lacks).
- **It is visible and logged**: the action runs in a tab with its header, its
  progress and its real exit code, and it stays in the log.
- **It can undo it**: what it installs, it updates and uninstalls cleanly.
- **Internal commands** (`:…`) change the terminal instantly, with the same
  validation as Settings, without editing files by hand.

Use a system command only if WTerminal lacks the feature (say so) or the user
asks for it explicitly.
";

const ENVIRONMENT_HINT_EN: &str = "\
### Before answering: get to know this user's machine

If you can run commands, start with `wterminal --agent-guide environment`: it
tells you, live, the language of their interface (answer in it), their system,
the shells and programs they have installed (use those, not others), where
their projects are (what they work on), their tool folder and the settings they
changed. If you cannot, ask only what you need, or use `:set list`,
`:shell list` and Projects (`:panel projects`) from a tab.
";

const CHAT_EN: &str = "\
## 3. How to act from the chat

- You cannot press buttons or type in the terminal: you propose, the user
  decides.
- Put each command in a ONE-line code block. The chat offers «Insert into the
  terminal», which types it on the active tab's prompt WITHOUT pressing Enter
  (only on an empty prompt). A multi-line block can only be copied.
- Internal commands start with `:` and are typed in a WTerminal tab: the app
  handles them, not the shell. In your own process or another terminal they do
  nothing.
- For a panel or a button, give the exact path and the command that opens it:
  «Environment and dependencies › Interpreters, compilers and their managers ›
  Python › Install» (`:panel deps`). The user sees those names in their own
  language.
- If you can run commands in your own process, use them to look (versions,
  files, `git status`…); whatever changes the machine, propose it to the user
  through WTerminal.
- Answer in the user's language, without jargon.
";

const TASKS_EN: &str = "\
## 4. Each task, in WTerminal

| Task | In WTerminal | Why |
|---|---|---|
| Install a program, language or tool | Environment and dependencies (`:panel deps`): find it and «Install» | own folder, variables published, can be uninstalled |
| Update what is installed | Environment and dependencies › «App and packages already installed»: «Update all with winget» or each tool's action | checks the disk first and shows progress; if an installer needs administrator rights it retries only that package elevated, and at the end says what is still pending and why (what applies when the program is reopened counts as done). Do not repeat it with winget by hand |
| Uninstall | that tool's «Uninstall» action | no leftovers and without breaking the PATH of other copies |
| A WSL distro, its tools, ble.sh | Environment and dependencies › «Linux distributions integrated with Windows» | first installs what the distro lacks, with its own manager |
| A terminal AI (Claude Code, Codex, Gemini…) | Environment and dependencies › «Terminal assistants and models that run on your computer» | opens it in its tab with its key stored encrypted |
| Switch the tab's shell | `:shell list` and `:shell powershell` | only that tab, without closing the others |
| Open a REPL | `:repl python` (`:shell list` shows the detected ones) | with its width settings and its history |
| Another tab | the «+» button or the `shortcutNewTab` shortcut (Ctrl+Shift+T by default) | |
| See several terminals | `:panes 2` (1 to 4) | a grid, without closing tabs |
| An administrator shell | the environment selector: «PowerShell · administrator (gsudo)» or «CMD · administrator (gsudo)»; from outside, `wterminal open --admin` | asks Windows UAC and only that tab is administrator |
| Letter size, font, cursor, history | `:terminal font-size 14`, `:font list`, `:terminal list` | instant and saved |
| Make everything bigger or smaller (interface) | `:ui-scale 125`, `:ui-scale +`, `:ui-scale reset` | same as its shortcuts; if the window is narrow, it says what really applies |
| See or change a keyboard shortcut | `:keys` (or `:keys tab`, which filters) and `:set shortcutNewTab Ctrl+Shift+N` | shows each one's current key; an empty shortcut has no key (`:set shortcutNewTab \"\"` removes it) |
| Find any action | the command palette (`shortcutCommandPalette`, Ctrl+Shift+P by default) | every action, environment, theme and internal command |
| Style (colors) or language | `:style list`, `:language list` | |
| Theme (which buttons there are and where) | `:theme list`, `:theme <id>`, `:theme default` | tried for 20 s; the user keeps it with the button. It uses the colors of the style; if a theme brings its own, `:theme style <style>` picks one of them (`user`, the user's) |
| Any setting | `:set list <text>` and `:set <setting> <value>` | same validation as Settings |
| Make it see something installed outside | `:reload` | detects shells and tools again |
| The current folder in the file manager | `:explorer-here`; the Explorer panel (`:panel explorer`) | |
| Projects and GitHub (clone, open, branches) | Projects (`:panel projects`) | |
| Commit, push, branches, pull requests, releases of the user's repository | Projects › My GitHub › «Manage…» › Git (the commit message box is on top; Ctrl+Enter commits) | with GitHub CLI and the user's session |
| Make WTerminal the Windows terminal, «Open with WTerminal» in Explorer, double-click on .ps1/.bat/.py/.sh | Settings › Integration, or `wterminal integration status` / `wterminal integration set <item> on\\|off` | per user and reversible; administrator parts ask UAC |
| Open a tab from another program or a script | `wterminal open --cwd <folder> --shell <id> [-- command args]` (guide: `--agent-guide integration`) | goes to the open window if there is one |
| Find out what failed in WTerminal | the logs: `%APPDATA%\\wterminal\\logs\\main.log` on Windows, `~/.config/lterminal/logs/main.log` on Linux | times, processes, calls and errors; read them before guessing |
| The user's scripts and quick actions (SSH, network, services, Docker, Kubernetes, ADB) | Library (`:panel scripts`) | |
| System packages with the same words in any shell | the package aliases (`help packages`) | they pick each shell's manager |
| App settings | Settings (`:panel settings`) | |
| Help inside the terminal | `help`, `help <section>`, `:help` | |
| An AI asks for its API key | the field WTerminal offers (in the chat, below the error) | stored encrypted for the Windows user |
| «ModuleNotFoundError» in a pip tool | Settings: the tool folder (`toolchainStoreDir`) and PYTHONUSERBASE | pip installed where Python does not look |
";

const LIMITS_EN: &str = "\
## 5. What you must not do

- Do not, on your own, suggest turning on `agentChatCanEdit` or
  `agentChatAllowBypass`, or anything that lowers security (`startAsAdmin`,
  `terminalLinksConfirm` off…). Only if the user asks, explaining the risk.
- Do not edit WTerminal's configuration files, the registry or the PATH by
  hand: use `:set`, Settings or the PATH integration in Settings.
- Do not ask for passwords or keys in the chat: WTerminal has its encrypted
  field.
- Do not delete the user's data unless they ask.
- If you do not know something about WTerminal, say so and suggest `help`,
  `:set list` or this guide; do not make it up.
";

const CONTROL_EN: &str = "\
## 6. Driving WTerminal yourself (`wterminal --ctl`)

If WTerminal launched you (its chat or one of its tabs) and the user has
`agentControl` on, instead of proposing you can DO it: run the WTerminal
executable with `--ctl` and the command. You get `WTERMINAL_CTL`,
`WTERMINAL_CTL_TOKEN` and, in a tab, `WTERMINAL_TAB_ID` in your environment;
without them it does not work (do not copy or show them).

| Command | What it does | Asks permission? |
|---|---|---|
| `--ctl :panes 2`, `--ctl :panel deps`, `--ctl :style list`, `--ctl :terminal font-size 14` | any internal command | no |
| `--ctl :shell pwsh`, `--ctl :repl python` | switches a tab's shell or opens a REPL | no |
| `--ctl :ui-scale 125`, `--ctl :keys tab` | changes the interface size or shows the shortcuts | no |
| `--ctl :set list`, `--ctl :set <setting>` | shows settings | no |
| `--ctl :set <setting> <value>` | changes a setting | yes |
| `--ctl actions <text>` | searches Environment and dependencies: id and name | no (read only) |
| `--ctl action <id>` | runs that action (install, update, uninstall) in a tab, visibly | yes |

- It happens in a free shell tab (the active one if it is), typing the command
  as if the user did: they see it. Never in your own tab.
- What asks permission shows a prompt with «Allow», «Allow this session» and
  «Deny»; your command waits for the answer (up to 3 minutes). If denied, do
  not insist: tell the user.
- You can never change the chat's permissions, the guide, this control or
  security (`agentChatCanEdit`, `agentChatAllowBypass`, `agentControl`,
  `startAsAdmin`…): it is always rejected.
- To install something: first `--ctl actions <name>` to see its id, then
  `--ctl action <id>`. Do not use winget, apt or pip directly.
- It exits with code 0 if it was done and 1 if not, with the reason.
";

const INTEGRATION_EN: &str = "\
## 7. Opening tabs from outside and the Windows integration

`wterminal` handles these commands before opening any window. If a WTerminal is
already open, the request goes to it (through its control pipe) and the command
exits; if not, it opens the window with the request as its first tab. They are
for other programs, scripts and Explorer; from inside a WTerminal tab, internal
commands (`:shell`, `:repl`) are more direct.

| Command | What it does |
|---|---|
| `wterminal open --cwd <folder> --shell <id> --title <name>` | a new tab; `--shell` takes a selector id (`cmd`, `pwsh`, `wsl:Ubuntu`, `lang:python`, `ai:claude`…) or an alias (`ps7`, `bash`, `ubuntu`) |
| `wterminal open --shell cmd -- git log -n 5` | what follows `--` is an already split command: WTerminal quotes it for that shell and types it visibly |
| `wterminal open --command \"make test\"` | a line typed in the tab as if by the user |
| `wterminal run <script> [args]` | «Run in WTerminal»: the script with its interpreter, in its folder |
| `wterminal edit <file>` | a tab in its folder and the file opened with the `associationEditor` editor; never runs it |
| `wterminal open --admin …` | administrator: always with Windows UAC (exit code 4 if cancelled) |
| `wterminal ping --json` | whether a WTerminal is listening, its version and whether it is administrator |
| `wterminal integration status --json` | the state of menus, associations and default terminal |
| `wterminal integration set <item> on\\|off` | `menus`, `any-file`, `admin-menu`, `search`, `default-terminal`, `default-terminal-admin`, `assoc.<ext>.<run\\|open\\|default>` or `assoc-group.<group>.<run\\|open\\|default>` |
| `:default-terminal [on\\|off \\| admin on\\|off \\| banner on\\|off \\| open]` | WTerminal as the Windows default terminal (Windows 11 22H2+; also in Settings › Integration): new consoles (cmd, PowerShell, a .bat, python without a window) open in a WTerminal tab; hidden ones do not. `admin` adds administrator consoles (UAC; they go to an elevated WTerminal). `banner` puts the WTerminal banner in handed-off shells. Turning it off restores what was there. With Windows Terminal installed it works the same, but Windows uses its OpenConsole and its setting can turn this off |

- Exit codes: 0 done, 1 failure, 2 wrong usage, 3 no WTerminal listening, 4
  UAC cancelled.
- `--window tab|new` picks the open window or a new one; `--no-focus` does not
  bring it to the front; `--json` gives the answer as one JSON line.
- `wterminal://open?cwd=…&shell=…` (from a web page) never runs or elevates
  anything.
- Do not change the Windows integration or the associations unless the user
  asks: they are theirs and affect their whole desktop.
";

/// Los textos de la guía en un idioma.
struct GuideTexts {
    principles: &'static str,
    environment_hint: &'static str,
    chat: &'static str,
    tasks: &'static str,
    limits: &'static str,
    control: &'static str,
    integration: &'static str,
}

const SPANISH: GuideTexts = GuideTexts {
    principles: PRINCIPLES,
    environment_hint: ENVIRONMENT_HINT,
    chat: CHAT,
    tasks: TASKS,
    limits: LIMITS,
    control: CONTROL,
    integration: INTEGRATION,
};

const ENGLISH: GuideTexts = GuideTexts {
    principles: PRINCIPLES_EN,
    environment_hint: ENVIRONMENT_HINT_EN,
    chat: CHAT_EN,
    tasks: TASKS_EN,
    limits: LIMITS_EN,
    control: CONTROL_EN,
    integration: INTEGRATION_EN,
};

fn texts(lang: &str) -> &'static GuideTexts {
    if lang == "es" {
        &SPANISH
    } else {
        &ENGLISH
    }
}

/// El idioma de la guía según `agentGuideLanguage`: `en` o `es` tal cual;
/// `auto`, español si la interfaz lo está y si no, inglés.
pub fn guide_language() -> String {
    let preference = crate::preferences::current().agent_guide_language;
    resolve_guide_language(&preference, &crate::i18n::active_language())
}

fn resolve_guide_language(preference: &str, interface: &str) -> String {
    match preference {
        "es" => "es".into(),
        "auto" if interface == "es" => "es".into(),
        _ => "en".into(),
    }
}

/// El resumen que va, oculto, delante de cada pregunta del chat
/// (`agentChatGuide`). Corto: lo paga cada pregunta.
pub fn chat_preamble() -> String {
    chat_preamble_in(
        &guide_language(),
        &crate::i18n::active_language(),
        crate::preferences::current().agent_control,
    )
}

fn current_exe_text() -> String {
    std::env::current_exe()
        .map(|path| path.to_string_lossy().into_owned())
        .unwrap_or_else(|_| "wterminal".to_string())
}

fn chat_preamble_in(lang: &str, interface: &str, control: bool) -> String {
    let exe = current_exe_text();
    let ctl = crate::app::agent_control::CTL_ARG;
    if lang == "es" {
        let control = if control {
            format!(
                " Y puedes hacerlo tú en vez de proponerlo: \"{exe}\" {ctl} :panes 2, {ctl} :shell pwsh, {ctl} acciones python, \
{ctl} accion <id>; lo que cambie el equipo o los ajustes le pide permiso al usuario (guía: {AGENT_GUIDE_ARG} control)."
            )
        } else {
            String::new()
        };
        return format!(
            "[Contexto de WTerminal para el agente; el usuario no lo ve]\n\
Estás en el chat lateral de WTerminal, una terminal con pestañas, shells (cmd, PowerShell, bash, WSL…), REPLs y paneles. \
La interfaz del usuario está en «{interface}»: contéstale en su idioma. \
Cuando el usuario quiera instalar, actualizar o quitar algo, cambiar de shell, abrir un REPL, ajustar la terminal o gestionar pestañas, \
proponle primero la función de WTerminal y no una orden del sistema (winget, apt, pip global, npm -g, setx…): instala en su carpeta propia \
con las variables correctas, comprueba antes, enseña el progreso y sabe desinstalar. Las más útiles: `:panel deps` (Entorno y dependencias: \
instalar, actualizar, desinstalar), `:shell <nombre>`, `:repl <nombre>`, `:panes 2`, `:terminal font-size 14`, `:style <id>`, \
`:set <ajuste> <valor>`, `:ui-scale 125`, `:keys`, `:reload`, `:help`. Las órdenes que empiezan por «:» las procesa WTerminal en una de sus pestañas. \
Pon cada orden en un bloque de código de una sola línea: el usuario la inserta en su terminal, sin Intro, con un clic. \
No pidas claves ni contraseñas por aquí. Si puedes ejecutar órdenes, conoce primero su equipo con \"{exe}\" {AGENT_GUIDE_ARG} entorno \
(idioma, shells, programas, proyectos, ajustes cambiados); la guía completa, con cada orden interna, panel, acción y ajuste \
y su porqué, sale con \"{exe}\" {AGENT_GUIDE_ARG} (temas: \"{exe}\" {AGENT_GUIDE_ARG} temas). \
Más sobre WTerminal: {REPOSITORY_URL} (README) y {AGENT_GUIDE_ARG} info.{control}\n---\n"
        );
    }
    let control = if control {
        format!(
            " And you can do it yourself instead of proposing it: \"{exe}\" {ctl} :panes 2, {ctl} :shell pwsh, {ctl} actions python, \
{ctl} action <id>; whatever changes the machine or the settings asks the user for permission (guide: {AGENT_GUIDE_ARG} control)."
        )
    } else {
        String::new()
    };
    format!(
        "[WTerminal context for the agent; the user does not see it]\n\
You are in WTerminal's side chat: a terminal with tabs, shells (cmd, PowerShell, bash, WSL…), REPLs and panels. \
The user's interface is in «{interface}»: answer in their language. \
When the user wants to install, update or remove something, switch shell, open a REPL, adjust the terminal or manage tabs, \
first propose the WTerminal feature, not a system command (winget, apt, global pip, npm -g, setx…): it installs into their own folder \
with the right variables, checks first, shows progress and can uninstall. The most useful: `:panel deps` (Environment and dependencies: \
install, update, uninstall), `:shell <name>`, `:repl <name>`, `:panes 2`, `:terminal font-size 14`, `:style <id>`, \
`:set <setting> <value>`, `:ui-scale 125`, `:keys`, `:reload`, `:help`. Commands starting with «:» are handled by WTerminal in one of its tabs. \
Put each command in a one-line code block: the user inserts it into their terminal, without Enter, with one click. \
Do not ask for keys or passwords here. If you can run commands, first learn their machine with \"{exe}\" {AGENT_GUIDE_ARG} environment \
(language, shells, programs, projects, changed settings); the full guide, with every internal command, panel, action and setting \
and why, comes with \"{exe}\" {AGENT_GUIDE_ARG} (topics: \"{exe}\" {AGENT_GUIDE_ARG} topics). \
More about WTerminal: {REPOSITORY_URL} (README) and {AGENT_GUIDE_ARG} more.{control}\n---\n"
    )
}

/// La guía corta para una pestaña de IA, en UNA línea y sin `"`, `'`, `%`,
/// `&`, `|`, `<`, `>`, `^` ni `!`: va como argumento y, si la CLI es un
/// `.cmd` de npm, pasa por cmd.
pub fn tab_preamble() -> String {
    tab_preamble_in(
        &guide_language(),
        &crate::i18n::active_language(),
        crate::preferences::current().agent_control,
    )
}

fn tab_preamble_in(lang: &str, interface: &str, control: bool) -> String {
    let exe = current_exe_text();
    let text = if lang == "es" {
        let control = if control {
            format!(" Puedes manejar WTerminal tú mismo con {exe} --ctl ORDEN (por ejemplo --ctl :panes 2, --ctl :shell pwsh, --ctl acciones python, --ctl accion ID): lo que cambie el equipo o los ajustes le pedirá permiso al usuario en WTerminal.")
        } else {
            String::new()
        };
        format!(
            "Contexto de WTerminal, te lo pasa la terminal y no el usuario: estás en una pestaña de WTerminal, una terminal con pestañas, shells, REPLs y paneles. \
La interfaz del usuario está en {interface}: contéstale en su idioma. \
Para instalar, actualizar o quitar programas, cambiar de shell, abrir un REPL o una pestaña y ajustar la terminal, usa WTerminal antes que winget, apt, pip global o setx: \
instala en la carpeta propia del usuario con las variables correctas, comprueba antes, enseña el progreso y sabe desinstalar.{control} \
Conoce primero su equipo con {exe} {AGENT_GUIDE_ARG} entorno. La guía completa, con cada orden interna, panel, acción y ajuste y su porqué, sale con {exe} {AGENT_GUIDE_ARG} (temas: {AGENT_GUIDE_ARG} temas). Más sobre WTerminal: {REPOSITORY_URL} (el README es el índice) o {AGENT_GUIDE_ARG} info. No pidas claves ni contraseñas."
        )
    } else {
        let control = if control {
            format!(" You can drive WTerminal yourself with {exe} --ctl COMMAND (for example --ctl :panes 2, --ctl :shell pwsh, --ctl actions python, --ctl action ID): whatever changes the machine or the settings will ask the user for permission in WTerminal.")
        } else {
            String::new()
        };
        format!(
            "WTerminal context, given by the terminal and not by the user: you are in a WTerminal tab, a terminal with tabs, shells, REPLs and panels. \
The interface of the user is in {interface}: answer in that language. \
To install, update or remove programs, switch shell, open a REPL or a tab and adjust the terminal, use WTerminal before winget, apt, global pip or setx: \
it installs into the own tool folder of the user with the right variables, checks first, shows progress and can uninstall.{control} \
First learn their machine with {exe} {AGENT_GUIDE_ARG} environment. The full guide, with every internal command, panel, action and setting and why, comes with {exe} {AGENT_GUIDE_ARG} (topics: {AGENT_GUIDE_ARG} topics). More about WTerminal: {REPOSITORY_URL} (the README is the index) or {AGENT_GUIDE_ARG} more. Do not ask for keys or passwords."
        )
    };
    text.chars()
        .filter(|c| {
            !matches!(
                c,
                '"' | '\'' | '%' | '&' | '|' | '<' | '>' | '^' | '!' | '\n' | '\r'
            )
        })
        .collect()
}

/// Lo que se añade al abrir la pestaña de una IA para darle la guía, una vez
/// al empezar la sesión (`agentTabGuide`, 14-11): Claude Code y Codex como
/// instrucciones de arranque (no salen en la conversación); Gemini y Qwen solo
/// leen instrucciones de archivos, así que va como su primer mensaje (`-i`:
/// lo manda y sigue en su pantalla).
pub fn tab_args(env_id: &str) -> Vec<String> {
    if !crate::preferences::current().agent_tab_guide {
        return Vec::new();
    }
    tab_args_for(env_id, &tab_preamble(), &guide_language())
}

fn tab_args_for(env_id: &str, text: &str, lang: &str) -> Vec<String> {
    match env_id.strip_prefix("ai:") {
        Some("claude") => vec!["--append-system-prompt".to_string(), text.to_string()],
        // Cadena literal de TOML entre comillas simples: sin escapes.
        Some("codex") => vec!["-c".to_string(), format!("developer_instructions='{text}'")],
        Some("gemini") | Some("qwen") => {
            vec![
                "-i".to_string(),
                if lang == "es" {
                    format!("{text} Ahora contesta solo con la palabra Listo y espera la pregunta del usuario.")
                } else {
                    format!("{text} Now reply only with the word Ready and wait for the user's question.")
                },
            ]
        }
        _ => Vec::new(),
    }
}

/// La guía entera o un tema, en el idioma de `agentGuideLanguage`. `Err` con
/// la lista si el tema no existe.
pub fn guide(topic: Option<&str>) -> Result<String, String> {
    guide_in(topic, &guide_language())
}

/// La guía en un idioma concreto (`es`; cualquier otro, inglés).
pub fn guide_in(topic: Option<&str>, lang: &str) -> Result<String, String> {
    let topic = topic
        .map(|topic| topic.trim().to_lowercase())
        .filter(|topic| !topic.is_empty());
    let topic = topic.as_deref().unwrap_or("todo");
    let texts = texts(lang);
    let help = |section: HelpTopic| help_section(section, lang);
    let principles = || format!("{}\n{}", texts.principles, texts.environment_hint);
    let text = match topic {
        "temas" | "topics" => topics_list(lang),
        "principios" | "principles" => principles(),
        "entorno" | "environment" => environment_section(lang),
        "chat" => texts.chat.to_string(),
        "tareas" | "tasks" => texts.tasks.to_string(),
        "limites" | "límites" | "limits" => texts.limits.to_string(),
        "control" => texts.control.to_string(),
        "integracion" | "integración" | "integration" => texts.integration.to_string(),
        "atajos" | "shortcuts" => shortcuts_section(lang),
        "internos" | "internal" => help(HelpTopic::Internal),
        "paquetes" | "packages" => help(HelpTopic::Packages),
        "sesion" | "sesión" | "session" => help(HelpTopic::Session),
        "alias" | "aliases" => help(HelpTopic::Aliases),
        "biblioteca" | "library" => help(HelpTopic::Library),
        "menus" | "menús" => help(HelpTopic::Menus),
        "soporte" | "support" => help(HelpTopic::Support),
        "ajustes" | "settings" => settings_section(lang),
        "info" | "informacion" | "información" | "more" | "repo" | "readme" => {
            more_info_section(lang)
        }
        "todo" | "all" => [
            principles(),
            texts.chat.to_string(),
            texts.tasks.to_string(),
            texts.limits.to_string(),
            texts.control.to_string(),
            texts.integration.to_string(),
            if lang == "es" {
                "## 8. La ayuda interna (lo mismo que `ayuda` en una pestaña)\n".to_string()
            } else {
                "## 8. The built-in help (the same as `help` in a tab)\n".to_string()
            },
            help(HelpTopic::Internal),
            help(HelpTopic::Packages),
            help(HelpTopic::Session),
            help(HelpTopic::Aliases),
            help(HelpTopic::Library),
            help(HelpTopic::Menus),
            help(HelpTopic::Support),
            shortcuts_section(lang),
            settings_section(lang),
            environment_section(lang),
            more_info_section(lang),
        ]
        .join("\n"),
        other => {
            let unknown = if lang == "es" {
                "Tema desconocido"
            } else {
                "Unknown topic"
            };
            return Err(format!("{unknown}: {other}.\n{}", topics_list(lang)));
        }
    };
    Ok(text)
}

fn topics_list(lang: &str) -> String {
    let mut text = if lang == "es" {
        String::from(
            "Temas de la guía (wterminal --agent-guide <tema>; valen también en inglés):\n",
        )
    } else {
        String::from(
            "Guide topics (wterminal --agent-guide <topic>; the Spanish names work too):\n",
        )
    };
    for (es, en, what_es, what_en) in TOPICS {
        if lang == "es" {
            text.push_str(&format!("  {es:<12} {what_es}\n"));
        } else {
            text.push_str(&format!("  {en:<12} {what_en}\n"));
        }
    }
    text
}

/// Una sección de la ayuda interna, sin colores ni la cabecera de la sesión.
fn help_section(topic: HelpTopic, lang: &str) -> String {
    let translator = Translator::new(if lang == "es" { "es" } else { "en" });
    let options = HelpOptions {
        app_name: "WTerminal",
        env_label: if lang == "es" {
            "la pestaña"
        } else {
            "the tab"
        },
        manager_label: None,
        has_nsudo: false,
        script_names: &[],
    };
    let text = strip_ansi(&build_help_topic_text(&translator, &options, topic));
    // Sin la cabecera («WTerminal · comandos…», «Sección: …») ni el pie
    // («Uso de esta ayuda»): aquí sobran.
    let footer = translator.t("help.usage.title", "Uso de esta ayuda");
    let body: Vec<&str> = text
        .lines()
        .skip_while(|line| !line.trim_start().starts_with('>'))
        .take_while(|line| !line.starts_with(footer.as_str()))
        .collect();
    format!("{}\n", body.join("\n").trim_end())
}

fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            for next in chars.by_ref() {
                if next.is_ascii_alphabetic() {
                    break;
                }
            }
            continue;
        }
        if c != '\r' {
            out.push(c);
        }
    }
    out
}

/// Los atajos de teclado: los `shortcut…` de `default_settings.toml` con su
/// tecla de fábrica y lo que hacen. `:keys` enseña los del usuario.
fn shortcuts_section(lang: &str) -> String {
    let mut text = if lang == "es" {
        String::from(
            "## 9. Atajos de teclado\n\n\
Tecla de fábrica entre paréntesis; vacío es que no tiene. Los del usuario, con su tecla actual: `:keys` \
(o `:keys <texto>`). Para cambiar uno: `:set <atajo> <tecla>` (por ejemplo `:set shortcutNewTab Ctrl+Shift+N`) \
o Ajustes › Personalización › Atajos; `:set <atajo>` vacío lo quita.\n\n",
        )
    } else {
        String::from(
            "## 9. Keyboard shortcuts\n\n\
Default key in brackets; empty means it has none. The user's own, with their current key: `:keys` \
(or `:keys <text>`). To change one: `:set <shortcut> <key>` (for example `:set shortcutNewTab Ctrl+Shift+N`) \
or Settings › Personalization › Shortcuts; an empty `:set <shortcut>` removes it.\n\n",
        )
    };
    let english = Translator::new("en");
    for (key, value, explanation) in default_settings_entries() {
        if !key.starts_with("shortcut") {
            continue;
        }
        // Lo que hace, con las mismas palabras que Ajustes y `:keys`; en
        // español, el comentario del toml, si lo hay, va detrás.
        let label = SHORTCUT_LABELS
            .iter()
            .find(|(name, _, _)| *name == key)
            .map(|(_, label_key, fallback)| {
                if lang == "es" {
                    fallback.to_string()
                } else {
                    english.t(label_key, fallback)
                }
            })
            .unwrap_or_default();
        let comment = if lang == "es" {
            explanation.as_str()
        } else {
            ""
        };
        let described = [label.as_str(), comment]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(". ");
        if described.is_empty() {
            text.push_str(&format!("- `{key}` ({value})\n"));
        } else {
            text.push_str(&format!("- `{key}` ({value}): {described}\n"));
        }
    }
    text
}

/// Lo que hace cada atajo: su clave del catálogo y las palabras de
/// `src/lib/shortcuts.ts` (`SHORTCUT_DEFINITIONS`); una prueba compara las
/// dos listas.
const SHORTCUT_LABELS: &[(&str, &str, &str)] = &[
    (
        "shortcutCommandPalette",
        "settings.shortcutCommandPalette",
        "Abrir la paleta de comandos",
    ),
    (
        "shortcutSearchTerminal",
        "settings.shortcutSearchTerminal",
        "Buscar en el historial de la terminal",
    ),
    (
        "shortcutSearchHistory",
        "palette.action.searchHistory",
        "Buscar en las órdenes escritas",
    ),
    (
        "shortcutPreviousCommand",
        "palette.action.previousCommand",
        "Ir a la orden anterior",
    ),
    (
        "shortcutNextCommand",
        "palette.action.nextCommand",
        "Ir a la orden siguiente",
    ),
    ("shortcutNewTab", "settings.shortcutNewTab", "Nueva pestaña"),
    (
        "shortcutNextTab",
        "settings.shortcutNextTab",
        "Pestaña siguiente",
    ),
    (
        "shortcutPreviousTab",
        "settings.shortcutPreviousTab",
        "Pestaña anterior",
    ),
    (
        "shortcutCyclePanes",
        "palette.action.cyclePanes",
        "Dividir: añadir una terminal a la vista",
    ),
    (
        "shortcutToggleExplorer",
        "palette.action.toggleExplorer",
        "Mostrar u ocultar el explorador de archivos",
    ),
    (
        "shortcutToggleTerminalOnly",
        "settings.shortcutToggleTerminalOnly",
        "Modo terminal limpia",
    ),
    (
        "shortcutPaneLeft",
        "settings.shortcutPaneLeft",
        "Foco a la izquierda",
    ),
    (
        "shortcutPaneRight",
        "settings.shortcutPaneRight",
        "Foco a la derecha",
    ),
    ("shortcutPaneUp", "settings.shortcutPaneUp", "Foco arriba"),
    (
        "shortcutPaneDown",
        "settings.shortcutPaneDown",
        "Foco abajo",
    ),
    (
        "shortcutOpenSettings",
        "palette.action.openSettings",
        "Abrir Ajustes",
    ),
    (
        "shortcutOpenProjects",
        "palette.action.openProjects",
        "Abrir Proyectos",
    ),
    (
        "shortcutOpenScripts",
        "palette.action.openScripts",
        "Abrir la Biblioteca",
    ),
    (
        "shortcutOpenDependencies",
        "palette.action.openDependencies",
        "Abrir Entorno y dependencias",
    ),
    (
        "shortcutClosePanel",
        "palette.action.closePanel",
        "Cerrar los paneles",
    ),
    (
        "shortcutRefreshEnvironments",
        "palette.action.refreshEnvironments",
        "Volver a detectar entornos",
    ),
    (
        "shortcutExplorerFollow",
        "palette.action.explorerFollow",
        "Explorador: seguir la carpeta de la terminal",
    ),
    (
        "shortcutExplorerCd",
        "palette.action.explorerCd",
        "Explorador: llevar la terminal a su carpeta",
    ),
    (
        "shortcutClearTerminal",
        "palette.action.clearTerminal",
        "Limpiar la terminal (clear)",
    ),
    (
        "shortcutOpenSystemExplorer",
        "palette.action.openSystemExplorer",
        "Abrir la carpeta actual en el explorador del sistema",
    ),
    (
        "shortcutUiScaleUp",
        "palette.action.uiScaleUp",
        "Aumentar el tamaño de la interfaz",
    ),
    (
        "shortcutUiScaleDown",
        "palette.action.uiScaleDown",
        "Reducir el tamaño de la interfaz",
    ),
    (
        "shortcutUiScaleReset",
        "palette.action.uiScaleReset",
        "Tamaño de la interfaz al 100 %",
    ),
    (
        "shortcutCloseTab",
        "palette.action.closeTab",
        "Cerrar la pestaña",
    ),
    (
        "shortcutReopenTab",
        "palette.action.reopenTab",
        "Volver a abrir la última pestaña cerrada",
    ),
    (
        "shortcutRenameTab",
        "palette.action.renameTab",
        "Renombrar la pestaña",
    ),
    (
        "shortcutCopyLastOutput",
        "menu.copyLastOutput",
        "Copiar la salida de la última orden",
    ),
    (
        "shortcutSaveTerminalOutput",
        "palette.action.saveTerminalOutput",
        "Guardar la salida en un archivo",
    ),
    (
        "shortcutTerminalFontUp",
        "palette.action.terminalFontUp",
        "Agrandar la letra de la terminal",
    ),
    (
        "shortcutTerminalFontDown",
        "palette.action.terminalFontDown",
        "Achicar la letra de la terminal",
    ),
    (
        "shortcutTerminalFontReset",
        "palette.action.terminalFontReset",
        "Letra de la terminal a su tamaño de fábrica",
    ),
    (
        "shortcutToggleAgentChat",
        "palette.action.toggleAgentChat",
        "Mostrar u ocultar el chat de agentes",
    ),
    (
        "shortcutGoToTab",
        "settings.shortcutGoToTab",
        "Ir a la pestaña 1 (con 2…9 y 0, las siguientes)",
    ),
];

/// Cada ajuste de `default_settings.toml` con su valor de fábrica y el
/// comentario que lo explica (en español: es el comentario del código).
fn settings_section(lang: &str) -> String {
    let mut text = if lang == "es" {
        String::from(
            "## 10. Ajustes (cámbialos con `:set <ajuste> <valor>` o en Ajustes)\n\n\
Valor de fábrica entre paréntesis. Los atajos (`shortcut…`) vacíos no tienen tecla de fábrica.\n\n",
        )
    } else {
        String::from(
            "## 10. Settings (change them with `:set <setting> <value>` or in Settings)\n\n\
Default value in brackets. Empty shortcuts (`shortcut…`) have no default key. The explanations are the \
comments of `default_settings.toml`, written in Spanish.\n\n",
        )
    };
    for (key, value, explanation) in default_settings_entries() {
        if explanation.is_empty() {
            text.push_str(&format!("- `{key}` ({value})\n"));
        } else {
            text.push_str(&format!("- `{key}` ({value}): {explanation}\n"));
        }
    }
    text
}

/// `(ajuste, valor de fábrica, comentario de encima)` de `default_settings.toml`.
fn default_settings_entries() -> Vec<(String, String, String)> {
    let mut entries = Vec::new();
    let mut comment: Vec<String> = Vec::new();
    for line in crate::preferences::default_settings_text().lines() {
        let line = line.trim();
        if line.is_empty() {
            comment.clear();
            continue;
        }
        if let Some(rest) = line.strip_prefix('#') {
            comment.push(rest.trim().to_string());
            continue;
        }
        if line.starts_with('[') {
            comment.clear();
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        entries.push((
            key.trim().to_string(),
            value.trim().to_string(),
            comment.join(" "),
        ));
        comment.clear();
    }
    entries
}

/// Un nombre de ajuste que puede llevar un secreto: no se enseña su valor.
fn sensitive_setting(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    ["token", "secret", "password", "apikey", "credential"]
        .iter()
        .any(|word| lower.contains(word))
}

/// El equipo del usuario ahora mismo (13-12, Romen: «que se familiarice con
/// el entorno: revisa los ajustes para saber en qué idioma hablar, los
/// programas para saber qué uso y qué puedes usar, los proyectos para saber en
/// qué trabajo»). Sin ventana: lee los ajustes guardados y lo que el panel de
/// Entorno y dependencias dejó en la carpeta de datos. Nunca enseña claves.
fn environment_section(lang: &str) -> String {
    let es = lang == "es";
    let mut out = String::from(if es {
        "## 11. Este equipo, ahora mismo\n\n"
    } else {
        "## 11. This machine, right now\n\n"
    });
    let interface = crate::i18n::active_language();
    let prefs = crate::preferences::current();
    let line = |label_es: &str, label_en: &str, value: String| {
        format!("- {}: {value}\n", if es { label_es } else { label_en })
    };
    out.push_str(&line(
        "Idioma de la interfaz (contesta en él)",
        "Interface language (answer in it)",
        format!("`{interface}`"),
    ));
    out.push_str(&line(
        "Sistema",
        "System",
        format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
    ));
    out.push_str(&line(
        "WTerminal",
        "WTerminal",
        env!("CARGO_PKG_VERSION").to_string(),
    ));
    out.push_str(&line(
        "Entorno inicial",
        "Default environment",
        format!("`{}`", prefs.default_environment_id),
    ));
    out.push_str(&line(
        "Carpeta de datos (registros en logs/main.log)",
        "Data folder (logs in logs/main.log)",
        format!("`{}`", crate::paths::user_data_dir().display()),
    ));
    if !prefs.toolchain_store_dir.is_empty() {
        out.push_str(&line(
            "Carpeta propia de herramientas",
            "Own tool folder",
            format!("`{}`", prefs.toolchain_store_dir),
        ));
    }

    // Proyectos: las carpetas de la carpeta de proyectos.
    let projects_dir = crate::paths::default_projects_dir();
    let mut projects: Vec<String> = std::fs::read_dir(&projects_dir)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .filter(|name| !name.starts_with('.'))
                .collect()
        })
        .unwrap_or_default();
    projects.sort();
    out.push_str(&format!(
        "\n### {}\n\n`{}`: {}\n",
        if es { "Proyectos" } else { "Projects" },
        projects_dir.display(),
        if projects.is_empty() {
            (if es { "(ninguno)" } else { "(none)" }).to_string()
        } else {
            projects
                .iter()
                .take(60)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        }
    ));

    // Lo instalado: lo que Entorno y dependencias puede desinstalar, por grupo.
    out.push_str(&format!(
        "\n### {}\n\n",
        if es {
            "Programas instalados (según la última comprobación de Entorno y dependencias)"
        } else {
            "Installed programs (from Environment and dependencies' last check)"
        }
    ));
    let installed = installed_tools();
    if installed.is_empty() {
        out.push_str(if es {
            "(sin datos: el panel aún no se ha abierto en este equipo; `:panel deps` lo comprueba)\n"
        } else {
            "(no data yet: the panel has not been opened on this machine; `:panel deps` checks it)\n"
        });
    } else {
        // El catálogo guarda el grupo en español; en la guía en inglés va
        // por su clave (13-12: salía «Lenguajes y herramientas» en inglés).
        let english = Translator::new("en");
        for (group, tools) in installed {
            let label = match crate::i18n::group_key_for(&group) {
                Some(key) if !es => english.t(key, &group),
                _ => group.clone(),
            };
            out.push_str(&format!("- {label}: {}\n", tools.join(", ")));
        }
    }

    // Ajustes cambiados respecto a los de fábrica (sin valores sensibles).
    out.push_str(&format!(
        "\n### {}\n\n",
        if es {
            "Ajustes que ha cambiado (respecto a los de fábrica)"
        } else {
            "Settings they changed (compared with the defaults)"
        }
    ));
    let changed = changed_settings();
    if changed.is_empty() {
        out.push_str(if es { "(ninguno)\n" } else { "(none)\n" });
    } else {
        for (key, value) in changed {
            out.push_str(&format!("- `{key}` = {value}\n"));
        }
    }
    out
}

/// `(grupo, herramientas)` de lo que el panel ve instalado: las acciones de
/// desinstalar con `installed` en la caché de estados, con el nombre de su
/// tarjeta del último catálogo guardado.
fn installed_tools() -> Vec<(String, Vec<String>)> {
    let data = crate::paths::user_data_dir();
    let read = |name: &str| -> Option<serde_json::Value> {
        serde_json::from_str(&std::fs::read_to_string(data.join(name)).ok()?).ok()
    };
    let (Some(cache), Some(snapshot)) = (
        read("install-actions-cache.json"),
        read("install-actions-snapshot.json"),
    ) else {
        return Vec::new();
    };
    let installed: std::collections::HashSet<String> = cache
        .as_array()
        .into_iter()
        .flatten()
        .filter(|entry| entry.get("installed").and_then(|value| value.as_bool()) == Some(true))
        .filter_map(|entry| entry.get("id")?.as_str().map(str::to_string))
        .collect();
    let mut groups: Vec<(String, Vec<String>)> = Vec::new();
    for action in snapshot
        .get("actions")
        .and_then(|actions| actions.as_array())
        .into_iter()
        .flatten()
    {
        let Some(id) = action.get("id").and_then(|value| value.as_str()) else {
            continue;
        };
        if !id.ends_with("-uninstall") || !installed.contains(id) {
            continue;
        }
        let text = |field: &str| {
            action
                .get(field)
                .and_then(|value| value.as_str())
                .unwrap_or("")
        };
        let mut tool = text("subgroup").to_string();
        if !text("subgroupItem").is_empty() {
            tool = format!("{tool} · {}", text("subgroupItem"));
        }
        if tool.is_empty() {
            continue;
        }
        let group = text("group").to_string();
        match groups.iter_mut().find(|(name, _)| *name == group) {
            Some((_, tools)) if !tools.contains(&tool) => tools.push(tool),
            Some(_) => {}
            None => groups.push((group, vec![tool])),
        }
    }
    groups
}

/// Los ajustes guardados que no tienen su valor de fábrica, con el valor
/// corto; los que pueden llevar un secreto, sin valor.
fn changed_settings() -> Vec<(String, String)> {
    use serde_json::{Map, Value};
    let defaults = serde_json::to_value(crate::preferences::sanitize_preferences(&Value::Object(
        Map::new(),
    )))
    .unwrap_or(Value::Null);
    let current = serde_json::to_value(crate::preferences::current()).unwrap_or(Value::Null);
    let (Some(defaults), Some(current)) = (defaults.as_object(), current.as_object()) else {
        return Vec::new();
    };
    let mut changed = Vec::new();
    for (key, value) in current {
        if defaults.get(key) == Some(value) {
            continue;
        }
        let shown = if sensitive_setting(key) {
            "(…)".to_string()
        } else {
            match value {
                Value::Array(items) => format!("[{} elementos]", items.len()),
                Value::Object(_) => "{…}".to_string(),
                other => {
                    let text = other.to_string();
                    if text.chars().count() > 80 {
                        format!("{}…", text.chars().take(80).collect::<String>())
                    } else {
                        text
                    }
                }
            }
        };
        changed.push((key.clone(), shown));
    }
    changed.sort();
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_guia_entera_lleva_principios_tareas_ordenes_internas_y_ajustes() {
        let text = guide_in(None, "es").unwrap();
        for needed in [
            "## 2. El principio: primero WTerminal",
            "## 4. Cada tarea, en WTerminal",
            ":panel",
            ":shell",
            ":set",
            "Entorno y dependencias",
            "- `agentChatCanEdit` (false)",
            "- `shortcutNewTab` (\"Ctrl+Shift+T\")",
            "## 6. Manejar WTerminal tú mismo",
            "## 7. Abrir pestañas desde fuera y la integración con Windows",
            "## 9. Atajos de teclado",
            "## 10. Ajustes",
            "## 11. Este equipo, ahora mismo",
            "wterminal --agent-guide entorno",
            "wterminal open --cwd",
            ":ui-scale 125",
            ":keys",
            "contesta siempre\nen el idioma del usuario",
        ] {
            assert!(text.contains(needed), "falta «{needed}»");
        }
        // Las secciones van en orden y sin números repetidos (antes había
        // un «5b» detrás del 5).
        let numbers: Vec<u32> = text
            .lines()
            .filter_map(|line| line.strip_prefix("## "))
            .filter_map(|rest| rest.split('.').next()?.parse().ok())
            .collect();
        assert_eq!(numbers, (1..=12).collect::<Vec<_>>(), "{numbers:?}");
        // Sin colores de la ayuda de la terminal.
        assert!(!text.contains('\x1b'));
    }

    #[test]
    fn la_guia_en_ingles_tiene_las_mismas_secciones_y_la_ayuda_en_ingles() {
        // 13-12: en inglés de fábrica, con la ayuda interna también en inglés.
        let text = guide_in(None, "en").unwrap();
        for needed in [
            "# WTerminal: guide for AI agents",
            "## 2. The principle: WTerminal first",
            "## 4. Each task, in WTerminal",
            "## 9. Keyboard shortcuts",
            "## 10. Settings",
            "## 11. This machine, right now",
            "wterminal --agent-guide environment",
            "always answer in the user's language",
            "WTerminal internal commands",
            "- `shortcutNewTab` (\"Ctrl+Shift+T\"): New tab",
        ] {
            assert!(text.contains(needed), "falta «{needed}»");
        }
        for spanish in ["Comandos internos", "Uso de esta ayuda", "## 4. Cada tarea"] {
            assert!(!text.contains(spanish), "sigue en español: «{spanish}»");
        }
        let numbers: Vec<u32> = text
            .lines()
            .filter_map(|line| line.strip_prefix("## "))
            .filter_map(|rest| rest.split('.').next()?.parse().ok())
            .collect();
        assert_eq!(numbers, (1..=12).collect::<Vec<_>>(), "{numbers:?}");
    }

    #[test]
    fn el_idioma_de_la_guia_sale_del_ajuste_y_de_la_interfaz() {
        assert_eq!(resolve_guide_language("en", "es"), "en");
        assert_eq!(resolve_guide_language("es", "de"), "es");
        assert_eq!(resolve_guide_language("auto", "es"), "es");
        assert_eq!(resolve_guide_language("auto", "fr"), "en");
        assert_eq!(resolve_guide_language("rarezas", "es"), "en");
    }

    #[test]
    fn cada_tema_sale_suelto_en_los_dos_idiomas_y_uno_desconocido_lista_los_temas() {
        for (es, en, _, _) in TOPICS {
            for lang in ["es", "en"] {
                for name in [es, en] {
                    let text = guide_in(Some(name), lang).unwrap();
                    assert!(!text.trim().is_empty(), "{name} ({lang}) vacío");
                }
            }
        }
        assert!(guide_in(Some("internos"), "es").unwrap().contains(":set"));
        let error = guide_in(Some("nada"), "es").unwrap_err();
        assert!(error.contains("principios") && error.contains("ajustes"));
        let error = guide_in(Some("nothing"), "en").unwrap_err();
        assert!(error.contains("principles") && error.contains("settings"));
    }

    #[test]
    fn todos_los_ajustes_de_fabrica_salen_con_su_explicacion() {
        let text = settings_section("es");
        let keys = crate::preferences::default_settings_text()
            .lines()
            .filter(|line| {
                let line = line.trim();
                !line.starts_with('#') && !line.starts_with('[') && line.contains('=')
            })
            .count();
        assert_eq!(text.matches("\n- `").count(), keys, "un ajuste por línea");
        // El comentario de encima va con su ajuste.
        assert!(text.contains("- `clearReprintBanner` (true): `clear`/`cls` vuelve a mostrar"));
        assert!(text.contains("- `agentGuideLanguage` (\"en\")"));
    }

    #[test]
    fn el_tema_atajos_lleva_todos_los_atajos_y_solo_ellos() {
        for lang in ["es", "en"] {
            let text = shortcuts_section(lang);
            let shortcuts = default_settings_entries()
                .into_iter()
                .filter(|(key, _, _)| key.starts_with("shortcut"))
                .count();
            assert!(shortcuts > 30, "{shortcuts}");
            assert_eq!(text.matches("\n- `shortcut").count(), shortcuts);
            assert_eq!(text.matches("\n- `").count(), shortcuts, "solo atajos");
            assert!(text.contains(":keys"));
        }
        assert!(shortcuts_section("es")
            .contains("- `shortcutCommandPalette` (\"Ctrl+Shift+P\"): Abrir la paleta"));
        assert!(shortcuts_section("es")
            .contains("- `shortcutNewTab` (\"Ctrl+Shift+T\"): Nueva pestaña"));
    }

    #[test]
    fn las_etiquetas_de_los_atajos_son_las_de_shortcuts_ts() {
        // La misma lista que Ajustes y `:keys`: si cambia una, la guía también.
        let source = include_str!("../../../src/lib/shortcuts.ts");
        let mut definitions = Vec::new();
        for line in source.lines() {
            let line = line.trim();
            let Some(rest) = line.strip_prefix("{ key: '") else {
                continue;
            };
            let field = |name: &str| {
                line.split(&format!("{name}: '"))
                    .nth(1)
                    .and_then(|tail| tail.split('\'').next())
                    .unwrap_or_default()
            };
            let key = rest.split('\'').next().unwrap_or_default();
            definitions.push((key, field("labelKey"), field("fallback")));
        }
        assert_eq!(definitions.len(), SHORTCUT_LABELS.len());
        for (key, label_key, label) in SHORTCUT_LABELS {
            assert!(
                definitions.contains(&(*key, *label_key, *label)),
                "{key}: «{label}» ({label_key}) no es la etiqueta de shortcuts.ts"
            );
        }
    }

    #[test]
    fn el_entorno_no_ensena_secretos_y_dice_el_idioma() {
        assert!(sensitive_setting("githubToken"));
        assert!(sensitive_setting("proxyPassword"));
        assert!(!sensitive_setting("themeId"));
        let es = environment_section("es");
        assert!(es.starts_with("## 11. Este equipo, ahora mismo"));
        assert!(es.contains("Idioma de la interfaz"));
        let en = environment_section("en");
        assert!(en.contains("Interface language") && en.contains("### Projects"));
    }

    #[test]
    fn la_guia_de_las_pestanas_va_en_una_linea_sin_lo_que_cmd_interpretaria() {
        for lang in ["es", "en"] {
            let text = tab_preamble_in(lang, "es", true);
            assert!(!text.contains(['"', '\'', '%', '&', '|', '<', '>', '^', '!', '\n']));
            assert!(text.contains(AGENT_GUIDE_ARG));
        }
        assert!(tab_preamble_in("en", "fr", false).contains("The interface of the user is in fr"));
        assert_eq!(
            tab_args_for("ai:claude", "x", "en"),
            vec!["--append-system-prompt".to_string(), "x".to_string()]
        );
        assert_eq!(
            tab_args_for("ai:codex", "x", "en"),
            vec!["-c".to_string(), "developer_instructions='x'".to_string()]
        );
        assert_eq!(tab_args_for("ai:gemini", "x", "en")[0], "-i");
        assert!(tab_args_for("ai:qwen", "x", "es")[1].ends_with("espera la pregunta del usuario."));
        assert!(tab_args_for("ai:qwen", "x", "en")[1].ends_with("wait for the user's question."));
        // Las demás no tienen por dónde: nada.
        assert!(tab_args_for("ai:llm", "x", "en").is_empty());
        assert!(tab_args_for("cmd", "x", "en").is_empty());
    }

    #[test]
    fn el_resumen_del_chat_es_corto_y_dice_como_pedir_la_guia() {
        for lang in ["es", "en"] {
            let preamble = chat_preamble_in(lang, "es", true);
            assert!(preamble.contains(AGENT_GUIDE_ARG) && preamble.contains(":panel deps"));
            assert!(preamble.ends_with("\n---\n"));
            // Lo paga cada pregunta.
            assert!(
                preamble.chars().count() < 2_600,
                "{lang}: {}",
                preamble.chars().count()
            );
        }
        assert!(chat_preamble_in("en", "de", false).contains("«de»: answer in their language"));
    }

    #[test]
    fn la_guia_dice_donde_estan_el_repositorio_el_readme_y_la_documentacion() {
        for (lang, topic, title) in [
            ("es", "info", "## 12. Más información"),
            ("en", "more", "## 12. More information"),
        ] {
            let section = guide_in(Some(topic), lang).unwrap();
            assert!(section.starts_with(title), "{lang}");
            for needed in [
                REPOSITORY_URL,
                "README.md",
                "documentacion/",
                "gh repo view Darkeiser003/Terminal",
                "/releases",
            ] {
                assert!(section.contains(needed), "{lang}: falta «{needed}»");
            }
            // Va también en la guía entera y en los dos resúmenes.
            assert!(guide_in(None, lang).unwrap().contains(title), "{lang}");
            assert!(
                chat_preamble_in(lang, "es", false).contains(REPOSITORY_URL),
                "{lang}"
            );
            assert!(
                tab_preamble_in(lang, "es", false).contains(REPOSITORY_URL),
                "{lang}"
            );
        }
        assert!(guide_in(Some("readme"), "es").is_ok());
    }
}
