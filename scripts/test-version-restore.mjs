#!/usr/bin/env node

import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { spawn, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { basename, join, resolve, sep } from 'node:path';
import { tmpdir } from 'node:os';
import { setTimeout as delay } from 'node:timers/promises';
import { fileURLToPath } from 'node:url';
import { writeSource } from './lib/write-source.mjs';

const root = fileURLToPath(new URL('..', import.meta.url));
const manifests = [
    'package.json',
    'package-lock.json',
    'src-tauri/Cargo.toml',
    'src-tauri/Cargo.lock',
];
const testVersion = '98.76.54';
// En Windows, arrancar PowerShell y comprobar los requisitos del builder puede
// superar 20 s bajo carga de WebView2, antivirus o npm ci. El timeout sigue
// detectando bloqueos reales sin convertir esa latencia en un fallo espurio.
const childTimeoutMs = process.platform === 'win32' ? 90_000 : 20_000;

function snapshot() {
    return manifests.map((relative) => {
        const data = readFileSync(join(root, relative));
        return [relative, createHash('sha256').update(data).digest('hex')];
    });
}

function run(label, command, args) {
    const originals = manifests.map((relative) => [relative, readFileSync(join(root, relative))]);
    try {
        const result = spawnSync(command, args, {
            cwd: root,
            env: {
                ...process.env,
                // Como al lanzarlo desde PowerShell 7: la build no debe heredarlo.
                ...(process.platform === 'win32' ? { PSModulePath: 'C:\\Program Files\\PowerShell\\7\\Modules' } : {}),
                // En GitHub (CI=1) se exige firma antes de llegar al fallo.
                LTERMINAL_REQUIRE_SIGNING: '0',
                LTERMINAL_TEST_FAIL_AFTER_VERSION: '1',
                LTERMINAL_TEST_REMOVE_VERSION_BACKUP: '',
                LTERMINAL_TEST_EXIT_AFTER_VERSION: '',
            },
            encoding: 'utf8',
            timeout: childTimeoutMs,
            maxBuffer: 1024 * 1024,
        });
        assert.notEqual(result.status, null, `${label} no pudo iniciarse: ${result.error?.message ?? ''}`);
        assert.notEqual(result.status, 0, `${label} no falló después de aplicar la versión`);
        assert.match(`${result.stdout}\n${result.stderr}`, /Fallo\s+de\s+prueba\s+solicitado/u,
            `${label} falló antes de aplicar la versión: no se ha probado la restauración`);
        assert.deepEqual(snapshot(), before, `${label} dejó algún manifiesto modificado`);
    } finally {
        // Si se rompe justo la restauración que esta prueba protege, el propio
        // test debe devolver el checkout a su estado original antes de fallar.
        for (const [relative, contents] of originals) {
            writeSource(join(root, relative), contents);
        }
    }
}

function runMissingBackup(label, command, args) {
    const originals = manifests.map((relative) => [relative, readFileSync(join(root, relative))]);
    const result = spawnSync(command, args, {
        cwd: root,
        env: {
            ...process.env,
            LTERMINAL_REQUIRE_SIGNING: '0',
            LTERMINAL_TEST_FAIL_AFTER_VERSION: '',
            LTERMINAL_TEST_REMOVE_VERSION_BACKUP: 'package.json',
            LTERMINAL_TEST_EXIT_AFTER_VERSION: '1',
        },
        encoding: 'utf8',
        timeout: childTimeoutMs,
        maxBuffer: 1024 * 1024,
    });
    const output = `${result.stdout ?? ''}\n${result.stderr ?? ''}`;
    const recoveryName = output.match(/\b(lterminal-version-backup\.[A-Za-z0-9]+|(?:winslim-terminal|wterminal)-version-\d+)\b/)?.[1];
    const recoveryDir = recoveryName ? join(tmpdir(), recoveryName) : null;
    try {
        assert.notEqual(result.status, null, `${label} no pudo iniciarse: ${result.error?.message ?? ''}`);
        assert.notEqual(result.status, 0, `${label} anunció éxito sin la copia de seguridad`);
        // PowerShell puede insertar saltos de línea al representar un
        // NativeCommandError; aceptar whitespace entre las palabras evita que
        // el formato de la consola convierta una restauración correctamente
        // detectada en un falso negativo del test.
        assert.match(output, /Falta\s+la\s+copia\s+de\s+seguridad/i,
            `${label} no informó qué copia de seguridad faltaba`);
        assert.ok(recoveryDir, `${label} no indicó dónde dejó las copias recuperables`);
    } finally {
        // Este escenario provoca deliberadamente una restauración incompleta.
        // Reponer byte a byte el checkout hace que la prueba sea autocontenida.
        for (const [relative, contents] of originals) {
            writeSource(join(root, relative), contents);
        }
        if (
            recoveryDir
            && resolve(recoveryDir).startsWith(`${resolve(tmpdir())}${sep}`)
            && basename(recoveryDir) === recoveryName
        ) {
            rmSync(recoveryDir, { recursive: true, force: true });
        }
    }
    assert.deepEqual(snapshot(), before, `${label} dejó algún manifiesto modificado tras el rollback de la prueba`);
}

/** Otro programa que, en cuanto el archivo contiene `needle`, lo abre como un
 *  antivirus (proyectado en memoria): Windows niega la escritura mientras tanto. */
function holdOpen(path, needle, ms) {
    // Se proyecta en cada vuelta: la primera vez tarda, y entonces llegaría tarde.
    const script = `
$end = [DateTime]::UtcNow.AddSeconds(60)
while ([DateTime]::UtcNow -lt $end) {
    $stream = $map = $view = $null
    try {
        $stream = [IO.File]::Open($env:HOLD_PATH, 'Open', 'Read', 'ReadWrite, Delete')
        $map = [IO.MemoryMappedFiles.MemoryMappedFile]::CreateFromFile($stream, [NullString]::Value, 0, 'Read', $null, 'None', $true)
        $view = $map.CreateViewAccessor(0, 0, 'Read')
        if ([IO.StreamReader]::new($stream).ReadToEnd().Contains($env:HOLD_NEEDLE)) {
            [Console]::WriteLine('ABIERTO')
            Start-Sleep -Milliseconds $env:HOLD_MS
            exit 0
        }
    } catch [IO.IOException], [ArgumentException] {
    } finally {
        foreach ($item in $view, $map, $stream) { if ($item) { $item.Dispose() } }
    }
    Start-Sleep -Milliseconds 5
}
exit 1`;
    const child = spawn('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command', script], {
        env: { ...process.env, HOLD_PATH: path, HOLD_NEEDLE: needle, HOLD_MS: String(ms) },
        stdio: ['ignore', 'pipe', 'inherit'],
        windowsHide: true,
    });
    return {
        opened: new Promise((done) => { child.stdout.once('data', () => done(true)); child.once('close', () => done(false)); }),
        closed: new Promise((done) => { child.once('close', done); }),
        stop: () => child.kill(),
    };
}

