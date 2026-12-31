// El estado que comparte toda la interfaz: pestañas, entornos y preferencias.
//
// En la versión Electron esto vivía en variables sueltas de renderer.js. Aquí
// es un único objeto con runas, así que los componentes se recalculan solos
// cuando cambia y no hace falta repintar nada a mano.

import * as api from './api';
import defaultBannerLogo from '../assets/banner/logo.png';
import { rememberCommand } from './command-history';
import { formatShortcut } from './command-palette';
import { fillShortcuts } from './first-steps';
import { createKeyedSerialQueue } from './keyed-serial-queue';
import { platformBrandText } from './localization';
import {
    chooseBusyColor, commandLabel, DEFAULT_BUSY_TAB_COLORS, DEFAULT_BUSY_TAB_EXCLUDE, isExcludedCommand, watchPanes,
} from './busy-tabs';

/** Cuántas terminales caben a la vez en la rejilla. Cuatro es el límite en el
 *  que cada una sigue siendo usable a tamaño de ventana normal. */
export const MAX_PANES = 4;

/** Una pestaña mide como mucho 220 px: un nombre más largo no se llegaría a ver. */
export const MAX_TAB_NAME = 60;

/** Lo que dura la prueba de un tema instalable si nadie lo conserva: uno que
 *  deje la ventana inservible se quita solo. */
const SKIN_TRIAL_SECONDS = 20;

/** Los colores que se pueden poner a una pestaña. Se leen bien sobre los temas
 *  claros y oscuros porque solo pintan el borde izquierdo, no el texto. */
export const TAB_COLORS = {
    red: '#e5534b',
    orange: '#e8912d',
    yellow: '#d4b106',
    green: '#3fb950',
    cyan: '#39c5cf',
    blue: '#4493f8',
    purple: '#a371f7',
    pink: '#db61a2',
} as const;
export type TabColor = keyof typeof TAB_COLORS;

/** Una orden larga en una pestaña (ver `busy-tabs.ts`). */
export interface BusyTab {
    command: string;
    /** El nombre que pone en la pestaña ('' con el ajuste apagado). */
    label: string;
    color: TabColor | null;
    /** Editores, monitores, shells…: solo el nombre. */
    excluded: boolean;
    startedAt: number;
    status: 'running' | 'ok' | 'failed';
}

/** El popup de «falta una herramienta» (20-12): qué falta y por qué se pide. */
export interface ToolPrompt {
    suggestion: ToolSuggestion;
    /** El error que lo provocó, tal cual lo dio el backend. */
    reason: string;
}

export interface Question {
    /** Para las pruebas y los registros: `paste`, `close-tab`… */
    id: string;
    title: string;
    text: string;
    /** Lo que se va a pegar, a cortar… tal cual. */
    detail?: string;
    /** El botón que sigue adelante. */
    yes: string;
    /** Lo que hace «No volver a preguntar»; sin él, la casilla no sale. */
    never?: () => void;
}

export interface CommandDoneNotice {
    id: number;
    tabId: string;
    text: string;
    failed: boolean;
}

/** De fábrica: lo que dura la marca de «terminado» en la pestaña
 *  (`busyDoneMarkSeconds`) y el aviso de que otra pestaña terminó
 *  (`commandDoneNoticeSeconds`; 0: hasta cerrarlo). */
const BUSY_DONE_MARK_SECONDS = 8;
const COMMAND_DONE_NOTICE_SECONDS = 12;
import { applySkin, shellPreferences, skinPreferences, USER_STYLE } from './skin';
import { COLOR_VARS, shellFamily, skinDraft } from './skin-parts';
import { applyTheme, systemContrastColors, TERMINAL_CONTRAST } from './theme';
import type {
    AppInfo,
    Environment,
    EnvChangedEvent,
    FontFamily,
    Inventory,
    LanguageOption,
    Preferences,
    PreferencesPayload,
    SavedTab,
    ShownTab,
    Skin,
    SkinEntry,
    TabClosedEvent,
    TabSummary,
    ThemePreset,
    ToolSuggestion,
    TranslationCatalog
} from './types';

class AppStore {
    tabs = $state<TabSummary[]>([]);
    activeTabId = $state<string | null>(null);
    /** Todos los detectados, también los ocultos: Ajustes los vuelve a activar. */
    detectedEnvironments = $state<Environment[]>([]);
    preferences = $state<Preferences | null>(null);
    environments = $derived.by(() => {
        const hidden = new Set(this.preferences?.hiddenEnvironmentIds.split(','));
        return this.detectedEnvironments.filter((environment) => !hidden.has(environment.id));
    });
    /** Los valores de fábrica, para poder enseñar de qué se está saliendo. */
    defaults = $state<Preferences | null>(null);
    themes = $state<ThemePreset[]>([]);
    skins = $state<SkinEntry[]>([]);
    /** El tema instalable que se está probando, aún sin guardar. */
    skinTrial = $state<{ id: string; style: string; seconds: number } | null>(null);
    private skinTrialTimer: number | undefined;
    /** El tema que se hace en el editor de Ajustes. Está aquí para no perderlo
     *  al cerrar Ajustes. `saved`: cómo se guardó; `live`: se ve en la ventana. */
    skinDraft = $state<{ skin: Skin; saved: string; first: string; isNew: boolean; style: string; live: boolean } | null>(null);
    /** El tema instalable que se ve ahora. */
    skin = $derived.by(() => {
        if (this.skinDraft?.live) return { builtin: false, ...this.skinDraft.skin };
        const id = this.skinTrial?.id ?? this.preferences?.skinId;
        const found = this.skins.find((skin) => skin.id === id);
        return found ? this.inLanguage(found) : null;
    });
    /** Los de fábrica llevan en su archivo sus nombres en español. */
    inLanguage(skin: SkinEntry): SkinEntry {
        return skin.builtin ? { ...skin, menus: Object.fromEntries(Object.entries(skin.menus).map(([id, menu]) => [id, { ...menu, label: this.t(`skin.menu.${id}`, menu.label) }])), styles: skin.styles.map((style) => ({ ...style, name: this.t(`skin.style.${style.id}`, style.name) })) } : skin;
    }
    /** Su estilo: vacío, el original; `user`, los colores del usuario. */
    skinStyle = $derived.by(() => (this.skinDraft?.live ? this.skinDraft.style : undefined) ?? this.skinTrial?.style ?? this.preferences?.skinStyle ?? '');
    /** Las preferencias con las que se pinta: encima, los colores del tema. */
    painted = $derived.by(() => {
        if (!this.preferences) return this.preferences;
        const painted = skinPreferences(this.preferences, this.skin, this.skinStyle, this.themes);
        return this.contrast ? { ...painted, ...this.contrast, themeHighContrast: false } : painted;
    });

    /** Los colores del tema de contraste de Windows, si hay uno puesto. */
    private systemColors = $state<ReturnType<typeof systemContrastColors>>(null);
    /** Los mismos, si se usan (`systemContrast`). */
    private contrast = $derived(this.preferences?.systemContrast === false ? null : this.systemColors);
    /** Con ellos ningún tema mete los colores fijos de sus piezas, igual que en
     *  alto contraste. */
    private unpainted = $derived.by(() => this.preferences && (this.contrast
        ? { ...this.preferences, themeHighContrast: true, themeParts: {}, themeShells: {} }
        : this.preferences));

    /** Windows dice que hay un lector de pantalla. */
    private screenReader = $state(false);
    readonly readsAloud = $derived.by(() => {
        const mode = this.preferences?.screenReader ?? 'auto';
        return mode === 'auto' ? this.screenReader : mode === 'on';
    });
    readonly terminalContrast = $derived(this.contrast ? TERMINAL_CONTRAST.aaa : TERMINAL_CONTRAST[this.preferences?.terminalContrast ?? 'aa']);

