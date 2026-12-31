#!/usr/bin/env node
// Rellenar el informe de la versión sin tocar el JSON a mano (20-12, Romen:
// «que ya sea mediante el script o de alguna forma semiautomática, rellenar
// yo, los datos que faltan»).
//
//   npm run report:fill -- [--version 1.0.0] [--todo] [--apartado <nombre>]...
//        [--desde otro.json [--pisar]] [--lista] [--label <etiqueta>]
//
// - Sin opciones pregunta, uno a uno, cada campo «RELLENAR: …» de
//   `documentacion/versiones/<versión>.json`, con su contexto y la sugerencia
//   que haya sacado la plantilla de la guía. En cada pregunta:
//     Intro (vacío)  lo salta y queda por rellenar;
//     =              acepta la sugerencia;
//     -              «Nada»;
//     <              vuelve al campo anterior;
//     q              guarda lo hecho y sale.
//   En los campos que son listas (los pasos, las notas), cada línea es un
//   elemento y una línea vacía termina.
// - `--todo` pregunta también los ya rellenados (para corregir un informe que
//   ya existe): Intro los deja como están.
// - `--apartado` limita a summary, coverage, news, functions, tabs, tests,
//   notes o next (se puede repetir).
// - `--desde <archivo>` trae lo rellenado de otro JSON de versión (el de la
//   anterior, uno escrito por el usuario o una IA) y casa funciones, pestañas,
//   y suites por id; con `--pisar` sustituye también lo ya
//   rellenado. No pregunta nada.
// - `--lista` solo dice qué falta, por apartado.
// - `--label` rehace la página del informe de esa build al terminar
//   (`build-report.mjs --solo-pagina`).
// Guarda tras cada respuesta, así que cortarlo no pierde nada. Un JSON que no
// se puede leer no se toca.
import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { createInterface } from 'node:readline/promises';
import { fileURLToPath } from 'node:url';
import { writeSource } from './lib/write-source.mjs';
import { answerValue, contentPath, editableFields, importFilled, isPending, pendingFields, setAt } from './report-content.mjs';

const REPO = resolve(dirname(fileURLToPath(import.meta.url)), '..');
export const SECTIONS = ['summary', 'coverage', 'news', 'functions', 'tabs', 'tests', 'notes', 'next'];

export function parseFillArgs(argv) {
    const options = { version: null, all: false, sections: [], from: null, overwrite: false, listOnly: false, label: null, file: null };
    for (let index = 0; index < argv.length; index += 1) {
        const arg = argv[index];
        const value = () => {
            const next = argv[index + 1];
            if (next === undefined || next.startsWith('--')) throw new Error(`Falta el valor de ${arg}`);
            index += 1;
            return next;
        };
        if (arg === '--version') options.version = value();
        else if (arg === '--todo') options.all = true;
        else if (arg === '--apartado') {
            const section = value();
            if (!SECTIONS.includes(section)) throw new Error(`Apartado desconocido: ${section} (son ${SECTIONS.join(', ')})`);
            options.sections.push(section);
        } else if (arg === '--desde') options.from = value();
        else if (arg === '--pisar') options.overwrite = true;
        else if (arg === '--lista') options.listOnly = true;
        else if (arg === '--label') options.label = value();
        else if (arg === '--archivo') options.file = value();
        else throw new Error(`Opción desconocida: ${arg}`);
    }
    if (options.overwrite && !options.from) throw new Error('--pisar va con --desde');
    return options;
}

/** Los campos que tocan esta vez, en orden. */
export function fieldsToAsk(content, { all = false, sections = [] } = {}) {
    return editableFields(content).filter((field) => (all || field.pending) && (!sections.length || sections.includes(field.section)));
}

/** Cuántos faltan por apartado. */
export function pendingBySection(content) {
    const counts = Object.fromEntries(SECTIONS.map((section) => [section, 0]));
    for (const field of editableFields(content)) if (field.pending) counts[field.section] += 1;
    return counts;
}

const shown = (value) => Array.isArray(value) ? value.map((line) => `    · ${line}`).join('\n') : `    ${value}`;

