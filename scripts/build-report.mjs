#!/usr/bin/env node
// Informe de la versión, para subirlo junto a la release de GitHub: un solo
// zip con la página (sin nada externo) y sus adjuntos al lado. Lo firma el desarrollador
// y cuenta qué trae la versión respecto a lo que ya hay publicado en GitHub y
// cómo se ha validado.
//
//   node scripts/build-report.mjs --label <etiqueta> [--coautor <usuario>]...
//        [--autor <usuario>] [--base <commit o etiqueta>] [--notes notas.json]
//        [--pipeline-dir <carpeta>] [--out <carpeta>] [--no-zip] [--no-thumbs]
//        [--repeat-reason [<id>=]test|manual]...
//        [--solo-pagina | --release [--keys-dir <carpeta>]]
//
// `windows/build-stages.ps1` lo hace solo al terminar cada build, y
// `windows/build.ps1` tras sus suites (23-12: -ReleaseValidation y demás con
// suites), con `--validation-dir` (la carpeta de artifacts/release-validation
// de esa pasada: un solo summary.json con todas las suites) y
// `--compile-report` (el recorrido E2E de la carpeta y del portable). Se
// puede repetir `--validation-dir`: una pasada posterior (repetir un
// escenario sobre el mismo ejecutable) sustituye sus resultados y el informe
// lo dice: qué pruebas fueron y, con `--repeat-reason`, si se repitieron por un
// fallo de la propia prueba (`test`) o por una intervención manual (`manual`).
// Un fallo de la aplicación no es motivo: se corrige y se compila otra vez, y
// una pasada sobre otro ejecutable no se admite. Desde el menú (build-tools/build.ps1 → «Generar el informe de una
// build ya hecha») se genera aparte para cualquier pasada. Al empezar,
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
//   cada suite explicados, con las cifras de lo probado (la plantilla de `report-content.mjs`, rellenada en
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
// firmar `SHA256SUMS.txt` (se niega si falta algo por rellenar). Una build
// firmada y en verde lo hace sola al terminar (26-12).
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
import { signableFiles } from './sign-build.mjs';
import { collectTemplate, contentPath, mergeContent, PENDING, pendingFields, reportRemarks } from './report-content.mjs';
import { REPORT_ZIP, REPORT_ZIP_FOLDER, REPORT_ZIP_PAGE } from './lib/release-coverage.mjs';
import { writeSource } from './lib/write-source.mjs';
import { checkDiagrams } from './verify-mermaid.mjs';
import { reportCaptures } from './lib/report-captures.mjs';
import { SUITES } from '../tests/e2e/suites.mjs';

const REPO = resolve(dirname(fileURLToPath(import.meta.url)), '..');

/** Quien firma de serie el informe. */
export const DEFAULT_AUTHOR = 'Darkeiser003';
const GITHUB_LOGIN = /^[A-Za-z0-9](?:[A-Za-z0-9-]{0,37}[A-Za-z0-9])?$/u;