    /** Lo de accesibilidad que manda Windows. Puede cambiar con la ventana
     *  abierta: se vuelve a mirar al entrar en ella. */
    async readSystemAccessibility(): Promise<void> {
        const colors = systemContrastColors();
        if (JSON.stringify(colors) !== JSON.stringify(this.systemColors)) {
            this.systemColors = colors;
            this.paint();
        }
        this.screenReader = await api.screenReaderActive().catch(() => false);
    }
    fonts = $state<FontFamily[]>([]);
    languages = $state<LanguageOption[]>([]);
    catalog = $state<TranslationCatalog>({ language: 'es', strings: {} });
    appInfo = $state<AppInfo | null>(null);
    /** Imagen a la izquierda del banner: el logo de la app o la propia como
     *  `data:` (`syncBannerImage`). */
    bannerImageUrl = $state<string>(defaultBannerLogo);
    /** Motivo por el que no se pudo leer la imagen propia (Ajustes lo muestra). */
    bannerImageError = $state<string | null>(null);
    private bannerImagePath: string | null = null;
    /** Entornos que ya han terminado de detectarse. Mientras es falso, el
     *  selector enseña "Detectando…" en vez de una lista incompleta. */
    environmentsLoaded = $state(false);
    /** Lo que sabemos del sistema tras la detección completa. Null hasta que
     *  termina: al arrancar solo se han mirado las shells nativas. */
    inventory = $state<Inventory | null>(null);
    /** Quien espera a que llegue ese inventario (`whenInventory`). */
    private inventoryWaiters: Array<() => void> = [];
    /** La última sugerencia de instalación por pestaña, para poder ofrecerla
     *  sin repetirla. */
    suggestions = $state<Record<string, ToolSuggestion>>({});

    /** Qué pestaña ocupa cada casilla de la rejilla, en orden. Con una sola
     *  casilla es la vista normal: manda `activeTabId` y esto no se usa. */
    panes = $state<string[]>([]);

    /** El explorador lateral está a la vista. */
    explorerVisible = $state(false);
    /** El chat lateral con los agentes de IA está a la vista (a la derecha). */
    agentChatVisible = $state(false);
    /** Pregunta que el modo consejero deja preparada en el chat (sin
     *  mandarla): el chat la recoge al abrirse y la vacía. */
    /** Una pregunta preparada para el chat. `help`: viene del aviso de ayuda
     *  con IA y va al chat de ayuda (24-11). */
    agentChatDraft = $state<{ text: string; withContext: boolean; help?: boolean } | null>(null);

    /** Nombres puestos a mano. Viven en la interfaz porque el backend reescribe
     *  la etiqueta al cambiar de shell, y ese cambio no debe borrar el nombre. */
    tabNames = $state<Record<string, string>>({});
    /** Pestaña con el campo de renombrar abierto (doble clic, F2 o la paleta). */
    renamingTabId = $state<string | null>(null);
    /** Colores puestos a mano, igual que los nombres: solo de la interfaz. */
    tabColors = $state<Record<string, TabColor>>({});
    /** Pestañas ocupadas (26-11): la orden larga que corre en cada una, con el
     *  nombre y el color que se le pusieron solos. Al terminar quedan un rato
     *  como `ok` o `failed` (la marca de «terminado») y se borran. */
    busyTabs = $state<Record<string, BusyTab>>({});
    /** Avisos de «la orden de otra pestaña terminó», el más nuevo al final. */
    commandDoneNotices = $state<CommandDoneNotice[]>([]);
    /** Lleva la cuenta del turno de colores de las órdenes sin tipo. */
    private busyTurn = 0;
    private busyTimers = new Map<string, ReturnType<typeof setTimeout>>();
    /** Las pestañas que juntó la vista de vigilancia: solo esa vista se
     *  deshace sola; una división hecha a mano no se toca. */
    private watchSet = new Set<string>();
    private noticeSeq = 0;
    /** Órdenes escritas en todas las pestañas, la más reciente al final (ver
     *  `command-history.ts`: qué entra y qué no). */
    commandHistory = $state<string[]>([]);

    /** Evita que un refresco lento de entornos pueda devolver la lista a un
     *  estado anterior si el usuario pulsa refrescar varias veces. */
    private environmentRequest = 0;
    /** Los clics rápidos comparten la misma detección IPC. Así el botón no
     *  deja varias sondas compitiendo ni puede quedarse en «Detectando…» si
     *  el backend serializa las peticiones. */
    private environmentRefreshPromise: Promise<void> | null = null;
    /** Identifica intentos de cambio de shell para ignorar respuestas IPC
     *  atrasadas si el usuario inicia otro cambio en la misma pestaña. */
    private environmentSwitchRequest = 0;
    /** El backend reemplaza una PTY por pestaña: serializar por tab preserva
     *  el orden, pero no bloquea cambios independientes en otras terminales. */
    private readonly enqueueEnvironmentSwitch = createKeyedSerialQueue<string>();
    /** Las preferencias se guardan en orden: dos clics rápidos no deben hacer
     *  que la respuesta vieja pise el cambio más reciente. */
    private preferencesSaveQueue: Promise<void> = Promise.resolve();
    /** Las aperturas rápidas de Ajustes no deben aplicar una respuesta vieja
     *  después de una lectura más reciente del backend. */
    private preferencesReloadRequest = 0;
    /** Un ciclo de paneles en curso debe terminar antes de aceptar otro: abrir
     *  pestañas faltantes es asíncrono y dos ciclos simultáneos duplicaban la
     *  cantidad de terminales. */
    private paneCyclePromise: Promise<void> | null = null;
    /** Crear y cerrar son IPC asíncronos. Mantenerlos en una sola cola evita
     *  que un cierre rápido se ejecute antes de que la pestaña nueva haya
     *  terminado de registrarse en el frontend. */
    private tabLifecycleQueue: Promise<void> = Promise.resolve();

    activeTab = $derived(this.tabs.find((tab) => tab.id === this.activeTabId) ?? null);

    /** Traduce una clave con su respaldo en español escrito en el propio
     *  componente, igual que hacía `t()` en el backend. */
    t(key: string, fallback: string): string {
        let text = this.catalog.strings[key] ?? fallback;
        // Los atajos se cambian en Ajustes: un texto que los nombre lleva
        // `{shortcutNewTab}` y enseña el que tiene el usuario (27-12).
        if (this.preferences && text.includes('{shortcut')) {
            text = fillShortcuts(text, this.preferences as unknown as Record<string, unknown>, formatShortcut,
                this.catalog.strings['firstSteps.noShortcut'] ?? 'sin atajo');
        }
        // Los catálogos son compartidos, pero la identidad es bidireccional:
        // Windows tampoco debe heredar LTerminal de un texto común.
        return platformBrandText(text, this.appInfo?.platform, this.appInfo?.name);
    }

    async load(): Promise<void> {
        const [list, prefs, info] = await Promise.all([
            api.listTabs(),
            api.getPreferences(),
            api.getAppInfo()
        ]);

        this.tabs = list.tabs;
        this.activeTabId = list.activeTabId;
        this.appInfo = info;
        await this.syncWindowDecorations(prefs.preferences);
        this.applyPayload(prefs);
        // El tamaño inicial es una preferencia de arranque, no una orden que
        // deba reaplicarse cada vez que se guarda otro ajuste.
        void api.setWindowMaximized(prefs.preferences.startMaximized).catch((error) => {
            console.debug('[AppStore] no se pudo aplicar el tamaño inicial', error);
        });

        await this.restoreTabs();

        // La detección de entornos habla con el sistema (`where`, el PATH del
        // registro) y puede tardar. No se espera: las pestañas ya funcionan.
        void this.loadEnvironments();
    }

    async loadEnvironments(): Promise<void> {
        const request = ++this.environmentRequest;
        try {
            const inventory = await api.listEnvironments(this.activeTabId ?? undefined);
            if (request !== this.environmentRequest) return;
            this.detectedEnvironments = inventory.envs;
            this.environmentsLoaded = true;
        } catch (error) {
            if (request === this.environmentRequest) {
                this.environmentsLoaded = true;
                console.error('[AppStore] environment load failed', error);
            }
        }
    }

