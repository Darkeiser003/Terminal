<script lang="ts">
    // Los colores de cada pieza del estilo del usuario: lo mismo que puede dar un
    // tema, sobre los colores generales. Se elige la pieza en la vista previa o
    // en la lista, y lo que no se toca sigue el color general.
    import { app } from "../lib/appState.svelte";
    import { USER_STYLE } from "../lib/skin";
    import { partLabel, piecesOf, SKIN_GROUPS, type SkinView } from "../lib/skin-labels";
    import { COLOR_VARS, PART_COLORS, partKeys, setPart, SHELLS, showsIcon, showsText, skinDraft, type PartColorKey } from "../lib/skin-parts";
    import { contrastRatio } from "../lib/theme";
    import type { PartStyle, Preferences } from "../lib/types";
    import ColorFields, { palettes, partColors } from "./ColorFields.svelte";
    import SkinPreview from "./SkinPreview.svelte";
    import SkinViews from "./SkinViews.svelte";

    interface Props {
        draft: Preferences;
        changed: () => void;
    }
    let { draft = $bindable(), changed }: Props = $props();

    const t = app.t.bind(app);
    const PLAIN = skinDraft("estilo", []);
    const TERMINAL_COLORS = Object.keys(COLOR_VARS).filter((key) => key.startsWith("terminal"));
    const groups = SKIN_GROUPS.filter(([group]) => group !== "theme");
    let view = $state<SkinView>("toolbar");
    let selected = $state("toolbar");

    /** La forma con la que se ve: la del tema puesto. Sus colores, no. */
    const shape = $derived(app.skin ?? PLAIN);

    /** Los colores que hacen algo en esa pieza con la forma de ahora. */
    function keysOf(part: string): ReadonlySet<keyof PartStyle> {
        const able = partKeys(part, shape.layout);
        return new Set(PART_COLORS.filter((key) => able.has(key)
            && (key !== "iconColor" || showsIcon(part, shape))
            && (!["color", "hoverColor", "activeColor"].includes(key) || showsText(part, shape) || showsIcon(part, shape))));
    }
    const pieces = $derived(piecesOf(t, view, shape).map(({ name, parts }) => ({ name, parts: parts.filter((part) => keysOf(part).size) })).filter(({ parts }) => parts.length));

    function show(id: SkinView): void {
        view = id;
        selected = pieces[0].parts[0];
    }

    const style = $derived<PartStyle>(draft.themeParts[selected] ?? {});
    const general = (name: string) => String(draft[name as keyof Preferences]);
    const count = $derived(Object.keys(draft.themeParts).length + Object.keys(draft.themeShells).length);

    function set(key: PartColorKey, value: string | undefined): void {
        const parts = { ...draft.themeParts };
        setPart({ parts }, selected, key, value);
        draft.themeParts = parts;
        changed();
    }

    function setShell(shell: string, change: (own: { colors: Record<string, string>; ansi: string[] }) => void): void {
        const { [shell]: before, ...others } = draft.themeShells;
        const own = { colors: { ...before?.colors }, ansi: [...before?.ansi ?? []] };
        change(own);
        draft.themeShells = Object.keys(own.colors).length || own.ansi.length ? { ...others, [shell]: own } : others;
        changed();
    }

    function clear(part?: string): void {
        const { [part ?? ""]: _, ...others } = draft.themeParts;
        draft.themeParts = part ? others : {};
        if (!part) draft.themeShells = {};
        changed();
    }

    /** Un fondo puesto a mano, contra el texto que va encima (WCAG AA: 4,5:1). */
    const hardToRead = $derived.by(() => {
        const hex = (value: string | undefined) => (value && value !== "transparent" ? (value.startsWith("#") ? value : general(value)) : undefined);
        const text = hex(style.color) ?? draft.uiTextColor;
        return ([
            ["", hex(style.background), text],
            [t("skin.edit.whenHover", "Con el ratón encima"), hex(style.hoverBackground), hex(style.hoverColor) ?? text],
            [t("skin.edit.whenActive", "Cuando está abierto o elegido"), hex(style.activeBackground), hex(style.activeColor) ?? draft.uiTextColor],
        ] as const).flatMap(([when, back, front]) => {
            const ratio = back && keysOf(selected).has("color") ? contrastRatio(front, back) : 21;
            return ratio < 4.5 ? [`${partLabel(t, selected)}${when && ` · ${when}`} (${ratio.toFixed(1)}:1)`] : [];
        }).join(", ");
    });
</script>

<!-- Vacío: sin usar el componente, Vite no empaqueta los estilos de sus campos. -->
<ColorFields />
<div class="heading">
    <strong>{t("settings.partColors", "Colores de cada parte")}</strong>
    <span>{t("settings.partColorsHint", "Para que una pieza tenga su propio color: la barra, las pestañas, el chat, el explorador, los menús, los avisos o la terminal de una sola clase. Elige la parte y pulsa la pieza. Lo que no toques sigue los colores generales.")}</span>
</div>
<SkinViews {view} {groups} onpick={show} />
<SkinPreview skin={shape} style={USER_STYLE} preferences={draft} {view} {selected} onselect={(part) => { if (keysOf(part).size) selected = part; }} />
<div class="piece">
    <select data-testid="style-part-piece" aria-label={t("skin.edit.piece", "Pieza")} value={selected} onchange={(event) => { event.stopPropagation(); selected = event.currentTarget.value; }}>
        {#each pieces as { name, parts } (name)}
            <optgroup label={name}>{#each parts as part (part)}<option value={part}>{partLabel(t, part)}{draft.themeParts[part] ? " •" : ""}</option>{/each}</optgroup>
        {/each}
    </select>
    <button type="button" class="secondary" data-testid="style-part-reset" disabled={!draft.themeParts[selected]} onclick={() => clear(selected)}>{t("skin.edit.reset", "Dejar esta pieza como siempre")}</button>
    <button type="button" class="secondary" data-testid="style-part-clear" disabled={!count} onclick={() => clear()}>{t("settings.partColorsClear", "Quitar los de todas las piezas")}</button>
</div>
{#if hardToRead}<p class="warning" data-testid="style-part-contrast">{t("settings.themeContrast", "Cuesta leer: {items}. Se lee bien a partir de 4,5:1.").replace("{items}", hardToRead)}</p>{/if}
<div class="fields" data-testid="style-part" data-part-id={selected}>
    {#if SHELLS.includes(view)}<p>{t("skin.edit.shellHint", "Lo que cambies aquí solo se ve en estas pestañas; lo demás es como en todas las terminales.")}</p>{/if}
    {@render partColors("style-part", keysOf(selected), style, t("settings.generalColors", "Colores generales"), general, set)}
    {#if selected === `terminal@${view}`}
        {@render palettes(`style-${view}`, TERMINAL_COLORS, draft.themeShells[view]?.colors ?? {}, general, draft.themeShells[view]?.ansi, "",
            (key, value) => setShell(view, (own) => { if (value) own.colors[key] = value; else delete own.colors[key]; }), (_, next) => setShell(view, (own) => { own.ansi = next; }))}
    {/if}
</div>

<style>
    .heading { display: flex; flex-direction: column; gap: 2px; margin-top: 8px; }
    .heading strong { font-size: calc(12px * var(--letters, 1)); }
    .heading span,
    .fields p,
    .warning { margin: 0; color: var(--muted); font-size: calc(11px * var(--letters, 1)); }
    .warning { color: var(--warning); }
    .piece { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; }
    .piece select { flex: 1 1 200px; min-width: 0; }
    .fields { display: flex; flex-direction: column; gap: 8px; }
</style>
