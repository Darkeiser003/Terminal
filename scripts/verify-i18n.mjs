import fs from 'node:fs';
import path from 'node:path';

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
for (const file of frontendFiles) {
    const source = fs.readFileSync(file, 'utf8');
    for (const match of source.matchAll(/(?:app\.t|translated)\(\s*['"]([^'"]+)['"]/g)) usedKeys.add(match[1]);
    for (const match of source.matchAll(/app\.t\(\s*"([^"]+)",\s*"((?:[^"\\]|\\.)*)"\s*\)/g)) {
        const seen = fallbacksByKey.get(match[1]) ?? new Map();
        if (!seen.has(match[2])) seen.set(match[2], path.relative(root, file));
        fallbacksByKey.set(match[1], seen);
    }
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
for (const relative of ['src/lib/command-palette.ts', 'src/lib/shortcuts.ts', 'src/lib/first-steps.ts']) {
    const source = fs.readFileSync(path.join(root, relative), 'utf8');
    for (const match of source.matchAll(/(?:labelKey|descriptionKey):\s*'([^']+)'|\bt\(\s*'([^']+)'/g)) {
        usedKeys.add(match[1] ?? match[2]);
    }
}

const backendKeys = new Set();
function walkRust(directory) {
    for (const entry of fs.readdirSync(directory, { withFileTypes: true })) {
        const fullPath = path.join(directory, entry.name);
        if (entry.isDirectory()) walkRust(fullPath);
        else if (entry.name.endsWith('.rs')) {
            const source = fs.readFileSync(fullPath, 'utf8');
            for (const match of source.matchAll(/\.(?:t|tp)\(\s*"([^"]+)"/g)) backendKeys.add(match[1]);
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
    'official-upgrade',
    'lang-upgrade',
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

// Los mensajes nuevos del terminal se interpolan en un único helper. Aquí sí
// hay un contrato exacto: cambiar u omitir un marcador dejaría `{...}` visible
// o perdería el dato en alguno de los 15 idiomas.
const placeholderContracts = {
    'terminal.terminalOnlyGuide': ['shortcut'],
    'terminal.bannerHidden': ['items'],
    'terminal.bannerStatus': ['state'],
    'terminal.hiddenCount': ['count'],
    'terminal.bannerUpdated': ['state'],
    'terminal.replMissing': ['name'],
    'terminal.helpFallback': ['topic'],
    'update.packagesAvailable': ['manager'],
    'settings.toolchainStoreTotal': ['size'],
    'settings.toolchainStoreClearConfirm': ['size'],
    'settings.toolchainStoreCleared': ['size'],
    'terminal.linkHover': ['url'],
    'palette.resultCount': ['count'],
    'palette.action.panes': ['count'],
    'palette.action.switchEnvironment': ['name'],
    'palette.action.openRepl': ['name'],
    'palette.action.theme': ['name'],
    'palette.action.font': ['name'],
    'palette.action.language': ['name'],
};
for (const [file, catalog] of Object.entries(catalogs)) {
    for (const [key, expected] of Object.entries(placeholderContracts)) {
        const actual = [...String(catalog[key] ?? '').matchAll(/\{([^{}]+)\}/g)].map((match) => match[1]).sort();
        if (JSON.stringify(actual) !== JSON.stringify([...expected].sort())) {
            errors.push(`${file}: «${key}» no conserva sus marcadores (${actual.join(', ')} != ${expected.join(', ')})`);
        }
    }
}

// Las guías (04-12) llevan los atajos del usuario como `{shortcutNewTab}`:
// cada idioma tiene que conservar los mismos que el español, o la guía
// enseñaría `{…}` o se comería un atajo.
for (const [file, catalog] of Object.entries(catalogs)) {
    for (const key of Object.keys(spanish).filter((name) => name.startsWith('firstSteps.'))) {
        const marks = (text) => [...String(text ?? '').matchAll(/\{([^{}]+)\}/g)].map((match) => match[1]).sort();
        if (JSON.stringify(marks(catalog[key])) !== JSON.stringify(marks(spanish[key]))) {
            errors.push(`${file}: «${key}» no conserva sus marcadores (${marks(catalog[key]).join(', ')} != ${marks(spanish[key]).join(', ')})`);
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

if (errors.length) {
    console.error(['Comprobación de traducciones fallida:', ...errors.map((error) => `- ${error}`)].join('\n'));
    process.exit(1);
}
console.log(`i18n correcto: ${localeFiles.length} idiomas, ${expectedKeys.length} claves, ${usedKeys.size} usos frontend y ${backendKeys.size} usos backend`);