    async refreshEnvironments(): Promise<void> {
        if (this.environmentRefreshPromise) return this.environmentRefreshPromise;
        const request = ++this.environmentRequest;
        this.environmentsLoaded = false;
        const refresh = (async () => {
            try {
                const inventory = await api.refreshEnvironments(this.activeTabId ?? undefined);
                if (request !== this.environmentRequest) return;
                this.detectedEnvironments = inventory.envs;
                this.environmentsLoaded = true;
            } catch (error) {
                if (request === this.environmentRequest) {
                    this.environmentsLoaded = true;
                    console.error('[AppStore] environment refresh failed', error);
                }
                throw error;
            }
        })();
        this.environmentRefreshPromise = refresh;
        try {
            await refresh;
        } finally {
            if (this.environmentRefreshPromise === refresh) this.environmentRefreshPromise = null;
        }
    }

    /** Lo llama el evento `envs-updated`, cuando la detección completa (WSL,
     *  Docker, ADB, lenguajes) termina en segundo plano. */
    applyInventory(inventory: Inventory): void {
        this.inventory = inventory;
        this.detectedEnvironments = inventory.envs;
        this.environmentsLoaded = true;
        const waiters = this.inventoryWaiters;
        this.inventoryWaiters = [];
        for (const resolve of waiters) resolve();
        void this.openWaitingTabs();
    }

    // ---- Las pestañas de la última vez (`restoreTabs`) ----

    /** Las que aún no se han abierto: esperan a que se detecte su entorno. */
    private waitingTabs = $state<Array<SavedTab & { at: number }>>([]);
    /** El puesto que tenía cada una, para dejarlas en su orden. */
    private savedOrder = new Map<string, number>();
    private savedPanes: number[] = [];

    private async restoreTabs(): Promise<void> {
        const saved = await api.restoringTabs();
        if (!saved) return;
        this.savedPanes = saved.panes;
        this.waitingTabs = saved.tabs
            .map((tab, at) => ({ ...tab, at }))
            .filter(({ at }) => at !== saved.opened || saved.standIn);
        this.settleTab(saved.openedId, { ...saved.tabs[saved.opened], at: saved.opened });
        void this.openWaitingTabs();
    }

    private settleTab(id: string, saved: SavedTab & { at: number }): void {
        this.savedOrder.set(id, saved.at);
        if (saved.name) this.renameTab(id, saved.name);
        if (saved.color) this.setTabColor(id, saved.color as TabColor);
    }

    /** Abre, detrás de la que se usa, las que ya se pueden. Su shell no
     *  arranca hasta que se miran: recuperar veinte no retrasa la ventana. */
    private openWaitingTabs(): Promise<void> {
        return this.enqueueTabLifecycle(async () => {
            for (const saved of [...this.waitingTabs]) {
                const known = !saved.envId || this.environments.some(({ id }) => id === saved.envId);
                if (!known) continue;
                const standIn = [...this.savedOrder].find(([, at]) => at === saved.at)?.[0];
                if (standIn && this.tabs.some(({ id }) => id === standIn) && !this.usedTabs.has(standIn)) {
                    // Le guardaba el sitio la shell de fábrica.
                    this.waitingTabs = this.waitingTabs.filter(({ at }) => at !== saved.at);
                    void this.switchEnvironment(standIn, saved.envId!);
                    continue;
                }
                const split = this.savedPanes.includes(saved.at) ? this.savedPanes.length : undefined;
                const created = await api.createTab(saved.envId ?? undefined, split, saved.cwd);
                if (!created) continue;
                this.settleTab(created.id, saved);
                const place = (id: string) => this.savedOrder.get(id) ?? Number.MAX_SAFE_INTEGER;
                this.tabs = [...this.tabs, created].sort((a, b) => place(a.id) - place(b.id));
                this.waitingTabs = this.waitingTabs.filter(({ at }) => at !== saved.at);
                if (this.activeTabId) await api.activateTab(this.activeTabId);
            }
            const panes = this.savedPanes.map((at) => [...this.savedOrder].find(([, place]) => place === at)?.[0]);
            if (panes.length < 2 || !panes.every((id) => this.tabs.some((tab) => tab.id === id))) return;
            this.savedPanes = [];
            // Si mientras tanto dividió la vista a su gusto, se queda la suya.
            if (this.panes.length < 2) this.panes = panes as string[];
        });
    }

    /** Lo que hay que recordar, en el orden de la barra. */
    get shownTabs(): ShownTab[] {
        const panes = this.panes.length > 1 ? this.panes : [];
        return [
            ...this.tabs.map(({ id, envId }) => ({
                id,
                // Solo para que el guardado se entere del cambio de entorno: el
                // bueno, con su carpeta, lo pone el backend.
                envId,
                name: this.tabNames[id] ?? null,
                color: this.tabColors[id] ?? null,
                split: panes.includes(id),
                active: id === this.activeTabId,
            })),
            ...this.waitingTabs.map(({ at, ...saved }) => ({
                ...saved,
                id: null,
                split: this.savedPanes.includes(at),
                active: false,
            })),
        ];
    }

    /** Las cerradas en esta ventana, la última al final. */
    closedTabs = $state<SavedTab[]>([]);

    /** Vuelve a abrir la última, donde estaba y con su nombre y su color. */
    async reopenTab(): Promise<boolean> {
        const saved = this.closedTabs.at(-1);
        if (!saved) return false;
        this.closedTabs = this.closedTabs.slice(0, -1);
        const id = await this.createTab(saved.envId ?? undefined, undefined, saved.cwd);
        if (!id) return this.reopenTab();
        this.renameTab(id, saved.name ?? '');
        this.setTabColor(id, saved.color as TabColor | null);
        return true;
    }

    // ---- Órdenes en marcha (`closeWarning`) ----

    /** La orden que corre en cada pestaña, según las marcas de su shell. */
    private readonly running = new Map<string, string>();
    /** En las que ya se ha escrito alguna orden. */
    private readonly usedTabs = new Set<string>();

    noteRunning(tabId: string, command: string | null): void {
        const changed = this.running.has(tabId) !== (command !== null);
        if (command === null) this.running.delete(tabId);
        else {
            this.running.set(tabId, command);
            this.usedTabs.add(tabId);
        }
        if (changed) void api.tabRunning(tabId, command !== null);
    }

    private askToCut(id: string, title: string, commands: string[]): Promise<boolean> {
        return this.ask({
            id,
            title,
            text: this.t('close.askText', 'Lo que está en marcha se cortará:'),
            detail: commands.join('\n'),
            yes: this.t('queue.closeAnyway', 'Cerrar de todas formas'),
            never: () => void this.savePreferences({ closeWarning: false }),
        });
    }

    /** La ventana se quiere cerrar con órdenes en marcha. */
    async askCloseWindow(): Promise<void> {
        const commands = this.tabs
            .filter(({ id }) => this.running.has(id))
            .map((tab) => `${this.tabTitle(tab)}: ${this.running.get(tab.id)}`);
        const title = this.t('close.windowTitle', '¿Cerrar WTerminal?');
        if (await this.askToCut('close-window', title, commands)) await api.closeWindow();
        // La próxima vez se vuelve a preguntar.
        else await api.keepInstallQueueOpen();
    }

    /** Resuelve cuando llega el primer inventario detectado (con las IA y los
     *  lenguajes), o a los `timeoutMs` si no llega: al arrancar solo se ven
     *  las shells nativas. Devuelve si ya hay inventario. */
    whenInventory(timeoutMs: number): Promise<boolean> {
        if (this.inventory) return Promise.resolve(true);
        return new Promise((resolve) => {
            const done = () => {
                clearTimeout(timer);
                resolve(this.inventory !== null);
            };
            const timer = setTimeout(() => {
                this.inventoryWaiters = this.inventoryWaiters.filter((waiter) => waiter !== done);
                resolve(false);
            }, timeoutMs);
            this.inventoryWaiters.push(done);
        });
    }

