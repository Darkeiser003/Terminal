#!/usr/bin/env node
// Los diagramas de la documentación se escriben a mano, pero que se dibujen se
// comprueba solo (13-12): cada bloque ```mermaid de README.md y de
// documentacion/ se renderiza con Mermaid fijado en un Edge o Chrome sin
// ventana. Falla si alguno no compila.
//
//   node scripts/verify-mermaid.mjs [--strict] [--out <carpeta>]
//
// Sin navegador o sin red no se puede comprobar: avisa y sale bien, salvo con
// --strict. --out guarda cada diagrama como SVG y `diagramas.json` con el
// resumen; `scripts/build-report.mjs` lo usa para enseñarlos en el informe.
// El navegador se busca en WTERMINAL_MERMAID_BROWSER, en las rutas de Edge y
// Chrome de Windows (también EdgeCore, el de las ediciones LTSC) y en el PATH.
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { docsFiles } from './lib/docs.mjs';
import { reportChecks } from './lib/check-count.mjs';

const REPO = resolve(dirname(fileURLToPath(import.meta.url)), '..');
/** Versión fijada: la misma que dibuja GitHub, para no aceptar sintaxis nueva. */
export const MERMAID_VERSION = '11.4.1';
const MERMAID_URL = `https://cdn.jsdelivr.net/npm/mermaid@${MERMAID_VERSION}/dist/mermaid.esm.min.mjs`;

/** Los bloques Mermaid de un texto, con la línea donde empieza cada uno. */
export function mermaidBlocks(text) {
    const lines = text.replace(/\r\n/g, '\n').split('\n');
    const blocks = [];
    for (let index = 0; index < lines.length; index += 1) {
        if (lines[index].trim() !== '```mermaid') continue;
        const start = index + 1;
        let end = start;
        while (end < lines.length && lines[end].trim() !== '```') end += 1;
        blocks.push({ line: start, code: lines.slice(start, end).join('\n') });
        index = end;
    }
    return blocks;
}

/** Todos los diagramas escritos a mano: README raíz y documentacion/. */
export function collectDiagrams(root) {
    const files = ['README.md', ...docsFiles(root)].filter((file) => existsSync(join(root, file)));
    return files.flatMap((file) => mermaidBlocks(readFileSync(join(root, file), 'utf8'))
        .map((block, index) => ({ file, index, ...block })));
}

/** El primer Edge o Chrome que haya, o null. */
export function findBrowser(env = process.env) {
    if (env.WTERMINAL_MERMAID_BROWSER) return existsSync(env.WTERMINAL_MERMAID_BROWSER) ? env.WTERMINAL_MERMAID_BROWSER : null;
    const candidates = [];
    if (process.platform === 'win32') {
        for (const base of [env['ProgramFiles(x86)'], env.ProgramFiles, env.LOCALAPPDATA].filter(Boolean)) {
            candidates.push(join(base, 'Microsoft', 'Edge', 'Application', 'msedge.exe'));
            candidates.push(join(base, 'Google', 'Chrome', 'Application', 'chrome.exe'));
            // Las ediciones LTSC no traen Edge, pero sí su núcleo versionado.
            const core = join(base, 'Microsoft', 'EdgeCore');
            if (existsSync(core)) {
                const versions = readdirSync(core).filter((name) => /^\d+(\.\d+)+$/u.test(name))
                    .sort((a, b) => b.localeCompare(a, 'en', { numeric: true }));
                for (const version of versions) candidates.push(join(core, version, 'msedge.exe'));
            }
        }
    } else {
        for (const name of ['microsoft-edge', 'google-chrome', 'chromium', 'chromium-browser']) {
            const found = spawnSync('which', [name], { encoding: 'utf8' });
            if (found.status === 0 && found.stdout.trim()) candidates.push(found.stdout.trim());
        }
    }
    return candidates.find((path) => existsSync(path)) ?? null;
}

