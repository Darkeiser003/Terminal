<script lang="ts">
    // El popup de «falta una herramienta» (20-12, Romen: «ante errores como
    // este, no solo informar al usuario, si no aparecer un popup, con las
    // opciones de siempre, sí, no, más tarde y no volver a mostrar, ofreciendo
    // instalar dicha herramienta directamente, para no buscarla, o
    // confundirse»).
    //
    // «Sí» lanza la acción del catálogo en una pestaña, a la vista, como el
    // botón «Instalar» de Entorno y dependencias; cuando termina, la app repite
    // la detección sola (`appState` › `noteCommandFinished`) y la herramienta
    // se puede usar sin reiniciar. Si en este sistema no hay instalación
    // automática, «Sí» abre Entorno y dependencias.
    import { tick } from 'svelte';
    import * as api from '../lib/api';
    import { app } from '../lib/appState.svelte';

    let { onOpenDependencies }: { onOpenDependencies: () => void } = $props();

    let installing = $state(false);
    let error = $state('');
    let dialog = $state<HTMLDivElement | null>(null);

    const prompt = $derived(app.toolPrompt);

    $effect(() => {
        if (!prompt) return;
        error = '';
        void tick().then(() => dialog?.querySelector<HTMLButtonElement>('[data-testid="missing-tool-yes"]')?.focus());
    });

    async function install(): Promise<void> {
        if (!prompt || installing) return;
        const { suggestion } = prompt;
        if (!suggestion.actionId) {
            app.closeToolPrompt();
            onOpenDependencies();
            return;
        }
        const tabId = app.activeTabId;
        if (!tabId) {
            error = app.t('missingTool.noTab', 'No hay ninguna pestaña donde lanzar la instalación.');
            return;
        }
        installing = true;
        error = '';
        try {
            const result = await api.runInstallAction(tabId, suggestion.actionId);
            if (!result.ok) {
                error = result.error ?? app.t('deps.actionFailed', 'No se pudo preparar la acción.');
                return;
            }
            app.closeToolPrompt();
            if (result.tabId) await app.adoptTab(result.tabId, result.created);
        } catch (cause) {
            error = String(cause);
        } finally {
            installing = false;
        }
    }

    function never(): void {
        app.closeToolPrompt();
        void app.savePreferences({ suggestMissingTools: false });
    }
</script>

{#if prompt}
    <!-- `data-panel-toggle`: pulsar aquí no cierra el panel de debajo. -->
    <div
        class="tool-backdrop"
        data-panel-toggle
        role="presentation"
        onmousedown={(event) => {
            if (event.target === event.currentTarget) app.closeToolPrompt();
        }}
    >
        <div
            bind:this={dialog}
            class="tool-dialog"
            data-protected
            role="alertdialog"
            aria-modal="true"
            aria-labelledby="missing-tool-title"
            aria-describedby="missing-tool-text"
            data-testid="missing-tool-dialog"
            data-tool={prompt.suggestion.tool}
            tabindex="-1"
            onkeydown={(event) => {
                event.stopPropagation();
                if (event.key === 'Escape') {
                    event.preventDefault();
                    app.closeToolPrompt();
                }
            }}
        >
            <h2 id="missing-tool-title">
                {app.t('missingTool.title', 'Falta {tool}').replace('{tool}', prompt.suggestion.label)}
            </h2>
            <p id="missing-tool-text">
                {prompt.suggestion.actionId
                    ? app.t('missingTool.question', 'Para esto hace falta {tool}, que no está instalado. ¿Quieres que WTerminal lo instale ahora? Verás la instalación en una pestaña y, al terminar, se detecta sola: no hace falta reiniciar.').replace('{tool}', prompt.suggestion.label)
                    : app.t('missingTool.questionManual', 'Para esto hace falta {tool}, que no está instalado. En este sistema no se instala solo: ¿abro Entorno y dependencias para ver cómo conseguirlo?').replace('{tool}', prompt.suggestion.label)}
            </p>
            {#if prompt.reason}
                <small class="reason">{prompt.reason}</small>
            {/if}
            {#if error}
                <small class="error" role="alert" data-testid="missing-tool-error">{error}</small>
            {/if}
            <div class="actions">
                <button type="button" class="primary" data-testid="missing-tool-yes" disabled={installing} onclick={install}>
                    {installing
                        ? app.t('missingTool.installing', 'Lanzando la instalación…')
                        : prompt.suggestion.actionId
                          ? app.t('missingTool.yes', 'Sí, instalar {tool}').replace('{tool}', prompt.suggestion.label)
                          : app.t('missingTool.yesManual', 'Sí, abrir Entorno y dependencias')}
                </button>
                <button type="button" data-testid="missing-tool-no" disabled={installing} onclick={() => app.closeToolPrompt()}>
                    {app.t('missingTool.no', 'No')}
                </button>
                <button type="button" data-testid="missing-tool-later" disabled={installing} onclick={() => app.closeToolPrompt(true)}>
                    {app.t('missingTool.later', 'Más tarde')}
                </button>
                <button type="button" data-testid="missing-tool-never-dialog" disabled={installing} onclick={never}>
                    {app.t('notice.never', 'No volver a mostrar')}
                </button>
            </div>
        </div>
    </div>
{/if}

<style>
    .tool-backdrop {
        position: fixed;
        inset: 0;
        z-index: 85;
        display: flex;
        justify-content: center;
        align-items: flex-start;
        padding: 72px 16px 16px;
        background: rgba(0, 0, 0, 0.45);
    }

    .tool-dialog {
        display: flex;
        flex-direction: column;
        gap: 10px;
        width: min(520px, 100%);
        padding: 14px 16px;
        border: 1px solid var(--border);
        border-left: 3px solid var(--accent);
        border-radius: 6px;
        background: var(--surface);
        box-shadow: 0 12px 32px rgba(0, 0, 0, 0.55);
        color: var(--text);
        font-size: calc(12px * var(--letters, 1));
        outline: none;
    }

    h2 {
        margin: 0;
        font-size: calc(14px * var(--letters, 1));
    }

    p {
        margin: 0;
        line-height: 1.45;
    }

    .reason {
        color: var(--muted);
        overflow-wrap: anywhere;
    }

    .error {
        color: var(--danger);
        overflow-wrap: anywhere;
    }

    .actions {
        display: flex;
        flex-wrap: wrap;
        justify-content: flex-end;
        gap: 6px;
    }

    button {
        padding: 5px 10px;
        border: 1px solid var(--border);
        border-radius: 4px;
        background: var(--surface-alt);
        color: var(--text);
        font: inherit;
        cursor: pointer;
    }

    button:hover:not(:disabled) {
        background: var(--surface-hover);
    }

    button:disabled {
        opacity: 0.6;
        cursor: default;
    }

    button.primary {
        border-color: var(--accent);
        background: var(--accent-soft);
    }
</style>
