// Qué cubre una carpeta de release (13-12, Romen: Windows y Linux salen en una
// sola release, así que el informe y los demás archivos tienen que decir si
// son todo, la mitad o qué sistema, y no pisarse si están los dos).
//
// - Cada sistema trae su informe con su nombre, en un solo zip:
//   `WTerminal-<v>-informe-windows-x64.zip` y `LTerminal-<v>-informe-linux-
//   x86_64.zip`, con `Informe.html` y la carpeta `Adjuntos/` dentro (14-12).
// - `SHA256SUMS.txt` empieza con líneas `#` que dicen qué cubre. El
//   actualizador de la app, `sha256sum -c` y los scripts de la release se
//   saltan las líneas `#`; las dos firmas cubren también esa cabecera.

import { readZipEntry } from './zip-entry.mjs';

export const REPORT_ZIP = /^[WL]Terminal-[A-Za-z0-9.+~-]+-informe-(windows|linux)-[A-Za-z0-9_]+\.zip$/u;
/** La página dentro del zip del informe. */
export const REPORT_ZIP_PAGE = 'Informe.html';
/** La carpeta de los adjuntos dentro del zip, al lado de la página. */
export const REPORT_ZIP_FOLDER = 'Adjuntos';

/** Cuántos campos por rellenar dice una página del informe (o null si no lo
 *  dice: una página sin la marca no se da por rellenada). */
export function pagePending(html) {
    const match = /<meta name="wterminal-report-pending" content="(\d+)">/u.exec(html);
    return match ? Number(match[1]) : null;
}

/** Lo mismo, leyendo `Informe.html` de dentro del zip del informe (null si el
 *  zip no la trae o no se puede leer). */
export function reportPending(zipPath) {
    try {
        const page = readZipEntry(zipPath, REPORT_ZIP_PAGE);
        return page ? pagePending(page.toString('utf8')) : null;
    } catch {
        return null;
    }
}

/** Línea de comentario de un manifiesto (cabecera de cobertura). */
export const isManifestComment = (line) => line.trimStart().startsWith('#');

const PLATFORM_NAMES = { windows: 'Windows x64', linux: 'Linux x86_64' };

/** De qué sistema es un archivo publicable (o null si no se sabe). */
export function platformOfAsset(name) {
    const report = REPORT_ZIP.exec(name);
    if (report) return report[1];
    if (/^WTerminal[-_]/u.test(name)) return 'windows';
    if (/^LTerminal[-_]/u.test(name)) return 'linux';
    return null;
}

/** La versión de un archivo publicable, sin tomar su sufijo («-Portable»,
 *  «-informe-…») por una versión preliminar; sí admite «1.0.0-beta.1». */
export function versionOfAsset(name) {
    const match = /^[WL]Terminal[-_](?:Unpacked-)?(\d+\.\d+\.\d+(?:-[0-9A-Za-z.]+?)?)(?=-informe-|-x64-setup\.exe$|-Portable\.exe$|-x86_64\.AppImage$|-x86_64\.tar\.gz$|\.zip$|_[A-Za-z0-9]+\.deb$|-\d+\.[A-Za-z0-9_]+\.rpm$)/u.exec(name);
    return match?.[1] ?? null;
}

/** Por sistema: sus paquetes y si trae informe. */
export function coverageOf(names) {
    const result = {};
    for (const name of names) {
        const platform = platformOfAsset(name);
        if (!platform) continue;
        result[platform] ??= { packages: [], report: false };
        if (REPORT_ZIP.test(name)) result[platform].report = true;
        else result[platform].packages.push(name);
    }
    return result;
}

/** Las líneas `#` que encabezan el manifiesto. */
export function coverageHeader(names) {
    const coverage = coverageOf(names);
    const version = names.map(versionOfAsset).find(Boolean) ?? '';
    const platforms = ['windows', 'linux'].filter((platform) => coverage[platform]);
    const parts = platforms.map((platform) => {
        const { packages, report } = coverage[platform];
        return `${PLATFORM_NAMES[platform]} (${packages.length} paquete${packages.length === 1 ? '' : 's'}${report ? ' e informe' : ', sin informe'})`;
    });
    const scope = platforms.length === 2
        ? 'release completa: Windows y Linux'
        : platforms.length === 1
            ? `solo ${PLATFORM_NAMES[platforms[0]]}: ${platforms[0] === 'windows' ? 'Linux' : 'Windows'} va en su propio manifiesto`
            : 'sin paquetes reconocidos';
    return [
        `# WTerminal / LTerminal ${version}`.trimEnd(),
        `# Cubre: ${parts.join(' y ') || '—'}; ${scope}.`,
        '# Firmado con Ed25519 (SHA256SUMS.txt.sig) y OpenSSH (SHA256SUMS.txt.sshsig).',
    ];
}
