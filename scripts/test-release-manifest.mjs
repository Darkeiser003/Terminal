import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { spawn } from 'node:child_process';

const directory = await mkdtemp(join(tmpdir(), 'lterminal-release-manifest-'));
const helper = resolve('scripts/create-release-manifest.mjs');

function run(...args) {
    return new Promise((resolvePromise, reject) => {
        const child = spawn(process.execPath, [helper, ...args], { encoding: 'utf8' });
        let stderr = '';
        child.stderr.on('data', (chunk) => { stderr += chunk; });
        child.on('error', reject);
        child.on('close', (code) => resolvePromise({ code, stderr }));
    });
}

try {
    const files = new Map([
        ['LTerminal-1.0.0-x86_64.AppImage', 'linux image payload'],
        ['WTerminal-Unpacked-1.0.0.zip', 'windows portable payload'],
        ['WTerminal-1.0.0-x64-setup.exe', 'windows installer payload'],
        ['WTerminal-1.0.0-Portable.exe', 'windows single-file payload'],
        ['LTerminal_1.0.0_amd64.deb', 'debian package payload'],
        ['LTerminal-1.0.0-1.x86_64.rpm', 'rpm package payload'],
        ['LTerminal-Unpacked-1.0.0-x86_64.tar.gz', 'linux folder payload'],
    ]);
    for (const [name, contents] of files) await writeFile(join(directory, name), contents);
    await writeFile(join(directory, 'unrelated.log'), 'must not be published');
    await writeFile(join(directory, 'SHA256SUMS.txt'), 'stale platform-only manifest\n');

    const result = await run('--directory', directory);
    assert.equal(result.code, 0, result.stderr);
    const manifest = await readFile(join(directory, 'SHA256SUMS.txt'), 'utf8');
    // Delante, las líneas `#` que dicen qué cubre; detrás, los hashes.
    const header = manifest.split('\n').filter((line) => line.startsWith('#'));
    assert.match(header.join('\n'), /Cubre: Windows x64 \(3 paquetes, sin informe\) y Linux x86_64 \(4 paquetes, sin informe\); release completa/u);
    const expected = [...files]
        .map(([name, contents]) => ({ name, hash: createHash('sha256').update(contents).digest('hex') }))
        .sort((left, right) => left.name < right.name ? -1 : left.name > right.name ? 1 : 0)
        .map(({ name, hash }) => `${hash}  ${name}`)
        .join('\n') + '\n';
    assert.equal(manifest.split('\n').filter((line) => !line.startsWith('#')).join('\n'), expected,
        'debe reemplazar el manifiesto previo por hashes de ambas plataformas, ordenados');
    assert.doesNotMatch(manifest, /unrelated\.log|stale platform/);

    await rm(join(directory, 'WTerminal-1.0.0-x64-setup.exe'));
    const insufficient = await run('--directory', directory);
    assert.notEqual(insufficient.code, 0, 'debe rechazar una publicación sin instalador Windows');
    assert.equal(await readFile(join(directory, 'SHA256SUMS.txt'), 'utf8'), manifest,
        'un intento incompleto no debe reemplazar el manifiesto anterior');

    // Sin el portable de un solo archivo tampoco vale: el actualizador lo busca.
    await writeFile(join(directory, 'WTerminal-1.0.0-x64-setup.exe'), 'windows installer payload');
    await rm(join(directory, 'WTerminal-1.0.0-Portable.exe'));
    const noPortable = await run('--directory', directory);
    assert.notEqual(noPortable.code, 0, 'debe rechazar una publicación sin el portable de un solo archivo');
    assert.match(noPortable.stderr, /portable de un solo archivo/u);

    // Solo Windows: el AppImage deja de ser obligatorio; el portable, no.
    await writeFile(join(directory, 'WTerminal-1.0.0-Portable.exe'), 'windows single-file payload');
    for (const name of ['LTerminal-1.0.0-x86_64.AppImage', 'LTerminal_1.0.0_amd64.deb', 'LTerminal-1.0.0-1.x86_64.rpm', 'LTerminal-Unpacked-1.0.0-x86_64.tar.gz']) {
        await rm(join(directory, name));
    }
    assert.notEqual((await run('--directory', directory)).code, 0, 'de serie Linux es obligatorio');
    const windowsOnly = await run('--directory', directory, '--platforms', 'windows');
    assert.equal(windowsOnly.code, 0, windowsOnly.stderr);
    const windowsManifest = await readFile(join(directory, 'SHA256SUMS.txt'), 'utf8');
    assert.equal(windowsManifest.trim().split('\n').filter((line) => !line.startsWith('#')).length, 3);
    assert.match(windowsManifest, /solo Windows x64: Linux va en su propio manifiesto/u);
    assert.notEqual((await run('--directory', directory, '--platforms', 'macos')).code, 0, 'sistema desconocido');

    // Con --with-report cada sistema trae su informe, un zip con su nombre
    // (con Informe.html y Adjuntos/ dentro): los de Windows y Linux están a
    // la vez sin pisarse.
    const noReport = await run('--directory', directory, '--platforms', 'windows', '--with-report');
    assert.notEqual(noReport.code, 0, 'sin el informe de Windows no sale');
    assert.match(noReport.stderr, /el informe de Windows/u);
    await writeFile(join(directory, 'WTerminal-1.0.0-informe-windows-x64.zip'), 'informe windows');
    await writeFile(join(directory, 'LTerminal-1.0.0-x86_64.AppImage'), 'linux image payload');
    await writeFile(join(directory, 'LTerminal-1.0.0-informe-linux-x86_64.zip'), 'informe linux');
    const both = await run('--directory', directory, '--with-report');
    assert.equal(both.code, 0, both.stderr);
    const bothManifest = await readFile(join(directory, 'SHA256SUMS.txt'), 'utf8');
    for (const name of ['WTerminal-1.0.0-informe-windows-x64.zip', 'LTerminal-1.0.0-informe-linux-x86_64.zip']) {
        assert.match(bothManifest, new RegExp(`  ${name.replace(/[.]/gu, '\\.')}\n`, 'u'), `falta ${name}`);
    }
    assert.match(bothManifest, /Windows x64 \(3 paquetes e informe\) y Linux x86_64 \(1 paquete e informe\); release completa/u);
    // El formato de antes del 14-12 (página y zip de adjuntos sueltos) ya no se publica.
    await writeFile(join(directory, 'WTerminal-1.0.0-informe-windows-x64.html'), 'página suelta');
    assert.notEqual((await run('--directory', directory, '--with-report')).code, 0, 'una página de informe suelta no se publica');
    await rm(join(directory, 'WTerminal-1.0.0-informe-windows-x64.html'));
    await writeFile(join(directory, 'WTerminal-1.0.0-informe-windows-x64-adjuntos.zip'), 'zip de adjuntos suelto');
    assert.notEqual((await run('--directory', directory, '--with-report')).code, 0, 'un zip de adjuntos suelto no se publica');
    await rm(join(directory, 'WTerminal-1.0.0-informe-windows-x64-adjuntos.zip'));
    await writeFile(join(directory, 'WTerminal-1.0.0-informe-mac.zip'), 'nombre raro');
    assert.notEqual((await run('--directory', directory)).code, 0, 'un informe que no es de un sistema conocido no se publica');

    console.log('Manifiesto de release unificado: hashes correctos, orden determinista, cabecera de cobertura, informes por sistema sin pisarse, portable y paquetes de Linux incluidos, no publicables excluidos e incompletos rechazados.');
} finally {
    await rm(directory, { recursive: true, force: true });
}
