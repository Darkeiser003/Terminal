<script lang="ts">
    // Varios botones de una barra recogidos en uno (`menus` de un tema
    // instalable). Los de dentro son los mismos de la barra, con su texto.
    import { tick, type Snippet } from 'svelte';
    import { frameBottom } from '../lib/keep-inside';
    import { iconPath } from '../lib/skin-parts';
    import ControlFace from './ControlFace.svelte';

    interface Props { id: string; label: string; icon?: string; children: Snippet }
    let { id, label, icon: iconName, children }: Props = $props();
    let open = $state(false);
    let button: HTMLButtonElement;
    let popup: HTMLDivElement | undefined = $state();

    async function toggle(): Promise<void> {
        open = !open;
        await tick();
        popup?.querySelector<HTMLElement>('button')?.focus();
    }

    function close(focusButton = false): void {
        open = false;
        if (focusButton) button.focus();
    }

    /** En <main> y no en la barra, que recorta lo que se sale de ella; junto al
     *  botón y siempre dentro de la ventana y por encima de los avisos de abajo. */
    function place(node: HTMLElement): { destroy(): void } {
        button.closest('main')?.append(node);
        const from = button.getBoundingClientRect();
        const box = node.getBoundingClientRect();
        const sideways = button.closest('[data-part="toolbar"]')
            ? ['left', 'right'].includes(button.closest('main')?.dataset.toolbar ?? '')
            : false;
        const bottom = frameBottom();
        const top = sideways ? from.top : from.bottom + 4 + box.height > bottom ? from.top - box.height - 4 : from.bottom + 4;
        const left = !sideways ? from.left : from.right + 4 + box.width > innerWidth ? from.left - box.width - 4 : from.right + 4;
        const scale = Number(getComputedStyle(node).zoom) || 1;
        node.style.top = `${Math.max(4, Math.min(top, bottom - box.height - 4)) / scale}px`;
        node.style.left = `${Math.max(4, Math.min(left, innerWidth - box.width - 4)) / scale}px`;
        return { destroy: () => node.remove() };
    }

    function onKeydown(event: KeyboardEvent): void {
        event.stopPropagation();
        if (event.key === 'Escape') {
            event.preventDefault();
            close(true);
            return;
        }
        const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
        if (!step || !popup) return;
        event.preventDefault();
        const items = [...popup.querySelectorAll<HTMLElement>('button')];
        items[(items.indexOf(document.activeElement as HTMLElement) + step + items.length) % items.length]?.focus();
    }

    function onWindowPointer(event: PointerEvent): void {
        const target = event.target as Node;
        if (open && !popup?.contains(target) && !button.contains(target)) close();
    }
</script>

<svelte:window onpointerdowncapture={onWindowPointer} onresize={() => close()} />

<button
    bind:this={button}
    type="button"
    class="bar-menu-button"
    class:on={open}
    data-control={id}
    data-panel-toggle
    data-testid="bar-menu"
    aria-haspopup="menu"
    aria-expanded={open}
    aria-label={label}
    title={label}
    onclick={toggle}
>
    <ControlFace {id} {label} labelClass="shown">
        {#snippet icon()}{#if iconName}<svg class="face-icon drawn" viewBox="0 0 16 16" aria-hidden="true"><path d={iconPath(iconName)} /></svg>{/if}{/snippet}
    </ControlFace>
</button>
{#if open}
    <div bind:this={popup} class="bar-menu" data-part="menu" data-testid="bar-menu-items" role="menu" tabindex="-1" aria-label={label} use:place onkeydown={onKeydown} onclick={() => close()}>
        {@render children()}
    </div>
{/if}

<style>
    .bar-menu-button {
        display: inline-flex;
        flex: 0 0 auto;
        align-items: center;
        justify-content: center;
        gap: 6px;
        min-width: 28px;
        height: 28px;
        padding: 0 8px;
        border: 1px solid var(--border);
        border-radius: 3px;
        background: var(--surface);
        color: var(--text);
        font: inherit;
        font-size: calc(12px * var(--letters, 1));
        white-space: nowrap;
        cursor: pointer;
    }

    .bar-menu-button:hover { background: var(--surface-hover); border-color: var(--accent); }
    .bar-menu-button.on { background: var(--accent-soft); border-color: var(--accent); }

    .bar-menu {
        position: fixed;
        z-index: 61;
        display: flex;
        flex-direction: column;
        min-width: 160px;
        max-width: calc(100vw / var(--ui-scale, 1) - 8px);
        max-height: calc(100vh / var(--ui-scale, 1) - 8px);
        overflow: auto;
        padding: 4px;
        border: 1px solid var(--border);
        border-radius: 5px;
        background: var(--surface);
        box-shadow: 0 8px 24px rgb(0 0 0 / 50%);
        zoom: var(--ui-scale, 1);
    }

    /* Los mismos botones de la barra, en filas con su texto. */
    .bar-menu > :global(button) {
        display: flex !important;
        flex: none !important;
        align-items: center;
        justify-content: flex-start !important;
        gap: 8px;
        width: 100% !important;
        min-width: 0 !important;
        max-width: none !important;
        height: auto !important;
        min-height: 28px !important;
        margin: 0 !important;
        padding: 5px 10px !important;
        overflow: visible;
        position: static;
        box-shadow: none;
    }

    .bar-menu > :global(button > .face-icon) { display: block !important; flex: 0 0 auto; }
    .bar-menu > :global(button > .face-label) { display: inline !important; font-size: calc(12px * var(--letters, 1)); }
    .bar-menu > :global(button[data-tip]::after) { content: none !important; }
</style>
