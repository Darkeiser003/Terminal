<script lang="ts">
    // El editor de temas de Ajustes › Personalización (27-12, Romen: «el apartado de
    // crear temas rompe mucho la estética visual y es muy básico» y «los colores
    // ANSI propios no me parecen del todo bien explicados»). Los colores van por
    // grupos, cada uno con su código para copiar o pegar, y la muestra enseña la
    // ventana entera con los colores del BORRADOR, antes de quedarse con ellos.
    import { app } from "../lib/appState.svelte";
    import {
        ANSI_COLOR_KEYS,
        ANSI_PALETTES,
        contrastRatio,
        DEFAULT_ANSI_COLORS,
        highContrastPreferences,
        THEME_EXTRA_COLORS,
    } from "../lib/theme";
    import type { CustomTheme, Preferences } from "../lib/types";
    import StyleParts from "./StyleParts.svelte";

    interface Props {
        draft: Preferences;
        changed: () => void;
    }
    let { draft = $bindable(), changed }: Props = $props();

    type ColorKey =
        | "accentColor" | "accentSoftColor" | "uiBackgroundColor" | "uiSurfaceColor" | "uiSurfaceAltColor" | "uiBorderColor"
        | "uiTextColor" | "uiMutedColor" | "terminalSelectionColor" | "fastfetchColor" | "terminalCursorColor"
        | "terminalBackground" | "terminalForeground" | "uiDangerColor" | "uiWarningColor" | "uiSuccessColor"
        | "uiFavoriteColor" | "uiOnlineColor";

    const groups = $derived<{ title: string; colors: { key: ColorKey; label: string; testid?: string }[] }[]>([
        {
            title: app.t("settings.themeGroupUi", "Ventana y paneles"),
            colors: [
                { key: "uiBackgroundColor", label: app.t("settings.uiBackground", "Fondo de la aplicación") },
                { key: "uiSurfaceColor", label: app.t("settings.uiSurface", "Superficie principal") },
                { key: "uiSurfaceAltColor", label: app.t("settings.uiSurfaceAlt", "Superficie secundaria") },
                { key: "uiBorderColor", label: app.t("settings.uiBorder", "Bordes") },
                { key: "uiTextColor", label: app.t("settings.uiText", "Texto de interfaz"), testid: "settings-ui-text-color" },
                { key: "uiMutedColor", label: app.t("settings.uiMuted", "Texto atenuado") },
                { key: "accentColor", label: app.t("settings.accent", "Acento") },
                { key: "accentSoftColor", label: app.t("settings.accentSoft", "Fondo de lo activo"), testid: "settings-accent-soft" },
            ],
        },
        {
            title: app.t("settings.terminal", "Terminal"),
            colors: [
                { key: "terminalBackground", label: app.t("settings.terminalBg", "Fondo terminal") },
                { key: "terminalForeground", label: app.t("settings.terminalFg", "Texto terminal") },
                { key: "terminalCursorColor", label: app.t("settings.cursorColor", "Color del cursor") },
                { key: "terminalSelectionColor", label: app.t("settings.terminalSelection", "Selección de terminal") },
                { key: "fastfetchColor", label: app.t("settings.bannerColor", "Color de información del sistema") },
            ],
        },
        {
            title: app.t("settings.themeGroupStates", "Avisos y estados"),
            colors: [
                { key: "uiDangerColor", label: app.t("settings.uiDanger", "Color de error"), testid: "settings-ui-danger" },
                { key: "uiWarningColor", label: app.t("settings.uiWarning", "Color de aviso"), testid: "settings-ui-warning" },
                { key: "uiSuccessColor", label: app.t("settings.uiSuccess", "Color de correcto"), testid: "settings-ui-success" },
                { key: "uiFavoriteColor", label: app.t("settings.uiFavorite", "Color de favoritos"), testid: "settings-ui-favorite" },
                { key: "uiOnlineColor", label: app.t("settings.uiOnline", "Color de disponible"), testid: "settings-ui-online" },
            ],
        },
    ]);

    const shown = $derived(highContrastPreferences(draft));
    const hasAnsi = $derived(draft.terminalAnsiColors.length === ANSI_COLOR_KEYS.length);
    const ansi = $derived(shown.terminalAnsiColors?.length === ANSI_COLOR_KEYS.length ? shown.terminalAnsiColors : DEFAULT_ANSI_COLORS);

    /** Los textos que cuesta leer sobre su fondo (WCAG AA pide 4,5:1). */
    const hardToRead = $derived(
        ([
            [app.t("settings.uiText", "Texto de interfaz"), shown.uiTextColor, shown.uiSurfaceColor],
            [app.t("settings.uiMuted", "Texto atenuado"), shown.uiMutedColor, shown.uiSurfaceColor],
            [app.t("settings.terminalFg", "Texto terminal"), shown.terminalForeground, shown.terminalBackground],
        ] as const)
            .map(([label, text, background]) => ({ label, ratio: contrastRatio(text, background) }))
            .filter(({ ratio }) => ratio < 4.5)
            .map(({ label, ratio }) => `${label} (${ratio.toFixed(1)}:1)`)
            .join(", "),
    );

    /** Un código escrito a mano: `#rrggbb` o `rrggbb`; lo demás vuelve atrás. */
    function typedColor(input: HTMLInputElement, current: string, set: (value: string) => void): void {
        const value = `#${input.value.trim().replace(/^#/u, "").toLowerCase()}`;
        if (/^#[0-9a-f]{6}$/u.test(value)) {
            set(value);
            changed();
        } else {
            input.value = current;
        }
    }

    let customThemeName = $state("");
    const ownTheme = $derived((draft.customThemes ?? []).find((theme) => theme.id === draft.themeId));

    /** Los colores de ahora, como los guarda un tema propio. */
    function currentColors(): Pick<CustomTheme, "palette" | "ansi" | "colors" | "parts" | "shells"> {
        return {
            palette: {
                background: draft.uiBackgroundColor,
                surface: draft.uiSurfaceColor,
                surfaceAlt: draft.uiSurfaceAltColor,
                border: draft.uiBorderColor,
                text: draft.uiTextColor,
                muted: draft.uiMutedColor,
                accent: draft.accentColor,
                accentSoft: draft.accentSoftColor,
                terminalBackground: draft.terminalBackground,
                terminalForeground: draft.terminalForeground,
                selection: draft.terminalSelectionColor,
            },
            ansi: [...draft.terminalAnsiColors],
            colors: Object.fromEntries(THEME_EXTRA_COLORS.map((key) => [key, draft[key]])),
            parts: { ...draft.themeParts },
            shells: { ...draft.themeShells },
        };
    }

    const ownThemeChanged = $derived(
        ownTheme !== undefined
            && JSON.stringify({ palette: ownTheme.palette, ansi: ownTheme.ansi, colors: ownTheme.colors ?? {}, parts: ownTheme.parts ?? {}, shells: ownTheme.shells ?? {} })
                !== JSON.stringify(currentColors()),
    );

    /** Guarda los colores de ahora como un tema con nombre. Va dentro de las
     *  preferencias: «Exportar perfil» lo lleva consigo. */
    function saveCustomTheme(): void {
        const label = customThemeName.trim().slice(0, 40);
        if (!label) return;
        const slug = label.toLowerCase().normalize("NFD").replace(/[^a-z0-9]+/gu, "-").replace(/^-|-$/gu, "").slice(0, 24) || "tema";
        const theme: CustomTheme = { id: `custom-${slug}-${Date.now().toString(36)}`.slice(0, 48), label, ...currentColors() };
        draft.customThemes = [...(draft.customThemes ?? []), theme];
        draft.themeId = theme.id;
        customThemeName = "";
        changed();
    }

    function updateCustomTheme(): void {
        draft.customThemes = draft.customThemes.map((theme) => (theme.id === draft.themeId ? { ...theme, ...currentColors() } : theme));
        changed();
    }

    // La paleta ANSI se reemplaza entera en cada cambio para que el borrador
    // nunca comparta el arreglo de las preferencias aplicadas.
    function setAnsi(colors: readonly string[]): void {
        draft.terminalAnsiColors = [...colors];
        changed();
    }

    function setAnsiColor(index: number, value: string): void {
        draft.terminalAnsiColors = draft.terminalAnsiColors.map((color, position) => (position === index ? value : color));
    }

    const ansiRows = $derived([
        { name: app.t("settings.ansiBlack", "Negro"), use: app.t("settings.ansiUseBlack", "Fondos; el brillante es el gris de los comentarios y las sugerencias") },
        { name: app.t("settings.ansiRed", "Rojo"), use: app.t("settings.ansiUseRed", "Errores y lo que se quita en git diff") },
        { name: app.t("settings.ansiGreen", "Verde"), use: app.t("settings.ansiUseGreen", "Lo que ha ido bien, lo añadido y los ejecutables") },
        { name: app.t("settings.ansiYellow", "Amarillo"), use: app.t("settings.ansiUseYellow", "Avisos y, en PowerShell, las órdenes que escribes") },
        { name: app.t("settings.ansiBlue", "Azul"), use: app.t("settings.ansiUseBlue", "Carpetas en ls") },
        { name: app.t("settings.ansiMagenta", "Magenta"), use: app.t("settings.ansiUseMagenta", "Imágenes en ls, ramas y palabras clave") },
        { name: app.t("settings.ansiCyan", "Cian"), use: app.t("settings.ansiUseCyan", "Enlaces y, en PowerShell, los textos entre comillas") },
        { name: app.t("settings.ansiWhite", "Blanco"), use: app.t("settings.ansiUseWhite", "Texto normal y texto destacado") },
    ]);
    const brightName = (name: string) => app.t("settings.ansiBright", "{color} brillante").replace("{color}", name);
