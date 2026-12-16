# `src-tauri/src/platform/default_terminal.rs`

[Documentación](../../../../../README.md) › [Referencia del código](../../../README.md) › `src-tauri/src/platform/default_terminal.rs`

**Qué es** (del [mapa del código](../../../../../arquitectura/mapa-del-codigo/README.md)): WTerminal como terminal predeterminada de Windows (15-12): registra en HKCU (y en HKLM para las consolas de administrador, con UAC) el servidor de traspaso, su proxy COM y OpenConsole, y escribe `HKCU\Console\%%Startup` guardando lo de antes para devolverlo al quitar; estado para Ajustes (Windows 11 22H2+, archivos, Windows Terminal instalado), reparación al arrancar y desinstalación.

**Lo que dice el propio archivo:**

> WTerminal como terminal predeterminada de Windows (traspaso de consolas,
> 15-12).
>
> Lo que se pone (y se quita, con lo de antes guardado):
>
> - **Usuario (HKCU), sin administrador:** el servidor de traspaso
>   (`wterminal.exe handoff-server`, `platform/windows/handoff_server.rs`), su
>   proxy COM (`WTerminalHandoffProxy.dll`, junto al ejecutable), el
>   OpenConsole que lleva WTerminal (si nadie tiene ya ese CLSID en HKCU) y
>   `HKCU\Console\%%Startup` (`DelegationConsole` = OpenConsole,
>   `DelegationTerminal` = el servidor). Los valores que había se guardan en
>   `HKCU\Software\WTerminal\Handoff` y vuelven al quitar.
> - **Administrador (HKLM), opcional:** lo mismo en `HKLM\SOFTWARE\Classes`
>   (los procesos elevados no miran HKCU): así las consolas de administrador
>   van a una WTerminal de administrador. Pide UAC.
>
> Con Windows Terminal instalado funciona igual, pero Windows usa su
> OpenConsole (su paquete gana con el mismo CLSID) y elegir otra terminal en
> el ajuste de Windows lo desactiva: el estado lo dice (`windows_terminal`).
>
> Necesita Windows 11 22H2 (build 22621) o posterior.

*Rust · 712 líneas*

## Comandos IPC

Lo que la ventana puede pedirle a este archivo con `invoke`, y desde dónde se pide.

| Comando | Parámetros | Lo llama `api.ts` | Desde | Qué hace |
|---|---|---|---|---|
| `windows_default_terminal_set` | `enabled: bool` | `setDefaultTerminal` | [`src/components/TerminalPane.svelte`](../../../src/components/TerminalPane.svelte.md), [`src/components/WindowsIntegrationSettings.svelte`](../../../src/components/WindowsIntegrationSettings.svelte.md) |  |
| `windows_default_terminal_set_admin` | `enabled: bool` | `setDefaultTerminalAdmin` | [`src/components/TerminalPane.svelte`](../../../src/components/TerminalPane.svelte.md), [`src/components/WindowsIntegrationSettings.svelte`](../../../src/components/WindowsIntegrationSettings.svelte.md) |  |
| `windows_default_terminal_status` | `—` | `defaultTerminalStatus` | [`src/components/TerminalPane.svelte`](../../../src/components/TerminalPane.svelte.md), [`src/components/WindowsIntegrationSettings.svelte`](../../../src/components/WindowsIntegrationSettings.svelte.md) |  |

## Lo que expone

| Nombre | Tipo | Qué hace |
|---|---|---|
| `SERVER_CLSID` | constante | El servidor de traspaso (`DelegationTerminal`). |
| `PROXY_CLSID` | constante | El proxy COM de las interfaces del traspaso. |
| `OPENCONSOLE_CLSID` | constante | El OpenConsole de Microsoft (el de Windows Terminal release y el del paquete ConPTY que lleva WTerminal): el `DelegationConsole`. |
| `PROXY_DLL` | constante | — |
| `OPENCONSOLE_EXE` | constante | — |
| `SERVER_ARG` | constante | La orden con la que COM arranca el servidor (y añade `-Embedding`). |
| `MIN_BUILD` | constante | Primera build de Windows con delegación de consola (Windows 11 22H2). |
| `PROXY_INTERFACES` | constante | Las interfaces que lleva el proxy: todas las versiones, como Windows Terminal, porque una sola DLL atiende a todas. |
| `server_command` | función | La orden de `LocalServer32` del servidor. |
| `class_entries` | función | Lo que hay que escribir para registrar el servidor y el proxy, como (clave relativa a `Classes`, valor, dato). Puro, para probarlo. |
| `previous_marker` | función | El valor que se guarda de antes (`-` si no había). |
| `previous_value` | función | Lo guardado como valor a devolver (`None` = borrar). |
| `DefaultTerminalHandoff` | estructura | El estado, para Ajustes y `:default-terminal`. |
| `supported` | función | Windows 11 22H2 o posterior. |
| `windows_terminal_installed` | función | Windows Terminal (o su Preview) instalado para este usuario. |
| `files` | función | Los archivos: este ejecutable, el proxy y OpenConsole (junto al ejecutable o, en el portable de un solo archivo, en su caché). |
| `status` | función | — |
| `set_enabled` | función | Enciende o apaga el traspaso para este usuario. |
| `set_admin` | función | Las consolas de administrador (HKLM). Sin elevar, se pide UAC y se espera a la copia elevada (`integration set default-terminal-admin`). |
| `repair_at_startup` | función | Al arrancar: si está encendido y lo registrado apunta a un WTerminal que ya no existe (el portable cambió de versión y de caché, o se movió la carpeta), se vuelve a registrar con esta copia. Lo de otra copia que existe no se toca. Y el paso del banner se repone si falta (Clink puede reescribir el AutoRun de cmd). |
| `uninstall_cleanup` | función | Desinstalación: lo de esta copia, de los dos ámbitos (HKLM solo si el desinstalador está elevado). Lo de otra copia que existe se queda. |
| `status` | función | — |
| `set_enabled` | función | — |
| `set_admin` | función | — |

## Ajustes que lee

Cada uno está explicado, con su valor de fábrica, en [todos los ajustes](../../../../../uso/configuracion/todos-los-ajustes-con-su-tipo-y-su-valor-de-fabrica.md).

`handoffBanner`

## Relaciones

**Usa:** [`src-tauri/src/config/preferences.rs`](../config/preferences.rs.md), [`src-tauri/src/config/single_file.rs`](../config/single_file.rs.md), [`src-tauri/src/platform/handoff_banner.rs`](handoff_banner.rs.md), [`src-tauri/src/platform/mod.rs`](mod.rs.md), [`src-tauri/src/platform/traits.rs`](traits.rs.md), [`src-tauri/src/platform/windows_shell_extras.rs`](windows_shell_extras.rs.md)

**Lo usan:** [`src-tauri/src/platform/windows/handoff_server.rs`](windows/handoff_server.rs.md)

## Lo que garantizan sus pruebas

3 pruebas de Rust en este archivo (`cargo test`). Cada nombre es la regla que comprueba:

- El registro lleva servidor proxy y las cinco interfaces
- Lo de antes se guarda y vuelve igual
- Los clsid tienen el formato del registro