    /** Lo llama el evento `env-changed`: el backend confirma la etiqueta real
     *  de la sesión nueva. */
    applyEnvironmentChange(event: EnvChangedEvent): void {
        this.tabs = this.tabs.map((tab) =>
            tab.id === event.tabId ? { ...tab, envId: event.id, label: event.label } : tab
        );
        // La sesión nueva empieza limpia: lo que faltaba en la anterior no tiene
        // por qué faltar aquí.
        this.dismissSuggestion(event.tabId);
    }

    noteSuggestion(tabId: string, suggestion: ToolSuggestion): void {
        this.suggestions = { ...this.suggestions, [tabId]: suggestion };
    }

    dismissSuggestion(tabId: string): void {
        const { [tabId]: _removed, ...rest } = this.suggestions;
        this.suggestions = rest;
    }

    /** La herramienta que falta para lo que se acaba de pedir desde un panel
     *  (clonar sin Git, entrar en GitHub sin gh…): se pregunta con un popup
     *  que la instala directamente (20-12, Romen: «no solo informar al
     *  usuario, si no aparecer un popup, con las opciones de siempre, sí, no,
     *  más tarde y no volver a mostrar, ofreciendo instalar dicha herramienta
     *  directamente, para no buscarla»). */
    toolPrompt = $state<ToolPrompt | null>(null);
    /** «Más tarde»: no se vuelve a preguntar por esa herramienta en esta sesión. */
    private toolPromptLater = new Set<string>();

    /** `true` si se abrió el popup. No se abre si el aviso está apagado, si
     *  ya se dejó para luego o si ya hay otro abierto. */
    offerToolInstall(suggestion: ToolSuggestion, reason = '', asked = false): boolean {
        if (this.toolPrompt) return false;
        // `asked`: lo pidió el usuario con un botón; entonces no cuenta lo
        // que se dejó para luego ni el aviso apagado.
        if (!asked && (this.preferences?.suggestMissingTools === false || this.toolPromptLater.has(suggestion.tool))) return false;
        this.toolPrompt = { suggestion, reason };
        return true;
    }

    /** Instalaciones lanzadas desde la app que aún no han terminado: pestaña
     *  → acción. Al acabar su orden se repite la detección de esa herramienta
     *  y de los entornos (20-12, Romen: «al instalar cualquier cosa, desde
     *  entorno y dependencias, programar automáticamente una detección, pues
     *  a falta de git, aunque lo instales, no lo usará la terminal hasta que
     *  no repitas la detección y lo añada a la lista de herramientas»). */
    private pendingInstalls = new Map<string, string>();
    /** La herramienta que se está volviendo a detectar ahora mismo, o null. */
    redetecting = $state<string | null>(null);

    trackInstall(tabId: string, actionId: string): void {
        this.pendingInstalls.set(tabId, actionId);
    }

    /** Terminó una orden en `tabId`. Si era una instalación de la app, se
     *  vuelve a detectar lo que cambió (salvo que se haya apagado en Ajustes). */
    noteCommandFinished(tabId: string, exitCode: number | null = null): void {
        const actionId = this.pendingInstalls.get(tabId);
        if (!actionId) return;
        this.pendingInstalls.delete(tabId);
        window.dispatchEvent(new CustomEvent(api.INSTALL_FINISHED_EVENT, { detail: { tabId, actionId, exitCode } }));
        if (this.preferences?.autoDetectAfterInstall === false) return;
        void this.redetectAfterInstall(actionId);
    }

    /** La comprobación de la familia de la acción (PATH persistente, carpetas
     *  de programas y búsquedas de `which` al día) y la lista de entornos. Es
     *  lo que hace «Repetir detección» para esa herramienta, sin repasar todo
     *  el catálogo. */
    async redetectAfterInstall(actionId: string): Promise<void> {
        this.redetecting = actionId;
        try {
            await api.checkInstallAction(actionId);
            await this.refreshEnvironments();
            window.dispatchEvent(new CustomEvent(api.INSTALL_REDETECTED_EVENT, { detail: { actionId } }));
        } catch {
            // Sin detección nueva se queda como estaba: «Repetir detección»
            // en Entorno y dependencias sigue a mano.
        } finally {
            if (this.redetecting === actionId) this.redetecting = null;
        }
    }

    /** La pregunta a la vista (`ConfirmDialog`), o null. */
    question = $state<(Question & { answer: (yes: boolean) => void }) | null>(null);

    /** Pregunta y espera la respuesta. Una pregunta nueva cancela la anterior. */
    ask(question: Question): Promise<boolean> {
        this.question?.answer(false);
        return new Promise((resolve) => {
            this.question = {
                ...question,
                answer: (yes) => {
                    this.question = null;
                    resolve(yes);
                },
            };
        });
    }

    closeToolPrompt(later = false): void {
        if (later && this.toolPrompt) this.toolPromptLater.add(this.toolPrompt.suggestion.tool);
        this.toolPrompt = null;
    }

    /** Las pestañas que se están viendo ahora mismo: las casillas de la rejilla
     *  si hay división, y si no, solo la activa. */
    get visibleTabs(): string[] {
        if (this.panes.length < 2) return this.activeTabId ? [this.activeTabId] : [];
        return this.panes;
    }

    /** Mueve una pestaña dentro de la barra. La cuadrícula dividida conserva
     *  las mismas terminales visibles, pero adopta también el nuevo orden para
     *  que arrastrar una pestaña cambie de sitio su terminal en pantalla. */
    reorderTab(tabId: string, targetId: string, after = false): void {
        if (tabId === targetId) return;
        const from = this.tabs.findIndex((tab) => tab.id === tabId);
        const target = this.tabs.findIndex((tab) => tab.id === targetId);
        if (from === -1 || target === -1) return;

        const reordered = [...this.tabs];
        const [moved] = reordered.splice(from, 1);
        const targetAfterRemoval = reordered.findIndex((tab) => tab.id === targetId);
        reordered.splice(targetAfterRemoval + (after ? 1 : 0), 0, moved);
        this.tabs = reordered;

        if (this.panes.length > 1) {
            const visible = new Set(this.panes);
            this.panes = reordered
                .map((tab) => tab.id)
                .filter((id) => visible.has(id));
        }
    }

    /** Rota entre 1, 2, 3 y 4 casillas.
     *
     *  Las casillas que no tengan pestaña con la que llenarse la abren: pedir
     *  «ver cuatro a la vez» y que no pase nada porque solo hay una pestaña no
     *  es una limitación que el usuario tenga por qué conocer. Se abren en el
     *  entorno de la pestaña activa, que es lo que estaba usando.
     *
     *  Volver a una casilla no cierra nada — las pestañas siguen en la barra,
     *  solo deja de verse más de una a la vez. */
    async cyclePanes(): Promise<void> {
        if (this.paneCyclePromise) return this.paneCyclePromise;
        const operation = this.cyclePanesOnce().catch((error) => {
            console.error('[AppStore] pane cycle failed', error);
        });
        this.paneCyclePromise = operation;
        try {
            await operation;
        } finally {
            if (this.paneCyclePromise === operation) this.paneCyclePromise = null;
        }
    }

    /** Establece directamente el número de casillas visibles. Se usa por la
     *  consola interna (`:panes 1|2|3|4`) y por el botón «Separar». Va directo
     *  al número pedido: pasar por el ciclo abría pestañas de las casillas
     *  intermedias aunque se pidiera volver a una sola. */
    async setPaneCount(count: number): Promise<void> {
        const target = Math.min(MAX_PANES, Math.max(1, Math.trunc(count)));
        await this.paneCyclePromise;
        const current = this.panes.length < 2 ? 1 : this.panes.length;
        if (current === target) return;
        const operation = this.applyPaneCount(target).catch((error) => {
            console.error('[AppStore] pane count failed', error);
        });
        this.paneCyclePromise = operation;
        try {
            await operation;
        } finally {
            if (this.paneCyclePromise === operation) this.paneCyclePromise = null;
        }
    }

    /** Saca una pestaña de la rejilla sin cerrarla ni tocar las demás. Si era
     *  la activa se pasa a otra casilla: lo que se pidió es dejar de verla. */
    removeFromPanes(tabId: string): void {
        if (this.panes.length < 2 || !this.panes.includes(tabId)) return;
        const rest = this.panes.filter((id) => id !== tabId);
        this.panes = rest.length < 2 ? [] : rest;
        if (this.activeTabId === tabId) void this.activateTab(rest[0]);
    }

