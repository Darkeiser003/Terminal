// Prueba windows/test-downloaded-packages.ps1 sin compilar nada: un ZIP con un
// programa que se abre pasa, y un .exe que no lo es, o un ZIP sin la app, no.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { copyFile, mkdir, mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { windowsPowerShellEnvironment } from '../tests/e2e/powershell-env.mjs';

if (process.platform !== 'win32') {
    console.log('SKIP: la marca de Internet y Defender solo existen en Windows.');
    process.exit(0);
}

const directory = await mkdtemp(join(tmpdir(), 'wterminal-paquetes-'));
const powershell = (command) => spawnSync('powershell.exe', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-Command', command], { encoding: 'utf8', env: windowsPowerShellEnvironment() });
const quoted = (path) => `'${path.replaceAll("'", "''")}'`;
const open = (...packages) => powershell(`& ${quoted(resolve('windows/test-downloaded-packages.ps1'))} -Package ${packages.map(quoted).join(',')}; exit $LASTEXITCODE`);
const zip = async (name, program) => {
    const folder = join(directory, name);
    await mkdir(folder);
    if (program) await copyFile(program, join(folder, 'wterminal.exe'));
    else await writeFile(join(folder, 'leeme.txt'), 'sin la app');
    const path = `${folder}.zip`;
    assert.equal(powershell(`Compress-Archive -Path ${quoted(join(folder, '*'))} -DestinationPath ${quoted(path)}`).status, 0);
    return path;
};

try {
    // curl.exe viene con Windows, está firmado y contesta a --help con 0.
    const good = await zip('WTerminal-Unpacked-9.9.9', join(process.env.SystemRoot, 'System32', 'curl.exe'));
    const opened = open(good);
    // 2: se abre, pero en este equipo Defender está apagado (los de GitHub).
    assert([0, 2].includes(opened.status), `${opened.stdout}${opened.stderr}`);
    assert.match(opened.stdout, /\[OK\] WTerminal-Unpacked-9\.9\.9\.zip/u);

    const broken = join(directory, 'WTerminal-9.9.9-Portable.exe');
    await writeFile(broken, 'esto no es un programa');
    const both = open(good, broken);
    assert.equal(both.status, 1, 'uno que no se abre basta para fallar');
    assert.match(both.stdout, /\[X\] WTerminal-9\.9\.9-Portable\.exe/u);

    const empty = open(await zip('WTerminal-Unpacked-8.8.8'));
    assert.equal(empty.status, 1);
    assert.match(empty.stdout, /no trae wterminal\.exe/u);
    console.log('Paquetes recién descargados: uno bueno se abre; uno roto o sin la app hace fallar la build.');
} finally {
    await rm(directory, { recursive: true, force: true });
}
