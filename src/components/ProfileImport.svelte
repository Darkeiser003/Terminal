<script lang="ts">
    // Importar un perfil por partes (20-12, Romen: «modularizar los perfiles…
    // programas, ofreciendo autoinstalar todos los programas que ya tenías
    // instalados»). Primero se ve qué trae el perfil y se eligen las partes;
    // después, lo que falta: los programas, cada uno con su «Instalar» y un
    // «Instalar todos» que los lanza de uno en uno, a la vista
    // (`install-queue.svelte.ts`); los repositorios que
    // quedan anclados para clonar; los scripts guardados al lado.
    import { onMount } from 'svelte';
    import * as api from '../lib/api';
    import { app } from '../lib/appState.svelte';
    import { installQueue } from '../lib/install-queue.svelte';
    import { partCount, PROFILE_PART_LABELS, PROFILE_PARTS, type ProfilePart } from '../lib/profile-parts';
    import type { ProfileProgramsOutcome, ProfileSummary, ProfileTransferResult } from '../lib/types';

    let { onImported }: { onImported: () => Promise<void> | void } = $props();

    let path = $state<string | null>(null);
    let summary = $state<ProfileSummary | null>(null);
    let chosen = $state<Set<ProfilePart>>(new Set());
    let busy = $state(false);
    let error = $state('');
    let result = $state<ProfileTransferResult | null>(null);
    let programs = $state<ProfileProgramsOutcome | null>(null);
    /** La lista viene de un perfil importado por su script al instalar. */
    let fromScript = $state(false);
    let host = $state<HTMLDivElement | null>(null);

    const name = $derived(path ? path.split(/[\\/]/).pop() ?? path : '');
    const available = $derived(summary ? PROFILE_PARTS.filter((part) => summary!.parts.includes(part)) : []);
    const missing = $derived((programs?.missing ?? []).filter((item) => !installQueue.installed.some(({ id }) => id === item.id)));

    function toggle(part: ProfilePart, on: boolean): void {
        const next = new Set(chosen);
        if (on) next.add(part);
        else next.delete(part);
        chosen = next;
    }

    /** Elige el archivo. El botón está con los demás de los perfiles, en Ajustes. */
    export async function pick(): Promise<void> {
        if (busy) return;
        error = '';
        const picked = await api.pickProfile().catch((cause) => {
            error = String(cause);
            return null;
        });
        if (!picked) return;
        busy = true;
        try {
            summary = await api.inspectProfile(picked);
            path = picked;
            chosen = new Set(PROFILE_PARTS.filter((part) => summary!.parts.includes(part)));
            result = null;
            programs = null;
        } catch (cause) {
            error = String(cause);
            summary = null;
            path = null;
        } finally {
            busy = false;
        }
    }

    function cancel(): void {
        if (fromScript) void api.profilePendingClear().catch(() => undefined);
        fromScript = false;
        path = null;
        summary = null;
        result = null;
        programs = null;
        error = '';
    }

    async function run(): Promise<void> {
        if (!path || chosen.size === 0) return;
        busy = true;
        error = '';
        try {
            const outcome = await api.importProfile(path, [...chosen]);
            if (!outcome.ok) {
                error = outcome.error ?? app.t('settings.profileImportFailed', 'No se pudo importar el perfil.');
                return;
            }
            result = outcome;
            programs = outcome.programs ?? null;
            summary = null;
            await onImported();
        } catch (cause) {
            error = String(cause);
        } finally {
            busy = false;
        }
    }

    async function recheck(): Promise<void> {
        if (!programs) return;
        busy = true;
        try {
            programs = await api.profileMissingPrograms(programs.ids);
        } catch (cause) {
            error = String(cause);
        } finally {
            busy = false;
        }
    }

    function openPanel(panel: 'deps' | 'projects'): void {
        window.dispatchEvent(new CustomEvent('winslim:open-panel', { detail: { panel } }));
    }

    // Un perfil importado por su script (`--import-profile`) deja sus
    // programas pendientes: se ofrecen aquí hasta cerrar la lista.
    onMount(() => {
        void api.profilePending().then((pending) => {
            if (!pending || result) return;
            const [profile, outcome] = pending;
            // Los del instalador (sin perfil) los instala `App`.
            if (!profile) return;
            path = profile;
            fromScript = true;
            programs = outcome;
            result = { ok: true, parts: ['programs'] };
            requestAnimationFrame(() => host?.scrollIntoView({ block: 'center' }));
        }).catch(() => undefined);
    });

    function partLabel(part: ProfilePart): string {
        return app.t(`profile.part.${part}`, PROFILE_PART_LABELS[part].label);
    }
