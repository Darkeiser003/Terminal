<script lang="ts">
    // Las opciones de un menú del botón derecho, en el orden y los grupos que
    // diga el tema instalable, o los de fábrica (`theme-parts.json`).
    import type { Snippet } from 'svelte';
    import { app } from '../lib/appState.svelte';
    import { menuGroups, type BarId } from '../lib/skin-parts';

    interface Props {
        menu: BarId;
        /** Si una opción toca aquí y ahora. */
        shows?: (id: string) => boolean;
        /** Pinta una opción. */
        control: Snippet<[id: string]>;
    }
    let { menu, shows = () => true, control }: Props = $props();
</script>

{#each menuGroups(menu, app.skin, shows) as group, index (index)}
    {#if index}<div class="separator" data-part="menu-separator" role="separator"></div>{/if}
    {#each group as id (id)}{@render control(id)}{/each}
{/each}

<style>
    .separator { height: 1px; flex: none; margin: 3px 4px; background: var(--border); }
</style>
