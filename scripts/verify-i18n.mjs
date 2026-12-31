import fs from 'node:fs';
import path from 'node:path';
import { parse } from 'svelte/compiler';
import { INSTALLER_SETTINGS_FILE, INSTALLER_STRINGS_FILE, installerSettings, installerStrings } from './installer-strings.mjs';
import { reportChecks } from './lib/check-count.mjs';

const root = process.cwd();
const components = path.join(root, 'src', 'components');
const localesDir = path.join(root, 'src-tauri', 'locales');
const localeFiles = fs.readdirSync(localesDir).filter((file) => file.endsWith('.json')).sort();
const catalogs = Object.fromEntries(localeFiles.map((file) => [file, JSON.parse(fs.readFileSync(path.join(localesDir, file), 'utf8'))]));
const spanish = catalogs['es.json'];
const errors = [];
const frontendFiles = [
    ...fs.readdirSync(components)
        .filter((name) => name.endsWith('.svelte'))
        .map((name) => path.join(components, name)),
    path.join(root, 'src', 'App.svelte'),
];

if (!spanish) errors.push('Falta src-tauri/locales/es.json');

const usedKeys = new Set();
// Una clave, un texto: dos usos de la misma clave con respaldos distintos
// significan dos textos distintos, y el catálogo solo guarda uno. Así salía
// «en línea» a secas en Integración › sudo de Windows en vez de la frase
// (15-12): `settings.windowsSudoInline` era a la vez palabra y frase.
const fallbacksByKey = new Map();
function collectFallbacks(source, file) {
    for (const match of source.matchAll(/(?:\.tp?|\btranslated|\bt|failed_t)\(\s*(["'])([\w.-]+)\1\s*,\s*(?:&\[[\s\S]*?\],\s*)?(["'])((?:\\.|(?!\3)[\s\S])*)\3/g)) {
        const text = match[4].replace(/\\\r?\n\s*/g, '').replace(/\\(["'])/g, '$1');
        const seen = fallbacksByKey.get(match[2]) ?? new Map();
        if (!seen.has(text)) seen.set(text, path.relative(root, file));
        fallbacksByKey.set(match[2], seen);
    }
}
for (const file of frontendFiles) {
    const source = fs.readFileSync(file, 'utf8');
    for (const match of source.matchAll(/(?:app\s*\.t|translated)\(\s*(?:[\w.?!]+\s*\?\s*['"]([^'"]+)['"]\s*:\s*)?['"]([^'"]+)['"]/g)) {
        for (const key of [match[1], match[2]]) if (key) usedKeys.add(key);
    }
    collectFallbacks(source, file);
}
for (const [key, seen] of fallbacksByKey) {
    if (seen.size > 1) {
        errors.push(`${key} se usa con ${seen.size} textos distintos: ${[...seen].map(([text, file]) => `«${text}» (${file})`).join(' · ')}. Cada texto necesita su clave.`);
    }
}

// Los módulos de `src/lib` reciben el traductor como parámetro (son puros para
// probarlos en Node) y declaran sus claves como `labelKey`/`descriptionKey` o
// llamadas `t('…')`. Sin este escaneo una clave de la paleta de comandos o de
// un atajo podía faltar en el catálogo y verse solo el texto de respaldo.
for (const relative of ['src/lib/settings-tabs.ts', 'src/lib/command-palette.ts', 'src/lib/shortcuts.ts', 'src/lib/first-steps.ts', 'src/lib/windows-integration.ts']) {
    const source = fs.readFileSync(path.join(root, relative), 'utf8');
    for (const match of source.matchAll(/(?:labelKey|descriptionKey):\s*'([^']+)'|\bt\(\s*'([^']+)'|\['((?:settings|integration)\.[^']+)', /g)) {
        usedKeys.add(match[1] ?? match[2] ?? match[3]);
    }
}
// Los grupos de la tabla de tipos de archivo, y el de las que añade el usuario.
const fileGroups = [...fs.readFileSync(path.join(root, 'src-tauri/src/scripts/runners.rs'), 'utf8')
    .matchAll(/Group::\w+ => "([a-z]+)"/g)].map((match) => match[1]);
if (fileGroups.length === 0) errors.push('No se encuentran los grupos de tipos de archivo en runners.rs');
for (const group of [...fileGroups, 'custom']) usedKeys.add(`settings.assocGroup.${group}`);
// Lo que la Biblioteca enseña y no ejecuta ninguna orden de la tabla.
const fileTypes = fs.readFileSync(path.join(root, 'src-tauri/src/scripts/types.rs'), 'utf8');
const resourceIds = [...fileTypes.matchAll(/(?:Resource \{ id: |BINARIES: &str = |^ {4}\()"([a-z-]+)"/gm)].map((match) => match[1]);
if (resourceIds.length === 0) errors.push('No se encuentran los tipos de archivo de types.rs');
for (const id of resourceIds) usedKeys.add(`scripts.filter.${id}.label`);

const backendKeys = new Set();
function walkRust(directory) {
    for (const entry of fs.readdirSync(directory, { withFileTypes: true })) {
        const fullPath = path.join(directory, entry.name);
        if (entry.isDirectory()) walkRust(fullPath);
        else if (entry.name.endsWith('.rs')) {
            const source = fs.readFileSync(fullPath, 'utf8');
            for (const match of source.matchAll(/\.(?:t|tp)\(\s*"([^"]+)"/g)) backendKeys.add(match[1]);
            if (!/tests?\.rs$/.test(entry.name)) collectFallbacks(source.split('#[cfg(test)]')[0], fullPath);
        }
    }
}
walkRust(path.join(root, 'src-tauri', 'src'));

// Estas acciones de Windows se construyen manualmente y se traducen por su ID
// en `InstallAction::translated`; el escaneo de llamadas `.t()` no puede ver
// esas claves dinámicas. Mantenerlas explícitas evita que una nueva acción
// vuelva a mostrar español en inglés sin que el chequeo lo detecte.
const dynamicActionIds = [
    'windows-hyperv-enable',
    'windows-vmp-enable',
    'windows-sandbox-enable',
    'windows-hyperv-check',
    // 15-12: actualizar por origen y lo que quita lo que se pone.
    'upgrade-everything',
    'msstore-upgrade',
    'choco-upgrade-all',
    'scoop-update-all',
    'official-upgrade',
    // 23-12: una acción por origen del aviso (ESTANDARIZAR).
    'pip-upgrade',
    'npm-upgrade',
    'rustup-upgrade',
    'cargo-upgrade',
    'pipx-upgrade',
    'dotnet-upgrade',
    'composer-upgrade',
    'ghcup-upgrade',
    'msys2-upgrade',
    'flatpak-update',
    'snap-refresh',
    'aur-update',
    'mas-upgrade',
    'wsl-disable',
    'windows-hyperv-disable',
    'windows-vmp-disable',
    'windows-sandbox-disable',
    'windows-ghcup-uninstall',
    'windows-composer-uninstall',
    'windows-ruby-devkit-uninstall',
    'psreadline-predictions-uninstall',
    'brew-uninstall',
];
for (const id of dynamicActionIds) {
    for (const field of ['label', 'shortLabel']) {
        const key = `action.${id}.${field}`;
        if (!(key in spanish)) errors.push(`La acción dinámica usa «${key}», pero no existe en el catálogo español`);
    }
}

for (const id of ['system', 'host', 'kernel', 'environment', 'motherboard', 'cpu', 'gpu', 'memory', 'storage', 'uptime', 'datetime']) {
    const labelKey = id === 'host' ? 'banner.pc' : `banner.${id}`;
    if (!(labelKey in spanish)) errors.push(`La etiqueta dinámica usa «${labelKey}», pero no existe en el catálogo español`);
    const key = `settings.banner.${id}.description`;
    if (!(key in spanish)) errors.push(`La descripción dinámica usa «${key}», pero no existe en el catálogo español`);
}

for (const key of usedKeys) {
    if (!(key in spanish)) errors.push(`La interfaz usa «${key}», pero no existe en el catálogo español`);
}
for (const key of backendKeys) {
    // Esta clave solo aparece en las pruebas que comprueban el comportamiento
    // deliberado de una traducción desconocida.
    if (key !== 'clave.que.no.existe' && !(key in spanish)) {
        errors.push(`El backend usa «${key}», pero no existe en el catálogo español`);
    }
}

const expectedKeys = Object.keys(spanish).sort();
for (const [file, catalog] of Object.entries(catalogs)) {
    const actualKeys = Object.keys(catalog).sort();
    if (JSON.stringify(actualKeys) !== JSON.stringify(expectedKeys)) {
        const missing = expectedKeys.filter((key) => !(key in catalog));
        const extra = actualKeys.filter((key) => !(key in spanish));
        if (missing.length) errors.push(`${file}: faltan claves: ${missing.join(', ')}`);
        if (extra.length) errors.push(`${file}: sobran claves: ${extra.join(', ')}`);
    }
}

// Lo que en el catálogo parece formato, en pantalla se lee tal cual: «dev\\ngs=git
// status» en Alias y órdenes entre acentos graves en Ajustes (26-12).
for (const [file, catalog] of Object.entries(catalogs)) {
    for (const [key, text] of Object.entries(catalog)) {
        if (/\\n|`|&#\d+;|\*\*/u.test(text)) errors.push(`${file}: «${key}» enseñaría su formato: ${String(text).slice(0, 90)}`);
    }
}

// Las variables de cada texto son las mismas en los 15 idiomas y en el código:
// si no, se lee «{count} scripts» tal cual o se pierde el dato (26-12).
const variables = (text) => [...new Set([...String(text ?? '').matchAll(/\{(\w+)\}/g)].map((match) => match[1]))].sort().join(', ');
for (const key of expectedKeys) {
    const expected = variables(spanish[key]);
    for (const [file, catalog] of Object.entries(catalogs)) {
        if (key in catalog && variables(catalog[key]) !== expected) {
            errors.push(`${file}: «${key}» no lleva las mismas variables que en español (${variables(catalog[key])} != ${expected})`);
        }
    }
    for (const [text, file] of fallbacksByKey.get(key) ?? []) {
        if (variables(text) !== expected) {
            errors.push(`${file}: «${key}» no lleva las mismas variables que su texto en español (${variables(text)} != ${expected})`);
        }
    }
}

// Estas claves aparecieron en todos los catálogos copiadas literalmente desde
// español. La paridad de claves no detecta ese fallo: se protege expresamente
// el bloque dinámico del banner y el error de arranque, visibles antes de que
// el usuario pueda corregir nada.
const criticalLocalizedKeys = [
    'startup.errorTitle',
    'settings.bannerSections',
    'settings.bannerSectionsHint',
    'settings.bannerFull',
    'settings.bannerCompact',
    'terminal.quickActionsStatus',
    'terminal.replMissing',
    'terminal.helpFallback',
    'terminal.internalCommands',
    'update.packagesAvailable',
    // «Paleta de comandos» es igual en portugués: se vigilan frases largas.
    'palette.placeholder',
    'palette.rejected.draft',
    'settings.shortcutCommandPalette',
];
for (const [file, catalog] of Object.entries(catalogs)) {
    if (file === 'es.json') continue;
    for (const key of criticalLocalizedKeys) {
        if (catalog[key] === spanish[key]) errors.push(`${file}: «${key}» sigue copiada del catálogo español`);
    }
}
for (const catalog of Object.values(catalogs)) {
    for (const id of ['system', 'host', 'kernel', 'environment', 'motherboard', 'cpu', 'gpu', 'memory', 'storage', 'uptime', 'datetime']) {
        if (`settings.banner.${id}` in catalog) errors.push(`La etiqueta duplicada settings.banner.${id} debe reutilizar banner.*`);
    }
}

// Los atributos visibles no pueden saltarse el catálogo. Los ejemplos de
// datos, rutas, comandos y nombres propios se excluyen porque no son UI.
const hardcodedUi = [
    ['src/components/Panel.svelte', /title="[A-Za-zÁÉÍÓÚáéíóúÑñ]/],
    ['src/components/Toolbar.svelte', /title="[A-Za-zÁÉÍÓÚáéíóúÑñ]/],
    ['src/components/ScriptsPanel.svelte', /title="[A-Za-zÁÉÍÓÚáéíóúÑñ]/],
    // Los placeholders que contienen comandos (p. ej. `serve=npm run dev`)
    // son ejemplos ejecutables, no texto de interfaz.
    ['src/components/SettingsPanel.svelte', /aria-label="[A-Za-zÁÉÍÓÚáéíóúÑñ]/],
];
for (const [relative, pattern] of hardcodedUi) {
    const source = fs.readFileSync(path.join(root, relative), 'utf8');
    if (pattern.test(source)) errors.push(`${relative}: contiene texto visible hardcodeado fuera de app.t()`);
}

for (const file of fs.readdirSync(components).filter((name) => name.endsWith('.svelte'))) {
    const relative = `src/components/${file}`;
    const source = fs.readFileSync(path.join(components, file), 'utf8');
    if (/toLocaleLowerCase\(\s*['"]es['"]\s*\)|localeCompare\([^\n]*['"]es['"]/.test(source)) {
        errors.push(`${relative}: fuerza reglas de ordenación/búsqueda españolas en vez del idioma activo`);
    }
}

const terminalPane = fs.readFileSync(path.join(components, 'TerminalPane.svelte'), 'utf8');
for (const line of terminalPane.split('\n').filter((item) => /term\?\.writeln\(/.test(item))) {
    if (!line.includes('app.t(') && !line.includes('translated(')) {
        errors.push(`src/components/TerminalPane.svelte: salida interna sin traducir: ${line.trim()}`);
    }
}
// Las respuestas de las órdenes internas (`:theme`, `:panel`…) pasan por
// `writeInternal`, que las envuelve en una clave genérica: el control de
// `writeln` de arriba no las veía y salieron en español en los 15 idiomas
// hasta el 12-12. Un texto literal con palabras tiene que ir por el catálogo;
// lo que queda tras quitar las interpolaciones son datos (ids, valores).
for (const [index, line] of terminalPane.split('\n').entries()) {
    if (!line.includes('writeInternal(') || /function writeInternal/.test(line)) continue;
    if (/app\.t\(|translated\(|usage\(|hiddenPanelMessage\(/.test(line)) continue;
    const literal = line.slice(line.indexOf('writeInternal(') + 'writeInternal('.length).replace(/\$\{[^}]*\}?/g, '');
    if (/\p{L}{3,}/u.test(literal.replace(/\\[rn]/g, ''))) {
        errors.push(`src/components/TerminalPane.svelte:${index + 1}: respuesta interna sin traducir: ${line.trim()}`);
    }
}
if (/\.toLocaleLowerCase\(/.test(terminalPane.replace(/\/\/[^\n]*/g, ''))) {
    errors.push('src/components/TerminalPane.svelte: los verbos ASCII internos no pueden depender del locale del sistema');
}

// Los errores fijos de los paneles cruzan IPC y llegan directamente a la
// interfaz; si se dejan como `ActionResult::failed("...")`, el idioma del
// backend puede quedarse en español aunque el usuario haya elegido otro.
for (const relative of ['src-tauri/src/app/panel_commands.rs', 'src-tauri/src/projects/commands.rs']) {
    const source = fs.readFileSync(path.join(root, relative), 'utf8').split('#[cfg(test)]')[0];
    if (/ActionResult::failed\(\s*"/.test(source)) {
        errors.push(`${relative}: contiene un error fijo de panel sin Translator`);
    }
}

// Un texto igual al español en otro idioma suele ser un olvido, pero también hay
// nombres propios y palabras que coinciden de verdad. Lo revisado está en
// Un atajo que se cambia en Ajustes no va escrito en un texto: `{shortcutNewTab}`
// enseña el que tiene el usuario (27-12: cinco botones decían el de fábrica).
// Menos donde se dice que es el de fábrica o un ejemplo.
const factoryShortcuts = new Set([...fs.readFileSync(path.join(root, 'src-tauri/default_settings.toml'), 'utf8')
    .matchAll(/^shortcut\w+ = "([^"]+)"/gmu)].map((match) => match[1].toLowerCase()));
if (factoryShortcuts.size < 20) errors.push('No se han leído los atajos de fábrica: esta comprobación no miraría nada');
const spokenShortcuts = new Set(['settings.terminalOnlyModeHint', 'terminal.cmd.keysUsage']);
const keyNames = { strg: 'ctrl', umschalt: 'shift', maj: 'shift', '\\': 'backslash', '=': 'equal', '-': 'minus' };
const texts = [
    ...Object.entries(catalogs).flatMap(([file, catalog]) => Object.entries(catalog).map(([key, text]) => [file, key, text])),
    ...[...fallbacksByKey].flatMap(([key, seen]) => [...seen.keys()].map((text) => ['respaldo', key, text])),
];
for (const [file, key, text] of texts) {
    if (spokenShortcuts.has(key)) continue;
    for (const [combo] of String(text).matchAll(/(?:Ctrl|Strg|Alt)\+(?:(?:Alt|Shift|Umschalt|Maj)\+)*(?:[A-Z][a-z]+|\S)/gu)) {
        const plain = combo.toLowerCase().replace(/[^+]+(?=\+)|[^+]+$/gu, (part) => keyNames[part] ?? part);
        if (factoryShortcuts.has(plain)) errors.push(`${file}: ${key} lleva escrito ${combo}; pon {shortcut…} para enseñar el del usuario`);
    }
}

// `i18n-identical-allowlist.json`: `all` vale para todos y el resto por idioma.
// `englishDebt` fija cuántos textos siguen copiados del inglés: puede bajar, no subir.
const identicalAllowlist = JSON.parse(fs.readFileSync(path.join(root, 'scripts', 'i18n-identical-allowlist.json'), 'utf8'));
const english = catalogs['en.json'] ?? {};
for (const [file, catalog] of Object.entries(catalogs)) {
    if (file === 'es.json') continue;
    const id = file.slice(0, -'.json'.length);
    const allowed = new Set([...identicalAllowlist.all, ...(identicalAllowlist[id] ?? [])]);
    const identical = expectedKeys.filter((key) => catalog[key] === spanish[key]);
    for (const key of identical) {
        if (!allowed.has(key)) errors.push(`${file}: «${key}» sigue en español; tradúcelo o revísalo en scripts/i18n-identical-allowlist.json`);
    }
    for (const key of identicalAllowlist[id] ?? []) {
        if (catalog[key] !== spanish[key]) errors.push(`${file}: «${key}» ya no es igual al español; quítalo de scripts/i18n-identical-allowlist.json`);
    }
    if (id === 'en') continue;
    const copied = expectedKeys.filter((key) => catalog[key] === english[key] && english[key] !== spanish[key]).length;
    const debt = identicalAllowlist.englishDebt[id] ?? 0;
    if (copied > debt) errors.push(`${file}: ${copied} textos copiados del inglés, por encima de los ${debt} conocidos`);
}

// Una frase en español escrita a pelo en un componente se queda en español en los
// otros 14 idiomas: «Abrir …» en los REPL fijados y siete mensajes de LTools
// (26-12). Vale la que pasa por `t()`, la que es el respaldo de una clave (está
// tal cual en el catálogo) y lo que va al registro o a una excepción.
const spanishTexts = new Set(Object.values(spanish).flatMap((text) => String(text).split(/\{\w+\}/u)).map((text) => text.trim()));
// Identificadores internos y lo que se contesta al agente de IA, que no se ve.
const notShown = new Set(['ya-en-el-perfil', 'Aquí', 'Español']);
const agentReplies = /No hay una pestaña de shell libre|^No se pudo lanzar la acción|» en la pestaña «|el usuario ve su progreso ahí|^La pestaña «|no tiene el prompt libre|inténtalo en un momento|^en la pestaña «|^El usuario no lo permitió/u;
const looksSpanish = (text) => /[áéíóúñ¿¡]/iu.test(text)
    || (text.match(/\b(no|se|el|la|de|del|en|los|las|un|una|para|con|por|que|tu|sin|ya|abrir|cerrar)\b/giu) ?? []).length >= 2;
for (const file of frontendFiles.filter((name) => name.endsWith('.svelte') && !name.endsWith('PreviewApp.svelte'))) {
    const source = fs.readFileSync(file, 'utf8');
    const visit = (node, attribute) => {
        if (!node || typeof node !== 'object') return;
        if (Array.isArray(node)) return node.forEach((child) => visit(child, attribute));
        if (node.type === 'Comment') return;
        // Svelte quita el espacio del borde de una etiqueta: «WTerminal· falta mysh» (26-12).
        if (node.type === 'Fragment' && /^[ \t]+\S/u.test(node.nodes[0]?.type === 'Text' ? node.nodes[0].raw : '')) {
            errors.push(`${path.relative(root, file)}:${source.slice(0, node.nodes[0].start).split('\n').length}: el espacio inicial no se verá; ponlo como {" "}`);
        }
        if (/^(?:Call|New)Expression$/u.test(node.type)
            // `t('clave', 'respaldo')` y las funciones que la envuelven.
            && ([node.arguments[0], node.arguments[0]?.consequent].some((key) => key?.value in spanish)
                || /^console\.|reportFrontendError|^perf\.|^Error$/u.test(source.slice(node.callee.start, node.callee.end)))) return;
        if (node.type === 'Attribute' && node.name === 'class') return;
        const text = node.type === 'Literal' && typeof node.value === 'string' ? node.value
            : node.type === 'TemplateElement' ? node.value.raw
                : node.type === 'Text' ? node.data : null;
        if (text === null) {
            // `title={\`Abrir ${nombre}\`}`: una sola palabra también se ve.
            const shown = attribute || (node.type === 'Attribute' && /^(?:title|aria-label|placeholder|data-tip|alt)$/u.test(node.name));
            for (const [name, child] of Object.entries(node)) {
                if (!['parent', 'metadata', 'loc', 'start', 'end', 'type', 'css', 'comments', 'leadingComments', 'trailingComments'].includes(name)) visit(child, shown);
            }
            return;
        }
        const clean = text.trim();
        if ((looksSpanish(clean) || (attribute && /^(?:abrir|cerrar|quitar|borrar|mover|copiar|guardar|buscar|ejecutar)\b/iu.test(clean)))
            && (attribute || !spanishTexts.has(clean)) && !notShown.has(clean) && !agentReplies.test(clean)) {
            errors.push(`${path.relative(root, file)}:${source.slice(0, node.start).split('\n').length}: «${clean.slice(0, 90)}» no pasa por el traductor`);
        }
    };
    const tree = parse(source, { modern: true });
    for (const part of [tree.instance, tree.module, tree.fragment]) visit(part, false);
}

// Los mensajes que redacta Rust sin clave se traducen al llegar a la interfaz
// (`messageTranslator`), con las frases de `locales/messages/`: hasta el 27-12
// todo error salía en español con cualquier idioma.
// Fuera: lo que tiene otro catálogo o su propio texto por idioma (acciones,
// ayuda, guía de los agentes) y lo que no llega a la interfaz (la línea de
// órdenes, los registros y los procesos que corren sin ventana).
// Los textos del instalador salen de aquí mismo.
if (fs.readFileSync(INSTALLER_STRINGS_FILE, 'utf8').replaceAll('\r\n', '\n') !== installerStrings()
    || fs.readFileSync(INSTALLER_SETTINGS_FILE, 'utf8').replaceAll('\r\n', '\n') !== installerSettings()) {
    errors.push('src-tauri/windows/installer/strings.nsh o settings.nsh no están al día: node scripts/installer-strings.mjs');
}

// Acentos rotos: un archivo guardado con otra codificación.
for (const base of ['src', 'src-tauri/src', 'src-tauri/locales', 'src-tauri/windows', 'scripts', 'tests']) {
    for (const file of fs.readdirSync(path.join(root, base), { recursive: true })) {
        if (!/\.(?:rs|ts|svelte|mjs|json|toml|ps1|nsh|nsi|html|css|sh)$/u.test(file)) continue;
        const lines = fs.readFileSync(path.join(root, base, file), 'utf8').split('\n');
        const broken = lines.findIndex((line) => /\u00c3[\u0080-\u00bf]|\u00e2\u20ac/u.test(line));
        if (broken >= 0) errors.push(`${base}/${file}:${broken + 1}: acentos rotos`);
    }
}

const notMessages = /^(?:packages\/(?:actions|aliases|command_not_found|descriptions)|environments\/(?:agent_guide|ai\.rs)|terminal\/(?:aliases|console_ui|shell_)|platform\/(?:windows\/(?:handoff|webview2)|handoff_banner|shell_|first_run|default_terminal)|config\/(?:i18n|preferences)|app\/open_contract|scripts\/(?:runners|types)|platform\/desktop_entry)/u;
const scriptCode = /Write-Host|\$wt|powershell -|sh -c|^#|-ErrorAction|\(-not|Remove-Item|^\s*\$|Contexto de WTerminal|petición del usuario|^Ver versión$|^[\w-]+: \{\}$/u;
const messagesFile = path.join(localesDir, 'messages', 'en.json');
const messages = JSON.parse(fs.readFileSync(messagesFile, 'utf8'));
const placeholders = (text) => text.split('{}').length;
for (const [phrase, text] of Object.entries(messages)) {
    if (!text || placeholders(phrase) !== placeholders(text)) errors.push(`messages/en.json: «${phrase}» no lleva los mismos huecos en inglés`);
}
const programTexts = JSON.parse(fs.readFileSync(path.join(localesDir, 'actions', 'en.json'), 'utf8'));
const withKey = new Set([...fallbacksByKey.values()].flatMap((texts) => [...texts.keys()]));
const written = new Set();
const rustSources = path.join(root, 'src-tauri', 'src');
for (const relative of fs.readdirSync(rustSources, { recursive: true }).map((name) => name.replaceAll('\\', '/'))) {
    if (!relative.endsWith('.rs') || /(?:^|\/)tests?(?:\/|\.rs)|_tests\.rs|shell_probe\//u.test(relative)) continue;
    const source = fs.readFileSync(path.join(rustSources, relative), 'utf8')
        // Una comilla suelta (`'"'`) no abre ningún texto.
        .replace(/'\\?"'/gu, "' '")
        // Las pruebas, cada una con su bloque: hay archivos con código detrás.
        .replace(/^( *)#\[cfg\((?:all\()?test\b[^\n]*\n(?:\1#\[[^\n]*\n)*\1\S[^\n]*(?:;\n|\{\n[\s\S]*?\n\1\}\n)/gmu, '')
        .replace(/^\s*\/\/.*$/gmu, '')
        .replace(/(?:log_\w+|expect|panic|unreachable|assert\w*)!?\(\s*"(?:[^"\\]|\\[\s\S])*"/gu, '');
    for (const match of source.matchAll(/"((?:[^"\\]|\\[\s\S])*)"/gu)) {
        const text = match[1].replace(/\\\r?\n\s*/gu, '').replace(/\\(["\\])/gu, '$1').replace(/\\t/gu, '\t')
            .replace(/\{\{|\}\}/gu, (brace) => brace[0]).replace(/\{[\w.:]*\}/gu, '{}');
        written.add(text);
        if (notMessages.test(relative) || !/ /u.test(text) || /\n|\t|\\n/u.test(text) || scriptCode.test(text) || !/\p{L}{3}/u.test(text)) continue;
        const before = source.slice(Math.max(0, match.index - 400), match.index);
        // Con su clave delante, es el respaldo de un texto del catálogo.
        if (/"[\w-]+\.[\w.-]+"\s*,\s*(?:&\[(?:(?!"\s*,\s*&\[)[\s\S])*\]\s*,\s*)?$/u.test(before)) continue;
        const failure = /(?:\bErr\(|\bok_or\(|\bok_or_else\(\|\|\s*|\bmap_err\(\|\w*\|\s*|\b(?:message|error|reason):\s*(?:Some\()?)\s*(?:format!\(\s*)?$/u.test(before);
        if ((failure || (looksSpanish(text) && !withKey.has(text))) && !(text in messages) && !(text in programTexts)) {
            errors.push(`${relative}:${source.slice(0, match.index).split('\n').length}: «${text}» no está en locales/messages/en.json`);
        }
    }
}
// Los títulos y estados que GitHub no escribe: palabras sueltas o sin acentos,
// que la búsqueda de arriba no reconoce como español.
{
    const admin = fs.readFileSync(path.join(rustSources, 'projects', 'gh_admin.rs'), 'utf8').replaceAll('\r', '');
    const rows = admin.slice(admin.indexOf('pub fn parse_list('), admin.indexOf('\nfn note_for('));
    const ours = [...rows.matchAll(/title: "([^"]+)"|(?:\{|=>)\s*(?:Some\()?"([^"]+)"\.into\(\)|\("\w+", "([^"]+)"\)/gu)].map((found) => found[1] ?? found[2] ?? found[3]);
    if (ours.length < 20) errors.push('No se encuentran los textos de las filas de gh_admin.rs: esta comprobación no miraría nada');
    for (const text of ours) {
        if (!(text in messages) && !/^(?:README|CONTRIBUTING)$/u.test(text)) errors.push(`projects/gh_admin.rs: «${text}» no está en locales/messages/en.json`);
    }
}
for (const phrase of Object.keys(messages)) {
    if (!written.has(phrase)) errors.push(`messages/en.json: ningún mensaje de Rust dice ya «${phrase}»`);
}

// «Ajustes › X» nombra una categoría que existe: al rehacer Ajustes (28-12) la
// guía de primeros pasos siguió mandando a «General» en los 15 idiomas.
{
    const tabs = [...fs.readFileSync(path.join(root, 'src/lib/settings-tabs.ts'), 'utf8').matchAll(/labelKey: '([^']+)'/gu)].map((match) => match[1]);
    if (tabs.length < 5) errors.push('No se han leído las categorías de Ajustes: esta comprobación no miraría nada');
    // Estas hablan de la Configuración de Windows, que en varios idiomas se llama igual.
    const windowsSettings = new Set(['settings.defaultTerminalCurrentHint']);
    for (const [file, catalog] of Object.entries(catalogs)) {
        const names = tabs.map((key) => catalog[key]);
        for (const [key, text] of Object.entries(catalog)) {
            if (windowsSettings.has(key)) continue;
            for (const [, before, after] of String(text).matchAll(/(\S+) › ([^›]+)/gu)) {
                if (before.endsWith(catalog['toolbar.settings']) && !names.some((name) => after.startsWith(name))) errors.push(`${file}: «${key}» manda a «› ${after.slice(0, 30)}», que no es una categoría de Ajustes`);
            }
        }
    }
    const spanishNames = tabs.map((key) => spanish[key]);
    const sources = ['src', 'src-tauri/src', 'documentacion', 'windows', 'linux'].flatMap((dir) => fs.readdirSync(path.join(root, dir), { recursive: true }).map((name) => path.join(root, dir, name)))
        .filter((file) => /\.(?:ts|svelte|rs|md|ps1|sh)$/u.test(file));
    for (const file of sources) {
        for (const [, after] of fs.readFileSync(file, 'utf8').matchAll(/Ajustes ›\s+([^›\n]+)/gu)) {
            if (!spanishNames.some((name) => after.startsWith(name))) errors.push(`${path.relative(root, file)}: «Ajustes › ${after.slice(0, 30)}» no es una categoría de Ajustes`);
        }
    }
}

// Un texto que ya no nombra nadie viaja en los 15 idiomas dentro del binario.
// Cuentan las claves enteras y los prefijos que se completan en marcha
// (`firstSteps.${id}`, format!("store.{id}")…).
{
    const skip = new Set(['target', 'locales', 'vendor', 'gen']);
    const walk = (dir) => fs.readdirSync(dir, { withFileTypes: true }).flatMap((entry) => (skip.has(entry.name) ? []
        : entry.isDirectory() ? walk(path.join(dir, entry.name)) : /\.(?:ts|svelte|rs|mjs|ps1|nsh|json|toml|in)$/u.test(entry.name) ? [path.join(dir, entry.name)] : []));
    const text = ['src', 'src-tauri', 'scripts', 'windows', 'build-tools', 'tests'].flatMap((dir) => walk(path.join(root, dir))).map((file) => fs.readFileSync(file, 'utf8')).join('\n');
    const prefixes = [...new Set([...text.matchAll(/[`"']([A-Za-z][\w-]*\.[\w.-]*)(?=\$?\{)|[`"']([A-Za-z][\w.-]*\.)[`"']/gu)].map((match) => match[1] ?? match[2]))];
    for (const key of Object.keys(spanish)) {
        if (!text.includes(key) && !prefixes.some((prefix) => key.startsWith(prefix))) errors.push(`«${key}» no lo usa nadie: quítalo de los idiomas`);
    }
}

if (errors.length) {
    console.error(['Comprobación de traducciones fallida:', ...errors.map((error) => `- ${error}`)].join('\n'));
    process.exit(1);
}
console.log(`i18n correcto: ${localeFiles.length} idiomas, ${expectedKeys.length} claves, ${usedKeys.size} usos frontend y ${backendKeys.size} usos backend`);
reportChecks(expectedKeys.length);
