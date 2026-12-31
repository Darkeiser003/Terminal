<script lang="ts">
    // Barra superior: selector de entorno de la pestaña activa y accesos que la
    // versión Electron tenía en `#toolbar`. Los paneles de scripts, explorador,
    // proyectos y ajustes se añaden en las fases siguientes de la migración.

    import { app } from '../lib/appState.svelte';
    import { frameBottom } from '../lib/keep-inside';
    import BarItems from './BarItems.svelte';
    import ControlFace from './ControlFace.svelte';
    import { environmentGroupLabel, environmentLabel, keepShownOrder } from '../lib/command-palette';
    import { includesLocalized } from '../lib/localization';
    import { panels } from '../lib/panels.svelte';
    import { arrangeBar, isColumn } from '../lib/skin-parts';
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
        translateLabel(currentEnvironment?.label ?? app.activeTab?.label ?? '')
            || (app.environmentsLoaded ? '' : app.t('env.detecting', 'Detectando entornos…'))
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

    const centered = $derived(arrangeBar('toolbar', app.skin).center.length > 0);

    /** Los textos de los botones, solo si caben: si alguno se corta, se monta
     *  sobre otro o se sale, la barra entera pasa a iconos (`tight`). Un ancho
     *  fijo no servía: depende del idioma, de la letra y del tema. */
    let toolbar = $state<HTMLElement>();
    function fitLabels(): void {
        if (!toolbar) return;
        toolbar.classList.remove('tight');
        const edge = toolbar.getBoundingClientRect().right;
        const buttons = [...toolbar.querySelectorAll<HTMLElement>('button')].filter((button) => button.offsetParent && !button.closest('[data-part="menu"], [role="menu"], [role="listbox"]'));
        const boxes = buttons.map((button) => button.getBoundingClientRect());
        const crowded = toolbar.clientWidth <= 640 || boxes.some((box, index) => box.right > edge + 1 || (index > 0 && box.left < boxes[index - 1].right - 1))
            || [...toolbar.querySelectorAll('.panel-label')].some((label) => label.scrollWidth > label.clientWidth + 1);
        toolbar.classList.toggle('tight', crowded);
    }
    $effect(() => {
        const observer = new ResizeObserver(fitLabels);
        if (toolbar) observer.observe(toolbar);
        return () => observer.disconnect();
    });
    $effect(() => {
        void [app.skin, app.skinStyle, app.catalog, app.preferences, app.environments];
        const frame = requestAnimationFrame(fitLabels);
        return () => cancelAnimationFrame(frame);
    });

    /** Que la lista quepa en la ventana, esté donde esté su botón. Con la barra
     *  en un lado (tema instalable) sale junto a ella: la
     *  columna se desplaza y la recortaría. Va sola en su `{#if}`: Svelte borra
     *  de su primer nodo al último, y con este fuera de sitio se llevaba también
     *  la marca donde se pinta y la lista no volvía a abrirse. */
    function besideBar(node: HTMLElement): { destroy(): void } | void {
        const main = node.closest('main');
        const side = main?.dataset.toolbar;
        if (!main) return;
        if (side !== 'left' && side !== 'right') {
            // Cada lista se abre hacia el lado donde está su botón de fábrica:
            // movido a la otra punta de la barra, se saldría de la ventana.
            const { left, width } = node.getBoundingClientRect();
            const shift = Math.max(4, Math.min(left, innerWidth - width - 4)) - left;
            if (Math.abs(shift) >= 1) node.style.translate = `${shift / (Number(getComputedStyle(node).getPropertyValue('--ui-scale')) || 1)}px 0`;
            return;
        }
        const from = node.parentElement!.getBoundingClientRect();
        main.append(node);
        const scale = Number(getComputedStyle(node).zoom) || 1;
        const box = node.getBoundingClientRect();
        const left = side === 'left' ? Math.min(from.right + 6, innerWidth - box.width - 4) : from.left - box.width - 6;
        node.style.left = `${Math.max(4, left) / scale}px`;
        node.style.top = `${Math.max(4, Math.min(from.top, frameBottom() - box.height - 4)) / scale}px`;
        return { destroy: () => node.remove() };
    }
