// Comprueba el ejecutor de suites E2E sin lanzar la aplicación: catálogo,
// niveles de validación, argumentos, resumen y la comparación de binarios
// de la prueba del instalador.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { EXTRA_RELEASE_SUITES, INTERMITTENT_SCENARIOS, MANUAL_ONLY_SUITES, planSuites, splitPlan, SUITES, VALIDATION_LEVELS } from '../tests/e2e/suites.mjs';
import { scenarioSummaryLine } from '../tests/e2e/run-scenario.mjs';
import { failuresToRepeat, formatSummaryMarkdown, parseSuiteArgs } from './run-e2e-suite.mjs';
import { compareInstalledBinary, installerIntegrity, parseRegistryQuery } from './test-installer.mjs';
import { describeWindowsPathChange } from '../tests/e2e/windows-path-guard.mjs';
import { readPowerShellProfiles, restorePowerShellProfiles } from '../tests/e2e/powershell-profile-guard.mjs';

const smoke = await readFile('tests/e2e/smoke.mjs', 'utf8');

// Catálogo: identificadores únicos y cada variable E2E_* existe en el smoke.
const everyScenario = planSuites(Object.keys(SUITES).filter((name) => name !== 'installer'));
assert.equal(new Set(everyScenario.map((item) => `${item.suite}/${item.id}`)).size, everyScenario.length, 'identificadores de escenario repetidos');
for (const item of everyScenario) {
    assert(item.timeoutMs > 0, `${item.id} necesita un tiempo límite`);
    for (const key of Object.keys(item.env)) {
        assert(smoke.includes(key), `${item.id}: el smoke no reconoce ${key}`);
    }
}
assert.match(smoke, /const smokeReport = \{[^}]*binarySha256: createHash/u, 'cada recorrido apunta qué ejecutable probó');
// Los clics localizan y pulsan por selector con reintento ante «stale element
// reference»: un clic sobre un nodo ya localizado falla si Svelte lo rehace.
assert(smoke.includes('async function clickWhenReady(') && !/await click\(await findWhenReady\(/u.test(smoke),
    'los clics del smoke deben usar clickWhenReady (reintento ante nodos rehechos)');
// Un temporizador que abre procesos los acumula en cuanto uno tarda más que su
// intervalo (29-12: el ocultador de ventanas ahogaba la CPU 20 s por prueba).
assert.deepEqual([...smoke.matchAll(/setInterval\((.*)/gu)].map((match) => match[1]).filter((callback) => !/^\(\) => \{ void sample\(\); \}/u.test(callback)),
    ['() => {'], 'en el smoke, setInterval solo muestrea el vídeo (con su propio límite) y el de la página de prueba');
const focused = planSuites(['focused']);
for (const id of ['settings-footer', 'toolchain-store', 'path-integration', 'resize-type', 'queued-input', 'new-tab-echo-forced-race', 'tiny-grow', 'input-follow', 'long-input', 'scrollback-output', 'unsplit', 'tab-tools', 'command-marks', 'horizontal', 'horizontal-read', 'ansi-styles', 'cursor', 'mouse-selection', 'unicode-widths', 'inline-images', 'shell-assist', 'ai-environments', 'ai-tui', 'ai-real', 'installable-themes', 'skin-editor', 'terminal-links', 'command-palette', 'admin-permissions', 'banner-image', 'context-menu-edit', 'github-account', 'settings-search']) {
    assert(focused.some((item) => item.id === id), `la suite focused debe incluir ${id}`);
}
assert.equal(focused.filter((item) => item.scenario === 'new-tab-echo').length, 3, 'la primera orden en pestañas nuevas se repite tres veces');
assert.throws(() => planSuites(['inexistente']), /Suite desconocida/u);

// Modo reducido: cambia cómo se graba la auditoría, no lo que comprueba, y deja
// el modo largo tal cual. Sus variables también tienen que existir en el smoke.
const [longAudit] = planSuites(['dependency-audit']);
const [quickAudit] = planSuites(['dependency-audit'], { quick: true });
assert.equal(longAudit.env.E2E_DEPENDENCY_FIRST_PASS_COUNT_ONLY, undefined, 'el modo largo recorre las dos pasadas');
assert.equal(quickAudit.env.E2E_DEPENDENCY_FIRST_PASS_COUNT_ONLY, '1');
assert.equal(quickAudit.env.E2E_DEPENDENCY_AUDIT_ONLY, '1', 'el bloque reducido se suma al escenario, no lo sustituye');
assert(quickAudit.timeoutMs < longAudit.timeoutMs, 'el modo reducido tiene su propio límite');
for (const key of Object.keys(quickAudit.env)) assert(smoke.includes(key), `dependency-audit: el smoke no reconoce ${key}`);
assert.deepEqual(planSuites(['focused'], { quick: true }).map((item) => item.id), focused.map((item) => item.id), 'el modo reducido no quita regresiones enfocadas');
const distribution = planSuites(['distribution']);
assert(distribution.length > 0 && distribution.reduce((total, item) => total + item.timeoutMs, 0) <= 30 * 60_000, 'distribution es una prueba corta');
assert(distribution.some((item) => item.env.E2E_CAPTURE_VIDEO === '1'), 'cada forma de distribución deja su vídeo');
assert.equal(distribution.at(-1).env.E2E_CAPTURE_VIDEO, '1', 'el informe enlaza la última prueba de lo instalado: la que lleva vídeo');
assert.equal(parseSuiteArgs(['--level', 'release']).installerFull, undefined, 'el recorrido entero sobre lo instalado, solo a mano');
assert.equal(parseSuiteArgs(['--installer-full']).installerFull, true);
// Lo apartado sigue entero en «a-fondo», y su sustituta está en la validación.
const release = planSuites(VALIDATION_LEVELS.release.filter((name) => name !== 'installer'));
const inDepth = planSuites(['a-fondo']).map((item) => item.scenario);
for (const [apart, instead] of Object.entries({
    'settings-nav-in-depth': 'settings-nav', 'settings-roundtrip-in-depth': 'settings-roundtrip', 'distribution-panels': 'visual-tour',
    'update-retry': 'dependency-catalog', 'framework-categories': 'dependency-catalog', 'dependency-detection': 'dependency-catalog', 'dependency-actions': 'dependency-catalog',
})) {
    assert(inDepth.includes(apart) && !release.some((item) => item.scenario === apart), `${apart} va solo a mano`);
    assert(release.some((item) => item.scenario === instead), `${instead} sustituye a ${apart}`);
}
assert(release.every((item) => item.env.E2E_IN_DEPTH === undefined), 'nada a fondo en una versión');
assert(smoke.includes('if (dependencySampleWalk) await exerciseDependencyFamilies();'));
for (const level of ['quick', 'release']) assert(!VALIDATION_LEVELS[level].includes('video'), `${level}: el recorrido con vídeo lo graba el build sobre la carpeta`);

// Dos ventanas a la vez: solo con las marcadas, y ninguna se pierde ni se repite.
{
    const { together, alone } = splitPlan(release, 2);
    assert(together.length > 5 && together.every((item) => item.together), 'las que van a la vez son las marcadas');
    assert.deepEqual(new Set([...together, ...alone]), new Set(release));
    assert.equal(together.length + alone.length, release.length);
    assert(together.every((item) => item.env.E2E_CAPTURE_VIDEO !== '1'), 'el vídeo va solo');
    assert.deepEqual(splitPlan(release, 1), { together: [], alone: release });
    assert.equal(parseSuiteArgs([]).windows, 1);
    assert.equal(parseSuiteArgs(['--windows', '2']).windows, 2);
    assert.throws(() => parseSuiteArgs(['--windows', '9']), /1 o 2/u);
    assert(smoke.includes("process.env.E2E_TOGETHER === '1' ? ownApplicationPids"), 'cada prueba cierra solo su ventana');
}

// El README dice cuántas suites pasa una versión.
assert.match(await readFile(new URL('../README.md', import.meta.url), 'utf8'), new RegExp(`en ${VALIDATION_LEVELS.release.length} suites:`));

// Al final se repite lo que falló, salvo lo que ya se repite o cambia el equipo.
const ran = (suite, status, scenario = `${suite}-${status}`) => ({ suite, id: `${suite}-${status}`, scenario, status });
assert.deepEqual(failuresToRepeat([ran('focused', 'failed'), ran('focused', 'passed'), ran('video', 'timeout'), ran('focused', 'skipped'),
    ran('intermitentes', 'failed', 'settings-search'), ran('admin-actions', 'failed')]).map(({ id }) => id), ['focused-failed', 'video-timeout']);
assert.deepEqual(failuresToRepeat(Array.from({ length: 7 }, () => ran('focused', 'failed'))), [], 'con muchos fallos la causa es común');

// Niveles: solo suites existentes; la validación de release lo cubre todo.
for (const [level, names] of Object.entries(VALIDATION_LEVELS)) {
    for (const name of names) assert(SUITES[name], `${level} usa la suite inexistente ${name}`);
}
for (const name of ['focused', 'downloads', 'dependency-catalog', 'installer', ...EXTRA_RELEASE_SUITES]) {
    assert(VALIDATION_LEVELS.release.includes(name), `la validación de release debe incluir ${name}`);
}
// Toda suite está en algún nivel salvo las que cambian el equipo para siempre,
// reinician o preparan la máquina (21-12).
const inSomeLevel = new Set(Object.values(VALIDATION_LEVELS).flat());
for (const name of Object.keys(SUITES)) {
    // El recorrido completo, con su vídeo, lo ejecuta el build; `distribution`, la prueba del instalador.
    if (['full', 'video', 'distribution'].includes(name)) continue;
    assert(inSomeLevel.has(name) || MANUAL_ONLY_SUITES.includes(name), `la suite ${name} no está en ningún nivel ni en MANUAL_ONLY_SUITES`);
}
// Un modo del recorrido que no lanza ninguna suite no comprueba nada (28-12: había
// quince), y una suite que pide uno que no existe pasa el recorrido entero.
{
    const modes = (text) => new Set(text.match(/\bE2E_[A-Z_]+_ONLY\b/gu));
    const driver = modes(await readFile('tests/e2e/smoke.mjs', 'utf8'));
    const catalogue = modes(JSON.stringify(SUITES));
    const elsewhere = {
        E2E_LTOOLS_ONLY: 'scripts/test-ltools-e2e.mjs',
        E2E_LTOOLS_SETTINGS_ROUTE_ONLY: 'scripts/test-ltools-e2e.mjs',
        E2E_ADB_REFRESH_ONLY: 'solo Linux: simula adb con un script de sh',
        E2E_LANGUAGE_ONLY: 'trozo del recorrido completo (exerciseLanguageSwitch)',
        E2E_EXPLORER_DOUBLE_CLICK_ONLY: 'trozo del recorrido completo (exerciseExplorerDoubleClick)',
        E2E_AUTHOR_CREDITS_ONLY: 'trozo del recorrido completo (Easter-eggs de autoría)',
    };
    assert.deepEqual([...driver].filter((mode) => !catalogue.has(mode) && !elsewhere[mode]), [], 'modos del recorrido que ninguna suite lanza');
    assert.deepEqual([...catalogue].filter((mode) => !driver.has(mode)), [], 'modos que pide una suite y el recorrido no conoce');
}
for (const name of MANUAL_ONLY_SUITES) {
    assert(SUITES[name], `MANUAL_ONLY_SUITES nombra la suite inexistente ${name}`);
    assert(!inSomeLevel.has(name), `${name} se lanza solo a mano: no puede entrar en un nivel`);
}
// La que va en las builds comprueba lo mismo que la larga, sin su vídeo.
const [catalogCheck] = planSuites(['dependency-catalog']);
assert.equal(catalogCheck.env.E2E_DEPENDENCY_AUDIT_ONLY, '1');
assert.equal(catalogCheck.env.E2E_DEPENDENCY_SAMPLE_WALK, '1');
assert(catalogCheck.timeoutMs < longAudit.timeoutMs / 3, 'la prueba del catálogo es corta');
// Una intermitente mal escrita dejaría de repetirse sin avisar.
for (const id of INTERMITTENT_SCENARIOS) {
    assert(planSuites(['intermitentes']).some((item) => item.scenario === id), `la intermitente ${id} no existe`);
}
assert.equal(VALIDATION_LEVELS.release.at(-1), 'admin-actions', 'admin-actions quita y vuelve a poner herramientas: va la última');

// Argumentos.
assert.deepEqual(parseSuiteArgs(['--binary', 'x.exe']).suites, ['focused']);
assert.deepEqual(parseSuiteArgs(['--only', 'appearance,shell-assist']).only, ['appearance', 'shell-assist']);
assert.throws(() => parseSuiteArgs(['--only', 'no-existe']), /Escenarios desconocidos/u);
assert.deepEqual(parseSuiteArgs(['--level', 'release']).suites, VALIDATION_LEVELS.release);
assert.equal(parseSuiteArgs(['--level', 'release']).quick, false);
assert.equal(parseSuiteArgs(['--level', 'release']).installerVideo, true, 'lo instalado también deja su vídeo');
assert.deepEqual(parseSuiteArgs(['--level', 'quick']).suites, VALIDATION_LEVELS.quick);
assert.equal(parseSuiteArgs(['--level', 'quick']).quick, true);
assert.equal(parseSuiteArgs(['--suite', 'dependency-audit', '--quick']).quick, true);
assert.deepEqual(parseSuiteArgs(['--suite', 'focused,video', '--suite', 'video']).suites, ['focused', 'video']);
assert.throws(() => parseSuiteArgs(['--suite', 'nada']), /Suite desconocida/u);
assert.throws(() => parseSuiteArgs(['--binary']), /Falta el valor/u);
assert.throws(() => parseSuiteArgs(['--opcion-rara']), /Opción desconocida/u);
assert.equal(parseSuiteArgs(['--help']).help, true);

// Línea de resumen de cada escenario.
assert.equal(scenarioSummaryLine('E2E fase: x\nE2E log OK: sesión\nE2E OK: ventana (10 ms).\n'), 'E2E OK: ventana (10 ms).');
assert.equal(scenarioSummaryLine('E2E OK: algo\nError: se rompió\n    at x'), 'Error: se rompió');
assert.equal(scenarioSummaryLine('E2E OK: recorrido', 'Controles que desentonan: [\n1]'), 'Controles que desentonan: [ 1]', 'un fallo cuenta su motivo, no el «OK» anterior');

// Resumen en Markdown.
const markdown = formatSummaryMarkdown({
    binary: 'release/WTerminal-1.0.0/wterminal.exe',
    suites: ['focused'],
    startedAt: '2026-10-18T00:00:00.000Z',
    durationMs: 125_000,
    status: 'failed',
    counts: { passed: 1, failed: 1, skipped: 0 },
    warnings: ['Equipo cargado'],
    results: [
        { suite: 'focused', title: 'Uno', status: 'passed', durationMs: 5000, summary: 'E2E OK' },
        { suite: 'focused', title: 'Dos', status: 'failed', durationMs: 65_000, summary: 'Error: a | b' },
    ],
});
assert(markdown.includes('**CON FALLOS**') && markdown.includes('2 min 5 s') && markdown.includes('| focused | Dos | FALLO | 1 min 5 s | Error: a \\| b |'));
assert(markdown.includes('- Equipo cargado'));

// Prueba del instalador: solo puede cambiar la marca de tipo de paquete.
const marker = Buffer.from('xx__TAURI_BUNDLE_TYPE_VAR_UNKyy');
const nsis = Buffer.from('xx__TAURI_BUNDLE_TYPE_VAR_NSSyy');
assert.equal(compareInstalledBinary(nsis, marker).identical, true);
assert.deepEqual(compareInstalledBinary(nsis, marker).bundleMarker, { release: 'UNK', installed: 'NSS' });
assert.equal(compareInstalledBinary(Buffer.from('zx__TAURI_BUNDLE_TYPE_VAR_NSSyy'), marker).identical, false);
assert.equal(compareInstalledBinary(Buffer.from('xx'), marker).identical, false);
// Caso real: una constante «…_NSS» precede a la variable que se parchea.
const realRelease = Buffer.from('__TAURI_BUNDLE_TYPE_VAR_NSS__TAURI_BUNDLE_TYPE_VAR_UNKtext/css');
const realInstalled = Buffer.from('__TAURI_BUNDLE_TYPE_VAR_NSS__TAURI_BUNDLE_TYPE_VAR_NSStext/css');
assert.equal(compareInstalledBinary(realInstalled, realRelease).identical, true);
assert.deepEqual(compareInstalledBinary(realInstalled, realRelease).bundleMarker, { release: 'UNK', installed: 'NSS' });

// Antes de instalar, la huella del instalador debe coincidir con SHA256SUMS.txt
// (un apagado dejó su final a ceros y NSIS solo devolvía «código 2»).
const setup = Buffer.from('instalador de prueba');
const setupHash = createHash('sha256').update(setup).digest('hex');
assert.equal(installerIntegrity(setup, 'WTerminal-1.0.0-x64-setup.exe', undefined), null, 'sin manifiesto no se exige huella');
assert.deepEqual(installerIntegrity(setup, 'WTerminal-1.0.0-x64-setup.exe', `${setupHash}  WTerminal-1.0.0-x64-setup.exe\n`), { ok: true });
assert.deepEqual(installerIntegrity(setup, 'WTerminal-1.0.0-x64-setup.exe', `${setupHash.toUpperCase()} *WTerminal-1.0.0-x64-setup.exe\r\n`), { ok: true });
const damaged = Buffer.concat([setup.subarray(0, 10), Buffer.alloc(setup.length - 10)]);
assert.match(installerIntegrity(damaged, 'WTerminal-1.0.0-x64-setup.exe', `${setupHash}  WTerminal-1.0.0-x64-setup.exe`).message, /está dañado/u);
assert.match(installerIntegrity(setup, 'WTerminal-1.0.0-x64-setup.exe', '\0'.repeat(286)).message, /no tiene la huella/u);

// Los restos en el registro: las claves, no sus valores ni la caché de Windows.
assert.deepEqual(parseRegistryQuery([
    '', 'HKEY_CURRENT_USER\\Software\\Classes\\WTerminal.Script.ps1\\shell\\open\\command',
    '    (predeterminado)    REG_SZ    "C:\\Program Files\\WTerminal\\wterminal.exe" run "%1"', '',
    'HKEY_CURRENT_USER\\Software\\Classes\\Local Settings\\Software\\Microsoft\\Windows\\Shell\\MuiCache',
    'Fin de la búsqueda: 2 coincidencias.', '',
].join('\r\n')), ['HKEY_CURRENT_USER\\Software\\Classes\\WTerminal.Script.ps1\\shell\\open\\command']);

// El aviso «el PATH cambió» dice qué cambió.
const pathBefore = { path: 'C:\\a;C:\\b', kind: 'ExpandString', stateExists: false, state: [], variables: [] };
assert.equal(describeWindowsPathChange(pathBefore, { ...pathBefore }), 'sin diferencias visibles');
assert.equal(describeWindowsPathChange(pathBefore, { ...pathBefore, path: 'C:\\a;C:\\c' }), 'añadidas: C:\\c; quitadas: C:\\b');
assert.match(describeWindowsPathChange(pathBefore, { ...pathBefore, kind: 'String' }), /tipo ExpandString → String/u);
assert.match(describeWindowsPathChange(pathBefore, { ...pathBefore, stateExists: true, state: [{ name: 'x' }] }), /^integración:/u);
assert.match(describeWindowsPathChange({ ...pathBefore, variables: [{ name: 'x' }] }, pathBefore), /^variables:/u);

// Los perfiles de PowerShell vuelven byte a byte, también el que no existía.
const documents = await mkdtemp(join(tmpdir(), 'wterminal-perfiles-'));
try {
    const profile = (folder) => join(documents, folder, 'profile.ps1');
    const original = Buffer.from('\uFEFF# perfil del usuario, con tildes: añádelo\r\n');
    await mkdir(join(documents, 'PowerShell'));
    await writeFile(profile('PowerShell'), original);
    const profiles = await readPowerShellProfiles(documents);
    assert.deepEqual(await restorePowerShellProfiles(profiles), []);
    await writeFile(profile('PowerShell'), 'otra cosa');
    await mkdir(join(documents, 'WindowsPowerShell'));
    await writeFile(profile('WindowsPowerShell'), 'nuevo');
    assert.deepEqual(await restorePowerShellProfiles(profiles), [profile('WindowsPowerShell'), profile('PowerShell')]);
    assert((await readFile(profile('PowerShell'))).equals(original));
    assert.equal((await readPowerShellProfiles(documents))[0].content, null);
} finally {
    await rm(documents, { recursive: true, force: true });
}

console.log(`Suites E2E verificadas: ${Object.keys(SUITES).length} suites, ${everyScenario.length} escenarios y niveles ${Object.keys(VALIDATION_LEVELS).join('/')}.`);
