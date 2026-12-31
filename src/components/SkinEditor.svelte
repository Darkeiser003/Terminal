<script lang="ts">
    // El editor de temas instalables (Ajustes › Personalización): se pulsa una
    // pieza de la vista previa y se cambia cómo se ve o dónde va. Trabaja sobre
    // `app.skinDraft`; al guardar, Rust valida el archivo entero.
    import { onMount } from "svelte";
    import { app } from "../lib/appState.svelte";
    import { effectivePalette } from "../lib/theme";
    import { barLabel, partLabel, piecesOf, VIEW_BARS, viewLabel, viewOf, type SkinView } from "../lib/skin-labels";
    import { usesOwnColors } from "../lib/skin";
    import {
        arrangeBar, BAR_SIDES, barOf, canGroup, COLOR_VARS, iconPath, ICONS, isArea, isMenu, locate, menuId, menuItem, moveItem,
        NUMBER_LIMITS, partKeys, putInMenu, setPart, SHELLS, showsText, stepItem, type BarId, type BarSide, type NumberKey,
    } from "../lib/skin-parts";
    import type { PartStyle, Preferences, Skin } from "../lib/types";
    import { palettes, partColor, partColors } from "./ColorFields.svelte";
    import SkinPreview from "./SkinPreview.svelte";
    import SkinViews from "./SkinViews.svelte";

    onMount(() => () => app.closeSkinEditor());

    interface Props {
        onclose: () => void;
        onexport: (id: string) => void;
    }
    let { onclose, onexport }: Props = $props();

    const t = app.t.bind(app);
    const draft = $derived(app.skinDraft!);
    const skin = $derived(draft.skin);
    let view = $state<SkinView>("colors");
    let selected = $state("toolbar");
    let message = $state("");
    let failed = $state(false);

    const bars = $derived(VIEW_BARS[view] ?? []);
    const nameOf = (part: string) => (isMenu(part) ? skin.menus[menuId(part)]?.label ?? part : partLabel(t, part));
    /** Las piezas de esta vista, también las que no se ven por estar ocultas o en un menú. */
    const pieces = $derived(piecesOf(t, view, skin));

    function show(id: SkinView, part = selected): void {
        view = id;
        const all = pieces.flatMap(({ parts }) => parts);
        if (all.length) selected = all.includes(part) ? part : all[0];
    }
    /** Una pieza pulsada en la vista previa de toda la ventana lleva a su parte. */
    const open = (part: string) => show(viewOf(part, barOf(skin, part)), part);

    // --- Cambios: cada uno deja el estado de antes para «Deshacer» -----------
    let past = $state.raw<string[]>([]);
    let lastKey = "";
    const dirty = $derived(JSON.stringify(skin) !== draft.saved);

    /** `key`: lo que se cambia; arrastrar un color o escribir es un solo paso. */
    function edit(key: string, change: (skin: Skin) => void): void {
        if (key !== lastKey) past = [...past.slice(-99), JSON.stringify(skin)];
        lastKey = key;
        change(draft.skin);
        message = "";
        app.showSkinDraft();
    }

    function undo(): void {
        const before = past.at(-1);
        if (!before) return;
        past = past.slice(0, -1);
        lastKey = "";
        draft.skin = JSON.parse(before) as Skin;
        if (!draft.skin.styles.some(({ id }) => id === draft.style)) draft.style = "";
        if (isMenu(selected) && !draft.skin.menus[menuId(selected)]) selected = "projects";
        app.showSkinDraft();
    }

    async function attempt(action: () => Promise<void>, done: string): Promise<boolean> {
        try {
            await action();
            message = done;
            failed = false;
        } catch (cause) {
            message = String(cause);
            failed = true;
        }
        return !failed;
    }
    const save = () => attempt(() => app.saveSkinDraft(), t("skin.edit.saved", "Guardado. Está en la lista de temas, con «Probar»."));

    // --- La pieza elegida ----------------------------------------------------
    const style = $derived<PartStyle>(skin.parts[selected] ?? {});
    /** Con el icono solo, la letra no se ve: no se ofrece. */
    const keys = $derived(new Set([...partKeys(selected, skin.layout)].filter((key) => showsText(selected, skin) || !(TABS.text.includes(key) || key === "label"))));
    const bar = $derived(isArea(selected) ? undefined : barOf(skin, selected));
    const place = $derived(bar && locate(arrangeBar(bar, skin), selected, skin.menus));
    /** Todo lo de esa barra o menú, del primero al último, con una raya entre sus lados. */
    const sequence = $derived(bar ? BAR_SIDES.map((side) => arrangeBar(bar!, skin)[side]).filter((list) => list.length) : []);
    const inLine = $derived(sequence.flat());
    const menus = $derived(bar ? BAR_SIDES.flatMap((side) => arrangeBar(bar!, skin)[side].filter(isMenu)).map(menuId) : []);

    const set = <K extends keyof PartStyle>(key: K, value: PartStyle[K] | undefined) => edit(`${selected}.${key}`, (now) => setPart(now, selected, key, value));

    function move(of: BarId, item: string, side: BarSide, index: number): void {
        selected = item;
        edit(`mover ${item} ${side} ${index}`, (now) => { now.bars[of] = moveItem(arrangeBar(of, now), item, side, index); });
    }

    function step(by: -1 | 1): void {
        const [of, item] = [bar!, selected];
        edit(`mover ${item} ${JSON.stringify(place)}`, (now) => { now.bars[of] = stepItem(arrangeBar(of, now), item, by); });
    }

    function group(target: string): void {
        edit(`menu ${selected} ${target}`, (now) => { putInMenu(now, bar!, selected, target || null, t("skin.edit.menuName", "Menú")); });
    }

    function number(key: NumberKey, input: HTMLInputElement): void {
        const [min, max] = NUMBER_LIMITS[key];
        if (input.value === "") return set(key, undefined);
        const value = Math.min(max, Math.max(min, Math.round(Number(input.value))));
        if (Number.isFinite(value)) set(key, value);
        input.value = String(style[key] ?? "");
    }

    const edges = $derived<Record<string, string>>({
        top: t("skin.edit.top", "Arriba"), bottom: t("skin.edit.bottom", "Abajo"), left: t("skin.edit.left", "Izquierda"), right: t("skin.edit.right", "Derecha"),
        auto: t("skin.edit.auto", "Texto, o icono si no cabe"), icon: t("skin.edit.icon", "Icono"), both: t("skin.edit.both", "Icono y texto"),
    });
    /** Las opciones de una pieza, en apartados cortos: a la vista, bajo la vista previa. */
    const numbers = $derived<Record<"size" | "corners" | "edges" | "radii", [NumberKey, string][]>>({
        size: [
            ["size", t("skin.edit.size", "Alto")], ["width", t("skin.edit.width", "Ancho")], ["thickness", t("skin.edit.thickness", "Grosor")],
            ["paddingX", t("skin.edit.paddingX", "Relleno a los lados")], ["paddingY", t("skin.edit.paddingY", "Relleno arriba y abajo")], ["gap", t("skin.edit.gap", "Separación por dentro")],
            ["marginLeft", t("skin.edit.marginLeft", "Margen izquierdo")], ["marginRight", t("skin.edit.marginRight", "Margen derecho")],
            ["marginTop", t("skin.edit.marginTop", "Margen de arriba")], ["marginBottom", t("skin.edit.marginBottom", "Margen de abajo")],
        ],
        corners: [["radius", t("skin.edit.radius", "Esquinas redondas")], ["borderWidth", t("skin.edit.borderWidth", "Grosor del borde")], ["shadow", t("skin.edit.shadow", "Sombra")], ["opacity", t("skin.edit.opacity", "Opacidad (%)")]],
        radii: [
            ["radiusTopLeft", t("skin.edit.topLeft", "Arriba a la izquierda")], ["radiusTopRight", t("skin.edit.topRight", "Arriba a la derecha")],
            ["radiusBottomLeft", t("skin.edit.bottomLeft", "Abajo a la izquierda")], ["radiusBottomRight", t("skin.edit.bottomRight", "Abajo a la derecha")],
        ],
        edges: [["borderTop", edges.top], ["borderBottom", edges.bottom], ["borderLeft", edges.left], ["borderRight", edges.right]],
    });
    const TABS: Record<string, (keyof PartStyle)[]> = {
        colors: ["color", "background", "gradient", "borderColor", "hoverColor", "hoverBackground", "hoverBorderColor", "activeColor", "activeBackground", "activeBorderColor"],
        text: ["font", "fontSize", "letterSpacing", "textAlign", "bold", "italic", "uppercase"],
        size: ["size", "width", "thickness", "paddingX", "paddingY", "gap", "marginLeft", "marginRight", "marginTop", "marginBottom"],
        border: ["radius", "borderWidth", "borderStyle", "shadow", "shadowColor", "opacity", "radiusTopLeft", "radiusTopRight", "radiusBottomLeft", "radiusBottomRight", "borderTop", "borderBottom", "borderLeft", "borderRight"],
        face: ["content", "label", "icon", "iconSize", "iconSide", "iconColor"],
        place: ["hidden"],
    };
    const tabNames = $derived<Record<string, string>>({
        colors: t("skin.edit.colors", "Colores"), text: t("skin.edit.text", "Letra"), size: t("skin.edit.tabSize", "Tamaño y espacio"),
        border: t("skin.edit.tabBorder", "Borde y esquinas"), face: edges.both, place: t("skin.edit.tabPlace", "Sitio"),
    });
    const tabs = $derived(Object.keys(TABS).filter((id) => TABS[id].some((key) => keys.has(key)) || (id === "place" && bar)));
    let wantedTab = $state("colors");
    const tab = $derived(tabs.includes(wantedTab) ? wantedTab : tabs[0]);
    const flags = $derived<["bold" | "italic" | "uppercase", string][]>([
        ["bold", t("settings.fontWeightBold", "Negrita")], ["italic", t("skin.edit.italic", "Cursiva")], ["uppercase", t("skin.edit.uppercase", "Mayúsculas")],
    ]);
    /** Un color fijo no sigue ni a los estilos ni al alto contraste: ahí no sale. */
    const fixedUnseen = $derived(!usesOwnColors(app.preferences!, skin, draft.style) && Object.values(style).some((value) => typeof value === "string" && /^#[0-9a-f]{6}$/iu.test(value)));
    const asBefore = $derived(t("skin.edit.default", "Como siempre"));

    // --- Colores y estilos ---------------------------------------------------
    const palette = $derived(skin.styles.find(({ id }) => id === draft.style) ?? skin);
    const ownStyle = $derived(skin.styles.find(({ id }) => id === draft.style));
    const paletteOf = (now: Skin) => now.styles.find(({ id }) => id === draft.style) ?? now;
    /** Lo que se ve si el tema no lo dice: el color del tema o el del usuario. */
    const fallback = (key: string) => skin.colors[key] ?? String(app.preferences?.[key as keyof Preferences] || "#808080");

    const dot = (name: string) => palette.colors[name] ?? fallback(name);
    const themeColors = $derived(t("skin.edit.themeColors", "Colores del tema"));

    function setColor(key: string, value: string | undefined): void {
        edit(`${draft.style}.${key}`, (now) => {
            const { colors } = paletteOf(now);
            if (value) colors[key] = value;
            else delete colors[key];
        });
    }

    /** Los colores de la terminal de una sola clase de shell. */
    function editShell(shell: string, key: string, change: (own: Skin["shells"][string]) => void): void {
        edit(`${shell}.${key}`, (now) => {
            const own = { colors: { ...now.shells[shell]?.colors }, ansi: [...now.shells[shell]?.ansi ?? []] };
            change(own);
            if (Object.keys(own.colors).length || own.ansi.length) now.shells[shell] = own;
            else delete now.shells[shell];
        });
    }

    const setAnsi = (key: string, next: string[]) => edit(`${draft.style}.ansi.${key}`, (now) => { paletteOf(now).ansi = next; });

    function pickStyle(id: string): void {
        draft.style = id;
        app.showSkinDraft();
    }

    /** Un estilo nuevo sale del que se está viendo, o de un tema de siempre. */
    function addStyle(from: string): void {
        const base = app.themes.find(({ id }) => id === from);
        const colors = base ? effectivePalette(base.id, { themeRecolorAll: true, customThemes: app.preferences?.customThemes ?? [] }, app.themes) ?? base.palette : null;
        let id = "";
        for (let count = 1; !id || skin.styles.some((other) => other.id === id); count += 1) id = `estilo-${count}`;
        edit(`estilo ${id}`, (now) => {
            const source = paletteOf(now);
            now.styles = [...now.styles, colors ? {
                id, name: base!.label.slice(0, 40),
                colors: {
                    accentColor: colors.accent, accentSoftColor: colors.accentSoft, uiBackgroundColor: colors.background, uiSurfaceColor: colors.surface,
                    uiSurfaceAltColor: colors.surfaceAlt, uiBorderColor: colors.border, uiTextColor: colors.text, uiMutedColor: colors.muted,
                    terminalBackground: colors.terminalBackground, terminalForeground: colors.terminalForeground, terminalCursorColor: colors.accent,
                    terminalSelectionColor: colors.selection,
                },
            } : {
                id, name: t("skin.edit.styleNew", "Estilo nuevo"),
                colors: { ...source.colors, accentColor: source.colors.accentColor ?? fallback("accentColor") }, ansi: [...source.ansi ?? []],
            }];
        });
        pickStyle(id);
    }

    function removeStyle(): void {
        const id = draft.style;
        draft.style = "";
        edit(`quitar estilo ${id}`, (now) => { now.styles = now.styles.filter((other) => other.id !== id); });
    }

    const layoutFields = $derived<[keyof Skin["layout"], string, string[]][]>([
        ["toolbar", partLabel(t, "toolbar"), ["top", "bottom", "left", "right"]],
        ["tabs", partLabel(t, "tabs"), ["top", "bottom", "left", "right"]],
        ["explorer", partLabel(t, "explorer"), ["left", "right"]],
        ["chat", partLabel(t, "chat"), ["right", "left"]],
        ["buttons", t("skin.edit.panelButtons", "Botones de Proyectos, Biblioteca…"), ["auto", "icon", "both"]],
    ]);
    const TERMINAL_COLORS = Object.keys(COLOR_VARS).filter((key) => key.startsWith("terminal"));
    /** Se abre desde media lista: el editor empieza por arriba. */
    const toTop = (node: HTMLElement) => node.closest(".panel-scroll")?.scrollTo(0, 0);
</script>

{#snippet numberField(key: NumberKey, label: string)}
    {#if keys.has(key)}<label class="field"><span>{label}</span><input type="number" min={NUMBER_LIMITS[key][0]} max={NUMBER_LIMITS[key][1]} placeholder="—" data-testid={`skin-edit-${key}`} value={style[key] ?? ""} onchange={(event) => number(key, event.currentTarget)} /></label>{/if}
{/snippet}

{#snippet fields(items: [NumberKey, string][])}
    <div class="grid numbers">{#each items as [key, label] (key)}{@render numberField(key, label)}{/each}</div>
{/snippet}

{#snippet choice(label: string, testid: string, value: string, options: [string, string][], change: (value: string) => void)}
    <label class="field"><span>{label}</span>
        <select data-testid={testid} {value} onchange={(event) => change(event.currentTarget.value)}>
            {#each options as [id, text] (id)}<option value={id}>{text}</option>{/each}
        </select>
    </label>
{/snippet}

<div class="editor" data-testid="skin-editor" use:toTop>
    <div class="actions">
        <button type="button" data-testid="skin-edit-back" onclick={onclose}>← {t("skin.edit.back", "Volver")}</button>
        <strong>{skin.name}{dirty ? " •" : ""}</strong>
        <button type="button" data-testid="skin-edit-undo" disabled={!past.length} onclick={undo}>{t("store.undo", "Deshacer")}</button>
        <button type="button" class="primary" data-testid="skin-edit-save" disabled={!dirty} onclick={save}>{t("settings.save", "Guardar")}</button>
        <button type="button" data-testid="skin-edit-export" title={t("settings.skinExportHint", "Guarda su archivo, para compartirlo o usarlo de plantilla")}
            onclick={async () => { if (!dirty || await save()) onexport(skin.id); }}>{t("settings.skinExport", "Guardar copia…")}</button>
    </div>
    {#if message}<p class:failed role="status" data-testid="skin-edit-message">{message}</p>{/if}
    <label class="live"><input type="checkbox" data-testid="skin-edit-live" checked={draft.live} onchange={(event) => app.showSkinDraft(event.currentTarget.checked)} />
        {t("skin.edit.live", "Verlo también en la ventana mientras lo cambio")}</label>

    <h3>1. {t("skin.edit.step1", "Elige qué quieres cambiar")}</h3>
    <SkinViews {view} onpick={(id) => show(id)} />

    {#if view !== "file"}
        {#if view !== "colors" && view !== "window"}
            <h3>2. {t("skin.edit.step2", "Pulsa una pieza, o elígela en la lista")}</h3>
            <label class="field"><select data-testid="skin-edit-piece" aria-label={t("skin.edit.piece", "Pieza")} value={selected} onchange={(event) => { selected = event.currentTarget.value; }}>
                {#each pieces.filter(({ parts }) => parts.length) as { name, parts } (name)}
                    <optgroup label={name}>{#each parts as part (part)}<option value={part}>{nameOf(part)}{skin.parts[part] ? " •" : ""}</option>{/each}</optgroup>
                {/each}
            </select></label>
        {/if}
        <SkinPreview {skin} style={draft.style} {view} selected={view === "colors" || view === "window" ? "" : selected}
            onselect={(part) => { if (view === "colors" || view === "window") open(part); else selected = part; }} onmove={move} />
        {#if bars.length}<p>{t("skin.edit.hint", "Pulsa una pieza para cambiarla, o arrastra un botón a otro sitio de su barra.")}</p>{/if}
    {/if}

    {#if view === "file"}
        <div class="grid">
            <label class="field"><span>{t("projects.ghNewName", "Nombre")}</span><input type="text" maxlength="60" data-testid="skin-edit-name" value={skin.name} oninput={(event) => { const { value } = event.currentTarget; edit("name", (now) => { now.name = value; }); }} /></label>
            <label class="field"><span>{t("skin.edit.id", "Identificador (el de :theme)")}</span><input type="text" maxlength="64" data-testid="skin-edit-id" disabled={!draft.isNew} value={skin.id} oninput={(event) => { const { value } = event.currentTarget; edit("id", (now) => { now.id = value; }); }} /></label>
            <label class="field"><span>{t("skin.edit.version", "Versión")}</span><input type="text" maxlength="40" value={skin.version} oninput={(event) => { const { value } = event.currentTarget; edit("version", (now) => { now.version = value; }); }} /></label>
            <label class="field"><span>{t("skin.edit.author", "Autor")}</span><input type="text" maxlength="80" value={skin.author} oninput={(event) => { const { value } = event.currentTarget; edit("author", (now) => { now.author = value; }); }} /></label>
            <label class="field wide"><span>{t("ghm.description", "Descripción")}</span><input type="text" maxlength="400" value={skin.description} oninput={(event) => { const { value } = event.currentTarget; edit("description", (now) => { now.description = value; }); }} /></label>
            <label class="field wide"><span>{t("skin.edit.css", "CSS propio, para lo que no sale en el editor")}</span><textarea rows="10" spellcheck="false" data-testid="skin-edit-css" value={skin.css} oninput={(event) => { const { value } = event.currentTarget; edit("css", (now) => { now.css = value; }); }}></textarea></label>
        </div>
    {:else if view === "colors"}
        <div class="chips" role="group" aria-label={t("skin.edit.viewColors", "Colores y estilos")}>
            <button type="button" aria-pressed={draft.style === ""} data-testid="skin-edit-style" data-style-id="" onclick={() => pickStyle("")}>{t("skin.style.original", "Original")}</button>
            {#each skin.styles as { id, name } (id)}
                <button type="button" aria-pressed={draft.style === id} data-testid="skin-edit-style" data-style-id={id} onclick={() => pickStyle(id)}>{name}</button>
            {/each}
            <select data-testid="skin-edit-style-add" value="" aria-label={t("skin.edit.styleAdd", "Añadir un estilo…")} onchange={(event) => { const { value } = event.currentTarget; event.currentTarget.value = ""; if (value) addStyle(value); }}>
                <option value="">{t("skin.edit.styleAdd", "Añadir un estilo…")}</option>
                <option value="copia">{t("skin.edit.styleCopy", "Copia del que se ve")}</option>
                {#each app.themes as theme (theme.id)}<option value={theme.id}>{theme.label}</option>{/each}
            </select>
        </div>
        <p>{t("skin.edit.stylesHint", "Un estilo son otros colores para el mismo tema. Son opcionales: sin ninguno, el tema funciona igual. Las piezas que usan un color por su nombre cambian con ellos.")}</p>
        {#if ownStyle}
            <div class="grid">
                <label class="field"><span>{t("skin.edit.styleName", "Nombre del estilo")}</span><input type="text" maxlength="40" data-testid="skin-edit-style-name" value={ownStyle.name} oninput={(event) => { const { value } = event.currentTarget; edit(`${draft.style}.name`, (now) => { (paletteOf(now) as typeof ownStyle)!.name = value; }); }} /></label>
                <button type="button" class="bottom" data-testid="skin-edit-style-remove" onclick={removeStyle}>{t("skin.edit.styleRemove", "Quitar este estilo")}</button>
            </div>
        {/if}
        {@render palettes("skin", Object.keys(COLOR_VARS), palette.colors, fallback, palette.ansi, ownStyle ? "accentColor" : "", setColor, setAnsi)}
    {:else if view === "window"}
        <h3>2. {viewLabel(t, "window")}</h3>
        <div class="grid roomy">
            {#each layoutFields as [key, label, options] (key)}
                {@render choice(label, `skin-layout-${key}`, skin.layout[key], options.map((id) => [id, edges[id]]), (value) => edit(`layout.${key} ${value}`, (now) => { Object.assign(now.layout, { [key]: value }); }))}
            {/each}
        </div>
    {:else}
        {#if view === "popups" || view === "notices"}<p>{t("skin.edit.protected", "Los que piden permiso o confirman algo se ven siempre igual, para que ningún tema los disfrace.")}</p>{/if}
        <section data-testid="skin-part" data-part-id={selected}>
            <h3>3. {t("skin.edit.step3", "Cambia «{name}»").replace("{name}", nameOf(selected))}
                <button type="button" data-testid="skin-edit-reset" disabled={!Object.keys(style).length} onclick={() => edit(`reset ${selected}`, (now) => { delete now.parts[selected]; })}>{t("skin.edit.reset", "Dejar esta pieza como siempre")}</button></h3>
            <div class="chips" role="tablist" aria-label={nameOf(selected)}>
                {#each tabs as id (id)}
                    <button type="button" role="tab" aria-selected={tab === id} data-testid={`skin-tab-${id}`} onclick={() => { wantedTab = id; }}>{tabNames[id]}{TABS[id].some((key) => style[key] !== undefined) ? " •" : ""}</button>
                {/each}
            </div>

            {#if tab === "colors"}
                {#if SHELLS.includes(view)}
                    <p>{t("skin.edit.shellHint", "Lo que cambies aquí solo se ve en estas pestañas; lo demás es como en todas las terminales.")}</p>
                {/if}
                {#if fixedUnseen}<p data-testid="skin-edit-fixed-unseen">{t("skin.edit.fixedHint", "Los colores fijos solo se ven en el estilo «Original» y sin «Alto contraste»; los colores del tema, siempre.")}</p>{/if}
                {@render partColors("skin-edit", new Set(TABS.colors.filter((key) => keys.has(key))), style, themeColors, dot, set)}
                {#if selected === `terminal@${view}`}
                    {@render palettes(`skin-${view}`, TERMINAL_COLORS, skin.shells[view]?.colors ?? {}, (key) => palette.colors[key] ?? fallback(key), skin.shells[view]?.ansi, "",
                        (key, value) => editShell(view, key, (own) => { if (value) own.colors[key] = value; else delete own.colors[key]; }), (key, next) => editShell(view, `ansi.${key}`, (own) => { own.ansi = next; }))}
                {:else if selected === "terminal"}
                    {@render palettes("skin-terminal", TERMINAL_COLORS, palette.colors, fallback, palette.ansi, "", setColor, setAnsi)}
                {/if}
            {:else if tab === "text"}
                <div class="grid">
                    <label class="field"><span>{t("skin.edit.font", "Fuente")}</span><input type="text" maxlength="40" list="skin-edit-fonts" data-testid="skin-edit-font" placeholder={asBefore} value={style.font ?? ""} onchange={(event) => set("font", event.currentTarget.value.trim() || undefined)} /></label>
                    <datalist id="skin-edit-fonts">{#each app.fonts as font (font.id)}<option value={font.label}></option>{/each}</datalist>
                    {@render numberField("fontSize", t("settings.fontSize", "Tamaño"))}
                    {@render numberField("letterSpacing", t("skin.edit.letterSpacing", "Espacio entre letras"))}
                    {#if keys.has("textAlign")}{@render choice(t("skin.edit.align", "Alineación"), "skin-edit-textAlign", style.textAlign ?? "", [["", asBefore], ["left", edges.left], ["center", t("skin.edit.middle", "Centro")], ["right", edges.right]], (value) => set("textAlign", (value || undefined) as PartStyle["textAlign"]))}{/if}
                    {#each flags as [key, label] (key)}
                        {@render choice(label, `skin-edit-${key}`, style[key] === undefined ? "" : String(style[key]), [["", asBefore], ["true", t("skin.edit.yes", "Sí")], ["false", t("missingTool.no", "No")]], (value) => set(key, value ? value === "true" : undefined))}
                    {/each}
                </div>
            {:else if tab === "size"}
                {@render fields(numbers.size)}
            {:else if tab === "border"}
                {@render fields(numbers.corners)}
                <div class="grid roomy">
                    {#if keys.has("borderStyle")}{@render choice(t("skin.edit.borderStyle", "Trazo del borde"), "skin-edit-borderStyle", style.borderStyle ?? "", [["", asBefore], ["solid", t("skin.edit.solid", "Continuo")], ["dashed", t("skin.edit.dashed", "Rayas")], ["dotted", t("skin.edit.dotted", "Puntos")], ["double", t("skin.edit.double", "Doble")]], (value) => set("borderStyle", (value || undefined) as PartStyle["borderStyle"]))}{/if}
                    {#if keys.has("shadowColor")}{@render partColor("skin-edit", "shadowColor", t("skin.edit.shadowColor", "Color de la sombra"), t("skin.edit.shadowColor", "Color de la sombra"), style, themeColors, dot, set)}{/if}
                </div>
                {#if keys.has("radiusTopLeft")}<h4>{t("skin.edit.corners", "Esquinas, una a una")}</h4>{@render fields(numbers.radii)}{/if}
                {#if numbers.edges.some(([key]) => keys.has(key))}<h4>{t("skin.edit.sides", "Borde, lado a lado")}</h4>{@render fields(numbers.edges)}{/if}
            {:else if tab === "face"}
                <div class="grid">
                    {@render choice(t("skin.edit.content", "Qué se ve"), "skin-edit-content", style.content ?? "", [["", asBefore], ["icon", edges.icon], ["text", t("skin.edit.label", "Texto")], ["both", edges.both]], (value) => set("content", (value || undefined) as PartStyle["content"]))}
                    {#if keys.has("label")}
                        <label class="field"><span>{t("skin.edit.label", "Texto")}</span><input type="text" maxlength="40" data-testid="skin-edit-label" placeholder={nameOf(selected)} value={style.label ?? ""} oninput={(event) => set("label", event.currentTarget.value.trim() ? event.currentTarget.value : undefined)} /></label>
                    {/if}
                    {@render numberField("iconSize", t("skin.edit.iconSize", "Icono"))}
                    {@render choice(t("skin.edit.iconSide", "Sitio del icono"), "skin-edit-iconSide", style.iconSide ?? "", [["", asBefore], ["left", edges.left], ["right", edges.right], ["top", edges.top], ["bottom", edges.bottom]], (value) => set("iconSide", (value || undefined) as PartStyle["iconSide"]))}
                </div>
                <div class="grid roomy">{@render partColor("skin-edit", "iconColor", t("skin.edit.iconColor", "Color del icono"), t("skin.edit.iconColor", "Color del icono"), style, themeColors, dot, set)}</div>
                <div class="icons" role="group" aria-label={edges.icon}>
                    <button type="button" aria-pressed={!style.icon} onclick={() => set("icon", undefined)}>{asBefore}</button>
                    {#each Object.keys(ICONS) as id (id)}
                        <button type="button" class="icon" title={id} aria-label={id} aria-pressed={style.icon === id} data-testid={`skin-icon-${id}`} onclick={() => set("icon", id)}><svg class="face-icon drawn" viewBox="0 0 16 16" aria-hidden="true"><path d={iconPath(id)} /></svg></button>
                    {/each}
                </div>
                <label class="field"><span>{t("skin.edit.svg", "Otro icono: el trazado (d) de un SVG de 16 × 16")}</span><input type="text" maxlength="4000" spellcheck="false" data-testid="skin-edit-svg" value={style.icon && !ICONS[style.icon] ? style.icon : ""} onchange={(event) => set("icon", event.currentTarget.value.trim() || undefined)} /></label>
            {:else if tab === "place"}
            <div class="grid roomy">
                {#if bar && place}
                    {@render choice(t("skin.edit.side", "Sitio en su barra"), "skin-edit-side", place.side, [["start", t("skin.edit.start", "Al principio")], ["center", t("skin.edit.center", "En el centro")], ["end", t("skin.edit.end", "Al final")]],
                        (value) => move(bar!, place!.menu ? menuItem(place!.menu) : selected, value as BarSide, value === "end" ? 0 : 99))}
                    {#if !isMenu(selected) && canGroup(selected)}
                        {@render choice(t("skin.edit.menu", "En un menú"), "skin-edit-menu", place.menu ?? "", [["", t("settings.skinNone", "Ninguno")], ...menus.map((id): [string, string] => [id, skin.menus[id].label]), ["new", t("skin.edit.menuNew", "Uno nuevo")]], group)}
                    {/if}
                    <div class="field wide"><span>{t("skin.edit.order", "Orden")} · {barLabel(t, bar)}</span><span class="row" data-testid="skin-order">
                        <button type="button" data-testid="skin-edit-before" title={t("skin.edit.before", "Mover hacia el principio")} aria-label={t("skin.edit.before", "Mover hacia el principio")} disabled={Boolean(place.menu) || (place.side === "start" && place.index === 0)} onclick={() => step(-1)}>←</button>
                        {#each sequence as list, at (at)}
                            {#if at}<span class="divider" aria-hidden="true"></span>{/if}
                            {#each list as id (id)}<button type="button" class="step" aria-pressed={selected === id} data-order={id} onclick={() => { selected = id; }}>{inLine.indexOf(id) + 1}. {nameOf(id)}</button>{/each}
                        {/each}
                        <button type="button" data-testid="skin-edit-after" title={t("skin.edit.after", "Mover hacia el final")} aria-label={t("skin.edit.after", "Mover hacia el final")} disabled={Boolean(place.menu) || (place.side === "end" && inLine.at(-1) === selected)} onclick={() => step(1)}>→</button>
                    </span></div>
                {/if}
                {#if keys.has("hidden")}<label class="field check"><input type="checkbox" data-testid="skin-edit-hidden" checked={style.hidden ?? false} onchange={(event) => set("hidden", event.currentTarget.checked || undefined)} /><span>{t("skin.edit.hidden", "Ocultarlo (sigue en la paleta y en sus atajos)")}</span></label>{/if}
            </div>
            {#if isMenu(selected) && skin.menus[menuId(selected)]}
                {@const menu = skin.menus[menuId(selected)]}
                <div class="grid">
                    <label class="field"><span>{t("skin.edit.label", "Texto")}</span><input type="text" maxlength="40" data-testid="skin-edit-menu-label" value={menu.label} oninput={(event) => { const { value } = event.currentTarget; if (value.trim()) edit(`${selected}.label`, (now) => { now.menus[menuId(selected)].label = value; }); }} /></label>
                    <div class="field wide"><span>{t("skin.edit.menuItems", "Botones de este menú")}</span><span class="row">
                        {#each menu.items as id (id)}<button type="button" onclick={() => { selected = id; }}>{nameOf(id)}</button>{/each}
                    </span></div>
                </div>
            {/if}

            {/if}
        </section>
    {/if}
</div>

<style>
    .editor,
    section { display: flex; flex-direction: column; gap: 10px; min-width: 0; }

    .actions,
    .chips,
    .icons,
    .row { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; }

    .actions strong { flex: 1 1 100px; overflow: hidden; font-size: calc(13px * var(--letters, 1)); text-overflow: ellipsis; }

    p { margin: 0; color: var(--muted); font-size: calc(11px * var(--letters, 1)); }
    p.failed { color: var(--danger); }
    h3 { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px; margin: 8px 0 0; font-size: calc(12.5px * var(--letters, 1)); }
    h4 { margin: 6px 0 0; color: var(--muted); font-size: calc(11px * var(--letters, 1)); font-weight: 600; }

    button,
    select,
    input:not([type="checkbox"], [type="color"]),
    textarea {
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
    button:hover:not(:disabled) { border-color: var(--accent); }
    button:disabled { cursor: default; opacity: 0.5; }
    button:is(.primary, [aria-pressed="true"], [aria-selected="true"]) { border-color: var(--accent); background: var(--accent-soft); font-weight: 700; }

    .divider { align-self: stretch; width: 1px; background: var(--border); }
    .step { max-width: 100%; overflow: hidden; text-overflow: ellipsis; }
    .live { display: flex; align-items: center; gap: 7px; font-size: calc(11px * var(--letters, 1)); }
    .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(170px, 1fr)); gap: 9px 12px; }
    .grid.roomy { grid-template-columns: repeat(auto-fill, minmax(min(100%, 240px), 1fr)); }
    .grid.numbers { grid-template-columns: repeat(auto-fill, minmax(118px, 1fr)); }
    .grid .bottom { align-self: end; }
    .field { display: flex; min-width: 0; flex-direction: column; justify-content: flex-end; gap: 4px; font-size: calc(11px * var(--letters, 1)); }
    .field > span:first-child { color: var(--muted); }
    .field > :is(input, select, textarea) { width: 100%; }
    .field.wide { grid-column: 1 / -1; }
    .field.check { flex-direction: row; align-items: center; justify-content: flex-start; }
    .field.check input { width: auto; }
    textarea { font-family: var(--terminal-font); resize: vertical; }

    .icon { display: inline-flex; width: 30px; align-items: center; justify-content: center; padding: 0; }
</style>