    /** Pone una pestaña que no se ve junto a las que sí, sin abrir ninguna. */
    addToPanes(tabId: string): void {
        if (!this.canAddToPanes(tabId)) return;
        const base = this.panes.length >= 2 ? this.panes : [this.activeTabId as string];
        this.panes = [...base, tabId];
    }

    canAddToPanes(tabId: string): boolean {
        if (!this.tabs.some((tab) => tab.id === tabId)) return false;
        if (this.panes.length >= 2) return this.panes.length < MAX_PANES && !this.panes.includes(tabId);
        return Boolean(this.activeTabId) && this.activeTabId !== tabId;
    }

    private async cyclePanesOnce(): Promise<void> {
        const actual = this.panes.length < 2 ? 1 : this.panes.length;
        await this.applyPaneCount((actual % MAX_PANES) + 1);
    }

    private async applyPaneCount(siguiente: number): Promise<void> {
        if (siguiente < 2) {
            this.panes = [];
            return;
        }
        // La que estaba en uso manda el orden y se queda en la primera casilla.
        // Hay que anotarla antes: abrir una pestaña la activa, y sin esto la
        // recién creada se colaría delante de aquella en la que se estaba.
        const primera = this.activeTabId;
        const entorno = this.activeTab?.envId ?? undefined;
        const faltan = siguiente - this.tabs.length;
        // Establecer el diseño de rejilla antes de abrir pestañas faltantes
        // para que las nuevas nazcan directamente con la medida dividida.
        const ordenInicial = [...(primera ? [primera] : []), ...this.tabs.map((tab) => tab.id)];
        const unicasIniciales: string[] = [];
        for (const id of ordenInicial) {
            if (!unicasIniciales.includes(id)) unicasIniciales.push(id);
        }
        if (unicasIniciales.length >= 2) {
            this.panes = unicasIniciales.slice(0, siguiente);
        }

        for (let i = 0; i < faltan; i++) {
            const createdId = await this.createTab(entorno, siguiente);
            // `createTab` activa la nueva pestaña, pero hasta ahora la rejilla
            // seguía en modo de una sola casilla cuando solo existía una
            // pestaña. Eso hacía que el banner naciera completo y luego solo
            // se redimensionaran las dos casillas. Incorporar el identificador
            // recién creado inmediatamente garantiza que su primer xterm ya
            // se monta dentro de la rejilla compacta.
            if (primera && createdId) {
                const nextPanes = [...this.panes.filter((id) => id !== createdId), createdId];
                this.panes = nextPanes.slice(0, siguiente);
            }
        }
        if (primera) await this.activateTab(primera);
        const orden = [...(primera ? [primera] : []), ...this.tabs.map((tab) => tab.id)];
        const unicas: string[] = [];
        for (const id of orden) {
            if (!unicas.includes(id)) unicas.push(id);
        }
        // Puede quedarse corto si abrir una pestaña falló; con menos de dos la
        // división no aporta nada.
        this.panes = unicas.length < 2 ? [] : unicas.slice(0, siguiente);
    }

    /** Navega entre casillas según el atajo direccional configurable. */
    navigatePaneDirection(direction: 'left' | 'right' | 'up' | 'down'): void {
        const visible = this.visibleTabs;
        if (!this.activeTabId) return;
        // En vista de una sola terminal, una dirección navega por todas las
        // pestañas. En vista dividida conserva la navegación espacial.
        if (visible.length < 2) {
            if (this.tabs.length < 2) return;
            const current = this.tabs.findIndex((tab) => tab.id === this.activeTabId);
            const forward = direction === 'right' || direction === 'down';
            const target = (current + (forward ? 1 : -1) + this.tabs.length) % this.tabs.length;
            void this.activateTab(this.tabs[target].id);
            return;
        }
        const current = visible.indexOf(this.activeTabId);
        if (current === -1) return;

        let target = current;
        const count = visible.length;

        if (count === 2) {
            target = current === 0 ? 1 : 0;
        } else if (count === 3) {
            if (current === 0) {
                target = (direction === 'right' || direction === 'left') ? 1 : 2;
            } else if (current === 1) {
                target = (direction === 'left' || direction === 'right') ? 0 : 2;
            } else if (current === 2) {
                target = direction === 'right' ? 1 : 0;
            }
        } else if (count >= 4) {
            switch (current) {
                case 0:
                    target = (direction === 'right' || direction === 'left') ? 1 : 2;
                    break;
                case 1:
                    target = (direction === 'left' || direction === 'right') ? 0 : 3;
                    break;
                case 2:
                    target = (direction === 'right' || direction === 'left') ? 3 : 0;
                    break;
                case 3:
                    target = (direction === 'left' || direction === 'right') ? 2 : 1;
                    break;
            }
        }

        if (target !== current && visible[target]) {
            void this.activateTab(visible[target]);
        }
    }

    /** Mantiene la rejilla coherente cuando la lista de pestañas cambia: una
     *  casilla que apunte a una pestaña cerrada dejaría un hueco negro. */
    private syncPanes(): void {
        if (this.panes.length === 0) return;
        const vivas = this.panes.filter((id) => this.tabs.some((tab) => tab.id === id));
        // Si quedan menos de dos, la división ya no aporta nada.
        this.panes = vivas.length < 2 ? [] : vivas;
    }

    async createTab(envId?: string, paneCount?: number, cwd?: string | null): Promise<string | null> {
        return this.enqueueTabLifecycle(async () => {
            const created = await api.createTab(envId, paneCount, cwd);
            if (!created) return null;
            const previousActiveTabId = this.activeTabId;
            this.tabs = [...this.tabs, created];
            this.activeTabId = created.id;
            // Cuando una división abre una pestaña nueva, actualizar `tabs` y
            // `panes` por separado deja un frame en el que Svelte monta el
            // TerminalPane ocupando toda la ventana. Ese xterm envía su primer
            // resize con el ancho completo y, un frame después, recibe el ancho
            // dividido mientras `cmd` aún ejecuta el inicializador. ConPTY
            // puede reenvolver el banner en esa matriz intermedia y el prompt
            // queda fuera del repintado. Publicar la casilla nueva en la misma
            // actualización evita esa geometría transitoria.
            const requestedPaneCount = paneCount
                ? Math.min(MAX_PANES, Math.max(2, Math.trunc(paneCount)))
                : 1;
            if (requestedPaneCount > 1) {
                const existing = this.panes.length >= 2
                    ? this.panes
                    : (previousActiveTabId ? [previousActiveTabId] : []);
                const nextPanes = [...existing.filter((id) => id !== created.id), created.id]
                    .slice(0, requestedPaneCount);
                if (nextPanes.length >= 2) this.panes = nextPanes;
            }
            return created.id;
        });
    }

    /** Trae al frente la pestaña donde un panel ha acabado escribiendo, que no
     *  siempre es la que lo pidió: desde un REPL la acción se manda a una shell
     *  de verdad, y el backend puede haber tenido que abrirla. */
    async adoptTab(tabId: string, created: boolean): Promise<void> {
        // Una pestaña que creó el backend no está en la lista todavía: se pide
        // entera en vez de inventarse su etiqueta, que la decide él.
        if (created || !this.tabs.some((tab) => tab.id === tabId)) {
            const list = await api.listTabs();
            this.tabs = list.tabs;
        }
        await this.activateTab(tabId);
    }

    /** Una pestaña que creó el backend, sin quitar de delante la que se usa: lo
     *  que se esté tecleando sigue yendo a su sitio. */
    async addTabBehind(tabId: string): Promise<void> {
        const list = await api.listTabs();
        this.tabs = list.tabs;
        if (this.activeTabId) await api.activateTab(this.activeTabId);
        else await this.activateTab(tabId);
    }

    async activateTab(tabId: string): Promise<void> {
        if (this.activeTabId === tabId) return;
        this.activeTabId = tabId;
        await api.activateTab(tabId);
    }