/** La página que dibuja los diagramas y deja el resultado en el DOM. */
export function renderPageHtml(diagrams) {
    const json = JSON.stringify(diagrams.map((diagram) => diagram.code)).replaceAll('<', '\\u003c');
    return `<!doctype html><html><head><meta charset="utf-8"></head><body>
<div id="wt-diagrams"></div>
<script type="module">
const codes = ${json};
const done = (results) => {
  const bytes = new TextEncoder().encode(JSON.stringify(results));
  let binary = '';
  for (let i = 0; i < bytes.length; i += 0x8000) binary += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  const out = document.createElement('div');
  out.id = 'wt-result';
  out.setAttribute('data-result', btoa(binary));
  document.body.appendChild(out);
};
try {
  const { default: mermaid } = await import(${JSON.stringify(MERMAID_URL)});
  mermaid.initialize({ startOnLoad: false, securityLevel: 'strict' });
  const results = [];
  for (let i = 0; i < codes.length; i += 1) {
    try {
      await mermaid.parse(codes[i]);
      const { svg } = await mermaid.render('wt-diagram-' + i, codes[i], document.getElementById('wt-diagrams'));
      // Mermaid lo da como HTML (etiquetas con <br> sin cerrar): como XML vale
      // también suelto, en un <img> o abierto aparte.
      const holder = document.createElement('div');
      holder.innerHTML = svg;
      results.push({ ok: true, svg: new XMLSerializer().serializeToString(holder.querySelector('svg')) });
    } catch (error) {
      results.push({ ok: false, error: String(error?.message ?? error).slice(0, 500) });
    }
  }
  done({ loaded: true, results });
} catch (error) {
  done({ loaded: false, error: String(error?.message ?? error) });
}
</script></body></html>`;
}

/**
 * Dibuja todos los diagramas. Devuelve { status, browser, total, failed, ... }:
 * status es 'ok', 'failed' o 'skipped' (sin navegador o sin Mermaid).
 */
export function checkDiagrams(root = REPO, { outDir = null, timeoutMs = 180000 } = {}) {
    const diagrams = collectDiagrams(root);
    const summary = { status: 'ok', version: MERMAID_VERSION, browser: null, total: diagrams.length, ok: 0, failed: [], reason: null, files: [] };
    const browser = findBrowser();
    if (!browser) return { ...summary, status: 'skipped', reason: 'No hay Edge ni Chrome con que dibujarlos.' };
    summary.browser = browser;
    const work = mkdtempSync(join(tmpdir(), 'wterminal-mermaid-'));
    try {
        const page = join(work, 'diagramas.html');
        writeFileSync(page, renderPageHtml(diagrams));
        const run = spawnSync(browser, [
            '--headless=new', '--disable-gpu', '--no-first-run', '--no-default-browser-check',
            '--disable-extensions', `--user-data-dir=${join(work, 'perfil')}`,
            '--virtual-time-budget=120000', '--dump-dom', pathToFileURL(page).href,
        ], { encoding: 'utf8', maxBuffer: 256 * 1024 * 1024, timeout: timeoutMs, windowsHide: true });
        const match = /id="wt-result" data-result="([^"]*)"/u.exec(run.stdout ?? '');
        if (!match) return { ...summary, status: 'skipped', reason: `El navegador no devolvió resultado (${run.error?.message ?? `código ${run.status}`}).` };
        const result = JSON.parse(Buffer.from(match[1], 'base64').toString('utf8'));
        if (!result.loaded) return { ...summary, status: 'skipped', reason: `No se pudo cargar Mermaid ${MERMAID_VERSION} (¿sin red?): ${result.error}` };
        if (outDir) mkdirSync(outDir, { recursive: true });
        result.results.forEach((rendered, index) => {
            const diagram = diagrams[index];
            const where = `${diagram.file}:${diagram.line}`;
            if (!rendered.ok) {
                summary.failed.push({ where, error: rendered.error });
                return;
            }
            summary.ok += 1;
            if (outDir) {
                const name = `${String(index + 1).padStart(3, '0')}-${diagram.file.replace(/\.md$/u, '').replace(/[^A-Za-z0-9]+/gu, '-')}-${diagram.index + 1}.svg`;
                writeFileSync(join(outDir, name), rendered.svg);
                summary.files.push({ where, svg: name });
            }
        });
        if (summary.failed.length) summary.status = 'failed';
        if (outDir) writeFileSync(join(outDir, 'diagramas.json'), `${JSON.stringify(summary, null, 2)}\n`);
        return summary;
    } finally {
        rmSync(work, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
    }
}

function main() {
    const argv = process.argv.slice(2);
    const strict = argv.includes('--strict');
    const outAt = argv.indexOf('--out');
    const outDir = outAt >= 0 ? resolve(argv[outAt + 1] ?? '') : null;
    const summary = checkDiagrams(REPO, { outDir });
    if (summary.status === 'skipped') {
        console.log(`Diagramas Mermaid sin comprobar (${summary.total}): ${summary.reason}`);
        process.exit(strict ? 1 : 0);
    }
    if (summary.status === 'failed') {
        console.error(`Diagramas Mermaid que no se dibujan (${summary.failed.length}/${summary.total}):`);
        for (const failure of summary.failed) console.error(`- ${failure.where}: ${failure.error}`);
        process.exit(1);
    }
    console.log(`Diagramas Mermaid ${summary.version}: ${summary.ok}/${summary.total} se dibujan.`);
    reportChecks(summary.ok);
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) main();
