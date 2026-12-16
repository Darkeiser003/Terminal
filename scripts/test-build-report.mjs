#!/usr/bin/env node
// Prueba del informe de la versión sin una build ni conexión: la firma (autor
// y coautores), cuál es la publicación más reciente de GitHub y qué se lee del
// diff (funciones, pruebas, escenarios, contratos, ajustes, acciones, textos
// y apartados del README). 08-12: el informe compara con lo publicado en
// GitHub, no con otras builds, y lo firma el desarrollador.
import assert from 'node:assert/strict';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { DEFAULT_AUTHOR, diagramContext, pagePending, parseArgs, platformOf, readSavedContent, renderPage, reportNames } from './build-report.mjs';
import { coverageHeader, coverageOf, isManifestComment, REPORT_ZIP, reportPending, versionOfAsset } from './lib/release-coverage.mjs';
import { readZipEntry, storedZip, zipEntries } from './lib/zip-entry.mjs';
import { collectTemplate, contentsTable, isPending, mergeContent, pendingFields } from './report-content.mjs';
import {
    analyzeFiles, areaOf, githubRepo, humanize, isDocsPage, jsDefinitions, latestPublication, parseDiff, rustDefinitions,
} from './release-changes.mjs';
import { mermaidBlocks, MERMAID_VERSION } from './verify-mermaid.mjs';

// Firma: Darkeiser003 de serie; coautores con --coautor, sin repetir al autor.
assert.equal(DEFAULT_AUTHOR, 'Darkeiser003');
assert.equal(parseArgs(['--label', '120']).author, 'Darkeiser003');
assert.deepEqual(parseArgs(['--label', '120']).coauthors, []);
assert.deepEqual(parseArgs(['--label', '120', '--coautor', 'Christianlg97', '--coautor', 'Christianlg97', '--coautor', 'darkeiser003']).coauthors, ['Christianlg97']);
assert.equal(parseArgs(['--label', '120', '--git-snapshot', '--base', 'v1.0.0']).base, 'v1.0.0');
assert.throws(() => parseArgs(['--label', '120', '--coautor', 'no vale']), /no válido/u);
assert.throws(() => parseArgs(['--git-snapshot']), /Falta --label/u);

// El remoto de GitHub, en https y en ssh.
assert.deepEqual(githubRepo('https://github.com/Darkeiser003/Terminal.git'), { owner: 'Darkeiser003', repo: 'Terminal' });
assert.deepEqual(githubRepo('git@github.com:Darkeiser003/Terminal.git'), { owner: 'Darkeiser003', repo: 'Terminal' });
assert.equal(githubRepo('git@gitlab.example.org:a/b.git'), null);

// Lo publicado: la release cuya última subida de binarios es la más nueva
// (la etiqueta se queda en el commit del 17-09 aunque los binarios se vuelvan
// a subir el 25-11). Los borradores no cuentan.
const releases = [
    { name: 'Latest', tag_name: 'Latest', published_at: '2026-09-17T01:05:14Z', assets: [{ name: 'a.exe', updated_at: '2026-11-20T18:47:35Z' }] },
    { name: '1.0.0', tag_name: 'Beta', prerelease: true, published_at: '2026-09-17T01:09:18Z', assets: [{ name: 'b.exe', updated_at: '2026-11-20T16:51:52Z' }, { name: 'setup.exe', updated_at: '2026-11-25T17:00:55Z' }] },
    { name: 'borrador', tag_name: 'x', draft: true, published_at: '2026-12-01T00:00:00Z', assets: [] },
];
const latest = latestPublication(releases);
assert.equal(latest.name, '1.0.0');
assert.equal(latest.uploadedAt, '2026-11-25T17:00:55Z');
assert.equal(latest.prerelease, true);
assert.equal(latestPublication([]), null);
// El JSON de `gh release view --json` usa otros nombres.
assert.equal(latestPublication([{ name: 'G', tagName: 'G', publishedAt: '2026-10-01T00:00:00Z', assets: [{ name: 'z', updatedAt: '2026-10-02T00:00:00Z' }] }]).uploadedAt, '2026-10-02T00:00:00Z');

