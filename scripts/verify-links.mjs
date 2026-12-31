import { readdir, readFile, stat } from 'node:fs/promises';
import { execFile } from 'node:child_process';
import { join, relative } from 'node:path';
import process from 'node:process';
import { promisify } from 'node:util';
import { reportChecks } from './lib/check-count.mjs';

const root = process.cwd();
const mode = (process.env.LTERMINAL_LINK_CHECK ?? 'strict').toLowerCase();
const requestedPlatform = (process.env.LTERMINAL_LINK_CHECK_PLATFORM ?? process.platform).toLowerCase();
const runtimePlatform = requestedPlatform === 'win32' ? 'windows'
    : requestedPlatform === 'darwin' ? 'macos'
        : requestedPlatform;
const timeoutMs = Math.max(1000, Number(process.env.LTERMINAL_LINK_CHECK_TIMEOUT_MS ?? 8000));
const retries = Math.max(1, Number(process.env.LTERMINAL_LINK_CHECK_RETRIES ?? 2));
// `git ls-remote` necesita abrir una conexión y negociar el protocolo Git;
// no debe compartir el timeout corto de una petición HTTP HEAD/GET.
const gitTimeoutMs = Math.max(timeoutMs, Number(process.env.LTERMINAL_GIT_LINK_CHECK_TIMEOUT_MS ?? 15000));
const gitRetries = Math.max(1, Number(process.env.LTERMINAL_GIT_LINK_CHECK_RETRIES ?? 1));
// Un repositorio que no existe (o privado) hace que GitHub pida credenciales:
// sin esto Git abría Git Credential Manager y su inicio de sesión en el
// navegador en mitad del build, y al vencer el timeout GCM quedaba huérfano con
// «El enlace de cadenas no es válido». La sonda nunca pide credenciales: sin
// ayudantes ni preguntas, Git falla al instante y el enlace cuenta como roto.
const gitNoPromptArgs = ['-c', 'credential.helper=', '-c', 'core.askPass='];
const gitNoPromptEnv = { ...process.env, GIT_TERMINAL_PROMPT: '0', GCM_INTERACTIVE: 'never', GIT_ASKPASS: '', SSH_ASKPASS: '' };
// documentacion/ incluida (13-12): sus enlaces externos también se publican.
const sourceRoots = ['README.md', 'documentacion', 'package.json', 'src-tauri', 'scripts', 'linux', 'windows'];
const ignoredDirectories = new Set(['target', 'node_modules', 'dist', '.git', 'vendor', 'gen']);
// El verificador de registros tiene sus propios reintentos y modo warn; si se
// escanea como documentación volveríamos a consultar las mismas diez URLs y
// duplicaríamos el coste de cada build.
const ignoredFiles = new Set(['Cargo.lock', 'verify-install-sources.mjs', 'test-e2e-url-matcher.mjs']);
// Algunos enlaces aparecen únicamente como destinos de acciones del usuario
// (abrir una página de descargas/documentación). No son artefactos ni fuentes
// necesarias para compilar; se siguen comprobando, pero una caída temporal del
// tercero no puede invalidar una release reproducible.
// ffmpeg.org solo sale en el mensaje que pide instalar ffmpeg a mano: el
// builder lo instala con WinGet. Desde la VM, `fetch` de Node no conectaba con
// él (UND_ERR_CONNECT_TIMEOUT) mientras PowerShell sí, y paraba la release.
// www.7-zip.org es igual: solo sale en dos mensajes de error de
// `windows/build.ps1`, y desde el 02-11 no resuelve ni con 1.1.1.1 ni con 8.8.8.8.
// download.racket-lang.org es la vía de reserva de la acción de Racket (solo si
// WinGet falla), protegida por TLS y por el SHA-256 que publica Racket. El
// 13-12, desde la VM, racket-lang.org (y solo ese dominio) respondía con un
// certificado ajeno («core1.netops.test», autofirmado): la red intercepta ese
// dominio. La instalación fallaría en esa red, nunca instalaría otra cosa.
const nonBlockingHosts = new Set(['codeweavers.com', 'www.codeweavers.com', 'ffmpeg.org', 'www.7-zip.org', 'download.racket-lang.org']);
const execFileAsync = promisify(execFile);
const urlPattern = /https?:\/\/[^\s<>"'`\\]+/g;
const trailingPunctuation = /[),.;:!?\]}]+$/;