/** Lo que se escribe mientras otro programa tiene abierto el archivo. */
async function writeWhileOpen() {
    const dir = mkdtempSync(join(tmpdir(), 'wterminal-write-source-'));
    const path = join(dir, 'package.json');
    try {
        writeFileSync(path, 'antes');
        const holder = holdOpen(path, 'antes', 1_200);
        assert.ok(await holder.opened, 'el otro programa no llegó a abrir el archivo');
        assert.throws(() => writeFileSync(path, 'x'), /UNKNOWN|EBUSY|EPERM/u, 'Windows ya no niega la escritura: esta prueba no prueba nada');
        writeSource(path, 'después');
        assert.equal(readFileSync(path, 'utf8'), 'después');
        await holder.closed;
        assert.throws(() => writeSource(join(dir, 'no-existe', 'a.json'), 'x'), /ENOENT/u, 'un error que no es pasajero sale al momento');
    } finally {
        rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
    }
}

const before = snapshot();
const linuxArgs = [
    'linux/build.sh', '--version', testVersion, '--non-interactive',
    '--skip-checks', '--no-extended-tests', '--no-install', '--no-run',
];
const crossWindowsArgs = [
    'linux/build-windows.sh', '--version', testVersion, '--non-interactive',
    '--skip-checks', '--no-install',
];
if (process.platform === 'win32') {
    // Git Bash no es un host Linux: los builders Bash detectan CYGWIN/MSYS y
    // rechazan correctamente la compilación cruzada desde Windows. No invoques
    // `bash` sin ruta aquí: System32 puede ser el lanzador de WSL y quedarse
    // esperando una distro, mientras que Git Bash falla antes del punto de
    // inyección que cubre esta prueba.
    console.log('SKIP: pruebas de scripts Bash; este Windows las ejecuta en WSL/Linux, no desde Git Bash.');
    const windowsArgs = [
        '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', 'windows/build.ps1',
        '-Version', testVersion, '-NonInteractive', '-SkipChecks',
        '-NoExtendedTests', '-NoInstaller', '-NoRun',
    ];
    await writeWhileOpen();
    run('windows/build.ps1', 'powershell.exe', windowsArgs);
    // Y con package.json abierto por otro justo cuando toca devolver la versión.
    // La restauración es casi inmediata: si el otro no llega antes, se repite.
    let opened = false;
    for (let attempt = 0; attempt < 10 && !opened; attempt += 1) {
        const holder = holdOpen(join(root, 'package.json'), testVersion, 1_500);
        run('windows/build.ps1 con package.json abierto', 'powershell.exe', windowsArgs);
        opened = await Promise.race([holder.opened, delay(300, false)]);
        holder.stop();
        await holder.closed;
    }
    assert.ok(opened, 'nadie llegó a abrir package.json: no se ha probado la restauración con el archivo ocupado');
    runMissingBackup('windows/build.ps1', 'powershell.exe', windowsArgs);
} else {
    run('linux/build.sh', 'bash', linuxArgs);
    run('linux/build-windows.sh', 'bash', crossWindowsArgs);
    runMissingBackup('linux/build.sh', 'bash', linuxArgs);
    runMissingBackup('linux/build-windows.sh', 'bash', crossWindowsArgs);
}

console.log(`Restauración de versión verificada: ${manifests.length} manifiestos sin cambios tras fallos controlados.`);
