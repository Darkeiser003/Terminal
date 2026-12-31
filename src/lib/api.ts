// Puente con el backend. Ocupa el sitio que tenía `electron/preload.js`: el
// resto del frontend no llama nunca a `invoke` ni a `listen` directamente, sino
// a las funciones de aquí, que son las únicas que conocen los nombres de los
// comandos y la forma de sus cargas.
//
// La mayoría de llamadas llevan un `tabId`: cada pestaña tiene su propio pty en
// el backend, y hay que decirle a cuál se refiere cada una.

import { invoke as tauriInvoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { readText, writeText } from '@tauri-apps/plugin-clipboard-manager';
import { messageTranslator, translateMessages } from './localization';
import { openPath } from '@tauri-apps/plugin-opener';
import { open, save } from '@tauri-apps/plugin-dialog';

import type { AgentChatSummary, ChatSession, NativeSession, StoredChat } from './agent-chat-history';
import type {
    ProgramSection,
    ActionResult,
    AgentControlRequest,
    GhAdminAction,
    GhAdminArea,
    GhAdminList,
    ImportableRepository,
    GhBranch,
    GhItemView,
    GhItemKind,
    GhTag,
    GhCommit,
    GhChangedFile,
    GhContents,
    AppInfo,
    GhAsset,
    GhIssue,
    GhMergeMethod,
    GhPull,
    GhRelease,
    GhReleaseDraft,
    GhRepoDetails,
    GhRepoEdit,
    GhRepositoryChange,
    GhResult,
    GhRun,
    GhStatus,
    GhTerminalAction,
    GitBranchAction,
    GitTerminalAction,
    LocalGitStatus,
    OwnRepository,
    CommandNotFoundEvent,
    CommandResizeEvent,
    CwdChangedEvent,
    DataEvent,
    DownloadResult,
    EnvChangedEvent,
    EnvironmentList,
    ExitEvent,
    FsResult,
    GitRunResult,
    InstallList,
    InstallRunResult,
    LToolsActionList,
    InternalCommand,
    Inventory,
    Listing,
    LocalRepository,
    LookupResult,
    OpenDirectoryResult,
    PinResult,
    PackageUpdateStatus,
    PackageUpdateSourceInfo,
    ProjectUpdates,
    PathIntegrationStatus,
    ToolchainStoreLocation,
    ToolchainStoreStatus,
    StoreAdoptItem,
    StoreImportResult,
    ShellAssistStatus,
    PreferencesPayload,
    Skin,
    SkinEntry,
    Preferences,
    ProfileProgramsOutcome,
    ProfileStatus,
    ProfileSummary,
    ProfileTransferResult,
    DesktopIntegrationStatus,
    PluginInfo,
    WindowsIntegrationStatus,
    WindowsSudoStatus,
    DefaultTerminalHandoff,
    ExternalOpenEvent,
    ProjectsState,
    ReleaseResult,
    ScriptEntry,
    ScriptsPanel,
    SemanticZoneEvent,
    TabClosedEvent,
    ShownTab,
    RestoringTabs,
    ClearEvent,
    TabList,
    TabSummary,
    TerminalLinkResult,
    AiKeyOffer,
    WslVirtualizationNotice,
    AiKeySaveResult,
    AgentChatAgent, AgentChatAttachment, AgentChatFailureHelp, AgentChatModels,
    AiKeyStored,
    UpdateResult,
    UpdateProgress,
    UpdateStatus
} from './types';

type InvokeArgs = Record<string, unknown>;

const HIGH_FREQUENCY_COMMANDS = new Set([
    'pty_input',
    'pty_resize',
    'internal_command_parse',
]);

// `invoke` es asíncrono y varias pulsaciones pueden llegar al runtime nativo
// al mismo tiempo cuando se escribe rápido. El PTY, en cambio, necesita
// recibirlas en el orden exacto en que xterm las produjo; especialmente un
// espacio no debe adelantarse o quedarse detrás de la siguiente letra.
const inputQueues = new Map<string, Promise<void>>();
// Una pestaña conserva su id cuando cambia de entorno. Las pulsaciones que ya
// estaban en vuelo no deben acabar en la shell nueva; el contador invalida esas
// promesas sin intentar cancelar una llamada IPC que ya esté dentro de Tauri.
const inputEpochs = new Map<string, number>();

/** Registra una métrica sin volver a instrumentar la propia llamada de log. */
export const recordPerformance = (payload: Record<string, unknown>) =>
    tauriInvoke<void>('log_frontend_performance', { payload }).catch(() => {
        // Las métricas nunca deben bloquear ni romper una interacción.
    });

/** Llamadas IPC en vuelo (comando y momento de inicio). Un comando que no
 * vuelve no deja rastro en el log, porque la métrica se escribe al terminar;
 * esta lista permite ver desde las herramientas de desarrollo o el E2E
 * (`window.__wtPendingIpc()`) qué llamadas siguen esperando. */
const pendingIpc = new Map<number, { command: string; startedAt: number }>();
let nextIpcId = 0;

export function pendingIpcCalls(): { command: string; ageMs: number }[] {
    const now = Date.now();
    return [...pendingIpc.values()].map(({ command, startedAt }) => ({ command, ageMs: now - startedAt }));
}

if (typeof window !== 'undefined') {
    (window as unknown as { __wtPendingIpc?: typeof pendingIpcCalls }).__wtPendingIpc = pendingIpcCalls;
}

let messageLanguage = 'es';
let toEnglish: ((text: string) => string) | null = null;
/** Las frases se cargan aparte: una respuesta que llega antes las espera. */
let phrasesReady: Promise<void> = Promise.resolve();

/** El idioma de los mensajes que redacta Rust. Hay español e inglés: los demás
 * idiomas leen el inglés, como en Entorno y dependencias. */
export function setMessageLanguage(language: string): void {
    messageLanguage = language;
    if (language === 'es' || toEnglish) return;
    phrasesReady = import('../../src-tauri/locales/messages/en.json')
        .then((phrases) => { toEnglish = messageTranslator(phrases.default); })
        .catch((cause) => console.error('[api] mensajes sin traducir', cause));
}

const localized = <T>(value: T, field?: string): T =>
    (messageLanguage === 'es' || !toEnglish ? value : translateMessages(value, toEnglish, field));

/** Un texto de la app en un campo que también trae contenido de otros (el título
 * y el estado de las filas de GitHub): lo pide quien sabe que es nuestro. */
export const shownMessage = (text: string): string => localized(text, 'message');

/** Puente común para medir el tiempo real de cada operación IPC relevante.
 * Las tres rutas de alta frecuencia se dejan fuera para no convertir cada
 * tecla y cada píxel de resize en una línea de log. El resto queda segmentado
 * por comando, con éxito/error y duración backend+IPC. */
async function invokeLogged<T>(command: string, args?: InvokeArgs): Promise<T> {
    if (HIGH_FREQUENCY_COMMANDS.has(command)) {
        return args === undefined ? tauriInvoke<T>(command) : tauriInvoke<T>(command, args);
    }
    const startedAt = typeof performance !== 'undefined' ? performance.now() : Date.now();
    const ipcId = ++nextIpcId;
    pendingIpc.set(ipcId, { command, startedAt: Date.now() });
    try {
        const value = args === undefined ? await tauriInvoke<T>(command) : await tauriInvoke<T>(command, args);
        const now = typeof performance !== 'undefined' ? performance.now() : Date.now();
        void recordPerformance({
            metric: `ipc.${command}`,
            kind: 'ipc',
            durationMs: Math.round(Math.max(0, now - startedAt) * 100) / 100,
            status: 'ok',
            details: { command },
        });
        await phrasesReady;
        return localized(value);
    } catch (cause) {
        const now = typeof performance !== 'undefined' ? performance.now() : Date.now();
        void recordPerformance({
            metric: `ipc.${command}`,
            kind: 'ipc',
            durationMs: Math.round(Math.max(0, now - startedAt) * 100) / 100,
            status: 'error',
            details: { command, error: String(cause).slice(0, 300) },
        });
        await phrasesReady;
        throw localized(cause, 'error');
    } finally {
        pendingIpc.delete(ipcId);
    }
}

// ---- Pestañas ----

export const listTabs = () => invokeLogged<TabList>('tabs_list');

export const createTab = (envId?: string, paneCount?: number, cwd?: string | null) =>
    invokeLogged<TabSummary | null>('tabs_create', {
        envId: envId ?? null,
        paneCount: paneCount ?? null,
        cwd: cwd ?? null,
    });

/** Las pestañas que hay, para recuperarlas al volver a abrir. */
export const rememberTabs = (tabs: ShownTab[]) => invokeLogged<void>('tabs_remember', { tabs });
/** Las de la última vez que faltan por abrir; solo la primera llamada. */
export const restoringTabs = () => invokeLogged<RestoringTabs | null>('tabs_restoring');
/** Empieza o termina una orden: al cerrar la ventana se pregunta. */
export const tabRunning = (tabId: string, running: boolean) => invokeLogged<void>('tabs_running', { tabId, running });
/** Windows dice que hay un lector de pantalla en marcha. */
export const screenReaderActive = () => invokeLogged<boolean>('screen_reader_active');

export const closeTab = (tabId: string) => invokeLogged<void>('tabs_close', { tabId });

export const activateTab = (tabId: string) => invokeLogged<void>('tabs_activate', { tabId });

/** Avisa al backend de que ya existe un xterm para esta pestaña, para que
 *  entregue la salida que el pty produjo antes de que estuviera listo. */
export const markTabReady = (tabId: string) => invokeLogged<void>('tabs_ready', { tabId });
/** Devuelve false mientras la PTY de esta pestaña aún está arrancando. */
export const markFrontendReady = (tabId: string) => tauriInvoke<boolean>('frontend_ready', { tabId });

/** Hace visible la ventana si la carga inicial falla antes de montar un xterm. */
export const revealWindow = () => invokeLogged<void>('frontend_reveal');

/** Aplica el tamaño inicial elegido en Ajustes sin cambiar la decoración nativa. */
export async function setWindowMaximized(maximized: boolean): Promise<void> {
    const window = getCurrentWindow();
    if (maximized) await window.maximize();
    else await window.unmaximize();
}

/** Oculta o restaura el marco nativo de la ventana para el modo terminal limpio. */
export async function setWindowDecorations(visible: boolean): Promise<void> {
    await getCurrentWindow().setDecorations(visible);
}

// ---- pty ----

export function sendInput(tabId: string, data: string): Promise<void> {
    const previous = inputQueues.get(tabId) ?? Promise.resolve();
    const epoch = inputEpochs.get(tabId) ?? 0;
    const next = previous
        .catch(() => undefined)
        .then(() => {
            if ((inputEpochs.get(tabId) ?? 0) !== epoch) return undefined;
            return invokeLogged<void>('pty_input', { tabId, data });
        });
    inputQueues.set(tabId, next);
    void next.then(
        () => {
            if (inputQueues.get(tabId) === next) inputQueues.delete(tabId);
        },
        () => {
            if (inputQueues.get(tabId) === next) inputQueues.delete(tabId);
        },
    );
    return next;
}

/** Invalida entrada pendiente al reemplazar o cerrar una sesión PTY. */
export function invalidateInput(tabId: string): void {
    inputEpochs.set(tabId, (inputEpochs.get(tabId) ?? 0) + 1);
    inputQueues.delete(tabId);
}

export const parseInternalCommand = (line: string) =>
    invokeLogged<InternalCommand | null>('internal_command_parse', { line });

/** La carpeta de los perfiles portables y lo que hay en ella (17-11): la
 *  misma para la sugerencia, exportar, importar, restablecer y el
 *  desinstalador. */
export const profileStatus = () => invokeLogged<ProfileStatus>('profile_status');

/** Guarda un perfil en su carpeta, sin diálogo (`<App>-Perfil-<fecha>`). */
export const saveProfileNow = () => invokeLogged<ProfileTransferResult>('profile_save_now');
/** Guarda los ajustes actuales en un perfil que ya existe en su carpeta (21-11). */
export const updateProfile = (path: string) => invokeLogged<ProfileTransferResult>('profile_update', { path });

/** `dir` + `name` con el separador de la plataforma. */
function inProfilesDir(dir: string, name: string): string {
    if (!dir) return name;
    const separator = dir.includes('\\') ? '\\' : '/';
    return dir.endsWith(separator) ? `${dir}${name}` : `${dir}${separator}${name}`;
}

export async function exportProfile(platform = 'linux', parts?: string[]): Promise<ProfileTransferResult | null> {
    const windows = platform === 'windows';
    const extension = windows ? 'ps1' : 'sh';
    const name = windows ? 'WTerminal-Perfil.ps1' : 'LTerminal-Perfil.sh';
    // El diálogo abre en la carpeta de los perfiles: es donde la sugerencia
    // los busca y la que el desinstalador conserva.
    const dir = (await profileStatus().catch(() => null))?.dir ?? '';
    const path = await save({ defaultPath: inProfilesDir(dir, name), filters: [{ name: 'Script de perfil', extensions: [extension, 'winslim-profile', 'lterminal-profile'] }] });
    return path ? invokeLogged<ProfileTransferResult>('profile_export', { path, parts: parts ?? null }) : null;
}

/** Elige un perfil para importarlo (el diálogo abre en su carpeta). */
export async function pickProfile(): Promise<string | null> {
    const dir = (await profileStatus().catch(() => null))?.dir ?? '';
    const path = await open({ multiple: false, directory: false, defaultPath: dir || undefined, filters: [{ name: 'Perfil portable o script', extensions: ['wterminal-profile', 'winslim-profile', 'lterminal-profile', 'sh', 'ps1'] }] });
    return typeof path === 'string' ? path : null;
}

/** Qué trae un perfil, sin restaurar nada (20-12). */
export const inspectProfile = (path: string) => invokeLogged<ProfileSummary>('profile_inspect', { path });

/** Restaura las partes elegidas de un perfil (todas las que trae si no se dicen). */
export const importProfile = (path: string, parts?: string[]) =>
    invokeLogged<ProfileTransferResult>('profile_import', { path, parts: parts ?? null });

/** Los programas de un perfil importado por su script (`--import-profile`),
 *  pendientes de ofrecer: `[ruta del perfil, programas]`, o null. */
export const profilePending = () => invokeLogged<[string, ProfileProgramsOutcome] | null>('profile_pending');
/** Olvida los programas pendientes (al cerrar su lista). */
export const profilePendingClear = () => invokeLogged<void>('profile_pending_clear');
/** Lo que le queda a la cola del instalador, para seguir si se cierra a medias. */
export const profilePendingKeep = (ids: string[]) => invokeLogged<void>('profile_pending_keep', { ids });
/** Qué falta aquí de los programas de un perfil (otra vez, tras la comprobación de Dependencias). */
export const profileMissingPrograms = (ids: string[]) =>
    invokeLogged<ProfileProgramsOutcome>('profile_missing_programs', { ids });

/** Devuelve la ruta elegida, o null si se cancela el diálogo. La ruta la decide
 *  el backend con el diálogo nativo: por IPC solo viaja el texto. */
export const saveTerminalOutput = (fileName: string, text: string) =>
    invokeLogged<string | null>('terminal_save_output', { fileName, text });

export const systemDriveFreeBytes = () => invokeLogged<number | null>('system_drive_free_bytes');

/** Hace parpadear la ventana en la barra de tareas si no tiene el foco. */
export const requestWindowAttention = () => invokeLogged<void>('window_request_attention');

export const listPlugins = () => invokeLogged<PluginInfo[]>('plugins_list');
export const setPluginEnabled = (id: string, enabled: boolean) =>
    invokeLogged<PluginInfo[]>('plugins_set_enabled', { id, enabled });
export async function installPlugin(): Promise<PluginInfo[] | null> {
    const path = await open({ multiple: false, directory: false, filters: [{ name: 'Manifest de plugin', extensions: ['json'] }] });
    return typeof path === 'string' ? invokeLogged<PluginInfo[]>('plugins_install', { manifestPath: path }) : null;
}
export const removePlugin = (id: string) => invokeLogged<PluginInfo[]>('plugins_remove', { id });
/** Instala el archivo elegido y devuelve su id con la lista nueva, o null si se cancela. */
export async function installSkin(): Promise<[string, SkinEntry[]] | null> {
    const path = await open({ multiple: false, directory: false, filters: [{ name: 'WTerminal', extensions: ['wterminal-theme'] }] });
    return typeof path === 'string' ? invokeLogged<[string, SkinEntry[]]>('skins_install', { path }) : null;
}
/** Guarda el tema del editor; `replace`, si ya estaba guardado. */
export const saveSkin = (skin: Skin, replace: boolean) => invokeLogged<[string, SkinEntry[]]>('skins_save', { skin, replace });
export const removeSkin = (id: string) => invokeLogged<SkinEntry[]>('skins_remove', { id });
export const exportSkin = (id: string) => invokeLogged<string | null>('skins_export', { id });
export const getWindowsIntegration = () =>
    invokeLogged<WindowsIntegrationStatus>('windows_integration_status');
/** Los menús, las extensiones y la terminal predeterminada, como de fábrica. */
export const resetWindowsIntegration = () =>
    invokeLogged<WindowsIntegrationStatus>('windows_integration_reset');
/** «Abrir con LTerminal» en el gestor de archivos de Linux (17-11). */
export const getDesktopIntegration = () =>
    invokeLogged<DesktopIntegrationStatus>('desktop_integration_status');
export const setDesktopIntegration = (enabled: boolean) =>
    invokeLogged<DesktopIntegrationStatus>('desktop_integration_set', { enabled });
/** Elige una imagen para el banner; `null` si se cancela. */
export async function pickBannerImage(): Promise<string | null> {
    const path = await open({
        multiple: false,
        directory: false,
        filters: [{ name: 'Imagen', extensions: ['png', 'jpg', 'jpeg', 'gif', 'webp', 'bmp', 'ico', 'svg'] }],
    });
    return typeof path === 'string' ? path : null;
}
/** Imagen propia del banner como URL `data:` (validada por el backend). */
export const readBannerImage = (path: string) => invokeLogged<string>('banner_image_read', { path });
/** Pone o quita la marca de compatibilidad RUNASADMIN de este ejecutable. */
export const setRunAsAdminFlag = (enabled: boolean) =>
    invokeLogged<WindowsIntegrationStatus>('windows_run_as_admin_set', { enabled });
/** Un elemento de la integración con Windows (11-12): `menus`, `any-file`, `admin-menu`, `search`
 *  o `assoc.<ext>.<run|open|default>`. Lo mismo que `wterminal integration set`. */
export const setWindowsIntegrationItem = (item: string, enabled: boolean) =>
    invokeLogged<WindowsIntegrationStatus>('windows_integration_item_set', { item, enabled });
/** Abre el ajuste de Windows de la terminal predeterminada. */
export const openDefaultTerminalSettings = () =>
    invokeLogged<void>('windows_default_terminal_settings');
/** Abre la página de WTerminal en Aplicaciones predeterminadas de Windows:
 *  ahí se elige para cada extensión. */
export const openDefaultAppsSettings = () => invokeLogged<void>('windows_default_apps_settings');
/** WTerminal como terminal predeterminada de Windows (15-12): el estado. */
export const defaultTerminalStatus = () =>
    invokeLogged<DefaultTerminalHandoff>('windows_default_terminal_status');
/** Lo enciende o apaga para este usuario (vuelve lo que había). */
export const setDefaultTerminal = (enabled: boolean) =>
    invokeLogged<DefaultTerminalHandoff>('windows_default_terminal_set', { enabled });
/** También las consolas de administrador (HKLM): pide el UAC sin elevar. */
export const setDefaultTerminalAdmin = (enabled: boolean) =>
    invokeLogged<DefaultTerminalHandoff>('windows_default_terminal_set_admin', { enabled });
/** El sudo de Windows: si existe y en qué modo está (13-12). */
export const windowsSudoStatus = () => invokeLogged<WindowsSudoStatus>('windows_sudo_status');
/** Lo activa «en línea» (`sudo config --enable normal`); pide el UAC. */
export const enableWindowsSudo = () => invokeLogged<WindowsSudoStatus>('windows_sudo_enable');
/** Lo desactiva (`sudo config --enable disable`); pide el UAC. */
export const disableWindowsSudo = () => invokeLogged<WindowsSudoStatus>('windows_sudo_disable');
/** Relanza WTerminal como administrador (UAC) y cierra esta copia. */
export const restartAsAdmin = () => invokeLogged<void>('app_restart_as_admin');
/** Relanza WTerminal sin permisos de administrador (token del Explorador) y
 *  cierra esta copia. */
export const restartUnelevated = () => invokeLogged<void>('app_restart_unelevated');
export const getPathIntegration = () =>
    invokeLogged<PathIntegrationStatus>('path_integration_status');
export const setPathIntegration = (enabled: boolean) =>
    invokeLogged<PathIntegrationStatus>('path_integration_set', { enabled });

/** Carpeta propia de cachés de lenguajes y el espacio que ocupan. */
export const getToolchainStore = () =>
    invokeLogged<ToolchainStoreStatus>('toolchain_store_status');
/** Espacio de ubicaciones conocidas fuera de la carpeta propia. Puede tardar
 *  decenas de segundos la primera vez; el backend lo reutiliza unos minutos y
 *  `refresh` fuerza otra medición. */
export const getToolchainExternalSizes = (refresh = false) =>
    invokeLogged<ToolchainStoreLocation[]>('toolchain_store_external_sizes', { refresh });
/** Qué herramienta da sugerencias y colores a cada shell y si está instalada.
 *  `refresh` hace el inventario detallado de WSL (segundos); sin él solo se
 *  usa lo que ya esté en caché. */
export const getShellAssistStatus = (refresh = false) =>
    invokeLogged<ShellAssistStatus>('shell_assist_status', { refresh });
/** Abre un enlace pulsado con Ctrl+clic en la salida de la terminal. El
 *  backend vuelve a validarlo (solo http, https y file) y decide qué hacer:
 *  navegador, carpeta o mostrar el archivo en su carpeta. */
export const openTerminalLink = (url: string) =>
    invokeLogged<TerminalLinkResult>('terminal_open_link', { url });
/** Una IA acabó al abrirse: si su última salida pide la clave de API y esta
 *  IA se usa con una, qué variable es (nunca devuelve la clave). */
/** Al abrir una pestaña de WSL: ¿algo impide virtualizar? (21-12). */
export const wslVirtualizationCheck = (distro: string) =>
    invokeLogged<WslVirtualizationNotice | null>('wsl_virtualization_check', { distro });
export const aiKeyOffer = (envId: string, output: string) =>
    invokeLogged<AiKeyOffer | null>('ai_key_offer', { envId, output });
/** Guarda la clave cifrada para este usuario (DPAPI). `invokeLogged` no
 *  registra los argumentos: la clave no llega al log. */
export const aiKeySave = (envId: string, key: string) =>
    invokeLogged<AiKeySaveResult>('ai_key_save', { envId, key });
/** Borra la clave guardada de esa IA. */
export const aiKeyClear = (envId: string) =>
    invokeLogged<boolean>('ai_key_clear', { envId });
/** Las variables con clave de IA guardada (nunca las claves), para Ajustes. */
export const aiKeyList = () => invokeLogged<AiKeyStored[]>('ai_key_list');

/** El texto fijo que escribe cmd cuando una orden no existe, leído de Windows
 *  en su idioma (`terminal/cmd_failure.rs`). Se pide una sola vez. */
let cmdNotFoundTextOnce: Promise<string | null> | null = null;
export const cmdNotFoundText = (): Promise<string | null> => {
    cmdNotFoundTextOnce ??= invokeLogged<string | null>('cmd_not_found_text').catch(() => null);
    return cmdNotFoundTextOnce;
};

// ---- Chat lateral con los agentes de IA ----
/** Los agentes instalados a los que se puede preguntar desde el chat. */
export const agentChatAgents = () => invokeLogged<AgentChatAgent[]>('agent_chat_agents');
/** Lanza una pregunta; la respuesta llega con `onAgentChatData` y
 *  `onAgentChatDone`. La pregunta va por la entrada estándar de la CLI. */
export const agentChatAsk = (envId: string, prompt: string, tabId?: string | null, model?: string | null, effort?: string | null, mode?: string | null, fast?: boolean, session?: NativeSession | null) =>
    invokeLogged<number>('agent_chat_ask', {
        envId,
        prompt,
        tabId: tabId ?? null,
        options: { model: model || null, effort: effort || null, mode: mode || null, fast: fast === true, session: session ?? null },
    });
/** Fija o desfija un chat del historial; `help`: el chat de ayuda (24-11). */
export const agentChatHistoryPin = (id: string, pinned: boolean) =>
    invokeLogged<boolean>('agent_chat_history_pin', { id, pinned });
/** Borra la sesión propia de Claude Code o Codex de un chat (24-11). */
export const agentChatNativeForget = (agentId: string, session: string) =>
    invokeLogged<number>('agent_chat_native_forget', { agentId, session });
/** Exporta un chat a Markdown donde elija el usuario (24-11). */
export async function exportAgentChat(defaultName: string, text: string): Promise<boolean> {
    const path = await save({ defaultPath: defaultName, filters: [{ name: 'Markdown', extensions: ['md'] }] });
    if (!path) return false;
    await invokeLogged<void>('agent_chat_export', { path, text });
    return true;
}
/** Lee un archivo de texto para adjuntarlo a una pregunta (con tope). */
export const agentChatReadAttachment = (path: string) =>
    invokeLogged<AgentChatAttachment>('agent_chat_read_attachment', { path });
/** Elegir archivos para adjuntar al chat (rutas absolutas). */
export async function pickChatAttachments(): Promise<string[]> {
    const picked = await open({ multiple: true, directory: false });
    if (Array.isArray(picked)) return picked.filter((path): path is string => typeof path === 'string');
    return typeof picked === 'string' ? [picked] : [];
}
/** Qué ofrecer tras un fallo: meter la clave, abrir la pestaña del agente
 *  o avisar de que a su Python le falta el módulo. */
export const agentChatFailureHelp = (envId: string, output: string) =>
    invokeLogged<AgentChatFailureHelp>('agent_chat_failure_help', { envId, output });
/** El modelo de fábrica del agente (de su configuración) y los que se pueden
 *  elegir. Nunca pregunta nada a la IA. */
export const agentChatModels = (envId: string) =>
    invokeLogged<AgentChatModels>('agent_chat_models', { envId });
/** Historial de los chats (23-11): un archivo por conversación en la carpeta
 *  de datos de la app, y la sesión con los chats abiertos. */
export const agentChatHistoryList = () =>
    invokeLogged<AgentChatSummary[]>('agent_chat_history_list');
export const agentChatHistoryLoad = (id: string) =>
    invokeLogged<StoredChat | null>('agent_chat_history_load', { id });
export const agentChatHistorySave = (chat: StoredChat) =>
    invokeLogged<void>('agent_chat_history_save', { chat });
export const agentChatHistoryDelete = (id: string) =>
    invokeLogged<boolean>('agent_chat_history_delete', { id });
export const agentChatHistoryClear = () =>
    invokeLogged<number>('agent_chat_history_clear');
export const agentChatSessionLoad = () =>
    invokeLogged<ChatSession | null>('agent_chat_session_load');
export const agentChatSessionSave = (session: ChatSession) =>
    invokeLogged<void>('agent_chat_session_save', { session });
/** Corta una pregunta en curso. */
export const agentChatCancel = (requestId: number) =>
    invokeLogged<boolean>('agent_chat_cancel', { requestId });
export const onAgentChatData = (callback: (requestId: number, text: string) => void): Promise<UnlistenFn> =>
    listen<{ requestId: number; text: string }>('agent-chat-data', (event) => callback(event.payload.requestId, event.payload.text));
export const onAgentChatDone = (callback: (requestId: number, code: number | null, error: string | null, detail: string | null) => void): Promise<UnlistenFn> =>
    listen<{ requestId: number; code: number | null; error: string | null; detail?: string | null }>('agent-chat-done',
        (event) => callback(event.payload.requestId, event.payload.code, event.payload.error, event.payload.detail ?? null));
/** Mientras llega una respuesta: un reintento por saturación (`retry`) o el
 *  modelo que dice estar usando la CLI (`model`, p. ej. Codex). */
export const onAgentChatStatus = (callback: (requestId: number, status: { retry: { attempt: number; max: number; status: number } | null; model: string | null; session: string | null }) => void): Promise<UnlistenFn> =>
    listen<{ requestId: number; retry?: { attempt: number; max: number; status: number } | null; model?: string | null; session?: string | null }>('agent-chat-status',
        (event) => callback(event.payload.requestId, { retry: event.payload.retry ?? null, model: event.payload.model ?? null, session: event.payload.session ?? null }));
/** Lo que se puede volver a generar, por partes, y cuánto ocupa (24-11). */
export type RegenerableKind = 'caches' | 'downloads' | 'detection' | 'logs';
export const regenerableSizes = () =>
    invokeLogged<{ kind: RegenerableKind; bytes: number }[]>('regenerable_sizes');
/** Limpia las partes elegidas; devuelve los bytes liberados. */
export const regenerableClean = (kinds: RegenerableKind[]) =>
    invokeLogged<number>('regenerable_clean', { kinds });
/** Vacía solo las cachés propias; devuelve los bytes liberados. */
export const clearToolchainCaches = () =>
    invokeLogged<number>('toolchain_store_clear_caches');

/** «Traer lo ya instalado»: lo que se puede traer a la carpeta propia, con su
 *  espacio y su estado (también el progreso de las copias en marcha). Mide
 *  carpetas grandes: la primera vez puede tardar. */
export const getStoreAdoptCandidates = () =>
    invokeLogged<StoreAdoptItem[]>('store_adopt_candidates');
/** Copia y cambia en segundo plano; el progreso se lee con la lista. */
export const runStoreAdopt = (ids: string[]) =>
    invokeLogged<void>('store_adopt_run', { ids });
/** Borra el original de algo ya traído (sin vuelta atrás). */
export const confirmStoreAdopt = (id: string) =>
    invokeLogged<void>('store_adopt_confirm', { id });
/** Lo deja como estaba antes de traerlo (solo antes de confirmar). */
export const undoStoreAdopt = (id: string) =>
    invokeLogged<void>('store_adopt_undo', { id });

/** Guarda la configuración de la carpeta propia y la lista de lo instalado
 *  del catálogo en un archivo para llevarlo a otro equipo. */
export async function exportStoreList(): Promise<boolean> {
    const path = await save({ defaultPath: 'carpeta-propia.wterminal-store.json', filters: [{ name: 'Lista de la carpeta propia', extensions: ['json'] }] });
    if (!path) return false;
    await invokeLogged<void>('store_export', { path });
    return true;
}

/** Lee una lista exportada: aplica su configuración y dice qué falta instalar. */
export async function importStoreList(): Promise<StoreImportResult | null> {
    const path = await open({ multiple: false, directory: false, filters: [{ name: 'Lista de la carpeta propia', extensions: ['json'] }] });
    return typeof path === 'string' ? invokeLogged<StoreImportResult>('store_import', { path }) : null;
}

/** `exact`: la PTY toma justo esas columnas, sin la reserva mínima de las
 *  shells; lo usan los programas a pantalla completa (`full-screen-app.ts`). */
export const resize = (tabId: string, cols: number, rows: number, exact = false) =>
    invokeLogged<void>('pty_resize', { tabId, cols, rows, exact });

export const printBanner = (tabId: string) => invokeLogged<boolean>('pty_print_banner', { tabId });

// ---- Entornos ----

export const listEnvironments = (tabId?: string) =>
    invokeLogged<EnvironmentList>('env_list', { tabId: tabId ?? null });

export const refreshEnvironments = (tabId?: string) =>
    invokeLogged<EnvironmentList>('env_refresh', { tabId: tabId ?? null });

export const switchEnvironment = (tabId: string, envId: string) =>
    invokeLogged<boolean>('env_switch', { tabId, envId });

// ---- Panel de scripts ----
// `categories` son los filtros marcados; sin ellos, el backend usa los de
// fábrica. Las acciones sobre archivos solo aceptan elementos del último
// escaneo; `cdToDirectory` acepta únicamente las rutas de Biblioteca o Ruta
// actual que el backend acaba de exponer.

export const listScripts = (categories?: string[]) =>
    invokeLogged<ScriptsPanel>('scripts_list', { categories: categories ?? null });

/** La carpeta de la pestaña, no la biblioteca. `depth` es cuántos niveles se
 *  bajan; el backend devuelve sus topes y por qué paró si se quedó corto. */
export const listScriptsHere = (tabId: string, categories?: string[], depth?: number) =>
    invokeLogged<ScriptsPanel>('scripts_list_here', {
        tabId,
        categories: categories ?? null,
        depth: depth ?? null
    });

/** Diálogo del sistema para elegir un archivo o una carpeta. */
export const pickTarget = (mode: 'file' | 'folder') =>
    invokeLogged<string | null>('scripts_pick_target', { mode });

export const openScript = (itemPath: string) =>
    invokeLogged<ActionResult>('scripts_open', { itemPath });

export const cdToScript = (tabId: string, itemPath: string) =>
    invokeLogged<void>('scripts_cd', { tabId, itemPath });

/** Cambia la terminal activa a la carpeta que el panel está mostrando. */
export const cdToDirectory = (tabId: string, directory: string) =>
    invokeLogged<ActionResult>('scripts_cd_directory', { tabId, directory });

/** Ancla o desancla un archivo y devuelve únicamente la colección actualizada
 *  de favoritos. Así no se reemplaza accidentalmente la vista Ruta actual. */
export const pinScript = (itemPath: string, pinned: boolean) =>
    invokeLogged<ScriptEntry[]>('scripts_pin', { itemPath, pinned });

/** Lanza el script en la terminal. Si la pestaña activa no habla la familia que
 *  necesita (PowerShell para .ps1, cmd para .bat), el backend busca o abre una
 *  que sí, y lo dice en `tabId`. */
export const runScript = (tabId: string, path: string, asAdmin?: boolean, args?: string) =>
    invokeLogged<ActionResult>('scripts_run', {
        tabId,
        path,
        asAdmin: asAdmin ?? null,
        args: args ?? null
    });

// ---- Explorador de archivos ----
// Igual que en scripts: solo se puede actuar sobre entradas directas de la
// carpeta que el explorador está enseñando para esa pestaña.

export const listDirectory = (tabId: string, dir?: string) =>
    invokeLogged<Listing>('explorer_list', { tabId, dir: dir ?? null });

/** Vuelve a la carpeta donde está la shell de la pestaña. */
export const followTab = (tabId: string) => invokeLogged<Listing>('explorer_follow', { tabId });

export const createEntry = (tabId: string, name: string, kind: 'file' | 'directory') =>
    invokeLogged<FsResult>('explorer_create', { tabId, name, kind });

export const openEntry = (tabId: string, itemPath: string) =>
    invokeLogged<ActionResult>('explorer_open', { tabId, itemPath });

export const renameEntry = (tabId: string, itemPath: string, newName: string) =>
    invokeLogged<FsResult>('explorer_rename', { tabId, itemPath, newName });

/** Lo que ocupa una carpeta de la vista; `null` si ya no está o no es carpeta.
 *  `truncated`: se paró en el tope (15 s o 300 000 entradas) y es un mínimo. */
export const folderSize = (tabId: string, itemPath: string) =>
    invokeLogged<{ bytes: number; files: number; truncated: boolean } | null>('explorer_size', { tabId, itemPath });

/** Copiar o cortar. Lo recuerda el backend, no el frontend, para que la ruta de
 *  origen sea siempre una que se validó contra la carpeta abierta. */
export const clipEntry = (tabId: string, itemPath: string, mode: 'copy' | 'cut') =>
    invokeLogged<ActionResult>('explorer_clip', { tabId, itemPath, mode });

export const pasteEntry = (tabId: string) => invokeLogged<FsResult>('explorer_paste', { tabId });

/** A la papelera del sistema, no un borrado definitivo. */
export const trashEntry = (tabId: string, itemPath: string) =>
    invokeLogged<ActionResult>('explorer_trash', { tabId, itemPath });

export const cdToExplorerDir = (tabId: string) => invokeLogged<ActionResult>('explorer_cd', { tabId });

/** Abre una carpeta en el gestor de archivos del sistema. Si no hay ninguno,
 *  devuelve con qué se puede abrir o instalar. */
export const openDirectory = (tabId: string, itemPath?: string, currentDir = false) =>
    invokeLogged<OpenDirectoryResult>('explorer_open_directory', {
        tabId,
        itemPath: itemPath ?? null,
        currentDir
    });

/** La elección vuelve con el identificador de la tabla de gestores, nunca con
 *  una ruta a un ejecutable. */
export const openDirectoryWith = (
    tabId: string,
    managerId: string,
    itemPath?: string,
    remember?: boolean
) =>
    invokeLogged<OpenDirectoryResult>('explorer_open_directory_with', {
        tabId,
        itemPath: itemPath ?? null,
        managerId,
        remember: remember ?? null
    });

// ---- Proyectos y repositorios de GitHub ----
// Las consultas y las descargas solo se hacen sobre lo que el backend ya ha
// enseñado: un `owner/repo` que no salga de una consulta suya se rechaza, y una
// descarga solo acepta adjuntos de la release que se acaba de pedir.

export const getProjectsState = () => invokeLogged<ProjectsState>('projects_state_get');

/** Los repositorios ya clonados en la carpeta de proyectos, lo más reciente
 *  primero. No consulta a GitHub: funciona sin red. */
export const listDownloadedProjects = () =>
    invokeLogged<LocalRepository[]>('projects_downloaded');

/** Lleva la terminal a la carpeta de un repositorio clonado. */
export const cdToProject = (tabId: string, fullName: string) =>
    invokeLogged<ActionResult>('projects_cd', { tabId, fullName });

/** Acepta un login, `owner/repo` o una URL de github.com. */
export const lookupProject = (rawTarget: string) =>
    invokeLogged<LookupResult>('projects_lookup', { rawTarget });

export const getLatestRelease = (fullName: string) =>
    invokeLogged<ReleaseResult>('projects_release', { fullName });

/** Descarga el adjunto y, si es un comprimido, escribe el comando para
 *  desempaquetarlo en la terminal: se ve qué se ejecuta sobre el disco. */
export const downloadRelease = (tabId: string, fullName: string, assetName: string) =>
    invokeLogged<DownloadResult>('projects_download_release', { tabId, fullName, assetName });

export const pinProject = (kind: 'owner' | 'repo', value: string, pinned: boolean) =>
    invokeLogged<PinResult>('projects_pin', { kind, value, pinned });

export const chooseProjectsFolder = () => invokeLogged<ProjectsState>('projects_choose_folder');

/** Elige la carpeta de un repositorio ya clonado; `null` si se cancela. */
export async function pickRepositoryFolder(): Promise<string | null> {
    const path = await open({ multiple: false, directory: true });
    return typeof path === 'string' ? path : null;
}
// «Mi GitHub» → PR, issues y Actions en detalle (gh_work.rs).
export const githubItemView = (fullName: string, kind: GhItemKind, number: number) =>
    invokeLogged<GhItemView>('github_item_view', { fullName, kind, number });
export const githubItemComment = (fullName: string, kind: GhItemKind, number: number, body: string) =>
    invokeLogged<GhResult>('github_item_comment', { fullName, kind, number, body });
export const githubItemState = (fullName: string, kind: GhItemKind, number: number, action: 'close' | 'reopen') =>
    invokeLogged<GhResult>('github_item_state', { fullName, kind, number, action });
export const githubPullReady = (fullName: string, number: number) =>
    invokeLogged<GhResult>('github_pull_ready', { fullName, number });
export const githubPullReview = (fullName: string, number: number, decision: 'approve' | 'request-changes' | 'comment', body: string) =>
    invokeLogged<GhResult>('github_pull_review', { fullName, number, decision, body });
export const githubIssuesByState = (fullName: string, state: 'open' | 'closed' | 'all') =>
    invokeLogged<GhIssue[]>('github_issues_by_state', { fullName, state });
export const githubRunLog = (fullName: string, id: number) => invokeLogged<string>('github_run_log', { fullName, id });
export const githubRunCancel = (fullName: string, id: number) => invokeLogged<GhResult>('github_run_cancel', { fullName, id });

// «Mi GitHub» → Código: solo repositorios de la cuenta (gh_code.rs).
export const githubCodeBranches = (fullName: string) => invokeLogged<GhBranch[]>('github_code_branches', { fullName });
export const githubCodeTags = (fullName: string) => invokeLogged<GhTag[]>('github_code_tags', { fullName });
export const githubCodeCommits = (fullName: string, reference: string) =>
    invokeLogged<GhCommit[]>('github_code_commits', { fullName, reference });
export const githubCodeCommitFiles = (fullName: string, sha: string) =>
    invokeLogged<GhChangedFile[]>('github_code_commit_files', { fullName, sha });
export const githubCodeCompare = (fullName: string, base: string, head: string) =>
    invokeLogged<GhChangedFile[]>('github_code_compare', { fullName, base, head });
export const githubCodeContents = (fullName: string, path: string, reference: string) =>
    invokeLogged<GhContents>('github_code_contents', { fullName, path, reference });
export const githubCodeBranchCreate = (fullName: string, branch: string, from: string) =>
    invokeLogged<GhResult>('github_code_branch_create', { fullName, branch, from });
export const githubCodeBranchDelete = (fullName: string, branch: string, confirm: string) =>
    invokeLogged<GhResult>('github_code_branch_delete', { fullName, branch, confirm });

/** Enlaza un repositorio que ya está en el disco (no lo copia ni lo mueve). */
export const importProject = (path: string) => invokeLogged<ActionResult>('projects_import', { path });
/** Quita un repositorio importado de Descargados sin tocar el disco. */
export const forgetImportedProject = (fullName: string) =>
    invokeLogged<ActionResult>('projects_forget_imported', { fullName });
/** Repositorio de GitHub desconocido que contiene esa carpeta, o `null`. */
export const detectImportableProject = (cwd: string) =>
    invokeLogged<ImportableRepository | null>('projects_detect', { cwd });
/** No volver a sugerir importar esa carpeta. */
export const dismissImportableProject = (path: string) =>
    invokeLogged<void>('projects_dismiss_suggestion', { path });

/** Devuelve el mensaje de error, o una cadena vacía si se abrió bien. */
export const openInGithub = (rawTarget: string) =>
    invokeLogged<string>('projects_open_github', { rawTarget });

/** Escribe `git clone` o `git pull` en la terminal, según lo que haya ya en la
 *  carpeta de proyectos. */
export const runProject = (tabId: string, fullName: string) =>
    invokeLogged<GitRunResult>('projects_run', { tabId, fullName });

// «Mi GitHub»: cuenta y repositorios a través de GitHub CLI (`gh`).
export const githubCliStatus = () => invokeLogged<GhStatus>('github_cli_status');
export const githubCliRepositories = () => invokeLogged<OwnRepository[]>('github_cli_repositories');
/** Iniciar o cerrar sesión, o pedir el permiso de borrar, en una pestaña nueva. */
/** Listas de «Gestionar…» que van por `gh_admin.rs` (Actions, configuración,
 *  seguridad, comunidad y cuenta). `branch` solo para la protección de ramas. */
export const githubAdminList = (fullName: string, area: GhAdminArea, branch?: string) =>
    invokeLogged<GhAdminList>('github_admin_list', { fullName, area, branch: branch ?? null });
/** Un cambio de esas áreas. El valor de un secreto viaja al backend y de ahí a
 *  la entrada estándar de `gh secret set`; nunca se registra. */
export const githubAdminAction = (fullName: string, action: GhAdminAction) =>
    invokeLogged<GhResult>('github_admin_action', { fullName, action });
export const githubCliTerminal = (tabId: string, action: GhTerminalAction) =>
    invokeLogged<GitRunResult>('github_cli_terminal', { tabId, action });
export const githubCliCreate = (name: string, description: string, isPrivate: boolean, readme: boolean) =>
    invokeLogged<GhResult>('github_cli_create', { name, description, private: isPrivate, readme });
export const githubCliChange = (fullName: string, change: GhRepositoryChange) =>
    invokeLogged<GhResult>('github_cli_change', { fullName, change });
export const githubCliRename = (fullName: string, newName: string) =>
    invokeLogged<GhResult>('github_cli_rename', { fullName, newName });
export const githubCliDelete = (fullName: string, confirmation: string) =>
    invokeLogged<GhResult>('github_cli_delete', { fullName, confirmation });

// «Mi GitHub» ampliado: gestión de un repositorio de la cuenta con `gh` y git
// en su copia local. El backend solo actúa sobre repositorios del listado.
export const githubRepoDetails = (fullName: string) =>
    invokeLogged<GhRepoDetails>('github_repo_details', { fullName });
export const githubRepoEdit = (fullName: string, change: GhRepoEdit) =>
    invokeLogged<GhResult>('github_repo_edit', { fullName, change });
export const githubReleases = (fullName: string) => invokeLogged<GhRelease[]>('github_releases', { fullName });
export const githubReleaseAssets = (fullName: string, tag: string) =>
    invokeLogged<GhAsset[]>('github_release_assets', { fullName, tag });
export const githubReleaseCreate = (fullName: string, draft: GhReleaseDraft) =>
    invokeLogged<GhResult>('github_release_create', { fullName, draft });
export const githubReleaseUpload = (fullName: string, tag: string, files: string[]) =>
    invokeLogged<GhResult>('github_release_upload', { fullName, tag, files });
export const githubReleasePublish = (fullName: string, tag: string) =>
    invokeLogged<GhResult>('github_release_publish', { fullName, tag });
export const githubReleaseDelete = (fullName: string, tag: string, confirmation: string, cleanupTag: boolean) =>
    invokeLogged<GhResult>('github_release_delete', { fullName, tag, confirmation, cleanupTag });
export const githubReleaseDeleteAsset = (fullName: string, tag: string, asset: string) =>
    invokeLogged<GhResult>('github_release_delete_asset', { fullName, tag, asset });
export const githubPulls = (fullName: string) => invokeLogged<GhPull[]>('github_pulls', { fullName });
export const githubPullCreate = (fullName: string, head: string, base: string, title: string, body: string, draft: boolean) =>
    invokeLogged<GhResult>('github_pull_create', { fullName, head, base, title, body, draft });
export const githubPullMerge = (fullName: string, number: number, method: GhMergeMethod, deleteBranch: boolean) =>
    invokeLogged<GhResult>('github_pull_merge', { fullName, number, method, deleteBranch });
export const githubIssues = (fullName: string) => invokeLogged<GhIssue[]>('github_issues', { fullName });
export const githubIssueCreate = (fullName: string, title: string, body: string) =>
    invokeLogged<GhResult>('github_issue_create', { fullName, title, body });
export const githubIssueClose = (fullName: string, number: number) =>
    invokeLogged<GhResult>('github_issue_close', { fullName, number });
export const githubRuns = (fullName: string) => invokeLogged<GhRun[]>('github_runs', { fullName });
export const githubRunRerun = (fullName: string, id: number) =>
    invokeLogged<GhResult>('github_run_rerun', { fullName, id });
export const gitLocalStatus = (fullName: string) => invokeLogged<LocalGitStatus>('git_local_status', { fullName });
/** Lo mismo para cualquier repositorio de Descargados, también los importados. */
export const gitDownloadedStatus = (fullName: string) => invokeLogged<LocalGitStatus>('git_downloaded_status', { fullName });
export const gitLocalCommit = (fullName: string, message: string) =>
    invokeLogged<GhResult>('git_local_commit', { fullName, message });
export const gitLocalBranch = (fullName: string, action: GitBranchAction, name: string) =>
    invokeLogged<GhResult>('git_local_branch', { fullName, action, name });
/** Push, pull o publicar la rama actual: en una pestaña nueva y visible. */
export const githubGitTerminal = (tabId: string, fullName: string, action: GitTerminalAction) =>
    invokeLogged<GitRunResult>('github_git_terminal', { tabId, fullName, action });
/** Archivos para adjuntar a una release (rutas absolutas). */
export async function pickReleaseFiles(): Promise<string[]> {
    const picked = await open({ multiple: true, directory: false });
    if (Array.isArray(picked)) return picked.filter((path): path is string => typeof path === 'string');
    return typeof picked === 'string' ? [picked] : [];
}

// ---- Entorno y dependencias adicionales ----

/** Compatibilidad con el puente antiguo; el panel usa `loadInstallCatalog`. */
export const listInstallActions = () => invokeLogged<InstallList>('install_list');

/** Construye solo la estructura del panel; no ejecuta detecciones. */
export const loadInstallCatalog = () => invokeLogged<InstallList>('install_catalog');
/** Fase de la detección completa en curso (clave de traducción) o `null`.
 *  Se consulta cada segundo mientras se espera: sin métricas para no llenar
 *  el log. */
export const installDetectionStage = () => tauriInvoke<string | null>('install_detection_stage');

/** Comprueba una herramienta concreta cuando el usuario la abre. */
export const checkInstallAction = (actionId: string) =>
    invokeLogged<InstallList>('install_check', { actionId });

/** Vuelve a detectar todo (WSL, daemon de Docker, adb y binarios del PATH) de
 *  forma explícita y devuelve la lista al día. */
export const refreshInstallActions = () => invokeLogged<InstallList>('install_refresh');

/** Escribe la acción en la terminal. No la ejecuta por detrás: el comando se ve
 *  entero en la pestaña, y el usuario puede cancelarlo con Ctrl+C. */
export const runInstallAction = async (tabId: string, actionId: string): Promise<InstallRunResult> => {
    const result = await invokeLogged<InstallRunResult>('install_run', { tabId, actionId });
    // La acción necesita administrador y no hay con qué pedirlo (21-11): sea
    // cual sea el panel que la lanzó, la barra de App ofrece gsudo o
    // reiniciar como administrador en vez de dejar solo el error.
    if (!result.ok && result.needsAdmin) {
        window.dispatchEvent(new CustomEvent(ADMIN_NEEDED_EVENT, { detail: { actionId, error: result.error ?? '' } }));
    }
    // Lanzada: al terminar en su pestaña se repite la detección (20-12). Lo
    // escucha App, sea cual sea el panel que la lanzó.
    if (result.ok) {
        window.dispatchEvent(new CustomEvent(INSTALL_STARTED_EVENT, { detail: { tabId: result.tabId ?? tabId, actionId: result.actionId ?? actionId } }));
    }
    return result;
};

/** Lanza un elemento de la cola de instalaciones en su pestaña (`tabId`) o,
 *  sin ella, en una nueva y reservada. */
export const runQueuedInstall = async (tabId: string | null, actionId: string): Promise<InstallRunResult> => {
    const result = await invokeLogged<InstallRunResult>('install_queue_run', { tabId, actionId });
    if (result.ok && result.tabId) {
        window.dispatchEvent(new CustomEvent(INSTALL_STARTED_EVENT, { detail: { tabId: result.tabId, actionId } }));
    }
    return result;
};
/** La cola acabó: en su pestaña ya se puede escribir. */
export const cutInstallQueue = (tabId: string) => invokeLogged<void>('install_queue_cut', { tabId });
export const releaseInstallQueue = (tabId: string) => invokeLogged<void>('install_queue_release', { tabId });
/** Se pidió cerrar la ventana con la cola en marcha: el usuario decide. */
export const onInstallQueueClose = (callback: () => void): Promise<UnlistenFn> => listen('install-queue-close', callback);
/** Lo mismo, con órdenes en marcha en alguna pestaña (`closeWarning`). */
export const onRunningCommandsClose = (callback: () => void): Promise<UnlistenFn> => listen('running-commands-close', callback);
export const closeWindow = () => getCurrentWindow().close();
/** No se cierra: la próxima vez se vuelve a preguntar. */
export const keepInstallQueueOpen = () => invokeLogged<void>('install_queue_keep_open');

/** Evento de ventana: una acción necesita administrador (`InstallRunResult.needsAdmin`). */
export const ADMIN_NEEDED_EVENT = 'wterminal-admin-needed';
/** Evento de ventana: se escribió una acción de instalación en una pestaña. */
export const INSTALL_STARTED_EVENT = 'wterminal-install-started';
/** Evento de ventana: terminó en su pestaña una acción lanzada desde la app
 *  (`detail: { tabId, actionId, exitCode }`), se vuelva a detectar o no (20-12).
 *  La usa la cola de instalaciones para lanzar la siguiente. */
export const INSTALL_FINISHED_EVENT = 'wterminal-install-finished';
/** Evento de ventana: terminó una instalación y se volvió a detectar. */
export const INSTALL_REDETECTED_EVENT = 'wterminal-install-redetected';

/** Lee el catálogo ltools-actions-v1 del CLI instalado, sin instalar ni
 * ejecutar nada. Si no existe, devuelve `available: false`. */
export const listLToolsActions = (language?: string) =>
    invokeLogged<LToolsActionList>('ltools_actions_list', { language });

/** Revalida el catálogo y escribe la acción elegida en una shell visible. */
export const runLToolsAction = (tabId: string, actionId: string) =>
    invokeLogged<InstallRunResult>('ltools_action_run', { tabId, actionId });

// ---- Actualización de la propia aplicación ----

/** Consulta la última release del repositorio de la app y la compara con la
 *  versión que está corriendo. Un fallo de red no es un error: vuelve con el
 *  motivo dentro y sin ofrecer nada. */
export const checkForUpdate = () => invokeLogged<UpdateStatus>('update_check');

/** Comprobación automática tras montar la interfaz; las copias de desarrollo
 *  vuelven de inmediato y no consultan la red. */
export const checkForUpdateOnStartup = () =>
    invokeLogged<UpdateStatus>('update_check_on_startup');

/** Releases nuevas de los proyectos descargados y commits nuevos de los
 *  clonados, sin descargar nada (21-12). */
export const checkProjectUpdatesOnStartup = () =>
    invokeLogged<ProjectUpdates>('projects_updates_check');

/** Baja los adjuntos emparejados de la release nueva de un proyecto vigilado. */
export const downloadProjectUpdate = (tabId: string, fullName: string) =>
    invokeLogged<DownloadResult>('projects_updates_download', { tabId, fullName });

/** Busca actualizaciones de programas en todos los orígenes, sin instalarlas. */
export const checkPackageUpdatesOnStartup = () =>
    invokeLogged<PackageUpdateStatus>('package_updates_check');

/** Los orígenes de programas de este equipo (sin preguntarles nada), para
 *  elegir en Ajustes de cuáles avisa el aviso de actualizaciones (23-12). */
export const packageUpdateSources = () =>
    invokeLogged<PackageUpdateSourceInfo[]>('package_update_sources');

/** Descarga la versión nueva DONDE la app está instalada, la aplica y reinicia.
 *  Si va bien no devuelve nada: el proceso muere durante la llamada. */
export const installUpdate = () => invokeLogged<UpdateResult>('update_install');

export const onUpdateProgress = (callback: (progress: UpdateProgress) => void): Promise<UnlistenFn> =>
    listen<UpdateProgress>('update-progress', (event) => callback(event.payload));

// ---- Preferencias ----

export const getPreferences = () => invokeLogged<PreferencesPayload>('settings_get');

export const savePreferences = (preferences: Partial<Preferences>) =>
    invokeLogged<PreferencesPayload>('settings_save', { incoming: preferences });

/** Devuelve a fábrica esas preferencias, o todas sin `keys`. */
export const resetPreferences = (keys?: string[]) => invokeLogged<PreferencesPayload>('settings_reset', { keys: keys ?? null });

// ---- Identidad y registro ----

export const getAppInfo = () => invokeLogged<AppInfo>('app_info');

export const reportFrontendError = (payload: unknown) =>
    invokeLogged<void>('log_frontend_error', { payload }).catch(() => {
        // Si ni siquiera se puede registrar el error, no hay nada más que hacer.
    });

// ---- Sistema ----
// El portapapeles y "abrir con el sistema" los daba el proceso principal de
// Electron; aquí los dan plugins de Tauri, que ya validan y piden permiso.
//
// Leer cuando no hay texto plano disponible no es un fallo de la aplicación:
// puede ocurrir al pegar con el portapapeles vacío o cuando otra aplicación
// solo ha publicado una imagen/HTML. El plugin lo devuelve como una promesa
// rechazada; si la dejamos escapar, App.svelte lo registra como un error global
// dos veces. Normalizamos ese caso aquí, en el único puente que lo conoce.
export async function writeClipboard(text: string): Promise<boolean> {
    try {
        await writeText(text);
        return true;
    } catch (cause) {
        console.warn('[clipboard] No se pudo escribir texto en el portapapeles', cause);
        return false;
    }
}

export async function readClipboard(): Promise<string | null> {
    try {
        return await readText();
    } catch (cause) {
        const message = String(cause).toLowerCase();
        const expected = message.includes('clipboard') && (
            message.includes('empty') ||
            message.includes('not available') ||
            message.includes('requested format')
        );
        if (!expected) {
            console.warn('[clipboard] No se pudo leer el portapapeles', cause);
        }
        return null;
    }
}
export const openInSystem = (path: string) => openPath(path);

// ---- Eventos ----
// Todos devuelven la función para dejar de escuchar, igual que los `on*` de
// preload.js.

export const onData = (callback: (tabId: string, data: string) => void): Promise<UnlistenFn> =>
    listen<DataEvent>('pty-data', (event) => callback(event.payload.tabId, event.payload.data));

/** Un panel ha ampliado la ConPTY antes de escribir un comando largo. */
export const onCommandResize = (
    callback: (event: CommandResizeEvent) => void,
): Promise<UnlistenFn> =>
    listen<CommandResizeEvent>('pty-command-resize', (event) => callback(event.payload));

/** Un panel escribió una orden en la pestaña (`command` es la de verdad,
 *  sin el marco): la pestaña la apunta aunque no vea su Intro. */
export const onCommandWritten = (
    callback: (tabId: string, command: string) => void,
): Promise<UnlistenFn> =>
    listen<{ tabId: string; command: string }>('pty-command-written', (event) => callback(event.payload.tabId, event.payload.command));

export const onExit = (callback: (tabId: string, code: number | null) => void): Promise<UnlistenFn> =>
    listen<ExitEvent>('pty-exit', (event) => callback(event.payload.tabId, event.payload.code));

/** La shell acaba de ejecutar clear/cls: hay que vaciar de verdad la pestaña
 *  (pantalla + historial), algo que las secuencias que emite ConPTY no
 *  consiguen por sí solas. */
export const onClear = (callback: (tabId: string, newSession: boolean) => void): Promise<UnlistenFn> =>
    listen<ClearEvent>('pty-clear', (event) => callback(event.payload.tabId, event.payload.newSession));

/** Confirma que una pestaña se cerró de verdad en el backend, con el id de la
 *  que debería pasar a estar activa. */
export const onTabClosed = (
    callback: (event: TabClosedEvent) => void
): Promise<UnlistenFn> => listen<TabClosedEvent>('tab-closed', (event) => callback(event.payload));

/** El entorno de una pestaña ha cambiado de verdad, con la etiqueta real que
 *  devuelve el backend. */
export const onEnvironmentChanged = (
    callback: (event: EnvChangedEvent) => void
): Promise<UnlistenFn> => listen<EnvChangedEvent>('env-changed', (event) => callback(event.payload));

/** La lista de entornos puede crecer sola después del arranque (p. ej. cuando
 *  Docker termina de arrancar y aparecen sus imágenes/contenedores). */
/** Una IA pide algo con `wterminal --ctl` (14-11). */
export const onAgentControl = (callback: (request: AgentControlRequest) => void): Promise<UnlistenFn> =>
    listen<AgentControlRequest>('agent-control', (event) => callback(event.payload));
/** Otro programa abrió una pestaña por la tubería de control (11-12). */
export const onExternalOpen = (callback: (event: ExternalOpenEvent) => void): Promise<UnlistenFn> =>
    listen<ExternalOpenEvent>('external-open', (event) => callback(event.payload));
/** Lo que se le contesta: hecho, o el motivo. */
/** Lo marcado en la guía del primer arranque de una copia sin instalar. */
export const windowsChoicesApply = (path: boolean, explorer: boolean, defaultTerminal: boolean) =>
    invokeLogged<void>('windows_choices_apply', { path, explorer, defaultTerminal });

export const agentControlReply = (id: number, ok: boolean, text: string) =>
    invokeLogged<void>('agent_control_reply', { id, ok, text });
export const onEnvironmentsUpdated = (
    callback: (inventory: Inventory) => void
): Promise<UnlistenFn> => listen<Inventory>('envs-updated', (event) => callback(event.payload));

/** La shell activa respondió "comando no encontrado" para una herramienta
 *  conocida (docker, git, node, python...). */
export const onCommandNotFound = (
    callback: (event: CommandNotFoundEvent) => void
): Promise<UnlistenFn> =>
    listen<CommandNotFoundEvent>('command-not-found', (event) => callback(event.payload));

/** La shell ha cambiado de carpeta; el explorador puede volver a seguir la
 *  pestaña activa sin tener que esperar a que el usuario pulse «Seguir». */
export const onCurrentDirectoryChanged = (
    callback: (event: CwdChangedEvent) => void
): Promise<UnlistenFn> =>
    listen<CwdChangedEvent>('terminal-cwd-changed', (event) => callback(event.payload));

/** Metadatos OSC 133. La salida visible no se altera; el consumidor puede
 * usarlos para seleccionar prompts y bloques de salida cuando la shell los
 * emite. */
export const onSemanticZone = (
    callback: (event: SemanticZoneEvent) => void,
): Promise<UnlistenFn> =>
    listen<SemanticZoneEvent>('terminal-semantic-zone', (event) => callback(event.payload));

/** Ajustes de los programas de la terminal: cmd, PowerShell y Git (22-11). */
export const listProgramSettings = () => invokeLogged<ProgramSection[]>('programs_list');
/** Lo último leído, al momento (caché en disco). */
export const cachedProgramSettings = () => invokeLogged<ProgramSection[]>('programs_cached');
export const setProgramSetting = (program: string, id: string, value: string) =>
    invokeLogged<ProgramSection[]>('programs_set', { program, id, value });
export const undoProgramSetting = (program: string) =>
    invokeLogged<ProgramSection[]>('programs_undo', { program });
