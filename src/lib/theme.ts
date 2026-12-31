// Traduce las preferencias a variables CSS y a la configuración de xterm.
//
// La versión Electron hacía esto en `applyPreferences` dentro de renderer.js.
// Se mantiene la misma lista de variables (`--app-bg`, `--surface`, ...) para
// que el CSS de la aplicación siga siendo el mismo.

import type { ITerminalOptions, ITheme } from '@xterm/xterm';
import type { FontFamily, Preferences, ThemePalette, ThemePreset } from './types';

/** xterm solo admite tres estilos de cursor. Los dos extra que ofrece Ajustes
 *  ("Barra gruesa" y "Subrayado grueso") son esos mismos con más grosor, así
 *  que se traducen aquí en vez de llegar a xterm como un valor que rechaza. */
export function cursorOptions(
    preferences: Preferences
): { cursorStyle: NonNullable<ITerminalOptions['cursorStyle']>; cursorWidth: number } {
    switch (preferences.terminalCursorStyle) {
        case 'beam':
            return { cursorStyle: 'bar', cursorWidth: 3 };
        case 'underline-thick':
            return { cursorStyle: 'underline', cursorWidth: 3 };
        default:
            return { cursorStyle: preferences.terminalCursorStyle, cursorWidth: 1 };
    }
}

/**
 * El cursor no debe desaparecer al cambiar el foco entre paneles. xterm usa
 * un estilo distinto para terminales inactivas y su valor por defecto puede
 * ser demasiado tenue sobre algunas paletas/WebView. Reutilizamos la forma
 * elegida por el usuario para que activo e inactivo sean coherentes.
 */
export function cursorInactiveStyle(
    preferences: Preferences
): NonNullable<ITerminalOptions['cursorInactiveStyle']> {
    return cursorOptions(preferences).cursorStyle;
}

/** xterm acepta pesos numéricos, mientras que la preferencia usa nombres
 * legibles. Mantener la conversión aquí hace que los cinco valores se apliquen
 * de verdad en vez de enviar etiquetas CSS que xterm no reconoce. */
export function terminalFontWeight(
    preferences: Preferences
): NonNullable<ITerminalOptions['fontWeight']> {
    switch (preferences.terminalFontWeight) {
        case 'light':
            return 300;
        case 'medium':
            return 500;
        case 'semibold':
            return 600;
        case 'bold':
            return 700;
        default:
            return 400;
    }
}

/** Mezcla dos colores hexadecimales. Se usa para el estado `hover`, que no
 *  está en la paleta pero se deriva de la superficie y el acento. */
export function mix(a: string, b: string, weight: number): string {
    const parse = (hex: string) => [1, 3, 5].map((offset) => parseInt(hex.slice(offset, offset + 2), 16));
    const [ar, ag, ab] = parse(a);
    const [br, bg, bb] = parse(b);
    const channel = (x: number, y: number) => Math.round(x + (y - x) * weight);
    const toHex = (value: number) => value.toString(16).padStart(2, '0');
    return `#${toHex(channel(ar, br))}${toHex(channel(ag, bg))}${toHex(channel(ab, bb))}`;
}

/** El tema cuya base neutra comparten los demás (ver `effective_palette`
 *  en preferences.rs; las dos reglas tienen que coincidir). Desde el 20-12
 *  es «Negro y plata»: con «Cian técnico» de base, recolorear con él no
 *  cambiaba nada. */
export const NEUTRAL_THEME_ID = 'silver';

/** Luminancia relativa de un `#rrggbb` (WCAG 2). */
function luminance(hex: string): number {
    const channel = (offset: number) => {
        const value = parseInt(hex.slice(offset, offset + 2), 16) / 255;
        return value <= 0.03928 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
    };
    return 0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5);
}

/** Contraste WCAG entre dos `#rrggbb` (de 1 a 21). */
export function contrastRatio(a: string, b: string): number {
    const [light, dark] = [luminance(a), luminance(b)].sort((x, y) => y - x);
    return (light + 0.05) / (dark + 0.05);
}

/** El color, aclarado hacia el blanco lo justo para llegar al contraste
 *  pedido sobre `background`. Conserva el tono mientras puede. */
