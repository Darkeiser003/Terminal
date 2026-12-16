# `src-tauri/src/app/commands.rs`

[Documentación](../../../../../README.md) › [Referencia del código](../../../README.md) › `src-tauri/src/app/commands.rs`

**Qué es** (del [mapa del código](../../../../../arquitectura/mapa-del-codigo/README.md)): IPC de pestañas, PTY, entorno, ajustes, perfil, información y telemetría.

**Lo que dice el propio archivo:**

> Los comandos que el frontend puede invocar.
>
> Sustituyen a los canales `ipcMain.handle` / `ipcMain.on` de la versión
> Electron. La correspondencia es uno a uno y está anotada en cada comando,
> para poder cotejarlos con `electron/preload.js` mientras dure la migración.

*Rust · 1203 líneas*

## Comandos IPC

Lo que la ventana puede pedirle a este archivo con `invoke`, y desde dónde se pide.

| Comando | Parámetros | Lo llama `api.ts` | Desde | Qué hace |
|---|---|---|---|---|
| `app_info` | `—` | `getAppInfo` | [`src/lib/appState.svelte.ts`](../../../src/lib/appState.svelte.ts.md) | Datos de identidad que el frontend pinta en el título y el panel de ajustes. |
| `env_list` | `tab_id: Option<String>` | `listEnvironments` | [`src/lib/appState.svelte.ts`](../../../src/lib/appState.svelte.ts.md) | `env:list`. Devuelve inmediatamente lo detectado hasta ahora. La detección completa empieza desde `tabs:ready`, cuando la primera terminal ya puede pintar, y su resultado llega después por `envs-updated`. |
| `env_refresh` | `tab_id: Option<String>` | `refreshEnvironments` | [`src/lib/appState.svelte.ts`](../../../src/lib/appState.svelte.ts.md) | `env:refresh` |
| `env_switch` | `tab_id: String, env_id: String` | `switchEnvironment` | [`src/lib/appState.svelte.ts`](../../../src/lib/appState.svelte.ts.md) | `env:switch`: reemplaza la shell de una pestaña sin cerrarla. |
| `frontend_ready` | `tab_id: String` | — | — | Confirma que el JavaScript cargó, creó un xterm y completó su primer IPC. La creación del PTY puede seguir en segundo plano en el uso normal; los smokes de release reintentan mientras llega la sesión y solo aceptan true cuando hay PTY y la ventana principal se pudo mostrar. |
| `frontend_reveal` | `—` | `revealWindow` | [`src/App.svelte`](../../../src/App.svelte.md), [`src/components/TerminalPane.svelte`](../../../src/components/TerminalPane.svelte.md) | Muestra la ventana cuando el xterm ya está montado, antes de que la PTY termine de arrancar. También sirve para revelar un error de carga inicial. |
| `internal_command_parse` | `line: String` | `parseInternalCommand` | [`src/App.svelte`](../../../src/App.svelte.md), [`src/components/TerminalPane.svelte`](../../../src/components/TerminalPane.svelte.md) |  |
| `log_frontend_error` | `payload: Value` | `reportFrontendError` | [`src/App.svelte`](../../../src/App.svelte.md) | `log:renderer-error`: los errores del frontend acaban en el mismo archivo que los del backend, que es donde se mira cuando algo falla. |
| `log_frontend_performance` | `payload: FrontendPerformancePayload` | — | — | `log:frontend-performance`: une las métricas del navegador al mismo `main.log` que usa el backend. Se descartan nombres imposibles o tiempos no finitos para que un WebView corrupto no genere líneas inanalizables. |
| `profile_export` | `path: String` | `exportProfile` | [`src/components/SettingsPanel.svelte`](../../../src/components/SettingsPanel.svelte.md) | Exporta preferencias saneadas como perfil JSON o como script reproducible. Los scripts informan explícitamente de lo que incluyen y excluyen: no se convierten en instaladores silenciosos ni transportan credenciales. |
| `profile_import` | `path: String` | `importProfile` | [`src/components/SettingsPanel.svelte`](../../../src/components/SettingsPanel.svelte.md) |  |
| `profile_save_now` | `—` | `saveProfileNow` | [`src/App.svelte`](../../../src/App.svelte.md), [`src/components/SettingsPanel.svelte`](../../../src/components/SettingsPanel.svelte.md), [`src/components/SettingsResetDialog.svelte`](../../../src/components/SettingsResetDialog.svelte.md) | «Guardar un perfil ahora» (la sugerencia, el diálogo de restablecer y Ajustes): lo mismo que «Exportar perfil», en la carpeta de los perfiles y sin preguntar dónde. |
| `profile_status` | `—` | `profileStatus` | [`src/App.svelte`](../../../src/App.svelte.md), [`src/components/SettingsPanel.svelte`](../../../src/components/SettingsPanel.svelte.md), [`src/components/SettingsResetDialog.svelte`](../../../src/components/SettingsResetDialog.svelte.md) |  |
| `profile_update` | `path: String` | `updateProfile` | [`src/App.svelte`](../../../src/App.svelte.md) | «Guardar en el perfil actual» del aviso de ajustes cambiados (21-11): reescribe un perfil que ya existe en la carpeta de los perfiles. Solo acepta uno de esa carpeta: el frontend no puede hacer escribir en cualquier ruta. |
| `pty_input` | `tab_id: String, data: String` | `sendInput` | [`src/components/TerminalPane.svelte`](../../../src/components/TerminalPane.svelte.md) | `pty-input` |
| `pty_print_banner` | `tab_id: String` | `printBanner` | [`src/components/SettingsPanel.svelte`](../../../src/components/SettingsPanel.svelte.md), [`src/components/TerminalPane.svelte`](../../../src/components/TerminalPane.svelte.md) |  |
| `pty_resize` | `tab_id: String, cols: i64, rows: i64, exact: Option<bool>` | `resize` | [`src/components/TerminalPane.svelte`](../../../src/components/TerminalPane.svelte.md) | `pty-resize` |
| `settings_get` | `—` | `getPreferences` | [`src/lib/appState.svelte.ts`](../../../src/lib/appState.svelte.ts.md) | `settings:get` |
| `settings_reset` | `keys: Option<Vec<String>>` | `resetPreferences` | [`src/lib/appState.svelte.ts`](../../../src/lib/appState.svelte.ts.md) | `settings:reset`. Con `keys`, solo esas preferencias (el diálogo de «Restablecer» deja elegir apartados: 13-11, restablecer todo sin avisar devolvió la carpeta propia a la de fábrica y rompió aider, llm e IPython). |
| `settings_save` | `incoming: Value` | `savePreferences` | [`src/lib/appState.svelte.ts`](../../../src/lib/appState.svelte.ts.md) | `settings:save`. Lo que llegue se valida antes de guardarlo: el frontend no puede escribir valores fuera de rango ni claves desconocidas. |
| `tabs_activate` | `tab_id: String` | `activateTab` | [`src/lib/appState.svelte.ts`](../../../src/lib/appState.svelte.ts.md) | `tabs:activate` |
| `tabs_close` | `tab_id: String` | `closeTab` | [`src/lib/appState.svelte.ts`](../../../src/lib/appState.svelte.ts.md) | `tabs:close` |
| `tabs_create` | `env_id: Option<String>, pane_count: Option<i64>` | `createTab` | [`src/lib/appState.svelte.ts`](../../../src/lib/appState.svelte.ts.md) | `tabs:create`. `env_id` vacío = el entorno por defecto. |
| `tabs_list` | `—` | `listTabs` | [`src/lib/appState.svelte.ts`](../../../src/lib/appState.svelte.ts.md) | `tabs:list` |
| `tabs_ready` | `tab_id: String` | `markTabReady` | [`src/components/TerminalPane.svelte`](../../../src/components/TerminalPane.svelte.md) | `tabs:ready` |

