// Prueba real del instalador NSIS de Windows (cambia el equipo y lo deja
// como estaba). Uso:
//   node scripts/test-installer.mjs --installer release/WTerminal-X-x64-setup.exe
//        [--release-dir src-tauri/target/dist/WTerminal-X] [--out artifacts/installer-test] [--video] [--quick]
//
// 0. Si hay un SHA256SUMS.txt junto al instalador, su huella debe coincidir.
// 1. Se niega a actuar si ya hay un WTerminal instalado: nunca toca la
//    instalación del usuario.
// 2. Un único aviso de UAC lanza windows/test-installer-elevated.ps1, que
//    instala en silencio y espera.
// 3. Comprueba archivos, entrada de desinstalación, accesos directos y que el
//    ejecutable instalado es el de la release (solo puede cambiar la marca de
//    tipo de paquete que Tauri escribe al empaquetar).
// 4. Ejecuta el recorrido E2E completo sobre la aplicación instalada.
// 5. Enciende toda la integración con Windows de la copia instalada: menús,
//    las extensiones, buscador y terminal predeterminada.
// 6. Pide la desinstalación.
// 7. Recorre a la vista las páginas del instalador y del desinstalador, con una
//    captura de cada una (scripts/capture-installer-pages.ps1; no con --quick).
// 8. Comprueba que no queda nada, ni en el PATH del usuario ni en su registro.
import { execFile as execFileCallback } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync } from 'node:fs';
import { mkdir, readFile, readdir, rm, writeFile } from 'node:fs/promises';
import { basename, dirname, join, relative, resolve } from 'node:path';
import { release } from 'node:os';
import process from 'node:process';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { promisify } from 'node:util';
import { runSmokeScenario } from '../tests/e2e/run-scenario.mjs';
import { planSuites } from '../tests/e2e/suites.mjs';
import { describeWindowsPathChange, restoreWindowsPathIntegration, sameWindowsPathSnapshot, snapshotWindowsPathIntegration } from '../tests/e2e/windows-path-guard.mjs';
import { restorePowerShellProfiles, snapshotPowerShellProfiles } from '../tests/e2e/powershell-profile-guard.mjs';
import { restoreDefaultTerminal, SERVER_CLSID, snapshotDefaultTerminal } from '../tests/e2e/default-terminal-guard.mjs';
import { dropPowerShell7ModulePath } from '../tests/e2e/powershell-env.mjs';
// Lanzado desde PowerShell 7, el PSModulePath heredado rompe los powershell.exe 5.1
// que lanzan estas pruebas (ver tests/e2e/powershell-env.mjs).
dropPowerShell7ModulePath();

const execFile = promisify(execFileCallback);
const projectRoot = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const BUNDLE_MARKER = Buffer.from('__TAURI_BUNDLE_TYPE_VAR_');

const sleep = (ms) => new Promise((resolveSleep) => setTimeout(resolveSleep, ms));

async function powershellJson(script) {
    const { stdout } = await execFile('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command', script], { windowsHide: true, maxBuffer: 4 * 1024 * 1024 });
    const text = stdout.trim();
    return text ? JSON.parse(text) : null;
}

/** Entrada de desinstalación de WTerminal (HKLM/HKCU, vistas de 64 y 32 bits). */
export async function findInstalledWTerminal() {
    const entry = await powershellJson(`$roots = @(
    'HKLM:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall',
    'HKLM:\\Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall',
    'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall')
$entry = Get-ChildItem $roots -ErrorAction SilentlyContinue | Get-ItemProperty -ErrorAction SilentlyContinue | Where-Object { $_.DisplayName -eq 'WTerminal' } | Select-Object -First 1
if ($entry) { @{ displayVersion = "$($entry.DisplayVersion)"; installLocation = "$($entry.InstallLocation)".Trim('"'); uninstallString = "$($entry.UninstallString)"; publisher = "$($entry.Publisher)" } | ConvertTo-Json -Compress }`);
    return entry;
}

