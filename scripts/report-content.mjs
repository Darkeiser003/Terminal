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
// Lo que solo puede contar una persona (para qué sirve, los pasos, qué
// garantiza cada suite, el resumen, las notas) queda como «RELLENAR: …».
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

/** Lo que se sabe solo, sin nada rellenado. */
export function collectTemplate(repo, { version, platform, suites = [] }) {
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
        scenarios: [...new Set(suite.scenarios.map((s) => (s.title ?? s.id).replace(/\s*\(\d+\/\d+\)$/u, '')))],
        guarantees: pending('qué garantiza esta suite cuando sale en verde'),
        how: pending('cómo lo comprueba: qué hace, sobre qué build y en qué equipo'),
    }));
    return {
        version,
        first: /^1\.0\.0(?:$|-)/u.test(version),
        platform,
        summary: pending('qué es esta versión y qué trae, en un párrafo'),
        coverage: pending('qué cubre este informe y qué no (por ejemplo, Linux va en su propio informe)'),
        functions,
        settings: { tabs, all },
        tests,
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

/** Dónde vive el contenido rellenado de una versión. */
export const contentPath = (repo, version) => join(repo, 'documentacion', 'versiones', `${version}.json`);
