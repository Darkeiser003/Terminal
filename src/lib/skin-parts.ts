// Las fichas de un tema instalable (`bars`, `menus` y `parts` en su archivo):
// qué botón va en cada sitio de SU barra y cómo se ve cada pieza. Lo usan la
// ventana, para pintar, y el editor de temas, para su vista previa. Los nombres,
// los límites y los iconos salen de `theme-parts.json`, que también lee Rust.

import vocabulary from '../../src-tauri/resources/theme-parts.json';
import type { BarOrder, PartStyle, ShellKind, Skin } from './types';

export type BarId = keyof typeof vocabulary.bars;
export type BarSide = 'start' | 'center' | 'end';
export type NumberKey = keyof typeof vocabulary.numbers;

export const BAR_IDS = Object.keys(vocabulary.bars) as BarId[];
export const BAR_SIDES: readonly BarSide[] = ['start', 'center', 'end'];
export const AREAS: readonly string[] = vocabulary.areas;
export const ICONS: Readonly<Record<string, string>> = vocabulary.icons;
export const NUMBER_LIMITS = vocabulary.numbers as Record<NumberKey, [number, number]>;
const MENU_PREFIX = 'menu:';

/** Los menús del botón derecho: sus opciones se ordenan como los botones de una
 *  barra, y sus tres lados son grupos con una raya en medio. */
export const isContextMenu = (bar: string) => vocabulary.contextMenus.includes(bar);
export const canGroup = (control: string) => !vocabulary.notInMenus.includes(control)
    && !vocabulary.contextMenus.some((bar) => barControls(bar as BarId).includes(control));

/** Las clases de terminal que un tema puede pintar aparte. */
export const SHELLS: readonly string[] = vocabulary.shells;
export const shellFamily = (kind: ShellKind | undefined, envId = ''): string => {
    const name = kind ?? (envId.startsWith('lang:') ? 'repl' : envId === 'pwsh' ? 'powershell' : envId);
    return SHELLS.includes(name) ? name : 'bash';
};
export const isMenu = (item: string) => item.startsWith(MENU_PREFIX);
export const menuItem = (id: string) => `${MENU_PREFIX}${id}`;
export const menuId = (item: string) => item.slice(MENU_PREFIX.length);

/** Los botones de una barra, en su orden de fábrica. */
export const barControls = (bar: BarId): string[] => BAR_SIDES.flatMap((side) => vocabulary.bars[bar][side]);

/** Los colores del tema, por el nombre de su ajuste, en la variable que usa la
 *  ventana. Una pieza que los nombra cambia con el estilo y el alto contraste. */
export const COLOR_VARS: Readonly<Record<string, string>> = {
    accentColor: '--accent', accentSoftColor: '--accent-soft', uiBackgroundColor: '--app-bg', uiSurfaceColor: '--surface',
    uiSurfaceAltColor: '--surface-alt', uiBorderColor: '--border', uiTextColor: '--text', uiMutedColor: '--muted',
    uiDangerColor: '--danger', uiWarningColor: '--warning', uiSuccessColor: '--success', uiFavoriteColor: '--favorite', uiOnlineColor: '--online',
    terminalBackground: '--terminal-bg', terminalForeground: '--terminal-fg', terminalCursorColor: '--terminal-cursor', terminalSelectionColor: '--terminal-selection',
};

type Arranged = Pick<Skin, 'bars' | 'menus'>;

/** Qué va en cada lado de la barra. Un botón que el tema no nombra sigue en su
 *  sitio de siempre: uno añadido en otra versión no puede quedar perdido. */
export function arrangeBar(bar: BarId, skin: Arranged | null | undefined): BarOrder {
    const factory: BarOrder = vocabulary.bars[bar];
    const wanted = skin?.bars?.[bar];
    if (!wanted) return { start: [...factory.start], center: [...factory.center], end: [...factory.end] };
    const own = new Set(barControls(bar));
    const placed = new Set<string>();
    const take = (list: readonly string[] = []) => list.filter((item) => {
        const known = isMenu(item) ? Boolean(skin?.menus?.[menuId(item)]) : own.has(item);
        if (!known || placed.has(item)) return false;
        placed.add(item);
        if (isMenu(item)) for (const inside of skin!.menus[menuId(item)].items) placed.add(inside);
        return true;
    });
    const order: BarOrder = { start: take(wanted.start), center: take(wanted.center), end: take(wanted.end) };
    for (const side of BAR_SIDES) order[side].push(...factory[side].filter((item) => !placed.has(item)));
    return order;
}

