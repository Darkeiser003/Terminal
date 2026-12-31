<script module lang="ts">
    // Los campos de color de los dos editores de Personalización, el de estilos y
    // el de temas: el mismo control para lo mismo.
    import { app } from "../lib/appState.svelte";
    import { colorNames } from "../lib/skin-labels";
    import type { PartColorKey } from "../lib/skin-parts";
    import { DEFAULT_ANSI_COLORS } from "../lib/theme";
    import type { PartStyle } from "../lib/types";

    const t = app.t.bind(app);

    /** [propiedad, lo que se lee a su lado, su nombre completo]. */
    function colorFields(): { title: string; fields: [PartColorKey, string, string][] }[] {
        const [text, back, edge] = [t("skin.edit.color", "Texto"), t("skin.edit.background", "Fondo"), t("skin.edit.borderColor", "Borde")];
        const [gradient, icon, shadow] = [t("skin.edit.gradient", "Fondo, abajo (degradado)"), t("skin.edit.iconColor", "Color del icono"), t("skin.edit.shadowColor", "Color de la sombra")];
        return [
            { title: "", fields: [["color", text, text], ["background", back, back], ["gradient", gradient, gradient], ["borderColor", edge, edge], ["iconColor", icon, icon], ["shadowColor", shadow, shadow]] },
            { title: t("skin.edit.whenHover", "Con el ratón encima"), fields: [["hoverColor", text, t("skin.edit.hoverColor", "Texto con el ratón encima")], ["hoverBackground", back, t("skin.edit.hoverBackground", "Fondo con el ratón encima")], ["hoverBorderColor", edge, t("skin.edit.hoverBorderColor", "Borde con el ratón encima")]] },
            { title: t("skin.edit.whenActive", "Cuando está abierto o elegido"), fields: [["activeColor", text, t("skin.edit.activeColor", "Texto de lo abierto")], ["activeBackground", back, t("skin.edit.activeBackground", "Fondo de lo abierto")], ["activeBorderColor", edge, t("skin.edit.activeBorderColor", "Borde de lo abierto")]] },
        ];
    }

    const colorGroups = () => [
        { title: t("settings.themeGroupUi", "Ventana y paneles"), own: (key: string) => /^(accent|ui(Background|Surface|Border|Text|Muted))/u.test(key) },
        { title: t("settings.terminal", "Terminal"), own: (key: string) => key.startsWith("terminal") },
        { title: t("settings.themeGroupStates", "Avisos y estados"), own: (key: string) => /^ui(Danger|Warning|Success|Favorite|Online)/u.test(key) },
    ];

    function ansiName(index: number): string {
        const name = [
            t("settings.ansiBlack", "Negro"), t("settings.ansiRed", "Rojo"), t("settings.ansiGreen", "Verde"), t("settings.ansiYellow", "Amarillo"),
            t("settings.ansiBlue", "Azul"), t("settings.ansiMagenta", "Magenta"), t("settings.ansiCyan", "Cian"), t("settings.ansiWhite", "Blanco"),
        ][index % 8];
        return index < 8 ? name : t("settings.ansiBright", "{color} brillante").replace("{color}", name);
    }

    const code = (value: string) => { const hex = `#${value.trim().replace(/^#/u, "").toLowerCase()}`; return /^#[0-9a-f]{6}$/u.test(hex) ? hex : null; };

    export { palettes, partColor, partColors };
</script>

{#snippet colorInput(value: string, label: string, testid: string, change: (value: string) => void)}
    <span class="color">
        <input type="color" {value} aria-label={label} data-testid={testid} oninput={(event) => change(event.currentTarget.value)} />
        <input type="text" maxlength="7" spellcheck="false" {value} aria-label={t("settings.colorCode", "Código de «{name}»").replace("{name}", label)}
            onchange={(event) => { const next = code(event.currentTarget.value); if (next) change(next); else event.currentTarget.value = value; }} />
    </span>
{/snippet}

<!-- `named`: cómo se llaman aquí los colores generales, y `dot`, cuál es cada uno. -->
{#snippet partColor(prefix: string, key: PartColorKey, label: string, full: string, style: PartStyle, named: string, dot: (name: string) => string, set: (key: PartColorKey, value: string | undefined) => void)}
    {@const value = style[key] ?? ""}
    <div class="field"><span>{label}</span><span class="row">
        <i class="dot" style:background={value.startsWith("#") || value === "transparent" ? value : value ? dot(value) : undefined}></i>
        <select data-testid={`${prefix}-${key}`} aria-label={full} value={value.startsWith("#") ? "own" : value} onchange={(event) => set(key, event.currentTarget.value === "own" ? "#808080" : event.currentTarget.value || undefined)}>
            <option value="">{t("skin.edit.default", "Como siempre")}</option>
            <option value="own">{t("skin.edit.fixed", "Un color fijo")}</option>
            <option value="transparent">{t("skin.edit.transparent", "Transparente")}</option>
            <optgroup label={named}>{#each Object.entries(colorNames(t)) as [id, text] (id)}<option value={id}>{text}</option>{/each}</optgroup>
        </select>
        {#if value.startsWith("#")}{@render colorInput(value, full, `${prefix}-${key}-own`, (next) => set(key, next))}{/if}
    </span></div>
{/snippet}

{#snippet partColors(prefix: string, keys: ReadonlySet<keyof PartStyle>, style: PartStyle, named: string, dot: (name: string) => string, set: (key: PartColorKey, value: string | undefined) => void)}
    {#each colorFields() as { title, fields } (title)}
        {@const own = fields.filter(([key]) => keys.has(key))}
        {#if own.length}
            {#if title}<h4>{title}</h4>{/if}
            <div class="grid roomy">{#each own as [key, label, full] (key)}{@render partColor(prefix, key, label, full, style, named, dot, set)}{/each}</div>
        {/if}
    {/each}
{/snippet}

{#snippet palettes(prefix: string, keys: string[], colors: Record<string, string>, under: (key: string) => string, ansi: string[] | undefined, fixed: string, setOne: (key: string, value: string | undefined) => void, setAll: (key: string, next: string[]) => void)}
    {@const names = colorNames(t)}
    {#each colorGroups() as { title, own } (title)}
        {@const list = keys.filter(own)}
        {#if list.length}
            <h4>{title}</h4>
            <div class="grid">
                {#each list as key (key)}
                    <div class="field"><span>{names[key]}</span>
                        <span class="row">{@render colorInput(colors[key] ?? under(key), names[key], `${prefix}-color-${key}`, (value) => setOne(key, value))}
                            {#if colors[key] && key !== fixed}<button type="button" class="clear" title={t("skin.edit.clear", "No fijarlo")} aria-label={`${t("skin.edit.clear", "No fijarlo")}: ${names[key]}`} onclick={() => setOne(key, undefined)}>×</button>{/if}</span>
                    </div>
                {/each}
            </div>
        {/if}
    {/each}
    <label class="ansi"><input type="checkbox" data-testid={`${prefix}-edit-ansi`} checked={ansi?.length === 16} onchange={(event) => setAll("todos", event.currentTarget.checked ? [...DEFAULT_ANSI_COLORS] : [])} />
        {t("settings.ansiPalette", "Colores de los programas (ANSI)")}</label>
    {#if ansi?.length === 16}
        <div class="grid">
            {#each ansi as value, index (index)}
                <div class="field"><span>{ansiName(index)}</span>{@render colorInput(value, ansiName(index), `${prefix}-ansi-${index}`, (next) => setAll(String(index), ansi.map((old, at) => (at === index ? next : old))))}</div>
            {/each}
        </div>
    {/if}
{/snippet}

<style>
    h4 { margin: 6px 0 0; color: var(--muted); font-size: calc(11px * var(--letters, 1)); font-weight: 600; }

    button,
    select,
    input[type="text"] {
        box-sizing: border-box;
        min-width: 0;
        min-height: 28px;
        padding: 4px 9px;
        border: 1px solid var(--border);
        border-radius: 4px;
        background: var(--surface-alt);
        color: var(--text);
        font: inherit;
        font-size: calc(11px * var(--letters, 1));
    }

    button { cursor: pointer; }
    button:hover { border-color: var(--accent); }

    .dot { flex: 0 0 auto; width: 16px; height: 16px; border: 1px solid var(--border); border-radius: 50%; }
    .ansi { display: flex; align-items: center; gap: 7px; font-size: calc(11px * var(--letters, 1)); }
    .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(170px, 1fr)); gap: 9px 12px; }
    .grid.roomy { grid-template-columns: repeat(auto-fill, minmax(min(100%, 240px), 1fr)); }
    .field { display: flex; min-width: 0; flex-direction: column; justify-content: flex-end; gap: 4px; font-size: calc(11px * var(--letters, 1)); }
    .field > span:first-child { color: var(--muted); }
    .row { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; }
    /* Con un color fijo, el código pasa a la línea de abajo antes que cortarlo. */
    .row select { flex: 1 1 200px; }

    .color { display: inline-flex; gap: 5px; }
    .color input[type="color"] { width: 30px; height: 28px; padding: 0; border: 1px solid var(--border); border-radius: 4px; background: none; cursor: pointer; }
    .color input[type="text"] { width: 72px; font-family: var(--terminal-font); }
    .clear { padding: 0 9px; }
</style>
