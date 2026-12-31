#!/usr/bin/env node
// La referencia del código, generada del propio código: una página por archivo
// de src/, src-tauri/src/, scripts/, tests/, windows/, linux/ y build-tools/,
// con lo que es (el mapa del código y el comentario del módulo), sus funciones
// públicas y lo que explican, sus comandos IPC y quién los llama desde la
// ventana, los eventos que emite o escucha, los ajustes que lee, qué usa y
// quién lo usa, y los comportamientos que garantizan sus pruebas.
//
//   npm run docs:reference          regenera documentacion/referencia/codigo
//   npm run check:docs-reference    falla si lo generado no coincide (en check)
//
// Es determinista (sin fechas ni rutas absolutas): la comprobación vuelve a
// generar en memoria y compara.
import fs from 'node:fs';
import path from 'node:path';
import { reportChecks } from './lib/check-count.mjs';

const args = process.argv.slice(2);
const option = (name, fallback) => {
    const at = args.indexOf(name);
    return at >= 0 ? args[at + 1] : fallback;
};
const root = path.resolve(option('--root', process.cwd()));
const outRelative = option('--out', 'documentacion/referencia/codigo');
const mapDir = option('--map', 'documentacion/arquitectura/mapa-del-codigo');
const checkOnly = args.includes('--check');
const outDir = path.resolve(root, outRelative);

const read = (relative) => fs.readFileSync(path.join(root, relative), 'utf8').replace(/\r\n/g, '\n');
const exists = (relative) => fs.existsSync(path.join(root, relative));
const IGNORED = new Set(['node_modules', 'target', 'dist', 'release', '.git', '.claude', 'artifacts', 'gen', 'icons']);
const EXTENSIONS = new Set(['.rs', '.ts', '.svelte', '.mjs', '.js', '.ps1', '.sh', '.css', '.html']);
const ROOTS = ['src', 'src-tauri/src', 'scripts', 'tests', 'windows', 'linux', 'build-tools'];

function walk(relative, files) {
    if (!exists(relative)) return files;
    for (const entry of fs.readdirSync(path.join(root, relative), { withFileTypes: true })) {
        if (IGNORED.has(entry.name) || entry.name.startsWith('.')) continue;
        const child = `${relative}/${entry.name}`;
        if (entry.isDirectory()) walk(child, files);
        else if (EXTENSIONS.has(path.extname(entry.name)) && !entry.name.endsWith('.d.ts')) files.push(child);
    }
    return files;
}
const files = ROOTS.flatMap((relative) => walk(relative, [])).sort();
const sources = new Map(files.map((file) => [file, read(file)]));

