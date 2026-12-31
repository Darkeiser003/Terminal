// Los textos del instalador NSIS salen del catálogo de idiomas de la app
// (src-tauri/locales): `node scripts/installer-strings.mjs` escribe
// src-tauri/windows/installer/strings.nsh, y verify-i18n comprueba que está al día.
// Y con ellos los ajustes de la página de componentes (settings.nsh): cada
// casilla sale con el valor de fábrica de default_settings.toml.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
export const INSTALLER_STRINGS_FILE = path.join(root, 'src-tauri/windows/installer/strings.nsh');
export const INSTALLER_SETTINGS_FILE = path.join(root, 'src-tauri/windows/installer/settings.nsh');

/** Los ajustes que ofrece el instalador: pestaña de Ajustes (clave de su
 *  nombre) → casillas de sí o no y desplegables (`CHOICES`). */
const SETTINGS = {
    'settings.personalization': `language themeId themeRecolorAll themeHighContrast terminalContrast systemContrast screenReader uiDensity uiFontFamily showTabBar
        showEnvironmentSelector showRefreshButton showLanguageButton showAgentChatButton showDependenciesPanel showProjectsPanel
        showScriptsPanel showExplorerPanel exclusiveAccordionGroups autoOpenFirstGroup terminalOnlyMode showTerminalOnlyGuide
        terminalRightClick`,
    'settings.terminal': `terminalFontFamily terminalFontWeight terminalCursorStyle terminalCursorBlink copyOnSelect
        pasteWarning pasteWarningHeld closeWarning restoreTabs terminalCommandMarks terminalLinks terminalLinksConfirm pythonReplVisibleWidth keepActionCommandLine actionCommandsAtOnce
        suggestMissingTools busyTabRename busyTabColor commandDoneNotice commandDoneOtherTab busyTabGroup busyTabUngroup
        shellAssist offerShellAssist shellAssistCmd shellAssistPowershell shellAssistBash shellAssistZsh
        shellAssistSuggestionItalic shellAssistSyntax shellAssistListView showSystemBanner bannerImage clearReprintBanner`,
    'settings.aiTab': `aiKeyOffer agentChat agentChatRemember agentChatHistory agentChatRestore agentChatNativeSessions
        agentChatShowResumed agentChatForgetNative agentChatAutoTitle agentChatCleanup agentChatAdvisor agentChatAdvisorSend
        agentChatPinHelp agentChatCanEdit agentChatAllowBypass agentChatGuide agentTabGuide agentGuideLanguage agentControl`,
    'settings.environmentsTab': `autoStartDocker probeLowPriority autoDetectAfterInstall checkWslVirtualization
        applyProgramDefaults`,
    'store.title': `toolchainStoreEnabled toolchainStoreDownloads toolchainStoreAiModels toolchainStoreTools
        toolchainStoreReplHistory toolchainStoreToolchains toolchainStorePrograms toolchainStoreProjects toolchainStoreConfig
        toolchainStorePlugins regenerableAutoClean regenerableCleanCaches regenerableCleanDownloads regenerableCleanDetection
        regenerableCleanLogs`,
    'settings.application': `startMaximized showFirstSteps lowPowerMode lowPowerSuggest suggestRepositoryImport
        githubSessionMode checkUpdatesOnStartup checkProjectUpdatesOnStartup checkPackageUpdatesOnStartup updateReinstall`,
    'settings.integration': `externalControl externalOpenTarget handoffBanner offerGsudo webview2Missing ltoolsEnabled`,
    'settings.profilesTab': `offerPortableProfile offerProfileUpdate profileAutoSave`,
};

/** Los de sí o no que no se ofrecen, y por qué. */
const NOT_OFFERED = {
    startAsAdmin: 'En Ajustes va con el modo de administrador, que también toca el registro',
};

