// Los tipos que cruzan la frontera con Rust. Cada uno corresponde a un
// `Serialize` del backend; los nombres son camelCase porque así viajaban ya en
// la versión Electron y así los serializa serde (`rename_all = "camelCase"`).

export type ShellKind = 'cmd' | 'powershell' | 'bash' | 'zsh' | 'fish' | 'sh' | 'repl' | 'android';
export type Transport = 'native' | 'msys' | 'wsl' | 'docker' | 'android' | 'wine';

export interface Environment {
    id: string;
    label: string;
    kind: ShellKind;
    transport: Transport;
    exe: string;
    args: string[];
    group: string;
    shell?: string;
    distro?: string;
    /** Aviso que se pinta en amarillo bajo el banner de la pestaña. */
    note?: string;
    initialHostCwd?: string;
    hostHome?: string;
    hostRoot?: string;
    containerRoot?: string;
    /** Se ve en el selector pero no se puede abrir todavía (un móvil sin
     *  autorizar, por ejemplo). El motivo está en `note`. */
    available: boolean;
    /** No se elige nunca automáticamente, solo a mano desde el selector. */
    noAutoSelect?: boolean;
    /** Es un intérprete de lenguaje, no una shell. */
    repl?: boolean;
    language?: string;
}

export interface EnvironmentList {
    envs: Environment[];
    activeEnvId: string | null;
}

/** Lo que el backend sabe del sistema además de la lista de entornos. Llega
 *  con `envs-updated`, cuando termina la detección completa. */
export interface Inventory {
    envs: Environment[];
    languageCount: number;
    dockerInstalled: boolean;
    dockerDaemonReady: boolean;
    dockerContainerCount: number;
    dockerImageCount: number;
    androidInstalled: boolean;
    androidDeviceCount: number;
    /** El gestor de paquetes del sistema (apt, dnf, pacman, zypper, brew), o
     *  null en Windows, donde todo va por winget. */
    pkgManager: string | null;
}

/** Marca semántica OSC 133 recibida desde una shell compatible. */
export interface SemanticZoneEvent {
    tabId: string;
    kind: 'prompt-start' | 'prompt-end' | 'input-start' | 'input-end';
    payload: string | null;
}

export interface TabSummary {
    id: string;
    label: string;
    envId: string | null;
}

export interface TabList {
    tabs: TabSummary[];
    activeTabId: string | null;
}

export interface ThemePalette {
    background: string;
    surface: string;
    surfaceAlt: string;
    border: string;
    text: string;
    muted: string;
    accent: string;
    accentSoft: string;
    terminalBackground: string;
    terminalForeground: string;
    selection: string;
}

export interface ThemePreset {
    id: string;
    label: string;
    description: string;
    palette: ThemePalette;
}

/** Tema guardado por el usuario («Guardar como tema»). */
export interface CustomTheme {
    id: string;
    label: string;
    palette: ThemePalette;
    /** 16 colores ANSI, o vacío para usar los de la terminal. */
    ansi: string[];
    /** Cursor, información del sistema y estados (27-12); en los temas de
     *  antes no está y no los cambian. */
    colors?: Partial<Record<'fastfetchColor' | 'terminalCursorColor' | 'uiDangerColor' | 'uiWarningColor' | 'uiSuccessColor' | 'uiFavoriteColor' | 'uiOnlineColor', string>>;
    parts?: Preferences['themeParts'];
    shells?: Preferences['themeShells'];
}

export interface FontFamily {
    id: string;
    label: string;
    css: string;
}

export interface LanguageOption {
    id: string;
    label: string;
    englishLabel: string;
}

