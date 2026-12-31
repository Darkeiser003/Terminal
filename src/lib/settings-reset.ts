// Qué restablece cada casilla del diálogo de «Restablecer» (13-11, Romen:
// «el botón de restablecer pedirá una confirmación, explicando que restablece
// TODO… con casillas por categorías, los 3 apartados de ajustes y sus
// subapartados, informando de qué hace y del peligro de cada acción»).
//
// Antes, un clic lo devolvía todo a fábrica sin preguntar: el 13-11 eso movió
// la carpeta propia a la de fábrica y rompió aider, llm e IPython. Cada
// preferencia está en exactamente un apartado (lo comprueba
// `scripts/test-frontend-logic.mjs` contra `default_settings.toml`).

import type { SettingsTabId } from './settings-tabs';

/** Las pestañas con algo que restablecer. */
export const RESET_TABS = ['appearance', 'terminal', 'ai', 'environments', 'behavior', 'system', 'profiles'] as const satisfies readonly SettingsTabId[];
export type ResetTab = (typeof RESET_TABS)[number];

/** `safe`: solo cambia cómo se ve. `caution`: cambia cómo se comporta, sin
 *  perder nada tuyo. `danger`: borra algo tuyo o rompe lo que dependía de él. */
export type ResetRisk = 'safe' | 'caution' | 'danger';

export interface ResetGroup {
    id: string;
    tab: ResetTab;
    risk: ResetRisk;
    /** Clave de texto del nombre y de la explicación (`settings.reset.<id>` y
     *  `settings.reset.<id>Hint`), con el texto en español de reserva. */
    label: string;
    hint: string;
    keys: readonly string[];
}

const SHORTCUTS = [
    'shortcutCommandPalette', 'shortcutNewTab', 'shortcutNextTab', 'shortcutPreviousTab', 'shortcutCyclePanes',
    'shortcutToggleExplorer', 'shortcutToggleTerminalOnly', 'shortcutPaneLeft', 'shortcutPaneRight', 'shortcutPaneUp',
    'shortcutPaneDown', 'shortcutOpenSettings', 'shortcutOpenProjects', 'shortcutOpenScripts', 'shortcutOpenDependencies',
    'shortcutClosePanel', 'shortcutRefreshEnvironments', 'shortcutExplorerFollow', 'shortcutExplorerCd',
    'shortcutClearTerminal', 'shortcutSearchTerminal', 'shortcutSearchHistory', 'shortcutPreviousCommand',
    'shortcutNextCommand', 'shortcutUiScaleUp', 'shortcutUiScaleDown', 'shortcutUiScaleReset', 'shortcutOpenSystemExplorer',
    'shortcutCloseTab', 'shortcutRenameTab', 'shortcutCopyLastOutput', 'shortcutSaveTerminalOutput', 'shortcutTerminalFontUp',
    'shortcutTerminalFontDown', 'shortcutTerminalFontReset', 'shortcutToggleAgentChat', 'shortcutReopenTab', 'shortcutGoToTab',
] as const;

