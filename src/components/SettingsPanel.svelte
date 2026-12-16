<script lang="ts">
    // Panel de preferencias.
    //
    // Port de la sección `#settings-panel` de `electron/renderer`. Cuatro
    // secciones (Apariencia, Terminal, Comportamiento, Información) sobre un
    // borrador local que se guarda automáticamente tras cada cambio.
    //
    // Lo que se guarda no es lo que hay en el formulario: el backend valida
    // todos los valores y devuelve los que de verdad quedaron. La interfaz se
    // repinta con ESOS, no con los del formulario, así que un número fuera de
    // rango se ve corregido en el sitio en vez de aceptarse en silencio.

    import { tick } from "svelte";
    import * as api from "../lib/api";
    import { app } from "../lib/appState.svelte";
    import { fitFloatingTip, placeFloatingTip } from "../lib/floating-tip";
    import { includesLocalized } from "../lib/localization";
    import { panels } from "../lib/panels.svelte";
    import { changedFields, draftAfterLoad } from "../lib/settings-draft";
    import { settingsSearchVisibility, showSettingsIndex, visibleSettingsRows, type SettingsBlock } from "../lib/settings-search";
    import { environmentGroupLabel, environmentLabel, formatShortcut } from "../lib/command-palette";
    import {
        normalizeShortcut,
        shortcutConflicts,
        shortcutFromEvent,
        SHORTCUT_DEFINITIONS,
        SHORTCUT_PREFERENCE_KEYS,
        type ShortcutPreferenceKey,
    } from "../lib/shortcuts";
    import type { AiKeyStored, CustomTheme, DesktopIntegrationStatus, ToolchainStoreCategory, PathIntegrationStatus, PluginInfo, Preferences, ProfileStatus, ShellAssistComponent, ShellAssistStatus, StorageLocationInfo, ThemePreset, ToolchainStoreLocation, ToolchainStoreStatus, UpdateProgress, UpdateStatus, WindowsIntegrationStatus } from "../lib/types";
    import { NOTICE_SETTINGS, restoreAllNotices, type NoticeSetting } from "../lib/notices";
    import { BUSY_CATEGORIES, BUSY_TAB_COLORS, DEFAULT_BUSY_TAB_COLORS, formatCategoryColors, parseCategoryColors, type BusyCategory, type BusyTabColor } from "../lib/busy-tabs";
    import { openFirstSteps } from "../lib/first-steps";
    import Panel from "./Panel.svelte";
    import ProgramsSettings from "./ProgramsSettings.svelte";
    import WindowsIntegrationSettings from "./WindowsIntegrationSettings.svelte";
    import SettingsResetDialog from "./SettingsResetDialog.svelte";
    import { ANSI_COLOR_KEYS, clampUiScale, DEFAULT_ANSI_COLORS, effectivePalette, effectiveUiScale, themePreferencePatch, UI_SCALE_MAX, UI_SCALE_MIN } from "../lib/theme";

    type Section = "appearance" | "terminal" | "ai" | "behavior" | "shortcuts" | "system" | "programs" | "about";

    let section = $state<Section>("appearance");
    /** Borrador: una copia de las preferencias que solo existe mientras el
     *  panel está abierto. */
    let draft = $state<Preferences | null>(null);
    /** Lo guardado cuando se cargó el borrador. Al guardar solo se manda lo que
     *  el borrador cambió: lo demás pudo guardarlo otro control del panel o una
     *  orden `:set`. Antes iba el borrador entero, y el `onchange` del
     *  formulario devolvía «Aplicar los valores recomendados» (Programas, que
     *  se guarda directo) a su valor anterior 360 ms después (01-12). */
    let draftBase: Preferences | null = null;

    function resetDraft(): void {
        draft = app.preferences ? { ...app.preferences } : null;
        draftBase = app.preferences ? { ...app.preferences } : null;
    }

    function draftChanges(current: Preferences, against: Preferences | null = draftBase): Partial<Preferences> {
        const base = against;
        if (!base) return current;
        return Object.fromEntries(
            Object.entries(current).filter(
                ([key, value]) => JSON.stringify(value) !== JSON.stringify(base[key as keyof Preferences]),
            ),
        ) as Partial<Preferences>;
    }

    /** Pestañas ocupadas: el color de cada tipo de orden ('' = por turno). */
    function busyCategoryColor(category: BusyCategory): string {
        return parseCategoryColors(draft?.busyTabColors ?? DEFAULT_BUSY_TAB_COLORS)[category] ?? "";
    }
    function setBusyCategoryColor(category: BusyCategory, value: string): void {
        if (!draft) return;
        const colors = parseCategoryColors(draft.busyTabColors ?? "");
        if ((BUSY_TAB_COLORS as readonly string[]).includes(value)) colors[category] = value as BusyTabColor;
        else delete colors[category];
        draft.busyTabColors = formatCategoryColors(colors);
    }
    const busyCategoryName = (category: BusyCategory): string => ({
        logs: app.t("settings.busyCategoryLogs", "Registros que no paran (journalctl, tail -f, docker logs)"),
        server: app.t("settings.busyCategoryServer", "Servidores y modo desarrollo (npm run dev, vite)"),
        build: app.t("settings.busyCategoryBuild", "Compilaciones y pruebas (cargo build, make, npm test)"),
        install: app.t("settings.busyCategoryInstall", "Instalaciones y actualizaciones (winget, pip, npm install)"),
        network: app.t("settings.busyCategoryNetwork", "Red (ping, curl, git clone)"),
    })[category];
    const busyColorName = (color: BusyTabColor): string => ({
        red: app.t("tabs.colorRed", "Rojo"),
        orange: app.t("tabs.colorOrange", "Naranja"),
        yellow: app.t("tabs.colorYellow", "Amarillo"),
        green: app.t("tabs.colorGreen", "Verde"),
        cyan: app.t("tabs.colorCyan", "Turquesa"),
        blue: app.t("tabs.colorBlue", "Azul"),
        purple: app.t("tabs.colorPurple", "Morado"),
        pink: app.t("tabs.colorPink", "Rosa"),
    })[color];
    let status = $state("");
    let statusError = $state(false);
    let saving = $state(false);
    /** El guardado de este panel que está en vuelo, para esperarlo al cerrar. */
    let saveInFlight: Promise<void> = Promise.resolve();
    /** El borrador entero que deja en el backend lo último que este panel
     *  puso en la cola de guardados: la base de lo que se mande detrás. */
    let lastQueuedDraft: Preferences | null = null;
    /** Guardados de este panel que aún no han llegado al backend. */
    let queuedSaves = 0;
    /** Pone un guardado en la cola de la app y recuerda lo que deja. */
    function enqueueSave(changes: Partial<Preferences>, queued: Preferences): Promise<void> {
        queuedSaves += 1;
        lastQueuedDraft = queued;
        return app.savePreferences(changes).finally(() => {
            queuedSaves -= 1;
            if (queuedSaves === 0) lastQueuedDraft = null;
        });
    }
    let autoSaveTimer: ReturnType<typeof setTimeout> | undefined;
    let autoSaveQueued = $state(false);
    let autoSaveState = $state<'idle' | 'pending' | 'saving' | 'saved' | 'error'>('idle');
    // Una respuesta IPC antigua no puede reemplazar cambios hechos mientras
    // el guardado estaba en curso. La siguiente pasada guardará el borrador vivo.
    let draftRevision = 0;
    /** Lo que se sabe de la actualización. Se consulta al abrir la sección de
     *  Información, no al abrir el panel: es una petición a GitHub y no tiene
     *  por qué hacerse cada vez que alguien viene a cambiar un color. */
    let update = $state<UpdateStatus | null>(null);
    let updating = $state(false);
    let updateProgress = $state<UpdateProgress | null>(null);
    let plugins = $state<PluginInfo[]>([]);
    /** La carpeta de los perfiles portables y los que hay (17-11). */
    let profiles = $state<ProfileStatus | null>(null);
    /** Los avisos apagados ahora mismo, para el apartado «Avisos» (17-11):
     *  solo se listan, porque cada uno tiene su casilla en su sitio. */
    const hiddenNoticeRows = $derived(NOTICE_SETTINGS.filter((notice) => (app.appInfo?.platform === "windows" || !notice.windowsOnly)
        && (notice.key !== "aiKeyOffer" || app.appInfo?.aiKeysSupported !== false)
        && draft?.[notice.key] === false));
    let windowsIntegration = $state<WindowsIntegrationStatus | null>(null);
    /** Linux: «Abrir con LTerminal» en el gestor de archivos (17-11). */
    let desktopIntegration = $state<DesktopIntegrationStatus | null>(null);
    let pathIntegration = $state<PathIntegrationStatus | null>(null);
    /** Escribir el PATH avisa a todo Windows y puede tardar unos segundos. La
     *  casilla cambia al pulsarla, antes de que termine: sin bloquearla, un
     *  segundo clic lanzaba otra escritura cruzada con la primera y dejaba
     *  entradas de WTerminal sueltas en el PATH del usuario. */
    let pathIntegrationBusy = $state(false);
    /** Las claves de IA guardadas (solo el nombre de su variable): se leen al
     *  abrir la sección de Terminal y se pueden borrar desde aquí. */
    let savedAiKeys = $state<AiKeyStored[]>([]);
    let savedAiKeysLoaded = false;
    $effect(() => {
        if (section !== "terminal" || savedAiKeysLoaded || !app.appInfo?.aiKeysSupported) return;
        savedAiKeysLoaded = true;
        void api.aiKeyList().then((items) => { savedAiKeys = items; }).catch(() => undefined);
    });
    async function clearAiKey(item: AiKeyStored): Promise<void> {
        if (!item.envIds[0]) return;
        await api.aiKeyClear(item.envIds[0]);
        savedAiKeys = await api.aiKeyList();
    }
    /** Carpeta propia de cachés. Medir tamaños recorre carpetas grandes, así
     *  que se consulta al entrar en Comportamiento, no al abrir el panel. */
    let toolchainStore = $state<ToolchainStoreStatus | null>(null);
    let toolchainStoreBusy = $state(false);
    let toolchainStoreConfirmClear = $state(false);
    let toolchainStoreMessage = $state("");
    let toolchainStoreSerial = 0;
    /** Ubicaciones externas (~/.rustup, WinGet…): se miden aparte porque
     *  tardan mucho más y no deben retrasar la lista de cachés propias. */
    let toolchainExternal = $state<ToolchainStoreLocation[] | null>(null);
    let toolchainExternalSerial = 0;
    const appLocations = $derived(toolchainExternal?.filter((location) => location.group === "app") ?? []);
    const otherLocations = $derived(toolchainExternal?.filter((location) => location.group !== "app") ?? []);
    /** La explicación de la carpeta bajo el ratón (o con el foco). Una sola
     *  tarjeta flotante para toda la sección: el panel recorta lo que sale de
     *  él, así que se coloca dentro de su caja, debajo o encima de la fila. */
    let storageTip = $state<{ title: string; path: string; info: StorageLocationInfo; left: number; top: number; width: number; above: boolean } | null>(null);
    /** Qué herramienta da sugerencias a cada shell y si está instalada. Se
     *  consulta al entrar en Terminal; «Comprobar de nuevo» incluye el
     *  inventario detallado de WSL, que tarda unos segundos. */
    let shellAssistStatus = $state<ShellAssistStatus | null>(null);
    let shellAssistBusy = $state(false);
    let shellAssistSerial = 0;
    let environmentQuery = $state("");
    let environmentGroup = $state("all");
    let loadSerial = 0;

    const PLATFORM_NAMES: Record<string, string> = {
        windows: "Windows",
        linux: "Linux",
        macos: "macOS",
    };

    /** El PATH registra la carpeta, pero la acción siempre se invoca como
     *  `wterminal`. Algunas instalaciones antiguas devolvían `wterminal.exe`
     *  en este campo; no debemos enseñar la extensión al usuario. */
    function pathCommandLabel(command: string | undefined): string {
        const raw = (command || "wterminal").trim();
        const basename = raw.split(/[\\/]/u).pop() || raw;
        return basename.replace(/\.(?:exe|cmd)$/iu, "") || "wterminal";
    }

    /** Abre una pestaña concreta (la guía avanzada, 04-12). */
    export function showSection(id: string): void {
        if (sections.some((tab) => tab.id === id)) section = id as Section;
    }

    export async function load(): Promise<void> {
        const serial = ++loadSerial;
        // Lo que se toque mientras carga cuenta (09-12): se compara con esto.
        const draftAtStart = draft ? { ...draft } : null;
        // Y lo que la sesión anterior cambió sin llegar a guardarse: aquí
        // abajo se cancela su guardado automático (cerrar y volver a abrir en
        // menos de 360 ms, o con otro guardado en vuelo). Antes se perdía.
        const unsavedAtStart = draft && (lastQueuedDraft ?? draftBase) ? changedFields(lastQueuedDraft ?? draftBase!, draft) : {};
        if (autoSaveTimer !== undefined) {
            clearTimeout(autoSaveTimer);
            autoSaveTimer = undefined;
        }
        autoSaveQueued = false;
        autoSaveState = 'idle';
        draftRevision = 0;
        status = "";
        statusError = false;
        section = "appearance";
        // Un cambio de la sesión anterior puede seguir guardándose (cerrar y
        // volver a abrir enseguida): se espera a que llegue al backend. Si no,
        // el borrador enseñaba el valor de antes del cambio y, al tocarlo, se
        // «cambiaba» a lo que ya estaba guardado (build 120, intermitentes).
        await app.preferencesQueuedSoFar();
        if (serial !== loadSerial) return;
        // Se piden al backend en vez de reutilizar las que ya hay en memoria:
        // el archivo puede haber cambiado por fuera.
        await app.reloadPreferences();
        const nextPlugins = await api.listPlugins();
        const nextWindowsIntegration =
            app.appInfo?.platform === "windows" ? await api.getWindowsIntegration() : null;
        const nextPathIntegration = await api.getPathIntegration();
        const nextProfiles = await api.profileStatus().catch(() => null);
        const nextDesktopIntegration =
            app.appInfo?.platform === "linux" ? await api.getDesktopIntegration().catch(() => null) : null;
        if (serial !== loadSerial) return;
        profiles = nextProfiles;
        desktopIntegration = nextDesktopIntegration;
        plugins = nextPlugins;
        windowsIntegration = nextWindowsIntegration;
        pathIntegration = nextPathIntegration;
        if (!app.preferences) {
            resetDraft();
            return;
        }
        // Lo recién leído, con lo tocado mientras cargaba encima: si no, el
        // clic de ese rato se perdía sin decir nada (build 121).
        const merged = draftAfterLoad(app.preferences, draftAtStart, draft, unsavedAtStart);
        draftBase = { ...app.preferences };
        draft = merged.draft;
        if (merged.edited) scheduleAutoSave();
    }

    /** Elegir un tema no lo aplica: rellena los colores del borrador con su
     *  paleta, que es lo que el usuario puede seguir retocando encima. Un tema
     *  de fábrica solo cambia el acento salvo con «Recolorear toda la
     *  interfaz»; uno propio trae todos sus colores y su paleta ANSI. */
    function chooseTheme(theme: ThemePreset | CustomTheme): void {
        if (!draft) return;
        const patch = themePreferencePatch(theme.id, draft, app.themes);
        if (!patch) return;
        Object.assign(draft, patch);
        scheduleAutoSave();
    }

    /** Cambiar entre «solo acento» y «toda la interfaz» vuelve a aplicar el
     *  tema de fábrica elegido; los temas propios no dependen de ese modo. */
    function toggleRecolorAll(event: Event): void {
        if (!draft) return;
        draft.themeRecolorAll = (event.currentTarget as HTMLInputElement).checked;
        const preset = app.themes.find((theme) => theme.id === draft?.themeId);
        if (preset) chooseTheme(preset);
        else scheduleAutoSave();
    }

    let customThemeName = $state("");

    /** Guarda los colores actuales del borrador como un tema con nombre. Va
     *  dentro de las preferencias: «Exportar perfil» lo lleva consigo. */
    function saveCustomTheme(): void {
        if (!draft) return;
        const label = customThemeName.trim().slice(0, 40);
        if (!label) return;
        const current = effectivePalette(draft.themeId, draft, app.themes);
        const slug = label.toLowerCase().normalize("NFD").replace(/[^a-z0-9]+/gu, "-").replace(/^-|-$/gu, "").slice(0, 24) || "tema";
        const theme: CustomTheme = {
            id: `custom-${slug}-${Date.now().toString(36)}`.slice(0, 48),
            label,
            palette: {
                background: draft.uiBackgroundColor,
                surface: draft.uiSurfaceColor,
                surfaceAlt: draft.uiSurfaceAltColor,
                border: draft.uiBorderColor,
                text: draft.uiTextColor,
                muted: draft.uiMutedColor,
                accent: draft.accentColor,
                accentSoft: draft.accentSoftColor || current?.accentSoft || draft.uiSurfaceColor,
                terminalBackground: draft.terminalBackground,
                terminalForeground: draft.terminalForeground,
                selection: draft.terminalSelectionColor,
            },
            ansi: [...(draft.terminalAnsiColors ?? [])],
        };
        draft.customThemes = [...(draft.customThemes ?? []), theme];
        draft.themeId = theme.id;
        customThemeName = "";
        scheduleAutoSave();
    }

    function deleteCustomTheme(id: string): void {
        if (!draft) return;
        draft.customThemes = (draft.customThemes ?? []).filter((theme) => theme.id !== id);
        if (draft.themeId === id) {
            const fallback = app.themes.find((theme) => theme.id === app.defaults?.themeId) ?? app.themes[0];
            if (fallback) chooseTheme(fallback);
            return;
        }
        scheduleAutoSave();
    }

    /** Paleta ANSI: se reemplaza el arreglo entero en cada cambio para que el
     *  borrador nunca comparta el de las preferencias aplicadas. */
    function toggleAnsiPalette(event: Event): void {
        if (!draft) return;
        draft.terminalAnsiColors = (event.currentTarget as HTMLInputElement).checked ? [...DEFAULT_ANSI_COLORS] : [];
        scheduleAutoSave();
    }

    function setAnsiColor(index: number, value: string): void {
        if (!draft || draft.terminalAnsiColors.length !== ANSI_COLOR_KEYS.length) return;
        draft.terminalAnsiColors = draft.terminalAnsiColors.map((color, position) => (position === index ? value : color));
    }

    function ansiColorLabel(index: number): string {
        const names = [
            app.t("settings.ansiBlack", "Negro"), app.t("settings.ansiRed", "Rojo"),
            app.t("settings.ansiGreen", "Verde"), app.t("settings.ansiYellow", "Amarillo"),
            app.t("settings.ansiBlue", "Azul"), app.t("settings.ansiMagenta", "Magenta"),
            app.t("settings.ansiCyan", "Cian"), app.t("settings.ansiWhite", "Blanco"),
        ];
        const name = names[index % 8];
        return index < 8 ? name : app.t("settings.ansiBright", "{color} brillante").replace("{color}", name);
    }

    function translateThemeLabel(theme: ThemePreset): string {
        if (theme.id === "silver") return app.t("theme.silver", theme.label);
        if (theme.id === "winslim") return app.t("theme.techCyan", theme.label);
        if (theme.id === "ocean") return app.t("theme.ocean", theme.label);
        if (theme.id === "forest") return app.t("theme.forest", theme.label);
        if (theme.id === "amber") return app.t("theme.amber", theme.label);
        if (theme.id === "violet") return app.t("theme.violet", theme.label);
        if (theme.id === "nordic") return app.t("theme.nordic", theme.label);
        if (theme.id === "crimson") return app.t("theme.crimson", theme.label);
        if (theme.id === "matrix") return app.t("theme.greenPhosphor", theme.label);
        if (theme.id === "contrast") return app.t("theme.highContrast", theme.label);
        if (theme.id === "slate") return app.t("theme.slate", theme.label);
        if (theme.id === "plum") return app.t("theme.plum", theme.label);
        if (theme.id === "teal") return app.t("theme.turquoise", theme.label);
        if (theme.id === "ruby") return app.t("theme.ruby", theme.label);
        if (theme.id === "mint") return app.t("theme.mint", theme.label);
        return theme.label;
    }

    /** La descripción de un tema de fábrica en el idioma de la interfaz (la del
     *  backend está en español); un tema propio enseña la suya. */
    function translateThemeDescription(theme: ThemePreset): string {
        if (theme.id === "silver") return app.t("themeHint.silver", theme.description);
        if (theme.id === "slate") return app.t("themeHint.slate", theme.description);
        if (theme.id === "winslim") return app.t("themeHint.winslim", theme.description);
        if (theme.id === "ocean") return app.t("themeHint.ocean", theme.description);
        if (theme.id === "nordic") return app.t("themeHint.nordic", theme.description);
        if (theme.id === "teal") return app.t("themeHint.teal", theme.description);
        if (theme.id === "mint") return app.t("themeHint.mint", theme.description);
        if (theme.id === "forest") return app.t("themeHint.forest", theme.description);
        if (theme.id === "matrix") return app.t("themeHint.matrix", theme.description);
        if (theme.id === "amber") return app.t("themeHint.amber", theme.description);
        if (theme.id === "contrast") return app.t("themeHint.contrast", theme.description);
        if (theme.id === "crimson") return app.t("themeHint.crimson", theme.description);
        if (theme.id === "ruby") return app.t("themeHint.ruby", theme.description);
        if (theme.id === "violet") return app.t("themeHint.violet", theme.description);
        if (theme.id === "plum") return app.t("themeHint.plum", theme.description);
        return theme.description;
    }

    function setEnvironmentEnabled(environmentId: string, enabled: boolean): void {
        if (!draft) return;
        const hidden = new Set(draft.hiddenEnvironmentIds.split(',').filter(Boolean));
        if (enabled) hidden.delete(environmentId);
        else hidden.add(environmentId);
        draft.hiddenEnvironmentIds = [...hidden].join(',');
        scheduleAutoSave();
    }

    async function openLToolsConfiguration(): Promise<void> {
        // El checkbox es un borrador hasta que se guarda. Si se pulsa
        // «Configurar…» justo después de habilitarlo, la Biblioteca se abría
        // con `app.preferences.ltoolsEnabled` todavía a false y ocultaba el
        // catálogo completo (incluido «Obtener LTools»). Confirmar solo esta
        // preferencia antes de cambiar de panel mantiene la expectativa del
        // botón sin guardar por accidente el resto del formulario.
        if (!draft?.ltoolsEnabled) return;
        if (autoSaveTimer !== undefined) {
            clearTimeout(autoSaveTimer);
            autoSaveTimer = undefined;
        }
        autoSaveQueued = false;
        if (app.preferences?.ltoolsEnabled !== true) {
            // Guardar el borrador completo conserva cualquier otro cambio que
            // el usuario haya hecho justo antes de pulsar este acceso.
            draft.ltoolsEnabled = true;
            try {
                await saveDraft();
            } catch (cause) {
                statusError = true;
                status = `${app.t("settings.saveFailed", "No se pudieron guardar las preferencias.")} ${String(cause)}`;
                return;
            }
            const latestPreferences = app.preferences as Preferences | null;
            const ltoolsEnabledAfterSave = latestPreferences?.ltoolsEnabled === true;
            if (!ltoolsEnabledAfterSave) return;
        } else if (autoSaveState === 'pending') {
            await saveDraft();
        }
        // La configuración vive en un único selector (Biblioteca): Ajustes
        // solo ofrece una entrada coherente para no duplicar el catálogo ni
        // crear dos estados de selección que puedan divergir.
        panels.show("scripts");
        window.dispatchEvent(new CustomEvent("winslim:open-panel", { detail: { panel: "scripts" } }));
    }

    const environmentGroups = $derived([...new Set(app.environments.map((environment) => environment.group))]);
    const visibleEnvironments = $derived.by(() => {
        const needle = environmentQuery.trim();
        return app.environments.filter((environment) =>
            (environmentGroup === 'all' || environment.group === environmentGroup) &&
            (!needle || includesLocalized(`${environment.label} ${environment.group} ${environmentGroupLabel(environment.group, app.t.bind(app))}`, needle, app.catalog.language))
        );
    });

    function setVisibleEnvironmentsEnabled(enabled: boolean): void {
        for (const environment of visibleEnvironments) setEnvironmentEnabled(environment.id, enabled);
    }

    function captureShortcut(event: KeyboardEvent, key: ShortcutPreferenceKey): void {
        if (!draft) return;
        if (event.key === 'Backspace' || event.key === 'Delete') {
            event.preventDefault();
            event.stopPropagation();
            draft[key] = '';
            scheduleAutoSave();
            return;
        }
        const shortcut = shortcutFromEvent(event);
        if (!shortcut) return;
        event.preventDefault();
        event.stopPropagation();
        draft[key] = shortcut;
        scheduleAutoSave();
    }

    const bannerItems = [
        { id: "system", labelKey: "banner.system", label: "Sistema", description: "Distribución o versión de Windows." },
        { id: "host", labelKey: "banner.pc", label: "Equipo", description: "Nombre del equipo." },
        { id: "kernel", labelKey: "banner.kernel", label: "Kernel", description: "Versión del kernel o de Windows." },
        { id: "environment", labelKey: "banner.environment", label: "Entorno", description: "Shell o entorno activo." },
        { id: "motherboard", labelKey: "banner.motherboard", label: "Placa", description: "Fabricante y modelo de placa." },
        { id: "cpu", labelKey: "banner.cpu", label: "CPU", description: "Procesador e hilos." },
        { id: "gpu", labelKey: "banner.gpu", label: "GPU", description: "Tarjeta gráfica." },
        { id: "memory", labelKey: "banner.memory", label: "Memoria", description: "Uso de RAM y velocidad." },
        { id: "storage", labelKey: "banner.storage", label: "Discos", description: "Uso de unidades." },
        { id: "uptime", labelKey: "banner.uptime", label: "Tiempo activo", description: "Tiempo desde el arranque." },
        { id: "datetime", labelKey: "banner.datetime", label: "Fecha", description: "Fecha y hora actuales." },
    ] as const;

    function bannerDescription(item: (typeof bannerItems)[number]): string {
        return app.t(`settings.banner.${item.id}.description`, item.description);
    }

    function bannerItemEnabled(id: string): boolean {
        return !(draft?.bannerHiddenItems ?? "").split(",").filter(Boolean).includes(id);
    }

    function setBannerItemEnabled(id: string, enabled: boolean): void {
        if (!draft) return;
        const hidden = new Set(draft.bannerHiddenItems.split(",").filter(Boolean));
        if (enabled) hidden.delete(id);
        else hidden.add(id);
        // En el orden del banner, no en el de los clics: ocultar y volver a
        // mostrar un elemento deja el ajuste exactamente como estaba.
        draft.bannerHiddenItems = bannerItems.map((item) => item.id).filter((itemId) => hidden.has(itemId)).join(",");
        scheduleAutoSave();
    }

    function setBannerPreset(preset: "full" | "compact"): void {
        if (!draft) return;
        draft.bannerHiddenItems = preset === "full"
            ? ""
            : ["host", "kernel", "environment", "motherboard", "gpu", "storage", "datetime"].join(",");
        scheduleAutoSave();
    }

    /** Los atajos repetidos no se pueden guardar. */
    function shortcutConflict(current: Preferences): boolean {
        const shortcuts = SHORTCUT_PREFERENCE_KEYS.map((key) =>
            normalizeShortcut(current[key]) || current[key].trim().toLowerCase()
        ).filter(Boolean);
        return new Set(shortcuts).size !== shortcuts.length;
    }

    /** Lo cambiado en el borrador, con los atajos normalizados; `null` si
     *  no se puede guardar (atajos repetidos). */
    function pendingDraftChanges(): { changes: Partial<Preferences>; queued: Preferences } | null {
        if (!draft || shortcutConflict(draft)) return null;
        const normalizedDraft = { ...draft };
        for (const key of SHORTCUT_PREFERENCE_KEYS) {
            const normalized = normalizeShortcut(normalizedDraft[key]);
            if (normalized) normalizedDraft[key] = normalized;
        }
        // Contra lo último que ya va en la cola, no contra la base de antes:
        // volver a encender una casilla que un guardado en vuelo apaga es un
        // cambio aunque coincida con la base vieja (11-12, se perdía).
        return { changes: draftChanges(normalizedDraft, lastQueuedDraft ?? draftBase), queued: normalizedDraft };
    }

    async function saveDraft(): Promise<void> {
        if (!draft) return;
        if (saving) {
            autoSaveQueued = true;
            return;
        }
        if (shortcutConflict(draft)) {
            statusError = true;
            status = app.t("settings.shortcutConflict", "Dos acciones no pueden usar el mismo atajo.");
            autoSaveState = 'error';
            return;
        }
        saving = true;
        autoSaveState = 'saving';
        const savingRevision = draftRevision;
        const savingLoadSerial = loadSerial;
        let saveDone = () => {};
        saveInFlight = new Promise<void>((resolve) => (saveDone = resolve));
        try {
            const normalizedDraft = { ...draft };
            for (const key of SHORTCUT_PREFERENCE_KEYS) {
                const normalized = normalizeShortcut(normalizedDraft[key]);
                if (normalized) normalizedDraft[key] = normalized;
            }
            // Lo que quedará guardado cuando acabe: la base de lo que se mande
            // detrás mientras tanto (`flushPendingSave`).
            await enqueueSave(draftChanges(normalizedDraft, lastQueuedDraft ?? draftBase), normalizedDraft);
            if (loadSerial !== savingLoadSerial) return;
            if (draftRevision === savingRevision) {
                // Solo se aplica la normalización del backend si el usuario
                // no ha editado el formulario durante este IPC.
                resetDraft();
                statusError = false;
                status = app.t(
                    "settings.autoSavedNote",
                    "Guardado automáticamente. El entorno inicial y Docker se aplican en el próximo arranque.",
                );
                autoSaveState = 'saved';
            } else {
                // Lo editado durante el IPC sigue en el borrador; la base pasa
                // a ser lo ya guardado para que el próximo guardado lo mande.
                draftBase = app.preferences ? { ...app.preferences } : null;
                autoSaveQueued = true;
                autoSaveState = 'pending';
            }
        } catch (cause) {
            statusError = true;
            autoSaveState = 'error';
            status =
                app.t(
                    "settings.saveFailed",
                    "No se pudieron guardar las preferencias.",
                ) +
                " " +
                String(cause);
        } finally {
            saving = false;
            saveDone();
            if (autoSaveQueued) {
                autoSaveQueued = false;
                scheduleAutoSave();
            }
        }
    }

    /** Al cerrar Ajustes (09-12): lo que el guardado automático aún tenía
     *  esperando (sus 360 ms, o detrás de un guardado en vuelo) se manda ya.
     *  Antes se quedaba aquí dentro, fuera de la cola de preferencias: al
     *  volver a abrir, la foto «de antes» no lo tenía y el aviso de guardar en
     *  el perfil comparaba mal (builds 120-122). Termina cuando este panel ya
     *  no tiene nada por mandar, o al volver a abrirse (lo que quede lo sigue
     *  esa sesión). */
    export function flushPendingSave(): Promise<void> {
        const serial = loadSerial;
        // Con un guardado en vuelo, lo que esperaba detrás de él (otro cambio
        // de esta sesión) entra YA en la cola de la app, que los guarda en
        // orden. Esperar a que acabara el primero no bastaba: al volver a
        // abrir enseguida, la carga lo cancelaba y la foto «de antes» de la
        // sesión siguiente no lo tenía (build 123, intermitentes 1 de 3).
        let sentBehind: Promise<void> = Promise.resolve();
        if (saving && draft && (autoSaveQueued || autoSaveTimer !== undefined)) {
            const pending = pendingDraftChanges();
            if (pending) {
                if (autoSaveTimer !== undefined) {
                    clearTimeout(autoSaveTimer);
                    autoSaveTimer = undefined;
                }
                autoSaveQueued = false;
                sentBehind = enqueueSave(pending.changes, pending.queued).catch(() => undefined);
            }
        }
        return (async () => {
            await sentBehind;
            for (let round = 0; round < 8 && serial === loadSerial; round += 1) {
                if (autoSaveTimer !== undefined) {
                    clearTimeout(autoSaveTimer);
                    autoSaveTimer = undefined;
                    await saveDraft();
                } else if (saving) {
                    await saveInFlight;
                } else {
                    return;
                }
            }
        })();
    }

    function save(event: SubmitEvent): void {
        event.preventDefault();
        void saveDraft();
    }

    /** Imagen del banner: se elige con el diálogo del sistema y se guarda la
     *  ruta; el backend la valida al leerla (`banner_image_read`). */
    async function chooseBannerImage(): Promise<void> {
        if (!draft) return;
        const path = await api.pickBannerImage();
        if (!path || !draft) return;
        draft.bannerImagePath = path;
        scheduleAutoSave();
    }

    /** Vuelve a imprimir el banner de la pestaña activa con los ajustes
     *  guardados: el ancho de la imagen y activarla cambian el margen, que se
     *  compone al imprimir. */
    async function reprintBanner(): Promise<void> {
        const tabId = app.activeTabId;
        if (!tabId) return;
        if (autoSaveState === "pending") await saveDraft();
        try {
            const applied = await api.printBanner(tabId);
            statusError = !applied;
            status = applied
                ? app.t("settings.bannerReprinted", "Banner actualizado en la pestaña activa.")
                : app.t("settings.bannerReprintUnavailable", "Esta pestaña no muestra banner (es un intérprete o el panel es demasiado pequeño).");
        } catch (cause) {
            statusError = true;
            status = String(cause);
        }
    }

    function resetBannerImage(): void {
        commitBannerImagePath('');
    }

    /** La ruta escrita a mano se aplica al confirmar (Intro o salir del
     *  campo), como la carpeta de Entornos y descargas: una ruta a medio
     *  escribir no es absoluta y el backend la vaciaría mientras se teclea. */
    function commitBannerImagePath(value: string): void {
        if (!draft) return;
        draft.bannerImagePath = value.trim();
        scheduleAutoSave();
    }

    /** Buscador de Ajustes: con texto, se ven todas las secciones y solo lo
     *  que lo contiene (`settings-search.ts`). Sin texto, las pestañas
     *  largas (`showSettingsIndex`: hoy solo Comportamiento) tienen un índice
     *  de sus apartados. Además, cada fila con una
     *  explicación breve la enseña entera al pasar el ratón. */
    let settingsQuery = $state("");
    const searchingSettings = $derived(settingsQuery.trim().length > 0);
    let settingsForm = $state<HTMLFormElement | null>(null);
    let settingsMatches = $state(0);
    let sectionHeadings = $state<string[]>([]);

    function settingsBlockKind(element: Element): SettingsBlock["kind"] {
        if (element.matches("[data-search-section]")) return "section";
        if (element.matches(".heading")) return "heading";
        if (element.matches(".field-hint")) return "hint";
        return "row";
    }

    function refreshSettingsView(form: HTMLFormElement, query: string): void {
        const elements = [...form.querySelectorAll(":scope > section > *, :scope > [data-search-section]")]
            .filter((element) => !element.matches("[data-search-skip]"));
        const blocks = elements.map((element) => ({
            kind: settingsBlockKind(element),
            text: `${element.textContent ?? ""} ${element.getAttribute("title") ?? ""}`,
        }));
        const visible = settingsSearchVisibility(blocks, query);
        elements.forEach((element, index) => element.classList.toggle("search-hidden", !visible[index]));
        settingsMatches = visibleSettingsRows(blocks, visible);
        // El título es la explicación de la fila. Los que se pusieron así
        // (data-auto-title) se recalculan siempre: si no, al cambiar de idioma
        // se quedaban en el de antes (barrido de idiomas, 13-12).
        for (const row of form.querySelectorAll<HTMLElement>("label.check:not([title]), label.check[data-auto-title]")) {
            const hint = row.querySelector("small")?.textContent?.trim();
            if (hint) {
                row.title = hint;
                row.dataset.autoTitle = "";
            }
        }
        for (const field of form.querySelectorAll<HTMLElement>("label.field:not([title]), label.field[data-auto-title]")) {
            const hint = field.nextElementSibling?.matches(".field-hint") ? field.nextElementSibling.textContent?.trim() : "";
            if (hint) {
                field.title = hint;
                field.dataset.autoTitle = "";
            }
        }
        sectionHeadings = query
            ? []
            : [...form.querySelectorAll(":scope > section > .heading > strong")]
                  .map((heading) => heading.textContent?.trim() ?? "")
                  .filter(Boolean);
    }

    $effect(() => {
        const query = settingsQuery;
        const form = settingsForm;
        void section;
        void draft;
        void app.catalog.language;
        if (!form) return;
        void tick().then(() => {
            if (settingsForm === form) refreshSettingsView(form, query);
        });
    });

    function jumpToHeading(index: number): void {
        const headings = settingsForm?.querySelectorAll(":scope > section > .heading");
        headings?.[index]?.scrollIntoView({ block: "start", behavior: "smooth" });
    }

    /** El tamaño de la interfaz se escribe a mano: se aplica al confirmar
     *  (Intro o salir del cuadro), no con cada tecla, para que escribir «150»
     *  no pase antes por 1 % y 15 %. Un valor vacío vuelve al guardado. */
    function commitUiScale(input: HTMLInputElement): void {
        if (!draft) return;
        if (!Number.isFinite(input.valueAsNumber)) {
            input.value = String(draft.uiScale);
            return;
        }
        const value = clampUiScale(input.valueAsNumber);
        input.value = String(value);
        if (value !== draft.uiScale) {
            draft.uiScale = value;
            scheduleAutoSave();
        }
    }

    let viewportWidth = $state(window.innerWidth);
    const appliedUiScale = $derived(draft ? effectiveUiScale(draft.uiScale, viewportWidth) : 100);

    function scheduleAutoSave(): void {
        if (!draft) return;
        draftRevision += 1;
        autoSaveState = 'pending';
        if (autoSaveTimer !== undefined) clearTimeout(autoSaveTimer);
        autoSaveTimer = setTimeout(() => {
            autoSaveTimer = undefined;
            void saveDraft();
        }, 360);
    }

    /** «Restablecer» abre su diálogo: se elige qué apartados (13-11). */
    let resetDialogOpen = $state(false);

    async function reset(keys: string[], groups: number): Promise<void> {
        if (saving || !keys.length) return;
        if (autoSaveTimer !== undefined) {
            clearTimeout(autoSaveTimer);
            autoSaveTimer = undefined;
        }
        autoSaveQueued = false;
        saving = true;
        autoSaveState = 'saving';
        try {
            await app.resetPreferences(keys);
            resetDraft();
            statusError = false;
            status = app.t("settings.resetDoneCount", "Restablecidos {count} apartados.").replace("{count}", String(groups));
            autoSaveState = 'saved';
            resetDialogOpen = false;
        } catch (cause) {
            statusError = true;
            autoSaveState = 'error';
            status =
                app.t(
                    "settings.resetFailed",
                    "No se pudieron restablecer las preferencias.",
                ) +
                " " +
                String(cause);
        } finally {
            saving = false;
        }
    }

    async function exportProfile(): Promise<void> {
        const result = await api.exportProfile(app.appInfo?.platform ?? "linux");
        if (!result) return;
        statusError = !result.ok;
        status = result.ok
            ? app.t("settings.profileExported", "Perfil portable exportado como script.")
            : (result.error ?? app.t("settings.profileExportFailed", "No se pudo exportar el perfil."));
        profiles = await api.profileStatus().catch(() => profiles);
    }

    async function toggleDesktopIntegration(): Promise<void> {
        if (!desktopIntegration) return;
        try {
            desktopIntegration = await api.setDesktopIntegration(!desktopIntegration.registered);
            statusError = false;
            status = "";
        } catch (cause) {
            statusError = true;
            status = String(cause);
        }
    }

    /** «Guardar perfil ahora»: en su carpeta, sin diálogo (17-11). */
    async function saveProfileNow(): Promise<void> {
        const result = await api.saveProfileNow().catch((cause) => ({ ok: false, error: String(cause) }));
        statusError = !result.ok;
        status = result.ok
            ? app.t("settings.profileSaved", "Perfil guardado en {dir}.").replace("{dir}", profiles?.dir ?? "")
            : (result.error ?? app.t("settings.profileExportFailed", "No se pudo exportar el perfil."));
        profiles = await api.profileStatus().catch(() => profiles);
    }

    async function openProfilesFolder(): Promise<void> {
        if (!profiles?.dir) return;
        // La carpeta puede no existir aún: guardar el primero la crea.
        if (profiles.profiles.length === 0) {
            statusError = false;
            status = app.t("settings.profilesFolderEmpty", "Aún no hay ningún perfil: «Guardar perfil ahora» crea la carpeta con el primero.");
            return;
        }
        const result = await api.openDirectory(app.activeTabId ?? "", profiles.dir).catch((cause) => ({ ok: false, error: String(cause) }));
        if (!result.ok) {
            statusError = true;
            status = result.error ?? app.t("error.noFolderOpen", "No hay una carpeta que abrir.");
        }
    }

    /** «Volver a mostrar todos los avisos» (17-11): enciende todos los
     *  ajustes de aviso y olvida lo que se dejó «para luego». */
    function restoreNotices(): void {
        if (!draft) return;
        Object.assign(draft, restoreAllNotices());
        scheduleAutoSave();
        statusError = false;
        status = app.t("settings.noticesRestored", "Todos los avisos vuelven a mostrarse.");
    }

    /** Un aviso apagado de la lista lleva a su casilla, en su pestaña, y la
     *  resalta un momento. */
    async function goToNotice(notice: NoticeSetting): Promise<void> {
        if (!searchingSettings) section = notice.section;
        await tick();
        const form = settingsForm;
        if (!form) return;
        const find = (testId?: string) => testId ? form.querySelector<HTMLElement>(`[data-testid="${testId}"]`) : null;
        const target = find(notice.target) ?? find(notice.fallbackTarget);
        if (!target) return;
        const row = target.closest<HTMLElement>("label") ?? target;
        row.scrollIntoView({ block: "center", behavior: "smooth" });
        target.focus({ preventScroll: true });
        row.classList.add("notice-target");
        window.setTimeout(() => row.classList.remove("notice-target"), 1800);
    }

    async function importProfile(): Promise<void> {
        const result = await api.importProfile();
        if (!result) return;
        statusError = !result.ok;
        if (!result.ok) {
            status = result.error ?? app.t("settings.profileImportFailed", "No se pudo importar el perfil.");
            return;
        }
        await app.reloadPreferences();
        resetDraft();
        status = app.t("settings.profileImported", "Perfil importado, validado y aplicado.");
    }

    async function installPlugin(): Promise<void> {
        try {
            const installed = await api.installPlugin();
            if (installed) plugins = installed;
            statusError = false;
            status = installed ? app.t("settings.pluginInstalled", "Plugin instalado. Reescanea los entornos para aplicar sus aportaciones.") : "";
        } catch (cause) {
            statusError = true;
            status = String(cause);
        }
    }

    async function togglePlugin(plugin: PluginInfo): Promise<void> {
        try {
            plugins = await api.setPluginEnabled(plugin.id, !plugin.enabled);
            await app.refreshEnvironments();
        } catch (cause) {
            statusError = true;
            status = String(cause);
        }
    }

    async function removePlugin(plugin: PluginInfo): Promise<void> {
        try {
            plugins = await api.removePlugin(plugin.id);
            await app.refreshEnvironments();
            statusError = false;
            status = app.t("settings.pluginRemoved", "Plugin retirado y conservado en la carpeta de respaldos.");
        } catch (cause) {
            statusError = true;
            status = String(cause);
        }
    }

    async function toggleWindowsIntegration(): Promise<void> {
        if (!windowsIntegration) return;
        try {
            windowsIntegration = await api.setWindowsIntegration(!windowsIntegration.contextMenuRegistered);
            statusError = false;
            status = app.t("settings.windowsIntegrationUpdated", "Integración de Windows actualizada para el usuario actual.");
        } catch (cause) {
            statusError = true;
            status = String(cause);
        }
    }

    let adminRestarting = $state(false);
    let runAsAdminFlagBusy = $state(false);

    /** Cómo se abre WTerminal. Las dos formas de abrirlo como administrador
     *  elevan lo mismo (toda la app); cambia quién pide el UAC: WTerminal al
     *  arrancar (`startAsAdmin`) o Windows antes de abrirlo (la marca
     *  RUNASADMIN del ejecutable). Son excluyentes: elegir una quita la otra. */
    type AdminMode = "normal" | "relaunch" | "mark";
    const adminMode = $derived<AdminMode>(
        windowsIntegration?.runAsAdminFlag ? "mark" : draft?.startAsAdmin ? "relaunch" : "normal"
    );

    async function setAdminMode(next: AdminMode): Promise<void> {
        if (!draft || !windowsIntegration || runAsAdminFlagBusy) return;
        runAsAdminFlagBusy = true;
        try {
            const startAsAdmin = next === "relaunch";
            if (draft.startAsAdmin !== startAsAdmin) {
                draft.startAsAdmin = startAsAdmin;
                scheduleAutoSave();
            }
            const flag = next === "mark";
            if (windowsIntegration.runAsAdminFlag !== flag) {
                windowsIntegration = await api.setRunAsAdminFlag(flag);
            }
            statusError = false;
            status = windowsIntegration.elevated && next === "normal"
                ? app.t("settings.restartUnelevatedHint", "Esta copia es administrador: un programa no puede soltar sus permisos en marcha, así que se abre otra sin ellos y esta se cierra.")
                : next === "mark"
                  ? app.t("settings.runAsAdminFlagOn", "WTerminal.exe se abrirá siempre como administrador; el escudo aparece en su icono.")
                  : next === "relaunch"
                    ? app.t("settings.adminModeLater", "Se aplica la próxima vez que abras WTerminal.")
                    : app.t("settings.runAsAdminFlagOff", "WTerminal.exe vuelve a abrirse sin pedir permisos.");
        } catch (cause) {
            statusError = true;
            status = String(cause);
        } finally {
            runAsAdminFlagBusy = false;
        }
    }

    /** «Reiniciar sin permisos de administrador»: guarda lo pendiente y abre
     *  otra copia sin elevar; si no se puede, esta sigue como estaba. */
    async function restartUnelevated(): Promise<void> {
        if (adminRestarting) return;
        adminRestarting = true;
        try {
            if (autoSaveState === "pending") await saveDraft();
            await api.restartUnelevated();
        } catch (cause) {
            statusError = true;
            status = String(cause);
        } finally {
            adminRestarting = false;
        }
    }

    /** «Reiniciar como administrador»: guarda lo pendiente y pide el UAC. Si
     *  se acepta, esta copia se cierra; si se cancela, sigue como estaba. */
    async function restartAsAdmin(): Promise<void> {
        if (adminRestarting) return;
        adminRestarting = true;
        try {
            if (autoSaveState === "pending") await saveDraft();
            await api.restartAsAdmin();
        } catch (cause) {
            statusError = true;
            status = String(cause);
        } finally {
            adminRestarting = false;
        }
    }

    /** Qué pasa con NSudo según los permisos de esta copia y los puentes
     *  (gsudo, sudo de Windows «En línea») que haya en el equipo. */
    const adminStatus = $derived.by(() => {
        const current = windowsIntegration;
        if (!current) return "";
        if (current.elevated) {
            return app.t("settings.adminElevated", "WTerminal se está ejecutando como administrador: las shells de NSudo se abren directamente.");
        }
        if (current.nsudoLauncher === "gsudo") {
            return app.t("settings.adminViaGsudo", "WTerminal no es administrador. NSudo se abre a través de gsudo: Windows pide el UAC solo para esa pestaña.");
        }
        if (current.nsudoLauncher === "windows-sudo") {
            return app.t("settings.adminViaWindowsSudo", "WTerminal no es administrador. NSudo se abre a través del sudo de Windows («En línea»): Windows pide el UAC solo para esa pestaña.");
        }
        return app.t("settings.adminNeeded", "WTerminal no es administrador. Para usar NSudo, reinicia como administrador, instala gsudo o activa el sudo de Windows en modo «En línea» (Configuración → Sistema → Para programadores).");
    });

    function windowsSudoLabel(mode: WindowsIntegrationStatus["windowsSudo"]): string {
        switch (mode) {
            case "inline": return app.t("settings.windowsSudoInline", "en línea");
            case "new-window": return app.t("settings.windowsSudoNewWindow", "en una ventana nueva (no sirve para pestañas)");
            case "input-disabled": return app.t("settings.windowsSudoInputDisabled", "con la entrada deshabilitada (no sirve para shells)");
            case "disabled": return app.t("settings.windowsSudoDisabled", "desactivado");
            default: return app.t("settings.windowsSudoMissing", "no disponible en esta versión de Windows");
        }
    }

    async function togglePathIntegration(): Promise<void> {
        if (!pathIntegration || pathIntegrationBusy) return;
        pathIntegrationBusy = true;
        try {
            pathIntegration = await api.setPathIntegration(!pathIntegration.enabled);
            statusError = false;
            status = pathIntegration.enabled
                ? app.t("settings.pathIntegrationAdded", "WTerminal ya se puede invocar como wterminal desde las nuevas consolas.")
                : app.t("settings.pathIntegrationRemoved", "WTerminal se ha retirado del PATH.");
        } catch (cause) {
            statusError = true;
            status = String(cause);
            pathIntegration = await api.getPathIntegration().catch(() => pathIntegration);
        } finally {
            pathIntegrationBusy = false;
        }
    }

    function formatBytes(bytes: number): string {
        const units = ["B", "KB", "MB", "GB", "TB"];
        let value = bytes;
        let unit = 0;
        while (value >= 1024 && unit < units.length - 1) {
            value /= 1024;
            unit += 1;
        }
        const digits = unit === 0 || value >= 100 ? 0 : 1;
        return `${value.toLocaleString(app.catalog.language || undefined, { maximumFractionDigits: digits })} ${units[unit]}`;
    }

    function storageSafetyLabel(safety: StorageLocationInfo["safety"]): string {
        switch (safety) {
            case "safe":
                return app.t("settings.storageSafe", "Se puede borrar");
            case "regenerates":
                return app.t("settings.storageRegenerates", "Se puede borrar: se regenera");
            case "caution":
                return app.t("settings.storageCaution", "Con cuidado");
            default:
                return app.t("settings.storageKeep", "No borrar a mano");
        }
    }

    function showStorageTip(event: Event, title: string, path: string, info: StorageLocationInfo): void {
        const row = event.currentTarget as HTMLElement;
        const panel = row.closest(".panel") as HTMLElement | null;
        const bounds = panel?.getBoundingClientRect() ?? { left: 0, top: 0, right: window.innerWidth, bottom: window.innerHeight };
        storageTip = { title, path, info, ...placeFloatingTip(row.getBoundingClientRect(), bounds) };
    }

    /** La altura real de la tarjeta depende del texto y de la ruta: tras
     *  pintarla se mide y, si se sale del panel por cualquier lado, se
     *  desplaza lo justo para que quepa entera. */
    let storageTipElement = $state<HTMLElement | null>(null);
    $effect(() => {
        const tip = storageTipElement;
        if (!storageTip || !tip) return;
        const panel = tip.closest(".panel")?.getBoundingClientRect();
        if (!panel) return;
        const { dx, dy } = fitFloatingTip(tip.getBoundingClientRect(), panel);
        if (Math.abs(dx) >= 1 || Math.abs(dy) >= 1) storageTip = { ...storageTip, left: storageTip.left + dx, top: storageTip.top + dy };
    });

    function hideStorageTip(): void {
        storageTip = null;
    }

    async function refreshToolchainStore(remeasureExternal = false): Promise<void> {
        const serial = ++toolchainStoreSerial;
        toolchainStoreBusy = true;
        void refreshToolchainExternal(remeasureExternal);
        try {
            const next = await api.getToolchainStore();
            if (serial === toolchainStoreSerial) toolchainStore = next;
        } catch (cause) {
            if (serial === toolchainStoreSerial) toolchainStoreMessage = String(cause);
        } finally {
            if (serial === toolchainStoreSerial) toolchainStoreBusy = false;
        }
    }

    async function refreshToolchainExternal(remeasure: boolean): Promise<void> {
        const serial = ++toolchainExternalSerial;
        if (remeasure) toolchainExternal = null;
        try {
            const next = await api.getToolchainExternalSizes(remeasure);
            if (serial === toolchainExternalSerial) toolchainExternal = next;
        } catch (cause) {
            if (serial === toolchainExternalSerial) toolchainExternal = [];
            console.debug("[SettingsPanel] tamaños externos omitidos", cause);
        }
    }

    type ShellAssistKey = "cmd" | "powershell" | "bash" | "zsh";
    type ShellAssistPreference = "shellAssistCmd" | "shellAssistPowershell" | "shellAssistBash" | "shellAssistZsh";
    interface ShellAssistRow {
        key: ShellAssistKey;
        preference: ShellAssistPreference;
        title: string;
        tool: string;
    }

    /** Un interruptor por shell. En Windows, bash y zsh son los de las
     *  distros WSL; en Linux y macOS, los del propio sistema (y PowerShell 7
     *  si está instalado, que ya trae las predicciones). */
    const shellAssistRows = $derived.by((): ShellAssistRow[] => {
        const windows = app.appInfo?.platform === "windows";
        const rows: ShellAssistRow[] = [];
        if (windows) {
            rows.push({ key: "cmd", preference: "shellAssistCmd", title: "cmd", tool: app.t("settings.shellAssistCmdTool", "Clink") });
        }
        rows.push({
            key: "powershell",
            preference: "shellAssistPowershell",
            title: "PowerShell",
            tool: app.t("settings.shellAssistPowershellTool", "PSReadLine (PowerShell 7 ya lo incluye)"),
        });
        rows.push({
            key: "bash",
            preference: "shellAssistBash",
            title: "bash",
            tool: windows
                ? app.t("settings.shellAssistBashToolWsl", "ble.sh, en cada distro WSL")
                : app.t("settings.shellAssistBashTool", "ble.sh"),
        });
        rows.push({
            key: "zsh",
            preference: "shellAssistZsh",
            title: "zsh",
            tool: windows
                ? app.t("settings.shellAssistZshToolWsl", "zsh-autosuggestions y zsh-syntax-highlighting, en cada distro WSL con zsh")
                : app.t("settings.shellAssistZshTool", "zsh-autosuggestions y zsh-syntax-highlighting"),
        });
        return rows;
    });

    type StoreCategoryPreference = "toolchainStoreDownloads" | "toolchainStoreAiModels" | "toolchainStoreTools" | "toolchainStoreReplHistory" | "toolchainStoreToolchains" | "toolchainStorePrograms" | "toolchainStoreProjects" | "toolchainStoreConfig" | "toolchainStorePlugins";

    /** Categorías de la carpeta propia: cada una con su interruptor (las
     *  cachés van con el general) y una explicación de lo que cambia. */
    const storeCategories = $derived([
        { id: "caches" as ToolchainStoreCategory, preference: null as StoreCategoryPreference | null,
            title: app.t("settings.storeCategoryCaches", "Cachés"),
            hint: app.t("settings.storeCategoryCachesHint", "Lo que descargan npm, pip, Go y los demás gestores. Se vuelve a descargar si se borra.") },
        { id: "downloads" as ToolchainStoreCategory, preference: "toolchainStoreDownloads" as StoreCategoryPreference,
            title: app.t("settings.storeCategoryDownloads", "Descargas del panel"),
            hint: app.t("settings.storeCategoryDownloadsHint", "Los archivos que bajan las acciones de Entorno y dependencias antes de instalarlos.") },
        { id: "aiModels" as ToolchainStoreCategory, preference: "toolchainStoreAiModels" as StoreCategoryPreference,
            title: app.t("settings.storeCategoryAiModels", "Modelos de IA"),
            hint: app.t("settings.storeCategoryAiModelsHint", "Hugging Face y, si aún no tienes modelos de Ollama, los que descargue «ollama serve» arrancado desde WTerminal. Los modelos que ya tienes no se mueven.") },
        { id: "tools" as ToolchainStoreCategory, preference: "toolchainStoreTools" as StoreCategoryPreference,
            title: app.t("settings.storeCategoryTools", "Herramientas y lenguajes nuevos"),
            hint: app.t("settings.storeCategoryToolsHint", "npm -g, cargo install, go install y pip --user instalan aquí. Su carpeta va delante en el PATH de WTerminal y, con la integración con el PATH, al final del PATH de tu usuario, así que lo nuevo se ve en cualquier terminal. Lo ya instalado sigue donde está.") },
        { id: "replHistory" as ToolchainStoreCategory, preference: "toolchainStoreReplHistory" as StoreCategoryPreference,
            title: app.t("settings.storeCategoryReplHistory", "Historial de los REPL"),
            hint: app.t("settings.storeCategoryReplHistoryHint", "El historial de Node, Python 3.13+, SQLite y psql abiertos desde WTerminal.") },
        { id: "toolchains" as ToolchainStoreCategory, preference: "toolchainStoreToolchains" as StoreCategoryPreference,
            title: app.t("settings.storeCategoryToolchains", "Toolchains completas"),
            hint: app.t("settings.storeCategoryToolchainsHint", "Rust (rustup y cargo), Go, Gradle, .NET y Android instalados desde WTerminal. Solo si aún no los tenías: lo ya instalado no se mueve. Con la integración con el PATH, Rust y Go también funcionan fuera de WTerminal.") },
        { id: "programs" as ToolchainStoreCategory, preference: "toolchainStorePrograms" as StoreCategoryPreference,
            title: app.t("settings.storeCategoryPrograms", "Programas (WinGet y Chocolatey)"),
            hint: app.t("settings.storeCategoryProgramsHint", "Las acciones «Instalar» de WinGet y Chocolatey instalan cada programa en su propia carpeta aquí (--location); Chocolatey y sus herramientas, también. Si un instalador no lo respeta, la acción te dice dónde quedó y te ofrece moverlo dejando una unión en su sitio. Lo ya instalado no se mueve.") },
        { id: "projects" as ToolchainStoreCategory, preference: "toolchainStoreProjects" as StoreCategoryPreference,
            title: app.t("settings.storeCategoryProjects", "Proyectos de GitHub"),
            hint: app.t("settings.storeCategoryProjectsHint", "Lo que clonas o creas desde Proyectos va aquí en vez de a Documentos. Si ya elegiste una carpeta de Proyectos, se usa la tuya. Los proyectos que ya tienes no se mueven.") },
        { id: "config" as ToolchainStoreCategory, preference: "toolchainStoreConfig" as StoreCategoryPreference,
            title: app.t("settings.storeCategoryConfig", "Configuración de los REPL"),
            hint: app.t("settings.storeCategoryConfigHint", "Perfiles y configuración de IPython y Jupyter. Solo si aún no la tenías: la que ya tienes se trae a propósito desde la vista de la carpeta propia.") },
        { id: "plugins" as ToolchainStoreCategory, preference: "toolchainStorePlugins" as StoreCategoryPreference,
            title: app.t("settings.storeCategoryPlugins", "Plugins de las shells"),
            hint: app.t("settings.storeCategoryPluginsHint", "La caché de starship y el perfil de Clink que usa WTerminal en cmd (historial y ajustes).") },
    ]);

    /** La vista propia de la carpeta propia: carpeta por categoría, cada
     *  elemento con su interruptor, «Traer lo ya instalado» y exportar o
     *  importar la lista. */
    function openStoreView(): void {
        window.dispatchEvent(new CustomEvent("winslim:open-panel", { detail: { panel: "store" } }));
    }

    type AssistColorKey = "shellAssistSuggestionColor" | "shellAssistCommandColor" | "shellAssistArgumentColor" | "shellAssistErrorColor";

    /** Colores opcionales de las sugerencias: vacío = el de la herramienta de
     *  cada shell. Al activarlo se parte de un color razonable. */
    const assistColorRows = $derived([
        { key: "shellAssistSuggestionColor" as AssistColorKey, label: app.t("settings.assistSuggestionColor", "Texto sugerido"), initial: "#808080" },
        { key: "shellAssistCommandColor" as AssistColorKey, label: app.t("settings.assistCommandColor", "Órdenes"), initial: "#3b8eea" },
        { key: "shellAssistArgumentColor" as AssistColorKey, label: app.t("settings.assistArgumentColor", "Opciones y argumentos"), initial: "#87afff" },
        { key: "shellAssistErrorColor" as AssistColorKey, label: app.t("settings.assistErrorColor", "Orden que no existe"), initial: "#f14c4c" },
    ]);

    function toggleAssistColor(key: AssistColorKey, initial: string, on: boolean): void {
        if (!draft) return;
        draft[key] = on ? initial : "";
        scheduleAutoSave();
    }

    function shellAssistComponents(key: ShellAssistKey): ShellAssistComponent[] {
        return shellAssistStatus?.shells.find((shell) => shell.shell === key)?.components ?? [];
    }

    function shellAssistState(component: ShellAssistComponent): string {
        if (component.installed === true) return app.t("settings.shellAssistInstalled", "instalado");
        if (component.installed === false) return app.t("settings.shellAssistMissing", "no instalado");
        return app.t("settings.shellAssistUnknown", "sin comprobar");
    }

    async function refreshShellAssist(refresh: boolean): Promise<void> {
        const serial = ++shellAssistSerial;
        shellAssistBusy = true;
        try {
            const next = await api.getShellAssistStatus(refresh);
            if (serial === shellAssistSerial) shellAssistStatus = next;
        } catch (cause) {
            console.debug("[SettingsPanel] estado de sugerencias omitido", cause);
        } finally {
            if (serial === shellAssistSerial) shellAssistBusy = false;
        }
    }

    $effect(() => {
        if (section !== "terminal") return;
        void refreshShellAssist(false);
    });

    /** Lleva a Entorno y dependencias ya filtrado por la herramienta. Antes
     *  se guarda lo pendiente, como al abrir cualquier otro panel desde aquí. */
    async function installShellAssist(search: string): Promise<void> {
        if (autoSaveState === "pending") await saveDraft();
        window.dispatchEvent(new CustomEvent("winslim:open-panel", { detail: { panel: "deps", query: search } }));
    }

    // Se mide al entrar en Comportamiento y otra vez cuando el guardado
    // automático confirma un cambio de activación o de carpeta. También al
    // cambiar de idioma: los nombres y explicaciones vienen del backend ya
    // traducidos (barrido de idiomas, 13-12).
    const toolchainStorePreferenceKey = $derived(
        app.preferences ? `${app.preferences.toolchainStoreEnabled}|${app.preferences.toolchainStoreDir}|${app.catalog.language}` : "",
    );
    $effect(() => {
        if (section !== "behavior" || !toolchainStorePreferenceKey) return;
        toolchainStoreConfirmClear = false;
        void refreshToolchainStore();
        void refreshRegenerable();
    });

    /** La carpeta se aplica al confirmar (Intro o salir del campo), no en cada
     *  tecla: una ruta a medio escribir crearía carpetas que nadie pidió. */
    function commitToolchainStoreDir(value: string): void {
        if (!draft) return;
        draft.toolchainStoreDir = value.trim();
        scheduleAutoSave();
    }

    async function openToolchainFolder(path: string): Promise<void> {
        const result = await api.openDirectory(app.activeTabId ?? "", path).catch((cause) => ({ ok: false, error: String(cause) }));
        if (!result.ok) toolchainStoreMessage = result.error ?? app.t("error.noFolderOpen", "No hay una carpeta que abrir.");
    }

    // ---- Limpieza de lo regenerable (24-11) ----
    // Las casillas son los mismos ajustes que usa la limpieza automática.
    const REGENERABLE_KINDS: { kind: api.RegenerableKind; key: "regenerableCleanCaches" | "regenerableCleanDownloads" | "regenerableCleanDetection" | "regenerableCleanLogs"; label: string; fallback: string }[] = [
        { kind: "caches", key: "regenerableCleanCaches", label: "settings.regenerableCaches", fallback: "Cachés de la carpeta propia (npm, pip, Go…)" },
        { kind: "downloads", key: "regenerableCleanDownloads", label: "settings.regenerableDownloads", fallback: "Descargas del panel (instaladores y archivos que bajan las acciones)" },
        { kind: "detection", key: "regenerableCleanDetection", label: "settings.regenerableDetection", fallback: "Caché de detección (entornos, discos, hardware y programas)" },
        { kind: "logs", key: "regenerableCleanLogs", label: "settings.regenerableLogs", fallback: "Copia antigua del registro" },
    ];
    let regenerable = $state<Record<string, number> | null>(null);
    let regenerableBusy = $state(false);
    let regenerableConfirm = $state(false);
    let regenerableMessage = $state("");
    const regenerableChosen = $derived(REGENERABLE_KINDS.filter((item) => draft?.[item.key] !== false).map((item) => item.kind));
    const regenerableBytes = $derived(regenerable ? regenerableChosen.reduce((sum, kind) => sum + (regenerable?.[kind] ?? 0), 0) : 0);

    async function refreshRegenerable(): Promise<void> {
        try {
            const sizes = await api.regenerableSizes();
            regenerable = Object.fromEntries(sizes.map((item) => [item.kind, item.bytes]));
        } catch {
            regenerable = null;
        }
    }

    async function cleanRegenerable(): Promise<void> {
        if (regenerableBusy || regenerableChosen.length === 0) return;
        if (!regenerableConfirm) {
            regenerableConfirm = true;
            return;
        }
        regenerableConfirm = false;
        regenerableBusy = true;
        try {
            const freed = await api.regenerableClean(regenerableChosen);
            regenerableMessage = app.t("settings.regenerableCleaned", "Limpieza hecha: {size} liberados.").replace("{size}", formatBytes(freed));
        } catch (cause) {
            regenerableMessage = String(cause);
        } finally {
            regenerableBusy = false;
        }
        await Promise.all([refreshRegenerable(), refreshToolchainStore()]);
    }

    async function clearToolchainCaches(): Promise<void> {
        if (!toolchainStore || toolchainStoreBusy) return;
        if (!toolchainStoreConfirmClear) {
            toolchainStoreConfirmClear = true;
            return;
        }
        toolchainStoreConfirmClear = false;
        toolchainStoreBusy = true;
        try {
            const freed = await api.clearToolchainCaches();
            toolchainStoreMessage = app.t("settings.toolchainStoreCleared", "Cachés vaciadas: {size} liberados.").replace("{size}", formatBytes(freed));
        } catch (cause) {
            toolchainStoreMessage = String(cause);
        } finally {
            toolchainStoreBusy = false;
        }
        await refreshToolchainStore();
    }

    async function checkUpdate(): Promise<void> {
        if (updating) return;
        updating = true;
        try {
            update = await api.checkForUpdate();
        } catch (cause) {
            update = null;
            statusError = true;
            status = String(cause);
        } finally {
            updating = false;
        }
    }

    async function installUpdate(): Promise<void> {
        if (updating) return;
        updating = true;
        statusError = false;
        status = app.t("update.installing", "Actualizando…");
        const unlisten = await api.onUpdateProgress((progress) => (updateProgress = progress));
        try {
            // Si va bien, el proceso muere durante esta llamada y no vuelve.
            const result = await api.installUpdate();
            statusError = true;
            status =
                result.error ??
                app.t("update.failed", "No se pudo actualizar.");
        } catch (cause) {
            statusError = true;
            status = String(cause);
        } finally {
            unlisten();
            updating = false;
        }
    }

    const version = $derived(
        app.appInfo?.version ? `v${app.appInfo.version}` : "",
    );
    const platform = $derived(
        app.appInfo
            ? (PLATFORM_NAMES[app.appInfo.platform] ?? app.appInfo.platform)
            : "",
    );

    const primaryDeveloper = $derived(
        (app.appInfo?.projectLeads ?? [])[0] ?? (app.appInfo?.developers ?? [])[0],
    );

    const sections: { id: Section; label: string }[] = $derived([
        { id: "appearance", label: app.t("settings.appearance", "Apariencia") },
        { id: "terminal", label: app.t("settings.terminal", "Terminal") },
        { id: "ai", label: app.t("settings.aiTab", "IA") },
        // 22-11 (Romen: «reorganiza un poco los ajustes»): Comportamiento
        // tenía once bloques; los atajos y lo que toca Windows tienen pestaña
        // propia. El id «behavior» se conserva (pruebas y enlaces de Avisos).
        { id: "behavior", label: app.t("settings.general", "General") },
        { id: "shortcuts", label: app.t("settings.shortcutsTab", "Atajos") },
        { id: "system", label: app.t("settings.system", "Sistema") },
        { id: "programs", label: app.t("settings.programs", "Programas") },
        { id: "about", label: app.t("settings.about", "Información") },
    ]);