export interface Preferences {
    language: string;
    scriptsHereDepth: number;
    autoStartDocker: boolean;
    exclusiveAccordionGroups: boolean;
    autoOpenFirstGroup: boolean;
    showSystemBanner: boolean;
    /** El banner en las consolas que Windows pasa a WTerminal (terminal
     *  predeterminada): se escribe antes de que empiece la shell. */
    handoffBanner: boolean;
    clearReprintBanner: boolean;
    bannerHiddenItems: string;
    /** Imagen a la izquierda del banner (el logo de la app si no hay otra). */
    bannerImage: boolean;
    /** Columnas de la imagen, sin la separación (8–40). */
    bannerImageColumns: number;
    /** Imagen propia (ruta absoluta); vacío = el logo de la app. */
    bannerImagePath: string;
    showDependenciesPanel: boolean;
    showProjectsPanel: boolean;
    showScriptsPanel: boolean;
    /** Integración experimental de LTools; desactivada de fábrica. */
    ltoolsEnabled: boolean;
    showExplorerPanel: boolean;
    showTabBar: boolean;
    showEnvironmentSelector: boolean;
    showRefreshButton: boolean;
    showLanguageButton: boolean;
    terminalOnlyMode: boolean;
    showTerminalOnlyGuide: boolean;
    /** La guía de primeros pasos sale sola al arrancar (21-11). */
    showFirstSteps: boolean;
    startMaximized: boolean;
    startAsAdmin: boolean;
    manualAliasesText: string;
    favoriteReplIds: string;
    hiddenEnvironmentIds: string;
    shortcutCommandPalette: string;
    shortcutNewTab: string;
    shortcutNextTab: string;
    shortcutPreviousTab: string;
    shortcutCyclePanes: string;
    shortcutToggleExplorer: string;
    shortcutToggleTerminalOnly: string;
    shortcutPaneLeft: string;
    shortcutPaneRight: string;
    shortcutPaneUp: string;
    shortcutPaneDown: string;
    shortcutOpenSettings: string;
    shortcutOpenProjects: string;
    shortcutOpenScripts: string;
    shortcutOpenDependencies: string;
    shortcutClosePanel: string;
    shortcutRefreshEnvironments: string;
    shortcutExplorerFollow: string;
    shortcutExplorerCd: string;
    shortcutClearTerminal: string;
    shortcutSearchTerminal: string;
    shortcutSearchHistory: string;
    shortcutPreviousCommand: string;
    shortcutNextCommand: string;
    shortcutOpenSystemExplorer: string;
    shortcutUiScaleUp: string;
    shortcutUiScaleDown: string;
    shortcutUiScaleReset: string;
    shortcutCloseTab: string;
    shortcutRenameTab: string;
    shortcutCopyLastOutput: string;
    shortcutSaveTerminalOutput: string;
    shortcutTerminalFontUp: string;
    shortcutTerminalFontDown: string;
    shortcutTerminalFontReset: string;
    shortcutToggleAgentChat: string;
    shortcutReopenTab: string;
    /** Ir a la pestaña N: el atajo de la 1; con 2…9 y 0, las siguientes (22-11). */
    shortcutGoToTab: string;
    themeId: string;
    accentColor: string;
    uiBackgroundColor: string;
    uiSurfaceColor: string;
    uiSurfaceAltColor: string;
    uiBorderColor: string;
    uiTextColor: string;
    uiMutedColor: string;
    terminalSelectionColor: string;
    fastfetchColor: string;
    terminalCursorColor: string;
    terminalBackground: string;
    terminalForeground: string;
    /** Fondo de lo activo (pestaña, botón o tema elegidos): el acento suave
     *  del tema, editable (04-12). */
    accentSoftColor: string;
    /** Colores de estado: error, aviso, correcto, favoritos y «disponible». */
    uiDangerColor: string;
    uiWarningColor: string;
    uiSuccessColor: string;
    uiFavoriteColor: string;
    uiOnlineColor: string;
    /** El tema recolorea toda la interfaz y no solo el acento. */
    themeRecolorAll: boolean;
    /** Alto contraste por encima del tema que sea; no cambia lo guardado
     *  (20-12, `theme.ts` › `highContrastPreferences`). */
    themeHighContrast: boolean;
    /** El tema instalable en uso; vacío, ninguno. */
    skinId: string;
    /** Su estilo: vacío, el original; `user`, los colores del usuario. */
    skinStyle: string;
    customThemes: CustomTheme[];
    /** Los colores de cada pieza (`PART_COLORS`); lo que no esté usa los generales. */
    themeParts: Record<string, PartStyle>;
    /** Los de la terminal en las pestañas de cada clase de shell. */
    themeShells: Record<string, SkinShell>;
    /** 16 colores ANSI (negro… blanco brillante); vacío = los de xterm. */
    terminalAnsiColors: string[];
    /** Fuente instalada escrita a mano, delante de la familia elegida. */
    terminalFontCustom: string;
    terminalFontFamily: string;
    terminalFontSize: number;
    terminalLineHeight: number;
    terminalLetterSpacing: number;
    terminalCursorStyle: 'block' | 'underline' | 'bar' | 'beam' | 'underline-thick';
    terminalFontWeight: 'light' | 'normal' | 'medium' | 'semibold' | 'bold';
    terminalPadding: number;
    terminalScrollback: number;
    terminalCursorBlink: boolean;
    /** Enlaces clicables (Ctrl+clic) en la salida de la terminal. */
    terminalCommandMarks: boolean;
    terminalLinks: boolean;
    /** Confirmar con el destino a la vista antes de abrir un enlace. */
    terminalLinksConfirm: boolean;
    /** Pestañas ocupadas (26-11): el nombre de la orden que tarda. */
    busyTabRename: boolean;
    /** Y un color por tipo, regla propia o turno. */
    busyTabColor: boolean;
    busyTabSeconds: number;
    busyTabSecondsLowPower: number;
    /** «tipo=color» separados por comas. */
    busyTabColors: string;
    /** «principio de la orden=color» separados por `;`. */
    busyTabRules: string;
    /** Programas que solo cambian el nombre. */
    busyTabExclude: string;
    commandDoneNotice: boolean;
    commandDoneSeconds: number;
    commandDoneSecondsLowPower: number;
    /** Segundos que se ve el aviso de otra pestaña (0: hasta cerrarlo). */
    commandDoneNoticeSeconds: number;
    /** Segundos que dura la marca de «terminado» en la pestaña. */
    busyDoneMarkSeconds: number;
    /** Órdenes que recuerda el buscador del historial (0: ninguna). */
    commandHistoryMax: number;
    /** Chats de IA abiertos a la vez y archivos por pregunta. */
    agentChatMaxOpen: number;
    agentChatMaxAttachments: number;
    /** Avisar en la pestaña que se ve cuando termina otra. */
    commandDoneOtherTab: boolean;
    /** Ver juntas las pestañas en marcha al entrar en una. */
    busyTabGroup: boolean;
    busyTabUngroup: boolean;
    busyTabUngroupSeconds: number;
    /** Windows: el REPL de Python con el ancho visible, sin la reserva. */
    pythonReplVisibleWidth: boolean;
    /** Las órdenes de las acciones salen de una vez (de fábrica, poco a poco). */
    actionCommandsAtOnce: boolean;
    /** Dejar a la vista la línea tecleada de las acciones (22-11). */
    keepActionCommandLine: boolean;
    /** Poner los valores recomendados a los programas (22-11). */
    applyProgramDefaults: boolean;
    /** Ofrecer meter la clave de API cuando una IA acaba pidiéndola. */
    aiKeyOffer: boolean;
    /** El chat lateral con los agentes de IA. */
    agentChat: boolean;
    /** Modo consejero: al fallar una orden, ofrecer preguntar al agente. */
    agentChatAdvisor: boolean;
    agentChatAdvisorSend: boolean;
    /** El botón «Chat» de la barra superior. */
    showAgentChatButton: boolean;
    /** El chat manda lo hablado antes para que el agente lo recuerde. */
    agentChatRemember: boolean;
    /** Los chats se guardan en el historial (cerrar no los pierde). */
    agentChatHistory: boolean;
    /** Al abrir el chat vuelven las pestañas que estaban abiertas. */
    agentChatRestore: boolean;
    agentChatNativeSessions: boolean;
    agentChatAutoTitle: boolean;
    agentChatShowResumed: boolean;
    agentChatPinHelp: boolean;
    agentChatForgetNative: boolean;
    agentChatCleanup: boolean;
    regenerableAutoClean: boolean;
    regenerableCleanCaches: boolean;
    regenerableCleanDownloads: boolean;
    regenerableCleanDetection: boolean;
    regenerableCleanLogs: boolean;
    agentChatCleanupDays: number;
    agentChatHelpMaxDays: number;
    agentChatHelpMaxMessages: number;
    regenerableAutoCleanDays: number;
    /** Los agentes del chat pueden editar la carpeta de la pestaña (deja
     *  elegir «Aceptar ediciones» y «Aprobar automáticamente»). */
    agentChatCanEdit: boolean;
    /** Deja elegir «Acceso completo» en el chat (pide también
     *  `agentChatCanEdit`). */
    agentChatAllowBypass: boolean;
    /** Con cada pregunta del chat va, oculta, la guía corta de WTerminal para
     *  el agente. */
    agentChatGuide: boolean;
    /** Al abrir la pestaña de una IA, su guía de WTerminal. */
    agentTabGuide: boolean;
    agentGuideLanguage: 'en' | 'es' | 'auto';
    /** Las IA que lanza WTerminal pueden manejarlo con `wterminal --ctl`. */
    agentControl: boolean;
    /** Ofrecer instalar gsudo si hay NSudo y WTerminal no es administrador. */
    offerGsudo: boolean;
    /** Ofrecer el ayudante de la shell que le falta a la pestaña activa. */
    offerShellAssist: boolean;
    terminalScrollSensitivity: number;
    copyOnSelect: boolean;
    /** Las opciones del menú del clic derecho que no salen, por comas (20-12). */
    terminalMenuHidden: string;
    /** Qué hace el clic derecho en la terminal (20-12). */
    terminalRightClick: 'menu' | 'paste' | 'copyPaste';
    pasteWarning: boolean;
    pasteWarningHeld: boolean;
    closeWarning: boolean;
    restoreTabs: boolean;
    screenReader: 'auto' | 'on' | 'off';
    terminalContrast: 'off' | 'aa' | 'aaa';
    systemContrast: boolean;
    /** La letra de la interfaz: la de la terminal o la del sistema (20-12). */
    uiFontFamily: 'terminal' | 'system';
    uiDensity: 'compact' | 'comfortable';
    /** Tamaño de la interfaz en %, de 80 a 200. No escala la terminal. */
    uiScale: number;
    /** Sugerir importar el repositorio de la carpeta de la pestaña. */
    suggestRepositoryImport: boolean;
    /** Otros programas pueden abrir pestañas en la ventana abierta (11-12). */
    externalControl: boolean;
    /** Lo que llega de fuera sin decir ventana: pestaña o ventana nueva. */
    externalOpenTarget: 'tab' | 'window';
    /** Orden de «Abrir con WTerminal» de los scripts, con `{file}`. */
    associationEditor: string;
    /** `ext=orden {file}` por línea para «Ejecutar en WTerminal». */
    scriptRunCommands: string;
    /** Modo de bajo consumo (apagado de fábrica). */
    lowPowerMode: boolean;
    /** Las sondas de detección con prioridad baja (26-11). */
    probeLowPriority: boolean;
    /** Sondas a la vez; 0 es automático. */
    probeMaxParallel: number;
    /** Sugerir el modo de bajo consumo si el equipo va justo. */
    lowPowerSuggest: boolean;
    /** Ofrecer instalar la herramienta que pide una orden que no existe. */
    suggestMissingTools: boolean;
    /** Repetir la detección al terminar una instalación de la app (20-12). */
    autoDetectAfterInstall: boolean;
    /** Al abrir una pestaña de WSL, avisar si algo impide virtualizar (21-12). */
    checkWslVirtualization: boolean;
    /** Sugerir guardar un perfil portable si no hay ninguno en su carpeta. */
    offerPortableProfile: boolean;
    /** Al cambiar ajustes con un perfil ya guardado, ofrecer guardarlos (21-11). */
    offerProfileUpdate: boolean;
    /** Perfil automático con los ajustes de cada momento (16-12). */
    profileAutoSave: boolean;
    /** Qué guarda un perfil (20-12): `settings,plugins,programs,projects,library`. */
    profileParts: string;
    /** De los ajustes, qué claves guarda; vacío = todas. */
    profileSettingsKeys: string;
    githubSessionMode: 'always' | 'onExhausted' | 'never';
    /** Buscar versión nueva de WTerminal al arrancar. */
    checkUpdatesOnStartup: boolean;
    /** Pedir al gestor de paquetes las actualizaciones de programas al arrancar. */
    checkPackageUpdatesOnStartup: boolean;
    /** Orígenes de los que no avisa el aviso de actualizaciones (ids
     *  separados por comas: `choco,pip`), ni se les pregunta (23-12). */
    packageUpdateMutedSources: string;
    /** Orígenes que «Actualizar todo» se salta (23-12). */
    packageUpdateAllSkip: string;
    updateReinstall: boolean;
    /** Horas que calla «Ahora no» en los avisos de programas y proyectos. */
    packageUpdateReminderHours: number;
    /** Con menos GB libres, «Actualizar todo» pide confirmación (0: nunca). */
    lowDiskWarnGb: number;
    checkProjectUpdatesOnStartup: boolean;
    /** Si falta WebView2 (Windows). */
    webview2Missing: 'ask' | 'download' | 'never';
    defaultEnvironmentId: string;
    toolchainStoreEnabled: boolean;
    /** Categorías de la carpeta propia además de las cachés. */
    toolchainStoreDownloads: boolean;
    toolchainStoreAiModels: boolean;
    toolchainStoreTools: boolean;
    toolchainStoreReplHistory: boolean;
    toolchainStoreToolchains: boolean;
    /** Programas de WinGet en `<carpeta propia>\programas\winget\<id>` (`--location`). */
    toolchainStorePrograms: boolean;
    /** Proyectos de GitHub en `<carpeta propia>\proyectos` (si no hay otra carpeta elegida). */
    toolchainStoreProjects: boolean;
    /** Configuración de los REPL (IPython, Jupyter) en `configuracion\`, solo si aún no existía. */
    toolchainStoreConfig: boolean;
    /** Plugins de las shells (caché de starship) en `plugins\`. */
    toolchainStorePlugins: boolean;
    /** Carpeta de cada categoría, `categoría=carpeta` por línea. */
    toolchainStoreCategoryDirs: string;
    /** Entradas apagadas una a una (ids separados por comas). */
    toolchainStoreDisabled: string;
    shellAssist: boolean;
    shellAssistCmd: boolean;
    shellAssistPowershell: boolean;
    shellAssistBash: boolean;
    shellAssistZsh: boolean;
    /** Aspecto de las sugerencias: un color vacío deja el de cada herramienta. */
    shellAssistSuggestionColor: string;
    shellAssistSuggestionItalic: boolean;
    shellAssistSyntax: boolean;
    shellAssistCommandColor: string;
    shellAssistArgumentColor: string;
    shellAssistErrorColor: string;
    shellAssistListView: boolean;
    toolchainStoreDir: string;
    fileManagerId: string;
    viewportCols: number;
    viewportRows: number;
    defaultScriptEnvironmentId: string;
}

