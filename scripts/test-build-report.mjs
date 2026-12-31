#!/usr/bin/env node
// Prueba del informe de la versión sin una build ni conexión: la firma (autor
// y coautores), cuál es la publicación más reciente de GitHub y qué se lee del
// diff (funciones, pruebas, escenarios, contratos, ajustes, acciones, textos
// y apartados del README). 08-12: el informe compara con lo publicado en
// GitHub, no con otras builds, y lo firma el desarrollador.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash, generateKeyPairSync } from 'node:crypto';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import {
    copyToRelease, DEFAULT_AUTHOR, diagramContext, latestWindowsAudit, mergeSuiteSummary, repeatedTests, pagePending, parseArgs, platformOf, readSavedContent, renderPage, reportNames, scenarioIncidents,
    appSpeed, isGreen, parseCheckLog, reportFigures, scenarioCaptures, scenarioChecks, scenarioReportPath, splitCombinedSummary, stagesFromSummary, validationSummaries, listedInReport,
} from './build-report.mjs';
import { resolveSshKeygen } from './lib/ssh-signing.mjs';
import { coverageHeader, coverageOf, isManifestComment, REPORT_ZIP, reportPending, versionOfAsset } from './lib/release-coverage.mjs';
import { readZipEntry, storedZip, zipEntries } from './lib/zip-entry.mjs';
import { answerValue, collectTemplate, contentsTable, editableFields, firstParagraph, importFilled, isPending, mergeContent, pendingFields, personalRemarks, reportRemarks, setAt } from './report-content.mjs';
import { TITLES, parseResults, summarize, testNames } from './test-windows-shell.mjs';
import { fieldsToAsk, parseFillArgs, pendingBySection } from './report-fill.mjs';
import {
    analyzeFiles, areaOf, githubRepo, humanize, isDocsPage, jsDefinitions, latestPublication, parseDiff, rustDefinitions,
} from './release-changes.mjs';
import { SUITES, VALIDATION_LEVELS } from '../tests/e2e/suites.mjs';
import { REPORT_CAPTURES, reportCaptures } from './lib/report-captures.mjs';
import { collectDiagrams, mermaidBlocks, MERMAID_VERSION } from './verify-mermaid.mjs';
import { countingAssert } from './lib/check-count.mjs';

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
for (const tab of ['personalizacion', 'terminal', 'programas', 'aplicacion']) assert(tabsFound.includes(tab), `falta la pestaña ${tab}`);
assert(template.settings.all.some((row) => row.key === 'themeId'), 'la tabla de todos los ajustes');
assert.deepEqual(template.tests, [{ id: 'focused', title: 'focused', description: '', scenarios: ['Cursor', 'Eco'], guarantees: template.tests[0].guarantees, how: template.tests[0].how }]);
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