</script>

<svelte:window bind:innerWidth={viewportWidth} />

<!-- El pie va en el del panel, fuera del scroll: dentro y `sticky`, en un
     equipo con gráfica AMD se quedó pintado a media pantalla encima de las
     filas de Programas (07-12). -->
{#snippet settingsFooter()}
    <div class="footer">
        <span class="autosave-state" data-testid="settings-autosave" data-state={autoSaveState} aria-live="polite">
            {#if autoSaveState === 'saving' || autoSaveState === 'pending'}
                {app.t("settings.autoSaving", "Guardando automáticamente…")}
            {:else if autoSaveState === 'error'}
                {app.t("settings.autoSaveError", "No se pudo guardar automáticamente.")}
            {:else}
                {app.t("settings.autoSaved", "Cambios guardados automáticamente")}
            {/if}
        </span>
        <button
            type="button"
            class="secondary"
            disabled={saving}
            onclick={() => { resetDialogOpen = true; }}
        >
            <span data-testid="settings-reset-label">{app.t("settings.reset", "Restablecer")}</span>
        </button>
    </div>
{/snippet}

<Panel
    id="settings"
    title={`${app.appInfo?.name ?? "Terminal"} · ${app.t("settings.title", "Preferencias")}`}
    subtitle={status ||
        app.t(
            "settings.subtitle",
            "Personaliza la interfaz sin cambiar el sistema.",
        )}
    error={statusError}
    width={760}
    height={640}
    footer={draft ? settingsFooter : undefined}
>
    {#snippet header()}
        <div
            class="tabs"
            role="tablist"
            aria-label={app.t("settings.sections", "Secciones de preferencias")}
        >
            {#each sections as tab (tab.id)}
                <button
                    type="button"
                    role="tab"
                    data-testid={`settings-tab-${tab.id}`}
                    aria-selected={section === tab.id}
                    class:active={section === tab.id}
                    onclick={() => {
                        section = tab.id;
                        if (tab.id === "about" && !update) void checkUpdate();
                    }}
                >
                    {tab.label}
                </button>
            {/each}
        </div>
        <div class="settings-search" role="search">
            <input
                type="search"
                data-testid="settings-search"
                bind:value={settingsQuery}
                placeholder={app.t("settings.searchPlaceholder", "Buscar un ajuste…")}
                aria-label={app.t("settings.searchPlaceholder", "Buscar un ajuste…")}
                onkeydown={(event) => {
                    if (event.key === "Escape" && settingsQuery) {
                        event.stopPropagation();
                        settingsQuery = "";
                    }
                }}
            />
            {#if searchingSettings}
                <small data-testid="settings-search-count">
                    {settingsMatches === 0
                        ? app.t("settings.searchNone", "Ningún ajuste coincide.")
                        : app.t("settings.searchCount", "{count} ajustes").replace("{count}", String(settingsMatches))}
                </small>
            {/if}
        </div>
        {#if showSettingsIndex(sectionHeadings.length, searchingSettings)}
            <nav class="settings-index" data-testid="settings-index" aria-label={app.t("settings.index", "Ir a un apartado")}>
                {#each sectionHeadings as heading, index (`${index}-${heading}`)}
                    <button type="button" onclick={() => jumpToHeading(index)}>{heading}</button>
                {/each}
            </nav>
        {/if}
    {/snippet}

    {#if !draft}
        <div class="loading">
            {app.t("settings.loading", "Cargando preferencias…")}
        </div>
    {:else}
        <form bind:this={settingsForm} class="settings-form" onsubmit={save} oninput={scheduleAutoSave} onchange={scheduleAutoSave}>
            {#if section === "appearance" || searchingSettings}
                {#if searchingSettings}<h3 class="settings-search-section" data-search-section>{app.t("settings.appearance", "Apariencia")}</h3>{/if}
                <section>
                    <div class="heading">
                        <strong>{app.t("settings.theme", "Tema")}</strong>
                        <span>
                            {app.t(
                                "settings.themeHint",
                                "Todas oscuras, pensadas para lectura prolongada. Una de ellas es de alto contraste.",
                            )}
                        </span>
                    </div>

                    <div class="themes">
                        {#each app.themes as theme (theme.id)}
                            <label
                                class="theme-card"
                                class:selected={draft.themeId === theme.id}
                                title={translateThemeDescription(theme)}
                            >
                                <input
                                    type="radio"
                                    name="theme"
                                    value={theme.id}
                                    checked={draft.themeId === theme.id}
                                    onchange={() => chooseTheme(theme)}
                                />
                                <span
                                    class="swatch"
                                    style="background: linear-gradient(135deg, {(effectivePalette(theme.id, draft, app.themes) ?? theme.palette)
                                        .background} 0 64%, {theme
                                        .palette.accent} 64%)"
                                ></span>
                                <strong>{translateThemeLabel(theme)}</strong>
                            </label>
                        {/each}
                        {#each draft.customThemes ?? [] as theme (theme.id)}
                            <label
                                class="theme-card custom"
                                class:selected={draft.themeId === theme.id}
                                data-testid="settings-custom-theme"
                                title={app.t("settings.customThemeTitle", "Tema guardado por ti")}
                            >
                                <input
                                    type="radio"
                                    name="theme"
                                    value={theme.id}
                                    checked={draft.themeId === theme.id}
                                    onchange={() => chooseTheme(theme)}
                                />
                                <span
                                    class="swatch"
                                    style="background: linear-gradient(135deg, {theme.palette.background} 0 64%, {theme.palette.accent} 64%)"
                                ></span>
                                <strong>{theme.label}</strong>
                                <button
                                    type="button"
                                    class="theme-delete"
                                    data-testid="settings-custom-theme-delete"
                                    aria-label={app.t("settings.customThemeDelete", "Borrar el tema «{name}»").replace("{name}", theme.label)}
                                    title={app.t("settings.customThemeDelete", "Borrar el tema «{name}»").replace("{name}", theme.label)}
                                    onclick={(event) => { event.preventDefault(); deleteCustomTheme(theme.id); }}
                                >×</button>
                            </label>
                        {/each}
                    </div>

                    <label class="check">
                        <input
                            data-testid="settings-theme-recolor-all"
                            type="checkbox"
                            checked={draft.themeRecolorAll}
                            onchange={toggleRecolorAll}
                        />
                        <span>
                            <strong>{app.t("settings.themeRecolorAll", "Recolorear toda la interfaz con el tema")}</strong>
                            <small>{app.t("settings.themeRecolorAllHint", "Desactivado, todos los temas usan el fondo negro de «{theme}» y solo cambian el acento y el resaltado. Activado, el tema cambia también fondos, superficies y texto.").replace("{theme}", app.t("theme.techCyan", "Cian técnico"))}</small>
                        </span>
                    </label>

                    <div class="custom-theme-save">
                        <input
                            type="text"
                            data-testid="settings-custom-theme-name"
                            maxlength="40"
                            placeholder={app.t("settings.customThemeName", "Nombre del tema nuevo")}
                            aria-label={app.t("settings.customThemeName", "Nombre del tema nuevo")}
                            value={customThemeName}
                            oninput={(event) => { event.stopPropagation(); customThemeName = event.currentTarget.value; }}
                            onkeydown={(event) => { if (event.key === "Enter") { event.preventDefault(); saveCustomTheme(); } }}
                        />
                        <button
                            type="button"
                            class="secondary"
                            data-testid="settings-custom-theme-save"
                            disabled={!customThemeName.trim()}
                            onclick={saveCustomTheme}
                        >{app.t("settings.customThemeSave", "Guardar como tema")}</button>
                        <small>{app.t("settings.customThemeHint", "Guarda los colores de abajo y la paleta ANSI. Los temas propios viajan con «Exportar perfil».")}</small>
                    </div>

                    <!-- La muestra usa los colores del BORRADOR, no los
                         aplicados: es lo que deja ver un color antes de
                         quedarse con él. -->
                    <div
                        class="preview"
                        style="background: {draft.terminalBackground}; color: {draft.terminalForeground}; border-color: {draft.accentColor}"
                    >
                        <span style="color: {draft.accentColor}"
                            >usuario@equipo</span
                        ><strong style="color: {draft.accentColor}"
                            >:~/proyecto</strong
                        ><em style="color: {draft.accentColor}">$</em> npm run check
                    </div>

                    <div class="grid">
                        <label class="field">
                            <span>{app.t("settings.accent", "Acento")}</span>
                            <input
                                type="color"
                                bind:value={draft.accentColor}
                            />
                        </label>
                        <label class="field"><span>{app.t("settings.uiBackground", "Fondo de la aplicación")}</span><input type="color" bind:value={draft.uiBackgroundColor} /></label>
                        <label class="field"><span>{app.t("settings.uiSurface", "Superficie principal")}</span><input type="color" bind:value={draft.uiSurfaceColor} /></label>
                        <label class="field"><span>{app.t("settings.uiSurfaceAlt", "Superficie secundaria")}</span><input type="color" bind:value={draft.uiSurfaceAltColor} /></label>
                        <label class="field"><span>{app.t("settings.uiBorder", "Bordes")}</span><input type="color" bind:value={draft.uiBorderColor} /></label>
                        <label class="field"><span>{app.t("settings.uiText", "Texto de interfaz")}</span><input type="color" bind:value={draft.uiTextColor} /></label>
                        <label class="field"><span>{app.t("settings.uiMuted", "Texto atenuado")}</span><input type="color" bind:value={draft.uiMutedColor} /></label>
                        <label class="field"><span>{app.t("settings.terminalSelection", "Selección de terminal")}</span><input type="color" bind:value={draft.terminalSelectionColor} /></label>
                        <label class="field">
                            <span
                                >{app.t(
                                    "settings.bannerColor",
                                    "Color de información del sistema",
                                )}</span
                            >
                            <input
                                type="color"
                                bind:value={draft.fastfetchColor}
                            />
                        </label>
                        <label class="field">
                            <span>{app.t("settings.cursorColor", "Color del cursor")}</span>
                            <input type="color" bind:value={draft.terminalCursorColor} />
                        </label>
                        <label class="field">
                            <span
                                >{app.t(
                                    "settings.terminalBg",
                                    "Fondo terminal",
                                )}</span
                            >
                            <input
                                type="color"
                                bind:value={draft.terminalBackground}
                            />
                        </label>
                        <label class="field">
                            <span
                                >{app.t(
                                    "settings.terminalFg",
                                    "Texto terminal",
                                )}</span
                            >
                            <input
                                type="color"
                                bind:value={draft.terminalForeground}
                            />
                        </label>
                        <!-- 04-12: el fondo de lo activo y los colores de estado,
                             editables como los demás (antes fijos del tema). -->
                        <label class="field" title={app.t("settings.accentSoftHint", "Fondo de la pestaña, el botón o el tema elegidos.")}><span>{app.t("settings.accentSoft", "Fondo de lo activo")}</span><input data-testid="settings-accent-soft" type="color" bind:value={draft.accentSoftColor} /></label>
                        <label class="field"><span>{app.t("settings.uiDanger", "Color de error")}</span><input data-testid="settings-ui-danger" type="color" bind:value={draft.uiDangerColor} /></label>
                        <label class="field"><span>{app.t("settings.uiWarning", "Color de aviso")}</span><input data-testid="settings-ui-warning" type="color" bind:value={draft.uiWarningColor} /></label>
                        <label class="field"><span>{app.t("settings.uiSuccess", "Color de correcto")}</span><input data-testid="settings-ui-success" type="color" bind:value={draft.uiSuccessColor} /></label>
                        <label class="field"><span>{app.t("settings.uiFavorite", "Color de favoritos")}</span><input data-testid="settings-ui-favorite" type="color" bind:value={draft.uiFavoriteColor} /></label>
                        <label class="field"><span>{app.t("settings.uiOnline", "Color de disponible")}</span><input data-testid="settings-ui-online" type="color" bind:value={draft.uiOnlineColor} /></label>
                        <label class="field">
                            <span
                                >{app.t(
                                    "settings.density",
                                    "Densidad de interfaz",
                                )}</span
                            >
                            <select bind:value={draft.uiDensity}>
                                <option value="comfortable">
                                    {app.t(
                                        "settings.densityComfortable",
                                        "Cómoda",
                                    )}
                                </option>
                                <option value="compact">
                                    {app.t(
                                        "settings.densityCompact",
                                        "Compacta",
                                    )}
                                </option>
                            </select>
                        </label>
                        <label class="field">
                            <span>{app.t("settings.uiScale", "Tamaño de la interfaz")}</span>
                            <span class="ui-scale-value">
                                <input
                                    data-testid="settings-ui-scale"
                                    type="number"
                                    inputmode="numeric"
                                    min={UI_SCALE_MIN}
                                    max={UI_SCALE_MAX}
                                    step="1"
                                    value={draft.uiScale}
                                    onchange={(event) => commitUiScale(event.currentTarget)}
                                    onkeydown={(event) => { if (event.key === "Enter") commitUiScale(event.currentTarget); }}
                                />
                                <span aria-hidden="true">%</span>
                            </span>
                            {#if appliedUiScale < draft.uiScale}
                                <small data-testid="settings-ui-scale-limited">{app.t("settings.uiScaleLimited", "Aplicado: {scale} %. La ventana es demasiado estrecha para más; al ensancharla se aplica lo pedido.").replace("{scale}", String(appliedUiScale))}</small>
                            {/if}
                            <small>{app.t("settings.uiScaleHint", "Escribe un valor entre 80 y 500 %. Botones, paneles, desplegables y textos; la terminal conserva su letra. Ctrl+Alt+= / Ctrl+Alt+- / Ctrl+Alt+0.")}</small>
                        </label>
                    </div>

                    <label class="check">
                        <input
                            data-testid="settings-ansi-enabled"
                            type="checkbox"
                            checked={draft.terminalAnsiColors.length === ANSI_COLOR_KEYS.length}
                            onchange={toggleAnsiPalette}
                        />
                        <span>
                            <strong>{app.t("settings.ansiPalette", "Colores ANSI propios")}</strong>
                            <small>{app.t("settings.ansiPaletteHint", "Los 16 colores con los que los programas pintan su salida (ls, git, prompts). Desactivado, se usan los de la terminal.")}</small>
                        </span>
                    </label>
                    {#if draft.terminalAnsiColors.length === ANSI_COLOR_KEYS.length}
                        <div class="ansi-grid" data-testid="settings-ansi-grid">
                            {#each draft.terminalAnsiColors as color, index (index)}
                                <label class="ansi-color" title={ansiColorLabel(index)}>
                                    <input
                                        type="color"
                                        value={color}
                                        aria-label={ansiColorLabel(index)}
                                        oninput={(event) => setAnsiColor(index, event.currentTarget.value)}
                                    />
                                    <small>{ansiColorLabel(index)}</small>
                                </label>
                            {/each}
                        </div>
                        <div
                            class="preview ansi-preview"
                            style="background: {draft.terminalBackground}; color: {draft.terminalForeground}"
                        >
                            {#each draft.terminalAnsiColors as color, index (index)}<span style="color: {color}">■</span>{/each}
                        </div>
                    {/if}

                </section>
            {/if}

            {#if section === "terminal" || searchingSettings}
                {#if searchingSettings}<h3 class="settings-search-section" data-search-section>{app.t("settings.terminal", "Terminal")}</h3>{/if}
                <section>
                    <div class="heading">
                        <strong
                            >{app.t(
                                "settings.textCursor",
                                "Texto y cursor",
                            )}</strong
                        >
                        <span>
                            {app.t(
                                "settings.textCursorHint",
                                "Ajustes aplicados a todas las pestañas abiertas.",
                            )}
                        </span>
                    </div>

                    <div class="grid">
                        <label class="field span-2">
                            <span>{app.t("settings.font", "Fuente")}</span>
                            <select bind:value={draft.terminalFontFamily}>
                                {#each app.fonts as font (font.id)}
                                    <option value={font.id}>{font.label}</option
                                    >
                                {/each}
                            </select>
                        </label>
                        <label class="field span-2" title={app.t("settings.fontCustomHint", "Cualquier fuente instalada en el equipo, por su nombre. Si no existe se usa la de arriba.")}>
                            <span>{app.t("settings.fontCustom", "Otra fuente instalada")}</span>
                            <input
                                type="text"
                                data-testid="settings-font-custom"
                                maxlength="64"
                                spellcheck="false"
                                placeholder="Cascadia Code PL"
                                bind:value={draft.terminalFontCustom}
                            />
                        </label>
                        <label class="field">
                            <span>{app.t("settings.fontSize", "Tamaño")}</span>
                            <input
                                type="number"
                                min="10"
                                max="24"
                                step="1"
                                bind:value={draft.terminalFontSize}
                            />
                        </label>
                        <label class="field">
                            <span
                                >{app.t(
                                    "settings.lineHeight",
                                    "Altura de línea",
                                )}</span
                            >
                            <input
                                type="number"
                                min="0.9"
                                max="5"
                                step="0.05"
                                bind:value={draft.terminalLineHeight}
                            />
                        </label>
                        <label class="field">
                            <span
                                >{app.t(
                                    "settings.letterSpacing",
                                    "Espaciado",
                                )}</span
                            >
                            <input
                                type="number"
                                min="-1"
                                max="3"
                                step="0.1"
                                bind:value={draft.terminalLetterSpacing}
                            />
                        </label>
                        <label class="field">
                            <span>{app.t("settings.cursor", "Cursor")}</span>
                            <select bind:value={draft.terminalCursorStyle}>
                                <option value="block"
                                    >{app.t(
                                        "settings.cursorBlock",
                                        "Bloque",
                                    )}</option
                                >
                                <option value="bar"
                                    >{app.t(
                                        "settings.cursorBar",
                                        "Barra",
                                    )}</option
                                >
                                <option value="underline"
                                    >{app.t(
                                        "settings.cursorUnderline",
                                        "Subrayado",
                                    )}</option
                                >
                                <option value="beam"
                                    >{app.t(
                                        "settings.cursorBeam",
                                        "Barra gruesa",
                                    )}</option
                                >
                                <option value="underline-thick">
                                    {app.t(
                                        "settings.cursorUnderlineThick",
                                        "Subrayado grueso",
                                    )}
                                </option>
                            </select>
                        </label>
                        <label class="field">
                            <span>{app.t("settings.fontWeight", "Grosor")}</span
                            >
                            <select bind:value={draft.terminalFontWeight}>
                                <option value="light">{app.t("settings.fontWeightLight", "Fino")}</option>
                                <option value="normal"
                                    >{app.t(
                                        "settings.fontWeightNormal",
                                        "Normal",
                                    )}</option
                                >
                                <option value="medium">{app.t("settings.fontWeightMedium", "Medio")}</option>
                                <option value="semibold">{app.t("settings.fontWeightSemibold", "Seminegrita")}</option>
                                <option value="bold"
                                    >{app.t(
                                        "settings.fontWeightBold",
                                        "Negrita",
                                    )}</option
                                >
                            </select>
                        </label>
                        <label class="field">
                            <span
                                >{app.t(
                                    "settings.padding",
                                    "Margen interior",
                                )}</span
                            >
                            <input
                                type="number"
                                min="4"
                                max="24"
                                step="1"
                                bind:value={draft.terminalPadding}
                            />
                        </label>
                        <label class="field">
                            <span
                                >{app.t(
                                    "settings.scrollSensitivity",
                                    "Velocidad de rueda",
                                )}</span
                            >
                            <input
                                type="number"
                                min="1"
                                max="10"
                                step="1"
                                bind:value={draft.terminalScrollSensitivity}
                            />
                        </label>
                        <label class="field span-2">
                            <span
                                >{app.t(
                                    "settings.scrollback",
                                    "Líneas de historial",
                                )}</span
                            >
                            <input
                                type="number"
                                min="1000"
                                max="100000"
                                step="1000"
                                bind:value={draft.terminalScrollback}
                            />
                        </label>
                    </div>

                    <label class="check">
                        <input
                            type="checkbox"
                            bind:checked={draft.terminalCursorBlink}
                        />
                        <span>
                            <strong
                                >{app.t(
                                    "settings.cursorBlink",
                                    "Cursor parpadeante",
                                )}</strong
                            >
                            <small
                                >{app.t(
                                    "settings.cursorBlinkHint",
                                    "Facilita localizar el punto de escritura.",
                                )}</small
                            >
                        </span>
                    </label>
                    <label class="check">
                        <input
                            type="checkbox"
                            data-testid="settings-terminal-command-marks"
                            bind:checked={draft.terminalCommandMarks}
                        />
                        <span>
                            <strong
                                >{app.t(
                                    "settings.terminalCommandMarks",
                                    "Marcar dónde empieza y acaba cada orden",
                                )}</strong
                            >
                            <small
                                >{app.t(
                                    "settings.terminalCommandMarksHint",
                                    "Permite saltar entre órdenes, señalar las fallidas y copiar su salida en cmd, PowerShell y bash. Se aplica a las pestañas nuevas.",
                                )}</small
                            >
                        </span>
                    </label>
                    <div class="settings-subgroup" data-testid="settings-busy-tabs">
                        <strong class="subgroup-title">{app.t("settings.busyTabsTitle", "Pestañas ocupadas y avisos al terminar")}</strong>
                        <small class="subgroup-hint">{app.t("settings.busyTabsHint", "Funciona en las shells que marcan sus órdenes (cmd, PowerShell, bash, zsh y fish). El nombre y el color puestos a mano siempre mandan.")}</small>
                        <label class="check">
                            <input
                                type="checkbox"
                                data-testid="settings-busy-tab-rename"
                                disabled={!draft.terminalCommandMarks}
                                bind:checked={draft.busyTabRename}
                            />
                            <span>
                                <strong>{app.t("settings.busyTabRename", "Poner el nombre de la orden a la pestaña mientras corre")}</strong>
                                <small>{app.t("settings.busyTabRenameHint", "Si una orden tarda (journalctl, npm run dev, ping -t…), la pestaña se llama como ella hasta que termina y luego vuelve a su nombre.")}</small>
                            </span>
                        </label>
                        <label class="check">
                            <input
                                type="checkbox"
                                data-testid="settings-busy-tab-color"
                                disabled={!draft.terminalCommandMarks}
                                bind:checked={draft.busyTabColor}
                            />
                            <span>
                                <strong>{app.t("settings.busyTabColor", "Y darle un color según el tipo de orden")}</strong>
                                <small>{app.t("settings.busyTabColorHint", "Primero tus reglas, luego el color del tipo de orden y, si no se reconoce, uno por turno. El color se cambia a mano desde el menú de la pestaña.")}</small>
                            </span>
                        </label>
                        <div class="grid">
                            <label class="field">
                                <span>{app.t("settings.busyTabSeconds", "A partir de estos segundos")}</span>
                                <input type="number" data-testid="settings-busy-tab-seconds" min="1" max="3600" step="1" bind:value={draft.busyTabSeconds} />
                            </label>
                            <label class="field">
                                <span>{app.t("settings.busyTabSecondsLowPower", "En modo de bajo consumo")}</span>
                                <input type="number" data-testid="settings-busy-tab-seconds-low-power" min="1" max="3600" step="1" bind:value={draft.busyTabSecondsLowPower} />
                            </label>
                            {#each BUSY_CATEGORIES as category (category)}
                                <label class="field span-2">
                                    <span>{busyCategoryName(category)}</span>
                                    <select
                                        data-testid={`settings-busy-color-${category}`}
                                        disabled={!draft.busyTabColor}
                                        value={busyCategoryColor(category)}
                                        onchange={(event) => setBusyCategoryColor(category, (event.currentTarget as HTMLSelectElement).value)}
                                    >
                                        <option value="">{app.t("settings.busyColorTurn", "Por turno")}</option>
                                        {#each BUSY_TAB_COLORS as color (color)}
                                            <option value={color}>{busyColorName(color)}</option>
                                        {/each}
                                    </select>
                                </label>
                            {/each}
                            <label class="field span-2" title={app.t("settings.busyTabRulesHint", "Principio de la orden = color, separadas por punto y coma. Colores: red, orange, yellow, green, cyan, blue, purple, pink.")}>
                                <span>{app.t("settings.busyTabRules", "Tus reglas (mandan sobre el tipo)")}</span>
                                <input
                                    type="text"
                                    data-testid="settings-busy-tab-rules"
                                    maxlength="2000"
                                    spellcheck="false"
                                    placeholder="kubectl logs=pink; ping=yellow"
                                    disabled={!draft.busyTabColor}
                                    bind:value={draft.busyTabRules}
                                />
                            </label>
                            <label class="field span-2" title={app.t("settings.busyTabExcludeHint", "Programas que duran pero estás usando (editores, monitores, otras shells): solo cambian el nombre, sin color, aviso ni vista de vigilancia.")}>
                                <span>{app.t("settings.busyTabExclude", "Programas que no cuentan como «cargando»")}</span>
                                <input
                                    type="text"
                                    data-testid="settings-busy-tab-exclude"
                                    maxlength="2000"
                                    spellcheck="false"
                                    bind:value={draft.busyTabExclude}
                                />
                            </label>
                        </div>
                        <label class="check">
                            <input
                                type="checkbox"
                                data-testid="settings-command-done-notice"
                                disabled={!draft.terminalCommandMarks}
                                bind:checked={draft.commandDoneNotice}
                            />
                            <span>
                                <strong>{app.t("settings.commandDoneNotice", "Avisar cuando termina una orden larga")}</strong>
                                <small>{app.t("settings.commandDoneNoticeHint", "Con lo que tardó y, si falló, su código. Si WTerminal no está delante, también parpadea en la barra de tareas.")}</small>
                            </span>
                        </label>
                        <div class="grid">
                            <label class="field">
                                <span>{app.t("settings.commandDoneSeconds", "Si tardó al menos estos segundos")}</span>
                                <input type="number" data-testid="settings-command-done-seconds" min="1" max="86400" step="1" disabled={!draft.commandDoneNotice} bind:value={draft.commandDoneSeconds} />
                            </label>
                            <label class="field">
                                <span>{app.t("settings.commandDoneSecondsLowPower", "En modo de bajo consumo")}</span>
                                <input type="number" data-testid="settings-command-done-seconds-low-power" min="1" max="86400" step="1" disabled={!draft.commandDoneNotice} bind:value={draft.commandDoneSecondsLowPower} />
                            </label>
                        </div>
                        <label class="check">
                            <input
                                type="checkbox"
                                data-testid="settings-command-done-other-tab"
                                disabled={!draft.commandDoneNotice}
                                bind:checked={draft.commandDoneOtherTab}
                            />
                            <span>
                                <strong>{app.t("settings.commandDoneOtherTab", "Si termina en otra pestaña, avisar en la que estás viendo")}</strong>
                                <small>{app.t("settings.commandDoneOtherTabHint", "Dice qué orden, cuánto tardó y de qué pestaña viene, con un botón para ir a ella.")}</small>
                            </span>
                        </label>
                        <label class="check">
                            <input
                                type="checkbox"
                                data-testid="settings-busy-tab-group"
                                disabled={!draft.terminalCommandMarks}
                                bind:checked={draft.busyTabGroup}
                            />
                            <span>
                                <strong>{app.t("settings.busyTabGroup", "Al entrar en una pestaña ocupada, verla junto a las demás en marcha")}</strong>
                                <small>{app.t("settings.busyTabGroupHint", "Hasta cuatro en la vista dividida, si no tenías ya una. Con dos o más en marcha también sale el botón «En marcha» en la barra de pestañas.")}</small>
                            </span>
                        </label>
                        <label class="check">
                            <input
                                type="checkbox"
                                data-testid="settings-busy-tab-ungroup"
                                bind:checked={draft.busyTabUngroup}
                            />
                            <span>
                                <strong>{app.t("settings.busyTabUngroup", "Sacar de esa vista las que terminan")}</strong>
                                <small>{app.t("settings.busyTabUngroupHint", "Nunca la que estás mirando, para no quitarte el resultado de delante. Una vista dividida hecha a mano no se toca.")}</small>
                            </span>
                        </label>
                        <label class="field">
                            <span>{app.t("settings.busyTabUngroupSeconds", "Pasados estos segundos")}</span>
                            <input type="number" data-testid="settings-busy-tab-ungroup-seconds" min="0" max="3600" step="1" disabled={!draft.busyTabUngroup} bind:value={draft.busyTabUngroupSeconds} />
                        </label>
                    </div>
                    <label class="check">
                        <input
                            type="checkbox"
                            data-testid="settings-terminal-links"
                            bind:checked={draft.terminalLinks}
                        />
                        <span>
                            <strong
                                >{app.t(
                                    "settings.terminalLinks",
                                    "Enlaces clicables en la salida",
                                )}</strong
                            >
                            <small
                                >{app.t(
                                    "settings.terminalLinksHint",
                                    "Subraya las direcciones http, https y file:// y los hipervínculos de los programas al pasar el ratón, y las abre con Ctrl+clic. Las páginas van al navegador; las rutas locales solo se muestran en el explorador de archivos, nunca se ejecutan.",
                                )}</small
                            >
                        </span>
                    </label>
                    <label class="check">
                        <input
                            type="checkbox"
                            data-testid="settings-terminal-links-confirm"
                            disabled={!draft.terminalLinks}
                            bind:checked={draft.terminalLinksConfirm}
                        />
                        <span>
                            <strong
                                >{app.t(
                                    "settings.terminalLinksConfirm",
                                    "Pedir confirmación antes de abrir un enlace",
                                )}</strong
                            >
                            <small
                                >{app.t(
                                    "settings.terminalLinksConfirmHint",
                                    "Muestra la dirección completa y su destino antes de abrirla.",
                                )}</small
                            >
                        </span>
                    </label>
                    {#if app.appInfo?.platform === "windows"}
                        <label class="check">
                            <input
                                type="checkbox"
                                data-testid="settings-python-visible-width"
                                bind:checked={draft.pythonReplVisibleWidth}
                            />
                            <span>
                                <strong
                                    >{app.t(
                                        "settings.pythonReplVisibleWidth",
                                        "Python con el ancho visible",
                                    )}</strong
                                >
                                <small
                                    >{app.t(
                                        "settings.pythonReplVisibleWidthHint",
                                        "Python usa el ancho de la ventana y sus líneas largas (un print, la ayuda de help()) se parten en el borde. Apagado, Python cree que tiene 1024 columnas: esas líneas siguen hacia la derecha y hay que desplazarse en horizontal para leerlas, y si tu Python tiene pyreadline3 (llega solo con algunos paquetes) escribir va muy lento. Se aplica al abrir Python.",
                                    )}</small
                                >
                            </span>
                        </label>
                    {/if}
                    <label class="check">
                        <input
                            type="checkbox"
                            data-testid="settings-keep-action-command-line"
                            bind:checked={draft.keepActionCommandLine}
                        />
                        <span>
                            <strong
                                >{app.t(
                                    "settings.keepActionCommandLine",
                                    "Dejar a la vista la línea de las acciones",
                                )}</strong
                            >
                            <small
                                >{app.t(
                                    "settings.keepActionCommandLineHint",
                                    "Apagado, la línea que escribe una acción se borra y la orden se lee en su cabecera. Encendido, se queda en la terminal como una orden escrita a mano.",
                                )}</small
                            >
                        </span>
                    </label>
                    <label class="check">
                        <input
                            type="checkbox"
                            data-testid="settings-action-commands-at-once"
                            bind:checked={draft.actionCommandsAtOnce}
                        />
                        <span>
                            <strong
                                >{app.t(
                                    "settings.actionCommandsAtOnce",
                                    "Escribir de golpe la orden de los botones (no la salida)",
                                )}</strong
                            >
                            <small
                                >{app.t(
                                    "settings.actionCommandsAtOnceHint",
                                    "Solo la línea de la orden que escriben los botones de Biblioteca, Entorno y dependencias, Proyectos y LTools (por ejemplo «winget install …»): aparece entera de golpe en vez de verse teclear. Se nota con Clink en cmd o PSReadLine en PowerShell, que repintan esa línea letra a letra; sin ellos ya sale de golpe. No cambia la velocidad de la salida de los programas.",
                                )}</small
                            >
                        </span>
                    </label>
                    <label class="check">
                        <input type="checkbox" data-testid="settings-suggest-missing-tools" bind:checked={draft.suggestMissingTools} />
                        <span>
                            <strong>{app.t("settings.suggestMissingTools", "Ofrecer instalar las órdenes que faltan")}</strong>
                            <small>{app.t("settings.suggestMissingToolsHint", "Si escribes una orden que no existe y WTerminal sabe instalarla, lo ofrece abajo (nunca instala nada solo).")}</small>
                        </span>
                    </label>
                    <label class="check">
                        <input
                            type="checkbox"
                            bind:checked={draft.showSystemBanner}
                        />
                        <span>
                            <strong
                                >{app.t(
                                    "settings.showBanner",
                                    "Mostrar información del sistema",
                                )}</strong
                            >
                            <small
                                >{app.t(
                                    "settings.showBannerHint",
                                    "Imprime el resumen una vez dentro de la salida de la terminal.",
                                )}</small
                            >
                        </span>
                    </label>
                    <label class="check">
                        <input
                            type="checkbox"
                            data-testid="settings-banner-image"
                            bind:checked={draft.bannerImage}
                            disabled={!draft.showSystemBanner}
                        />
                        <span>
                            <strong>{app.t("settings.bannerImage", "Imagen a la izquierda del banner")}</strong>
                            <small>{app.t(
                                "settings.bannerImageHint",
                                "Como el logo de fastfetch: el de la app o una imagen tuya. Solo aparece en paneles con sitio para ella y el texto, y se mueve con el banner.",
                            )}</small>
                        </span>
                    </label>
                    {#if draft.bannerImage && draft.showSystemBanner}
                        <div class="banner-image-settings" data-testid="settings-banner-image-options">
                            <img
                                class="banner-image-preview"
                                data-testid="settings-banner-image-preview"
                                src={app.bannerImageUrl}
                                alt={app.t("settings.bannerImagePreview", "Vista previa de la imagen del banner")}
                            />
                            <div class="banner-image-controls">
                                <div class="update-row">
                                    <button type="button" class="secondary" data-testid="settings-banner-image-choose" onclick={chooseBannerImage}>
                                        {app.t("settings.bannerImageChoose", "Elegir imagen…")}
                                    </button>
                                    {#if draft.bannerImagePath}
                                        <button type="button" class="secondary" data-testid="settings-banner-image-reset" onclick={resetBannerImage}>
                                            {app.t("settings.bannerImageReset", "Usar el logo de la app")}
                                        </button>
                                    {/if}
                                </div>
                                <label class="field banner-image-path">
                                    <span>{app.t("settings.bannerImagePath", "Ruta de la imagen (vacío = logo de la app)")}</span>
                                    <input
                                        data-testid="settings-banner-image-path"
                                        type="text"
                                        spellcheck="false"
                                        value={draft.bannerImagePath}
                                        placeholder={app.t("settings.bannerImageDefault", "Logo de la app (por defecto)")}
                                        title={draft.bannerImagePath}
                                        oninput={(event) => event.stopPropagation()}
                                        onchange={(event) => {
                                            event.stopPropagation();
                                            commitBannerImagePath(event.currentTarget.value);
                                        }}
                                    />
                                </label>
                                {#if app.bannerImageError && draft.bannerImagePath && draft.bannerImagePath === app.preferences?.bannerImagePath}
                                    <small class="banner-image-error" data-testid="settings-banner-image-error">
                                        {app.t("settings.bannerImageUnreadable", "No se pudo usar esa imagen; se muestra el logo de la app.")}
                                        {app.bannerImageError}
                                    </small>
                                {/if}
                                <label class="field banner-image-columns">
                                    <span>{app.t("settings.bannerImageColumns", "Ancho de la imagen (columnas, 8–40)")}</span>
                                    <input
                                        type="number"
                                        min="8"
                                        max="40"
                                        step="1"
                                        data-testid="settings-banner-image-columns"
                                        bind:value={draft.bannerImageColumns}
                                    />
                                </label>
                            </div>
                        </div>
                    {/if}
                    {#if draft.showSystemBanner}
                        <div class="banner-image-apply">
                            <small>{app.t("settings.bannerImageApplies", "El ancho de la imagen y activarla o desactivarla se aplican al siguiente banner: clear, sysinfo, una pestaña nueva o este botón.")}</small>
                            <button type="button" class="secondary" data-testid="settings-banner-reprint" disabled={!app.activeTabId} onclick={reprintBanner}>
                                {app.t("settings.bannerReprint", "Mostrar el banner ahora")}
                            </button>
                        </div>
                    {/if}
                    <label class="check">
                        <input
                            type="checkbox"
                            data-testid="settings-clear-reprint-banner"
                            bind:checked={draft.clearReprintBanner}
                        />
                        <span>
                            <strong
                                >{app.t(
                                    "settings.clearReprintBanner",
                                    "Reimprimir fastfetch al ejecutar clear",
                                )}</strong
                            >
                            <small
                                >{app.t(
                                    "settings.clearReprintBannerHint",
                                    "Después de limpiar la pantalla, vuelve a mostrar el resumen del sistema.",
                                )}</small
                            >
                        </span>
                    </label>
                    <label class="check">
                        <input
                            type="checkbox"
                            data-testid="settings-shell-assist"
                            bind:checked={draft.shellAssist}
                        />
                        <span>
                            <strong
                                >{app.t(
                                    "settings.shellAssist",
                                    "Sugerencias y colores en la línea de órdenes",
                                )}</strong
                            >
                            <small
                                >{app.t(
                                    "settings.shellAssistHint",
                                    "Sugiere en gris lo que ya escribiste (→ para aceptarlo) y colorea órdenes y argumentos. Usa Clink en cmd, PSReadLine en PowerShell y ble.sh o los plugins de zsh si están instalados. Se aplica a las terminales nuevas.",
                                )}</small
                            >
                        </span>
                    </label>
                    {#if draft.shellAssist}
                        <label class="check">
                            <input type="checkbox" data-testid="settings-offer-shell-assist" bind:checked={draft.offerShellAssist} />
                            <span>
                                <strong>{app.t("settings.offerShellAssist", "Ofrecer instalarlo si falta")}</strong>
                                <small>{app.t("settings.offerShellAssistHint", "Si a la pestaña activa le falta su ayudante (Clink en cmd, PSReadLine en PowerShell, ble.sh en bash de WSL), sale un aviso abajo, como el de las actualizaciones, para instalarlo.")}</small>
                            </span>
                        </label>
                        <div class="shell-assist-settings" data-testid="settings-shell-assist-shells">
                            {#each shellAssistRows as row (row.key)}
                                {@const components = shellAssistComponents(row.key)}
                                <div class="shell-assist-row" data-testid={`settings-shell-assist-${row.key}`}>
                                    <label class="check">
                                        <input
                                            type="checkbox"
                                            data-testid={`settings-shell-assist-${row.key}-enabled`}
                                            bind:checked={draft[row.preference]}
                                        />
                                        <span><strong>{row.title}</strong><small>{row.tool}</small></span>
                                    </label>
                                    {#if components.length}
                                        <ul class="shell-assist-status">
                                            {#each components as component (`${component.label}|${component.distro ?? ""}`)}
                                                <li
                                                    data-testid="settings-shell-assist-component"
                                                    data-shell={row.key}
                                                    data-installed={component.installed === null ? "unknown" : String(component.installed)}
                                                >
                                                    <span class="shell-assist-name">{component.label}{component.distro ? ` · WSL ${component.distro}` : ""}</span>
                                                    <span class="shell-assist-state" class:installed={component.installed === true} class:missing={component.installed === false}>{shellAssistState(component)}</span>
                                                    {#if component.installed !== true}
                                                        <button
                                                            type="button"
                                                            class="secondary"
                                                            data-testid="settings-shell-assist-install"
                                                            onclick={() => void installShellAssist(component.search)}
                                                        >{app.t("settings.shellAssistInstall", "Instalar")}</button>
                                                    {/if}
                                                </li>
                                            {/each}
                                        </ul>
                                    {:else if shellAssistStatus && app.appInfo?.platform === "windows" && (row.key === "bash" || row.key === "zsh")}
                                        <div class="field-hint">{app.t("settings.shellAssistNoWsl", "No hay distribuciones WSL con esta shell.")}</div>
                                    {/if}
                                </div>
                            {/each}
                            <div class="shell-assist-style" data-testid="settings-shell-assist-style">
                                <div class="heading">
                                    <strong>{app.t("settings.assistStyle", "Aspecto de las sugerencias")}</strong>
                                    <span>{app.t("settings.assistStyleHint", "Se aplica a Clink, PSReadLine, ble.sh y los plugins de zsh en las terminales nuevas. Sin marcar, cada herramienta usa sus colores.")}</span>
                                </div>
                                {#each assistColorRows as row (row.key)}
                                    <div class="assist-color">
                                        <label class="check">
                                            <input
                                                type="checkbox"
                                                data-testid={`settings-${row.key}-enabled`}
                                                checked={draft[row.key] !== ""}
                                                onchange={(event) => toggleAssistColor(row.key, row.initial, event.currentTarget.checked)}
                                            />
                                            <span><strong>{row.label}</strong></span>
                                        </label>
                                        {#if draft[row.key] !== ""}
                                            <input type="color" data-testid={`settings-${row.key}`} aria-label={row.label} bind:value={draft[row.key]} />
                                        {/if}
                                    </div>
                                {/each}
                                <label class="check">
                                    <input type="checkbox" data-testid="settings-shell-assist-italic" bind:checked={draft.shellAssistSuggestionItalic} />
                                    <span><strong>{app.t("settings.assistItalic", "Texto sugerido en cursiva")}</strong></span>
                                </label>
                                <label class="check">
                                    <input type="checkbox" data-testid="settings-shell-assist-syntax" bind:checked={draft.shellAssistSyntax} />
                                    <span>
                                        <strong>{app.t("settings.assistSyntax", "Colorear órdenes y argumentos")}</strong>
                                        <small>{app.t("settings.assistSyntaxHint", "Desactivado, solo queda la sugerencia del historial; la línea se escribe sin colores.")}</small>
                                    </span>
                                </label>
                                <label class="check">
                                    <input type="checkbox" data-testid="settings-shell-assist-list-view" bind:checked={draft.shellAssistListView} />
                                    <span>
                                        <strong>{app.t("settings.assistListView", "Predicciones en lista (PowerShell)")}</strong>
                                        <small>{app.t("settings.assistListViewHint", "Muestra varias sugerencias bajo la línea en vez de una en gris tras el cursor. Necesita PSReadLine 2.2 o posterior.")}</small>
                                    </span>
                                </label>
                            </div>
                            <div class="shell-assist-actions">
                                <button
                                    type="button"
                                    class="secondary"
                                    data-testid="settings-shell-assist-refresh"
                                    disabled={shellAssistBusy}
                                    onclick={() => void refreshShellAssist(true)}
                                >{shellAssistBusy
                                    ? app.t("settings.shellAssistChecking", "Comprobando…")
                                    : app.t("settings.shellAssistCheck", "Comprobar de nuevo")}</button>
                            </div>
                        </div>
                    {/if}
                    <div class="banner-settings">
                        <div class="heading">
                            <strong>{app.t("settings.bannerSections", "Información del banner")}</strong>
                            <span>{app.t("settings.bannerSectionsHint", "Solo esencial ocupa unas 5–8 líneas. Guarda para imprimir el cambio en la salida del terminal.")}</span>
                        </div>
                        <div class="banner-presets">
                            <button type="button" class="secondary" data-testid="settings-banner-full" onclick={() => setBannerPreset("full")}>
                                {app.t("settings.bannerFull", "Mostrar todo")}
                            </button>
                            <button type="button" class="secondary" data-testid="settings-banner-compact" onclick={() => setBannerPreset("compact")}>
                                {app.t("settings.bannerCompact", "Solo esencial")}
                            </button>
                        </div>
                        <div class="banner-items">
                            {#each bannerItems as item (item.id)}
                                <label class="check banner-item">
                                    <input
                                        type="checkbox"
                                        data-testid={`settings-banner-${item.id}`}
                                        checked={bannerItemEnabled(item.id)}
                                        onchange={(event) => setBannerItemEnabled(item.id, (event.currentTarget as HTMLInputElement).checked)}
                                    />
                                    <span>
                                        <strong>{app.t(item.labelKey, item.label)}</strong>
                                        <small>{bannerDescription(item)}</small>
                                    </span>
                                </label>
                            {/each}
                        </div>
                    </div>
                </section>
            {/if}

            {#if section === "ai" || searchingSettings}
                {#if searchingSettings}<h3 class="settings-search-section" data-search-section>{app.t("settings.aiTab", "IA")}</h3>{/if}
                <section>
                    <div class="heading">
                        <strong>{app.t("settings.aiHeading", "Inteligencia artificial")}</strong>
                        <span>{app.t("settings.aiHeadingHint", "El chat de agentes, sus permisos y lo que pueden hacer en WTerminal.")}</span>
                    </div>
                    <!-- Windows (DPAPI) y, desde el 17-11, Linux con el llavero del
                         escritorio (`secret-tool`). -->
                    {#if app.appInfo?.aiKeysSupported}
                        <label class="check">
                            <input
                                type="checkbox"
                                data-testid="settings-ai-key-offer"
                                bind:checked={draft.aiKeyOffer}
                            />
                            <span>
                                <strong
                                    >{app.t(
                                        "settings.aiKeyOffer",
                                        "Ofrecer la clave de API cuando una IA la pida",
                                    )}</strong
                                >
                                <small
                                    >{app.appInfo?.platform === "windows"
                                        ? app.t(
                                              "settings.aiKeyOfferHint",
                                              "Si una IA (Grok, Codex…) acaba al abrirse pidiendo su clave, la pestaña ofrece meterla. Se guarda cifrada para tu usuario de Windows y solo se pasa a esa IA.",
                                          )
                                        : app.t(
                                              "settings.aiKeyOfferHintLinux",
                                              "Si una IA (Grok, Codex…) acaba al abrirse pidiendo su clave, la pestaña ofrece meterla. Se guarda en el llavero de tu escritorio (secret-tool) y solo se pasa a esa IA.",
                                          )}</small
                                >
                            </span>
                        </label>
                        {#if savedAiKeys.length > 0}
                            <div class="saved-ai-keys" data-testid="settings-ai-keys">
                                <small>{app.t("settings.aiKeysSaved", "Claves guardadas (cifradas):")}</small>
                                {#each savedAiKeys as item (item.envVar)}
                                    <span class="saved-ai-key">
                                        <code>{item.envVar}</code>
                                        <button type="button" data-testid="settings-ai-key-clear" data-env-var={item.envVar} onclick={() => void clearAiKey(item)}>
                                            {app.t("settings.aiKeyClear", "Borrar")}
                                        </button>
                                    </span>
                                {/each}
                            </div>
                        {/if}
                    {/if}
                    <label class="check">
                        <input
                            type="checkbox"
                            data-testid="settings-agent-chat"
                            bind:checked={draft.agentChat}
                        />
                        <span>
                            <strong
                                >{app.t(
                                    "settings.agentChat",
                                    "Chat lateral con los agentes de IA",
                                )}</strong
                            >
                            <small
                                >{app.t(
                                    "settings.agentChatHint",
                                    "Una barra a la derecha para preguntar a Claude Code, Gemini, Codex, Ollama… sin entrar en su CLI. Se abre con el botón «Chat IA» de arriba, :chat, la paleta o su atajo. Nunca ejecuta nada por su cuenta.",
                                )}</small
                            >
                        </span>
                    </label>
                    <label class="check">
                        <input
                            type="checkbox"
                            data-testid="settings-agent-chat-advisor"
                            disabled={!draft.agentChat}
                            bind:checked={draft.agentChatAdvisor}
                        />
                        <span>
                            <strong
                                >{app.t(
                                    "settings.agentChatAdvisor",
                                    "Modo consejero: ofrecer ayuda cuando falla una orden",
                                )}</strong
                            >
                            <small
                                >{app.t(
                                    "settings.agentChatAdvisorHint",
                                    "Si una orden acaba con error, la pestaña ofrece preguntar al agente con la orden y su salida. Solo lo ofrece: no pregunta ni manda nada sin que pulses. No vale en todas las shells: sí en PowerShell y bash (Git Bash, WSL con bash); en cmd, solo si la orden no existe; no en zsh, fish ni sh (como WSL con zsh), ni dentro de Python, Node u otros REPL. Necesita «Marcar dónde empieza y acaba cada orden».",
                                )}</small
                            >
                        </span>
                    </label>
                    <label class="check">
                        <input
                            type="checkbox"
                            data-testid="settings-agent-chat-advisor-send"
                            disabled={!draft.agentChat || !draft.agentChatAdvisor}
                            bind:checked={draft.agentChatAdvisorSend}
                        />
                        <span>
                            <strong
                                >{app.t(
                                    "settings.agentChatAdvisorSend",
                                    "Mandar sola la pregunta de ayuda",
                                )}</strong
                            >
                            <small
                                >{app.t(
                                    "settings.agentChatAdvisorSendHint",
                                    "Las preguntas de ese aviso van siempre al chat «Ayuda de WTerminal» (si no existe, se crea), para no llenar el historial de chats sueltos. Apagado, la pregunta se deja escrita y la mandas tú; encendido, se manda sola con la orden y su salida.",
                                )}</small
                            >
                        </span>
                    </label>
                    <label class="check">
                        <input
                            type="checkbox"
                            data-testid="settings-show-agent-chat-button"
                            disabled={!draft.agentChat}
                            bind:checked={draft.showAgentChatButton}
                        />
                        <span>
                            <strong
                                >{app.t(
                                    "settings.showAgentChatButton",
                                    "Botón «Chat IA» en la barra",
                                )}</strong
                            >
                            <small
                                >{app.t(
                                    "settings.showAgentChatButtonHint",
                                    "Muestra arriba el botón que abre y cierra el chat de agentes. Sin él, el chat se abre con :chat, la paleta o su atajo.",
                                )}</small
                            >
                        </span>
                    </label>
                    <label class="check">
                        <input
                            type="checkbox"
                            data-testid="settings-agent-chat-remember"
                            disabled={!draft.agentChat}
                            bind:checked={draft.agentChatRemember}
                        />
                        <span>
                            <strong
                                >{app.t(
                                    "settings.agentChatRemember",
                                    "Recordar la conversación del chat",
                                )}</strong
                            >
                            <small
                                >{app.t(
                                    "settings.agentChatRememberHint",
                                    "Con cada pregunta se manda lo hablado antes en esa conversación (las últimas 6 vueltas), para que el agente lo recuerde. «Nueva conversación» lo borra.",
                                )}</small
                            >
                        </span>
                    </label>
                    <label class="check">
                        <input
                            type="checkbox"
                            data-testid="settings-agent-chat-history"
                            disabled={!draft.agentChat}
                            bind:checked={draft.agentChatHistory}
                        />
                        <span>
                            <strong
                                >{app.t(
                                    "settings.agentChatHistory",
                                    "Guardar los chats en el historial",
                                )}</strong
                            >
                            <small
                                >{app.t(
                                    "settings.agentChatHistoryHint",
                                    "Cada conversación se guarda en este equipo: cerrar su pestaña o el panel no la pierde, y el botón del reloj del chat la vuelve a abrir. Apagado, no se guarda nada nuevo (lo ya guardado se borra desde el historial).",
                                )}</small
                            >
                        </span>
                    </label>
                    <label class="check">
                        <input
                            type="checkbox"
                            data-testid="settings-agent-chat-restore"
                            disabled={!draft.agentChat || !draft.agentChatHistory}
                            bind:checked={draft.agentChatRestore}
                        />
                        <span>
                            <strong
                                >{app.t(
                                    "settings.agentChatRestore",
                                    "Reabrir los chats que estaban abiertos",
                                )}</strong
                            >
                            <small
                                >{app.t(
                                    "settings.agentChatRestoreHint",
                                    "Al abrir el chat (también tras cerrar WTerminal) vuelven sus pestañas con la conversación. Apagado, empieza con un chat vacío y lo anterior sigue en el historial.",
                                )}</small
                            >
                        </span>
                    </label>
                    <label class="check">
                        <input
                            type="checkbox"
                            data-testid="settings-agent-chat-native-sessions"
                            disabled={!draft.agentChat || !draft.agentChatRemember}
                            bind:checked={draft.agentChatNativeSessions}
                        />
                        <span>
                            <strong
                                >{app.t(
                                    "settings.agentChatNativeSessions",
                                    "Claude Code y Codex retoman su propia sesión",
                                )}</strong
                            >
                            <small
                                >{app.t(
                                    "settings.agentChatNativeSessionsHint",
                                    "Cada pregunta manda solo lo nuevo y el agente recuerda también lo que leyó o hizo, gastando menos. Si su sesión ya no está, se vuelve a mandar la conversación entera. Apagado, siempre va la conversación entera.",
                                )}</small
                            >
                        </span>
                    </label>
                    <label class="check">
                        <input
                            type="checkbox"
                            data-testid="settings-agent-chat-show-resumed"
                            disabled={!draft.agentChat || !draft.agentChatNativeSessions}
                            bind:checked={draft.agentChatShowResumed}
                        />
                        <span>
                            <strong
                                >{app.t(
                                    "settings.agentChatShowResumed",
                                    "Marcar las respuestas que retoman la sesión",
                                )}</strong
                            >
                            <small
                                >{app.t(
                                    "settings.agentChatShowResumedHint",
                                    "Una marca discreta «sesión retomada» en las respuestas en las que Claude Code o Codex retomaron su sesión (solo se mandó lo nuevo).",
                                )}</small
                            >
                        </span>
                    </label>
                    <label class="check">
                        <input
                            type="checkbox"
                            data-testid="settings-agent-chat-forget-native"
                            disabled={!draft.agentChat || !draft.agentChatHistory}
                            bind:checked={draft.agentChatForgetNative}
                        />
                        <span>
                            <strong
                                >{app.t(
                                    "settings.agentChatForgetNative",
                                    "Al borrar un chat, borrar también su sesión del agente",
                                )}</strong
                            >
                            <small
                                >{app.t(
                                    "settings.agentChatForgetNativeHint",
                                    "Claude Code y Codex guardan sus sesiones en sus propias carpetas. Apagado (de fábrica), se dejan: son suyas. Encendido, borrar un chat del historial borra también su sesión.",
                                )}</small
                            >
                        </span>
                    </label>
                    <label class="check">
                        <input
                            type="checkbox"
                            data-testid="settings-agent-chat-auto-title"
                            disabled={!draft.agentChat || !draft.agentChatHistory}
                            bind:checked={draft.agentChatAutoTitle}
                        />
                        <span>
                            <strong
                                >{app.t(
                                    "settings.agentChatAutoTitle",
                                    "El agente pone el título del chat",
                                )}</strong
                            >
                            <small
                                >{app.t(
                                    "settings.agentChatAutoTitleHint",
                                    "Tras la primera respuesta, el agente propone un título corto. Gasta una pregunta más de su cuenta. Apagado, el título es la primera pregunta.",
                                )}</small
                            >
                        </span>
                    </label>
                    <label class="check">
                        <input
                            type="checkbox"
                            data-testid="settings-agent-chat-pin-help"
                            disabled={!draft.agentChat || !draft.agentChatHistory}
                            bind:checked={draft.agentChatPinHelp}
                        />
                        <span>
                            <strong
                                >{app.t(
                                    "settings.agentChatPinHelp",
                                    "Fijar el chat de ayuda arriba del historial",
                                )}</strong
                            >
                            <small
                                >{app.t(
                                    "settings.agentChatPinHelpHint",
                                    "El chat «Ayuda de WTerminal» sale el primero del historial. Se puede desfijar desde el historial o con :chat unpin help (también una IA).",
                                )}</small
                            >
                        </span>
                    </label>
                    <label class="field">
                        <span>{app.t("settings.agentChatHelpMaxDays", "Empezar otro chat de ayuda pasados estos días (0: nunca)")}</span>
                        <input
                            type="number"
                            data-testid="settings-agent-chat-help-max-days"
                            min="0"
                            max="3650"
                            step="1"
                            disabled={!draft.agentChat}
                            bind:value={draft.agentChatHelpMaxDays}
                        />
                    </label>
                    <label class="field">
                        <span>{app.t("settings.agentChatHelpMaxMessages", "Empezar otro chat de ayuda pasados estos mensajes (0: nunca)")}</span>
                        <input
                            type="number"
                            data-testid="settings-agent-chat-help-max-messages"
                            min="0"
                            max="10000"
                            step="1"
                            disabled={!draft.agentChat}
                            bind:value={draft.agentChatHelpMaxMessages}
                        />
                    </label>
                    <label class="check">
                        <input
                            type="checkbox"
                            data-testid="settings-agent-chat-cleanup"
                            disabled={!draft.agentChat || !draft.agentChatHistory}
                            bind:checked={draft.agentChatCleanup}
                        />
                        <span>
                            <strong
                                >{app.t(
                                    "settings.agentChatCleanup",
                                    "Borrar solos los chats viejos",
                                )}</strong
                            >
                            <small
                                >{app.t(
                                    "settings.agentChatCleanupHint",
                                    "Borra los chats que lleven los días de abajo sin usarse, salvo los abiertos y los fijados. Apagado de fábrica.",
                                )}</small
                            >
                        </span>
                    </label>
                    <label class="field">
                        <span>{app.t("settings.agentChatCleanupDays", "Días sin usarse antes de borrarlo")}</span>
                        <input
                            type="number"
                            data-testid="settings-agent-chat-cleanup-days"
                            min="1"
                            max="3650"
                            step="1"
                            disabled={!draft.agentChat || !draft.agentChatHistory || !draft.agentChatCleanup}
                            bind:value={draft.agentChatCleanupDays}
                        />
                    </label>
                    <label class="check">
                        <input
                            type="checkbox"
                            data-testid="settings-agent-chat-can-edit"
                            disabled={!draft.agentChat}
                            bind:checked={draft.agentChatCanEdit}
                        />
                        <span>
                            <strong
                                >{app.t(
                                    "settings.agentChatCanEdit",
                                    "Dejar que los agentes del chat editen archivos",
                                )}</strong
                            >
                            <small
                                >{app.t(
                                    "settings.agentChatCanEditHint",
                                    "Apagado, el chat solo ofrece los modos que leen (Manual y Plan): Codex va en solo lectura, Qwen y Gemini en plan, a Copilot se le niegan la shell y escribir, y a Claude Code lo que pide permiso. Encendido, también «Aceptar ediciones» (el de fábrica) y «Auto»: pueden cambiar archivos de la carpeta de la pestaña sin preguntarte; las órdenes que Codex ejecuta en su sandbox también pueden escribir en ella.",
                                )}</small
                            >
                        </span>
                    </label>
                    <label class="check">
                        <input
                            type="checkbox"
                            data-testid="settings-agent-chat-allow-bypass"
                            disabled={!draft.agentChat || !draft.agentChatCanEdit}
                            bind:checked={draft.agentChatAllowBypass}
                        />
                        <span>
                            <strong
                                >{app.t(
                                    "settings.agentChatAllowBypass",
                                    "Dejar elegir «Omitir permisos» en el chat",
                                )}</strong
                            >
                            <small
                                >{app.t(
                                    "settings.agentChatAllowBypassHint",
                                    "Peligroso: con ese modo el agente hace todo sin preguntarte, también ejecutar órdenes y borrar archivos (Claude Code con --dangerously-skip-permissions, Codex sin sandbox, Gemini y Qwen en yolo, Copilot con la shell). Nunca es el de fábrica: se elige a mano en el chat, y pide también el ajuste de arriba.",
                                )}</small
                            >
                        </span>
                    </label>
                    <label class="check">
                        <input
                            type="checkbox"
                            data-testid="settings-agent-chat-guide"
                            disabled={!draft.agentChat}
                            bind:checked={draft.agentChatGuide}
                        />
                        <span>
                            <strong
                                >{app.t(
                                    "settings.agentChatGuide",
                                    "Dar a los agentes la guía de WTerminal",
                                )}</strong
                            >
                            <small
                                >{app.t(
                                    "settings.agentChatGuideHint",
                                    "Con cada pregunta del chat va, sin que la veas, una guía corta: que te propongan Entorno y dependencias, las órdenes internas (:shell, :panel, :set…) y los ajustes antes que winget, apt o pip a pelo, y cómo pedir la guía entera. Los modelos locales de Ollama no la reciben. Apagado, la pregunta va sola.",
                                )}</small
                            >
                        </span>
                    </label>
                    <label class="check">
                        <input type="checkbox" data-testid="settings-agent-tab-guide" bind:checked={draft.agentTabGuide} />
                        <span>
                            <strong>{app.t("settings.agentTabGuide", "Dar la guía también al abrir la pestaña de una IA")}</strong>
                            <small>{app.t("settings.agentTabGuideHint", "Una vez, al empezar su sesión: Claude Code y Codex la reciben como instrucciones de arranque (no sale en la conversación); Gemini y Qwen, como su primer mensaje (lo verás y contestarán «Listo»).")}</small>
                        </span>
                    </label>
                    <label class="field">
                        <span>{app.t("settings.agentGuideLanguage", "Idioma de la guía para las IA")}</span>
                        <select data-testid="settings-agent-guide-language" bind:value={draft.agentGuideLanguage}>
                            <option value="en">{app.t("settings.agentGuideLanguageEn", "Inglés (recomendado)")}</option>
                            <option value="es">{app.t("settings.agentGuideLanguageEs", "Español")}</option>
                            <option value="auto">{app.t("settings.agentGuideLanguageAuto", "Automático: español si la interfaz está en español")}</option>
                        </select>
                        <small>{app.t("settings.agentGuideLanguageHint", "El idioma de las instrucciones que WTerminal le da a la IA, no el de su respuesta: la guía le dice tu idioma y te contesta en él. En inglés la siguen mejor y gastan menos.")}</small>
                    </label>
                    <label class="check">
                        <input type="checkbox" data-testid="settings-agent-control" bind:checked={draft.agentControl} />
                        <span>
                            <strong>{app.t("settings.agentControl", "Dejar que las IA manejen WTerminal")}</strong>
                            <small>{app.t("settings.agentControlHint", "Las IA que lanza WTerminal (su chat y sus pestañas) pueden usar wterminal --ctl: órdenes internas (:panes, :shell, :panel, :theme…) y acciones de Entorno y dependencias, en una pestaña de shell a la vista. Instalar, desinstalar o cambiar un ajuste te pide permiso; los permisos del chat y la seguridad nunca se pueden tocar así. Se aplica al reiniciar WTerminal.")}</small>
                        </span>
                    </label>
                </section>
            {/if}

            {#if section === "behavior" || searchingSettings}
                {#if searchingSettings}<h3 class="settings-search-section" data-search-section>{app.t("settings.behavior", "Comportamiento")}</h3>{/if}
                <section>
                    <div class="heading">
                        <strong
                            >{app.t(
                                "settings.startupPanels",
                                "Inicio y paneles",
                            )}</strong
                        >
                        <span
                            >{app.t(
                                "settings.startupPanelsHint",
                                "Solo cambia el comportamiento de la aplicación.",
                            )}</span
                        >
                    </div>

                    <label class="field wide">
                        <span>{app.t("settings.language", "Idioma")}</span>
                        <select data-testid="settings-language" bind:value={draft.language}>
                            {#each app.languages as language (language.id)}
                                <!-- `auto` sale con el nombre del idioma en el
                                     propio idioma activo; los demás se llaman
                                     siempre igual (Español, English), que es lo
                                     que espera quien busca el suyo en la lista. -->
                                <option value={language.id}>
                                    {language.id === "auto"
                                        ? app.t(
                                              "settings.languageAuto",
                                              language.label,
                                          )
                                        : language.label}
                                </option>
                            {/each}
                        </select>
                    </label>
                    <div class="field-hint">
                        {app.t(
                            "settings.languageHint",
                            "Se aplica a toda la interfaz. No cambia la salida de los comandos que ejecutes.",
                        )}
                    </div>

                    <label class="field wide">
                        <span
                            >{app.t(
                                "settings.startupEnv",
                                "Entorno al iniciar",
                            )}</span
                        >
                        <select bind:value={draft.defaultEnvironmentId}>
                            <option value=""
                                >{app.t(
                                    "settings.envAuto",
                                    "Automático según el sistema",
                                )}</option
                            >
                            {#each app.environments.filter((env) => env.available) as env (env.id)}
                                <option value={env.id}>{env.label}</option>
                            {/each}
                        </select>
                    </label>
                    <div class="field-hint">
                        {app.t("settings.startupEnvHint", "La shell de la primera pestaña al abrir WTerminal. Automático usa la habitual del sistema.")}
                    </div>

                    <label class="field wide">
                        <span
                            >{app.t(
                                "settings.scriptEnv",
                                "Terminal para scripts shell",
                            )}</span
                        >
                        <select bind:value={draft.defaultScriptEnvironmentId}>
                            <option value=""
                                >{app.t(
                                    "settings.scriptEnvAuto",
                                    "Automático (WSL preferido sobre Git Bash)",
                                )}</option
                            >
                            {#each app.environments.filter((env) => env.available && !env.repl) as env (env.id)}
                                <option value={env.id}>{env.label}</option>
                            {/each}
                        </select>
                    </label>
                    <div class="field-hint">
                        {app.t(
                            "settings.scriptEnvHint",
                            "Entorno con el que se abren los scripts .sh, .bash, .zsh, etc. si no hay una pestaña compatible ya abierta. Automático prefiere WSL sobre Git Bash.",
                        )}
                    </div>


                    <label class="field wide">
                        <span
                            >{app.t(
                                "settings.hereDepth",
                                "Profundidad de «Aquí»",
                            )}</span
                        >
                        <input
                            type="number"
                            min="0"
                            max="10"
                            step="1"
                            bind:value={draft.scriptsHereDepth}
                        />
                    </label>
                    <div class="field-hint">
                        {app.t("settings.hereDepthHint", "Cuántas carpetas por debajo de la actual recorre «Aquí» en la Biblioteca (0 = solo la actual).")}
                    </div>

                    <label class="check">
                        <input
                            type="checkbox"
                            bind:checked={draft.autoStartDocker}
                        />
                        <span>
                            <strong
                                >{app.t(
                                    "settings.autoDocker",
                                    "Iniciar Docker automáticamente",
                                )}</strong
                            >
                            <small
                                >{app.t(
                                    "settings.autoDockerHint",
                                    "Arrancar Docker al abrir la terminal cuando no responda.",
                                )}</small
                            >
                        </span>
                    </label>
                    <label class="check">
                        <input
                            data-testid="settings-exclusive-groups"
                            type="checkbox"
                            bind:checked={draft.exclusiveAccordionGroups}
                        />
                        <span>
                            <strong
                                >{app.t(
                                    "settings.exclusiveGroups",
                                    "Una lista abierta por panel",
                                )}</strong
                            >
                            <small
                                >{app.t(
                                    "settings.exclusiveGroupsHint",
                                    "Al abrir una, cierra la anterior.",
                                )}</small
                            >
                        </span>
                    </label>
                    <label class="check">
                        <input
                            data-testid="settings-auto-open-first"
                            type="checkbox"
                            bind:checked={draft.autoOpenFirstGroup}
                        />
                        <span>
                            <strong
                                >{app.t(
                                    "settings.autoOpenFirst",
                                    "Abrir la primera lista",
                                )}</strong
                            >
                            <small>
                                {app.t(
                                    "settings.autoOpenFirstHint",
                                    "Por defecto, todas las listas empiezan cerradas; solo se abre la primera si activas esta opción.",
                                )}
                            </small>
                        </span>
                    </label>
                    <div class="heading">
                        <strong>{app.t("settings.visiblePanels", "Secciones visibles")}</strong>
                        <span>{app.t("settings.visiblePanelsHint", "Oculta funciones que no uses; puedes recuperarlas desde Ajustes.")}</span>
                    </div>
                    <label class="check"><input data-testid="settings-show-dependencies" type="checkbox" bind:checked={draft.showDependenciesPanel} /><span><strong>{app.t("toolbar.deps", "Entorno y dependencias")}</strong><small>{app.t("settings.showDependenciesHint", "Instalar, actualizar y quitar herramientas, lenguajes, shells y modelos de IA.")}</small></span></label>
                    <label class="check"><input data-testid="settings-show-projects" type="checkbox" bind:checked={draft.showProjectsPanel} /><span><strong>{app.t("toolbar.projects", "Proyectos")}</strong><small>{app.t("settings.showProjectsHint", "Tus repositorios de GitHub: anclados, clonados, explorar y Mi GitHub.")}</small></span></label>
                    <label class="check"><input data-testid="settings-low-power" type="checkbox" bind:checked={draft.lowPowerMode} /><span><strong>{app.t("settings.lowPowerMode", "Modo de bajo consumo")}</strong><small>{app.t("settings.lowPowerModeHint", "Para equipos modestos: la detección de Dependencias espera a que abras el panel, las comprobaciones de actualizaciones esperan dos minutos y las sondas van de una en una. Se aplica en el próximo arranque.")}</small></span></label>
                    <label class="check"><input data-testid="settings-low-power-suggest" type="checkbox" bind:checked={draft.lowPowerSuggest} /><span><strong>{app.t("settings.lowPowerSuggest", "Sugerir el modo de bajo consumo")}</strong><small>{app.t("settings.lowPowerSuggestHint", "Con pocos hilos de CPU, poca memoria o un arranque lento, se sugiere el modo de bajo consumo.")}</small></span></label>
                    <label class="check"><input data-testid="settings-probe-low-priority" type="checkbox" bind:checked={draft.probeLowPriority} /><span><strong>{app.t("settings.probeLowPriority", "Detectar entornos con prioridad baja")}</strong><small>{app.t("settings.probeLowPriorityHint", "Las sondas que buscan lenguajes, IA y paquetes ceden el paso a tus pestañas: la salida de la terminal no se frena al abrir WTerminal. En un equipo muy ocupado la detección tarda algo más.")}</small></span></label>
                    <label class="field">
                        <span>{app.t("settings.probeMaxParallel", "Sondas de detección a la vez (0: automático, ahora {count})").replace("{count}", String(draft.lowPowerMode ? 1 : Math.max(1, Math.floor((app.appInfo?.cpuThreads ?? 2) / 2))))}</span>
                        <input type="number" data-testid="settings-probe-max-parallel" min="0" max="64" step="1" bind:value={draft.probeMaxParallel} />
                    </label>
                    <label class="check"><input data-testid="settings-suggest-repo-import" type="checkbox" bind:checked={draft.suggestRepositoryImport} /><span><strong>{app.t("settings.suggestRepositoryImport", "Sugerir importar repositorios")}</strong><small>{app.t("settings.suggestRepositoryImportHint", "Si la terminal entra en un repositorio de GitHub que no está en Proyectos, ofrece añadirlo abajo, sin moverlo.")}</small></span></label>
                    <label class="field">
                        <span>{app.t("settings.githubSessionMode", "Consultas de Explorar GitHub")}</span>
                        <select data-testid="settings-github-session-mode" bind:value={draft.githubSessionMode}>
                            <option value="onExhausted">{app.t("settings.githubSessionOnExhausted", "Públicas y, al agotarse, con mi sesión de gh")}</option>
                            <option value="always">{app.t("settings.githubSessionAlways", "Siempre con mi sesión de gh")}</option>
                            <option value="never">{app.t("settings.githubSessionNever", "Solo públicas (60 por hora)")}</option>
                        </select>
                        <small>{app.t("settings.githubSessionHint", "Con sesión de GitHub CLI el límite es de 5.000 consultas por hora (30 búsquedas por minuto). WTerminal no lee ni guarda tu token: la consulta la hace gh.")}</small>
                    </label>
                    <div class="heading" data-testid="settings-privacy-network">
                        <strong>{app.t("settings.privacyNetwork", "Privacidad y red")}</strong>
                        <span>{app.t("settings.privacyNetworkHint", "Lo que WTerminal hace por su cuenta. Todo lo demás (instalar, descargar, GitHub, asistentes de IA) solo ocurre cuando tú lo pides.")}</span>
                    </div>
                    <label class="check"><input data-testid="settings-check-updates-on-startup" type="checkbox" bind:checked={draft.checkUpdatesOnStartup} /><span><strong>{app.t("settings.checkUpdatesOnStartup", "Buscar versión nueva de WTerminal al arrancar")}</strong><small>{app.t("settings.checkUpdatesOnStartupHint", "Consulta en GitHub si hay una release nueva. Sin esta opción puedes comprobarlo a mano desde Entorno y dependencias.")}</small></span></label>
                    <label class="check"><input data-testid="settings-check-package-updates-on-startup" type="checkbox" bind:checked={draft.checkPackageUpdatesOnStartup} /><span><strong>{app.t("settings.checkPackageUpdatesOnStartup", "Buscar actualizaciones de programas al arrancar")}</strong><small>{app.t("settings.checkPackageUpdatesOnStartupHint", "Pide a winget o al gestor de paquetes del sistema la lista de programas con versión nueva, sin instalar nada.")}</small></span></label>
                    {#if app.appInfo?.platform === "windows"}
                        <label class="field">
                            <span>{app.t("settings.webview2Missing", "Si falta WebView2")}</span>
                            <select data-testid="settings-webview2-missing" bind:value={draft.webview2Missing}>
                                <option value="ask">{app.t("settings.webview2Ask", "Preguntar")}</option>
                                <option value="download">{app.t("settings.webview2Download", "Descargarlo de Microsoft e instalarlo")}</option>
                                <option value="never">{app.t("settings.webview2Never", "No descargar nada, solo avisar")}</option>
                            </select>
                            <small>{app.t("settings.webview2MissingHint", "WebView2 dibuja la ventana de WTerminal; Windows 11 y Windows 10 actualizado ya lo traen. Si falta, primero se usa un instalador puesto junto al ejecutable, y nada se ejecuta sin comprobar que lo firma Microsoft.")}</small>
                        </label>
                    {/if}
                    <label class="check"><input data-testid="settings-show-library" type="checkbox" bind:checked={draft.showScriptsPanel} /><span><strong>{app.t("toolbar.scripts", "Biblioteca")}</strong><small>{app.t("settings.showLibraryHint", "Tus scripts y los de la carpeta actual, listos para ejecutar.")}</small></span></label>
                    <label class="check"><input data-testid="settings-show-explorer" type="checkbox" bind:checked={draft.showExplorerPanel} /><span><strong>{app.t("toolbar.explorer", "Explorador")}</strong><small>{app.t("settings.showExplorerHint", "Árbol de archivos de la carpeta de la terminal, con vistas previas.")}</small></span></label>
                    <div class="heading">
                        <strong>{app.t("settings.interfaceModules", "Interfaz modular")}</strong>
                        <span>{app.t("settings.interfaceModulesHint", "Elige qué controles quieres ver. Las funciones ocultas siguen disponibles mediante sus atajos o comandos.")}</span>
                    </div>
                    <label class="check"><input data-testid="settings-show-tab-bar" type="checkbox" bind:checked={draft.showTabBar} /><span><strong>{app.t("settings.showTabBar", "Barra de pestañas")}</strong><small>{app.t("settings.showTabBarHint", "Muestra las pestañas, el botón + y el control de terminales divididas.")}</small></span></label>
                    <label class="check"><input data-testid="settings-show-environment-selector" type="checkbox" bind:checked={draft.showEnvironmentSelector} /><span><strong>{app.t("settings.showEnvironmentSelector", "Selector de entorno")}</strong><small>{app.t("settings.showEnvironmentSelectorHint", "Muestra la shell activa, los REPL favoritos y el botón de refresco.")}</small></span></label>
                    <label class="check"><input data-testid="settings-show-refresh" type="checkbox" bind:checked={draft.showRefreshButton} /><span><strong>{app.t("settings.showRefreshButton", "Refrescar entornos")}</strong><small>{app.t("settings.showRefreshButtonHint", "Botón para volver a detectar shells, intérpretes y contenedores.")}</small></span></label>
                    <label class="check"><input data-testid="settings-show-language" type="checkbox" bind:checked={draft.showLanguageButton} /><span><strong>{app.t("settings.showLanguageButton", "Selector de idioma")}</strong><small>{app.t("settings.showLanguageButtonHint", "Botón de la barra para cambiar el idioma de la interfaz.")}</small></span></label>
                    <label class="check"><input data-testid="settings-terminal-only" type="checkbox" bind:checked={draft.terminalOnlyMode} /><span><strong>{app.t("settings.terminalOnlyMode", "Modo de terminal limpia")}</strong><small>{app.t("settings.terminalOnlyModeHint", "Oculta la barra superior y las pestañas para dejar la ventana dedicada a la terminal. Se recupera con el atajo configurado.")}</small></span></label>
                    <label class="check"><input data-testid="settings-terminal-only-guide" type="checkbox" bind:checked={draft.showTerminalOnlyGuide} /><span><strong>{app.t("settings.terminalOnlyGuide", "Guía visible en pantalla limpia")}</strong><small>{app.t("settings.terminalOnlyGuideHint", "Muestra el atajo actual para volver al modo normal mientras la pantalla limpia está activa.")}</small></span></label>
                    <label class="check"><input data-testid="settings-show-first-steps" type="checkbox" bind:checked={draft.showFirstSteps} /><span><strong>{app.t("settings.showFirstSteps", "Guía de primeros pasos al arrancar")}</strong><small>{app.t("settings.showFirstStepsHint", "Sale sola al arrancar hasta que la terminas o la saltas.")}</small></span></label>
                    <div class="update-row"><button type="button" class="secondary" data-testid="settings-open-first-steps" onclick={() => { panels.close(); openFirstSteps(); }}>{app.t("settings.openFirstSteps", "Ver los primeros pasos ahora")}</button><button type="button" class="secondary" data-testid="settings-open-advanced-guide" onclick={() => { panels.close(); openFirstSteps("advanced"); }}>{app.t("settings.openAdvancedGuide", "Ver la guía avanzada")}</button></div>
                    <label class="check"><input data-testid="settings-start-maximized" type="checkbox" bind:checked={draft.startMaximized} onchange={scheduleAutoSave} /><span><strong>{app.t("settings.startMaximized", "Iniciar maximizada")}</strong><small>{app.t("settings.startMaximizedHint", "Abre la ventana ocupando todo el espacio disponible al iniciar.")}</small></span></label>
                    <div class="heading">
                        <strong>{app.t("settings.enabledEnvironments", "Entornos habilitados")}</strong>
                        <span>{app.t("settings.enabledEnvironmentsHint", "Oculta shells, contenedores, dispositivos o REPL concretos sin desinstalarlos.")}</span>
                    </div>
                    <div class="environment-controls">
                        <input type="search" bind:value={environmentQuery} placeholder={app.t("env.search", "Buscar shell, REPL o contenedor…")} aria-label={app.t("settings.environmentSearch", "Buscar entornos")} />
                        <select bind:value={environmentGroup} aria-label={app.t("settings.environmentFilter", "Filtrar entornos por grupo")}>
                            <option value="all">{app.t("settings.allGroups", "Todos los grupos")}</option>
                            {#each environmentGroups as group (group)}<option value={group}>{environmentGroupLabel(group, app.t.bind(app))}</option>{/each}
                        </select>
                        <button type="button" class="secondary" onclick={() => setVisibleEnvironmentsEnabled(true)}>{app.t("settings.enableVisible", "Activar visibles")}</button>
                        <button type="button" class="secondary" onclick={() => setVisibleEnvironmentsEnabled(false)}>{app.t("settings.disableVisible", "Desactivar visibles")}</button>
                    </div>
                    <div class="environment-toggles">
                        {#each visibleEnvironments as environment (environment.id)}
                            <label class="check">
                                <input
                                    type="checkbox"
                                    checked={!draft.hiddenEnvironmentIds.split(',').includes(environment.id)}
                                    onchange={(event) => setEnvironmentEnabled(
                                        environment.id,
                                        (event.currentTarget as HTMLInputElement).checked
                                    )}
                                />
                                <span><strong>{environmentLabel(environment.label, app.t.bind(app))}</strong><small>{environmentGroupLabel(environment.group, app.t.bind(app))}</small></span>
                            </label>
                        {/each}
                    </div>
                    <div class="heading" data-testid="settings-toolchain-store">
                        <strong>{app.t("settings.toolchainStore", "Entornos y descargas")}</strong>
                        <span>{app.t("settings.toolchainStoreNote", "Lo que descargan y crean desde WTerminal los gestores de paquetes, las herramientas y los REPL se guarda en una carpeta propia, por categorías. No cambia las variables del sistema ni las que ya tengas definidas, y nunca mueve lo que ya está instalado.")}</span>
                    </div>
                    <label class="check">
                        <input data-testid="settings-toolchain-store-enabled" type="checkbox" bind:checked={draft.toolchainStoreEnabled} onchange={scheduleAutoSave} />
                        <span><strong>{app.t("settings.toolchainStoreEnable", "Centralizar en una carpeta propia")}</strong><small>{app.t("settings.toolchainStoreNewTerminals", "Se aplica a las terminales que se abran a partir de ahora.")}</small></span>
                    </label>
                    <label class="field span-2">
                        <span>{app.t("settings.toolchainStoreFolder", "Carpeta")}</span>
                        <input
                            data-testid="settings-toolchain-store-dir"
                            type="text"
                            spellcheck="false"
                            value={draft.toolchainStoreDir}
                            placeholder={toolchainStore?.defaultRoot ?? ""}
                            disabled={!draft.toolchainStoreEnabled}
                            oninput={(event) => event.stopPropagation()}
                            onchange={(event) => {
                                event.stopPropagation();
                                commitToolchainStoreDir(event.currentTarget.value);
                            }}
                        />
                    </label>
                    <div class="update-row">
                        <button type="button" data-testid="settings-toolchain-store-open" disabled={!toolchainStore} onclick={() => toolchainStore && void openToolchainFolder(toolchainStore.root)}>{app.t("settings.toolchainStoreOpen", "Abrir carpeta")}</button>
                        <button type="button" disabled={!draft.toolchainStoreDir} onclick={() => commitToolchainStoreDir("")}>{app.t("settings.toolchainStoreReset", "Usar la carpeta por defecto")}</button>
                        <button type="button" data-testid="settings-toolchain-store-refresh" disabled={toolchainStoreBusy} onclick={() => void refreshToolchainStore(true)}>{app.t("settings.toolchainStoreRefresh", "Recalcular")}</button>
                        <button type="button" data-testid="settings-toolchain-store-view" title={app.t("settings.toolchainStoreViewHint", "Carpeta de cada categoría, cada elemento con su interruptor, traer lo ya instalado y exportar o importar la lista.")} onclick={openStoreView}>{app.t("settings.toolchainStoreView", "Gestionar la carpeta propia…")}</button>
                    </div>
                    {#if !toolchainStore}
                        <div class="field-hint">{app.t("settings.toolchainStoreCalculating", "Calculando el espacio…")}</div>
                    {:else}
                        <div class="store-list" data-testid="settings-toolchain-store-caches">
                            <div class="store-caption">
                                <span>{app.t("settings.toolchainStoreCaches", "Cachés")}</span>
                                <span>{app.t("settings.toolchainStoreTotal", "Cachés centralizadas: {size}").replace("{size}", formatBytes(toolchainStore.cacheBytes))}</span>
                            </div>
                            {#each toolchainStore.caches as cache, index (cache.id)}
                                {@const category = storeCategories.find((item) => item.id === cache.category)}
                                {#if category && toolchainStore.caches[index - 1]?.category !== cache.category}
                                    <div class="store-category" data-testid="settings-store-category" data-category={cache.category}>
                                        {#if category.preference}
                                            <label class="check">
                                                <input
                                                    type="checkbox"
                                                    data-testid={`settings-store-category-${cache.category}`}
                                                    disabled={!draft.toolchainStoreEnabled}
                                                    bind:checked={draft[category.preference]}
                                                    onchange={scheduleAutoSave}
                                                />
                                                <span><strong>{category.title}</strong><small>{category.hint}</small></span>
                                            </label>
                                        {:else}
                                            <span><strong>{category.title}</strong><small>{category.hint}</small></span>
                                        {/if}
                                    </div>
                                {/if}
                                <div
                                    class="store-row"
                                    class:inactive={!cache.active}
                                    role="group"
                                    aria-label={`${cache.name}: ${cache.info.purpose} ${cache.info.deletion}`}
                                    data-testid="settings-storage-row"
                                    data-location-id={cache.id}
                                    data-safety={cache.info.safety}
                                    data-category={cache.category}
                                    data-active={String(cache.active)}
                                    data-user-defined={String(cache.userDefined)}
                                    data-location={cache.location}
                                    title={cache.path}
                                    onmouseenter={(event) => showStorageTip(event, cache.name, cache.path, cache.info)}
                                    onmouseleave={hideStorageTip}
                                    onfocusin={(event) => showStorageTip(event, cache.name, cache.path, cache.info)}
                                    onfocusout={hideStorageTip}
                                >
                                    <button type="button" class="store-link" onclick={() => void openToolchainFolder(cache.path)}><i class={`safety-dot ${cache.info.safety}`} aria-hidden="true"></i>{cache.name}</button>
                                    <code>{cache.variable}</code>
                                    <small>{cache.location === "user"
                                        ? app.t("settings.toolchainStoreUserDefined", "definida por ti")
                                        : cache.location === "system"
                                        ? app.t("settings.toolchainStoreSystemLocation", "sin centralizar · ubicación actual")
                                        : ""}</small>
                                    <span class="store-size" data-measuring={String(Boolean(cache.measuring))} title={cache.measuring ? app.t("settings.storeMeasuring", "Midiendo: es una carpeta grande; pulsa «Recalcular» en unos segundos.") : cache.measured === false ? app.t("settings.storeNotMeasured", "Sin medir aquí: su tamaño sale en «Ubicaciones externas».") : undefined}>{cache.measuring ? "…" : cache.measured === false ? "—" : formatBytes(cache.bytes)}</span>
                                </div>
                            {/each}
                        </div>
                        <div class="update-row">
                            <button
                                type="button"
                                class:danger={toolchainStoreConfirmClear}
                                data-testid="settings-toolchain-store-clear"
                                disabled={toolchainStoreBusy || toolchainStore.cacheBytes === 0}
                                onclick={() => void clearToolchainCaches()}
                            >
                                {toolchainStoreConfirmClear
                                    ? app.t("settings.toolchainStoreClearConfirm", "¿Vaciar {size} de cachés? Las herramientas instaladas no se tocan.").replace("{size}", formatBytes(toolchainStore.cacheBytes))
                                    : app.t("settings.toolchainStoreClear", "Vaciar cachés")}
                            </button>
                        </div>
                        {#if toolchainStoreMessage}
                            <div class="field-hint" role="status">{toolchainStoreMessage}</div>
                        {/if}
                        <!-- Limpieza de lo que se puede volver a generar (24-11). -->
                        <div class="regenerable" data-testid="settings-regenerable">
                            <strong>{app.t("settings.regenerableTitle", "Limpiar archivos que se pueden volver a generar")}</strong>
                            <small>{app.t("settings.regenerableHint", "Nada de esto toca programas instalados, ajustes, chats ni proyectos: lo que se borra se vuelve a descargar o a crear cuando haga falta. Los temporales de sesión ya se borran solos al arrancar.")}</small>
                            {#each REGENERABLE_KINDS as item (item.kind)}
                                <label class="check">
                                    <input type="checkbox" data-testid={`settings-regenerable-${item.kind}`} bind:checked={draft[item.key]} />
                                    <span>{app.t(item.label, item.fallback)}</span>
                                    <span class="store-size">{regenerable === null ? "…" : formatBytes(regenerable[item.kind] ?? 0)}</span>
                                </label>
                            {/each}
                            <div class="update-row">
                                <button type="button" data-testid="settings-regenerable-measure" disabled={regenerableBusy} onclick={() => void refreshRegenerable()}>{app.t("settings.regenerableMeasure", "Medir")}</button>
                                <button
                                    type="button"
                                    class:danger={regenerableConfirm}
                                    data-testid="settings-regenerable-clean"
                                    disabled={regenerableBusy || regenerableChosen.length === 0}
                                    onclick={() => void cleanRegenerable()}
                                >
                                    {regenerableConfirm
                                        ? app.t("settings.regenerableConfirm", "¿Limpiar {size}? Se vuelve a generar cuando haga falta.").replace("{size}", regenerable === null ? "…" : formatBytes(regenerableBytes))
                                        : app.t("settings.regenerableClean", "Limpiar lo marcado")}
                                </button>
                            </div>
                            <label class="check">
                                <input type="checkbox" data-testid="settings-regenerable-auto" bind:checked={draft.regenerableAutoClean} />
                                <span>
                                    <strong>{app.t("settings.regenerableAutoClean", "Limpiar lo marcado automáticamente")}</strong>
                                    <small>{app.t("settings.regenerableAutoCleanHint", "Al abrir WTerminal, si ya pasaron los días de abajo desde la última vez. Apagado de fábrica.")}</small>
                                </span>
                            </label>
                            <label class="field">
                                <span>{app.t("settings.regenerableAutoCleanDays", "Cada cuántos días")}</span>
                                <input type="number" data-testid="settings-regenerable-days" min="1" max="365" step="1" disabled={!draft.regenerableAutoClean} bind:value={draft.regenerableAutoCleanDays} />
                            </label>
                            {#if regenerableMessage}
                                <div class="field-hint" role="status" data-testid="settings-regenerable-message">{regenerableMessage}</div>
                            {/if}
                        </div>
                    {/if}
                    {#if toolchainExternal === null}
                        <div class="field-hint" data-testid="settings-toolchain-store-external-pending">{app.t("settings.toolchainStoreExternal", "Otras ubicaciones (solo lectura)")}: {app.t("settings.toolchainStoreCalculating", "Calculando el espacio…")}</div>
                    {:else}
                        {#each [
                            { id: "app", rows: appLocations, title: app.t("settings.storageAppFolders", "Carpetas de WTerminal") },
                            { id: "external", rows: otherLocations, title: app.t("settings.toolchainStoreExternal", "Otras ubicaciones (solo lectura)") },
                        ] as list (list.id)}
                            {#if list.rows.length > 0}
                                <div class="store-list" data-testid={list.id === "app" ? "settings-storage-app" : "settings-toolchain-store-external"}>
                                    <div class="store-caption">
                                        <span>{list.title}</span>
                                    </div>
                                    {#each list.rows as location (location.id)}
                                        <div
                                            class="store-row external"
                                            role="group"
                                            aria-label={`${location.label}: ${location.info.purpose} ${location.info.deletion}`}
                                            data-testid="settings-storage-row"
                                            data-location-id={location.id}
                                            data-safety={location.info.safety}
                                            onmouseenter={(event) => showStorageTip(event, location.label, location.path, location.info)}
                                            onmouseleave={hideStorageTip}
                                            onfocusin={(event) => showStorageTip(event, location.label, location.path, location.info)}
                                            onfocusout={hideStorageTip}
                                        >
                                            <button type="button" class="store-link" onclick={() => void openToolchainFolder(location.path)}><i class={`safety-dot ${location.info.safety}`} aria-hidden="true"></i>{location.label}</button>
                                            <span class="store-size">{formatBytes(location.bytes)}</span>
                                        </div>
                                    {/each}
                                </div>
                            {/if}
                        {/each}
                        <div class="field-hint">{app.t("settings.storageHoverHint", "Pasa el ratón (o el foco) por una carpeta para ver para qué sirve y si se puede borrar.")}</div>
                    {/if}
                    {#if storageTip}
                        <div
                            class="storage-tip"
                            class:above={storageTip.above}
                            role="tooltip"
                            data-testid="settings-storage-tip"
                            bind:this={storageTipElement}
                            style={`left: ${storageTip.left}px; top: ${storageTip.top}px; width: ${storageTip.width}px;`}
                        >
                            <strong>{storageTip.title}</strong>
                            <code>{storageTip.path}</code>
                            <p><span>{app.t("settings.storagePurpose", "Para qué sirve")}</span>{storageTip.info.purpose}</p>
                            <p class={`storage-safety ${storageTip.info.safety}`}><span>{storageSafetyLabel(storageTip.info.safety)}</span>{storageTip.info.deletion}</p>
                        </div>
                    {/if}
                    <div class="heading" data-testid="settings-notices" data-hidden={hiddenNoticeRows.length}>
                        <strong>{app.t("settings.notices", "Avisos")}</strong>
                        <span>{app.t("settings.noticesHint", "Cada aviso de WTerminal tiene «No volver a mostrar». Los que hayas apagado salen aquí: pulsa uno para ir a su ajuste, o vuelve a mostrarlos todos.")}</span>
                    </div>
                    {#if hiddenNoticeRows.length > 0}
                        <div class="update-row hidden-notices" data-testid="settings-notices-hidden">
                            {#each hiddenNoticeRows as notice (notice.key)}
                                <button type="button" class="secondary" data-testid={`settings-notice-${notice.id}`} onclick={() => goToNotice(notice)}>
                                    {app.t(`settings.notice.${notice.id}`, notice.label)}
                                </button>
                            {/each}
                        </div>
                    {/if}
                    <div class="update-row">
                        <button type="button" class="secondary" data-testid="settings-notices-restore" disabled={hiddenNoticeRows.length === 0} onclick={restoreNotices}>
                            {hiddenNoticeRows.length === 0
                                ? app.t("settings.noticesAllShown", "Todos los avisos se muestran")
                                : app.t("settings.noticesRestore", "Volver a mostrar todos los avisos (apagados: {count})").replace("{count}", String(hiddenNoticeRows.length))}
                        </button>
                    </div>
                </section>
            {/if}

            {#if section === "shortcuts" || searchingSettings}
                {#if searchingSettings}<h3 class="settings-search-section" data-search-section>{app.t("settings.shortcutsTab", "Atajos")}</h3>{/if}
                <section>
                    <div class="heading">
                        <strong>{app.t("settings.shortcuts", "Atajos de teclado")}</strong>
                        <span>{app.t("settings.shortcutsHint", "Pulsa una combinación para grabarla. Se capturan antes que la terminal; deja un campo vacío para no asignar ese atajo.")}</span>
                    </div>
                    <div class="field-grid">
                        {#each SHORTCUT_DEFINITIONS as shortcut (shortcut.key)}
                            <label class="field shortcut-field">
                                <span>{app.t(shortcut.labelKey, shortcut.fallback)}</span>
                                <div class="shortcut-control">
                                    <input
                                        data-shortcut-input
                                        data-testid={`shortcut-${shortcut.key}`}
                                        readonly
                                        spellcheck="false"
                                        value={formatShortcut(draft[shortcut.key])}
                                        placeholder={app.t("settings.shortcutUnset", "Sin asignar")}
                                        aria-label={app.t(shortcut.labelKey, shortcut.fallback)}
                                        onkeydown={(event) => captureShortcut(event, shortcut.key)}
                                    />
                                    <button
                                        type="button"
                                        class="secondary shortcut-clear"
                                        title={app.t("common.clearFilter", "Borrar")}
                                        aria-label={`${app.t("common.clearFilter", "Borrar")} ${app.t(shortcut.labelKey, shortcut.fallback)}`}
                                        onclick={() => {
                                            if (draft) {
                                                draft[shortcut.key] = '';
                                                scheduleAutoSave();
                                            }
                                        }}
                                    >×</button>
                                </div>
                                {#if draft[shortcut.key]}
                                    {@const conflict = shortcutConflicts(shortcut.key, draft)}
                                    {#if conflict.duplicateOf}
                                        <small class="shortcut-warning" data-testid={`shortcut-duplicate-${shortcut.key}`}>{app.t("settings.shortcutDuplicate", "También es el atajo de «{other}»: solo funcionará uno.").replace("{other}", app.t(SHORTCUT_DEFINITIONS.find((item) => item.key === conflict.duplicateOf)?.labelKey ?? "", SHORTCUT_DEFINITIONS.find((item) => item.key === conflict.duplicateOf)?.fallback ?? ""))}</small>
                                    {:else if conflict.shell}
                                        <small class="shortcut-warning" data-testid={`shortcut-shell-${shortcut.key}`}>{app.t("settings.shortcutShellConflict", "Las shells también usan esta tecla para editar la línea (bash, zsh, PowerShell): dentro de la terminal ganará el atajo.")}</small>
                                    {/if}
                                {/if}
                            </label>
                        {/each}
                    </div>
                    <div class="heading">
                        <strong>{app.t("settings.manualAliases", "Alias manuales")}</strong>
                        <span>{app.t("settings.manualAliasesHint", "Uno por línea: nombre=comando. Admite comandos compuestos; Fish los convierte en functions y conserva $argv. Se aplican a pestañas nuevas.")}</span>
                    </div>
                    <label class="field wide alias-editor">
                        <textarea rows="6" spellcheck="false" placeholder={app.t("settings.aliasExample", "serve=npm run dev&#10;gs=git status")} bind:value={draft.manualAliasesText}></textarea>
                    </label>
                </section>
            {/if}

            {#if section === "system" || searchingSettings}
                {#if searchingSettings}<h3 class="settings-search-section" data-search-section>{app.t("settings.system", "Sistema")}</h3>{/if}
                <section>
                    {#if pathIntegration?.supported}
                        <div class="heading">
                            <strong>{app.t("settings.pathIntegration", "Invocar WTerminal desde el PATH")}</strong>
                            <span>{pathIntegration.note}</span>
                        </div>
                        <label class="check">
                            <input data-testid="settings-path-integration" type="checkbox" checked={pathIntegration.enabled} disabled={pathIntegrationBusy} onchange={togglePathIntegration} />
                            <span>
                                <strong>{pathIntegration.enabled
                                    ? app.t("settings.pathIntegrationEnabled", "Añadido como wterminal")
                                        .replace(/wterminal(?:\.exe|\.cmd)?/giu, pathCommandLabel(pathIntegration.command))
                                    : app.t("settings.pathIntegrationEnable", "Añadir WTerminal al PATH")}</strong>
                                <small>{pathIntegration.location ?? ""}</small>
                            </span>
                        </label>
                    {/if}
                    {#if desktopIntegration?.supported}
                        <!-- Linux: el equivalente de «Abrir con WTerminal» del
                             Explorador de Windows (17-11). -->
                        <label class="check">
                            <input type="checkbox" data-testid="settings-desktop-integration" checked={desktopIntegration.registered} onchange={toggleDesktopIntegration} />
                            <span>
                                <strong>{app.t("settings.desktopIntegration", "«Abrir con LTerminal» en el gestor de archivos")}</strong>
                                <small>{app.t("settings.desktopIntegrationHint", "Añade LTerminal a «Abrir con» de las carpetas (Nautilus, Dolphin, Thunar, Nemo). Solo para tu usuario: {path}").replace("{path}", desktopIntegration.path)}</small>
                            </span>
                        </label>
                    {/if}
                    {#if windowsIntegration?.supported}
                        <div class="heading">
                            <strong>{app.t("settings.windowsIntegration", "Integración de Windows")}</strong>
                            <span>{windowsIntegration.note}</span>
                        </div>
                        <label class="check">
                            <input type="checkbox" checked={windowsIntegration.contextMenuRegistered} onchange={toggleWindowsIntegration} />
                            <span><strong>{app.t("settings.windowsContext", "Menús «Abrir con WTerminal», App Paths y protocolo wterminal://")}</strong><small>{app.t("settings.windowsUserScope", "Se registra únicamente en HKCU para el usuario actual.")}</small></span>
                        </label>
                        <!-- 11-12: abrir desde otros programas, administrador, buscador, scripts y terminal predeterminada. -->
                        <WindowsIntegrationSettings status={windowsIntegration} {draft} onstatus={(next) => (windowsIntegration = next)} />
                        <div class="heading" data-testid="settings-admin">
                            <strong>{app.t("settings.admin", "Permisos de administrador")}</strong>
                            <span>{app.t("settings.adminHint", "WTerminal no necesita ser administrador. Las shells TrustedInstaller de NSudo sí: o se reinicia toda la app como administrador, o gsudo o el sudo de Windows piden el UAC solo para esa pestaña.")}</span>
                        </div>
                        <div class="field-hint" data-testid="settings-admin-status" data-launcher={windowsIntegration.nsudoLauncher}>{adminStatus}</div>
                        <label class="check">
                            <input type="checkbox" data-testid="settings-offer-gsudo" bind:checked={draft.offerGsudo} />
                            <span>
                                <strong>{app.t("settings.offerGsudo", "Ofrecer gsudo si hay NSudo y WTerminal no es administrador")}</strong>
                                <small>{app.t("settings.offerGsudoHint", "Sale un aviso abajo para instalar gsudo: con gsudo, cada pestaña de NSudo pide el UAC solo para ella. No sale si ya hay gsudo o el sudo de Windows en modo «En línea».")}</small>
                            </span>
                        </label>
                        {#if !windowsIntegration.elevated}
                            <div class="update-row">
                                <button data-testid="settings-restart-admin" type="button" class="secondary" disabled={adminRestarting} onclick={restartAsAdmin}>{app.t("settings.restartAsAdmin", "Reiniciar como administrador")}</button>
                                {#if !windowsIntegration.gsudoPath}
                                    <button data-testid="settings-install-gsudo" type="button" class="secondary" onclick={() => installShellAssist("gsudo")}>{app.t("settings.installGsudo", "Instalar gsudo")}</button>
                                {/if}
                            </div>
                        {:else}
                            <!-- Un proceso elevado no puede soltar sus permisos:
                                 se vuelve con otra copia sin elevar, solo si nada
                                 la volvería a elevar al abrirse. -->
                            <div class="update-row">
                                <button
                                    data-testid="settings-restart-unelevated"
                                    type="button"
                                    class={adminMode === "normal" ? "" : "secondary"}
                                    disabled={adminRestarting || adminMode !== "normal"}
                                    title={adminMode === "normal"
                                        ? app.t("settings.restartUnelevatedHint", "Esta copia es administrador: un programa no puede soltar sus permisos en marcha, así que se abre otra sin ellos y esta se cierra.")
                                        : app.t("settings.restartUnelevatedBlocked", "Para volver sin permisos, elige antes «Sin permisos de administrador».")}
                                    onclick={restartUnelevated}
                                >{app.t("settings.restartUnelevated", "Reiniciar sin permisos de administrador")}</button>
                            </div>
                        {/if}
                        <div class="admin-modes" role="radiogroup" data-testid="settings-admin-mode" data-mode={adminMode} aria-label={app.t("settings.adminMode", "Al abrir WTerminal")}>
                            <div class="field-hint">
                                <strong>{app.t("settings.adminMode", "Al abrir WTerminal")}</strong>
                                {app.t("settings.adminModeHint", "Las dos formas de abrirlo como administrador elevan toda la app; cambia quién pide el UAC y qué pasa si lo cancelas.")}
                            </div>
                            {#each [
                                { mode: "normal" as const, testId: "settings-admin-mode-normal", label: app.t("settings.adminModeNormal", "Sin permisos de administrador"), hint: app.t("settings.adminModeNormalHint", "De fábrica. Para NSudo bastan gsudo o el sudo de Windows, que piden el UAC solo para esa pestaña.") },
                                { mode: "relaunch" as const, testId: "settings-start-as-admin", label: app.t("settings.startAsAdmin", "Iniciar siempre como administrador (lo pide WTerminal)"), hint: app.t("settings.startAsAdminHint", "Pide el UAC al abrir WTerminal; si lo cancelas, se abre sin elevar. Todas las pestañas serán administrador y Windows no deja arrastrar archivos desde el Explorador a una ventana elevada.") },
                                { mode: "mark" as const, testId: "settings-run-as-admin-flag", label: app.t("settings.runAsAdminFlag", "Marcar WTerminal.exe como «ejecutar como administrador» (lo hace Windows)"), hint: app.t("settings.runAsAdminFlagHint", "Escudo en el icono: Windows pide el UAC antes de abrirlo y, si lo cancelas, no se abre. Solo esta copia del ejecutable y tu usuario.") },
                            ] as option (option.mode)}
                                <label class="check">
                                    <input
                                        data-testid={option.testId}
                                        type="radio"
                                        name="admin-mode"
                                        value={option.mode}
                                        checked={adminMode === option.mode}
                                        disabled={runAsAdminFlagBusy}
                                        onchange={(event) => {
                                            event.stopPropagation();
                                            void setAdminMode(option.mode);
                                        }}
                                    />
                                    <span><strong>{option.label}</strong><small>{option.hint}</small></span>
                                </label>
                            {/each}
                        </div>
                        <div class="field-hint" data-testid="settings-admin-tools">
                            NSudo: {windowsIntegration.nsudoAvailable
                                ? app.t("settings.nsudoDetected", "detectado en {path}").replace("{path}", windowsIntegration.nsudoPath ?? "")
                                : app.t("settings.nsudoMissing", "no instalado; puede instalarse desde Entorno y dependencias")}.
                            gsudo: {windowsIntegration.gsudoPath
                                ? app.t("settings.gsudoDetected", "detectado en {path}").replace("{path}", windowsIntegration.gsudoPath)
                                : app.t("settings.gsudoMissing", "no instalado (opcional)")}.
                            {app.t("settings.windowsSudo", "Sudo de Windows")}: {windowsSudoLabel(windowsIntegration.windowsSudo)}.
                        </div>
                    {/if}
                    <div class="heading">
                        <strong>{app.t("settings.profiles", "Perfiles portables")}</strong>
                        <span>{app.t("settings.profilesHint", "Genera un .sh o .ps1 que detecta la aplicación, la instala desde GitHub si falta y restaura configuración y plugins declarativos. No incluye sesiones, tokens, contraseñas, claves privadas ni binarios.")}</span>
                    </div>
                    {#if profiles}
                        <!-- Una sola carpeta para los perfiles (17-11): la que mira
                             la sugerencia y la que el desinstalador conserva. -->
                        <div class="field-hint" data-testid="settings-profiles-dir" data-count={profiles.profiles.length}>
                            {app.t("settings.profilesDir", "Carpeta de los perfiles: {dir}").replace("{dir}", profiles.dir)}
                            · {profiles.profiles.length === 0
                                ? app.t("settings.profilesNone", "todavía no hay ninguno")
                                : app.t("settings.profilesCount", "Guardados: {count}; el último, {name}")
                                      .replace("{count}", String(profiles.profiles.length))
                                      .replace("{name}", profiles.profiles[0].name)}
                        </div>
                    {/if}
                    <div class="update-row">
                        <button type="button" class="secondary" data-testid="settings-profile-save-now" onclick={saveProfileNow}>{app.t("settings.saveProfileNow", "Guardar perfil ahora")}</button>
                        <button type="button" class="secondary" onclick={exportProfile}>{app.t("settings.exportProfile", "Exportar perfil")}</button>
                        <button type="button" class="secondary" onclick={importProfile}>{app.t("settings.importProfile", "Importar perfil")}</button>
                        <button type="button" class="secondary" data-testid="settings-profiles-open" onclick={openProfilesFolder}>{app.t("settings.openProfilesFolder", "Abrir la carpeta")}</button>
                    </div>
                    <label class="check">
                        <input type="checkbox" data-testid="settings-offer-portable-profile" bind:checked={draft.offerPortableProfile} />
                        <span>
                            <strong>{app.t("settings.offerPortableProfile", "Sugerir guardar un perfil si no hay ninguno")}</strong>
                            <small>{app.t("settings.offerPortableProfileHint", "Si has cambiado ajustes y la carpeta de los perfiles está vacía, sale un aviso abajo para guardar uno.")}</small>
                        </span>
                    </label>
                    <label class="check">
                        <input type="checkbox" data-testid="settings-offer-profile-update" bind:checked={draft.offerProfileUpdate} />
                        <span>
                            <strong>{app.t("settings.offerProfileUpdate", "Ofrecer guardar en el perfil los ajustes que cambies")}</strong>
                            <small>{app.t("settings.offerProfileUpdateHint", "Al cerrar Ajustes con cambios, si ya tienes un perfil, un aviso ofrece guardarlos en él o en uno nuevo.")}</small>
                        </span>
                    </label>
                    <label class="check">
                        <input type="checkbox" data-testid="settings-profile-auto-save" bind:checked={draft.profileAutoSave} />
                        <span>
                            <strong>{app.t("settings.profileAutoSave", "Guardar mis ajustes en un perfil automático")}</strong>
                            <small>{app.t("settings.profileAutoSaveHint", "Cada vez que cambias un ajuste, se guarda solo en un perfil fijo de la carpeta de los perfiles: siempre hay una copia de tu configuración más reciente. Tus perfiles van aparte y el aviso de guardar solo cuenta los tuyos.")}</small>
                        </span>
                    </label>
                    <div class="heading">
                        <strong>{app.t("settings.plugins", "Plugins")}</strong>
                        <span>{app.t("settings.pluginsHint", "Extensiones declarativas validadas; no cargan código dentro de la aplicación.")}</span>
                    </div>
                    <div class="update-row">
                        <button type="button" class="secondary" onclick={installPlugin}>{app.t("settings.installPlugin", "Instalar plugin.json")}</button>
                    </div>
                    {#if plugins.length === 0}
                        <div class="field-hint">{app.t("settings.noPlugins", "No hay plugins instalados.")}</div>
                    {:else}
                        {#each plugins as plugin (plugin.id)}
                            <div class="check">
                                <input type="checkbox" checked={plugin.enabled} disabled={Boolean(plugin.error)} onchange={() => togglePlugin(plugin)} />
                                <span><strong>{plugin.name} {plugin.version}</strong><small>{plugin.error ?? plugin.description ?? `${plugin.technologyCount} tecnologías`}</small></span>
                                <button type="button" class="secondary" onclick={() => removePlugin(plugin)}>{app.t("settings.removePlugin", "Retirar")}</button>
                            </div>
                        {/each}
                    {/if}
                    <!-- Los avisos apagados con «No volver a mostrar» (17-11,
                         Romen). Sin casillas: cada aviso tiene la suya en su
                         sitio («ajustes duplicados»); aquí solo se listan los
                         apagados, con un enlace a su casilla, y se vuelven a
                         mostrar todos a la vez. -->
                    <!-- 22-11 (Romen: «¿por qué las tools no tienen ningún tipo de
                         apartado?»): el título va fuera de la tarjeta para que el
                         índice y el buscador lo vean como apartado. -->
                    <div class="heading">
                        <strong>{app.t("scripts.ltools.title", "Acciones de LTools")}</strong>
                        <span>{app.t("settings.ltoolsExperimentalHint", "Integración experimental. Desactivada por defecto; al activarla aparecerá en la Biblioteca y permitirá descubrir e instalar LTools.")}</span>
                    </div>
                    <div class="ltools-settings" data-testid="settings-ltools">
                        <label class="check ltools-toggle">
                            <input data-testid="settings-ltools-enabled" type="checkbox" bind:checked={draft.ltoolsEnabled} />
                            <span><strong>{app.t("settings.ltoolsEnabled", "Habilitar LTools experimental")}</strong><small>{app.t("settings.ltoolsEnabledHint", "Muestra las acciones, el selector y la instalación de LTools en la Biblioteca.")}</small></span>
                        </label>
                        {#if draft.ltoolsEnabled}
                            <button type="button" class="secondary" data-testid="settings-ltools-configure" disabled={saving} onclick={() => void openLToolsConfiguration()}>
                                {app.t("scripts.ltools.configure", "Configurar…")}
                            </button>
                        {/if}
                    </div>
                </section>
            {/if}

            {#if section === "programs"}
                <ProgramsSettings />
            {/if}

            {#if section === "about"}
                <section>
                    <div class="about-card">
                        <div class="about-logo">&gt;_</div>
                        <div>
                            <strong>{app.appInfo?.name ?? "Terminal"}</strong>
                            <span
                                >{[version, platform]
                                    .filter(Boolean)
                                    .join(" · ")}</span
                            >
                        </div>
                    </div>

                    <div class="heading">
                        <strong
                            >{app.t("settings.update", "Actualización")}</strong
                        >
                        <span>
                            {#if updating}
                                {app.t(
                                    "update.checking",
                                    "Consultando la última versión…",
                                )}
                            {:else if update?.error}
                                {update.error}
                            {:else if update?.available}
                                {app
                                    .t(
                                        "update.available",
                                        "Hay una versión más reciente: {version}.",
                                    )
                                    .replace(
                                        "{version}",
                                        update.latestVersion ?? "",
                                    )}
                            {:else if update}
                                {app
                                    .t(
                                        "update.upToDate",
                                        "{app} está en la versión más reciente.",
                                    )
                                    .replace(
                                        "{app}",
                                        app.appInfo?.name ?? "La terminal",
                                    )}
                            {/if}
                        </span>
                    </div>
                    <div class="update-row">
                        <button
                            type="button"
                            class="secondary"
                            disabled={updating}
                            onclick={checkUpdate}
                        >
                            {app.t("update.check", "Buscar actualizaciones")}
                        </button>
                        <!-- El botón de aplicar solo aparece cuando de verdad
                             hay algo que aplicar y esta copia puede hacerlo: una
                             build de desarrollo no se actualiza sobre sí misma. -->
                        {#if update?.available && update.canSelfUpdate}
                            <button
                                type="button"
                                class="primary"
                                disabled={updating}
                                onclick={installUpdate}
                            >
                                {app.t(
                                    "update.install",
                                    "Actualizar y reiniciar",
                                )}
                            </button>
                        {/if}
                    </div>
                    {#if update?.available && update.installPath}
                        {#if updating && updateProgress}
                            <div class="field-hint" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow={updateProgress.percent}>
                                {updateProgress.stage === "download"
                                    ? app.t("update.downloading", "Descargando: {percent}% ({current} MiB{total})")
                                        .replace("{percent}", String(updateProgress.percent ?? "…"))
                                        .replace("{current}", String(Math.round(updateProgress.bytes / 1048576)))
                                        .replace("{total}", updateProgress.total ? ` / ${Math.round(updateProgress.total / 1048576)} MiB` : "")
                                    : updateProgress.stage === "extract"
                                        ? app.t("update.preparing", "Preparando los archivos…")
                                        : app.t("update.downloaded", "Descarga completada.")}
                            </div>
                        {/if}
                        <div class="field-hint">
                            {app
                                .t("update.into", "Se instalará en {path}")
                                .replace("{path}", update.installPath)}
                        </div>
                    {/if}

                    <div class="heading">
                        <strong>{app.t("settings.primaryDeveloper", "Desarrollador principal")}</strong>
                        <span
                            >{app.t(
                                "settings.developersHint",
                                "Créditos definidos en el catálogo de distribución.",
                            )}</span
                        >
                    </div>
                    <div class="developers">
                        {#if primaryDeveloper}
                            <button
                                type="button"
                                class="developer"
                                title={app
                                    .t("settings.openProfile", "Abrir {url}")
                                    .replace(
                                        "{url}",
                                        `https://github.com/${primaryDeveloper}`,
                                    )}
                                onclick={() => api.openInGithub(primaryDeveloper)}
                            >
                                    @{primaryDeveloper} · {app.t("settings.primaryDeveloper", "Desarrollador principal")}
                            </button>
                        {:else}
                            <span class="field-hint">
                                {app.t(
                                    "settings.developersPending",
                                    "Pendiente de completar.",
                                )}
                            </span>
                        {/if}
                    </div>
                    {#if (app.appInfo?.collaborators ?? []).length}
                        <div class="heading">
                            <strong>{app.t("settings.collaborators", "Colaboradores")}</strong>
                            <span>{app.t("settings.collaboratorsHint", "Personas que colaboran específicamente con esta distribución.")}</span>
                        </div>
                        <div class="developers">
                            {#each app.appInfo?.collaborators ?? [] as collaborator (collaborator.login)}
                                <button
                                    type="button"
                                    class="developer"
                                    title={app.t("settings.openProfile", "Abrir {url}").replace("{url}", `https://github.com/${collaborator.login}`)}
                                    onclick={() => api.openInGithub(collaborator.login)}
                                >
                                    @{collaborator.login} · {collaborator.role}
                                </button>
                            {/each}
                        </div>
                    {/if}

                    <div class="heading">
                        <strong
                            >{app.t(
                                "settings.localConfig",
                                "Configuración local",
                            )}</strong
                        >
                    </div>
                    <div class="path" title={app.appInfo?.settingsPath ?? ""}>
                        {app.t("settings.file", "Archivo")}: {app.appInfo
                            ?.settingsPath ?? ""}
                    </div>
                </section>
            {/if}
        </form>
    {/if}
</Panel>

{#if resetDialogOpen}
    <SettingsResetDialog
        busy={saving}
        onCancel={() => { resetDialogOpen = false; }}
        onConfirm={(keys, groups) => void reset(keys, groups)}
    />
{/if}

<style>
    .ui-scale-value {
        display: inline-flex;
        align-items: center;
        gap: 6px;
    }

    .ui-scale-value input {
        width: 7ch;
    }

    .settings-search {
        display: flex;
        gap: 8px;
        align-items: center;
        padding: 6px var(--space-min, 6px) 2px;
    }
    .settings-search input {
        flex: 1 1 auto;
        min-width: 0;
        padding: 5px 8px;
        border: 1px solid var(--border);
        border-radius: 5px;
        background: var(--surface-alt);
        color: var(--text);
        font: inherit;
        font-size: 12px;
    }
    .settings-search small {
        flex: none;
        color: var(--muted);
        font-size: 11px;
    }
    .settings-index {
        display: flex;
        flex-wrap: wrap;
        gap: 4px;
        padding: 4px var(--space-min, 6px) var(--space-min, 6px);
    }
    .settings-index button {
        padding: 2px 8px;
        border: 1px solid var(--border);
        border-radius: 999px;
        background: transparent;
        color: var(--muted);
        font: inherit;
        font-size: 11px;
        cursor: pointer;
    }
    .settings-index button:hover {
        border-color: var(--accent);
        color: var(--text);
    }
    .settings-search-section {
        margin: 14px 0 2px;
        color: var(--accent);
        font-size: 12px;
        letter-spacing: 0.04em;
        text-transform: uppercase;
    }
    :global(.settings-form .search-hidden) {
        display: none !important;
    }
    .banner-image-settings {
        display: flex;
        gap: 12px;
        align-items: flex-start;
        padding: 2px 0 8px 28px;
    }
    .banner-image-preview {
        width: 64px;
        height: 64px;
        flex: none;
        object-fit: contain;
        border: 1px solid var(--border);
        border-radius: 6px;
        background: var(--surface-alt);
    }
    .banner-image-controls {
        display: flex;
        flex-direction: column;
        gap: 6px;
        min-width: 0;
    }
    .banner-image-path input {
        width: min(42em, 100%);
    }
    .banner-image-error {
        color: var(--danger);
    }
    .banner-image-apply {
        display: flex;
        flex-wrap: wrap;
        gap: 8px 12px;
        align-items: center;
        padding: 0 0 8px 28px;
        color: var(--muted);
    }
    .banner-image-columns input {
        width: 6em;
    }
    /* Las pestañas viven en la cabecera fija del panel; ya no forman parte del
       contenido desplazable y no pueden dejar pasar controles por detrás. */
    /* Las pestañas se compactan por el ancho real del panel. En una ventana
       estrecha se muestran en dos o una columna y el texto puede partirse sin
       invadir la pestaña vecina ni provocar scroll horizontal. */
    /* Ninguna columna baja de su palabra más larga: con `minmax(0, 1fr)` y
       `overflow-wrap: anywhere`, al 150 % o más «Comportamiento» se partía en
       «Comportamien» / «to» aunque a las otras pestañas les sobrara sitio.
       `break-word` solo parte una palabra que no cabe ni sola en su fila. */
    .tabs {
        display: grid;
        grid-template-columns: repeat(4, minmax(min-content, 1fr));
        gap: 4px;
        padding: 7px var(--space-min, 6px);
        border-bottom: 1px solid var(--border);
        background: var(--surface);
    }

    .tabs button {
        min-width: 0;
        padding: 7px 5px;
        line-height: 1.15;
        overflow-wrap: break-word;
        white-space: normal;
        border: 1px solid transparent;
        border-radius: 4px;
        background: transparent;
        color: var(--muted);
        font: inherit;
        font-size: 10px;
        cursor: pointer;
    }

    @container (max-width: 480px) {
        .tabs {
            grid-template-columns: repeat(2, minmax(min-content, 1fr));
        }
    }

    @container (max-width: 300px) {
        .tabs {
            grid-template-columns: minmax(0, 1fr);
        }
    }

    .tabs button:hover {
        border-color: var(--border);
        color: var(--text);
    }

    .tabs button.active {
        border-color: var(--accent);
        background: var(--accent-soft);
        box-shadow: inset 0 -3px 0 var(--accent);
        color: var(--text);
        font-weight: 700;
    }

    section {
        display: flex;
        flex-direction: column;
        gap: 9px;
        padding: 13px 4px 4px;
    }

    .heading {
        display: flex;
        flex-direction: column;
        gap: 2px;
    }

    .heading strong {
        font-size: 12px;
    }

    .heading span {
        color: var(--muted);
        font-size: 10px;
    }

    /* Un grupo de ajustes dentro de un apartado (pestañas ocupadas, 26-11). */
    .settings-subgroup {
        display: flex;
        flex-direction: column;
        gap: 8px;
        margin: 4px 0;
        padding: 10px 0 4px;
        border-top: 1px solid var(--border);
    }

    .subgroup-title {
        font-size: 12px;
    }

    .subgroup-hint {
        color: var(--muted);
        font-size: 10px;
    }

    /* Las columnas salen del ancho REAL del panel, no de un numero fijo: con
       trece temas y el panel estrechado, tres columnas dejaban los nombres en
       una letra por linea. */
    .themes {
        display: grid;
        grid-template-columns: repeat(auto-fit, minmax(120px, 1fr));
        gap: 6px;
    }

    .theme-card {
        display: flex;
        min-width: 0;
        flex-direction: column;
        gap: 5px;
        padding: 8px;
        border: 1px solid var(--border);
        border-radius: 7px;
        background: var(--surface-alt);
        color: var(--text);
        font-size: 11px;
        cursor: pointer;
    }

    .theme-card:hover,
    .theme-card.selected {
        border-color: var(--accent);
    }

    .theme-card.selected {
        background: var(--accent-soft);
    }

    /* El radio existe para el teclado y los lectores de pantalla; lo que se ve
       es la tarjeta entera, que es un área de clic mucho mayor. */
    .theme-card input {
        position: absolute;
        opacity: 0;
        pointer-events: none;
    }

    .theme-card .swatch {
        height: 18px;
        border-radius: 4px;
    }

    .theme-card strong {
        overflow: hidden;
        font-size: 11px;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .theme-card.custom {
        position: relative;
    }

    .theme-card .theme-delete {
        position: absolute;
        top: 3px;
        right: 3px;
        width: 18px;
        height: 18px;
        padding: 0;
        border: none;
        border-radius: 4px;
        background: transparent;
        color: var(--muted);
        font-size: 13px;
        line-height: 1;
        cursor: pointer;
    }

    .theme-card .theme-delete:hover,
    .theme-card .theme-delete:focus-visible {
        background: var(--surface-hover);
        color: var(--text);
    }

    .store-category {
        margin-top: 8px;
        padding-top: 6px;
        border-top: 1px solid var(--border);
    }

    .store-category > span {
        display: flex;
        flex-direction: column;
        gap: 2px;
    }

    .store-category small {
        color: var(--muted);
    }

    .store-row.inactive {
        opacity: 0.6;
    }

    .shell-assist-style {
        display: flex;
        flex-direction: column;
        gap: 6px;
        margin-top: 6px;
    }

    .assist-color {
        display: flex;
        align-items: center;
        gap: 8px;
    }

    .assist-color input[type="color"] {
        width: 48px;
        height: 24px;
        padding: 0;
    }

    .custom-theme-save {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: 6px;
    }

    .custom-theme-save input {
        flex: 1 1 180px;
        min-width: 0;
    }

    .custom-theme-save small {
        flex-basis: 100%;
        color: var(--muted);
    }

    .ansi-grid {
        display: grid;
        grid-template-columns: repeat(8, minmax(0, 1fr));
        gap: 6px;
    }

    .ansi-color {
        display: flex;
        min-width: 0;
        flex-direction: column;
        align-items: center;
        gap: 2px;
    }

    .ansi-color input {
        width: 100%;
        height: 24px;
        padding: 0;
    }

    .ansi-color small {
        overflow: hidden;
        max-width: 100%;
        color: var(--muted);
        font-size: 9px;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .ansi-preview {
        letter-spacing: 2px;
    }

    .preview {
        padding: 8px 10px;
        border: 1px solid var(--border);
        border-radius: 6px;
        font-family: var(--terminal-font);
        font-size: 12px;
    }

    .grid {
        display: grid;
        grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
        gap: 12px;
    }

    .field {
        display: flex;
        min-width: 0;
        flex-direction: column;
        gap: 5px;
        color: var(--muted);
        font-size: 10px;
    }

    .field.span-2 {
        grid-column: span 2;
    }

    /* Con el panel estrecho la rejilla ya solo tiene una columna, y pedir dos
       dejaria el campo desbordando por la derecha. */
    @container (max-width: 340px) {
        .field.span-2 {
            grid-column: span 1;
        }
    }

    .field.wide {
        width: 100%;
        max-width: none;
    }

    .alias-editor textarea {
        box-sizing: border-box;
        width: 100%;
        min-height: 112px;
        resize: vertical;
        padding: 10px 12px;
        border: 1px solid var(--border);
        border-radius: 6px;
        background: var(--surface-alt);
        color: var(--text);
        font: 11px/1.55 var(--terminal-font);
    }

    .alias-editor textarea:focus,
    .environment-controls input:focus,
    .environment-controls select:focus {
        border-color: var(--accent);
        outline: none;
        box-shadow: 0 0 0 2px var(--accent-soft);
    }

    .environment-controls {
        display: grid;
        grid-template-columns: minmax(160px, 1fr) minmax(140px, .65fr) auto auto;
        gap: 6px;
    }

    .environment-controls input,
    .environment-controls select {
        min-width: 0;
        padding: 7px 9px;
        border: 1px solid var(--border);
        border-radius: 6px;
        background: var(--surface-alt);
        color: var(--text);
        font: inherit;
    }

    .environment-toggles {
        display: grid;
        grid-template-columns: repeat(auto-fit, minmax(190px, 1fr));
        gap: 3px 12px;
        max-height: 220px;
        overflow: auto;
        padding: 8px;
        border: 1px solid var(--border);
        border-radius: 6px;
        background: var(--surface-alt);
    }

    @container (max-width: 580px) {
        .environment-controls { grid-template-columns: 1fr 1fr; }
    }

    .field :global(input),
    .field :global(select) {
        min-height: 32px;
        padding: 6px 8px;
        border: 1px solid var(--border);
        border-radius: 6px;
        background: var(--surface-alt);
        color: var(--text);
        font: inherit;
        font-size: 11px;
        transition: border-color 120ms ease, box-shadow 120ms ease;
    }

    .field :global(select) {
        padding-right: 28px;
    }

    .field :global(input:focus),
    .field :global(select:focus) {
        border-color: var(--accent);
        outline: none;
        box-shadow: 0 0 0 2px var(--accent-soft);
    }

    .field :global(input[type="color"]) {
        height: 32px;
        padding: 3px;
    }

    .field-hint {
        color: var(--muted);
        font-size: 10px;
    }

    .check {
        display: flex;
        align-items: flex-start;
        gap: 8px;
        cursor: pointer;
    }

    /* La casilla a la que lleva un aviso apagado de «Avisos», resaltada un
       momento (la clase la pone `goToNotice`). */
    .settings-form :global(.notice-target) {
        outline: 1px solid var(--accent);
        outline-offset: 3px;
        border-radius: 4px;
        background: var(--accent-soft);
        transition: background 0.3s ease;
    }

    /* Las claves de IA guardadas, bajo su casilla: solo el nombre de la
       variable y un botón para borrarla. */
    .saved-ai-keys {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: 6px 12px;
        margin: -2px 0 4px 26px;
    }

    .saved-ai-key {
        display: inline-flex;
        align-items: center;
        gap: 6px;
    }

    .check span {
        display: flex;
        flex-direction: column;
    }

    .check strong {
        font-size: 11px;
    }

    .check small {
        color: var(--muted);
        font-size: 10px;
    }

    .about-card {
        display: flex;
        align-items: center;
        gap: 10px;
        padding: 10px;
        border: 1px solid var(--border);
        border-radius: 7px;
        background: var(--surface-alt);
    }

    .about-logo {
        padding: 6px 10px;
        border-radius: 6px;
        background: var(--accent-soft);
        color: var(--accent);
        font-family: var(--terminal-font);
        font-size: 16px;
    }

    .about-card div:last-child {
        display: flex;
        flex-direction: column;
    }

    .about-card span {
        color: var(--muted);
        font-size: 10px;
    }

    /* Limpieza de lo regenerable (24-11). */
    .regenerable {
        display: grid;
        gap: 6px;
        margin-top: 14px;
    }

    .regenerable .check .store-size {
        margin-left: auto;
    }

    .update-row {
        display: flex;
        flex-wrap: wrap;
        gap: 8px;
    }

    /* Las tres formas de abrir WTerminal, una debajo de otra. */
    .admin-modes {
        display: grid;
        gap: 4px;
    }

    .shortcut-control {
        display: flex;
        align-items: center;
        gap: 4px;
    }

    /* Un atajo que choca con la shell o con otro atajo: se avisa, no se
       impide. */
    .shortcut-warning {
        color: var(--warning, #f5a524);
        font-size: 11px;
    }

    .shortcut-control :global(input) {
        flex: 1 1 auto;
        min-width: 0;
    }

    .shortcut-clear {
        flex: 0 0 auto;
        min-width: 32px;
        min-height: 32px;
        padding: 4px 8px;
    }

    .update-row button {
        padding: 5px 14px;
        border: 1px solid var(--border);
        border-radius: 4px;
        background: var(--surface-alt);
        color: var(--text);
        font: inherit;
        font-size: 11px;
        cursor: pointer;
    }

    .update-row button.primary {
        border-color: var(--accent);
        background: var(--accent-soft);
        font-weight: 600;
    }

    .update-row button:hover:not(:disabled) {
        background: var(--surface-hover);
    }

    .update-row button:disabled {
        opacity: 0.6;
        cursor: default;
    }

    .update-row button.danger {
        border-color: var(--danger);
        color: var(--danger);
        font-weight: 600;
    }

    .store-list {
        display: flex;
        flex-direction: column;
        border: 1px solid var(--border);
        border-radius: 6px;
        overflow: hidden;
        font-size: 11px;
    }

    .store-caption,
    .store-row {
        display: grid;
        grid-template-columns: minmax(70px, 1fr) minmax(0, 1.6fr) minmax(0, 1fr) auto;
        align-items: center;
        gap: 8px;
        padding: 4px 8px;
    }

    .store-caption {
        display: flex;
        justify-content: space-between;
        background: var(--surface-alt);
        color: var(--muted);
        font-size: 10px;
    }

    .store-row + .store-row {
        border-top: 1px solid var(--border);
    }

    .store-row code,
    .store-row small {
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
        color: var(--muted);
        font-size: 10px;
    }

    .store-row.external {
        grid-template-columns: minmax(0, 1fr) auto;
    }

    .store-size {
        font-variant-numeric: tabular-nums;
        text-align: right;
    }

    .store-link {
        overflow: hidden;
        padding: 0;
        border: 0;
        background: none;
        color: var(--text);
        font: inherit;
        text-align: left;
        text-overflow: ellipsis;
        white-space: nowrap;
        cursor: pointer;
    }

    .safety-dot {
        display: inline-block;
        flex: 0 0 auto;
        width: 7px;
        height: 7px;
        margin-right: 6px;
        border-radius: 50%;
        vertical-align: middle;
        background: var(--muted);
    }

    .safety-dot.safe,
    .safety-dot.regenerates,
    .storage-safety.safe span,
    .storage-safety.regenerates span {
        background: var(--success);
    }

    .safety-dot.caution,
    .storage-safety.caution span {
        background: var(--warning);
    }

    .safety-dot.keep,
    .storage-safety.keep span {
        background: var(--danger);
    }

    .store-row:focus-visible {
        outline: 2px solid var(--accent);
        outline-offset: -2px;
    }

    /* Coordenadas de la ventana: `container-type` del panel no crea bloque
       contenedor para un elemento fijo, así que `placeFloatingTip` calcula
       sobre los rectángulos medidos y `fitFloatingTip` la mete en el panel. */
    .storage-tip {
        position: fixed;
        z-index: 60;
        display: flex;
        flex-direction: column;
        gap: 5px;
        padding: 9px 10px;
        border: 1px solid var(--border);
        border-radius: 6px;
        background: var(--surface);
        box-shadow: 0 8px 24px rgba(0, 0, 0, 0.45);
        font-size: 11px;
        pointer-events: none;
    }

    .storage-tip.above {
        transform: translateY(-100%);
    }

    .storage-tip code {
        overflow-wrap: anywhere;
        color: var(--muted);
        font-size: 10px;
    }

    .storage-tip p {
        margin: 0;
        line-height: 1.4;
    }

    .storage-tip p span {
        display: inline-block;
        margin-right: 6px;
        padding: 0 6px;
        border-radius: 8px;
        background: var(--surface-alt);
        color: var(--text);
        font-size: 10px;
        font-weight: 700;
    }

    .storage-tip .storage-safety span {
        color: var(--app-bg);
    }

    .store-link:hover {
        color: var(--accent);
        text-decoration: underline;
    }

    .developers {
        display: flex;
        flex-wrap: wrap;
        gap: 6px;
    }

    .developer {
        max-width: 100%;
        overflow: hidden;
        padding: 4px 9px;
        text-overflow: ellipsis;
        white-space: nowrap;
        border: 1px solid var(--border);
        border-radius: 12px;
        background: var(--surface-alt);
        color: var(--text);
        font: inherit;
        font-size: 10px;
        cursor: pointer;
    }

    .developer:hover {
        border-color: var(--accent);
    }

    .path {
        overflow: hidden;
        color: var(--muted);
        font-family: var(--terminal-font);
        font-size: 10px;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .shell-assist-settings {
        display: flex;
        flex-direction: column;
        gap: 8px;
        margin-left: 22px;
        padding: 9px;
        border: 1px solid var(--border);
        border-radius: 6px;
        background: var(--surface-alt);
    }

    .shell-assist-row {
        display: flex;
        flex-direction: column;
        gap: 4px;
    }

    .shell-assist-status {
        display: flex;
        flex-direction: column;
        gap: 3px;
        margin: 0 0 0 22px;
        padding: 0;
        list-style: none;
        font-size: 10px;
    }

    .shell-assist-status li {
        display: flex;
        align-items: center;
        gap: 8px;
        min-height: 22px;
    }

    .shell-assist-name {
        flex: 1 1 auto;
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .shell-assist-state {
        color: var(--muted);
    }

    .shell-assist-state.installed {
        color: var(--success, #4caf50);
    }

    .shell-assist-state.missing {
        color: var(--warning, #e0a030);
    }

    .shell-assist-status button {
        flex: 0 0 auto;
        padding: 2px 8px;
        font-size: 10px;
    }

    .shell-assist-actions {
        display: flex;
        justify-content: flex-end;
    }

    .banner-settings {
        display: flex;
        flex-direction: column;
        gap: 8px;
        margin-top: 8px;
        padding: 9px;
        border: 1px solid var(--border);
        border-radius: 6px;
        background: var(--surface-alt);
    }

    .ltools-settings {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 10px;
        margin-top: 4px;
        padding: 9px;
        border: 1px solid var(--border);
        border-radius: 6px;
        background: var(--surface-alt);
    }

    .ltools-settings button {
        flex: 0 0 auto;
        padding: 5px 10px;
        border: 1px solid var(--border);
        border-radius: 4px;
        background: var(--surface);
        color: var(--text);
        font: inherit;
        font-size: 10px;
        cursor: pointer;
    }

    .ltools-settings button:hover {
        border-color: var(--accent);
        background: var(--surface-hover);
    }

    @container (max-width: 420px) {
        .ltools-settings {
            align-items: stretch;
            flex-direction: column;
        }
    }

    .banner-presets {
        display: flex;
        flex-wrap: wrap;
        gap: 6px;
    }

    .banner-presets button {
        padding: 5px 10px;
        border: 1px solid var(--border);
        border-radius: 4px;
        background: var(--surface);
        color: var(--text);
        font: inherit;
        font-size: 10px;
        cursor: pointer;
    }

    .banner-presets button:hover {
        border-color: var(--accent);
        background: var(--surface-hover);
    }

    .banner-items {
        display: grid;
        grid-template-columns: repeat(auto-fit, minmax(170px, 1fr));
        gap: 4px 8px;
    }

    .banner-item {
        min-width: 0;
        margin: 0;
        padding: 4px 0;
    }

    /* El pie va en el del panel, fuera del scroll (`Panel.svelte`): ya no es
       sticky ni tapa la franja inferior de la lista. */
    .footer {
        display: flex;
        flex: 1 1 auto;
        align-items: center;
        justify-content: flex-end;
        gap: 8px;
        min-width: 0;
    }

    /* Un control al que se llega con Tab no queda pegado al borde de abajo. */
    .settings-form :global(section *) {
        scroll-margin-bottom: 12px;
    }

    /* Al saltar a un apartado desde el índice, su título queda con aire por
       encima en vez de pegado (o medio cortado) contra el borde del scroll. */
    .settings-form :global(section > .heading) {
        scroll-margin-top: calc(var(--space-min, 6px) * 2);
    }

    .footer button {
        padding: 5px 14px;
        border: 1px solid var(--border);
        border-radius: 4px;
        font: inherit;
        font-size: 11px;
        cursor: pointer;
    }

    .footer .secondary {
        background: var(--surface-alt);
        color: var(--text);
    }

    .footer button:hover:not(:disabled) {
        background: var(--surface-hover);
    }

    .footer button:disabled {
        opacity: 0.6;
        cursor: default;
    }

    .loading {
        padding: 14px 8px;
        color: var(--muted);
    }
</style>
