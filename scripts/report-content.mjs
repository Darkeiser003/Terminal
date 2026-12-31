// Contenido explicado del informe de la versión: la plantilla que se rellena a
// mano (14-12, Romen: «que genere automáticamente la plantilla, los datos que
// pueda recopilar, y deje listo para que tú, o yo, podamos rellenarlo»).
//
// Lo que se puede saber solo sale de la guía de uso y de la build:
// - Funciones: cada página de `documentacion/uso/README.md` (salvo glosario,
//   comparativa, empezar y problemas conocidos), con su resumen y las páginas
//   que incluye;
// - Ajustes: las pestañas de `configuracion/las-pestanas-de-ajustes.md` y la
//   tabla de todos los ajustes con su tipo y su valor de fábrica;
// - Pruebas: cada suite que ha corrido, con sus escenarios.
// - Ajustes nuevos: los de la tabla que no estaban en lo guardado antes
//   (20-12), para que «Nuevas» no tenga que buscarlos a mano;
// - Suites: su título y su descripción del catálogo (`tests/e2e/suites.mjs`);
// - Integración con Windows: lo que dan las pruebas en el Explorador de verdad
//   (`scripts/test-windows-shell.mjs`).
// Lo que solo puede contar una persona (para qué sirve, los pasos, qué
// garantiza cada suite, el resumen, las notas) queda como «RELLENAR: …», con una sugerencia sacada de
// la guía cuando la hay. Se rellena a mano o con `npm run report:fill`
// (`scripts/report-fill.mjs`, 20-12), que pregunta campo a campo.
//
// El contenido rellenado vive en `documentacion/versiones/<versión>.json`: cada
// build vuelve a sacar lo automático, conserva lo ya rellenado (por id), añade
// lo nuevo por rellenar y quita lo que ya no existe. La build avisa de lo que
// falte y la release no sale con campos sin rellenar.
import { existsSync, readFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';

/** Marca de un campo por rellenar; detrás va qué hay que poner. */
export const PENDING = 'RELLENAR';
const pending = (what) => `${PENDING}: ${what}`;
export const isPending = (value) => typeof value === 'string' && value.trimStart().startsWith(PENDING);

/** Páginas de la guía que no son funciones. */
const NOT_FUNCTIONS = new Set(['glosario.md', 'comparativa.md', 'empezar.md', 'problemas-conocidos/README.md']);

const read = (path) => existsSync(path) ? readFileSync(path, 'utf8').replace(/^﻿/u, '') : '';

/** Quita el Markdown que no se ve en una frase: enlaces, negritas, código. */
export function plain(text) {
    return String(text ?? '')
        .replace(/\[([^\]]+)\]\([^)]*\)/gu, '$1')
        .replace(/\*\*([^*]+)\*\*/gu, '$1')
        .replace(/\\\|/gu, '|')
        .replace(/\s+/gu, ' ')
        .trim();
}

/** Un resumen de la tabla de contenido sirve si dice algo por sí solo: no si
 *  está vacío, acaba en «:» o empieza por una cita con fecha («Romen, 22-11:»). */
function usefulSummary(text) {
    const value = plain(text);
    if (!value || /:\s*$/u.test(value) || /^[A-ZÁÉÍÓÚ][a-záéíóú]+, \d\d-\d\d/u.test(value)) return '';
    return value;
}

/** Las filas de la tabla «Contenido» de un README: el enlace de la primera
 *  columna (título y ruta) y el resumen de la segunda. */
export function contentsTable(markdown) {
    const rows = [];
    for (const line of markdown.split(/\r?\n/u)) {
        const match = /^\|\s*\[([^\]]+)\]\(([^)]+)\)\s*\|\s*(.*?)\s*\|\s*$/u.exec(line);
        if (match) rows.push({ title: plain(match[1]), path: match[2], summary: usefulSummary(match[3]) });
    }
    return rows;
}