// 20-12: el informe saca más solo y se rellena con preguntas (report-fill).
{
    // La descripción de cada suite sale del catálogo; «para qué sirve» trae
    // una sugerencia de la guía.
    const withCatalog = collectTemplate(repo, { version: '1.0.0', platform: 'windows-x64', suites, catalog: { focused: { title: 'Regresiones enfocadas', description: 'Fallos ya corregidos.' } } });
    assert.equal(withCatalog.tests[0].title, 'Regresiones enfocadas');
    assert.equal(withCatalog.tests[0].description, 'Fallos ya corregidos.');
    assert(withCatalog.functions.some((item) => item.suggestion.length >= 40), 'alguna función trae sugerencia de la guía');
    assert.equal(firstParagraph('# T\n\n[WTerminal](x) › y\n\n> cita\n\nCorta.\n\nEste párrafo explica de verdad para qué sirve la función, con `código`.'), 'Este párrafo explica de verdad para qué sirve la función, con código.');
    assert.equal(firstParagraph('# Solo título'), '');
    // Las pruebas en el Explorador, con sus fallos resumidos.
    assert.equal(withCatalog.windowsAudit, null);
    const windows = { generatedAt: '2026-12-20T10:00:00Z', passed: 1, failed: 1, checks: [{ status: 'fail', description: 'Menú', detail: 'no sale' }, { status: 'ok', description: 'Doble clic', detail: '' }] };
    const withAudit = collectTemplate(repo, { version: '1.0.0', platform: 'windows-x64', suites, windows });
    assert.deepEqual(withAudit.windowsAudit.failures, ['Menú — no sale']);
    assert.deepEqual(withAudit.windowsAudit.checks, [{ ok: false, text: 'Menú' }, { ok: true, text: 'Doble clic' }]);
    // Una build sin ellas conserva las últimas, y lo que ya no se comprueba a
    // mano desaparece de lo guardado.
    const savedAudit = { ...structuredClone(withAudit), manualChecks: [{ id: 'windows-1', result: 'ok' }] };
    const kept = mergeContent(withCatalog, savedAudit).content;
    assert.equal(kept.windowsAudit.failed, 1);
    assert.equal(kept.manualChecks, undefined);
    // 28-12: el informe comparaba builds de la misma versión («Ajustes nuevos
    // desde el informe anterior (63)») cuando en la 1.0.0 todo es nuevo. Lo
    // nuevo de una versión va solo en «Nuevas», y lo guardado de antes se quita.
    const older = structuredClone(withCatalog);
    older.settings.added = ['themeId'];
    assert.equal(mergeContent(withCatalog, older).content.settings.added, undefined);

    // Los campos que se preguntan, en el orden del informe y por apartado.
    const fields = editableFields(withAudit);
    assert.equal(fields[0].section, 'summary');
    assert.equal(fields.at(-1).section, 'next');
    assert(fields.find((field) => field.section === 'functions' && !field.list).suggestion !== undefined);
    assert.equal(fieldsToAsk(withAudit).length, fields.filter((field) => field.pending).length);
    assert(fieldsToAsk(withAudit, { sections: ['tabs'] }).every((field) => field.section === 'tabs'));
    assert(pendingBySection(withAudit).tabs > 0);
    // Las respuestas: vacío salta, «=» la sugerencia, «-» Nada, listas por línea.
    const text = { list: false, suggestion: 'Sugerida.' };
    const list = { list: true, suggestion: '' };
    assert.equal(answerValue(text, ['']), undefined);
    assert.equal(answerValue(text, ['=']), 'Sugerida.');
    assert.equal(answerValue({ list: false, suggestion: '' }, ['=']), undefined, 'sin sugerencia, «=» no borra nada');
    assert.equal(answerValue(text, ['-']), 'Nada');
    assert.deepEqual(answerValue(list, ['-']), ['Nada']);
    assert.deepEqual(answerValue(list, ['Abre Ajustes.', ' ', 'Pulsa Guardar.']), ['Abre Ajustes.', 'Pulsa Guardar.']);
    assert.equal(answerValue(text, ['Una frase.']), 'Una frase.');
    const edited = structuredClone(withAudit);
    setAt(edited, ['settings', 'tabs', 0, 'explanation'], 'Se configura X.');
    assert.equal(edited.settings.tabs[0].explanation, 'Se configura X.');
    // Traer lo rellenado de otro informe: por id, sin pisar salvo que se pida.
    const other = structuredClone(withAudit);
    other.summary = 'Resumen traído.';
    other.functions.reverse()[0].purpose = 'Traído por id.';
    const target = structuredClone(withAudit);
    target.coverage = 'Ya escrito.';
    other.coverage = 'No debe pisarlo.';
    assert.equal(importFilled(target, other), 2);
    assert.equal(target.summary, 'Resumen traído.');
    assert.equal(target.coverage, 'Ya escrito.');
    assert.equal(target.functions.find((item) => item.id === other.functions[0].id).purpose, 'Traído por id.');
    assert.equal(importFilled(target, other, { overwrite: true }), 1);
    assert.equal(target.coverage, 'No debe pisarlo.');
    assert.equal(importFilled(target, null), 0);
    // Opciones del relleno.
    assert.deepEqual(parseFillArgs(['--todo', '--apartado', 'notes', '--label', '140']).sections, ['notes']);
    assert.equal(parseFillArgs(['--desde', 'a.json', '--pisar']).overwrite, true);
    assert.throws(() => parseFillArgs(['--pisar']), /--pisar va con --desde/u);
    assert.throws(() => parseFillArgs(['--apartado', 'otro']), /Apartado desconocido/u);
}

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
// Las pruebas del Explorador: todas tienen título, y se lee su resultado.
{
    const names = testNames(readFileSync(join(repo, 'src-tauri/src/platform/shell_probe/tests.rs'), 'utf8'));
    assert.deepEqual([...names].sort(), Object.keys(TITLES).sort(), 'cada prueba del Explorador tiene su título en test-windows-shell.mjs');
    const output = "running 3 tests\ntest a::uno ... ok\n117 extensiones en 4 ms\ntest a::dos ... ok\nthread 'a::tres' (1) panicked at x.rs:1:2:\nassertion failed\n  left: 1\nnote: run with\ntest a::tres ... FAILED\n\nfailures:\n\nfailures:\n    a::tres\n\ntest result: FAILED.\n";
    const results = parseResults(output);
    assert.deepEqual([...results.entries()].map(([name, { ok }]) => [name, ok]), [['uno', true], ['dos', true], ['tres', false]]);
    const summary = summarize(['uno', 'tres', 'cuatro'], results, 'x');
    assert.deepEqual([summary.passed, summary.failed], [1, 2]);
    assert.equal(summary.checks[1].detail, 'assertion failed left: 1');
    assert.equal(summary.checks[2].detail, 'no se ha ejecutado');
}