// Funciones y pruebas de Rust: lo que va tras #[test] es una prueba.
assert.deepEqual(rustDefinitions([
    'pub(crate) fn winget_probe(args: &[&str]) -> ProbeOutput {',
    '    #[test]',
    '    fn el_pie_no_tapa_nada() {',
    '    #[cfg(windows)]',
    '    #[test]',
    '    fn actualizar_todo_reintenta() {',
    'async fn carga<T>(x: T) {',
]), { functions: ['winget_probe', 'carga'], tests: ['el_pie_no_tapa_nada', 'actualizar_todo_reintenta'] });
assert.deepEqual(jsDefinitions([
    'export function horizontalScrollAfterResize(before, maximum) {',
    'const run = (script, args = []) => request(1);',
    'async function main() {',
    'const value = 3;',
]), ['horizontalScrollAfterResize', 'run', 'main']);
assert.equal(humanize('el_pie_de_ajustes_no_flota'), 'El pie de ajustes no flota');
assert.equal(areaOf('src-tauri/src/packages/actions.rs'), 'src-tauri/src/packages');
assert.equal(areaOf('src/components/Panel.svelte'), 'src/components');
assert.equal(areaOf('README.md'), 'README.md');

// Del diff: lo que solo se movió (añadido y quitado) no cuenta como nuevo.
const diff = parseDiff([
    'diff --git a/src-tauri/src/config/programs.rs b/src-tauri/src/config/programs.rs',
    '--- a/src-tauri/src/config/programs.rs',
    '+++ b/src-tauri/src/config/programs.rs',
    '@@ -1 +1 @@',
    '+    ("pwsh", "utf8Output", "true"),',
    '+        toggle("core.longpaths", "Rutas largas", "Permite rutas largas.", "false"),',
    '+fn refreshed_profile(profile: &str) -> Option<String> {',
    '-fn movida() {',
    '+fn movida() {',
    'diff --git a/tests/e2e/suites.mjs b/tests/e2e/suites.mjs',
    '+            { id: \'settings-nav\', title: \'Ajustes de arriba abajo\', env: {} },',
    'diff --git a/scripts/verify-test-surface.mjs b/scripts/verify-test-surface.mjs',
    "+check('El pie de Ajustes va fuera del scroll',",
    'diff --git a/src-tauri/locales/es.json b/src-tauri/locales/es.json',
    '+  "settings.applyProgramDefaults": "Aplicar los valores recomendados",',
    '+  "settings.applyProgramDefaultsHint": "Una explicación",',
    'diff --git a/src-tauri/locales/en.json b/src-tauri/locales/en.json',
    '+  "settings.applyProgramDefaults": "Apply recommended values",',
    'diff --git a/src-tauri/src/packages/actions.rs b/src-tauri/src/packages/actions.rs',
    '+        InstallAction::new(',
    '+            "winget-upgrade",',
    '+            "Actualizar todo con winget",',
    'diff --git a/README.md b/README.md',
    '+### El pie de Ajustes, fuera del scroll (07-12)',
    '-## Temas',
    'diff --git a/documentacion/uso/temas.md b/documentacion/uso/temas.md',
    '+## Temas',
    '+## Alto contraste, con su paleta entera',
    'diff --git a/documentacion/referencia/codigo/src/lib/theme.ts.md b/documentacion/referencia/codigo/src/lib/theme.ts.md',
    '+## applyTheme',
    'diff --git a/scripts/test-frontend-logic.mjs b/scripts/test-frontend-logic.mjs',
    "+    assert.equal(after(editing, 1450), 1189, 'escribiendo no salta');",
].join('\n'));
const found = analyzeFiles(diff);
assert.deepEqual(found.functions.rust.map((item) => item.name), ['refreshed_profile']);
assert.deepEqual(found.settings.recommended, [{ program: 'pwsh', id: 'utf8Output', value: 'true' }]);
assert.deepEqual(found.settings.programs, [{ id: 'core.longpaths', label: 'Rutas largas' }]);
assert.deepEqual(found.settings.app, [{ key: 'settings.applyProgramDefaults', label: 'Aplicar los valores recomendados' }]);
assert.deepEqual(found.tests.scenarios, [{ id: 'settings-nav', title: 'Ajustes de arriba abajo' }]);
assert.deepEqual(found.tests.contracts, ['El pie de Ajustes va fuera del scroll']);
assert.equal(found.tests.frontendAsserts, 1);
assert.deepEqual(found.actions, [{ id: 'winget-upgrade', label: 'Actualizar todo con winget' }]);
assert.deepEqual(found.i18n, { keys: 2, languages: 2 });
// Un apartado que pasa del README a documentacion/ no es nuevo, y la
// referencia generada no cuenta.
assert.deepEqual(found.docs, ['El pie de Ajustes, fuera del scroll (07-12)', 'Alto contraste, con su paleta entera']);
assert.equal(isDocsPage('documentacion/flujos/README.md'), true);
assert.equal(isDocsPage('documentacion/referencia/codigo/README.md'), false);

