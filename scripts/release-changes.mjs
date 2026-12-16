// Qué trae una versión respecto a lo que hay publicado en GitHub (08-12).
//
// El informe de la build no se compara con otras builds (no son públicas): se
// compara con lo que se puede descargar. La release de GitHub conserva su
// etiqueta aunque sus binarios se vuelvan a subir, así que «lo publicado» es
// el último commit anterior a la subida más reciente de binarios de la release
// más nueva. Los mensajes de commit no dicen qué cambió, así que lo que trae se
// lee del propio código: el diff desde ese commit hasta lo que se compila (con
// lo que aún no tiene commit), del que salen las funciones, las pruebas, los
// escenarios E2E, los contratos, los ajustes, las acciones del catálogo, los
// textos traducidos, los apartados de la documentación (README raíz y
// documentacion/) y el código por zonas.
import { spawnSync } from 'node:child_process';
import { readFileSync, statSync } from 'node:fs';
import { extname, join } from 'node:path';

/** `git` en `repo`; `null` si falla o no está instalado. */
export function git(repo, args, input) {
    const result = spawnSync('git', args, { cwd: repo, encoding: 'utf8', windowsHide: true, input, maxBuffer: 256 * 1024 * 1024 });
    return result.status === 0 ? result.stdout : null;
}

const lines = (text) => (text ?? '').split(/\r?\n/u).filter(Boolean);

/** `owner/repo` de la URL de un remoto de GitHub (https o ssh). */
export function githubRepo(url) {
    const match = /github\.com[:/]([^/\s]+)\/([^/\s]+?)(?:\.git)?\/?\s*$/u.exec(url ?? '');
    return match ? { owner: match[1], repo: match[2] } : null;
}

/** La publicación más reciente: de las releases (no borradores), la que subió
 *  binarios (o se publicó) la última. Vale con el JSON de la API de GitHub y
 *  con el de `gh release view --json`. */
export function latestPublication(releases) {
    const items = (Array.isArray(releases) ? releases : [])
        .filter((release) => !release.draft && !release.isDraft)
        .map((release) => {
            const assets = release.assets ?? [];
            const published = release.published_at ?? release.publishedAt ?? null;
            const uploadedAt = [published, ...assets.map((asset) => asset.updated_at ?? asset.updatedAt)]
                .filter(Boolean)
                .sort((a, b) => Date.parse(a) - Date.parse(b))
                .at(-1) ?? null;
            return {
                name: release.name || release.tag_name || release.tagName || '',
                tag: release.tag_name ?? release.tagName ?? '',
                url: release.html_url ?? release.url ?? '',
                prerelease: Boolean(release.prerelease ?? release.isPrerelease),
                publishedAt: published,
                uploadedAt,
                assets: assets.map((asset) => asset.name).filter(Boolean),
            };
        })
        .filter((release) => release.uploadedAt);
    return items.sort((a, b) => Date.parse(b.uploadedAt) - Date.parse(a.uploadedAt))[0] ?? null;
}

/** Las releases de GitHub: con `gh` (la sesión del usuario) y, si no está, con
 *  la API pública sin sesión. `null` sin conexión. */
export async function fetchReleases({ owner, repo }) {
    const gh = spawnSync('gh', ['api', `repos/${owner}/${repo}/releases?per_page=30`], { encoding: 'utf8', windowsHide: true, timeout: 20000 });
    if (gh.status === 0) {
        try {
            return JSON.parse(gh.stdout);
        } catch {
            // Sigue con la API pública.
        }
    }
    try {
        const response = await fetch(`https://api.github.com/repos/${owner}/${repo}/releases?per_page=30`, {
            headers: { 'User-Agent': 'wterminal-build-report', Accept: 'application/vnd.github+json' },
            signal: AbortSignal.timeout(20000),
        });
        return response.ok ? await response.json() : null;
    } catch {
        return null;
    }
}

/** Ficheros del diff con sus líneas añadidas y quitadas (`git diff -U0`). */
export function parseDiff(text) {
    const files = new Map();
    let current = null;
    for (const raw of (text ?? '').split('\n')) {
        const line = raw.replace(/\r$/u, '');
        if (line.startsWith('diff --git ')) {
            const path = /^diff --git "?a\/(.+?)"? "?b\/(.+?)"?$/u.exec(line)?.[2] ?? '';
            current = { path, added: [], removed: [] };
            files.set(path, current);
            continue;
        }
        if (!current || line.startsWith('+++') || line.startsWith('---')) continue;
        if (line.startsWith('+')) current.added.push(line.slice(1));
        else if (line.startsWith('-')) current.removed.push(line.slice(1));
    }
    return files;
}

