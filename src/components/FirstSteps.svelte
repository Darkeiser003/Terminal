<script lang="ts">
    // Primeros pasos (21-11, Romen: «al abrir la app por primera vez, el
    // usuario va a tener que ver todos los popup, ¿por qué no un tour?»).
    //
    // Sale sola la primera vez (`showFirstSteps`), nunca en E2E salvo que la
    // prueba la abra, y se puede volver a abrir desde Ajustes y la paleta.
    // Mientras se ve, App esconde los avisos de abajo; al cerrarla salen.
    // Cada paso resalta el botón del que habla, si está a la vista.
    //
    // 04-12: dos guías. La básica, un poco más amplia (atajos, explorador,
    // órdenes internas), y una avanzada opcional con todo en detalle: enseña
    // las órdenes para copiarlas y ofrece abrir cada herramienta. Al abrir una
    // herramienta la guía se aparta y, al volver a abrirla, sigue en ese paso.
    import { onMount } from 'svelte';
    import { app } from '../lib/appState.svelte';
    import * as api from '../lib/api';
    import {
        FIRST_STEPS_OPEN_EVENT,
        guideSteps,
        stepKey,
        type GuideKind,
        type StepAction,
    } from '../lib/first-steps';
    import * as perf from '../lib/performance';

    let { active = $bindable(false) }: { active?: boolean } = $props();

    let guide = $state<GuideKind>('basic');
    let index = $state(0);
    // Dónde se quedó la avanzada al cerrarla o al abrir una herramienta.
    let advancedResume = 0;
    let copied = $state('');
    let copiedTimer: ReturnType<typeof setTimeout> | undefined;
    let highlight = $state<{ left: number; top: number; width: number; height: number } | null>(null);
    // Cuándo se vio por primera vez, en ms desde que arrancó el frontend
    // (04-12): va al registro (`first-steps.visible`) y al DOM, para que la
    // E2E del primer arranque compruebe que sale nada más abrir.
    let shownMs = $state<number | null>(null);
    $effect(() => {
        if (!active || shownMs !== null) return;
        shownMs = perf.sinceStartMs();
        perf.timeToOnce('first-steps-visible', 'first-steps.visible', { step: index + 1, guide });
    });

    // Lo que se activa en Windows desde una copia sin instalar: marcado de fábrica,
    // y solo se aplica al aceptar ese paso.
    let windowsAnswered = $state(false);
    const offered = $derived(windowsAnswered ? null : app.appInfo?.windowsChoices ?? null);
    let chosen = $state<Record<string, boolean>>({});
    let applied = false;
    const windowsOptions = $derived(offered ? [
        { id: 'path', label: app.t('installer.path', 'Añadir WTerminal al PATH (para abrirlo desde cualquier terminal)'), on: offered.path },
        { id: 'explorer', label: app.t('installer.explorer', 'Menú «Abrir WTerminal aquí» en las carpetas y enlaces wterminal://'), on: true },
        ...(offered.defaultTerminal ? [{ id: 'defaultTerminal', label: app.t('installer.defaultTerminal', 'WTerminal como terminal predeterminada de Windows'), on: true }] : []),
        { id: 'programs', label: app.t('settings.applyProgramDefaults', 'Aplicar los valores recomendados de WTerminal a los programas'), on: app.preferences?.applyProgramDefaults !== false },
    ] : []);
    const isOn = (id: string): boolean => chosen[id] ?? windowsOptions.find((option) => option.id === id)?.on ?? false;

    async function applyWindows(): Promise<void> {
        applied = true;
        if (isOn('programs') !== (app.preferences?.applyProgramDefaults !== false)) {
            await app.savePreferences({ applyProgramDefaults: isOn('programs') });
        }
        await api.windowsChoicesApply(isOn('path'), isOn('explorer'), isOn('defaultTerminal')).catch(() => undefined);
    }

    const steps = $derived(guideSteps(guide, offered !== null));
    const step = $derived(steps[index]);
    const last = $derived(index === steps.length - 1);

    /** Título o texto del paso, traducido y con los atajos del usuario. */
    function textOf(field: 'title' | 'text'): string {
        if (!step) return '';
        return app.t(stepKey(guide, step.id, field), step[field]);
    }

    function open(kind: GuideKind = 'basic'): void {
        guide = kind;
        const length = guideSteps(kind).length;
        index = kind === 'advanced' && advancedResume < length - 1 ? advancedResume : 0;
        active = true;
    }

    /** Al cerrar la básica ya no vuelve a salir sola. Terminarla o saltarla
     *  (también con Esc) apaga `showFirstSteps` (21-11, Romen: «al completarlo
     *  o saltarlo, automáticamente se apaga la opción»); vuelve a salir sola si
     *  se enciende otra vez en Ajustes, y siempre se puede abrir desde allí o
     *  desde la paleta. La avanzada solo recuerda dónde se quedó. */
    function close(finished = false): void {
        if (guide === 'advanced') advancedResume = finished ? 0 : index;
        else turnOffAutoShow();
        windowsAnswered ||= applied;
        active = false;
        highlight = null;
    }

    function turnOffAutoShow(): void {
        if (app.preferences?.showFirstSteps !== false) {
            void app.savePreferences({ showFirstSteps: false });
        }
    }

    function next(): void {
        if (step.id === 'windows') void applyWindows();
        if (last) close(true);
        else index += 1;
    }

    /** Del último paso de la básica a la avanzada: la básica cuenta como hecha. */
    function startAdvanced(): void {
        turnOffAutoShow();
        windowsAnswered ||= applied;
        advancedResume = 0;
        open('advanced');
    }

    /** Abre la herramienta del paso; la guía se aparta y sigue aquí después. */
    function runAction(action: StepAction): void {
        advancedResume = index;
        active = false;
        highlight = null;
        window.dispatchEvent(new CustomEvent('winslim:open-panel', {
            detail: { panel: action.panel, section: action.section, heading: action.heading },
        }));
    }

    async function copyCommand(command: string): Promise<void> {
        if (!(await api.writeClipboard(command))) return;
        copied = command;
        clearTimeout(copiedTimer);
        copiedTimer = setTimeout(() => (copied = ''), 1500);
    }

    function measure(): void {
        const selector = step?.target;
        const node = selector ? document.querySelector<HTMLElement>(selector) : null;
        const rect = node?.getBoundingClientRect();
        highlight = rect && rect.width > 0 && rect.height > 0
            ? { left: rect.left - 4, top: rect.top - 4, width: rect.width + 8, height: rect.height + 8 }
            : null;
    }

    $effect(() => {
        if (!active) return;
        void index;
        void guide;
        measure();
        const onResize = () => measure();
        window.addEventListener('resize', onResize);
        // La barra puede recolocarse sin cambiar la ventana (un botón que
        // aparece al cargar): se vuelve a medir mientras la guía está abierta.
        const remeasure = setInterval(measure, 500);
        return () => {
            window.removeEventListener('resize', onResize);
            clearInterval(remeasure);
        };
    });

    onMount(() => {
        const onOpen = (event: Event) => {
            const kind = (event as CustomEvent<{ guide?: GuideKind } | null>).detail?.guide;
            open(kind === 'advanced' ? 'advanced' : 'basic');
        };
        window.addEventListener(FIRST_STEPS_OPEN_EVENT, onOpen);
        return () => {
            window.removeEventListener(FIRST_STEPS_OPEN_EVENT, onOpen);
            clearTimeout(copiedTimer);
        };
    });

    function onKeydown(event: KeyboardEvent): void {
        if (!active) return;
        // Intro siempre avanza (también tras hacer clic en «Copiar»); un botón
        // de la guía con el foco se pulsa con Espacio, que no se intercepta.
        if (event.key === 'Escape') {
            event.preventDefault();
            event.stopPropagation();
            close();
        } else if (event.key === 'ArrowRight' || event.key === 'Enter') {
            event.preventDefault();
            event.stopPropagation();
            next();
        } else if (event.key === 'ArrowLeft' && index > 0) {
            event.preventDefault();
            event.stopPropagation();
            index -= 1;
        }
    }