// Diagramas: cada bloque mermaid con la línea donde empieza; el resto, no.
const blocks = mermaidBlocks(['# T', '```mermaid', 'flowchart TD', '    A --> B', '```', '```js', 'no', '```', '```mermaid', 'sequenceDiagram', '```'].join('\r\n'));
assert.deepEqual(blocks, [{ line: 2, code: 'flowchart TD\n    A --> B' }, { line: 9, code: 'sequenceDiagram' }]);
assert.match(MERMAID_VERSION, /^\d+\.\d+\.\d+$/u);

// 14-12: el informe es una plantilla que se rellena. Lo automático sale de la
// guía de uso de verdad; lo rellenado se conserva por id; lo que falta se cuenta.
const repo = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const suites = [{ name: 'focused', scenarios: [{ title: 'Cursor (1/3)' }, { title: 'Cursor (2/3)' }, { title: 'Eco' }] }];
const template = collectTemplate(repo, { version: '1.0.0', platform: 'windows-x64', suites });
assert.equal(template.first, true, 'la 1.0.0 es la primera: sin «Nuevas»');
assert.deepEqual(template.news, []);
assert(template.functions.length >= 10, 'cada página de la guía de uso es una función');
assert(!template.functions.some((item) => ['glosario', 'comparativa', 'empezar', 'problemas-conocidos'].includes(item.id)), 'el glosario o la comparativa no son funciones');
const tabsFound = template.settings.tabs.map((tab) => tab.id);
for (const tab of ['apariencia', 'terminal', 'atajos', 'programas']) assert(tabsFound.includes(tab), `falta la pestaña ${tab}`);
assert(template.settings.all.some((row) => row.key === 'themeId'), 'la tabla de todos los ajustes');
assert.deepEqual(template.tests, [{ id: 'focused', scenarios: ['Cursor', 'Eco'], guarantees: template.tests[0].guarantees, how: template.tests[0].how }]);
assert(isPending(template.summary) && isPending(template.tests[0].guarantees));
const missing = pendingFields(template);
assert(missing.includes('summary') && missing.includes('tests[0].how') && missing.includes('functions[0].steps[0]'));
// Lo rellenado sobrevive a la siguiente build; lo que ya no existe se quita.
const saved = structuredClone(template);
saved.summary = 'Primera versión.';
saved.functions[0].purpose = 'Sirve para algo.';
saved.functions.push({ id: 'ya-no-existe', purpose: 'x', steps: [] });
saved.tests.push({ id: 'destructiva', guarantees: 'Quitar y poner.', how: 'Con sus botones.' });
const { content, removed } = mergeContent(template, saved);
assert.equal(content.summary, 'Primera versión.');
assert.equal(content.functions[0].purpose, 'Sirve para algo.');
assert.deepEqual(removed, ['funciones: ya-no-existe']);
assert.equal(content.tests.find((item) => item.id === 'destructiva')?.notRun, true, 'una suite que no corrió en esta build conserva lo escrito');
assert.equal(pendingFields(content).length, missing.length - 2);

// Lo rellenado no se pisa nunca: un archivo que no es JSON válido para el
// informe con un error, en vez de tomarse por vacío y sobrescribirse con la
// plantilla (la 131 perdió así lo rellenado por un «`n» literal de PowerShell).
{
    const dir = mkdtempSync(join(tmpdir(), 'wterminal-report-content-'));
    try {
        const file = join(dir, '1.0.0.json');
        assert.equal(readSavedContent(file), null, 'sin archivo aún: plantilla nueva');
        writeFileSync(file, '﻿{"summary": "Primera versión."}');
        assert.equal(readSavedContent(file).summary, 'Primera versión.', 'acepta BOM');
        writeFileSync(file, '{"notes": ["a",`n "b"]}');
        assert.throws(() => readSavedContent(file), /no es JSON válido/u);
    } finally {
        rmSync(dir, { recursive: true, force: true });
    }
}
assert.deepEqual(contentsTable('| [Pestañas](pestanas/README.md) | Pestañas y división. |\n| [Glosario](glosario.md) |  |\n| [X](x.md) | Romen, 22-11: |'), [
    { title: 'Pestañas', path: 'pestanas/README.md', summary: 'Pestañas y división.' },
    { title: 'Glosario', path: 'glosario.md', summary: '' },
    { title: 'X', path: 'x.md', summary: '' },
]);