/** Lleva un elemento a otro sitio de su barra. `index` cuenta sin él. */
export function moveItem(order: BarOrder, item: string, side: BarSide, index: number): BarOrder {
    const without = (list: readonly string[]) => list.filter((other) => other !== item);
    const next: BarOrder = { start: without(order.start), center: without(order.center), end: without(order.end) };
    next[side].splice(Math.max(0, Math.min(index, next[side].length)), 0, item);
    return next;
}

/** Lo adelanta o atrasa un puesto; al acabar un lado, pasa al siguiente. */
export function stepItem(order: BarOrder, item: string, by: -1 | 1): BarOrder {
    const at = locate(order, item);
    if (!at) return order;
    const index = at.index + by;
    if (index >= 0 && index < order[at.side].length) return moveItem(order, item, at.side, index);
    const side = BAR_SIDES[BAR_SIDES.indexOf(at.side) + by];
    return side ? moveItem(order, item, side, by > 0 ? 0 : order[side].length) : order;
}

/** Los grupos de un menú del botón derecho, sin lo que no toca enseñar. */
export const menuGroups = (bar: BarId, skin: Skin | null | undefined, shows: (item: string) => boolean): string[][] =>
    BAR_SIDES.map((side) => arrangeBar(bar, skin)[side].filter((item) => shows(item) && !skin?.parts[item]?.hidden)).filter((group) => group.length);

/** El sitio de un botón o menú en su barra; el de uno agrupado, el de su menú. */
export function locate(order: BarOrder, item: string, menus: Skin['menus'] = {}): { side: BarSide; index: number; menu: string | null } | null {
    for (const side of BAR_SIDES) {
        const index = order[side].findIndex((other) => other === item || (isMenu(other) && menus[menuId(other)]?.items.includes(item)));
        if (index >= 0) return { side, index, menu: order[side][index] === item ? null : menuId(order[side][index]) };
    }
    return null;
}

export const barOf = (skin: Arranged, item: string): BarId | undefined =>
    BAR_IDS.find((bar) => locate(arrangeBar(bar, skin), item, skin.menus) !== null);

/** Mete un botón en un menú de su barra, en uno nuevo que ocupa su sitio
 *  (`new`), o lo deja suelto al lado del suyo (`null`). Un menú vacío se va.
 *  Devuelve el menú en el que queda. */
export function putInMenu(skin: Skin, bar: BarId, control: string, target: string | null, label = 'Menú'): string | null {
    const order = arrangeBar(bar, skin);
    const at = locate(order, control, skin.menus);
    if (!at || at.menu === target || (target && !canGroup(control))) return at?.menu ?? null;
    const list = order[at.side];
    let place = at.index;
    if (at.menu) {
        const items = skin.menus[at.menu].items.filter((other) => other !== control);
        if (items.length) {
            skin.menus[at.menu].items = items;
            place += 1;
        } else {
            delete skin.menus[at.menu];
            delete skin.parts[menuItem(at.menu)];
            list.splice(at.index, 1);
        }
    } else list.splice(at.index, 1);
    let menu = target;
    if (menu === 'new') {
        let number = 1;
        while (skin.menus[`menu-${number}`]) number += 1;
        menu = `menu-${number}`;
        skin.menus[menu] = { label, items: [control] };
        list.splice(place, 0, menuItem(menu));
    } else if (menu) skin.menus[menu].items = [...skin.menus[menu].items, control];
    else list.splice(place, 0, control);
    skin.bars[bar] = order;
    return menu;
}

/** Cambia una propiedad de una pieza; `undefined` la deja como siempre. */
export function setPart<K extends keyof PartStyle>(skin: Pick<Skin, 'parts'>, part: string, key: K, value: PartStyle[K] | undefined): void {
    const { [key]: _, ...rest } = skin.parts[part] ?? {};
    const next = value === undefined ? rest : { ...rest, [key]: value };
    if (Object.keys(next).length) skin.parts[part] = next;
    else delete skin.parts[part];
}

/** Las propiedades de una pieza que son un color: lo que da también un estilo. */
export const PART_COLORS = ['color', 'background', 'gradient', 'borderColor', 'iconColor', 'shadowColor', 'hoverColor', 'hoverBackground', 'hoverBorderColor',
    'activeColor', 'activeBackground', 'activeBorderColor'] as const satisfies readonly (keyof PartStyle)[];
