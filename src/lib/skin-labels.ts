// Cómo se llama cada pieza de la ventana en el editor de temas. Los botones usan
// el mismo texto que llevan en la ventana.

import { arrangeBar, BAR_SIDES, barControls, isMenu, SHELLS, type BarId } from './skin-parts';
import { TERMINAL_MENU_CONTROLS, TERMINAL_MENU_LABELS } from './terminal-menu';
import type { Skin } from './types';

type Translate = (key: string, fallback: string) => string;

/** Lo que se elige en la barra de arriba del editor: cada parte de la terminal
 *  con su propia vista previa. Las que se llaman como una clase de terminal
 *  (`SHELLS`) son las suyas. */
export const SKIN_GROUPS = [
    ['theme', ['colors', 'window', 'file']],
    ['window', ['toolbar', 'tabs', 'explorer', 'chat']],
    ['terminal', ['terminal', 'cmd', 'powershell', 'bash', 'repl']],
    ['above', ['panels', 'menus', 'popups', 'notices']],
] as const;
export type SkinView = (typeof SKIN_GROUPS)[number][1][number];
export const SKIN_VIEWS: readonly SkinView[] = SKIN_GROUPS.flatMap(([, views]) => views as readonly SkinView[]);

/** Las zonas de cada parte; sus botones salen de sus barras. */
export const VIEW_AREAS: Record<string, string[]> = {
    toolbar: ['toolbar'],
    tabs: ['tab', 'tabs'],
    terminal: ['terminal', 'terminals', 'workspace', 'search'],
    ...Object.fromEntries(SHELLS.map((shell) => [shell, [`terminal@${shell}`, `tab@${shell}`]])),
    explorer: ['explorer', 'explorer-bar', 'explorer-path', 'explorer-actions', 'explorer-item'],
    chat: ['chat', 'chat-bar', 'chat-tab', 'chat-options', 'chat-select', 'chat-question', 'chat-answer', 'chat-code', 'chat-field', 'chat-footer', 'chat-button'],
    panels: ['panel', 'panel-header', 'panel-button', 'panel-field', 'scrollbar'],
    menus: ['menu', 'menu-item', 'menu-separator'],
    popups: ['dialog', 'dialog-field', 'dialog-item'],
    notices: ['notice', 'notice-button'],
};
export const VIEW_BARS: Record<string, BarId[]> = {
    toolbar: ['toolbar'], tabs: ['tabs'], explorer: ['explorer', 'explorer-actions'], chat: ['chat'], menus: ['terminal-menu', 'tab-menu', 'explorer-menu'],
};
/** La parte donde se cambia una pieza. */
export const viewOf = (part: string, bar?: BarId): SkinView =>
    SKIN_VIEWS.find((view) => VIEW_AREAS[view]?.includes(part) || (bar && VIEW_BARS[view]?.includes(bar))) ?? 'toolbar';

export const barLabel = (t: Translate, bar: BarId) => partLabel(t, bar === 'chat' || bar === 'explorer' ? `${bar}-bar` : bar);

/** Las piezas de una parte: sus zonas y lo de cada una de sus barras. */
export const piecesOf = (t: Translate, view: string, skin: Pick<Skin, 'bars' | 'menus'>): { name: string; parts: string[] }[] => [
    { name: t('skin.edit.zones', 'Zonas'), parts: VIEW_AREAS[view] ?? [] },
    ...(VIEW_BARS[view] ?? []).map((bar) => ({ name: barLabel(t, bar), parts: [...BAR_SIDES.flatMap((side) => arrangeBar(bar, skin)[side].filter(isMenu)), ...barControls(bar)] })),
];

/** Los colores generales, por el nombre de su ajuste. */
export const colorNames = (t: Translate): Record<string, string> => ({
    accentColor: t('settings.accent', 'Acento'), accentSoftColor: t('settings.accentSoft', 'Fondo de lo activo'),
    uiBackgroundColor: t('settings.uiBackground', 'Fondo de la aplicación'), uiSurfaceColor: t('settings.uiSurface', 'Superficie principal'),
    uiSurfaceAltColor: t('settings.uiSurfaceAlt', 'Superficie secundaria'), uiBorderColor: t('settings.uiBorder', 'Bordes'),
    uiTextColor: t('settings.uiText', 'Texto de interfaz'), uiMutedColor: t('settings.uiMuted', 'Texto atenuado'),
    uiDangerColor: t('settings.uiDanger', 'Color de error'), uiWarningColor: t('settings.uiWarning', 'Color de aviso'),
    uiSuccessColor: t('settings.uiSuccess', 'Color de correcto'), uiFavoriteColor: t('settings.uiFavorite', 'Color de favoritos'),
    uiOnlineColor: t('settings.uiOnline', 'Color de disponible'), terminalBackground: t('settings.terminalBg', 'Fondo terminal'),
    terminalForeground: t('settings.terminalFg', 'Texto terminal'), terminalCursorColor: t('settings.cursorColor', 'Color del cursor'),
    terminalSelectionColor: t('settings.terminalSelection', 'Selección de terminal'),
});