const page = renderPage('<head><!--PENDIENTES--><title>x</title></head><!--DATOS-->', { version: '1.0.0', pending: ['summary', 'notes[0]'] }, {});
assert.equal(pagePending(page), 2);
assert.equal(pagePending(renderPage('<!--PENDIENTES--><!--DATOS-->', { version: '1.0.0', pending: [] }, {})), 0);
assert.equal(pagePending('<html>sin marca</html>'), null, 'una página sin la marca no se da por rellenada');

// 25-12: la auditoría de Windows más reciente, se llame como se llame.
const auditDir = mkdtempSync(join(tmpdir(), 'wterminal-auditoria-'));
try {
    assert.equal(latestWindowsAudit(join(auditDir, 'no-existe')), null);
    writeFileSync(join(auditDir, 'windows-integration.json'), JSON.stringify({ generatedAt: '2026-12-21T14:33:00Z', failed: 1, checks: [] }));
    writeFileSync(join(auditDir, 'build18-instalada.json'), `\uFEFF${JSON.stringify({ generatedAt: '2026-12-23T16:25:00Z', failed: 0, checks: [] })}`);
    writeFileSync(join(auditDir, 'rota.json'), '{');
    assert.equal(latestWindowsAudit(auditDir).data.failed, 0);
} finally {
    rmSync(auditDir, { recursive: true, force: true });
}

// 25-12: oscuro de fábrica, sin depender del tema del navegador, y con su botón.
const reportPage = readFileSync(new URL('./build-report-page.html', import.meta.url), 'utf8');
assert(reportPage.includes('<html lang="es" data-theme="dark">') && !reportPage.includes('prefers-color-scheme') && reportPage.includes('id="theme-toggle"'), 'el informe es oscuro de fábrica y se puede cambiar');

// 28-12: la primera versión no se compara con ninguna otra: ni la página ni lo
// que toma de la guía hablan de lo que había «antes».
assert(!/informe anterior/iu.test(reportPage));
const comparing = /\bya no saca\b|\bantes, |\binforme anterior\b|\b(?:desde|hasta) el \d\d?-\d\d\b/iu;
const compared = template.functions.flatMap((item) => [item.what, item.suggestion, ...item.includes.map((part) => part.summary)])
    .filter((text) => comparing.test(text ?? ''));
assert.deepEqual(compared, [], 'el informe de la primera versión no cuenta cambios');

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

