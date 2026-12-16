<script lang="ts">
    // Barra superior: selector de entorno de la pestaña activa y accesos que la
    // versión Electron tenía en `#toolbar`. Los paneles de scripts, explorador,
    // proyectos y ajustes se añaden en las fases siguientes de la migración.

    import { app } from '../lib/appState.svelte';
    import { environmentGroupLabel, environmentLabel, keepShownOrder } from '../lib/command-palette';
    import { includesLocalized } from '../lib/localization';
    import { panels } from '../lib/panels.svelte';
    import type { Environment } from '../lib/types';

    interface Props {
        /** Se llama cuando el panel de dependencias pasa a estar abierto. La
         *  lista se vuelve a pedir CADA vez, no solo la primera: lo que el
         *  usuario haya instalado desde aquí mientras tanto debe dejar de
         *  ofrecerse como "Instalar" al volver a mirar. */
        onOpenDeps: () => void;
        /** Igual que el de dependencias: las preferencias se releen cada vez
         *  que se abre, porque el archivo puede haber cambiado por fuera. */
        onOpenSettings: () => void;
        /** El escaneo se rehace cada vez que se abre: la carpeta pudo cambiar
         *  desde fuera, y en «Aquí» la pestaña activa puede ser otra. */
        onOpenScripts: () => void;
        /** El estado se relee cada vez: la carpeta de proyectos pudo cambiar y
         *  lo clonado también. */
        onOpenProjects: () => void;
    }

    let { onOpenDeps, onOpenSettings, onOpenScripts, onOpenProjects }: Props = $props();

    let envMenuOpen = $state(false);
    let envQuery = $state('');
    let langMenuOpen = $state(false);
    /** No se deben lanzar dos respawns sobre la misma pestaña: el segundo
     *  mataría la sesión que el primer clic todavía está inicializando y el
     *  usuario acabaría viendo una espera artificial o un banner mezclado. */
    let switchingTabId = $state<string | null>(null);

    const flags: Record<string, string> = {
        auto: '🌐',
        en: '🇺🇸',
        es: '🇪🇸',
        fr: '🇫🇷',
        de: '🇩🇪',
        it: '🇮🇹',
        pt: '🇵🇹',
        ru: '🇷🇺',
        zh: '🇨🇳',
        ja: '🇯🇵',
        ko: '🇰🇷',
        uk: '🇺🇦',
        pl: '🇵🇱',
        ro: '🇷🇴',
        ar: '🇸🇦',
        hi: '🇮🇳'
    };

    const currentLang = $derived(app.preferences?.language ?? 'en');

    const languageOptions = $derived.by(() => {
        const available = app.languages.length > 0 ? app.languages : [
            { id: 'auto', label: 'Automático (sistema)', englishLabel: 'Automatic' },
            { id: 'en', label: 'English', englishLabel: 'English' },
            { id: 'es', label: 'Español', englishLabel: 'Spanish' },
            { id: 'fr', label: 'Français', englishLabel: 'French' },
            { id: 'de', label: 'Deutsch', englishLabel: 'German' },
            { id: 'it', label: 'Italiano', englishLabel: 'Italian' },
            { id: 'pt', label: 'Português', englishLabel: 'Portuguese' },
            { id: 'ru', label: 'Русский', englishLabel: 'Russian' },
            { id: 'zh', label: '中文', englishLabel: 'Chinese' },
            { id: 'ja', label: '日本語', englishLabel: 'Japanese' },
            { id: 'ko', label: '한국어', englishLabel: 'Korean' },
            { id: 'uk', label: 'Українська', englishLabel: 'Ukrainian' },
            { id: 'pl', label: 'Polski', englishLabel: 'Polish' },
            { id: 'ro', label: 'Română', englishLabel: 'Romanian' },
            { id: 'ar', label: 'العربية', englishLabel: 'Arabic' },
            { id: 'hi', label: 'हिन्दी', englishLabel: 'Hindi' }
        ];
        return available.map((item) => ({
            ...item,
            label: item.id === 'auto' ? app.t('settings.languageAuto', 'Automático (sistema)') : item.label,
            flag: flags[item.id] ?? '🌐'
        }));
    });

    async function selectLanguage(langId: string): Promise<void> {
        langMenuOpen = false;
        await app.savePreferences({ language: langId });
    }

    /** Ids de los entornos tal como estaban al abrir el menú (`null` cerrado).
     *  Lo que el inventario publique con el menú abierto (WSL llega unos
     *  segundos después que el resto) va al final, en grupos propios, y no
     *  mueve la opción que el usuario está a punto de pulsar. Al volver a
     *  abrirlo, todo en su grupo. */
    let shownIds = $state<string[] | null>(null);

    /** Los entornos agrupados como los pinta el desplegable, en el orden en
     *  que llegaron del backend. No usamos el `<select>` nativo: WebKitGTK
     *  abre su lista a todo el ancho de la ventana y no permite darle una
     *  apariencia coherente con el resto de la aplicación. */
    const grouped = $derived.by(() => {
        const groups = new Map<string, { group: string; envs: Environment[] }>();
        const needle = envQuery.trim();
        const shown = shownIds ? new Set(shownIds) : null;
        for (const env of keepShownOrder(app.environments, (item) => item.id, shownIds)) {
            if (needle && ![env.label, env.language ?? '', env.group]
                .some((text) => includesLocalized(text, needle, app.catalog.language))) continue;
            const key = shown && !shown.has(env.id) ? `${env.group}\u0000nuevos` : env.group;
            const section = groups.get(key);
            if (section) section.envs.push(env);
            else groups.set(key, { group: env.group, envs: [env] });
        }
        return [...groups.entries()];
    });

    const favoriteIds = $derived(new Set((app.preferences?.favoriteReplIds ?? '').split(',').filter(Boolean)));
    const favoriteRepls = $derived(app.environments.filter((env) => env.repl && env.available && favoriteIds.has(env.id)));

    async function toggleFavorite(environment: Environment): Promise<void> {
        const next = new Set(favoriteIds);
        if (next.has(environment.id)) next.delete(environment.id);
        else if (next.size < 24) next.add(environment.id);
        await app.savePreferences({ favoriteReplIds: [...next].join(',') });
    }

    // La paleta de comandos nombra los entornos igual que este selector: la
    // traducción de grupos y etiquetas vive en un único sitio.
    const translate = (key: string, fallback: string) => app.t(key, fallback);

    function translateGroup(group: string): string {
        return environmentGroupLabel(group, translate);
    }

    function translateLabel(label: string): string {
        return environmentLabel(label, translate);
    }

    const currentEnvironment = $derived(
        app.environments.find((environment) => environment.id === app.activeTab?.envId)
    );

    const currentEnvironmentLabel = $derived(
        !app.environmentsLoaded
            ? app.t('env.detecting', 'Detectando entornos…')
            : translateLabel(currentEnvironment?.label ?? app.activeTab?.label ?? '')
    );

    async function selectEnvironment(environment: Environment): Promise<void> {
        const tabId = app.activeTabId;
        if (!tabId || !environment.available || switchingTabId === tabId) return;
        envMenuOpen = false;
        switchingTabId = tabId;
        try {
            await app.switchEnvironment(tabId, environment.id);
        } finally {
            switchingTabId = null;
        }
    }