function sha256(buffer) {
    return createHash('sha256').update(buffer).digest('hex');
}

/**
 * El empaquetador de Tauri escribe en el ejecutable del instalador el tipo de
 * paquete (`__TAURI_BUNDLE_TYPE_VAR_NSS` frente a `..._UNK` de la release).
 * Cualquier otra diferencia significa que se instaló otro binario.
 */
export function compareInstalledBinary(installed, release) {
    if (installed.length !== release.length) {
        return { identical: false, reason: `tamaños distintos (${installed.length} frente a ${release.length})` };
    }
    // El binario contiene la cadena varias veces (constantes de comparación y
    // la variable que se parchea): solo se admiten diferencias en los tres
    // bytes que siguen a alguna aparición.
    const windows = [];
    for (let at = release.indexOf(BUNDLE_MARKER); at >= 0; at = release.indexOf(BUNDLE_MARKER, at + 1)) {
        windows.push(at + BUNDLE_MARKER.length);
    }
    const differences = [];
    for (let index = 0; index < release.length; index += 1) {
        if (installed[index] !== release[index]) differences.push(index);
    }
    const inMarker = (offset) => windows.some((start) => offset >= start && offset < start + 3);
    const unexpected = differences.filter((offset) => !inMarker(offset));
    const patched = windows.find((start) => differences.some((offset) => offset >= start && offset < start + 3)) ?? windows[0];
    return {
        identical: unexpected.length === 0,
        differences: differences.length,
        bundleMarker: patched !== undefined
            ? { release: release.subarray(patched, patched + 3).toString('latin1'), installed: installed.subarray(patched, patched + 3).toString('latin1') }
            : null,
        reason: unexpected.length ? `${unexpected.length} bytes distintos fuera de la marca de Tauri (primero en ${unexpected[0]})` : null,
    };
}

/**
 * Compara el instalador con su línea de SHA256SUMS.txt, si hay uno a su lado.
 * Un apagado brusco poco después de publicar dejó el instalador con su final a
 * ceros y NSIS solo respondía «código 2»: así el fallo dice qué pasa.
 * @returns {null | {ok: boolean, message?: string}}
 */
export function installerIntegrity(installerBuffer, installerName, manifestText) {
    if (typeof manifestText !== 'string') return null;
    const entry = manifestText.split(/\r?\n/u)
        .map((row) => row.trim().match(/^([0-9a-f]{64})\s+\*?(.+)$/iu))
        .find((match) => match && match[2] === installerName);
    if (!entry) {
        return { ok: false, message: `SHA256SUMS.txt no tiene la huella de ${installerName} (manifiesto dañado o de otra build): vuelve a publicar la release.` };
    }
    const actual = sha256(installerBuffer);
    const expected = entry[1].toLowerCase();
    return actual === expected
        ? { ok: true }
        : { ok: false, message: `El instalador no coincide con SHA256SUMS.txt (${actual.slice(0, 12)}… frente a ${expected.slice(0, 12)}…): está dañado, por ejemplo tras un apagado brusco; vuelve a publicar la release.` };
}

async function waitForFile(path, timeoutMs, errorPath) {
    const deadline = Date.now() + timeoutMs;
    while (Date.now() < deadline) {
        if (existsSync(path)) {
            await sleep(300);
            return JSON.parse((await readFile(path, 'utf8')).replace(/^\uFEFF/u, ''));
        }
        if (errorPath && existsSync(errorPath)) {
            const failure = JSON.parse((await readFile(errorPath, 'utf8')).replace(/^\uFEFF/u, ''));
            throw new Error(`El instalador elevado falló: ${failure.message}`);
        }
        await sleep(1000);
    }
    return null;
}

/** Lo que hay de WTerminal en el registro del usuario: claves con su nombre y
 *  valores que llevan a su carpeta. */