/** Tabla de Markdown cualquiera → filas de celdas (sin cabecera ni separador). */
export function tableRows(markdown) {
    const lines = markdown.split(/\r?\n/u).filter((line) => line.startsWith('|'));
    return lines.slice(2).map((line) => line.slice(1, -1).split(/(?<!\\)\|/u).map((cell) => cell.trim()));
}

/** El primer párrafo de texto de una página de la guía (sin título, migas,
 *  citas ni tablas), como sugerencia de «para qué sirve». */
export function firstParagraph(markdown) {
    const blocks = String(markdown ?? '').split(/\r?\n\s*\r?\n/u).map((block) => block.trim());
    for (const block of blocks) {
        if (!block || /^(#|>|\||```|-|\*|\d+\.|\[WTerminal\]|<)/u.test(block)) continue;
        const text = plain(block.replace(/`/gu, ''));
        if (text.length >= 40) return text.length > 400 ? `${text.slice(0, 397).trimEnd()}…` : text;
    }
    return '';
}

/** Lo que se sabe solo, sin nada rellenado. `catalog` son las suites del
 *  catálogo (`SUITES` de `tests/e2e/suites.mjs`), para su descripción;
 *  `windows` lo que dan las pruebas en el Explorador, si se han pasado. */
export function collectTemplate(repo, { version, platform, suites = [], catalog = {}, windows = null }) {
    const uso = join(repo, 'documentacion', 'uso');
    const functions = contentsTable(read(join(uso, 'README.md')))
        .filter((row) => !NOT_FUNCTIONS.has(row.path))
        .map((row) => {
            const doc = join(uso, row.path);
            const includes = row.path.endsWith('README.md')
                ? contentsTable(read(doc)).map((sub) => ({
                    title: sub.title,
                    summary: sub.summary,
                    doc: relative(repo, join(dirname(doc), sub.path)).replace(/\\/gu, '/'),
                }))
                : [];
            return {
                id: row.path.replace(/\/README\.md$|\.md$/u, ''),
                title: row.title,
                doc: relative(repo, doc).replace(/\\/gu, '/'),
                what: row.summary,
                includes,
                suggestion: firstParagraph(read(doc)),
                purpose: pending('para qué sirve, en una o dos frases, para quien no la conoce'),
                steps: [pending('cómo se usa: los pasos, uno por línea')],
            };
        });
    const tabsDoc = read(join(uso, 'configuracion', 'las-pestanas-de-ajustes.md'));
    const tabs = tableRows(tabsDoc.slice(tabsDoc.indexOf('| Pestaña')))
        .filter((cells) => cells.length >= 2 && cells[0])
        .map(([name, has]) => {
            const title = plain(name).replace(/\s*\(.*\)$/u, '');
            return {
                id: title.toLowerCase().normalize('NFD').replace(/\p{M}/gu, ''),
                title,
                has: plain(has).replace(/\s*\(apartado \d+\)/u, ''),
                explanation: pending('qué se configura en esta pestaña y para qué'),
                steps: [pending('un ejemplo de uso: los pasos, uno por línea')],
            };
        });
    const allDoc = read(join(uso, 'configuracion', 'todos-los-ajustes-con-su-tipo-y-su-valor-de-fabrica.md'));
    const all = tableRows(allDoc.slice(allDoc.indexOf('| Clave')))
        .filter((cells) => cells.length >= 3 && /^`[A-Za-z]/u.test(cells[0]))
        .map(([key, type, value]) => ({ key: plain(key).replace(/`/gu, ''), type: plain(type).replace(/`/gu, ''), default: plain(value).replace(/`/gu, '') }));
    const tests = suites.map((suite) => ({
        id: suite.name,
        title: catalog[suite.name]?.title ?? suite.name,
        description: catalog[suite.name]?.description ?? '',
        scenarios: [...new Set(suite.scenarios.map((s) => (s.title ?? s.id).replace(/\s*\(\d+\/\d+\)$/u, '')))],
        guarantees: pending('qué garantiza esta suite cuando sale en verde'),
        how: pending('cómo lo comprueba: qué hace, sobre qué build y en qué equipo'),
    }));
    const windowsAudit = windows ? {
        generatedAt: windows.generatedAt ?? null,
        passed: windows.passed ?? 0,
        failed: windows.failed ?? 0,
        checks: (windows.checks ?? []).map((check) => ({ ok: check.status !== 'fail', text: check.description })),
        failures: (windows.checks ?? []).filter((check) => check.status === 'fail').map((check) => `${check.description}${check.detail ? ` — ${check.detail}` : ''}`),
    } : null;
    return {
        version,
        first: /^1\.0\.0(?:$|-)/u.test(version),
        platform,
        summary: pending('qué es esta versión y qué trae, en un párrafo'),
        coverage: pending('qué cubre este informe y qué no (por ejemplo, Linux va en su propio informe)'),
        functions,
        settings: { tabs, all },
        tests,
        windowsAudit,
        // La 1.0.0 es la primera: todo es «Funciones». Desde la siguiente,
        // «Nuevas» cuenta lo que cambia respecto a la anterior.
        news: /^1\.0\.0(?:$|-)/u.test(version) ? [] : [{ title: pending('una novedad'), explanation: pending('qué es, para qué sirve y cómo se usa') }],
        notes: [pending('notas del autor: lo que conviene saber de esta versión (o «Nada»)')],
        next: [pending('lo siguiente: qué viene después (o «Nada»)')],
    };
}

const FILLED_FIELDS = {
    functions: ['purpose', 'steps'],
    tabs: ['explanation', 'steps'],
    tests: ['guarantees', 'how'],
};

/** La plantilla nueva con lo ya rellenado encima (por id). Devuelve también
 *  lo que se ha quitado porque ya no existe. */
export function mergeContent(template, saved) {
    const merged = structuredClone(template);
    const removed = [];
    if (!saved || typeof saved !== 'object') return { content: merged, removed };
    for (const field of ['summary', 'coverage', 'notes', 'next', 'news']) {
        if (saved[field] !== undefined) merged[field] = saved[field];
    }
    const overlay = (target, previous, fields, where) => {
        const byId = new Map((previous ?? []).map((item) => [item.id, item]));
        for (const item of target) {
            const old = byId.get(item.id);
            if (!old) continue;
            for (const field of fields) if (old[field] !== undefined) item[field] = old[field];
            byId.delete(item.id);
        }
        removed.push(...[...byId.keys()].map((id) => `${where}: ${id}`));
    };
    if (!merged.windowsAudit && saved.windowsAudit) merged.windowsAudit = saved.windowsAudit;
    overlay(merged.functions, saved.functions, FILLED_FIELDS.functions, 'funciones');
    overlay(merged.settings.tabs, saved.settings?.tabs, FILLED_FIELDS.tabs, 'pestañas de Ajustes');
    // Las suites que no han corrido en esta build se conservan: un informe de
    // una build sin las opcionales no debe perder lo escrito de ellas.
    const ran = new Set(merged.tests.map((item) => item.id));
    overlay(merged.tests, saved.tests, FILLED_FIELDS.tests, 'suites');
    removed.splice(0, removed.length, ...removed.filter((item) => !item.startsWith('suites: ')));
    for (const old of saved.tests ?? []) if (!ran.has(old.id)) merged.tests.push({ ...old, notRun: true });
    return { content: merged, removed };
}

/** Rutas de los campos aún por rellenar («functions[3].steps[0]»). */
export function pendingFields(content, path = '') {
    if (isPending(content)) return [path || '(raíz)'];
    if (Array.isArray(content)) return content.flatMap((item, index) => pendingFields(item, `${path}[${index}]`));
    if (content && typeof content === 'object') {
        return Object.entries(content).flatMap(([key, value]) => pendingFields(value, path ? `${path}.${key}` : key));
    }
    return [];
}

// Lo que no es un hecho del código (25-12: el informe cuenta qué hace WTerminal
// y qué se ha comprobado, no cómo se llegó hasta ahí): personas, fechas sueltas
// («20-12»), números de build propios (los de Windows, de cinco cifras, sí son
// un hecho) y el equipo donde se probó.
const REMARKS = [
    [/\b(?:Romen|Christian)\b(?![-\w])/u, 'un nombre'],
    [/(?<![\d-])(?:0[1-9]|[12]\d|3[01])-(?:0[1-9]|1[0-2])(?![\d-])/u, 'una fecha'],
    [/\bbuilds? (?:n\.º )?\d{1,3}(?!\d)/iu, 'un número de build'],
    [/\b(?:esta|la|mi|tu) (?:VM|máquina virtual) (?:de pruebas|de Romen|medio|se)\b|\besta VM\b/iu, 'el equipo de pruebas'],
];

/** Los comentarios personales que quedan en un texto o en todo lo que cuelga
 *  de un objeto: `[{ path, what, text }]`. */
export function personalRemarks(value, path = '') {
    if (typeof value === 'string') {
        const found = REMARKS.find(([pattern]) => pattern.test(value));
        if (!found) return [];
        const at = value.search(found[0]);
        return [{ path, what: found[1], text: value.slice(Math.max(0, at - 50), at + 70).replace(/\s+/gu, ' ').trim() }];
    }
    if (Array.isArray(value)) return value.flatMap((item, index) => personalRemarks(item, `${path}[${index}]`));
    if (value && typeof value === 'object') {
        return Object.entries(value).flatMap(([key, item]) => personalRemarks(item, path ? `${path}.${key}` : key));
    }
    return [];
}

/** Los de un informe entero: lo explicado, la presentación de cada diagrama y
 *  el nombre y los motivos de cada prueba (lo que lee quien lo abre). */
export function reportRemarks(content, data = {}) {
    return [
        ...personalRemarks(content),
        ...personalRemarks((data.diagrams?.items ?? []).map(({ page, section, intro }) => ({ page, section, intro })), 'diagramas'),
        ...personalRemarks((data.suites ?? []).map((suite) => (suite.scenarios ?? []).map((scenario) => ({
            title: scenario.title,
            excluded: (scenario.admin?.excluded ?? []).map((item) => item.reason),
        }))), 'pruebas'),
    ];
}

/** Dónde vive el contenido rellenado de una versión. */
export const contentPath = (repo, version) => join(repo, 'documentacion', 'versiones', `${version}.json`);

/** Cada campo que una persona rellena, con su contexto, en el orden del
 *  informe (20-12, para `report-fill.mjs`). `path` es una lista de claves
 *  e índices; `list` dice si es una lista de líneas. */
export function editableFields(content) {
    const fields = [];
    const add = (section, path, label, context, list = false, suggestion = '') => {
        let value = content;
        for (const key of path) value = value?.[key];
        if (value === undefined) return;
        fields.push({ section, path, label, context, list, suggestion, value, pending: list ? (value ?? []).some(isPending) : isPending(value) });
    };
    add('summary', ['summary'], 'Resumen de la versión', 'Qué es esta versión y qué trae, en un párrafo.');
    add('coverage', ['coverage'], 'Qué cubre el informe', 'Qué cubre este informe y qué no.');
    (content.news ?? []).forEach((item, index) => {
        add('news', ['news', index, 'title'], `Novedad ${index + 1}: título`, 'Una novedad de esta versión.');
        add('news', ['news', index, 'explanation'], `Novedad ${index + 1}: explicación`, 'Qué es, para qué sirve y cómo se usa.');
    });
    (content.functions ?? []).forEach((item, index) => {
        const context = `${item.title} — ${item.what}${item.doc ? ` (${item.doc})` : ''}`;
        add('functions', ['functions', index, 'purpose'], `${item.title}: para qué sirve`, context, false, item.suggestion ?? '');
        add('functions', ['functions', index, 'steps'], `${item.title}: cómo se usa (pasos)`, context, true);
    });
    (content.settings?.tabs ?? []).forEach((item, index) => {
        const context = `Pestaña ${item.title}: ${item.has}`;
        add('tabs', ['settings', 'tabs', index, 'explanation'], `Ajustes › ${item.title}: qué se configura`, context);
        add('tabs', ['settings', 'tabs', index, 'steps'], `Ajustes › ${item.title}: un ejemplo (pasos)`, context, true);
    });
    (content.tests ?? []).forEach((item, index) => {
        const context = `${item.title ?? item.id}${item.description ? `: ${item.description}` : ''}`;
        add('tests', ['tests', index, 'guarantees'], `Suite ${item.id}: qué garantiza`, context);
        add('tests', ['tests', index, 'how'], `Suite ${item.id}: cómo lo comprueba`, context, false, item.description ?? '');
    });
    add('notes', ['notes'], 'Notas del autor', 'Lo que conviene saber de esta versión (o «Nada»).', true);
    add('next', ['next'], 'Lo siguiente', 'Qué viene después (o «Nada»).', true);
    return fields;
}

/** Pone `value` en `path` (devuelve el mismo objeto). */
export function setAt(content, path, value) {
    let target = content;
    for (const key of path.slice(0, -1)) target = target[key];
    target[path.at(-1)] = value;
    return content;
}

/** Lo que dice el usuario en el relleno: vacío, saltar; `=`, la sugerencia;
 *  `-`, «Nada»; si no, el texto. En listas, cada línea es un elemento.
 *  Devuelve `undefined` si no hay que cambiar nada. */
export function answerValue(field, answer) {
    const lines = (Array.isArray(answer) ? answer : [answer]).map((line) => String(line ?? '').trim()).filter(Boolean);
    if (!lines.length) return undefined;
    if (lines.length === 1 && lines[0] === '=') {
        if (!field.suggestion) return undefined;
        return field.list ? [field.suggestion] : field.suggestion;
    }
    if (lines.length === 1 && lines[0] === '-') return field.list ? ['Nada'] : 'Nada';
    return field.list ? lines : lines.join(' ');
}

/** Trae lo rellenado de otro informe (`--from`): por cada campo editable de
 *  `content`, el valor de `other` en el mismo sitio, si está rellenado. Sin
 *  `overwrite`, solo donde `content` sigue por rellenar. Las funciones, las
 *  pestañas, las suites y las comprobaciones se casan por id, no por posición.
 *  Devuelve cuántos campos cambió. */
export function importFilled(content, other, { overwrite = false } = {}) {
    if (!other || typeof other !== 'object') return 0;
    const byId = (list) => new Map((list ?? []).map((item) => [item.id, item]));
    const sources = {
        functions: byId(other.functions),
        tabs: byId(other.settings?.tabs),
        tests: byId(other.tests),
    };
    const lookup = (field) => {
        const [first, second, third, fourth] = field.path;
        if (first === 'functions') return sources.functions.get(content.functions[second]?.id)?.[third];
        if (first === 'settings') return sources.tabs.get(content.settings.tabs[third]?.id)?.[fourth];
        if (first === 'tests') return sources.tests.get(content.tests[second]?.id)?.[third];
        let value = other;
        for (const key of field.path) value = value?.[key];
        return value;
    };
    let changed = 0;
    for (const field of editableFields(content)) {
        if (!overwrite && !field.pending) continue;
        const value = lookup(field);
        const filled = Array.isArray(value) ? value.length && !value.some(isPending) : typeof value === 'string' && value.trim() && !isPending(value);
        if (!filled) continue;
        if (JSON.stringify(value) === JSON.stringify(field.value)) continue;
        setAt(content, field.path, structuredClone(value));
        changed += 1;
    }
    return changed;
}