</script>

{#snippet swatch(color: string, label: string, set: (value: string) => void, testid?: string, ansiIndex?: number)}
    <span class="color-input">
        <input
            type="color"
            data-testid={testid}
            data-ansi={ansiIndex}
            value={color}
            aria-label={label}
            oninput={(event) => set(event.currentTarget.value)}
        />
        <input
            type="text"
            class="color-code"
            maxlength="7"
            spellcheck="false"
            autocomplete="off"
            value={color}
            aria-label={app.t("settings.colorCode", "Código de «{name}»").replace("{name}", label)}
            oninput={(event) => event.stopPropagation()}
            onchange={(event) => { event.stopPropagation(); typedColor(event.currentTarget, color, set); }}
        />
    </span>
{/snippet}

{#snippet terminalSample()}
    <div class="sample-terminal" style="background: {shown.terminalBackground}; color: {shown.terminalForeground}">
        <span><b style="color: {shown.accentColor}">~/WTerminal $</b> ls</span>
        <span><i style="color: {ansi[4]}">src</i> <i style="color: {ansi[2]}">build.sh</i> <i style="color: {ansi[5]}">logo.png</i> <i style="color: {ansi[6]}">docs → wiki</i> README.md</span>
        <span><b style="color: {shown.accentColor}">~/WTerminal $</b> git diff</span>
        <span style="color: {ansi[1]}">- let color = "#808080";</span>
        <span style="color: {ansi[2]}">+ let color = "#e6c229";</span>
        <span><i style="color: {ansi[3]}">warning:</i> 1 <mark style="background: {shown.terminalSelectionColor}; color: inherit">README.md</mark> <i style="color: {ansi[8]}"># CRLF</i></span>
        <span><b style="color: {shown.accentColor}">~/WTerminal $</b> <u style="background: {shown.terminalCursorColor}"></u></span>
    </div>
{/snippet}

<div class="heading">
    <strong>{app.t("settings.generalColors", "Colores generales")}</strong>
    <span>{app.t("settings.themeColorsHint", "Se ven al momento. Con un nombre se guardan arriba, como un estilo más.")}</span>
</div>

{#if hardToRead}
    <p class="contrast-warning" data-testid="settings-theme-contrast">{app.t("settings.themeContrast", "Cuesta leer: {items}. Se lee bien a partir de 4,5:1.").replace("{items}", hardToRead)}</p>
{/if}

{#each groups as group (group.title)}
    <div class="color-group">
        <strong>{group.title}</strong>
        <div class="color-rows">
            {#each group.colors as { key, label, testid } (key)}
                <div class="color-row">
                    <span>{label}</span>
                    {@render swatch(draft[key], label, (value) => (draft[key] = value), testid)}
                </div>
            {/each}
        </div>
    </div>
{/each}

<StyleParts bind:draft {changed} />

<div class="heading">
    <strong>{app.t("settings.ansiPalette", "Colores de los programas (ANSI)")}</strong>
    <span>{app.t("settings.ansiPaletteHint", "Los programas no eligen un color exacto: piden «rojo» o «azul brillante», y la terminal decide cuál es. Son 8 colores y su versión brillante, y afectan a lo que pintan ls, git, los prompts y casi todo lo demás.")}</span>
</div>
<label class="check">
    <input
        data-testid="settings-ansi-enabled"
        type="checkbox"
        checked={hasAnsi}
        onchange={(event) => setAnsi(event.currentTarget.checked ? DEFAULT_ANSI_COLORS : [])}
    />
    <span>
        <strong>{app.t("settings.ansiOwn", "Usar mis colores")}</strong>
        <small>{app.t("settings.ansiOwnHint", "Apagado, se usan los de WTerminal.")}</small>
    </span>
</label>
{#if hasAnsi}
    <div class="ansi-palettes" role="group" aria-label={app.t("settings.ansiStart", "Partir de una paleta conocida")}>
        <span>{app.t("settings.ansiStart", "Partir de una paleta conocida")}</span>
        {#each ANSI_PALETTES as palette (palette.id)}
            <button
                type="button"
                class="ansi-choice"
                class:selected={palette.colors.every((color, index) => color === draft.terminalAnsiColors[index])}
                aria-pressed={palette.colors.every((color, index) => color === draft.terminalAnsiColors[index])}
                data-testid={`settings-ansi-palette-${palette.id}`}
                onclick={() => setAnsi(palette.colors)}
            >
                <span class="ansi-strip" style="background: {draft.terminalBackground}">{#each palette.colors.slice(1, 7) as color, index (index)}<i style="background: {color}"></i>{/each}</span>
                {palette.label}
            </button>
        {/each}
    </div>
    <div class="ansi-table" data-testid="settings-ansi-grid">
        <span class="ansi-head">{app.t("settings.ansiColor", "Color y para qué se usa")}</span>
        <span class="ansi-head">{app.t("settings.ansiNormal", "Normal")}</span>
        <span class="ansi-head">{app.t("settings.ansiBrightColumn", "Brillante")}</span>
        {#each ansiRows as { name, use }, index (index)}
            <span class="ansi-name"><strong>{name}</strong><small>{use}</small></span>
            {@render swatch(draft.terminalAnsiColors[index], name, (value) => setAnsiColor(index, value), undefined, index)}
            {@render swatch(draft.terminalAnsiColors[index + 8], brightName(name), (value) => setAnsiColor(index + 8, value), undefined, index + 8)}
        {/each}
    </div>
    {@render terminalSample()}
{/if}

<div class="theme-save">
    <input
        type="text"
        data-testid="settings-custom-theme-name"
        maxlength="40"
        placeholder={app.t("settings.customThemeName", "Nombre del estilo nuevo")}
        aria-label={app.t("settings.customThemeName", "Nombre del estilo nuevo")}
        value={customThemeName}
        oninput={(event) => { event.stopPropagation(); customThemeName = event.currentTarget.value; }}
        onkeydown={(event) => { if (event.key === "Enter") { event.preventDefault(); saveCustomTheme(); } }}
    />
    <button type="button" class="secondary" data-testid="settings-custom-theme-save" disabled={!customThemeName.trim()} onclick={saveCustomTheme}
        >{app.t("settings.customThemeSave", "Guardar como estilo")}</button>
    {#if ownTheme && ownThemeChanged}
        <button type="button" class="secondary" data-testid="settings-custom-theme-update" onclick={updateCustomTheme}
            >{app.t("settings.customThemeUpdate", "Guardar los cambios en «{name}»").replace("{name}", ownTheme.label)}</button>
    {/if}
    <small>{app.t("settings.customThemeHint", "Guarda todos los colores de este apartado, también los de los programas. Tus estilos viajan con «Exportar perfil».")}</small>
</div>

<style>
    /* Los títulos, igual que los demás apartados de Ajustes. */
    .heading {
        display: flex;
        flex-direction: column;
        gap: 2px;
        margin-top: 8px;
    }

    .heading strong { font-size: calc(12px * var(--letters, 1)); }

    .heading span,
    .theme-save small,
    .check small,
    .ansi-name small,
    .contrast-warning {
        color: var(--muted);
        font-size: calc(11px * var(--letters, 1));
    }

    .contrast-warning {
        margin: 0;
        color: var(--warning);
    }

    .sample-terminal {
        display: flex;
        overflow: hidden;
        min-width: 0;
        flex-direction: column;
        gap: 1px;
        padding: 8px 10px;
        border-radius: 6px;
        font-family: var(--terminal-font);
        font-size: calc(11px * var(--letters, 1));
        white-space: pre-wrap;
    }

    .sample-terminal i { font-style: normal; }

    .sample-terminal u {
        display: inline-block;
        width: 7px;
        height: 12px;
        vertical-align: -2px;
    }

    .color-group {
        display: flex;
        flex-direction: column;
        gap: 6px;
        padding: 9px 10px;
        border: 1px solid var(--border);
        border-radius: 7px;
        background: var(--surface-alt);
    }

    .color-group > strong { font-size: calc(11px * var(--letters, 1)); }

    .color-rows {
        display: grid;
        grid-template-columns: repeat(auto-fit, minmax(230px, 1fr));
        gap: 5px 18px;
    }

    .color-row {
        display: flex;
        min-width: 0;
        align-items: center;
        justify-content: space-between;
        gap: 8px;
        font-size: calc(11px * var(--letters, 1));
    }

    .color-row > span:first-child {
        min-width: 0;
        color: var(--muted);
        overflow-wrap: anywhere;
    }

    .color-input {
        display: inline-flex;
        flex: none;
        align-items: center;
        gap: 5px;
    }

    .color-input input[type="color"] {
        width: 26px;
        height: 22px;
        padding: 0;
        border: 1px solid var(--border);
        border-radius: 5px;
        background: none;
        cursor: pointer;
    }

    .color-input input[type="color"]::-webkit-color-swatch-wrapper { padding: 0; }

    .color-input input[type="color"]::-webkit-color-swatch {
        border: 0;
        border-radius: 4px;
    }

    .color-input .color-code {
        width: 68px;
        min-height: 22px;
        padding: 2px 6px;
        border: 1px solid var(--border);
        border-radius: 5px;
        background: var(--surface);
        color: var(--text);
        font-family: var(--terminal-font);
        font-size: calc(11px * var(--letters, 1));
    }

    .color-input input:focus-visible {
        border-color: var(--accent);
        outline: none;
        box-shadow: 0 0 0 2px var(--accent-soft);
    }

    .theme-save {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: 6px;
    }

    .theme-save input {
        flex: 1 1 180px;
        min-width: 0;
    }

    .theme-save small { flex-basis: 100%; }

    .check {
        display: flex;
        align-items: flex-start;
        gap: 8px;
        cursor: pointer;
    }

    .check > span,
    .ansi-name {
        display: flex;
        min-width: 0;
        flex-direction: column;
        gap: 2px;
    }

    .check strong,
    .ansi-name strong { font-size: calc(11px * var(--letters, 1)); }

    .ansi-palettes {
        display: grid;
        grid-template-columns: repeat(auto-fit, minmax(120px, 1fr));
        gap: 6px;
    }

    .ansi-palettes > span {
        grid-column: 1 / -1;
        color: var(--muted);
        font-size: calc(11px * var(--letters, 1));
    }

    .ansi-choice {
        display: flex;
        flex-direction: column;
        gap: 5px;
        padding: 7px 8px;
        border: 1px solid var(--border);
        border-radius: 7px;
        background: var(--surface-alt);
        color: var(--text);
        font-size: calc(11px * var(--letters, 1));
        text-align: left;
        cursor: pointer;
    }

    .ansi-choice:hover,
    .ansi-choice.selected { border-color: var(--accent); }

    .ansi-choice.selected { background: var(--accent-soft); }

    .ansi-strip {
        display: flex;
        gap: 3px;
        padding: 4px;
        border-radius: 4px;
    }

    .ansi-strip i {
        height: 9px;
        flex: 1;
        border-radius: 2px;
    }

    .ansi-table {
        display: grid;
        align-items: center;
        gap: 7px 14px;
        grid-template-columns: minmax(0, 1fr) auto auto;
    }

    .ansi-head {
        color: var(--muted);
        font-size: calc(11px * var(--letters, 1));
    }

    @container (max-width: 420px) {
        .ansi-table .color-code { display: none; }
    }
</style>
