// La terminal predeterminada de Windows vive en el registro del usuario (HKCU),
// que el perfil aislado del E2E no cubre. La prueba que la enciende de verdad
// guarda antes una copia de esas claves y la repone al terminar. La copia queda
// en disco mientras tanto: si la prueba se corta a mitad, la siguiente la repone
// antes de empezar.
import { execFile as execFileCallback } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { mkdir, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { promisify } from 'node:util';

const execFile = promisify(execFileCallback);
const reg = (...args) => execFile('reg.exe', args, { windowsHide: true });

// Los identificadores salen del código: una clave nueva entra sola en la copia.
const source = readFileSync(new URL('../../src-tauri/src/platform/default_terminal.rs', import.meta.url), 'utf8');
const constant = (name) => {
    const value = source.match(new RegExp(`pub const ${name}: &str = "([^"]+)";`, 'u'))?.[1];
    if (!value) throw new Error(`default_terminal.rs ya no tiene ${name}`);
    return value;
};
const interfaces = source.match(/pub const PROXY_INTERFACES[\s\S]*?\n\];/u)?.[0].match(/\{[0-9A-F-]{36}\}/gu) ?? [];

export const SERVER_CLSID = constant('SERVER_CLSID');
export const STARTUP_KEY = 'HKCU\\Console\\%%Startup';
export const SERVER_KEY = `HKCU\\Software\\Classes\\CLSID\\${SERVER_CLSID}`;
export const DEFAULT_TERMINAL_KEYS = [
    STARTUP_KEY,
    'HKCU\\Software\\WTerminal\\Handoff',
    ...[SERVER_CLSID, constant('PROXY_CLSID'), constant('OPENCONSOLE_CLSID')].map((id) => `HKCU\\Software\\Classes\\CLSID\\${id}`),
    ...interfaces.map((id) => `HKCU\\Software\\Classes\\Interface\\${id}`),
];

const FOLDER = join(tmpdir(), 'wterminal-e2e-terminal-predeterminada');
const LIST = join(FOLDER, 'claves.json');

/** El contenido de la clave como lo exporta reg.exe, o `null` si no existe. */
async function exportKey(key, file) {
    try {
        await reg('query', key);
    } catch {
        return null;
    }
    await reg('export', key, file, '/y');
    return readFile(file, 'utf16le');
}

/** Un valor del registro (`''` es el predeterminado), o `null`. */
export async function readRegistryValue(key, name = '') {
    try {
        const { stdout } = await reg('query', key, ...(name ? ['/v', name] : ['/ve']));
        return stdout.match(/\sREG_(?:EXPAND_)?SZ\s+(.*?)\r?$/mu)?.[1] ?? null;
    } catch {
        return null;
    }
}

/** Escribe el valor predeterminado de una clave. */
export const writeRegistryDefault = (key, value) => reg('add', key, '/ve', '/t', 'REG_SZ', '/d', value, '/f');

/** Repone la copia que haya en disco y comprueba que todo quedó igual. */
export async function restoreDefaultTerminal() {
    if (process.platform !== 'win32' || !existsSync(LIST)) return;
    const saved = JSON.parse(await readFile(LIST, 'utf8'));
    for (const { key, content } of saved) {
        await reg('delete', key, '/f').catch(() => {});
        if (content === null) continue;
        const file = join(FOLDER, 'reponer.reg');
        await writeFile(file, content, 'utf16le');
        await reg('import', file);
    }
    for (const { key, content } of saved) {
        if (await exportKey(key, join(FOLDER, 'comprobar.reg')) !== content) {
            throw new Error(`No se pudo reponer ${key}. La copia sigue en ${FOLDER}.`);
        }
    }
    await rm(FOLDER, { recursive: true, force: true });
}

/** Guarda la copia (y repone antes la de una prueba que se cortó). */
export async function snapshotDefaultTerminal() {
    if (process.platform !== 'win32') return;
    await restoreDefaultTerminal();
    await mkdir(FOLDER, { recursive: true });
    const saved = [];
    for (const key of DEFAULT_TERMINAL_KEYS) saved.push({ key, content: await exportKey(key, join(FOLDER, 'copia.reg')) });
    await writeFile(LIST, JSON.stringify(saved));
}
