import { existsSync, readFileSync, writeFileSync } from 'node:fs';

/** Escribe un archivo del proyecto solo si cambia algo, y reintenta unos
 *  segundos si otro programa lo tiene abierto (indexador, antivirus): en
 *  Windows sale como UNKNOWN, EBUSY o EPERM y paraba la build entera. */
export function writeSource(path, contents) {
    if (existsSync(path) && readFileSync(path).equals(Buffer.from(contents))) return;
    for (let attempt = 1; ; attempt += 1) {
        try {
            writeFileSync(path, contents);
            return;
        } catch (error) {
            if (attempt >= 20 || !['UNKNOWN', 'EBUSY', 'EPERM'].includes(error.code)) throw error;
            Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 250);
        }
    }
}