</script>

<!-- Cada botón con su nombre de `theme-parts.json`: el orden lo pone BarItems. -->
{#snippet control(id: string)}
    {#if id === 'environment'}
        {#if app.preferences?.showEnvironmentSelector !== false}<div class="env-container" data-control={id}>
            <button
                type="button"
                class="env-select"
                class:open={envMenuOpen}
                data-inventory={app.inventory ? 'detected' : 'quick'}
                disabled={(!app.environmentsLoaded && app.environments.length === 0) || !app.activeTabId || switchingTabId !== null}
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
            {/if}
            {#if envMenuOpen}
                <div
                    class="env-menu"
                    data-part="menu"
                    use:besideBar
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
    {:else if id === 'refresh'}
        {#if app.preferences?.showRefreshButton !== false}<button
            type="button"
            data-control={id}
            class="icon"
            data-testid="refresh-environments"
            aria-busy={!app.environmentsLoaded}
            data-tip={app.environmentsLoaded ? app.t('env.refresh', 'Volver a detectar entornos') : app.t('env.detecting', 'Detectando entornos…')}
            aria-label={app.t('env.refresh', 'Volver a detectar entornos')}
            onclick={() => app.refreshEnvironments()}
        ><ControlFace {id} label={app.t('env.refresh', 'Volver a detectar entornos')}>{#snippet icon()}<span class="face-icon">⟳</span>{/snippet}</ControlFace></button>{/if}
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
    {:else if id === 'favorites'}
        {#if app.preferences?.showEnvironmentSelector !== false && favoriteRepls.length > 0}<div class="repl-favorites" data-control={id}>{#each favoriteRepls as environment (environment.id)}
            <button type="button" class="repl-favorite" title={app.t('palette.action.openRepl', 'Abrir {name} en una pestaña nueva').replace('{name}', environment.label)} onclick={() => app.createTab(environment.id)}>★ {environment.label.replace(' · REPL', '')}</button>
        {/each}</div>{/if}
    {:else if id === 'projects'}
        {#if app.preferences?.showProjectsPanel !== false}<button
            type="button"
            data-panel-toggle
            data-control={id}
            data-testid="toolbar-projects"
            data-tip={app.t('toolbar.projects', 'Proyectos')}
            aria-label={app.t('toolbar.projects', 'Proyectos')}
            aria-expanded={panels.isOpen('projects')}
            class:active={panels.isOpen('projects')}
            onclick={() => {
                if (panels.toggle('projects')) onOpenProjects();
            }}
        >
            <ControlFace {id} label={app.t('toolbar.projects', 'Proyectos')} iconClass="panel-icon" labelClass="panel-label">
                {#snippet icon()}<svg class="panel-icon face-icon" viewBox="0 0 16 16" aria-hidden="true"><path d="M1.75 4.25a1 1 0 0 1 1-1h3.4l1.5 1.6h5.6a1 1 0 0 1 1 1v6.4a1 1 0 0 1-1 1h-10.5a1 1 0 0 1-1-1z" /></svg>{/snippet}
            </ControlFace>
        </button>{/if}
    {:else if id === 'library'}
        {#if app.preferences?.showScriptsPanel !== false}<button
            type="button"
            data-panel-toggle
            data-control={id}
            data-testid="toolbar-library"
            data-tip={app.t('toolbar.scripts', 'Biblioteca')}
            aria-label={app.t('toolbar.scripts', 'Biblioteca')}
            aria-expanded={panels.isOpen('scripts')}
            class:active={panels.isOpen('scripts')}
            onclick={() => {
                if (panels.toggle('scripts')) onOpenScripts();
            }}
        >
            <ControlFace {id} label={app.t('toolbar.scripts', 'Biblioteca')} iconClass="panel-icon" labelClass="panel-label">
                {#snippet icon()}<svg class="panel-icon face-icon" viewBox="0 0 16 16" aria-hidden="true"><path d="M3.25 2.5h8.5a.75.75 0 0 1 .75.75v10.25h-8.5a.75.75 0 0 1-.75-.75zM3.25 12.75a1 1 0 0 1 1-1h8.25M5.75 5.25h4.5M5.75 7.75h3" /></svg>{/snippet}
            </ControlFace>
        </button>{/if}
    {:else if id === 'dependencies'}
        {#if app.preferences?.showDependenciesPanel !== false}<button
            type="button"
            data-panel-toggle
            data-control={id}
            data-testid="toolbar-dependencies"
            data-tip={app.t('toolbar.deps', 'Entorno y dependencias')}
            aria-label={app.t('toolbar.deps', 'Entorno y dependencias')}
            aria-expanded={panels.isOpen('deps')}
            class:active={panels.isOpen('deps')}
            onclick={() => {
                if (panels.toggle('deps')) onOpenDeps();
            }}
        >
            <ControlFace {id} label={app.t('toolbar.deps', 'Entorno y dependencias')} iconClass="panel-icon" labelClass="panel-label">
                {#snippet icon()}<svg class="panel-icon face-icon" viewBox="0 0 16 16" aria-hidden="true"><path d="M8 1.75 13.5 4.6v6.8L8 14.25 2.5 11.4V4.6zM2.5 4.6 8 7.45l5.5-2.85M8 7.45v6.8" /></svg>{/snippet}
            </ControlFace>
        </button>{/if}
    {:else if id === 'settings'}
        <button
            type="button"
            data-panel-toggle
            data-control={id}
            data-testid="toolbar-settings"
            data-tip={app.t('toolbar.settings', 'Ajustes')}
            aria-label={app.t('toolbar.settings', 'Ajustes')}
            aria-expanded={panels.isOpen('settings')}
            class:active={panels.isOpen('settings')}
            onclick={() => {
                if (panels.toggle('settings')) onOpenSettings();
            }}
        >
            <ControlFace {id} label={app.t('toolbar.settings', 'Ajustes')} iconClass="panel-icon" labelClass="panel-label">
                {#snippet icon()}<svg class="panel-icon face-icon" viewBox="0 0 16 16" aria-hidden="true"><path d="M2 4.5h7M12 4.5h2M2 11.5h2M7 11.5h7" /><circle cx="10.5" cy="4.5" r="1.5" /><circle cx="5.5" cy="11.5" r="1.5" /></svg>{/snippet}
            </ControlFace>
        </button>
    {:else if id === 'language'}
        {#if app.preferences?.showLanguageButton !== false}<div class="lang-container">
            <button
                type="button"
            data-control={id}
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
                <ControlFace {id} label={app.t('toolbar.language', 'Cambiar idioma')}>{#snippet icon()}<svg class="face-icon" viewBox="0 0 16 16" aria-hidden="true" width="15" height="15">
                    <path
                        d="M8 1.5a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13zM2.5 8a5.48 5.48 0 0 1 1.05-3.25h8.9a5.48 5.48 0 0 1 1.05 3.25 5.48 5.48 0 0 1-1.05 3.25h-8.9A5.48 5.48 0 0 1 2.5 8zM8 2.6c1.1 1.45 1.75 3.4 1.75 5.4S9.1 11.95 8 13.4C6.9 11.95 6.25 10 6.25 8S6.9 3.4 8 2.6z"
                        fill="currentColor"
                    />
                </svg>{/snippet}</ControlFace>
            </button>

            {#if langMenuOpen}
                <div
                    class="lang-backdrop"
                    onmousedown={() => (langMenuOpen = false)}
                    role="presentation"
                ></div>
            {/if}
            {#if langMenuOpen}
                <div class="lang-menu" data-part="menu" role="menu" use:besideBar>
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
    {/if}
{/snippet}

<div class="toolbar" data-part="toolbar" data-column={isColumn(app.skin?.layout.toolbar) ? '' : undefined} bind:this={toolbar}>
    <div class="toolbar-group grow"><BarItems bar="toolbar" side="start" {control} /></div>
    {#if centered}<div class="toolbar-group"><BarItems bar="toolbar" side="center" {control} /></div>{/if}
    <div class="toolbar-group" class:balanced={centered}><BarItems bar="toolbar" side="end" {control} /></div>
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
        flex: 0 0 var(--toolbar-size, 40px);
        align-items: center;
        gap: 8px;
        height: var(--toolbar-size, 40px);
        min-height: var(--toolbar-size, 40px);
        padding: 0 10px;
        background: var(--surface-alt);
        border-bottom: 1px solid var(--border);
        color: var(--text);
        font-size: calc(12px * var(--letters, 1));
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

    /* Con botones en el centro, los dos lados miden lo mismo. */
    .toolbar-group.balanced {
        flex: 1 1 0;
        justify-content: flex-end;
    }

    /* El selector y los favoritos crecen en su sitio; en otro, su ancho. */
    .toolbar-group:not(.grow) > .env-container { flex: 0 1 240px; width: auto; }
    .toolbar-group:not(.grow) > .repl-favorites { flex: 0 1 auto; width: auto; max-width: 320px; }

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
        font-size: calc(12px * var(--letters, 1));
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
        background: var(--surface-alt);
    }

    .env-search input {
        width: 100%;
        min-width: 0;
        border: 0;
        outline: 0;
        color: inherit;
        font: inherit;
        background: transparent;
        line-height: 1.2;
    }

    .env-group-title {
        padding: 5px 8px 4px;
        color: color-mix(in srgb, currentColor 75%, transparent);
        font-size: calc(11px * var(--letters, 1));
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
        font-size: calc(11px * var(--letters, 1));
    }

    .env-copy small {
        color: var(--muted);
        font-size: calc(11px * var(--letters, 1));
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
        font-size: calc(12px * var(--letters, 1));
        line-height: 1.2;
        white-space: nowrap;
        cursor: pointer;
    }

    .toolbar-group > :global(button[data-panel-toggle]) {
        overflow: hidden;
        text-overflow: ellipsis;
    }

    .toolbar :global(.panel-icon) {
        display: none;
        width: 15px;
        height: 15px;
        flex: 0 0 auto;
    }

    .toolbar :global(.panel-icon path),
    .toolbar :global(.panel-icon circle) {
        fill: none;
        stroke: currentColor;
        stroke-width: 1.3;
        stroke-linecap: round;
        stroke-linejoin: round;
    }

    .toolbar :global(.panel-label) {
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
        font-size: calc(11px * var(--letters, 1));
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

    button[data-tip].active::after {
        content: none;
    }

    button.icon[data-tip]:hover::after,
    button.icon[data-tip]:focus-visible::after {
        opacity: 1;
        visibility: visible;
        transition: opacity 0.1s ease 0.2s;
    }

    /* Barra sin sitio (`fitLabels`): los cuatro botones de panel pasan a icono
       en vez de quedarse en «Pro…», «Bib…», y el selector de entorno recupera
       el sitio. El título y el nombre accesible siguen siendo la etiqueta. */
    .toolbar:global(.tight) > .toolbar-group > :global(button[data-panel-toggle]) {
        display: grid;
        place-items: center;
        padding: 4px 7px;
        /* Sin etiqueta no hay nada que cortar, y el aviso sale fuera. */
        overflow: visible;
    }

    .toolbar:global(.tight) > .toolbar-group > :global(button[data-panel-toggle]:hover::after),
    .toolbar:global(.tight) > .toolbar-group > :global(button[data-panel-toggle]:focus-visible::after) {
        opacity: 1;
        visibility: visible;
        transition: opacity 0.1s ease 0.2s;
    }

    .toolbar:global(.tight) > .toolbar-group > :global(button[data-panel-toggle] .panel-icon) {
        display: block;
    }

    .toolbar:global(.tight) > .toolbar-group > :global(button[data-panel-toggle] .panel-label) {
        display: none;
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

    /* Detectando: se atenúa la flecha, no el aviso que lo dice. */
    button.icon[aria-busy='true'] > :global(*) {
        opacity: 0.45;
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
        max-height: calc(100vh / var(--ui-scale, 1) - var(--toolbar-size, 40px) - 6px - 10px);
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
        font-size: calc(12px * var(--letters, 1));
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
        font-size: calc(14px * var(--letters, 1));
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
        font-size: calc(12px * var(--letters, 1));
        color: var(--accent);
    }
</style>