export type PartColorKey = (typeof PART_COLORS)[number];

const PLAIN = ['environment', 'favorites', 'tab-list', 'chat-tabs', 'running', 'tab-colors'];
const SIZED = ['toolbar', 'tabs', 'tab', 'explorer-bar', 'explorer-actions', 'chat-bar', 'chat-tab', 'chat-select', 'chat-button', 'panel-button', 'panel-field', 'menu-item', 'notice-button', 'dialog-field', 'dialog-item'];

/** Una zona es un sitio de la ventana; también la de una sola clase de terminal
 *  (`tab@cmd`). Lo demás son botones y opciones. */
export const isArea = (part: string) => AREAS.includes(part.split('@')[0]);

/** Lo único que se cambia en las piezas que son una raya. */
const LINES: Record<string, (keyof PartStyle)[]> = {
    'menu-separator': ['thickness', 'radius', 'background', 'marginTop', 'marginBottom', 'marginLeft', 'marginRight'],
    scrollbar: ['thickness', 'radius', 'background', 'hoverBackground'],
};
const CORNERS = { radiusTopLeft: 'top-left', radiusTopRight: 'top-right', radiusBottomLeft: 'bottom-left', radiusBottomRight: 'bottom-right' } as const;
const EDGES = { borderTop: 'top', borderBottom: 'bottom', borderLeft: 'left', borderRight: 'right' } as const;
/** El icono, a cada lado del texto. */
const FLOWS = { left: 'row', right: 'row-reverse', top: 'column', bottom: 'column-reverse' } as const;
/** La letra de la terminal es del usuario (Ajustes), no del tema. */
const TEXT = ['font', 'fontSize', 'bold', 'italic', 'uppercase', 'textAlign', 'letterSpacing', 'color'] as const;

/** No tienen elemento propio en la ventana: solo sitio en su barra. */
const PLACES = ['tab-list', 'chat-tabs'];
/** Lo que no haría nada, por pieza: sin letra suya, con una sola cosa dentro, o
 *  puesta por encima de lo demás. El fondo de la terminal es uno de sus colores. */
const USELESS: [parts: string[], keys: readonly (keyof PartStyle)[]][] = [
    [['workspace', 'terminals', 'terminal', 'tab-colors'], TEXT],
    [['toolbar', 'tabs', 'explorer-bar', 'explorer-actions', 'chat-bar', 'chat-options', 'chat-footer', 'chat-field', 'search', 'menu', 'chat-select'], ['textAlign']],
    [['workspace', 'terminal', 'environment', 'explorer-path', 'chat-question', 'chat-answer', 'chat-code', 'chat-footer', 'chat-select', 'chat-button'], ['gap']],
    [['terminal'], ['paddingX', 'paddingY', 'background', 'gradient']],
    [['explorer-item'], ['marginRight']],
    // Un campo es una sola cosa, y estos botones solo llevan texto.
    [['panel-field', 'panel-button', 'dialog-field', 'notice-button', 'favorites'], ['gap']],
    // La flecha del desplegable va en el sitio del degradado.
    [['chat-select', 'panel-field'], ['gradient']],
    // La que está bajo el ratón es la elegida: su color es el de «abierto».
    [['dialog-item'], ['hoverColor', 'hoverBackground', 'hoverBorderColor']],
    [['menu', 'search'], ['marginLeft', 'marginRight', 'marginTop', 'marginBottom']],
];
/** Lo que puede estar abierto, elegido o encendido. */
const OPENS = ['projects', 'library', 'dependencies', 'settings', 'language', 'explorer-toggle', 'split', 'chat-toggle', 'chat-history', 'tab', 'chat-tab', 'panel-button', 'menu-item', 'dialog-item'];