export interface TranslationCatalog {
    language: string;
    strings: Record<string, string>;
}

/** Un tema instalable (`src-tauri/src/config/skins.rs`). */
export interface Skin {
    schemaVersion: number;
    id: string;
    name: string;
    version: string;
    author: string;
    description: string;
    colors: Record<string, string>;
    ansi: string[];
    /** Recolores con nombre, opcionales. Lo que no digan sale del tema. */
    styles: SkinStyle[];
    layout: {
        toolbar: 'top' | 'bottom' | 'left' | 'right';
        tabs: 'top' | 'bottom' | 'left' | 'right';
        explorer: 'left' | 'right';
        chat: 'left' | 'right';
        buttons: 'auto' | 'icon' | 'both';
    };
    /** Qué botón va en cada sitio de su barra; las que no se nombran, como siempre. */
    bars: Partial<Record<string, BarOrder>>;
    menus: Record<string, { label: string; icon?: string; items: string[] }>;
    /** Cómo se ve cada pieza: zona, botón o `menu:<id>` (`theme-parts.json`). */
    parts: Record<string, PartStyle>;
    /** Colores de la terminal según la shell; lo que no digan, como en todas. */
    shells: Record<string, SkinShell>;
    css: string;
}

export interface SkinShell {
    colors: Record<string, string>;
    ansi?: string[];
}

export interface SkinStyle {
    id: string;
    name: string;
    colors: Record<string, string>;
    ansi?: string[];
}

export interface BarOrder {
    start: string[];
    center: string[];
    end: string[];
}

export interface PartStyle {
    content?: 'icon' | 'text' | 'both';
    icon?: string;
    label?: string;
    hidden?: boolean;
    size?: number;
    width?: number;
    font?: string;
    fontSize?: number;
    iconSize?: number;
    bold?: boolean;
    italic?: boolean;
    uppercase?: boolean;
    textAlign?: 'left' | 'center' | 'right';
    paddingX?: number;
    paddingY?: number;
    marginLeft?: number;
    marginRight?: number;
    marginTop?: number;
    marginBottom?: number;
    gap?: number;
    radius?: number;
    borderWidth?: number;
    radiusTopLeft?: number;
    radiusTopRight?: number;
    radiusBottomLeft?: number;
    radiusBottomRight?: number;
    borderTop?: number;
    borderBottom?: number;
    borderLeft?: number;
    borderRight?: number;
    borderStyle?: 'solid' | 'dashed' | 'dotted' | 'double';
    iconSide?: 'left' | 'right' | 'top' | 'bottom';
    letterSpacing?: number;
    shadow?: number;
    /** En tanto por ciento. */
    opacity?: number;
    thickness?: number;
    gradient?: string;
    iconColor?: string;
    shadowColor?: string;
    hoverBorderColor?: string;
    activeBorderColor?: string;
    color?: string;
    background?: string;
    borderColor?: string;
    hoverColor?: string;
    hoverBackground?: string;
    activeColor?: string;
    activeBackground?: string;
}

export interface SkinEntry extends Skin {
    /** De ejemplo: viene con la aplicación y no se puede retirar. */
    builtin: boolean;
}

export interface PreferencesPayload {
    preferences: Preferences;
    defaults: Preferences;
    themes: ThemePreset[];
    skins: SkinEntry[];
    fonts: FontFamily[];
    languages: LanguageOption[];
    catalog: TranslationCatalog;
}

export interface ProfileTransferResult {
    ok: boolean;
    error?: string;
    preferences?: PreferencesPayload;
    /** Lo que no se pudo guardar o restaurar entero, sin que falle todo (20-12). */
    warnings?: string[];
    /** Las partes que se guardaron o se restauraron. */
    parts?: string[];
    /** Al importar: los programas del perfil y cuáles faltan aquí. */
    programs?: ProfileProgramsOutcome;
    projects?: { ownersAdded: number; reposAdded: number; toClone: string[] };
    library?: { written: number; unchanged: number; renamed: string[]; rejected: string[] };
}

/** Los programas de un perfil al importarlo. `missing` es `null` mientras
 *  la comprobación de Dependencias no haya terminado. */
export interface ProfileProgramsOutcome {
    ids: string[];
    missing: { id: string; label: string }[] | null;
    unknown: string[];
}