export async function registryTraces(installDir) {
    const classes = 'HKCU\\Software\\Classes';
    const places = [classes, 'HKCU\\Software\\WTerminal', 'HKCU\\Software\\RegisteredApplications',
        'HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\App Paths', 'HKCU\\Console\\%%Startup'];
    const searches = [
        ...places.map((place) => [place, '/d', '/f', installDir]),
        [classes, '/k', '/f', 'WTerminal'],
        ['HKCU\\Console\\%%Startup', '/d', '/f', SERVER_CLSID],
    ];
    const found = await Promise.all(searches.map(async ([place, ...what]) => {
        try {
            return parseRegistryQuery((await execFile('reg.exe', ['query', place, '/s', ...what], { windowsHide: true, maxBuffer: 32 * 1024 * 1024 })).stdout);
        } catch {
            return []; // reg.exe termina con 1 si no encuentra nada.
        }
    }));
    return [...new Set(found.flat())].sort();
}

/** Las claves de una consulta de reg.exe, sin la caché de nombres que lleva Windows. */
export function parseRegistryQuery(text) {
    return text.split(/\r?\n/u).filter((line) => /^HKEY_/u.test(line) && !/\\Local Settings\\/iu.test(line));
}

/** El traspaso de las consolas de administrador (HKLM), que solo pone el instalador. */
async function adminTerminalRegistered() {
    return execFile('reg.exe', ['query', `HKLM\\Software\\Classes\\CLSID\\${SERVER_CLSID}\\LocalServer32`], { windowsHide: true }).then(() => true, () => false);
}

/** Enciende toda la integración de la copia instalada, como desde Ajustes. */
async function enableIntegration(executable) {
    const run = (...args) => execFile(executable, ['integration', ...args], { windowsHide: true, timeout: 60_000, maxBuffer: 16 * 1024 * 1024 });
    for (const item of ['menus', 'any-file', 'admin-menu', 'search']) await run('set', item, 'on');
    const associations = JSON.parse((await run('status', '--json')).stdout).extras.associations;
    const groups = [...new Set(associations.map((entry) => entry.group))];
    for (const group of groups) for (const verb of ['run', 'open', 'default']) await run('set', `assoc-group.${group}.${verb}`, 'on');
    // En un Windows anterior a 22H2 no la hay.
    const terminal = await run('set', 'default-terminal', 'on').then(() => true, () => false);
    return { extensions: associations.length, groups: groups.length, terminal };
}

function psQuote(value) {
    return `'${String(value).replace(/'/gu, "''")}'`;
}

/**
 * @returns {Promise<{status: 'passed'|'failed'|'skipped', summary: string, durationMs: number, steps: object[], scenario?: object}>}
 */
