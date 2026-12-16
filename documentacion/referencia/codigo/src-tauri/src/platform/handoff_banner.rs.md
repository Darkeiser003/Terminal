# `src-tauri/src/platform/handoff_banner.rs`

[Documentación](../../../../../README.md) › [Referencia del código](../../../README.md) › `src-tauri/src/platform/handoff_banner.rs`

**Qué es** (del [mapa del código](../../../../../arquitectura/mapa-del-codigo/README.md)): El banner en las consolas traspasadas: marca de un minuto al adoptar, el paso de arranque de cada shell (AutoRun de cmd, `profile.ps1`, `.bashrc`/`.zshrc`/`config.fish` de Git Bash, MSYS2, Cygwin y WSL, Nushell, xonsh, elvish) que se pone y se quita entre marcas, y `wterminal banner --if-adopted`, que lo pinta en la consola adoptada.

**Lo que dice el propio archivo:**

> El banner de WTerminal en las consolas que Windows le traspasa (15-12).
>
> WTerminal no puede anteponerlo desde fuera: OpenConsole coloca parte de su
> salida con posiciones absolutas y lo pisaría. Así que lo imprime la propia
> shell, dentro de su consola, como en una pestaña normal:
>
> 1. Al adoptar una consola, WTerminal deja una marca de unos segundos
>    (`%LOCALAPPDATA%\WTerminal\handoff\<pid>.pending`, [`mark_adopted`]).
> 2. Cada shell lleva un paso al arrancar (AutoRun de cmd, `profile.ps1`,
>    `.bashrc`, `.zshrc`, `config.fish`, `config.nu`, `.xonshrc`, `rc.elv`,
>    también dentro de cada distro de WSL) que solo mira si hay marcas: sin
>    marcas no hace nada más.
> 3. Con marca, `wterminal banner --if-adopted` comprueba que esa consola es
>    la adoptada (el PID de la marca está entre los procesos de la consola,
>    `GetConsoleProcessList`), borra la marca, limpia la pantalla y escribe
>    el banner en la consola con su tamaño ([`print_if_adopted`]).
>
> Los programas que no son shells (python, ping) no llevan banner, como las
> pestañas de REPL. Cada paso va entre marcas y quitarlo deja el archivo como
> estaba; un archivo que creó WTerminal y solo tenía el paso se borra.

*Rust · 886 líneas*

## Lo que expone

| Nombre | Tipo | Qué hace |
|---|---|---|
| `BLOCK_START` | constante | Comienzo y fin del bloque en los archivos de arranque. |
| `BLOCK_END` | constante | — |
| `CMD_TAG` | constante | Lo que identifica el paso en el AutoRun de cmd (una sola línea, sin comentarios). |
| `MARKER_SECONDS` | constante | Cuánto vale una marca: lo que tarda en arrancar una shell con su perfil. |
| `marker_dir` | función | La carpeta de las marcas. |
| `mark_adopted` | función | Al adoptar una consola con su proceso cliente. |
| `PathStyle` | enumeración | Una ruta de Windows vista desde otra shell. Puro, para probarlo. |
| `convert_path` | función | — |
| `Family` | enumeración | La familia de shell de un archivo de arranque. |
| `block` | función | El bloque de un archivo de arranque. `dir` y `exe` ya en el estilo de esa shell. Puro, para probarlo. |
| `with_block` | función | El texto con el bloque (lo sustituye si ya estaba). Puro. |
| `without_block` | función | El texto sin el bloque, como estaba. Puro. |
| `cmd_fragment` | función | El paso del AutoRun de cmd. `start /b /wait` porque cmd no espera a los programas de ventana. Puro. |
| `autorun_with` | función | El AutoRun con el paso al final (después de Clink). Puro. |
| `autorun_without` | función | El AutoRun sin el paso, como estaba. Puro. |
| `adopted_pid` | función | La marca de un PID es de esta consola: está entre sus procesos y es reciente. Puro. |
| `set_installed` | función | Pone o quita el paso del banner en todas las shells. Al poner también mira dentro de las distros de WSL (puede arrancarlas); la reparación del arranque no. |
| `set_installed_with` | función | — |
| `installed_shells` | función | Las shells con el paso puesto (para Ajustes). |
| `print_if_adopted` | función | `wterminal banner --if-adopted --label <shell>`: imprime el banner si esta consola es la que se acaba de traspasar. Devuelve el código. |
| `set_installed` | función | — |
| `installed_shells` | función | — |

## Ajustes que lee

Cada uno está explicado, con su valor de fábrica, en [todos los ajustes](../../../../../uso/configuracion/todos-los-ajustes-con-su-tipo-y-su-valor-de-fabrica.md).

`handoffBanner`, `showSystemBanner`, `toolchainStoreDir`

## Relaciones

**Usa:** [`src-tauri/src/config/i18n.rs`](../config/i18n.rs.md), [`src-tauri/src/config/identity.rs`](../config/identity.rs.md), [`src-tauri/src/config/preferences.rs`](../config/preferences.rs.md), [`src-tauri/src/config/toolchain_store.rs`](../config/toolchain_store.rs.md), [`src-tauri/src/system/mod.rs`](../system/mod.rs.md)

**Lo usan:** [`src-tauri/src/app/external_open.rs`](../app/external_open.rs.md), [`src-tauri/src/platform/default_terminal.rs`](default_terminal.rs.md), [`src-tauri/src/terminal/tabs.rs`](../terminal/tabs.rs.md)

## Lo que garantizan sus pruebas

5 pruebas de Rust en este archivo (`cargo test`). Cada nombre es la regla que comprueba:

- Las rutas se ven desde cada shell
- El bloque se pone y se quita dejando el archivo igual
- Cada familia tiene su paso
- El autorun de cmd conserva lo de clink
- Solo la consola adoptada y reciente lleva banner
