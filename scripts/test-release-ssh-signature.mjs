import assert from 'node:assert/strict';
import { mkdtemp, readFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { spawn } from 'node:child_process';
import { gitSshKeygenCandidates, resolveSshKeygen, signSshManifest, verifySshManifest } from './lib/ssh-signing.mjs';

// El Git del PATH, viva donde viva (28-11: en la carpeta propia de WTerminal),
// aporta su ssh-keygen: `cmd`, `bin` y `mingw64\bin` llevan a `<git>\usr\bin`.
{
    const found = gitSshKeygenCandidates('D:\\entornos\\Git.Git\\cmd;"C:\\Otro Git\\bin\\";C:\\G\\mingw64\\bin;C:\\G\\usr\\bin;;C:\\nodejs');
    assert.deepEqual(found.map((item) => item.keygen.replaceAll('/', '\\')), [
        'D:\\entornos\\Git.Git\\usr\\bin\\ssh-keygen.exe',
        'C:\\Otro Git\\usr\\bin\\ssh-keygen.exe',
        'C:\\G\\usr\\bin\\ssh-keygen.exe',
    ]);
}

const keygen = await resolveSshKeygen();
const root = await mkdtemp(join(tmpdir(), 'lterminal-release-ssh-test-'));
const privateKey = join(root, 'release-key');
const publicKey = `${privateKey}.pub`;
const manifest = join(root, 'SHA256SUMS.txt');
const signature = join(root, 'SHA256SUMS.txt.sshsig');

function run(args) {
    return new Promise((resolvePromise, reject) => {
        const child = spawn(keygen, args, { stdio: 'ignore', windowsHide: true });
        child.once('error', reject);
        child.once('close', (code) => resolvePromise(code));
    });
}

try {
    assert.equal(await run(['-q', '-t', 'ed25519', '-N', '', '-C', 'lterminal-test', '-f', privateKey]), 0);
    await import('node:fs/promises').then(({ writeFile }) => writeFile(manifest, 'a'.repeat(64) + '  package.zip\n'));
    const config = {
        keygen,
        privateKey,
        publicKey,
        identity: 'lterminal-test',
        namespace: 'lterminal-release',
    };
    await signSshManifest(manifest, signature, config);
    await verifySshManifest(manifest, signature, config);
    // Las dos firmas de una release no pueden salir de la misma clave.
    const raw = Buffer.from((await readFile(publicKey, 'utf8')).split(' ')[1], 'base64').subarray(-32).toString('hex');
    const trusted = process.env.LTERMINAL_UPDATE_PUBLIC_KEY;
    try {
        process.env.LTERMINAL_UPDATE_PUBLIC_KEY = raw;
        await assert.rejects(() => signSshManifest(manifest, signature, config), /misma clave/u);
        process.env.LTERMINAL_UPDATE_PUBLIC_KEY = 'ab'.repeat(32);
        await signSshManifest(manifest, signature, config);
    } finally {
        if (trusted === undefined) delete process.env.LTERMINAL_UPDATE_PUBLIC_KEY;
        else process.env.LTERMINAL_UPDATE_PUBLIC_KEY = trusted;
    }
    await import('node:fs/promises').then(({ appendFile }) => appendFile(manifest, 'tampered\n'));
    await assert.rejects(() => verifySshManifest(manifest, signature, config));
    assert.match(await readFile(signature, 'utf8'), /BEGIN SSH SIGNATURE/);
    console.log('Firma OpenSSH de manifiestos verificada y alteración detectada.');
} finally {
    await rm(root, { recursive: true, force: true });
}