    async closeTab(tabId: string): Promise<void> {
        const command = this.running.get(tabId);
        if (command && this.preferences?.closeWarning !== false) {
            const title = this.t('close.tabTitle', '¿Cerrar la pestaña?');
            if (!await this.askToCut('close-tab', title, [command])) return;
        }
        await this.enqueueTabLifecycle(async () => {
            await api.closeTab(tabId);
        });
    }

    /** El nombre que se enseña: el puesto a mano, el de la orden larga que
     *  corre o el del entorno. */
    tabTitle(tab: TabSummary): string {
        const busy = this.busyTabs[tab.id];
        return this.tabNames[tab.id] ?? (busy?.status === 'running' && busy.label ? busy.label : tab.label);
    }

    /** La clase de terminal de una pestaña (`SHELLS`), para su parte del tema. */
    shellOf(tabId: string): string {
        const envId = this.tabs.find((tab) => tab.id === tabId)?.envId ?? '';
        return shellFamily(this.detectedEnvironments.find(({ id }) => id === envId)?.kind, envId);
    }

    /** `painted` con los colores que el tema da a la terminal de esa pestaña. */
    paintedFor(tabId: string): Preferences | null {
        return this.painted && shellPreferences(this.painted, this.unpainted!, this.skin, this.skinStyle, this.shellOf(tabId));
    }

    /** El color que se enseña: el puesto a mano manda sobre el de la orden. */
    tabColor(tabId: string): TabColor | null {
        const busy = this.busyTabs[tabId];
        return this.tabColors[tabId] ?? (busy?.status === 'running' ? busy.color : null);
    }

    /** Una orden de esta pestaña lleva ya el tiempo de los ajustes: su nombre
     *  y su color mientras corre. Las excepciones (editores, monitores…) solo
     *  cambian el nombre. */
    startBusyTab(tabId: string, command: string): void {
        const prefs = this.preferences;
        if (!prefs || !this.tabs.some((tab) => tab.id === tabId)) return;
        this.clearBusyTimer(tabId);
        const excluded = isExcludedCommand(command, prefs.busyTabExclude ?? DEFAULT_BUSY_TAB_EXCLUDE);
        const label = prefs.busyTabRename === false ? '' : commandLabel(command);
        let color: TabColor | null = null;
        if (prefs.busyTabColor !== false && !excluded) {
            const inUse = Object.entries(this.busyTabs)
                .filter(([id, busy]) => id !== tabId && busy.status === 'running' && busy.color)
                .map(([, busy]) => busy.color as string);
            const choice = chooseBusyColor({
                command,
                categoryColors: prefs.busyTabColors ?? DEFAULT_BUSY_TAB_COLORS,
                rules: prefs.busyTabRules ?? '',
                inUse,
                turn: this.busyTurn,
            });
            if (choice.rotated) this.busyTurn += 1;
            color = choice.color;
        }
        this.busyTabs = { ...this.busyTabs, [tabId]: { command, label, color, excluded, startedAt: Date.now(), status: 'running' } };
    }

    /** La orden terminó: vuelve el nombre de siempre, queda unos segundos la
     *  marca de terminado y, si se pidió, sale de la vista de vigilancia. */
    finishBusyTab(tabId: string, failed: boolean): void {
        const busy = this.busyTabs[tabId];
        if (!busy || busy.status !== 'running') return;
        this.busyTabs = { ...this.busyTabs, [tabId]: { ...busy, status: failed ? 'failed' : 'ok' } };
        this.clearBusyTimer(tabId);
        this.busyTimers.set(tabId, setTimeout(() => {
            this.busyTimers.delete(tabId);
            if (this.busyTabs[tabId]?.status !== 'running') this.dropBusyTab(tabId);
        }, (this.preferences?.busyDoneMarkSeconds ?? BUSY_DONE_MARK_SECONDS) * 1000));
        const prefs = this.preferences;
        if (prefs?.busyTabUngroup === false || !this.watchSet.has(tabId)) return;
        const wait = Math.max(0, Number(prefs?.busyTabUngroupSeconds ?? 5)) * 1000;
        setTimeout(() => this.ungroupFinished(tabId), wait);
    }

    /** Sin rastro: la pestaña se cerró o cambió de entorno. */
    clearBusyTab(tabId: string): void {
        this.clearBusyTimer(tabId);
        this.watchSet.delete(tabId);
        if (this.busyTabs[tabId]) this.dropBusyTab(tabId);
    }

    /** La marca de terminado se quita al ver la pestaña. */
    seenBusyTab(tabId: string): void {
        const busy = this.busyTabs[tabId];
        if (busy && busy.status !== 'running') {
            this.clearBusyTimer(tabId);
            this.dropBusyTab(tabId);
        }
    }

    private dropBusyTab(tabId: string): void {
        const { [tabId]: _removed, ...rest } = this.busyTabs;
        this.busyTabs = rest;
    }

    private clearBusyTimer(tabId: string): void {
        const timer = this.busyTimers.get(tabId);
        if (timer !== undefined) clearTimeout(timer);
        this.busyTimers.delete(tabId);
    }

    /** Las pestañas que siguen en marcha y cuentan para la vigilancia. */
    get runningBusyTabs(): Array<{ id: string; startedAt: number }> {
        return Object.entries(this.busyTabs)
            .filter(([id, busy]) => busy.status === 'running' && !busy.excluded && this.tabs.some((tab) => tab.id === id))
            .map(([id, busy]) => ({ id, startedAt: busy.startedAt }));
    }

    /** El clic en una pestaña. Con «agrupar» encendido, entrar en una ocupada
     *  la enseña junto a las demás en marcha (si no hay ya una división). */
    async openTab(tabId: string): Promise<void> {
        const busy = this.busyTabs[tabId];
        if (this.preferences?.busyTabGroup === true && busy?.status === 'running' && !busy.excluded && this.panes.length < 2) {
            const ids = watchPanes(this.runningBusyTabs, tabId, MAX_PANES);
            if (ids.length >= 2) {
                this.watchSet = new Set(ids);
                this.panes = ids;
            }
        }
        this.seenBusyTab(tabId);
        await this.activateTab(tabId);
    }

    /** «Ver las órdenes en marcha»: todas juntas (hasta cuatro) o, si solo
     *  hay una, esa pestaña. */
    async watchRunningTabs(): Promise<boolean> {
        const running = this.runningBusyTabs;
        if (running.length === 0) return false;
        const current = this.activeTabId && running.some((entry) => entry.id === this.activeTabId) ? this.activeTabId : '';
        const ids = watchPanes(running, current, MAX_PANES);
        if (ids.length >= 2) {
            this.watchSet = new Set(ids);
            this.panes = ids;
        }
        await this.activateTab(ids[0]);
        return true;
    }

    /** La que terminó sale de la vigilancia, salvo si es la que se está
     *  mirando o si la división ya no es la de la vigilancia. */
    private ungroupFinished(tabId: string): void {
        if (!this.watchSet.has(tabId) || this.busyTabs[tabId]?.status === 'running') return;
        if (this.activeTabId === tabId || !this.panes.includes(tabId)) return;
        if (!this.panes.every((id) => this.watchSet.has(id))) {
            this.watchSet.clear();
            return;
        }
        this.watchSet.delete(tabId);
        this.removeFromPanes(tabId);
        if (this.panes.length < 2) this.watchSet.clear();
    }

    /** Aviso en la pestaña que se ve: la orden de otra terminó. */
    pushCommandDone(tabId: string, text: string, failed: boolean): void {
        const id = ++this.noticeSeq;
        this.commandDoneNotices = [...this.commandDoneNotices.filter((notice) => notice.tabId !== tabId), { id, tabId, text, failed }].slice(-3);
        const seconds = this.preferences?.commandDoneNoticeSeconds ?? COMMAND_DONE_NOTICE_SECONDS;
        if (seconds > 0) setTimeout(() => this.dismissCommandDone(id), seconds * 1000);
    }

