/** Contrato único para los atajos editables de la aplicación.
 *
 * Los nombres se guardan como `Ctrl+Shift+Backslash`, pero la tecla física se
 * compara también con `KeyboardEvent.code`. Esto evita que el atajo de división
 * dependa de si el teclado entrega `\\` o `|` al pulsar Shift.
 */

export const SHORTCUT_PREFERENCE_KEYS = [
    'shortcutCommandPalette',
    'shortcutNewTab',
    'shortcutNextTab',
    'shortcutPreviousTab',
    'shortcutCyclePanes',
    'shortcutToggleExplorer',
    'shortcutToggleTerminalOnly',
    'shortcutPaneLeft',
    'shortcutPaneRight',
    'shortcutPaneUp',
    'shortcutPaneDown',
    'shortcutOpenSettings',
    'shortcutOpenProjects',
    'shortcutOpenScripts',
    'shortcutOpenDependencies',
    'shortcutClosePanel',
    'shortcutRefreshEnvironments',
    'shortcutExplorerFollow',
    'shortcutExplorerCd',
    'shortcutClearTerminal',
    'shortcutSearchTerminal',
    'shortcutSearchHistory',
    'shortcutPreviousCommand',
    'shortcutNextCommand',
    'shortcutOpenSystemExplorer',
    'shortcutUiScaleUp',
    'shortcutUiScaleDown',
    'shortcutUiScaleReset',
    'shortcutCloseTab',
    'shortcutRenameTab',
    'shortcutCopyLastOutput',
    'shortcutSaveTerminalOutput',
    'shortcutTerminalFontUp',
    'shortcutTerminalFontDown',
    'shortcutTerminalFontReset',
    'shortcutToggleAgentChat',
    'shortcutReopenTab',
    'shortcutGoToTab',
] as const;

export type ShortcutPreferenceKey = (typeof SHORTCUT_PREFERENCE_KEYS)[number];

/** Acciones que se pueden grabar en Ajustes. Las claves de traducción son
 *  compartidas con los botones existentes para que el catálogo siga siendo
 *  único, también cuando el usuario cambia de idioma. */
