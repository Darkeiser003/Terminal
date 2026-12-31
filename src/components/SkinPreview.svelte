<script lang="ts">
    // La ventana en pequeño del editor de temas: las mismas piezas (`data-part` y
    // `data-control`) y el mismo CSS que tendrá la de verdad, sin nada detrás.
    // Pulsar una pieza la elige; arrastrar un botón lo cambia de sitio en su barra.
    // Va dentro de `data-protected` para que el tema puesto no la pinte a ella.
    import { onMount } from "svelte";
    import { app } from "../lib/appState.svelte";
    import { previewScope, shellPreferences, skinPreferences, skinSheet, windowCss } from "../lib/skin";
    import { partLabel, type SkinView } from "../lib/skin-labels";
    import { arrangeBar, BAR_SIDES, barSizes, COLOR_VARS, FACTORY_ICONS, iconPath, isContextMenu, isMenu, menuId, SHELLS, showsIcon, showsText, type BarId, type BarSide } from "../lib/skin-parts";
    import { hiddenMenuItems, TERMINAL_MENU_CONTROLS } from "../lib/terminal-menu";
    import { accentOnSoft, DEFAULT_ANSI_COLORS, highContrastPreferences, mix } from "../lib/theme";
    import type { Preferences, Skin } from "../lib/types";

    interface Props {
        skin: Skin;
        style: string;
        /** Las del usuario; el editor de estilos da su borrador. */
        preferences?: Preferences;
        /** Qué parte se ve; «colors» y «file» enseñan la ventana. */
        view: SkinView;
        selected: string;
        onselect: (part: string) => void;
        /** Sin esto, los botones no se arrastran. */
        onmove?: (bar: BarId, item: string, side: BarSide, index: number) => void;
    }
    let { skin, style, preferences = app.preferences!, view, selected, onselect, onmove }: Props = $props();

    /** El ancho con el que cabe entera cada parte: con menos se encoge, con más se estira. */
    const WIDTHS: Partial<Record<SkinView, number>> = { toolbar: 1000, tabs: 760, explorer: 300, chat: 340, menus: 760 };
    const needed = $derived(WIDTHS[view] ?? (SHELLS.includes(view) || ["terminal", "panels", "popups", "notices"].includes(view) ? 600 : 1100));
    let available = $state(0);
    let height = $state(0);
    const scale = $derived(Math.min(1, available / needed || 1));

    const uid = $props.id();
    const t = app.t.bind(app);
    // Los colores del estilo, todos: aquí se eligen aunque «Recolorear toda la
    // interfaz» esté apagado. El alto contraste, como lo tenga el usuario.
    const shown = $derived(highContrastPreferences(skinPreferences({ ...preferences, themeRecolorAll: true }, skin, style, app.themes)));
    const ansiOf = (colors: Preferences) => (colors.terminalAnsiColors?.length === 16 ? colors.terminalAnsiColors : DEFAULT_ANSI_COLORS);
    const colorsOf = (colors: Preferences, keys = Object.keys(COLOR_VARS)) => keys.map((key) => [COLOR_VARS[key], colors[key as keyof Preferences]] as const).filter(([, value]) => value);
    const css = (list: (readonly [string, unknown])[]) => list.map(([name, value]) => `${name}: ${value}`).join("; ");
    const variables = $derived(css([...colorsOf(shown), ["--surface-hover", mix(shown.uiSurfaceColor, shown.uiTextColor, 0.12)], ["--accent-on-soft", accentOnSoft(shown.accentColor, shown.accentSoftColor)], ...Object.entries(barSizes(skin))]));

    /** Lo que se escribe en cada clase de terminal, para verla con lo suyo. */
    const PROMPTS: Record<string, string> = { cmd: "C:\\WTerminal>", powershell: "PS C:\\WTerminal>", repl: ">>>" };
    const NAMES: Record<string, string> = { cmd: "cmd", powershell: "PowerShell", bash: "Ubuntu", repl: "Python" };
    const hiddenOptions = $derived(hiddenMenuItems(preferences.terminalMenuHidden));
    /** Las que el usuario tiene apagadas salen tenues: el tema también es para quien las tenga puestas. */
    const isOff = (id: string) => Boolean(TERMINAL_MENU_CONTROLS[id] && hiddenOptions.has(TERMINAL_MENU_CONTROLS[id]));

    const column = (edge: string) => edge === "left" || edge === "right";
    const vertical = (bar: BarId) => isContextMenu(bar) || ((bar === "toolbar" || bar === "tabs") && column(skin.layout[bar]));
    const flow = (edge: string) => ({ top: "column", bottom: "column-reverse", left: "row", right: "row-reverse" })[edge];

    let sheet: CSSStyleSheet | undefined;
    $effect(() => {
        // El CSS del autor se está escribiendo: a medias no debe romper nada.
        const next = skinSheet(windowCss(skin, style, preferences), previewScope(uid));
        document.adoptedStyleSheets = [...document.adoptedStyleSheets.filter((other) => other !== sheet), next];
        sheet = next;
    });
    onMount(() => () => { document.adoptedStyleSheets = document.adoptedStyleSheets.filter((other) => other !== sheet); });

    let drag: { bar: BarId; item: string; x: number; y: number } | null = null;
    let dragging = $state("");

    const itemAt = (target: EventTarget | null) => (target as Element | null)?.closest<HTMLElement>("[data-item]");

    function onPointerDown(event: PointerEvent): void {
        const source = onmove && event.button === 0 ? itemAt(event.target) : null;
        if (source) drag = { bar: source.dataset.bar as BarId, item: source.dataset.item!, x: event.clientX, y: event.clientY };
    }

    function onPointerMove(event: PointerEvent): void {
        if (drag && Math.hypot(event.clientX - drag.x, event.clientY - drag.y) > 5) dragging = drag.item;
    }

    function onPointerUp(event: PointerEvent): void {
        const from = drag;
        const moved = dragging !== "";
        drag = null;
        dragging = "";
        if (!from || !moved || !onmove) return;
        const over = document.elementFromPoint(event.clientX, event.clientY)?.closest<HTMLElement>("[data-skin-preview] :is([data-item], [data-gap])");
        // Un botón no sale de su barra: soltarlo en otra no hace nada.
        if (!over || over.dataset.bar !== from.bar || over.dataset.item === from.item) return;
        const side = (over.dataset.item ? over.dataset.side : over.dataset.gap) as BarSide;
        if (!over.dataset.item) return onmove(from.bar, from.item, side, 0);
        const list = arrangeBar(from.bar, skin)[side].filter((item) => item !== from.item);
        const box = over.getBoundingClientRect();
        const past = vertical(from.bar) ? event.clientY > (box.top + box.bottom) / 2 : event.clientX > (box.left + box.right) / 2;
        onmove(from.bar, from.item, side, list.indexOf(over.dataset.item) + (past ? 1 : 0));
    }

    function onClick(event: MouseEvent): void {
        const part = (event.target as Element).closest<HTMLElement>("[data-pick]")?.dataset.pick;
        if (part) onselect(part);
    }

    const PANELS = ["projects", "library", "dependencies", "settings"];
    const drawn = (id: string) => showsIcon(id, skin);
    /** Los que en la ventana llevan un carácter mientras el tema no les ponga un icono. */
    const GLYPHS: Record<string, string> = { refresh: "⟳", "new-tab": "+", "explorer-up": "↑", "explorer-follow": "⌖", "explorer-refresh": "⟳", "explorer-cd": "cd", "explorer-close": "✕" };
    const glyphOf = (id: string) => (skin.parts[id]?.icon ? undefined : GLYPHS[id]);
    const labelled = (id: string) => showsText(id, skin);
    const iconOf = (id: string) => iconPath(skin.parts[id]?.icon ?? (isMenu(id) ? skin.menus[menuId(id)]?.icon : FACTORY_ICONS[id]));
    const textOf = (id: string) => skin.parts[id]?.label ?? (isMenu(id) ? skin.menus[menuId(id)].label : partLabel(t, id));
