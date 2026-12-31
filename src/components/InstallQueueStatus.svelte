<script lang="ts">
    // Cómo va la cola de instalaciones: qué se instala, cuánto falta, qué no se
    // pudo y qué espera a que Windows reinicie. En Ajustes (perfiles) y en el
    // aviso de la ventana.
    import * as api from '../lib/api';
    import { app } from '../lib/appState.svelte';
    import { installQueue } from '../lib/install-queue.svelte';

    const position = $derived(installQueue.total - installQueue.waiting.length);
    const finished = $derived(installQueue.installed.length + installQueue.failed.length + installQueue.afterRestart.length);
    const names = (programs: { label: string }[]) => programs.map(({ label }) => label).join(', ');

    function stay(): void {
        installQueue.closing = false;
        void api.keepInstallQueueOpen();
    }
</script>

<div class="queue" data-testid="install-queue" data-state={installQueue.current ? 'running' : 'done'}>
    {#if installQueue.current}
        <div class="text">
            {#if installQueue.closing}
                <strong data-testid="install-queue-close-ask">{app.t('queue.closeAsk', 'Se está instalando {id}. Si cierras ahora se corta; la próxima vez que abras WTerminal seguirá por ahí.').replace('{id}', installQueue.current.label)}</strong>
            {:else}
                <strong>{app.t('queue.installing', 'Instalando {id} ({n} de {total})')
                    .replace('{id}', installQueue.current.label)
                    .replace('{n}', String(position))
                    .replace('{total}', String(installQueue.total))}</strong>
                <small>{app.t('queue.ownTab', 'Va en su propia pestaña y puedes seguir en las demás. Windows puede pedirte permiso.')}</small>
            {/if}
            <progress max={installQueue.total} value={finished} aria-label={app.t('queue.progress', 'Programas instalados')}></progress>
        </div>
        <div class="actions">
            {#if installQueue.closing}
                <button type="button" class="primary" data-testid="install-queue-stay" onclick={stay}>{app.t('queue.closeStay', 'Seguir instalando')}</button>
                <button type="button" data-testid="install-queue-leave" onclick={() => void api.closeWindow()}>{app.t('queue.closeAnyway', 'Cerrar de todas formas')}</button>
            {:else}
                {#if installQueue.tabId && installQueue.tabId !== app.activeTabId}
                    <button type="button" class="primary" data-testid="install-queue-show" onclick={() => void app.activateTab(installQueue.tabId!)}>{app.t('queue.show', 'Ver la pestaña')}</button>
                {/if}
                <button type="button" data-testid="install-queue-skip" disabled={!installQueue.tabId || installQueue.skipping} onclick={() => installQueue.skip()}>{app.t('queue.skip', 'Saltar este')}</button>
                {#if installQueue.waiting.length > 0}
                    <button type="button" data-testid="install-queue-stop" onclick={() => installQueue.stop()}>{app.t('profile.stop', 'Parar la cola')}</button>
                {/if}
            {/if}
        </div>
    {:else}
        <div class="text">
            {#if installQueue.failed.length > 0}
                <strong>{app.t('queue.someDone', 'Instalados {done} de {total}. No se pudo con:')
                    .replace('{done}', String(installQueue.installed.length))
                    .replace('{total}', String(installQueue.total))}</strong>
                <ul data-testid="install-queue-failed">
                    {#each installQueue.failed as program (program.id)}
                        <li><b>{program.label}</b>: {program.error}</li>
                    {/each}
                </ul>
            {:else if installQueue.installed.length > 0}
                <strong>{app.t('queue.allDone', 'Todo instalado: {names}.').replace('{names}', names(installQueue.installed))}</strong>
            {/if}
            {#if installQueue.afterRestart.length > 0}
                <strong class="restart" data-testid="install-queue-restart">{app.t('queue.restart', 'Reinicia Windows para terminar con WSL. Al volver a abrir WTerminal seguirá con: {names}.').replace('{names}', names(installQueue.afterRestart))}</strong>
            {/if}
        </div>
        <div class="actions">
            {#if installQueue.failed.length > 0}
                <button type="button" class="primary" data-testid="install-queue-retry" onclick={() => installQueue.retry()}>{app.t('queue.retry', 'Reintentar')}</button>
                {#if installQueue.tabId && installQueue.tabId !== app.activeTabId}
                    <button type="button" data-testid="install-queue-show" onclick={() => void app.activateTab(installQueue.tabId!)}>{app.t('queue.show', 'Ver la pestaña')}</button>
                {/if}
            {/if}
            <button type="button" data-testid="install-queue-dismiss" onclick={() => installQueue.dismiss()}>{app.t('common.close', 'Cerrar')}</button>
        </div>
    {/if}
</div>

<style>
    .queue {
        display: flex;
        flex: 1 1 100%;
        flex-wrap: wrap;
        align-items: center;
        justify-content: space-between;
        gap: 8px 16px;
        min-width: 0;
    }
    .text {
        display: grid;
        flex: 1 1 320px;
        gap: 3px;
        min-width: 0;
        overflow-wrap: anywhere;
    }
    .text strong {
        font-weight: 600;
    }
    .text small {
        color: var(--muted);
        font-size: calc(11px * var(--letters, 1));
    }
    .restart {
        color: var(--warning);
    }
    ul {
        display: grid;
        gap: 2px;
        max-height: 30vh;
        margin: 0;
        padding: 0;
        overflow: auto;
        list-style: none;
    }
    progress {
        width: 100%;
        height: 4px;
        margin-top: 2px;
        border: 0;
        border-radius: 2px;
        overflow: hidden;
        background: var(--border);
        appearance: none;
    }
    progress::-webkit-progress-bar {
        background: var(--border);
    }
    progress::-webkit-progress-value {
        background: var(--accent);
        transition: width 0.3s ease;
    }
    .actions {
        display: flex;
        flex-wrap: wrap;
        gap: 6px;
    }
    button {
        padding: 3px 12px;
        border: 1px solid var(--border);
        border-radius: 4px;
        background: var(--surface);
        color: var(--text);
        font: inherit;
        font-size: calc(12px * var(--letters, 1));
        cursor: pointer;
    }
    button.primary {
        border-color: var(--accent);
        font-weight: 600;
    }
    button:hover:not(:disabled) {
        background: var(--surface-hover);
    }
    button:disabled {
        opacity: 0.6;
        cursor: default;
    }
</style>
