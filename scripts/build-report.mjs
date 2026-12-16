#!/usr/bin/env node
// Informe de la versión, para subirlo junto a la release de GitHub: un solo
// zip con la página (sin nada externo) y sus adjuntos al lado. Lo firma el desarrollador
// y cuenta qué trae la versión respecto a lo que ya hay publicado en GitHub y
// cómo se ha validado.
//
//   node scripts/build-report.mjs --label <etiqueta> [--coautor <usuario>]...
//        [--autor <usuario>] [--base <commit o etiqueta>] [--notes notas.json]
//        [--pipeline-dir <carpeta>] [--out <carpeta>] [--no-zip] [--no-thumbs]
//        [--solo-pagina | --release [--keys-dir <carpeta>]]
//
// `windows/build-stages.ps1` lo hace solo al terminar cada build. Al empezar,
// `--git-snapshot` guarda en `artifacts/build-stages/<etiqueta>/cambios.json`
// qué trae el código que se va a compilar respecto a lo publicado
// (`scripts/release-changes.mjs`): así el informe describe lo compilado
// aunque el código cambie mientras dura la build.
//
// Deja en `artifacts/release-report/<etiqueta>/` (o en --out):
// - `WTerminal-<versión>-informe-windows-x64.zip` (o `LTerminal-…-linux-
//   x86_64.zip`), con nombre por sistema para que Windows y Linux convivan en
//   una release. Es lo que se publica (14-12) y lleva dentro, tal cual quedan
//   en la carpeta, las dos piezas siguientes:
// - `Informe.html`: qué es la versión y qué cubre, las funciones, los ajustes y
//   cada suite explicados (la plantilla de `report-content.mjs`, rellenada en
//   `documentacion/versiones/<versión>.json`), veredicto, etapas con sus
//   tiempos, cada prueba con sus capturas, los vídeos con sus marcas de tiempo,
//   los diagramas de la documentación y los archivos de la release. No enseña
//   commits ni líneas (14-12: «a nadie le interesan los commit»);
// - `Adjuntos/`: capturas a tamaño completo, vídeos, resúmenes e informes
//   JSON de cada suite, registros de la build, lo que trae respecto a lo
//   publicado (`cambios.json`), los diagramas en SVG y SHA256SUMS de la
//   release. La página abre de ahí sus vídeos, aquí y con el zip extraído;
// - `datos.json` y `miniaturas.json`: lo recogido, para rehacer la página.
// Avisa de los campos por rellenar. `--solo-pagina` rehace la página con lo
// rellenado (y el zip con ella); `--release` además copia el zip a `release/` y vuelve a
// firmar `SHA256SUMS.txt` (se niega si falta algo por rellenar).
// Los diagramas Mermaid se dibujan al hacer el informe (`verify-mermaid.mjs`):
// la página los enseña dibujados y dice si alguno no compila.
// Firma: Darkeiser003 de serie; `--coautor` (una vez por cada uno) añade
// coautores, con su enlace de GitHub. Las miniaturas necesitan ffmpeg.
// `notas.json` (opcional, escrito por el autor): { "analysis": [...],
// "changes": [...], "next": [...] } en HTML sencillo.
import { execFileSync, spawnSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { basename, dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { releaseChanges } from './release-changes.mjs';
import { collectTemplate, contentPath, mergeContent, PENDING, pendingFields } from './report-content.mjs';
import { REPORT_ZIP, REPORT_ZIP_FOLDER, REPORT_ZIP_PAGE } from './lib/release-coverage.mjs';
import { checkDiagrams } from './verify-mermaid.mjs';

const REPO = resolve(dirname(fileURLToPath(import.meta.url)), '..');

/** Quien firma de serie el informe. */
export const DEFAULT_AUTHOR = 'Darkeiser003';
const GITHUB_LOGIN = /^[A-Za-z0-9](?:[A-Za-z0-9-]{0,37}[A-Za-z0-9])?$/u;

export function parseArgs(argv) {
    const options = {
        label: null, pipelineDir: null, notes: null, out: null, zip: true, thumbs: true, snapshot: false,
        author: DEFAULT_AUTHOR, coauthors: [], base: null, pageOnly: false, release: false, keysDir: null,
    };
    for (let index = 0; index < argv.length; index += 1) {
        const arg = argv[index];
        const value = () => {
            const next = argv[index + 1];
            if (next === undefined || next.startsWith('--')) throw new Error(`Falta el valor de ${arg}`);
            index += 1;
            return next;
        };
        if (arg === '--label') options.label = value();
        else if (arg === '--pipeline-dir') options.pipelineDir = value();
        else if (arg === '--notes') options.notes = value();
        else if (arg === '--out') options.out = value();
        else if (arg === '--no-zip') options.zip = false;
        else if (arg === '--no-thumbs') options.thumbs = false;
        else if (arg === '--git-snapshot') options.snapshot = true;
        else if (arg === '--autor') options.author = value();
        else if (arg === '--coautor') options.coauthors.push(value());
        else if (arg === '--base') options.base = value();
        else if (arg === '--solo-pagina') options.pageOnly = true;
        else if (arg === '--release') options.release = true;
        else if (arg === '--keys-dir') options.keysDir = value();
        else throw new Error(`Opción desconocida: ${arg}`);
    }
    if (!options.label) throw new Error('Falta --label <etiqueta de la build>');
    for (const login of [options.author, ...options.coauthors]) {
        if (!GITHUB_LOGIN.test(login)) throw new Error(`Usuario de GitHub no válido: ${login}`);
    }
    options.coauthors = [...new Set(options.coauthors.filter((login) => login.toLowerCase() !== options.author.toLowerCase()))];
    return options;
}

const readLines = (path) => path && existsSync(path)
    ? readFileSync(path, 'utf8').replace(/^\uFEFF/u, '').split(/\r?\n/u).filter(Boolean)
    : [];
const readJson = (path) => {
    try {
        return JSON.parse(readFileSync(path, 'utf8'));
    } catch {
        return null;
    }
};

/** «etapa codigo N fecha» → { stage, code, endedAt }. */
export function parseStages(lines) {
    return lines.map((line) => {
        const [stage, , code, at] = line.split(/\s+/u);
        return { stage, code: Number(code), endedAt: at };
    }).filter((item) => item.stage && Number.isFinite(item.code));
}

/** Para qué sistema es este informe: Windows y Linux salen en la misma release
 *  y cada uno trae el suyo, con su nombre, sin pisarse. */
export function platformOf(platform = process.platform, arch = process.arch) {
    const windows = platform === 'win32';
    const cpu = arch === 'x64' ? (windows ? 'x64' : 'x86_64') : arch;
    return {
        id: `${windows ? 'windows' : 'linux'}-${cpu}`,
        product: windows ? 'WTerminal' : 'LTerminal',
        name: `${windows ? 'Windows' : 'Linux'} ${cpu}`,
    };
}

/** Los nombres del informe: el zip que se publica, con el nombre del sistema
 *  (`WTerminal-1.0.0-informe-windows-x64.zip`), y dentro `Informe.html` con
 *  `Adjuntos/` al lado: de ahí lee la página los vídeos. */
export function reportNames(version, platform) {
    return { zip: `${platform.product}-${version}-informe-${platform.id}.zip`, page: REPORT_ZIP_PAGE, folder: REPORT_ZIP_FOLDER };
}

/** Lo que dejaban los informes de antes del 14-12 (página y zip de adjuntos
 *  sueltos, con el nombre del sistema): no debe quedar ni en la carpeta del
 *  informe ni en `release/`. */
const LEGACY_REPORT = /^[WL]Terminal-[A-Za-z0-9.+~-]+-informe-(?:windows|linux)-[A-Za-z0-9_]+(?:\.html|-adjuntos\.zip)$/u;
function removeLegacy(dir) {
    if (!existsSync(dir)) return;
    for (const name of readdirSync(dir).filter((entry) => LEGACY_REPORT.test(entry))) {
        rmSync(join(dir, name), { force: true });
        console.log(`  quitado ${name} (formato anterior del informe)`);
    }
}

/** Escapa el JSON para meterlo en un <script type="application/json">. */
export function inlineJson(value) {
    return JSON.stringify(value).replace(/</gu, '\\u003c').replace(/\u2028/gu, '\\u2028').replace(/\u2029/gu, '\\u2029');
}

/** El nombre de cada suite tal como se lee en el informe. */
export const SUITE_ORDER = ['compilar', 'focused', 'video', 'downloads', 'dependency-audit', 'installer', 'components',
    'distribution', 'nuevas', 'admin-actions', 'entornos-opcionales', 'destructiva', 'destructiva-tras-reinicio', 'intermitentes'];

function collect({ label, pipelineDir, thumbs: makeThumbs }, workDir) {
    const root = join(REPO, 'artifacts', 'release-validation', `WTerminal-${version()}-build-${label}`);
    const stagesDir = join(REPO, 'artifacts', 'build-stages', label);
    if (!existsSync(stagesDir) && !existsSync(root)) throw new Error(`No hay datos de la build ${label} (${stagesDir})`);
    const attachments = [];
    const attach = (source, target) => {
        if (source && existsSync(source)) attachments.push({ source, target });
    };

    // Etapas de build-stages y, si hay, del orquestador de la VM.
    const buildLog = join(stagesDir, 'build.log');
    const buildStages = parseStages(readLines(join(stagesDir, 'estado.txt')));
    const pipelineLog = pipelineDir ? readLines(join(pipelineDir, 'pipeline.log')) : [];
    const pipeline = pipelineDir ? parseStages(readLines(join(pipelineDir, 'estado.txt'))) : [];
    // El último arranque de `name` antes de `end`: una build reanudada tiene
    // varios «==> larga» y cada etapa empieza en el suyo, no en el último.
    const startOf = (name, end = null) => pipelineLog.filter((line) => line.includes(`==> ${name}`))
        .map((line) => line.split(' ')[0])
        .filter((at) => !end || Date.parse(at) <= Date.parse(end)).at(-1) ?? null;
    const later = (a, b) => (!a ? b : !b ? a : Date.parse(a) >= Date.parse(b) ? a : b);
    let previous = readLines(buildLog)[0]?.match(/\d{4}-\d\d-\d\dT[\d:]+/u)?.[0] ?? null;
    for (const stage of buildStages) {
        // Tras reanudar, la etapa empieza al relanzar, no al acabar la anterior.
        previous = later(previous, startOf(`larga: build-stages ${label}`, stage.endedAt));
        stage.startedAt = previous;
        stage.durationMs = previous ? Date.parse(stage.endedAt) - Date.parse(previous) : null;
        if (stage.stage !== 'veredicto') previous = stage.endedAt;
    }
    // Las etapas sin línea «==> nombre» (desinstalar, instalar) empiezan al
    // acabar la anterior de la misma pasada (menos de 1 h antes) o, si no, al
    // arrancar el orquestador.
    const boot = (before) => pipelineLog.filter((line) => line.includes('inicio del orquestador'))
        .map((line) => line.split(' ')[0]).filter((at) => Date.parse(at) <= Date.parse(before)).at(-1) ?? null;
    pipeline.forEach((stage, index) => {
        const started = startOf(stage.stage, stage.endedAt);
        stage.startedAt = started && Date.parse(started) <= Date.parse(stage.endedAt) ? started : null;
        if (!stage.startedAt) {
            const before = pipeline[index - 1]?.endedAt;
            const gap = before ? Date.parse(stage.endedAt) - Date.parse(before) : Infinity;
            stage.startedAt = gap >= 0 && gap < 3_600_000 ? before : boot(stage.endedAt);
        }
        stage.durationMs = stage.startedAt ? Date.parse(stage.endedAt) - Date.parse(stage.startedAt) : null;
    });
    attach(buildLog, 'registros/build.log');
    attach(join(stagesDir, 'estado.txt'), 'registros/build-stages-estado.txt');
    if (pipelineDir) {
        for (const file of ['estado.txt', 'pipeline.log', 'RESUMEN.txt']) attach(join(pipelineDir, file), `registros/pipeline-${file}`);
    }

    let thumbCount = 0;
    const thumbs = {};
    const ffmpeg = makeThumbs && spawnSync('ffmpeg', ['-version'], { windowsHide: true }).status === 0;
    const thumb = (png) => {
        if (!ffmpeg || !png || !existsSync(png)) return null;
        const name = `t${String(++thumbCount).padStart(4, '0')}`;
        const target = join(workDir, `${name}.jpg`);
        try {
            execFileSync('ffmpeg', ['-v', 'error', '-y', '-i', png, '-vf', 'scale=360:-2', '-q:v', '7', target], { windowsHide: true });
            thumbs[name] = `data:image/jpeg;base64,${readFileSync(target).toString('base64')}`;
            return name;
        } catch {
            return null;
        }
    };
    const abs = (path) => !path ? null : (/^[A-Za-z]:|^\//u.test(path) ? path : join(REPO, path));

    // El recorrido completo de la etapa «compilar» (desempaquetado y
    // portable): su carpeta sale en build.log («Informe E2E: …»).
    const compileReports = [...new Set(readLines(buildLog)
        .map((line) => /Informe E2E:\s*(.+e2e-report\.json)\s*$/u.exec(line)?.[1])
        .filter(Boolean))].filter((path) => existsSync(path));
    const summaries = new Map();
    if (compileReports.length > 0) {
        const results = compileReports.map((path) => {
            const report = readJson(path) ?? {};
            const dir = basename(dirname(path));
            return { id: `compilar-${dir}`, scenario: 'full', title: `Recorrido E2E completo (${dir.replace(/^e2e-/u, '')})`,
                status: report.status, durationMs: report.durationMs, reportPath: path };
        });
        summaries.set('compilar', {
            status: results.every((result) => result.status === 'passed') ? 'passed' : 'failed',
            durationMs: results.reduce((sum, result) => sum + (result.durationMs ?? 0), 0),
            counts: { passed: results.filter((result) => result.status === 'passed').length, failed: results.filter((result) => result.status !== 'passed').length, skipped: 0 },
            results,
        });
    }
    if (existsSync(root)) {
        for (const name of readdirSync(root)) {
            const summary = readJson(join(root, name, 'summary.json'));
            if (summary) summaries.set(name, summary);
            attach(join(root, name, 'summary.md'), `suites/${name}/summary.md`);
            attach(join(root, name, 'summary.json'), `suites/${name}/summary.json`);
        }
    }

    const suites = [];
    const names = [...SUITE_ORDER.filter((name) => summaries.has(name)), ...[...summaries.keys()].filter((name) => !SUITE_ORDER.includes(name))];
    for (const name of names) {
        const summary = summaries.get(name);
        const scenarios = [];
        for (const result of summary.results ?? []) {
            const reportPath = abs(result.reportPath);
            const report = readJson(reportPath)
                ?? (name === 'installer' ? readJson(join(root, 'installer', 'installer', 'installed-full-report.json')) : null);
            const folder = `suites/${name}/${result.id}`;
            attach(reportPath, `${folder}/${basename(reportPath ?? 'informe.json')}`);
            const eventOf = (type) => {
                const event = report?.events?.find((item) => item.type === type);
                if (!event) return null;
                const { at, elapsedMs, sincePreviousMs, type: _type, ...rest } = event;
                return rest;
            };
            const scenario = {
                id: result.id, scenario: result.scenario, title: result.title, status: result.status,
                durationMs: result.durationMs, summary: result.summary ?? '',
                repeat: Number((result.title ?? '').match(/\((\d+)\/\d+\)$/u)?.[1] ?? 0) || null,
                phases: report?.phases ?? [],
                logValidated: report?.logValidated ?? null,
                retries: report?.events?.filter((event) => event.type === 'webdriver-session-retry').length ?? 0,
                shells: report?.timings?.shells ?? null,
                skipped: report?.events?.filter((event) => event.type === 'environment-probe-skipped').map((event) => ({ id: event.id, reason: event.reason })) ?? [],
                admin: eventOf('admin-actions') ?? eventOf('destructive-actions'),
                optional: report?.events?.filter((event) => event.type === 'optional-environment')
                    .map(({ at, elapsedMs, sincePreviousMs, type, ...rest }) => rest) ?? [],
                captures: [],
                folder,
            };
            // Capturas: en las intermitentes solo las de una repetición que
            // falló; en la auditoría, una de cada 40 en la página (todas en el zip).
            const keep = name !== 'intermitentes' || result.status !== 'passed';
            const videoStart = report?.events?.find((event) => event.type === 'video-start')?.elapsedMs ?? null;
            const captures = report?.captures ?? [];
            captures.forEach((capture, index) => {
                const path = abs(capture.path);
                const file = basename(path ?? '');
                if (keep) attach(path, `${folder}/capturas/${file}`);
                const shown = keep && (name !== 'dependency-audit' || index % 40 === 0);
                if (!shown) return;
                scenario.captures.push({
                    label: capture.label, file, elapsedMs: capture.elapsedMs,
                    videoMs: videoStart !== null && report.video ? capture.elapsedMs - videoStart : null,
                    thumb: thumb(path),
                });
            });
            if (report?.video) {
                const video = report.video;
                const start = videoStart ?? 0;
                let at = 0;
                const marks = [];
                for (const phase of report.phases ?? []) {
                    marks.push({ name: phase.name, startMs: at - start, durationMs: phase.durationMs });
                    at += phase.durationMs;
                }
                attach(abs(video.path), `${folder}/${basename(video.path ?? 'video.mp4')}`);
                scenario.video = {
                    file: basename(video.path ?? ''), durationMs: video.finalDurationMs ?? video.durationMs, frames: video.decodedFrames ?? video.frames,
                    fps: video.captureEffectiveFrameRate ?? video.frameRate, bytes: video.bytes, size: video.frameSize,
                    blackIntervals: video.blackDetection?.intervals?.length ?? 0, blankIntervals: video.blankIntervals?.length ?? 0,
                    gaps: video.sourceFrameGaps?.length ?? 0, contiguous: video.frameSequenceContiguous, coverageComplete: video.coverageComplete,
                    pauses: video.pauses ?? [], phases: marks,
                };
            }
            scenarios.push(scenario);
        }
        suites.push({ name, status: summary.status, durationMs: summary.durationMs, counts: summary.counts, warnings: summary.warnings ?? [], scenarios });
    }

    const releaseDir = join(REPO, 'release');
    const sums = Object.fromEntries(readLines(join(releaseDir, 'SHA256SUMS.txt')).map((line) => {
        const [hash, file] = line.split(/\s+/u);
        return [file, hash];
    }));
    attach(join(releaseDir, 'SHA256SUMS.txt'), 'release/SHA256SUMS.txt');
    const release = existsSync(releaseDir) ? readdirSync(releaseDir)
        // El propio informe no: su hash cambia cada vez que se rehace.
        .filter((file) => statSync(join(releaseDir, file)).isFile() && !REPORT_ZIP.test(file) && !LEGACY_REPORT.test(file)).map((file) => ({
        file, bytes: statSync(join(releaseDir, file)).size, sha256: sums[file] ?? null,
        modified: statSync(join(releaseDir, file)).mtime.toISOString(),
    })) : [];
    return { data: { label, version: version(), generatedAt: new Date().toISOString(), pipeline, buildStages, suites, release }, thumbs, attachments };
}

function version() {
    return readJson(join(REPO, 'package.json'))?.version ?? '0.0.0';
}

/** Comprime `files` ({ source, target }) en `zipPath`, con su ruta dentro. */
/** Copia los adjuntos a su carpeta (`Adjuntos/`), al lado de la página. */
function writeAttachments(files, folder) {
    rmSync(folder, { recursive: true, force: true });
    mkdirSync(folder, { recursive: true });
    for (const { source, target } of files) {
        const destination = join(folder, target);
        mkdirSync(dirname(destination), { recursive: true });
        copyFileSync(source, destination);
    }
}

/** El zip que se publica: `entries` (la página y la carpeta de adjuntos) tal
 *  como están en `dir`, en la raíz del zip. */
function writeZip(dir, entries, zipPath) {
    rmSync(zipPath, { force: true });
    // tar de Windows 10+ (bsdtar) escribe zip con -a; en Linux, zip. Por su
    // ruta: lanzado desde Git Bash, «tar.exe» es el GNU tar de Git, que no
    // hace zip y toma «C:» por un host remoto.
    const windowsTar = join(process.env.SystemRoot ?? 'C:\\Windows', 'System32', 'tar.exe');
    const result = process.platform === 'win32'
        ? spawnSync(existsSync(windowsTar) ? windowsTar : 'tar.exe', ['-a', '-c', '-f', zipPath, '-C', dir, ...entries], { windowsHide: true, encoding: 'utf8' })
        : spawnSync('zip', ['-q', '-r', zipPath, ...entries], { cwd: dir, encoding: 'utf8' });
    if (result.status !== 0) throw new Error(`No se pudo crear ${zipPath}: ${result.stderr || result.error?.message}`);
}

/** De qué va un diagrama, según su documento: el título de la página, el del
 *  apartado donde está y el párrafo que lo presenta (el último antes del
 *  bloque `mermaid`). */
export function diagramContext(where, read = (path) => readFileSync(join(REPO, path), 'utf8')) {
    const [file, lineText] = where.split(/:(?=\d+$)/u);
    let lines;
    try {
        lines = read(file).replace(/^﻿/u, '').split(/\r?\n/u);
    } catch {
        return { doc: file, page: '', section: '', intro: '' };
    }
    const before = lines.slice(0, Math.max(0, Number(lineText) - 1));
    const clean = (text) => text.replace(/^#+\s*/u, '').replace(/^WTerminal · /u, '').replace(/^[\d.]+\s+/u, '').trim();
    const page = clean(lines.find((line) => /^# /u.test(line)) ?? '');
    const heading = before.findLastIndex((line) => /^#{2,6} /u.test(line));
    const section = heading >= 0 ? clean(before[heading]) : '';
    // El párrafo: líneas de texto seguidas, entre el apartado y el bloque.
    const paragraphs = [];
    let current = [];
    for (const line of before.slice(heading + 1)) {
        if (/^\s*$/u.test(line) || /^(```|\||>|#|-{3})/u.test(line)) {
            if (current.length) paragraphs.push(current.join(' '));
            current = [];
        } else {
            current.push(line.trim());
        }
    }
    if (current.length) paragraphs.push(current.join(' '));
    return { doc: file, page, section: section === page ? '' : section, intro: paragraphs.at(-1) ?? '' };
}

/** Los diagramas de la documentación, dibujados: un resumen para la página
 *  (con cada SVG dentro, como imagen) y los SVG para el zip. */
function reportDiagrams(dir, attachments) {
    rmSync(dir, { recursive: true, force: true });
    const summary = checkDiagrams(REPO, { outDir: dir });
    const items = summary.files.map((file) => {
        const svg = readFileSync(join(dir, file.svg));
        // Su tamaño de verdad: la página lo dibuja a ese ancho (o al de la
        // columna si es más ancho), entero y sin estirar los estrechos.
        const box = /viewBox="[-\d.]+\s+[-\d.]+\s+([\d.]+)\s+([\d.]+)"/u.exec(svg.toString('utf8'));
        return {
            where: file.where,
            ...diagramContext(file.where),
            width: box ? Math.round(Number(box[1])) : null,
            height: box ? Math.round(Number(box[2])) : null,
            svg: svg.toString('base64'),
        };
    });
    for (const file of summary.files) attachments.push({ source: join(dir, file.svg), target: `diagramas/${file.svg}` });
    if (existsSync(join(dir, 'diagramas.json'))) attachments.push({ source: join(dir, 'diagramas.json'), target: 'diagramas/diagramas.json' });
    console.log(summary.status === 'skipped'
        ? `Diagramas sin dibujar: ${summary.reason}`
        : `Diagramas: ${summary.ok}/${summary.total} se dibujan${summary.failed.length ? `, ${summary.failed.length} con errores` : ''}.`);
    return { status: summary.status, version: summary.version, total: summary.total, ok: summary.ok, failed: summary.failed, reason: summary.reason, items };
}

export function renderPage(template, data, thumbs) {
    const pendingCount = data.pending?.length ?? 0;
    return template
        .replace(/<title>[^<]*<\/title>/u, `<title>${data.platform?.product ?? 'WTerminal'} ${data.version} · informe de la versión</title>`)
        // Lo leen la release y la revisión final sin abrir la página.
        .replace('<!--PENDIENTES-->', `<meta name="wterminal-report-pending" content="${pendingCount}">`)
        .replace('<!--DATOS-->', `<script id="report-data" type="application/json">${inlineJson(data)}</script>\n<script id="report-thumbs" type="application/json">${inlineJson(thumbs)}</script>`);
}

export { pagePending } from './lib/release-coverage.mjs';

/** El contenido ya rellenado de la versión, o `null` si aún no existe.
 *  Acepta un BOM; cualquier otro fallo de lectura es un error, no un vacío. */
export function readSavedContent(file) {
    if (!existsSync(file)) return null;
    const text = readFileSync(file, 'utf8').replace(/^﻿/u, '');
    try {
        return JSON.parse(text);
    } catch (error) {
        throw new Error(`${relative(REPO, file)} no es JSON válido (${error.message}). Corrígelo: la build no lo sobrescribe para no perder lo rellenado.`);
    }
}

/** El contenido explicado: lo de siempre, lo ya rellenado encima y la
 *  plantilla al día en `documentacion/versiones/<versión>.json`. */
function refreshContent(data, { write = true } = {}) {
    const file = contentPath(REPO, data.version);
    // Lo rellenado a mano no se pisa nunca: si el archivo existe y no se
    // puede leer (una coma de más, un BOM), se para aquí. Antes se tomaba
    // por vacío y la build 131 lo sobrescribió con la plantilla en blanco.
    const saved = readSavedContent(file);
    const template = collectTemplate(REPO, { version: data.version, platform: data.platform.id, suites: data.suites });
    const { content, removed } = mergeContent(template, saved);
    const text = `${JSON.stringify(content, null, 2)}\n`;
    if (write && (!existsSync(file) || readFileSync(file, 'utf8') !== text)) {
        mkdirSync(dirname(file), { recursive: true });
        writeFileSync(file, text);
    }
    const missing = pendingFields(content);
    const where = relative(REPO, file).replace(/\\/gu, '/');
    if (removed.length) console.log(`Plantilla del informe: quitado lo que ya no existe (${removed.join('; ')}).`);
    if (missing.length) {
        console.log(`AVISO: el informe es una plantilla con ${missing.length} campos por rellenar en ${where}:`);
        for (const path of missing.slice(0, 12)) console.log(`  - ${path}`);
        if (missing.length > 12) console.log(`  … y ${missing.length - 12} más.`);
        console.log(`  Rellénalos (sustituye cada «${PENDING}: …») y rehaz la página: npm run report:build -- --label ${data.label} --solo-pagina`);
    } else {
        console.log(`Contenido del informe completo (${where}).`);
    }
    return { content, pending: missing, file: where };
}

/** Mete el informe rellenado en `release/` y vuelve a firmar SHA256SUMS con
 *  él dentro (Ed25519 y SSH). Se niega si queda algo por rellenar. */
function copyToRelease(out, names, pending, keysDir) {
    if (pending.length) throw new Error(`El informe tiene ${pending.length} campos por rellenar: no va a la release.`);
    const releaseDir = join(REPO, 'release');
    if (!existsSync(releaseDir)) throw new Error('No hay carpeta release/: compila antes.');
    if (!existsSync(join(out, names.zip))) throw new Error(`Falta ${names.zip} en ${out} (¿se hizo con --no-zip?)`);
    removeLegacy(releaseDir);
    copyFileSync(join(out, names.zip), join(releaseDir, names.zip));
    const args = [join(REPO, 'scripts', 'sign-build.mjs'), '--dir', releaseDir, ...(keysDir ? ['--keys-dir', keysDir] : [])];
    const signed = spawnSync(process.execPath, args, { stdio: 'inherit', windowsHide: true });
    if (signed.status !== 0) throw new Error('No se pudo volver a firmar release/ con el informe dentro.');
    console.log(`Informe en la release: ${names.zip} (${names.page} y ${names.folder}/ dentro), en SHA256SUMS.txt y sus dos firmas.`);
}

async function main() {
    const options = parseArgs(process.argv.slice(2));
    const changesFile = join(REPO, 'artifacts', 'build-stages', options.label, 'cambios.json');
    if (options.snapshot) {
        const changes = await releaseChanges(REPO, { base: options.base });
        mkdirSync(dirname(changesFile), { recursive: true });
        writeFileSync(changesFile, `${JSON.stringify(changes, null, 2)}\n`);
        if (changes.error) {
            console.log(`Qué trae esta versión: ${changes.error}`);
        } else {
            const p = changes.published;
            console.log(`Qué trae esta versión respecto a ${p.mode === 'github' ? `lo publicado en GitHub (${p.name}, ${p.short} del ${p.date})` : p.ref}: ${changes.commits.length} commits, ${changes.uncommitted.files} archivos sin commit, ${changes.totals.files} archivos (+${changes.totals.added} −${changes.totals.removed}).`);
        }
        return;
    }
    const out = resolve(options.out ?? join(REPO, 'artifacts', 'release-report', options.label));
    // Lo recogido se guarda al lado: rellenar la plantilla y rehacer la página
    // (`--solo-pagina`, `--release`) no vuelve a recorrer la build ni el zip.
    const savedData = join(out, 'datos.json');
    const savedThumbs = join(out, 'miniaturas.json');
    const template = readFileSync(join(REPO, 'scripts', 'build-report-page.html'), 'utf8');
    let data;
    let thumbs;
    if (options.pageOnly || options.release) {
        data = readJson(savedData);
        thumbs = readJson(savedThumbs) ?? {};
        if (!data) throw new Error(`No hay datos de la build ${options.label} en ${out}: haz antes el informe completo (sin --solo-pagina).`);
    } else {
        mkdirSync(out, { recursive: true });
        const work = join(out, '.miniaturas');
        mkdirSync(work, { recursive: true });
        const collected = collect(options, work);
        rmSync(work, { recursive: true, force: true });
        ({ data, thumbs } = collected);
        const { attachments } = collected;
        data.platform = platformOf();
        data.notes = options.notes ? readJson(options.notes) ?? {} : {};
        data.authors = {
            author: { login: options.author, url: `https://github.com/${options.author}` },
            coauthors: options.coauthors.map((login) => ({ login, url: `https://github.com/${login}` })),
        };
        data.repository = readJson(join(REPO, 'src-tauri', 'config', 'package-metadata.json'))?.repository ?? null;
        // Lo que trae lo compilado respecto a lo publicado va en el zip (para
        // «Nuevas» desde la siguiente versión); la página no enseña commits ni
        // líneas: a quien lee el informe no le dicen nada (14-12).
        if (existsSync(changesFile)) attachments.push({ source: changesFile, target: 'cambios.json' });
        data.diagrams = reportDiagrams(join(out, '.diagramas'), attachments);
        const names = reportNames(data.version, data.platform);
        data.attachmentsZip = options.zip ? names.zip : null;
        data.attachmentsFolder = options.zip ? names.folder : null;
        writeFileSync(savedData, JSON.stringify(data));
        writeFileSync(savedThumbs, JSON.stringify(thumbs));
        removeLegacy(out);
        rmSync(join(out, names.folder), { recursive: true, force: true });
        if (options.zip) writeAttachments(attachments, join(out, names.folder));
        rmSync(join(out, '.diagramas'), { recursive: true, force: true });
    }
    data.platform ??= platformOf();
    const names = reportNames(data.version, data.platform);
    // Datos guardados con los nombres de antes del 14-12: los de ahora.
    if (data.attachmentsZip) Object.assign(data, { attachmentsZip: names.zip, attachmentsFolder: names.folder });
    const { content, pending, file } = refreshContent(data);
    const page = join(out, names.page);
    writeFileSync(page, renderPage(template, { ...data, content, pending, contentFile: file }, thumbs));
    const tests = data.suites.reduce((sum, suite) => sum + suite.scenarios.length, 0);
    console.log(`Informe de la versión ${data.version} (${options.label}, ${data.platform.name}): ${data.suites.length} suites, ${tests} pruebas, ${Object.keys(thumbs).length} miniaturas.`);
    console.log(`  ${relative(process.cwd(), page)} (${(statSync(page).size / 1048576).toFixed(1)} MB)${pending.length ? ` · PLANTILLA: ${pending.length} campos por rellenar` : ''}`);
    // El zip se rehace con cada página: lleva siempre la última, rellenada o no.
    if (data.attachmentsZip) {
        if (!existsSync(join(out, names.folder))) throw new Error(`Falta ${names.folder}/ en ${out}: rehaz el informe completo (sin --solo-pagina).`);
        const zipPath = join(out, names.zip);
        writeZip(out, [names.page, names.folder], zipPath);
        console.log(`  ${relative(process.cwd(), zipPath)} (${names.page} y ${names.folder}/, ${(statSync(zipPath).size / 1048576).toFixed(1)} MB): lo que se publica`);
    }
    if (options.release) copyToRelease(out, names, pending, options.keysDir);
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
    main().catch((error) => {
        console.error(error.message);
        process.exit(1);
    });
}