/** Qué trae un perfil antes de importarlo (`profile_inspect`, 20-12). */
export interface ProfileSummary {
    schemaVersion: number;
    parts: string[];
    settings: number;
    plugins: number;
    programs: number;
    pinned: number;
    repositories: number;
    library: number;
}

/** Un perfil portable de su carpeta (`profile_status`). */
export interface ProfileEntry {
    name: string;
    path: string;
    modifiedMs: number;
    /** El perfil automático (16-12), no uno del usuario. */
    auto?: boolean;
}

/** La carpeta de los perfiles portables (`<carpeta propia>/configuracion/perfiles`),
 *  los que hay y si hay algo propio que guardar. */
export interface ProfileStatus {
    dir: string;
    profiles: ProfileEntry[];
    customized: boolean;
}

export interface PluginInfo {
    id: string;
    name: string;
    version: string;
    description: string;
    enabled: boolean;
    technologyCount: number;
    error?: string;
}

/** «Abrir con LTerminal» en el gestor de archivos de Linux: una entrada de
 *  escritorio del usuario con `MimeType=inode/directory` (17-11). */
export interface DesktopIntegrationStatus {
    supported: boolean;
    registered: boolean;
    path: string;
}

/** El sudo de Windows (11 24H2+): si existe y su modo de `sudo config`. */
export interface WindowsSudoStatus {
    available: boolean;
    mode: 'disabled' | 'forceNewWindow' | 'disableInput' | 'normal';
}

export interface WindowsIntegrationStatus {
    supported: boolean;
    contextMenuRegistered: boolean;
    protocolRegistered: boolean;
    appPathRegistered: boolean;
    nsudoAvailable: boolean;
    nsudoPath?: string;
    /** WTerminal se ejecuta como administrador. */
    elevated: boolean;
    /** Cómo se abre NSudo sin ser administrador. */
    nsudoLauncher: 'direct' | 'gsudo' | 'windows-sudo' | 'needs-admin';
    gsudoPath?: string;
    windowsSudo: 'missing' | 'disabled' | 'new-window' | 'input-disabled' | 'inline';
    /** El ejecutable lleva la marca RUNASADMIN (escudo en el icono). */
    runAsAdminFlag: boolean;
    /** Administrador, buscador, scripts y terminal predeterminada (11-12). */
    extras: ShellExtrasStatus;
}

/** Quién abre una extensión con doble clic, según Windows. */
export type AssociationOpener = 'wterminal' | 'ask' | 'console' | 'other';

/** Una extensión y lo que tiene puesto (`platform/script_associations.rs`). */
export interface ScriptAssociation {
    ext: string;
    /** El lenguaje o la herramienta. */
    name: string;
    /** El grupo de la tabla de tipos de archivo, o `custom`. */
    group: string;
    /** El programa que falta en este equipo para ejecutarla. */
    missing?: string | null;
    /** «Ejecutar en WTerminal» en su menú, y WTerminal en «Abrir con». */
    run: boolean;
    /** «Abrir con WTerminal» en el menú del archivo. */
    open: boolean;
    /** WTerminal se propone para el doble clic. */
    defaultRun: boolean;
    /** Si eso se puede cambiar aquí. */
    defaultAvailable: boolean;
    /** `.bat` y `.cmd`: su doble clic es la terminal predeterminada. */
    console: boolean;
    opener: AssociationOpener;
    /** El nombre de esa otra aplicación. */
    openerName?: string | null;
}

export type DefaultTerminalChoice =
    | 'windows'
    | 'conhost'
    | 'windows-terminal'
    | 'windows-terminal-dev'
    | 'wterminal'
    | 'other'
    | 'unsupported';

export interface DefaultTerminalStatus {
    console: string;
    terminal: string;
    choice: DefaultTerminalChoice;
    /** La parte del sistema (WinSlim) registró su servidor de traspaso para
     *  WTerminal (`HKCU\Software\WTerminal\Handoff`): solo entonces Ajustes
     *  enseña la terminal predeterminada. */
    wterminalReceives: boolean;
}

/** WTerminal como terminal predeterminada de Windows (15-12,
 *  `platform/default_terminal.rs`). */
export interface DefaultTerminalHandoff {
    /** Windows 11 22H2 o posterior. */
    supported: boolean;
    /** Están el proxy y OpenConsole junto a WTerminal. */
    available: boolean;
    missing: string[];
    /** Las consolas nuevas del usuario se abren en WTerminal. */
    enabled: boolean;
    /** También las de administrador (HKLM). */
    admin: boolean;
    elevated: boolean;
    /** Windows Terminal instalado: Windows usa su OpenConsole y su ajuste
     *  puede quitar esto. */
    windowsTerminal: boolean;
    /** El servidor registrado es de otra copia de WTerminal que existe. */
    otherCopy?: string | null;
}

export interface ShellExtrasStatus {
    /** «Abrir con WTerminal» en el menú de cualquier archivo. */
    anyFile: boolean;
    adminMenu: boolean;
    search: boolean;
    associations: ScriptAssociation[];
    defaultTerminal: DefaultTerminalStatus;
    /** La tubería de control de esta copia. */
    controlPipe?: string | null;
}

/** Una pestaña que pidió otro programa (`wterminal open`, un traspaso). */
export interface ExternalOpenEvent {
    tabId: string;
    focus: boolean;
}

export interface PathIntegrationStatus {
    supported: boolean;
    enabled: boolean;
    command: string;
    location: string | null;
    note: string;
}

/** Estado de las sugerencias y colores de cada shell (`terminal::shell_assist`). */
export interface ShellAssistComponent {
    label: string;
    /** Distro WSL en la que se comprobó; null = este sistema. */
    distro: string | null;
    /** null = no se sabe (distro sin inventario detallado). */
    installed: boolean | null;
    /** Texto para el buscador de Entorno y dependencias. */
    search: string;
}

export interface ShellAssistShell {
    shell: 'cmd' | 'powershell' | 'bash' | 'zsh';
    components: ShellAssistComponent[];
}

/** Una orden de una IA con `wterminal --ctl` (`app::agent_control`). */
export interface AgentControlRequest {
    id: number;
    /** La pestaña de la propia IA: ahí no se escribe. */
    agentTab: string | null;
    /** `internal`: una orden `:…`; `action`: una acción del catálogo. */
    kind: 'internal' | 'action';
    value: string;
    /** Pide permiso al usuario antes (acciones y `:set` que cambia). */
    confirm: boolean;
}

export interface ShellAssistStatus {
    shells: ShellAssistShell[];
}

/** Respuesta de `ai_key_offer` (`environments::ai_keys::AiKeyOffer`). */
/** Lo que impide virtualizar a WSL, visto al abrir su pestaña (21-12,
 *  `wsl_virtualization_check`). */
export interface WslVirtualizationNotice {
    /** `noHardwareSupport`: la plataforma de VM está activada (o la distro es
     *  WSL2) pero el equipo no expone virtualización por hardware.
     *  `platformDisabled`: la distro es WSL2 y la plataforma está desactivada. */
    issue: 'noHardwareSupport' | 'platformDisabled';
    distro: string;
    wslVersion: number | null;
}

export interface AiKeyOffer {
    /** La variable de entorno que lee la CLI (`GROK_API_KEY`…). */
    envVar: string;
    /** Ya había una guardada: la IA la rechazó. */
    stored: boolean;
}

/** Una clave de IA guardada (`ai_key_list`): la variable y quién la usa. */
export interface AiKeyStored {
    envVar: string;
    envIds: string[];
}