/** Las propiedades que hacen algo en esa pieza: el editor no ofrece otras. */
export function partKeys(part: string, layout: Skin['layout']): ReadonlySet<keyof PartStyle> {
    if (LINES[part]) return new Set(LINES[part]);
    if (PLACES.includes(part)) return new Set();
    const area = isArea(part);
    const keys = new Set<keyof PartStyle>(['paddingX', 'paddingY', 'marginLeft', 'marginRight', 'marginTop', 'marginBottom', 'gap',
        'radius', ...Object.keys(CORNERS) as (keyof typeof CORNERS)[], 'borderWidth', ...Object.keys(EDGES) as (keyof typeof EDGES)[], 'borderStyle',
        'shadow', 'shadowColor', 'opacity', 'background', 'gradient', 'borderColor', ...TEXT]);
    const kind = part.split('@')[0];
    if (part === 'toolbar' || part === 'tabs') keys.add(isColumn(layout[part]) ? 'width' : 'size');
    else if (!area || SIZED.includes(kind)) { keys.add('size'); keys.add('width'); }
    if (!area) keys.add('hidden');
    if (!area && !PLAIN.includes(part)) for (const key of ['content', 'icon', 'iconSize', 'iconSide', 'iconColor'] as const) keys.add(key);
    // El texto de un menú es su nombre (`menus`).
    if (!area && !PLAIN.includes(part) && !isMenu(part)) keys.add('label');
    if (isPressable(part)) for (const key of ['hoverColor', 'hoverBackground', 'hoverBorderColor'] as const) keys.add(key);
    if (OPENS.includes(kind)) for (const key of ['activeColor', 'activeBackground', 'activeBorderColor'] as const) keys.add(key);
    for (const [parts, useless] of USELESS) if (parts.includes(kind)) for (const key of useless) keys.delete(key);
    if (part === 'environment' && isColumn(layout.toolbar)) keys.delete('width');
    // Las pestañas llenan su barra: con el alto fijo, el relleno no se nota.
    if (part === 'tabs' && !isColumn(layout.tabs)) keys.delete('paddingY');
    return keys;
}

const PANELS = ['projects', 'library', 'dependencies', 'settings'];
/** Si de fábrica, o por el tema, se ve el texto de un botón. */
export function showsText(part: string, skin: Pick<Skin, 'parts' | 'layout'>): boolean {
    if (isArea(part) || PLAIN.includes(part) || BAR_IDS.some((bar) => isContextMenu(bar) && barControls(bar).includes(part))) return true;
    const content = skin.parts[part]?.content;
    if (content) return content !== 'icon';
    return PANELS.includes(part) ? skin.layout.buttons !== 'icon' : part === 'new-folder' || part === 'new-file' || isMenu(part);
}

/** Si de fábrica, o por el tema, se ve el icono de un botón. */
export const showsIcon = (part: string, { parts, layout }: Pick<Skin, 'parts' | 'layout'>): boolean => {
    const content = parts[part]?.content;
    if (content) return content !== 'text';
    if (parts[part]?.icon) return true;
    return PANELS.includes(part) ? layout.buttons !== 'auto' || isColumn(layout.toolbar) : isMenu(part) || (part in FACTORY_ICONS && !['new-folder', 'new-file'].includes(part));
};

/** El icono de fábrica de cada botón, para la vista previa. */
export const FACTORY_ICONS: Readonly<Record<string, string>> = {
    refresh: 'refresh', projects: 'folder', library: 'book', dependencies: 'box', settings: 'sliders', language: 'globe',
    'explorer-toggle': 'folder', split: 'columns', unsplit: 'square', 'new-tab': 'plus', 'chat-toggle': 'sparkles',
    'explorer-up': 'arrow-up', 'explorer-follow': 'target', 'explorer-refresh': 'refresh', 'explorer-cd': 'terminal', 'explorer-close': 'close',
    'new-folder': 'folder-plus', 'new-file': 'file-plus', 'open-system': 'external', 'chat-new': 'plus', 'chat-history': 'clock', 'chat-close': 'close',
};

/** El dibujo de un icono: uno de la lista o el trazado propio del tema. */
export const iconPath = (icon: string | undefined): string | null => (icon ? ICONS[icon] ?? icon : null);

const FACES = { icon: ['block', 'none'], text: ['none', 'inline'], both: ['block', 'inline'] } as const;

