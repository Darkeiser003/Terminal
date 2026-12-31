# `src/lib/install-queue.svelte.ts`

[Documentación](../../../../README.md) › [Referencia del código](../../README.md) › `src/lib/install-queue.svelte.ts`

**Qué es** (del [mapa del código](../../../../arquitectura/mapa-del-codigo/README.md)): La cola de instalaciones: lanza los programas de uno en uno en su pestaña reservada, pasa al siguiente con `INSTALL_FINISHED_EVENT`, guarda a cada paso lo que falta y apunta lo que falla para reintentarlo. La usan `ProfileImport` y, con lo marcado en el instalador, `App.svelte`.

**Lo que dice el propio archivo:**

> La cola de instalaciones: lanza los programas de uno en uno, esperando a que
> termine cada uno (`INSTALL_FINISHED_EVENT`). La comparten los marcados en el
> instalador (`App`) y los de un perfil (`ProfileImport`), y sigue aunque se
> cierren los Ajustes. Corren en una pestaña propia, en la que no entra lo que
> se teclee (`install_queue.rs`): nada se mezcla con lo que haga el usuario.

*TypeScript · 166 líneas*

## Lo que expone

| Nombre | Tipo | Qué hace |
|---|---|---|
| `QueuedProgram` | interfaz | — |
| `FailedProgram` | interfaz | — |
| `installQueue` | constante | — |

## Relaciones

**Usa:** [`src/lib/api.ts`](api.ts.md), [`src/lib/appState.svelte.ts`](appState.svelte.ts.md), [`src/lib/types.ts`](types.ts.md)

**Lo usan:** [`src/App.svelte`](../App.svelte.md), [`src/components/InstallQueueStatus.svelte`](../components/InstallQueueStatus.svelte.md), [`src/components/ProfileImport.svelte`](../components/ProfileImport.svelte.md), [`src/components/TerminalPane.svelte`](../components/TerminalPane.svelte.md)

## Textos traducidos

Usa 5 claves del catálogo (`src-tauri/locales/*.json`).

<details><summary>Ver las claves</summary>

`deps.actionFailed` · `queue.failed` · `queue.skipped` · `queue.stopped` · `queue.tabClosed`

</details>
