// La documentación del proyecto (13-12): el README raíz es el índice y el
// contenido está en documentacion/, una página por tema. Los verificadores
// que antes leían un único README.md leen de aquí.
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join, relative } from 'node:path';

export const DOCS_DIR = 'documentacion';
/** La referencia del código la genera un script: no cuenta como texto escrito. */
export const GENERATED_DOCS_DIR = 'documentacion/referencia/codigo';

/** Las páginas `.md` de una carpeta de la documentación (recursivo, en orden). */
export function docsFiles(root, folder = DOCS_DIR, { includeGenerated = false } = {}) {
    const base = join(root, folder);
    if (!existsSync(base)) return [];
    const out = [];
    const walk = (dir) => {
        for (const entry of readdirSync(dir, { withFileTypes: true }).sort((a, b) => a.name.localeCompare(b.name))) {
            const full = join(dir, entry.name);
            const rel = relative(root, full).replaceAll('\\', '/');
            if (entry.isDirectory()) {
                if (!includeGenerated && rel === GENERATED_DOCS_DIR) continue;
                walk(full);
            } else if (entry.name.endsWith('.md')) out.push(rel);
        }
    };
    walk(base);
    return out;
}

/** El texto de todas las páginas de una carpeta, una detrás de otra. */
export function docsFolder(root, folder) {
    return docsFiles(root, folder).map((file) => readFileSync(join(root, file), 'utf8').replace(/\r\n/g, '\n')).join('\n');
}

/** Todo lo escrito a mano: el README raíz y documentacion/ (sin la referencia generada). */
export function docsCorpus(root) {
    const readme = existsSync(join(root, 'README.md')) ? readFileSync(join(root, 'README.md'), 'utf8') : '';
    return [readme, docsFolder(root, DOCS_DIR)].join('\n').replace(/\r\n/g, '\n');
}
