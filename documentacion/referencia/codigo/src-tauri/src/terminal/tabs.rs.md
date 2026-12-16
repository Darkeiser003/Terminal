# `src-tauri/src/terminal/tabs.rs`

[Documentación](../../../../../README.md) › [Referencia del código](../../../README.md) › `src-tauri/src/terminal/tabs.rs`

**Qué es** (del [mapa del código](../../../../../arquitectura/mapa-del-codigo/README.md)): `TabManager`: ciclo de vida, generación de sesión, orden de eventos, comandos pendientes, banner y resize. `write_command_shown` escribe la orden de un panel y, antes, avisa a la pestaña con `pty-command-written` y la orden de verdad (sin el marco), para que cuente como orden.

**Lo que dice el propio archivo:**

> Las pestañas de la ventana y su pty.
>
> Port de la gestión de pestañas de `electron/main.js`. Cada pestaña tiene su
> propio pty; el frontend las distingue por `tabId`, que viaja en todos los
> eventos y en todos los comandos.

*Rust · 3658 líneas*

## Eventos

- `command-not-found`
- `envs-updated`
- `pty-clear`
- `pty-command-resize`
- `pty-command-written`
- `pty-data`
- `pty-exit`
- `tab-closed`
- `terminal-cwd-changed`
- `terminal-semantic-zone`

## Ajustes que lee

Cada uno está explicado, con su valor de fábrica, en [todos los ajustes](../../../../../uso/configuracion/todos-los-ajustes-con-su-tipo-y-su-valor-de-fabrica.md).

`actionCommandsAtOnce`, `clearReprintBanner`, `language`, `manualAliasesText`, `showSystemBanner`

## Relaciones

**Usa:** [`src-tauri/src/app/agent_control.rs`](../app/agent_control.rs.md), [`src-tauri/src/app/state.rs`](../app/state.rs.md), [`src-tauri/src/config/i18n.rs`](../config/i18n.rs.md), [`src-tauri/src/config/identity.rs`](../config/identity.rs.md), [`src-tauri/src/config/preferences.rs`](../config/preferences.rs.md), [`src-tauri/src/config/settings.rs`](../config/settings.rs.md), [`src-tauri/src/environments/agent_guide.rs`](../environments/agent_guide.rs.md), [`src-tauri/src/environments/ai_keys.rs`](../environments/ai_keys.rs.md), [`src-tauri/src/environments/mod.rs`](../environments/mod.rs.md), [`src-tauri/src/environments/wsl.rs`](../environments/wsl.rs.md), [`src-tauri/src/infrastructure/path_env.rs`](../infrastructure/path_env.rs.md), [`src-tauri/src/packages/aliases.rs`](../packages/aliases.rs.md), [`src-tauri/src/packages/command_not_found.rs`](../packages/command_not_found.rs.md), [`src-tauri/src/platform/handoff_banner.rs`](../platform/handoff_banner.rs.md), [`src-tauri/src/platform/mod.rs`](../platform/mod.rs.md), [`src-tauri/src/platform/traits.rs`](../platform/traits.rs.md), [`src-tauri/src/scripts/mod.rs`](../scripts/mod.rs.md), [`src-tauri/src/scripts/types.rs`](../scripts/types.rs.md), [`src-tauri/src/system/mod.rs`](../system/mod.rs.md), [`src-tauri/src/terminal/aliases.rs`](aliases.rs.md), [`src-tauri/src/terminal/current_dir.rs`](current_dir.rs.md), [`src-tauri/src/terminal/handoff.rs`](handoff.rs.md), [`src-tauri/src/terminal/powershell.rs`](powershell.rs.md), [`src-tauri/src/terminal/pty.rs`](pty.rs.md), [`src-tauri/src/terminal/semantic_zones.rs`](semantic_zones.rs.md), [`src-tauri/src/terminal/session_files.rs`](session_files.rs.md), [`src-tauri/src/terminal/stream.rs`](stream.rs.md)

**Lo usan:** [`src-tauri/src/app/commands.rs`](../app/commands.rs.md), [`src-tauri/src/app/external_open.rs`](../app/external_open.rs.md), [`src-tauri/src/app/panel_commands.rs`](../app/panel_commands.rs.md), [`src-tauri/src/app/state.rs`](../app/state.rs.md)

## Lo que garantizan sus pruebas

23 pruebas de Rust en este archivo (`cargo test`). Cada nombre es la regla que comprueba:

- Solo el cierre forzado de la vm de wsl se reintenta y una vez
- Nsudo empieza en la carpeta del usuario
- La pista de cursor sigue el repintado de conpty
- Un aviso tras el banner se corrige alineando xterm con conpty
- Transporte sin inicializador reutiliza el viewport si la pestana ya esta lista
- La medida del frontend no se pisa con la geometria de nacimiento
- Solo una pestana wsl sin comprobar dispara la nueva deteccion
- El tamano se rechaza fuera de rango
- Un programa a pantalla completa recibe el ancho visible
- Las ia y python en windows heredan el ancho visible
- La sonda de cursor inicial se consume sin borrar el resto
- El clear de entorno deja el cursor donde la pty nueva cree que esta
- Una salida normal no se confunde con la sonda de cursor
- La sonda de atributos con parametro cero tambien se consume
- Un repl tambien consume las sondas de arranque
- La consulta de atributos recibe la misma respuesta que xterm
- Los alias manuales se validan acotan y no se duplican
- La cola de salida descarta lo mas antiguo
- Una pestana nueva no esta lista hasta que lo diga el frontend
- Un comando de panel se encola hasta que la shell esta lista
- Las filas del banner cuentan las continuaciones por ancho
- Un ancho desconocido usa el mismo respaldo que el banner
- El resumen solo expone lo que ve el frontend

## Textos traducidos

Usa 1 claves del catálogo (`src-tauri/locales/*.json`).

<details><summary>Ver las claves</summary>

`env.gsudoFailed`

</details>