async function filesUnder(path) {
    const absolute = join(root, path);
    const metadata = await stat(absolute).catch(() => null);
    if (!metadata) return [];
    if (metadata.isFile()) return [absolute];
    const entries = await readdir(absolute, { withFileTypes: true });
    const files = [];
    for (const entry of entries) {
        if (entry.isDirectory() && ignoredDirectories.has(entry.name)) continue;
        if (entry.isFile() && ignoredFiles.has(entry.name)) continue;
        const child = join(absolute, entry.name);
        if (entry.isDirectory()) files.push(...await filesUnder(relative(root, child)));
        else files.push(child);
    }
    return files;
}

function isDynamic(url) {
    return url.includes('$') || url.includes('{') || url.includes('}') || url.includes('\\');
}

function skipReason(url) {
    if (isDynamic(url)) return 'URL dinámica';
    try {
        const parsed = new URL(url);
        const hostname = parsed.hostname;
        if (hostname === 'localhost'
            || hostname.endsWith('.localhost')
            || hostname.endsWith('.invalid')
            || hostname === '127.0.0.1'
            || hostname === '::1'
            || hostname.includes('*')
            || hostname.endsWith('.example')
            || url.includes('@')
            || parsed.port !== '') return 'host local o URL no verificable';
        // Dominios reservados para ejemplos y pruebas (RFC 2606 y 6761): los
        // tests de enlaces clicables los usan como URL de muestra.
        if (/(?:^|\.)example\.(?:com|net|org)$/u.test(hostname) || hostname.endsWith('.test')) return 'dominio reservado para ejemplos';
        // Fragmentos que no llegan a un dominio completo («https://ex» o
        // «https://xn--» en los tests que trocean una URL): no son enlaces.
        if (!hostname.includes('.') || hostname.endsWith('-')) return 'fragmento sin dominio completo';
        // Valores deliberadamente falsos usados por los tests de
        // validación de GitHub, no enlaces de producción.
        if (hostname === 'github.com' && (/^\/(x|owner)(\/|$)/.test(parsed.pathname))) return 'fixture de validación';
        if (hostname === 'objects.githubusercontent.com' && parsed.pathname.startsWith('/x')) return 'fixture de validación';
        // El esquema lo usa el editor/validador de JSON, no la compilación ni
        // la aplicación. Su disponibilidad externa no debe bloquear un build.
        if (hostname === 'schema.tauri.app') return 'esquema externo no necesario para compilar';
        // AUR solo es una fuente de instalación de Linux/Arch. En Windows la
        // aplicación puede mostrar acciones WSL, pero la build nativa no usa
        // este repositorio; WSL ejecuta su propio check dentro de Linux.
        if (hostname === 'aur.archlinux.org' && runtimePlatform !== 'linux') return 'fuente AUR exclusiva de Linux';
        return null;
    } catch {
        return 'URL inválida';
    }
}

function isNonBlockingExternal(url) {
    try {
        return nonBlockingHosts.has(new URL(url).hostname.toLowerCase());
    } catch {
        return false;
    }
}

function isLinkCheckIgnored(content, index) {
    const lineStart = content.lastIndexOf('\n', index - 1) + 1;
    const lineEnd = content.indexOf('\n', index) === -1 ? content.length : content.indexOf('\n', index);
    const previousLineEnd = lineStart > 0 ? lineStart - 1 : 0;
    const previousLineStart = previousLineEnd > 0 ? content.lastIndexOf('\n', previousLineEnd - 1) + 1 : 0;
    const currentLine = content.slice(lineStart, lineEnd);
    const previousLine = content.slice(previousLineStart, previousLineEnd);
    return /link-check:\s*ignore/i.test(currentLine) || /link-check:\s*ignore/i.test(previousLine);
}