/** Nombre de un ajuste cuando no es `settings.<ajuste>`. */
const LABELS = {
    autoOpenFirstGroup: 'settings.autoOpenFirst',
    autoStartDocker: 'settings.autoDocker',
    exclusiveAccordionGroups: 'settings.exclusiveGroups',
    handoffBanner: 'settings.defaultTerminalBanner',
    language: 'settings.language',
    regenerableCleanCaches: 'settings.regenerableCaches',
    regenerableCleanDetection: 'settings.regenerableDetection',
    regenerableCleanDownloads: 'settings.regenerableDownloads',
    regenerableCleanLogs: 'settings.regenerableLogs',
    shellAssistListView: 'settings.assistListView',
    shellAssistSuggestionItalic: 'settings.assistItalic',
    shellAssistSyntax: 'settings.assistSyntax',
    showDependenciesPanel: 'toolbar.deps',
    showExplorerPanel: 'toolbar.explorer',
    showProjectsPanel: 'toolbar.projects',
    showScriptsPanel: 'toolbar.scripts',
    showSystemBanner: 'settings.showBanner',
    showTerminalOnlyGuide: 'settings.terminalOnlyGuide',
    terminalCursorBlink: 'settings.cursorBlink',
    terminalCursorStyle: 'settings.cursor',
    terminalFontFamily: 'settings.font',
    terminalFontWeight: 'settings.fontWeight',
    themeId: 'settings.theme',
    toolchainStoreAiModels: 'settings.storeCategoryAiModels',
    toolchainStoreConfig: 'settings.storeCategoryConfig',
    toolchainStoreDownloads: 'settings.storeCategoryDownloads',
    toolchainStoreEnabled: 'settings.toolchainStoreEnable',
    toolchainStorePlugins: 'settings.storeCategoryPlugins',
    toolchainStorePrograms: 'settings.storeCategoryPrograms',
    toolchainStoreProjects: 'settings.storeCategoryProjects',
    toolchainStoreReplHistory: 'settings.storeCategoryReplHistory',
    toolchainStoreToolchains: 'settings.storeCategoryToolchains',
    toolchainStoreTools: 'settings.storeCategoryTools',
    uiDensity: 'settings.density',
};

/** Nombres que son iguales en todos los idiomas. */
const PLAIN_LABELS = {
    shellAssistCmd: 'cmd · Clink',
    shellAssistPowershell: 'PowerShell · PSReadLine',
    shellAssistBash: 'bash · ble.sh (WSL)',
    shellAssistZsh: 'zsh (WSL)',
};

/** Desplegables: valor → clave de la app o, con `=` delante, el texto tal cual. */
const CHOICES = {
    language: {
        auto: 'settings.languageAuto', en: '=English', es: '=Español', fr: '=Français', de: '=Deutsch', it: '=Italiano',
        pt: '=Português', ru: '=Русский', zh: '=中文', ja: '=日本語', ko: '=한국어', uk: '=Українська', pl: '=Polski',
        ro: '=Română', ar: '=العربية', hi: '=हिन्दी',
    },
    themeId: {
        silver: 'theme.silver', slate: 'theme.slate', winslim: 'theme.techCyan', ocean: 'theme.ocean', nordic: 'theme.nordic',
        teal: 'theme.turquoise', mint: 'theme.mint', forest: 'theme.forest', matrix: 'theme.greenPhosphor', amber: 'theme.amber',
        gold: 'theme.gold', crimson: 'theme.crimson', ruby: 'theme.ruby', violet: 'theme.violet', plum: 'theme.plum',
    },
    terminalContrast: {
        off: 'settings.terminalContrastOff', aa: 'settings.terminalContrastAa', aaa: 'settings.terminalContrastAaa',
    },
    screenReader: { auto: 'settings.screenReaderAuto', on: 'settings.screenReaderOn', off: 'settings.screenReaderOff' },
    uiDensity: { comfortable: 'settings.densityComfortable', compact: 'settings.densityCompact' },
    uiFontFamily: { terminal: 'settings.uiFontFamilyTerminal', system: 'settings.uiFontFamilySystem' },
    terminalRightClick: {
        menu: 'settings.terminalRightClickMenu', paste: 'settings.terminalRightClickPaste',
        copyPaste: 'settings.terminalRightClickCopyPaste',
    },
    terminalFontFamily: {
        'ubuntu-mono': '=Ubuntu Mono', 'system-mono': '=Cascadia / Consolas', jetbrains: '=JetBrains Mono', fira: '=Fira Code',
        hack: '=Hack', 'source-code-pro': '=Source Code Pro', 'ibm-plex-mono': '=IBM Plex Mono', iosevka: '=Iosevka',
        'victor-mono': '=Victor Mono', inconsolata: '=Inconsolata', monaspace: '=Monaspace Neon',
    },
    terminalFontWeight: {
        light: 'settings.fontWeightLight', normal: 'settings.fontWeightNormal', medium: 'settings.fontWeightMedium',
        semibold: 'settings.fontWeightSemibold', bold: 'settings.fontWeightBold',
    },
    terminalCursorStyle: {
        block: 'settings.cursorBlock', bar: 'settings.cursorBar', underline: 'settings.cursorUnderline',
        beam: 'settings.cursorBeam', 'underline-thick': 'settings.cursorUnderlineThick',
    },
    agentGuideLanguage: {
        en: 'settings.agentGuideLanguageEn', es: 'settings.agentGuideLanguageEs', auto: 'settings.agentGuideLanguageAuto',
    },
    githubSessionMode: {
        onExhausted: 'settings.githubSessionOnExhausted', always: 'settings.githubSessionAlways',
        never: 'settings.githubSessionNever',
    },
    externalOpenTarget: { tab: 'settings.externalOpenTargetTab', window: 'settings.externalOpenTargetWindow' },
    webview2Missing: { ask: 'settings.webview2Ask', download: 'settings.webview2Download', never: 'settings.webview2Never' },
};

