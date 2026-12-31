<script lang="ts">
    // Los botones de una barra en el orden que diga el tema instalable, o el de
    // fábrica. Un botón nunca sale de su barra (`theme-parts.json`).
    import type { Snippet } from 'svelte';
    import { app } from '../lib/appState.svelte';
    import { arrangeBar, isMenu, menuId, type BarId, type BarSide } from '../lib/skin-parts';
    import BarMenu from './BarMenu.svelte';

    interface Props {
        bar: BarId;
        /** Solo ese lado; sin él, los tres seguidos y separados. */
        side?: BarSide;
        /** Pinta un botón; `last`: es el último de la barra. */
        control: Snippet<[id: string, last: boolean]>;
    }
    let { bar, side, control }: Props = $props();
    const order = $derived(arrangeBar(bar, app.skin));
</script>

{#snippet items(list: string[], end: boolean)}
    {#each list as item, index (item)}
        {#if isMenu(item)}
            {@const menu = app.skin!.menus[menuId(item)]}
            <BarMenu id={item} label={menu.label} icon={menu.icon}>
                {#each menu.items as inside (inside)}{@render control(inside, false)}{/each}
            </BarMenu>
        {:else}{@render control(item, end && index === list.length - 1)}{/if}
    {/each}
{/snippet}

{#if side}{@render items(order[side], side === 'end')}{:else}
    {@render items(order.start, false)}
    {#if order.center.length}<span class="bar-gap" aria-hidden="true"></span>{@render items(order.center, false)}{/if}
    {#if order.end.length}<span class="bar-gap" aria-hidden="true"></span>{@render items(order.end, true)}{/if}
{/if}