</script>

<div class="profile-import" data-testid="profile-import" bind:this={host}>
    {#if summary}
        <div class="box" data-testid="profile-import-choose">
            <strong>{app.t('profile.importWhat', 'Qué importar de {name}').replace('{name}', name)}</strong>
            {#if available.length === 0}
                <small>{app.t('profile.importEmpty', 'Este perfil no trae nada que se pueda importar.')}</small>
            {:else}
                {#each available as part (part)}
                    <label class="check">
                        <input
                            type="checkbox"
                            data-testid={`profile-import-part-${part}`}
                            checked={chosen.has(part)}
                            onchange={(event) => toggle(part, event.currentTarget.checked)}
                        />
                        <span>
                            <strong>{partLabel(part)} <em>({partCount(summary as unknown as Record<string, number>, part)})</em></strong>
                            <small>{app.t(`profile.part.${part}Hint`, PROFILE_PART_LABELS[part].hint)}</small>
                        </span>
                    </label>
                {/each}
            {/if}
            <div class="row">
                <button type="button" data-testid="profile-import-run" disabled={busy || chosen.size === 0} onclick={run}>
                    {app.t('profile.importRun', 'Importar lo elegido')}
                </button>
                <button type="button" class="secondary" onclick={cancel}>{app.t('common.cancel', 'Cancelar')}</button>
            </div>
        </div>
    {/if}

    {#if result}
        <div class="box" data-testid="profile-import-result" data-parts={(result.parts ?? []).join(',')}>
            {#if fromScript}
                <strong data-testid="profile-import-from-script">{app.t('profile.fromScript', 'El perfil {name} se importó al instalar. Faltan sus programas:').replace('{name}', name)}</strong>
            {:else}
            <strong>{app.t('profile.imported', 'Perfil importado: {parts}.').replace('{parts}', (result.parts ?? []).map((part) => partLabel(part as ProfilePart)).join(', '))}</strong>
            {/if}

            {#if result.library}
                <small data-testid="profile-import-library">
                    {app.t('profile.libraryRestored', 'Biblioteca: {written} scripts guardados, {unchanged} ya estaban.')
                        .replace('{written}', String(result.library.written))
                        .replace('{unchanged}', String(result.library.unchanged))}
                    {#if result.library.renamed.length > 0}
                        {app.t('profile.libraryRenamed', 'Con otro del mismo nombre, guardados al lado («.perfil»): {names}.').replace('{names}', result.library.renamed.join(', '))}
                    {/if}
                </small>
            {/if}

            {#if result.projects}
                <small data-testid="profile-import-projects">
                    {app.t('profile.projectsRestored', 'Proyectos: {owners} perfiles y {repos} repositorios anclados.')
                        .replace('{owners}', String(result.projects.ownersAdded))
                        .replace('{repos}', String(result.projects.reposAdded))}
                    {#if result.projects.toClone.length > 0}
                        {app.t('profile.projectsToClone', 'Para clonar desde Proyectos › Anclados: {names}.').replace('{names}', result.projects.toClone.join(', '))}
                    {/if}
                </small>
                {#if result.projects.toClone.length > 0}
                    <div class="row"><button type="button" class="secondary" onclick={() => openPanel('projects')}>{app.t('profile.openProjects', 'Abrir Proyectos')}</button></div>
                {/if}
            {/if}

            {#if programs}
                {#if programs.missing === null}
                    <small data-testid="profile-import-programs-pending">
                        {app.t('profile.programsPending', 'Programas: el perfil trae {count}. Para saber cuáles faltan aquí, abre Entorno y dependencias, espera a que termine la comprobación y pulsa «Comprobar otra vez».').replace('{count}', String(programs.ids.length))}
                    </small>
                    <div class="row">
                        <button type="button" class="secondary" onclick={() => openPanel('deps')}>{app.t('profile.openDependencies', 'Abrir Entorno y dependencias')}</button>
                        <button type="button" class="secondary" data-testid="profile-import-recheck" disabled={busy} onclick={recheck}>{app.t('profile.recheck', 'Comprobar otra vez')}</button>
                    </div>
                {:else if missing.length === 0}
                    <small data-testid="profile-import-programs-done">
                        {app.t('profile.programsAllHere', 'Programas: ya tienes todos los del perfil ({count}).').replace('{count}', String(programs.ids.length))}
                    </small>
                {:else}
                    <small>
                        {app.t('profile.programsMissing', 'Programas: faltan {missing} de los {count} del perfil. Se instalan a la vista, en una pestaña, como desde Entorno y dependencias.')
                            .replace('{missing}', String(missing.length))
                            .replace('{count}', String(programs.ids.length))}
                    </small>
                    {#if !installQueue.current}
                        <div class="row">
                            <button type="button" data-testid="profile-import-install-all" onclick={() => installQueue.start(missing)}>
                                {app.t('profile.installAll', 'Instalar todos ({count})').replace('{count}', String(missing.length))}
                            </button>
                        </div>
                    {/if}
                    <ul class="missing">
                        {#each missing as item (item.id)}
                            <li>
                                <span>{item.label}</span>
                                <button type="button" class="secondary" data-testid={`profile-import-install-${item.id}`} disabled={Boolean(installQueue.current)} onclick={() => installQueue.start([item])}>
                                    {app.t('deps.install', 'Instalar')}
                                </button>
                            </li>
                        {/each}
                    </ul>
                {/if}
                {#if programs.unknown.length > 0}
                    <small>{app.t('profile.programsUnknown', 'Este catálogo no conoce: {ids}.').replace('{ids}', programs.unknown.join(', '))}</small>
                {/if}
            {/if}

            {#each result.warnings ?? [] as warning}
                <small class="warning">{warning}</small>
            {/each}
            <div class="row"><button type="button" class="secondary" data-testid="profile-import-close" onclick={cancel}>{app.t('common.close', 'Cerrar')}</button></div>
        </div>
    {/if}

    {#if error}<small class="warning" data-testid="profile-import-error">{error}</small>{/if}
</div>

<style>
    .profile-import {
        display: grid;
        gap: 8px;
    }
    /* Sin nada que enseñar no deja un hueco. */
    .profile-import:not(:has(*)) {
        display: none;
    }
    .box {
        display: grid;
        gap: 8px;
        padding: 10px 12px;
        border: 1px solid var(--border);
        border-radius: 8px;
        background: var(--surface-alt);
    }
    .box small {
        color: var(--muted);
    }
    .row {
        display: flex;
        flex-wrap: wrap;
        gap: 8px;
        align-items: center;
    }
    .missing {
        display: grid;
        gap: 4px;
        margin: 0;
        padding: 0;
        list-style: none;
        max-height: 260px;
        overflow: auto;
    }
    .missing li {
        display: flex;
        gap: 8px;
        align-items: center;
        justify-content: space-between;
    }
    .warning {
        color: var(--warning);
    }
    em {
        font-style: normal;
        color: var(--muted);
    }
</style>