/** Las propiedades CSS de una ficha, para el elemento en sí. */
export function partDeclarations(style: PartStyle, bar?: 'horizontal' | 'vertical'): Record<string, string> {
    const css: Record<string, string> = {};
    const px = (property: string, value: number | undefined) => { if (value !== undefined) css[property] = `${value}px`; };
    if (bar) {
        // El grosor de una barra lo reparte `--toolbar-size` o `--tabs-size`.
        if (style.size !== undefined && bar === 'horizontal') for (const property of ['height', 'min-height', 'flex-basis']) px(property, style.size);
        if (style.width !== undefined && bar === 'vertical') px('width', style.width);
    } else {
        if (style.size !== undefined) { px('height', style.size); px('min-height', style.size); px('min-width', style.size); }
        if (style.width !== undefined) { px('width', style.width); px('max-width', style.width); css.flex = `0 0 ${style.width}px`; }
    }
    px('font-size', style.fontSize);
    if (style.font) css['font-family'] = `"${style.font}", var(--ui-font)`;
    if (style.bold !== undefined) css['font-weight'] = style.bold ? '700' : '400';
    if (style.italic !== undefined) css['font-style'] = style.italic ? 'italic' : 'normal';
    if (style.uppercase !== undefined) css['text-transform'] = style.uppercase ? 'uppercase' : 'none';
    if (style.textAlign) { css['text-align'] = style.textAlign; css['justify-content'] = style.textAlign; }
    px('padding-left', style.paddingX); px('padding-right', style.paddingX);
    px('padding-top', style.paddingY); px('padding-bottom', style.paddingY);
    px('margin-left', style.marginLeft); px('margin-right', style.marginRight);
    px('margin-top', style.marginTop); px('margin-bottom', style.marginBottom);
    px('gap', style.gap);
    px('border-radius', style.radius);
    for (const [key, corner] of Object.entries(CORNERS)) px(`border-${corner}-radius`, style[key as keyof typeof CORNERS]);
    // Sin grosor puesto, elegir el trazo enseña el borde de siempre: sin esto,
    // lo que no lo tiene sacaría el de 3 px del navegador.
    const edges = Object.entries(EDGES).filter(([key]) => style[key as keyof typeof EDGES] !== undefined);
    const width = style.borderWidth ?? (style.borderStyle && !edges.length ? 1 : undefined);
    if (width !== undefined) { px('border-width', width); css['border-style'] = style.borderStyle ?? 'solid'; }
    for (const [key, edge] of edges) { px(`border-${edge}-width`, style[key as keyof typeof EDGES]); css[`border-${edge}-style`] = style.borderStyle ?? 'solid'; }
    px('letter-spacing', style.letterSpacing);
    if (style.opacity !== undefined) css.opacity = String(style.opacity / 100);
    if (style.iconSide) css['flex-direction'] = FLOWS[style.iconSide];
    if (style.hidden) css.display = 'none';
    return css;
}

/** Dentro de una pieza con su color, `--text` y `--muted` son los suyos. */
const PLAIN_VARS: Record<string, string> = { '--text': '--plain-text', '--muted': '--plain-muted' };
const paint = (value: string | undefined, fixed: boolean): string | undefined =>
    (!value || (!fixed && value.startsWith('#')) ? undefined : COLOR_VARS[value] ? `var(${PLAIN_VARS[COLOR_VARS[value]] ?? COLOR_VARS[value]})` : value);

/** Los colores van aparte: los de reposo no pueden tapar los de pasar el ratón
 *  ni los de lo que está abierto, que dicen dónde se está. Con `fixed` apagado
 *  no salen los `#rrggbb`, que no siguen ni al estilo ni al alto contraste. */
export function partColors(style: PartStyle, state: 'rest' | 'hover' | 'active' = 'rest', fixed = true): Record<string, string> {
    const css: Record<string, string> = {};
    const put = (property: string, value: string | undefined) => {
        const color = paint(value, fixed);
        if (color) css[property] = color;
    };
    put('color', state === 'rest' ? style.color : state === 'hover' ? style.hoverColor : style.activeColor);
    const under = state === 'rest' ? style.background : state === 'hover' ? style.hoverBackground : style.activeBackground ?? 'accentSoftColor';
    if (css.color === 'var(--accent)' && under === 'accentSoftColor') css.color = 'var(--accent-on-soft)';
    put('background', state === 'rest' ? style.background : state === 'hover' ? style.hoverBackground : style.activeBackground);
    put('border-color', state === 'rest' ? style.borderColor : state === 'hover' ? style.hoverBorderColor : style.activeBorderColor);
    const end = state === 'rest' && paint(style.gradient, fixed);
    if (end) css.background = `linear-gradient(${css.background ?? 'var(--surface)'}, ${end})`;
    return css;
}

const BORDERLESS = ['workspace', 'terminals', 'explorer-actions', 'explorer-path', 'explorer-item', 'chat-question', 'chat-answer', 'chat-new', 'chat-history', 'chat-close', 'menu-item'];
/** Con el color de borde de un estilo, que no lleva grosores: la pieza que ni de
 *  fábrica ni por el tema tiene borde saca uno fino, o no se vería nada. */
