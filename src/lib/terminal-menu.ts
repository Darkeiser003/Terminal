// El menú del clic derecho de la terminal, modular (20-12, Romen: «hacer el
// menú contextual modular, elegir qué aparece»). Cada opción tiene su id; el
// ajuste `terminalMenuHidden` guarda las que NO salen, separadas por comas,
// para que una opción nueva salga sola sin tener que añadirla a mano. La misma
// lista está en `config/preferences.rs` (`TERMINAL_MENU_ITEMS`) y
// `test-frontend-logic` comprueba que coinciden.

export const TERMINAL_MENU_ITEMS = [
    'copy',
    'cut',
    'delete',
    'paste',
    'selectAll',
    'search',
    'clear',
    'saveOutput',
    'copyLastOutput',
    'settings',
    'openDirectory',
] as const;

export type TerminalMenuItem = (typeof TERMINAL_MENU_ITEMS)[number];

/** Las que vienen ocultas de fábrica: las dos que llegaron el 20-12, para que
 *  el menú de siempre no cambie sin pedirlo. */
export const TERMINAL_MENU_HIDDEN_DEFAULT = 'selectAll,clear';

/** El nombre de cada opción en Ajustes: las mismas claves que el menú. */
export const TERMINAL_MENU_LABELS: Record<TerminalMenuItem, { key: string; fallback: string }> = {
    copy: { key: 'menu.copy', fallback: 'Copiar' },
    cut: { key: 'menu.cutInput', fallback: 'Cortar entrada' },
    delete: { key: 'menu.deleteInput', fallback: 'Borrar entrada' },
    paste: { key: 'menu.paste', fallback: 'Pegar' },
    selectAll: { key: 'menu.selectAll', fallback: 'Seleccionar todo' },
    search: { key: 'menu.searchItem', fallback: 'Buscar en la terminal' },
    clear: { key: 'menu.clear', fallback: 'Limpiar la terminal' },
    saveOutput: { key: 'menu.saveOutput', fallback: 'Guardar la salida…' },
    copyLastOutput: { key: 'menu.copyLastOutput', fallback: 'Copiar la salida de la última orden' },
    settings: { key: 'toolbar.settings', fallback: 'Ajustes' },
    openDirectory: { key: 'explorer.openInSystem', fallback: 'Abrir en el explorador del sistema' },
};

/** Cada opción, con el nombre que tiene en los temas (`theme-parts.json`). */
export const TERMINAL_MENU_CONTROLS: Readonly<Record<string, TerminalMenuItem>> = {
    'menu-copy': 'copy',
    'menu-cut': 'cut',
    'menu-delete': 'delete',
    'menu-paste': 'paste',
    'menu-select-all': 'selectAll',
    'menu-search': 'search',
    'menu-clear': 'clear',
    'menu-save-output': 'saveOutput',
    'menu-copy-output': 'copyLastOutput',
    'menu-settings': 'settings',
    'menu-open-directory': 'openDirectory',
};

function isMenuItem(value: string): value is TerminalMenuItem {
    return (TERMINAL_MENU_ITEMS as readonly string[]).includes(value);
}

/** Las opciones ocultas que dice el ajuste; lo desconocido se ignora. Sin
 *  ajuste (preferencias aún sin cargar), las de fábrica. */
export function hiddenMenuItems(value: string | null | undefined): Set<TerminalMenuItem> {
    const raw = value ?? TERMINAL_MENU_HIDDEN_DEFAULT;
    return new Set(raw.split(',').map((item) => item.trim()).filter(isMenuItem));
}

/** El ajuste con una opción mostrada u oculta, en el orden del menú. */
export function withMenuItem(value: string | null | undefined, item: TerminalMenuItem, shown: boolean): string {
    const hidden = hiddenMenuItems(value);
    if (shown) hidden.delete(item);
    else hidden.add(item);
    return TERMINAL_MENU_ITEMS.filter((candidate) => hidden.has(candidate)).join(',');
}

/** Qué hace el clic derecho en la terminal (`terminalRightClick`): abrir el
 *  menú (de fábrica), pegar como las consolas de Windows, o copiar si hay
 *  selección y si no pegar, como Windows Terminal. Con Mayús, siempre el
 *  menú. */
export const TERMINAL_RIGHT_CLICK = ['menu', 'paste', 'copyPaste'] as const;
export type TerminalRightClick = (typeof TERMINAL_RIGHT_CLICK)[number];

export function rightClickAction(
    mode: string | null | undefined,
    hasSelection: boolean,
    shiftKey: boolean,
): 'menu' | 'copy' | 'paste' {
    if (shiftKey || mode === 'menu' || !mode || !(TERMINAL_RIGHT_CLICK as readonly string[]).includes(mode)) return 'menu';
    if (mode === 'copyPaste' && hasSelection) return 'copy';
    return 'paste';
}
