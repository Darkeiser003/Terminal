// Temas instalables: aplica a la ventana el tema que ya validó Rust
// (`config/skins.rs`): colores por las preferencias y CSS acotado. La
// colocación (`layout`) son atributos de <main> y reglas de app.css.

import { barSizes, COLOR_VARS, partsCss, PLAIN_LAYOUT, withBorders } from './skin-parts';
import { accentOnSoft, highContrastPreferences, mix, NEUTRAL_THEME_ID, paletteColors } from './theme';
import type { Preferences, Skin, SkinShell, SkinStyle, ThemePreset } from './types';

/** Por encima de los selectores de los componentes, sin `!important`. Sin el
 *  `:not(:scope)`, que siempre se cumple, el navegador antepone `:scope` al
 *  selector y ninguna regla casa. */
const SCOPE = ':root[data-painted][data-painted][data-painted][data-painted]:not(:scope) main';
/** Más alto, un adorno del tema taparía paneles y menús (van de 50 en adelante). */
const MAX_Z_INDEX = 40;

/** Lo que alcanza el CSS de un tema: lo de dentro de <main>, nunca él ni lo que
 *  lo contiene (con eso escondería la ventana entera), y nada de lo marcado con
 *  `data-protected`: lo que pide permiso o confirma algo, y la salida del tema. */
const REACH = '@scope (main > :not([data-protected])) to ([data-protected])';

/** Lo protegido sigue heredando de lo que lo contiene. Esto lo corta, y es lo
 *  único con `!important`. Los avisos de abajo, a la vista aunque el tema
 *  haga la zona de trabajo más alta que la ventana. */
const GUARD = `
    :has([data-protected]) { visibility: visible !important; opacity: 1 !important; filter: none !important;
        transform: none !important; clip-path: none !important; mask: none !important; }
    main > .update[data-protected] { position: sticky !important; bottom: 0 !important; }
    [data-protected] {
        --surface: #1c1c1c !important; --surface-alt: #262626 !important; --surface-hover: #333333 !important;
        --border: #777777 !important; --text: #f2f2f2 !important; --muted: #c4c4c4 !important;
        --accent: #9cc4ff !important; --accent-soft: #2b3a52 !important; --accent-on-soft: #9cc4ff !important; --warning: #e5c07b !important; --letters: 1 !important;
        z-index: 2147483000 !important; color: var(--text) !important; font: 12px/1.4 var(--ui-font) !important;
        letter-spacing: normal !important; word-spacing: normal !important; text-indent: 0 !important;
        text-transform: none !important; text-shadow: none !important; visibility: visible !important;
        pointer-events: auto !important; cursor: auto !important;
    }
`;

/** Lo protegido, con los colores del usuario (nunca los del tema): se ve como
 *  cualquier otro aviso de la ventana. Lo que falte queda con los de `GUARD`. */
export function guardCss(preferences: Preferences | null): string {
    if (!preferences) return GUARD;
    const own = highContrastPreferences(preferences);
    const colors = Object.entries(COLOR_VARS).map(([key, name]) => [name, own[key as keyof Preferences]]).filter(([, value]) => value);
    return `${GUARD}[data-protected] { ${[...colors, ['--surface-hover', mix(own.uiSurfaceColor, own.uiTextColor, 0.12)], ['--accent-on-soft', accentOnSoft(own.accentColor, own.accentSoftColor)]].map(([name, value]) => `${name}: ${value} !important`).join('; ')} }`;
}

function restrain(rules: CSSRuleList): void {
    for (const rule of rules) {
        const style = (rule as Partial<CSSStyleRule>).style;
        if (style) {
            for (const name of [...style]) {
                if (style.getPropertyPriority(name)) style.setProperty(name, style.getPropertyValue(name));
            }
            // `calc()` y `var()` no se pueden comparar: también se topan.
            const { zIndex } = style;
            if (zIndex && zIndex !== 'auto' && !(Number(zIndex) <= MAX_Z_INDEX)) style.zIndex = String(MAX_Z_INDEX);
        }
        if ('cssRules' in rule) restrain(rule.cssRules as CSSRuleList);
    }
}

/** La vista previa del editor, que es otra ventana en pequeño: ahí el CSS llega
 *  a lo de dentro y a nada más. */
export const previewScope = (id: string): readonly [reach: string, scope: string] => [`@scope ([data-skin-preview='${id}'])`, `:scope${'[data-skin-preview]'.repeat(4)}`];

/** El CSS del tema, ya acotado. Se parte de lo que el navegador entendió, no
 *  del texto: una llave de más no puede salirse del ámbito. */
export function skinSheet(css: string, [reach, scope]: readonly [string, string] = [REACH, SCOPE]): CSSStyleSheet {
    const parsed = new CSSStyleSheet();
    parsed.replaceSync(css);
    const rules = [...parsed.cssRules];
    const frames = rules.filter((rule) => rule instanceof CSSKeyframesRule);
    const scoped = rules.filter((rule) => rule instanceof CSSStyleRule
        || rule instanceof CSSMediaRule || rule instanceof CSSSupportsRule || rule instanceof CSSContainerRule);
    const text = (list: CSSRule[]) => list.map((rule) => rule.cssText).join('\n');
    const sheet = new CSSStyleSheet();
    sheet.replaceSync(`${text(frames)}\n${reach} { ${scope} { ${text(scoped)} } }`);
    restrain(sheet.cssRules);
    return sheet;
}

let adopted: CSSStyleSheet[] = [];
let applied = '';

/** El CSS de un tema y, encima, los colores que el estilo del usuario da a cada
 *  pieza. Los fijos, como los del tema, no valen en alto contraste. */