export const withBorders = (parts: Skin['parts'], skin: Pick<Skin, 'parts'> | null): Skin['parts'] =>
    Object.fromEntries(Object.entries(parts).map(([part, style]) => {
        const bare = BORDERLESS.includes(part) || BAR_IDS.some((bar) => isContextMenu(bar) && barControls(bar).includes(part));
        const wanted = style.borderColor ?? style.hoverBorderColor ?? style.activeBorderColor;
        const themed = skin?.parts[part] ?? {};
        const drawn = ['borderWidth', 'borderStyle', ...Object.keys(EDGES)].some((key) => key in themed);
        return [part, bare && wanted && !drawn ? { borderWidth: 1, borderColor: 'transparent', ...style } : style];
    }));

export const inlineStyle = (css: Record<string, string>): string =>
    Object.entries(css).map(([property, value]) => `${property}: ${value}`).join('; ');

const SELECTORS: Record<string, string> = {
    environment: "[data-control='environment'] .env-select",
    favorites: "[data-control='favorites'] > button",
    'chat-select': "[data-part='chat-options'] :is(select, input[type='text'])",
    'chat-button': ":is([data-part='chat-code'], [data-part='chat-footer'], [data-part='chat'] :is(.actions, .help)) button",
    // Un enlace dentro de una tabla no es un botón.
    'panel-button': "[data-part='panel'] button:not(:where(.store-link))",
    'panel-field': "[data-part='panel'] :is(select, textarea, input:not([type='checkbox'], [type='radio'], [type='color'], [type='range']))",
    // Sin peso: la ficha de una opción suelta manda sobre la de todas.
    'menu-item': ":where([data-part='menu'] :is(button, [role='option']):not(.swatch))",
    'notice-button': "[data-part='notice'] button",
    'dialog-field': "[data-part='dialog'] input",
    'dialog-item': "[data-part='dialog'] [role='option']",
};
/** Botones cuyo texto puede ocupar varias líneas: su alto es el mínimo. */
const WRAPS = ['chat-button', 'panel-button', 'menu-item', 'notice-button', 'dialog-item'];
const PRESSABLE_AREAS = ['tab', 'chat-tab', 'chat-button', 'panel-button', 'menu-item', 'notice-button', 'dialog-item'];
const ACTIVE = ":is(.active, .on, [aria-selected='true'])";
/** Lo que responde al ratón o puede estar abierto; una zona, no. */
export const isPressable = (part: string) => !isArea(part) || PRESSABLE_AREAS.includes(part.split('@')[0]);
export function selectorOf(part: string): string {
    const [area, shell] = part.split('@');
    if (shell) return `[data-part='${area}'][data-shell='${shell}']`;
    return SELECTORS[part] ?? (isArea(part) ? `[data-part='${part}']` : `[data-control='${part}']`);
}
/** Zonas que casi no llevan texto suyo: su letra es la de los botones y campos
 *  que tienen dentro. Sin peso, para que mande la ficha de cada uno. */
const HOLDERS = ['toolbar', 'tabs', 'explorer', 'explorer-bar', 'explorer-actions', 'chat-bar', 'search'];
const HELD = ":is(button, input, small, [role='tab'], [aria-live], .chat-tab)";
/** Lo que dentro de una pieza lleva un color propio y sigue al de la pieza. */
const FOLLOWERS: Record<string, string> = { tab: '.tab-close', 'chat-tab': 'button', 'explorer-item': '.name', environment: '.env-chevron' };
const LETTERS = ['font-family', 'font-size', 'font-weight', 'font-style', 'text-transform', 'letter-spacing'];
const FIELDS = ':is(button, input, select, textarea)';
/** Lo escrito dentro de una pieza con su propio color o tamaño sigue a los suyos. */
const lettering = (color?: string, fontSize?: number): Record<string, string> => ({
    // El acento va justo de contraste: su gris se aclara, no se apaga.
    ...(color ? { '--text': color, '--muted': `color-mix(in srgb, ${color} 72%, ${color.startsWith('var(--accent') ? 'var(--plain-text)' : 'transparent'})` } : {}),
    ...(fontSize === undefined ? {} : { '--letters': `calc(${fontSize} / 12)` }),
});
const only = (css: Record<string, string>, names: string[]) => Object.fromEntries(Object.entries(css).filter(([name]) => names.includes(name)));
const rule = (selector: string, css: Record<string, string>) => (Object.keys(css).length ? `${selector} { ${inlineStyle(css)} }\n` : '');
export const isColumn = (side?: string) => side === 'left' || side === 'right';