function networkErrorText(error) {
    if (error?.name === 'AbortError') return `timeout de ${timeoutMs} ms`;
    const code = error?.cause?.code;
    return code ? `${error.message} (${code})` : error.message;
}

async function request(url, method, timeout = timeoutMs) {
    const controller = new AbortController();
    const timer = setTimeout(() => controller.abort(), timeout);
    try {
        const response = await fetch(url, {
            method,
            redirect: 'follow',
            signal: controller.signal,
            headers: {
                'user-agent': 'LTerminal-link-check/1.0',
                ...(method === 'GET' ? { range: 'bytes=0-0' } : {}),
            },
        });
        await response.body?.cancel();
        return { status: response.status, finalUrl: response.url };
    } finally {
        clearTimeout(timer);
    }
}

async function checkUrl(url) {
    if (url.endsWith('.git')) {
        let lastError = 'git ls-remote falló';
        for (let attempt = 1; attempt <= gitRetries; attempt += 1) {
            try {
                await execFileAsync('git', [...gitNoPromptArgs, 'ls-remote', '--exit-code', url, 'HEAD'],
                    { timeout: gitTimeoutMs, env: gitNoPromptEnv, windowsHide: true });
                return { ok: true, status: 200, method: 'git ls-remote', finalUrl: url, attempt };
            } catch (error) {
                lastError = error?.killed ? `timeout de ${gitTimeoutMs} ms` : 'git ls-remote falló';
                if (attempt < gitRetries) await new Promise((resolve) => setTimeout(resolve, 500 * attempt));
            }
        }
        // Un timeout del transporte Git puede ser una ruta/proxy/firewall
        // lento aunque el enlace HTTPS equivalente esté vivo. Se informa como
        // aviso para no bloquear una release por una sonda externa; un error
        // de Git distinto de timeout sigue siendo fallo estricto.
        return { ok: false, warning: lastError.startsWith('timeout'), status: 0, error: lastError };
    }
    let lastError = 'sin respuesta';
    for (let attempt = 1; attempt <= retries; attempt += 1) {
        for (const method of ['HEAD', 'GET']) {
            try {
                const response = await request(url, method);
                if (response.status >= 200 && response.status < 400) {
                    return { ok: true, status: response.status, method, finalUrl: response.finalUrl, attempt };
                }
                if (response.status === 401 || response.status === 403) {
                    return { ok: false, warning: true, status: response.status, method, finalUrl: response.finalUrl, attempt, error: 'requiere autorización' };
                }
                lastError = `HTTP ${response.status}`;
            } catch (error) {
                lastError = networkErrorText(error);
            }
        }
        if (attempt < retries) await new Promise((resolve) => setTimeout(resolve, 250 * attempt));
    }
    // Todos los intentos agotaron el plazo: un servidor lento (ffmpeg.org tardó
    // más de 8 s una vez en la build final de la VM y paró la release) recibe
    // un último GET con el triple de plazo antes de darse por caído.
    if (lastError.startsWith('timeout') || /CONNECT_TIMEOUT|ETIMEDOUT/u.test(lastError)) {
        try {
            const response = await request(url, 'GET', timeoutMs * 3);
            if (response.status >= 200 && response.status < 400) {
                return { ok: true, status: response.status, method: 'GET', finalUrl: response.finalUrl, attempt: retries + 1 };
            }
            lastError = `HTTP ${response.status}`;
        } catch (error) {
            lastError = error?.name === 'AbortError' ? `timeout de ${timeoutMs * 3} ms` : networkErrorText(error);
        }
    }
    // Un 5xx tras agotar los intentos indica indisponibilidad temporal del
    // servidor/proxy, no una URL rota. Se informa, pero no se bloquea una
    // compilación reproducible por un incidente remoto.
    const status = Number(lastError.match(/^HTTP (5\d\d)$/)?.[1] ?? 0);
    return { ok: false, warning: status >= 500, status, error: lastError };
}