export const RESET_GROUPS: readonly ResetGroup[] = [
    // ---- Apariencia ----
    {
        id: 'theme', tab: 'appearance', risk: 'safe',
        label: 'Tema y colores',
        hint: 'Vuelve al tema de fábrica y quita los colores que cambiaste a mano (interfaz, terminal y los 16 colores ANSI).',
        keys: ['themeId', 'themeRecolorAll', 'themeHighContrast', 'skinId', 'skinStyle', 'accentColor', 'uiBackgroundColor', 'uiSurfaceColor', 'uiSurfaceAltColor', 'uiBorderColor',
            'uiTextColor', 'uiMutedColor', 'terminalSelectionColor', 'fastfetchColor', 'terminalCursorColor', 'terminalBackground',
            'terminalForeground', 'accentSoftColor', 'uiDangerColor', 'uiWarningColor', 'uiSuccessColor', 'uiFavoriteColor',
            'uiOnlineColor', 'terminalAnsiColors', 'themeParts', 'themeShells'],
    },
    {
        id: 'customThemes', tab: 'appearance', risk: 'danger',
        label: 'Temas propios',
        hint: 'Borra los temas que creaste. No se pueden recuperar: si quieres guardarlos, exporta antes un perfil.',
        keys: ['customThemes'],
    },
    {
        id: 'scale', tab: 'appearance', risk: 'safe',
        label: 'Tamaño, densidad y letra',
        hint: 'El tamaño de la interfaz vuelve al 100 %, y la densidad y la letra de la interfaz a las de fábrica.',
        keys: ['uiDensity', 'uiScale', 'uiFontFamily'],
    },
    {
        id: 'interface', tab: 'appearance', risk: 'safe',
        label: 'Botones y paneles',
        hint: 'Vuelven a verse los paneles, botones y barras que ocultaste.',
        keys: ['showDependenciesPanel', 'showProjectsPanel', 'showScriptsPanel', 'showExplorerPanel',
            'showTabBar', 'showEnvironmentSelector', 'showRefreshButton', 'showLanguageButton', 'showAgentChatButton',
            'terminalOnlyMode', 'showTerminalOnlyGuide', 'exclusiveAccordionGroups', 'autoOpenFirstGroup'],
    },
    {
        id: 'rightClick', tab: 'appearance', risk: 'safe',
        label: 'Clic derecho',
        hint: 'Qué hace el clic derecho en la terminal y las opciones de su menú vuelven a las de fábrica.',
        keys: ['terminalMenuHidden', 'terminalRightClick'],
    },
    {
        id: 'accessibility', tab: 'appearance', risk: 'safe',
        label: 'Accesibilidad',
        hint: 'El lector de pantalla, el contraste mínimo del texto y los colores de contraste de Windows vuelven a ir solos.',
        keys: ['screenReader', 'terminalContrast', 'systemContrast'],
    },
    {
        id: 'shortcuts', tab: 'appearance', risk: 'danger',
        label: 'Atajos de teclado',
        hint: 'Pierdes los atajos que grabaste: todos vuelven a los de fábrica.',
        keys: SHORTCUTS,
    },
    // ---- Terminal ----
    {
        id: 'text', tab: 'terminal', risk: 'safe',
        label: 'Texto y cursor',
        hint: 'Fuente, tamaño, interlineado, grosor, márgenes y forma del cursor.',
        keys: ['terminalFontCustom', 'terminalFontFamily', 'terminalFontSize', 'terminalLineHeight', 'terminalLetterSpacing',
            'terminalCursorStyle', 'terminalFontWeight', 'terminalPadding', 'terminalCursorBlink'],
    },
    {
        id: 'scroll', tab: 'terminal', risk: 'caution',
        label: 'Desplazamiento, historial y copiar',
        hint: 'Las líneas que guarda cada pestaña, lo que avanza la rueda y copiar al seleccionar. Si tenías un historial más largo, a partir de ahora se guardan menos líneas.',
        keys: ['terminalScrollback', 'terminalScrollSensitivity', 'commandHistoryMax', 'copyOnSelect'],
    },
    {
        id: 'safety', tab: 'terminal', risk: 'safe',
        label: 'Pegar, cerrar y recuperar pestañas',
        hint: 'Vuelve a preguntar antes de pegar varias líneas y de cerrar con órdenes en marcha, y a abrir las pestañas de la última vez.',
        keys: ['pasteWarning', 'pasteWarningHeld', 'closeWarning', 'restoreTabs'],
    },
    {
        id: 'commands', tab: 'terminal', risk: 'caution',
        label: 'Órdenes, enlaces y Python',
        hint: 'Las marcas de cada orden, cómo se abren los enlaces, el ancho de Python y escribir de una vez las órdenes de las acciones.',
        keys: ['terminalCommandMarks', 'terminalLinks', 'terminalLinksConfirm', 'pythonReplVisibleWidth', 'actionCommandsAtOnce', 'keepActionCommandLine', 'applyProgramDefaults', 'suggestMissingTools'],
    },
    {
        id: 'busyTabs', tab: 'terminal', risk: 'safe',
        label: 'Pestañas ocupadas y avisos al terminar',
        hint: 'El nombre y el color de las pestañas mientras corre una orden larga, sus tiempos, colores, reglas y excepciones, el aviso al terminar y la vista de las que siguen en marcha. No toca los nombres ni colores puestos a mano.',
        keys: ['busyTabRename', 'busyTabColor', 'busyTabSeconds', 'busyTabSecondsLowPower', 'busyTabColors', 'busyTabRules', 'busyTabExclude',
            'commandDoneNotice', 'commandDoneSeconds', 'commandDoneSecondsLowPower', 'commandDoneNoticeSeconds', 'busyDoneMarkSeconds', 'commandDoneOtherTab', 'busyTabGroup', 'busyTabUngroup', 'busyTabUngroupSeconds'],
    },
    {
        id: 'ai', tab: 'ai', risk: 'caution',
        label: 'IA y chat',
        hint: 'El chat lateral, el consejero, la memoria y si los agentes pueden editar archivos o tener acceso completo. No borra las claves de API guardadas.',
        keys: ['aiKeyOffer', 'agentChat', 'agentChatAdvisor', 'agentChatAdvisorSend', 'agentChatRemember', 'agentChatHistory', 'agentChatRestore', 'agentChatNativeSessions', 'agentChatAutoTitle', 'agentChatShowResumed', 'agentChatPinHelp', 'agentChatForgetNative', 'agentChatCleanup', 'agentChatCleanupDays', 'agentChatHelpMaxDays', 'agentChatHelpMaxMessages', 'agentChatMaxOpen', 'agentChatMaxAttachments', 'agentChatCanEdit', 'agentChatAllowBypass', 'agentChatGuide', 'agentTabGuide', 'agentGuideLanguage', 'agentControl'],
    },
    {
        id: 'banner', tab: 'terminal', risk: 'caution',
        label: 'Banner',
        hint: 'Qué enseña el banner y su imagen. Si pusiste una imagen propia, deja de usarse (el archivo no se borra).',
        keys: ['showSystemBanner', 'clearReprintBanner', 'handoffBanner', 'bannerHiddenItems', 'bannerImage', 'bannerImageColumns', 'bannerImagePath'],
    },
    {
        id: 'assist', tab: 'terminal', risk: 'caution',
        label: 'Sugerencias y colores de la shell',
        hint: 'Clink, PSReadLine, ble.sh y los plugins de zsh vuelven a estar como vienen, con sus colores. Afecta a las pestañas nuevas.',
        keys: ['shellAssist', 'offerShellAssist', 'shellAssistCmd', 'shellAssistPowershell', 'shellAssistBash', 'shellAssistZsh',
            'shellAssistSuggestionColor', 'shellAssistSuggestionItalic', 'shellAssistSyntax', 'shellAssistCommandColor',
            'shellAssistArgumentColor', 'shellAssistErrorColor', 'shellAssistListView'],
    },
    {
        id: 'aliases', tab: 'terminal', risk: 'danger',
        label: 'Alias manuales',
        hint: 'Borra tus alias. No se pueden recuperar: si quieres guardarlos, exporta antes un perfil.',
        keys: ['manualAliasesText'],
    },
    // ---- Las demás ----
    {
        id: 'startup', tab: 'behavior', risk: 'caution',
        label: 'Idioma e inicio',
        hint: 'El idioma vuelve al del sistema y se olvidan tus REPL favoritos y el gestor de archivos elegido.',
        keys: ['language', 'scriptsHereDepth', 'startMaximized', 'favoriteReplIds', 'fileManagerId',
            'viewportCols', 'viewportRows', 'showFirstSteps'],
    },
    {
        id: 'lowPower', tab: 'behavior', risk: 'safe',
        label: 'Bajo consumo',
        hint: 'El modo de bajo consumo se apaga y vuelve a sugerirse en equipos modestos.',
        keys: ['lowPowerMode', 'lowPowerSuggest'],
    },
    {
        id: 'privacy', tab: 'behavior', risk: 'caution',
        label: 'Privacidad y red',
        hint: 'Vuelve a buscar actualizaciones al arrancar (consulta GitHub) y la sesión de GitHub vuelve a su modo de fábrica.',
        keys: ['checkUpdatesOnStartup', 'checkPackageUpdatesOnStartup', 'packageUpdateMutedSources', 'packageUpdateAllSkip', 'updateReinstall', 'packageUpdateReminderHours', 'lowDiskWarnGb', 'checkProjectUpdatesOnStartup', 'githubSessionMode', 'suggestRepositoryImport'],
    },
    {
        id: 'environments', tab: 'environments', risk: 'caution',
        label: 'Shells, ocultos y detección',
        hint: 'Vuelven a ofrecerse las shells, REPL y distros que ocultaste, y la shell de inicio y la detección vuelven a las de fábrica.',
        keys: ['hiddenEnvironmentIds', 'defaultEnvironmentId', 'defaultScriptEnvironmentId', 'autoStartDocker', 'probeLowPriority',
            'probeMaxParallel', 'autoDetectAfterInstall', 'checkWslVirtualization'],
    },
    {
        id: 'store', tab: 'environments', risk: 'danger',
        label: 'Carpeta propia (entornos y descargas)',
        hint: 'Vuelve a la carpeta de fábrica. Lo instalado en la tuya deja de encontrarse (por ejemplo aider, llm o IPython instalados con pip) y cambia lo que se publica en tu PATH. No mueve ni borra archivos.',
        keys: ['toolchainStoreEnabled', 'toolchainStoreDir', 'toolchainStoreDownloads', 'toolchainStoreAiModels',
            'toolchainStoreTools', 'toolchainStoreReplHistory', 'toolchainStoreToolchains', 'toolchainStorePrograms',
            'toolchainStoreProjects', 'toolchainStoreConfig', 'toolchainStorePlugins', 'toolchainStoreCategoryDirs',
            'toolchainStoreDisabled', 'regenerableAutoClean', 'regenerableAutoCleanDays', 'regenerableCleanCaches',
            'regenerableCleanDownloads', 'regenerableCleanDetection', 'regenerableCleanLogs'],
    },
    {
        id: 'admin', tab: 'system', risk: 'caution',
        label: 'Permisos de administrador',
        hint: 'WTerminal deja de arrancar como administrador, si lo tenías así.',
        keys: ['startAsAdmin', 'offerGsudo'],
    },
    {
        id: 'windows', tab: 'system', risk: 'caution',
        label: 'Integración con Windows',
        hint: 'Las pestañas de otros programas vuelven a abrirse en la ventana abierta, y los menús, las extensiones, sus órdenes y la terminal predeterminada de tu usuario vuelven a los de fábrica.',
        keys: ['externalControl', 'externalOpenTarget', 'associationEditor', 'scriptRunCommands', 'webview2Missing'],
    },
    {
        id: 'ltools', tab: 'system', risk: 'safe',
        label: 'Acciones de LTools',
        hint: 'La integración experimental con LTools vuelve a apagarse.',
        keys: ['ltoolsEnabled'],
    },
    {
        id: 'profiles', tab: 'profiles', risk: 'caution',
        label: 'Perfiles',
        hint: 'Qué guarda un perfil y sus avisos vuelven a los de fábrica. No borra ningún perfil guardado.',
        keys: ['offerPortableProfile', 'offerProfileUpdate', 'profileAutoSave', 'profileParts', 'profileSettingsKeys'],
    },
];