// 23-12: el informe de una pasada de windows/build.ps1 (un summary.json con
// todas las suites) y las pasadas posteriores sobre el mismo ejecutable.
assert.deepEqual(parseArgs(['--label', 'x', '--validation-dir', 'a', '--validation-dir', 'b', '--compile-report', 'r.json']).validationDirs, ['a', 'b']);
assert.deepEqual(parseArgs(['--label', 'x', '--compile-report', 'r.json']).compileReports, ['r.json']);
const combined = {
    status: 'failed', warnings: ['equipo cargado'],
    results: [
        { suite: 'focused', id: 'a', title: 'A', status: 'passed', durationMs: 10 },
        { suite: 'intermitentes', id: 'm-1', title: 'M (1/3)', status: 'passed', durationMs: 5 },
        { suite: 'intermitentes', id: 'm-3', title: 'M (3/3)', status: 'failed', durationMs: 7, summary: 'phrase-not-found' },
    ],
};
const split = splitCombinedSummary(combined);
assert.deepEqual([...split.keys()], ['focused', 'intermitentes']);
assert.deepEqual(split.get('intermitentes').counts, { passed: 1, failed: 1, skipped: 0 });
assert.equal(split.get('intermitentes').status, 'failed');
assert.equal(split.get('intermitentes').durationMs, 12);
assert.deepEqual(split.get('focused').warnings, ['equipo cargado'], 'los avisos de la pasada, una sola vez');
// Una build de windows/build.ps1 no trae etapas ni veredicto de build-stages:
// el informe decía «CON FALLOS» con todo en verde, sin fechas ni fases.
// Dos ventanas a la vez: cada suite, en los tramos en que corrió. En fila, la
// validación duraba más de lo que duró y acababa a una hora que no era.
const atMs = (ms) => new Date(Date.parse('2026-12-26T12:00:00.000Z') + ms).toISOString();
assert.deepEqual(stagesFromSummary({ results: [
    { suite: 'nuevas', id: 'c', status: 'timeout', startedAt: atMs(5), durationMs: 10 },
    { suite: 'focused', id: 'a', status: 'passed', startedAt: atMs(0), durationMs: 20 },
    { suite: 'focused', id: 'b', status: 'passed', startedAt: atMs(30), durationMs: 5 },
    { suite: 'installer', id: 'installer', status: 'failed', durationMs: 0 },
] }), [
    { stage: 'focused', code: 0, durationMs: 25, startedAt: atMs(0), endedAt: atMs(35), bars: [
        { startedAt: atMs(0), durationMs: 20, failed: false }, { startedAt: atMs(30), durationMs: 5, failed: false }] },
    { stage: 'nuevas', code: 1, durationMs: 10, startedAt: atMs(5), endedAt: atMs(15), bars: [{ startedAt: atMs(5), durationMs: 10, failed: true }] },
], 'sin hora de inicio no se inventa ninguna');
assert.deepEqual(stagesFromSummary(null), []);
const greenSuite = { counts: { passed: 1, failed: 0, skipped: 0 } };
const redSuite = { counts: { passed: 1, failed: 1, skipped: 0 } };
assert.equal(isGreen({ suites: [greenSuite], buildStages: [] }), true);
assert.equal(isGreen({ suites: [greenSuite, redSuite], buildStages: [] }), false);
assert.equal(isGreen({ suites: [], buildStages: [] }), false, 'sin pruebas no hay verde');
assert.equal(isGreen({ suites: [greenSuite], buildStages: [{ stage: 'veredicto', code: 1 }] }), false);
assert.equal(isGreen({ suites: [greenSuite], buildStages: [{ stage: 'veredicto', code: 1 }, { stage: 'veredicto', code: 0 }] }), true, 'cuenta el último veredicto');
const later = splitCombinedSummary({ results: [{ suite: 'intermitentes', id: 'm-3', title: 'M (3/3)', status: 'passed', durationMs: 6 }] }).get('intermitentes');
const merged = mergeSuiteSummary(split.get('intermitentes'), later, 'repeticion');
assert.equal(merged.status, 'passed');
assert.deepEqual(merged.counts, { passed: 2, failed: 0, skipped: 0 });
const redone = merged.results.find((result) => result.id === 'm-3');
assert.equal(redone.laterRun, 'repeticion');
assert.equal(redone.repeated, true);
assert.equal(redone.sameBinary, false, 'sin la huella del ejecutable no se afirma que sea el mismo');
const hashed = (summary, binarySha256) => ({ ...summary, binarySha256 });
assert.equal(mergeSuiteSummary(hashed(split.get('intermitentes'), 'aa'), hashed(later, 'aa'), 'x').results[1].sameBinary, true);
assert.throws(() => mergeSuiteSummary(hashed(split.get('intermitentes'), 'aa'), hashed(later, 'bb'), 'x'), /otro ejecutable/u);
assert.equal(splitCombinedSummary({ ...combined, binarySha256: 'aa' }).get('intermitentes').binarySha256, 'aa');
// 28-12: qué pruebas se repitieron y por qué, en una frase.
const repeatedSuites = [{ scenarios: [
    { id: 'video', title: 'Vídeo', status: 'passed', repeated: true, sameBinary: true },
    { id: 'compilar-portable', title: 'Portable', status: 'passed', repeated: true, sameBinary: true },
    { id: 'otra', title: 'Otra', status: 'passed' },
] }];
assert.deepEqual(repeatedTests(repeatedSuites, parseArgs(['--label', 'x', '--repeat-reason', 'test', '--repeat-reason', 'compilar-portable=manual']).repeatReasons), {
    tests: [{ title: 'Vídeo', reason: 'test' }, { title: 'Portable', reason: 'manual' }], sameBinary: true, passed: true,
});
assert.equal(repeatedTests([{ scenarios: [{ id: 'otra', status: 'passed' }] }]), null);
assert.throws(() => parseArgs(['--label', 'x', '--repeat-reason', 'porque sí']), /test o manual/u);
assert.equal(mergeSuiteSummary(undefined, later, 'x'), later);

