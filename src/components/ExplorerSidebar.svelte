<script lang="ts">
    // Explorador de archivos lateral.
    //
    // Port del `<aside id="explorer">` de `electron/renderer`. Es una barra
    // lateral y no un panel desplegable como los otros cuatro: un explorador
    // que se cierra al pulsar en la terminal no sirve para nada — la gracia es
    // tenerlo a la vista mientras se trabaja.
    //
    // El backend no acepta rutas sueltas: solo se puede actuar sobre entradas
    // directas de la carpeta que él está enseñando para esta pestaña. Por eso
    // aquí no se compone ninguna ruta: se manda la que vino en el listado.

    import * as api from '../lib/api';
    import { app } from '../lib/appState.svelte';
    import BarItems from './BarItems.svelte';
    import { partLabel } from '../lib/skin-labels';
    import { keepInside } from '../lib/keep-inside';
    import ControlFace from './ControlFace.svelte';
    import MenuItems from './MenuItems.svelte';
    import { compareLocalized } from '../lib/localization';
    import type { ExplorerEntry, Listing, ManagerChoices } from '../lib/types';

    let listing = $state<Listing | null>(null);
    let loading = $state(false);
    let status = $state('');
    let statusError = $state(false);
    /** Formulario de creación abierto, y para qué. */
    let creating = $state<'file' | 'directory' | null>(null);
    let newName = $state('');
    /** La entrada que se está renombrando, y su nombre nuevo. */
    let renaming = $state('');
    let renameTo = $state('');
    /** Confirmación de envío a la papelera: borrar sin preguntar en un
     *  explorador es demasiado fácil de hacer sin querer. */
    let confirming = $state<ExplorerEntry | null>(null);
    /** Menú contextual de la lista. */
    let menu = $state<{ x: number; y: number; entry: ExplorerEntry | null } | null>(null);
    /** Gestores con los que abrir una carpeta, cuando el sistema no supo
     *  hacerlo solo. El backend los devuelve en `choices` y hasta ahora nadie
     *  los enseñaba: el botón parecía roto en un Windows sin gestor asociado. */
    let managers = $state<{ choices: ManagerChoices; target?: string } | null>(null);
    /** Hay algo copiado o cortado. El portapapeles vive en el backend, así que
     *  esto solo se sabe por haber hecho la acción: sirve para no ofrecer un
     *  «Pegar» que solo puede fallar. */
    let clipped = $state(false);
    /** Número de la última lectura: evita que un `cd` rápido sea sobrescrito
     *  por una respuesta anterior del sistema de archivos. */
    let listingRequest = 0;
    /** Mostrar el explorador y enfocar la terminal pueden ocurrir en la misma
     *  trama. Agrupar esas peticiones evita una carrera en la que cada lectura
     *  invalida la anterior antes de que alguna llegue a pintar su ruta. */
    let followInFlight: Promise<void> | null = null;
    let pendingFollowTabId: string | null = null;

    /** Se recarga al cambiar de pestaña y vuelve a la carpeta real de la shell.
     *  Una navegación manual sigue siendo posible; el botón «Seguir» y el foco
     *  de la terminal recuperan este modo sin obligar a cambiar de panel. */
    $effect(() => {
        const tabId = app.activeTabId;
        if (!app.explorerVisible || !tabId) return;
        void follow(tabId);
    });

    /** El prompt puede revelar un `cd` sin que cambie la pestaña. Escuchar este
     *  evento evita que el explorador se quede mostrando la carpeta anterior. */
    $effect(() => {
        if (!app.explorerVisible) return;
        let disposed = false;
        const unlisten = api.onCurrentDirectoryChanged((event) => {
            if (disposed || event.tabId !== app.activeTabId) return;
            void follow(event.tabId);
        });
        const onTerminalFocused = (event: Event) => {
            const tabId = (event as CustomEvent<{ tabId?: string }>).detail?.tabId;
            if (tabId && tabId === app.activeTabId) void follow(tabId);
        };
        const onExplorerFollow = (event: Event) => {
            const tabId = (event as CustomEvent<{ tabId?: string }>).detail?.tabId;
            if (tabId && tabId === app.activeTabId) void follow(tabId);
        };
        const onExplorerCd = (event: Event) => {
            const tabId = (event as CustomEvent<{ tabId?: string }>).detail?.tabId;
            if (tabId && tabId === app.activeTabId) void act(() => api.cdToExplorerDir(tabId));
        };
        window.addEventListener('winslim:terminal-focused', onTerminalFocused);
        window.addEventListener('winslim:explorer-follow', onExplorerFollow);
        window.addEventListener('winslim:explorer-cd', onExplorerCd);
        return () => {
            disposed = true;
            window.removeEventListener('winslim:terminal-focused', onTerminalFocused);
            window.removeEventListener('winslim:explorer-follow', onExplorerFollow);
            window.removeEventListener('winslim:explorer-cd', onExplorerCd);
            void unlisten.then((stop) => stop());
        };
    });

    async function load(tabId: string, dir?: string): Promise<void> {
        const request = ++listingRequest;
        loading = true;
        statusError = false;
        try {
            const next = await api.listDirectory(tabId, dir);
            if (app.activeTabId !== tabId || request !== listingRequest) return;
            listing = next;
            if (next.error) {
                statusError = true;
                status = next.error;
            } else {
                status = '';
            }
        } catch (cause) {
            if (app.activeTabId !== tabId || request !== listingRequest) return;
            statusError = true;
            status = String(cause);
        } finally {
            if (request === listingRequest) loading = false;
        }
    }

    async function followOnce(tabId: string): Promise<void> {
        const request = ++listingRequest;
        loading = true;
        statusError = false;
        try {
            const next = await api.followTab(tabId);
            // Una respuesta vieja no debe devolver el explorador a la ruta de
            // otra pestaña ni ocultar un `cd` posterior si el usuario cambia
            // de foco mientras se lista.
            if (app.activeTabId !== tabId || request !== listingRequest) return;
            listing = next;
            if (next.error) {
                statusError = true;
                status = next.error;
            } else {
                status = '';
            }
        } catch (cause) {
            if (app.activeTabId !== tabId || request !== listingRequest) return;
            statusError = true;
            status = String(cause);
        } finally {
            if (request === listingRequest) loading = false;
        }
    }

    function follow(tabId: string): Promise<void> {
        pendingFollowTabId = tabId;
        if (followInFlight) return followInFlight;

        followInFlight = (async () => {
            while (pendingFollowTabId) {
                const nextTabId = pendingFollowTabId;
                pendingFollowTabId = null;
                await followOnce(nextTabId);
            }
        })().finally(() => {
            followInFlight = null;
        });
        return followInFlight;
    }

    async function act<T extends { ok: boolean; error?: string }>(
        accion: () => Promise<T>
    ): Promise<T | null> {
        statusError = false;
        try {
            const result = await accion();
            if (!result.ok) {
                statusError = true;
                status = result.error ?? app.t('explorer.failed', 'Error en el explorador de archivos.');
                return null;
            }
            if (app.activeTabId) await load(app.activeTabId, listing?.dir);
            return result;
        } catch (cause) {
            statusError = true;
            status = String(cause);
            return null;
        }
    }

    /** Carpetas primero y luego archivos, cada grupo alfabético. Es el orden de
     *  cualquier explorador, y el que permite bajar por el árbol sin buscar. */
    const entries = $derived(
        [...(listing?.entries ?? [])].sort((a, b) => {
            if (a.kind !== b.kind) return a.kind === 'directory' ? -1 : 1;
            return compareLocalized(a.name, b.name, app.catalog.language);
        })
    );

    function formatBytes(bytes: number): string {
        const kb = bytes / 1024;
        if (kb < 1) return `${bytes} B`;
        if (kb < 1024) return `${Math.round(kb)} KB`;
        const mb = kb / 1024;
        if (mb < 1024) return `${mb.toFixed(1)} MB`;
        return `${(mb / 1024).toFixed(1)} GB`;
    }

    /** Lo medido con «Calcular tamaño», por ruta, de la carpeta que se ve. */
    let folderSizes = $state<Record<string, string>>({});
    // Solo al cambiar de carpeta: volver a listar la misma no los borra.
    const listedDir = $derived(listing?.dir ?? '');
    $effect(() => {
        listedDir;
        folderSizes = {};
    });

    function size(entry: ExplorerEntry): string {
        if (entry.kind === 'directory') return folderSizes[entry.path] ?? '';
        return formatBytes(entry.size);
    }

    /** Recorre la carpeta en el backend, sin seguir enlaces ni uniones. Con
     *  el tope de tiempo o de entradas sale «≥»: es un mínimo. */
    async function measure(entry: ExplorerEntry): Promise<void> {
        const tabId = app.activeTabId;
        if (!tabId) return;
        folderSizes = { ...folderSizes, [entry.path]: '…' };
        const result = await api.folderSize(tabId, entry.path).catch(() => null);
        if (!result) {
            const { [entry.path]: _failed, ...rest } = folderSizes;
            folderSizes = rest;
            statusError = true;
            status = app.t('explorer.sizeFailed', 'No se pudo medir esa carpeta.');
            return;
        }
        const text = `${result.truncated ? '≥ ' : ''}${formatBytes(result.bytes)}`;
        folderSizes = { ...folderSizes, [entry.path]: text };
        statusError = false;
        status = app
            .t('explorer.sizeResult', '«{name}»: {size} en {files} archivos')
            .replace('{name}', entry.name)
            .replace('{size}', text)
            .replace('{files}', result.files.toLocaleString(app.catalog.language));
    }

    function openEntry(entry: ExplorerEntry): void {
        const tabId = app.activeTabId;
        if (!tabId) return;
        if (entry.kind === 'directory') void load(tabId, entry.path);
        else void act(() => api.openEntry(tabId, entry.path));
    }

    /** Entrar en una carpeta con un solo clic. Los archivos siguen pidiendo dos:
     *  entrar en una carpeta se deshace con el botón de subir, pero abrir un
     *  archivo lanza la aplicación del sistema, y eso no debe pasar por rozar la
     *  lista con el ratón. */
    function clickEntry(entry: ExplorerEntry): void {
        if (entry.kind === 'directory') openEntry(entry);
    }

    /** El doble clic solo abre archivos. En una carpeta no hace nada porque el
     *  primer clic ya ha entrado y la lista es otra: el segundo caería sobre la
     *  entrada que haya quedado debajo del ratón y bajaría dos niveles de
     *  golpe. */
    function doubleClickEntry(entry: ExplorerEntry): void {
        if (entry.kind !== 'directory') openEntry(entry);
    }

    /** Cierra el menú contextual y ejecuta la acción sobre la entrada que lo
     *  abrió.
     *
     *  El orden importa y no es cosmético: `{@const entry = menu.entry}` se
     *  compila a un derivado de `menu`, así que un manejador que hiciera
     *  `menu = null` y LUEGO leyera `entry` provocaba que el derivado se
     *  recalculara sobre `null` y reventara con «Cannot read properties of
     *  null». Aquí la entrada se copia del estado antes de cerrar, y lo que
     *  recibe la acción ya no depende de `menu`. */
    function fromMenu(action: (entry: ExplorerEntry) => void): void {
        const entry = menu?.entry;
        menu = null;
        if (entry) action(entry);
    }

    /** Lo que hace cada opción del menú (`theme-parts.json` › `explorer-menu`). */
    const MENU_ACTIONS: Record<string, () => void> = {
        'entry-open': () => fromMenu(openEntry),
        'entry-system': () => fromMenu((target) => void openFolderInSystem(target.path)),
        'entry-size': () => fromMenu((target) => void measure(target)),
        'entry-rename': () => fromMenu((target) => { renaming = target.path; renameTo = target.name; }),
        'entry-copy': () => fromMenu((target) => void clip(target, 'copy')),
        'entry-cut': () => fromMenu((target) => void clip(target, 'cut')),
        'entry-trash': () => fromMenu((target) => (confirming = target)),
        'entry-paste': () => void pasteHere(),
    };

    async function pasteHere(): Promise<void> {
        menu = null;
        if (!app.activeTabId) return;
        const result = await act(() => api.pasteEntry(app.activeTabId!));
        // Lo cortado se pega una sola vez: el backend lo suelta al pegar.
        if (result) clipped = false;
    }

    /** Copia o corta. El portapapeles lo guarda el backend; aquí solo se
     *  recuerda que hay algo, para poder ofrecer «Pegar». */
    async function clip(entry: ExplorerEntry, mode: 'copy' | 'cut'): Promise<void> {
        const tabId = app.activeTabId;
        if (!tabId) return;
        clipped = (await act(() => api.clipEntry(tabId, entry.path, mode))) !== null;
    }

    /** Abre una carpeta en el gestor de archivos del sistema. Sin `itemPath` es
     *  la que el explorador está enseñando. */
    async function openFolderInSystem(itemPath?: string): Promise<void> {
        const tabId = app.activeTabId;
        if (!tabId) return;
        statusError = false;
        managers = null;
        const result = await api.openDirectory(tabId, itemPath);
        if (result.ok) return;
        if (result.choices) {
            managers = { choices: result.choices, target: itemPath };
            return;
        }
        statusError = true;
        status =
            result.error ??
            app
                .t('explorer.errorOpenFolder', 'No se pudo abrir la carpeta {path}.')
                .replace('{path}', itemPath ?? listing?.dir ?? '');
    }

    /** El gestor llega por identificador de la tabla del backend, nunca por
     *  ruta a un ejecutable. `remember` lo deja como preferido. */
    async function openWith(managerId: string, remember: boolean): Promise<void> {
        const tabId = app.activeTabId;
        if (!tabId) return;
        const target = managers?.target;
        managers = null;
        const result = await api.openDirectoryWith(tabId, managerId, target, remember);
        if (!result.ok) {
            statusError = true;
            status =
                result.error ??
                app
                    .t('explorer.errorOpenFolder', 'No se pudo abrir la carpeta {path}.')
                    .replace('{path}', target ?? listing?.dir ?? '');
        }
    }