</script>

<div class="toolbar">
    <div class="toolbar-group grow">
        {#if app.preferences?.showEnvironmentSelector !== false}<div class="env-container">
            <button
                type="button"
                class="env-select"
                class:open={envMenuOpen}
                data-inventory={app.inventory ? 'detected' : 'quick'}
                disabled={!app.environmentsLoaded || !app.activeTabId || switchingTabId !== null}
                aria-haspopup="listbox"
                aria-expanded={envMenuOpen}
                title={app.t('toolbar.environment', 'Entorno de la pestaña activa')}
                onkeydown={(event) => {
                    if (event.key === 'Escape') envMenuOpen = false;
                }}
                onclick={(event) => {
                    event.stopPropagation();
                    langMenuOpen = false;
                    envMenuOpen = !envMenuOpen;
                    shownIds = envMenuOpen ? app.environments.map((environment) => environment.id) : null;
                }}
            >
                <span class="env-current">{currentEnvironmentLabel}</span>
                <span class="env-chevron" aria-hidden="true">
                    <svg viewBox="0 0 12 12" width="12" height="12">
                        <path d="M2.25 4.25 6 8l3.75-3.75" />
                    </svg>
                </span>
            </button>

            {#if envMenuOpen}
                <div
                    class="env-backdrop"
                    onmousedown={() => (envMenuOpen = false)}
                    role="presentation"
                ></div>
                <div
                    class="env-menu"
                    role="listbox"
                    aria-label={app.t('toolbar.environment', 'Entorno de la pestaña activa')}
                >
                    <label class="env-search">
                        <span aria-hidden="true">⌕</span>
                        <input bind:value={envQuery} placeholder={app.t('env.search', 'Buscar shell o REPL…')} autocomplete="off" />
                    </label>
                    {#each grouped as [key, { group, envs }] (key)}
                        <section class="env-group">
                            <div class="env-group-title">{translateGroup(group)}</div>
                            {#each envs as environment (environment.id)}
                                <div
                                    role="option"
                                    data-testid="environment-option"
                                    data-environment-id={environment.id}
                                    tabindex={environment.available ? 0 : -1}
                                    class="env-item"
                                    class:selected={environment.id === app.activeTab?.envId}
                                    aria-disabled={!environment.available || switchingTabId !== null}
                                    aria-selected={environment.id === app.activeTab?.envId}
                                    title={translateLabel(environment.note ?? environment.label)}
                                    onclick={() => void selectEnvironment(environment)}
                                    onkeydown={(event) => { if (event.key === 'Enter' || event.key === ' ') void selectEnvironment(environment); }}
                                >
                                    <span
                                        class="env-status"
                                        class:available={environment.available}
                                        aria-hidden="true"
                                    ></span>
                                    <span class="env-copy">
                                        <strong>{translateLabel(environment.label)}</strong>
                                        {#if environment.note && !environment.available}
                                            <small>{translateLabel(environment.note)}</small>
                                        {/if}
                                    </span>
                                    {#if environment.id === app.activeTab?.envId}
                                        <span class="env-check" aria-hidden="true">✓</span>
                                    {/if}
                                    {#if environment.repl && environment.available}
                                        <button type="button" class="env-favorite" class:selected={favoriteIds.has(environment.id)} title={app.t('env.favorite', 'Fijar REPL')} onclick={(event) => { event.stopPropagation(); void toggleFavorite(environment); }}>★</button>
                                    {/if}
                                </div>
                            {/each}
                        </section>
                    {/each}
                </div>
            {/if}
        </div>{/if}

        {#if app.preferences?.showRefreshButton !== false}<button
            type="button"
            class="icon"
            data-testid="refresh-environments"
            data-tip={app.t('env.refresh', 'Volver a detectar entornos')}
            aria-label={app.t('env.refresh', 'Volver a detectar entornos')}
            onclick={() => app.refreshEnvironments()}
        >⟳</button>{/if}
        {#if app.appInfo?.processElevated}
            <!-- Solo el escudo, junto al selector de entorno: dice de dónde
                 salen las pestañas sin meterse entre los botones de paneles
                 (allí desplazaba «Ajustes»). El título de la ventana también
                 empieza por «Administrador:». -->
            <span
                class="admin-badge"
                data-testid="toolbar-admin-badge"
                role="img"
                aria-label={app.t('toolbar.adminBadge', 'Administrador')}
                title={app.t('toolbar.adminBadgeHint', 'WTerminal se ejecuta como administrador: todas sus pestañas lo son.')}
            >
                <svg viewBox="0 0 16 16" aria-hidden="true">
                    <path d="M8 1.5 2.5 3.6v4.1c0 3.2 2.3 5.9 5.5 6.8 3.2-.9 5.5-3.6 5.5-6.8V3.6z" fill="currentColor" />
                </svg>
            </span>
        {/if}
        {#if app.preferences?.showEnvironmentSelector !== false && favoriteRepls.length > 0}<div class="repl-favorites">{#each favoriteRepls as environment (environment.id)}
            <button type="button" class="repl-favorite" title={`Abrir ${environment.label}`} onclick={() => app.createTab(environment.id)}>★ {environment.label.replace(' · REPL', '')}</button>
        {/each}</div>{/if}
    </div>

    <div class="toolbar-group">
        {#if app.preferences?.showProjectsPanel !== false}<button
            type="button"
            data-panel-toggle
            data-testid="toolbar-projects"
            data-tip={app.t('toolbar.projects', 'Proyectos')}
            aria-label={app.t('toolbar.projects', 'Proyectos')}
            class:active={panels.isOpen('projects')}
            onclick={() => {
                if (panels.toggle('projects')) onOpenProjects();
            }}
        >
            <svg class="panel-icon" viewBox="0 0 16 16" aria-hidden="true"><path d="M1.75 4.25a1 1 0 0 1 1-1h3.4l1.5 1.6h5.6a1 1 0 0 1 1 1v6.4a1 1 0 0 1-1 1h-10.5a1 1 0 0 1-1-1z" /></svg>
            <span class="panel-label">{app.t('toolbar.projects', 'Proyectos')}</span>
        </button>{/if}

        {#if app.preferences?.showScriptsPanel !== false}<button
            type="button"
            data-panel-toggle
            data-testid="toolbar-library"
            data-tip={app.t('toolbar.scripts', 'Biblioteca')}
            aria-label={app.t('toolbar.scripts', 'Biblioteca')}
            class:active={panels.isOpen('scripts')}
            onclick={() => {
                if (panels.toggle('scripts')) onOpenScripts();
            }}
        >
            <svg class="panel-icon" viewBox="0 0 16 16" aria-hidden="true"><path d="M3.25 2.5h8.5a.75.75 0 0 1 .75.75v10.25h-8.5a.75.75 0 0 1-.75-.75zM3.25 12.75a1 1 0 0 1 1-1h8.25M5.75 5.25h4.5M5.75 7.75h3" /></svg>
            <span class="panel-label">{app.t('toolbar.scripts', 'Biblioteca')}</span>
        </button>{/if}

        {#if app.preferences?.showDependenciesPanel !== false}<button
            type="button"
            data-panel-toggle
            data-testid="toolbar-dependencies"
            data-tip={app.t('toolbar.deps', 'Entorno y dependencias')}
            aria-label={app.t('toolbar.deps', 'Entorno y dependencias')}
            class:active={panels.isOpen('deps')}
            onclick={() => {
                if (panels.toggle('deps')) onOpenDeps();
            }}
        >
            <svg class="panel-icon" viewBox="0 0 16 16" aria-hidden="true"><path d="M8 1.75 13.5 4.6v6.8L8 14.25 2.5 11.4V4.6zM2.5 4.6 8 7.45l5.5-2.85M8 7.45v6.8" /></svg>
            <span class="panel-label">{app.t('toolbar.deps', 'Entorno y dependencias')}</span>
        </button>{/if}

        <!-- El botón del chat de agentes ya no va aquí: está al final de la
             fila de pestañas, con un icono (TabBar.svelte, 14-11). -->

        <button
            type="button"
            data-panel-toggle
            data-testid="toolbar-settings"
            data-tip={app.t('toolbar.settings', 'Ajustes')}
            aria-label={app.t('toolbar.settings', 'Ajustes')}
            class:active={panels.isOpen('settings')}
            onclick={() => {
                if (panels.toggle('settings')) onOpenSettings();
            }}
        >
            <svg class="panel-icon" viewBox="0 0 16 16" aria-hidden="true"><path d="M2 4.5h7M12 4.5h2M2 11.5h2M7 11.5h7" /><circle cx="10.5" cy="4.5" r="1.5" /><circle cx="5.5" cy="11.5" r="1.5" /></svg>
            <span class="panel-label">{app.t('toolbar.settings', 'Ajustes')}</span>
        </button>

        <!-- Selector rápido de idioma -->
        {#if app.preferences?.showLanguageButton !== false}<div class="lang-container">
            <button
                type="button"
                class="icon lang-btn"
                class:active={langMenuOpen}
                data-tip={app.t('toolbar.language', 'Cambiar idioma')}
                aria-label={app.t('toolbar.language', 'Cambiar idioma')}
                onclick={(e) => {
                    e.stopPropagation();
                    envMenuOpen = false;
                    langMenuOpen = !langMenuOpen;
                }}
            >
                <svg viewBox="0 0 16 16" aria-hidden="true" width="15" height="15">
                    <path
                        d="M8 1.5a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13zM2.5 8a5.48 5.48 0 0 1 1.05-3.25h8.9a5.48 5.48 0 0 1 1.05 3.25 5.48 5.48 0 0 1-1.05 3.25h-8.9A5.48 5.48 0 0 1 2.5 8zM8 2.6c1.1 1.45 1.75 3.4 1.75 5.4S9.1 11.95 8 13.4C6.9 11.95 6.25 10 6.25 8S6.9 3.4 8 2.6z"
                        fill="currentColor"
                    />
                </svg>
            </button>

            {#if langMenuOpen}
                <div
                    class="lang-backdrop"
                    onmousedown={() => (langMenuOpen = false)}
                    role="presentation"
                ></div>
                <div class="lang-menu" role="menu">
                    {#each languageOptions as item (item.id)}
                        <button
                            type="button"
                            role="menuitem"
                            class="lang-item"
                            class:selected={currentLang === item.id}
                            onclick={() => void selectLanguage(item.id)}
                        >
                            <span class="flag-icon">{item.flag}</span>
                            <span class="lang-label">{item.label}</span>
                            {#if currentLang === item.id}
                                <span class="check-mark">✓</span>
                            {/if}
                        </button>
                    {/each}
                </div>
            {/if}
        </div>{/if}
    </div>
</div>

<style>
    .admin-badge {
        display: inline-flex;
        flex: none;
        align-items: center;
        justify-content: center;
        width: 20px;
        height: 20px;
        color: var(--warning, #e0a030);
        cursor: default;
    }

    .admin-badge svg {
        width: 14px;
        height: 14px;
    }

    .toolbar {
        display: flex;
        /* Es una fila estructural del layout, no contenido flexible. Con el
           `flex-shrink: 1` implícito, abrir un explorador con mucho contenido
           podía quitarle altura y recortar los botones por arriba y abajo. */
        flex: 0 0 40px;
        align-items: center;
        gap: 8px;
        height: 40px;
        min-height: 40px;
        padding: 0 10px;
        background: var(--surface-alt);
        border-bottom: 1px solid var(--border);
        color: var(--text);
        font-size: 12px;
    }

    /* El selector y las etiquetas ceden espacio al estrechar la ventana;
       cada grupo conserva el mínimo que necesitan sus controles. */
    .toolbar-group {
        display: flex;
        align-items: center;
        gap: 6px;
        min-width: 0;
        flex: 0 1 auto;
    }

    /* base 0 (no "auto"): con base automática, el ancho del <select> lo fija su
       opción más larga (los nombres de imagen de Docker son enormes) y la barra
       se salía de la ventana empujando el resto fuera de la pantalla. */
    .toolbar-group.grow {
        flex: 1 1 0;
        /* El selector y refrescar tienen un tamaño mínimo real. El grupo
           debe reservarlo para no pintar esos controles sobre Proyectos. */
        min-width: min-content;
        /* El texto ya se recorta dentro de `.env-current`; dejar visible el
           desbordamiento permite que la lista flotante salga bajo la barra. */
        overflow: visible;
    }

    .env-select {
        display: flex;
        align-items: center;
        justify-content: space-between;
        flex: 1 1 0;
        width: 100%;
        min-width: 40px;
        gap: 8px;
        padding: 4px 6px;
        border: 1px solid var(--border);
        border-radius: 3px;
        background: var(--surface);
        color: var(--text);
        font: inherit;
        font-size: 12px;
        text-align: left;
    }

    .env-container {
        position: relative;
        display: flex;
        flex: 1 1 0;
        width: 0;
        min-width: 40px;
    }

    .env-current {
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .env-chevron {
        display: grid;
        width: 16px;
        height: 16px;
        flex: 0 0 auto;
        place-items: center;
        color: var(--muted);
        transition: transform 0.15s ease;
    }

    .env-chevron svg {
        display: block;
        overflow: visible;
    }

    .env-chevron path {
        fill: none;
        stroke: currentColor;
        stroke-linecap: round;
        stroke-linejoin: round;
        stroke-width: 1.4;
    }

    .env-select.open .env-chevron {
        transform: rotate(180deg);
    }

    .env-backdrop {
        position: fixed;
        inset: 0;
        z-index: 60;
    }

    .env-menu {
        position: absolute;
        top: calc(100% + 6px);
        left: 0;
        z-index: 61;
        /* Entre `--ui-scale`: el zoom de la barra también agranda vw y vh
           (ver `.lang-menu`). */
        width: min(480px, calc(100vw / var(--ui-scale, 1) - 20px));
        min-width: 0;
        max-width: calc(100vw / var(--ui-scale, 1) - 20px);
        max-height: min(calc(70vh / var(--ui-scale, 1)), 480px);
        overflow-x: hidden;
        overflow-y: auto;
        padding: 5px;
        border: 1px solid var(--border);
        border-radius: 6px;
        background: var(--surface);
        box-shadow: 0 10px 28px rgba(0, 0, 0, 0.55);
    }

    .env-group + .env-group {
        margin-top: 4px;
        padding-top: 4px;
        border-top: 1px solid var(--border);
    }

    .env-search {
        display: flex;
        align-items: center;
        gap: 6px;
        margin: 2px 2px 6px;
        padding: 5px 7px;
        border: 1px solid var(--border);
        border-radius: 4px;
        color: var(--muted);
        background: var(--surface-alt);
    }

    .env-search input {
        width: 100%;
        min-width: 0;
        border: 0;
        outline: 0;
        color: var(--text);
        background: transparent;
        line-height: 1.2;
    }

    .env-group-title {
        padding: 5px 8px 4px;
        color: var(--muted);
        font-size: 10px;
        font-weight: 700;
        letter-spacing: 0.035em;
        text-transform: uppercase;
        line-height: 1.25;
    }

    .env-item {
        display: flex;
        align-items: center;
        width: 100%;
        min-width: 0;
        gap: 8px;
        padding: 6px 8px;
        border: 1px solid transparent;
        border-radius: 4px;
        background: transparent;
        text-align: left;
        line-height: 1.2;
    }

    .env-item:hover:not([aria-disabled="true"]) {
        border-color: var(--border);
        background: var(--surface-hover);
    }

    .env-item.selected {
        border-color: var(--accent);
        background: var(--accent-soft);
    }

    .env-item[aria-disabled="true"] {
        cursor: not-allowed;
        opacity: 0.58;
    }

    .env-favorite {
        flex: 0 0 auto;
        padding: 2px 4px;
        border: 0;
        color: var(--muted);
        background: transparent;
    }

    .env-favorite.selected { color: var(--favorite); }

    .repl-favorites {
        display: flex;
        flex: 1 1 0;
        width: 0;
        gap: 6px;
        min-width: 30px;
        overflow-x: auto;
        scrollbar-width: thin;
    }

    .repl-favorites::-webkit-scrollbar {
        height: 4px;
    }

    .repl-favorite {
        flex-shrink: 0;
        max-width: 130px;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
        color: var(--favorite);
    }

    .env-status {
        width: 6px;
        height: 6px;
        flex: 0 0 auto;
        border-radius: 50%;
        background: var(--muted);
    }

    .env-status.available {
        background: var(--online);
        box-shadow: 0 0 0 2px color-mix(in srgb, var(--online) 10%, transparent);
    }

    .env-copy {
        display: flex;
        overflow: hidden;
        min-width: 0;
        flex: 1 1 auto;
        flex-direction: column;
        gap: 2px;
    }

    .env-copy strong,
    .env-copy small {
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .env-copy strong {
        font-size: 11px;
        font-weight: 600;
    }

    .env-copy small {
        color: var(--muted);
        font-size: 9px;
    }

    .env-check {
        flex: 0 0 auto;
        color: var(--accent);
        font-weight: 700;
    }

    button {
        min-width: 0;
        padding: 4px 10px;
        border: 1px solid var(--border);
        border-radius: 3px;
        background: var(--surface);
        color: var(--text);
        font: inherit;
        font-size: 12px;
        line-height: 1.2;
        white-space: nowrap;
        cursor: pointer;
    }

    .toolbar-group:not(.grow) > button {
        overflow: hidden;
        text-overflow: ellipsis;
    }

    /* Barra estrecha (ventana pequeña o interfaz al 137 % o más): los cuatro
       botones de panel pasan a icono en vez de quedarse en «Pro…», «Bib…», y
       el selector de entorno recupera el sitio (antes se quedaba en «(»). El
       título y el nombre accesible siguen siendo la etiqueta. */
    .toolbar {
        container-type: inline-size;
    }

    .panel-icon {
        display: none;
        width: 15px;
        height: 15px;
        flex: 0 0 auto;
    }

    .panel-icon :global(path),
    .panel-icon :global(circle) {
        fill: none;
        stroke: currentColor;
        stroke-width: 1.3;
        stroke-linecap: round;
        stroke-linejoin: round;
    }

    .panel-label {
        overflow: hidden;
        text-overflow: ellipsis;
    }

    /* El aviso al pasar el ratón o al llegar con el teclado. El `title`
       nativo de WebView2 tarda, a veces no sale y se perdía al pasar entre
       botones pequeños pegados (14-11, Romen: «cuando los botones están
       reducidos el hover no se detecta y no muestra el mensaje»). Sale bajo
       el botón, sin taparlo, y no estorba al ratón. */
    button[data-tip] {
        position: relative;
    }

    button[data-tip]::after {
        content: attr(data-tip);
        position: absolute;
        top: calc(100% + 6px);
        left: 50%;
        z-index: 90;
        padding: 3px 8px;
        border: 1px solid var(--border);
        border-radius: 3px;
        background: var(--surface);
        box-shadow: 0 4px 12px rgb(0 0 0 / 35%);
        color: var(--text);
        font-size: 11px;
        font-weight: 400;
        white-space: nowrap;
        pointer-events: none;
        opacity: 0;
        visibility: hidden;
        transform: translateX(-50%);
    }

    /* El de idioma va pegado al borde derecho: su aviso, hacia dentro. */
    .lang-btn[data-tip]::after {
        right: 0;
        left: auto;
        transform: none;
    }

    button.icon[data-tip]:hover::after,
    button.icon[data-tip]:focus-visible::after {
        opacity: 1;
        visibility: visible;
        transition: opacity 0.1s ease 0.2s;
    }

    @container (max-width: 640px) {
        .toolbar-group:not(.grow) > button[data-panel-toggle] {
            display: grid;
            place-items: center;
            padding: 4px 7px;
            /* Sin etiqueta no hay nada que cortar, y el aviso sale fuera. */
            overflow: visible;
        }

        .toolbar-group:not(.grow) > button[data-panel-toggle]:hover::after,
        .toolbar-group:not(.grow) > button[data-panel-toggle]:focus-visible::after {
            opacity: 1;
            visibility: visible;
            transition: opacity 0.1s ease 0.2s;
        }

        .toolbar-group:not(.grow) > button[data-panel-toggle] .panel-icon {
            display: block;
        }

        .toolbar-group:not(.grow) > button[data-panel-toggle] .panel-label {
            display: none;
        }
    }

    button:hover {
        background: var(--surface-hover);
        border-color: var(--accent);
    }

    /* El botón del panel abierto se queda marcado: con la caja flotando sobre
       la terminal, es lo único que dice de dónde ha salido. */
    button.active {
        background: var(--accent-soft);
        border-color: var(--accent);
    }

    button.icon {
        padding: 4px 8px;
    }

    .lang-container {
        position: relative;
        display: inline-flex;
    }

    .lang-btn {
        display: flex;
        align-items: center;
        justify-content: center;
        padding: 4px 6px;
    }

    .lang-backdrop {
        position: fixed;
        inset: 0;
        z-index: 60;
    }

    /* Dieciséis idiomas miden unos 480 px: con la ventana por defecto en una
       pantalla pequeña, o con la interfaz agrandada, la lista se salía por
       abajo sin forma de llegar al final. Se queda dentro de la ventana (la
       barra está arriba: 40 px + 6 de separación) y hace scroll. La barra
       lleva `zoom: var(--ui-scale)` y el zoom también multiplica `vh` y `vw`
       (comprobado en Chromium 152): sin dividir, al 200 % «100vh» mide el
       doble de la ventana. */
    .lang-menu {
        position: absolute;
        top: calc(100% + 6px);
        right: 0;
        z-index: 61;
        display: flex;
        flex-direction: column;
        min-width: min(175px, calc(100vw / var(--ui-scale, 1) - 20px));
        max-width: calc(100vw / var(--ui-scale, 1) - 20px);
        max-height: calc(100vh / var(--ui-scale, 1) - 40px - 6px - 10px);
        overflow-x: hidden;
        overflow-y: auto;
        overscroll-behavior: contain;
        padding: 4px;
        border: 1px solid var(--border);
        border-radius: 5px;
        background: var(--surface);
        box-shadow: 0 8px 24px rgba(0, 0, 0, 0.5);
    }

    .lang-item {
        display: flex;
        flex: none;
        align-items: center;
        gap: 8px;
        padding: 6px 10px;
        border: none;
        border-radius: 3px;
        background: transparent;
        color: var(--text);
        font: inherit;
        font-size: 12px;
        text-align: left;
        cursor: pointer;
        transition: background 0.15s ease;
    }

    .lang-item:hover {
        background: var(--surface-hover);
    }

    .lang-item.selected {
        background: var(--accent-soft);
        font-weight: 600;
        color: var(--text);
    }

    .flag-icon {
        font-size: 14px;
        line-height: 1;
    }

    .lang-label {
        flex: 1 1 auto;
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .check-mark {
        font-size: 12px;
        color: var(--accent);
    }
</style>