export function groupLabel(t: Translate, group: string): string {
    switch (group) {
        case 'theme': return t('skin.edit.groupTheme', 'Todo el tema');
        case 'window': return t('skin.edit.groupWindow', 'La ventana');
        case 'terminal': return t('settings.terminal', 'Terminal');
        default: return t('skin.edit.groupAbove', 'Lo que se abre encima');
    }
}

export function viewLabel(t: Translate, view: string): string {
    switch (view) {
        case 'window': return t('skin.edit.viewWindow', 'Dónde va cada cosa');
        case 'terminal': return t('skin.view.terminal', 'Todas las terminales');
        case 'chat': return t('toolbar.agentChat', 'Chat IA');
        case 'cmd': return 'cmd';
        case 'powershell': return 'PowerShell';
        case 'bash': return t('skin.view.bash', 'WSL, Git Bash y otras');
        case 'repl': return 'REPL (Python, Node…)';
        case 'panels': return t('palette.group.panels', 'Paneles');
        case 'menus': return t('skin.view.menus', 'Menús del clic derecho');
        case 'popups': return t('skin.view.popups', 'Ventanas emergentes');
        case 'notices': return t('settings.notices', 'Avisos');
        case 'colors': return t('skin.edit.viewColors', 'Colores y estilos');
        case 'file': return t('skin.edit.viewFile', 'Datos y CSS');
        default: return partLabel(t, view);
    }
}