function readContent(file) {
    if (!existsSync(file)) throw new Error(`No existe ${relative(REPO, file)}: haz antes una build (o npm run report:build) para que saque la plantilla.`);
    try {
        return JSON.parse(readFileSync(file, 'utf8').replace(/^\uFEFF/u, ''));
    } catch (error) {
        throw new Error(`${relative(REPO, file)} no es JSON válido (${error.message}). Corrígelo antes: no se toca para no perder nada.`);
    }
}

const save = (file, content) => writeSource(file, `${JSON.stringify(content, null, 2)}\n`);

function currentVersion() {
    return JSON.parse(readFileSync(join(REPO, 'package.json'), 'utf8')).version;
}

async function ask(rl, field, position, total) {
    console.log(`\n[${position}/${total}] ${field.label}`);
    console.log(`  ${field.context}`);
    console.log(field.pending ? `  Ahora: por rellenar (${String(Array.isArray(field.value) ? field.value[0] : field.value).replace(/^RELLENAR:\s*/u, '')})` : `  Ahora:\n${shown(field.value)}`);
    if (field.suggestion) console.log(`  Sugerencia (=):\n    ${field.suggestion}`);
    if (!field.list) return [await rl.question('  > ')];
    console.log('  Una línea por elemento; una vacía termina.');
    const lines = [];
    for (;;) {
        const line = await rl.question(`  ${lines.length + 1}> `);
        if (!line.trim()) break;
        lines.push(line);
        if (lines.length === 1 && ['=', '-', '<', 'q'].includes(line.trim())) break;
    }
    return lines;
}

async function main() {
    const options = parseFillArgs(process.argv.slice(2));
    const version = options.version ?? currentVersion();
    const file = options.file ? resolve(options.file) : contentPath(REPO, version);
    const where = relative(REPO, file).replace(/\\/gu, '/');
    const content = readContent(file);

    if (options.from) {
        const other = readContent(resolve(options.from));
        const changed = importFilled(content, other, { overwrite: options.overwrite });
        save(file, content);
        console.log(`Traídos ${changed} campos de ${options.from} a ${where}.`);
    }

    const counts = pendingBySection(content);
    const left = pendingFields(content).length;
    console.log(`${where}: ${left ? `${left} campos por rellenar` : 'completo'}.`);
    for (const [section, count] of Object.entries(counts)) if (count) console.log(`  ${section}: ${count}`);
    if (options.listOnly || options.from) return rebuild(options);

    const fields = fieldsToAsk(content, options);
    if (!fields.length) {
        console.log('No hay nada que preguntar con estas opciones.');
        return rebuild(options);
    }
    if (!process.stdin.isTTY) throw new Error('Para preguntar hace falta una terminal interactiva (o usa --desde / --lista).');
    console.log('Intro: saltar · =: la sugerencia · -: «Nada» · <: el anterior · q: guardar y salir');
    const rl = createInterface({ input: process.stdin, output: process.stdout });
    let filled = 0;
    try {
        for (let index = 0; index < fields.length;) {
            const field = fields[index];
            // El valor puede haber cambiado si se volvió atrás.
            let value = content;
            for (const key of field.path) value = value?.[key];
            field.value = value;
            field.pending = Array.isArray(value) ? value.some(isPending) : isPending(value);
            const answer = await ask(rl, field, index + 1, fields.length);
            const first = answer[0]?.trim();
            if (first === 'q') break;
            if (first === '<') { index = Math.max(0, index - 1); continue; }
            const next = answerValue(field, answer);
            if (next !== undefined) {
                setAt(content, field.path, next);
                save(file, content);
                filled += 1;
            }
            index += 1;
        }
    } finally {
        rl.close();
    }
    console.log(`\nGuardado ${where}: ${filled} campos cambiados, ${pendingFields(content).length} por rellenar.`);
    return rebuild(options);
}

function rebuild(options) {
    if (!options.label) {
        console.log('Para ver el informe con lo rellenado: npm run report:build -- --label <etiqueta> --solo-pagina');
        return;
    }
    const result = spawnSync(process.execPath, [join(REPO, 'scripts', 'build-report.mjs'), '--label', options.label, '--solo-pagina'], { stdio: 'inherit', windowsHide: true });
    if (result.status !== 0) process.exitCode = result.status ?? 1;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
    main().catch((error) => {
        console.error(error.message);
        process.exit(1);
    });
}