// Lo que dice el mapa del código de cada archivo («| `ruta` | descripción |»).
const mapDescriptions = new Map();
const mapAbsolute = path.isAbsolute(mapDir) ? mapDir : path.join(root, mapDir);
if (fs.existsSync(mapAbsolute)) {
    for (const name of fs.readdirSync(mapAbsolute).filter((entry) => entry.endsWith('.md')).sort()) {
        for (const line of fs.readFileSync(path.join(mapAbsolute, name), 'utf8').replace(/\r\n/g, '\n').split('\n')) {
            const row = /^\|\s*`([^`]+)`\s*\|\s*(.+?)\s*\|\s*$/u.exec(line);
            if (row && !mapDescriptions.has(row[1]) && sources.has(row[1])) mapDescriptions.set(row[1], row[2]);
        }
    }
}

// Ajustes conocidos (default_settings.toml) en camelCase y snake_case.
const settingKeys = [...read('src-tauri/default_settings.toml').matchAll(/^([a-zA-Z][A-Za-z0-9]*)\s*=/gmu)].map((match) => match[1]);
const snake = (key) => key.replace(/[A-Z]/gu, (letter) => `_${letter.toLowerCase()}`);
const settingBySnake = new Map(settingKeys.map((key) => [snake(key), key]));
const settingSet = new Set(settingKeys);

// ---------- Análisis por lenguaje ----------

function blockBefore(lines, index, prefix) {
    const doc = [];
    for (let at = index - 1; at >= 0; at -= 1) {
        const text = lines[at].trim();
        if (text.startsWith('#[') || text.startsWith('#![')) continue;
        if (!text.startsWith(prefix)) break;
        doc.unshift(text.slice(prefix.length).replace(/^ /u, ''));
    }
    return doc;
}
function firstParagraph(docLines) {
    const out = [];
    for (const line of docLines) {
        if (!line.trim()) {
            if (out.length) break;
            continue;
        }
        out.push(line.trim());
    }
    return out.join(' ').replace(/\s+/gu, ' ').trim();
}
function jsdocBefore(lines, index) {
    let at = index - 1;
    while (at >= 0 && (lines[at].trim().startsWith('@') || lines[at].trim() === '')) {
        if (lines[at].trim() === '') return [];
        at -= 1;
    }
    if (at < 0 || !lines[at].trim().endsWith('*/')) {
        // Comentarios de línea seguidos justo encima.
        return blockBefore(lines, index, '//');
    }
    const doc = [];
    for (; at >= 0; at -= 1) {
        const text = lines[at].trim();
        doc.unshift(text.replace(/^\/\*\*?/u, '').replace(/\*\/$/u, '').replace(/^\*\s?/u, ''));
        if (text.startsWith('/*')) break;
    }
    return doc;
}
function headerComment(lines, kind) {
    const out = [];
    let at = 0;
    if (lines[0]?.startsWith('#!')) at = 1;
    if (kind === 'rs') {
        for (; at < lines.length && lines[at].startsWith('//!'); at += 1) out.push(lines[at].slice(3).replace(/^ /u, ''));
        return out;
    }
    if (kind === 'svelte') {
        const script = lines.findIndex((line) => line.trim().startsWith('<script'));
        if (script < 0) return out;
        at = script + 1;
    }
    if (kind === 'ps1') {
        while (at < lines.length && !lines[at].trim()) at += 1;
        if (lines[at]?.trim() === '<#') {
            for (at += 1; at < lines.length && lines[at].trim() !== '#>'; at += 1) out.push(lines[at].replace(/^\s*\.[A-Z]+\s*/u, '').trimEnd());
            return out;
        }
    }
    while (at < lines.length && !lines[at].trim()) at += 1;
    const first = lines[at]?.trim() ?? '';
    if (first.startsWith('/*')) {
        for (; at < lines.length; at += 1) {
            const text = lines[at].trim();
            out.push(text.replace(/^\/\*\*?/u, '').replace(/\*\/$/u, '').replace(/^\*\s?/u, ''));
            if (text.endsWith('*/')) break;
        }
        return out;
    }
    const linePrefix = ['sh', 'ps1'].includes(kind) ? '#' : '//';
    // `#requires -Version 5.0` y `# shellcheck …` son directivas, no texto.
    while (at < lines.length && /^#\s*(requires|shellcheck)\b/iu.test(lines[at].trim())) at += 1;
    while (at < lines.length && !lines[at].trim()) at += 1;
    for (; at < lines.length && lines[at].trim().startsWith(linePrefix) && !lines[at].trim().startsWith('#!'); at += 1) {
        out.push(lines[at].trim().slice(linePrefix.length).replace(/^ /u, ''));
    }
    return out;
}

/** Los parámetros de un comando IPC, aunque la firma ocupe varias líneas, sin
 *  los que inyecta Tauri (estado, ventana, aplicación): son los que manda la
 *  ventana, en camelCase al otro lado. */
function commandParams(lines, index) {
    const text = lines.slice(index, index + 14).join(' ');
    const open = text.indexOf('(');
    let depth = 0;
    let end = -1;
    for (let at = open; at < text.length; at += 1) {
        if (text[at] === '(' || text[at] === '<') depth += 1;
        if (text[at] === ')' || text[at] === '>') depth -= 1;
        if (depth === 0) {
            end = at;
            break;
        }
    }
    const inside = text.slice(open + 1, end < 0 ? undefined : end);
    const params = [];
    let depthAngle = 0;
    let current = '';
    for (const char of inside) {
        if (char === '<' || char === '(') depthAngle += 1;
        if (char === '>' || char === ')') depthAngle -= 1;
        if (char === ',' && depthAngle === 0) {
            params.push(current);
            current = '';
        } else current += char;
    }
    params.push(current);
    return params
        .map((param) => param.replace(/\s+/gu, ' ').trim())
        .filter((param) => param && !/:\s*(?:tauri::)?(?:State|AppHandle|Window|WebviewWindow)\b/u.test(param))
        .join(', ');
}

function analyzeRust(file, text) {
    const lines = text.split('\n');
    const items = [];
    const commands = [];
    const tests = [];
    let implOf = null;
    let inTests = false;
    lines.forEach((line, index) => {
        // Un `#[cfg(test)]` vale para lo que tiene debajo, no para el resto del
        // archivo: hay código detrás de algunos.
        if (inTests && /^(?:\}|[^\s#/].*;$)/u.test(lines[index - 1])) inTests = false;
        if (/^#\[cfg\(test\)\]/u.test(line) || /^mod tests\b/u.test(line)) inTests = true;
        const impl = /^impl(?:<[^>]*>)?\s+(?:[\w:<>]+\s+for\s+)?([\w]+)/u.exec(line);
        if (impl) implOf = impl[1];
        if (/^\}/u.test(line)) implOf = null;
        const test = /^\s*(?:async\s+)?fn\s+(\w+)\s*\(/u.exec(line);
        if (test && lines.slice(Math.max(0, index - 4), index).some((before) => /#\[(?:tokio::)?test/u.test(before))) {
            tests.push(test[1]);
            return;
        }
        if (inTests) return;
        const isCommand = lines.slice(Math.max(0, index - 3), index).some((before) => before.trim().startsWith('#[tauri::command'));
        const fn = /^(\s*)(pub(?:\((?:crate|super)\))?\s+)?(?:const\s+)?(?:async\s+)?(?:unsafe\s+)?fn\s+(\w+)\s*(<[^(]*>)?\s*\(([^)]*)\)?/u.exec(line);
        if (fn && (fn[2] || isCommand)) {
            const name = fn[1].length && implOf ? `${implOf}::${fn[3]}` : fn[3];
            const doc = firstParagraph(blockBefore(lines, index, '///'));
            if (isCommand) commands.push({ name: fn[3], params: commandParams(lines, index), doc });
            else if (fn[2]) items.push({ kind: 'fn', name, doc, visibility: fn[2].trim() });
            return;
        }
        const type = /^pub(?:\(crate\))?\s+(struct|enum|trait|type|const|static)\s+(\w+)/u.exec(line);
        if (type) items.push({ kind: type[1], name: type[2], doc: firstParagraph(blockBefore(lines, index, '///')) });
    });
    const events = new Set();
    for (const match of text.matchAll(/\.emit(?:_to|_all)?\(\s*(?:[^,"]+,\s*)?"([a-z0-9:_-]+)"/giu)) events.add(match[1]);
    const settings = new Set();
    for (const match of text.matchAll(/\b(?:prefs|preferences|current\(\)|settings|p)\.([a-z][a-z0-9_]+)\b/gu)) {
        const key = settingBySnake.get(match[1]);
        if (key) settings.add(key);
    }
    // preferences.rs lee cada ajuste de settings.json con `get("clave")`.
    for (const match of text.matchAll(/\bget\(\s*"([a-z][A-Za-z0-9]+)"\s*\)/gu)) if (settingSet.has(match[1])) settings.add(match[1]);
    const i18n = new Set([...text.matchAll(/\.(?:t|tp)\(\s*"([^"]+)"|failed_t\(\s*"([^"]+)"/gu)].map((match) => match[1] ?? match[2]));
    const uses = new Set([...text.matchAll(/\b(?:use\s+)?crate::([a-z_][a-z0-9_]*(?:::[a-z_][a-z0-9_]*)*)/gu)].map((match) => match[1]));
    return { items, commands, tests, events: [...events], settings: [...settings], i18n: [...i18n], rustUses: [...uses] };
}

function analyzeScript(file, text, kind) {
    const lines = text.split('\n');
    const items = [];
    const exportsOnly = ['ts', 'svelte'].includes(kind) || /\bexport\s/u.test(text);
    lines.forEach((line, index) => {
        const exported = /^\s*export\s+(?:default\s+)?(async\s+)?(function|const|let|class|interface|type|enum)\s+(\w+)/u.exec(line);
        if (exported) {
            items.push({ kind: exported[2] === 'function' ? 'fn' : exported[2], name: exported[3], doc: firstParagraph(jsdocBefore(lines, index)) });
            return;
        }
        if (!exportsOnly || kind === 'mjs') {
            const plain = /^(async\s+)?function\s+(\w+)\s*\(/u.exec(line);
            if (plain && !exportsOnly) items.push({ kind: 'fn', name: plain[2], doc: firstParagraph(jsdocBefore(lines, index)) });
        }
        if (kind === 'ps1') {
            const fn = /^function\s+([\w-]+)/iu.exec(line);
            if (fn) items.push({ kind: 'fn', name: fn[1], doc: firstParagraph(blockBefore(lines, index, '#')) });
        }
        if (kind === 'sh') {
            const fn = /^(?:function\s+)?([a-z_][a-z0-9_]*)\s*\(\)\s*\{/u.exec(line);
            if (fn) items.push({ kind: 'fn', name: fn[1], doc: firstParagraph(blockBefore(lines, index, '#')) });
        }
    });
    const props = kind === 'svelte'
        ? [...(/let\s*\{([^}]*)\}\s*(?::[^=]*)?=\s*\$props\(\)/u.exec(text)?.[1] ?? '').matchAll(/(\w+)\s*(?:=|,|$|:)/gu)].map((match) => match[1])
        : [];
    const events = new Set([...text.matchAll(/new CustomEvent(?:<[^>]*>)?\(\s*['"]([a-z0-9:_-]+)['"]/giu)].map((match) => `${match[1]} (emite)`));
    for (const match of text.matchAll(/addEventListener\(\s*['"]([a-z0-9]+:[a-z0-9:_-]+)['"]/giu)) events.add(`${match[1]} (escucha)`);
    for (const match of text.matchAll(/listen<[^>]*>\(\s*['"]([a-z0-9:_-]+)['"]/giu)) events.add(`${match[1]} (escucha, de Rust)`);
    const settings = new Set();
    for (const match of text.matchAll(/(?:preferences|prefs|draft|normalizedDraft|current)\??\.(\w+)/gu)) if (settingSet.has(match[1])) settings.add(match[1]);
    for (const match of text.matchAll(/['"](\w+)['"]/gu)) if (settingSet.has(match[1]) && /[A-Z]/u.test(match[1]) && kind !== 'mjs') settings.add(match[1]);
    const i18n = new Set([...text.matchAll(/(?:app\.t|translated|\bt)\(\s*['"]([a-zA-Z][\w.-]*\.[\w.-]+)['"]|(?:labelKey|descriptionKey):\s*'([^']+)'/gu)].map((match) => match[1] ?? match[2]));
    const imports = new Set();
    for (const match of text.matchAll(/(?:import\s[^'"]*from\s*|import\(\s*|importTypeScript\(\s*)['"]([^'"]+)['"]/gu)) imports.add(match[1]);
    const ipc = new Map();
    if (file === 'src/lib/api.ts') {
        // Cada `export function x` o `export const x = (…) =>` hasta el
        // siguiente export: el comando puede ir en la línea siguiente.
        let current = null;
        let body = [];
        const flush = () => {
            if (!current) return;
            for (const match of body.join('\n').matchAll(/invokeLogged(?:<[^(]*?>)?\(\s*['"](\w+)['"]/gu)) {
                ipc.set(current, [...new Set([...(ipc.get(current) ?? []), match[1]])]);
            }
        };
        for (const line of lines) {
            const start = /^export\s+(?:async\s+)?(?:function\s+(\w+)|const\s+(\w+)\s*=)/u.exec(line);
            if (start || /^export\s/u.test(line)) {
                flush();
                current = start ? (start[1] ?? start[2]) : null;
                body = [];
            }
            body.push(line);
        }
        flush();
    }
    return { items, props, events: [...events], settings: [...settings], i18n: [...i18n], imports: [...imports], ipc };
}

const KIND = { '.rs': 'rs', '.ts': 'ts', '.svelte': 'svelte', '.mjs': 'mjs', '.js': 'mjs', '.ps1': 'ps1', '.sh': 'sh', '.css': 'css', '.html': 'html' };
const analysis = new Map();
for (const [file, text] of sources) {
    const kind = KIND[path.extname(file)];
    const lines = text.split('\n');
    const base = { kind, lines: lines.length, header: headerComment(lines, kind) };
    if (kind === 'rs') analysis.set(file, { ...base, ...analyzeRust(file, text) });
    else if (['ts', 'svelte', 'mjs', 'ps1', 'sh'].includes(kind)) analysis.set(file, { ...base, ...analyzeScript(file, text, kind) });
    else analysis.set(file, { ...base, items: [], events: [], settings: [], i18n: [] });
}

// ---------- Relaciones ----------

// Rust: `crate::a::b::c` → el archivo que define el módulo más largo posible.
const rustModules = new Map(); // ruta de módulo → archivo
for (const file of files.filter((candidate) => candidate.startsWith('src-tauri/src/') && candidate.endsWith('.rs'))) {
    const modulePath = file.slice('src-tauri/src/'.length, -3).replace(/\/mod$/u, '').replace(/^(lib|main)$/u, '').replaceAll('/', '::');
    rustModules.set(modulePath, file);
}
// Reexports de lib.rs: `pub use config::{i18n, …}` y `x as y`.
const aliases = new Map();
for (const match of read('src-tauri/src/lib.rs').matchAll(/pub use (\w+)::\{([^}]*)\};/gu)) {
    for (const part of match[2].split(',').map((item) => item.trim()).filter(Boolean)) {
        const [name, alias] = part.split(/\s+as\s+/u);
        aliases.set(alias ?? name, `${match[1]}::${name}`);
    }
}
function resolveRust(usePath) {
    const parts = usePath.split('::');
    if (aliases.has(parts[0])) parts.splice(0, 1, ...aliases.get(parts[0]).split('::'));
    for (let length = parts.length; length > 0; length -= 1) {
        const file = rustModules.get(parts.slice(0, length).join('::'));
        if (file) return file;
    }
    return null;
}
function resolveImport(from, specifier) {
    if (!specifier.startsWith('.')) return null;
    const base = path.posix.normalize(path.posix.join(path.posix.dirname(from), specifier));
    for (const candidate of [base, `${base}.ts`, `${base}.svelte.ts`, `${base}/index.ts`, `${base}.mjs`]) {
        if (sources.has(candidate)) return candidate;
    }
    // `importTypeScript('src/lib/x.ts')` en los tests: ruta desde la raíz.
    return sources.has(specifier) ? specifier : null;
}
const usesOf = new Map(files.map((file) => [file, new Set()]));
for (const [file, info] of analysis) {
    if (info.kind === 'rs') {
        for (const usePath of info.rustUses) {
            const target = resolveRust(usePath);
            if (target && target !== file) usesOf.get(file).add(target);
        }
    } else if (info.imports) {
        for (const specifier of info.imports) {
            const target = resolveImport(file, specifier) ?? (sources.has(specifier) ? specifier : null);
            if (target && target !== file) usesOf.get(file).add(target);
        }
    }
}
for (const [file, text] of sources) {
    if (!['.mjs', '.js'].includes(path.extname(file))) continue;
    for (const match of text.matchAll(/importTypeScript\(\s*['"]([^'"]+)['"]/gu)) if (sources.has(match[1])) usesOf.get(file).add(match[1]);
}
const usedBy = new Map(files.map((file) => [file, new Set()]));
for (const [file, targets] of usesOf) for (const target of targets) usedBy.get(target).add(file);

// IPC: comando → archivo Rust; función de api.ts → comandos; quién llama a esa función.
const commandFile = new Map();
for (const [file, info] of analysis) for (const command of info.commands ?? []) commandFile.set(command.name, file);
const apiInfo = analysis.get('src/lib/api.ts');
const apiFunctionsByCommand = new Map();
for (const [fn, commands] of apiInfo?.ipc ?? []) for (const command of commands) apiFunctionsByCommand.set(command, [...(apiFunctionsByCommand.get(command) ?? []), fn]);
const callersOfApi = new Map();
for (const [file, text] of sources) {
    if (!file.startsWith('src/') || file === 'src/lib/api.ts') continue;
    for (const match of text.matchAll(/\bapi\.(\w+)\(/gu)) {
        callersOfApi.set(match[1], new Set([...(callersOfApi.get(match[1]) ?? []), file]));
    }
}
// npm: qué script de package.json ejecuta cada archivo.
const npmScripts = JSON.parse(read('package.json')).scripts ?? {};
const npmOf = new Map();
for (const [name, command] of Object.entries(npmScripts)) {
    for (const file of files) if (command.includes(file)) npmOf.set(file, [...(npmOf.get(file) ?? []), name]);
}

// ---------- Páginas ----------

const pageOf = (file) => `${file}.md`;
const linkTo = (from, file) => `[\`${file}\`](${path.posix.relative(path.posix.dirname(pageOf(from)), pageOf(file))})`;
const humanTest = (name) => name.replace(/_/gu, ' ').replace(/^./u, (letter) => letter.toUpperCase());
const LANG = { rs: 'Rust', ts: 'TypeScript', svelte: 'Svelte 5', mjs: 'JavaScript (Node)', ps1: 'PowerShell', sh: 'Bash', css: 'CSS', html: 'HTML' };
const ITEM_LABEL = { fn: 'función', struct: 'estructura', enum: 'enumeración', trait: 'trait', type: 'tipo', const: 'constante', static: 'estática', let: 'variable', class: 'clase', interface: 'interfaz' };
const escapeCell = (text) => String(text).replace(/\|/gu, '\\|').replace(/\n/gu, ' ');
const crumbs = (file) => {
    const depth = file.split('/').length; // página en referencia/codigo/<file>.md
    const up = '../'.repeat(depth - 1);
    return `[Documentación](${up}../../README.md) › [Referencia del código](${up}README.md) › \`${file}\``;
};

/** Los enlaces relativos de una descripción del mapa apuntan desde
 *  arquitectura/mapa-del-codigo/: se recalculan desde la página del archivo. */
function rebaseLinks(text, file) {
    if (!text) return text;
    const mapFolder = 'arquitectura/mapa-del-codigo';
    const pageFolder = path.posix.dirname(`referencia/codigo/${pageOf(file)}`);
    return text.replace(/\]\(([^)\s]+)\)/gu, (whole, target) => {
        if (/^[a-z][a-z\d+.-]*:/iu.test(target) || target.startsWith('#')) return whole;
        const [pathPart, anchor] = target.split('#', 2);
        const absolute = path.posix.normalize(path.posix.join(mapFolder, pathPart));
        const relative = path.posix.relative(pageFolder, absolute);
        return `](${relative}${anchor !== undefined ? `#${anchor}` : ''})`;
    });
}

function render(file) {
    const info = analysis.get(file);
    const out = [`# \`${file}\``, '', crumbs(file), ''];
    const what = rebaseLinks(mapDescriptions.get(file), file);
    if (what) out.push(`**Qué es** (del [mapa del código](${'../'.repeat(file.split('/').length - 1)}../../arquitectura/mapa-del-codigo/README.md)): ${what}`, '');
    const header = info.header.join('\n').trim();
    if (header) out.push('**Lo que dice el propio archivo:**', '', ...header.split('\n').map((line) => `> ${line}`.trimEnd()), '');
    const facts = [`${LANG[info.kind] ?? info.kind}`, `${info.lines} líneas`];
    if (npmOf.has(file)) facts.push(`lo ejecuta \`npm run ${npmOf.get(file).join('`, `npm run ')}\``);
    out.push(`*${facts.join(' · ')}*`, '');

    if (info.commands?.length) {
        out.push('## Comandos IPC', '', 'Lo que la ventana puede pedirle a este archivo con `invoke`, y desde dónde se pide.', '', '| Comando | Parámetros | Lo llama `api.ts` | Desde | Qué hace |', '|---|---|---|---|---|');
        for (const command of [...info.commands].sort((a, b) => a.name.localeCompare(b.name))) {
            const apiFns = apiFunctionsByCommand.get(command.name) ?? [];
            const callers = new Set(apiFns.flatMap((fn) => [...(callersOfApi.get(fn) ?? [])]));
            out.push(`| \`${command.name}\` | \`${escapeCell(command.params || '—')}\` | ${apiFns.map((fn) => `\`${fn}\``).join(', ') || '—'} | ${[...callers].sort().map((caller) => linkTo(file, caller)).join(', ') || '—'} | ${escapeCell(command.doc || '')} |`);
        }
        out.push('');
    }
    if (file === 'src/lib/api.ts' && info.ipc?.size) {
        out.push('## Función → comando IPC → archivo de Rust', '', '| Función | Comando | En Rust | La usan |', '|---|---|---|---|');
        for (const [fn, commands] of [...info.ipc].sort((a, b) => a[0].localeCompare(b[0]))) {
            for (const command of commands) {
                const target = commandFile.get(command);
                out.push(`| \`${fn}\` | \`${command}\` | ${target ? linkTo(file, target) : '—'} | ${[...(callersOfApi.get(fn) ?? [])].sort().map((caller) => linkTo(file, caller)).join(', ') || '—'} |`);
            }
        }
        out.push('');
    }
    const items = info.items ?? [];
    if (items.length) {
        out.push(info.kind === 'rs' || info.kind === 'ts' || info.kind === 'svelte' ? '## Lo que expone' : '## Funciones', '', '| Nombre | Tipo | Qué hace |', '|---|---|---|');
        for (const item of items) out.push(`| \`${item.name}\` | ${ITEM_LABEL[item.kind] ?? item.kind} | ${escapeCell(item.doc || '—')} |`);
        out.push('');
    }
    if (info.props?.length) out.push('## Propiedades del componente', '', info.props.map((prop) => `\`${prop}\``).join(', '), '');
    if (info.events?.length) out.push('## Eventos', '', ...[...info.events].sort().map((event) => `- \`${event.replace(/ \(.*$/u, '')}\`${event.includes('(') ? ` ${event.slice(event.indexOf('('))}` : ''}`), '');
    if (info.settings?.length) out.push('## Ajustes que lee', '', 'Cada uno está explicado, con su valor de fábrica, en [todos los ajustes](' + '../'.repeat(file.split('/').length - 1) + '../../uso/configuracion/todos-los-ajustes-con-su-tipo-y-su-valor-de-fabrica.md).', '', [...info.settings].sort().map((key) => `\`${key}\``).join(', '), '');
    const uses = [...usesOf.get(file)].sort();
    const by = [...usedBy.get(file)].sort();
    if (uses.length || by.length) {
        out.push('## Relaciones', '');
        if (uses.length) out.push(`**Usa:** ${uses.map((target) => linkTo(file, target)).join(', ')}`, '');
        if (by.length) out.push(`**Lo usan:** ${by.map((target) => linkTo(file, target)).join(', ')}`, '');
    }
    if (info.tests?.length) {
        out.push('## Lo que garantizan sus pruebas', '', `${info.tests.length} pruebas de Rust en este archivo (\`cargo test\`). Cada nombre es la regla que comprueba:`, '');
        for (const test of info.tests) out.push(`- ${humanTest(test)}`);
        out.push('');
    }
    if (info.i18n?.length) {
        out.push('## Textos traducidos', '', `Usa ${info.i18n.length} claves del catálogo (\`src-tauri/locales/*.json\`).`, '', '<details><summary>Ver las claves</summary>', '', [...info.i18n].sort().map((key) => `\`${key}\``).join(' · '), '', '</details>', '');
    }
    return out.join('\n').replace(/\n{3,}/gu, '\n\n').trimEnd() + '\n';
}

function renderIndex() {
    const out = ['# Referencia del código', '', '[Documentación](../../README.md) › Referencia del código', '',
        'Una página por archivo, **generada del código** con `npm run docs:reference` (y comprobada en `npm run check`: si alguien cambia el código y no la regenera, la comprobación falla). Cada página dice qué es el archivo, qué expone y qué explica cada función, sus comandos IPC y desde dónde los llama la ventana, los eventos, los ajustes que lee, qué usa y quién lo usa, y lo que garantizan sus pruebas.', '',
        'Para entender cómo encajan las piezas, empieza por la [visión general](../../arquitectura/vision-general.md), el [mapa del código](../../arquitectura/mapa-del-codigo/README.md) y los [flujos](../../flujos/README.md).', ''];
    const groups = new Map();
    for (const file of files) {
        const dir = path.posix.dirname(file);
        groups.set(dir, [...(groups.get(dir) ?? []), file]);
    }
    const totals = { files: files.length, lines: [...analysis.values()].reduce((sum, info) => sum + info.lines, 0), tests: [...analysis.values()].reduce((sum, info) => sum + (info.tests?.length ?? 0), 0), commands: commandFile.size };
    out.push(`**${totals.files} archivos, ${totals.lines.toLocaleString('es')} líneas, ${totals.commands} comandos IPC y ${totals.tests} pruebas de Rust.**`, '');
    for (const [dir, list] of [...groups].sort((a, b) => a[0].localeCompare(b[0]))) {
        out.push(`## \`${dir}/\``, '', '| Archivo | Líneas | Qué es |', '|---|---|---|');
        for (const file of list) {
            const info = analysis.get(file);
            const what = mapDescriptions.get(file) ?? firstParagraph(info.header) ?? '';
            const short = what.length > 180 ? `${what.slice(0, 177).replace(/\s+\S*$/u, '')}…` : what;
            out.push(`| [\`${path.posix.basename(file)}\`](${pageOf(file)}) | ${info.lines} | ${escapeCell(short || '—')} |`);
        }
        out.push('');
    }
    return out.join('\n').trimEnd() + '\n';
}

const generated = new Map([['README.md', renderIndex()], ...files.map((file) => [pageOf(file), render(file)])]);
if (checkOnly) {
    const stale = [];
    for (const [relative, text] of generated) {
        const target = path.join(outDir, relative);
        if (!fs.existsSync(target) || fs.readFileSync(target, 'utf8') !== text) stale.push(relative);
    }
    const existing = [];
    (function list(dir, prefix) {
        if (!fs.existsSync(dir)) return;
        for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
            const relative = prefix ? `${prefix}/${entry.name}` : entry.name;
            if (entry.isDirectory()) list(path.join(dir, entry.name), relative);
            else existing.push(relative);
        }
    })(outDir, '');
    const extra = existing.filter((relative) => !generated.has(relative));
    if (stale.length || extra.length) {
        console.error(`La referencia del código no está al día (${stale.length} páginas distintas, ${extra.length} de más). Ejecuta: npm run docs:reference`);
        for (const item of [...stale, ...extra].slice(0, 15)) console.error(`- ${item}`);
        process.exit(1);
    }
    console.log(`Referencia del código al día: ${generated.size} páginas.`);
    reportChecks(generated.size);
} else {
    fs.rmSync(outDir, { recursive: true, force: true });
    for (const [relative, text] of generated) {
        const target = path.join(outDir, relative);
        fs.mkdirSync(path.dirname(target), { recursive: true });
        fs.writeFileSync(target, text);
    }
    console.log(`Referencia del código generada: ${generated.size} páginas en ${path.relative(root, outDir).replaceAll('\\', '/')}.`);
}