/** Cuántas preferencias del apartado no están como vienen de fábrica. */
export function changedCount(group: ResetGroup, current: object, defaults: object): number {
    const value = (from: object, key: string) => JSON.stringify((from as Record<string, unknown>)[key]);
    return group.keys.filter((key) => value(current, key) !== value(defaults, key)).length;
}

/** Las preferencias que restablecen estos apartados, sin repetir. */
export function keysForGroups(ids: Iterable<string>): string[] {
    const wanted = new Set(ids);
    const keys = new Set<string>();
    for (const group of RESET_GROUPS) {
        if (wanted.has(group.id)) for (const key of group.keys) keys.add(key);
    }
    return [...keys];
}

/** Los apartados peligrosos entre los elegidos (el diálogo los resume). */
export function dangerousGroups(ids: Iterable<string>): ResetGroup[] {
    const wanted = new Set(ids);
    return RESET_GROUPS.filter((group) => group.risk === 'danger' && wanted.has(group.id));
}

/** Estado de la casilla de una pestaña: todas, ninguna o algunas. */
export function tabState(tab: ResetTab, ids: ReadonlySet<string>): 'all' | 'none' | 'some' {
    const groups = RESET_GROUPS.filter((group) => group.tab === tab);
    const chosen = groups.filter((group) => ids.has(group.id)).length;
    return chosen === 0 ? 'none' : chosen === groups.length ? 'all' : 'some';
}