/** Un agente del chat lateral (`environments::agent_chat::ChatAgent`). */
export interface AgentChatAgent {
    id: string;
    label: string;
    /** Retoma su propia sesión (Claude Code y Codex, 24-11). */
    nativeSessions?: boolean;
    /** Se le puede preguntar desde el chat; si no, `unavailable` dice por qué
     *  (`args-only`, `edits-files`, `needs-permissions`, `no-one-shot`). */
    chat: boolean;
    unavailable: string | null;
    /** Se le puede elegir modelo; `models` son los alias que se sugieren. */
    modelChoice: boolean;
    models: string[];
    /** Niveles de intensidad que admite (vacío: no tiene). */
    efforts: string[];
    /** Modos de permisos que admite, en orden; el primero solo lee (vacío:
     *  solo contesta texto). `plan`, `manual`, `acceptEdits`, `auto`,
     *  `bypass`. */
    modes: string[];
    /** Tiene modo rápido (Claude Code y Codex). */
    fast: boolean;
}

/** Qué ofrecer tras un fallo (`agent_chat::FailureHelp`). */
export interface AgentChatFailureHelp {
    apiKey: AiKeyOffer | null;
    /** `login` (iniciar sesión) o `setup` (su primera configuración). */
    openTab: 'login' | 'setup' | null;
    pythonModule: boolean;
}

/** Los modelos de un agente (`agent_chat::ChatModels`). */
export interface AgentChatModels {
    /** El que usa si no se elige ninguno, leído de su configuración. */
    defaultModel: string | null;
    source: string | null;
    models: string[];
    /** La intensidad que admite cada modelo, si el agente lo dice (Codex). */
    efforts: Record<string, string[]>;
    /** Los modelos con modo rápido, si el agente lo dice por modelo (Codex);
     *  `null`: no lo dice. */
    fast: string[] | null;
    /** Se ofrece «Otro…» para escribir uno a mano: solo si la lista puede
     *  estar incompleta (Copilot, Crush, mods, ShellGPT o una lista vacía). */
    custom: boolean;
}

/** Un adjunto de texto leído para el chat (`agent_chat_read_attachment`). */
export interface AgentChatAttachment {
    name: string;
    bytes: number;
    text: string;
    truncated: boolean;
}

/** Respuesta de `ai_key_save`. */
export interface AiKeySaveResult {
    ok: boolean;
    /** `empty`, `too-long`, `invalid-characters`, `unknown-ai`, `unsupported` o `store`. */
    error?: string | null;
}

/** Respuesta de `terminal_open_link` (`terminal::links::LinkOpenResult`). */
export interface TerminalLinkResult {
    ok: boolean;
    /** `browser`, `directory` (carpeta abierta) o `reveal` (archivo mostrado en su carpeta). */
    action?: 'browser' | 'directory' | 'reveal';
    /** Código del rechazo (`scheme`, `credentials`, `not-found`…), `disabled` u `open-failed`. */
    error?: string;
    /** En E2E se registra la petición en vez de abrirla. */
    simulated: boolean;
}

/** Una caché que WTerminal centraliza (`config::toolchain_store`). */
/** Para qué sirve una carpeta y si se puede borrar
 *  (`config::toolchain_store::LocationInfo`). */
export interface StorageLocationInfo {
    purpose: string;
    deletion: string;
    safety: 'safe' | 'regenerates' | 'caution' | 'keep';
}

export interface ToolchainStoreCache {
    id: string;
    name: string;
    variable: string;
    path: string;
    bytes: number;
    /** `false` si no se midió (toolchain en su sitio de siempre). */
    measured?: boolean;
    /** `true` si la medición no terminó a tiempo (carpeta grande): sale en la próxima apertura. */
    measuring?: boolean;
    /** El usuario ya define la variable: se usa su carpeta, no la propia. */
    userDefined: boolean;
    /** Dónde está lo medido: la carpeta propia, la variable del usuario o la
     *  ubicación de siempre de la herramienta (sin centralizar). */
    location: 'own' | 'user' | 'system';
    /** Categoría de la carpeta propia (ver `toolchain_store::Category`). */
    category: ToolchainStoreCategory;
    /** La categoría está activa y se aplica a las terminales nuevas. */
    active: boolean;
    info: StorageLocationInfo;
}

export type ToolchainStoreCategory = 'caches' | 'downloads' | 'aiModels' | 'tools' | 'replHistory' | 'toolchains' | 'programs' | 'projects' | 'config' | 'plugins';

/** Cómo se trae algo ya instalado a la carpeta propia (`store_adopt`). */
export type StoreAdoptMethod = 'variable' | 'junction' | 'profile';

/** En qué punto está cada elemento de «Traer lo ya instalado». */
/** `confirming`: «Confirmar» se quedó a medias; ya no se puede deshacer. */
export type StoreAdoptState = 'available' | 'blocked' | 'copying' | 'done' | 'confirming' | 'confirmed' | 'failed';

export interface StoreAdoptItem {
    id: string;
    label: string;
    category: ToolchainStoreCategory;
    source: string;
    destination: string;
    bytes: number;
    method: StoreAdoptMethod;
    state: StoreAdoptState;
    /** Bytes copiados mientras `state` es `copying`. */
    copiedBytes: number;
    /** Hace falta elevar (programas en Program Files). */
    needsAdmin: boolean;
    /** Por qué no se puede traer, o qué falló. */
    reason?: string | null;
}

/** El archivo de «Exportar la lista» (`wterminal-store-v1`). */
export interface StoreImportResult {
    ok: boolean;
    error?: string | null;
    /** Acciones del catálogo de la lista que aquí faltan, para instalarlas. */
    missing: { id: string; label: string }[];
    /** Ids de la lista que este catálogo no conoce (otro sistema u otra versión). */
    unknown: string[];
}

/** Carpeta de WTerminal (`app`) o de otra herramienta (`external`); solo se
 *  mide y se explica. */
export interface ToolchainStoreLocation {
    id: string;
    label: string;
    path: string;
    bytes: number;
    group: 'app' | 'external';
    info: StorageLocationInfo;
}

export interface ToolchainStoreStatus {
    enabled: boolean;
    root: string;
    defaultRoot: string;
    caches: ToolchainStoreCache[];
    cacheBytes: number;
}

export interface InternalCommand {
    action: 'config' | 'reload' | 'repl' | 'shell' | 'alias' | 'help' | 'banner' | 'quickActions' | 'ltools' | 'panel' | 'style' | 'theme' | 'font' | 'language' | 'terminal' | 'set' | 'chat' | 'chatPin' | 'panes' | 'uiScale' | 'keys' | 'defaultTerminal' | 'openDirectory' | 'darkeiser003' | 'christianlg97';
    argument?: string;
}

export interface AppInfo {
    /** Hilos de CPU y memoria total (GB), para sugerir el modo de bajo consumo. */
    cpuThreads?: number;
    memoryGb?: number | null;
    /** Gestores de archivos de este equipo, para `fileManagerId`. */
    fileManagers?: InstalledManager[];
    /** NSudo está instalado y esta copia no puede abrirlo: se ofrece gsudo. */
    nsudoNeedsGsudo?: boolean;
    /** Corren las pruebas E2E: no salen los avisos que ofrecen instalar. */
    e2eTesting?: boolean;
    /** La E2E del primer arranque: la guía sale sola como en uno real. */
    e2eFirstSteps?: boolean;
    /** Copia sin instalar que aún no ha preguntado qué hacer con Windows: lo que
     *  la guía ofrece marcado. */
    windowsChoices?: { path: boolean; defaultTerminal: boolean } | null;
    /** Solo en E2E: cada guardado de preferencias espera esto antes de
     *  mandarse (un guardado en vuelo al reabrir Ajustes). */
    e2eSettingsSaveDelayMs?: number;
    /** Se pueden guardar claves de API de las IA (DPAPI en Windows, el
     *  llavero con `secret-tool` en Linux). */
    aiKeysSupported?: boolean;
    name: string;
    slug: string;
    version: string;
    platform: string;
    /** Créditos definidos en el catálogo de distribución, no en el código. */
    developers: string[];
    /** Perfiles oficiales del catálogo: dueños del proyecto. */
    owners: string[];
    /** Creadores y responsables de la dirección del proyecto. */
    projectLeads: string[];
    collaborators: { login: string; role: string }[];
    /** Dónde vive `settings.json`. */
    settingsPath: string;
    /** Si la ventana actual usa un token elevado. */
    processElevated: boolean;
}