// 26-12: una pasada en verde que relanzó un REPL, perdió una captura o dejó
// avisos en el registro lo dice; lo que solo cuenta cómo fue, no.
assert.deepEqual(scenarioIncidents([
    { type: 'screenshot', label: 'arranque' },
    { type: 'environment-probe-relaunch', id: 'lang:php', reason: 'external-repl-crash', exitCode: -1073740940 },
    { type: 'log-warnings', messages: { 'Un gestor de paquetes no respondió al inventario': 14 } },
    { type: 'screenshot-error', label: 'ajustes' },
]), [
    'lang:php se cerró solo y se relanzó (external-repl-crash, código -1073740940)',
    'en el registro: Un gestor de paquetes no respondió al inventario (14)',
    'captura perdida: ajustes',
]);
assert.deepEqual(scenarioIncidents(undefined), []);
const samePath = (path) => path ?? null;
assert.equal(scenarioReportPath({ reportPath: 'a.json', scenario: 'full' }, samePath), 'a.json');
assert.equal(scenarioReportPath({ id: 'installer', scenario: { id: 'installed-full', reportPath: 'b.json' } }, samePath), 'b.json', 'el recorrido sobre lo instalado también sale');
assert.equal(scenarioReportPath({ id: 'x', scenario: 'full' }, samePath), null);
assert.deepEqual(scenarioCaptures({ pages: [{ label: 'instalador-01' }] }, { captures: [{ label: 'recorrido' }] }).map(({ label }) => label),
    ['recorrido', 'instalador-01'], 'las páginas del instalador van al informe junto a las del recorrido');
assert.deepEqual(scenarioCaptures({}, null), []);
const validationRoot = mkdtempSync(join(tmpdir(), 'wt-report-validation-'));
try {
    writeFileSync(join(validationRoot, 'summary.json'), JSON.stringify(combined));
    const { found, files } = validationSummaries(validationRoot, (path) => {
        try { return JSON.parse(readFileSync(path, 'utf8')); } catch { return null; }
    });
    assert.deepEqual([...found.keys()], ['focused', 'intermitentes']);
    assert.ok(files.some((file) => file.target.endsWith('-summary.json')));
} finally {
    rmSync(validationRoot, { recursive: true, force: true });
}

// 28-12: las cifras. Lo que dejó escrito la batería, sin contarla dos veces ni
// dar por pasada la que se salta, y sin rutas del equipo.
const battery = (passed) => [
    '', '> app@1.0.0 check', '> node scripts/package-scripts.mjs run check:a && svelte-check --x && node scripts/run-rust-tool.mjs cargo clippy --y && node scripts/run-rust-tool.mjs cargo test', '',
    '', '> app@1.0.0 check:docs', '> node scripts/a.mjs', '', 'primera línea', 'Documentación verificada: 9.', 'Comprobaciones: 9', '',
    '', '> app@1.0.0 test:firma', '> node scripts/b.mjs', '', 'SKIP: una parte.', 'Firma verificada.', '1798480128933 COMPLETED 1 FILES', 'Copiado en C:\\Users\\x\\y', '', 'Otra línea.', 'Comprobaciones: 4', '',
    '', '> app@1.0.0 test:bash', '> bash x.sh', '', 'SKIP: solo en Linux.', 'Comprobaciones: 2', '',
    '', '> app@1.0.0 test:sin-cuenta', '> node scripts/c.mjs', '', 'Bien.', '',
    '', '> app@1.0.0 test:rust', '> cargo test', '', 'Running unittests x', '', 'running 3 tests', 'test a ... ok', '', 'test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured', '',
    `test result: ok. ${passed} passed; 0 failed; 2 ignored; 0 measured`,
];
const checksOf = parseCheckLog([
    ...battery(5), '==> Compilando', ...battery(40), '==> Ensayando GitHub', '| Trabajo | Paso | Resultado | Tiempo |', '| --- | --- | --- | --- |',
    '| Rust | Clippy | bien | 1 s |', '| Rust | Pruebas | FALLO | 1 s |', '    Resumen de herramientas: 7/8 disponibles.', 'Resumen de paquetes: 2/2 se abren recién descargados.', '> app@1.0.0 check:docs', '> otra vez, al compilar',
].join('\r\n'));
assert.deepEqual(checksOf.scripts, [
    { name: 'check:docs', skipped: false, said: 'Documentación verificada: 9.', checks: 9 },
    { name: 'test:firma', skipped: false, said: 'Firma verificada.', checks: 4 },
    { name: 'test:bash', skipped: true, said: 'SKIP: solo en Linux.', checks: 2 },
    { name: 'test:sin-cuenta', skipped: false, said: 'Bien.', checks: 1 },
    { name: 'test:rust', skipped: false, said: '3 pruebas de Rust', checks: 0 },
], 'cada script con su cuenta; el que no la lleva es una y las de Rust van aparte');
assert.deepEqual(checksOf.rust, { passed: 43, failed: 0, ignored: 2 }, 'cuenta la última batería, una sola vez');
assert.deepEqual(checksOf.tools, ['svelte-check', 'cargo clippy', 'cargo test']);
assert.deepEqual([checksOf.github, checksOf.programs, checksOf.packages], [{ passed: 1, total: 2 }, { passed: 7, total: 8 }, { passed: 2, total: 2 }]);
assert.equal(parseCheckLog('nada'), null);
assert.deepEqual(scenarioChecks({ events: [{ passed: true }, { passed: false }, { type: 'x' }] }), { passed: 1, failed: 1 });
assert.deepEqual(scenarioChecks(null), { passed: 0, failed: 0 });
const figures = reportFigures({ checks: checksOf, suites: [
    { name: 'focused', scenarios: [{ id: 'a', status: 'passed', checks: { passed: 4 }, captureCount: 2, durationMs: 10 }, { id: 'b', status: 'timeout', durationMs: 5 }] },
    { name: 'intermitentes', scenarios: [1, 2, 3].map((run) => ({ id: `a-${run}`, scenario: 'a', status: run === 3 ? 'skipped' : 'passed', video: { durationMs: 7 } })) },
] });
assert.deepEqual(figures.total, { suites: 2, tests: 2, runs: 5, passed: 3, failed: 1, skipped: 1, checks: 6, captures: 2, videoMs: 21, durationMs: 15 },
    'una prueba en dos suites es una prueba y varias pasadas');