/** La explicación de cada uno: la de Ajustes o, si allí no la hay o habla de
 *  lo que tiene al lado, una propia (`installer.hint.<ajuste>`). */
const hintKey = (key, value) => {
    if (key === 'themeId' && value) return `themeHint.${value}`;
    if (PLAIN_LABELS[key]) return 'installer.hint.shellAssistShell';
    const own = `installer.hint.${key}`;
    return spanish()[own] ? own : HINTS[key] ?? `${LABELS[key] ?? `settings.${key}`}Hint`;
};
const HINTS = { githubSessionMode: 'settings.githubSessionHint' };
const catalogOf = (code) => JSON.parse(fs.readFileSync(path.join(root, 'src-tauri/locales', `${code}.json`), 'utf8'));
let es;
const spanish = () => (es ??= catalogOf('es'));

/** Los textos de `SETTINGS`: nombre en NSIS → clave de la app. */
const settingStrings = {};
const named = (name, key) => {
    settingStrings[name] = key;
    return `$(${name})`;
};
const hintOf = (key, value) => named(`wtHint_${value ? `${key}_${value.replaceAll('-', '_')}` : key}`, hintKey(key, value));
const labelOf = (key) => PLAIN_LABELS[key] ?? named(`wtSet_${key}`, LABELS[key] ?? `settings.${key}`);

/** settings.nsh: `WT_SETTINGS` recorre pestañas y ajustes, `WT_CHOICES` los
 *  desplegables y `WT_OPTIONS_<ajuste>` sus valores. */