export function partLabel(t: Translate, part: string): string {
    const [area, shell] = part.split('@');
    if (shell) return `${partLabel(t, area)} · ${viewLabel(t, shell)}`;
    const option = TERMINAL_MENU_CONTROLS[part];
    if (option) return t(TERMINAL_MENU_LABELS[option].key, TERMINAL_MENU_LABELS[option].fallback);
    switch (part) {
        case 'environment': return t('toolbar.env', 'Entorno');
        case 'refresh': return t('env.refresh', 'Volver a detectar entornos');
        case 'favorites': return t('skin.part.favorites', 'REPL favoritos');
        case 'projects': return t('toolbar.projects', 'Proyectos');
        case 'library': return t('toolbar.scripts', 'Biblioteca');
        case 'dependencies': return t('toolbar.deps', 'Entorno y dependencias');
        case 'settings': return t('toolbar.settings', 'Ajustes');
        case 'language': return t('toolbar.language', 'Cambiar idioma');
        case 'explorer-toggle': case 'explorer': return t('toolbar.explorer', 'Explorador');
        case 'split': return t('skin.control.split', 'Dividir la vista');
        case 'unsplit': return t('skin.control.unsplit', 'Una sola vista');
        case 'tab-list': return t('firstSteps.tabs.title', 'Pestañas');
        case 'new-tab': return t('skin.control.new-tab', 'Nueva pestaña');
        case 'running': return t('skin.part.running', 'Órdenes en marcha');
        case 'chat': return t('skin.part.chat', 'Todo el chat');
        case 'chat-tab': return t('skin.part.chat-tab', 'Pestañas de los chats');
        case 'chat-options': return t('skin.part.chat-options', 'Zona de agente, modelo y permisos');
        case 'chat-select': return t('skin.part.chat-select', 'Listas de agente, modelo y permisos');
        case 'chat-code': return t('skin.part.chat-code', 'Bloques de código');
        case 'chat-footer': return t('skin.part.chat-footer', 'Zona de abajo');
        case 'chat-button': return t('skin.part.chat-button', 'Enviar, Copiar y los demás botones');
        case 'chat-toggle': return t('toolbar.agentChat', 'Chat IA');
        case 'explorer-up': return t('explorer.up', 'Subir un directorio');
        case 'explorer-follow': return t('explorer.follow', 'Seguir la ruta de la terminal');
        case 'explorer-refresh': return t('explorer.refresh', 'Volver a leer la carpeta');
        case 'explorer-cd': return t('explorer.cd', 'Llevar la terminal a esta carpeta');
        case 'explorer-close': case 'chat-close': return t('common.close', 'Cerrar');
        case 'new-folder': return t('explorer.addFolder', '+ Carpeta');
        case 'new-file': return t('explorer.addFile', '+ Archivo');
        case 'open-system': return t('explorer.openInSystem', 'Abrir en el explorador del sistema');
        case 'chat-tabs': return t('agentChat.chats', 'Chats');
        case 'chat-new': return t('agentChat.newChat', 'Nuevo chat');
        case 'chat-history': return t('agentChat.history', 'Historial de chats');
        case 'toolbar': return t('skin.part.toolbar', 'Barra de botones');
        case 'tabs': return t('settings.showTabBar', 'Barra de pestañas');
        case 'tab': return t('skin.part.tab', 'Pestaña');
        case 'workspace': return t('skin.part.workspace', 'Zona de trabajo');
        case 'terminals': return t('skin.part.terminals', 'Rejilla de terminales');
        case 'terminal': return t('settings.terminal', 'Terminal');
        case 'explorer-bar': return t('skin.part.explorer-bar', 'Barra del explorador');
        case 'explorer-actions': return t('skin.part.explorer-actions', 'Acciones del explorador');
        case 'chat-bar': return t('skin.part.chat-bar', 'Barra del chat');
        case 'panel': return t('palette.group.panels', 'Paneles');
        case 'panel-header': return t('skin.part.panel-header', 'Cabecera de los paneles');
        case 'panel-button': return t('skin.part.panel-button', 'Botones de los paneles');
        case 'panel-field': return t('skin.part.panel-field', 'Campos de los paneles');
        case 'menu': return t('skin.part.menu', 'Menús');
        case 'menu-item': return t('skin.part.menu-item', 'Opciones de los menús');
        case 'menu-separator': return t('skin.part.menu-separator', 'Rayas de los menús');
        case 'scrollbar': return t('skin.part.scrollbar', 'Barras de desplazamiento');
        case 'explorer-path': return t('skin.part.explorer-path', 'Ruta del explorador');
        case 'explorer-item': return t('skin.part.explorer-item', 'Archivos y carpetas');
        case 'chat-question': return t('skin.part.chat-question', 'Tus mensajes');
        case 'chat-answer': return t('skin.part.chat-answer', 'Respuestas');
        case 'chat-field': return t('skin.part.chat-field', 'Donde se escribe');
        case 'search': return t('skin.part.search', 'Buscador de la terminal');
        case 'terminal-menu': return t('settings.terminal', 'Terminal');
        case 'tab-menu': return t('skin.part.tab', 'Pestaña');
        case 'explorer-menu': return t('toolbar.explorer', 'Explorador');
        case 'tab-rename': return t('tabs.menuRename', 'Renombrar');
        case 'tab-colors': return t('tabs.menuColor', 'Color');
        case 'tab-split': return t('tabs.menuAddToSplit', 'Ver junto a la pestaña activa');
        case 'tab-close': return t('tabs.close', 'Cerrar pestaña');
        case 'entry-open': return t('explorer.open', 'Abrir');
        case 'entry-system': return t('explorer.openInSystem', 'Abrir en el explorador del sistema');
        case 'entry-size': return t('explorer.size', 'Calcular tamaño');
        case 'entry-rename': return t('explorer.rename', 'Renombrar');
        case 'entry-copy': return t('explorer.copy', 'Copiar');
        case 'entry-cut': return t('explorer.cut', 'Cortar');
        case 'entry-trash': return t('explorer.trash', 'Enviar a la papelera');
        case 'entry-paste': return t('explorer.paste', 'Pegar');
        case 'notice': return t('skin.part.notice', 'Barra de aviso');
        case 'notice-button': return t('skin.part.notice-button', 'Botones de los avisos');
        case 'dialog': return t('skin.part.dialog', 'La ventana emergente');
        case 'dialog-field': return t('skin.part.dialog-field', 'Su campo de texto');
        case 'dialog-item': return t('skin.part.dialog-item', 'Sus opciones');
        default: return part;
    }
}