export async function runInstallerTest({ installer, releaseDir, out, smokeTimeoutMs = 45 * 60_000, video = false, quick = false, full = false }) {
    const startedAt = Date.now();
    const steps = [];
    const step = (name, ok, detail = '') => {
        steps.push({ name, ok, detail });
        process.stdout.write(`  ${ok ? 'OK ' : 'ERR'} ${name}${detail ? ` — ${detail}` : ''}\n`);
        return ok;
    };
    const finish = (status, summary, extra = {}) => ({ status, summary, durationMs: Date.now() - startedAt, steps, ...extra });

    if (process.platform !== 'win32') return finish('skipped', 'El instalador NSIS solo se prueba en Windows.');
    installer = resolve(projectRoot, installer);
    if (!existsSync(installer)) return finish('failed', `No existe el instalador: ${installer}`);
    releaseDir = resolve(projectRoot, releaseDir ?? '');
    const releaseExe = join(releaseDir, 'wterminal.exe');
    if (!existsSync(releaseExe)) return finish('failed', `No existe la release con la que comparar: ${releaseExe}`);
    const packageJson = JSON.parse(await readFile(join(projectRoot, 'package.json'), 'utf8'));

    const existing = await findInstalledWTerminal();
    if (existing || existsSync(join(process.env.ProgramFiles ?? 'C:\\Program Files', 'WTerminal', 'wterminal.exe'))) {
        return finish('skipped', `Ya hay un WTerminal instalado (${existing?.installLocation ?? 'Program Files'}): no se toca la instalación del usuario.`);
    }
    const manifestPath = join(dirname(installer), 'SHA256SUMS.txt');
    const integrity = installerIntegrity(await readFile(installer), basename(installer),
        existsSync(manifestPath) ? await readFile(manifestPath, 'utf8') : undefined);
    if (integrity && !integrity.ok) {
        step('Huella del instalador en SHA256SUMS.txt', false, integrity.message);
        return finish('failed', integrity.message);
    }
    if (integrity) step('Huella del instalador en SHA256SUMS.txt', true);

    out = resolve(projectRoot, out);
    const workDir = join(out, 'installer-work');
    const pagesDir = join(out, 'paginas');
    await rm(workDir, { recursive: true, force: true });
    await rm(pagesDir, { recursive: true, force: true });
    await mkdir(workDir, { recursive: true });
    const pathBefore = await snapshotWindowsPathIntegration();
    const profilesBefore = await snapshotPowerShellProfiles();
    const tracesBefore = await registryTraces(join(process.env.ProgramFiles ?? 'C:\\Program Files', 'WTerminal'));
    await snapshotDefaultTerminal();

    // Un único UAC: el ayudante elevado instala, espera y desinstala.
    const helper = join(projectRoot, 'windows', 'test-installer-elevated.ps1');
    const launcher = join(workDir, 'launch-elevated.ps1');
    await writeFile(launcher, `\uFEFF$arguments = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', ${psQuote(`"${helper}"`)}, '-Installer', ${psQuote(`"${installer}"`)}, '-WorkDir', ${psQuote(`"${workDir}"`)}${quick ? '' : `, '-PagesDir', ${psQuote(`"${pagesDir}"`)}`})
Start-Process -FilePath 'powershell.exe' -Verb RunAs -WindowStyle Hidden -ArgumentList $arguments
`);
    process.stdout.write('  Windows pedirá permiso de administrador (UAC) una sola vez para instalar y desinstalar.\n');
    try {
        await execFile('powershell.exe', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', launcher], { windowsHide: true });
    } catch (error) {
        return finish('failed', `No se obtuvo permiso de administrador (UAC rechazado o no disponible): ${String(error.message).split('\n')[0]}`);
    }

    let uninstallRequested = false;
    let scenario = null;
    let failure = null;
    try {
        const installed = await waitForFile(join(workDir, 'installed.json'), 10 * 60_000, join(workDir, 'elevated-error.json'));
        if (!installed) throw new Error('El instalador no terminó en 10 minutos (¿se aceptó el UAC?).');
        step('Instalación silenciosa', installed.exitCode === 0, `código ${installed.exitCode}`);
        const installDir = installed.installDir;
        const entry = await findInstalledWTerminal();
        step('Entrada en «Aplicaciones instaladas»', Boolean(entry) && entry.displayVersion === packageJson.version,
            entry ? `versión ${entry.displayVersion}, ${entry.installLocation}` : 'no aparece');
        for (const file of ['wterminal.exe', 'conpty.dll', 'OpenConsole.exe', 'uninstall.exe']) {
            step(`Archivo instalado: ${file}`, existsSync(join(installDir, file)));
        }
        const startMenu = join(process.env.ProgramData ?? 'C:\\ProgramData', 'Microsoft', 'Windows', 'Start Menu', 'Programs', 'WTerminal.lnk');
        const publicDesktop = join(process.env.PUBLIC ?? 'C:\\Users\\Public', 'Desktop', 'WTerminal.lnk');
        step('Acceso directo en el menú Inicio', existsSync(startMenu));
        step('Acceso directo en el escritorio público', existsSync(publicDesktop));
        const comparison = compareInstalledBinary(await readFile(join(installDir, 'wterminal.exe')), await readFile(releaseExe));
        step('wterminal.exe instalado = release (salvo la marca de Tauri)', comparison.identical,
            comparison.reason ?? (comparison.bundleMarker ? `marca ${comparison.bundleMarker.release}→${comparison.bundleMarker.installed}` : 'idéntico'));
        for (const file of ['conpty.dll', 'OpenConsole.exe']) {
            const same = sha256(await readFile(join(installDir, file))) === sha256(await readFile(join(releaseDir, file)));
            step(`${file} instalado = release`, same);
        }
        // Los archivos son los ya probados, comparados arriba: basta la prueba
        // corta, con su vídeo. `full` repite el recorrido entero (a mano).
        const scenarios = !full
            ? planSuites(['distribution']).map((item) => ({ ...item, id: `installed-${item.id}` }))
            : [{ id: 'installed-full', title: 'Recorrido E2E completo', env: video ? { E2E_CAPTURE_VIDEO: '1' } : {}, timeoutMs: smokeTimeoutMs }];
        for (const item of scenarios) {
            process.stdout.write(`  ${item.title} sobre la aplicación instalada…\n`);
            scenario = await runSmokeScenario({
                projectRoot,
                binary: join(installDir, 'wterminal.exe'),
                id: item.id,
                env: item.env,
                timeoutMs: item.timeoutMs,
                outDir: out,
            });
            step(`${item.title} sobre lo instalado`, scenario.status === 'passed', scenario.summary);
        }
        // Windows 11 22H2 (compilación 22621) es el primero con traspaso.
        const handoff = Number(release().split('.')[2]) >= 22_621;
        step('Consolas de administrador en WTerminal, de fábrica', await adminTerminalRegistered() === handoff, handoff ? '' : 'este Windows no lo admite');
        const integration = await enableIntegration(join(installDir, 'wterminal.exe'));
        const traces = await registryTraces(installDir);
        step('Integración con Windows encendida entera', integration.extensions > 100 && traces.length > integration.extensions,
            `${integration.extensions} extensiones en ${integration.groups} grupos, ${traces.length} claves, terminal predeterminada: ${integration.terminal ? 'sí' : 'no la hay en este Windows'}`);
    } catch (error) {
        failure = error;
        step('Prueba sobre la aplicación instalada', false, error.message);
    } finally {
        await writeFile(join(workDir, 'uninstall.request'), new Date().toISOString());
        uninstallRequested = true;
    }

    const uninstalled = uninstallRequested
        ? await waitForFile(join(workDir, 'uninstalled.json'), 6 * 60_000, join(workDir, 'elevated-error.json')).catch((error) => ({ error: error.message }))
        : null;
    if (!uninstalled || uninstalled.error) {
        step('Desinstalación silenciosa', false, uninstalled?.error ?? 'no terminó en 6 minutos');
    } else {
        step('Desinstalación silenciosa', uninstalled.exitCode === 0, `código ${uninstalled.exitCode}`);
        step('Sin ejecutable ni entrada de desinstalación', !uninstalled.executableExists && !uninstalled.uninstallEntryExists);
        const startMenu = join(process.env.ProgramData ?? 'C:\\ProgramData', 'Microsoft', 'Windows', 'Start Menu', 'Programs', 'WTerminal.lnk');
        const publicDesktop = join(process.env.PUBLIC ?? 'C:\\Users\\Public', 'Desktop', 'WTerminal.lnk');
        step('Sin accesos directos', !existsSync(startMenu) && !existsSync(publicDesktop));
    }
    let pages = [];
    if (!quick) {
        // Con el límite de cada página (120 s) y lo que tarda en instalar.
        await waitForFile(join(workDir, 'pages-done.json'), 15 * 60_000, join(workDir, 'elevated-error.json')).catch(() => null);
        const seen = await readFile(join(pagesDir, 'pages.json'), 'utf8').then((text) => JSON.parse(text.replace(/^\uFEFF/u, '')), () => null);
        step('Páginas del instalador y del desinstalador', seen !== null && seen.failures.length === 0,
            seen ? seen.failures.join(' | ') || `${seen.installPages} y ${seen.uninstallPages} páginas` : `sin terminar: ${join(pagesDir, 'capture.log')}`);
        pages = (await readdir(pagesDir).catch(() => [])).filter((name) => name.endsWith('.png')).sort()
            .map((name) => ({ label: name.slice(0, -4), path: relative(projectRoot, join(pagesDir, name)) }));
    }
    const tracesAfter = await registryTraces(join(process.env.ProgramFiles ?? 'C:\\Program Files', 'WTerminal'));
    const left = tracesAfter.filter((key) => !tracesBefore.includes(key));
    step('Registro del usuario sin restos de la integración', left.length === 0,
        left.length ? `${left.length} claves: ${left.slice(0, 6).join(' | ')}` : '');
    step('Sin el traspaso de las consolas de administrador', !await adminTerminalRegistered());
    await restoreDefaultTerminal().catch((error) => step('Terminal predeterminada como estaba', false, error.message));
    const pathAfter = await snapshotWindowsPathIntegration();
    if (!sameWindowsPathSnapshot(pathBefore, pathAfter)) {
        await restoreWindowsPathIntegration(pathBefore).catch(() => undefined);
        step('PATH del usuario intacto', false, `cambió durante la prueba (${describeWindowsPathChange(pathBefore, pathAfter)}); se ha restaurado`);
    } else {
        step('PATH del usuario intacto', true);
    }
    const profilesChanged = await restorePowerShellProfiles(profilesBefore);
    step('Perfiles de PowerShell intactos', profilesChanged.length === 0,
        profilesChanged.length ? `cambiaron ${profilesChanged.join(' y ')}; se han restaurado` : '');

    const failed = steps.filter((entry) => !entry.ok);
    const result = finish(failed.length === 0 && !failure ? 'passed' : 'failed',
        failed.length === 0 ? `Instalado, verificado (${steps.length} comprobaciones), E2E ${full ? 'completo' : 'corto'} y desinstalado sin restos` : `${failed.length} comprobaciones fallaron: ${failed.map((entry) => entry.name).join('; ')}`,
        { scenario, pages });
    await writeFile(join(out, 'installer-test.json'), JSON.stringify(result, null, 2));
    return result;
}

function parseArgs(argv) {
    const options = {};
    for (let index = 0; index < argv.length; index += 1) {
        const arg = argv[index];
        if (arg === '--installer') options.installer = argv[++index];
        else if (arg === '--release-dir') options.releaseDir = argv[++index];
        else if (arg === '--out') options.out = argv[++index];
        // Graba el recorrido sobre lo instalado sin repetir la suite «video».
        else if (arg === '--video') options.video = true;
        // Prueba corta de `distribution` en vez del recorrido completo.
        else if (arg === '--quick') options.quick = true;
        else throw new Error(`Opción desconocida: ${arg}`);
    }
    return options;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
    const options = parseArgs(process.argv.slice(2));
    if (!options.installer) throw new Error('Uso: node scripts/test-installer.mjs --installer <setup.exe> [--release-dir <carpeta>] [--out <carpeta>] [--video] [--quick]');
    const installerName = basename(options.installer);
    const version = installerName.match(/WTerminal-(.+)-x64-setup\.exe$/u)?.[1];
    options.releaseDir ??= join(dirname(options.installer), version ? `WTerminal-${version}` : '.');
    options.out ??= join('artifacts', 'installer-test', new Date().toISOString().replace(/[:.]/gu, '-'));
    const result = await runInstallerTest(options);
    process.stdout.write(`Instalador: ${result.status} — ${result.summary} (${Math.round(result.durationMs / 1000)} s)\n`);
    if (result.status === 'failed') process.exitCode = 1;
}