// ---- Panel de scripts ----

/** Cómo se ejecuta (o se abre) un archivo. No es lo mismo que su extensión: un
 *  archivo sin extensión con shebang `#!/bin/bash` es `shell`. */
export type ScriptType =
    | 'powershell' | 'batch' | 'shell' | 'fish' | 'python' | 'node'
    | 'vbscript' | 'ruby' | 'php' | 'perl' | 'lua' | 'rscript' | 'groovy'
    | 'java' | 'runner' | 'program' | 'database' | 'registry' | 'linuxpackage'
    | 'html' | 'image' | 'audio' | 'video';

export interface ScriptEntry {
    name: string;
    ext: string;
    type: ScriptType;
    /** La casilla de «Tipos de archivo» a la que pertenece (`FileType.id`). */
    category: string;
    interpreter?: string;
    /** Se lanza en la terminal. */
    runnable: boolean;
    /** Se abre con la aplicación del sistema; hay archivos que hacen las dos
     *  cosas. */
    openable: boolean;
    path: string;
    /** Subcarpeta relativa a la raíz escaneada, para agrupar por carpetas en
     *  vez de volcar una lista plana enorme. */
    relDir: string;
    source: string;
    /** Aviso para los scripts sensibles conocidos. */
    hint?: string;
}

/** Una casilla de «Tipos de archivo». Salen todas del backend, de la misma
 *  tabla que la integración con Windows y `wterminal run`. */
export interface FileType {
    id: string;
    label: string;
    extensions: string[];
    /** Marcada de fábrica. */
    default: boolean;
}

export interface FileGroup {
    id: string;
    label: string;
    types: FileType[];
}

/** Por qué se paró un escaneo antes de terminar. */
export type ScanStopReason = 'directories' | 'time' | 'results';

export interface ScanInfo {
    depth: number;
    visitedDirectories: number;
    /** Carpetas que no se pudieron leer (permisos, unidad desconectada). */
    skippedDirectories: number;
    stopReason?: ScanStopReason;
}

export interface ScriptsPanel {
    /** `library` (la carpeta de scripts) o `here` (la de la pestaña). */
    mode: 'library' | 'here';
    dir: string;
    scripts: ScriptEntry[];
    filters: FileGroup[];
    /** Solo en modo «Aquí»: hasta dónde se ha bajado. */
    depth?: number;
    minDepth: number;
    maxDepth: number;
    scan?: ScanInfo;
    error?: string;
    /** Los anclados, con su carpeta y su tipo. En Ruta actual permiten marcar
     *  las estrellas; la sección completa solo se muestra en Favoritos. */
    pinned: ScriptEntry[];
}

/** Resultado de una acción de panel que escribe en la terminal o toca un
 *  archivo. `suggestion` aparece cuando el sistema no supo abrir algo. */
export interface ActionResult {
    ok: boolean;
    error?: string;
    suggestion?: ViewerSuggestion;
    command?: string;
    tabId?: string;
}

/** Qué visor haría falta instalar para abrir un tipo de archivo. `actionId` es
 *  una acción real del panel de dependencias. */
export interface ViewerSuggestion {
    category: string;
    categoryLabel: string;
    app: string;
    actionId: string;
}

// ---- Explorador de archivos ----

export interface ExplorerEntry {
    name: string;
    path: string;
    kind: 'directory' | 'file';
    /** Es un enlace simbólico: al entrar se puede acabar en otra parte. */
    link: boolean;
    hidden: boolean;
    size: number;
    /** Milisegundos desde la época. */
    modified: number;
}

export interface Listing {
    ok: boolean;
    dir: string;
    parent?: string;
    entries: ExplorerEntry[];
    /** La carpeta tiene más entradas de las que caben. */
    truncated: boolean;
    error?: string;
}

export interface FsResult {
    ok: boolean;
    path?: string;
    name?: string;
    /** Al pegar, el nombre cambió para no pisar nada. */
    renamed?: boolean;
    error?: string;
}

export interface InstalledManager {
    id: string;
    app: string;
    cmd: string;
}

export interface InstallableManager {
    id: string;
    app: string;
    actionId: string;
}

export interface ManagerChoices {
    installed: InstalledManager[];
    installable: InstallableManager[];
}

export interface OpenDirectoryResult {
    ok: boolean;
    error?: string;
    /** Con qué gestores se puede abrir, cuando el sistema no supo hacerlo. */
    choices?: ManagerChoices;
}

// ---- Panel de Proyectos ----

export interface Repository {
    owner: string;
    name: string;
    fullName: string;
    description: string;
    language: string;
    stars: number;
    forks: number;
    archived: boolean;
    fork: boolean;
    updatedAt: string;
    htmlUrl: string;
    cloneUrl: string;
}

export interface PublicRepository extends Repository {
    /** Está clonado en la carpeta de proyectos. */
    local: boolean;
    /** La carpeta de destino existe pero no es un repositorio: clonar ahí
     *  fallaría, y el panel lo avisa en vez de ofrecer un comando condenado. */
    localConflict: boolean;
    localPath: string;
    /** Pertenece al catálogo de fábrica. */
    official: boolean;
    /** Lo ha anclado el usuario (solo en el resultado de una búsqueda). */
    pinned?: boolean;
}

export interface Profile {
    login: string;
    name: string;
    bio: string;
    /** `User` u `Organization`. */
    type: string;
    publicRepos: number;
    followers: number;
    htmlUrl: string;
}

export interface PublicProfile extends Profile {
    pinned: boolean;
    official: boolean;
    developer: boolean;
    projectLead: boolean;
    /** No se puede desanclar: viene fijo con el catálogo. */
    locked: boolean;
}

export interface ProjectOwner {
    login: string;
    official: boolean;
    developer: boolean;
    projectLead: boolean;
    locked: boolean;
}

export interface ProjectsState {
    brand: string;
    projectsFolder: string;
    owners: ProjectOwner[];
    repositories: PublicRepository[];
}

/** Un repositorio que YA está clonado en el disco. Se descubre recorriendo la
 *  carpeta de proyectos, sin consultar a GitHub: la sección funciona sin red. */
export interface LocalRepository {
    owner: string;
    name: string;
    fullName: string;
    path: string;
    /** Milisegundos desde la época de la última modificación. */
    modified: number;
    /** Importado desde fuera de la carpeta de proyectos. */
    imported?: boolean;
}

/** «Mi GitHub» → una issue o pull request abierta en detalle. */
export interface GhComment { author: string; body: string; createdAt: string }
export interface GhPullFile { path: string; additions: number; deletions: number }
export interface GhItemView {
    body: string;
    state: string;
    labels: string[];
    comments: GhComment[];
    files: GhPullFile[];
    draft: boolean;
    reviewDecision: string;
}
export type GhItemKind = 'issue' | 'pr';

/** «Mi GitHub» → Código. */
export interface GhBranch { name: string; sha: string; protected: boolean }
export interface GhTag { name: string; sha: string }
export interface GhCommit { sha: string; message: string; author: string; date: string; url: string }
export interface GhChangedFile { filename: string; status: string; additions: number; deletions: number; patch: string | null }
export interface GhEntry { name: string; path: string; kind: 'file' | 'dir' | 'symlink' | 'submodule'; size: number }
export type GhContents =
    | { type: 'dir'; entries: GhEntry[] }
    | { type: 'file'; path: string; size: number; text: string | null; truncated: boolean };

/** Repositorio git encontrado en la carpeta de una pestaña y que se puede importar. */
export interface ImportableRepository {
    fullName: string;
    path: string;
}