</script>

<svelte:window onpointermove={onPointerMove} onpointerup={onPointerUp} onpointercancel={() => { drag = null; dragging = ""; }} />

{#snippet item(bar: BarId, side: BarSide, id: string)}
    {@const place = { "data-control": id, "data-pick": id, "data-item": id, "data-bar": bar, "data-side": side }}
    {#if id === "environment"}
        <div {...place} class="env"><button type="button" tabindex="-1" class="env-select piece" class:selected={selected === id}><span>PowerShell</span><span>▾</span></button></div>
    {:else if id === "favorites"}
        <div {...place} class="row"><button type="button" tabindex="-1" class="piece" class:selected={selected === id}>★ Node.js</button></div>
    {:else if id === "tab-list"}
        <div {...place} role="tablist" class="row" class:vertical={vertical("tabs")} class:selected={selected === id}>
            {#each ["powershell", "bash", "cmd"] as shell, index (shell)}
                <button type="button" role="tab" tabindex="-1" class="piece tab" data-part="tab" data-shell={shell} data-pick="tab" aria-selected={index === 0} class:selected={selected === "tab" && index === 0}>{NAMES[shell]}</button>
            {/each}
        </div>
    {:else if id === "chat-tabs"}
        <div {...place} class="row" class:selected={selected === id}>
            {#each ["Claude", "Ollama"] as name, index (name)}<div class="chat-tab" class:active={index === 0} data-part="chat-tab" data-pick="chat-tab" class:selected={selected === "chat-tab"}><button type="button" tabindex="-1">{name}</button></div>{/each}
        </div>
    {:else if id === "running"}
        <button {...place} type="button" tabindex="-1" class="piece" class:selected={selected === id}>● 2</button>
    {:else}
        <button {...place} type="button" tabindex="-1" class="piece" class:opens={PANELS.includes(id) && skin.layout.buttons !== "icon"} class:dragging={dragging === id} class:selected={selected === id} title={textOf(id)} data-panel-toggle={bar === "toolbar" ? "" : undefined}>
            {#if glyphOf(id)}<span class="face-icon">{glyphOf(id)}</span>{:else if iconOf(id)}<svg class="face-icon drawn" class:off={!drawn(id)} viewBox="0 0 16 16" aria-hidden="true"><path d={iconOf(id)} /></svg>{/if}<span class="face-label shown" class:off={!labelled(id)}>{textOf(id)}</span>
        </button>
    {/if}
{/snippet}

{#snippet bar(id: BarId, part: string)}
    {@const order = arrangeBar(id, skin)}
    <div class="bar {id}" class:vertical={vertical(id)} class:selected={selected === part} data-part={part} data-pick={part} data-column={vertical(id) ? "" : undefined}>
        {#each BAR_SIDES as side (side)}
            {#if side !== "start"}<span class="gap" data-gap={side} data-bar={id}></span>{/if}
            {#each order[side] as entry (entry)}{@render item(id, side, entry)}{/each}
        {/each}
    </div>
{/snippet}

{#snippet terminal(shell: string, part: string)}
    {@const colors = highContrastPreferences(shellPreferences(shown, preferences, skin, style, shell))}
    {@const ansi = ansiOf(colors)}
    {@const prompt = PROMPTS[shell] ?? "~/WTerminal $"}
    <div class="terminal" data-part="terminal" data-shell={shell} data-pick={part} class:selected={selected === part} style={css(colorsOf(colors, ["terminalBackground", "terminalForeground", "terminalCursorColor", "terminalSelectionColor"]))}>
        {#if shell === "repl"}
            <span><b>{prompt}</b> [n * 2 <i style:color={ansi[5]}>for</i> n <i style:color={ansi[5]}>in</i> range(<i style:color={ansi[6]}>4</i>)]</span>
            <span>[0, 2, 4, 6]</span>
            <span><b>{prompt}</b> <i style:color={ansi[2]}>"WTerminal"</i> <i style:color={ansi[8]}># <mark>str</mark></i></span>
            <span><b>{prompt}</b> 1 / 0</span>
            <span style:color={ansi[1]}>ZeroDivisionError: division by zero</span>
        {:else}
            <span><b>{prompt}</b> {shell === "cmd" ? "dir /b" : "ls"}</span>
            <span><i style:color={ansi[4]}>src</i> <i style:color={ansi[2]}>build.sh</i> <i style:color={ansi[5]}>logo.png</i> <i style:color={ansi[6]}>docs → wiki</i></span>
            <span><b>{prompt}</b> git status</span>
            <span style:color={ansi[1]}>- old.txt</span>
            <span><i style:color={ansi[3]}>warning:</i> 1 <mark>README.md</mark> <i style:color={ansi[8]}># CRLF</i></span>
        {/if}
        <span><b>{prompt}</b> <u></u></span>
    </div>
{/snippet}

{#snippet menu(id: BarId)}
    {@const order = arrangeBar(id, skin)}
    <div class="menu-box">
        <small>{partLabel(t, id)}</small>
        <div class="menu" data-part="menu" data-pick="menu" data-bar={id} class:selected={selected === "menu"}>
            {#each BAR_SIDES as side, index (side)}
                {@const before = BAR_SIDES.slice(0, index).some((other) => order[other].length)}
                {#if index}<span class="gap" data-gap={side} data-bar={id}></span>{/if}
                {#if before && order[side].length}<hr data-part="menu-separator" data-pick="menu-separator" class:selected={selected === "menu-separator"} />{/if}
                {#each order[side] as entry (entry)}
                    {@const place = { "data-control": entry, "data-pick": entry, "data-item": entry, "data-bar": id, "data-side": side }}
                    {#if entry === "tab-colors"}
                        <div {...place} class="colors" class:selected={selected === entry}>{#each ansiOf(shown).slice(1, 7) as color, at (at)}<i style:background={color}></i>{/each}</div>
                    {:else}
                        <button {...place} type="button" role="menuitem" tabindex="-1" class="option" class:faint={isOff(entry)} title={isOff(entry) ? t("skin.edit.menuOff", "Apagada en Ajustes › Personalización › Clic derecho: no sale en tu menú, pero sí en el de quien la tenga puesta.") : undefined} class:dragging={dragging === entry} class:selected={selected === entry || selected === "menu-item"}>
                            {#if iconOf(entry)}<svg class="face-icon drawn" viewBox="0 0 16 16" aria-hidden="true"><path d={iconOf(entry)} /></svg>{/if}<span class="face-label shown">{textOf(entry)}</span>
                        </button>
                    {/if}
                {/each}
            {/each}
        </div>
    </div>
{/snippet}

{#snippet explorer()}
    <div class="side explorer" data-part="explorer" data-pick="explorer" class:selected={selected === "explorer"}>
        {@render bar("explorer", "explorer-bar")}
        <small data-part="explorer-path" data-pick="explorer-path" class:selected={selected === "explorer-path"}>C:\WTerminal</small>
        {@render bar("explorer-actions", "explorer-actions")}
        {#each ["docs", "src", "README.md"] as name (name)}<button type="button" tabindex="-1" class="entry" data-part="explorer-item" data-pick="explorer-item" class:selected={selected === "explorer-item"}>{name.includes(".") ? "📄" : "📁"} <span>{name}</span></button>{/each}
    </div>
{/snippet}

{#snippet chat()}
    <div class="side chat" data-part="chat" data-pick="chat" class:selected={selected === "chat"}>
        {@render bar("chat", "chat-bar")}
        <div class="options" data-part="chat-options" data-pick="chat-options" class:selected={selected === "chat-options"}>
            {#each ["Claude", t("agentChat.mode.manual", "Solicitar aprobación")] as name (name)}<select tabindex="-1" data-pick="chat-select" class:selected={selected === "chat-select"} aria-label={partLabel(t, "chat-select")}><option>{name}</option></select>{/each}
        </div>
        <div class="log">
            <p class="question" data-part="chat-question" data-pick="chat-question" class:selected={selected === "chat-question"}><b>›</b> git status</p>
            <div data-part="chat-answer" data-pick="chat-answer" class:selected={selected === "chat-answer"}>
                README.md
                <div class="code" data-part="chat-code" data-pick="chat-code" class:selected={selected === "chat-code"}>
                    <div><small>bash</small><button type="button" tabindex="-1" class="act" data-pick="chat-button" class:selected={selected === "chat-button"}>{t("agentChat.copy", "Copiar")}</button></div>
                    git add README.md
                </div>
            </div>
        </div>
        <div class="foot" data-part="chat-footer" data-pick="chat-footer" class:selected={selected === "chat-footer"}>
            <div class="composer" data-part="chat-field" data-pick="chat-field" class:selected={selected === "chat-field"}><b>›</b> <span>{t("agentChat.placeholder", "Pregunta a {agent}…").replace("{agent}", "Claude")}</span></div>
            <div class="row end"><small>{t("agentChat.rememberShort", "memoria")}</small><button type="button" tabindex="-1" class="act send" data-pick="chat-button" class:selected={selected === "chat-button"}>{t("agentChat.send", "Enviar")} ⏎</button></div>
        </div>
    </div>
{/snippet}

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions (con el teclado, las piezas se eligen en la lista del editor) -->
<div class="shell" data-protected data-testid="skin-preview" style:height="{height * scale}px" onpointerdown={onPointerDown} onclick={onClick}>
    <!-- El ancho se mide aparte: medir `.shell`, que cambia de alto con la escala, es un bucle. -->
    <div class="measure" bind:clientWidth={available}></div>
    <div class="stage" bind:offsetHeight={height} style:width="{Math.max(needed, available)}px" style:transform="scale({scale})">
        <div data-skin-preview={uid} class="view {view}" class:moving={dragging !== ""} style={variables}>
            {#if view === "toolbar" || view === "tabs"}
                {@render bar(view, view)}
            {:else if view === "terminal"}
                <div class="edge" data-part="workspace" data-pick="workspace" class:selected={selected === "workspace"}>
                    <div class="edge fill" data-part="terminals" data-pick="terminals" class:selected={selected === "terminals"}>{@render terminal("powershell", "terminal")}</div>
                    <div class="search" data-part="search" data-pick="search" class:selected={selected === "search"}><input type="text" tabindex="-1" readonly value="README" aria-label={partLabel(t, "search")} /><small>1/1</small></div>
                </div>
            {:else if SHELLS.includes(view)}
                <div class="bar">
                    {#each [view, view === "cmd" ? "powershell" : "cmd"] as shell, index (shell)}
                        <button type="button" role="tab" tabindex="-1" class="piece tab" data-part="tab" data-shell={shell} data-pick={index ? undefined : `tab@${view}`} aria-selected={index === 0} class:selected={!index && selected === `tab@${view}`}>{NAMES[shell]}</button>
                    {/each}
                </div>
                {@render terminal(view, `terminal@${view}`)}
            {:else if view === "explorer"}{@render explorer()}
            {:else if view === "chat"}{@render chat()}
            {:else if view === "menus"}
                {@render menu("terminal-menu")}{@render menu("tab-menu")}{@render menu("explorer-menu")}
            {:else if view === "popups"}
                <div class="dialog" data-part="dialog" data-pick="dialog" class:selected={selected === "dialog"}>
                    <input type="text" tabindex="-1" readonly data-pick="dialog-field" class:selected={selected === "dialog-field"} value="wterminal" aria-label={partLabel(t, "dialog-field")} />
                    <div role="listbox" aria-label={partLabel(t, "dialog-item")}>
                        {#each ["projects", "settings", "new-tab"] as id, index (id)}<div role="option" class="option" aria-selected={index === 0} data-pick="dialog-item" class:selected={selected === "dialog-item"}>{partLabel(t, id)}</div>{/each}
                    </div>
                </div>
            {:else if view === "notices"}
                {#each ["Node.js", "Python"] as tool (tool)}
                    <div class="notice" data-part="notice" data-pick="notice" class:selected={selected === "notice"}>
                        <span>{t("suggestion.missing", "{tool} no está instalado.").replace("{tool}", tool)}</span>
                        <div class="row">
                            {#each [t("suggestion.install", "Instalar {tool}").replace("{tool}", tool), t("suggestion.dismiss", "Descartar")] as label (label)}
                                <button type="button" tabindex="-1" class="piece" data-pick="notice-button" class:selected={selected === "notice-button"}>{label}</button>
                            {/each}
                        </div>
                    </div>
                {/each}
            {:else if view !== "panels"}
                <div class="edge" style:flex-direction={flow(skin.layout.toolbar)}>
                    {@render bar("toolbar", "toolbar")}
                    <div class="edge fill" style:flex-direction={flow(skin.layout.tabs)}>
                        {@render bar("tabs", "tabs")}
                        <div class="edge fill work" data-part="workspace" data-pick="workspace" class:selected={selected === "workspace"} style:flex-direction={skin.layout.explorer === "right" ? "row-reverse" : "row"}>
                            {@render explorer()}
                            <div class="edge fill" style:flex-direction={skin.layout.chat === "left" ? "row-reverse" : "row"}>
                                <div class="edge fill" data-part="terminals" data-pick="terminals" class:selected={selected === "terminals"}>{@render terminal("powershell", "terminal")}</div>
                                {@render chat()}
                            </div>
                        </div>
                    </div>
                </div>
            {:else}
                <div class="panel" data-part="panel" data-pick="panel" class:selected={selected === "panel"}>
                    <div class="panel-header" data-part="panel-header" data-pick="panel-header" class:selected={selected === "panel-header"}><strong>{partLabel(t, "projects")}</strong></div>
                    <input type="text" tabindex="-1" readonly data-pick="panel-field" class:selected={selected === "panel-field"} value="wterminal" aria-label={partLabel(t, "panel-field")} />
                    <div class="row">
                        <button type="button" tabindex="-1" class="piece active" data-pick="panel-button" class:selected={selected === "panel-button"}>{t("explorer.open", "Abrir")}</button>
                        <button type="button" tabindex="-1" class="piece" data-pick="panel-button">{t("common.close", "Cerrar")}</button>
                    </div>
                    <div class="scroller" data-pick="scrollbar" class:selected={selected === "scrollbar"}><p>1</p><p>2</p><p>3</p><p>4</p></div>
                </div>
            {/if}
        </div>
    </div>
</div>

<style>
    .shell {
        position: relative;
        overflow: hidden;
        border: 1px solid var(--border);
        border-radius: 8px;
    }

    .measure { position: absolute; right: 0; left: 0; }

    /* `contain`: un `position: fixed` del CSS del tema no sale de aquí. */
    .stage {
        overflow: hidden;
        contain: layout paint;
        transform-origin: 0 0;
    }

    .view {
        box-sizing: border-box;
        overflow: hidden;
        background: var(--app-bg);
        color: var(--text);
        --plain-text: var(--text);
        --plain-muted: var(--muted);
        font: 12px/1.4 var(--ui-font);
        user-select: none;
    }

    .view:is(.window, .colors, .file) { display: flex; min-height: 420px; }
    .view.terminal { position: relative; padding: 12px; }
    .view:is(.explorer, .chat) { display: flex; min-height: 280px; }
    .view:is(.panels, .menus, .popups, .notices) { display: flex; align-items: flex-start; gap: 20px; padding: 16px; }
    .view.menus { justify-content: center; }
    .view.popups { justify-content: center; }
    .view.notices { flex-direction: column; align-items: stretch; gap: 8px; }
    .view :global(*) { box-sizing: border-box; }

    .edge { display: flex; width: 100%; min-width: 0; min-height: 0; }
    .edge.fill { flex: 1 1 auto; width: auto; }

    .bar {
        display: flex;
        flex: 0 0 auto;
        align-items: center;
        gap: 6px;
        min-width: 0;
        padding: 4px 8px;
        border: 0 solid var(--border);
        background: var(--surface-alt);
    }

    .bar.toolbar { flex-basis: var(--toolbar-size); }
    .bar.tabs { flex-basis: var(--tabs-size); }
    .bar.vertical { flex-direction: column; align-items: stretch; }
    .view:is(.toolbar, .tabs) .bar.vertical { width: var(--toolbar-size); margin: 0 auto; }
    .view.tabs .bar.vertical { width: var(--tabs-size); }
    /* Como en la ventana: en columna, los botones en fila y cada pestaña en la suya. */
    .bar.tabs.vertical { flex-flow: row wrap; align-content: flex-start; }
    /* Las barras de los lados saltan de línea si no caben. */
    .side .bar { flex-wrap: wrap; }

    .gap { flex: 1 1 0; align-self: stretch; min-width: 6px; min-height: 6px; }
    .moving .gap { border-radius: 4px; background: color-mix(in srgb, var(--accent) 25%, transparent); }

    .row { display: flex; flex: 0 0 auto; gap: 6px; }
    .row.vertical { flex-direction: column; }
    .env { flex: 0 1 200px; }
    .env .env-select { width: 100%; justify-content: space-between; }
    .bar.vertical > :is(.env, .row) { flex: none; width: 100%; }
    .bar.vertical > .row > .piece { flex: 1 1 auto; }

    .piece {
        display: inline-flex;
        flex: 0 0 auto;
        align-items: center;
        justify-content: center;
        gap: 6px;
        min-width: 28px;
        height: 28px;
        padding: 0 10px;
        border: 1px solid var(--border);
        border-radius: 3px;
        background: var(--surface);
        color: var(--text);
        font: inherit;
        white-space: nowrap;
        cursor: pointer;
    }

    .piece :global(.face-label) { min-width: 0; overflow: hidden; text-overflow: ellipsis; }
    .bar.toolbar.vertical .piece.opens { justify-content: flex-start; gap: 8px; text-align: left; }
    .bar.toolbar.vertical .piece :global(.face-label) { line-height: 1.15; overflow-wrap: anywhere; white-space: normal; }
    .piece:hover { border-color: var(--accent); background: var(--surface-hover); }
    .piece:is(.active, .on, [aria-selected="true"]) { border-color: var(--accent); background: var(--accent-soft); }
    /* Con `flex-basis` en vez de `width`, la fila mediría lo que sus textos y el más largo no cabría. */
    .piece.tab { flex: 0 1 auto; width: 130px; min-width: 60px; }
    .bar.tabs:not(.vertical) > .row { flex: 0 1 auto; min-width: 0; }
    .row.vertical > .piece.tab { width: 100%; }
    .piece.dragging { opacity: 0.45; }
    .off { display: none; }

    .selected { outline: 2px solid var(--accent); outline-offset: 1px; }

    .side { display: flex; flex: 0 0 260px; flex-direction: column; gap: 4px; overflow: hidden; border: 0 solid var(--border); background: var(--surface); }
    .view:is(.explorer, .chat) .side { flex: 1 1 auto; }
    .side > :is(small, span, p) { margin: 0; padding: 2px 10px; }
    .side small { color: var(--muted); }

    .terminal { display: flex; flex: 1 1 200px; min-height: 130px; flex-direction: column; overflow: hidden; padding: 10px; background: var(--terminal-bg); color: var(--terminal-fg); font: 13px/1.4 var(--terminal-font); }
    .terminal b { color: var(--accent); }
    .terminal i { font-style: normal; }
    .terminal mark { background: var(--terminal-selection); color: inherit; }
    .terminal u { display: inline-block; width: 8px; height: 14px; background: var(--terminal-cursor); vertical-align: -2px; }

    .panel { display: flex; flex: 1; flex-direction: column; gap: 10px; padding: 0 0 14px; border: 1px solid var(--border); background: var(--surface); }
    .panel-header { padding: 9px 12px; border-bottom: 1px solid var(--border); background: var(--surface-alt); }
    .panel > :is(input, .row) { margin: 0 12px; }
    .panel input { height: 28px; padding: 0 8px; border: 1px solid var(--border); background: var(--surface-alt); color: var(--text); font: inherit; }
    .menu-box { display: flex; flex: 0 1 230px; min-width: 0; flex-direction: column; gap: 5px; }
    .menu-box small { color: var(--muted); }
    .menu { display: flex; flex-direction: column; padding: 4px; border: 1px solid var(--border); border-radius: 5px; background: var(--surface); }
    .menu hr { flex: none; width: auto; height: 1px; margin: 3px 4px; border: 0; background: var(--border); }
    .entry { display: flex; gap: 6px; padding: 3px 6px; border: none; background: transparent; color: var(--text); font: inherit; text-align: left; cursor: pointer; }
    .entry:hover { background: var(--surface-hover); }
    /* El chat, como el de verdad: AgentChats y AgentChat. */
    .side.chat { background: var(--terminal-bg); color: var(--terminal-fg); font-family: var(--terminal-font); --chat-soft: color-mix(in srgb, var(--muted) 40%, currentColor); --chat-tint: color-mix(in srgb, currentColor 12%, transparent); }
    .chat-tab { padding: 3px 10px; border: 1px solid transparent; border-bottom: 0; border-radius: 3px 3px 0 0; color: var(--chat-soft); }
    .chat-tab.active { border-color: var(--border); background: var(--terminal-bg); color: var(--terminal-fg); }
    .chat-tab button { padding: 0; border: 0; background: none; color: inherit; font: inherit; cursor: pointer; }
    .options { display: flex; flex-wrap: wrap; gap: 6px; padding: 6px 8px; border-bottom: 1px solid var(--border); background: var(--surface); }
    .options select { flex: 1 1 auto; max-width: 100%; field-sizing: content; height: 26px; border: 1px solid var(--border); border-radius: 2px; background: var(--terminal-bg); color: inherit; font: inherit; pointer-events: none; }
    .options select:is(.selected) { outline-offset: 2px; }
    .log { display: flex; flex: 1 1 auto; flex-direction: column; gap: 8px; padding: 10px; }
    .log .question { margin: 0; padding: 6px 8px; border-radius: 2px; background: var(--chat-tint); }
    .code { margin-top: 6px; padding: 6px 8px; border: 1px solid var(--border); border-radius: 2px; }
    .code > div { display: flex; justify-content: space-between; margin-bottom: 4px; }
    .side.chat small { color: var(--chat-soft); }
    .foot { margin-top: auto; padding: 6px 8px; border-top: 1px solid var(--border); background: var(--surface); }
    .row.end { align-items: center; justify-content: flex-end; margin-top: 6px; }
    .act { padding: 1px 6px; border: 0; border-radius: 2px; background: none; color: inherit; font: inherit; cursor: pointer; }
    .act.send { padding: 2px 10px; border: 1px solid var(--accent); color: var(--accent); }
    .composer { display: flex; gap: 6px; padding: 6px 8px; border: 1px solid var(--border); border-radius: 2px; background: var(--terminal-bg); }
    .composer span { opacity: 0.7; }
    .question b, .composer b { color: var(--accent); }
    .search { position: absolute; top: 20px; right: 24px; display: flex; align-items: center; gap: 6px; padding: 4px; border: 1px solid var(--border); border-radius: 5px; background: var(--surface); }
    .search input { width: 120px; height: 24px; padding: 0 7px; border: 1px solid var(--border); background: var(--surface-alt); color: var(--text); font: inherit; }
    .search small { color: var(--muted); }
    .scroller { height: 60px; margin: 0 12px; overflow-y: scroll; }
    .scroller p { margin: 0 0 8px; }
    .menu .gap { flex: none; min-height: 0; }
    .moving .menu .gap { min-height: 10px; }
    .option { display: flex; align-items: center; gap: 12px; padding: 5px 10px; border: 0 solid var(--border); border-radius: 3px; background: transparent; color: var(--text); font: inherit; text-align: left; cursor: pointer; }
    .option :global(.face-label) { min-width: 0; flex: 1 1 auto; overflow-wrap: anywhere; }
    .option:hover { background: var(--surface-hover); }
    .option[aria-selected="true"] { background: var(--accent-soft); }
    .option:is(.dragging, .faint) { opacity: 0.45; }
    .colors { display: flex; gap: 6px; margin: 2px 0; padding: 6px 8px; border: 0 solid var(--border); border-width: 1px 0; }
    .colors i { width: 14px; height: 14px; border-radius: 50%; }
    .dialog { display: flex; flex: 0 1 460px; flex-direction: column; gap: 6px; padding: 10px; border: 1px solid var(--border); border-radius: 8px; background: var(--surface); }
    .dialog input { height: 30px; padding: 0 9px; border: 1px solid var(--border); background: var(--surface-alt); color: var(--text); font: inherit; }
    .notice { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 6px 12px; border: 0 solid var(--accent); border-top-width: 1px; background: var(--accent-soft); }
</style>