    dismissCommandDone(id: number): void {
        this.commandDoneNotices = this.commandDoneNotices.filter((notice) => notice.id !== id);
    }

    /** Un nombre vacío devuelve la pestaña al nombre de su entorno. */
    renameTab(tabId: string, name: string): void {
        const { [tabId]: _previous, ...others } = this.tabNames;
        const clean = name.trim().slice(0, MAX_TAB_NAME);
        this.tabNames = clean ? { ...others, [tabId]: clean } : others;
    }

    recordCommand(command: string): void {
        this.commandHistory = rememberCommand(this.commandHistory, command, this.preferences?.commandHistoryMax);
    }

    /** `null` devuelve la pestaña a su aspecto normal. */
    setTabColor(tabId: string, color: TabColor | null): void {
        const { [tabId]: _previous, ...others } = this.tabColors;
        this.tabColors = color && color in TAB_COLORS ? { ...others, [tabId]: color } : others;
    }

    private enqueueTabLifecycle<T>(operation: () => Promise<T>): Promise<T> {
        const next = this.tabLifecycleQueue
            .catch(() => undefined)
            .then(operation);
        this.tabLifecycleQueue = next.then(
            () => undefined,
            () => undefined,
        );
        return next;
    }

    /** Lo llama el evento `tab-closed`: el backend es quien decide de verdad
     *  cuándo desaparece una pestaña. */
    handleTabClosed({ tabId, activeTabId, closed }: TabClosedEvent): void {
        if (closed) {
            const own = { name: this.tabNames[tabId] ?? null, color: this.tabColors[tabId] ?? null };
            this.closedTabs = [...this.closedTabs, { ...closed, ...own }].slice(-20);
        }
        this.running.delete(tabId);
        this.tabs = this.tabs.filter((tab) => tab.id !== tabId);
        this.activeTabId = activeTabId;
        this.renameTab(tabId, '');
        this.setTabColor(tabId, null);
        this.clearBusyTab(tabId);
        this.commandDoneNotices = this.commandDoneNotices.filter((notice) => notice.tabId !== tabId);
        if (this.renamingTabId === tabId) this.renamingTabId = null;
        this.syncPanes();
    }

    /** Devuelve si el backend llegó a abrir la sesión nueva. La etiqueta
     *  definitiva la confirma después el evento `env-changed`. */
    switchEnvironment(tabId: string, envId: string): Promise<boolean> {
        return this.enqueueEnvironmentSwitch(tabId, () => this.performEnvironmentSwitch(tabId, envId));
    }

    private async performEnvironmentSwitch(tabId: string, envId: string): Promise<boolean> {
        const requestId = ++this.environmentSwitchRequest;
        // El cambio de entorno incluye una fase que no forma parte del IPC:
        // la shell nueva tiene que ejecutar su inicializador y pintar el primer
        // bloque. Avisar al renderer antes de invocar permite medir ese tiempo
        // real, no solo los 10–50 ms que tarda el backend en crear el PTY.
        if (typeof window !== 'undefined') {
            window.dispatchEvent(new CustomEvent('winslim:environment-switch-started', {
                detail: { tabId, envId, requestId },
            }));
        }
        try {
            const switched = await api.switchEnvironment(tabId, envId);
            if (typeof window !== 'undefined') {
                // El backend ya retiró la sesión anterior y solicitó la nueva
                // cuando devuelve true. Si rechazó la solicitud, la terminal
                // conserva su sesión y debe recuperar la entrada que quedó en
                // pausa durante el IPC.
                window.dispatchEvent(new CustomEvent(
                    switched ? 'winslim:environment-switch-requested' : 'winslim:environment-switch-cancelled',
                    { detail: { tabId, envId, requestId } },
                ));
            }
            return switched;
        } catch (error) {
            if (typeof window !== 'undefined') {
                window.dispatchEvent(new CustomEvent('winslim:environment-switch-cancelled', {
                    detail: { tabId, envId, requestId },
                }));
            }
            throw error;
        }
    }

    /** Los guardados de preferencias encolados hasta ahora (no los que vengan
     *  después). Para tomar la foto de los ajustes al abrir Ajustes sin que se
     *  cuele el guardado en vuelo de la sesión anterior. */
    preferencesQueuedSoFar(): Promise<void> {
        return this.preferencesSaveQueue;
    }

    /** Espera a que acaben los guardados de preferencias en curso (también
     *  los que se encolen mientras se espera). No lanza si alguno falló. */
    async preferencesSettled(): Promise<void> {
        let queue: Promise<void>;
        do {
            queue = this.preferencesSaveQueue;
            await queue;
        } while (queue !== this.preferencesSaveQueue);
    }

    async savePreferences(patch: Partial<Preferences>): Promise<void> {
        const operation = this.preferencesSaveQueue.then(async () => {
            // Solo en E2E: un guardado lento, para que esté en vuelo al cerrar
            // y volver a abrir Ajustes (build 120).
            const delay = this.appInfo?.e2eSettingsSaveDelayMs ?? 0;
            if (delay > 0) await new Promise((resolve) => setTimeout(resolve, delay));
            if (!this.preferences) return;
            const before = this.preferences;
            const payload = await api.savePreferences({ ...this.preferences, ...patch, ...this.ownColorsStyle(patch) });
            const after = payload.preferences;
            // La imagen cambia el margen del banner: hay que recomponerlo.
            const bannerChanged = before.showSystemBanner !== after.showSystemBanner
                || before.bannerHiddenItems !== after.bannerHiddenItems
                || before.fastfetchColor !== after.fastfetchColor
                || before.skinId !== after.skinId
                || before.skinStyle !== after.skinStyle
                || before.themeHighContrast !== after.themeHighContrast
                || before.bannerImage !== after.bannerImage
                || before.bannerImageColumns !== after.bannerImageColumns;
            await this.syncWindowDecorations(after, before);
            this.applyPayload(payload);
            if (typeof window !== 'undefined') {
                window.dispatchEvent(new CustomEvent('winslim:banner-settings-changed', { detail: { bannerChanged } }));
            }
        });
        // Dejar la cola viva después de un fallo permite que un segundo intento
        // siga guardando, mientras la llamada concreta conserva su error para
        // que el panel pueda mostrarlo.
        this.preferencesSaveQueue = operation.catch((error) => {
            console.error('[AppStore] preference save failed', error);
        });
        return operation;
    }

    /** Elegir un tema de siempre o cambiar un color con un tema instalable puesto
     *  no se vería: su estilo pasa a «Tus colores». */
    private ownColorsStyle(patch: Partial<Preferences>): Partial<Preferences> {
        const now = this.preferences;
        if (!now || !this.skin || 'skinId' in patch || 'skinStyle' in patch || 'themeRecolorAll' in patch) return {};
        const changed = (Object.keys(patch) as (keyof Preferences)[]).some((key) => (['themeId', 'terminalAnsiColors', 'themeParts', 'themeShells'].includes(key) || key in COLOR_VARS)
            && JSON.stringify(patch[key]) !== JSON.stringify(now[key]));
        if (!changed) return {};
        if (this.skinDraft?.live) return {};
        if (this.skinTrial) {
            this.skinTrial.style = USER_STYLE;
            return {};
        }
        return { skinStyle: USER_STYLE };
    }

    private paint(): void {
        applySkin(this.skin, this.skinStyle, this.unpainted);
        if (this.painted) applyTheme(this.painted, this.themes, this.fonts);
    }

    /** Pone un tema instalable a prueba: solo se guarda si se conserva. */
    async trySkin(id: string, style = this.preferences?.skinId === id ? this.preferences.skinStyle : ''): Promise<void> {
        // Una versión nueva del que ya se usa también está por probar.
        if (this.preferences?.skinId === id) await this.savePreferences({ skinId: '' });
        window.clearInterval(this.skinTrialTimer);
        if (this.skinDraft) this.skinDraft.live = false;
        this.skinTrial = { id, style, seconds: SKIN_TRIAL_SECONDS };
        this.paint();
        this.skinTrialTimer = window.setInterval(() => {
            if (!this.skinTrial) return;
            this.skinTrial.seconds -= 1;
            if (this.skinTrial.seconds <= 0) void this.endSkinTrial(false);
        }, 1000);
    }