/** Lo que queda del límite de consultas públicas de GitHub. */
export interface RateLimit {
    remaining: number | null;
    resetAt: string | null;
    /** La consulta se hizo con la sesión de `gh` (5.000/h). */
    viaSession?: boolean;
}

export interface LookupResult {
    ok: boolean;
    error?: string;
    target?: 'owner' | 'repo';
    profile?: PublicProfile;
    repositories: PublicRepository[];
    rateLimit?: RateLimit;
}

export interface ReleaseAsset {
    name: string;
    downloadUrl: string;
    size: number;
    downloads: number;
    /** Con qué herramienta se desempaqueta, o ausente si no hay nada que
     *  extraer (un .exe, un .AppImage, un binario suelto). */
    archive?: string;
}

export interface Release {
    tag: string;
    name: string;
    publishedAt: string;
    htmlUrl: string;
    prerelease: boolean;
    /** El código fuente siempre está disponible aunque no haya adjuntos. */
    sourceZip: string;
    assets: ReleaseAsset[];
}

export interface ReleaseResult {
    ok: boolean;
    error?: string;
    /** Ausente con `ok: true` = el repositorio no tiene releases publicadas,
     *  que no es un error. */
    release?: Release;
    rateLimit?: RateLimit;
}

export interface DownloadResult {
    ok: boolean;
    error?: string;
    path?: string;
    bytes: number;
    /** Se ha escrito el comando de desempaquetado en una terminal. */
    extracted: boolean;
    tabId?: string;
    created: boolean;
}

export interface PinResult {
    ok: boolean;
    error?: string;
    state?: ProjectsState;
}

/** «Mi GitHub»: la sesión de GitHub CLI (`gh`). WTerminal no guarda tokens. */
export interface GhStatus {
    installed: boolean;
    path?: string | null;
    version?: string | null;
    loggedIn: boolean;
    account?: string | null;
    /** Un fallo que no es «sin sesión» (red, versión rara de `gh`…). */
    error?: string | null;
}

/** Un repositorio de la cuenta de `gh`, con su estado en el disco. */
export interface OwnRepository extends PublicRepository {
    private: boolean;
}

export interface GhResult {
    ok: boolean;
    message: string;
    url?: string | null;
    /** Falta el permiso `delete_repo`: el panel ofrece pedirlo. */
    needsDeleteScope: boolean;
    /** Faltan los permisos de administración (claves, webhooks, workflows). */
    needsAdminScope?: boolean;
}

export type GhRepositoryChange = 'make-public' | 'make-private' | 'archive' | 'unarchive';

/** «Mi GitHub» ampliado (`projects/gh_manage.rs`, `projects/git_local.rs`). */
export interface GhRepoDetails {
    description: string;
    homepage: string;
    topics: string[];
    defaultBranch: string;
    issues: boolean;
    wiki: boolean;
}

export interface GhRepoEdit extends GhRepoDetails {
    /** Los temas que tenía al abrir el formulario. */
    currentTopics: string[];
}

export interface GhRelease {
    tag: string;
    name: string;
    draft: boolean;
    prerelease: boolean;
    latest: boolean;
    publishedAt: string;
}

export interface GhAsset {
    name: string;
    size: number;
    downloads: number;
}

export interface GhReleaseDraft {
    tag: string;
    title: string;
    notes: string;
    generateNotes: boolean;
    draft: boolean;
    prerelease: boolean;
    target: string;
    files: string[];
}

export interface GhPull {
    number: number;
    title: string;
    head: string;
    base: string;
    draft: boolean;
    url: string;
}

export interface GhIssue {
    number: number;
    title: string;
    url: string;
}

export interface GhRun {
    id: number;
    title: string;
    workflow: string;
    branch: string;
    status: string;
    conclusion: string;
    createdAt: string;
    url: string;
}

export type GhMergeMethod = 'merge' | 'squash' | 'rebase';

export interface LocalGitStatus {
    branch: string;
    upstream: string | null;
    ahead: number;
    behind: number;
    files: { code: string; path: string }[];
    truncated: boolean;
    branches: string[];
}

export type GitBranchAction = 'create' | 'switch' | 'delete';
export type GitTerminalAction = 'push' | 'pull' | 'publish';
export type GhTerminalAction = 'login' | 'logout' | 'grant-delete' | 'grant-admin';

/** Áreas de «Gestionar…» que van por `gh_admin.rs`. */
export type GhAdminArea =
    | 'artifacts' | 'workflows' | 'secrets' | 'variables' | 'environments'
    | 'collaborators' | 'hooks' | 'deployKeys' | 'pages' | 'protection'
    | 'dependabot' | 'codeScanning' | 'secretScanning' | 'community'
    | 'account' | 'sshKeys' | 'gpgKeys';

export interface GhAdminRow {
    id: string;
    title: string;
    detail: string;
    state: string;
    url?: string | null;
}

export interface GhAdminList {
    rows: GhAdminRow[];
    /** Por qué no hay lista (Pages sin activar, rama sin proteger, alertas apagadas). */
    note?: string | null;
    needsAdminScope: boolean;
}

/** Cambios de `gh_admin.rs`; el backend valida cada campo. */
export type GhAdminAction =
    | { kind: 'artifactDelete'; id: number }
    | { kind: 'artifactDownload'; runId: number; name: string; dir: string }
    | { kind: 'workflowRun'; workflow: number; gitRef: string; inputs: [string, string][] }
    | { kind: 'workflowEnable'; workflow: number; enable: boolean }
    | { kind: 'secretSet'; name: string; value: string }
    | { kind: 'secretDelete'; name: string }
    | { kind: 'variableSet'; name: string; value: string }
    | { kind: 'variableDelete'; name: string }
    | { kind: 'collaboratorAdd'; login: string; permission: string }
    | { kind: 'collaboratorRemove'; login: string }
    | { kind: 'hookCreate'; url: string }
    | { kind: 'hookPing'; id: number }
    | { kind: 'hookDelete'; id: number }
    | { kind: 'deployKeyAdd'; title: string; key: string; readOnly: boolean }
    | { kind: 'deployKeyDelete'; id: number }
    | { kind: 'pagesEnable'; branch: string; path: string }
    | { kind: 'pagesDisable' }
    /** `reviews`: aprobaciones de cada pull request (0 a 6), o `null` si la rama
     *  no exige pull request. El backend lee antes la protección que hay y
     *  conserva lo que el panel no gestiona. */
    | { kind: 'protectionSet'; branch: string; reviews: number | null; enforceAdmins: boolean; linearHistory: boolean }
    | { kind: 'protectionRemove'; branch: string }
    | { kind: 'vulnerabilityAlerts'; enable: boolean }
    | { kind: 'sshKeyAdd'; title: string; key: string }
    | { kind: 'sshKeyDelete'; id: number };

export interface GitRunResult {
    ok: boolean;
    error?: string;
    /** Qué herramienta habría que instalar para que esto funcionara. */
    suggestion?: ToolSuggestion;
    action?: 'clone' | 'pull' | GhTerminalAction | GitTerminalAction;
    localPath?: string;
    tabId?: string;
    created: boolean;
}

// ---- Panel de entorno y dependencias ----

/** Una acción del panel. `command` viaja solo para poder enseñarlo: lo que se
 *  ejecuta se pide por `id`, y el backend usa el comando que él generó. */