// Nombres por sistema: Windows y Linux en la misma release, sin pisarse.
assert.deepEqual(platformOf('win32', 'x64'), { id: 'windows-x64', product: 'WTerminal', name: 'Windows x64' });
assert.deepEqual(platformOf('linux', 'x64'), { id: 'linux-x86_64', product: 'LTerminal', name: 'Linux x86_64' });
const windowsNames = reportNames('1.0.0', platformOf('win32', 'x64'));
// 14-12: se publica un solo zip por sistema, con Informe.html y Adjuntos/ dentro.
assert.deepEqual(windowsNames, { zip: 'WTerminal-1.0.0-informe-windows-x64.zip', page: 'Informe.html', folder: 'Adjuntos' });
assert.equal(reportNames('1.0.0', platformOf('linux', 'x64')).zip, 'LTerminal-1.0.0-informe-linux-x86_64.zip');
assert(REPORT_ZIP.test(windowsNames.zip));
assert(!REPORT_ZIP.test('WTerminal-1.0.0-informe-windows-x64-adjuntos.zip') && !REPORT_ZIP.test('WTerminal-Unpacked-1.0.0.zip'), 'ni el zip de adjuntos de antes ni el desempaquetado son el informe');
assert.deepEqual(coverageOf(['WTerminal-1.0.0-x64-setup.exe', windowsNames.zip, 'LTerminal-1.0.0-x86_64.AppImage']), {
    windows: { packages: ['WTerminal-1.0.0-x64-setup.exe'], report: true },
    linux: { packages: ['LTerminal-1.0.0-x86_64.AppImage'], report: false },
});
assert.match(coverageHeader(['WTerminal-1.0.0-x64-setup.exe', windowsNames.zip]).join('\n'), /# Cubre: Windows x64 \(1 paquete e informe\); solo Windows x64: Linux va en su propio manifiesto\./u);
assert(coverageHeader(['x']).every(isManifestComment));
// La versión de la cabecera no se come el sufijo («1.0.0-Portable.exe», build 127).
assert.equal(coverageHeader(['WTerminal-1.0.0-Portable.exe'])[0], '# WTerminal / LTerminal 1.0.0');
assert.equal(versionOfAsset('WTerminal-1.1.0-beta.1-Portable.exe'), '1.1.0-beta.1');
assert.equal(versionOfAsset('LTerminal_1.0.0_amd64.deb'), '1.0.0');
assert.equal(versionOfAsset(windowsNames.zip), '1.0.0');

// La página dice cuántos campos faltan, y la release lo lee sin abrirla.
const page = renderPage('<head><!--PENDIENTES--><title>x</title></head><!--DATOS-->', { version: '1.0.0', pending: ['summary', 'notes[0]'] }, {});
assert.equal(pagePending(page), 2);
assert.equal(pagePending(renderPage('<!--PENDIENTES--><!--DATOS-->', { version: '1.0.0', pending: [] }, {})), 0);
assert.equal(pagePending('<html>sin marca</html>'), null, 'una página sin la marca no se da por rellenada');

// Y la lee de dentro del zip, sin extraerlo (lo hacen el ensamblado y la publicación).
const zipDir = mkdtempSync(join(tmpdir(), 'wterminal-informe-zip-'));
try {
    const zipPath = join(zipDir, windowsNames.zip);
    writeFileSync(zipPath, storedZip({ 'Informe.html': page, 'Adjuntos/terminal/video.webm': 'vídeo' }));
    assert.deepEqual(zipEntries(zipPath), ['Informe.html', 'Adjuntos/terminal/video.webm']);
    assert.equal(readZipEntry(zipPath, 'Adjuntos/terminal/video.webm').toString('utf8'), 'vídeo');
    assert.equal(reportPending(zipPath), 2);
    writeFileSync(zipPath, storedZip({ 'Adjuntos/x.txt': 'x' }));
    assert.equal(reportPending(zipPath), null, 'un zip sin Informe.html no se da por rellenado');
    writeFileSync(zipPath, 'no es un zip');
    assert.equal(reportPending(zipPath), null);
} finally {
    rmSync(zipDir, { recursive: true, force: true });
}

// Cada diagrama, con el título de su página, su apartado y el párrafo que lo presenta.
const doc = ['# WTerminal · Flujos', '', '## 3. Guardar un ajuste', '', 'Lo que pasa al cambiar', 'un ajuste.', '', '```mermaid', 'flowchart TD', '```'].join('\n');
assert.deepEqual(diagramContext('documentacion/flujos/x.md:8', () => doc), { doc: 'documentacion/flujos/x.md', page: 'Flujos', section: 'Guardar un ajuste', intro: 'Lo que pasa al cambiar un ajuste.' });

process.stdout.write('Informe de la versión: firma, lo publicado en GitHub, lo que trae leído del código, la plantilla rellenable, los nombres por sistema, el zip único (Informe.html y Adjuntos/) y la cobertura de la release, verificados.\n');
