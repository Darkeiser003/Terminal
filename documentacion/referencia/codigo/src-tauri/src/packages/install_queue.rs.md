# `src-tauri/src/packages/install_queue.rs`

[Documentación](../../../../../README.md) › [Referencia del código](../../../README.md) › `src-tauri/src/packages/install_queue.rs`

**Qué es** (del [mapa del código](../../../../../arquitectura/mapa-del-codigo/README.md)): La cola de lo marcado en el instalador o lo que falta de un perfil: en qué orden (`queue_plan`), qué hacer con cada elemento (también los de WSL y su reinicio), su pestaña reservada y la pregunta al cerrar a medias (`confirm_close`).

**Lo que dice el propio archivo:**

> La cola que instala, uno tras otro y a la vista, lo que se marcó en el
> instalador o lo que falta de un perfil. El orden y los avisos los lleva la
> ventana (`install-queue.svelte.ts`); aquí se decide qué se lanza.
>
> Corre en una pestaña propia y reservada (`TabManager::reserve`): lo que el
> usuario teclee en las demás no se mezcla con los instaladores, y en la suya
> solo entra Ctrl+C. Ninguna acción hace preguntas ni espera un Intro.

*Rust · 513 líneas*

## Comandos IPC

Lo que la ventana puede pedirle a este archivo con `invoke`, y desde dónde se pide.

| Comando | Parámetros | Lo llama `api.ts` | Desde | Qué hace |
|---|---|---|---|---|
| `install_queue_cut` | `tab_id: String` | `cutInstallQueue` | [`src/lib/install-queue.svelte.ts`](../../../src/lib/install-queue.svelte.ts.md) | `install:queue-cut`. Ctrl+C no ha bastado para saltar el que se instala. |
| `install_queue_keep_open` | `—` | `keepInstallQueueOpen` | [`src/components/InstallQueueStatus.svelte`](../../../src/components/InstallQueueStatus.svelte.md), [`src/lib/appState.svelte.ts`](../../../src/lib/appState.svelte.ts.md) | `install:queue-keep-open`. El usuario prefiere no cerrar. |
| `install_queue_release` | `tab_id: String` | `releaseInstallQueue` | [`src/lib/install-queue.svelte.ts`](../../../src/lib/install-queue.svelte.ts.md) | `install:queue-release`. La cola ha acabado con su pestaña. |
| `install_queue_run` | `tab_id: Option<String>, action_id: String` | `runQueuedInstall` | [`src/lib/install-queue.svelte.ts`](../../../src/lib/install-queue.svelte.ts.md) | `install:queue-run`. Lanza un elemento de la cola en `tab_id`, la pestaña que ya usa la cola, o en una nueva. |

## Lo que expone

| Nombre | Tipo | Qué hace |
|---|---|---|
| `queue_plan` | función | Lo elegido, en el orden en que se puede instalar y con su nombre: los lenguajes antes que lo que se instala con ellos y WSL al final (la plataforma, las distribuciones y lo de dentro), porque puede pedir reiniciar Windows. Un programa de WSL va en cada distribución elegida. |
| `confirm_close` | función | Cerrar la ventana corta lo que se está instalando: antes se pregunta. |

## Ajustes que lee

Cada uno está explicado, con su valor de fábrica, en [todos los ajustes](../../../../../uso/configuracion/todos-los-ajustes-con-su-tipo-y-su-valor-de-fabrica.md).

`closeWarning`

## Relaciones

**Usa:** [`src-tauri/src/app/state.rs`](../app/state.rs.md), [`src-tauri/src/config/i18n.rs`](../config/i18n.rs.md), [`src-tauri/src/config/preferences.rs`](../config/preferences.rs.md), [`src-tauri/src/config/store_adopt.rs`](../config/store_adopt.rs.md), [`src-tauri/src/environments/wsl.rs`](../environments/wsl.rs.md), [`src-tauri/src/packages/actions.rs`](actions.rs.md)

**Lo usan:** [`src-tauri/src/app/commands.rs`](../app/commands.rs.md)

## Lo que garantizan sus pruebas

6 pruebas de Rust en este archivo (`cargo test`). Cada nombre es la regla que comprueba:

- Lo de wsl va al final y en cada distribucion elegida
- Una cola a medias sigue por donde iba
- Los lenguajes van antes que lo que se instala con ellos
- Wsl se activa y espera al reinicio sin volver a pedirlo
- La distribucion se instala sin abrirla ni preguntar el usuario
- Los programas de wsl van en su distribucion y dicen si no pueden

## Textos traducidos

Usa 6 claves del catálogo (`src-tauri/locales/*.json`).

<details><summary>Ver las claves</summary>

`action.wsl-install-base.label` · `error.actionGone` · `error.noShell` · `error.wslDistroGone` · `error.wslNoDistro` · `error.wslToolGone`

</details>
