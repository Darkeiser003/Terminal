<script lang="ts">
    // Lo que se ve de un botón: su icono y su texto. Un tema instalable puede
    // cambiar los dos y elegir cuál sale (`parts.<botón>` en su archivo).
    import type { Snippet } from 'svelte';
    import { app } from '../lib/appState.svelte';
    import { iconPath } from '../lib/skin-parts';

    interface Props {
        id: string;
        label: string;
        /** El icono de fábrica; lleva la clase `face-icon`. */
        icon?: Snippet;
        iconClass?: string;
        labelClass?: string;
    }
    let { id, label, icon, iconClass = '', labelClass = '' }: Props = $props();
    const style = $derived(app.skin?.parts[id]);
    const path = $derived(iconPath(style?.icon));
</script>

{#if path}<svg class="face-icon drawn {iconClass}" viewBox="0 0 16 16" aria-hidden="true"><path d={path} /></svg>{:else}{@render icon?.()}{/if}<span class="face-label {labelClass}">{style?.label ?? label}</span>
