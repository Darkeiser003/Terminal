<script lang="ts">
    // La barra de arriba del editor de temas: todo lo que cambia de aspecto en la
    // terminal. Pulsar una parte la enseña y saca sus opciones.
    import { app } from "../lib/appState.svelte";
    import { groupLabel, SKIN_GROUPS, viewLabel, type SkinView } from "../lib/skin-labels";

    let { view, groups = SKIN_GROUPS, onpick }: { view: SkinView; groups?: readonly (typeof SKIN_GROUPS)[number][]; onpick: (view: SkinView) => void } = $props();
    const t = app.t.bind(app);
</script>

<div class="views" role="tablist" aria-label={t("skin.edit.views", "Partes del tema")}>
    {#each groups as [group, views] (group)}
        <span class="group">{groupLabel(t, group)}</span>
        <span class="row">
            {#each views as id (id)}
                <button type="button" role="tab" aria-selected={view === id} data-testid={`skin-view-${id}`} onclick={() => onpick(id)}>{viewLabel(t, id)}</button>
            {/each}
        </span>
    {/each}
</div>

<style>
    .views { display: grid; grid-template-columns: auto minmax(0, 1fr); align-items: center; gap: 6px 12px; }
    .group { color: var(--muted); font-size: calc(11px * var(--letters, 1)); }
    .row { display: flex; flex-wrap: wrap; gap: 6px; }
    @media (max-width: 720px) { .views { grid-template-columns: minmax(0, 1fr); } }

    button {
        min-height: 28px;
        padding: 4px 9px;
        border: 1px solid var(--border);
        border-radius: 4px;
        background: var(--surface-alt);
        color: var(--text);
        font: inherit;
        font-size: calc(11px * var(--letters, 1));
        cursor: pointer;
    }

    button:hover { border-color: var(--accent); }
    button[aria-selected="true"] { border-color: var(--accent); background: var(--accent-soft); font-weight: 700; }
</style>
