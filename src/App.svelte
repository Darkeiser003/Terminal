<script lang="ts">
    // Raíz de la interfaz. Aquí se cargan el estado inicial y las suscripciones
    // a los eventos del pty: una sola vez para toda la app, no una por pestaña.

    import { onMount, tick, untrack } from "svelte";
    import { fingerprintDiff, fingerprintWhenSettled, latestProfile, preferencesFingerprint, shouldOfferProfileUpdate } from "./lib/profile-update";
    import type { UnlistenFn } from "@tauri-apps/api/event";
    import type { AgentControlRequest, ImportableRepository, PackageUpdateStatus, Preferences, ProjectUpdates, ProfileStatus, ShellAssistStatus, Skin, UpdateStatus, WslVirtualizationNotice } from "./lib/types";
    import { DISMISSED_PACKAGE_UPDATE_KEY, DISMISSED_PROJECT_UPDATE_KEY, DISMISSED_UPDATE_KEY } from "./lib/notices";

    import * as api from "./lib/api";
    import { confirmLowDisk } from "./lib/low-disk";
    import { app } from "./lib/appState.svelte";
    import type { PaletteAppAction, PaletteEntry } from "./lib/command-palette";
    import { AREAS, BAR_IDS, barControls, partKeys, selectorOf, SHELLS, skinDraft } from "./lib/skin-parts";
    import { formatShortcut } from "./lib/command-palette";
    import { installQueue, type QueuedProgram } from "./lib/install-queue.svelte";
    import { panels } from "./lib/panels.svelte";
    import * as perf from "./lib/performance";
    import { goToTabIndex, matchesPaneShortcut, matchesShortcut } from "./lib/shortcuts";
    import { createTerminalRefreshScheduler } from "./lib/terminal-render";
    import {
        clampUiScale,
        TERMINAL_FONT_DEFAULT,
        TERMINAL_FONT_MAX,
        TERMINAL_FONT_MIN,
        themePreferencePatch,
        UI_SCALE_STEP,
    } from "./lib/theme";
    import { getTerminal, getTerminalControls, type TerminalLineRejection } from "./lib/terminalRegistry";
    import CommandPalette from "./components/CommandPalette.svelte";
    import ConfirmDialog from "./components/ConfirmDialog.svelte";
    import ExplorerSidebar from "./components/ExplorerSidebar.svelte";
    import AgentChats from "./components/AgentChats.svelte";
    import HistorySearch from "./components/HistorySearch.svelte";
    import type SettingsPanel from "./components/SettingsPanel.svelte";
    import FirstSteps from "./components/FirstSteps.svelte";
    import InstallQueueStatus from "./components/InstallQueueStatus.svelte";
    import MissingToolDialog from "./components/MissingToolDialog.svelte";
    import { openFirstSteps, shouldAutoShowFirstSteps } from "./lib/first-steps";
    import { serverReplExample } from "./lib/server-repls";
    import TabBar from "./components/TabBar.svelte";
    import TerminalPane from "./components/TerminalPane.svelte";
    import Toolbar from "./components/Toolbar.svelte";

    let ready = $state(false);
    /** Lo que dejan libre los avisos de abajo: los paneles no los tapan ni quedan debajo. */
    let frameHeight = $state(0);
    let startupError = $state("");
    let settings = $state<SettingsPanel | null>(null);
    // Los paneles conservan su estado una vez abiertos, pero ni su código ni su
    // árbol DOM entran en el arranque: llegan la primera vez que se abren.
    const PANEL_CODE = {
        deps: () => import("./components/DependenciesPanel.svelte"),
        projects: () => import("./components/ProjectsPanel.svelte"),
        scripts: () => import("./components/ScriptsPanel.svelte"),
        store: () => import("./components/StorePanel.svelte"),
        settings: () => import("./components/SettingsPanel.svelte"),
    };
    type LazyPanel = keyof typeof PANEL_CODE;
    let panelViews = $state.raw<{ [Id in LazyPanel]?: Awaited<ReturnType<(typeof PANEL_CODE)[Id]>>["default"] }>({});
    const panelRefs: Partial<Record<LazyPanel, { load(): Promise<void> } | null>> = $state({});
    // KeyboardEvent.ctrlKey no distingue Ctrl izquierdo de Ctrl derecho en la
    // pulsación de W/A/S/D. Se conserva el estado del modificador físico para
    // que la navegación respete el contrato de fábrica.
    let leftControlPressed = false;
    /** La versión publicada, cuando una comprobación autenticada la confirma. */
    let update = $state<UpdateStatus | null>(null);
    let packageUpdates = $state<PackageUpdateStatus | null>(null);
    /** Repositorio de GitHub de la carpeta activa que todavía no está en Proyectos. */
    let importSuggestion = $state<ImportableRepository | null>(null);
    /** Por qué se sugiere el modo de bajo consumo, o vacío si no se sugiere. */
    let lowPowerReason = $state('');
    /** Tamaño de interfaz pedido con un atajo y aún sin guardar. */
    let pendingUiScale: number | null = null;
    let packageUpdateRunning = $state(false);
    /** Releases nuevas de proyectos descargados y clones con commits nuevos. */
    let projectUpdates = $state<ProjectUpdates | null>(null);
    let projectUpdateRunning = $state(false);
    let projectUpdateError = $state('');
    let packageUpdateError = $state('');
    let updating = $state(false);
    let updateError = $state("");
    // La guía se puede cerrar solo para la sesión actual sin tocar las
    // preferencias persistentes. Al volver a entrar en modo limpio se vuelve
    // a mostrar, salvo que el usuario haya elegido ocultarla definitivamente.
    let hideTerminalOnlyGuideForSession = $state(false);
    // La oferta de gsudo (14-11): cerrada esta vez, instalando, o el error.
    let hideGsudoOfferForSession = $state(false);
    let gsudoInstalling = $state(false);
    let gsudoError = $state('');
    // La sugerencia de guardar un perfil portable (17-11): la carpeta donde
    // se guardaría, cerrada esta vez, guardando o el error.
    let profileOffer = $state<ProfileStatus | null>(null);
    let profileSaving = $state(false);
    let profileOfferError = $state('');
    /** El perfil automático, si existe: el aviso dice que está y que lo que
     *  falta es uno propio (20-12). */
    const profileOfferAuto = $derived(profileOffer?.profiles.find((profile) => profile.auto) ?? null);
    // Al abrir una pestaña de WSL, lo que impide virtualizar (21-12, Romen:
    // «el hipervisor de Windows estaba deshabilitado y no se estaba
    // comprobando»). Una vez por distro y sesión; nunca solo en las E2E (lo
    // fuerzan con `wslVirtualization`).
    let wslVirtualizationNotice = $state<WslVirtualizationNotice | null>(null);
    const wslVirtualizationChecked = new Set<string>();
    $effect(() => {
        const envId = app.activeTab?.envId ?? '';
        if (!envId.startsWith('wsl:') || app.appInfo?.platform !== 'windows' || app.appInfo?.e2eTesting) return;
        if (app.preferences?.checkWslVirtualization === false) return;
        const distro = envId.split(':')[1] ?? '';
        if (!distro || wslVirtualizationChecked.has(distro)) return;
        wslVirtualizationChecked.add(distro);
        void api.wslVirtualizationCheck(distro)
            .then((notice) => {
                if (notice && app.preferences?.checkWslVirtualization !== false) wslVirtualizationNotice = notice;
            })
            .catch(() => {});
    });
    const wslVirtualizationText = $derived(
        wslVirtualizationNotice?.issue === 'platformDisabled'
            ? app.t('wslVirtualization.platformDisabled', '{distro} es WSL2 y la plataforma de máquina virtual de Windows está desactivada: no arrancará. Actívala en Entorno y dependencias › Virtualización (pide reiniciar) o pásala a WSL1 con «wsl --set-version {distro} 1».').replaceAll('{distro}', wslVirtualizationNotice.distro)
            : app.t('wslVirtualization.noHardware', 'Windows tiene activada la plataforma de máquina virtual, pero este equipo no expone virtualización por hardware (VT-x/AMD-V con SLAT): el hipervisor de Windows no arranca, WSL2 no funciona y lo que lo use puede fallar. En una máquina virtual, activa la virtualización anidada en el anfitrión y apágala del todo antes de volver a encenderla; en un equipo físico, actívala en la BIOS/UEFI.')
    );
    // «Ahora no» del modo de bajo consumo: solo esta sesión (17-11).
    let hideLowPowerForSession = $state(false);
    // Una acción necesita administrador y no hay gsudo ni sudo de Windows
    // (21-11): la barra explica qué hacer en vez de un error suelto.
    let adminNeeded = $state<{ actionId: string; error: string } | null>(null);
    let adminRestarting = $state(false);
    // Ajustes cambiados con un perfil ya guardado (21-11): «Guardar en el
    // perfil actual», «Crear otro», «Cerrar» y «No volver a mostrar».
    let profileUpdateOffer = $state<{ name: string; path: string } | null>(null);
    let profileUpdateSaving = $state(false);
    let profileUpdateError = $state('');
    // Turno de la última comprobación al cerrar Ajustes y huella de lo último
    // guardado en el perfil desde el aviso (build 78: el aviso volvía a salir
    // justo después de «Guardar en el perfil actual»).
    let profileUpdateCheck = 0;
    let profileSavedFingerprint = '';
    let settingsFingerprint: Promise<string> | null = null;
    // La guía de primeros pasos (21-11): sale sola una vez cargados los
    // ajustes, y mientras se ve los avisos de abajo esperan (CSS en <main>).
    let firstStepsActive = $state(false);
    /** Los programas marcados en el instalador que faltan. Empiezan en cuanto hay
     *  una shell donde lanzarlos, aunque siga abierta la guía de primeros pasos;
     *  hasta entonces el aviso de abajo dice que se están preparando. */
    let chosenPrograms = $state<QueuedProgram[] | null>(null);
    $effect(() => {
        if (!chosenPrograms || !app.activeTabId || !app.environments.some((environment) => environment.available)) return;
        const programs = chosenPrograms;
        chosenPrograms = null;
        untrack(() => installQueue.start(programs, (ids) => void api.profilePendingKeep(ids).catch(() => undefined)));
    });
    // Las pestañas que hay, para volver a abrirlas la próxima vez. Al apagar el
    // ajuste, lo guardado se borra en el momento.
    let rememberedTabs = '';
    $effect(() => {
        if (!ready || app.tabs.length === 0) return;
        const tabs = app.shownTabs;
        const now = JSON.stringify([app.preferences?.restoreTabs, tabs]);
        if (now === rememberedTabs) return;
        rememberedTabs = now;
        void api.rememberTabs(tabs);
    });
    // El tema de contraste y el lector de pantalla de Windows.
    $effect(() => {
        const contrast = window.matchMedia('(forced-colors: active)');
        const read = () => void app.readSystemAccessibility();
        untrack(read);
        contrast.addEventListener('change', read);
        window.addEventListener('focus', read);
        return () => {
            contrast.removeEventListener('change', read);
            window.removeEventListener('focus', read);
        };
    });
    let firstStepsConsidered = false;
    $effect(() => {
        const preferences = app.preferences;
        const info = app.appInfo;
        if (firstStepsConsidered || !preferences || !info) return;
        firstStepsConsidered = true;
        if (shouldAutoShowFirstSteps(preferences.showFirstSteps, Boolean(info.e2eTesting), Boolean(info.e2eFirstSteps))) {
            untrack(() => (firstStepsActive = true));
        }
    });
    $effect(() => {
        const open = panels.open === 'settings';
        untrack(() => {
            if (open) {
                profileUpdateOffer = null;
                // Una comprobación de un cierre anterior que aún no acabó ya
                // no vale: sacaría el aviso con Ajustes abierto (build 78).
                profileUpdateCheck += 1;
                // La foto «de antes» es lo guardado cuando acaben los guardados
                // ya encolados, los de la sesión anterior incluidos (se mandan
                // al cerrar). Es una promesa: si Ajustes se cierra antes de que
                // acaben, la comprobación la espera (builds 120-122).
                settingsFingerprint = fingerprintWhenSettled(app.preferencesQueuedSoFar(), () => preferencesFingerprint(app.preferences));
            } else if (settingsFingerprint) {
                const before = settingsFingerprint;
                settingsFingerprint = null;
                // Lo que Ajustes aún tenía por guardar sale ya hacia la cola.
                considerProfileUpdate(before, settings?.flushPendingSave() ?? Promise.resolve());
            }
        });
    });
    // Solo en las pruebas E2E (22-11): sacar a la fuerza un aviso que en
    // ellas no saldría (gsudo, ayudante de la shell, perfil portable) para
    // probar sus botones y «No volver a mostrar». Fuera de las pruebas no
    // existe. Respeta igual las preferencias de cada aviso.
    let e2eForcedNotices = $state<Record<string, boolean>>({});
    $effect(() => {
        if (!app.appInfo?.e2eTesting) return;
        (window as unknown as { __wtE2eForceNotice?: (kind: string) => boolean }).__wtE2eForceNotice = (kind: string) => {
            if (kind === 'portableProfile') {
                if (app.preferences?.offerPortableProfile === false) return false;
                profileOffer = { dir: '(prueba)', profiles: [], customized: true };
                return true;
            }
            // El popup de herramienta que falta (20-12): como si un panel la
            // pidiera; «Unasked», como un aviso sin pedirlo (respeta «Más
            // tarde» y el aviso apagado). Con una acción de prueba: «Sí» no se
            // pulsa en las pruebas.
            if (kind === 'missingTool' || kind === 'missingToolUnasked') {
                const suggestion = { tool: 'e2e-tool', label: 'Herramienta E2E', actionId: 'e2e-tool' };
                return app.offerToolInstall(suggestion, 'Prueba E2E', kind === 'missingTool');
            }
            // El aviso de virtualización al abrir WSL (21-12), con datos de
            // prueba: como en la VM sin virtualización anidada.
            if (kind === 'wslVirtualization') {
                if (app.preferences?.checkWslVirtualization === false) return false;
                wslVirtualizationNotice = { issue: 'noHardwareSupport', distro: 'Ubuntu', wslVersion: 1 };
                return true;
            }
            // Con el perfil automático y ninguno propio (20-12).
            if (kind === 'portableProfileAuto') {
                if (app.preferences?.offerPortableProfile === false) return false;
                profileOffer = {
                    dir: '(prueba)',
                    profiles: [{ name: 'WTerminal-Perfil-automatico.ps1', path: '(prueba)', modifiedMs: 0, auto: true }],
                    customized: true
                };
                return true;
            }
            // Las dos de actualizaciones, con datos de prueba (no se pulsa
            // «Actualizar»: solo «Ahora no» y «No volver a mostrar»).
            if (kind === 'packageUpdates') {
                if (app.preferences?.checkPackageUpdatesOnStartup === false) return false;
                packageUpdates = {
                    available: true,
                    manager: 'winget,choco,pip',
                    sources: [
                        { id: 'winget', label: 'WinGet', count: 3, actionId: 'winget-upgrade' },
                        { id: 'choco', label: 'Chocolatey', count: 1, actionId: 'choco-upgrade-all' },
                        // 23-12: pip con su botón, como los demás.
                        { id: 'pip', label: 'pip (Python)', count: 2, actionId: 'pip-upgrade' },
                    ],
                    allActionId: 'upgrade-everything',
                };
                return true;
            }
            if (kind === 'projectUpdates') {
                if (app.preferences?.checkProjectUpdatesOnStartup === false) return false;
                projectUpdates = {
                    available: true,
                    releases: [{ fullName: 'e2e/herramienta', currentTag: 'v1.0.0', latestTag: 'v1.1.0', htmlUrl: '', assets: ['herramienta-1.1.0.zip'] }],
                    clones: [{ fullName: 'e2e/clon', branch: 'main' }],
                    signature: 'e2e/herramienta@v1.1.0,e2e/clon',
                };
                return true;
            }
            if (kind === 'appUpdate') {
                if (app.preferences?.checkUpdatesOnStartup === false) return false;
                update = { currentVersion: '1.0.0', latestVersion: '9.9.9', available: true, canSelfUpdate: false };
                return true;
            }
            if (kind === 'gsudo') hideGsudoOfferForSession = false;
            if (kind === 'shellAssist') shellAssistOfferHidden = {};
            e2eForcedNotices = { ...e2eForcedNotices, [kind]: true };
            return true;
        };
        // El ajuste tal como lo ve la interfaz (24-11): al guardar, el backend
        // lo tiene antes que la interfaz, y las pruebas deben esperar a esta.
        (window as unknown as { __wtE2ePreference?: (key: string) => unknown }).__wtE2ePreference = (key: string) =>
            (app.preferences as unknown as Record<string, unknown> | null)?.[key];
        // Guardar ajustes por la interfaz, como desde Ajustes (26-11): guardarlos
        // directamente en el backend no avisa a la interfaz.
        (window as unknown as { __wtE2eSavePreferences?: (patch: Record<string, unknown>) => Promise<void> }).__wtE2eSavePreferences =
            (patch: Record<string, unknown>) => app.savePreferences(patch as Partial<Preferences>);
        // Un tema con esas fichas, a la vista (28-12): para medir en la ventana
        // de verdad cada opción que ofrece el editor, que son miles.
        (window as unknown as { __wtE2eSkin?: unknown }).__wtE2eSkin = {
            parts: () => [...AREAS, ...SHELLS.flatMap((shell) => [`tab@${shell}`, `terminal@${shell}`]), ...BAR_IDS.flatMap(barControls)],
            keys: (part: string, layout = {}) => [...partKeys(part, { ...skinDraft('prueba', []).layout, ...layout })],
            selector: selectorOf,
            layout: () => ({ ...app.skinDraft?.skin.layout }),
            show: async (parts: Skin['parts'] | null, layout = {}) => {
                if (!parts) return app.clearSkin();
                const skin = skinDraft('prueba', []);
                app.skinDraft = { skin: { ...skin, parts, layout: { ...skin.layout, ...layout } }, saved: '', first: '', isNew: true, style: '', live: true };
                app.showSkinDraft(true);
                await tick();
            },
        };
    });
    const gsudoOfferVisible = $derived(
        (Boolean(app.appInfo?.nsudoNeedsGsudo) || Boolean(e2eForcedNotices.gsudo))
            && app.preferences?.offerGsudo !== false && !hideGsudoOfferForSession,
    );
    // Lo que piden las IA con `wterminal --ctl` (14-11): lo que necesita
    // permiso espera aquí, de uno en uno; «Permitir en esta sesión» deja pasar
    // el resto hasta cerrar WTerminal.
    let controlQueue = $state<AgentControlRequest[]>([]);
    let controlAllowedForSession = $state(false);

    /** Dónde se hace: la pestaña activa si es una shell que no es la de la
     *  IA; si no, la última de esas. Nunca la de la IA ni un REPL. */
    function controlTab(agentTab: string | null): { id: string; label: string } | null {
        const isShell = (tab: { id: string; envId: string | null }) => {
            if (tab.id === agentTab) return false;
            const environment = app.environments.find((item) => item.id === tab.envId);
            return Boolean(environment && !environment.id.startsWith('ai:') && !environment.repl
                && ['cmd', 'powershell', 'bash', 'zsh', 'fish', 'sh'].includes(environment.kind));
        };
        const active = app.tabs.find((tab) => tab.id === app.activeTabId);
        const tab = active && isShell(active) ? active : [...app.tabs].reverse().find(isShell);
        return tab ? { id: tab.id, label: app.tabTitle(tab) } : null;
    }

    function describeControl(request: AgentControlRequest): string {
        return request.kind === 'action'
            ? app.t('agentControl.action', 'lanzar «{id}» de Entorno y dependencias').replace('{id}', request.value)
            : app.t('agentControl.internal', 'hacer {command}').replace('{command}', request.value);
    }

    async function runControl(request: AgentControlRequest): Promise<void> {
        const reply = (ok: boolean, text: string) => void api.agentControlReply(request.id, ok, text).catch(() => {});
        const target = controlTab(request.agentTab);
        if (!target) {
            reply(false, 'No hay una pestaña de shell libre (cmd, PowerShell o bash) donde hacerlo: pide al usuario que abra una.');
            return;
        }
        if (request.kind === 'action') {
            try {
                const result = await api.runInstallAction(target.id, request.value);
                if (!result.ok) {
                    reply(false, result.error ?? 'No se pudo lanzar la acción.');
                    return;
                }
                if (result.tabId) await app.adoptTab(result.tabId, result.created);
                reply(true, `Lanzada «${request.value}» en la pestaña «${target.label}»: el usuario ve su progreso ahí.`);
            } catch (cause) {
                reply(false, String(cause));
            }
            return;
        }
        const rejection = getTerminalControls(target.id)?.submitLine(request.value) ?? 'not-ready';
        if (rejection) {
            reply(false, `La pestaña «${target.label}» no tiene el prompt libre (${rejection}): inténtalo en un momento.`);
            return;
        }
        reply(true, `Hecho: ${request.value} en la pestaña «${target.label}».`);
    }

    function decideControl(allow: boolean, forSession = false): void {
        const [request, ...rest] = controlQueue;
        controlQueue = rest;
        if (!request) return;
        if (forSession) controlAllowedForSession = true;
        if (allow) void runControl(request);
        else void api.agentControlReply(request.id, false, 'El usuario no lo permitió.').catch(() => {});
    }

    // El aviso del autocompletado (14-11): el estado de Clink, PSReadLine,
    // ble.sh… (se pide una vez) y los cerrados esta vez, por shell y distro.
    let shellAssistOfferStatus = $state<ShellAssistStatus | null>(null);
    let shellAssistOfferLoading = false;
    let shellAssistOfferHidden = $state<Record<string, boolean>>({});
    const SHELL_ASSIST_PREFS = {
        cmd: 'shellAssistCmd',
        powershell: 'shellAssistPowershell',
        bash: 'shellAssistBash',
        zsh: 'shellAssistZsh',
    } as const;
    const activeEnvironment = $derived.by(() => {
        const envId = app.tabs.find((tab) => tab.id === app.activeTabId)?.envId;
        return envId ? app.environments.find((environment) => environment.id === envId) ?? null : null;
    });
    /** Lo que se ofrece: el primer ayudante que le falta a la shell de la
     *  pestaña activa (en WSL, el de su distro). Nada en E2E. */
    const shellAssistOffer = $derived.by(() => {
        const preferences = app.preferences;
        const environment = activeEnvironment;
        if (!preferences || !environment) return null;
        if (app.appInfo?.e2eTesting && !e2eForcedNotices.shellAssist) return null;
        if (preferences.shellAssist === false || preferences.offerShellAssist === false) return null;
        const kind = environment.kind;
        if (app.appInfo?.e2eTesting && e2eForcedNotices.shellAssist) {
            const key = 'e2e|';
            return shellAssistOfferHidden[key] ? null : { key, kind: 'cmd' as const, label: 'Clink', search: 'clink', distro: null };
        }
        if (kind !== 'cmd' && kind !== 'powershell' && kind !== 'bash' && kind !== 'zsh') return null;
        if (preferences[SHELL_ASSIST_PREFS[kind]] === false) return null;
        const distro = environment.distro ?? null;
        const missing = shellAssistOfferStatus?.shells
            .find((shell) => shell.shell === kind)
            ?.components.find((component) => component.installed === false && (component.distro ?? null) === distro);
        if (!missing) return null;
        const key = `${kind}|${distro ?? ''}`;
        return shellAssistOfferHidden[key] ? null : { key, kind, label: missing.label, search: missing.search, distro };
    });
    $effect(() => {
        const environment = activeEnvironment;
        if (!environment || shellAssistOfferStatus || shellAssistOfferLoading || app.appInfo?.e2eTesting) return;
        if (app.preferences?.shellAssist === false || app.preferences?.offerShellAssist === false) return;
        if (!['cmd', 'powershell', 'bash', 'zsh'].includes(environment.kind)) return;
        shellAssistOfferLoading = true;
        void api.getShellAssistStatus(false)
            .then((status) => { shellAssistOfferStatus = status; })
            .catch(() => {})
            .finally(() => { shellAssistOfferLoading = false; });
    });

    /** «Instalar» del aviso: Entorno y dependencias ya filtrado, como en
     *  Ajustes; ahí se ve lo que se instala y se confirma. */
    function installShellAssistFromOffer(offer: { key: string; search: string }): void {
        shellAssistOfferHidden[offer.key] = true;
        window.dispatchEvent(new CustomEvent('winslim:open-panel', { detail: { panel: 'deps', query: offer.search } }));
    }
    let cleanModeObserved = $state(false);
    /** La paleta se monta solo mientras está abierta: cada apertura empieza
     *  con la búsqueda vacía y el estado actual de pestañas y entornos. */
    let paletteOpen = $state(false);
    /** La búsqueda en las órdenes escritas, igual que la paleta. */
    let historyOpen = $state(false);
    /** Inicio del cambio de shell por pestaña. Se consume al completar el
     * primer `term.write`, que es el instante en que el usuario ya ve la nueva
     * sesión (el IPC por sí solo no incluye el arranque del inicializador). */
    const environmentSwitchStarted = new Map<string, number>();
    // Toda la salida del PTY pasa por una cola por pestaña. Tauri puede entregar
    // eventos desde hilos distintos y xterm mantiene su propio buffer de
    // escritura; serializarlos conserva el orden exacto de la shell.
    const outputQueues = new Map<string, Promise<void>>();
    // El id de una pestaña sobrevive a un cambio de entorno. Invalidar la época
    // hace que los bloques que aún esperan turno en la cola no se pinten sobre
    // la sesión siguiente.
    const outputEpochs = new Map<string, number>();
    // La salida que espera turno en la cola, por pestaña (26-11, Romen: «las
    // salidas salen letra a letra»). ConPTY entrega trozos de pocos bytes
    // (un `ping` o un bucle de `echo`, casi un tercio de menos de 16) y cada
    // `term.write` esperaba al anterior: 2000 líneas tardaban 100 s en cmd, a
    // unos 80 trozos por segundo. Lo que llega mientras otro trozo se pinta se
    // junta aquí y se escribe de una vez, en el mismo orden.
    const outputBatches = new Map<string, { data: string; epoch: number }>();
    /** Un trozo más grande que esto empieza otra escritura: xterm reparte
     *  igual el trabajo, pero así ningún frame carga con megas de golpe. */
    const OUTPUT_BATCH_MAX = 256 * 1024;
    /** Un borrado o el fin del proceso van en la cola detrás de la salida que
     *  ya espera: lo que llegue después no puede colarse delante de ellos. */
    function closeOutputBatch(tabId: string): void {
        outputBatches.delete(tabId);
    }
    function consumeShortcut(event: KeyboardEvent): void {
        // Capturarlo en la fase de captura es importante: el textarea oculto de
        // xterm recibe las flechas antes que un listener normal de la ventana.
        event.preventDefault();
        event.stopPropagation();
    }

    // Lo que se deja «para luego» vive en `lib/notices.ts`, que es también
    // quien lo olvida al volver a mostrar todos los avisos desde Ajustes.
    /** Lo que calla «Ahora no» si no cambia lo pendiente
     *  (`packageUpdateReminderHours`; 0: hasta volver a abrir). */
    const packageUpdateReminderMs = $derived((app.preferences?.packageUpdateReminderHours ?? 24) * 60 * 60 * 1000);

    function updateWasDismissed(version: string | undefined): boolean {
        if (!version) return false;
        try {
            return localStorage.getItem(DISMISSED_UPDATE_KEY) === version;
        } catch {
            return false;
        }
    }

    function dismissUpdate(): void {
        if (update?.latestVersion) {
            try {
                localStorage.setItem(DISMISSED_UPDATE_KEY, update.latestVersion);
            } catch {
                // Si el WebView desactiva el almacenamiento, solo se descarta
                // el aviso de esta sesión; nunca se bloquea la terminal.
            }
        }
        update = null;
    }

    function packageUpdateWasDismissed(manager: string | undefined): boolean {
        if (!manager) return false;
        try {
            const saved = JSON.parse(localStorage.getItem(DISMISSED_PACKAGE_UPDATE_KEY) ?? 'null') as
                | { manager?: string; at?: number }
                | null;
            const age = Date.now() - (saved?.at ?? 0);
            return saved?.manager === manager && age >= 0 && age < packageUpdateReminderMs;
        } catch {
            return false;
        }
    }

    function projectUpdateWasDismissed(signature: string): boolean {
        if (!signature) return false;
        try {
            const saved = JSON.parse(localStorage.getItem(DISMISSED_PROJECT_UPDATE_KEY) ?? 'null') as
                | { signature?: string; at?: number }
                | null;
            const age = Date.now() - (saved?.at ?? 0);
            return saved?.signature === signature && age >= 0 && age < packageUpdateReminderMs;
        } catch {
            return false;
        }
    }

    function dismissProjectUpdates(): void {
        try {
            localStorage.setItem(
                DISMISSED_PROJECT_UPDATE_KEY,
                JSON.stringify({ signature: projectUpdates?.signature, at: Date.now() }),
            );
        } catch {
            // La notificación no depende de que el WebView permita persistirla.
        }
        projectUpdates = null;
        projectUpdateError = '';
    }

    /** «Descargar» del aviso de proyectos: baja los adjuntos emparejados de
     *  cada release nueva (el backend solo acepta las que encontró él) y, si
     *  hay clones con commits nuevos, lanza «Actualizar repositorios clonados». */
    async function runProjectUpdates(): Promise<void> {
        if (projectUpdateRunning || !projectUpdates?.available || !app.activeTabId) return;
        projectUpdateRunning = true;
        projectUpdateError = '';
        try {
            for (const release of projectUpdates.releases.filter((item) => item.assets.length > 0)) {
                const result = await api.downloadProjectUpdate(app.activeTabId, release.fullName);
                if (!result.ok) {
                    projectUpdateError = `${release.fullName}: ${result.error ?? ''}`;
                    return;
                }
                if (result.tabId) await app.adoptTab(result.tabId, result.created);
            }
            if (projectUpdates.clones.length > 0) {
                const result = await api.runInstallAction(app.activeTabId, 'git-pull-projects');
                if (!result.ok) {
                    projectUpdateError = result.error ?? app.t('update.failed', 'No se pudo actualizar.');
                    return;
                }
                if (result.tabId) await app.adoptTab(result.tabId, result.created);
            }
            dismissProjectUpdates();
        } catch (cause) {
            projectUpdateError = String(cause);
        } finally {
            projectUpdateRunning = false;
        }
    }

    /** La fila «No avisar de X» del aviso, abierta con «Elegir de qué avisar…». */
    let packageUpdateChoosing = $state(false);

    function dismissPackageUpdates(): void {
        packageUpdateChoosing = false;
        try {
            localStorage.setItem(
                DISMISSED_PACKAGE_UPDATE_KEY,
                JSON.stringify({ manager: packageUpdates?.manager, at: Date.now() }),
            );
        } catch {
            // La notificación no depende de que el WebView permita persistirla.
        }
        packageUpdates = null;
        packageUpdateError = '';
    }

    /** «No volver a mostrar» de un aviso: lo cierra y apaga su ajuste, que se
     *  vuelve a encender en Ajustes > Avisos (17-11). */
    /** «No avisar de X» (23-12): solo ese origen deja de avisar (y de
     *  preguntarle al arrancar); el resto del aviso sigue. Se vuelve a
     *  encender en Ajustes › Personalización. */
    function mutePackageSource(id: string): void {
        const muted = (app.preferences?.packageUpdateMutedSources ?? '').split(',').map((item) => item.trim()).filter(Boolean);
        if (!muted.includes(id)) void app.savePreferences({ packageUpdateMutedSources: [...muted, id].join(',') });
        if (!packageUpdates) return;
        const sources = (packageUpdates.sources ?? []).filter((source) => source.id !== id);
        if (sources.length === 0) {
            packageUpdates = null;
            packageUpdateError = '';
            return;
        }
        packageUpdates = { ...packageUpdates, sources, manager: sources.map((source) => source.id).join(',') };
    }

    function neverShowAgain(patch: Partial<Record<string, boolean>>): void {
        void app.savePreferences(patch);
    }

    /** Si hay ajustes propios y ningún perfil en su carpeta, se sugiere
     *  guardar uno (17-11). Un rato después de arrancar, para no apilarse con
     *  lo que sale al abrir; nunca en E2E, como el aviso del autocompletado
     *  (el perfil de la prueba siempre trae ajustes propios). */
    function considerProfileOffer(): void {
        if (app.appInfo?.e2eTesting) return;
        setTimeout(() => {
            if (app.appInfo?.e2eTesting || app.preferences?.offerPortableProfile === false) return;
            void api.profileStatus()
                .then((status) => {
                    // El perfil automático no cuenta como uno propio (20-12,
                    // Romen: «no es que no existan perfiles, es que no hay
                    // manuales, solo el automático»): el aviso lo dice.
                    const own = status.profiles.filter((profile) => !profile.auto);
                    if (status.customized && own.length === 0 && app.preferences?.offerPortableProfile !== false) {
                        profileOffer = status;
                    }
                })
                .catch(() => {});
        }, 45_000);
    }

    /** Al cerrar Ajustes: si cambió algo y ya hay un perfil, se ofrece
     *  guardarlo. Se espera un momento y luego a que acabe de guardarse el
     *  último cambio: con el equipo cargado guardar tardó 6,6 s y el aviso no
     *  salía (larga 81, 21-11). */
    function considerProfileUpdate(beforeSettled: Promise<string>, flushed: Promise<void>): void {
        const check = ++profileUpdateCheck;
        const current = () => check === profileUpdateCheck && panels.open !== 'settings';
        let before = '';
        // Por qué sale o no el aviso, en el registro (09-12: en las builds
        // 120-122 no salía a veces y desde fuera no se veía por qué).
        const report = (reason: string, after = '') => perf.mark('profile.update.check', {
            reason,
            changed: after ? fingerprintDiff(before, after).join(',').slice(0, 300) : '',
            savedInProfile: Boolean(after) && after === profileSavedFingerprint,
        });
        setTimeout(async () => {
            before = await beforeSettled;
            // Lo último de Ajustes ya va en la cola; luego, que acabe todo.
            await flushed.catch(() => undefined);
            await app.preferencesSettled();
            if (!current()) {
                report(panels.open === 'settings' ? 'ajustes-abierto' : 'otra-comprobacion');
                return;
            }
            if (app.preferences?.offerProfileUpdate === false) {
                report('apagado');
                return;
            }
            const after = preferencesFingerprint(app.preferences);
            // Lo que ya está guardado en el perfil no se vuelve a ofrecer.
            if (before === after || after === profileSavedFingerprint) {
                report(before === after ? 'sin-cambios' : 'ya-en-el-perfil', after);
                return;
            }
            void api.profileStatus()
                .then((status) => {
                    if (!current()) {
                        report('otra-comprobacion', after);
                        return;
                    }
                    // El perfil automático ya lleva lo último: el aviso solo
                    // cuenta los perfiles del usuario (16-12).
                    const own = status.profiles.filter((profile) => !profile.auto);
                    const latest = latestProfile(own);
                    if (latest && shouldOfferProfileUpdate(before, after, own, app.preferences?.offerProfileUpdate !== false)) {
                        profileUpdateError = '';
                        profileUpdateOffer = { name: latest.name, path: latest.path };
                        report('ofrecido', after);
                    } else {
                        report('sin-perfil', after);
                    }
                })
                .catch(() => {});
        }, 600);
    }

    async function saveProfileUpdate(mode: 'current' | 'new'): Promise<void> {
        if (profileUpdateSaving || !profileUpdateOffer) return;
        profileUpdateSaving = true;
        profileUpdateError = '';
        try {
            // El perfil se escribe con lo que tenga el backend: que no falte
            // ningún guardado aún en la cola (09-12).
            await app.preferencesSettled();
            const result = mode === 'current'
                ? await api.updateProfile(profileUpdateOffer.path)
                : await api.saveProfileNow();
            if (!result.ok) {
                profileUpdateError = result.error ?? app.t('profileOffer.failed', 'No se pudo guardar el perfil.');
                return;
            }
            profileUpdateOffer = null;
            profileSavedFingerprint = preferencesFingerprint(app.preferences);
            profileUpdateCheck += 1;
        } catch (cause) {
            profileUpdateError = String(cause);
        } finally {
            profileUpdateSaving = false;
        }
    }

    async function saveProfileFromOffer(): Promise<void> {
        if (profileSaving) return;
        profileSaving = true;
        profileOfferError = '';
        try {
            const result = await api.saveProfileNow();
            if (!result.ok) {
                profileOfferError = result.error ?? app.t('profileOffer.failed', 'No se pudo guardar el perfil.');
                return;
            }
            profileOffer = null;
        } catch (cause) {
            profileOfferError = String(cause);
        } finally {
            profileSaving = false;
        }
    }

    // La carpeta de la pestaña activa cambia a menudo (cada `cd`): se espera
    // un momento antes de preguntar al backend, que sube buscando `.git`.
    let importDetectTimer: ReturnType<typeof setTimeout> | undefined;
    function scheduleImportDetection(tabId: string, cwd: string): void {
        if (tabId !== app.activeTabId || app.preferences?.suggestRepositoryImport === false) return;
        if (importDetectTimer !== undefined) clearTimeout(importDetectTimer);
        importDetectTimer = setTimeout(async () => {
            importDetectTimer = undefined;
            try {
                importSuggestion = await api.detectImportableProject(cwd);
            } catch {
                importSuggestion = null;
            }
        }, 800);
    }

    async function acceptImportSuggestion(): Promise<void> {
        const suggestion = importSuggestion;
        if (!suggestion) return;
        importSuggestion = null;
        const result = await api.importProject(suggestion.path);
        if (result.ok) {
            panels.show('projects');
            void loadPanel("projects");
        }
    }

    function dismissImportSuggestion(): void {
        if (importSuggestion) void api.dismissImportableProject(importSuggestion.path);
        importSuggestion = null;
    }

    // Se sugiere una vez por sesión, solo si el usuario no lo tiene ya ni dijo
    // «No volver a sugerir»: equipos de 2 hilos o menos, menos de 8 GB, o una
    // primera pestaña que tarda más de 8 s en dar el prompt.
    function considerLowPower(firstReadyMs: number | null): void {
        const preferences = app.preferences;
        if (!preferences || preferences.lowPowerMode || preferences.lowPowerSuggest === false || lowPowerReason) return;
        const info = app.appInfo;
        if (info?.cpuThreads && info.cpuThreads <= 2) {
            lowPowerReason = app.t('lowPower.reasonCpu', 'este equipo tiene {n} hilos de CPU').replace('{n}', String(info.cpuThreads));
        } else if (info?.memoryGb && info.memoryGb < 8) {
            lowPowerReason = app.t('lowPower.reasonMemory', 'este equipo tiene {n} GB de memoria').replace('{n}', info.memoryGb.toFixed(1));
        } else if (firstReadyMs !== null && firstReadyMs > 8000) {
            lowPowerReason = app.t('lowPower.reasonSlow', 'la primera pestaña tardó {n} s en estar lista').replace('{n}', (firstReadyMs / 1000).toFixed(1));
        }
    }

    function acceptLowPower(): void {
        lowPowerReason = '';
        void app.savePreferences({ lowPowerMode: true });
    }

    function dismissLowPower(): void {
        lowPowerReason = '';
        void app.savePreferences({ lowPowerSuggest: false });
    }

    /** Qué acción lanza «Actualizar»: la del único origen pendiente o, si hay
     *  varios, «Actualizar todo (todos los orígenes)». Sin lista de orígenes
     *  (un backend anterior) se mantiene lo de antes. */
    function packageUpdateAction(status: PackageUpdateStatus): string | undefined {
        const sources = status.sources ?? [];
        const actionable = sources.filter((source) => source.actionId);
        if (actionable.length === 1 && sources.length === 1) return actionable[0].actionId;
        if (actionable.length > 0) return status.allActionId ?? actionable[0].actionId;
        if (sources.length > 0) return undefined;
        return status.manager === 'winget' ? 'winget-upgrade' : 'pkg-update';
    }

    async function runPackageUpdates(actionOverride?: string): Promise<void> {
        if (packageUpdateRunning || !packageUpdates?.available || !app.activeTabId) return;
        const actionId = actionOverride ?? packageUpdateAction(packageUpdates);
        if (!actionId) return;
        packageUpdateRunning = true;
        packageUpdateError = '';
        try {
            // El mismo aviso de poco disco que en Entorno y dependencias (23-12).
            if (!(await confirmLowDisk(actionId, (key, fallback) => app.t(key, fallback), app.preferences?.lowDiskWarnGb))) return;
            const result = await api.runInstallAction(app.activeTabId, actionId);
            if (!result.ok) {
                packageUpdateError = result.error ?? app.t('update.failed', 'No se pudo actualizar.');
                return;
            }
            dismissPackageUpdates();
            if (result.tabId) await app.adoptTab(result.tabId, result.created);
        } catch (cause) {
            packageUpdateError = String(cause);
        } finally {
            packageUpdateRunning = false;
        }
    }

    /** «Instalar gsudo» del aviso: la acción de WTerminal, en una pestaña
     *  donde se ve (la misma que «Instalar» en Entorno y dependencias). */
    async function installGsudo(): Promise<void> {
        if (gsudoInstalling || !app.activeTabId) return;
        gsudoInstalling = true;
        gsudoError = '';
        try {
            const result = await api.runInstallAction(app.activeTabId, 'winget-gsudo');
            if (!result.ok) {
                gsudoError = result.error ?? app.t('gsudoOffer.failed', 'No se pudo lanzar la instalación de gsudo.');
                return;
            }
            hideGsudoOfferForSession = true;
            if (result.tabId) await app.adoptTab(result.tabId, result.created);
        } catch (cause) {
            gsudoError = String(cause);
        } finally {
            gsudoInstalling = false;
        }
    }

    function invalidateTerminalOutput(tabId: string, preserveOrdering = false): Promise<void> {
        // Para un clear hay que conservar la promesa actual: aunque sus datos
        // pertenezcan a una época obsoleta, una escritura que ya esté dentro
        // de xterm debe terminar antes del borrado. Si se elimina la cola
        // primero, el clear puede adelantarse y el prompt antiguo reaparece
        // después del fastfetch nuevo.
        const previous = outputQueues.get(tabId) ?? Promise.resolve();
        outputEpochs.set(tabId, (outputEpochs.get(tabId) ?? 0) + 1);
        closeOutputBatch(tabId);
        // Las promesas antiguas siguen resolviendo, pero ya no son la cola
        // vigente. La siguiente salida empieza desde una cola limpia.
        if (!preserveOrdering) outputQueues.delete(tabId);
        api.invalidateInput(tabId);
        return previous;
    }

    /** Los ajustes que van dentro de lo que el backend manda ya escrito. Los
     *  paneles lo conservan entre aperturas: si cambian, se montan de nuevo. */
    const writtenWith = $derived(`${app.catalog.language}\n${app.preferences?.packageUpdateAllSkip}\n${app.preferences?.updateReinstall}`);
    let loadedWith: string | undefined;
    $effect(() => {
        if (loadedWith === writtenWith) return;
        const first = loadedWith === undefined;
        loadedWith = writtenWith;
        const open = untrack(() => panels.open);
        if (!first && open && open !== "settings" && open in PANEL_CODE) void loadPanel(open as LazyPanel);
    });

    async function loadPanel(id: LazyPanel): Promise<void> {
        const finish = perf.start('panel.load', { panel: id === 'deps' ? 'dependencies' : id });
        try {
            if (!panelViews[id]) {
                const { default: view } = await PANEL_CODE[id]();
                panelViews = { ...panelViews, [id]: view };
            }
            // La referencia existe después de pintarlo, también la primera vez.
            await tick();
            await (id === 'settings' ? settings : panelRefs[id])?.load();
            finish('ok');
        } catch (cause) {
            finish('error', { error: String(cause).slice(0, 300) });
            throw cause;
        }
    }

    /** Atajos globales. Son los de la versión Electron, y se eligieron para no
     *  chocar con la edición de línea de las shells: Ctrl+W, por ejemplo, borra
     *  una palabra en bash/readline, así que no se usa para cerrar pestaña.
     *
     *  Dentro de un campo de formulario no se atienden — alguien escribiendo una
     *  ruta en Ajustes no quiere abrir pestañas — salvo Ctrl+Tab y la paleta de
     *  comandos, que son navegación y tienen sentido desde cualquier sitio.
     *
     *  Cada atajo acaba en `runAppAction`, el mismo manejador que usa la
     *  paleta: una acción hace lo mismo se pida como se pida. */
    function onShortcut(event: KeyboardEvent): void {
        // Los eventos de WebView/IME y los sintéticos del E2E pueden llegar
        // con `window` como target; solo los elementos DOM ofrecen `closest`.
        const target = event.target instanceof HTMLElement ? event.target : null;
        // Un campo de grabación usa precisamente las mismas combinaciones que
        // la aplicación: no debe abrir un panel mientras el usuario lo está
        // configurando.
        if (target?.closest('[data-shortcut-input]')) return;
        // Un campo de formulario solo bloquea los atajos si está FUERA de la
        // terminal. xterm mantiene un textarea invisible para recibir la
        // entrada, así que sin esta condición el foco normal de la terminal
        // contaba como "escribiendo en un formulario" y ningún atajo llegaba a
        // dispararse nunca.
        const dentroDeTerminal =
            target?.closest(".workspace") !== null && target !== null;
        const enFormulario =
            !dentroDeTerminal &&
            (target?.closest("input, textarea, select") != null ||
                target?.isContentEditable === true);
        const preferences = app.preferences;
        if (!preferences) return;
        // También desde su propio buscador: el mismo atajo la cierra.
        if (preferences.shortcutCommandPalette && matchesShortcut(event, preferences.shortcutCommandPalette)) {
            consumeShortcut(event);
            paletteOpen = !paletteOpen;
            return;
        }
        const esSiguiente = matchesShortcut(event, preferences.shortcutNextTab);
        const esAnterior = matchesShortcut(event, preferences.shortcutPreviousTab);
        const esNavegacion = esSiguiente || esAnterior;
        if (enFormulario && !esNavegacion) return;

        if (matchesShortcut(event, preferences.shortcutToggleTerminalOnly)) {
            consumeShortcut(event);
            void runAppAction('toggleTerminalOnly');
            return;
        }

        if (
            matchesShortcut(event, preferences.shortcutNewTab)
        ) {
            consumeShortcut(event);
            void runAppAction('newTab');
            return;
        }
        if (esNavegacion) {
            consumeShortcut(event);
            void runAppAction(esAnterior ? 'previousTab' : 'nextTab');
            return;
        }
        // Ctrl+Shift+\ rota entre 1, 2, 3 y 4 terminales a la vista.
        if (matchesShortcut(event, preferences.shortcutCyclePanes)) {
            consumeShortcut(event);
            void runAppAction('cyclePanes');
            return;
        }
        // Atajos direccionales configurables: mover el foco en la vista dividida.
        // Solo con la pantalla partida (22-11, Romen: «si no, no tienen uso
        // real»): con una sola terminal la tecla llega a la shell. Antes, con
        // Ctrl izq.+A/D/W/S, bash/zsh/WSL perdían Ctrl+A, D, W y S siempre.
        if (app.visibleTabs.length >= 2) {
            const directions = [
                [preferences.shortcutPaneLeft, "left"],
                [preferences.shortcutPaneRight, "right"],
                [preferences.shortcutPaneUp, "up"],
                [preferences.shortcutPaneDown, "down"],
            ] as const;
            const direction = directions.find(([shortcut]) => matchesPaneShortcut(event, shortcut, leftControlPressed));
            if (direction) {
                consumeShortcut(event);
                app.navigatePaneDirection(direction[1]);
                return;
            }
        }

        if (
            matchesShortcut(event, preferences.shortcutToggleExplorer)
        ) {
            consumeShortcut(event);
            void runAppAction('toggleExplorer');
            return;
        }

        const extraActions: ReadonlyArray<readonly [string, PaletteAppAction]> = [
            [preferences.shortcutOpenSettings, 'openSettings'],
            [preferences.shortcutOpenProjects, 'openProjects'],
            [preferences.shortcutOpenScripts, 'openScripts'],
            [preferences.shortcutOpenDependencies, 'openDependencies'],
            [preferences.shortcutClosePanel, 'closePanel'],
            [preferences.shortcutRefreshEnvironments, 'refreshEnvironments'],
            [preferences.shortcutExplorerFollow, 'explorerFollow'],
            [preferences.shortcutExplorerCd, 'explorerCd'],
            [preferences.shortcutClearTerminal, 'clearTerminal'],
            [preferences.shortcutSearchHistory, 'searchHistory'],
            [preferences.shortcutPreviousCommand, 'previousCommand'],
            [preferences.shortcutNextCommand, 'nextCommand'],
            [preferences.shortcutOpenSystemExplorer, 'openSystemExplorer'],
            [preferences.shortcutUiScaleUp, 'uiScaleUp'],
            [preferences.shortcutUiScaleDown, 'uiScaleDown'],
            [preferences.shortcutUiScaleReset, 'uiScaleReset'],
            [preferences.shortcutCloseTab, 'closeTab'],
            [preferences.shortcutReopenTab, 'reopenTab'],
            [preferences.shortcutRenameTab, 'renameTab'],
            [preferences.shortcutCopyLastOutput, 'copyLastOutput'],
            [preferences.shortcutSaveTerminalOutput, 'saveTerminalOutput'],
            [preferences.shortcutTerminalFontUp, 'terminalFontUp'],
            [preferences.shortcutTerminalFontDown, 'terminalFontDown'],
            [preferences.shortcutTerminalFontReset, 'terminalFontReset'],
            [preferences.shortcutToggleAgentChat, 'toggleAgentChat'],
        ];
        const extra = extraActions.find(([shortcut]) => shortcut && matchesShortcut(event, shortcut));
        if (extra) {
            consumeShortcut(event);
            void runAppAction(extra[1]);
            return;
        }
        // Ir a la pestaña 1…10 con el número (22-11). Sin esa pestaña, la
        // tecla sigue su camino.
        const tabIndex = goToTabIndex(event, preferences.shortcutGoToTab);
        const tabTarget = tabIndex === null ? undefined : app.tabs[tabIndex];
        if (tabTarget) {
            consumeShortcut(event);
            void app.activateTab(tabTarget.id);
        }
    }

    function activeTabIsRepl(): boolean {
        const environment = app.environments.find((candidate) => candidate.id === app.activeTab?.envId);
        return environment?.repl === true || environment?.kind === 'repl';
    }

    function rejectionMessage(reason: TerminalLineRejection): string {
        switch (reason) {
            case 'not-ready':
                return app.t('palette.rejected.notReady', 'La terminal todavía está arrancando; inténtalo en un momento.');
            case 'busy':
                return app.t('palette.rejected.busy', 'La terminal está ocupada: no muestra un prompt donde escribir.');
            case 'draft':
                return app.t('palette.rejected.draft', 'La línea de la terminal tiene texto sin enviar: bórralo o envíalo primero.');
        }
    }

    /** Teclea una orden en la pestaña activa por la misma ruta que el teclado
     *  (ver `submitLine` en `terminalRegistry.ts`). Nada se escribe solo en
     *  xterm: el eco, la salida y el prompt los sigue pintando la shell a
     *  través de ConPTY, así que las filas de ambos no se separan. */
    function submitToActiveTerminal(line: string): string | null {
        const controls = app.activeTabId ? getTerminalControls(app.activeTabId) : undefined;
        if (!controls) return app.t('palette.disabled.noTab', 'No hay ninguna pestaña activa.');
        if (activeTabIsRepl()) {
            return app.t('palette.disabled.shellOnly', 'Solo en una pestaña de shell; la activa es un intérprete o un asistente.');
        }
        const rejected = controls.submitLine(line);
        return rejected ? rejectionMessage(rejected) : null;
    }

    /** Lo mismo sin Intro: la orden del historial queda escrita para revisarla. */
    function insertIntoActiveTerminal(line: string): string | null {
        const controls = app.activeTabId ? getTerminalControls(app.activeTabId) : undefined;
        if (!controls) return app.t('palette.disabled.noTab', 'No hay ninguna pestaña activa.');
        if (activeTabIsRepl()) {
            return app.t('palette.disabled.shellOnly', 'Solo en una pestaña de shell; la activa es un intérprete o un asistente.');
        }
        const rejected = controls.insertLine(line);
        return rejected ? rejectionMessage(rejected) : null;
    }

    /** Un único manejador para las acciones de la aplicación: lo usan los
     *  atajos globales y la paleta de comandos. Devuelve el motivo si no se
     *  pudo hacer (la paleta lo muestra; un atajo simplemente no hace nada). */
    async function runAppAction(action: PaletteAppAction): Promise<string | null> {
        const preferences = app.preferences;
        switch (action) {
            case 'uiScaleUp':
            case 'uiScaleDown':
            case 'uiScaleReset': {
                if (!preferences) return null;
                // Pasos de 10 % entre 80 % y 500 %, los mismos límites que valida el backend.
                // Dos pulsaciones seguidas llegaban antes de que la primera se
                // guardara y ambas partían del mismo valor (110 → 100 → 100): se
                // parte del último valor pedido mientras haya uno pendiente.
                const current = pendingUiScale ?? preferences.uiScale ?? 100;
                const next = action === 'uiScaleReset'
                    ? 100
                    : clampUiScale(current + (action === 'uiScaleUp' ? UI_SCALE_STEP : -UI_SCALE_STEP));
                if (next !== current) {
                    pendingUiScale = next;
                    void app.savePreferences({ uiScale: next }).finally(() => {
                        if (pendingUiScale === next) pendingUiScale = null;
                    });
                }
                return null;
            }
            case 'openFirstSteps':
                panels.close();
                openFirstSteps();
                return null;
            case 'openAdvancedGuide':
                panels.close();
                openFirstSteps('advanced');
                return null;
            case 'toggleTerminalOnly':
                if (!preferences) return null;
                panels.close();
                app.explorerVisible = false;
                if (!preferences.terminalOnlyMode) hideTerminalOnlyGuideForSession = false;
                void app.savePreferences({ terminalOnlyMode: !preferences.terminalOnlyMode });
                return null;
            case 'newTab':
                void app.createTab(app.activeTab?.envId ?? undefined);
                return null;
            case 'nextTab':
            case 'previousTab': {
                if (app.tabs.length < 2) return null;
                const actual = app.tabs.findIndex(
                    (tab) => tab.id === app.activeTabId,
                );
                // Shift invierte el sentido; el módulo hace que dé la vuelta por los
                // dos extremos sin casos especiales.
                const salto = action === 'previousTab' ? -1 : 1;
                const siguiente =
                    (actual + salto + app.tabs.length) % app.tabs.length;
                void app.activateTab(app.tabs[siguiente].id);
                return null;
            }
            case 'cyclePanes':
                void app.cyclePanes();
                return null;
            case 'toggleExplorer':
                if (preferences?.showExplorerPanel === false) return null;
                app.explorerVisible = !app.explorerVisible;
                return null;
            case 'openSettings':
                panels.show('settings');
                void loadPanel("settings");
                return null;
            case 'openProjects':
                if (preferences?.showProjectsPanel === false) return null;
                panels.show('projects');
                void loadPanel("projects");
                return null;
            case 'openScripts':
                if (preferences?.showScriptsPanel === false) return null;
                panels.show('scripts');
                void loadPanel("scripts");
                return null;
            case 'openDependencies':
                if (preferences?.showDependenciesPanel === false) return null;
                panels.show('deps');
                void loadPanel("deps");
                return null;
            case 'closePanel':
                panels.close();
                app.explorerVisible = false;
                return null;
            case 'refreshEnvironments':
                void app.refreshEnvironments();
                return null;
            case 'explorerFollow':
                if (preferences?.showExplorerPanel === false) return null;
                app.explorerVisible = true;
                window.dispatchEvent(new CustomEvent('winslim:explorer-follow', {
                    detail: { tabId: app.activeTabId },
                }));
                return null;
            case 'explorerCd':
                if (preferences?.showExplorerPanel === false) return null;
                app.explorerVisible = true;
                window.dispatchEvent(new CustomEvent('winslim:explorer-cd', {
                    detail: { tabId: app.activeTabId },
                }));
                return null;
            case 'searchTerminal':
                if (app.activeTabId) getTerminalControls(app.activeTabId)?.openSearch();
                return null;
            case 'saveTerminalOutput':
                if (app.activeTabId) void getTerminalControls(app.activeTabId)?.saveOutput();
                return null;
            case 'searchHistory':
                paletteOpen = false;
                historyOpen = true;
                return null;
            case 'copyLastOutput':
                if (app.activeTabId) getTerminalControls(app.activeTabId)?.copyLastOutput();
                return null;
            case 'previousCommand':
            case 'nextCommand':
                if (app.activeTabId) {
                    getTerminalControls(app.activeTabId)?.jumpToCommand(action === 'nextCommand' ? 'next' : 'previous');
                }
                return null;
            case 'renameTab':
                app.renamingTabId = app.activeTabId;
                return null;
            case 'watchRunningTabs':
                return (await app.watchRunningTabs())
                    ? null
                    : app.t('palette.noRunningTabs', 'No hay ninguna orden larga en marcha.');
            case 'toggleAgentChat':
                if (preferences?.agentChat === false) return app.t('agentChat.disabled', 'El chat de agentes está apagado en Ajustes.');
                app.agentChatVisible = !app.agentChatVisible;
                return null;
            case 'closeTab':
                if (app.activeTabId) await app.closeTab(app.activeTabId);
                return null;
            case 'reopenTab':
                return (await app.reopenTab())
                    ? null
                    : app.t('palette.noClosedTab', 'No hay ninguna pestaña cerrada que volver a abrir.');
            case 'terminalFontUp':
            case 'terminalFontDown':
            case 'terminalFontReset': {
                if (!preferences) return null;
                // Los mismos límites que valida el backend (10–24 px); el de
                // fábrica es el de `default_settings.toml`.
                const current = preferences.terminalFontSize ?? TERMINAL_FONT_DEFAULT;
                const next = action === 'terminalFontReset'
                    ? TERMINAL_FONT_DEFAULT
                    : Math.min(TERMINAL_FONT_MAX, Math.max(TERMINAL_FONT_MIN, current + (action === 'terminalFontUp' ? 1 : -1)));
                if (next !== current) await app.savePreferences({ terminalFontSize: next });
                return null;
            }
            case 'clearTerminal':
                // Antes era `terminal.clear()`, que solo vaciaba xterm: el
                // prompt subía a la primera fila mientras ConPTY seguía con el
                // cursor abajo, y el siguiente eco salía despegado. `clear` es
                // el alias real de cada shell (limpia pantalla e historial y,
                // según Ajustes, reimprime el fastfetch) y pasa por ConPTY.
                return submitToActiveTerminal('clear');
            case 'openSystemExplorer':
                if (app.activeTabId) {
                    window.dispatchEvent(new CustomEvent('winslim:open-current-directory', {
                        detail: { tabId: app.activeTabId },
                    }));
                }
                return null;
        }
    }

    /** Ejecuta una entrada de la paleta con el manejador que ya tenía esa
     *  acción: `runAppAction`, el selector de entornos, `:repl`, `:theme`,
     *  `:font`, `:language`, el interceptor de `:` o el botón de LTools. */
    async function runPaletteEntry(entry: PaletteEntry): Promise<string | null> {
        const action = entry.action;
        perf.mark('ui.palette.run', { id: entry.id, kind: action.kind });
        switch (action.kind) {
            case 'app':
                return runAppAction(action.action);
            case 'panes':
                void app.setPaneCount(action.count);
                return null;
            case 'environment': {
                const tabId = app.activeTabId;
                const environment = app.environments.find((candidate) => candidate.id === action.envId);
                if (!tabId || !environment?.available) {
                    return entry.disabledReason || app.t('palette.disabled.unavailable', 'No está disponible todavía.');
                }
                const switched = await app.switchEnvironment(tabId, environment.id);
                return switched ? null : app.t('palette.failed', 'No se pudo completar la acción.');
            }
            case 'newTabIn':
                void app.createTab(action.envId);
                return null;
            case 'theme': {
                // Lo mismo que `:theme <id>` y la tarjeta de Ajustes: elegir
                // un tema sin sus colores solo cambiaría el identificador.
                const patch = app.preferences ? themePreferencePatch(action.themeId, app.preferences, app.themes) : null;
                await app.savePreferences(patch ?? { themeId: action.themeId });
                return null;
            }
            case 'skin':
                await (action.skinId ? app.trySkin(action.skinId) : app.clearSkin());
                return null;
            case 'skinStyle':
                await app.setSkinStyle(action.style);
                return null;
            case 'font':
                await app.savePreferences({ terminalFontFamily: action.fontId });
                return null;
            case 'language':
                await app.savePreferences({ language: action.languageId });
                return null;
            case 'internal': {
                // El parser Rust decide qué es un comando interno: una línea
                // que no reconoce no se teclea, porque la shell la ejecutaría.
                const command = await api.parseInternalCommand(action.line);
                if (!command) return app.t('palette.rejected.notInternal', 'No es un comando interno. Prueba :help.');
                return submitToActiveTerminal(action.line);
            }
            case 'ltools': {
                // La misma ruta que el botón de la Biblioteca: el backend vuelve
                // a validar el ID contra el catálogo y escribe la orden en una
                // shell visible.
                const tabId = app.activeTabId;
                if (!tabId) return app.t('palette.disabled.noTab', 'No hay ninguna pestaña activa.');
                if (action.needsConfirmation) {
                    const details = `${entry.label}\n\n${entry.detail}\n\n${app.t('scripts.ltools.confirm', 'Esta acción puede cambiar el sistema. ¿Quieres continuar?')}`;
                    if (!window.confirm(details)) return app.t('palette.cancelled', 'Acción cancelada.');
                }
                const result = await api.runLToolsAction(tabId, action.actionId);
                if (!result.ok) return result.error ?? app.t('scripts.ltools.runFailed', 'No se pudo ejecutar la acción de LTools.');
                panels.close();
                if (result.tabId) await app.adoptTab(result.tabId, false);
                return null;
            }
        }
    }

    onMount(() => {
        const unlisten = api.onCurrentDirectoryChanged((event) => scheduleImportDetection(event.tabId, event.cwd));
        // Lo emite cada pestaña al montarse, con el tiempo desde que se abrió la
        // app: solo el de la primera mide su arranque. Una pestaña abierta diez
        // minutos después decía que «la primera tardó 600 s». Las siguientes
        // reevalúan igual, porque las preferencias pueden no haber llegado aún.
        let firstReadyMs: number | null = null;
        const onFirstReady = (event: Event) => {
            firstReadyMs ??= (event as CustomEvent<{ ms?: number }>).detail?.ms ?? null;
            considerLowPower(firstReadyMs);
        };
        window.addEventListener('winslim:first-ready', onFirstReady);
        return () => {
            window.removeEventListener('winslim:first-ready', onFirstReady);
            if (importDetectTimer !== undefined) clearTimeout(importDetectTimer);
            void unlisten.then((stop) => stop());
        };
    });

    onMount(() => {
        const scheduleTerminalRefresh = createTerminalRefreshScheduler(
            (callback) => window.requestAnimationFrame(() => callback()),
            (error) => {
                console.debug('[App] repintado final de terminal omitido', error);
            },
        );
        const onEnvironmentSwitchStarted = (event: Event) => {
            const detail = (event as CustomEvent<{ tabId?: string }>).detail;
            if (detail?.tabId) {
                // El backend emitirá pty-clear después de invalidar la PTY.
                // Mantener el orden hasta ese evento evita que una escritura
                // vieja termine después del clear de la nueva sesión.
                invalidateTerminalOutput(detail.tabId, true);
                environmentSwitchStarted.set(
                    detail.tabId,
                    typeof performance !== 'undefined' ? performance.now() : Date.now(),
                );
            }
        };
        window.addEventListener('winslim:environment-switch-started', onEnvironmentSwitchStarted);
        const openSettingsFromTerminal = () => {
            panels.show('settings');
            void loadPanel("settings");
        };
        window.addEventListener('winslim:open-settings', openSettingsFromTerminal);
        const openPanelFromTerminal = (event: Event) => {
            const detail = (event as CustomEvent<{ panel?: string; query?: string; section?: string; heading?: string }>).detail;
            const panel = detail?.panel;
            if (panel === 'deps') {
                if (detail?.query) panels.depsQuery = detail.query;
                panels.show('deps');
                void loadPanel("deps");
            } else if (panel === 'projects') {
                panels.show('projects');
                void loadPanel("projects");
            } else if (panel === 'scripts') {
                panels.show('scripts');
                void loadPanel("scripts");
            } else if (panel === 'settings') {
                panels.show('settings');
                // La guía avanzada abre Ajustes en la pestaña de la que habla.
                const { section, heading } = detail ?? {};
                void loadPanel("settings").then(() => {
                    if (section) settings?.showSection(section, heading);
                });
            } else if (panel === 'store') {
                panels.show('store');
                void loadPanel("store");
            }
        };
        window.addEventListener('winslim:open-panel', openPanelFromTerminal);
        // Un perfil importado por su script (al instalar en otro equipo) deja
        // sus programas pendientes: se abre Ajustes › Perfiles, donde se
        // ofrecen para instalarlos (20-12).
        void api.profilePending().then((pending) => {
            if (!pending) return;
            const [profile, programs] = pending;
            if (profile) {
                window.dispatchEvent(new CustomEvent('winslim:open-panel', { detail: { panel: 'settings', section: 'profiles' } }));
                return;
            }
            // Sin perfil son los marcados en el instalador: se instalan solos.
            if (programs.missing?.length) chosenPrograms = programs.missing;
            else void api.profilePendingClear();
        }).catch(() => undefined);
        const unlisteners: Promise<UnlistenFn>[] = [
            api.onData((tabId, data) => {
                // CMD/ConPTY emite CSI 2J/3J para `cls`. Tratarlo como un
                // clear aunque venga de la shell permite retirar la anchura
                // CSS anterior y forzar un repintado de xterm al terminar;
                // de lo contrario el lienzo puede seguir midiendo la salida
                // larga ya borrada.
                const isShellClear = /\x1b\[(?:2|3)J/u.test(data);
                window.dispatchEvent(new CustomEvent('winslim:terminal-output-busy', {
                    detail: { tabId, data, ...(isShellClear ? { kind: 'clear' } : {}) },
                }));
                const epoch = outputEpochs.get(tabId) ?? 0;
                // Si ya hay salida esperando turno (de esta misma sesión), este
                // trozo va con ella en la misma escritura.
                const waiting = outputBatches.get(tabId);
                if (waiting && waiting.epoch === epoch && waiting.data.length + data.length <= OUTPUT_BATCH_MAX) {
                    waiting.data += data;
                    return;
                }
                const batch = { data, epoch };
                outputBatches.set(tabId, batch);
                const previous = outputQueues.get(tabId) ?? Promise.resolve();
                const queued = previous.catch(() => undefined).then(() => new Promise<void>((resolve) => {
                    // Le toca: desde aquí, lo que llegue va a la siguiente.
                    if (outputBatches.get(tabId) === batch) outputBatches.delete(tabId);
                    data = batch.data;
                    if ((outputEpochs.get(tabId) ?? 0) !== epoch) {
                        resolve();
                        return;
                    }
                    const term = getTerminal(tabId);
                    // La cola de escritura de xterm puede completar después de
                    // que el usuario cierre la pestaña. No conservar una
                    // referencia destruida evita `_renderer.value.dimensions`
                    // al intentar desplazarla desde el callback tardío.
                    if (!term?.element?.isConnected) {
                        resolve();
                        return;
                    }
                    try {
                        // Traza cruda para diagnóstico en los E2E: solo existe
                        // si la prueba la crea (`window.__wtermPtyTrace = []`).
                        const trace = (window as unknown as { __wtermPtyTrace?: string[] }).__wtermPtyTrace;
                        if (trace && trace.length < 4000) trace.push(typeof data === 'string' ? data : new TextDecoder().decode(data));
                        term.write(data, () => {
                        const current = getTerminal(tabId);
                        if (!current?.element?.isConnected) {
                            resolve();
                            return;
                        }
                        perf.markOnce(`terminal-output:${tabId}`, 'terminal.first-output', { tabId });
                        const switchStarted = environmentSwitchStarted.get(tabId);
                        if (switchStarted !== undefined) {
                            environmentSwitchStarted.delete(tabId);
                            const now = typeof performance !== 'undefined' ? performance.now() : Date.now();
                            perf.record('terminal.environment-switch-first-output', 'duration', {
                                durationMs: Math.round(Math.max(0, now - switchStarted) * 100) / 100,
                                status: 'ok',
                                tabId,
                            });
                        }
                        // xterm sigue la salida automáticamente si el usuario
                        // ya está al final. No forzar scrollToBottom aquí:
                        // interrumpiría la lectura manual del scrollback.
                        resolve();
                        });
                    } catch (error) {
                        console.debug('[App] terminal closed while writing', error);
                        resolve();
                    }
                }));
                outputQueues.set(tabId, queued);
                void queued.then(() => {
                    if (outputQueues.get(tabId) !== queued) return;
                    outputQueues.delete(tabId);
                    window.dispatchEvent(new CustomEvent('winslim:terminal-output-idle', { detail: { tabId } }));
                    // Algunas combinaciones de WebView/renderer dejan el
                    // buffer lógico actualizado pero no presentan el último
                    // frame hasta un resize. `clearTextureAtlas()` no solicita
                    // por sí mismo un render: refrescar explícitamente el
                    // viewport al quedar vacía la cola corrige la imagen sin
                    // alterar el scrollback ni la geometría del PTY.
                    const settled = getTerminal(tabId);
                    if (!settled?.element?.isConnected) return;
                    scheduleTerminalRefresh(settled, () => {
                        window.dispatchEvent(new CustomEvent('winslim:terminal-output-refreshed', {
                            detail: { tabId, reason: 'pty-output-idle', rows: settled.rows },
                        }));
                    });
                });
            }),

            // clear / cls: el backend entrega el marcador ANTES del repintado de
            // la shell. El borrado también debe pasar por la misma cola que los
            // bloques de salida: hacerlo directamente podría ejecutarse después
            // de datos posteriores y borrar el buffer en el orden equivocado.
            //
            // El marcador llega antes de que CMD/ConPTY repinte el prompt.
            // Hay que borrar tanto la pantalla visible como el scrollback,
            // pero conservar la posición del cursor que ya tiene la shell.
            // Si solo se enviaba CSI 3 J, la fila del prompt anterior quedaba
            // visible y el prompt nuevo aparecía debajo como una línea
            // duplicada; si además se hacía HOME, xterm y cmd quedaban
            // desincronizados y la entrada empezaba en la fila siguiente.
            // No usamos RIS/reset: restablece modos y buffer local de xterm en
            // un momento distinto al de la shell y vuelve a desincronizar la
            // fila donde se escribe la siguiente entrada.
            api.onClear((tabId, newSession) => {
                const previous = invalidateTerminalOutput(tabId, true);
                closeOutputBatch(tabId);
                // Marcar el origen permite que TerminalPane descarte la
                // reserva horizontal de la salida anterior solo cuando el
                // clear haya terminado. Un evento busy normal no debe tocar
                // esa reserva porque todavía puede estar llegando una línea
                // larga legítima.
                window.dispatchEvent(new CustomEvent('winslim:terminal-output-busy', {
                    detail: { tabId, kind: 'clear', newSession },
                }));
                const epoch = outputEpochs.get(tabId) ?? 0;
                const queued = previous.catch(() => undefined).then(() => new Promise<void>((resolve) => {
                    if ((outputEpochs.get(tabId) ?? 0) !== epoch) {
                        resolve();
                        return;
                    }
                    const term = getTerminal(tabId);
                    if (!term?.element?.isConnected) {
                        resolve();
                        return;
                    }
                    try {
                        // Una sesión que muere a pantalla completa (Amp, vim,
                        // una IA) deja a xterm en la pantalla alternativa, con
                        // el cursor oculto o el ratón capturado: la shell nueva
                        // escribía en esa pantalla y, al salir el siguiente
                        // programa, xterm volvía a la normal antigua con su
                        // cursor viejo. Se vuelve a la normal y se restablecen
                        // esos modos antes de limpiar.
                        if (term.buffer.active.type === 'alternate') term.write('\x1b[?1049l');
                        term.write('\x1b[?25h\x1b[?1000l\x1b[?1002l\x1b[?1003l\x1b[?1006l\x1b[?1l\x1b>\x1b[r\x1b[0m');
                        term.write('\x1b[2J\x1b[3J', resolve);
                        requestAnimationFrame(() => {
                            // CSI limpia el buffer lógico, pero un renderer
                            // acelerado puede conservar el atlas de la vista
                            // anterior. xterm fuerza un repintado completo al
                            // vaciarlo, evitando residuos sin duplicar el frame.
                            try { term.clearSelection(); } catch (error) { console.debug('[App] selección ya cerrada', error); }
                            try { term.clearTextureAtlas(); } catch (error) { console.debug('[App] atlas ya cerrado', error); }
                        });
                    }
                    catch (error) {
                        console.debug('[App] terminal closed while clearing scrollback', error);
                        resolve();
                    }
                }));
                outputQueues.set(tabId, queued);
                void queued.then(() => {
                    if (outputQueues.get(tabId) !== queued) return;
                    outputQueues.delete(tabId);
                    window.dispatchEvent(new CustomEvent('winslim:terminal-output-idle', { detail: { tabId } }));
                });
            }),

            api.onInstallQueueClose(() => (installQueue.closing = true)),
            api.onRunningCommandsClose(() => void app.askCloseWindow()),

            api.onExit((tabId, code) => {
                installQueue.tabGone(tabId);
                // Detrás de la salida que aún está en cola: escrito al llegar
                // se colaba entre dos trozos del último mensaje del programa
                // (Elm quedaba «resource bu… Proceso finalizado… sy»).
                const notice = `\r\n\x1b[33m${app
                    .t(
                        "tabs.exited",
                        "[Proceso finalizado con código {code}]",
                    )
                    .replace("{code}", String(code))}\x1b[0m`;
                const environment = app.environments.find((candidate) => candidate.id === app.tabs.find((tab) => tab.id === tabId)?.envId);
                const example = code ? serverReplExample(environment?.id) : undefined;
                const guidance = example && environment
                    ? app.t("tabs.needsServer", "{name} necesita un servidor en marcha y tus credenciales. Con tus datos, desde una shell: {example}").replace("{name}", environment.label).replace("{example}", example)
                    : "";
                closeOutputBatch(tabId);
                const previous = outputQueues.get(tabId) ?? Promise.resolve();
                const queued = previous.catch(() => undefined).then(() => {
                    getTerminal(tabId)?.writeln(notice);
                    if (guidance) getTerminal(tabId)?.writeln(guidance);
                    // Con toda su salida ya pintada: la pestaña de una IA
                    // mira si lo último pedía su clave (`ai-key-offer`).
                    window.dispatchEvent(new CustomEvent('winslim:terminal-exited', { detail: { tabId, code } }));
                });
                outputQueues.set(tabId, queued);
                void queued.then(() => {
                    if (outputQueues.get(tabId) !== queued) return;
                    outputQueues.delete(tabId);
                    window.dispatchEvent(new CustomEvent('winslim:terminal-output-idle', { detail: { tabId } }));
                });
            }),

            api.onTabClosed((event) => {
                invalidateTerminalOutput(event.tabId);
                app.handleTabClosed(event);
                installQueue.tabGone(event.tabId);
            }),

            api.onEnvironmentChanged((event) => {
                app.applyEnvironmentChange(event);
            }),

            api.onEnvironmentsUpdated((inventory) =>
                app.applyInventory(inventory),
            ),

            api.onAgentControl((request) => {
                if (request.confirm && !controlAllowedForSession) controlQueue = [...controlQueue, request];
                else void runControl(request);
            }),

            // Una pestaña que pidió otro programa (`wterminal open`, 11-12).
            api.onExternalOpen((event) => void app.adoptTab(event.tabId, true)),

            api.onCommandNotFound((event) => {
                // «No volver a mostrar» del aviso lo apaga (17-11).
                if (app.preferences?.suggestMissingTools === false) return;
                app.noteSuggestion(event.tabId, event.suggestion);
            }),

        ];

        // Se consulta desde la interfaz y se espera el resultado de la promesa
        // IPC. Antes el backend emitía un evento en paralelo durante el arranque;
        // si terminaba antes de registrar este listener, el aviso se perdía.
        const updateCheck = perf.start('update.check', { source: 'startup' });
        void api.checkForUpdateOnStartup()
            .then((status) => {
                updateCheck(status.available ? 'available' : 'none', {
                    latestVersion: status.latestVersion,
                    canSelfUpdate: status.canSelfUpdate,
                    reason: status.error ? 'unavailable' : undefined,
                });
                // La respuesta puede llegar tarde: si mientras tanto se pidió
                // «No volver a mostrar», no sale (24-11).
                if (
                    status.available
                    && status.canSelfUpdate
                    && app.preferences?.checkUpdatesOnStartup !== false
                    && !updateWasDismissed(status.latestVersion)
                ) update = status;
            })
            .catch((cause) => {
                updateCheck('error', { error: String(cause).slice(0, 300) });
                void api.reportFrontendError({
                    message: `No se pudo comprobar la actualización: ${String(cause).slice(0, 300)}`,
                });
            });

        const packageUpdateCheck = perf.start('package-updates.check', { source: 'startup' });
        // En bajo consumo, `winget` espera dos minutos para no competir con la
        // primera pestaña.
        const lowPowerDelay = app.preferences?.lowPowerMode ? 120_000 : 0;
        void new Promise((resolveDelay) => setTimeout(resolveDelay, lowPowerDelay))
            .then(() => api.checkPackageUpdatesOnStartup())
            .then((status) => {
                packageUpdateCheck(status.available ? 'available' : 'none', {
                    manager: status.manager,
                });
                // winget puede tardar más de un minuto: si mientras tanto se
                // pidió «No volver a mostrar», el aviso ya no sale (24-11:
                // salía igual y la prueba de los avisos lo cazó).
                if (
                    status.available
                    && app.preferences?.checkPackageUpdatesOnStartup !== false
                    && !packageUpdateWasDismissed(status.manager)
                ) {
                    packageUpdates = status;
                }
            })
            .catch((cause) => {
                packageUpdateCheck('error', { error: String(cause).slice(0, 300) });
                void api.reportFrontendError({
                    message: `No se pudieron comprobar las actualizaciones de paquetes: ${String(cause).slice(0, 300)}`,
                });
            });

        // Versiones nuevas de los proyectos de GitHub (21-12): releases
        // descargadas y clones. Espera como la de programas en bajo consumo.
        const projectUpdateCheck = perf.start('project-updates.check', { source: 'startup' });
        void new Promise((resolveDelay) => setTimeout(resolveDelay, lowPowerDelay))
            .then(() => api.checkProjectUpdatesOnStartup())
            .then((status) => {
                projectUpdateCheck(status.available ? 'available' : 'none', {
                    releases: status.releases.length,
                    clones: status.clones.length,
                });
                if (
                    status.available
                    && app.preferences?.checkProjectUpdatesOnStartup !== false
                    && !projectUpdateWasDismissed(status.signature)
                ) {
                    projectUpdates = status;
                }
            })
            .catch((cause) => {
                projectUpdateCheck('error', { error: String(cause).slice(0, 300) });
                void api.reportFrontendError({
                    message: `No se pudieron comprobar las versiones nuevas de los proyectos: ${String(cause).slice(0, 300)}`,
                });
            });

        perf.markOnce('frontend-mounted', 'frontend.mounted');
        const initialLoad = perf.start('app.initial-load');
        void app.load()
            .then(async () => {
                initialLoad('ok', {
                    tabs: app.tabs.length,
                    environments: app.environments.length,
                });
                ready = true;
                considerProfileOffer();
                await tick();
                perf.timeToOnce('ui-shell-ready', 'app.ui-shell-visible', {
                    tabs: app.tabs.length,
                });
            })
            .catch((cause) => {
                initialLoad('error', { error: String(cause).slice(0, 300) });
                startupError = String(cause);
                // La ventana se mantiene oculta durante un arranque correcto
                // para no enseñar un frame blanco. Si la carga falla antes de
                // crear el PTY, revelar el error es la única ruta recuperable.
                void api.revealWindow().catch((revealError) => {
                    console.error('[App] no se pudo mostrar el error de arranque', revealError);
                });
                void api.reportFrontendError({
                    message: `No se pudo iniciar la interfaz: ${startupError}`,
                });
            });

        // Los errores del frontend acaban en el mismo archivo de log que los del
        // backend, que es donde se mira cuando algo falla.
        const onError = (event: ErrorEvent) =>
            api.reportFrontendError({
                message: event.message,
                source: event.filename,
                line: event.lineno,
                stack: event.error?.stack,
            });
        const onRejection = (event: PromiseRejectionEvent) =>
            api.reportFrontendError({ message: String(event.reason) });

        window.addEventListener("error", onError);
        window.addEventListener("unhandledrejection", onRejection);
        const onAdminNeeded = (event: Event) => {
            adminNeeded = (event as CustomEvent<{ actionId: string; error: string }>).detail;
        };
        window.addEventListener(api.ADMIN_NEEDED_EVENT, onAdminNeeded);
        // Una instalación lanzada desde cualquier panel: al terminar se
        // repite la detección sola (20-12, `appState` › `noteCommandFinished`).
        const onInstallStarted = (event: Event) => {
            const detail = (event as CustomEvent<{ tabId: string; actionId: string }>).detail;
            app.trackInstall(detail.tabId, detail.actionId);
        };
        window.addEventListener(api.INSTALL_STARTED_EVENT, onInstallStarted);
        const onControlKeyState = (event: KeyboardEvent) => {
            if (event.code === "ControlLeft") leftControlPressed = event.type === "keydown";
        };
        const onWindowBlur = () => { leftControlPressed = false; };
        window.addEventListener("keydown", onControlKeyState, true);
        window.addEventListener("keyup", onControlKeyState, true);
        window.addEventListener("blur", onWindowBlur);
        window.addEventListener("keydown", onShortcut, true);

        return () => {
            window.removeEventListener('winslim:environment-switch-started', onEnvironmentSwitchStarted);
            environmentSwitchStarted.clear();
            window.removeEventListener('winslim:open-settings', openSettingsFromTerminal);
            window.removeEventListener('winslim:open-panel', openPanelFromTerminal);
            window.removeEventListener("error", onError);
            window.removeEventListener("unhandledrejection", onRejection);
            window.removeEventListener(api.ADMIN_NEEDED_EVENT, onAdminNeeded);
            window.removeEventListener(api.INSTALL_STARTED_EVENT, onInstallStarted);
            window.removeEventListener("keydown", onControlKeyState, true);
            window.removeEventListener("keyup", onControlKeyState, true);
            window.removeEventListener("blur", onWindowBlur);
            window.removeEventListener("keydown", onShortcut, true);
            for (const pending of unlisteners)
                void pending.then((stop) => stop());
            outputQueues.clear();
            outputEpochs.clear();
        };
    });

    // El modo limpio también puede activarse desde Ajustes o al arrancar con
    // la preferencia guardada. Detectar la entrada aquí mantiene el cierre
    // «esta vez» limitado a una sola sesión en todas esas rutas.
    $effect(() => {
        const cleanMode = app.preferences?.terminalOnlyMode === true;
        if (cleanMode && !cleanModeObserved) hideTerminalOnlyGuideForSession = false;
        cleanModeObserved = cleanMode;
    });
</script>

<main
    class:platform-linux={app.appInfo?.platform === "linux"}
    class:first-steps-active={firstStepsActive}
    class:terminal-only={app.preferences?.terminalOnlyMode === true}
    style:--frame-height={frameHeight ? `${frameHeight}px` : undefined}
    data-window-mode={app.preferences?.terminalOnlyMode === true ? "terminal-only" : "normal"}
    data-toolbar={app.skin?.layout.toolbar}
    data-tabs={app.skin?.layout.tabs}
    data-explorer={app.skin?.layout.explorer}
    data-chat={app.skin?.layout.chat}
    data-buttons={app.skin?.layout.buttons}
    aria-label={app.preferences?.terminalOnlyMode === true
        ? app.t("settings.terminalOnlyMode", "Modo de terminal limpia")
        : "Terminal"}
>
    {#if startupError}
        <section class="startup-error" role="alert">
            <h1>{app.t("startup.errorTitle", "La terminal no pudo iniciar la interfaz")}</h1>
            <p>{startupError}</p>
        </section>
    {/if}
    <!-- Las barras y la zona de trabajo, cada una en su hueco (app.css): un tema
         instalable las mueve a cualquier lado y los avisos siguen debajo. -->
    <div class="frame" bind:clientHeight={frameHeight}>
    {#if app.preferences?.terminalOnlyMode !== true}
        <Toolbar
            onOpenDeps={() => void loadPanel("deps")}
            onOpenSettings={() => void loadPanel("settings")}
            onOpenScripts={() => void loadPanel("scripts")}
            onOpenProjects={() => void loadPanel("projects")}
        />
        {#if app.preferences?.showTabBar !== false}<TabBar />{/if}
    {/if}

    <div class="workspace" data-part="workspace">
        {#if app.preferences?.showExplorerPanel !== false}
            <ExplorerSidebar />
        {/if}

        <!-- La rejilla: una casilla es la vista normal, y de dos a cuatro es la
             vista dividida. Los paneles NO se destruyen al ocultarse — cada uno
             guarda su xterm con su historial —, así que lo que cambia es solo
             cuál se ve y en qué casilla. -->
        <div
            class="grid"
            data-part="terminals"
            style="--panes: {app.panes.length < 2 ? 1 : app.panes.length}"
        >
            {#if ready}
                {#each app.tabs as tab (tab.id)}
                    {@const pane = app.visibleTabs.indexOf(tab.id)}
                    <div
                        class="cell"
                        data-part="terminal"
                        data-shell={app.shellOf(tab.id)}
                        class:hidden={pane === -1}
                        class:wide={app.panes.length === 3 && pane === 2}
                        data-tab-id={tab.id}
                        class:focused={app.panes.length > 1 &&
                            tab.id === app.activeTabId}
                        style:order={pane}
                        style:--terminal-bg={app.skin?.shells?.[app.shellOf(tab.id)] ? app.paintedFor(tab.id)?.terminalBackground : undefined}
                        onpointerdown={() => void app.activateTab(tab.id)}
                        role="presentation"
                    >
                        <TerminalPane tabId={tab.id} active={pane !== -1} />
                    </div>
                {/each}
            {/if}
        </div>

        <!-- Chat lateral con los agentes de IA (a la derecha): no tapa la
             terminal, la estrecha. -->
        {#if app.agentChatVisible && app.preferences?.agentChat !== false}
            <!-- Varios chats en paralelo, uno por pestaña (14-11). -->
            <AgentChats />
        {/if}
    </div>
    </div>

    {#if app.preferences?.terminalOnlyMode === true && app.preferences.showTerminalOnlyGuide !== false && !hideTerminalOnlyGuideForSession}
        <div class="terminal-only-guide" data-part="notice" role="status" aria-live="polite">
            <!-- Un atajo vacío está desasignado: anunciar el de fábrica sería
                 mentir, así que la guía indica la salida que siempre existe. -->
            <span>{app.preferences.shortcutToggleTerminalOnly
                    ? app
                          .t(
                              "terminal.terminalOnlyGuide",
                              "Modo de pantalla limpia · Atajo: {shortcut} para volver al modo normal · Cambia el atajo en Ajustes.",
                          )
                          .replace("{shortcut}", formatShortcut(app.preferences.shortcutToggleTerminalOnly))
                    : app.t("terminal.terminalOnlyGuideNoShortcut", "Modo de pantalla limpia · Sin atajo para volver al modo normal · Escribe :settings en la terminal para asignar uno o desactivar el modo.")}</span>
            <div class="terminal-only-guide-actions">
                <button
                    type="button"
                    class="terminal-only-guide-action"
                    data-testid="terminal-only-guide-dismiss"
                    onclick={() => (hideTerminalOnlyGuideForSession = true)}
                >{app.t("update.later", "Ahora no")}</button>
                <button
                    type="button"
                    class="terminal-only-guide-action terminal-only-guide-action-danger"
                    data-testid="terminal-only-guide-never"
                    onclick={() => {
                        hideTerminalOnlyGuideForSession = true;
                        void app.savePreferences({ showTerminalOnlyGuide: false });
                    }}
                >{app.t("notice.never", "No volver a mostrar")}</button>
            </div>
        </div>
    {/if}

    <!-- Una IA pide algo con `wterminal --ctl` que necesita permiso (14-11):
         va primero, porque la IA espera la respuesta. -->
    {#if controlQueue.length}
        {@const request = controlQueue[0]}
        <div class="terminal-only-guide agent-control-request" data-protected role="alertdialog" aria-live="assertive" data-testid="agent-control-request">
            <span>{app.t("agentControl.ask", "Una IA quiere {what}.").replace("{what}", describeControl(request))}{controlQueue.length > 1 ? ` (+${controlQueue.length - 1})` : ""}</span>
            <div class="terminal-only-guide-actions">
                <button type="button" class="terminal-only-guide-action" data-testid="agent-control-allow" onclick={() => decideControl(true)}>{app.t("agentControl.allow", "Permitir")}</button>
                <button type="button" class="terminal-only-guide-action" data-testid="agent-control-allow-session" onclick={() => decideControl(true, true)}>{app.t("agentControl.allowSession", "Permitir en esta sesión")}</button>
                <button type="button" class="terminal-only-guide-action terminal-only-guide-action-danger" data-testid="agent-control-deny" onclick={() => decideControl(false)}>{app.t("agentControl.deny", "Denegar")}</button>
            </div>
        </div>
    {/if}

    <!-- Un tema instalable se prueba antes de guardarlo. `data-panel-toggle`:
         pulsar aquí no cierra Ajustes, desde donde se suele probar. -->
    {#if app.skinDraft?.live}
        <div class="update" data-protected data-panel-toggle role="status" data-testid="skin-live">
            <span>{app.t("skin.edit.liveBar", "Así queda el tema que editas: «{name}».").replace("{name}", app.skinDraft.skin.name)}</span>
            <div class="update-actions">
                <button type="button" data-testid="skin-live-undo" onclick={() => app.showSkinDraft(false)}>{app.t("skin.undo", "Quitar el tema")}</button>
            </div>
        </div>
    {:else if app.skinTrial && app.skin}
        <div class="update" data-protected data-panel-toggle role="alert" data-testid="skin-trial" data-skin-id={app.skinTrial.id}>
            <span>{app.t("skin.trial", "Probando el tema «{name}». Si no lo conservas, se quita solo en {seconds} s.")
                .replace("{name}", app.skinText(app.skin, "name"))
                .replace("{seconds}", String(app.skinTrial.seconds))}</span>
            <div class="update-actions">
                <button type="button" class="primary" data-testid="skin-trial-keep" onclick={() => void app.endSkinTrial(true)}>{app.t("skin.keep", "Conservar")}</button>
                <button type="button" data-testid="skin-trial-undo" onclick={() => void app.endSkinTrial(false)}>{app.t("skin.undo", "Quitar el tema")}</button>
            </div>
        </div>
    {/if}

    <!-- Los avisos de abajo (17-11, Romen): todos con la misma barra que el
         de las actualizaciones de WinGet, y todos con «No volver a mostrar»,
         que se recupera en Ajustes > Avisos. Los que ofrecen instalar algo
         (gsudo y el ayudante de la shell: Clink, PSReadLine, ble.sh) van
         encima del de WinGet; si coinciden, se apilan. -->
    {#if gsudoOfferVisible}
        <div class="update" data-part="notice" role="status" aria-live="polite" data-testid="gsudo-offer">
            <span>
                {app.t("gsudoOffer.text", "NSudo está instalado, pero WTerminal no es administrador y no puede abrir sus pestañas. Con gsudo, cada pestaña de NSudo pide permiso (UAC) solo para ella, sin abrir WTerminal entero como administrador.")}
                {#if gsudoError}<strong class="update-error" role="alert">{gsudoError}</strong>{/if}
            </span>
            <div class="update-actions">
                <button
                    type="button"
                    class="primary"
                    data-testid="gsudo-offer-install"
                    disabled={gsudoInstalling || !app.activeTabId}
                    onclick={installGsudo}
                >{app.t("gsudoOffer.install", "Instalar gsudo")}</button>
                <button
                    type="button"
                    data-testid="gsudo-offer-dismiss"
                    onclick={() => (hideGsudoOfferForSession = true)}
                >{app.t("update.later", "Ahora no")}</button>
                <button
                    type="button"
                    data-testid="gsudo-offer-never"
                    onclick={() => {
                        hideGsudoOfferForSession = true;
                        neverShowAgain({ offerGsudo: false });
                    }}
                >{app.t("notice.never", "No volver a mostrar")}</button>
            </div>
        </div>
    {/if}

    <!-- Una acción necesita administrador (21-11): la pidió el usuario, así
         que sale siempre, con las dos salidas posibles y «Cerrar». -->
    {#if adminNeeded}
        <div class="update" data-protected role="alert" data-testid="admin-needed" data-action={adminNeeded.actionId}>
            <span>
                {app.t("adminNeeded.text", "Esta acción necesita permisos de administrador. Con gsudo, Windows pedirá permiso (UAC) solo para ella; también puedes reiniciar WTerminal como administrador.")}
                {#if gsudoError}<strong class="update-error" role="alert">{gsudoError}</strong>{/if}
            </span>
            <div class="update-actions">
                <button
                    type="button"
                    class="primary"
                    data-testid="admin-needed-gsudo"
                    disabled={gsudoInstalling || !app.activeTabId}
                    onclick={async () => {
                        await installGsudo();
                        if (!gsudoError) adminNeeded = null;
                    }}
                >{app.t("gsudoOffer.install", "Instalar gsudo")}</button>
                <button
                    type="button"
                    data-testid="admin-needed-restart"
                    disabled={adminRestarting}
                    onclick={async () => {
                        adminRestarting = true;
                        try {
                            await api.restartAsAdmin();
                        } catch (cause) {
                            gsudoError = String(cause);
                        } finally {
                            adminRestarting = false;
                        }
                    }}
                >{app.t("settings.restartAsAdmin", "Reiniciar como administrador")}</button>
                <button
                    type="button"
                    data-testid="admin-needed-close"
                    onclick={() => (adminNeeded = null)}
                >{app.t("common.close", "Cerrar")}</button>
            </div>
        </div>
    {/if}

    <!-- Al shell de la pestaña le falta su ayudante (14-11, Romen); desde el
         17-11, la misma barra que WinGet, encima de ella. -->
    {#if shellAssistOffer}
        {@const offer = shellAssistOffer}
        <div class="update" data-part="notice" role="status" aria-live="polite" data-testid="shell-assist-offer" data-shell={offer.kind}>
            <span>{app.t("shellAssistOffer.text", "Esta pestaña de {shell} no tiene sugerencias ni colores al escribir: falta {tool}.")
                .replace("{shell}", offer.distro ? `${offer.kind} (${offer.distro})` : offer.kind === "powershell" ? "PowerShell" : offer.kind)
                .replace("{tool}", offer.label)}</span>
            <div class="update-actions">
                <button
                    type="button"
                    class="primary"
                    data-testid="shell-assist-offer-install"
                    onclick={() => installShellAssistFromOffer(offer)}
                >{app.t("shellAssistOffer.install", "Instalar {tool}").replace("{tool}", offer.label)}</button>
                <button
                    type="button"
                    data-testid="shell-assist-offer-dismiss"
                    onclick={() => (shellAssistOfferHidden[offer.key] = true)}
                >{app.t("update.later", "Ahora no")}</button>
                <button
                    type="button"
                    data-testid="shell-assist-offer-never"
                    onclick={() => {
                        shellAssistOfferHidden[offer.key] = true;
                        neverShowAgain({ offerShellAssist: false });
                    }}
                >{app.t("notice.never", "No volver a mostrar")}</button>
            </div>
        </div>
    {/if}

    <ConfirmDialog />
    <MissingToolDialog onOpenDependencies={() => { panels.show("deps"); void loadPanel("deps"); }} />

    {#if app.activeTabId && app.suggestions[app.activeTabId]}
        {@const suggestion = app.suggestions[app.activeTabId]}
        <div class="suggestion" data-part="notice" role="status">
            <span>
                {app
                    .t("suggestion.missing", "{tool} no está instalado.")
                    .replace("{tool}", suggestion.label)}
            </span>
            <div class="suggestion-actions">
                <!-- Con acción automática, el botón abre el popup que la
                     instala directamente, a la vista en una pestaña (20-12:
                     «ofreciendo instalar dicha herramienta directamente, para
                     no buscarla»). Sin ella (WSL, Chocolatey o una descarga
                     manual), lleva al panel de dependencias. -->
                <button
                    type="button"
                    data-testid="missing-tool-install"
                    onclick={() => {
                        app.dismissSuggestion(app.activeTabId!);
                        if (suggestion.actionId) {
                            app.offerToolInstall(suggestion, "", true);
                            return;
                        }
                        panels.show("deps");
                        void loadPanel("deps");
                    }}
                >
                    {#if suggestion.actionId}
                        {app
                            .t("suggestion.install", "Instalar {tool}")
                            .replace("{tool}", suggestion.label)}
                    {:else}
                        {app.t("toolbar.deps", "Entorno y dependencias")}
                    {/if}
                </button>
                <button
                    type="button"
                    onclick={() => app.dismissSuggestion(app.activeTabId!)}
                >
                    {app.t("suggestion.dismiss", "Descartar")}
                </button>
                <button
                    type="button"
                    data-testid="missing-tool-never"
                    onclick={() => {
                        app.dismissSuggestion(app.activeTabId!);
                        neverShowAgain({ suggestMissingTools: false });
                    }}
                >
                    {app.t("notice.never", "No volver a mostrar")}
                </button>
            </div>
        </div>
    {/if}

    {#each app.commandDoneNotices as notice (notice.id)}
        <!-- La orden larga de otra pestaña terminó (26-11). -->
        <div class="update command-done" data-part="notice" class:failed={notice.failed} role="status" aria-live="polite" data-testid="command-done-notice" data-tab-id={notice.tabId}>
            <span>{notice.text}</span>
            <div class="update-actions">
                <button
                    type="button"
                    class="primary"
                    data-testid="command-done-go"
                    onclick={() => { app.dismissCommandDone(notice.id); void app.openTab(notice.tabId); }}
                >{app.t('terminal.commandDoneGo', 'Ir a la pestaña')}</button>
                <button type="button" data-testid="command-done-close" onclick={() => app.dismissCommandDone(notice.id)}>{app.t('terminal.commandDoneClose', 'Cerrar')}</button>
                <button
                    type="button"
                    data-testid="command-done-never"
                    onclick={() => { app.dismissCommandDone(notice.id); neverShowAgain({ commandDoneOtherTab: false }); }}
                >{app.t('notice.never', 'No volver a mostrar')}</button>
            </div>
        </div>
    {/each}

    {#if lowPowerReason && !hideLowPowerForSession && !importSuggestion && !packageUpdates?.available && !update}
        <div class="update" data-part="notice" role="status" aria-live="polite" data-testid="low-power-suggestion">
            <span>
                {app.t('lowPower.suggestion', 'Como {reason}, el modo de bajo consumo puede hacer que WTerminal arranque más ágil.').replace('{reason}', lowPowerReason)}
            </span>
            <div class="update-actions">
                <button type="button" class="primary" data-testid="low-power-accept" onclick={acceptLowPower}>{app.t('lowPower.enable', 'Activar')}</button>
                <button type="button" data-testid="low-power-later" onclick={() => (hideLowPowerForSession = true)}>{app.t('update.later', 'Ahora no')}</button>
                <button type="button" data-testid="low-power-dismiss" onclick={dismissLowPower}>{app.t('notice.never', 'No volver a mostrar')}</button>
            </div>
        </div>
    {/if}

    <!-- Algo impide virtualizar al abrir WSL (21-12). Lo pide la pestaña que
         se acaba de abrir, así que no espera a los demás avisos. -->
    {#if wslVirtualizationNotice}
        <div class="update" data-part="notice" role="status" aria-live="polite" data-testid="wsl-virtualization-notice" data-issue={wslVirtualizationNotice.issue}>
            <span>{wslVirtualizationText}</span>
            <div class="update-actions">
                <button type="button" data-testid="wsl-virtualization-notice-dismiss" onclick={() => (wslVirtualizationNotice = null)}>{app.t('update.later', 'Ahora no')}</button>
                <button
                    type="button"
                    data-testid="wsl-virtualization-notice-never"
                    onclick={() => {
                        wslVirtualizationNotice = null;
                        neverShowAgain({ checkWslVirtualization: false });
                    }}
                >{app.t('notice.never', 'No volver a mostrar')}</button>
            </div>
        </div>
    {/if}

    <!-- Ningún perfil portable en su carpeta (17-11, Romen): un aviso cada
         vez, cuando no hay otro abajo. -->
    {#if profileOffer && !gsudoOfferVisible && !shellAssistOffer && !(lowPowerReason && !hideLowPowerForSession) && !importSuggestion && !packageUpdates?.available && !update}
        <div class="update" data-part="notice" role="status" aria-live="polite" data-testid="profile-offer">
            <span>
                {#if profileOfferAuto}
                    <span data-testid="profile-offer-auto">{app.t('profileOffer.textAuto', 'Ya tienes el perfil automático ({name}), que se reescribe solo con cada cambio de ajustes. No tienes ninguno propio: guarda uno para tener una copia fija que no cambie.').replace('{name}', profileOfferAuto.name)}</span>
                {:else}
                    {app.t('profileOffer.text', 'No tienes ningún perfil portable guardado. Con uno recuperas tus ajustes y tus plugins al reinstalar o en otro equipo.')}
                {/if}
                <small>{app.t('profileOffer.where', 'Se guarda en {dir}').replace('{dir}', profileOffer.dir)}</small>
                {#if profileOfferError}<strong class="update-error" role="alert">{profileOfferError}</strong>{/if}
            </span>
            <div class="update-actions">
                <button type="button" class="primary" data-testid="profile-offer-save" disabled={profileSaving} onclick={saveProfileFromOffer}>
                    {profileSaving ? app.t('profileOffer.saving', 'Guardando…') : app.t('profileOffer.save', 'Guardar perfil')}
                </button>
                <button type="button" data-testid="profile-offer-dismiss" onclick={() => (profileOffer = null)}>{app.t('update.later', 'Ahora no')}</button>
                <button
                    type="button"
                    data-testid="profile-offer-never"
                    onclick={() => {
                        profileOffer = null;
                        neverShowAgain({ offerPortableProfile: false });
                    }}
                >{app.t('notice.never', 'No volver a mostrar')}</button>
            </div>
        </div>
    {/if}

    <!-- Ajustes cambiados con un perfil ya guardado (21-11, Romen). Lo pide
         lo que el usuario acaba de hacer, así que no espera a los demás. -->
    {#if profileUpdateOffer}
        <div class="update" data-part="notice" role="status" aria-live="polite" data-testid="profile-update-offer">
            <span>
                {app.t('profileUpdate.text', 'Has cambiado ajustes. ¿Los guardas en tu perfil portable para no perderlos al reinstalar o en otro equipo?')}
                <small>{app.t('profileUpdate.current', 'Perfil actual: {name}').replace('{name}', profileUpdateOffer.name)}</small>
                {#if profileUpdateError}<strong class="update-error" role="alert">{profileUpdateError}</strong>{/if}
            </span>
            <div class="update-actions">
                <button type="button" class="primary" data-testid="profile-update-current" disabled={profileUpdateSaving} onclick={() => saveProfileUpdate('current')}>
                    {profileUpdateSaving ? app.t('profileOffer.saving', 'Guardando…') : app.t('profileUpdate.saveCurrent', 'Guardar en el perfil actual')}
                </button>
                <button type="button" data-testid="profile-update-new" disabled={profileUpdateSaving} onclick={() => saveProfileUpdate('new')}>{app.t('profileUpdate.saveNew', 'Crear otro perfil')}</button>
                <button type="button" data-testid="profile-update-dismiss" onclick={() => (profileUpdateOffer = null)}>{app.t('update.later', 'Ahora no')}</button>
                <button
                    type="button"
                    data-testid="profile-update-never"
                    onclick={() => {
                        profileUpdateOffer = null;
                        neverShowAgain({ offerProfileUpdate: false });
                    }}
                >{app.t('notice.never', 'No volver a mostrar')}</button>
            </div>
        </div>
    {/if}

    <!-- Un aviso cada vez: la sugerencia de importar espera a que no haya
         otro aviso abajo para no apilar barras. -->
    {#if importSuggestion && !packageUpdates?.available && !update}
        <div class="update" data-part="notice" role="status" aria-live="polite" data-testid="import-suggestion">
            <span>
                {app
                    .t('projects.importSuggestion', 'Esta carpeta es el repositorio {repo}. ¿Añadirlo a Proyectos?')
                    .replace('{repo}', importSuggestion.fullName)}
            </span>
            <div class="update-actions">
                <button type="button" class="primary" data-testid="import-suggestion-accept" onclick={acceptImportSuggestion}>
                    {app.t('projects.import', 'Importar…')}
                </button>
                <button type="button" data-testid="import-suggestion-dismiss" onclick={dismissImportSuggestion}>
                    {app.t('projects.importDismissRepo', 'No sugerir este')}
                </button>
                <button
                    type="button"
                    data-testid="import-suggestion-never"
                    onclick={() => {
                        importSuggestion = null;
                        neverShowAgain({ suggestRepositoryImport: false });
                    }}
                >
                    {app.t('notice.never', 'No volver a mostrar')}
                </button>
            </div>
        </div>
    {/if}

    {#if packageUpdates?.available && installQueue.total === 0}
        <div class="update" data-part="notice" role="status" aria-live="polite">
            <span>
                {app
                    .t('update.packagesAvailable', 'Hay programas con versión nueva en {sources}.')
                    .replace(
                        '{sources}',
                        (packageUpdates.sources ?? []).length > 0
                            ? (packageUpdates.sources ?? []).map((source) => `${source.label} (${source.count})`).join(', ')
                            : packageUpdates.manager === 'winget' ? 'WinGet' : packageUpdates.manager ?? '',
                    )}

                {#if packageUpdateError}
                    <strong class="update-error">{packageUpdateError}</strong>
                {/if}
            </span>
            <div class="update-actions">
                {#if packageUpdateAction(packageUpdates)}
                    <button
                        type="button"
                        class="primary"
                        data-testid="package-update-now"
                        disabled={packageUpdateRunning || !app.activeTabId}
                        onclick={() => runPackageUpdates()}
                    >
                        {packageUpdateRunning
                            ? app.t('update.installing', 'Actualizando…')
                            : (packageUpdates.sources ?? []).length > 1
                              ? app.t('update.packagesAll', 'Actualizar todo')
                              : app.t('update.packagesNow', 'Actualizar')}
                    </button>
                {/if}
                {#if (packageUpdates.sources ?? []).filter((source) => source.actionId).length > 1}
                    {#each (packageUpdates.sources ?? []).filter((source) => source.actionId) as source (source.id)}
                        <button
                            type="button"
                            data-testid={`package-update-source-${source.id}`}
                            disabled={packageUpdateRunning || !app.activeTabId}
                            title={app.t('update.packagesOnlyTitle', 'Actualizar solo {source}').replace('{source}', source.label)}
                            onclick={() => runPackageUpdates(source.actionId)}
                        >{source.label} · {source.count}</button>
                    {/each}
                {/if}
                {#if (packageUpdates.sources ?? []).length > 0}
                    <button
                        type="button"
                        data-testid="package-update-choose"
                        aria-expanded={packageUpdateChoosing}
                        onclick={() => { packageUpdateChoosing = !packageUpdateChoosing; }}
                    >{app.t('update.packagesChoose', 'Elegir de qué avisar…')}</button>
                {/if}
                <button type="button" data-testid="package-update-dismiss" onclick={dismissPackageUpdates}>
                    {app.t('update.later', 'Ahora no')}
                </button>
                <button
                    type="button"
                    data-testid="package-update-never"
                    onclick={() => {
                        dismissPackageUpdates();
                        neverShowAgain({ checkPackageUpdatesOnStartup: false });
                    }}
                >
                    {app.t('notice.never', 'No volver a mostrar')}
                </button>
            </div>
            {#if packageUpdateChoosing}
                <div class="update-actions update-choose" data-testid="package-update-choose-row">
                    {#each packageUpdates.sources ?? [] as source (source.id)}
                        <button
                            type="button"
                            class="update-mute"
                            data-testid={`package-update-mute-${source.id}`}
                            title={app.t('update.packagesMuteTitle', 'No avisar más de {source} (se cambia en Ajustes › Aplicación)').replace('{source}', source.label)}
                            onclick={() => mutePackageSource(source.id)}
                        >{app.t('update.packagesMute', 'No avisar de {source}').replace('{source}', source.label)}</button>
                    {/each}
                </div>
            {/if}
        </div>
    {/if}

    <!-- Los programas marcados en el instalador, o los de un perfil con los
         Ajustes cerrados. Va antes que los avisos de actualizaciones. -->
    {#if chosenPrograms}
        <div class="update install-queue" data-part="notice" role="status" aria-live="polite" data-testid="install-queue-preparing">
            <span>{app.t('queue.preparing', 'Preparando lo que elegiste en el instalador ({count})…').replace('{count}', String(chosenPrograms.length))}</span>
        </div>
    {:else if installQueue.total > 0}
        <div class="update install-queue" data-part="notice" role="status" aria-live="polite" data-testid="install-queue-notice">
            <InstallQueueStatus />
        </div>
    {/if}

    <!-- Versiones nuevas de tus proyectos de GitHub (21-12). Espera a que no
         haya otro aviso de actualizaciones abajo. -->
    {#if projectUpdates?.available && !packageUpdates?.available && !update && installQueue.total === 0}
        <div class="update" data-part="notice" role="status" aria-live="polite" data-testid="project-update">
            <span>
                {app.t('update.projectsAvailable', 'Hay versiones nuevas de tus proyectos de GitHub.')}
                {#each projectUpdates.releases as release (release.fullName)}
                    <small>{app
                        .t('update.projectsRelease', '{repo}: de {from} a {to}')
                        .replace('{repo}', release.fullName)
                        .replace('{from}', release.currentTag)
                        .replace('{to}', release.latestTag)}{release.assets.length === 0
                        ? ` · ${app.t('update.projectsNoAsset', 'sin adjunto equivalente: míralo en Proyectos')}`
                        : ''}</small>
                {/each}
                {#if projectUpdates.clones.length > 0}
                    <small>{app
                        .t('update.projectsClones', 'Commits nuevos en: {repos}')
                        .replace('{repos}', projectUpdates.clones.map((clone) => `${clone.fullName} (${clone.branch})`).join(', '))}</small>
                {/if}
                {#if projectUpdateError}
                    <strong class="update-error">{projectUpdateError}</strong>
                {/if}
            </span>
            <div class="update-actions">
                {#if projectUpdates.clones.length > 0 || projectUpdates.releases.some((release) => release.assets.length > 0)}
                    <button
                        type="button"
                        class="primary"
                        data-testid="project-update-now"
                        disabled={projectUpdateRunning || !app.activeTabId}
                        onclick={runProjectUpdates}
                    >
                        {projectUpdateRunning
                            ? app.t('update.installing', 'Actualizando…')
                            : app.t('update.projectsNow', 'Descargar y actualizar')}
                    </button>
                {/if}
                <button
                    type="button"
                    data-testid="project-update-open"
                    onclick={() => {
                        panels.show('projects');
                        dismissProjectUpdates();
                    }}
                >
                    {app.t('update.projectsOpen', 'Ver en Proyectos')}
                </button>
                <button type="button" data-testid="project-update-dismiss" onclick={dismissProjectUpdates}>
                    {app.t('update.later', 'Ahora no')}
                </button>
                <button
                    type="button"
                    data-testid="project-update-never"
                    onclick={() => {
                        dismissProjectUpdates();
                        neverShowAgain({ checkProjectUpdatesOnStartup: false });
                    }}
                >
                    {app.t('notice.never', 'No volver a mostrar')}
                </button>
            </div>
        </div>
    {/if}

    <!-- Aviso de versión nueva. Va abajo y no en un diálogo: encontrar una
         actualización no es motivo para interrumpir lo que se esté haciendo. -->
    {#if update && installQueue.total === 0}
        <div class="update" data-part="notice" role="status">
            <span>
                {app
                    .t(
                        "update.available",
                        "Hay una versión más reciente: {version}.",
                    )
                    .replace("{version}", update.latestVersion ?? "")}
                {#if updateError}
                    <strong class="update-error">{updateError}</strong>
                {:else if update.installPath}
                    <small>
                        {app
                            .t("update.into", "Se instalará en {path}")
                            .replace("{path}", update.installPath)}
                    </small>
                {/if}
            </span>
            <div class="update-actions">
                <button
                    type="button"
                    class="primary"
                    disabled={updating}
                    onclick={async () => {
                        updating = true;
                        updateError = "";
                        try {
                            // Si va bien, el proceso muere durante esta llamada
                            // y no vuelve: lo que sigue solo corre si ha fallado.
                            const result = await api.installUpdate();
                            updateError =
                                result.error ??
                                app.t(
                                    "update.failed",
                                    "No se pudo actualizar.",
                                );
                        } catch (cause) {
                            updateError = String(cause);
                        } finally {
                            updating = false;
                        }
                    }}
                >
                    {updating
                        ? app.t("update.installing", "Actualizando…")
                        : app.t("update.install", "Actualizar y reiniciar")}
                </button>
                <button type="button" data-testid="update-dismiss" disabled={updating} onclick={dismissUpdate}>
                    {app.t("update.later", "Ahora no")}
                </button>
                <button
                    type="button"
                    data-testid="update-never"
                    disabled={updating}
                    onclick={() => {
                        dismissUpdate();
                        neverShowAgain({ checkUpdatesOnStartup: false });
                    }}
                >
                    {app.t("notice.never", "No volver a mostrar")}
                </button>
            </div>
        </div>
    {/if}

    {#key writtenWith}
        {#if panelViews.deps}
            <panelViews.deps bind:this={panelRefs.deps} />
        {/if}
        {#if panelViews.projects}
            <panelViews.projects bind:this={panelRefs.projects} />
        {/if}
        {#if panelViews.scripts}
            <panelViews.scripts bind:this={panelRefs.scripts} />
        {/if}
        {#if panelViews.store}
            <panelViews.store bind:this={panelRefs.store} />
        {/if}
    {/key}
    {#if panelViews.settings}
        <panelViews.settings bind:this={settings} />
    {/if}
    <!-- Siempre montada, no con Ajustes (04-12): dentro del panel
         la guía del primer arranque no salía hasta abrir Ajustes, y la paleta
         tampoco la abría. Sin activar no pinta nada. -->
    <FirstSteps bind:active={firstStepsActive} />
    {#if paletteOpen && ready}
        <CommandPalette onRun={runPaletteEntry} onClose={() => (paletteOpen = false)} />
    {/if}
    {#if historyOpen && ready}
        <HistorySearch onInsert={insertIntoActiveTerminal} onClose={() => (historyOpen = false)} />
    {/if}
</main>

<style>
    /* Mientras se ve la guía de primeros pasos, los avisos de abajo esperan:
       siguen en su estado y salen al cerrarla (21-11). */
    main.first-steps-active .update:not(.install-queue) {
        display: none;
    }

    main {
        display: flex;
        flex-direction: column;
        height: 100vh;
        background: var(--app-bg);
        color: var(--text);
    }

    .workspace {
        display: flex;
        flex: 1 1 auto;
        min-height: 0;
        background: var(--app-bg);
        padding: 4px;
    }

    /* En el modo de terminal limpia el borde nativo y el chrome de la app ya
       desaparecen; quitar también este marco de 4px evita una franja vacía y
       deja que xterm aproveche cada fila y columna de la ventana. */
    main.terminal-only .workspace {
        --terminal-padding: 0px;
        padding: 0;
    }

    main.terminal-only .cell {
        border-radius: 0;
        border-width: 0;
    }

    main.terminal-only .grid {
        gap: 0;
    }

    .terminal-only-guide {
        /* Mantener la guía en el flujo de la ventana reserva su propia fila.
           Cuando aparece el aviso de WinGet, una posición fija hacía que
           ambos elementos ocuparan el mismo borde inferior y se solaparan. */
        position: relative;
        z-index: 30;
        align-self: flex-end;
        box-sizing: border-box;
        margin: 10px 12px 0;
        max-width: min(92vw, 720px);
        padding: 6px 10px;
        border: 1px solid color-mix(in srgb, var(--accent) 55%, var(--border));
        border-radius: 5px;
        background: color-mix(in srgb, var(--surface) 92%, transparent);
        color: var(--muted);
        font: 12px/1.35 var(--terminal-font);
        text-align: right;
        user-select: none;
    }

    .terminal-only-guide-actions {
        display: inline-flex;
        flex-wrap: wrap;
        justify-content: flex-end;
        gap: 5px;
        margin-top: 4px;
    }

    .terminal-only-guide-action {
        padding: 2px 7px;
        border: 1px solid var(--border);
        border-radius: 3px;
        background: var(--surface-alt);
        color: var(--text);
        font: inherit;
        cursor: pointer;
    }

    .terminal-only-guide-action:hover,
    .terminal-only-guide-action:focus-visible {
        border-color: var(--accent);
        color: var(--accent);
    }

    .terminal-only-guide-action-danger {
        color: var(--muted);
    }

    .terminal-only-guide-action:disabled {
        opacity: 0.5;
        cursor: default;
    }

    .agent-control-request {
        border-color: var(--warning);
        color: var(--text);
    }

    /* Dos columnas a partir de la tercera casilla: con cuatro quedan 2x2, y con
       tres una fila de dos y una de una, que es como se reparte el hueco sin
       dejar una terminal de un palmo. */
    .grid {
        display: grid;
        /* Se queda con lo que dejan el explorador y el chat, pero nunca sin
           sitio: en una ventana estrecha son ellos los que encogen. */
        flex: 1 1 0;
        min-width: min(160px, 40%);
        grid-template-columns: repeat(min(var(--panes), 2), minmax(0, 1fr));
        grid-auto-rows: minmax(0, 1fr);
        gap: 6px;
        background: var(--app-bg);
    }

    .cell {
        position: relative;
        min-width: 0;
        min-height: 0;
        background: var(--terminal-bg);
        border: 1px solid var(--border);
        border-radius: 4px;
        overflow: hidden;
        transition:
            border-color 0.15s ease,
            box-shadow 0.15s ease;
    }

    /* Con tres paneles, el tercero ocupa toda la fila inferior. El índice se
       calcula sobre `visibleTabs`, así las pestañas ocultas no alteran qué
       casilla recibe la regla. */
    .cell.wide {
        grid-column: 1 / -1;
    }

    /* Cuál recibe lo que se teclea. */
    .cell.focused {
        border-color: var(--accent);
        box-shadow: 0 0 0 1px var(--accent);
    }

    /* `display: none` sí vale aquí: el xterm de dentro se oculta con
       `visibility` en su propio componente, que es lo que necesita para poder
       medirse. La casilla entera sí puede salir de la rejilla. */
    .cell.hidden {
        display: none;
    }

    /* Aviso de herramienta que falta. Es una barra fija abajo y no un diálogo:
       no debe robar el foco de la terminal ni tapar lo que se está leyendo.
       Instalar no ejecuta nada: abre el panel de dependencias, donde se ve el
       comando exacto antes de escribirlo en la terminal. */
    .suggestion {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 12px;
        padding: 6px 12px;
        background: var(--accent-soft);
        border-top: 1px solid var(--border);
        color: var(--text);
        font-size: calc(12px * var(--letters, 1));
    }

    .suggestion-actions {
        display: flex;
        flex: 0 0 auto;
        gap: 6px;
    }

    .startup-error {
        position: fixed;
        inset: 24px;
        z-index: 10000;
        overflow: auto;
        padding: 24px;
        border: 2px solid var(--danger);
        border-radius: 8px;
        background: var(--surface);
        color: var(--text);
        font: 14px/1.5 system-ui, sans-serif;
    }

    .suggestion button {
        padding: 2px 10px;
        border: 1px solid var(--border);
        border-radius: 3px;
        background: var(--surface);
        color: var(--text);
        font: inherit;
        font-size: calc(12px * var(--letters, 1));
        cursor: pointer;
    }

    .suggestion button:hover {
        background: var(--surface-hover);
    }

    /* Misma barra que el aviso de herramienta que falta, con el acento del
       tema: es información, no una alarma. */
    .update {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        justify-content: space-between;
        gap: 12px;
        padding: 6px 12px;
        border-top: 1px solid var(--accent);
        background: var(--accent-soft);
        color: var(--text);
        font-size: calc(12px * var(--letters, 1));
    }

    /* Una orden de otra pestaña que falló: con el color de los fallos. */
    .update.command-done.failed {
        border-top-color: var(--danger);
    }

    .update > span {
        flex: 1 1 280px;
        min-width: 0;
        overflow-wrap: anywhere;
    }

    .update small {
        display: block;
        color: var(--muted);
        font-size: calc(11px * var(--letters, 1));
    }

    .update-error {
        display: block;
        color: var(--danger);
        font-size: calc(11px * var(--letters, 1));
        font-weight: 400;
    }

    /* Puede encoger: con `0 0 auto` los botones no bajaban de línea y, con
       varios orígenes, «Ahora no» quedaba fuera de la ventana (23-12). */
    .update-actions {
        display: flex;
        flex: 0 1 auto;
        max-width: 100%;
        flex-wrap: wrap;
        justify-content: flex-end;
        gap: 6px;
    }

    .update-choose {
        flex-basis: 100%;
    }

    /* «No avisar de X» (23-12): más discreto que los de actualizar. */
    .update button.update-mute {
        border-style: dashed;
        color: var(--muted, inherit);
        font-size: 0.9em;
    }

    .update button {
        padding: 2px 10px;
        border: 1px solid var(--border);
        border-radius: 3px;
        background: var(--surface);
        color: var(--text);
        font: inherit;
        font-size: calc(12px * var(--letters, 1));
        cursor: pointer;
    }

    .update button.primary {
        border-color: var(--accent);
        font-weight: 600;
    }

    .update button:hover:not(:disabled) {
        background: var(--surface-hover);
    }

    .update button:disabled {
        opacity: 0.6;
        cursor: default;
    }
</style>