export function parseArgs(argv) {
    const options = {
        label: null, pipelineDir: null, notes: null, out: null, zip: true, thumbs: true, snapshot: false,
        author: DEFAULT_AUTHOR, coauthors: [], base: null, pageOnly: false, release: false, keysDir: null,
        validationDirs: [], compileReports: [], repeatReasons: {},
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
        else if (arg === '--validation-dir') options.validationDirs.push(value());
        else if (arg === '--compile-report') options.compileReports.push(value());
        else if (arg === '--repeat-reason') {
            const [, id, reason] = /^(?:([\w.-]+)=)?(test|manual)$/u.exec(value()) ?? [];
            if (!reason) throw new Error('--repeat-reason: test o manual, o <id de la prueba>=test|manual');
            options.repeatReasons[id ?? '*'] = reason;
        }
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
export const SUITE_ORDER = ['compilar', 'focused', 'video', 'downloads', 'dependency-catalog', 'dependency-audit', 'installer', 'components',
    'distribution', 'nuevas', 'admin-actions', 'entornos-opcionales', 'a-fondo', 'destructiva', 'destructiva-tras-reinicio', 'intermitentes',
    'wsl1', 'real-install'];

const countsOf = (results) => ({
    passed: results.filter((result) => result.status === 'passed').length,
    failed: results.filter((result) => result.status === 'failed' || result.status === 'timeout').length,
    skipped: results.filter((result) => result.status === 'skipped').length,
});

/** Un summary.json de scripts/run-e2e-suite.mjs con varias suites (lo que
 *  deja windows/build.ps1) partido en uno por suite, como los de
 *  build-stages. */
export function splitCombinedSummary(summary) {
    const bySuite = new Map();
    for (const result of summary?.results ?? []) {
        const name = result.suite ?? 'otras';
        if (!bySuite.has(name)) bySuite.set(name, []);
        bySuite.get(name).push(result);
    }
    const split = new Map();
    for (const [name, results] of bySuite) {
        const counts = countsOf(results);
        split.set(name, {
            status: counts.failed === 0 ? 'passed' : 'failed',
            durationMs: results.reduce((sum, result) => sum + (result.durationMs ?? 0), 0),
            counts,
            warnings: name === (summary.results?.[0]?.suite ?? name) ? [...(summary.warnings ?? [])] : [],
            results,
            binarySha256: summary.binarySha256 ?? null,
        });
    }
    return split;
}

/** `windows/build.ps1` no apunta etapas como build-stages: son sus suites. Van
 *  dos ventanas a la vez y se mezclan, así que cada una lleva los tramos
 *  (`bars`) en que corrió de verdad; ponerlas en fila alargaba la validación. */
export function stagesFromSummary(summary) {
    return [...splitCombinedSummary(summary)].flatMap(([stage, { durationMs, counts, results }]) => {
        const bars = results.filter((result) => result.startedAt)
            .map((result) => ({ startedAt: result.startedAt, durationMs: result.durationMs ?? 0, failed: result.status === 'failed' || result.status === 'timeout' }));
        if (!bars.length) return [];
        const starts = bars.map((bar) => Date.parse(bar.startedAt));
        const ends = bars.map((bar, index) => starts[index] + bar.durationMs);
        return [{
            stage, code: counts.failed === 0 ? 0 : 1, durationMs, bars,
            startedAt: new Date(Math.min(...starts)).toISOString(), endedAt: new Date(Math.max(...ends)).toISOString(),
        }];
    }).sort((a, b) => a.startedAt.localeCompare(b.startedAt));
}

/** Verde si no falla ninguna suite y build-stages, si la hizo él, lo da por
 *  bueno. Sin su veredicto el informe de build.ps1 decía «CON FALLOS» con todo
 *  en verde (build 29). */
export const isGreen = ({ suites, buildStages }) => suites.length > 0 && suites.every((suite) => suite.counts.failed === 0)
    && (buildStages.filter((item) => item.stage === 'veredicto').at(-1)?.code ?? 0) === 0;

/** Lo que una pasada en verde dejó por el camino: un programa que se cayó y se
 *  relanzó, una captura perdida, un aviso en el registro. Antes se quedaba en
 *  el JSON de cada escenario y el informe salía limpio (26-12). */
export function scenarioIncidents(events) {
    const texts = {
        'environment-probe-relaunch': (event) => `${event.id} se cerró solo y se relanzó (${event.reason}${event.exitCode ? `, código ${event.exitCode}` : ''})`,
        'environment-probe-retry': (event) => `${event.id} necesitó repetir la orden (${event.reason})`,
        'webdriver-session-retry': () => 'la ventana necesitó un segundo intento para abrirse en la prueba',
        'elm-repl-cache-repaired': (event) => `caché del REPL de Elm rota y quitada: ${event.path}`,
        'visual-tour-cut': (event) => `${event.label}: se miraron ${event.seen} pantallas de ${event.pages}`,
        'visual-tour-loading': (event) => `${event.tab} seguía cargando al capturarla`,
        'screenshot-error': (event) => `captura perdida: ${event.label}`,
    };
    return (events ?? []).flatMap((event) => event.type === 'log-warnings'
        ? Object.entries(event.messages).map(([message, count]) => `en el registro: ${message} (${count})`)
        : texts[event.type] ? [texts[event.type](event)] : []);
}

/** El informe de un resultado. El del instalador va dentro de su `scenario` (el
 *  recorrido sobre lo instalado): sin mirarlo ahí, sus capturas, su vídeo y sus
 *  avisos no salían (build 29). */
export const scenarioReportPath = (result, abs) => abs(result.reportPath ?? result.scenario?.reportPath);

/** Las capturas del recorrido y, en la suite del instalador, las de cada página
 *  de sus asistentes (`test-installer.mjs`). */
export const scenarioCaptures = (result, report) => [...(report?.captures ?? []), ...(result.pages ?? [])];

/** Las comprobaciones que apuntó un recorrido (cada evento con `passed`). */
export const scenarioChecks = (report) => ({
    passed: (report?.events ?? []).filter((event) => event.passed === true).length,
    failed: (report?.events ?? []).filter((event) => event.passed === false).length,
});

const SPEEDS = [
    ['Abrir la ventana', 'desde que carga la interfaz hasta poder escribir', 'app.ready-for-input'],
    ['Pestaña nueva', 'hasta poder escribir', 'terminal.ready-for-input-after-mount'],
    ['Cambiar de shell', 'hasta su primera respuesta', 'terminal.environment-switch-first-output'],
    ['Proyectos', 'hasta verse', 'ui.panel.visible', 'projects'],
    ['Biblioteca', 'hasta verse', 'ui.panel.visible', 'scripts'],
    ['Entorno y dependencias', 'hasta verse', 'ui.panel.visible', 'deps'],
    ['Entorno y dependencias', 'con todo detectado', 'panel.load', 'dependencies'],
    ['Ajustes', 'hasta verse', 'ui.panel.visible', 'settings'],
    ['Ajustes', 'con todo cargado', 'panel.load', 'settings'],
];

/** Lo que tardó la aplicación en cada recorrido, de las medidas que apunta en
 *  su registro (`Métrica de rendimiento frontend {…}`). */
export function appSpeed(logs) {
    const times = new Map(SPEEDS.map(([, , metric, panel = '']) => [`${metric} ${panel}`, []]));
    for (const line of logs.flatMap((log) => log.split('\n'))) {
        if (!line.includes('"metric":')) continue;
        try {
            const { metric, durationMs, details } = JSON.parse(line.slice(line.indexOf('{')));
            if (Number.isFinite(durationMs)) times.get(`${metric} ${details?.panel ?? ''}`)?.push(durationMs);
        } catch { /* línea cortada al cerrar la aplicación */ }
    }
    return SPEEDS.flatMap(([what, until, metric, panel = '']) => {
        const sorted = times.get(`${metric} ${panel}`).sort((a, b) => a - b);
        const at = (part) => sorted[Math.ceil(sorted.length * part) - 1];
        return sorted.length ? [{ what, until, count: sorted.length, medianMs: at(0.5), p95Ms: at(0.95) }] : [];
    });
}

/** Lo que dejó escrito `npm run check` (28-12): cada script con lo que dijo,
 *  las pruebas de Rust, la suite GitHub y los programas que respondieron.
 *  `null` si el registro no trae la batería. Vale la última: una build
 *  reanudada, o que comprueba antes de compilar, la pasa dos veces. */
export function parseCheckLog(text) {
    const lines = String(text ?? '').replace(/^\uFEFF/u, '').split(/\r?\n/u);
    const header = (line) => /^\s*> \S+@\d\S* ([\w:-]+)(?:\s|$)/u.exec(line)?.[1] ?? null;
    const start = lines.findLastIndex((line) => header(line) === 'check');
    if (start < 0) return null;
    const after = lines.slice(start);
    const stop = after.findIndex((line) => /^\s*(?:==> |\| Trabajo \|)/u.test(line));
    const battery = stop < 0 ? after : after.slice(0, stop);
    const scripts = [];
    battery.forEach((line, index) => {
        const name = header(line);
        if (!name || name === 'check') return;
        const next = battery.findIndex((item, at) => at > index && header(item));
        const own = battery.slice(index + 1, next < 0 ? undefined : next);
        const count = (pattern) => Number(own.map((item) => pattern.exec(item.trim())?.[1]).find(Boolean) ?? 0);
        const said = own.filter((item) => !item.trimStart().startsWith('> ') && !/^\s*Comprobaciones: \d+\s*$/u.test(item));
        const from = said.findIndex((item) => item.trim());
        const blank = said.findIndex((item, at) => at > from && !item.trim());
        const block = from < 0 ? [] : said.slice(from, blank < 0 ? undefined : blank).map((item) => item.trim());
        const rust = own.find((item) => item.trimStart().startsWith('> '))?.includes('cargo test');
        // Ni una ruta del equipo ni la salida para máquinas de svelte-check dicen nada a quien lee.
        const last = block.filter((item) => !/[A-Za-z]:\\|\/(?:home|tmp)\/|^\d{12,} /u.test(item)).at(-1) ?? '';
        // Si acaba en SKIP no se pasó; con otra línea detrás, se saltó solo una parte.
        scripts.push({
            name,
            skipped: /^SKIP\b/u.test(last),
            said: rust ? `${count(/^running (\d+) tests?$/u)} pruebas de Rust` : last.slice(0, 240),
            // Las de Rust ya se suman aparte; el que no lleva cuenta es una.
            checks: rust ? 0 : count(/^Comprobaciones: (\d+)$/u) || 1,
        });
    });
    const tools = (battery[1] ?? '').split('&&').filter((part) => !part.includes('package-scripts.mjs'))
        .map((part) => part.replace(/^[\s>]*(?:node scripts\/run-rust-tool\.mjs )?/u, '').trim().split(' '))
        .map(([command, sub]) => (command === 'cargo' ? `cargo ${sub}` : command)).filter(Boolean);
    const rust = { passed: 0, failed: 0, ignored: 0 };
    for (const line of battery) {
        const result = /^test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored/u.exec(line.trim());
        if (result) ['passed', 'failed', 'ignored'].forEach((key, index) => { rust[key] += Number(result[index + 1]); });
    }
    const steps = lines.map((line) => /^\s*\|(?:[^|]+\|){2}\s*(bien|FALLO|falla|mal|omitido)[^|]*\|/iu.exec(line)?.[1].toLowerCase()).filter(Boolean);
    const counted = (what) => {
        const found = lines.map((line) => new RegExp(`Resumen de ${what}: (\\d+)/(\\d+)`, 'u').exec(line)).filter(Boolean).at(-1);
        return found ? { passed: Number(found[1]), total: Number(found[2]) } : null;
    };
    return {
        scripts, tools, rust,
        github: steps.length ? { passed: steps.filter((step) => step === 'bien').length, total: steps.length } : null,
        programs: counted('herramientas'),
        packages: counted('paquetes'),
    };
}

/** Las cifras del informe: cuántas pruebas se han pasado en total, por tipo, y
 *  las del ejecutable suite a suite. El total cuenta cada comprobación, lo que
 *  puede fallar por separado, no el recorrido ni el script que la lleva. */
export function reportFigures({ suites, checks }, catalog = {}) {
    const sum = (list, value) => list.reduce((total, item) => total + (value(item) ?? 0), 0);
    const row = (scenarios) => ({
        tests: new Set(scenarios.map((scenario) => scenario.scenario ?? scenario.id)).size,
        runs: scenarios.length,
        passed: scenarios.filter((scenario) => scenario.status === 'passed').length,
        failed: scenarios.filter((scenario) => scenario.status === 'failed' || scenario.status === 'timeout').length,
        skipped: scenarios.filter((scenario) => scenario.status === 'skipped').length,
        checks: sum(scenarios, (scenario) => Math.max(scenario.checks?.passed ?? 0, scenario.status === 'passed' ? 1 : 0)),
        captures: sum(scenarios, (scenario) => scenario.captureCount),
        videoMs: sum(scenarios, (scenario) => scenario.video?.durationMs),
        durationMs: sum(scenarios, (scenario) => scenario.durationMs),
    });
    const total = { suites: suites.length, ...row(suites.flatMap((suite) => suite.scenarios)) };
    // La batería se para en el primer fallo: un script que consta, o pasó o no toca en este sistema.
    const scripts = (type, what, prefix) => {
        const items = (checks?.scripts ?? []).filter((script) => script.name.startsWith(prefix));
        const skipped = items.filter((script) => script.skipped).length;
        return { type, what, passed: sum(items.filter((script) => !script.skipped), (script) => script.checks), failed: 0, skipped };
    };
    const analysis = (checks?.tools ?? []).filter((tool) => tool !== 'cargo test');
    const kinds = [
        { type: 'Rust (cargo test)', what: 'El núcleo de la aplicación, función a función. Las omitidas necesitan permisos o un equipo preparado.', passed: checks?.rust.passed ?? 0, failed: checks?.rust.failed ?? 0, skipped: checks?.rust.ignored ?? 0 },
        { type: 'E2E', what: 'El ejecutable de verdad, usado como lo usa una persona. Cada comprobación de cada recorrido.', passed: total.checks, failed: total.failed, skipped: total.skipped },
        { type: 'Programas reales', what: 'Lenguajes, bases de datos y herramientas instalados que respondieron.', passed: checks?.programs?.passed ?? 0, failed: 0, skipped: (checks?.programs?.total ?? 0) - (checks?.programs?.passed ?? 0) },
        { type: 'Paquetes descargados', what: 'Cada archivo que se publica, abierto con la marca de Internet y Microsoft Defender activo.', passed: checks?.packages?.passed ?? 0, failed: 0, skipped: 0 },
        scripts('Interfaz y herramientas', 'La lógica de la ventana y cada script de compilar, probar, firmar y publicar.', 'test:'),
        scripts('Comprobaciones del proyecto', 'Contratos entre partes, traducciones, enlaces, documentación, diagramas y seguridad.', 'check:'),
        { type: 'Suite GitHub', what: 'Los pasos de Windows que hará GitHub, en una copia limpia.', passed: checks?.github?.passed ?? 0, failed: (checks?.github?.total ?? 0) - (checks?.github?.passed ?? 0), skipped: 0 },
        { type: 'Análisis del código', what: analysis.join(', '), passed: analysis.length, failed: 0, skipped: 0 },
    ].filter((kind) => kind.passed + kind.failed + kind.skipped > 0);
    const all = Object.fromEntries(['passed', 'failed', 'skipped'].map((key) => [key, sum(kinds, (kind) => kind[key])]));
    // Un recorrido que está en varias suites es uno: con fallo si falla en alguna.
    const trips = new Map();
    for (const { scenario, id, status } of suites.flatMap((suite) => suite.scenarios)) {
        const key = scenario ?? id;
        const result = status === 'passed' ? 'passed' : status === 'skipped' ? 'skipped' : 'failed';
        if (!trips.has(key) || result === 'failed' || trips.get(key) === 'skipped') trips.set(key, result);
    }
    // Las del catálogo que no se han pasado, con su motivo. No lo es la que ya
    // va entera dentro de otra (`full`, en «compilar»).
    const notRun = Object.entries(catalog).flatMap(([name, suite]) => {
        const pending = (suite.scenarios ?? []).filter((scenario) => !trips.has(scenario.id));
        if (suites.some((item) => item.name === name) || (suite.scenarios?.length && !pending.length)) return [];
        return [{
            name,
            title: suite.title,
            what: suite.description.split(/(?<=\.) /u)[0],
            why: suite.skipReason ?? 'No se ha pasado en esta build.',
            trips: Math.max(1, new Set(pending.map((scenario) => scenario.id)).size),
        }];
    });
    const tripCount = (result) => [...trips.values()].filter((value) => value === result).length;
    const overall = (type, passed, failed, left) => ({ type, passed, failed, left, total: passed + failed + left });
    const redSuites = suites.filter((suite) => suite.scenarios.some((scenario) => !['passed', 'skipped'].includes(scenario.status))).length;
    return {
        kinds,
        all,
        notRun,
        overview: [
            overall('Suites E2E', suites.length - redSuites, redSuites, notRun.length),
            overall('Recorridos E2E distintos', tripCount('passed'), tripCount('failed'), tripCount('skipped') + sum(notRun, (suite) => suite.trips)),
            overall('Pruebas', all.passed, all.failed, all.skipped),
        ],
        suites: suites.map((suite) => ({ name: suite.name, ...row(suite.scenarios) })),
        total,
    };
}

/** Junta una pasada posterior: un escenario con el mismo id sustituye al de
 *  antes, repetido sobre el mismo ejecutable (`repeatedTests` lo cuenta). */
export function mergeSuiteSummary(base, extra, source) {
    if (!base) return extra;
    const sameBinary = Boolean(base.binarySha256) && base.binarySha256 === extra.binarySha256;
    if (!sameBinary && base.binarySha256 && extra.binarySha256) {
        throw new Error(`${source} probó otro ejecutable: no puede completar esta build`);
    }
    const results = [...base.results];
    const warnings = [...(base.warnings ?? []), ...(extra.warnings ?? [])];
    for (const result of extra.results) {
        const index = results.findIndex((item) => item.id === result.id);
        if (index < 0) {
            results.push({ ...result, laterRun: source });
            warnings.push(`${result.title ?? result.id}: añadido en una pasada posterior (${source}).`);
        } else {
            const before = results[index];
            results[index] = { ...result, laterRun: source, repeated: true, sameBinary };
        }
    }
    const counts = countsOf(results);
    return {
        status: counts.failed === 0 ? 'passed' : 'failed',
        durationMs: results.reduce((sum, result) => sum + (result.durationMs ?? 0), 0),
        counts,
        warnings,
        results,
        binarySha256: base.binarySha256 ?? null,
    };
}

/** Las pruebas repetidas de todo el informe, para su cabecera. */
export function repeatedTests(suites, reasons = {}) {
    const scenarios = suites.flatMap((suite) => suite.scenarios).filter((scenario) => scenario.repeated);
    if (!scenarios.length) return null;
    return {
        tests: scenarios.map(({ id, title }) => ({ title, reason: reasons[id] ?? reasons['*'] ?? null })),
        sameBinary: scenarios.every((scenario) => scenario.sameBinary),
        passed: scenarios.every((scenario) => scenario.status === 'passed'),
    };
}

/** Los resúmenes de una carpeta de release-validation: un summary.json con
 *  todas las suites (windows/build.ps1, run-e2e-suite.mjs) o uno por
 *  subcarpeta (build-stages). */
export function validationSummaries(dir, readJsonFile) {
    const combined = readJsonFile(join(dir, 'summary.json'));
    const found = new Map();
    const files = [];
    if (combined?.results) {
        for (const [name, summary] of splitCombinedSummary(combined)) found.set(name, summary);
        files.push({ source: join(dir, 'summary.md'), target: `suites/${basename(dir)}-summary.md` });
        files.push({ source: join(dir, 'summary.json'), target: `suites/${basename(dir)}-summary.json` });
        return { found, files };
    }
    if (!existsSync(dir)) return { found, files };
    for (const name of readdirSync(dir)) {
        const summary = readJsonFile(join(dir, name, 'summary.json'));
        if (!summary) continue;
        found.set(name, summary);
        files.push({ source: join(dir, name, 'summary.md'), target: `suites/${name}/summary.md` });
        files.push({ source: join(dir, name, 'summary.json'), target: `suites/${name}/summary.json` });
    }
    return { found, files };
}

function collect({ label, pipelineDir, thumbs: makeThumbs, validationDirs = [], compileReports: compileReportArgs = [], repeatReasons = {} }, workDir) {
    const root = join(REPO, 'artifacts', 'release-validation', `WTerminal-${version()}-build-${label}`);
    const stagesDir = join(REPO, 'artifacts', 'build-stages', label);
    const extraDirs = validationDirs.map((dir) => resolve(dir));
    const missingDir = extraDirs.find((dir) => !existsSync(dir));
    if (missingDir) throw new Error(`No existe la carpeta de validación ${missingDir}`);
    if (!existsSync(stagesDir) && !existsSync(root) && extraDirs.length === 0) throw new Error(`No hay datos de la build ${label} (${stagesDir})`);
    const attachments = [];
    const attach = (source, target) => {
        if (source && existsSync(source)) attachments.push({ source, target });
    };

    // Etapas de build-stages y, si hay, del orquestador de la VM.
    const buildLog = join(stagesDir, 'build.log');
    const ownStages = parseStages(readLines(join(stagesDir, 'estado.txt')));
    const buildStages = ownStages.length ? ownStages : extraDirs.flatMap((dir) => stagesFromSummary(readJson(join(dir, 'summary.json'))));
    const pipelineLog = pipelineDir ? readLines(join(pipelineDir, 'pipeline.log')) : [];
    const pipeline = pipelineDir ? parseStages(readLines(join(pipelineDir, 'estado.txt'))) : [];
    // El último arranque de `name` antes de `end`: una build reanudada tiene
    // varios «==> larga» y cada etapa empieza en el suyo, no en el último.
    const startOf = (name, end = null) => pipelineLog.filter((line) => line.includes(`==> ${name}`))
        .map((line) => line.split(' ')[0])
        .filter((at) => !end || Date.parse(at) <= Date.parse(end)).at(-1) ?? null;
    const later = (a, b) => (!a ? b : !b ? a : Date.parse(a) >= Date.parse(b) ? a : b);
    let previous = readLines(buildLog)[0]?.match(/\d{4}-\d\d-\d\dT[\d:]+/u)?.[0] ?? null;
    for (const stage of ownStages) {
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
    const compileReports = [...new Set([...readLines(buildLog)
        .map((line) => /Informe E2E:\s*(.+e2e-report\.json)\s*$/u.exec(line)?.[1])
        .filter(Boolean), ...compileReportArgs.map((path) => resolve(path))])].filter((path) => existsSync(path));
    const summaries = new Map();
    if (compileReports.length > 0) {
        // `e2e-portable-2` repite `e2e-portable`: la última es la que cuenta.
        const byTarget = new Map();
        for (const path of compileReports) {
            const report = readJson(path) ?? {};
            const target = basename(dirname(path)).replace(/^e2e-/u, '').replace(/-\d+$/u, '');
            const before = byTarget.get(target);
            byTarget.set(target, { id: `compilar-${target}`, scenario: 'full', title: `Recorrido E2E completo (${target})`,
                status: report.status, durationMs: report.durationMs, reportPath: path, binarySha256: report.binarySha256 ?? null,
                ...(before ? { laterRun: basename(dirname(path)), repeated: true,
                    sameBinary: Boolean(report.binarySha256) && report.binarySha256 === before.binarySha256 } : {}) });
        }
        const results = [...byTarget.values()];
        summaries.set('compilar', {
            status: results.every((result) => result.status === 'passed') ? 'passed' : 'failed',
            durationMs: results.reduce((sum, result) => sum + (result.durationMs ?? 0), 0),
            counts: { passed: results.filter((result) => result.status === 'passed').length, failed: results.filter((result) => result.status !== 'passed').length, skipped: 0 },
            results,
        });
    }
    // La carpeta de build-stages y, después, las pedidas con --validation-dir
    // en su orden: una posterior sustituye los escenarios que repite.
    const passes = [...(existsSync(root) ? [root] : []), ...extraDirs];
    passes.forEach((dir, index) => {
        const { found, files } = validationSummaries(dir, readJson);
        for (const file of files) attach(file.source, file.target);
        for (const [name, summary] of found) {
            summaries.set(name, index === 0 ? summary : mergeSuiteSummary(summaries.get(name), summary, basename(dir)));
        }
    });

    const suites = [];
    const logs = [];
    const names = [...SUITE_ORDER.filter((name) => summaries.has(name)), ...[...summaries.keys()].filter((name) => !SUITE_ORDER.includes(name))];
    for (const name of names) {
        const summary = summaries.get(name);
        const scenarios = [];
        const incidents = [];
        for (const result of summary.results ?? []) {
            const reportPath = scenarioReportPath(result, abs);
            const report = readJson(reportPath);
            const folder = `suites/${name}/${result.id}`;
            const log = reportPath?.replace(/-report\.json$/u, '-main.log');
            if (log && log !== reportPath && existsSync(log)) logs.push(readFileSync(log, 'utf8'));
            incidents.push(...new Set(scenarioIncidents(report?.events).map((text) => `${result.title ?? result.id}: ${text}`)));
            attach(reportPath, `${folder}/${basename(reportPath ?? 'informe.json')}`);
            const eventOf = (type) => {
                const event = report?.events?.find((item) => item.type === type);
                if (!event) return null;
                const { at, elapsedMs, sincePreviousMs, type: _type, ...rest } = event;
                return rest;
            };
            const scenario = {
                laterRun: result.laterRun ?? null, repeated: result.repeated ?? false, sameBinary: result.sameBinary ?? false,
                id: result.id, scenario: result.scenario?.id ?? result.scenario, title: result.title, status: result.status,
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
                checks: scenarioChecks(report),
                captureCount: scenarioCaptures(result, report).length,
                captures: [],
                folder,
            };
            // Capturas: en las intermitentes solo las de una repetición que
            // falló; en la auditoría, una de cada 40 en la página (todas en el zip).
            const keep = name !== 'intermitentes' || result.status !== 'passed';
            const videoStart = report?.events?.find((event) => event.type === 'video-start')?.elapsedMs ?? null;
            const captures = scenarioCaptures(result, report);
            captures.forEach((capture, index) => {
                const path = abs(capture.path);
                const file = basename(path ?? '');
                if (keep) attach(path, `${folder}/capturas/${file}`);
                const shown = keep && (name !== 'dependency-audit' || index % 40 === 0);
                if (!shown) return;
                scenario.captures.push({
                    label: capture.label, file, elapsedMs: capture.elapsedMs,
                    videoMs: videoStart !== null && report.video && capture.elapsedMs !== undefined ? capture.elapsedMs - videoStart : null,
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
                    blackIntervals: video.blackDetection?.intervals?.length ?? 0,
                    gaps: video.sourceFrameGaps?.length ?? 0, contiguous: video.frameSequenceContiguous, coverageComplete: video.coverageComplete,
                    pauses: video.pauses ?? [], phases: marks,
                };
            }
            scenarios.push(scenario);
        }
        suites.push({ name, status: summary.status, durationMs: summary.durationMs, counts: summary.counts, warnings: [...(summary.warnings ?? []), ...incidents], scenarios });
    }

    const releaseDir = join(REPO, 'release');
    const sums = Object.fromEntries(readLines(join(releaseDir, 'SHA256SUMS.txt')).map((line) => {
        const [hash, file] = line.split(/\s+/u);
        return [file, hash];
    }));
    attach(join(releaseDir, 'SHA256SUMS.txt'), 'release/SHA256SUMS.txt');
    // Las pruebas en el Explorador de verdad.
    const audit = latestWindowsAudit();
    if (audit) attach(audit.path, 'registros/windows-integration.json');
    const release = existsSync(releaseDir) ? readdirSync(releaseDir)
        .filter((file) => statSync(join(releaseDir, file)).isFile() && listedInReport(file)).map((file) => ({
        file, bytes: statSync(join(releaseDir, file)).size, sha256: sums[file] ?? null,
        modified: statSync(join(releaseDir, file)).mtime.toISOString(),
    })) : [];
    // La batería: el registro de build-stages o el que deja build.ps1 junto a sus suites.
    const checks = [buildLog, ...extraDirs.map((dir) => join(dir, 'comprobaciones.log'))].filter((path) => existsSync(path))
        .map((path) => parseCheckLog(readFileSync(path, 'utf8'))).find(Boolean) ?? null;
    const binarySha256 = [...summaries.values()].map((summary) => summary.binarySha256).find(Boolean) ?? null;
    return { data: { label, version: version(), generatedAt: new Date().toISOString(), pipeline, buildStages, suites, speed: appSpeed(logs), checks, binarySha256, repeated: repeatedTests(suites, repeatReasons), release }, thumbs, attachments };
}

/** Lo que se publica. El propio informe no: su hash cambia cada vez que se
 *  rehace. Tampoco la marca de «build en curso»: sigue ahí mientras se escribe
 *  el informe y se quita al acabar en verde. */
export const listedInReport = (file) => file !== 'NO-PUBLICAR.txt' && !REPORT_ZIP.test(file) && !LEGACY_REPORT.test(file);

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

/** La auditoría de la integración con Windows más reciente. 25-12: solo se
 *  leía `windows-integration.json`, y con `-Report` a otro nombre el informe
 *  publicaba una vieja (la del 21-12, con un fallo ya arreglado). */
export function latestWindowsAudit(dir = join(REPO, 'artifacts', 'windows-integration')) {
    if (!existsSync(dir)) return null;
    return readdirSync(dir).filter((name) => name.endsWith('.json')).map((name) => {
        try {
            const data = JSON.parse(readFileSync(join(dir, name), 'utf8').replace(/^\uFEFF/u, ''));
            const at = Date.parse(data.generatedAt);
            return Number.isFinite(at) && Array.isArray(data.checks) ? { path: join(dir, name), data, at } : null;
        } catch {
            return null;
        }
    }).filter(Boolean).sort((a, b) => b.at - a.at)[0] ?? null;
}

/** El contenido explicado: lo de siempre, lo ya rellenado encima y la
 *  plantilla al día en `documentacion/versiones/<versión>.json`. */
function refreshContent(data, { write = true } = {}) {
    const file = contentPath(REPO, data.version);
    // Lo rellenado a mano no se pisa nunca: si el archivo existe y no se
    // puede leer (una coma de más, un BOM), se para aquí. Antes se tomaba
    // por vacío y la build 131 lo sobrescribió con la plantilla en blanco.
    const saved = readSavedContent(file);
    // 20-12: la descripción de cada suite del catálogo y la auditoría de la
    // integración con Windows (`npm run test:windows-shell`), si se pasó.
    const windows = data.platform.id.startsWith('windows') ? latestWindowsAudit()?.data ?? null : null;
    const template = collectTemplate(REPO, { version: data.version, platform: data.platform.id, suites: data.suites, catalog: SUITES, windows });
    const { content, removed } = mergeContent(template, saved);
    const text = `${JSON.stringify(content, null, 2)}\n`;
    if (write) {
        mkdirSync(dirname(file), { recursive: true });
        writeSource(file, text);
    }
    const missing = pendingFields(content);
    const where = relative(REPO, file).replace(/\\/gu, '/');
    if (removed.length) console.log(`Plantilla del informe: quitado lo que ya no existe (${removed.join('; ')}).`);
    if (missing.length) {
        console.log(`AVISO: el informe es una plantilla con ${missing.length} campos por rellenar en ${where}:`);
        for (const path of missing.slice(0, 12)) console.log(`  - ${path}`);
        if (missing.length > 12) console.log(`  … y ${missing.length - 12} más.`);
        console.log(`  Rellénalos con preguntas, campo a campo: npm run report:fill -- --label ${data.label}`);
        console.log(`  (o a mano, sustituyendo cada «${PENDING}: …», y rehaz la página: npm run report:build -- --label ${data.label} --solo-pagina)`);
    } else {
        console.log(`Contenido del informe completo (${where}).`);
    }
    return { content, pending: missing, file: where };
}

/** Mete el informe rellenado en `release/` y vuelve a firmar SHA256SUMS con
 *  él dentro (Ed25519 y SSH). Se niega si queda algo por rellenar o algún
 *  comentario personal (`reportRemarks`). Se firma aparte y se copia solo si
 *  sale bien: un fallo deja la release como estaba, con sus firmas válidas. */
export function copyToRelease(out, names, { pending, remarks }, keysDir, releaseDir = join(REPO, 'release')) {
    if (pending.length) throw new Error(`El informe tiene ${pending.length} campos por rellenar: no va a la release.`);
    if (remarks.length) throw new Error(`El informe tiene ${remarks.length} comentarios que no son hechos del código: no va a la release.`);
    if (!existsSync(releaseDir)) throw new Error('No hay carpeta release/: compila antes.');
    if (!existsSync(join(out, names.zip))) throw new Error(`Falta ${names.zip} en ${out} (¿se hizo con --no-zip?)`);
    removeLegacy(releaseDir);
    const report = join(out, names.zip);
    const files = [...signableFiles({ dir: releaseDir, files: [] }).filter((file) => basename(file) !== names.zip), report];
    const stage = join(out, '.firma');
    try {
        const args = [join(REPO, 'scripts', 'sign-build.mjs'), ...files.flatMap((file) => ['--files', file]), '--out', stage, ...(keysDir ? ['--keys-dir', keysDir] : [])];
        const signed = spawnSync(process.execPath, args, { stdio: 'inherit', windowsHide: true });
        if (signed.status !== 0) throw new Error('No se pudo firmar la release con el informe dentro: se queda como estaba.');
        copyFileSync(report, join(releaseDir, names.zip));
        for (const name of readdirSync(stage)) copyFileSync(join(stage, name), join(releaseDir, name));
    } finally {
        rmSync(stage, { recursive: true, force: true });
    }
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
    const remarks = reportRemarks(content, data);
    if (remarks.length) {
        console.log(`AVISO: el informe tiene ${remarks.length} comentarios que no son hechos del código (corrígelos donde se escriben):`);
        for (const item of remarks.slice(0, 12)) console.log(`  - ${item.path} (${item.what}): …${item.text}…`);
        if (remarks.length > 12) console.log(`  … y ${remarks.length - 12} más.`);
    }
    const page = join(out, names.page);
    const { shown, missing } = reportCaptures(data.suites);
    if (missing.length) console.log(`AVISO: ${missing.length} capturas elegidas para el informe que su prueba ya no saca (scripts/lib/report-captures.mjs): ${missing.join(', ')}`);
    writeFileSync(page, renderPage(template, { ...data, shown, green: isGreen(data), figures: reportFigures(data, SUITES), content, pending, contentFile: file }, thumbs));
    const tests = data.suites.reduce((sum, suite) => sum + suite.scenarios.length, 0);
    console.log(`Informe de la versión ${data.version} (${options.label}, ${data.platform.name}): ${data.suites.length} suites, ${tests} pruebas, ${Object.keys(thumbs).length} miniaturas.`);
    console.log(`  ${relative(process.cwd(), page)} (${(statSync(page).size / 1048576).toFixed(1)} MB)${pending.length ? ` · PLANTILLA: ${pending.length} campos por rellenar` : ''}`);
    // El zip se rehace con cada página: lleva siempre la última, rellenada o no.
    if (data.attachmentsZip) {
        if (!existsSync(join(out, names.folder))) throw new Error(`Falta ${names.folder}/ en ${out}: rehaz el informe completo (sin --solo-pagina).`);
        // La auditoría que resume la página es la misma que va adjunta, también
        // al rehacer solo la página (25-12: se quedaba la de la build).
        const audit = data.platform.id.startsWith('windows') ? latestWindowsAudit() : null;
        if (audit) {
            mkdirSync(join(out, names.folder, 'registros'), { recursive: true });
            copyFileSync(audit.path, join(out, names.folder, 'registros', 'windows-integration.json'));
        }
        const zipPath = join(out, names.zip);
        writeZip(out, [names.page, names.folder], zipPath);
        console.log(`  ${relative(process.cwd(), zipPath)} (${names.page} y ${names.folder}/, ${(statSync(zipPath).size / 1048576).toFixed(1)} MB): lo que se publica`);
    }
    if (options.release) copyToRelease(out, names, { pending, remarks }, options.keysDir);
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
    main().catch((error) => {
        console.error(error.message);
        process.exit(1);
    });
}