export function windowCss(skin: Skin | null, styleId: string, preferences: Preferences | null): string {
    // Primero las fichas y después el CSS del autor, que puede afinarlas.
    const theme = skin ? `${partsCss(skin, !preferences || usesOwnColors(preferences, skin, styleId))}${skin.css}` : '';
    return preferences && showsUserColors(skin, styleId) ? `${theme}\n${partsCss({ parts: withBorders(preferences.themeParts, skin), layout: PLAIN_LAYOUT }, !preferences.themeHighContrast)}` : theme;
}

/** Pone el tema en la ventana, o lo quita con `null`. `preferences`: las del
 *  usuario sin el tema, para sus colores y para lo protegido. */
export function applySkin(skin: Skin | null, styleId: string, preferences: Preferences | null): void {
    if (skin) document.documentElement.dataset.skin = skin.id;
    else delete document.documentElement.dataset.skin;
    for (const [name, size] of Object.entries(barSizes(skin))) document.documentElement.style.setProperty(name, size);
    const css = windowCss(skin, styleId, preferences).trim();
    document.documentElement.toggleAttribute('data-painted', css !== '');
    const guarded = guardCss(preferences);
    const now = css && `${css}\0${guarded}`;
    if (applied === now) return;
    applied = now;
    const others = document.adoptedStyleSheets.filter((sheet) => !adopted.includes(sheet));
    adopted = [];
    if (css) {
        const guard = new CSSStyleSheet();
        guard.replaceSync(guarded);
        adopted = [skinSheet(css), guard];
    }
    document.adoptedStyleSheets = [...others, ...adopted];
}

/** El estilo que deja la forma del tema con los colores del usuario. */
export const USER_STYLE = 'user';

const styleOf = (skin: Pick<Skin, 'styles'>, id: string): SkinStyle | undefined => skin.styles?.find((style) => style.id === id);

/** Si se ven los colores del tema tal como los eligió su autor. Con un estilo,
 *  con los del usuario o en alto contraste, los colores fijos de una pieza
 *  desentonarían: solo valen los que nombran un color del tema. */
export const usesOwnColors = (preferences: Pick<Preferences, 'themeHighContrast'>, skin: Skin, styleId: string): boolean =>
    !preferences.themeHighContrast && styleId !== USER_STYLE && !styleOf(skin, styleId);

/** Si se ven los colores del usuario: sin tema, con uno que no trae los suyos o
 *  con «Tus colores». */
export const showsUserColors = (skin: Pick<Skin, 'colors' | 'styles'> | null, styleId: string): boolean =>
    !skin || styleId === USER_STYLE || (!Object.keys(skin.colors).length && !styleOf(skin, styleId));

const withShell = <T extends Partial<Preferences>>(preferences: T, own: SkinShell | undefined): T =>
    (own ? { ...preferences, ...own.colors, ...(own.ansi?.length === 16 ? { terminalAnsiColors: own.ansi } : {}) } : preferences);

/** Encima de lo pintado, los colores que el tema o el estilo del usuario dan a
 *  esa clase de terminal. */
export function shellPreferences<T extends Partial<Preferences>>(painted: T, saved: Pick<Preferences, 'themeHighContrast' | 'themeShells'>, skin: Skin | null, styleId: string, shell: string): T {
    const themed = skin && usesOwnColors(saved, skin, styleId) ? withShell(painted, skin.shells?.[shell]) : painted;
    return showsUserColors(skin, styleId) ? withShell(themed, saved.themeShells?.[shell]) : themed;
}

/** Las preferencias con los colores del tema encima, solo para pintar: lo
 *  guardado no cambia, así que al quitar el tema vuelven los del usuario.
 *
 *  Una combinación sigue la regla de los estilos de siempre (`effectivePalette`):
 *  sin «Recolorear toda la interfaz» solo cambia el acento, aquí sobre los
 *  colores del propio tema (y «Negro y plata» en lo que él no diga); con ella,
 *  todos sus colores. El alto contraste va después. */
export function skinPreferences<T extends Partial<Preferences>>(preferences: T, skin: Skin | null, styleId = '', themes: readonly ThemePreset[] = []): T {
    if (!skin || styleId === USER_STYLE) return preferences;
    const withAnsi = (colors: Record<string, string>, ansi: string[] = []): T => ({ ...preferences, ...colors, ...(ansi.length === 16 ? { terminalAnsiColors: ansi } : {}) });
    const style = styleOf(skin, styleId);
    if (!style) return withAnsi(skin.colors, skin.ansi);
    // Un estilo puede traer solo su acento: lo que cuelga de él sale de él, no
    // del acento original.
    const under = { ...skin.colors, ...style.colors };
    const accent = style.colors.accentColor;
    const all: Record<string, string> = {
        ...under,
        accentSoftColor: style.colors.accentSoftColor ?? mix(under.uiSurfaceColor ?? '#191919', accent, 0.2),
        terminalCursorColor: style.colors.terminalCursorColor ?? accent,
        terminalSelectionColor: style.colors.terminalSelectionColor ?? mix(under.terminalBackground ?? '#0d0d0d', accent, 0.3),
    };
    const neutral = themes.find((theme) => theme.id === NEUTRAL_THEME_ID);
    if (preferences.themeRecolorAll || !neutral) return withAnsi(all, style.ansi?.length === 16 ? style.ansi : skin.ansi);
    const { accentColor, accentSoftColor, terminalCursorColor, terminalSelectionColor } = all;
    return withAnsi({ ...paletteColors(neutral.palette), ...skin.colors, accentColor, accentSoftColor, terminalCursorColor, terminalSelectionColor }, skin.ansi);
}