</script>

<!-- Antes que la terminal: con el menú abierto, Escape es suyo. -->
<svelte:window onkeydowncapture={(event) => {
    if (!menu || event.key !== 'Escape') return;
    event.preventDefault();
    event.stopPropagation();
    menu = null;
}} />

<!-- Cada botón con su nombre de `theme-parts.json`: el orden lo pone BarItems. -->
{#snippet control(id: string)}
    {#if id === 'explorer-up'}
            <button
                type="button"
            data-control={id}
                title={app.t('explorer.up', 'Subir un directorio')}
                disabled={!listing?.parent}
                onclick={() => app.activeTabId && listing?.parent && load(app.activeTabId, listing.parent)}
            ><ControlFace {id} label={app.t('explorer.up', 'Subir un directorio')}>{#snippet icon()}<span class="face-icon">↑</span>{/snippet}</ControlFace></button>
    {:else if id === 'explorer-follow'}
            <button
                type="button"
            data-control={id}
                aria-label={app.t('explorer.follow', 'Seguir la ruta de la terminal')}
                data-testid="explorer-follow"
                title={app.t('explorer.follow', 'Seguir la ruta de la terminal')}
                onclick={async () => {
                    if (!app.activeTabId) return;
                    await follow(app.activeTabId);
                }}
            ><ControlFace {id} label={app.t('explorer.follow', 'Seguir la ruta de la terminal')}>{#snippet icon()}<span class="face-icon">⌖</span>{/snippet}</ControlFace></button>
    {:else if id === 'explorer-refresh'}
            <button
                type="button"
            data-control={id}
                title={app.t('explorer.refresh', 'Volver a leer la carpeta')}
                onclick={() => app.activeTabId && load(app.activeTabId, listing?.dir)}
            ><ControlFace {id} label={app.t('explorer.refresh', 'Volver a leer la carpeta')}>{#snippet icon()}<span class="face-icon">⟳</span>{/snippet}</ControlFace></button>
    {:else if id === 'explorer-cd'}
            <button
                type="button"
            data-control={id}
                title={app.t('explorer.cd', 'Llevar la terminal a esta carpeta')}
                onclick={() => app.activeTabId && act(() => api.cdToExplorerDir(app.activeTabId!))}
            ><ControlFace {id} label={app.t('explorer.cd', 'Llevar la terminal a esta carpeta')}>{#snippet icon()}<span class="face-icon">cd</span>{/snippet}</ControlFace></button>
    {:else if id === 'explorer-close'}
            <button
                type="button"
            data-control={id}
                class="close"
                title={app.t('explorer.hide', 'Ocultar el explorador ({shortcutToggleExplorer})')}
                onclick={() => (app.explorerVisible = false)}
            ><ControlFace {id} label={app.t('common.close', 'Cerrar')}>{#snippet icon()}<span class="face-icon">✕</span>{/snippet}</ControlFace></button>
    {:else if id === 'new-folder'}
            <button type="button"
            data-control={id} onclick={() => { creating = 'directory'; newName = ''; }}><ControlFace {id} label={app.t('explorer.addFolder', '+ Carpeta')} labelClass="shown" /></button>
    {:else if id === 'new-file'}
            <button type="button"
            data-control={id} onclick={() => { creating = 'file'; newName = ''; }}><ControlFace {id} label={app.t('explorer.addFile', '+ Archivo')} labelClass="shown" /></button>
    {:else if id === 'open-system'}
            <button
                type="button"
            data-control={id}
                class="glyph-button"
                title={app.t('explorer.openInSystem', 'Abrir en el explorador del sistema')}
                onclick={() => openFolderInSystem()}
            >
                <ControlFace {id} label={app.t('explorer.openInSystem', 'Abrir en el explorador del sistema')}>{#snippet icon()}<svg class="face-icon" viewBox="0 0 16 16" aria-hidden="true">
                    <path
                        d="M1.5 3.5h4l1.4 1.6h7.6v7.4H1.5z"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="1.3"
                        stroke-linejoin="round"
                    />
                    <path d="M9.5 8.5h3.5M11.3 6.8l1.7 1.7-1.7 1.7" fill="none" stroke="currentColor" stroke-width="1.3" />
                </svg>{/snippet}</ControlFace>
            </button>
    {/if}
{/snippet}

{#if app.explorerVisible}
    <aside class="explorer" data-part="explorer">
        <div class="toolbar" data-part="explorer-bar"><BarItems bar="explorer" {control} /></div>

        <div class="path" data-part="explorer-path" title={listing?.dir ?? ''}>{listing?.dir ?? ''}</div>

        <div class="actions" data-part="explorer-actions"><BarItems bar="explorer-actions" {control} /></div>

        {#if managers}
            <!-- El sistema no supo abrir la carpeta. En vez de un error seco, se
                 ofrece con qué abrirla; lo elegido se puede dejar como fijo, que
                 es lo que consulta el backend la próxima vez. -->
            <div class="inline managers">
                <span>
                    {app.t('explorer.chooseManager', 'Abrir la carpeta con:')}
                </span>
                {#each managers.choices.installed as manager (manager.id)}
                    <button type="button" onclick={() => openWith(manager.id, false)}>
                        {manager.app}
                    </button>
                    <button
                        type="button"
                        class="remember"
                        title={app.t('explorer.rememberManager', 'Usar siempre este gestor')}
                        onclick={() => openWith(manager.id, true)}
                    >★</button>
                {:else}
                    <span class="hint">
                        {managers.choices.installable.length
                            ? app
                                  .t(
                                      'explorer.noManager',
                                      'No hay ningún gestor de archivos instalado. Se puede instalar: {list}'
                                  )
                                  .replace(
                                      '{list}',
                                      managers.choices.installable.map((item) => item.app).join(', ')
                                  )
                            : app.t(
                                  'explorer.noManagerAtAll',
                                  'No hay ningún gestor de archivos disponible en este sistema.'
                              )}
                    </span>
                {/each}
                <button type="button" onclick={() => (managers = null)}>✕</button>
            </div>
        {/if}

        {#if creating}
            <form
                class="inline"
                onsubmit={async (event) => {
                    event.preventDefault();
                    if (!app.activeTabId || !newName.trim()) return;
                    await act(() => api.createEntry(app.activeTabId!, newName.trim(), creating!));
                    creating = null;
                }}
            >
                <!-- svelte-ignore a11y_autofocus -->
                <input type="text" bind:value={newName} autocomplete="off" spellcheck="false" autofocus />
                <button type="submit">{app.t('explorer.create', 'Crear')}</button>
                <button type="button" onclick={() => (creating = null)}>✕</button>
            </form>
        {/if}

        {#if confirming}
            <div class="inline confirm">
                <span>
                    {app
                        .t('explorer.confirmTrash', '¿Enviar «{name}» a la papelera?')
                        .replace('{name}', confirming.name)}
                </span>
                <button
                    type="button"
                    class="danger"
                    onclick={async () => {
                        if (app.activeTabId && confirming) {
                            await act(() => api.trashEntry(app.activeTabId!, confirming!.path));
                        }
                        confirming = null;
                    }}
                >{app.t('explorer.delete', 'Eliminar')}</button>
                <button type="button" onclick={() => (confirming = null)}>✕</button>
            </div>
        {/if}

        {#if status}
            <div class="status" class:error={statusError}>{status}</div>
        {/if}

        <div class="list">
            {#if loading}
                <div class="empty">{app.t('explorer.loading', 'Leyendo…')}</div>
            {:else}
                {#each entries as entry (entry.path)}
                    {#if renaming === entry.path}
                        <form
                            class="inline"
                            onsubmit={async (event) => {
                                event.preventDefault();
                                if (app.activeTabId && renameTo.trim()) {
                                    await act(() =>
                                        api.renameEntry(app.activeTabId!, entry.path, renameTo.trim())
                                    );
                                }
                                renaming = '';
                            }}
                        >
                            <!-- svelte-ignore a11y_autofocus -->
                            <input type="text" bind:value={renameTo} autocomplete="off" autofocus />
                            <button type="submit">✓</button>
                            <button type="button" onclick={() => (renaming = '')}>✕</button>
                        </form>
                    {:else}
                        <button
                            type="button"
                            class="entry"
                            data-part="explorer-item"
                            class:dir={entry.kind === 'directory'}
                            class:hidden-entry={entry.hidden}
                            title={entry.kind === 'directory'
                                ? app.t('explorer.enter', 'Entrar')
                                : app.t('explorer.openHint', 'Doble clic para abrir')}
                            onclick={() => clickEntry(entry)}
                            ondblclick={() => doubleClickEntry(entry)}
                            oncontextmenu={(event) => {
                                event.preventDefault();
                                menu = {
                                    x: event.clientX,
                                    y: event.clientY,
                                    entry
                                };
                            }}
                        >
                            <span class="icon">{entry.kind === 'directory' ? '📁' : '📄'}</span>
                            <span class="name">{entry.name}{entry.link ? ' ↗' : ''}</span>
                            <span class="size">{size(entry)}</span>
                        </button>
                    {/if}
                {:else}
                    <!-- Solo cuando la carpeta se ha podido leer de verdad. Sin
                         entradas porque no hay permisos NO es «carpeta vacía»:
                         el error ya está arriba y esto lo contradecía. -->
                    {#if listing?.ok !== false}
                        <div class="empty">{app.t('explorer.empty', 'Carpeta vacía.')}</div>
                    {/if}
                {/each}
                {#if listing?.truncated}
                    <div class="empty">
                        {app
                            .t('explorer.truncated', 'Mostrando solo los primeros {count} elementos.')
                            .replace('{count}', String(listing.entries.length))}
                    </div>
                {/if}
            {/if}
        </div>
    </aside>
{/if}

{#if menu}
    {@const entry = menu.entry}
    <div class="menu-backdrop" onmousedown={() => (menu = null)} role="presentation"></div>
    <div class="menu" data-part="menu" style="left: {menu.x}px; top: {menu.y}px" role="menu" use:keepInside>
        <MenuItems menu="explorer-menu" shows={(id) => id === 'entry-paste' || (entry !== null && (entry.kind === 'directory' || !['entry-system', 'entry-size'].includes(id)))}>
            {#snippet control(id)}
                <!-- Sin nada copiado, «Pegar» solo puede devolver «No hay nada que
                     pegar»: se queda deshabilitado en vez de prometer una acción. -->
                <button
                    type="button"
                    role="menuitem"
                    data-control={id}
                    data-testid={id === 'entry-size' ? 'explorer-menu-size' : undefined}
                    class:danger={id === 'entry-trash'}
                    disabled={id === 'entry-paste' && !clipped}
                    onclick={MENU_ACTIONS[id]}
                ><ControlFace {id} label={id === 'entry-open' && entry?.kind === 'directory' ? app.t('explorer.enter', 'Entrar') : partLabel(app.t.bind(app), id)} labelClass="shown" /></button>
            {/snippet}
        </MenuItems>
    </div>
{/if}

<style>
    .explorer {
        display: flex;
        flex: 0 1 auto;
        width: 260px;
        min-width: 180px;
        max-width: 45vw;
        flex-direction: column;
        border-right: 1px solid var(--border);
        background: var(--surface-alt);
        font-size: calc(12px * var(--letters, 1));
        /* Se puede ensanchar arrastrando su borde. Aquí sí vale `resize` de
           CSS: la barra está anclada por la IZQUIERDA, así que su asa nativa
           (abajo a la derecha) crece hacia dentro de la ventana. */
        /* El scroll pertenece a `.list`; mantenerlo aquí crea una segunda
           barra horizontal al estrechar el explorador y roba altura a la lista. */
        overflow: hidden;
        resize: horizontal;
    }

    .toolbar,
    .actions,
    .inline {
        display: flex;
        flex: 0 0 auto;
        flex-wrap: wrap;
        align-items: center;
        gap: 4px;
        padding: 6px;
    }

    .toolbar {
        border-bottom: 1px solid var(--border);
    }

    .path {
        /* La barra lateral es una columna: permitir que este elemento crezca
           ocupaba todo el alto libre y separaba la ruta de sus acciones. */
        flex: 0 0 auto;
        min-width: 0;
        overflow: hidden;
        padding: 4px 6px;
        color: var(--muted);
        font-size: calc(11px * var(--letters, 1));
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .inline input {
        flex: 1 1 80px;
        min-width: 0;
        padding: 3px 6px;
        border: 1px solid var(--border);
        border-radius: 4px;
        background: var(--surface);
        color: var(--text);
        font: inherit;
        font-size: calc(11px * var(--letters, 1));
    }

    .confirm span,
    .managers span {
        flex: 1 1 100%;
        color: var(--text);
        font-size: calc(11px * var(--letters, 1));
    }

    .managers .hint {
        color: var(--muted);
        font-size: calc(11px * var(--letters, 1));
    }

    .managers .remember {
        padding: 3px 5px;
        color: var(--accent);
    }

    /* El icono dibujado ocupa el sitio del texto de los otros botones de la
       misma fila, así que la fila no cambia de alto por llevarlo. */
    .glyph-button {
        display: inline-flex;
        align-items: center;
        justify-content: center;
        padding: 3px 7px;
    }

    .glyph-button svg {
        display: block;
        width: 13px;
        height: 13px;
    }

    .status {
        padding: 4px 6px;
        color: var(--muted);
        font-size: calc(11px * var(--letters, 1));
    }

    .status.error {
        color: var(--danger);
    }

    .list {
        flex: 1 1 auto;
        min-height: 0;
        overflow-y: auto;
        padding-right: 8px;
    }

    .entry {
        display: flex;
        width: 100%;
        align-items: center;
        gap: 6px;
        padding: 3px 6px;
        border: none;
        background: transparent;
        color: var(--text);
        font: inherit;
        font-size: calc(11px * var(--letters, 1));
        text-align: left;
        cursor: pointer;
    }

    .entry:hover {
        background: var(--surface-hover);
    }

    .entry.dir .name {
        color: var(--accent);
    }

    /* Los ocultos se ven, pero atenuados: esconderlos del todo obliga a salir
       al explorador del sistema para tocar un `.gitignore`. */
    .entry.hidden-entry > :not(.size) {
        opacity: 0.85;
    }

    .entry .icon {
        flex: 0 0 auto;
    }

    .entry .name {
        flex: 1 1 auto;
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .entry .size {
        flex: 0 0 auto;
        color: var(--muted);
        font-size: calc(11px * var(--letters, 1));
    }

    .empty {
        padding: 10px 6px;
        color: var(--muted);
        font-size: calc(11px * var(--letters, 1));
    }

    button {
        padding: 3px 7px;
        border: 1px solid var(--border);
        border-radius: 4px;
        background: var(--surface);
        color: var(--text);
        font: inherit;
        font-size: calc(11px * var(--letters, 1));
        cursor: pointer;
    }

    button:hover:not(:disabled) {
        border-color: var(--accent);
        background: var(--surface-hover);
    }

    button:disabled {
        opacity: 0.5;
        cursor: default;
    }

    .danger {
        border-color: var(--danger);
        color: var(--danger);
    }

    .menu-backdrop {
        position: fixed;
        inset: 0;
        z-index: 60;
    }

    .menu {
        position: fixed;
        z-index: 61;
        display: flex;
        min-width: 164px;
        max-height: calc(var(--frame-height, 100vh) - 8px);
        overflow: auto;
        flex-direction: column;
        padding: 4px;
        border: 1px solid var(--border);
        border-radius: 5px;
        background: var(--surface);
        box-shadow: 0 8px 24px rgba(0, 0, 0, 0.5);
    }

    .menu button {
        border: none;
        background: transparent;
        text-align: left;
    }
</style>