assert.equal(figures.suites[1].tests, 1);
assert.deepEqual(figures.kinds.map(({ type, passed, failed, skipped }) => [type, passed, failed, skipped]), [
    ['Rust (cargo test)', 43, 0, 2], ['E2E', 6, 1, 1], ['Programas reales', 7, 0, 1], ['Paquetes descargados', 2, 0, 0], ['Interfaz y herramientas', 5, 0, 1],
    ['Comprobaciones del proyecto', 9, 0, 0], ['Suite GitHub', 1, 1, 0], ['Análisis del código', 2, 0, 0],
]);
assert.deepEqual(figures.all, { passed: 75, failed: 2, skipped: 5 }, 'el total es la suma de los tipos');
assert.deepEqual([figures.notRun, figures.overview.map(({ type, ...counts }) => Object.values(counts))], [[], [[1, 1, 0, 2], [1, 1, 0, 2], [75, 2, 5, 82]]], 'pasadas, con fallo, sin pasar y total');
{
    // Con el catálogo de verdad: solo faltan las que no se pasan, y cada una dice por qué.
    const released = VALIDATION_LEVELS.release.map((name) => ({ name, scenarios: (SUITES[name].scenarios ?? []).map(({ id }) => ({ id, status: 'passed' })) }));
    const compiled = { name: 'compilar', scenarios: [{ id: 'compilar-desempaquetado', scenario: 'full', status: 'passed' }] };
    const { notRun, overview } = reportFigures({ checks: null, suites: [compiled, ...released] }, SUITES);
    assert.ok(!notRun.some((suite) => suite.name === 'full'), 'el recorrido completo ya va dentro de compilar');
    assert.deepEqual(overview[0], { type: 'Suites E2E', passed: released.length + 1, failed: 0, left: notRun.length, total: Object.keys(SUITES).length }, 'no falta ninguna del catálogo');
    for (const suite of notRun) assert.equal(suite.why, SUITES[suite.name].skipReason, `${suite.name} no dice por qué no se pasa (skipReason)`);
    assert.ok(notRun.every((suite) => suite.why && suite.what && suite.trips > 0));
}
{
    const { assert: counted, count } = countingAssert();
    const twice = (value) => counted.equal(value, value);
    for (const value of [1, 2, 3]) counted(value);
    assert.equal(count(), 1, 'un bucle es una comprobación');
    twice(1);
    twice(2);
    counted.throws(() => counted.ok(false));
    assert.equal(count(), 5, 'la misma ayuda desde dos sitios son dos, y las de dentro también');
    assert.throws(() => counted(false), counted.AssertionError, 'sigue fallando como el de verdad');
}
assert.deepEqual(reportFigures({ suites: [], checks: null }).kinds, [], 'sin registro no se inventa ninguna');

