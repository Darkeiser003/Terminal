// Copia exacta de los dos `profile.ps1` del usuario (Windows PowerShell 5 y
// PowerShell 7). La app los pone al día al rato de arrancar: una copia de prueba
// no puede dejar en ellos la ruta de su carpeta de datos temporal.
import { execFile as execFileCallback } from 'node:child_process';
import { mkdir, readFile, rm, writeFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import process from 'node:process';
import { promisify } from 'node:util';

const execFile = promisify(execFileCallback);

/** Los perfiles de esa carpeta Documentos: ruta y contenido (`null` si no existe). */
export async function readPowerShellProfiles(documents) {
    const paths = ['WindowsPowerShell', 'PowerShell'].map((folder) => join(documents, folder, 'profile.ps1'));
    return Promise.all(paths.map(async (path) => ({
        path,
        content: await readFile(path).catch((error) => {
            if (error.code === 'ENOENT') return null;
            throw error;
        }),
    })));
}

/** Devuelve la copia, vacía fuera de Windows. */
export async function snapshotPowerShellProfiles() {
    if (process.platform !== 'win32') return [];
    const { stdout } = await execFile('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command',
        "[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false); [Environment]::GetFolderPath('MyDocuments')"], { windowsHide: true });
    return readPowerShellProfiles(stdout.trim());
}

/** Deja los perfiles como en la copia y devuelve los que habían cambiado. */
export async function restorePowerShellProfiles(snapshot) {
    const changed = [];
    for (const { path, content } of snapshot) {
        const [now] = (await readPowerShellProfiles(dirname(dirname(path)))).filter((profile) => profile.path === path);
        if (content === null ? now.content === null : now.content?.equals(content)) continue;
        changed.push(path);
        if (content === null) {
            await rm(path, { force: true });
        } else {
            await mkdir(dirname(path), { recursive: true });
            await writeFile(path, content);
        }
    }
    return changed;
}