const RUST_FN = /^\s*(?:pub(?:\([^)]*\))?\s+)?(?:const\s+)?(?:async\s+)?(?:unsafe\s+)?(?:extern\s+"[^"]*"\s+)?fn\s+([a-z_][a-z0-9_]*)\s*[<(]/u;
const RUST_TEST = /^\s*#\[(?:tokio::)?test(?:\([^)]*\))?\]/u;
const JS_FN = /^\s*(?:export\s+)?(?:default\s+)?(?:async\s+)?function\s*\*?\s*([A-Za-z_$][\w$]*)\s*\(/u;
const JS_ARROW = /^\s*(?:export\s+)?const\s+([A-Za-z_$][\w$]*)\s*=\s*(?:async\s*)?(?:\([^)]*\)|[A-Za-z_$][\w$]*)\s*=>/u;

/** Funciones y pruebas de Rust definidas en unas líneas: una función que va
 *  justo después de `#[test]` es una prueba. */
export function rustDefinitions(sourceLines) {
    const functions = [];
    const tests = [];
    let pendingTest = 0;
    for (const line of sourceLines) {
        if (RUST_TEST.test(line)) {
            pendingTest = 4;
            continue;
        }
        const name = RUST_FN.exec(line)?.[1];
        if (name) {
            (pendingTest > 0 ? tests : functions).push(name);
            pendingTest = 0;
        } else if (pendingTest > 0) {
            pendingTest -= 1;
        }
    }
    return { functions, tests };
}

/** Funciones de JavaScript, TypeScript y Svelte definidas en unas líneas. */
export function jsDefinitions(sourceLines) {
    const names = [];
    for (const line of sourceLines) {
        const name = JS_FN.exec(line)?.[1] ?? JS_ARROW.exec(line)?.[1];
        if (name) names.push(name);
    }
    return names;
}

/** Lo que está en `added` y no en `removed` (lo que solo cambió de sitio o se
 *  reescribió sale en las dos y no cuenta como nuevo). */
function onlyIn(added, removed, key = (item) => item) {
    const gone = new Set(removed.map(key));
    const seen = new Set();
    return added.filter((item) => {
        const id = key(item);
        if (gone.has(id) || seen.has(id)) return false;
        seen.add(id);
        return true;
    });
}

/** Una prueba de Rust en palabras: `el_pie_no_tapa_nada` → «El pie no tapa nada». */
export function humanize(name) {
    const text = name.replace(/_+/gu, ' ').trim();
    return text ? text[0].toUpperCase() + text.slice(1) : text;
}

/** La zona del código de una ruta («src-tauri/src/packages», «src/components»,
 *  «README.md»…). */
export function areaOf(path) {
    const parts = path.split('/');
    if (['src-tauri', 'src', 'tests'].includes(parts[0]) && parts.length > 2) {
        return parts.slice(0, parts[0] === 'src-tauri' && parts[1] === 'src' && parts.length > 3 ? 3 : 2).join('/');
    }
    return parts.length > 1 ? parts[0] : path;
}

const matchesAll = (text, pattern) => [...text.matchAll(pattern)];

const DOCS_HEADING = /^#{1,4}\s+(.+?)\s*$/u;
/** Una página escrita a mano: el README raíz o documentacion/, sin la
 *  referencia del código, que la genera un script. */
export function isDocsPage(path) {
    if (path === 'README.md') return true;
    return path.startsWith('documentacion/') && path.endsWith('.md') && !path.startsWith('documentacion/referencia/codigo/');
}

/** Todo lo que se puede leer del diff, por clases de cambio. `files` es lo
 *  de `parseDiff` (con los archivos nuevos sin seguir como añadidos). */