export const SHORTCUT_DEFINITIONS: ReadonlyArray<{
    key: ShortcutPreferenceKey;
    labelKey: string;
    fallback: string;
}> = [
    { key: 'shortcutCommandPalette', labelKey: 'settings.shortcutCommandPalette', fallback: 'Abrir la paleta de comandos' },
    { key: 'shortcutSearchTerminal', labelKey: 'settings.shortcutSearchTerminal', fallback: 'Buscar en el historial de la terminal' },
    { key: 'shortcutSearchHistory', labelKey: 'palette.action.searchHistory', fallback: 'Buscar en las órdenes escritas' },
    { key: 'shortcutPreviousCommand', labelKey: 'palette.action.previousCommand', fallback: 'Ir a la orden anterior' },
    { key: 'shortcutNextCommand', labelKey: 'palette.action.nextCommand', fallback: 'Ir a la orden siguiente' },
    { key: 'shortcutNewTab', labelKey: 'settings.shortcutNewTab', fallback: 'Nueva pestaña' },
    { key: 'shortcutNextTab', labelKey: 'settings.shortcutNextTab', fallback: 'Pestaña siguiente' },
    { key: 'shortcutPreviousTab', labelKey: 'settings.shortcutPreviousTab', fallback: 'Pestaña anterior' },
    { key: 'shortcutCyclePanes', labelKey: 'palette.action.cyclePanes', fallback: 'Dividir: añadir una terminal a la vista' },
    { key: 'shortcutToggleExplorer', labelKey: 'palette.action.toggleExplorer', fallback: 'Mostrar u ocultar el explorador de archivos' },
    { key: 'shortcutToggleTerminalOnly', labelKey: 'settings.shortcutToggleTerminalOnly', fallback: 'Modo terminal limpia' },
    { key: 'shortcutPaneLeft', labelKey: 'settings.shortcutPaneLeft', fallback: 'Foco a la izquierda' },
    { key: 'shortcutPaneRight', labelKey: 'settings.shortcutPaneRight', fallback: 'Foco a la derecha' },
    { key: 'shortcutPaneUp', labelKey: 'settings.shortcutPaneUp', fallback: 'Foco arriba' },
    { key: 'shortcutPaneDown', labelKey: 'settings.shortcutPaneDown', fallback: 'Foco abajo' },
    { key: 'shortcutOpenSettings', labelKey: 'palette.action.openSettings', fallback: 'Abrir Ajustes' },
    { key: 'shortcutOpenProjects', labelKey: 'palette.action.openProjects', fallback: 'Abrir Proyectos' },
    { key: 'shortcutOpenScripts', labelKey: 'palette.action.openScripts', fallback: 'Abrir la Biblioteca' },
    { key: 'shortcutOpenDependencies', labelKey: 'palette.action.openDependencies', fallback: 'Abrir Entorno y dependencias' },
    { key: 'shortcutClosePanel', labelKey: 'palette.action.closePanel', fallback: 'Cerrar los paneles' },
    { key: 'shortcutRefreshEnvironments', labelKey: 'palette.action.refreshEnvironments', fallback: 'Volver a detectar entornos' },
    { key: 'shortcutExplorerFollow', labelKey: 'palette.action.explorerFollow', fallback: 'Explorador: seguir la carpeta de la terminal' },
    { key: 'shortcutExplorerCd', labelKey: 'palette.action.explorerCd', fallback: 'Explorador: llevar la terminal a su carpeta' },
    { key: 'shortcutClearTerminal', labelKey: 'palette.action.clearTerminal', fallback: 'Limpiar la terminal (clear)' },
    { key: 'shortcutOpenSystemExplorer', labelKey: 'palette.action.openSystemExplorer', fallback: 'Abrir la carpeta actual en el explorador del sistema' },
    { key: 'shortcutUiScaleUp', labelKey: 'palette.action.uiScaleUp', fallback: 'Aumentar el tamaño de la interfaz' },
    { key: 'shortcutUiScaleDown', labelKey: 'palette.action.uiScaleDown', fallback: 'Reducir el tamaño de la interfaz' },
    { key: 'shortcutUiScaleReset', labelKey: 'palette.action.uiScaleReset', fallback: 'Tamaño de la interfaz al 100 %' },
    { key: 'shortcutCloseTab', labelKey: 'palette.action.closeTab', fallback: 'Cerrar la pestaña' },
    { key: 'shortcutReopenTab', labelKey: 'palette.action.reopenTab', fallback: 'Volver a abrir la última pestaña cerrada' },
    { key: 'shortcutRenameTab', labelKey: 'palette.action.renameTab', fallback: 'Renombrar la pestaña' },
    { key: 'shortcutCopyLastOutput', labelKey: 'menu.copyLastOutput', fallback: 'Copiar la salida de la última orden' },
    { key: 'shortcutSaveTerminalOutput', labelKey: 'palette.action.saveTerminalOutput', fallback: 'Guardar la salida en un archivo' },
    { key: 'shortcutTerminalFontUp', labelKey: 'palette.action.terminalFontUp', fallback: 'Agrandar la letra de la terminal' },
    { key: 'shortcutTerminalFontDown', labelKey: 'palette.action.terminalFontDown', fallback: 'Achicar la letra de la terminal' },
    { key: 'shortcutTerminalFontReset', labelKey: 'palette.action.terminalFontReset', fallback: 'Letra de la terminal a su tamaño de fábrica' },
    { key: 'shortcutToggleAgentChat', labelKey: 'palette.action.toggleAgentChat', fallback: 'Mostrar u ocultar el chat de agentes' },
    { key: 'shortcutGoToTab', labelKey: 'settings.shortcutGoToTab', fallback: 'Ir a la pestaña 1 (con 2…9 y 0, las siguientes)' },
];

const MODIFIER_ORDER = ['ctrl', 'alt', 'shift', 'meta'] as const;
const MODIFIER_ALIASES: Record<string, (typeof MODIFIER_ORDER)[number]> = {
    ctrl: 'ctrl',
    control: 'ctrl',
    alt: 'alt',
    option: 'alt',
    shift: 'shift',
    meta: 'meta',
    cmd: 'meta',
    command: 'meta',
    win: 'meta',
    super: 'meta',
};