/** Las fichas como CSS. Va antes que el del autor, que puede afinarlo. */
export function partsCss(skin: Pick<Skin, 'parts' | 'layout'>, fixedColors = true): string {
    let css = '';
    const vertical = isColumn(skin.layout.toolbar);
    // Lo de una clase de terminal, después de lo de todas.
    // El navegador no deja que los botones y los campos hereden estas dos.
    if (Object.values(skin.parts ?? {}).some(({ letterSpacing, uppercase }) => letterSpacing !== undefined || uppercase !== undefined)) css += rule(':where(button, select, input, textarea)', { 'letter-spacing': 'inherit', 'text-transform': 'inherit' });
    const parts = Object.entries(skin.parts ?? {}).sort(([one], [other]) => Number(one.includes('@')) - Number(other.includes('@')));
    for (const [part, style] of parts) {
        if (part === 'scrollbar') {
            // La de la terminal la dibuja xterm con su medida en el elemento.
            const size: Record<string, string> = style.thickness === undefined ? {} : { width: `${style.thickness}px`, height: `${style.thickness}px` };
            const thumb = { ...(style.radius === undefined ? {} : { 'border-radius': `${style.radius}px` }), ...partColors(style, 'rest', fixedColors) };
            css += rule('::-webkit-scrollbar', size)
                + rule('.xterm .scrollbar.vertical > .slider', Object.keys(size).length ? { 'min-width': size.width, 'max-width': size.width } : {})
                + rule('::-webkit-scrollbar-thumb', thumb) + rule('.xterm .scrollbar > .slider', thumb)
                + rule('::-webkit-scrollbar-thumb:hover', partColors(style, 'hover', fixedColors)) + rule('.xterm .scrollbar > .slider:hover', partColors(style, 'hover', fixedColors));
            continue;
        }
        const selector = selectorOf(part);
        const bar = part === 'toolbar' ? (vertical ? 'vertical' : 'horizontal')
            : part === 'tabs' ? (isColumn(skin.layout.tabs) ? 'vertical' : 'horizontal') : undefined;
        const declared = partDeclarations(part === 'environment' && vertical ? { ...style, width: undefined } : style, bar);
        if (style.size !== undefined && WRAPS.includes(part)) declared.height = 'auto';
        css += rule(selector, declared);
        if (!HOLDERS.includes(part)) {
            // Los botones y los campos de dentro son otras piezas, con su ficha.
            if (style.color && part !== 'menu') css += rule(`:where(${selector} ${FIELDS})`, { '--text': 'var(--plain-text)', '--muted': 'var(--plain-muted)' });
            css += rule(selector, lettering(undefined, style.fontSize));
        }
        // El desplegable pinta su fondo con esta (app.css).
        const field = ['panel-field', 'chat-select'].includes(part) && paint(style.background, fixedColors);
        if (field && field !== 'var(--surface-alt)') css += rule(`:where(${selector})`, { '--surface-alt': field });
        // Sus botones van en grupos: la separación es también la de dentro.
        if (part === 'toolbar') css += rule(`${selector} > *`, only(declared, ['gap']));
        const area = part.split('@')[0];
        if (HOLDERS.includes(part)) {
            css += rule(`:where(${selector} ${HELD})`, only(declared, LETTERS)) + rule(`:where(${selector} ${HELD}:not(:hover, ${ACTIVE}))`, only(partColors(style, 'rest', fixedColors), ['color']));
        } else if (FOLLOWERS[area] && (style.color || style.hoverColor || style.activeColor)) css += rule(`:where(${selector} ${FOLLOWERS[area]})`, { color: 'inherit' });
        if (style.thickness !== undefined) css += rule(selector, { height: `${style.thickness}px` });
        // La marca de dónde cae una pestaña arrastrada también es una sombra.
        if (style.shadow !== undefined || style.shadowColor) {
            css += rule(`${selector}:not(.drop-before, .drop-after)`, { 'box-shadow': `0 2px ${style.shadow ?? 10}px ${paint(style.shadowColor, fixedColors) ?? 'rgb(0 0 0 / 55%)'}` });
        }
        const iconColor = paint(style.iconColor, fixedColors);
        if (iconColor) css += rule(`${selector} .face-icon`, { color: iconColor });
        const colors = (state: 'rest' | 'hover' | 'active') => { const own = partColors(style, state, fixedColors); return { ...own, ...(HOLDERS.includes(part) ? {} : lettering(own.color)) }; };
        css += rule(isPressable(part) ? `${selector}:not(:hover, ${ACTIVE})` : selector, colors('rest'));
        if (isPressable(part)) {
            css += rule(`${selector}:hover:not(${ACTIVE})`, colors('hover'));
            css += rule(`${selector}${ACTIVE}`, colors('active'));
        }
        // El selector de entorno vive en un hueco que crece: el ancho es suyo.
        if (part === 'environment' && style.width !== undefined && !vertical) {
            css += rule("[data-control='environment']", { flex: `0 1 ${style.width}px`, width: `${style.width}px` });
            css += rule(selector, { flex: '1 1 0', width: '100%', 'max-width': 'none' });
            // Y su grupo encoge con él: si no, empujaba los demás botones fuera.
            css += rule("[data-part='toolbar'] > :has(> [data-control='environment'])", { 'min-width': '0' });
            css += rule("[data-control='environment'] ~ button", { 'flex-shrink': '0' });
        }
        if (style.iconSize !== undefined) {
            css += rule(`${selector} .face-icon`, { width: `${style.iconSize}px`, height: `${style.iconSize}px`, 'font-size': `${style.iconSize}px` });
        }
        if (!style.content) continue;
        const [icon, label] = FACES[style.content];
        // Sin texto, el nombre sale al pasar el ratón.
        if (style.content === 'icon') {
            css += `${selector}[data-tip] { overflow: visible }\n${selector}[data-tip]:is(:hover, :focus-visible)::after { opacity: 1; visibility: visible }\n`;
        }
        // Un botón que era solo un icono no trae margen para su texto.
        const airless = style.content !== 'icon' && style.paddingX === undefined && !showsText(part, { parts: {}, layout: { ...skin.layout, buttons: 'both' } });
        // En la barra de arriba, si no hay sitio para el texto manda el icono.
        const at = `${barControls('toolbar').includes(part) && !vertical && style.content !== 'icon' ? "[data-part='toolbar']:not(.tight) " : ''}${selector}`;
        css += `${style.hidden ? '' : `${at} { display: inline-flex; align-items: center; gap: ${style.gap ?? 6}px${style.width === undefined && style.content !== 'icon' ? '; width: auto; flex: 0 0 auto' : ''}${airless ? '; padding-inline: 9px' : ''} }\n`}`
            + `${at} .face-icon { display: ${icon} }\n${at} .face-label { display: ${label} }\n`;
    }
    return css;
}