    async endSkinTrial(keep: boolean): Promise<void> {
        const { id, style } = this.skinTrial ?? {};
        window.clearInterval(this.skinTrialTimer);
        // Guardar antes de soltarlo evita un fotograma con el tema anterior.
        if (keep && id) await this.savePreferences({ skinId: id, skinStyle: style });
        this.skinTrial = null;
        this.paint();
    }

    /** Abre el editor con un tema en blanco, uno tuyo, o la copia de otro. */
    editSkin(from: SkinEntry | null, name: string): void {
        const own = from && !from.builtin;
        const { builtin: _, ...source } = from ? this.inLanguage(from) : { builtin: false };
        const skin = own ? $state.snapshot(source) as Skin : skinDraft(name, this.skins.map(({ id }) => id), from && $state.snapshot(source) as Skin);
        this.skinDraft = { skin, saved: own ? JSON.stringify(skin) : '', first: JSON.stringify(skin), isNew: !own, style: '', live: true };
        this.paint();
    }

    /** Al salir del editor sin nada por guardar, o sin haber tocado nada, el
     *  borrador no se queda ni en la lista ni en la ventana. */
    closeSkinEditor(): void {
        const now = JSON.stringify(this.skinDraft?.skin);
        if (!this.skinDraft || (now !== this.skinDraft.saved && now !== this.skinDraft.first)) return;
        this.showSkinDraft(false);
        this.skinDraft = null;
    }

    async saveSkinDraft(): Promise<void> {
        const draft = this.skinDraft;
        if (!draft) return;
        const skin = $state.snapshot(draft.skin) as Skin;
        [, this.skins] = await api.saveSkin(skin, !draft.isNew);
        draft.isNew = false;
        draft.saved = JSON.stringify(skin);
        this.paint();
    }

    /** Vuelve a pintar tras un cambio en el editor, si se ve en la ventana. */
    showSkinDraft(live = this.skinDraft?.live ?? false): void {
        if (!this.skinDraft || (!live && !this.skinDraft.live)) return;
        this.skinDraft.live = live;
        this.paint();
    }

    /** Deja de usar el tema instalable, esté a prueba o guardado. */
    async clearSkin(): Promise<void> {
        if (this.skinDraft) this.skinDraft.live = false;
        await this.endSkinTrial(false);
        if (this.preferences?.skinId) await this.savePreferences({ skinId: '', skinStyle: '' });
    }

    /** Cambia el estilo del tema instalable en uso. Solo son colores, así que no
     *  hace falta probarlo: a prueba, cambia la prueba; guardado, se guarda. */
    async setSkinStyle(style: string): Promise<void> {
        const shown = this.skinDraft?.live ? this.skinDraft : this.skinTrial;
        if (!shown) return this.savePreferences({ skinStyle: style });
        shown.style = style;
        this.paint();
    }

    /** Los estilos de un tema con colores suyos: el original, los otros y el del
     *  usuario. Sin colores suyos no hay nada que elegir: usa el del usuario. */
    skinStyles(skin: SkinEntry): { id: string; label: string }[] {
        if (!skin.styles.length && !Object.keys(skin.colors).length) return [];
        return [
            { id: '', label: this.t('skin.style.original', 'Original') },
            ...this.inLanguage(skin).styles.map(({ id, name }) => ({ id, label: name })),
            { id: USER_STYLE, label: this.t('skin.style.user', 'Tus colores') },
        ];
    }

    /** El nombre de un tema instalable; los de ejemplo, traducidos. */
    skinText(skin: SkinEntry, field: 'name' | 'description'): string {
        return skin.builtin ? this.t(`skin.${skin.id}${field === 'name' ? '' : 'Hint'}`, skin[field]) : skin[field];
    }

    /** El marco nativo también forma parte del modo limpio; aplicarlo antes
     *  de revelar el estado nuevo evita un frame con la cabecera visible. */
    private async syncWindowDecorations(
        preferences: Preferences,
        previous?: Preferences | null,
    ): Promise<void> {
        // En un arranque normal ya están activas las decoraciones declaradas
        // por Tauri; solo hay que tocarlas si el modo limpio está guardado.
        if (previous
            ? previous.terminalOnlyMode === preferences.terminalOnlyMode
            : !preferences.terminalOnlyMode) return;
        try {
            await api.setWindowDecorations(!preferences.terminalOnlyMode);
        } catch (error) {
            // La preferencia y la terminal siguen funcionando aunque algún
            // compositor no permita cambiar las decoraciones dinámicamente.
            console.debug('[AppStore] no se pudo actualizar el marco de ventana', error);
        }
    }

    /** Vuelve a los valores de fábrica. El backend es quien decide cuáles son:
     *  aquí no hay una segunda copia que se pudiera desincronizar. */
    async resetPreferences(keys?: string[]): Promise<void> {
        const operation = this.preferencesSaveQueue.then(async () => {
            const before = this.preferences;
            const payload = await api.resetPreferences(keys);
            await this.syncWindowDecorations(payload.preferences, before);
            this.applyPayload(payload);
            if (typeof window !== 'undefined') {
                window.dispatchEvent(new CustomEvent('winslim:banner-settings-changed', { detail: { bannerChanged: true } }));
            }
        });
        // Reset también entra en la cola: no puede terminar antes de un
        // guardado lanzado por un comando interno ni ser pisado por él después.
        this.preferencesSaveQueue = operation.catch((error) => {
            console.error('[AppStore] preference reset failed', error);
        });
        return operation;
    }

    /** Recarga las preferencias desde el backend, que es la única fuente: el
     *  panel de Ajustes las pide cada vez que se abre. */
    async reloadPreferences(): Promise<void> {
        const request = ++this.preferencesReloadRequest;
        const payload = await api.getPreferences();
        if (request === this.preferencesReloadRequest) {
            await this.syncWindowDecorations(payload.preferences, this.preferences);
            this.applyPayload(payload);
        }
    }

    /** Lee la imagen propia del banner cuando cambia su ruta. Si no se puede
     *  leer, el banner usa el logo y Ajustes enseña el motivo. */
    private async syncBannerImage(path: string): Promise<void> {
        if (path === this.bannerImagePath) return;
        this.bannerImagePath = path;
        if (!path) {
            this.bannerImageUrl = defaultBannerLogo;
            this.bannerImageError = null;
            return;
        }
        try {
            const url = await api.readBannerImage(path);
            if (this.bannerImagePath !== path) return;
            this.bannerImageUrl = url;
            this.bannerImageError = null;
        } catch (error) {
            if (this.bannerImagePath !== path) return;
            this.bannerImageUrl = defaultBannerLogo;
            this.bannerImageError = String(error);
        }
    }

    private applyPayload(payload: PreferencesPayload): void {
        const languageChanged = this.preferences !== null && this.catalog.language !== payload.catalog.language;
        void this.syncBannerImage(payload.preferences.bannerImagePath ?? '');
        this.preferences = payload.preferences;
        this.defaults = payload.defaults;
        this.themes = payload.themes;
        this.skins = payload.skins;
        this.fonts = payload.fonts;
        this.languages = payload.languages;
        this.catalog = payload.catalog;
        api.setMessageLanguage(payload.catalog.language);
        this.paint();
        // El HTML inicial es compartido por las dos builds. La identidad real
        // llega del backend, así que el título del documento también debe
        // seguir la plataforma: LTerminal en Linux y WTerminal en Windows.
        if (typeof document !== 'undefined' && this.appInfo) {
            document.title = this.appInfo.processElevated
                ? `${this.t('app.adminTitle', 'Administrador:')} ${this.appInfo.name}`
                : this.appInfo.name;
        }
        if (languageChanged) {
            // Los avisos que el backend manda ya escritos se vuelven a pedir.
            void api.getAppInfo().then((info) => { this.appInfo = info; }).catch(() => undefined);
            void this.refreshEnvironments().catch(() => undefined);
        }
    }
}

export const app = new AppStore();