// 25-12: el informe cuenta hechos del código, no cómo se llegó a ellos: ni
// personas, ni fechas sueltas, ni números de build propios, ni el equipo de
// pruebas. Lo que sí es un hecho (una build de Windows, una versión, un hash,
// una fecha completa) pasa.
for (const text of [
    'activar Hyper-V dejó esta VM medio rota', 'se quitó (20-12)', 'desde el 22-11 sale sola', 'el fallo de las builds 56 y 58',
    'Romen, 22-11: lo que pidió', 'el caso de Christian',
]) assert.equal(personalRemarks(text).length, 1, text);
for (const text of [
    'Windows 11 22H2 (build 22621) o posterior', '2026-12-23T16:25:51', '1.0.0-20261223-135854', 'de 640 a 1024 px', 'Christianlg97',
    'la plataforma de máquina virtual activada', '5120 a 4096', 'las 24-48 h siguientes',
]) assert.deepEqual(personalRemarks(text), [], text);
assert.deepEqual(personalRemarks({ a: ['bien', { b: 'mal (01-12)' }] }).map((item) => [item.path, item.what]), [['a[1].b', 'una fecha']]);
assert.equal(reportRemarks({}, {
    diagrams: { items: [{ page: 'P', section: 'S', intro: 'probado el 11-12', svg: '20-12' }] },
    suites: [{ scenarios: [{ title: 'una (12-12)', admin: { excluded: [{ reason: 'esta VM no' }] } }] }],
}).length, 3, 'mira la presentación de los diagramas, los nombres de las pruebas y sus motivos, y nada más');
// Y lo que hoy sacaría la guía, el catálogo de pruebas y los diagramas.
{
    const repo = resolve(dirname(fileURLToPath(import.meta.url)), '..');
    const template = collectTemplate(repo, {
        version: '1.0.0', platform: 'windows-x64', catalog: SUITES,
        suites: Object.entries(SUITES).map(([name, suite]) => ({ name, scenarios: suite.scenarios ?? [] })),
    });
    const items = collectDiagrams(repo).map(({ file, line }) => diagramContext(`${file}:${line}`));
    assert.ok(items.length > 20, 'encuentra los diagramas de la documentación');
    const smoke = readFileSync(join(repo, 'tests', 'e2e', 'smoke.mjs'), 'utf8');
    const reasons = smoke.slice(smoke.indexOf('const excludedReason = '), smoke.indexOf('const unclassified'));
    const excluded = [...reasons.matchAll(/return '([^']+)'/gu)].map((match) => ({ reason: match[1] }));
    assert.ok(excluded.length > 3, 'encuentra los motivos de lo que no se pulsa');
    // De lo guardado, lo que se escribe a mano; el resto sale de las fuentes.
    const saved = readSavedContent(join(repo, 'documentacion', 'versiones', '1.0.0.json')) ?? {};
    const written = editableFields(saved).map(({ label, value }) => ({ label, value }));
    assert.ok(written.length > 50, 'encuentra lo escrito a mano');
    assert.deepEqual(
        reportRemarks({ template, written }, { diagrams: { items }, suites: [{ scenarios: [{ title: '', admin: { excluded } }] }] }),
        [],
        'el informe solo cuenta hechos del código',
    );
}

// La tabla de archivos enseña lo que se publica, no la marca de «en curso» que
// aún está cuando se escribe el informe.
assert.deepEqual(
    ['NO-PUBLICAR.txt', 'SHA256SUMS.txt', 'SHA256SUMS.txt.sig', 'WTerminal-1.0.0-informe-windows-x64.zip', 'WTerminal-1.0.0-x64-setup.exe'].filter(listedInReport),
    ['SHA256SUMS.txt', 'SHA256SUMS.txt.sig', 'WTerminal-1.0.0-x64-setup.exe'],
);