</script>

<svelte:window onkeydowncapture={onKeydown} />

{#if active && step}
    <div class="first-steps-backdrop" role="presentation"></div>
    {#if highlight}
        <div
            class="first-steps-highlight"
            data-testid="first-steps-highlight"
            style:left={`${highlight.left}px`}
            style:top={`${highlight.top}px`}
            style:width={`${highlight.width}px`}
            style:height={`${highlight.height}px`}
        ></div>
    {/if}
    <div
        class="first-steps"
        data-part="dialog"
        class:advanced={guide === 'advanced'}
        role="dialog"
        aria-modal="true"
        aria-labelledby="first-steps-title"
        data-testid="first-steps"
        data-guide={guide}
        data-step={index + 1}
        data-steps={steps.length}
        data-target={step.target ?? ''}
        data-shown-ms={shownMs}
    >
        <div class="counter">
            {#if guide === 'advanced'}<strong>{app.t('firstSteps.advancedLabel', 'Guía avanzada')}</strong>{' · '}{/if}{app.t('firstSteps.counter', 'Paso {n} de {total}')
                .replace('{n}', String(index + 1))
                .replace('{total}', String(steps.length))}
        </div>
        <h2 id="first-steps-title">{textOf('title')}</h2>
        <p>{textOf('text')}</p>
        {#if step.id === 'windows'}
            <div class="choices">
                {#each windowsOptions as option (option.id)}
                    <label>
                        <input
                            type="checkbox"
                            data-testid={`first-steps-windows-${option.id}`}
                            checked={isOn(option.id)}
                            onchange={(event) => (chosen[option.id] = event.currentTarget.checked)}
                        />
                        <span>{option.label}</span>
                    </label>
                {/each}
            </div>
        {/if}
        {#if step.commands?.length}
            <div class="commands" aria-label={app.t('firstSteps.commandsLabel', 'Órdenes para copiar')}>
                {#each step.commands as command (command)}
                    <button
                        type="button"
                        class="command"
                        class:copied={copied === command}
                        data-testid="first-steps-command"
                        data-command={command}
                        title={app.t('firstSteps.copy', 'Copiar')}
                        onclick={() => void copyCommand(command)}
                    >
                        <code>{command}</code>
                        <span class="copy-state">{copied === command ? app.t('firstSteps.copied', 'Copiado') : app.t('firstSteps.copy', 'Copiar')}</span>
                    </button>
                {/each}
            </div>
        {/if}
        <div class="dots" aria-hidden="true">
            {#each steps as item, dot (item.id)}
                <span class:current={dot === index}></span>
            {/each}
        </div>
        <div class="actions">
            {#if step.action}
                {@const action = step.action}
                <button
                    type="button"
                    data-testid="first-steps-action"
                    data-panel={action.panel}
                    data-section={action.section ?? ''}
                    onclick={() => runAction(action)}
                >
                    {app.t(action.labelKey, action.label)}
                </button>
            {/if}
            <span class="grow"></span>
            {#if index > 0}
                <button type="button" data-testid="first-steps-back" onclick={() => (index -= 1)}>
                    {app.t('firstSteps.back', 'Atrás')}
                </button>
            {/if}
            {#if !last}
                <button type="button" data-testid="first-steps-skip" onclick={() => close()}>
                    {app.t('firstSteps.skip', 'Saltar')}
                </button>
            {/if}
            {#if last && guide === 'basic'}
                <button type="button" data-testid="first-steps-advanced" onclick={startAdvanced}>
                    {app.t('firstSteps.advancedOffer', 'Ver la guía avanzada')}
                </button>
            {/if}
            <button
                type="button"
                class="primary"
                data-testid="first-steps-next"
                onclick={next}
            >
                {last ? app.t('firstSteps.done', 'Empezar') : step.id === 'windows' ? app.t('firstSteps.windowsApply', 'Activar lo marcado') : app.t('firstSteps.next', 'Siguiente')}
            </button>
        </div>
    </div>
{/if}

<style>
    .first-steps-backdrop {
        position: fixed;
        inset: 0;
        background: rgba(0, 0, 0, 0.45);
        z-index: 900;
    }

    .first-steps-highlight {
        position: fixed;
        border: 2px solid var(--accent, #4aa3ff);
        border-radius: 8px;
        box-shadow: 0 0 0 4px color-mix(in srgb, var(--accent) 25%, transparent);
        pointer-events: none;
        z-index: 901;
        transition: left 0.15s ease, top 0.15s ease, width 0.15s ease, height 0.15s ease;
    }

    .first-steps {
        position: fixed;
        left: 50%;
        bottom: 48px;
        transform: translateX(-50%);
        width: min(520px, calc(100vw - 32px));
        max-height: calc(100vh - 64px);
        overflow-y: auto;
        box-sizing: border-box;
        background: var(--surface, #1e1f22);
        color: var(--text, #e6e6e6);
        border: 1px solid var(--border, #3a3b3f);
        border-radius: 10px;
        padding: 16px 18px 14px;
        z-index: 902;
        box-shadow: 0 12px 32px rgba(0, 0, 0, 0.45);
    }

    .first-steps.advanced {
        width: min(620px, calc(100vw - 32px));
    }

    .counter {
        font-size: 12px;
    }

    h2 {
        margin: 4px 0 6px;
        font-size: 16px;
    }

    p {
        margin: 0 0 12px;
        line-height: 1.45;
        font-size: 13px;
    }

    .choices {
        display: grid;
        gap: 6px;
        margin: -4px 0 12px;
        font-size: 13px;
    }

    .choices label {
        display: flex;
        align-items: flex-start;
        gap: 8px;
        cursor: pointer;
    }

    .commands {
        display: flex;
        flex-wrap: wrap;
        gap: 6px;
        margin: -4px 0 12px;
    }

    .command {
        display: inline-flex;
        align-items: center;
        gap: 8px;
        padding: 3px 8px;
        border: 1px solid var(--border);
        border-radius: 4px;
        background: var(--app-bg, #000);
        color: var(--text);
        font: inherit;
        font-size: 12px;
        cursor: pointer;
    }

    .command code {
        font-family: var(--terminal-font, monospace);
    }

    .command .copy-state {
        font-size: 11px;
        opacity: 0.6;
    }

    .command:hover,
    .command.copied {
        border-color: var(--accent);
    }

    .dots {
        display: flex;
        gap: 6px;
        margin-bottom: 12px;
        flex-wrap: wrap;
    }

    .dots span {
        width: 7px;
        height: 7px;
        border-radius: 50%;
        background: var(--border, #3a3b3f);
    }

    .dots span.current {
        background: var(--accent, #4aa3ff);
    }

    .actions {
        display: flex;
        align-items: center;
        gap: 8px;
        flex-wrap: wrap;
    }

    .grow {
        flex: 1;
    }

    /* Como los botones de los avisos (App, `.update button`), con el
       principal en el color de acento. */
    .actions button {
        padding: 3px 12px;
        border: 1px solid var(--border);
        border-radius: 3px;
        background: var(--surface);
        color: var(--text);
        font: inherit;
        font-size: 12px;
        cursor: pointer;
    }

    .actions button.primary {
        border-color: var(--accent);
        background: var(--accent);
        color: var(--app-bg);
        font-weight: 600;
    }

    .actions button:not(.primary):hover {
        background: var(--surface-hover);
    }

</style>