const KEY_ALIASES: Record<string, string> = {
    esc: 'escape',
    return: 'enter',
    del: 'delete',
    left: 'arrowleft',
    right: 'arrowright',
    up: 'arrowup',
    down: 'arrowdown',
};

const SPECIAL_KEYS = [
    'tab', 'backslash', 'enter', 'space', 'escape', 'delete',
    'arrowleft', 'arrowright', 'arrowup', 'arrowdown',
    'home', 'end', 'pageup', 'pagedown', 'insert',
    'minus', 'equal', 'bracketleft', 'bracketright', 'semicolon',
    'quote', 'backquote', 'comma', 'period', 'slash',
];

const CODE_KEY_ALIASES: Record<string, string> = {
    Backquote: 'backquote',
    Minus: 'minus',
    Equal: 'equal',
    BracketLeft: 'bracketleft',
    BracketRight: 'bracketright',
    Semicolon: 'semicolon',
    Quote: 'quote',
    Comma: 'comma',
    Period: 'period',
    Slash: 'slash',
    Home: 'home',
    End: 'end',
    PageUp: 'pageup',
    PageDown: 'pagedown',
    Insert: 'insert',
};

function canonicalKey(raw: string): string {
    const key = raw.trim().toLowerCase();
    return KEY_ALIASES[key] ?? key;
}

/** Devuelve una representación estable, o cadena vacía si no es un atajo. */
export function normalizeShortcut(raw: string): string {
    const parts = raw.split('+').map((part) => part.trim().toLowerCase());
    if (parts.length < 2 || parts.length > 4 || parts.some((part) => !part)) return '';
    const key = canonicalKey(parts.at(-1) ?? '');
    const modifiers = parts.slice(0, -1).map((part) => MODIFIER_ALIASES[part]);
    if (modifiers.some((part) => !part) || new Set(modifiers).size !== modifiers.length) return '';
    if (!(/^[a-z0-9]$/.test(key) || /^f(?:[1-9]|1[0-2])$/.test(key) || SPECIAL_KEYS.includes(key))) return '';
    return `${MODIFIER_ORDER.filter((modifier) => modifiers.includes(modifier)).join('+')}+${key}`;
}

function eventKey(event: KeyboardEvent): string {
    if (event.code === 'Backslash') return 'backslash';
    if (event.code === 'Space') return 'space';
    if (event.code === 'Escape') return 'escape';
    if (event.code === 'Enter') return 'enter';
    if (event.code === 'Tab') return 'tab';
    if (CODE_KEY_ALIASES[event.code]) return CODE_KEY_ALIASES[event.code];
    if (/^Key[A-Z]$/.test(event.code)) return event.code.slice(3).toLowerCase();
    if (/^Digit[0-9]$/.test(event.code)) return event.code.slice(5);
    if (/^F(?:[1-9]|1[0-2])$/.test(event.code)) return event.code.toLowerCase();
    return canonicalKey(event.key);
}

/** Convierte una pulsación en el formato que entiende `matchesShortcut`.
 *  Exigir al menos una tecla modificadora evita secuestrar letras, espacio o
 *  flechas que la shell necesita para editar la línea. */
export function shortcutFromEvent(event: KeyboardEvent): string {
    if (['Control', 'Alt', 'Shift', 'Meta'].includes(event.key)) return '';
    const key = eventKey(event);
    const modifiers = [
        event.ctrlKey ? 'ctrl' : '',
        event.altKey ? 'alt' : '',
        event.shiftKey ? 'shift' : '',
        event.metaKey ? 'meta' : '',
    ].filter(Boolean);
    if (!modifiers.length) return '';
    return normalizeShortcut([...modifiers, key].join('+'));
}

export function matchesShortcut(event: KeyboardEvent, shortcut: string): boolean {
    const normalized = normalizeShortcut(shortcut);
    if (!normalized) return false;
    const parts = normalized.split('+');
    const expectedKey = parts.at(-1);
    // «+» y «-» por su carácter además de por la tecla física: en el teclado
    // español «+» es la tecla BracketRight y «-» la Slash, no Equal ni Minus
    // (22-11, letra de la terminal con Ctrl + «+» / «-»).
    const byCharacter = (expectedKey === 'equal' && (event.key === '+' || event.key === '='))
        || (expectedKey === 'minus' && event.key === '-');
    return (eventKey(event) === expectedKey || byCharacter)
        && event.ctrlKey === parts.includes('ctrl')
        && event.altKey === parts.includes('alt')
        && event.shiftKey === parts.includes('shift')
        && event.metaKey === parts.includes('meta');
}