/** El grosor de cada barra, que necesitan los paneles y los menús. */
export function barSizes(skin: Pick<Skin, 'parts' | 'layout'> | null): Record<'--toolbar-size' | '--tabs-size', string> {
    const size = (part: 'toolbar' | 'tabs', column: number) => {
        const style = skin?.parts?.[part];
        return `${isColumn(skin?.layout[part] ?? 'top') ? style?.width ?? column : style?.size ?? 40}px`;
    };
    return { '--toolbar-size': size('toolbar', 170), '--tabs-size': size('tabs', 180) };
}

/** La ventana de siempre, sin tema. */
export const PLAIN_LAYOUT: Skin['layout'] = { toolbar: 'top', tabs: 'top', explorer: 'left', chat: 'right', buttons: 'auto' };

/** Un tema en blanco, o la copia de uno que ya hay, para el editor. */
export function skinDraft(name: string, taken: readonly string[], from?: Skin | null): Skin {
    const plain = name.toLowerCase().normalize('NFD').replace(/\p{M}/gu, '').replace(/[^a-z0-9]+/gu, '-').slice(0, 48).replace(/^-|-$/gu, '');
    const base = plain.length > 1 ? plain : `tema-${plain || 'nuevo'}`;
    let id = base;
    for (let copy = 2; taken.includes(id); copy += 1) id = `${base}-${copy}`;
    const { schemaVersion, version, author, description, colors, ansi, styles, layout, bars, menus, parts, shells, css } = from ?? {
        schemaVersion: 1, version: '1.0.0', author: '', description: '', colors: {}, ansi: [], styles: [],
        layout: PLAIN_LAYOUT,
        bars: {}, menus: {}, parts: {}, shells: {}, css: '',
    } as Omit<Skin, 'id' | 'name'>;
    return structuredClone({ schemaVersion, id, name, version, author, description, colors, ansi, styles, layout, bars, menus, parts, shells: shells ?? {}, css });
}
