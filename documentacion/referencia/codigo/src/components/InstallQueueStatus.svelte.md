# `src/components/InstallQueueStatus.svelte`

[Documentación](../../../../README.md) › [Referencia del código](../../README.md) › `src/components/InstallQueueStatus.svelte`

**Qué es** (del [mapa del código](../../../../arquitectura/mapa-del-codigo/README.md)): Lo que se está instalando de esa cola, con «Ver la pestaña», «Saltar este» y «Parar la cola», el resumen final y la pregunta al cerrar a medias: en Ajustes y en el aviso de la ventana.

**Lo que dice el propio archivo:**

> Cómo va la cola de instalaciones: qué se instala, cuánto falta, qué no se
> pudo y qué espera a que Windows reinicie. En Ajustes (perfiles) y en el
> aviso de la ventana.

*Svelte 5 · 157 líneas*

## Relaciones

**Usa:** [`src/lib/api.ts`](../lib/api.ts.md), [`src/lib/appState.svelte.ts`](../lib/appState.svelte.ts.md), [`src/lib/install-queue.svelte.ts`](../lib/install-queue.svelte.ts.md)

**Lo usan:** [`src/App.svelte`](../App.svelte.md)

## Textos traducidos

Usa 14 claves del catálogo (`src-tauri/locales/*.json`).

<details><summary>Ver las claves</summary>

`common.close` · `profile.stop` · `queue.allDone` · `queue.closeAnyway` · `queue.closeAsk` · `queue.closeStay` · `queue.installing` · `queue.ownTab` · `queue.progress` · `queue.restart` · `queue.retry` · `queue.show` · `queue.skip` · `queue.someDone`

</details>