function withContrast(color: string, background: string, ratio: number): string {
    if (!/^#[0-9a-f]{6}$/iu.test(color) || !/^#[0-9a-f]{6}$/iu.test(background)) return color;
    let current = color.toLowerCase();
    for (let step = 1; step <= 20 && contrastRatio(current, background) < ratio; step += 1) {
        current = mix(color, '#ffffff', step / 20);
    }
    return current;
}

/** El acento escrito sobre el fondo de lo activo, que en ocho de los estilos
 *  de fábrica no llegaba a leerse: el mismo si ya contrasta. */
export const accentOnSoft = (accent: string, soft: string): string => withContrast(accent, soft, 4.5);

/** Alto contraste para cualquier tema (20-12, Romen: «una checkbox de alto
 *  contraste que, al activarla, haga que el tema que tengas, cualquiera de
 *  ellos o custom, se ponga en modo alto contraste, cambiando automáticamente
 *  los valores necesarios de forma interna, mas no en el panel»).
 *
 *  Devuelve las preferencias con las que se pinta: fondos casi negros, texto
 *  blanco, bordes claros, y acento, estados y colores ANSI aclarados hasta
 *  leerse bien (7:1 el texto y el acento, 4,5:1 el resto). Lo guardado no se
 *  toca: Ajustes sigue enseñando los colores del usuario. */
export function highContrastPreferences<T extends Partial<Preferences>>(preferences: T): T {
    if (!preferences.themeHighContrast) return preferences;
    const hex = (value: string | undefined, fallback: string) => hexOr(value, fallback);
    const background = mix(hex(preferences.uiBackgroundColor, '#080808'), '#000000', 0.7);
    const surface = mix(hex(preferences.uiSurfaceColor, '#191919'), '#000000', 0.45);
    const surfaceAlt = mix(hex(preferences.uiSurfaceAltColor, '#111111'), '#000000', 0.55);
    const terminalBackground = '#000000';
    const accent = withContrast(hex(preferences.accentColor, '#b8bec6'), surface, 7);
    const readable = (value: string | undefined, fallback: string) => withContrast(hex(value, fallback), surface, 4.5);
    const ansi = preferences.terminalAnsiColors?.length === 16
        ? preferences.terminalAnsiColors.map((color, index) => index === 0 ? color : withContrast(color, terminalBackground, 4.5))
        : DEFAULT_ANSI_COLORS.map((color, index) => index === 0 ? color : withContrast(color, terminalBackground, 4.5));
    return {
        ...preferences,
        uiBackgroundColor: background,
        uiSurfaceColor: surface,
        uiSurfaceAltColor: surfaceAlt,
        uiBorderColor: withContrast(hex(preferences.uiBorderColor, '#3b3d40'), surface, 3),
        uiTextColor: '#ffffff',
        uiMutedColor: withContrast(hex(preferences.uiMutedColor, '#a2a4a7'), surface, 7),
        accentColor: accent,
        accentSoftColor: mix(hex(preferences.accentSoftColor, '#34383d'), '#000000', 0.25),
        uiDangerColor: readable(preferences.uiDangerColor, '#e06c75'),
        uiWarningColor: readable(preferences.uiWarningColor, '#e5c07b'),
        uiSuccessColor: readable(preferences.uiSuccessColor, '#4ec9b0'),
        uiFavoriteColor: readable(preferences.uiFavoriteColor, '#f2c94c'),
        uiOnlineColor: readable(preferences.uiOnlineColor, '#54d6b0'),
        terminalBackground,
        terminalForeground: '#ffffff',
        terminalCursorColor: withContrast(hex(preferences.terminalCursorColor, accent), terminalBackground, 7),
        terminalSelectionColor: withContrast(hex(preferences.terminalSelectionColor, '#4b5056'), terminalBackground, 3),
        terminalAnsiColors: ansi,
    };
}

/** Los colores del tema de contraste de Windows, con el nombre de su
 *  preferencia. `read` da el `#rrggbb` de un color de sistema de CSS. Los
 *  estados llevan el del texto: Windows no tiene uno para cada uno, y todos
 *  se dicen también con palabras. */
export function contrastColors(read: (name: string) => string) {
    const [canvas, text, highlight, link] = ['Canvas', 'CanvasText', 'Highlight', 'LinkText'].map(read);
    return {
        uiBackgroundColor: canvas, uiSurfaceColor: canvas, uiSurfaceAltColor: canvas, accentSoftColor: canvas,
        terminalBackground: canvas,
        uiTextColor: text, uiMutedColor: text, uiBorderColor: text, terminalForeground: text, terminalCursorColor: text,
        uiDangerColor: text, uiWarningColor: text, uiSuccessColor: text, uiFavoriteColor: text, uiOnlineColor: text,
        accentColor: highlight, terminalSelectionColor: highlight,
        fastfetchColor: link,
    } satisfies Partial<Preferences>;
}

/** Los que hay ahora, o `null` sin un tema de contraste puesto. */
export function systemContrastColors(): ReturnType<typeof contrastColors> | null {
    if (!window.matchMedia('(forced-colors: active)').matches) return null;
    const probe = document.body.appendChild(document.createElement('span'));
    const colors = contrastColors((name) => {
        probe.style.color = name;
        const [r = 0, g = 0, b = 0] = (getComputedStyle(probe).color.match(/\d+/gu) ?? []).map(Number);
        return `#${[r, g, b].map((value) => value.toString(16).padStart(2, '0')).join('')}`;
    });
    probe.remove();
    return colors;
}

/** `minimumContrastRatio` de xterm: los niveles de WCAG. */
export const TERMINAL_CONTRAST = { off: 1, aa: 4.5, aaa: 7 } as const satisfies Record<Preferences['terminalContrast'], number>;

/** Los colores que aplica un tema: uno propio tal cual; uno de fábrica solo
 *  con su acento sobre la base de «Negro y plata», salvo que se pida
 *  recolorear toda la interfaz (apagado de fábrica desde el 27-12). */
export function effectivePalette(
    themeId: string,
    preferences: Pick<Preferences, 'customThemes' | 'themeRecolorAll'>,
    themes: ThemePreset[]
): ThemePalette | null {
    const custom = (preferences.customThemes ?? []).find((theme) => theme.id === themeId);
    if (custom) return custom.palette;
    const theme = themes.find((candidate) => candidate.id === themeId) ?? themes[0];
    if (!theme) return null;
    const base = themes.find((candidate) => candidate.id === NEUTRAL_THEME_ID);
    if (preferences.themeRecolorAll || !base || theme.id === NEUTRAL_THEME_ID) {
        return theme.palette;
    }
    return {
        ...base.palette,
        accent: theme.palette.accent,
        accentSoft: theme.palette.accentSoft,
        selection: theme.palette.selection
    };
}

/** Los colores que un tema propio guarda además de los 11 de su paleta, por
 *  orden alfabético, que es como los devuelve la app. */
export const THEME_EXTRA_COLORS = [
    'fastfetchColor', 'terminalCursorColor', 'uiDangerColor', 'uiFavoriteColor', 'uiOnlineColor', 'uiSuccessColor', 'uiWarningColor'
] as const satisfies readonly (keyof Preferences)[];

/** Los colores de una paleta con el nombre de su preferencia. */
export function paletteColors(palette: ThemePalette) {
    return {
        accentColor: palette.accent,
        uiBackgroundColor: palette.background,
        uiSurfaceColor: palette.surface,
        uiSurfaceAltColor: palette.surfaceAlt,
        uiBorderColor: palette.border,
        uiTextColor: palette.text,
        uiMutedColor: palette.muted,
        terminalSelectionColor: palette.selection,
        terminalCursorColor: palette.accent,
        terminalBackground: palette.terminalBackground,
        terminalForeground: palette.terminalForeground,
        accentSoftColor: palette.accentSoft,
    } satisfies Partial<Preferences>;
}

/** Las preferencias que cambia elegir un tema: sus colores (según el modo)
 *  y, si es propio, su paleta ANSI. Lo usan Ajustes y la orden `:theme`. */
export function themePreferencePatch(
    themeId: string,
    preferences: Pick<Preferences, 'customThemes' | 'themeRecolorAll'>,
    themes: ThemePreset[]
): Partial<Preferences> | null {
    const palette = effectivePalette(themeId, preferences, themes);
    if (!palette) return null;
    const custom = (preferences.customThemes ?? []).find((theme) => theme.id === themeId);
    return {
        themeId,
        ...paletteColors(palette),
        fastfetchColor: palette.accent,
        themeParts: { ...custom?.parts },
        themeShells: { ...custom?.shells },
        ...(custom ? { terminalAnsiColors: [...custom.ansi], ...custom.colors } : {})
    };
}

/** Un color `#rrggbb` válido, o el de respaldo. */
function hexOr(value: string | undefined, fallback: string): string {
    return /^#[0-9a-f]{6}$/iu.test(value ?? '') ? String(value) : fallback;
}

/** El resaltado de las búsquedas en la terminal (04-12): sale del acento y
 *  del fondo de la terminal del usuario, no de un amarillo fijo. xterm solo
 *  admite `#rrggbb` aquí. */
export function searchDecorations(preferences: Pick<Preferences, 'accentColor' | 'terminalBackground'>): {
    matchBackground: string;
    matchBorder: string;
    matchOverviewRuler: string;
    activeMatchBackground: string;
    activeMatchBorder: string;
    activeMatchColorOverviewRuler: string;
} {
    const accent = hexOr(preferences.accentColor, '#b8bec6');
    const background = hexOr(preferences.terminalBackground, '#0d0d0d');
    return {
        matchBackground: mix(background, accent, 0.35),
        matchBorder: mix(background, accent, 0.7),
        matchOverviewRuler: mix(background, accent, 0.7),
        activeMatchBackground: mix(background, accent, 0.6),
        activeMatchBorder: accent,
        activeMatchColorOverviewRuler: accent,
    };
}

export function applyTheme(
    saved: Preferences,
    themes: ThemePreset[],
    fonts: FontFamily[]
): void {
    const palette = effectivePalette(saved.themeId, saved, themes);
    if (!palette) return;
    // El alto contraste manda al pintar, nunca en lo guardado (20-12).
    const preferences = highContrastPreferences(saved);
    document.body.dataset.highContrast = preferences.themeHighContrast ? 'on' : 'off';
    const root = document.documentElement.style;

    root.setProperty('--app-bg', preferences.uiBackgroundColor);
    root.setProperty('--surface', preferences.uiSurfaceColor);
    root.setProperty('--surface-alt', preferences.uiSurfaceAltColor);
    root.setProperty('--surface-hover', mix(preferences.uiSurfaceColor, preferences.uiTextColor, 0.12));
    root.setProperty('--border', preferences.uiBorderColor);
    root.setProperty('--text', preferences.uiTextColor);
    root.setProperty('--muted', preferences.uiMutedColor);
    // El acento y los colores de terminal son editables por separado: mandan
    // los de las preferencias, no los del tema.
    root.setProperty('--accent', preferences.accentColor);
    // 04-12: el fondo de lo activo y los colores de estado también los manda
    // el usuario (antes salían fijos del tema o de app.css).
    root.setProperty('--accent-soft', hexOr(preferences.accentSoftColor, palette.accentSoft));
    root.setProperty('--accent-on-soft', accentOnSoft(preferences.accentColor, hexOr(preferences.accentSoftColor, palette.accentSoft)));
    root.setProperty('--danger', hexOr(preferences.uiDangerColor, '#e06c75'));
    root.setProperty('--warning', hexOr(preferences.uiWarningColor, '#e5c07b'));
    root.setProperty('--success', hexOr(preferences.uiSuccessColor, '#4ec9b0'));
    root.setProperty('--favorite', hexOr(preferences.uiFavoriteColor, '#f2c94c'));
    root.setProperty('--online', hexOr(preferences.uiOnlineColor, '#54d6b0'));
    root.setProperty('--terminal-bg', preferences.terminalBackground);
    root.setProperty('--terminal-fg', preferences.terminalForeground);
    // El indicador persistente del cursor usa la misma preferencia que xterm.
    // Así el estado de parpadeo no puede dejar la posición de escritura
    // completamente invisible entre dos frames.
    root.setProperty('--terminal-cursor', preferences.terminalCursorColor);
    root.setProperty('--terminal-cursor-width', `${cursorOptions(preferences).cursorWidth}px`);
    // xterm 6 genera la capa de selección mediante CSS dinámico. La declaramos
    // también como variable estática para WebKitGTK, donde ese bloque puede no
    // entrar en la hoja activa y dejar la selección invisible.
    root.setProperty('--terminal-selection', preferences.terminalSelectionColor);
    root.setProperty('--terminal-padding', `${preferences.terminalPadding}px`);
    root.setProperty('--terminal-font', terminalFont(preferences, fonts));
    // La letra de la interfaz (20-12): la de la terminal, como siempre, o la
    // del sistema.
    root.setProperty('--ui-font', preferences.uiFontFamily === 'system'
        ? UI_SYSTEM_FONT
        : 'var(--terminal-font)');
    applyUiScale(preferences.uiScale ?? 100);

    document.body.dataset.density = preferences.uiDensity;
}

/** La letra del sistema para la interfaz (`uiFontFamily = "system"`). */
export const UI_SYSTEM_FONT = "'Segoe UI Variable Text', 'Segoe UI', system-ui, -apple-system, Ubuntu, Cantarell, 'Noto Sans', sans-serif";

/** Tamaño de la letra de la terminal: los límites que valida el backend
 *  (`terminal_font_size`, 10–24) y el de `default_settings.toml`. */
export const TERMINAL_FONT_MIN = 10;
export const TERMINAL_FONT_MAX = 24;
export const TERMINAL_FONT_DEFAULT = 12;

/** Límites del tamaño de la interfaz, los mismos que valida el backend. */
export const UI_SCALE_MIN = 80;
export const UI_SCALE_MAX = 500;
export const UI_SCALE_STEP = 10;
/** Hasta el 200 % se aplica siempre lo pedido, como antes de subir el límite. */
const UI_SCALE_ALWAYS_APPLIED = 200;
/** El ancho mínimo de la ventana (`minWidth` de Tauri): por debajo, la barra
 *  de herramientas ya no cabe aunque se repliegue. */
const UI_SCALE_MIN_LAYOUT_WIDTH = 480;

/** Un valor escrito a mano, redondeado y dentro de los límites. */
export function clampUiScale(value: number): number {
    if (!Number.isFinite(value)) return 100;
    return Math.min(UI_SCALE_MAX, Math.max(UI_SCALE_MIN, Math.round(value)));
}

/** La escala que de verdad se aplica. Por encima del 200 %, la interfaz
 *  escalada no puede quedar más estrecha que la ventana mínima: al 500 % en
 *  una pantalla de 1920 px la barra quedaría en 384 px y se saldría. Entonces
 *  se aplica la mayor que cabe, y vuelve sola a la pedida al ensanchar. */
export function effectiveUiScale(requested: number, viewportWidth: number): number {
    const wanted = clampUiScale(requested);
    const fitting = Math.floor((viewportWidth / UI_SCALE_MIN_LAYOUT_WIDTH) * 100);
    return Math.min(wanted, Math.max(UI_SCALE_ALWAYS_APPLIED, fitting));
}

/** Alto de ventana, en píxeles de interfaz, por debajo del cual la cabecera,
 *  las pestañas, el buscador y el pie de Ajustes no dejan sitio a los ajustes
 *  (27-12: al 200 % en 800×600 quedaba una franja de 25 px). */
const UI_SHORT_HEIGHT = 420;

/** Si la ventana es tan baja que el panel tiene que desplazarse entero. */
export function shortViewport(viewportHeight: number, scale: number): boolean {
    return viewportHeight < UI_SHORT_HEIGHT * (scale / 100);
}

let requestedUiScale = 100;
let uiScaleResizeListener = false;

function applyUiScale(requested: number): void {
    requestedUiScale = requested;
    const scale = effectiveUiScale(requested, window.innerWidth);
    document.documentElement.style.setProperty('--ui-scale', String(scale / 100));
    document.documentElement.dataset.uiScale = String(scale);
    document.documentElement.toggleAttribute('data-ui-short', shortViewport(window.innerHeight, scale));
    if (!uiScaleResizeListener) {
        uiScaleResizeListener = true;
        window.addEventListener('resize', () => applyUiScale(requestedUiScale), { passive: true });
    }
}

/** La parte de las preferencias que entiende xterm. */
export function terminalTheme(saved: Preferences, themes: ThemePreset[]): ITheme {
    // Mantener el parámetro hace explícito que la función comparte contrato
    // con applyTheme; los colores editables ya no dependen del preset.
    void themes;
    const preferences = highContrastPreferences(saved);
    const theme: ITheme = {
        background: preferences.terminalBackground,
        foreground: preferences.terminalForeground,
        cursor: preferences.terminalCursorColor,
        cursorAccent: preferences.terminalBackground,
        selectionBackground: preferences.terminalSelectionColor
    };
    const own = preferences.terminalAnsiColors ?? [];
    const ansi = own.length === ANSI_COLOR_KEYS.length ? own : DEFAULT_ANSI_COLORS;
    ANSI_COLOR_KEYS.forEach((key, index) => {
        theme[key] = ansi[index];
    });
    return theme;
}

/** Orden de los 16 colores ANSI, el mismo que guarda `terminalAnsiColors`. */
export const ANSI_COLOR_KEYS = [
    'black', 'red', 'green', 'yellow', 'blue', 'magenta', 'cyan', 'white',
    'brightBlack', 'brightRed', 'brightGreen', 'brightYellow',
    'brightBlue', 'brightMagenta', 'brightCyan', 'brightWhite'
] as const satisfies readonly (keyof ITheme)[];

/** La paleta de fábrica y el punto de partida al editar los colores ANSI en
 *  Ajustes. Es la de xterm salvo el gris: con el suyo (#555753) los parámetros
 *  de PowerShell casi no se leían sobre negro (26-12). */
export const DEFAULT_ANSI_COLORS = [
    '#2e3436', '#cc0000', '#4e9a06', '#c4a000', '#3465a4', '#75507b', '#06989a', '#d3d7cf',
    '#808080', '#ef2929', '#8ae234', '#fce94f', '#729fcf', '#ad7fa8', '#34e2e2', '#eeeeec'
];

/** Paletas de partida del editor de temas, con los valores que publica cada una. */
export const ANSI_PALETTES: readonly { id: string; label: string; colors: readonly string[] }[] = [
    { id: 'wterminal', label: 'WTerminal', colors: DEFAULT_ANSI_COLORS },
    { id: 'campbell', label: 'Campbell (Windows)', colors: ['#0c0c0c', '#c50f1f', '#13a10e', '#c19c00', '#0037da', '#881798', '#3a96dd', '#cccccc', '#767676', '#e74856', '#16c60c', '#f9f1a5', '#3b78ff', '#b4009e', '#61d6d6', '#f2f2f2'] },
    { id: 'one-half', label: 'One Half Dark', colors: ['#282c34', '#e06c75', '#98c379', '#e5c07b', '#61afef', '#c678dd', '#56b6c2', '#dcdfe4', '#5a6374', '#e06c75', '#98c379', '#e5c07b', '#61afef', '#c678dd', '#56b6c2', '#dcdfe4'] },
    { id: 'dracula', label: 'Dracula', colors: ['#21222c', '#ff5555', '#50fa7b', '#f1fa8c', '#bd93f9', '#ff79c6', '#8be9fd', '#f8f8f2', '#6272a4', '#ff6e6e', '#69ff94', '#ffffa5', '#d6acff', '#ff92df', '#a4ffff', '#ffffff'] },
    { id: 'nord', label: 'Nord', colors: ['#3b4252', '#bf616a', '#a3be8c', '#ebcb8b', '#81a1c1', '#b48ead', '#88c0d0', '#e5e9f0', '#4c566a', '#bf616a', '#a3be8c', '#ebcb8b', '#81a1c1', '#b48ead', '#8fbcbb', '#eceff4'] },
    { id: 'gruvbox', label: 'Gruvbox Dark', colors: ['#282828', '#cc241d', '#98971a', '#d79921', '#458588', '#b16286', '#689d6a', '#a89984', '#928374', '#fb4934', '#b8bb26', '#fabd2f', '#83a598', '#d3869b', '#8ec07c', '#ebdbb2'] },
    { id: 'tokyo-night', label: 'Tokyo Night', colors: ['#15161e', '#f7768e', '#9ece6a', '#e0af68', '#7aa2f7', '#bb9af7', '#7dcfff', '#a9b1d6', '#414868', '#f7768e', '#9ece6a', '#e0af68', '#7aa2f7', '#bb9af7', '#7dcfff', '#c0caf5'] },
];

export function terminalFont(preferences: Preferences, fonts: FontFamily[]): string {
    const font = fonts.find((candidate) => candidate.id === preferences.terminalFontFamily) ?? fonts[0];
    const stack = font?.css ?? 'monospace';
    // La fuente escrita a mano va delante; si no está instalada, el navegador
    // sigue con la familia elegida y sus respaldos de símbolos.
    const custom = preferences.terminalFontCustom?.trim();
    return custom ? `'${custom}', ${stack}` : stack;
}