// Autocomprobación de las reglas de omisión: los ejemplos se omiten y un
// enlace real se sigue comprobando.
for (const [url, skipped] of [
    ['https://example.com/a?b=1', true], ['https://docs.example.org/x', true], ['https://app.test/', true],
    ['https://ex', true], ['https://xn--', true], ['https://github.com/Darkeiser003/Tools', false],
]) {
    if (Boolean(skipReason(url)) !== skipped) {
        console.error(`verify-links: la regla de omisión falla con ${url}`);
        process.exit(1);
    }
}

const files = (await Promise.all(sourceRoots.map(filesUnder))).flat();
const locations = new Map([
    ['https://github.com', ['manifesto de enlaces críticos']],
    ['https://api.github.com', ['manifesto de enlaces críticos']],
]);
const skipped = new Map();
for (const file of files) {
    const content = await readFile(file, 'utf8').catch(() => '');
    for (const match of content.matchAll(urlPattern)) {
        // Una coma en el dominio separa una lista (GOPROXY: «https://x,direct»).
        const url = match[0].replace(/^(https?:\/\/[^/,]+),.*$/u, '$1').replace(trailingPunctuation, '');
        const reason = skipReason(url);
        if (reason || isLinkCheckIgnored(content, match.index)) {
            if (reason && reason !== 'URL dinámica' && reason !== 'host local o URL no verificable') skipped.set(url, reason);
            continue;
        }
        const list = locations.get(url) ?? [];
        list.push(relative(root, file));
        locations.set(url, list);
    }
}

const urls = [...locations.keys()].sort();
if (mode === 'off') {
    console.warn(`Enlaces: comprobación desactivada; ${urls.length} URLs encontradas (${skipped.size} omitidas por contexto).`);
    process.exit(0);
}

console.log(`Enlaces: comprobando ${urls.length} URLs (${mode}, plataforma ${runtimePlatform}, HTTP ${timeoutMs} ms/${retries} intentos, Git ${gitTimeoutMs} ms/${gitRetries} intentos)...`);
if (skipped.size > 0) {
    for (const [url, reason] of skipped) console.log(`  ↷ omitido: ${url} — ${reason}`);
}
const results = [];
let next = 0;
const workers = Array.from({ length: Math.min(6, urls.length) }, async () => {
    while (next < urls.length) {
        const index = next;
        next += 1;
        results[index] = await checkUrl(urls[index]);
    }
});
await Promise.all(workers);

const failures = [];
const warnings = [];
for (let index = 0; index < urls.length; index += 1) {
    const url = urls[index];
    const result = results[index];
    const where = [...new Set(locations.get(url))].join(', ');
    if (result.ok) console.log(`  ✔ ${result.status} ${url} [${where}]`);
    else if (result.warning) {
        warnings.push({ url, where, result });
        console.warn(`  ⚠ ${result.status} ${url} — ${result.error} [${where}]`);
    } else if (isNonBlockingExternal(url)) {
        // El enlace sigue siendo visible en el informe para detectar cambios,
        // pero su disponibilidad no es un requisito del binario.
        const softResult = { ...result, warning: true, error: `fuente externa no crítica: ${result.error}` };
        warnings.push({ url, where, result: softResult });
        console.warn(`  ⚠ ${result.status} ${url} — ${softResult.error} [${where}]`);
    } else {
        failures.push({ url, where, result });
        console.error(`  ✘ ${result.error} ${url} [${where}]`);
    }
}

console.log(`Enlaces: ${urls.length - failures.length - warnings.length} OK, ${warnings.length} avisos, ${failures.length} fallos.`);
reportChecks(urls.length - failures.length - warnings.length);
if (failures.length > 0 && mode === 'strict') {
    console.error('Enlaces: el build se detiene porque hay URLs inaccesibles.');
    console.error('Enlaces: usa LTERMINAL_LINK_CHECK=warn para diagnosticar sin bloquear un build offline.');
    process.exit(1);
}
if (failures.length > 0) console.warn('Enlaces: hay URLs inaccesibles, pero el build continúa por modo warn.');
