import { accessSync, constants, existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { resolve } from 'node:path';
import { docsCorpus } from './lib/docs.mjs';
import { reportChecks } from './lib/check-count.mjs';

// Contrato de mantenimiento de la batería de pruebas. Este script no arranca
// la aplicación ni instala nada: comprueba que el smoke y los tests siguen
// cubriendo las superficies que más veces se rompieron durante la migración.
const root = resolve(fileURLToPath(new URL('..', import.meta.url)));
// La documentación: el README raíz (índice) y documentacion/ (13-12).
const docs = docsCorpus(root);
const read = (relative) => readFileSync(resolve(root, relative), 'utf8');
const failures = [];
const checks = [];

function check(name, condition) {
    checks.push(name);
    if (!condition) failures.push(name);
}

const packageJson = JSON.parse(read('package.json'));
const scripts = packageJson.scripts ?? {};
const links = read('scripts/verify-links.mjs');
const requiredFiles = [
    'tests/e2e/smoke.mjs',
    'linux/exercise-host.sh',
    'linux/build.sh',
    'linux/build-windows.sh',
    'windows/build.ps1',
    'build-tools/build.sh',
    'build-tools/build.ps1',
    'src/PreviewApp.svelte',
    'scripts/build-preview.mjs',
    'scripts/preview.mjs',
    'scripts/test-preview.mjs',
    'scripts/verify-i18n.mjs',
    'scripts/verify-runtime-assets.mjs',
    'scripts/verify-build-scripts.mjs',
    'scripts/verify-logic-surface.mjs',
    'scripts/verify-contracts.mjs',
    'scripts/verify-e2e-report.mjs',
    'scripts/test-e2e-report.mjs',
    'scripts/test-e2e-url-matcher.mjs',
    'scripts/test-e2e-free-port.mjs',
    'scripts/test-e2e-native-driver.mjs',
    'scripts/test-release-hash.mjs',
    'scripts/test-release-publish.mjs',
    'scripts/test-release-manifest.mjs',
    'scripts/test-windows-cross-release.mjs',
    'scripts/package-windows-cross.mjs',
    'scripts/test-release-signature.mjs',
    'scripts/update-release-hash.mjs',
    'scripts/publish-release-artifact.mjs',
    'scripts/create-release-manifest.mjs',
    'scripts/sign-release-manifest.mjs',
    'scripts/sign-release-ssh.mjs',
    'scripts/lib/ssh-signing.mjs',
    'scripts/test-release-ssh-signature.mjs',
    'scripts/test-frontend-logic.mjs',
    'scripts/test-preventive.mjs',
    'scripts/test-install-actions-preventive.mjs',
    'scripts/probe-windows-tools.ps1',
    'scripts/test-ltools-e2e.mjs',
    'scripts/verify-test-surface.mjs',
    'scripts/verify-release-artifacts.mjs',
    'scripts/verify-flow-documentation.mjs'
];
for (const file of requiredFiles) {
    try {
        accessSync(resolve(root, file), constants.R_OK);
        check(`Existe ${file}`, true);
    } catch {
        check(`Existe ${file}`, false);
    }
}

for (const name of ['check', 'build', 'build:preview', 'preview', 'e2e', 'e2e:build', 'dist:win:linux', 'dist:win:linux:fast', 'dist:linux:fast', 'check:i18n', 'check:contracts', 'test:frontend-logic', 'test:preventive', 'test:install-actions-preventive', 'test:windows-tools', 'test:preview', 'test:build-menu', 'test:windows-cross-release', 'test:e2e-report', 'test:e2e-url-matcher', 'test:e2e-native-driver', 'test:e2e:ltools', 'test:release-hash', 'test:release-publish', 'test:release-manifest', 'test:release-signature', 'test:release-ssh-signature', 'check:docs', 'check:flows', 'check:encoding', 'check:metadata', 'check:architecture', 'check:build-scripts', 'check:github-security', 'check:logic']) {
    check(`package.json contiene el script ${name}`, typeof scripts[name] === 'string' && scripts[name].length > 0);
}
check('npm check incluye la verificación de la superficie de tests', scripts.check.includes('check:test-surface'));
check('npm check incluye la auditoría de superficie lógica', scripts.check.includes('check:logic') && scripts['check:logic'].includes('verify-logic-surface.mjs'));
check('npm check incluye la verificación de documentación', scripts.check.includes('check:docs'));
check('Las builds normales y con checks reducidos ejecutan la auditoría local de GitHub',
    scripts.check.includes('check:github-security')
        && read('linux/build.sh').includes('npm run check:github-security')
        && read('linux/build-windows.sh').includes('npm run check:github-security')
        && read('windows/build.ps1').includes("'check:github-security'"));
check('El escáner zizmor produce SARIF sobre .github y distingue notas informativas',
    read('scripts/verify-github-security.mjs').includes("'--format', 'sarif', '--collect=all', '.github'")
        && read('scripts/verify-github-security.mjs').includes("['note', 'none']")
        && read('scripts/verify-github-security.mjs').includes('LTERMINAL_REQUIRE_GITHUB_SECURITY_TOOLS'));
check('GitHub vuelve a escanear en cambios y publica resultados SARIF de zizmor',
    read('.github/workflows/workflow-security.yml').includes('pull_request:')
        && read('.github/workflows/workflow-security.yml').includes('security-events: write')
        && read('.github/workflows/workflow-security.yml').includes('zizmorcore/zizmor-action@'));
check('npm check ancla documentación y flujo al código', scripts.check.includes('check:flows') && read('scripts/verify-flow-documentation.mjs').includes('security::verify_signature'));
check('npm check concentra la documentación en documentacion/ y comprueba la referencia generada y los diagramas',
    !scripts.check.includes('check:source-index') && !scripts.check.includes('generate:source-index')
    && read('scripts/verify-flow-documentation.mjs').includes('docsCorpus(root)')
    && scripts.check.includes('check:docs-reference') && scripts.check.includes('check:diagrams')
    && scripts['check:local'].includes('check:docs-reference'));
check('npm check incluye la política de codificación UTF-8', scripts.check.includes('check:encoding') && scripts['check:encoding'].includes('verify-encoding.mjs'));
check('npm check incluye la verificación de traducciones dinámicas', scripts.check.includes('check:i18n') && read('scripts/verify-i18n.mjs').includes('dynamicActionIds'));
check('npm check prueba contratos cruzados y lógica frontend ejecutable', scripts.check.includes('check:contracts') && scripts.check.includes('test:frontend-logic'));
check('npm check prueba el validador del informe E2E', scripts.check.includes('test:e2e-report'));
check('El validador acepta y verifica los informes E2E enfocados de matriz de shells',
    read('scripts/verify-e2e-report.mjs').includes("report.focusedScenario === 'environment-shell-matrix'")
        && read('scripts/test-e2e-report.mjs').includes('focusedShellMatrix'));
check('npm check prueba la actualización no destructiva de hashes', scripts.check.includes('test:release-hash') && read('scripts/test-release-hash.mjs').includes('se conservan las variantes'));
check('npm check prueba el reemplazo atómico del AppImage en ejecución', scripts.check.includes('test:release-publish') && scripts['check:local'].includes('test:release-publish') && read('scripts/test-release-publish.mjs').includes('la instancia abierta conserva el inode previo') && read('scripts/publish-release-artifact.mjs').includes('await rename(temporaryPath, destinationPath)'));
check('La publicación combina Linux y Windows en un manifiesto determinista antes de firmarlo', scripts.check.includes('test:release-manifest') && read('scripts/create-release-manifest.mjs').includes('SHA256SUMS.txt') && read('.github/workflows/release.yml').includes('needs: [linux, windows]'));
check('npm check prueba firma Ed25519 y detecta alteraciones', scripts.check.includes('test:release-signature') && read('scripts/sign-release-manifest.mjs').includes('createPrivateKey') && read('src-tauri/src/updater/security.rs').includes('UnparsedPublicKey'));
check('npm check prueba firma OpenSSH y detecta alteraciones', scripts.check.includes('test:release-ssh-signature') && read('scripts/sign-release-ssh.mjs').includes('verify') && read('src-tauri/src/updater/security.rs').includes('verify_ssh_signature'));
check('npm check incluye tests preventivos sin recompilar', scripts.check.includes('test:preventive') && read('scripts/test-preventive.mjs').includes('Tests preventivos OK'));
check('npm check incluye la auditoría preventiva del catálogo y de la última release',
    scripts.check.includes('test:install-actions-preventive')
        && read('scripts/test-install-actions-preventive.mjs').includes('Tests preventivos de acciones y release OK'));
check('npm check incluye tests Rust', scripts.check.includes('cargo test'));
check('npm check incluye clippy con warnings como errores', scripts.check.includes('clippy') && scripts.check.includes('-D warnings'));
check('Verificador de enlaces da más margen a Git y reintenta', links.includes('gitTimeoutMs') && links.includes('gitRetries') && links.includes('git ls-remote'));
// Un repo inexistente citado en el código no puede abrir Git Credential Manager
// (inicio de sesión en el navegador) en mitad del build.
check('Verificador de enlaces sondea Git sin pedir credenciales y los tests de gh usan una cuenta fixture',
    links.includes("const gitNoPromptArgs = ['-c', 'credential.helper=', '-c', 'core.askPass='];")
        && links.includes("GIT_TERMINAL_PROMPT: '0', GCM_INTERACTIVE: 'never'")
        && links.includes('[...gitNoPromptArgs, \'ls-remote\'')
        && links.includes('env: gitNoPromptEnv')
        && !read('src-tauri/src/projects/gh_cli.rs').includes('github.com/Romen'));

const api = read('src/lib/api.ts');
const lib = read('src-tauri/src/lib.rs');
const shortcuts = read('src/lib/shortcuts.ts');
const invoked = new Set([...api.matchAll(/(?:invoke|invokeLogged)(?:<[\s\S]*?>)?\(\s*['"]([^'"]+)['"]/g)].map((match) => match[1]));
const handlerStart = lib.indexOf('.invoke_handler(tauri::generate_handler![');
const handlerEnd = lib.indexOf('])', handlerStart);
const handlerSource = handlerStart >= 0 && handlerEnd >= 0 ? lib.slice(handlerStart, handlerEnd) : '';
const handlers = new Set([...handlerSource.matchAll(/(?:[A-Za-z_][\w]*::)?([A-Za-z_]\w*),/g)].map((match) => match[1]));
check('Se puede leer el registro Tauri de comandos', handlerSource.length > 0);
for (const command of invoked) check(`API tiene handler Tauri para ${command}`, handlers.has(command));
for (const command of handlers) {
    if (invoked.has(command)) continue;
    // Estos comandos pueden invocarse desde Rust/eventos o quedar reservados
    // para una ruta de interfaz que no usa api.ts directamente.
    check(`Handler Tauri documentado o usado: ${command}`, lib.includes(command));
}

const toolbar = read('src/components/Toolbar.svelte');
const app = read('src/App.svelte');
const tabs = read('src-tauri/src/terminal/tabs.rs');
const panels = read('src/lib/panels.svelte.ts');
const appCss = read('src/styles/app.css');
for (const id of ['deps', 'projects', 'scripts', 'settings']) {
    check(`Toolbar tiene el panel ${id}`, toolbar.includes(`panels.toggle('${id}')`));
    check(`App carga el panel ${id}`, app.includes(`loadPanel("${id}")`));
    check(`Panel store declara ${id}`, panels.includes(`'${id}'`));
}
check('Panel store declara explorer', panels.includes("'explorer'"));
check('App monta el explorador', app.includes('<ExplorerSidebar />'));
check('Panel común implementa cierre, Escape y foco', ['panels.close()', "event.key === 'Escape'", 'previousFocus'].every((marker) => read('src/components/Panel.svelte').includes(marker)));
check('Panel común implementa acordeón exclusivo en los paneles', read('src/components/DependenciesPanel.svelte').includes('exclusiveAccordionGroups'));
check('Biblioteca conserva ejecución directa de scripts', read('src/components/ScriptsPanel.svelte').includes('onclick={() => run(script, false)}'));
check('Biblioteca, Explorador y «wterminal run» comparten tabla y orden de los tipos de archivo', (() => {
    const rule = read('src-tauri/src/app/run_rule.rs');
    const uses = (file) => read(file).split('#[cfg(test)]')[0];
    return read('src-tauri/src/scripts/types.rs').includes('FILE_RUNNERS')
        && read('src-tauri/src/scripts/types.rs').includes('fn cada_fila_de_la_tabla_esta_en_el_panel_y_se_ejecuta()')
        && ['todo_lo_que_el_panel_deja_ejecutar_tiene_su_orden', 'como_administrador_se_ejecuta_de_verdad'].every((name) => rule.includes(`fn ${name}()`))
        && read('package.json').includes('"test:elevation"')
        && uses('src-tauri/src/app/panel_commands.rs').includes('RunRule::of')
        && uses('src-tauri/src/app/external_open.rs').includes('RunRule::of')
        && read('tests/e2e/suites.mjs').includes("id: 'library-types'");
})());
check('Biblioteca no empaqueta ni inyecta scripts operativos de LTerminal', (() => {
    const panelCommands = read('src-tauri/src/app/panel_commands.rs');
    const production = panelCommands.split('#[cfg(test)]')[0];
    const config = JSON.parse(read('src-tauri/tauri.conf.json'));
    const resources = Object.keys(config.bundle?.resources ?? {});
    return !production.includes('bundled_operation_scripts')
        && !production.includes('scripts/operations')
        && !production.includes('scripts/containers')
        && resources.every((resource) => !resource.includes('scripts/operations') && !resource.includes('scripts/containers'));
})());
check('La ayuda PowerShell no arrastra la marca Linux', (() => {
    const aliases = read('src-tauri/src/terminal/aliases.rs');
    return aliases.includes('Show-TerminalHelp') && !aliases.includes('Show-LTerminalHelp');
})());
check('LTools es la única fuente de acciones fijadas en la Biblioteca', (() => {
    const scriptsPanel = read('src/components/ScriptsPanel.svelte');
    const settings = read('src/components/SettingsPanel.svelte');
    return scriptsPanel.includes('data-testid="scripts-ltools"')
        && !scriptsPanel.includes('data-testid="scripts-quick-operations"')
        && !read('src/lib/types.ts').includes('showQuickActions')
        && !settings.includes('settings-show-quick-actions');
})());
check('La flecha de LTools se espeja como chevrón y no gira un glifo circular', (() => {
    const panel = read('src/components/ScriptsPanel.svelte');
    return panel.includes('class="operations-chevron" aria-hidden="true"></span>')
        && panel.includes('border-right: 1px solid var(--muted)')
        && panel.includes('transform: rotate(225deg)')
        && !panel.includes('transform: rotate(180deg)');
})());
check('LTools se integra desde un catálogo JSON extensible y con límites seguros', (() => {
    const backend = read('src-tauri/src/packages/ltools.rs');
    const types = read('src/lib/types.ts');
    const panel = read('src/components/ScriptsPanel.svelte');
    const selection = read('src/lib/ltools-selection.ts');
    const smoke = read('tests/e2e/smoke.mjs');
    const report = read('scripts/verify-e2e-report.mjs');
    return backend.includes('quick: bool')
        && backend.includes('optional_safe_text')
        && backend.includes('MAX_ARGUMENTS')
        && backend.includes('discovery_directories')
        && backend.includes('LTOOLS_PATH')
        && types.includes('quick: boolean')
        && !panel.includes('MAX_PINNED_LTOOLS_ACTIONS')
        && selection.includes('action.quick')
        && selection.includes('knownIds')
        && panel.includes('filteredLToolsActions')
        && panel.includes('ltoolsActionLabel')
        && panel.includes('ltoolsEnabled')
        && panel.includes('app.preferences?.ltoolsEnabled === true')
        && backend.includes('ltools_enabled')
        && backend.includes('disabled_catalog')
        && read('src-tauri/default_settings.toml').includes('ltoolsEnabled = false')
        && read('src/components/SettingsPanel.svelte').includes('settings-ltools-configure')
        && read('src/components/SettingsPanel.svelte').includes('settings-ltools-enabled')
        && read('src-tauri/src/terminal/internal_commands.rs').includes('"ltools" | "tools"')
        && panel.includes('data-testid="scripts-ltools"')
        && panel.includes('data-testid="scripts-ltools-action"')
        && panel.includes('installLTools')
        && panel.includes("lookupProject('Darkeiser003/Tools')")
        && panel.includes('ltoolsReleaseAsset')
        && smoke.includes('exerciseLToolsIntegration')
        && smoke.includes('exerciseLToolsSettingsRoute')
        && smoke.includes('E2E_LTOOLS_ONLY')
        && smoke.includes('E2E_LTOOLS_SETTINGS_ROUTE_ONLY')
        && smoke.includes('actions run ${chosen.id}')
        && smoke.includes('legacySelectorCount')
        && smoke.includes('installControlVisible')
        && report.includes("focusedScenario === 'ltools-catalog-integration'")
        && report.includes("focusedScenario === 'ltools-settings-route'")
        && read('scripts/test-ltools-e2e.mjs').includes('E2E_LTOOLS_INTEGRATION');
})());
check('El comando antiguo de acciones rápidas queda como compatibilidad sin mutar preferencias', (() => {
    const parser = read('src-tauri/src/terminal/internal_commands.rs');
    const terminal = read('src/components/TerminalPane.svelte');
    return parser.includes('quick-actions')
        && parser.includes('quickActions')
        && terminal.includes('configureQuickActions')
        && terminal.includes('Uso heredado')
        && !terminal.includes('showQuickActions');
})());
check('Biblioteca conserva Acceso rápido global y traducido', ['scripts.quickAccess', 'const pinned = $derived((data?.pinned ?? []).filter(matches))'].every((marker) => read('src/components/ScriptsPanel.svelte').includes(marker)));
check('Explorador contiene copiar, cortar, eliminar y pegar', ["'entry-copy'", "'entry-cut'", "'entry-trash'", "'entry-paste'"].every((marker) => read('src/components/ExplorerSidebar.svelte').includes(marker)));
check('El menú contextual de la terminal abre Ajustes también en modo limpio', (() => {
    const terminal = read('src/components/TerminalPane.svelte');
    const smoke = read('tests/e2e/smoke.mjs');
    return terminal.includes('onclick={() => runMenu(action)}') && read('src/lib/terminal-menu.ts').includes("'menu-settings': 'settings'")
        && terminal.includes("winslim:open-settings")
        && smoke.includes("terminalMenuText.includes(settingsLabel)");
})());
check('Terminal intercepta cortar y eliminar sobre selección editable', ['deleteEditableSelection(true)', 'deleteEditableSelection(false)'].every((marker) => read('src/components/TerminalPane.svelte').includes(marker)));
check('Terminal reajusta xterm y conserva el banner en el mismo scrollback', ['ResizeObserver', 'printBanner', 'fitAndReport', 'terminal-host'].every((marker) => read('src/components/TerminalPane.svelte').includes(marker) || read('src/lib/api.ts').includes(marker)));
check('La nueva pestaña entra en la rejilla antes de montar su xterm',
    read('src/lib/appState.svelte.ts').includes('const createdId = await this.createTab(entorno, siguiente)')
        && read('src/lib/appState.svelte.ts').includes('this.panes = nextPanes.slice(0, siguiente)')
        && read('src/lib/appState.svelte.ts').includes('async createTab(envId?: string, paneCount?: number, cwd?: string | null): Promise<string | null>'));
check('La creación de una casilla nueva solicita banner compacto al backend',
    read('src/lib/api.ts').includes('paneCount: paneCount ?? null')
        && read('src-tauri/src/app/commands.rs').includes('pane_count: Option<i64>')
        && read('src-tauri/src/terminal/tabs.rs').includes('create_tab_with_panes'));
check('El E2E conserva el historial anterior y exige cabecera en la pestaña nueva',
    read('tests/e2e/smoke.mjs').includes('const splitStatus = await assertPaneOutputStable(2,')
        && read('tests/e2e/smoke.mjs').includes('splitStatus.headers[1]')
        && read('tests/e2e/smoke.mjs').includes('La segunda pestaña no mostró su cabecera inicial'));
check('El E2E reproduce cierre rápido de pestaña y sincronización real del explorador', (() => {
    const smoke = read('tests/e2e/smoke.mjs');
    return smoke.includes("recordEvent('rapid-tab-replace'")
        && smoke.includes('createTabAndCloseImmediately(rapidOldId)')
        && smoke.includes("recordEvent('explorer-cwd-layout'")
        && smoke.includes("recordEvent('explorer-double-click'")
        && smoke.includes("gesture: 'pointerMove → pointerDown → pointerUp × 2'")
        && smoke.includes('async function doubleClick(element)')
        && smoke.includes("await sendTerminalLine('cd /tmp')")
        && smoke.includes('pathHeight > 32');
})());
check('La barra de pestañas no anida el cierre dentro de otro botón', (() => {
    const tabBar = read('src/components/TabBar.svelte');
    return tabBar.includes('role="tab"')
        && tabBar.includes('<button\n                type="button"\n                class="tab-close"')
        && !tabBar.includes('<span\n                class="tab-close"');
})());
check('El E2E cierra el selector de entornos si solo hay una shell disponible', (() => {
    const smoke = read('tests/e2e/smoke.mjs');
    return smoke.includes('async function closeEnvironmentMenu()')
        && smoke.includes("document.querySelector(\".env-backdrop\")")
        && smoke.includes('await closeEnvironmentMenu();');
})());
check('Ajustes expone un selector de idioma estable para el E2E', read('src/components/SettingsPanel.svelte').includes('data-testid="settings-language"') && read('tests/e2e/smoke.mjs').includes('settings-language'));
check('Ajustes guarda cambios automáticamente y expone su estado', (() => {
    const settings = read('src/components/SettingsPanel.svelte');
    const smoke = read('tests/e2e/smoke.mjs');
    return settings.includes('scheduleAutoSave')
        && settings.includes('data-testid="settings-autosave"')
        && !settings.includes('data-testid="settings-save"')
        && smoke.includes('waitForSettingsAutosave');
})());
check('Smoke E2E cambia varios idiomas y valida anclas traducidas sin hardcodeos', (() => {
    const smoke = read('tests/e2e/smoke.mjs');
    return smoke.includes("markPhase('idiomas y traducciones')")
        && smoke.includes('loadLocaleCatalog')
        && smoke.includes('assertLanguageAnchors')
        && smoke.includes("recordEvent('language-switch'")
        && smoke.includes('Texto hardcodeado o traducción incompleta');
})());
check('Restablecer preferencias imprime el banner explícito', read('src/lib/appState.svelte.ts').includes("winslim:banner-settings-changed") && read('src/components/TerminalPane.svelte').includes('requestBannerPrint'));
check('Preferencias informa los fallos de escritura al frontend', read('src-tauri/src/app/commands.rs').includes('Result<PreferencesPayload, String>') && read('src-tauri/src/app/commands.rs').includes('No se pudieron guardar las preferencias en settings.json'));
check('E2E comprueba y restaura una opción real del banner', (() => {
    const smoke = read('tests/e2e/smoke.mjs');
    return smoke.includes('settings-banner-cpu')
        && smoke.includes('banner localizado tras cambiar CPU')
        && smoke.includes('banner localizado tras restaurar CPU')
        && smoke.includes("name: 'banner.cpu'");
})());
check('E2E enfocado valida modo de terminal limpia, layout y recuperación', (() => {
    const smoke = read('tests/e2e/smoke.mjs');
    const report = read('scripts/verify-e2e-report.mjs');
    const fixture = read('scripts/test-e2e-report.mjs');
    return smoke.includes('E2E_TERMINAL_ONLY_ONLY')
        && smoke.includes("recordEvent('terminal-only-mode'")
        && smoke.includes("captureScreenshot('terminal-only-mode')")
        && smoke.includes("captureScreenshot('terminal-only-restored')")
        && report.includes("focusedScenario === 'terminal-only-mode'")
        && fixture.includes('focusedTerminalOnly');
})());
check('E2E comprueba los dos estados del fastfetch automático de clear', (() => {
    const smoke = read('tests/e2e/smoke.mjs');
    const settings = read('src/components/SettingsPanel.svelte');
    const defaults = read('src-tauri/default_settings.toml');
    const preferences = read('src-tauri/src/config/preferences.rs');
    return settings.includes('data-testid="settings-clear-reprint-banner"')
        && smoke.includes('clear sin fastfetch cuando la opción está desactivada')
        && smoke.includes('clear con fastfetch cuando la opción está activada')
        && smoke.includes('restauración persistida del fastfetch tras clear')
        && defaults.includes('clearReprintBanner = true')
        && preferences.includes('clear_reprint_banner');
})());
check('El modo de terminal limpia conserva una ruta de recuperación y ocupa la ventana completa', (() => {
    const appSource = read('src/App.svelte');
    const state = read('src/lib/appState.svelte.ts');
    const defaults = read('src-tauri/default_settings.toml');
    const es = read('src-tauri/locales/es.json');
    return appSource.includes('data-window-mode')
        && appSource.includes('main.terminal-only .workspace')
        && appSource.includes('main.terminal-only .grid')
        && appSource.includes('terminal-only-guide')
        && appSource.includes('terminal-only-guide-dismiss')
        && appSource.includes('terminal-only-guide-never')
        && appSource.includes('hideTerminalOnlyGuideForSession')
        && appSource.includes('showTerminalOnlyGuide')
        && read('src/components/SettingsPanel.svelte').includes('settings-terminal-only-guide')
        && defaults.includes('showTerminalOnlyGuide = true')
        && read('src/lib/shortcuts.ts').includes('shortcutToggleTerminalOnly')
        && defaults.includes('shortcutToggleTerminalOnly = "Ctrl+Shift+M"')
        && es.includes('Ctrl+Shift+M de fábrica');
})());
check('E2E comprueba que LTools sustituye las acciones heredadas', (() => {
    const smoke = read('tests/e2e/smoke.mjs');
    const report = read('scripts/verify-e2e-report.mjs');
    return smoke.includes(':quick-actions list')
        && smoke.includes('legacySelectorCount')
        && smoke.includes('legacy-quick-actions-compat')
        && smoke.includes('ocultación de LTools en Ruta actual')
        && report.includes("event?.type === 'ltools-ui-source'")
        && report.includes("event?.type === 'legacy-quick-actions-compat'")
        && report.includes("event?.type === 'ltools-disabled-by-default'")
        && smoke.includes('setLToolsEnabledForE2E(false)')
        && smoke.includes('panelVisibilityInitial');
})());
check('E2E cierra Ajustes antes de interactuar con la interfaz inferior', read('tests/e2e/smoke.mjs').includes('Ajustes es modal: cerrarlo siempre'));
check('Frontend registra métricas segmentadas', ['recordPerformance', 'app.initial-load', 'fastfetch.banner-visible'].every((marker) => read('src/lib/performance.ts').includes(marker) || app.includes(marker) || api.includes(marker) || read('src/components/TerminalPane.svelte').includes(marker)) && read('src/components/TerminalPane.svelte').includes('app.ready-for-input'));
check('Paneles registran apertura hasta geometría visible', ['ui.panel.visible', 'requestAnimationFrame'].every((marker) => read('src/components/Panel.svelte').includes(marker)));
check('Backend expone el comando de métricas frontend', lib.includes('log_frontend_performance') && read('src-tauri/src/app/commands.rs').includes('Métrica de rendimiento frontend'));
check('E2E verifica los espacios en la fila de xterm, no en un espejo diagnóstico', (() => {
    const smoke = read('tests/e2e/smoke.mjs');
    const terminal = read('src/components/TerminalPane.svelte');
    const start = smoke.indexOf('const spaceProbe =');
    const end = smoke.indexOf("recordEvent('space-input-length'", start);
    const probe = start >= 0 && end > start ? smoke.slice(start, end) : '';
    return probe.includes('activeTerminalRowSnapshot()')
        && probe.includes('spaceProbeSnapshot.rows[spaceProbeSnapshot.cursorRow]')
        && probe.includes('spaceProbeCursorRow.includes(spaceProbe)')
        && terminal.includes('white-space: pre !important');
})());
check('Atajos usan un contrato compartido', shortcuts.includes('SHORTCUT_PREFERENCE_KEYS') && shortcuts.includes('matchesShortcut') && app.includes('from "./lib/shortcuts"'));
check('Atajo de división usa la tecla física Backslash', shortcuts.includes("event.code === 'Backslash'") && shortcuts.includes('backslash'));
check('La entrada retenida solo se libera con PTY lista y el fallback conserva la cola', (() => {
    const terminal = read('src/components/TerminalPane.svelte');
    const release = terminal.slice(
        terminal.indexOf('function releaseInput()'),
        terminal.indexOf('function onTerminalOutputBusy'),
    );
    const fallback = terminal.slice(
        terminal.indexOf('function scheduleInputReleaseFallback()'),
        terminal.indexOf('function isSpaceKey'),
    );
    const initialHandshakeStart = terminal.indexOf('void api.markTabReady(tabId)');
    const initialHandshakeCatch = terminal.indexOf('.catch((error) => {', initialHandshakeStart);
    const initialHandshakeCatchEnd = terminal.indexOf('\n            });', initialHandshakeCatch);
    const initialHandshakeFailure = initialHandshakeStart >= 0 && initialHandshakeCatchEnd > initialHandshakeCatch
        ? terminal.slice(initialHandshakeCatch, initialHandshakeCatchEnd)
        : '';
    return release.includes('inputReady = true')
        && release.includes('reportStartupReady(true)')
        && release.includes('queuedInput =')
        && release.includes('api.sendInput(tabId, pending)')
        && fallback.includes('releaseInput()')
        && (fallback.includes('8000') || fallback.includes('35_000') || fallback.includes('35000'))
        && !initialHandshakeFailure.includes('releaseInput()')
        && (terminal.match(/releaseInput\(\)/g) ?? []).length >= 3;
})());
check('El explorador mantiene compacta la fila de ruta y sigue el cwd por evento', (() => {
    const explorer = read('src/components/ExplorerSidebar.svelte');
    const pathStyle = explorer.slice(explorer.indexOf('.path {'), explorer.indexOf('.inline input'));
    return pathStyle.includes('flex: 0 0 auto')
        && !pathStyle.includes('flex: 1 1')
        && explorer.includes('onCurrentDirectoryChanged')
        && explorer.includes('listingRequest');
})());
check('Abrir la carpeta actual está conectado al backend en Windows y Linux', (() => {
    const terminal = read('src/components/TerminalPane.svelte');
    return terminal.includes("app.appInfo?.platform === 'windows' || app.appInfo?.platform === 'linux'")
        && terminal.includes('api.openDirectory(tabId, undefined, true)')
        && read('src-tauri/src/platform/linux/mod.rs').includes('open_linux_directory');
})());
check('Controles select y numéricos tienen estilo compartido en ambas builds', /^select\s*\{/m.test(appCss) && /^input\[type='number'\]\s*\{/m.test(appCss) && !appCss.includes('.platform-linux select'));
check('La ventana nativa conserva resize y maximizar sin feedback del frontend',
    !lib.includes('WindowEvent::Resized')
        && !lib.includes('set_size(')
        && !api.includes('window_ensure_usable_size')
        && !read('src/components/TerminalPane.svelte').includes('ensureWindowUsableSize'));
check('La rejilla de tres terminales ocupa completa la fila inferior',
    app.includes('class:wide={app.panes.length === 3 && pane === 2}')
        && app.includes('.cell.wide')
        && app.includes('grid-column: 1 / -1'));
check('La configuración nativa deja maximizar y decoraciones activas', (() => {
    const window = JSON.parse(read('src-tauri/tauri.conf.json')).app?.windows?.[0] ?? {};
    return window.resizable === true && window.maximizable === true && window.decorations === true;
})());
check('Paneles estrechos usan el ancho real para reordenar controles', [
    read('src/components/DependenciesPanel.svelte').includes('@container (max-width: 360px)'),
    read('src/components/DependenciesPanel.svelte').includes('overflow-wrap: anywhere'),
    read('src/components/Toolbar.svelte').includes('width: min(480px, calc(100vw / var(--ui-scale, 1) - 20px))')
].every(Boolean));
// «Actualizar» no decía si subía, bajaba o solo miraba (01-12): el botón de la
// fila nombra el pull y los de git dicen dónde actúan y qué orden lanzan.
check('Los botones de git de Proyectos nombran la operación y enseñan la orden', (() => {
    const projectsPanel = read('src/components/ProjectsPanel.svelte');
    const manager = read('src/components/GithubRepoManager.svelte');
    const spanish = JSON.parse(read('src-tauri/locales/es.json'));
    return projectsPanel.includes("'git pull --ff-only'")
        && projectsPanel.includes('git clone https://github.com/${fullName}.git')
        && projectsPanel.includes("app.t('projects.pullHint'")
        && manager.includes("'git push'")
        && manager.includes('git push -u origin ${git.branch}')
        && manager.includes('git branch -d ${branch}')
        && /pull/.test(spanish['projects.update'])
        && /pull/.test(spanish['ghm.pull'])
        && /push/.test(spanish['ghm.push']);
})());
check('Todos los paneles redimensionables responden al ancho del panel', [
    /\.tabs \{\s*display: flex;\s*flex-wrap: wrap;/u.test(read('src/components/SettingsPanel.svelte')),
    read('src/components/ScriptsPanel.svelte').includes('@container (max-width: 420px)'),
    read('src/components/ProjectsPanel.svelte').includes('@container (max-width: 360px)'),
    !read('src/components/ScriptsPanel.svelte').includes('@media (max-width: 420px)')
].every(Boolean));
check('Estados visuales usan tokens compartidos y el explorador no crea scroll horizontal', [
    appCss.includes('--danger:') && appCss.includes('--warning:') && appCss.includes('--success:'),
    read('src/components/Panel.svelte').includes('color: var(--danger)'),
    read('src/components/ExplorerSidebar.svelte').includes('overflow: hidden')
].every(Boolean));
check('Linux y Windows comparten la geometría base de ventana', (() => {
    const base = JSON.parse(read('src-tauri/tauri.conf.json'));
    const linux = JSON.parse(read('src-tauri/tauri.linux.conf.json'));
    const windows = JSON.parse(read('src-tauri/tauri.windows.conf.json'));
    const baseWindow = base.app?.windows?.[0] ?? {};
    const inheritedGeometry = (platformWindow) => ['width', 'height', 'minWidth', 'minHeight', 'maxWidth', 'maxHeight', 'resizable', 'maximizable', 'decorations', 'visible', 'dragDropEnabled']
        .every((key) => platformWindow?.[key] === undefined || platformWindow[key] === baseWindow[key]);
    return linux.app?.windows?.[0]?.title
        && windows.app?.windows?.[0]?.title
        && inheritedGeometry(linux.app.windows[0])
        && inheritedGeometry(windows.app.windows[0]);
})());
// 01-12: con el borrador entero, el `onchange` del formulario devolvía a su
// valor anterior lo que otro control del panel (Programas) guardaba directo.
check('Ajustes guarda solo lo que cambió en su borrador',
    read('src/components/SettingsPanel.svelte').includes('await enqueueSave(draftChanges(normalizedDraft, lastQueuedDraft ?? draftBase), normalizedDraft);')
        && !read('src/components/SettingsPanel.svelte').includes('app.savePreferences(normalizedDraft)')
        && read('src/components/ProgramsSettings.svelte').includes('app.savePreferences({ applyProgramDefaults:'));
check('Ajustes normaliza atajos antes de guardarlos', read('src/components/SettingsPanel.svelte').includes('normalizeShortcut') && read('src/components/SettingsPanel.svelte').includes('normalizedDraft'));
check('El entorno de scripts respeta noAutoSelect', read('src-tauri/src/app/panel_commands.rs').includes('!env.no_auto_select'));
check('La Biblioteca no inyecta scripts operativos heredados', (() => {
    const panelCommands = read('src-tauri/src/app/panel_commands.rs');
    const production = panelCommands.split('#[cfg(test)]')[0];
    return production.includes('fn library_panel')
        && !production.includes('fn bundled_operation_scripts')
        && !production.includes('scripts/operations')
        && !production.includes('scripts/containers');
})());
const updater = read('src-tauri/src/updater/self_update.rs');
const cargoBuild = read('src-tauri/build.rs');
const windowsPlatform = read('src-tauri/src/platform/windows/mod.rs');
check('El actualizador Windows rechaza payloads sin runtime', [
    updater.includes('windows_runtime_files'),
    updater.includes('WebView2Loader.dll'),
    !updater.includes('scripts/operations/'),
    !updater.includes('scripts/containers/'),
    updater.includes('La actualización Windows está incompleta')
].every(Boolean));
check('ConPTY solo se considera listo con DLL y host', windowsPlatform.includes('conpty.dll') && windowsPlatform.includes('OpenConsole.exe') && windowsPlatform.includes('dll.is_file() && host.is_file()'));
check('Cargo compara el contenido de ConPTY y no solo el tamaño', cargoBuild.includes('same_contents') && cargoBuild.includes('std::fs::read(a)') && !cargoBuild.includes('same_size'));
const dependenciesPanel = read('src/components/DependenciesPanel.svelte');
const settingsPanel = read('src/components/SettingsPanel.svelte');
const commonPanel = read('src/components/Panel.svelte');
const installCommands = read('src-tauri/src/packages/commands.rs');
const terminalTabs = read('src-tauri/src/terminal/tabs.rs');
const windowsIntegration = read('src-tauri/src/platform/windows_integration.rs');
check('Contador de dependencias cuenta entradas visibles y no acciones internas', dependenciesPanel.includes('visibleComponentCount') && dependenciesPanel.includes('groups.reduce') && !dependenciesPanel.includes('count={refreshing ? undefined : actions.length}'));
check('Contador de dependencias explica su significado al usuario', dependenciesPanel.includes("deps.visibleComponents") && commonPanel.includes('countLabel') && commonPanel.includes('aria-label={countLabel}'));
check('El catálogo inicial de dependencias es ligero y las sondas son explícitas',
    installCommands.includes('pub fn install_catalog')
        && installCommands.includes('pub fn install_check')
        && installCommands.includes('DetectionDepth::Catalog')
        && installCommands.includes('DetectionDepth::Full')
        && dependenciesPanel.includes('api.loadInstallCatalog()')
        && dependenciesPanel.includes('api.checkInstallAction(anchor)'));
check('Las reaperturas de Dependencias no redetectan automáticamente',
    dependenciesPanel.includes('if (!force && refreshedAt > 0)')
        && dependenciesPanel.includes('force\n            ? api.refreshInstallActions()')
        && dependenciesPanel.includes(': api.loadInstallCatalog()')
        && dependenciesPanel.includes('refreshInFlight === request'));
check('Dependencias se organiza por secciones de uso y no como una lista plana',
    dependenciesPanel.includes('SECTION_GROUPS')
        && dependenciesPanel.includes("id: 'environments'")
        && dependenciesPanel.includes("id: 'development'")
        && dependenciesPanel.includes("id: 'platforms'")
        && dependenciesPanel.includes('const sections = $derived.by')
        && dependenciesPanel.includes('data-testid="dependency-sections"')
        && dependenciesPanel.includes('data-testid="dependency-section"'));
check('Dependencias confirma y muestra los menús secuencialmente',
    dependenciesPanel.includes('confirmedSectionIds')
        && dependenciesPanel.includes('visibleSections')
        && dependenciesPanel.includes('async function revealSections')
        && dependenciesPanel.includes('requestAnimationFrame')
        && dependenciesPanel.includes('data-testid="dependency-detection-progress"'));
check('Cada grupo de dependencias explica su contenido antes de desplegarlo',
    dependenciesPanel.includes('function groupDescription')
        && dependenciesPanel.includes('class="group-heading"')
        && dependenciesPanel.includes('groupDescription(group.key)'));

const terminalPane = read('src/components/TerminalPane.svelte');
const indexHtml = read('index.html');
check('El primer frame del WebView ya nace oscuro',
    indexHtml.includes('<meta name="color-scheme" content="dark">')
        && indexHtml.includes('background: #080808')
        && indexHtml.includes('html, body, #app'));
check('Banner y código comparten un único xterm sin superposición',
    terminalPane.includes('data-testid="terminal-host"')
        && terminalPane.includes('term.open(terminalHost)')
        && !terminalPane.includes('banner-header'));
check('El cursor mantiene una capa visible en paneles sin foco',
    terminalPane.includes('cursorInactiveStyle')
        && terminalPane.includes('xterm-cursor-layer')
        && terminalPane.includes('term.refresh(0, Math.max(0, term.rows - 1))'));
check('El banner se imprime como salida PTY normal',
    terminalTabs.includes('initial_banner: true')
        && terminalTabs.includes('Outbound::Data')
        && terminalTabs.includes('print_banner'));
check('El resize solo ajusta xterm y no repinta automáticamente',
    terminalPane.includes('api.resize(tabId, cols, rows, fullScreenApp)')
        && !terminalPane.includes('api.refreshBanner'));
check('El resize conserva el anclaje al prompt al envolver líneas largas',
    terminalPane.includes('const wasAtBottom = bufferBeforeResize.viewportY')
        && terminalPane.includes('if (wasAtBottom) term.scrollToBottom()'));
check('Clear borra el historial sin reiniciar el cursor y el E2E lo repite',
    app.includes("term.write('\\x1b[2J\\x1b[3J', resolve)")
        && !app.includes('term.clear()')
        && !terminalPane.includes('term.clear()')
        && !terminalPane.includes('term.write(`\\x1b[2J')
        && !app.includes('term.reset()')
        && read('tests/e2e/smoke.mjs').includes('assertClearKeepsInputOnPromptRow')
        && read('tests/e2e/smoke.mjs').includes("recordEvent('clear-prompt-row', { attempts"));
check('El E2E rechaza prompts que conservan el wrap de un tamaño anterior',
    read('tests/e2e/smoke.mjs').includes('assertPromptReflowsAfterResize')
        && read('tests/e2e/smoke.mjs').includes("recordEvent('prompt-resize-reflow'"));
check('Los espacios finales de una fila no ensanchan la rejilla (PROMPT_SP) y el E2E horizontal lo exige',
    terminalPane.includes('const logicalTextColumns = Array.from(text.trimEnd()).length;')
        && read('tests/e2e/smoke.mjs').includes("recordEvent('horizontal-blank-padding'"));
check('Limpiar desde la paleta espera al final de la macro de cmd (banner y prompt con el cursor), no a un prompt intermedio',
    read('tests/e2e/smoke.mjs').includes("recordEvent('palette-clear-wait'")
        && read('tests/e2e/smoke.mjs').includes('(!clearReprintsBanner || banner)'));
check('Los menús de idioma y de entornos caben en la ventana con cualquier tamaño de interfaz (scroll y vh/vw entre --ui-scale)',
    read('src/components/Toolbar.svelte').includes('max-height: calc(100vh / var(--ui-scale, 1) - var(--toolbar-size, 40px) - 6px - 10px)')
        && read('src/components/Toolbar.svelte').includes('max-height: min(calc(70vh / var(--ui-scale, 1)), 480px)')
        && read('tests/e2e/smoke.mjs').includes("recordEvent('ui-scale-menus'")
        && read('tests/e2e/smoke.mjs').includes("['idioma', '.lang-btn', '.lang-menu', '.lang-backdrop']"));
check('Desde cmd, los scripts de PowerShell del panel van en un .ps1 de la sesión (cmd partía las comillas y las tuberías)',
    read('src-tauri/src/packages/commands.rs').includes('ShellKind::Cmd => cmd_powershell_command(ps_command, cmd_script_dir().as_deref())')
        && read('src-tauri/src/packages/commands.rs').includes('fn desde_cmd_el_script_con_comillas_y_tuberias_corre_entero_con_su_codigo_de_salida()')
        && !read('src-tauri/src/packages/commands.rs').includes('format!("powershell -NoProfile -ExecutionPolicy Bypass -Command \\"{ps_command}\\"")'));
check('Un framework ausente sigue instalable aunque su runtime exista (manda la sonda propia)',
    read('src-tauri/src/packages/commands.rs').includes('fn un_framework_ausente_sigue_instalable_aunque_su_runtime_exista()')
        && read('src-tauri/src/packages/commands.rs').includes('action.installed = if action.check_cmd.is_some() {'));
check('clear en cmd es una sola línea con & (sin $T ni prompts intermedios) y el archivo de macros la deja sin escapar',
    read('src-tauri/src/terminal/aliases.rs').includes('let separator = if inside_doskey_macro { "^&" } else { "&" };')
        && /\.replace\("%%", "%"\)\s*\.replace\("\^&", "&"\)/.test(read('src-tauri/src/terminal/aliases.rs'))
        && read('src-tauri/src/terminal/aliases.rs').includes('"clear en una sola línea, sin prompts intermedios: {clear}"'));
check('Carpeta propia: vista propia con carpeta por categoría, interruptor por elemento, traer lo instalado con diario, MSI bloqueado y exportar/importar',
    read('src-tauri/src/config/store_adopt.rs').includes('fn copiar_mezcla_sin_pisar_y_comprueba_cada_archivo()')
        && read('src-tauri/src/config/store_adopt.rs').includes('fn importar_dice_que_falta_y_que_no_conoce_este_catalogo()')
        && read('src-tauri/src/config/store_adopt.rs').includes('"Instalado con MSI: sus actualizaciones fallan si su carpeta es una unión')
        && read('src-tauri/src/config/store_adopt.rs').includes('.wterminal-antes')
        && read('src-tauri/src/lib.rs').includes('store_adopt::store_adopt_candidates,')
        && read('src-tauri/src/config/toolchain_store.rs').includes('pub fn sync_layout(preferences: &crate::preferences::Preferences)')
        && read('src-tauri/src/config/toolchain_store.rs').includes('pub fn clink_profile_in_store(default_dir: &Path)')
        && read('src/components/StorePanel.svelte').includes('data-testid="store-adopt-confirm"')
        && read('src/App.svelte').includes("} else if (panel === 'store') {")
        && read('tests/e2e/smoke.mjs').includes("recordEvent('store-view'"));
check('Mi GitHub completo: Actions (artefactos, workflows con entradas, secretos por stdin, variables, entornos), configuración, seguridad, comunidad, cuenta y vista grande',
    read('src-tauri/src/projects/gh_admin.rs').includes('fn el_valor_de_un_secreto_va_por_la_entrada_estandar_y_nunca_en_los_argumentos()')
        && read('src-tauri/src/projects/gh_admin.rs').includes('fn las_rutas_de_la_api_son_fijas_con_el_repositorio_validado()')
        && read('src-tauri/src/projects/gh_cli.rs').includes('pub fn run_args_with_input(')
        && read('src-tauri/src/infrastructure/process.rs').includes('pub fn run_with_timeout_capture_stdin(')
        && read('src-tauri/src/lib.rs').includes('projects::gh_admin::github_admin_action,')
        && read('src/components/GithubRepoManager.svelte').includes('data-testid="gh-manage-expand"')
        // El valor del secreto va en un textarea (conserva los saltos de línea
        // de una clave PEM) tapado como una contraseña mientras no se pida verlo.
        && read('src/components/GithubAdmin.svelte').includes('<textarea data-testid="gh-admin-secret-value" class="secret" class:masked={!showSecret}')
        && read('src/components/GithubAdmin.svelte').includes('let showSecret = $state(false);')
        && /textarea\.masked\s*\{\s*-webkit-text-security: disc;/.test(read('src/components/GithubAdmin.svelte'))
        && read('tests/e2e/smoke.mjs').includes("'El valor del secreto apareció en los argumentos de gh'")
        && read('tests/e2e/smoke.mjs').includes('mi-github-gestionar-vista-grande'));
check('Instalador modular: páginas de componentes al instalar y al desinstalar, first-run.json con ajustes y programas, y 15 idiomas',
    read('src-tauri/windows/installer/installer.nsi').includes('!insertmacro MUI_PAGE_COMPONENTS')
        && read('src-tauri/windows/installer/installer.nsi').includes('!insertmacro MUI_UNPAGE_COMPONENTS')
        // Las secciones de la plantilla no salen en la página, ni textos en inglés de NSIS.
        && read('src-tauri/windows/installer/installer.nsi').includes('Section "-un.WTerminal"')
        && !read('src-tauri/windows/installer/installer.nsi').includes('${GetSize}')
        && ['EarlyChecks', 'WebView2', 'Install'].every((name) => read('src-tauri/windows/installer/installer.nsi').includes(`Section "-${name}"`))
        && read('src-tauri/windows/installer/hooks.nsh').includes('FileOpen $0 "$INSTDIR\\first-run.json" w')
        && read('src-tauri/windows/installer/strings.nsh').includes('LangString wtProgramsIntro ${LANG_HINDI}')
        // Cada opción explica qué hace: la de integración a la vista y las demás al señalarlas.
        && read('src-tauri/windows/installer/installer.nsi').includes('Page custom WtIntegrationPage')
        && read('src-tauri/windows/installer/hooks.nsh').includes('!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN')
        && ['settings', 'programs'].every((list) => read(`src-tauri/windows/installer/${list}.nsh`).split('\n')
            .filter((line) => /^ {2}!insertmacro \$\{(?:DO|OPEN|CHOICE)\} .*"/u.test(line))
            .every((line) => /" "[^"]/u.test(line)))
        // 25-12: sin abrir WTerminal no hay ajustes ni integración, y se avisa.
        && read('src-tauri/windows/installer/installer.nsi').includes('!define MUI_PAGE_CUSTOMFUNCTION_SHOW WtFinishShow')
        && (read('src-tauri/windows/installer/strings.nsh').match(/LangString wtFinishNote /gu) ?? []).length === 15
        && read('src-tauri/tauri.windows.installer.conf.json').includes('"template": "windows/installer/installer.nsi"')
        && read('src-tauri/tauri.windows.installer.conf.json').includes('"Hindi": "windows/installer/Hindi.nsh"')
        && read('src-tauri/src/platform/first_run.rs').includes('fn el_informe_solo_ofrece_borrar_una_carpeta_propia_de_wterminal()')
        && read('src-tauri/src/platform/first_run.rs').includes('fn el_instalador_ofrece_todo_el_catalogo()')
        && read('src-tauri/src/platform/first_run.rs').includes('fn los_ajustes_del_instalador_existen_y_salen_como_de_fabrica()')
        && read('src-tauri/src/platform/first_run.rs').includes('fn el_desinstalador_ofrece_los_programas_de_la_carpeta_propia_que_sabe_quitar()')
        && read('src-tauri/src/platform/first_run.rs').includes('fn de_los_ajustes_del_instalador_solo_se_guarda_lo_que_cambia()')
        && read('src/App.svelte').includes('installQueue.start(programs')
        && read('src-tauri/src/lib.rs').includes('platform::first_run::pending();'));
{
    // Los números que dan la guía, el README y el informe son los de las listas.
    const settings = (read('src-tauri/windows/installer/settings.nsh').match(/^ {2}!insertmacro \$\{(?:DO\} "[^"]*"|CHOICE\}) \w+ "/gmu) ?? []).length;
    const programs = (read('src-tauri/windows/installer/programs.nsh').match(/^ {2}!insertmacro \$\{DO\} /gmu) ?? []).length;
    check(`La documentación dice cuánto ofrece el instalador (${settings} ajustes y ${programs} programas)`,
        ['documentacion/uso/instalacion/instalador-modular.md', 'documentacion/uso/instalacion/README.md', 'documentacion/arquitectura/diagramas/instalador-y-desinstalador.md']
            .every((file) => read(file).includes(`${settings} ajustes`) && read(file).includes(`${programs} programas`))
            && read('README.md').includes(`${programs} programas`));
}
// Revisión del 09-11 (C17, C21, C31-C36): «Borrar la carpeta propia» nunca
// hace RmDir /r de la raíz, solo de las subcarpetas que el informe da por
// borrables y con los nombres fijos de first_run::STORE_SUBDIRS; nunca una raíz
// de disco ni la carpeta personal; «Borrar los datos» respeta la carpeta propia
// que cuelga de %LOCALAPPDATA%\WTerminal; desinstalar borra first-run.json y
// olvida lo aplicado; con otra huella se aplica en los dos sentidos.
{
    const hooks = read('src-tauri/windows/installer/hooks.nsh');
    const template = read('src-tauri/windows/installer/installer.nsi');
    const firstRun = read('src-tauri/src/platform/first_run.rs');
    const subdirs = [...(firstRun.match(/pub const STORE_SUBDIRS[\s\S]*?\n\];/)?.[0] ?? '').matchAll(/\(Category::\w+, "([^"]+)"\)/g)].map((match) => match[1]);
    check('El desinstalador borra la carpeta propia por subcarpetas, respeta la carpeta propia al borrar los datos y olvida first-run',
        subdirs.length === 10
            && subdirs.every((name) => hooks.includes(`!insertmacro \${DO} "${name}"`))
            && !hooks.includes('RmDir /r "$WtStorePath"')
            && hooks.includes('RmDir /r "$WtStorePath\\${NAME}"')
            && hooks.includes('ReadINIStr $0 "${WT_REPORT}" "delete" "${NAME}"')
            && hooks.includes('${AndIf} $1 != $WtDataKeep')
            && hooks.includes('Delete "$INSTDIR\\first-run.json"')
            // Lo no marcado se queda: borrar pide la casilla o que esté vacía.
            && hooks.includes('${AndIfNot} ${SectionIsSelected} ${WtUn_${NAME}}')
            && template.includes('!define WT_REPORT "$PLUGINSDIR\\wterminal-uninstall-report.ini"')
            && hooks.includes('--wterminal-uninstall-report "${WT_REPORT}"')
            && hooks.includes('ReadINIStr $WtDataKeep "${WT_REPORT}" "data" "keep"')
            && hooks.includes('$(wtStoreKept): $0')
            && template.indexOf('Var WtDataKeep') < template.indexOf('Section "-un.WTerminal"')
            && firstRun.includes('real_path(root).parent().is_none()')
            && firstRun.includes('fn la_marca_no_basta_en_una_carpeta_con_otras_cosas_ni_en_una_raiz()')
            && firstRun.includes('fn solo_se_borra_lo_que_se_recupera_y_nunca_lo_que_hay_que_conservar()')
            && firstRun.includes('fn borrar_los_datos_respeta_la_carpeta_propia_que_cuelga_de_ellos()')
            && firstRun.includes('fn con_otra_huella_anterior_se_aplica_en_los_dos_sentidos()')
            && read('src-tauri/src/platform/mod.rs').includes('first_run::forget_applied()'));
}
// Tauri copia los customLanguageFiles añadiendo su propio BOM: con otro en el
// original, makensis lee «﻿;» como orden (09-11: «Invalid command»).
check('Los idiomas propios del instalador van sin BOM (Tauri pone el suyo al copiarlos) y con todas sus cadenas',
    ['German', 'Polish', 'Romanian', 'Hindi'].every((name) => { const text = read(`src-tauri/windows/installer/${name}.nsh`); return !text.startsWith('\uFEFF') && [...read('src-tauri/windows/installer/Polish.nsh').matchAll(/^LangString (\S+)/gmu)].every(([line]) => text.includes(`\n${line} `)); }));
check('La integración Windows registra y consume rutas de archivos',
    read('src-tauri/src/platform/explorer_menus.rs').includes('Software\\Classes\\*\\shell\\WTerminal')
        && read('src-tauri/src/platform/explorer_menus.rs').includes('fn cada_orden_la_entiende_el_contrato_y_abre_en_su_carpeta()')
        && read('src-tauri/src/app/open_contract.rs').includes('"--open-path"')
        && read('src-tauri/src/lib.rs').includes('app::open_contract::parse_cli('));
// 11-12: la integración de la terminal con Windows y su contrato público
// (documentacion/sistema/integracion-con-windows).
{
    const contract = read('src-tauri/src/app/open_contract.rs');
    const external = read('src-tauri/src/app/external_open.rs');
    const pipe = read('src-tauri/src/platform/windows/control_pipe.rs');
    const handoff = read('src-tauri/src/terminal/handoff.rs');
    const pty = read('src-tauri/src/terminal/pty.rs');
    const tabs = read('src-tauri/src/terminal/tabs.rs');
    const extras = read('src-tauri/src/platform/windows_shell_extras.rs');
    const programs = read('src-tauri/src/config/programs.rs');
    const readme = docs;
    check('El contrato público tiene versión, órdenes estables y una URL que nunca ejecuta ni eleva',
        contract.includes('pub const CONTRACT_VERSION: u32 = 1;')
        && ['"open" =>', '"run" =>', '"edit" =>', '"ping" =>', '"adopt" =>', '"handoff-launch" =>', '"integration" =>'].every((verb) => contract.includes(verb))
        && contract.includes('// Lo que ejecutaría o elevaría: nunca desde una URL.')
        && contract.includes('fn una_url_abre_pestanas_pero_nunca_ejecuta_ni_eleva()')
        && contract.includes('fn las_lineas_json_de_la_tuberia_van_y_vuelven()'));
    check('La tubería de control es solo del usuario, la elevada es de integridad alta y el cliente comprueba al servidor',
        pipe.includes('format!("D:P(A;;GA;;;SY)(A;;GA;;;{sid})")')
        && pipe.includes('sddl.push_str("S:(ML;;NWNR;;;HI)");')
        && pipe.includes('PIPE_REJECT_REMOTE_CLIENTS')
        && pipe.includes('FILE_FLAG_FIRST_PIPE_INSTANCE')
        && pipe.includes('verify_server(&file)?;')
        && pipe.includes('.security_qos_flags(SECURITY_IDENTIFICATION_QOS)')
        && pipe.includes('fn una_peticion_va_y_vuelve_por_una_tuberia_de_verdad()'));
    check('La elevación del contrato siempre pasa por el UAC y las pruebas no se quedan la tubería real',
        external.includes('if request.admin && !elevated {')
        && external.includes('if request.admin && !is_elevated() {')
        && external.includes('crate::platform::run_elevated(&exe, &args, &directory)')
        && external.includes('if automated() && std::env::var_os(control_pipe::PIPE_ENV).is_none() {')
        && external.includes('pub const EXTERNAL_OPEN_EVENT: &str = "external-open";'));
    check('Varias WTerminal en el mismo instante se abren por turnos: WebView2 es común y una podía quedarse sin enseñar la ventana',
        read('src-tauri/src/lib.rs').includes('app::external_open::dispatch_in_turn(cli)')
        && read('src-tauri/src/app/startup.rs').includes('fn dos_ventanas_se_abren_por_turnos()')
        && read('tests/e2e/smoke.mjs').includes('await exerciseSimultaneousStarts()'));
    check('La terminal recibe consolas traspasadas (handoff) con la señal de tamaño de ConPTY, probado con una pseudoconsola de verdad',
        handoff.includes('pub const PTY_SIGNAL_RESIZE_WINDOW: u16 = 8;')
        && handoff.includes('startup.StartupInfo.dwFlags = STARTF_USESTDHANDLES;')
        && handoff.includes('fn una_consola_de_verdad_se_traspasa_a_una_sesion_de_pestana()')
        && pty.includes('Adopted {') && pty.includes('pub fn adopt<E, X>(')
        && tabs.includes('pub fn create_adopted_tab(')
        && read('tests/e2e/smoke.mjs').includes("'handoff-launch', '--title', 'Traspaso E2E'"));
    const menus = read('src-tauri/src/platform/explorer_menus.rs');
    const scripts = read('src-tauri/src/platform/script_associations.rs');
    const legacy = read('src-tauri/src/platform/windows_shell_legacy.rs');
    const defaultTerminal = read('src-tauri/src/platform/default_terminal.rs');
    const runnerTests = read('src-tauri/src/scripts/runners/tests.rs');
    const shellTests = read('src-tauri/src/platform/shell_probe/tests.rs');
    check('Las extensiones del Explorador son las de la tabla de lo que se sabe ejecutar, cada una con su ejemplo y su orden en cada shell',
        scripts.includes('use crate::scripts::runners::{runner_for, Group, FILE_RUNNERS};')
        && !extras.includes('SCRIPT_EXTENSIONS')
        && ['cada_fila_tiene_su_ejemplo', 'cada_fila_da_una_orden_en_cada_shell', 'cada_grupo_tiene_nombre_y_alguna_extension', 'lo_que_falta_se_ofrece_instalar_con_el_catalogo', 'cada_tipo_se_ejecuta_de_verdad'].every((name) => runnerTests.includes(`fn ${name}()`))
        && read('package.json').includes('"test:runners"'));
    check('Explorador, buscador y scripts: cada verbo por separado, sin tocar lo de otras aplicaciones, escudo en administrador y limpieza al desinstalar',
        scripts.includes('Software\\Classes\\SystemFileAssociations\\.{ext}\\shell\\{verb}')
        && ['el_doble_clic_se_propone_sin_tocar_el_programa_que_ya_lo_abre', 'encender_y_apagar_deja_el_registro_como_estaba', 'lo_de_una_copia_que_ya_no_existe_pasa_a_esta', 'al_desinstalar_una_copia_se_queda_lo_de_la_otra_que_existe'].every((name) => scripts.includes(`fn ${name}()`))
        && ['cada_parte_se_enciende_y_se_apaga_sin_dejar_nada', 'lo_que_el_usuario_quito_a_mano_no_vuelve', 'al_desinstalar_se_va_lo_de_esta_copia_y_lo_de_las_que_no_existen'].every((name) => menus.includes(`fn ${name}()`))
        && menus.includes('"HasLUAShield"')
        && extras.includes('pub const SEARCH_SHORTCUT: &str = "WTerminal.lnk";')
        && extras.includes('fn la_primera_vez_se_enciende_todo_y_al_desinstalar_no_queda_nada()')
        && read('src-tauri/src/platform/mod.rs').includes('windows_integration::uninstall_cleanup()')
        && read('src/components/WindowsIntegrationSettings.svelte').includes('settings-integration-assoc-'));
    {
        const table = read('src-tauri/src/scripts/runners.rs').match(/pub static FILE_RUNNERS[\s\S]*?\n\];/u)?.[0] ?? '';
        const known = [...table.matchAll(/\b(?:launcher|command|build)\("(\w+)"/gu)].map((match) => match[1]).sort();
        const page = read('documentacion/sistema/integracion-con-windows/explorador-buscador-y-asociaciones.md');
        const listed = [...(page.match(/\| Grupo \| Extensiones \|[\s\S]*?\n\n/u)?.[0] ?? '').matchAll(/`\.(\w+)`/gu)].map((match) => match[1]).sort();
        check('La documentación lista las extensiones de la tabla, ni una más ni una menos',
            known.length > 100 && JSON.stringify(known) === JSON.stringify(listed) && page.includes(`Son ${known.length};`));
    }
    check('La terminal predeterminada se prueba de verdad en el E2E y el registro vuelve a como estaba',
        read('tests/e2e/smoke.mjs').includes('async function exerciseDefaultTerminal()')
        && read('tests/e2e/smoke.mjs').includes('await restoreDefaultTerminal();')
        && read('scripts/test-installer.mjs').includes("step('Registro del usuario sin restos de la integración'"));
    check('Ninguna versión escribe la elección del usuario (UserChoice), y lo que tocaban las anteriores vuelve a su sitio',
        !existsSync(new URL('../src-tauri/src/platform/user_choice_hash.rs', import.meta.url))
        && legacy.includes('fn deshacer_deja_los_tipos_de_archivo_de_los_demas_como_estaban()')
        && legacy.includes('fn la_eleccion_que_hizo_el_usuario_despues_no_se_toca()')
        && legacy.includes('fn al_actualizar_queda_encendido_lo_mismo_sin_tocar_a_los_demas()'));
    check('La terminal predeterminada se enciende, se repara y se quita devolviendo lo que había',
        ['encenderla_y_apagarla_deja_todo_como_estaba', 'si_despues_se_eligio_otra_terminal_se_queda_esa', 'se_repara_lo_que_borro_un_antivirus', 'al_desinstalar_no_queda_nada_de_esta_copia', 'el_registro_lleva_servidor_proxy_y_las_cinco_interfaces'].every((name) => defaultTerminal.includes(`fn ${name}()`)));
    check('La integración se prueba en el Explorador de verdad, extensión a extensión, y la build no sigue si falla',
        ['cada_extension_tiene_su_entrada_y_sale_en_abrir_con', 'un_archivo_llega_entero_desde_el_menu_abrir_con_y_doble_clic', 'las_carpetas_y_los_discos_se_abren_en_su_sitio', 'la_extension_de_otra_aplicacion_la_decide_el_usuario', 'los_bat_y_cmd_se_siguen_ejecutando_sin_preguntar', 'sin_su_ejecutable_lo_de_los_demas_sigue_funcionando', 'al_quitarla_el_explorador_queda_como_estaba'].every((name) => shellTests.includes(`fn ${name}()`))
        && read('package.json').includes('"test:windows-shell": "node scripts/test-windows-shell.mjs"')
        && read('windows/build-stages.ps1').includes('scripts/test-windows-shell.mjs'));
    check('El perfil .ps1 propio de WTerminal es la vía de integración con PowerShell',
        programs.includes('pub const PS_INTEGRATION_ID: &str = "wterminalIntegration";')
        && programs.includes('("powershell", PS_INTEGRATION_ID, "true"),')
        && programs.includes('fn el_perfil_de_wterminal_se_carga_con_una_sola_linea()'));
    check('La documentación describe el contrato para el sistema y el E2E lo recorre',
        readme.includes('## Integración con Windows: contrato para el sistema')
        && ['wterminal open', 'wterminal adopt', 'ITerminalHandoff', 'DelegationConsole', 'PTY_SIGNAL_RESIZE_WINDOW', 'WTERMINAL_PIPE'].every((marker) => readme.includes(marker))
        && read('tests/e2e/suites.mjs').includes("id: 'external-open'")
        && read('tests/e2e/smoke.mjs').includes("process.env.E2E_EXTERNAL_OPEN_ONLY === '1' && process.platform === 'win32'"));
}

const smoke = read('tests/e2e/smoke.mjs');

// 20-12: lo nuevo de este día, con su prueba (Romen: «añadir o mejorar tests
// de las funciones, ajustes y popups nuevos»).
{
    const dialog = read('src/components/MissingToolDialog.svelte');
    const state = read('src/lib/appState.svelte.ts');
    const appShell20 = read('src/App.svelte');
    check('El popup de herramienta que falta tiene Sí, No, Más tarde y No volver a mostrar, y el E2E de avisos pulsa los tres que no instalan',
        ['missing-tool-yes', 'missing-tool-no', 'missing-tool-later', 'missing-tool-never-dialog'].every((id) => dialog.includes(`data-testid="${id}"`))
            && dialog.includes('api.runInstallAction(')
            && state.includes('offerToolInstall(suggestion: ToolSuggestion')
            && appShell20.includes("kind === 'missingTool' || kind === 'missingToolUnasked'")
            && smoke.includes("results.push({ id: 'missing-tool-dialog', no: true, later: true, never: true });"));
    check('Tras una instalación lanzada desde la app se vuelve a detectar la herramienta y los entornos',
        state.includes('noteCommandFinished(tabId: string, exitCode')
            && state.includes('redetectAfterInstall(')
            && state.includes('autoDetectAfterInstall === false')
            && read('src/components/TerminalPane.svelte').includes('app.noteCommandFinished(tabId, record.exitCode);')
            && read('src/lib/api.ts').includes('INSTALL_STARTED_EVENT')
            && /^autoDetectAfterInstall = true$/mu.test(read('src-tauri/default_settings.toml')));
    check('El recorrido de Ajustes cambia, comprueba y restaura cada ajuste y deja todo como estaba',
        smoke.includes("const settingsWalkthroughOnly = process.env.E2E_SETTINGS_WALKTHROUGH_ONLY === '1';")
            && smoke.includes('El recorrido dejó ajustes cambiados')
            && smoke.includes('Ajustes vuelve arriba al cambiar de pestaña')
            && read('tests/e2e/suites.mjs').includes("id: 'settings-walkthrough'"));
    check('El aviso del perfil portable distingue el perfil automático de los propios y el E2E lo fuerza',
        appShell20.includes('data-testid="profile-offer-auto"')
            && appShell20.includes("kind === 'portableProfileAuto'")
            && smoke.includes("results.push({ id: 'profile-offer-auto', dismiss: true });"));
    // Perfiles por partes (20-12).
    const tauriRuntimeEarly20 = read('src-tauri/src/lib.rs');
    const profileParts20 = read('src-tauri/src/app/profile_parts.rs');
    const profileCommands20 = read('src-tauri/src/app/commands.rs');
    check('El perfil se guarda por partes (ajustes, plugins, programas, proyectos, biblioteca) con su versión 2',
        profileParts20.includes('pub const PROFILE_PARTS: [&str; 5] = ["settings", "plugins", "programs", "projects", "library"];')
            && profileParts20.includes('pub const SCHEMA_VERSION: u64 = 2;')
            && profileCommands20.includes('fn profile_document(')
            && profileCommands20.includes('document["parts"] = serde_json::json!(written);'));
    check('Importar un perfil solo cambia los ajustes que trae y nunca pisa un script de la Biblioteca',
        profileParts20.includes('pub fn settings_patch(')
            && profileParts20.includes('fn la_biblioteca_se_guarda_y_se_restaura_sin_pisar_nada')
            && profileCommands20.includes('profile_parts::settings_patch('));
    check('Importar un perfil dice qué programas faltan y la interfaz los instala de uno en uno, a la vista',
        profileCommands20.includes('crate::store_adopt::missing_actions(')
            && read('src/components/ProfileImport.svelte').includes('data-testid="profile-import-install-all"')
            && read('src/lib/install-queue.svelte.ts').includes('api.INSTALL_FINISHED_EVENT'));
    // La instalación real (20-12): Python recién instalado y el acceso de la Store.
    const consoleUi20 = read('src-tauri/src/terminal/console_ui.rs');
    const pathEnv20 = read('src-tauri/src/infrastructure/path_env.rs');
    const packageCommands20 = read('src-tauri/src/packages/commands.rs');
    check('Lo nuevo del PATH entra delante de los accesos de la Microsoft Store, en la pestaña y en la app',
        consoleUi20.includes("-like '*\\\\Microsoft\\\\WindowsApps'")
            && consoleUi20.includes('$wtList.InsertRange($wtAt, $wtNew)')
            && pathEnv20.includes('fn is_store_aliases_dir(')
            && pathEnv20.includes('fn lo_nuevo_del_path_va_delante_de_los_accesos_de_la_store'));
    check('Un framework de Python sin Python instala antes Python, sin contar el acceso de la Store',
        packageCommands20.includes('.strip_prefix("module:")')
            && packageCommands20.includes('fn un_modulo_sin_su_interprete_pide_el_interprete')
            && packageCommands20.includes("$_.Source -notmatch 'WindowsApps'"));
    check('Kotlin con un Java 8 delante avisa en vez de fallar',
        read('src-tauri/src/packages/actions.rs').includes('$kotlinRc = $LASTEXITCODE'));
    check('GHCup instala en la misma consola, sin ventana MinGW aparte que espere una tecla',
        read('src-tauri/src/packages/actions.rs').includes('-Interactive -InBash -DisableCurl @wtGhcup'));
    check('Octave y LLVM entran en el PATH de la app aunque su instalador no los añada',
        read('src-tauri/src/packages/program_paths.rs').includes('fn octave_y_llvm_entran_por_su_registro_o_su_carpeta_propia'));
    check('Pest pide PHPUnit a la vez para que Composer ajuste su restricción',
        read('src-tauri/src/packages/actions.rs').includes('"pestphp/pest" => &["phpunit/phpunit"]'));
    check('Las gemas y LuaRocks dejan su carpeta de programas en el PATH del usuario',
        read('src-tauri/src/packages/actions.rs').includes('fn user_path_append(')
            && read('src-tauri/src/packages/actions.rs').includes('const LUAROCKS_INTERPRETER_FIX'));
    check('pub y los escripts de Mix van al PATH desde la carpeta propia',
        read('src-tauri/src/config/toolchain_store.rs').includes('Bin::Sub("escripts")')
            && read('src-tauri/src/config/toolchain_store.rs').includes('("pub", &["PUB_CACHE"])'));
    check('Las carpetas bin de la carpeta propia que aparecen al instalar entran en el PATH sin reiniciar',
        read('src-tauri/src/config/toolchain_store.rs').includes('pub fn refresh_bin_dirs()')
            && read('src-tauri/src/packages/commands.rs').includes('crate::config::toolchain_store::refresh_bin_dirs();'));
    check('El aviso de actualizaciones pregunta a todos los orígenes y lanza la acción de cada uno',
        read('src-tauri/src/updater/package_updates.rs').includes('pub fn check_all(')
            && read('src-tauri/src/updater/package_updates.rs').includes('fn cada_consulta_es_de_solo_lectura')
            && read('src-tauri/src/updater/commands.rs').includes('package_updates::check_all(')
            && read('src/App.svelte').includes('function packageUpdateAction(status: PackageUpdateStatus)')
            && read('src/App.svelte').includes('data-testid={`package-update-source-${source.id}`}')
            && read('src-tauri/src/packages/actions/updates.rs').includes('"scoop-update-all"')
            && read('documentacion/uso/configuracion/avisos.md').includes('### 12.8 Actualizaciones de los programas, de todos los orígenes'));
    // 21-12 (Romen: «que la terminal me avisase de actualizaciones de otros
    // proyectos y releases de GitHub… No quiero que haga las releases»).
    check('El aviso de proyectos solo mira (git ls-remote, sin fetch ni pull) y descarga lo que encontró el backend',
        read('src-tauri/src/projects/release_watch.rs').includes('fn check_clones(')
            && read('src-tauri/src/projects/release_watch.rs').includes('"ls-remote"')
            && !read('src-tauri/src/projects/release_watch.rs').includes('"fetch"')
            && !read('src-tauri/src/projects/release_watch.rs').includes('"pull"')
            && read('src-tauri/src/projects/commands.rs').includes('pub fn projects_updates_download(')
            && read('src-tauri/src/projects/commands.rs').includes('project_release_update(')
            && read('src/App.svelte').includes('data-testid="project-update-never"')
            && read('tests/e2e/smoke.mjs').includes("{ kind: 'projectUpdates', id: 'project-update', key: 'checkProjectUpdatesOnStartup' }")
            && read('documentacion/uso/proyectos-y-github/releases.md').includes('### 8.1 Aviso de versiones nuevas'));
    check('El JDK del catálogo se detecta por javac: un JRE suelto no lo da por instalado',
        read('src-tauri/src/packages/actions.rs').includes('..win("winget-java", "Java (JDK)", "javac", "EclipseAdoptium.Temurin.21.JDK", Some("javac -version")'));
    check('Las variables nuevas de un instalador llegan a la pestaña y a la app sin pisar ninguna',
        read('src-tauri/src/terminal/console_ui.rs').includes('const NEW_VARIABLES_PS')
            && read('src-tauri/src/platform/windows/path.rs').includes('fn persistent_new_variables'));
    check('dotnet tool usa nuget.org cuando el NuGet.Config del usuario no tiene orígenes',
        packageCommands20.includes('fn with_nuget_source(')
            && packageCommands20.includes('fn sin_origenes_de_nuget_dotnet_tool_usa_nuget_org'));
    check('Los comandos del perfil por partes están registrados',
        tauriRuntimeEarly20.includes('commands::profile_inspect,')
            && tauriRuntimeEarly20.includes('commands::profile_missing_programs,'));
}
const e2eReportVerifier = read('scripts/verify-e2e-report.mjs');
const tauriRuntime = read('src-tauri/src/lib.rs');
const tauriConfig = JSON.parse(read('src-tauri/tauri.conf.json'));
for (const marker of [
    'E2E_BINARY',
    'tauri-driver',
    'toolbar-settings',
    '[role="dialog"]',
    '.operations',
    '.xterm',
    '.side-toggle.panes',
    '/window/rect',
    'sessionId'
]) check(`Smoke E2E cubre ${marker}`, smoke.includes(marker));
check('Smoke E2E prueba los comandos internos', smoke.includes(':help') && smoke.includes(':alias'));
check('Smoke E2E exige redimensionado nativo en Windows y Linux',
    smoke.includes('resizeWindowAndAssertTransition')
        && smoke.includes("markPhase('redimensionado nativo multiplataforma')")
        && smoke.includes("recordEvent('native-window-resize'")
        && smoke.includes('ptyDimensionsChanged')
        && smoke.includes('hyprland-resizeactive-fallback')
        && smoke.includes("'resizeactive', 'exact'")
        && smoke.includes('window-resize-${process.platform}-${captureLabel}'));
check('E2E completo arrastra el ratón, verifica el resaltado visible y conserva una captura',
    smoke.includes("markPhase('selección de texto mediante arrastre real')")
        && smoke.includes('verifyMouseDragSelection')
        && smoke.includes("captureScreenshot('mouse-selection-drag')")
        && e2eReportVerifier.includes("type === 'terminal-mouse-selection'"));
check('E2E verifica salida PTY repintada sin cambiar layout y conserva captura',
    smoke.includes('terminalOutputRefreshSnapshot()')
        && smoke.includes("captureScreenshot('pty-output-repaint-no-layout-event')")
        && smoke.includes("recordEvent('terminal-output-repaint'")
        && e2eReportVerifier.includes("type === 'terminal-output-repaint'")
        && read('scripts/test-e2e-report.mjs').includes('missing-terminal-output-repaint'));
check('El repintado PTY se agrupa, refresca filas y se recupera al volver de segundo plano',
    read('src/lib/terminal-render.ts').includes('terminal.refresh(0, rows - 1)')
        && read('scripts/test-frontend-logic.mjs').includes('las salidas del mismo frame se agrupan por terminal')
        && read('src/App.svelte').includes('scheduleTerminalRefresh(settled')
        && read('src/components/TerminalPane.svelte').includes('function refreshAfterWindowResume()'));
check('El verificador E2E rechaza informes sin resize nativo sincronizado',
    e2eReportVerifier.includes("type === 'native-window-resize'")
        && e2eReportVerifier.includes('nativeChanged')
        && e2eReportVerifier.includes('viewportChanged')
        && e2eReportVerifier.includes('ptyChanged')
        && e2eReportVerifier.includes('window-resize-'));
check('Smoke E2E conserva capturas de la organización de Dependencias',
    smoke.includes("captureScreenshot('dependencias-secciones-plegadas')")
        && smoke.includes("captureScreenshot('dependencias-plataforma-desplegada')"));
check('Smoke E2E prueba varias shells con comandos reales y restaura la shell inicial',
    smoke.includes("markPhase('cambio de shell')")
        && smoke.includes('exerciseShellMatrix')
        && smoke.includes('environment-probe')
        && smoke.includes('environment-probe-skipped')
        && smoke.includes('probeOutputMarkerRows(output ?? \'\', probe.command, marker)')
        && read('scripts/e2e-environment-probes.mjs').includes('probeOutputContainsMarker')
        && read('scripts/e2e-environment-probes.mjs').includes('probeOutputMarkerRows')
        && smoke.includes('environment-shell-matrix')
        && smoke.includes('environment-switch-restore')
        && smoke.includes('availableOptions.map')
        && smoke.includes('safeEnvironmentMarker')
        && smoke.includes('document.activeElement === arguments[0]')
        && smoke.includes("return 'verified-pointer-fallback'")
        && smoke.includes('terminalFocusMethod')
        && smoke.includes("id === 'wine-cmd'")
        && !read('src-tauri/src/environments/languages.rs').includes('id: "kotlin"')
        && read('scripts/test-e2e-environment-probes.mjs').includes("!allLanguageIds.includes('kotlin')")
        && smoke.includes('originalCaptureLabel')
        && smoke.includes('shell-matrix-${process.platform}-original-selected')
        && toolbar.includes('data-testid="environment-option"'));
check('La matriz compara el nombre visible de la shell sin estrellas ni adornos del selector',
    smoke.includes('.env-copy strong')
        && smoke.includes('.env-select .env-current')
        && smoke.includes('normalizeLabel'));
check('Las sondas de entorno cubren todos los REPL del catálogo o explican un descarte seguro',
    packageJson.scripts?.['test:e2e-environment-probes'] === 'node scripts/test-e2e-environment-probes.mjs'
        && read('scripts/e2e-environment-probes.mjs').includes('serviceBackedRepls')
        && read('scripts/test-e2e-environment-probes.mjs').includes('allLanguageIds.length, 88')
        && read('scripts/test-e2e-environment-probes.mjs').includes("!allLanguageIds.includes('mercury')")
        && read('scripts/test-e2e-environment-probes.mjs').includes('probeOutputHasResultBeforeMarker')
        && smoke.includes('rawTerminalTextWithin(horizontalCell)')
        && e2eReportVerifier.includes('availableIds.some((id) => !accountedIds.includes(id))'));
check('La matriz reconoce prompts especiales de shells y REPLs, con edición de entrada probada',
    read('scripts/e2e-environment-probes.mjs').includes('interactiveReplShellIds')
        && smoke.includes("probe?.kind === 'repl'")
        && smoke.includes("id === 'lang:forth'")
        && smoke.includes("replLanguage === 'groovy'")
        && smoke.includes('input-ready-no-prompt')
        && read('src/lib/terminal-prompt.ts').includes('export function replLanguageId')
        && smoke.includes('startupHintVisible')
        && e2eReportVerifier.includes('startupHintCapture === \'shell-lang-forth-startup-help\'')
        && read('src/components/TerminalPane.svelte').includes('interactiveReplPromptIsVisible')
        && read('src/components/TerminalPane.svelte').includes('interactiveReplInputLine')
        && read('src/components/TerminalPane.svelte').includes('interactiveReplBannerSignalsReady')
        && ['specialReplPrompts', 'tcl:', 'maxima:', 'duckdb:', "'common-lisp-sbcl':", "'swi-prolog':", 'forth:']
            .every((marker) => read('src/lib/terminal-prompt.ts').includes(marker))
        && read('scripts/test-frontend-logic.mjs').includes('prompt derecho')
        && read('scripts/test-frontend-logic.mjs').includes('el espejo omite el prompt y conserva la línea editable')
        && read('scripts/test-frontend-logic.mjs').includes('backend dumb sin prompt_toolkit'));
check('La actualización de AppImage vuelve a habilitar ejecución en Linux',
    read('src-tauri/src/updater/commands.rs').includes('make_appimage_executable')
        && read('src-tauri/src/updater/commands.rs').includes('permissions.set_mode(0o755)')
        && read('src-tauri/src/updater/commands.rs').includes('permisos_de_ejecucion_antes_de_instalarse'));
check('Cada fallo de la matriz de shells conserva captura, sigue con el resto y se declara al final',
    smoke.includes('captureScreenshot(`shell-${id}-failure`)')
        && smoke.indexOf('captureScreenshot(`shell-${id}-failure`)') < smoke.indexOf('let restored = currentId === originalId')
        && smoke.includes('deferredFailures.push(')
        && smoke.includes('E2E completo con ${deferredFailures.length} fallo(s)'));
check('Las líneas largas conservan el scroll horizontal único y no pierden texto',
    read('src/lib/terminal-columns.ts').includes('longestVisibleLogicalLineWidth')
        && read('src/lib/terminal-columns.ts').includes('requiredTerminalColumns')
        && read('src/components/TerminalPane.svelte').includes('longestVisibleLineWidth()')
        && read('src/components/TerminalPane.svelte').includes('terminalHost.dataset.horizontalTail = String(renderContentColumns > visibleCols);')
        && read('src/components/TerminalPane.svelte').includes('let clearPending = false;')
        && read('src/components/TerminalPane.svelte').includes("detail?.kind === 'clear'")
        && read('src/components/TerminalPane.svelte').includes("overflow-x', 'hidden'")
        && read('src/components/TerminalPane.svelte').includes('previousScrollLeft')
        && /overflow-x:\s*auto/.test(read('src/components/TerminalPane.svelte'))
        && read('scripts/test-frontend-logic.mjs').includes('el PTY recupera su ancho mínimo')
        && read('scripts/test-frontend-logic.mjs').includes('una línea antigua fuera de pantalla no fuerza columnas adicionales')
        && smoke.includes("recordEvent('terminal-columns-reclaim'")
        && e2eReportVerifier.includes("type === 'terminal-columns-reclaim'"));
check('El reflow conserva la anchura del eco histórico de un comando largo', (() => {
    const terminal = read('src/components/TerminalPane.svelte');
    const rowMeasure = terminal.slice(terminal.indexOf('const logicalDomColumns ='),
        terminal.indexOf('if (outputBurstWide', terminal.indexOf('const logicalDomColumns =')));
    return rowMeasure.includes("(row.textContent ?? '').trimEnd().length")
        && !rowMeasure.includes('isShellInputLine')
        && smoke.includes('rightCols < Math.min(16384, longestHistoricalRow + 2)');
})());
check('El E2E no deja ventanas grises huérfanas y valida el cierre de su grupo aislado',
    smoke.includes('detached: process.platform !== \'win32\'')
        && smoke.includes('process.kill(-groupId, 0)')
        && smoke.includes("recordEvent('e2e-process-cleanup'")
        && e2eReportVerifier.includes("type === 'e2e-process-cleanup'")
        && smoke.includes('await sendTerminalLine(reclaimScriptCommand, horizontalCell)')
        && smoke.includes('const reclaimScriptCommand = await printLinesCommand(reclaimOutputLines)')
        && smoke.includes('probeOutputMarkerRows(terminalText, reclaimScriptCommand, newestReclaimLine)')
        && smoke.includes('row.markerAfterEchoRemoval'));
check('Las sondas de reflow imprimen sus líneas sin arrancar otra PowerShell (type en Windows, /bin/sh fuera)', (() => {
    const helper = smoke.slice(smoke.indexOf('async function printLinesCommand('),
        smoke.indexOf('\n}\n', smoke.indexOf('async function printLinesCommand(')));
    return helper.includes("`${lines.join('\\r\\n')}\\r\\n`")
        && helper.includes('return `type "${reflowSimulationTextPath')
        && helper.includes('posixPrintfLinesScript(lines)')
        && smoke.includes('await sendTerminalLine(await printLinesCommand(REFLOW_SHELL_LINES))')
        && smoke.includes('await printLinesCommand([numericOutput])')
        && smoke.includes('await printLinesCommand([rangeOutput])')
        && smoke.includes('await sendTerminalLine(await printLinesCommand([output]))')
        && !smoke.includes('powershell.exe -NoLogo -NoProfile -File');
})());
check('Al terminar una salida, la reserva horizontal se decide con las filas del buffer y no con el DOM aún sin repintar', (() => {
    const terminal = read('src/components/TerminalPane.svelte');
    const idleStart = terminal.indexOf('function onTerminalOutputIdle(event: Event): void {');
    const idle = terminal.slice(idleStart, terminal.indexOf('\n    function ', idleStart + 1));
    const helperStart = terminal.indexOf('function viewportRowTexts(): string[] {');
    const helper = terminal.slice(helperStart, terminal.indexOf('\n    }\n', helperStart));
    return idleStart > 0 && helperStart > 0
        && helper.includes('buffer.getLine(row)?.translateToString(true)')
        && helper.includes('row < buffer.viewportY + term.rows')
        && idle.includes('const visibleRows = viewportRowTexts().map((text) => {')
        && !idle.includes(".xterm-rows > div");
})());
check('La matriz E2E detecta errores de sintaxis en el bootstrap de shells alternativas',
    smoke.includes('defining function based on alias')
        && smoke.includes('parse error near')
        && smoke.includes('shell-${id}-initialization-error'));
check('La matriz E2E exige identificar la shell original por su marca seleccionada real',
    smoke.includes("option.getAttribute('aria-selected') === 'true'")
        && smoke.includes("option.classList.contains('selected')")
        && smoke.includes("const originalSource = 'aria-selected/class'")
        && e2eReportVerifier.includes("shellMatrix.originalSource !== 'aria-selected/class'"));
check('Smoke E2E reproduce ADB con dispositivo falso y valida varios repintados sin cambios de layout',
    smoke.includes('E2E_ADB_REFRESH_ONLY')
        && smoke.includes('LTERMINAL-FAKE-DEVICE')
        && smoke.includes('adb-progressive-output-repaint')
        && smoke.includes('pty-output-idle')
        && smoke.includes('layoutUnchanged: true')
        && smoke.includes("captureScreenshot(`adb-refresh-frame-${index + 1}`)")
        && docs.includes('E2E_ADB_REFRESH_ONLY=1 npm run e2e'));
check('Smoke E2E valida una respuesta real de la shell', smoke.includes('LTERMINAL_E2E_COMMAND_OK') && smoke.includes('xterm-rows'));
check('Smoke E2E prueba refrescos consecutivos de entornos', smoke.includes('refresh-environments') && smoke.includes('for (let attempt') && smoke.includes('fin de refrescos concurrentes'));
check('Smoke E2E prueba clics concurrentes de división', smoke.includes('burstCount') && smoke.includes('crearon demasiados paneles'));
check('Smoke E2E registra tiempos por fase, shell, operación y métricas de aplicación',
    smoke.includes('phaseTimings')
        && smoke.includes('buildTimingReport')
        && smoke.includes('sincePreviousMs')
        && smoke.includes('E2E tiempos por shell/REPL')
        && smoke.includes('performance'));
check('Smoke E2E simula update/upgrade, mide el overflow y comprueba recuperar el ancho',
    smoke.includes('E2E_PROGRESS_LAYOUT_ONLY')
        && smoke.includes('exerciseProgressOutputLayout')
        && smoke.includes('progressCommand')
        && smoke.includes('progress-output-layout')
        && smoke.includes('progress-${scenario.id}-layout')
        && smoke.includes('const reclaimed =')
        && e2eReportVerifier.includes("type === 'progress-output-layout'")
        && read('scripts/test-e2e-report.mjs').includes('missing-progress-layout'));
check('E2E valida los límites sobre el viewport y separa la decoración nativa',
    smoke.includes('const measuredWidth = viewport?.width ?? rect?.width')
    && smoke.includes('nativeFrameWidth > 64')
    && smoke.includes('decoración nativa desproporcionada'));
check('El smoke E2E no abre el inspector visual ni le cede el foco', (() => {
    const openInspector = tauriRuntime.indexOf('window.open_devtools()');
    const guard = openInspector < 0 ? '' : tauriRuntime.slice(Math.max(0, openInspector - 250), openInspector);
    return guard.includes('LTERMINAL_OPEN_DEVTOOLS') && !guard.includes('LTERMINAL_SMOKE_TOKEN');
})());
check('Windows conserva la ventana automática y habilita CDP solo durante E2E elevado',
    tauriConfig.app.windows.some((window) => (window.label ?? 'main') === 'main' && window.create !== false)
    && tauriRuntime.includes('.config_mut()')
    && tauriRuntime.includes('.build(context)')
    && tauriRuntime.includes('window.additional_browser_args = Some')
    && tauriRuntime.includes('--remote-debugging-port=0')
    && tauriRuntime.includes('Automatización WebView2 preparada')
    && tauriRuntime.includes('LTERMINAL_E2E_WEBDRIVER')
    && smoke.includes("process.env.LTERMINAL_E2E_WEBDRIVER ??= '1'"));
check('El informe E2E exige todas las fases funcionales en Linux y Windows', [
    'comandos internos y shell',
    'salidas progresivas de actualización',
    'biblioteca y operaciones',
    'entorno y dependencias',
    'pestañas, división y redimensionado',
    'repetición de acciones y fastfetch',
].every((phase) => e2eReportVerifier.includes(phase))
    && read('linux/build.sh').includes('verify-e2e-report.mjs')
    && read('windows/build.ps1').includes('verify-e2e-report.mjs'));
check('Smoke E2E evita refrescos de shell innecesarios y permite forzarlos', smoke.includes('FORCE_SHELL_REFRESH') && smoke.includes('E2E_FORCE_SHELL_REFRESH') && smoke.includes('POLL_INTERVAL_MS'));
check('Smoke E2E prueba los cuatro estados de panel', [
    'toolbar-settings',
    'toolbar-library',
    'toolbar-projects',
    'toolbar-dependencies',
].every((marker) => smoke.includes(marker)));
check('Smoke E2E prueba el explorador y su menú contextual', smoke.includes('.explorer') && smoke.includes('rightClick') && smoke.includes('dispatchContextMenu') && smoke.includes('[role="menu"]'));
check('Smoke E2E prueba los acordeones cerrados y exclusivos', smoke.includes('.operations') && smoke.includes('.types') && smoke.includes('settingsText') && smoke.includes('acordeones exclusivos'));
check('Smoke E2E prueba las acciones individuales y el reintento de detección sin ejecutarlas', smoke.includes('Compatibilidad Windows') && smoke.includes('data-testid="dependency-action"') && smoke.includes('aparece abierto antes') && smoke.includes('dependency-detection-retry') && !smoke.includes('dependency-bulk-install') && !smoke.includes('dependency-bulk-uninstall'));
check('Smoke E2E adapta el catálogo de dependencias a cada plataforma', smoke.includes('nativeWindows') && smoke.includes('Virtualización') && smoke.includes('platformGroupPattern'));
check('Smoke E2E comprueba nombres y descripciones del grupo de plataforma', smoke.includes('hasNamedTool') && smoke.includes('hasDescription') && smoke.includes('programa y descripción'));
check('La sugerencia de herramienta abre dependencias y traduce su nombre', app.includes('suggestion.actionId') && app.includes('panels.show("deps")') && app.includes('.replace("{tool}", suggestion.label)'));
check('Dependencias conserva Actualizaciones como única lista de mantenimiento', dependenciesPanel.includes("{ id: 'updates', keys: ['group.updates'] }") && dependenciesPanel.includes("case 'updates':") && !dependenciesPanel.includes("{ id: 'maintenance', keys: ['group.updates'] }") && smoke.includes("sectionIds.has('updates')") && smoke.includes("sectionIds.has('maintenance')"));
check('Dependencias muestra el contenido de Actualizaciones al abrirla',
    dependenciesPanel.includes("open={group.key === 'group.updates'")
        && dependenciesPanel.includes("{#if group.key === 'group.updates'}")
        && dependenciesPanel.includes("{@render selfUpdate()}")
        && !dependenciesPanel.includes('.updates-group:not([open]) > :not(.group-title)')
        && smoke.includes("contenido visible de Actualizaciones")
        && smoke.includes("updatesVisible: true"));
check('Dependencias clasifica contenedores y ADB en las secciones correctas',
    dependenciesPanel.includes("{ id: 'platforms', keys: ['group.containers', 'group.android', 'group.network', 'group.virt'] }")
        && dependenciesPanel.includes("Dispositivos, red y virtualización.")
        && read('src-tauri/src/config/i18n.rs').includes('("Contenedores y Kubernetes",            "group.containers")')
        && smoke.includes("groupSectionId('group.docker')")
        && smoke.includes("dockerSections.some((sectionId) => sectionId !== 'platforms')")
        && smoke.includes("Plataformas e integración no muestra juntos Docker y ADB")
        && smoke.includes("androidSectionId !== 'platforms'")
        && smoke.includes("recordEvent('dependency-taxonomy'"));
// 22-11 (Romen: «seleccionar ya copia»): copiar al seleccionar, de fábrica
// encendido y con su casilla para apagarlo. Sustituye al contrato del 22-10,
// que exigía que no copiara.
check('La terminal copia la selección al soltar el ratón si copyOnSelect lo permite y conserva el menú de edición',
    terminalPane.includes('function selectionRange')
        && terminalPane.includes('getSelectionPosition')
        && terminalPane.includes("action === 'cut'")
        && terminalPane.includes("action === 'delete'")
        && terminalPane.includes("host.addEventListener('mouseup', copySelectionOnRelease, { capture: true });")
        && terminalPane.includes("app.preferences?.copyOnSelect === false")
        && settingsPanel.includes('data-testid="settings-copy-on-select"')
        && /^copyOnSelect = true$/mu.test(read('src-tauri/default_settings.toml')));
check('La comprobación manual de actualizaciones prueba una build con confianza embebida',
    dependenciesPanel.includes('data-testid="dependency-self-update"')
        && smoke.includes('E2E_UPDATE_RETRY_ONLY')
        && smoke.includes('signed-update-retry')
        && smoke.includes('no incluye las claves de confianza'));
check('Dependencias diferencia carga inicial de actualización y expone reintento explícito', dependenciesPanel.includes('loading && actions.length === 0') && dependenciesPanel.includes('refreshInFlight') && dependenciesPanel.includes('data-testid="dependency-refresh"') && dependenciesPanel.includes('detectingAgain'));
check('E2E ofrece auditoría completa y repetible del menú de Dependencias',
    smoke.includes('E2E_DEPENDENCY_AUDIT_ONLY')
        && smoke.includes('collectDependencyAudit')
        && smoke.includes('dependency-full-audit')
        && smoke.includes('dependencias-auditoria-primera-completa')
        && smoke.includes('dependencias-auditoria-segunda-completa')
        && smoke.includes('stableInventory')
        && smoke.includes('initialDurationMs')
        && read('scripts/verify-e2e-report.mjs').includes("focusedScenario === 'dependency-full-audit'"));
check('Dependencias separa finalidad de requisitos de instalación', (() => {
    const actions = read('src-tauri/src/packages/actions.rs');
    const types = read('src/lib/types.ts');
    return actions.includes('pub description: Option<String>')
        && types.includes('description: string | null')
        && dependenciesPanel.includes('action.description')
        && actions.includes('cada_componente_del_catalogo_explica_para_que_sirve')
        && actions.includes('las_descripciones_no_hablan_del_instalador');
})());
check('El catálogo mantiene descripciones específicas fuera de la lógica de instalación', (() => {
    const descriptions = read('src-tauri/src/packages/descriptions.rs');
    return descriptions.includes('framework-django')
        && descriptions.includes('winget-ripgrep')
        && descriptions.includes('winget-minikube')
        && descriptions.includes('choco-elixir');
})());
check('La build no registra ni expone el comando de instalación masiva', !api.includes('runInstallBulk') && !lib.includes('install_bulk') && !dependenciesPanel.includes('runBulk'));
check('Windows separa virtualización de compatibilidad Linux', read('src-tauri/src/packages/actions.rs').includes('VIRTUALIZATION_GROUP') && read('src-tauri/src/config/i18n.rs').includes('group.virt'));
check('GPU Windows prefiere una descripción comercial ante un adaptador genérico', read('src-tauri/src/platform/system_info.rs').includes('preferred_gpu_name') && read('src-tauri/src/platform/system_info.rs').includes('Microsoft Basic Display Adapter'));

const host = read('linux/exercise-host.sh');
for (const marker of ['LTERMINAL_SHELL_OK', 'PowerShell', 'Nushell', 'Python', 'Node', 'Ruby', 'PHP', 'SQLite', 'MariaDB', 'Docker', 'Kubernetes']) {
    check(`Host smoke prueba ${marker}`, host.includes(marker));
}
check('Host smoke soporta modo estricto', host.includes('--strict'));

const linuxBuild = read('linux/build.sh');
const linuxWindowsBuild = read('linux/build-windows.sh');
const windowsBuild = read('windows/build.ps1');
const windowsBatch = read('windows/build.bat');
check('El wrapper BAT no contiene una BOM que rompa cmd.exe', windowsBatch.startsWith('@echo off') && !windowsBatch.startsWith('\uFEFF'));
check('Build cruzada Linux→Windows ofrece smoke repetido bajo Wine', linuxWindowsBuild.includes('--wine-repeats') && linuxWindowsBuild.includes('for attempt in'));
check('Build Linux tiene ruta no interactiva', linuxBuild.includes('--non-interactive') && linuxBuild.includes('NON_INTERACTIVE'));
check('Build WSL pasa modo no interactivo', windowsBuild.includes('--non-interactive'));
check('Build Linux valida artefactos ELF/AppImage', linuxBuild.includes('verify-release-artifacts.mjs') && linuxBuild.includes('--appdir'));
check('Build Linux exige firma en CI y deja firma detached', linuxBuild.includes('LTERMINAL_SIGNING_PRIVATE_KEY') && linuxBuild.includes('SHA256SUMS.txt.sig'));
check('Build Linux y Windows exigen firma OpenSSH para releases oficiales', linuxBuild.includes('LTERMINAL_SSH_SIGNING_KEY_FILE') && linuxBuild.includes('SHA256SUMS.txt.sshsig') && windowsBuild.includes('LTERMINAL_SSH_SIGNING_KEY_FILE') && windowsBuild.includes('SHA256SUMS.txt.sshsig') && typeof scripts['test:release-ssh-signature'] === 'string');
check('Build Windows cruzada valida artefactos PE/runtime', linuxWindowsBuild.includes('verify-release-artifacts.mjs') && linuxWindowsBuild.includes('--windows-dir'));
check('Build Windows nativa valida artefactos PE/runtime', windowsBuild.includes('verify-release-artifacts.mjs') && windowsBuild.includes('--windows-dir'));
check('Build Windows exige firma en CI y deja firma detached', windowsBuild.includes('LTERMINAL_SIGNING_PRIVATE_KEY') && windowsBuild.includes('SHA256SUMS.txt.sig'));
check('Build Linux expone opción Windows cruzada', linuxBuild.includes('--cross-windows') && linuxBuild.includes('build-windows.sh'));
check('Build Windows expone opción Linux mediante WSL', windowsBuild.includes('$CrossLinux') && windowsBuild.includes('Invoke-CrossLinuxTests'));
for (const [name, source] of [['Linux', linuxBuild], ['Windows', windowsBuild]]) {
    check(`${name} ofrece modo de tests ampliados`, source.includes('extended') || source.includes('Extended'));
    check(`${name} no publica si falla el smoke`, source.includes('SMOKE') || source.includes('smoke'));
    check(`${name} verifica el frontend compilado`, name === 'Windows'
        ? source.includes('$frontendText') && source.includes('$marker')
        : source.includes('frontend') && source.includes('shortcutPaneLeft') && source.includes('environment-controls'));
    check(`${name} busca las marcas en todos los .js del frontend, no solo en el de arranque`, !source.includes('index-*.js'));
    check(`${name} conserva logs en errores`, source.includes('log') && (source.includes('tail') || source.includes('Get-Content')));
}
for (const marker of ['x86_64-pc-windows-gnu', 'exclude-all-symbols', 'conpty.dll', 'OpenConsole.exe', 'WebView2Loader.dll', 'wine-smoke']) {
    check(`Build Windows cruzada conserva ${marker}`, linuxWindowsBuild.includes(marker));
}

check('El cambio de shell mide el primer output visible y evita respawns solapados',
    app.includes('winslim:environment-switch-started')
    && app.includes('terminal.environment-switch-first-output')
    && tabs.includes('Primer output de shell')
    && toolbar.includes('switchingTabId'));
check('Backend responde las dos sondas VT que bloquean el arranque de ConPTY',
    tabs.includes('STARTUP_CURSOR_REPORT')
    && tabs.includes('STARTUP_ATTRIBUTES_REPORT')
    && tabs.includes('startup_attributes_query_pending')
    && tabs.includes('la_consulta_de_atributos_recibe_la_misma_respuesta_que_xterm'));
check('E2E rechaza el timeout de tres segundos al iniciar una shell',
    smoke.includes('E2E_SHELL_STARTUP_LIMIT_MS')
    && smoke.includes("recordEvent('shell-startup-performance'")
    && e2eReportVerifier.includes("event?.type === 'shell-startup-performance'")
    && read('scripts/test-e2e-report.mjs').includes("run('slow-shell-startup'"));
check('El E2E fuerza AppImage sin FUSE y acota las peticiones WebDriver',
    linuxBuild.includes('APPIMAGE_EXTRACT_AND_RUN="${APPIMAGE_EXTRACT_AND_RUN:-1}"')
    && smoke.includes('E2E_WEBDRIVER_TIMEOUT_MS')
    // La petición recibe límites específicos (por ejemplo, DELETE corto) y
    // aplica el valor efectivo a la señal; no exigir el nombre de la
    // constante aquí evita que el contrato se rompa al añadir esos límites.
    && smoke.includes('timeoutMs = webdriverRequestTimeoutMs')
    && (smoke.includes('AbortSignal.timeout(timeoutMs)')
        || smoke.includes('AbortSignal.timeout(effectiveTimeoutMs)')));
// ble.sh imprime «updating tput cache» al regenerar su caché: cargado tras el
// banner dejaba a ConPTY una fila por debajo de xterm. Las sugerencias van
// antes del borrado, el backend realinea si aun así se desfasa y el E2E de
// sugerencias provoca siempre ese aviso en su ble.sh de /tmp.
{
    const aliases = read('src-tauri/src/terminal/aliases.rs');
    const buildStart = aliases.indexOf('pub fn build_init_script(');
    const assistAt = aliases.indexOf('lines.extend(options.assist_lines.iter().cloned());', buildStart);
    const clearAt = aliases.indexOf('lines.push(clear_command_with_marker(', buildStart);
    check('Las sugerencias de la línea de órdenes se cargan antes del borrado y el banner',
        buildStart >= 0 && assistAt > buildStart && clearAt > assistAt
        && aliases.includes('fn ble_sh_psreadline_y_los_plugins_de_zsh_se_cargan_antes_del_banner'));
    check('El backend realinea xterm con ConPTY si el arranque imprimió de más',
        tabs.includes('fn startup_alignment(')
        && tabs.includes('alignment = startup_alignment(row, col, expected_row)')
        && tabs.includes('fn un_aviso_tras_el_banner_se_corrige_alineando_xterm_con_conpty'));
    const wslSource = read('src-tauri/src/environments/wsl.rs');
    const languagesSource = read('src-tauri/src/environments/languages.rs');
    check('Los REPL de WSL se lanzan con el mismo PATH con el que se detectaron y sin intérpretes que no arrancan',
        languagesSource.includes('crate::wsl_env::repl_launch_args(distro, exe, args)')
        && !languagesSource.includes('distro.to_string(), "--".to_string()')
        && read('src-tauri/src/environments/mod.rs').includes('&distro.runnable_tools()')
        && wslSource.includes('fn el_repl_se_lanza_con_el_mismo_path_con_el_que_se_detecto')
        && wslSource.includes('fn un_interprete_que_el_kernel_no_ejecuta_no_se_ofrece_como_repl')
        && wslSource.includes(`timeout 3 sh -c 'exec "$0" --version'`));
    const aliasesSource = read('src-tauri/src/terminal/aliases.rs');
    check('ls/ll de Windows entienden opciones Unix y la función ls de PowerShell no queda tapada por el alias',
        aliasesSource.includes('pub const CMD_LS_SCRIPT')
        && aliasesSource.includes('POWERSHELL_FREE_LS_ALIAS')
        && aliasesSource.includes('fn ls_de_cmd_entiende_las_opciones_unix_de_verdad')
        && aliasesSource.includes('fn ls_de_powershell_entiende_las_opciones_unix_y_las_propias')
        && read('src-tauri/src/terminal/session_files.rs').includes('alias_profiles::cmd_ls_script()'));
    const processSource = read('src-tauri/src/infrastructure/process.rs');
    check('Windows PowerShell 5.1 recibe su PSModulePath y no el de PowerShell 7',
        processSource.includes('pub fn windows_powershell_module_path(')
        && processSource.includes('fn windows_powershell_51_no_hereda_las_carpetas_de_modulos_de_pwsh')
        && read('src-tauri/src/terminal/pty.rs').includes('current_windows_powershell_module_path()'));
    check('El runtime asíncrono tiene margen y las mediciones de carpetas no ocupan sus hilos',
        read('src-tauri/src/lib.rs').includes('fn install_async_runtime()')
        && read('src-tauri/src/lib.rs').includes('fn los_comandos_de_almacenamiento_no_ocupan_hilos_del_runtime')
        && read('src/lib/api.ts').includes('__wtPendingIpc')
        && smoke.includes('window.__wtPendingIpc'));
    check('El E2E de sugerencias fuerza el aviso de caché de ble.sh',
        read('scripts/prepare-e2e-shell-tools.mjs').includes('touch ${prefix}/blesh/lib/init-term.sh')
        && smoke.includes("line.includes('Desalineación entre ConPTY y xterm tras el arranque')"));
    // Sin awk, `ble.sh --install` no termina (FedoraLinux-44, build 22): el
    // E2E y el catálogo comprueban la misma lista de órdenes antes de instalar.
    const shellTools = read('scripts/prepare-e2e-shell-tools.mjs');
    const bleshCommands = /export const BLESH_REQUIRED_COMMANDS = '([^']+)'/u.exec(shellTools)?.[1];
    check('El E2E de ble.sh descarta las distros sin las órdenes que exige y reintenta Ubuntu',
        Boolean(bleshCommands) && bleshCommands.split(' ').includes('awk')
        && read('src-tauri/src/packages/actions.rs').includes(`"${bleshCommands}"`)
        && shellTools.includes('const PREFERRED_ATTEMPTS = 3;')
        && smoke.includes('await prepareWslBashWithBlesh('));
    // La detección del catálogo tarda lo que tarde la máquina: 180 s fijos
    // daban falsos fallos con el anfitrión ocupado (build 26).
    check('Las esperas del E2E a una detección completa usan E2E_DEPENDENCY_TIMEOUT_MS',
        smoke.includes('detectionRetryMs') && !/\b180000\b/u.test(smoke));
}
// NSudo exige un padre elevado (sin él termina con -1). Se abre directo, a
// través de gsudo o del sudo de Windows «En línea», o sale deshabilitado con
// el motivo; la app puede relanzarse con UAC, pero nunca en pruebas ni en
// bucle; la marca RUNASADMIN (escudo en el icono) solo la pone el usuario
// desde Ajustes, nunca el arranque.
{
    const environmentsSource = read('src-tauri/src/environments/mod.rs');
    const elevationSource = read('src-tauri/src/platform/windows/elevation.rs');
    check('NSudo elige lanzador (directo, gsudo, sudo en línea) o se ofrece deshabilitado explicando qué hacer',
        environmentsSource.includes('pub fn nsudo_launcher(')
        && environmentsSource.includes('fn nsudo_se_eleva_con_gsudo_o_sudo_en_linea_o_se_ofrece_deshabilitado')
        && environmentsSource.includes('cmd.available = available;')
        && environmentsSource.includes('ps.available = available;')
        && elevationSource.includes('fn el_modo_de_sudo_sale_del_registro_y_de_que_exista_sudo_exe')
        && elevationSource.includes('fn los_argumentos_se_citan_como_los_lee_windows'));
    check('El arranque como administrador no se relanza en pruebas, en bucle ni siendo ya administrador',
        windowsIntegration.includes('pub fn should_relaunch(self)')
        && windowsIntegration.includes('fn solo_se_relanza_si_se_pidio_y_no_es_admin_ni_relanzamiento_ni_prueba')
        && windowsIntegration.includes('fn la_copia_elevada_recibe_los_mismos_argumentos_y_una_sola_marca')
        && lib.includes('["LTERMINAL_E2E_TESTING", "LTERMINAL_E2E_DISABLE_ADMIN"]')
        && lib.includes('if relaunch_elevated_on_start()')
        && lib.includes('platform::windows_integration::app_restart_as_admin')
        && lib.includes('platform::windows_integration::app_restart_unelevated')
        && windowsIntegration.includes('fn solo_se_vuelve_sin_elevar_si_nada_lo_volveria_a_elevar')
        && windowsIntegration.includes('fn la_copia_sin_elevar_pierde_la_marca_y_conserva_lo_demas')
        && elevationSource.includes('pub fn run_unelevated(')
        && elevationSource.includes('Some(true) => return Err(')
        && read('src/components/SettingsPanel.svelte').includes('data-testid="settings-restart-unelevated"')
        && read('src/components/SettingsPanel.svelte').includes('role="radiogroup" data-testid="settings-admin-mode"')
        && smoke.includes("await chooseAdminMode(normalCss, { start: false, flag: false }, '«Sin permisos»');")
        && !lib.includes('RUNASADMIN')
        && windowsIntegration.includes('pub fn set_run_as_admin_flag(')
        && windowsIntegration.includes('fn la_marca_runasadmin_se_pone_y_quita_sin_tocar_las_demas'));
    check('gsudo se ofrece en el catálogo como puente opcional de NSudo',
        read('src-tauri/src/packages/actions.rs').includes('"winget-gsudo"')
        && read('src-tauri/src/packages/actions.rs').includes('let gsudo = buscar(&actions, "winget-gsudo");')
        && read('src-tauri/src/packages/descriptions.rs').includes('"winget-gsudo"'));
    check('El E2E compara la sección de permisos con el backend, restaura el arranque elevado y busca RUNASADMIN',
        smoke.includes('async function verifyAdminPermissions()')
        && smoke.includes("invokeJson('windows_integration_status')")
        && smoke.includes("recordEvent('windows-admin-permissions', event)")
        && smoke.includes('const runAsAdminFlag = /RUNASADMIN/i.test(compatibility);')
        && read('scripts/verify-e2e-report.mjs').includes('function validAdminPermissions(admin)'));
}

// Imagen a la izquierda del banner: el backend deja el margen (los mismos
// espacios en ConPTY y en xterm) y el frontend pinta una decoración que ConPTY
// nunca ve; la imagen propia se valida por su firma.
{
    const systemInfoSource = read('src-tauri/src/platform/system_info.rs');
    const bannerImageSource = read('src-tauri/src/terminal/banner_image.rs');
    check('El banner deja el margen de la imagen solo si el texto sigue cabiendo',
        systemInfoSource.includes('pub fn banner_image_padding(')
        && systemInfoSource.includes('fn la_imagen_reserva_su_margen_solo_si_el_texto_sigue_cabiendo')
        && systemInfoSource.includes('fn con_imagen_cada_linea_del_banner_empieza_tras_el_mismo_margen'));
    check('La imagen propia del banner se valida por firma y tamaño',
        bannerImageSource.includes('pub const MAX_BANNER_IMAGE_BYTES')
        && bannerImageSource.includes('fn la_imagen_se_reconoce_por_su_firma_y_no_por_la_extension')
        && bannerImageSource.includes('fn se_entrega_como_data_url_y_se_rechaza_lo_que_no_es_imagen')
        && lib.includes('terminal::banner_image::banner_image_read'));
    check('La imagen del banner es una decoración de xterm y tiene su E2E',
        read('src/lib/banner-image.ts').includes('terminal.registerDecoration({')
        && read('scripts/test-frontend-logic.mjs').includes("importTypeScript('src/lib/banner-image.ts')")
        && smoke.includes("smokeReport.focusedScenario = 'banner-image';")
        && read('tests/e2e/suites.mjs').includes("E2E_BANNER_IMAGE_ONLY: '1'"));
    // Centrada también en el banner completo, donde la limita el ancho.
    check('La imagen del banner va centrada en su margen también con el banner completo',
        read('src/lib/banner-image.ts').includes('export function bannerImageBox(')
        && read('src/lib/banner-image.ts').includes('x: box.x,')
        && read('scripts/test-frontend-logic.mjs').includes('bannerImage.bannerImageBox(22)')
        && smoke.includes("results.full = await expectBannerImage(22, isLogo, 'banner completo');")
        && smoke.includes('centered: Math.abs(leftGap - bannerGap * cellWidth) <= 2'));
}

// Menú contextual: «Buscar» con la selección y cortar/borrar cualquier parte
// de lo escrito (no solo lo que toca el cursor), con su E2E en cada shell.
check('El editor de temas mira que nada salga cortado y compara con los menús y terminales de verdad',
    ["await nothingCut(view);", "sameMenu('[data-testid=\"terminal-context-menu\"]', 'terminal-menu'", "sameMenu('[data-testid=\"tab-menu\"]', 'tab-menu'", "sameMenu('[data-part=\"menu\"]', 'explorer-menu'", 'for (const id of factoryThemes)', 'recupera sus colores']
        .every((marker) => smoke.includes(marker)));
check('Cortar o borrar una parte interior de lo escrito tiene lógica probada y E2E por shell',
    read('src/lib/input-selection.ts').includes('export function inputSelectionEdit(')
    && read('scripts/test-frontend-logic.mjs').includes("importTypeScript('src/lib/input-selection.ts')")
    && read('src/components/TerminalPane.svelte').includes('data-testid={`terminal-${id}`}')
    && smoke.includes("smokeReport.focusedScenario = 'context-menu-edit';")
    && smoke.includes('async function exerciseInputSelection(shell, cell)')
    && read('tests/e2e/suites.mjs').includes("E2E_CONTEXT_MENU_EDIT_ONLY: '1'"));

// Mi GitHub: gh con argumentos fijos, nombres que no pueden pasar por opciones,
// solo repositorios de la propia cuenta y E2E con un gh simulado.
{
    const ghSource = read('src-tauri/src/projects/gh_cli.rs');
    check('Mi GitHub usa gh con argumentos validados y solo sobre repositorios de la cuenta',
        ghSource.includes('pub fn valid_new_repo_name(')
        && ghSource.includes("!name.starts_with('-')")
        && ghSource.includes('fn las_ordenes_de_gh_llevan_argumentos_fijos_y_validados')
        && ghSource.includes('fn solo_se_actua_sobre_repositorios_del_listado_y_borrar_pide_el_nombre')
        && ghSource.includes('fn el_listado_de_gh_se_convierte_en_repositorios_validos')
        && lib.includes('commands_projects::github_cli_terminal')
        && smoke.includes("smokeReport.focusedScenario = 'github-account';")
        && read('tests/e2e/suites.mjs').includes("E2E_GITHUB_ACCOUNT_ONLY: '1'"));
    // «Gestionar…» de Mi GitHub: gh con argumentos fijos y validados, git en
    // la copia local con su carpeta calculada por el backend, y su E2E.
    const ghManage = read('src-tauri/src/projects/gh_manage.rs');
    const gitLocal = read('src-tauri/src/projects/git_local.rs');
    check('Mi GitHub gestiona detalles, releases, git local, pull requests, issues y Actions con argumentos fijos',
        ghManage.includes('pub fn valid_ref_name(')
        && ghManage.includes('pub fn release_create_args(')
        && ghManage.includes('fn crear_una_release_pide_notas_y_valida_los_adjuntos')
        && ghManage.includes('fn solo_se_gestionan_repositorios_del_listado_de_la_cuenta')
        && ghManage.includes('gh_cli::own(full_name)')
        && gitLocal.includes('pub fn local_clone(')
        && gitLocal.includes('fn commit_y_ramas_en_una_copia_real')
        && gitLocal.includes('("GIT_TERMINAL_PROMPT", "0")')
        && read('src-tauri/src/projects/github.rs').includes('pub fn build_git_sync_command(')
        && read('src-tauri/src/projects/commands.rs').includes('pub fn github_git_terminal(')
        && lib.includes('projects::gh_manage::github_release_create')
        && lib.includes('projects::git_local::git_local_commit')
        && lib.includes('commands_projects::github_git_terminal')
        && read('src/components/ProjectsPanel.svelte').includes('<GithubRepoManager')
        && smoke.includes("const waitForArgs = async (expected, label) => {")
        && smoke.includes("results.manage = true;"));
    // La release se abre bajo su fila y se cierra (antes se quedaba al pie del
    // panel en todas las pestañas); el E2E la prueba con una API local.
    check('La release de un repositorio se abre bajo su fila y se cierra, probado sin red',
        read('src/components/ProjectsPanel.svelte').includes('{#if release?.release && release.fullName === fullName}')
        && read('src/components/ProjectsPanel.svelte').includes('data-testid="projects-release-close"')
        && read('src-tauri/src/projects/github.rs').includes('pub fn e2e_api_origin(')
        && read('src-tauri/src/projects/github.rs').includes('fn el_origen_de_la_api_solo_cambia_en_el_e2e_y_hacia_un_servidor_local')
        && smoke.includes("process.env.LTERMINAL_E2E_GITHUB_API = `http://127.0.0.1:${fakeGithubApi.address().port}`;")
        && smoke.includes("results.releaseCloses = true;"));
}

// Ajustes: buscador en todas las secciones, índice de apartados y explicación
// de cada fila al pasar el ratón, con lógica probada y E2E.
check('Ajustes tiene buscador, índice y explicaciones probados',
    read('src/lib/settings-search.ts').includes('export function settingsSearchVisibility(')
    && read('scripts/test-frontend-logic.mjs').includes("importTypeScript('src/lib/settings-search.ts')")
    && read('src/components/SettingsPanel.svelte').includes('data-testid="settings-search"')
    && read('src/components/SettingsPanel.svelte').includes('data-testid="settings-index"')
    && smoke.includes("smokeReport.focusedScenario = 'settings-search';"));
// Un apagado tras publicar dejó release\ a ceros: el build vuelca lo publicado
// a disco y la prueba del instalador comprueba su huella antes de instalar.
check('La release publicada se vuelca a disco y el instalador se comprueba contra SHA256SUMS antes de instalarlo',
    read('windows/build.ps1').includes('Sync-PublishedFiles $releaseOut')
    && read('windows/build.ps1').includes('try { $stream.Flush($true) } finally { $stream.Dispose() }')
    && read('scripts/test-installer.mjs').includes('export function installerIntegrity(')
    && read('scripts/test-installer.mjs').indexOf('installerIntegrity(await readFile(installer)')
        < read('scripts/test-installer.mjs').indexOf("const helper = join(projectRoot, 'windows', 'test-installer-elevated.ps1');")
    && read('scripts/test-e2e-suite.mjs').includes('/no tiene la huella/u'));
// La vista previa del limpiador ligero no puede sugerir la limpieza completa.
check('La vista previa del limpiador ligero sugiere la orden ligera, no la completa',
    read('scripts/clean-repository.ps1').includes('$applyHint = if ($Light) { "-Light -KeepDays $KeepDays -Apply" } else { \'-Apply\' }')
    && read('scripts/clean-repository.sh').includes('Ejecuta: scripts/clean-repository.sh --light --keep-days $keep_days --apply')
    && read('scripts/test-clean-repository.mjs').includes('--light --keep-days 3 --apply/u'));
// Dependencias: la pantalla de carga ya vista al abrir cuenta aunque la
// detección la quite enseguida (el E2E del portable la esperaba otra vez).
check('El E2E de Dependencias acepta la pantalla de carga vista al abrir',
    smoke.includes('let placeholderSeenOnOpen = false;')
    && smoke.includes('if (!placeholderSeenOnOpen && placeholderOnOpen === 0) {'));
// La cobertura WSL cuenta solo las distros: las variantes `wsl:<distro>:sh`
// se probaban y descuadraban la comparación con las distros instaladas.
check('La cobertura WSL del E2E cuenta solo distros y aparta las variantes de shell',
    smoke.includes('testedIds: wslDistroIds.filter((id) => testedIds.includes(id)),')
    && smoke.includes('shellVariantIds: testedIds.filter('));
// Todo centralizado de fábrica y las carpetas bin de las herramientas también
// en el PATH del usuario (solo las que añade WTerminal, que quita al apagarlo).
check('La carpeta propia lo centraliza todo de fábrica y publica las bin de herramientas en el PATH del usuario',
    read('src-tauri/default_settings.toml').includes('toolchainStoreTools = true')
    && read('src-tauri/default_settings.toml').includes('toolchainStoreReplHistory = true')
    && read('src-tauri/src/config/toolchain_store.rs').includes('fn de_fabrica_se_centraliza_todo_y_las_herramientas_llevan_su_bin')
    && read('src-tauri/src/config/toolchain_store.rs').includes('pub fn published_bin_dirs()')
    && read('src-tauri/src/platform/path_integration.rs').includes('pub fn path_with_tool_bins(')
    && read('src-tauri/src/platform/path_integration.rs').includes('fn las_carpetas_de_herramientas_entran_al_final_y_solo_salen_las_propias')
    && read('src-tauri/src/platform/path_integration.rs').includes('if cfg!(test) || e2e_skips_path_auto() {')
    && read('src-tauri/src/config/settings.rs').includes('crate::platform::path_integration::sync_tool_bins()')
    && read('src-tauri/src/app/startup.rs').includes('path_integration::sync_tool_bins')
    && smoke.includes("['npm_config_prefix', true], ['NODE_REPL_HISTORY', true]"));
// Dos guardados a la vez (el tamaño de la ventana y Ajustes) compartían el
// temporal y dejaban settings.json vacío: escritura y lectura bajo un cerrojo.
check('Los guardados simultáneos de settings.json se serializan y no pierden claves',
    read('src-tauri/src/config/settings.rs').includes('static SETTINGS_IO: Lazy<Mutex<()>>')
    && read('src-tauri/src/config/settings.rs').includes('let _io = SETTINGS_IO.lock();')
    && read('src-tauri/src/config/settings.rs').includes('fn guardados_simultaneos_no_se_pisan_ni_pierden_claves'));
// El pie sticky de Ajustes no puede tapar el control al que se desplaza el
// foco o el clic de WebDriver (la casilla de LTools quedó debajo del pie).
// 07-12: el pie va fuera del scroll (`Panel.svelte`), así que ningún control
// puede quedar debajo de él; antes era sticky y hacía falta un margen de 64 px.
check('Los controles de Ajustes quedan por encima del pie fijo al desplazarse a ellos',
    read('src/components/Panel.svelte').includes('<div class="panel-footer" data-testid="panel-footer">')
    && read('src/components/SettingsPanel.svelte').includes('footer={draft ? settingsFooter : undefined}')
    && smoke.includes("await findWhenReady('[data-testid=\"settings-ltools-enabled\"]')")
    && smoke.includes("if (!/element click intercepted/iu.test(String(error?.message ?? error))) throw error;")
    && smoke.includes("recordEvent('driver-click-scrolled',"));

// Una pestaña nueva que arranca con un programa que pregunta (gh auth login y
// su Y/n) acepta teclas en cuanto se ve, también cuando cmd borra la línea del
// prompt al pintar el recuadro (cuenta la marca OSC 133 `B`); y las pruebas
// lanzadas desde PowerShell 7 no rompen los powershell.exe 5.1 que usan.
check('Las pestañas que arrancan con un programa interactivo aceptan teclas y su E2E responde a gh',
    read('src/components/TerminalPane.svelte').includes('const title = bannerTitleRow(lines);')
    && read('src/components/TerminalPane.svelte').includes('|| below.some((line) => isShellInputLine(line))')
    && read('src/components/TerminalPane.svelte').includes('return reportStartupReady(promptMarkedBelow(start + title)')
    && read('src/components/TerminalPane.svelte').includes('if (paneIsAdopted()) {')
    && read('scripts/test-frontend-logic.mjs').includes('la ruta del prompt no es el título del banner')
    && smoke.includes('await waitForPaneStartup(cell, 6000);')
    && smoke.includes('async function exerciseStartupInput()')
    && read('tests/e2e/suites.mjs').includes("E2E_STARTUP_INPUT_ONLY: '1'")
    && read('src/components/TerminalPane.svelte').includes('lastPromptMark = term?.registerMarker(0);')
    && smoke.includes("'pregunta Y/n de gh auth login'")
    && smoke.includes("'la respuesta a la pregunta de gh llega a la terminal'")
    && smoke.includes('if (results.loginAnswerMs > 10000)'));
check('Las pruebas quitan el PSModulePath heredado de PowerShell 7 antes de usar Windows PowerShell 5.1',
    read('tests/e2e/powershell-env.mjs').includes('export function dropPowerShell7ModulePath(')
    && smoke.includes("import { dropPowerShell7ModulePath } from './powershell-env.mjs';")
    && read('scripts/run-e2e-suite.mjs').includes('dropPowerShell7ModulePath();')
    && read('scripts/prepare-e2e-shell-tools.mjs').includes('env: windowsPowerShellEnvironment()'));
// El 11-11 Grok acababa al abrirse («API key required») y ninguna prueba lo
// había abierto: `ai-real` solo recorría una lista fija de seis. Ahora abre
// todas las del catálogo que estén instaladas; si el catálogo crece, entran
// solas.
const aiCatalog = [...read('src-tauri/src/environments/ai.rs').matchAll(/AiCliDef \{ id: "([a-z0-9-]+)"/gu)].map((match) => match[1]);
check(`ai-real abre todas las IA del catálogo instaladas (${aiCatalog.length}), no una lista fija`,
    aiCatalog.length >= 15 && aiCatalog.includes('grok')
    && smoke.includes("const detailedAi = new Set(['claude', 'gemini', 'codex', 'opencode', 'qwen', 'amp']);")
    && smoke.includes('/^ai:[a-z0-9-]+$/u.test(String(environment.id))')
    && smoke.includes("'[data-testid=\"ai-key-offer\"]'"));
// Builds 96 y 97: una de 140 pruebas cayó porque EdgeDriver no creó la sesión
// (no llegó a conectar con el WebView2). Se reintenta una vez, tras cerrar lo
// que dejó el intento y borrar el DevToolsActivePort viejo.
check('La E2E de Windows reintenta una vez la sesión WebDriver que no se crea',
    smoke.includes('async function createWebDriverSession(')
    && smoke.includes('created = await createWebDriverSession(tauriOptions);')
    && smoke.includes("recordEvent('webdriver-session-retry'")
    && smoke.includes('const cleanup = await stopApplicationProcessTree();')
    && smoke.includes('async function resetWebViewDevToolsPort(')
    && smoke.includes("process.env.E2E_SIMULATE_SESSION_NOT_CREATED === '1'"));
// 04-12: el fondo de lo activo y los colores de estado salían fijos del tema
// o de app.css; ahora son preferencias editables en Apariencia, y la prueba
// de lógica falla si un componente vuelve a pintar con un color fijo.
check('Todos los colores del tema se personalizan y ningún componente usa colores fijos',
    read('src-tauri/default_settings.toml').includes('accentSoftColor = ')
    && read('src-tauri/src/config/preferences.rs').includes('fn todos_los_colores_del_tema_se_pueden_cambiar()')
    && [...read('src-tauri/default_settings.toml').matchAll(/^((?:ui|accent|terminal|fastfetch)\w*Color|terminal(?:Back|Fore)ground)\s*=/gmu)]
        .every(([, key]) => read('src/components/ThemeEditor.svelte').includes(`key: "${key}"`))
    && read('src/lib/theme.ts').includes('export function searchDecorations(')
    && read('scripts/test-frontend-logic.mjs').includes('colores fijos en los estilos (usa las variables del tema)'));
// 04-12: la guía de primeros pasos solo se montaba con Ajustes y en un primer
// arranque no salía hasta abrirlo. Va montada siempre, apunta cuándo se vio y
// la E2E `first-start` lo mide con un perfil vacío.
check('La guía de primeros pasos sale la primera en un primer arranque y su E2E mide cuándo',
    read('src/components/FirstSteps.svelte').includes("perf.timeToOnce('first-steps-visible', 'first-steps.visible'")
    && read('src/components/FirstSteps.svelte').includes('data-shown-ms={shownMs}')
    && read('src-tauri/src/app/commands.rs').includes('LTERMINAL_E2E_FIRST_STEPS')
    && smoke.includes("if (firstStartOnly) process.env.LTERMINAL_E2E_FIRST_STEPS = '1';")
    && smoke.includes("recordEvent('first-start-guide'")
    && read('tests/e2e/suites.mjs').includes("{ id: 'first-start',"));
// 04-12, intermitente de la build 99: el consejero no se ofrecía si la orden
// fallaba antes de detectarse las IA. Ahora espera a la lista, y `command-marks`
// retrasa el inventario para que el fallo caiga siempre antes.
check('El consejero espera a la lista de agentes si la orden falla antes del inventario',
    read('src/lib/appState.svelte.ts').includes('whenInventory(timeoutMs: number): Promise<boolean>')
    && read('src/components/TerminalPane.svelte').includes('await app.whenInventory(30_000)')
    && read('src/components/Toolbar.svelte').includes("data-inventory={app.inventory ? 'detected' : 'quick'}")
    && read('src-tauri/src/app/state.rs').includes('fn el_retraso_del_inventario_solo_se_alarga_en_e2e()')
    && read('tests/e2e/suites.mjs').includes("LTERMINAL_E2E_DETECTION_DELAY_MS: '20000'")
    && smoke.includes('la prueba del aviso temprano no probaría nada'));
// 05-12, intermitente de la build 106: la segunda tanda del inventario llegó
// con el menú de entornos abierto y el clic en NSudo cayó en «WSL: Ubuntu ·
// fish». Lo ya pintado se queda quieto (selector y paleta), y `admin-real`
// retrasa el inventario para que esa tanda llegue siempre con el menú abierto.
check('El menú de entornos y la paleta no mueven lo ya pintado cuando llega otra tanda del inventario',
    read('src/lib/command-palette.ts').includes('export function keepShownOrder<T>(')
    && read('src/components/Toolbar.svelte').includes('keepShownOrder(app.environments, (item) => item.id, shownIds)')
    && read('src/components/CommandPalette.svelte').includes('keepShownOrder(ranked, (entry) => entry.id, shownOrder.ids)')
    && read('tests/e2e/suites.mjs').includes("E2E_ADMIN_REAL_ONLY: '1', LTERMINAL_E2E_DETECTION_DELAY_MS: '15000'")
    && smoke.includes('la prueba del menú estable no probaría nada')
    && smoke.includes("recordEvent('environment-menu-stable'"));
// 05-12 (Romen: «no probaste las acciones elevadas… se podrían ejecutar, así
// como que la terminal tiene gsudo»): se ejecutan de verdad, sin elevar
// WTerminal y sin UAC. Al pasarlas salió que «Desinstalar cliente SSH» se
// ofrecía con un ssh de WinGet en el PATH y sin la capacidad de Windows.
check('Las acciones de administrador se ejecutan de verdad con gsudo y sin UAC, y ninguna queda sin clasificar',
    read('tests/e2e/suites.mjs').includes("'admin-actions': {")
    && read('tests/e2e/suites.mjs').includes("env: { E2E_ADMIN_ACTIONS_ONLY: '1' }")
    && smoke.includes('async function exerciseAdminActions()')
    && smoke.includes("process.env.E2E_ADMIN_ACTIONS_ONLY === '1' && process.platform === 'win32'")
    && smoke.includes('gsudo net session >nul 2>&1')
    && smoke.includes("line.includes('Accion de instalacion ejecutada') && line.includes(`\"actionId\":\"${actionId}\"`)")
    && smoke.includes("hint = item?.querySelector('[data-testid=\"deps-admin-hint\"]')")
    && smoke.includes("gsudoInLog: /gsudo/iu.test(String(launch.command ?? ''))")
    && smoke.includes('Acciones de administrador sin clasificar en la prueba')
    && smoke.includes("? ['choco-ant', 'choco-maven']")
    && smoke.includes("if (sshCheck.uninstallOffered !== (capability === 'Installed')) {")
    && smoke.includes("recordEvent(destructive ? 'destructive-actions' : 'admin-actions'")
    && read('src-tauri/src/packages/actions.rs').includes('.requires(Some(OPENSSH_CLIENT_CAPABILITY_ONLY))')
    && read('src-tauri/src/packages/actions.rs').includes('fn desinstalar_ssh_solo_se_ofrece_con_la_capacidad_de_windows()')
    && read('src-tauri/src/packages/commands.rs').includes('if !command.is_empty() && crate::path_env::is_tool_installed(command)')
    && (() => {
        // Y que tras quitar o poner algo la comprobación no use un `which`
        // de hace menos de un minuto (Ant seguía «instalado» tras quitarlo).
        const commands = read('src-tauri/src/packages/commands.rs');
        const check = commands.slice(commands.indexOf('pub fn install_check('),
            commands.indexOf('let catalog = install_actions::get_install_actions(&context, &t);', commands.indexOf('pub fn install_check(')));
        const invalidate = commands.slice(commands.indexOf('fn invalidate_detection_caches() {'),
            commands.indexOf('\n}\n', commands.indexOf('fn invalidate_detection_caches() {')));
        return check.includes('crate::path_env::clear_which_cache();')
            && invalidate.includes('crate::path_env::clear_which_cache();');
    })()
    // Y que al reabrir el panel se compruebe de nuevo lo que se acaba de
    // tocar, con las acciones que antes no aplicaban («Instalar Ant»).
    && read('src/components/DependenciesPanel.svelte').includes('async function recheckRanFamilies()')
    && read('src/components/DependenciesPanel.svelte').includes('rememberRanFamily(action);')
    && read('src/components/DependenciesPanel.svelte').includes('void recheckRanFamilies();')
    && read('src/components/DependenciesPanel.svelte').includes('function checkIds(requested: string[], addNew = false)')
    && docs.includes('E2E_ADMIN_ACTIONS_ONLY'));
// 05-12, tras la build 110: con Ant quitado, su tarjeta seguía ofreciendo
// «Ver versión instalada». Un diagnóstico que el backend ofrece con
// `requires` se va cuando la comprobación confirma que la herramienta falta.
check('Dependencias: tras quitar una herramienta no queda su «Ver versión» y admin-actions mira la tarjeta', (() => {
    const panel = read('src/components/DependenciesPanel.svelte');
    const rules = read('src/lib/dependency-check.ts');
    const smoke = read('tests/e2e/smoke.mjs');
    const logic = read('scripts/test-frontend-logic.mjs');
    const merge = rules.slice(rules.indexOf('export function mergeConfirmedCheck('));
    return rules.includes('return isDiagnosticAction(action) && !action.requiresCmd;')
        && merge.includes('|| keepsWhenAbsent(action))')
        && merge.includes('(isInstallAction(action) || keepsWhenAbsent(action))')
        && !merge.includes('isDiagnosticAction(action)')
        && panel.includes('actions = mergeConfirmedCheck(actions, familyIds, result.actions, addNew);')
        && logic.includes("importTypeScript('src/lib/dependency-check.ts')")
        && smoke.includes('const panelShows = async (base, step) =>')
        && smoke.includes("hidden: [`${base}-update`, `${base}-uninstall`, `${base}-version`]")
        && smoke.includes('entry.panelAfter = await panelShows(base, step);')
        && docs.includes('`keepsWhenAbsent`');
})());
// 06-12 (Romen): suites opcionales (destructiva y entornos omitidos), las
// intermitentes tres veces y solo en releases verdes, los programas que su
// instalador deja fuera del PATH y la instalación real que exige poder usar.
// 06-12 (Romen): el informe de la build se sube con la release: una página
// que no carga nada de fuera, con los datos dentro, y un zip de adjuntos.
{
    const report = await import('./build-report.mjs');
    const page = read('scripts/build-report-page.html');
    const inlined = report.inlineJson({ text: '</script><script>alert(1)</script>' });
    check('El informe de la build es una página autocontenida con los datos dentro y adjuntos en zip',
        !/(?:src|href)=["']?https?:/iu.test(page) && !page.includes('fetch(')
        && page.includes('<!--DATOS-->') && page.includes("document.getElementById('report-data')")
        && !inlined.includes('</script>')
        && report.renderPage(page, { label: '1', version: '1.0.0' }, {}).includes('<script id="report-data" type="application/json">')
        && report.parseArgs(['--label', '111', '--no-zip']).zip === false
        && report.parseStages(['larga codigo 0 2026-12-05T16:17:40']).at(0)?.code === 0
        && read('package.json').includes('"report:build": "node scripts/build-report.mjs"')
        && docs.includes('npm run report:build -- --label <etiqueta>'));
}
check('Suites opcionales, intermitentes ×3 y programas fuera del PATH', (() => {
    const suites = read('tests/e2e/suites.mjs');
    const probes = read('scripts/e2e-environment-probes.mjs');
    const paths = read('src-tauri/src/packages/program_paths.rs');
    const process = read('src-tauri/src/infrastructure/process.rs');
    return suites.includes('export const INTERMITTENT_REPEAT = 3;')
        && suites.includes("    destructiva: {")
        && suites.includes("E2E_DESTRUCTIVE_HYPERV: 'activar'")
        && suites.includes("'destructiva-tras-reinicio': {")
        && suites.includes("'entornos-opcionales': {")
        && smoke.includes('async function exerciseOptionalEnvironments()')
        && smoke.includes("if (probe.kind !== 'ai') await captureScreenshot(")
        && smoke.includes("versionOk = (await runAction({ ...versionAction, family: sameFamily(base) }, 'button')).ok;")
        && smoke.includes("if (hypervStep === 'activar') {")
        && smoke.includes("process.env.E2E_REAL_INSTALL_VERIFY_INSTALLED === '1'")
        && smoke.includes('const unusable = usable.filter((item) => item.version && !item.ok);')
        && smoke.includes("list(process.env.E2E_REAL_INSTALL_ADOPT)")
        && smoke.includes("await invokeJson('store_adopt_run', { ids: chosen.map((item) => item.id) });")
        && read('src-tauri/src/config/store_adopt.rs').includes('fn ghcup_folders(')
        && read('src-tauri/src/config/store_adopt.rs').includes('fn robocopy_copy_flags(elevated: bool)')
        && probes.includes('export function optionalEnvironmentProbe(')
        && paths.includes('pub fn program_bin_dirs_from(')
        && paths.includes('fn encuentra_cada_programa_por_su_registro_su_carpeta_propia_o_program_files()')
        && process.includes('fn las_carpetas_de_programas_fuera_del_path_van_detras_sin_repetirse()')
        && read('src-tauri/src/packages/commands.rs').includes('crate::packages::program_paths::refresh();')
        && read('src-tauri/src/config/toolchain_store.rs').includes('crate::packages::program_paths::refresh();')
        // Chocolatey elevado con gsudo y la carpeta propia (suite destructiva).
        && read('src-tauri/src/packages/commands.rs').includes('elevated_environment_prefix(&crate::process::extra_environment())')
        && read('src-tauri/src/packages/commands.rs').includes('fn is_version_action(')
        && read('src-tauri/src/packages/commands.rs').includes('if listed == Some(true) && inventory.targeted_allowed && command != "__package__" {')
        && read('src-tauri/src/packages/commands.rs').includes('fn la_accion_ve_las_carpetas_que_la_app_acaba_de_anadir()')
        && read('src/components/TerminalPane.svelte').includes('horizontalScrollAfterResize(scrollBeforeResize, currentMaximum, textEnd)')
        && !read('src/components/TerminalPane.svelte').includes('restoreAtHorizontalEnd')
        // 30-12: el foco que vuelve a la ventana no mueve a quien está leyendo.
        && read('src/components/TerminalPane.svelte').includes('Math.min(horizontalReadLeft, viewport.scrollWidth - viewport.clientWidth)')
        && read('tests/e2e/smoke.mjs').includes('await exerciseHorizontalReadingFocus();')
        && read('scripts/test-frontend-logic.mjs').includes('escribiendo no se salta al extremo')
        && read('src-tauri/src/packages/actions.rs').includes('fn actualizar_todo_reintenta_elevado_solo_lo_que_pide_administrador()')
        && read('src-tauri/src/packages/actions.rs').includes('"winget-upgrade",\n            "Actualizar todo con winget",\n            updates::winget_upgrade_all(crate::preferences::current().update_reinstall),')
        && read('src-tauri/src/packages/commands.rs').includes('if let Some(rest) = command.strip_prefix("<# ") {')
        && read('src-tauri/src/packages/actions.rs').includes('$wtPending = @($wtSeen | Where-Object { $wtDone -notcontains $_ -and -not $wtDeferred.Contains($_) } |')
        && read('src-tauri/src/config/programs.rs').includes('fn el_bloque_antiguo_del_perfil_se_pone_al_dia_en_su_sitio()')
        && read('src-tauri/src/config/programs.rs').includes('fn los_recomendados_incluyen_utf8_y_rutas_largas_y_no_tocan_la_coautoria()')
        && /if !crate::platform::windows_integration::automated\(\) \{[^}]*system::refresh_profile_blocks\(\);\s*apply_recommended\(\);/u.test(read('src-tauri/src/config/programs.rs'))
        && ['scripts/run-e2e-suite.mjs', 'scripts/test-installer.mjs'].every((file) => read(file).includes('restorePowerShellProfiles(profilesBefore)'))
        // 07-12: el pie de Ajustes fuera del scroll, su E2E y el informe solo.
        && read('src/components/Panel.svelte').includes('<div class="panel-footer" data-testid="panel-footer">')
        && read('src/components/SettingsPanel.svelte').includes('footer={draft ? settingsFooter : undefined}')
        && !/position:\s*sticky/u.test(read('src/components/SettingsPanel.svelte'))
        && suites.includes("{ id: 'settings-nav'")
        && smoke.includes('const settingsNavOnly = process.env.E2E_SETTINGS_NAV_ONLY')
        && read('windows/build-stages.ps1').includes("Invoke-Logged 'informe de la versión'")
        // 08-12: el informe lo firma Darkeiser003 (coautores aparte) y compara con lo
        // publicado en GitHub, no con otras builds; QuickLook se nombra si WinGet lo salta.
        && read('scripts/build-report.mjs').includes("export const DEFAULT_AUTHOR = 'Darkeiser003';")
        && read('scripts/release-changes.mjs').includes('export function latestPublication(releases)')
        // 14-12: el informe explica (funciones, ajustes y pruebas de la
        // plantilla rellenada), no cuenta commits ni líneas; abre los vídeos
        // del zip y dice qué campos faltan.
        && read('scripts/build-report-page.html').includes('function functionsSection(c)')
        && read('scripts/build-report-page.html').includes('function settingsSection(c)')
        && read('scripts/build-report-page.html').includes('function pendingBanner(d)')
        && read('scripts/build-report-page.html').includes('function openVideo(path, seconds, caption)')
        && !read('scripts/build-report-page.html').includes('function changesSection(c)')
        && read('scripts/build-report.mjs').includes("from './report-content.mjs';")
        && read('scripts/assemble-release.mjs').includes('campos por rellenar')
        && read('scripts/publish-github-release.mjs').includes('no se publica una plantilla')
        && read('windows/build-stages.ps1').includes('<meta name="wterminal-report-pending" content="(\\d+)">')
        && read('scripts/build-report.mjs').includes('AVISO: el informe es una plantilla con')
        && !/orquestador de la VM|desde la build anterior/u.test(read('scripts/build-report-page.html'))
        && read('src-tauri/src/packages/actions.rs').includes(') no entra en la actualización conjunta: se intenta aparte.')
        // Build 120: la huella al abrir Ajustes espera al guardado en vuelo, y
        // settings-search corre con los guardados retrasados para que la
        // carrera se dé siempre.
        && read('src/App.svelte').includes('fingerprintWhenSettled(app.preferencesQueuedSoFar()')
        // 09-12: al cerrar Ajustes, su guardado automático pendiente sale ya a
        // la cola, y la comprobación del perfil lo espera.
        && read('src/components/SettingsPanel.svelte').includes('export function flushPendingSave(): Promise<void>')
        && read('src/App.svelte').includes("considerProfileUpdate(before, settings?.flushPendingSave() ?? Promise.resolve());")
        && read('src/App.svelte').includes('before = await beforeSettled;')
        // 11-12: gsudo fuera del PATH del proceso se busca donde lo deja cada
        // instalación (Christian), y el mensaje del commit no se aplasta.
        && read('src-tauri/src/infrastructure/path_env.rs').includes('return crate::platform::gsudo_known_location();')
        && read('src-tauri/src/platform/windows/elevation.rs').includes('fn gsudo_fuera_del_path_se_busca_donde_lo_deja_cada_instalacion()')
        && read('src/components/GithubRepoManager.svelte').includes('data-testid="gh-manage-git-files"')
        // 11-12: gsudo registrado sin archivos se repara; «Actualizar todo» da
        // siempre su veredicto; lo que espera tras un guardado en vuelo entra
        // en la cola al cerrar Ajustes, y la prueba fuerza esa carrera.
        && read('src-tauri/src/packages/actions.rs').includes('format!("{}; {GSUDO_REPAIR}", winget_install_command(tool.pkg))')
        && read('src-tauri/src/platform/windows/elevation.rs').includes('fn sin_la_union_current_vale_la_version_mas_alta_de_su_carpeta()')
        && read('src-tauri/src/packages/actions.rs').includes("Se aplican al volver a abrirlas")
        && read('src-tauri/src/packages/actions.rs').includes('$LASTEXITCODE -eq 0 -and $wtList -match [regex]::Escape($_)')
        && read('src-tauri/src/packages/actions.rs').includes("'\\b(1303|1304|1310|1925|1926|1730)\\.'")
        && read('src/components/SettingsPanel.svelte').includes('sentBehind = enqueueSave(pending.changes, pending.queued)')
        && read('src/components/SettingsPanel.svelte').includes('await enqueueSave(draftChanges(normalizedDraft, lastQueuedDraft ?? draftBase), normalizedDraft);')
        && smoke.includes("'el apagado de la casilla, guardándose'")
        && /\.manage > \*\s*\{\s*flex-shrink: 0;/u.test(read('src/components/GithubRepoManager.svelte'))
        && read('src/components/SettingsPanel.svelte').includes('const merged = draftAfterLoad(app.preferences, draftAtStart, draft, unsavedAtStart);')
        && read('src/App.svelte').includes("perf.mark('profile.update.check'")
        && smoke.includes('No salió el aviso de guardar en el perfil:')
        && read('scripts/test-frontend-logic.mjs').includes('lo tocado mientras carga se pone encima de lo recién leído')
        && /await app\.preferencesQueuedSoFar\(\);\s*if \(serial !== loadSerial\) return;[\s\S]{0,200}await app\.reloadPreferences\(\);/u.test(read('src/components/SettingsPanel.svelte'))
        && suites.includes("E2E_SETTINGS_SEARCH_ONLY: '1', LTERMINAL_E2E_SETTINGS_SAVE_DELAY_MS: '3000'")
        // 12-12: `:ui-scale` y `:keys` existen (la paleta enseñaba `:ui-scale +`
        // sin que el parser lo conociera), la E2E de la paleta los usa, y las
        // respuestas de las órdenes internas y la ayuda salen del catálogo.
        && read('src-tauri/src/terminal/internal_commands.rs').includes('"ui-scale" | "uiscale" | "scale" | "zoom" | "escala" => "uiScale"')
        && read('src-tauri/src/terminal/internal_commands.rs').includes('fn el_tamano_de_la_interfaz_y_los_atajos_tienen_su_orden()')
        && smoke.includes("await filterPalette(':ui-scale 110', 'internal:raw');")
        && smoke.includes("await filterPalette(':keys newtab', 'internal:raw');")
        && read('scripts/test-frontend-logic.mjs').includes('pero el parser Rust no reconoce :${verb}')
        && read('scripts/verify-i18n.mjs').includes('respuesta interna sin traducir')
        && read('src-tauri/src/terminal/aliases.rs').includes('fn la_ayuda_sale_en_el_idioma_de_la_interfaz_con_las_ordenes_nuevas()')
        && read('src-tauri/src/environments/agent_guide.rs').includes('fn el_tema_atajos_lleva_todos_los_atajos_y_solo_ellos()')
        && read('src-tauri/src/app/commands.rs').includes('fn el_retraso_de_guardar_ajustes_solo_existe_en_e2e()')
        && read('windows/build-stages.ps1').includes('--git-snapshot')
        && read('package.json').includes('run test:build-report')
        && read('package.json').includes('run test:e2e-footer-paint')
        && process.includes('Some(output) if winget_answered(&output.status) => {')
        && process.includes('fn la_lista_de_winget_sin_coincidencias_es_una_respuesta_y_no_un_fallo()')
        && read('src-tauri/src/config/toolchain_store.rs').includes('let Ok(kind) = entry.file_type() else {')
        && read('src-tauri/src/infrastructure/path_env.rs').includes('fn el_path_del_proceso_sigue_al_persistente_sin_tocar_lo_del_lanzador()')
        && (() => { const c = read('src-tauri/src/packages/commands.rs'); const check = c.slice(c.indexOf('pub fn install_check('), c.indexOf('let catalog = install_actions::get_install_actions(&context, &t);', c.indexOf('pub fn install_check('))); return check.includes('crate::path_env::refresh_system_path();'); })()
        && read('src-tauri/src/packages/actions.rs').includes('let package_only = format!("chocolatey:{}|__package__", tool.pkg);')
        && read('src-tauri/src/packages/actions.rs').includes("[Environment]::SetEnvironmentVariable('ChocolateyToolsLocation', $env:ChocolateyToolsLocation, 'User')")
        && docs.includes('INTERMITTENT_REPEAT');
})());
// 04-12: Git instalado desde el catálogo (carpeta propia) no salía como Git
// Bash, y Nushell solo era entorno en Linux.
check('Git Bash se detecta en la carpeta propia y junto al git del PATH, y Nushell es entorno en Windows',
    read('src-tauri/src/environments/mod.rs').includes('pub fn git_for_windows_root(')
    && read('src-tauri/src/environments/mod.rs').includes('fn git_bash_tambien_en_la_carpeta_propia_o_junto_al_git_del_path()')
    && read('src-tauri/src/environments/mod.rs').includes('fn nushell_en_windows_se_abre_en_modo_seguro_de_repl()')
    && read('scripts/e2e-environment-probes.mjs').includes("const interactiveReplShellIds = new Set(['nu', 'xonsh', 'elvish']);"));

if (failures.length) {
    console.error(`Superficie de tests incompleta (${failures.length}/${checks.length} comprobaciones fallidas):`);
    for (const failure of failures) console.error(`- ${failure}`);
    process.exit(1);
}
console.log(`Superficie de tests verificada (${checks.length} contratos).`);
reportChecks(checks.length);