export function installerSettings() {
    const toml = fs.readFileSync(path.join(root, 'src-tauri/default_settings.toml'), 'utf8');
    const factory = Object.fromEntries([...toml.matchAll(/^(\w+) = (true|false|"[^"]*")/gmu)].map(([, key, value]) => [key, JSON.parse(value)]));
    const tabs = Object.entries(SETTINGS).map(([title, keys]) => [title, keys.split(/\s+/u)]);
    const offered = tabs.flatMap(([, keys]) => keys);
    for (const [key, value] of Object.entries(factory)) {
        if (typeof value === 'boolean' && !offered.includes(key) && !NOT_OFFERED[key]) {
            throw new Error(`«${key}» es un ajuste de sí o no y el instalador no lo ofrece: ponlo en SETTINGS o en NOT_OFFERED`);
        }
    }
    const lines = ['; Generado por scripts/installer-strings.mjs desde default_settings.toml. No editar.', '!macro WT_SETTINGS OPEN DO CHOICE CLOSE'];
    for (const [title, keys] of tabs) {
        const tab = title === 'store.title' ? 'store' : title.replace('settings.', '');
        lines.push(`  !insertmacro \${OPEN} ${tab} "${named(`wtTab_${tab}`, title)}" "${named(`wtTabHint_${tab}`, `installer.tab.${tab}`)}"`);
        for (const key of keys) {
            if (CHOICES[key]) {
                lines.push(`  !insertmacro \${CHOICE} ${key} "${labelOf(key)}" "${hintOf(key)}"`);
                continue;
            }
            if (typeof factory[key] !== 'boolean') throw new Error(`«${key}» no es un ajuste de sí o no`);
            lines.push(`  !insertmacro \${DO} "${factory[key] ? '' : '/o'}" ${key} "${labelOf(key)}" "${hintOf(key)}"`);
        }
        lines.push('  !insertmacro ${CLOSE}');
    }
    lines.push('!macroend', '!macro WT_CHOICES DO', ...Object.keys(CHOICES).map((key) => `  !insertmacro \${DO} ${key}`), '!macroend');
    for (const [key, options] of Object.entries(CHOICES)) {
        if (!(factory[key] in options)) throw new Error(`«${key}» no ofrece su valor de fábrica («${factory[key]}»)`);
        lines.push(`!macro WT_OPTIONS_${key} DO`);
        for (const [value, label] of Object.entries(options)) {
            const text = label.startsWith('=') ? label.slice(1) : named(`wtOpt_${key}_${value.replaceAll('-', '_')}`, label);
            lines.push(`  !insertmacro \${DO} "${factory[key] === value ? '' : '/o'}" ${key} ${value} "${text}" "${key === 'themeId' ? hintOf(key, value) : hintOf(key)}"`);
        }
        lines.push('!macroend');
    }
    return `\ufeff${lines.join('\n')}\n`;
}

const LANGUAGES = {
    es: 'SPANISH', en: 'ENGLISH', fr: 'FRENCH', de: 'GERMAN', it: 'ITALIAN', pt: 'PORTUGUESE', ru: 'RUSSIAN', uk: 'UKRAINIAN',
    pl: 'POLISH', ro: 'ROMANIAN', ar: 'ARABIC', ja: 'JAPANESE', ko: 'KOREAN', zh: 'SIMPCHINESE', hi: 'HINDI',
};

/** Nombre en NSIS → clave de la app. Los de los ajustes los pone `installerSettings`. */
const STRINGS = {
    wtWelcomeTitle: 'installer.welcomeTitle',
    wtWelcomeText: 'installer.welcomeText',
    wtIntegrationTitle: 'installer.integrationTitle',
    wtIntegrationSubtitle: 'installer.integrationSubtitle',
    wtPathHint: 'installer.pathHint',
    wtExplorerHint: 'installer.explorerHint',
    wtDefTermHint: 'installer.defaultTerminalHint',
    wtAdminHint: 'settings.defaultTerminalAdminHint',
    wtSettingsTitle: 'installer.settingsTitle',
    wtSettingsSubtitle: 'installer.settingsSubtitle',
    wtSettingsIntro: 'installer.settingsIntro',
    wtProgramsTitle: 'installer.programsTitle',
    wtProgramsSubtitle: 'installer.programsSubtitle',
    wtProgramsIntro: 'installer.programsIntro',
    wtWhatItDoes: 'installer.whatItDoes',
    wtChosen: 'installer.chosen',
    wtPointHint: 'installer.pointHint',
    wtFinishNote: 'installer.finishNote',
    wtQueueNote: 'installer.queueNote',
    wtRemoveTitle: 'installer.removeTitle',
    wtRemoveSubtitle: 'installer.removeSubtitle',
    wtStore: 'store.title',
    wtStoreKept: 'installer.storeKept',
    wtProfilesKept: 'installer.profilesKept',
    wtInstalledPrograms: 'installer.installedPrograms',
    wtUninstall: 'verb.uninstall',
    wtMeasuring: 'settings.toolchainStoreCalculating',
    wtProgramFailed: 'installer.programFailed',
    wtPath: 'installer.path',
    wtExplorer: 'installer.explorer',
    wtDefTerm: 'installer.defaultTerminal',
    wtAdminConsoles: 'settings.defaultTerminalAdmin',
};

export function installerStrings() {
    installerSettings();
    const strings = { ...STRINGS, ...settingStrings };
    const lines = ['; Generado por scripts/installer-strings.mjs desde src-tauri/locales. No editar.'];
    for (const [code, name] of Object.entries(LANGUAGES)) {
        const catalog = catalogOf(code);
        lines.push(`!ifdef LANG_${name}`);
        for (const [string, key] of Object.entries(strings)) {
            if (!catalog[key]) throw new Error(`${code}.json no tiene «${key}», que usa el instalador`);
            if (/\{\w+\}/u.test(catalog[key])) throw new Error(`${code}.json: «${key}» tiene un hueco que el instalador no rellena`);
            const text = catalog[key].replaceAll('$', '$$$$').replaceAll('"', '$\\"').replaceAll('\n', '$\\r$\\n');
            if (text.length > 1000) throw new Error(`${code}.json: «${key}» no cabe en un texto de NSIS`);
            lines.push(`  LangString ${string} \${LANG_${name}} "${text}"`);
        }
        lines.push('!endif');
    }
    return `\ufeff${lines.join('\n')}\n`;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
    fs.writeFileSync(INSTALLER_STRINGS_FILE, installerStrings());
    fs.writeFileSync(INSTALLER_SETTINGS_FILE, installerSettings());
}