## Lo que expone

| Nombre | Tipo | Qué hace |
|---|---|---|
| `EnvironmentList` | estructura | — |
| `PreferencesPayload` | estructura | — |
| `ProfileTransferResult` | estructura | — |
| `import_profile_file` | función | Importa un perfil antes de crear la ventana. Lo usa tanto el comando de la interfaz como el script portable, de modo que ambos caminos tienen exactamente la misma validación y no hay una segunda lógica de instalación. |
| `profile_import_argument` | función | Busca la opción usada por los scripts portables. Se mantiene aquí, junto a la validación del perfil, para que una versión futura pueda ampliar el protocolo sin que cada instalador tenga que conocer rutas internas. |
| `profiles_dir` | función | La carpeta de los perfiles portables (17-11, Romen: «adecuar y centralizar dicha ruta»): `perfiles` dentro de la subcarpeta de configuración de la carpeta propia (`<carpeta propia>\configuracion\perfiles`). Es la misma para la sugerencia, «Exportar perfil» e «Importar perfil», el diálogo de restablecer y el desinstalador, que la conserva siempre: la configuración es de lo que «Borrar la carpeta propia» nunca borra (`first_run::always_kept`) y «Borrar los datos» no toca la carpeta propia. |
| `profiles_in` | función | Los perfiles que hay en `dir`, del más nuevo al más viejo. |
| `ProfileEntry` | estructura | — |
| `ProfileStatus` | estructura | — |
| `auto_profile_name` | función | El perfil que WTerminal mantiene solo con los ajustes de cada momento (16-12, Romen: «que cada vez que cambies tus ajustes los mantenga en un perfil de forma automática… y la app siempre tiene una copia con su config más reciente»): uno solo, con nombre fijo, en la carpeta de los perfiles. Los que guarda el usuario quedan aparte y el aviso de «guardar en el perfil» no lo cuenta (`ProfileEntry::auto`). |
| `schedule_auto_profile` | función | Tras guardar ajustes: si `profileAutoSave` está encendido y hay algo propio que guardar, reescribe el perfil automático (en segundo plano). |
| `AppInfo` | estructura | — |
| `CollaboratorCredit` | estructura | — |
| `FrontendPerformancePayload` | estructura | Una métrica que nace en el WebView, con el reloj monotónico del navegador. `sinceStartMs` permite reconstruir el camino visible desde el arranque y `durationMs` mide una operación concreta sin depender de la hora del sistema. |