export function analyzeFiles(files) {
    const docsAdded = [];
    const docsRemoved = [];
    const result = {
        functions: { rust: [], js: [], removedRust: 0, removedJs: 0 },
        tests: { rust: [], removedRust: 0, scenarios: [], removedScenarios: [], contracts: [], removedContracts: 0, frontendAsserts: 0 },
        settings: { app: [], programs: [], recommended: [] },
        actions: [],
        i18n: { keys: 0, languages: 0 },
        docs: [],
    };
    for (const [path, file] of files) {
        const ext = extname(path);
        if (ext === '.rs') {
            const added = rustDefinitions(file.added);
            const removed = rustDefinitions(file.removed);
            for (const name of onlyIn(added.functions, removed.functions)) result.functions.rust.push({ file: path, name });
            for (const name of onlyIn(added.tests, removed.tests)) result.tests.rust.push({ file: path, name, text: humanize(name) });
            result.functions.removedRust += onlyIn(removed.functions, added.functions).length;
            result.tests.removedRust += onlyIn(removed.tests, added.tests).length;
        }
        if (['.ts', '.js', '.mjs', '.svelte'].includes(ext) && !path.endsWith('.d.ts')) {
            const added = jsDefinitions(file.added);
            const removed = jsDefinitions(file.removed);
            for (const name of onlyIn(added, removed)) result.functions.js.push({ file: path, name });
            result.functions.removedJs += onlyIn(removed, added).length;
        }
        if (path === 'tests/e2e/suites.mjs') {
            const scenario = /\{ id: '([^']+)', title: '((?:[^'\\]|\\.)*)'/u;
            const added = file.added.map((line) => scenario.exec(line)).filter(Boolean).map((m) => ({ id: m[1], title: m[2].replace(/\\'/gu, "'") }));
            const removed = file.removed.map((line) => scenario.exec(line)).filter(Boolean).map((m) => ({ id: m[1], title: m[2] }));
            result.tests.scenarios.push(...onlyIn(added, removed, (item) => item.id));
            result.tests.removedScenarios.push(...onlyIn(removed, added, (item) => item.id).map((item) => item.id));
        }
        if (path === 'scripts/verify-test-surface.mjs') {
            const contract = /^\s*check\('((?:[^'\\]|\\.)+)'/u;
            const added = file.added.map((line) => contract.exec(line)?.[1]).filter(Boolean);
            const removed = file.removed.map((line) => contract.exec(line)?.[1]).filter(Boolean);
            result.tests.contracts.push(...onlyIn(added, removed).map((title) => title.replace(/\\'/gu, "'")));
            result.tests.removedContracts += onlyIn(removed, added).length;
        }
        if (path === 'scripts/test-frontend-logic.mjs') {
            result.tests.frontendAsserts += file.added.filter((line) => /^\s*assert[.(]/u.test(line)).length;
        }
        if (/^src-tauri\/locales\/[a-z]{2}\.json$/u.test(path)) {
            const key = /^\s*"([^"]+)":/u;
            const added = file.added.map((line) => key.exec(line)?.[1]).filter(Boolean);
            const removed = file.removed.map((line) => key.exec(line)?.[1]).filter(Boolean);
            const fresh = onlyIn(added, removed);
            if (fresh.length > 0) result.i18n.languages += 1;
            if (path.endsWith('/es.json')) {
                result.i18n.keys = fresh.length;
                const label = /^\s*"(settings\.[^"]+)":\s*"((?:[^"\\]|\\.)*)"/u;
                for (const line of file.added) {
                    const m = label.exec(line);
                    if (m && fresh.includes(m[1]) && !/(Hint|Note|Help|Placeholder|Title|Desc|Description)$/u.test(m[1])) {
                        result.settings.app.push({ key: m[1], label: m[2].replace(/\\"/gu, '"') });
                    }
                }
            }
        }
        if (/^src-tauri\/src\/config\/programs(?:_more)?\.rs$/u.test(path)) {
            const joinedAdded = file.added.join('\n');
            const joinedRemoved = file.removed.join('\n');
            const setting = /\b(?:toggle|setting)\(\s*"([^"]+)",\s*"([^"]+)"/gu;
            const added = matchesAll(joinedAdded, setting).map((m) => ({ id: m[1], label: m[2] }));
            const removed = matchesAll(joinedRemoved, setting).map((m) => ({ id: m[1], label: m[2] }));
            result.settings.programs.push(...onlyIn(added, removed, (item) => item.id));
            const tuple = /^\s*\("([a-z0-9-]+)",\s*"([^"]+)",\s*"([^"]*)"\),\s*$/u;
            const recommendedAdded = file.added.map((line) => tuple.exec(line)).filter(Boolean).map((m) => ({ program: m[1], id: m[2], value: m[3] }));
            const recommendedRemoved = file.removed.map((line) => tuple.exec(line)).filter(Boolean).map((m) => ({ program: m[1], id: m[2], value: m[3] }));
            result.settings.recommended.push(...onlyIn(recommendedAdded, recommendedRemoved, (item) => `${item.program}:${item.id}`));
        }
        if (path === 'src-tauri/src/packages/actions.rs') {
            const action = /InstallAction::new\(\s*"([^"]+)",\s*"([^"]+)"/gu;
            const added = matchesAll(file.added.join('\n'), action).map((m) => ({ id: m[1], label: m[2] }));
            const removed = matchesAll(file.removed.join('\n'), action).map((m) => ({ id: m[1], label: m[2] }));
            result.actions.push(...onlyIn(added, removed, (item) => item.id));
        }
        if (isDocsPage(path)) {
            docsAdded.push(...file.added.map((line) => DOCS_HEADING.exec(line)?.[1]).filter(Boolean));
            docsRemoved.push(...file.removed.map((line) => DOCS_HEADING.exec(line)?.[1]).filter(Boolean));
        }
    }
    // Entre todas las páginas: un apartado que solo cambia de página (como al
    // pasar del README único a documentacion/) no es nuevo.
    result.docs.push(...onlyIn(docsAdded, docsRemoved));
    return result;
}

/** Líneas de un archivo nuevo sin seguir (los binarios y los muy grandes, no). */
function untrackedLines(repo, path) {
    try {
        const full = join(repo, path);
        if (statSync(full).size > 4 * 1024 * 1024) return null;
        const text = readFileSync(full, 'utf8');
        return text.includes('\0') ? null : text.split(/\r?\n/u);
    } catch {
        return null;
    }
}

/** Qué trae lo que se compila respecto a `base` (un commit). */
export function describeChanges(repo, base) {
    const head = git(repo, ['rev-parse', 'HEAD'])?.trim() ?? null;
    const files = parseDiff(git(repo, ['diff', '--no-color', '--no-ext-diff', '-U0', base]) ?? '');
    const untracked = (git(repo, ['ls-files', '--others', '--exclude-standard', '-z']) ?? '').split('\0').filter(Boolean);
    const stats = new Map();
    for (const line of lines(git(repo, ['diff', '--numstat', base]))) {
        const [added, removed, ...rest] = line.split('\t');
        stats.set(rest.join('\t'), { added: Number(added) || 0, removed: Number(removed) || 0 });
    }
    for (const path of untracked) {
        const content = untrackedLines(repo, path);
        if (!content) continue;
        files.set(path, { path, added: content, removed: [] });
        stats.set(path, { added: content.length, removed: 0 });
    }
    const areas = new Map();
    let added = 0;
    let removed = 0;
    for (const [path, stat] of stats) {
        const area = areaOf(path);
        const entry = areas.get(area) ?? { area, files: 0, added: 0, removed: 0 };
        entry.files += 1;
        entry.added += stat.added;
        entry.removed += stat.removed;
        areas.set(area, entry);
        added += stat.added;
        removed += stat.removed;
    }
    const commits = lines(git(repo, ['log', '--format=%H%x09%h%x09%ad%x09%s', '--date=short', `${base}..HEAD`])).map((line) => {
        const [full, hash, date, ...subject] = line.split('\t');
        const shortstat = git(repo, ['show', '--shortstat', '--format=', full])?.trim() ?? '';
        const number = (pattern) => Number(pattern.exec(shortstat)?.[1] ?? 0);
        return {
            hash, date, subject: subject.join('\t'),
            files: number(/(\d+) files? changed/u), insertions: number(/(\d+) insertions?/u), deletions: number(/(\d+) deletions?/u),
        };
    });
    const status = (git(repo, ['status', '--porcelain=v1', '-z', '--untracked-files=all']) ?? '').split('\0').filter((part) => part.length > 3);
    return {
        head: { commit: head, branch: git(repo, ['rev-parse', '--abbrev-ref', 'HEAD'])?.trim() ?? null },
        commits,
        uncommitted: {
            files: status.length,
            untracked: untracked.length,
            shortstat: git(repo, ['diff', '--shortstat', 'HEAD'])?.trim() ?? '',
        },
        totals: { files: stats.size, added, removed },
        areas: [...areas.values()].sort((a, b) => (b.added + b.removed) - (a.added + a.removed) || a.area.localeCompare(b.area)),
        ...analyzeFiles(files),
    };
}

/** Lo publicado en GitHub y lo que trae esta versión respecto a ello. Con
 *  `base`, se compara con ese commit o etiqueta en vez de buscar en GitHub. */
export async function releaseChanges(repo, { base = null } = {}) {
    let published = null;
    let baseCommit = null;
    if (base) {
        baseCommit = git(repo, ['rev-parse', '--verify', `${base}^{commit}`])?.trim() ?? null;
        published = { mode: 'manual', ref: base };
    } else {
        const remote = githubRepo(git(repo, ['remote', 'get-url', 'origin'])?.trim());
        if (!remote) return { error: 'El repositorio no tiene un remoto de GitHub: no se sabe qué hay publicado.' };
        const release = latestPublication(await fetchReleases(remote));
        if (!release) return { error: `No se pudo leer qué hay publicado en GitHub (${remote.owner}/${remote.repo}): sin conexión o sin releases.` };
        baseCommit = git(repo, ['rev-list', '-1', `--before=${release.uploadedAt}`, 'HEAD'])?.trim() || null;
        published = { mode: 'github', repo: `${remote.owner}/${remote.repo}`, ...release };
    }
    if (!baseCommit) return { error: 'No se encontró el commit de lo publicado en la historia de este repositorio.', published };
    const info = lines(git(repo, ['log', '-1', '--format=%h%x09%ad%x09%s', '--date=short', baseCommit]))[0]?.split('\t') ?? [];
    return {
        published: { ...published, commit: baseCommit, short: info[0] ?? baseCommit.slice(0, 7), date: info[1] ?? null, subject: info.slice(2).join('\t') },
        at: new Date().toISOString(),
        ...describeChanges(repo, baseCommit),
    };
}
