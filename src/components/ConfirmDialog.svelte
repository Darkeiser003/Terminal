<script lang="ts">
    // La pregunta de «¿seguro?» de toda la aplicación (`app.ask`): pegar varias
    // líneas, cerrar con órdenes en marcha… Una sola a la vez.
    import { tick } from 'svelte';
    import { app } from '../lib/appState.svelte';

    let dialog = $state<HTMLDivElement | null>(null);
    let remember = $state(false);

    const question = $derived(app.question);

    $effect(() => {
        if (!question) return;
        remember = false;
        void tick().then(() => dialog?.querySelector<HTMLButtonElement>('[data-testid="confirm-yes"]')?.focus());
    });

    function yes(): void {
        if (remember) question?.never?.();
        question?.answer(true);
    }
</script>

{#if question}
    <!-- `data-panel-toggle`: pulsar aquí no cierra el panel de debajo. -->
    <div
        class="confirm-backdrop"
        data-panel-toggle
        role="presentation"
        onmousedown={(event) => {
            if (event.target === event.currentTarget) question.answer(false);
        }}
    >
        <div
            bind:this={dialog}
            class="confirm-dialog"
            data-protected
            role="alertdialog"
            aria-modal="true"
            aria-labelledby="confirm-title"
            aria-describedby="confirm-text"
            data-testid="confirm-dialog"
            data-question={question.id}
            tabindex="-1"
            onkeydown={(event) => {
                event.stopPropagation();
                if (event.key === 'Escape') {
                    event.preventDefault();
                    question.answer(false);
                }
            }}
        >
            <h2 id="confirm-title">{question.title}</h2>
            <p id="confirm-text">{question.text}</p>
            {#if question.detail}
                <!-- Lo del usuario: ni se traduce ni se revisa como texto nuestro. -->
                <pre data-testid="confirm-detail" data-user-content>{question.detail}</pre>
            {/if}
            {#if question.never}
                <label class="never">
                    <input type="checkbox" data-testid="confirm-never" bind:checked={remember} />
                    {app.t('confirm.never', 'No volver a preguntar')}
                </label>
            {/if}
            <div class="actions">
                <button type="button" data-testid="confirm-no" onclick={() => question.answer(false)}>{app.t('terminal.linkCancel', 'Cancelar')}</button>
                <button type="button" class="primary" data-testid="confirm-yes" onclick={yes}>{question.yes}</button>
            </div>
        </div>
    </div>
{/if}

<style>
    .confirm-backdrop {
        position: fixed;
        inset: 0;
        z-index: 85;
        display: flex;
        justify-content: center;
        align-items: flex-start;
        padding: 72px 16px 16px;
        background: rgba(0, 0, 0, 0.45);
    }

    .confirm-dialog {
        display: flex;
        flex-direction: column;
        gap: 10px;
        width: min(520px, 100%);
        max-height: 100%;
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

    pre {
        flex: 0 1 auto;
        min-height: 3em;
        max-height: 40vh;
        margin: 0;
        padding: 8px 10px;
        border: 1px solid var(--border);
        border-radius: 4px;
        overflow: auto;
        background: var(--surface-alt);
        font-family: var(--terminal-font, monospace);
        line-height: 1.45;
        /* Entero a la vista: es lo que se va a ejecutar o a cortar. */
        white-space: pre-wrap;
        overflow-wrap: anywhere;
    }

    .never {
        display: flex;
        align-items: center;
        gap: 6px;
        color: var(--muted);
        cursor: pointer;
    }

    .actions {
        display: flex;
        flex-wrap: wrap;
        justify-content: flex-end;
        gap: 6px;
    }

    button {
        padding: 5px 12px;
        border: 1px solid var(--border);
        border-radius: 4px;
        background: var(--surface-alt);
        color: var(--text);
        font: inherit;
        cursor: pointer;
    }

    button:hover {
        background: var(--surface-hover);
    }

    button.primary {
        border-color: var(--accent);
        background: var(--accent-soft);
    }
</style>