## Eventos

- `env-changed`

## Ajustes que lee

Cada uno está explicado, con su valor de fábrica, en [todos los ajustes](../../../../../uso/configuracion/todos-los-ajustes-con-su-tipo-y-su-valor-de-fabrica.md).

`language`, `profileAutoSave`, `startMaximized`, `toolchainStoreDir`

## Relaciones

**Usa:** [`src-tauri/src/app/state.rs`](state.rs.md), [`src-tauri/src/config/identity.rs`](../config/identity.rs.md), [`src-tauri/src/config/plugins.rs`](../config/plugins.rs.md), [`src-tauri/src/config/preferences.rs`](../config/preferences.rs.md), [`src-tauri/src/config/toolchain_store.rs`](../config/toolchain_store.rs.md), [`src-tauri/src/environments/ai.rs`](../environments/ai.rs.md), [`src-tauri/src/environments/ai_keys.rs`](../environments/ai_keys.rs.md), [`src-tauri/src/environments/mod.rs`](../environments/mod.rs.md), [`src-tauri/src/platform/mod.rs`](../platform/mod.rs.md), [`src-tauri/src/projects/github.rs`](../projects/github.rs.md), [`src-tauri/src/terminal/internal_commands.rs`](../terminal/internal_commands.rs.md), [`src-tauri/src/terminal/tabs.rs`](../terminal/tabs.rs.md)

**Lo usan:** [`src-tauri/src/platform/first_run.rs`](../platform/first_run.rs.md)

## Lo que garantizan sus pruebas

8 pruebas de Rust en este archivo (`cargo test`). Cada nombre es la regla que comprueba:

- El perfil automatico se distingue de los del usuario
- Solo se reescribe un perfil de su carpeta
- Restablecer solo toca lo elegido y sin eleccion todo
- El perfil se puede extraer de los dos scripts
- El retraso de guardar ajustes solo existe en e2e
- Los perfiles json siguen siendo validos
- Lo que la app escribe sola no cuenta como ajuste propio
- Un perfil guardado sin dialogo no pisa otro del mismo dia