// El informe a release/ (26-12, lo hace sola una build firmada y en verde): va
// en SHA256SUMS con lo que ya había y, si no se puede firmar o le falta algo,
// la release se queda exactamente como estaba.
{
    const root = mkdtempSync(join(tmpdir(), 'wterminal-informe-release-'));
    try {
        const [out, release, keys] = ['informe', 'release', 'claves'].map((name) => join(root, name));
        for (const dir of [out, release, keys]) mkdirSync(dir);
        const names = { zip: 'WTerminal-1.0.0-informe-windows-x64.zip', page: 'Informe.html', folder: 'Adjuntos' };
        writeFileSync(join(out, names.zip), 'informe');
        writeFileSync(join(release, 'WTerminal-1.0.0-x64-setup.exe'), 'instalador');
        for (const suffix of ['', '.sig', '.sshsig']) writeFileSync(join(release, `SHA256SUMS.txt${suffix}`), 'lo de antes');
        const snapshot = () => readdirSync(release).sort().map((name) => [name, readFileSync(join(release, name), 'utf8')]);
        const before = snapshot();
        const ready = { pending: [], remarks: [] };
        assert.throws(() => copyToRelease(out, names, { pending: ['summary'], remarks: [] }, keys, release), /1 campos por rellenar/u);
        assert.throws(() => copyToRelease(out, names, { pending: [], remarks: [{}] }, keys, release), /no son hechos del código/u);
        assert.throws(() => copyToRelease(out, names, ready, keys, release), /se queda como estaba/u, 'sin claves no se firma');
        assert.deepEqual(snapshot(), before, 'un fallo no toca la release');
        assert.ok(!existsSync(join(out, '.firma')), 'no queda la firma a medias');

        const { privateKey, publicKey } = generateKeyPairSync('ed25519');
        writeFileSync(join(keys, 'release-signing-private.pem'), privateKey.export({ type: 'pkcs8', format: 'pem' }));
        writeFileSync(join(keys, 'release-signing-public.hex'), publicKey.export({ type: 'spki', format: 'der' }).subarray(-32).toString('hex'));
        execFileSync(await resolveSshKeygen(), ['-q', '-t', 'ed25519', '-N', '', '-f', join(keys, 'lterminal-release-signing')], { stdio: 'ignore', windowsHide: true });
        // Dos veces: rehacer el informe sustituye al que ya estaba, sin repetirlo.
        for (const contents of ['informe', 'informe rehecho']) {
            writeFileSync(join(out, names.zip), contents);
            copyToRelease(out, names, ready, keys, release);
            const lines = readFileSync(join(release, 'SHA256SUMS.txt'), 'utf8').trim().split('\n').filter((line) => !isManifestComment(line)).sort();
            const sum = (text, name) => `${createHash('sha256').update(text).digest('hex')}  ${name}`;
            assert.deepEqual(lines, [sum('instalador', 'WTerminal-1.0.0-x64-setup.exe'), sum(contents, names.zip)].sort());
            assert.equal(readFileSync(join(release, names.zip), 'utf8'), contents);
            for (const suffix of ['.sig', '.sshsig']) assert.notEqual(readFileSync(join(release, `SHA256SUMS.txt${suffix}`), 'utf8'), 'lo de antes');
        }
        assert.ok(!existsSync(join(out, '.firma')));
    } finally {
        rmSync(root, { recursive: true, force: true });
    }
}

// Velocidad: la mediana y el 95 % de lo que apunta la aplicación; una línea
// cortada o una medida que no se enseña no cuentan.
{
    const line = (metric, durationMs, panel) => `[x] [INFO] Métrica de rendimiento frontend ${JSON.stringify({ details: { panel }, durationMs, metric })}`;
    const log = [...Array.from({ length: 20 }, (_, index) => line('panel.load', (index + 1) * 10, 'settings')), line('ipc.otra', 9), line('panel.load', 5, 'settings').slice(0, -4)].join('\n');
    assert.deepEqual(appSpeed([log, line('app.ready-for-input', 200)]), [
        { what: 'Abrir la ventana', until: 'desde que carga la interfaz hasta poder escribir', count: 1, medianMs: 200, p95Ms: 200 },
        { what: 'Ajustes', until: 'con todo cargado', count: 20, medianMs: 100, p95Ms: 190 },
    ]);
    assert.deepEqual(appSpeed([]), []);
}

// Capturas a la vista: cada función y cada pestaña de Ajustes lleva alguna, y
// todas son de una prueba que pasa la release.
{
    const written = JSON.parse(readFileSync(new URL('../documentacion/versiones/1.0.0.json', import.meta.url), 'utf8'));
    const ran = new Set(['compilar-desempaquetado', 'installer', ...VALIDATION_LEVELS.release.flatMap((name) => (SUITES[name].scenarios ?? []).map(({ id }) => id))]);
    for (const [section, items] of [['functions', written.functions], ['settings', written.settings.tabs]]) {
        assert.deepEqual(Object.keys(REPORT_CAPTURES[section]).sort(), items.map(({ id }) => id).sort(), `cada apartado de ${section} con sus capturas`);
        for (const [id, list] of Object.entries(REPORT_CAPTURES[section])) {
            assert.ok(list.length > 0, `${id} sin capturas`);
            for (const [where, text] of list) assert.ok(text && ran.has(where.split('/')[0]), `${id}: ${where} no es de una prueba de la release`);
        }
    }
    const suites = [{ scenarios: [{ id: 'uno', folder: 'suites/a/uno', captures: [{ label: 'x', file: '02-x.png', thumb: 't0001' }] }] }];
    assert.deepEqual(reportCaptures(suites, { functions: { f: [['uno/x', 'Se ve'], ['uno/y', 'Ya no'], ['otra/z', 'Sin pasar']] } }), {
        shown: { functions: { f: [{ label: 'Se ve', file: '02-x.png', thumb: 't0001', folder: 'suites/a/uno' }] } }, missing: ['uno/y'],
    }, 'avisa de la que falta, no de la prueba que no se ha pasado');
}

process.stdout.write('Informe de la versión: firma, lo publicado en GitHub, lo que trae leído del código, la plantilla rellenable (con sugerencias y el relleno por preguntas), los nombres por sistema, el zip único (Informe.html y Adjuntos/) y la cobertura de la release, verificados.\n');