/** Los cuatro atajos de navegación de panel reservan el Ctrl físico izquierdo
 *  cuando incluyen Ctrl. El estado se mantiene en App.svelte porque el evento
 *  de la letra ya no contiene qué tecla Ctrl se mantuvo pulsada. */
export function matchesPaneShortcut(
    event: KeyboardEvent,
    shortcut: string,
    leftControlPressed: boolean,
): boolean {
    const normalized = normalizeShortcut(shortcut);
    if (!normalized) return false;
    // Ctrl + una letra (el antiguo W/A/S/D, o uno puesto a mano) solo con el
    // Ctrl izquierdo: el derecho sigue llegando a la shell. Con flechas u
    // otras teclas no hace falta (22-11: Ctrl+Alt + flechas de fábrica).
    const parts = normalized.split('+');
    const letterWithCtrl = parts.includes('ctrl') && /^[a-z]$/u.test(parts.at(-1) ?? '');
    return matchesShortcut(event, normalized) && (!letterWithCtrl || leftControlPressed);
}

/** Combinaciones que las shells usan para editar la línea (readline de bash y
 *  zsh, PSReadLine, cmd): un atajo de la app con una de ellas gana dentro de
 *  la terminal y la shell deja de recibirla. Ajustes lo avisa al grabarlo. */
export const SHELL_RESERVED_SHORTCUTS: ReadonlyArray<string> = [
    'ctrl+a', 'ctrl+b', 'ctrl+c', 'ctrl+d', 'ctrl+e', 'ctrl+f', 'ctrl+k', 'ctrl+l',
    'ctrl+n', 'ctrl+p', 'ctrl+q', 'ctrl+r', 'ctrl+s', 'ctrl+t', 'ctrl+u', 'ctrl+v',
    'ctrl+w', 'ctrl+y', 'ctrl+z', 'ctrl+space', 'alt+b', 'alt+d', 'alt+f', 'shift+tab',
];

/** Con qué choca un atajo: con la edición de línea de las shells o con otro
 *  atajo de la app. Solo informa; grabarlo sigue siendo decisión del usuario. */
export function shortcutConflicts(
    key: ShortcutPreferenceKey,
    shortcuts: Readonly<Partial<Record<ShortcutPreferenceKey, string>>>,
): { shell: boolean; duplicateOf: ShortcutPreferenceKey | null } {
    const normalized = normalizeShortcut(shortcuts[key] ?? '');
    if (!normalized) return { shell: false, duplicateOf: null };
    const duplicateOf = SHORTCUT_PREFERENCE_KEYS.find((other) =>
        other !== key && normalizeShortcut(shortcuts[other] ?? '') === normalized) ?? null;
    return { shell: SHELL_RESERVED_SHORTCUTS.includes(normalized), duplicateOf };
}

/** «Ir a la pestaña N» (22-11): el atajo guardado es el de la pestaña 1
 *  («Ctrl+Shift+1»); con los mismos modificadores, 2…9 van a las pestañas 2
 *  a 9 y 0 a la 10. Devuelve la posición (0-9) o `null`. */
export function goToTabIndex(event: KeyboardEvent, shortcut: string): number | null {
    const normalized = normalizeShortcut(shortcut);
    if (!normalized) return null;
    const digit = /^Digit([0-9])$/u.exec(event.code ?? '')?.[1];
    if (digit === undefined) return null;
    const modifiers = normalized.split('+').slice(0, -1);
    const same = event.ctrlKey === modifiers.includes('ctrl')
        && event.altKey === modifiers.includes('alt')
        && event.shiftKey === modifiers.includes('shift')
        && event.metaKey === modifiers.includes('meta');
    if (!same) return null;
    return digit === '0' ? 9 : Number(digit) - 1;
}