export interface InstallAction {
    id: string;
    label: string;
    shortLabel: string | null;
    command: string;
    /** Necesita administrador (capacidades de Windows, WSL…): la tarjeta lo
     *  marca y WTerminal la eleva con gsudo o el sudo de Windows (21-11). */
    admin: boolean;
    /** Apartado de primer nivel, en español; `groupKey` es su traducción. */
    group: string;
    groupKey: string | null;
    /** Plegable de segundo nivel: todas las acciones de una herramienta. */
    subgroup: string | null;
    /** Descripción breve del programa que encabeza el plegable. */
    subgroupDescription: string | null;
    /** Nombre concreto del framework dentro del ecosistema padre. */
    subgroupItem: string | null;
    /** Para qué sirve el programa; separado de requisitos y origen. */
    description: string | null;
    verb: string | null;
    /** Clave del verbo en el catálogo (`verb.install`): vale en cualquier idioma. */
    verbKey: string | null;
    /** Cierre específico para acciones que no son una instalación. */
    done: string | null;
    hint: string | null;
    /** `powershell` si el comando necesita esa shell; el backend lo adapta a la
     *  de la pestaña antes de escribirlo. */
    shell: string | null;
    checkCmd: string | null;
    requiresCmd: string | null;
    /** Si la herramienta está instalada, para poner lo instalado arriba. `null`
     *  cuando la acción no dice nada del estado (actualizar todo con winget). */
    installed: boolean | null;
    /** La sonda no concluyó (por ejemplo, timeout). No se debe tratar como
     * "no instalada" ni permitir una instalación duplicada. */
    detectionStatus: 'unknown' | null;
}

export interface InstallList {
    actions: InstallAction[];
    /** El backend solo marca completo cuando terminó la pasada global. */
    complete?: boolean;
}

export interface InstallRunResult {
    ok: boolean;
    error?: string;
    actionId?: string;
    /** Dónde se escribió el comando, que puede no ser la pestaña que lo pidió:
     *  desde un REPL se busca o se abre una shell de verdad. */
    tabId?: string;
    created: boolean;
    /** La acción necesita administrador y no hay gsudo ni sudo de Windows en
     *  línea con que pedirlo: la app ofrece instalar gsudo o reiniciarse. */
    needsAdmin?: boolean;
    /** Se lanzó con gsudo o con el sudo de Windows: Windows pide permiso (UAC). */
    elevated?: boolean;
    /** De la cola (`install_queue.rs`): ya estaba, o hasta reiniciar no se puede. */
    already?: boolean;
    needsRestart?: boolean;
}

/** Acción declarativa publicada por LTools. `args` es argv, nunca una cadena
 * que LTerminal deba dividir o interpretar como shell. */
export interface LToolsAction {
    id: string;
    actionKey: string;
    scope: string;
    operation: string;
    label: string;
    shortLabel: string | null;
    group: string;
    description: string;
    command: string;
    executable: string;
    args: string[];
    aliases: string[];
    shell: string;
    workingDirectory: string;
    terminal: boolean;
    interactive: boolean;
    requiresAdmin: boolean;
    confirmation: string;
    safe: boolean;
    supports: string[];
    target: string;
    targetPolicy: string;
    mutating: boolean;
    profile: string;
    requirementsAvailable: boolean;
    /** Preferencia opcional del catálogo para proponer este botón. */
    quick: boolean;
}

export interface LToolsActionList {
    available: boolean;
    executable?: string;
    version?: string;
    actions: LToolsAction[];
    error?: string;
}

// ---- Actualización de la propia aplicación ----

export interface UpdateStatus {
    currentVersion: string;
    /** La última publicada, si se llegó a consultar. */
    latestVersion?: string;
    available: boolean;
    /** `false` en una compilación de desarrollo, que no se actualiza sola. */
    canSelfUpdate: boolean;
    /** Dónde está instalada, que es donde va a aterrizar la actualización. */
    installPath?: string;
    error?: string;
}

/** Actualizaciones detectadas por el gestor nativo; solo informa, no instala. */
/** Lo pendiente en un origen de programas (WinGet, Chocolatey, AUR…). */
export interface PackageUpdateSource {
    id: string;
    label: string;
    count: number;
    /** Acción de «Actualizaciones» que lo actualiza (desde el 23-12 todos
     *  la tienen, pip incluido). */
    actionId?: string;
}

/** Un origen de programas de este equipo, para elegir de cuáles avisar. */
export interface PackageUpdateSourceInfo {
    id: string;
    label: string;
}

export interface PackageUpdateStatus {
    available: boolean;
    /** Firma de los orígenes pendientes (`winget,choco`): «Ahora no» la
     *  recuerda y el aviso vuelve si cambia. */
    manager?: string;
    sources?: PackageUpdateSource[];
    /** «Actualizar todo (todos los orígenes)». */
    allActionId?: string;
}

/** Release nueva de un proyecto cuya release ya está descargada (21-12). */
export interface ProjectReleaseUpdate {
    fullName: string;
    currentTag: string;
    latestTag: string;
    htmlUrl: string;
    /** Los adjuntos que corresponden a lo ya descargado; vacío si no se pudo
     *  emparejar ninguno. */
    assets: string[];
}

/** Repositorio clonado con commits nuevos en su rama remota. */
export interface ProjectCloneUpdate {
    fullName: string;
    branch: string;
}

export interface ProjectUpdates {
    available: boolean;
    releases: ProjectReleaseUpdate[];
    clones: ProjectCloneUpdate[];
    /** Lo pendiente en una línea: «Ahora no» la recuerda 24 h. */
    signature: string;
}

export interface UpdateProgress {
    stage: 'download' | 'extract' | 'complete';
    bytes: number;
    total?: number;
    percent?: number;
}

export interface UpdateResult {
    ok: boolean;
    error?: string;
    version?: string;
}

// ---- Cargas de los eventos que emite el backend ----

export interface DataEvent {
    tabId: string;
    data: string;
}

/** Geometría solicitada por una acción de panel antes de escribir su comando. */
export interface CommandResizeEvent {
    tabId: string;
    cols: number;
    rows: number;
    reason?: string;
}

export interface ExitEvent {
    tabId: string;
    code: number | null;
}

export interface ClearEvent {
    tabId: string;
    newSession: boolean;
}

export interface TabClosedEvent {
    tabId: string;
    activeTabId: string | null;
    /** Con qué volver a abrirla; nada si no se puede repetir. */
    closed: SavedTab | null;
}

/** Lo que se recuerda de una pestaña (`terminal/saved_tabs.rs`). */
export interface SavedTab {
    envId: string | null;
    cwd: string | null;
    name: string | null;
    color: string | null;
}

/** Sin `id`, una recuperada que espera a que se detecte su entorno. */
export interface ShownTab extends Partial<SavedTab> {
    id: string | null;
    split: boolean;
    active: boolean;
}

/** Las pestañas de la última vez, con la que ya abrió el arranque. */
export interface RestoringTabs {
    tabs: SavedTab[];
    panes: number[];
    active: number;
    openedId: string;
    opened: number;
    /** Lleva la shell de fábrica hasta que se detecte su entorno. */
    standIn: boolean;
}

/** La shell dijo que no conoce un comando de una herramienta que la app sabe
 *  instalar. `actionId` es la acción del panel de dependencias, o null si en
 *  este sistema no hay instalación automática. */
export interface ToolSuggestion {
    tool: string;
    label: string;
    actionId: string | null;
}

export interface CommandNotFoundEvent {
    tabId: string;
    suggestion: ToolSuggestion;
}

export interface EnvChangedEvent {
    tabId: string;
    id: string;
    label: string;
}

/** La shell ha revelado un directorio de trabajo nuevo en su prompt. */
export interface CwdChangedEvent {
    tabId: string;
    cwd: string;
}

/** Un ajuste de un programa de la terminal (`config/programs.rs`, 22-11). */
export interface ProgramSetting {
    id: string;
    label: string;
    description: string;
    kind: 'toggle' | 'text' | 'choice' | 'number';
    /** Lo guardado ahora; vacío = el del programa, sin tocar. */
    value: string;
    defaultValue: string;
    options: { value: string; label: string }[];
    /** Mínimo y máximo de un número. */
    range?: [number, number];
}

export interface ProgramSection {
    id: string;
    name: string;
    available: boolean;
    /** Dónde se guarda: archivo, clave del registro u orden. */
    source: string;
    note: string | null;
    canUndo: boolean;
    settings: ProgramSetting[];
}
