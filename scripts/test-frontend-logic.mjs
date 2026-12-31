import assert from 'node:assert/strict';
import { readdir, readFile } from 'node:fs/promises';
import path from 'node:path';
import ts from 'typescript';

const moduleUrls = new Map();
/** El módulo como URL, con lo que importa de al lado (`./x`, o un JSON) también dentro. */
async function moduleUrl(relative) {
    if (moduleUrls.has(relative)) return moduleUrls.get(relative);
    const source = await readFile(relative, 'utf8');
    const compiled = ts.transpileModule(source, {
        compilerOptions: {
            module: ts.ModuleKind.ESNext,
            target: ts.ScriptTarget.ES2022,
        },
        fileName: relative,
        reportDiagnostics: true,
    });
    const errors = (compiled.diagnostics ?? []).filter((diagnostic) => diagnostic.category === ts.DiagnosticCategory.Error);
    assert.equal(errors.length, 0, `${relative} no se pudo transpilar`);
    let output = compiled.outputText;
    for (const [, from] of new Set(output.matchAll(/from '(\.[^']+)'/gu))) {
        const target = path.posix.join(path.posix.dirname(relative), from);
        output = output.replaceAll(`from '${from}'`, `from '${from.endsWith('.json')
            ? `data:text/javascript;base64,${Buffer.from(`export default ${await readFile(target, 'utf8')}`).toString('base64')}`
            : await moduleUrl(`${target}.ts`)}'`);
    }
    const url = `data:text/javascript;base64,${Buffer.from(output).toString('base64')}`;
    moduleUrls.set(relative, url);
    return url;
}
const importTypeScript = async (relative) => import(await moduleUrl(relative));

const localization = await importTypeScript('src/lib/localization.ts');
const shortcuts = await importTypeScript('src/lib/shortcuts.ts');
const terminalScroll = await importTypeScript('src/lib/terminal-scroll.ts');
const terminalColumns = await importTypeScript('src/lib/terminal-columns.ts');
const terminalReady = await importTypeScript('src/lib/terminal-ready.ts');
const terminalPrompt = await importTypeScript('src/lib/terminal-prompt.ts');
const keyedQueue = await importTypeScript('src/lib/keyed-serial-queue.ts');
const terminalRender = await importTypeScript('src/lib/terminal-render.ts');
const ltoolsSelection = await importTypeScript('src/lib/ltools-selection.ts');

// Guardar la salida: el texto que va al archivo y el nombre que se propone.
{
    const registry = await importTypeScript('src/lib/terminalRegistry.ts');
    const rows = [['uno', false], ['dos ', false], ['partida', true], ['', false]];
    const buffer = {
        length: rows.length + 1,
        getLine: (row) => (rows[row] ? { isWrapped: rows[row][1], translateToString: () => rows[row][0] } : undefined),
    };
    assert.equal(registry.bufferText(buffer), 'uno\ndos partida\n', 'las filas de una línea partida se unen y las demás van en la suya');
    const date = new Date(2026, 10, 2, 9, 5, 7);
    assert.equal(registry.outputFileName('Git Bash', date), 'Git Bash-20261102-090507.txt');
    assert.equal(registry.outputFileName('a<b>:c/d\\e|f?g*h.', date), 'a b c d e f g h-20261102-090507.txt', 'sin caracteres prohibidos en Windows');
    assert.equal(registry.outputFileName('', date), 'terminal-20261102-090507.txt');
}

// Historial de órdenes escritas: sin vacías, sin duplicados, con límite y con
// la búsqueda por palabras en cualquier orden, la más reciente primero.
{
    const history = await importTypeScript('src/lib/command-history.ts');
    let list = [];
    for (const command of ['git status', '  ', 'npm run build', 'git status', 'Get-ChildItem C:\\Temp']) {
        list = history.rememberCommand(list, command);
    }
    assert.deepEqual(list, ['npm run build', 'git status', 'Get-ChildItem C:\\Temp'], 'la repetida sube al final y la vacía no entra');
    assert.deepEqual(history.rememberCommand(list, 'uno\ndos'), list, 'un pegado de varias líneas no es una orden');
    assert.deepEqual(history.rememberCommand(list, 'x'.repeat(5000)), list, 'un pegado enorme tampoco');
    assert.deepEqual(history.rememberCommand(['a', 'b', 'c'], 'd', 3), ['b', 'c', 'd'], 'con el límite se va la más antigua');
    assert.deepEqual(history.rememberCommand(['a'], 'b', 0), [], 'commandHistoryMax = 0 no recuerda ninguna');
    assert.deepEqual(history.searchCommands(list, ''), ['Get-ChildItem C:\\Temp', 'git status', 'npm run build'], 'sin búsqueda, todas y la última primero');
    assert.deepEqual(history.searchCommands(list, 'STATUS git'), ['git status'], 'palabras en cualquier orden y sin mayúsculas');
    assert.deepEqual(history.searchCommands(list, 'temp'), ['Get-ChildItem C:\\Temp']);
    assert.deepEqual(history.searchCommands(list, 'nada'), []);
    assert.equal(history.searchCommands(Array.from({ length: 80 }, (_, i) => `orden ${i}`), 'orden').length, 50, 'como mucho 50 resultados');
    const terminalPaneSource = await readFile('src/components/TerminalPane.svelte', 'utf8');
    assert(terminalPaneSource.includes('if (submittedCommand && commandTracker?.atPrompt) app.recordCommand(submittedCommand);'),
        'solo se guarda lo escrito sobre un prompt marcado: nunca la contraseña que pide una orden en marcha');
}

// Marcas OSC 133: qué es una orden, cómo terminó y dónde está su salida.
const terminalPaneInternalEnter = /if \(!shellPrintsPrompt\) \{\s*commandTracker\?\.appEnter\(\);\s*await sendAndSettle\('\\r'\);/;
{
    const marks = await importTypeScript('src/lib/command-marks.ts');
    let row = 0;
    let clock = 1000;
    const created = [];
    const tracker = new marks.CommandTracker((offset) => {
        const mark = { line: row + offset };
        created.push(mark);
        return mark;
    }, () => clock);
    const runCommand = ({ code, output = 2, blank = false, withC = false, column = 0 }) => {
        tracker.mark('A', 0);
        tracker.mark('B', 2);
        assert.equal(tracker.atPrompt, true, 'tras B hay un prompt esperando');
        tracker.submitted(blank);
        row += 1;
        if (withC) tracker.mark('C', 0);
        row += output;
        clock += 2500;
        const finished = tracker.mark(code === undefined ? 'D' : `D;${code}`, column);
        return finished;
    };
    assert.equal(tracker.mark('D;0', 0), null, 'el primer prompt no cierra ninguna orden');
    const ok = runCommand({ code: 0 });
    assert.equal(ok.exitCode, 0);
    assert.equal(ok.durationMs, 2500);
    assert.deepEqual(marks.outputRange(ok, () => false), [1, 2], 'la salida va entre la línea escrita y el fin');
    const failed = runCommand({ code: 3, withC: true });
    assert.equal(failed.exitCode, 3);
    assert.deepEqual(marks.outputRange(failed, () => false), [4, 5], 'con C la salida empieza en su marca');
    assert.equal(marks.failureLine(failed), failed.input, 'la marca de fallo va en la fila de lo escrito');
    assert.equal(marks.failureLine({ ...failed, input: null }), failed.prompt, 'sin B, en la del prompt');
    assert.equal(marks.failureLine({ ...failed, input: { line: -1 } }), failed.prompt, 'sin la fila de B en el búfer, en la del prompt');
    assert.equal(runCommand({ code: 3, blank: true, output: 0 }), null, 'Intro en blanco no repite el fallo anterior');
    const silent = runCommand({ output: 0 });
    assert.equal(silent.exitCode, null, 'cmd no da código de salida');
    assert.equal(marks.outputRange(silent, () => false), null, 'una orden muda no tiene salida');
    const noNewline = runCommand({ code: 0, output: 1, column: 4 });
    assert.equal(noNewline.end.line, row + 1, 'sin salto final la última fila sigue siendo salida');
    const wrapped = runCommand({ code: 0, output: 3 });
    assert.deepEqual(marks.outputRange(wrapped, (line) => line === wrapped.input.line + 1), [wrapped.input.line + 2, wrapped.end.line - 1], 'una orden partida en dos filas no entra en la salida');
    assert.equal(tracker.lastFinished(), wrapped);
    const prompts = [ok, failed, silent, noNewline, wrapped].map((record) => record.prompt.line);
    assert.equal(tracker.jumpTarget(prompts[2], 'previous'), prompts[1]);
    assert.equal(tracker.jumpTarget(prompts[2], 'next'), prompts[3]);
    assert.equal(tracker.jumpTarget(prompts[4], 'next'), null, 'tras la última no hay siguiente');
    failed.prompt.line = -1;
    assert.equal(tracker.jumpTarget(prompts[2], 'previous'), prompts[0], 'una orden que salió del historial se salta');
    // Una orden de un botón (13-11): la pestaña no ve su Intro, pero cuenta,
    // con su texto. Sin prompt libre espera al siguiente, como mucho 15 s.
    tracker.mark('A', 0);
    tracker.mark('B', 2);
    tracker.appCommand('winget install x');
    assert.equal(tracker.atPrompt, false, 'la orden de la app ya corre');
    row += 3;
    clock += 1000;
    const fromApp = tracker.mark('D;-1978335212', 0);
    assert.equal(fromApp?.command, 'winget install x', 'la orden de la app se apunta con su texto');
    assert.equal(fromApp.exitCode, -1978335212);
    tracker.appCommand('cmd /c exit 2');
    tracker.mark('A', 0);
    tracker.mark('B', 2);
    assert.equal(tracker.atPrompt, false, 'la que esperaba se ata al prompt siguiente');
    row += 1;
    assert.equal(tracker.mark('D;2', 0)?.command, 'cmd /c exit 2');
    tracker.appCommand('vieja');
    clock += 20000;
    tracker.mark('A', 0);
    tracker.mark('B', 2);
    assert.equal(tracker.atPrompt, true, 'pasados 15 s ya no se ata a nada');
    tracker.submitted(false);
    row += 1;
    assert.equal(tracker.mark('D;0', 0)?.command, undefined, 'lo tecleado no hereda la orden de la app');
    // Una orden interna (`:set …`) la ejecuta la app; los Intros con los que
    // pide un prompt nuevo no son órdenes de la shell aunque Clink mande C y
    // D (build 92: contaba con código vacío y tapaba la orden fallida).
    tracker.mark('A', 0);
    tracker.mark('B', 2);
    tracker.appEnter();
    tracker.mark('C', 0);
    row += 1;
    assert.equal(tracker.mark('D', 0), null, 'el prompt que pide una orden interna no cuenta como orden');
    tracker.mark('A', 0);
    tracker.mark('B', 2);
    tracker.appEnter();
    row += 2;
    assert.equal(tracker.mark('D', 0), null, 'ni el que la deja debajo de su salida');
    tracker.mark('A', 0);
    tracker.mark('B', 2);
    tracker.submitted(false);
    row += 2;
    assert.equal(tracker.mark('D;0', 0)?.exitCode, 0, 'la orden siguiente sí cuenta');
    // Build 93 con Clink y la máquina cargada: el Intro de la orden siguiente
    // llega antes que los dos prompts que pidió la orden interna. Es del
    // último prompt, y la D de los otros dos no la cierra.
    tracker.mark('A', 0);
    tracker.mark('B', 2);
    tracker.appEnter();
    tracker.appEnter();
    assert.equal(tracker.atPrompt, true, 'lo que se teclea va al prompt que viene');
    tracker.submitted(false);
    row += 1;
    assert.equal(tracker.mark('D', 0), null, 'la D del primer Intro de la app no cierra la orden tecleada');
    tracker.mark('A', 0);
    tracker.mark('B', 2);
    row += 1;
    assert.equal(tracker.mark('D', 0), null, 'ni la del segundo');
    tracker.mark('A', 0);
    const userPrompt = created.at(-1);
    tracker.mark('B', 2);
    assert.equal(tracker.atPrompt, false, 'el Intro adelantado ya es de este prompt');
    row += 3;
    clock += 700;
    const raced = tracker.mark('D', 0);
    assert.equal(raced?.prompt, userPrompt, 'la orden tecleada se cierra con su propia D, tras su salida');
    assert.deepEqual(marks.outputRange(raced, () => false), [raced.input.line + 1, raced.end.line - 1]);
    // Una shell sin marcas (un REPL) nunca pinta ese prompt; y uno que no
    // llega en 5 s deja de esperarse.
    tracker.mark('A', 0);
    tracker.mark('B', 2);
    tracker.appEnter();
    clock += 6000;
    tracker.submitted(false);
    row += 1;
    assert.equal(tracker.mark('D;1', 0)?.exitCode, 1, 'un Intro de la app que no pintó prompt deja de contar');
    const source = await readFile('src/components/TerminalPane.svelte', 'utf8');
    assert(terminalPaneInternalEnter.test(source), 'el Intro final de una orden interna se avisa al rastreador');
    assert(/commandTracker\?\.appEnter\(\);\s*await api\.sendInput\(tabId, '\\r'\);/.test(source),
        'y el que crea el prompt vacío antes de su salida');
    assert.equal([...source.matchAll(/commandTracker\?\.appEnter\(\);\s*await api\.sendInput\(tabId, (`ayuda|topic \? 'ayuda)/g)].length, 3,
        'y los `ayuda` de :help, :alias y los créditos');
    {
        const replTracker = new marks.CommandTracker(() => ({ line: 0 }), () => clock);
        replTracker.appEnter();
        replTracker.mark('A', 0);
        replTracker.mark('B', 2);
        replTracker.submitted(false);
        assert.notEqual(replTracker.mark('D;0', 0), null, 'sin marcas vistas, un Intro de la app no espera ningún prompt');
    }
    tracker.mark('A', 0);
    tracker.mark('B', 2);
    tracker.submitted(false);
    clock += 60000;
    tracker.clear();
    assert.equal(tracker.mark('D;0', 0), null, 'la sesión nueva no cierra una orden de la anterior');
    assert.equal(tracker.lastFinished(), null, 'ni conserva las órdenes de la anterior');
    assert.equal(marks.parseExitCode('130;aid=1'), 130);
    assert.equal(marks.parseExitCode(undefined), null);
    assert.equal(marks.formatDuration(820, 'es'), '820 ms');
    assert.equal(marks.formatDuration(4200, 'es'), '4,2 s');
    assert.equal(marks.formatDuration(192000, 'es'), '3 min 12 s');
    // cmd no da código: una orden que no existe se reconoce por el texto de
    // Windows, aunque la terminal haya partido la fila.
    const notFound = '" no se reconoce como un comando interno o externo,';
    assert.equal(marks.inferCmdExitCode('"epo" no se reconoce como un comando interno o externo,\nprograma o archivo por lotes ejecutable.', notFound), 9009);
    assert.deepEqual([130, -1073741510, 3221225786, 1, 9009].map(marks.wasCancelled), [true, true, true, false, false]);
    assert.equal(marks.inferCmdExitCode('"epo" no se reconoce como un\n  comando interno o externo,', notFound), 9009);
    // Fila partida justo en un espacio: el búfer lo pierde al leerla.
    assert.equal(marks.inferCmdExitCode('"epo" no se reconoce como un comandointerno o externo,', notFound), 9009);
    assert.equal(marks.inferCmdExitCode('hola', notFound), null);
    assert.equal(marks.inferCmdExitCode('"epo" no se reconoce como un comando interno o externo,', null), null);
    assert.equal(marks.inferCmdExitCode('cualquier cosa', '  '), null);
}

const ltoolsActions = Array.from({ length: 73 }, (_, index) => ({
    id: `scope.action-${index}`,
    actionKey: `scope.action-${index}`,
    scope: 'scope',
    operation: `action-${index}`,
    label: `Action ${index}`,
    shortLabel: `Action ${index}`,
    group: 'scope',
    description: 'Consulta segura',
    target: 'none',
    targetPolicy: 'none',
    safe: true,
    mutating: false,
    confirmation: 'none',
    profile: 'safe-default',
    quick: index < 12,
    requirementsAvailable: true,
}));
const firstSelection = ltoolsSelection.reconcileLToolsSelection(ltoolsActions, null);
assert.equal(firstSelection.selectedIds.length, 12, 'el catálogo nuevo propone todas las acciones quick, sin un tope artificial');
assert.equal(firstSelection.knownIds.length, 73, 'la selección conserva todos los IDs conocidos para reconciliar futuras versiones');
const expandedCatalog = [
    ...ltoolsActions,
    {
        ...ltoolsActions[72],
        id: 'scope.action-new',
        label: 'Nueva acción',
        quick: true,
    },
];
const removedByUser = ltoolsSelection.reconcileLToolsSelection(
    expandedCatalog,
    { selectedIds: firstSelection.selectedIds.slice(1), knownIds: firstSelection.knownIds },
);
assert(!removedByUser.selectedIds.includes(firstSelection.selectedIds[0]), 'una acción desmarcada no reaparece al refrescar el catálogo');
assert(removedByUser.selectedIds.includes('scope.action-new'), 'una acción quick nueva se propone automáticamente una sola vez');
const withMissingRequirement = ltoolsSelection.reconcileLToolsSelection(
    [{ ...ltoolsActions[0], requirementsAvailable: false }, ltoolsActions[1]],
    { selectedIds: ['scope.action-0', 'scope.action-1'], knownIds: [] },
);
assert.deepEqual(withMissingRequirement.selectedIds, ['scope.action-1'], 'las acciones con dependencias no disponibles no quedan ejecutables');

assert.equal(localization.foldLocalized('İSTANBUL', 'tr'), 'istanbul');
assert(localization.includesLocalized('Überblick 12', 'ÜBER', 'de'));
assert(localization.compareLocalized('archivo 2', 'archivo 10', 'es') < 0);
assert.doesNotThrow(() => localization.compareLocalized('a', 'b', 'idioma_invalido'));

{
    // Los mensajes de Rust, en inglés: enteros, con huecos, uno dentro de otro
    // y sin tocar lo que no es suyo.
    const translate = localization.messageTranslator(JSON.parse(await readFile('src-tauri/locales/messages/en.json', 'utf8')));
    assert.equal(translate('La carpeta ya no existe.'), 'The folder no longer exists.');
    assert.equal(translate('No se pudo leer C:\\a (1).txt: La carpeta ya no existe.'), 'Could not read C:\\a (1).txt: The folder no longer exists.');
    assert.equal(translate('WTerminal no sabe ejecutar «foto.$1»: añade su extensión en Ajustes (scriptRunCommands).'), 'WTerminal can\'t run “foto.$1”: add its extension in Settings (scriptRunCommands).');
    for (const text of ['session-unsupported', 'os error 5', '', 'La carpeta ya no existe']) assert.equal(translate(text), text);
    assert.deepEqual(
        localization.translateMessages({ ok: false, error: 'No hay nada que pegar.', items: [{ name: 'No hay nada que pegar.', note: 'Escribe un título.' }], total: 3, extra: null }, translate),
        { ok: false, error: 'There is nothing to paste.', items: [{ name: 'No hay nada que pegar.', note: 'Write a title.' }], total: 3, extra: null },
        'solo se traducen los campos que se enseñan',
    );
}
assert.equal(terminalScroll.normalizeWheelDelta(120, 0, 18, 600), 120, 'la rueda en píxeles conserva su magnitud');
assert.equal(terminalScroll.normalizeWheelDelta(3, 1, 18, 600), 54, 'la rueda en líneas se convierte según la altura de línea');
assert.equal(terminalScroll.normalizeWheelDelta(1, 2, 18, 600), 600, 'la rueda en páginas se convierte según el ancho visible');
assert.equal(terminalScroll.normalizeWheelDelta(-2, 1, Number.NaN, 600), -32, 'una altura de línea no disponible usa el respaldo');
assert.equal(terminalScroll.normalizeWheelDelta(Number.NaN, 0, 18, 600), 0, 'no propaga deltas no finitos');
{
    // Build 116: escribiendo, con la vista justo en el borde del cursor, al
    // crecer la rejilla 1189 → 1450 px (máximo nuevo) era un salto de 37 celdas.
    const after = terminalScroll.horizontalScrollAfterResize;
    // Un gesto entre el recálculo y su recolocación manda sobre lo apuntado antes.
    {
        const gesture = terminalScroll.horizontalScrollAfterGesture;
        const atStart = { userScrolled: false, editing: false, previousScrollLeft: 0, wasAtEnd: false };
        assert.equal(after(gesture(atStart, 943, 0, true, 1885), 1885), 943, 'el gesto en medio del recálculo se queda');
        assert.equal(after(gesture(atStart, 1885, 0, true, 1885), 3000, 2100), 2100, 'y si llegó al final, sigue en el final');
        assert.equal(after(gesture(atStart, 943, 0, false, 1885), 1885), 0, 'sin gesto (el navegador sigue al cursor), al principio');
        const reading = { userScrolled: true, editing: false, previousScrollLeft: 900, wasAtEnd: false };
        assert.equal(after(gesture(reading, 300, 900, true, 1885), 1885), 300, 'quien ya leía y vuelve atrás, donde la deja');
        assert.equal(after(gesture(reading, 500, 900, true, 500), 1885), 900, 'un lienzo que encoge un instante no es un gesto');
        assert.equal(gesture(reading, 900, 900, true, 1885), reading, 'sin moverse no cambia nada');
    }
    const editing = { userScrolled: false, editing: true, previousScrollLeft: 1189, wasAtEnd: true };
    assert.equal(after(editing, 1450), 1189, 'escribiendo no se salta al extremo: se queda y manda el cursor');
    assert.equal(after(editing, 900), 900, 'escribiendo, si el máximo baja, se acota');
    assert.equal(after({ ...editing, userScrolled: true }, 1450), 1450, 'la barra que el usuario dejó al final sigue al final');
    assert.equal(after({ ...editing, userScrolled: true }, 6110, 1885), 1885, 'el extremo es el del texto, no el de la rejilla de 1024 columnas');
    assert.equal(after({ ...editing, userScrolled: true }, 1450, 1885), 1450, 'sin pasar del máximo');
    assert.equal(after({ ...editing, userScrolled: true }, 1450, -20), 0, 'un texto que ya cabe vuelve al principio');
    assert.equal(after({ ...editing, userScrolled: true, wasAtEnd: false, previousScrollLeft: 300 }, 1450), 300, 'la barra que el usuario movió se queda donde la dejó');
    assert.equal(after({ ...editing, editing: false }, 1450), 0, 'sin edición ni gesto, la vista vuelve al principio');
    assert.equal(after({ ...editing, previousScrollLeft: Number.NaN }, Number.NaN), 0, 'no propaga valores no finitos');
}
assert.equal(terminalPrompt.interactiveReplPromptIsVisible('~>                         09/14/2026 01:46 PM', 'nu'), true,
    'Nushell está listo aunque su prompt derecho aparezca tras el cursor');
assert.equal(terminalPrompt.interactiveReplPromptIsVisible('/home/romen/proyecto>  hora derecha', 'nu'), true,
    'Nushell reconoce una ruta de trabajo absoluta y su prompt derecho');
assert.equal(terminalPrompt.interactiveReplPromptIsVisible('C:\\Users\\Romen> hora derecha', 'nu'), true,
    'Nushell reconoce rutas Windows');
assert.equal(terminalPrompt.interactiveReplPromptIsVisible('~> hora derecha', 'fish'), false,
    'el prompt especial de Nushell no altera la detección de otras shells');
assert.equal(terminalPrompt.interactiveReplPromptIsVisible('Welcome to Nushell', 'nu'), false,
    'el saludo del REPL no se confunde con un prompt');
assert.equal(terminalPrompt.interactiveReplPromptIsVisible('\u001b[38;5;167m~\u001b[0m Snailed it ~', 'xonsh'), true,
    'xonsh reconoce el prompt alternativo del backend dumb sin prompt_toolkit');
assert.equal(terminalPrompt.interactiveReplPromptIsVisible('romen@PC ~/proyecto main @', 'xonsh'), true,
    'xonsh reconoce su prompt normal terminado en @');
assert.equal(terminalPrompt.interactiveReplPromptIsVisible('C:\\Users\\Romen @#', 'xonsh'), true,
    'xonsh reconoce el prompt de administrador con ruta Windows');
assert.equal(terminalPrompt.interactiveReplPromptIsVisible('Welcome to the xonsh shell 0.24.2', 'xonsh'), false,
    'el banner de xonsh no se confunde con un prompt');
assert.equal(terminalPrompt.interactiveReplPromptIsVisible('~>                                                                 romen@PC', 'elvish'), true,
    'Elvish reconoce el prompt izquierdo y el prompt derecho en la misma fila');
assert.equal(terminalPrompt.interactiveReplPromptIsVisible('/home/romen/proyecto> romen@PC', 'elvish'), true,
    'Elvish reconoce su prompt con una ruta absoluta');
assert.equal(terminalPrompt.interactiveReplPromptIsVisible('~>                                                                 romen@PC', 'fish'), false,
    'el prompt particular de Elvish no habilita por error una shell normal');
assert.equal(terminalPrompt.interactiveReplPromptIsVisible('Welcome to Elvish', 'elvish'), false,
    'el saludo de Elvish no se confunde con el prompt');
for (const [environment, prompt, input] of [
    ['lang:tcl', '%', ''],
    ['lang:tcl', '% puts "hola"', 'puts "hola"'],
    ['lang:maxima', '(%i1)', ''],
    ['lang:maxima', '(%i2) 1 + 1', '1 + 1'],
    ['lang:duckdb', 'memory D', ''],
    ['lang:duckdb', 'memory D SELECT 1;', 'SELECT 1;'],
    ['lang:common-lisp-sbcl', '*', ''],
    ['lang:standard-ml', '-', ''],
    ['lang:standard-ml', '- val x = 1;', 'val x = 1;'],
    ['lang:standard-ml', '= y;', 'y;'],
    ['lang:swi-prolog', '?- member(X, [1, 2]).', 'member(X, [1, 2]).'],
    ['lang:swi-prolog', '1 ?-', ''],
    ['lang:swi-prolog', '1 ?- member(X, [1, 2]).', 'member(X, [1, 2]).'],
    ['lang:swi-prolog', '| ?-', ''],
    ['lang:forth', 'ok', ''],
]) {
    assert.equal(terminalPrompt.interactiveReplPromptIsVisible(prompt, environment), true,
        `${environment}: se reconoce su prompt específico`);
    assert.equal(terminalPrompt.interactiveReplInputLine(prompt, environment), input,
        `${environment}: el espejo omite el prompt y conserva la línea editable`);
}
for (const [environment, language] of [
    ['lang:tcl', 'tcl'],
    ['wsl:Ubuntu:lang:tcl', 'tcl'],
    ['wsl:Ubuntu-24.04:lang:common-lisp-sbcl', 'common-lisp-sbcl'],
    ['plugin:lang:mi-repl', 'mi-repl'],
    ['wsl:Ubuntu:zsh', 'wsl:Ubuntu:zsh'],
    ['cmd', 'cmd'],
]) {
    assert.equal(terminalPrompt.replLanguageId(environment), language,
        `${environment}: el lenguaje del REPL se saca también de los ids de WSL y plugins`);
}
// Build 96: dentro de WSL tclsh, SBCL, Maxima y SWI-Prolog ya mostraban su
// prompt, pero el id `wsl:<distro>:lang:*` no casaba y la entrada seguía bloqueada.
for (const [environment, prompt, input] of [
    ['wsl:Ubuntu:lang:tcl', '%', ''],
    ['wsl:Ubuntu:lang:maxima', '(%i1)', ''],
    ['wsl:Ubuntu:lang:common-lisp-sbcl', '*', ''],
    ['wsl:Ubuntu:lang:standard-ml', '-', ''],
    ['wsl:Ubuntu:lang:swi-prolog', '?-', ''],
]) {
    assert.equal(terminalPrompt.interactiveReplPromptIsVisible(prompt, environment), true,
        `${environment}: el prompt del REPL de WSL se reconoce como el nativo`);
    assert.equal(terminalPrompt.interactiveReplInputLine(prompt, environment), input,
        `${environment}: el espejo del REPL de WSL omite su prompt`);
}
assert.equal(terminalPrompt.interactiveReplPromptIsVisible('*', 'wsl:Ubuntu:lang:python'), false,
    'un asterisco aislado tampoco es prompt de otro REPL dentro de WSL');
// zsh sin .zshrc (`%m%# `): su prompt termina en `%`.
for (const [environment, prompt, visible] of [
    ['wsl:Ubuntu:zsh', 'WINSLIM11-PC%', true],
    ['wsl:Ubuntu:zsh', 'WINSLIM11-PC% ls -la', true],
    ['zsh', 'romen@portatil ~ %', true],
    ['zsh', 'romen@portatil /etc %', true],
    ['wsl:Ubuntu:zsh', 'Descargando 100%', false],
    ['wsl:Ubuntu:zsh', '45%', false],
    ['wsl:Ubuntu:zsh', '%', false],
    ['wsl:Ubuntu:fish', 'WINSLIM11-PC%', false],
    ['wsl:Ubuntu', 'WINSLIM11-PC%', false],
]) {
    assert.equal(terminalPrompt.interactiveReplPromptIsVisible(prompt, environment), visible,
        `${environment}: «${prompt}» ${visible ? 'es' : 'no es'} el prompt de zsh`);
}
assert.equal(terminalPrompt.interactiveReplPromptIsVisible('%', 'fish'), false,
    'un porcentaje aislado no se confunde con un prompt de shell');
assert.equal(terminalPrompt.interactiveReplPromptIsVisible('memory D', 'fish'), false,
    'el prompt de DuckDB solo se acepta dentro de su REPL');
assert.equal(terminalPrompt.interactiveReplPromptIsVisible('*', 'lang:python'), false,
    'un asterisco aislado no se confunde con el prompt de otros REPL');
assert.equal(terminalPrompt.interactiveReplPromptIsVisible('~ Snailed it ~', 'nu'), false,
    'el prompt de xonsh no cambia la detección de Nushell');
assert.equal(terminalPrompt.interactiveReplBannerSignalsReady('Type `bye` to exit', 'lang:forth'), true,
    'Gforth no muestra prompt inicial: su banner documentado habilita la primera entrada');
assert.equal(terminalPrompt.interactiveReplBannerSignalsReady('Type `bye` to exit', 'lang:python'), false,
    'el banner de Gforth no habilita por error otro REPL');

const columnRows = [
    { columns: 900, isWrapped: false }, // scrollback anterior: no debe gobernar el PTY
    { columns: 80, isWrapped: false },
    { columns: 35, isWrapped: true },
    { columns: 22, isWrapped: false },
];
// Historial con presupuesto de memoria (28-11: «Out of Memory» de WebView2 con
// la rejilla en 16384 columnas y 5000 líneas): las rejillas de siempre
// conservan lo pedido; las enormes, menos, nunca por debajo del mínimo.
{
    const { scrollbackForColumns: lines, SCROLLBACK_CELL_BUDGET: budget, MIN_WIDE_SCROLLBACK: min } = terminalColumns;
    assert.equal(lines(10000, 80), 10000, 'una ventana normal conserva el historial de fábrica');
    assert.equal(lines(10000, 1024), 10000, 'la reserva de 1024 columnas también');
    assert.equal(lines(10000, 2048), 10000, 'y hasta 2048 columnas');
    assert.equal(lines(10000, 4096), Math.floor(budget / 4096), 'con la reserva de entrada de 4096, lo que cabe');
    assert.equal(lines(10000, 16384), Math.floor(budget / 16384), 'a 16384 columnas, lo que cabe en el presupuesto');
    assert(lines(10000, 16384) * 16384 <= budget, 'nunca más celdas que el presupuesto');
    assert.equal(lines(10000, 10_000_000), min, 'con una rejilla absurda queda el mínimo');
    assert.equal(lines(100, 16384), 100, 'menos de lo que cabe se respeta');
    assert.equal(lines(0, 1024), 0, 'sin historial no se inventa uno');
    const pane = await readFile('src/components/TerminalPane.svelte', 'utf8');
    assert(pane.includes('scrollbackForColumns(app.preferences?.terminalScrollback ?? 10000, gridCols)'),
        'la rejilla fija el historial antes de cambiar de ancho');
    assert(pane.indexOf('term.options.scrollback = scrollback;') < pane.indexOf('resizeGrid(gridCols, rows);'),
        'el historial se recorta antes de redimensionar, no después');
    assert(pane.includes('term.options.scrollback = scrollbackForColumns(preferences.terminalScrollback, term.cols)'),
        'la preferencia del historial respeta el presupuesto');
}
// Bloques de salida: una línea partida sigue sumando, los espacios finales no.
{
    const { EMPTY_OUTPUT_LINE: empty, measureOutputChunk: measure } = terminalColumns;
    const promptSp = `%${' '.repeat(1023)}`;
    assert.equal(measure(`${promptSp}\r \rroot$ `, empty, 16384).longest, 5,
        'el relleno de PROMPT_SP en un solo bloque no ocupa');
    const firstHalf = measure(`%${' '.repeat(600)}`, empty, 16384);
    assert.equal(firstHalf.longest, 1, 'medio relleno de PROMPT_SP no ocupa');
    assert.equal(measure(`${' '.repeat(423)}\r \rroot$ `, firstHalf.carry, 16384).longest, 5,
        'el resto del relleno en otro bloque tampoco suma los espacios del anterior');
    const head = measure('abc   ', empty, 16384);
    assert.equal(measure('def', head.carry, 16384).longest, 9,
        'una línea partida en dos bloques cuenta los espacios que quedan en medio');
    assert.equal(measure('x'.repeat(50), empty, 40).longest, 40, 'el tope se respeta');
    assert.deepEqual(measure('x'.repeat(50), empty, 40).carry, empty, 'al llegar al tope no se arrastra nada');
    // zsh-syntax-highlighting repinta lo tecleado: atrás, color y al final.
    let typed = measure('└─# echo LTERMINAL_ENV_WSL_KALI_LINUX_ZSH', empty, 16384);
    for (let redraw = 0; redraw < 20; redraw += 1) {
        typed = measure('\x1b[37D\x1b[36me\x1b[36mc\x1b[36mh\x1b[36mo\x1b[39m\x1b[33C', typed.carry, 16384);
    }
    assert.equal(typed.longest, 41, 'los repintados de zsh no suman la línea otra vez');
    assert.equal(measure('\r\r\n', typed.carry, 16384).longest, 41, 'el Intro tras los repintados mide la línea real');
    assert.equal(measure('\x1b[1;61Hx', empty, 16384).longest, 61, 'CUP lleva a la columna pedida');
    assert.equal(measure('abcdef\x1b[3Gx', empty, 16384).longest, 6, 'CHA vuelve atrás sin ensanchar');
    assert.equal(measure('abc\b\bx', empty, 16384).longest, 3, 'el retroceso no ensancha');
    assert.equal(measure('a\x1b[?1l\x1b>\x1b]0;título\x07b', empty, 16384).longest, 2,
        'los escapes sin movimiento siguen sin ocupar');

    const { withoutTerminalControls: plain } = terminalColumns;
    assert.equal(plain('\x1b[?1l\x1b>'), '', 'el ESC > de zsh no deja un `>` suelto');
    assert.equal(plain('a\x1b7b\x1b8c\x1b(Bd\x1b=e'), 'abcde', 'los escapes de dos caracteres desaparecen enteros');
    assert.equal(plain('\x1bPq#0;2;0;0;0#0~~@@vv@@~~$-\x1b\\x'), 'x', 'los datos de Sixel no cuentan como texto');
    assert.equal(plain('\x1b]0;título\x07x\x1b]8;;https://a\x1b\\y'), 'xy', 'los OSC desaparecen con BEL o con ST');
    assert.equal(plain('\x1b[1;31mrojo\x1b[0m\r\n'), 'rojo\r\n', 'CSI fuera, CR y LF dentro');
    // Lo que manda zsh tras una orden, detrás de una línea de espacios.
    let carry = measure(' '.repeat(736), empty, 16384).carry;
    for (const chunk of ['\x1b[?1l\x1b>', '\x1b[?2004l', '\r\r\n']) {
        const measured = measure(plain(chunk), carry, 16384);
        assert.equal(measured.longest, 0, `${JSON.stringify(chunk)} no pide columnas`);
        carry = measured.carry;
    }
}

assert.equal(terminalColumns.longestVisibleLogicalLineWidth(4, 1, 1, (index) => columnRows[index]), 115,
    'una continuación visible conserva el ancho completo de su línea lógica');
assert.equal(terminalColumns.longestVisibleLogicalLineWidth(4, 3, 1, (index) => columnRows[index]), 22,
    'una línea antigua fuera de pantalla no fuerza columnas adicionales');
assert.equal(terminalColumns.longestVisibleLogicalLineWidth(4, 2, 1, (index) => columnRows[index]), 115,
    'si el viewport empieza en una continuación se reconstruye desde el inicio');
assert.equal(terminalColumns.longestVisibleLogicalLineWidth(4, 0, 4, (index) => columnRows[index]), 900,
    'una línea larga visible sigue teniendo acceso al scroll horizontal');
assert.equal(terminalColumns.longestVisibleLogicalLineWidth(4, 3, 8, (index) => columnRows[index]), 22,
    'el rango visible se limita al número real de filas del buffer');
assert.equal(terminalColumns.longestVisibleLogicalLineWidth(4, 1, 1, (index) => columnRows[index], 100), 100,
    'la reconstrucción de líneas queda limitada por el máximo de seguridad');
assert.equal(terminalColumns.longestVisibleLogicalLineWidth(0, 0, 1, () => undefined), 0,
    'un buffer vacío no genera dimensiones');
assert.equal(terminalColumns.longestVisibleLogicalLineWidth(Number.NaN, 0, 1, () => undefined), 0,
    'una longitud no finita no rompe el cálculo del viewport');
assert.equal(terminalColumns.longestVisibleLogicalLineWidth(1, 0, Number.NaN, () => ({ columns: 2, isWrapped: false })), 0,
    'un rango visible no finito se trata como vacío');
assert.equal(terminalColumns.requiredTerminalColumns(58, 58), 58,
    'una línea corta ocupa solo el ancho indispensable del viewport');
assert.equal(terminalColumns.requiredTerminalColumns(58, 163), 163,
    'una línea larga visible conserva columnas para el scroll horizontal');
assert.equal(terminalColumns.requiredTerminalColumns(58, 58), 58,
    'al salir del viewport la ayuda larga, el PTY recupera su ancho mínimo');
assert.equal(terminalColumns.requiredTerminalColumns(58, 20, 76), 76,
    'la reserva de columnas para la edición mantiene visible el cursor');
assert.equal(terminalColumns.requiredTerminalColumns(3000, 5000, 4000, 2048), 2048,
    'las dimensiones visibles, el contenido y la reserva se limitan al máximo');
assert.equal(terminalColumns.requiredTerminalColumns(120, 12000, 0, 16384), 12000,
    'una salida muy larga conserva sus columnas dentro del techo ampliado');
assert.equal(terminalColumns.requiredTerminalColumns(120, 20000, 0, 16384), 16384,
    'una salida extrema se recorta al techo de seguridad sin desbordar la matriz');
assert.equal(terminalColumns.requiredTerminalColumns(Number.NaN, Number.NaN, Number.NaN), 1,
    'valores no finitos producen un mínimo seguro y nunca dimensiones inválidas');
for (const prompt of [
    'root@WINSLIM11-PC:~# printf update',
    'admin@ubuntu:/var/tmp$ echo ok',
    'user@host# command',
    'PS C:\\Users\\Admin> Get-ChildItem',
    'C:\\Users\\Admin> dir',
    'C:\\Users\\Admin>powershell.exe -NoProfile -File script.ps1',
    '❯ npm run check',
    '~ ➜ cargo test',
]) {
    assert.equal(terminalColumns.isShellInputLine(prompt), true, `se reconoce el prompt de entrada: ${prompt}`);
}
for (const output of [
    'LTERMINAL_PROGRESS_UPDATE 100% [########################]',
    'admin@ubuntu realizó la actualización',
    'progress: 100% complete',
]) {
    assert.equal(terminalColumns.isShellInputLine(output), false, `la salida no se confunde con entrada: ${output}`);
}
// El banner se reconoce por su título, no por el nombre en una ruta.
const bannerThenPrompt = ['', '          WTerminal 1.0.0', '          Betriebszeit  2h', 'C:\\WTerminal Projects\\Terminal>'];
assert.equal(terminalColumns.bannerTitleRow(bannerThenPrompt), 1, 'la ruta del prompt no es el título del banner');
assert.equal(terminalColumns.bannerTitleRow([...bannerThenPrompt, 'WTerminal 1.0.0']), 4, 'cuenta el último banner');
assert.equal(terminalColumns.bannerTitleRow(['C:\\WTerminal 2>', 'PS C:\\LTerminal 3\\x> dir', 'cd WTerminal']), -1, 'sin banner no hay título');
assert.equal(terminalColumns.inputReservationColumns(0, 240), 6,
    'una orden pegada no convierte toda su longitud en columnas de la PTY');
assert.equal(terminalColumns.inputReservationColumns(106, 1), 109,
    'la entrada junto al borde conserva un margen pequeño para el cursor');
assert.equal(terminalColumns.inputReservationColumns(2046, 20, 4, 2048), 2048,
    'la reserva de entrada respeta el máximo de seguridad');

const cells = (values) => ({
    length: values.length,
    getCell: (index) => values[index]
        ? { getChars: () => values[index].chars, getWidth: () => values[index].width }
        : undefined,
});
assert.equal(terminalColumns.occupiedTerminalColumns(cells([
    { chars: 'a', width: 1 },
    { chars: '界', width: 2 },
    { chars: '', width: 0 },
    { chars: ' ', width: 1 },
]), 4), 3, 'los caracteres CJK ocupan sus dos columnas reales y se recortan los espacios finales');
assert.equal(terminalColumns.occupiedTerminalColumns(cells([
    { chars: 'é', width: 1 },
    { chars: '🙂', width: 2 },
    { chars: '', width: 0 },
]), 3), 3, 'marcas combinadas y emoji se miden por ancho de celda, no por unidades UTF-16');
assert.equal(terminalColumns.occupiedTerminalColumns(cells([
    { chars: 'x', width: 1 },
    { chars: 'z', width: 1 },
    { chars: 'z', width: 1 },
]), 1), 1, 'celdas antiguas que exceden las columnas actuales no sobredimensionan el PTY');
assert.equal(terminalColumns.occupiedTerminalColumns(cells([
    { chars: 'x', width: 1 },
    { chars: '界', width: 2 },
]), 2), 2, 'un glifo ancho al borde no reporta columnas fuera de la rejilla');
assert.equal(terminalColumns.occupiedTerminalColumns(cells([
    { chars: ' ', width: 1 },
    { chars: ' ', width: 1 },
]), 2), 0, 'una fila vacía o con espacios finales no pide columnas extra');

const renderFrames = [];
const renderErrors = [];
const renderCalls = [];
const renderCompletions = [];
const renderScheduler = terminalRender.createTerminalRefreshScheduler(
    (callback) => renderFrames.push(callback),
    (error) => renderErrors.push(error),
);
const renderTarget = {
    rows: 24,
    element: { isConnected: true },
    refresh: (start, end) => renderCalls.push([start, end]),
};
assert.equal(renderScheduler(renderTarget, () => renderCompletions.push('first')), true,
    'el primer repintado reserva un frame');
assert.equal(renderScheduler(renderTarget, () => renderCompletions.push('second')), false,
    'las salidas del mismo frame se agrupan por terminal');
assert.equal(renderFrames.length, 1);
assert.deepEqual(renderCalls, [], 'el repintado no se adelanta al frame pedido');
renderFrames.shift()();
assert.deepEqual(renderCalls, [[0, 23]], 'se refrescan explícitamente todas las filas visibles');
assert.deepEqual(renderCompletions, [], 'la finalización espera un frame de presentación');
assert.equal(renderFrames.length, 1);
renderFrames.shift()();
assert.deepEqual(renderCompletions, ['first', 'second'], 'se notifican todos los solicitantes agrupados');

const detachedTarget = {
    rows: 30,
    element: { isConnected: true },
    refresh: () => renderCalls.push('detached'),
};
let detachedCompletion = false;
renderScheduler(detachedTarget, () => { detachedCompletion = true; });
detachedTarget.element.isConnected = false;
renderFrames.shift()();
assert.equal(detachedCompletion, false, 'una terminal desmontada no recibe callbacks tardíos');
assert(!renderCalls.includes('detached'), 'una terminal desmontada no se refresca');

const closedDuringPaint = {
    rows: 4,
    element: { isConnected: true },
    refresh: () => renderCalls.push('closed-during-paint'),
};
let lateCompletion = false;
renderScheduler(closedDuringPaint, () => { lateCompletion = true; });
renderFrames.shift()();
closedDuringPaint.element.isConnected = false;
renderFrames.shift()();
assert(renderCalls.includes('closed-during-paint'));
assert.equal(lateCompletion, false, 'no se notifica como visible una terminal cerrada durante la presentación');

const brokenTarget = {
    rows: 1,
    element: { isConnected: true },
    refresh: () => { throw new Error('renderer unavailable'); },
};
renderScheduler(brokenTarget, () => renderCompletions.push('broken'));
renderFrames.shift()();
assert.equal(renderErrors.length, 1, 'un error del renderer se registra sin romper la cola');
assert.equal(renderCompletions.includes('broken'), false, 'no se anuncia un repintado que falló');

let retryClock = 0;
let retryCalls = 0;
const retryDelays = [];
assert.equal(await terminalReady.retryUntilReady(async () => ++retryCalls === 3, {
    intervalMs: 200,
    timeoutMs: 1000,
    now: () => retryClock,
    wait: async (delayMs) => { retryDelays.push(delayMs); retryClock += delayMs; },
}), true, 'el handshake reintenta hasta que la PTY está lista');
assert.equal(retryCalls, 3);
assert.deepEqual(retryDelays, [200, 200]);

retryClock = 0;
retryCalls = 0;
retryDelays.length = 0;
assert.equal(await terminalReady.retryUntilReady(async () => { retryCalls += 1; return false; }, {
    intervalMs: 200,
    timeoutMs: 450,
    now: () => retryClock,
    wait: async (delayMs) => { retryDelays.push(delayMs); retryClock += delayMs; },
}), false, 'el handshake tiene un límite total de espera');
assert.deepEqual(retryDelays, [200, 200, 50]);

let continueRetrying = true;
assert.equal(await terminalReady.retryUntilReady(async () => false, {
    shouldContinue: () => continueRetrying,
    wait: async () => { continueRetrying = false; },
}), false, 'el handshake se cancela al desmontar el panel');

const enqueueByTab = keyedQueue.createKeyedSerialQueue();
const switchOrder = [];
let releaseFirstSwitch;
const firstSwitchGate = new Promise((resolve) => { releaseFirstSwitch = resolve; });
const firstSwitch = enqueueByTab('tab-1', async () => {
    switchOrder.push('first');
    await firstSwitchGate;
    return 'first';
});
const secondSwitch = enqueueByTab('tab-1', async () => {
    switchOrder.push('second');
    return 'second';
});
const otherTabSwitch = enqueueByTab('tab-2', async () => {
    switchOrder.push('other-tab');
    return 'other-tab';
});
await otherTabSwitch;
assert.deepEqual(switchOrder, ['first', 'other-tab'], 'una pestaña espera su cambio anterior sin bloquear otras pestañas');
releaseFirstSwitch();
assert.deepEqual(await Promise.all([firstSwitch, secondSwitch]), ['first', 'second']);
assert.deepEqual(switchOrder, ['first', 'other-tab', 'second'], 'la misma pestaña conserva el orden de sus cambios');
await assert.rejects(enqueueByTab('tab-1', async () => { throw new Error('cambio rechazado'); }), /cambio rechazado/);
assert.equal(await enqueueByTab('tab-1', async () => 'recovered'), 'recovered', 'un rechazo no atasca la cola de esa pestaña');

assert.equal(
    localization.platformBrandText('Abrir LTerminal y LTerminal Projects', 'windows', 'WTerminal'),
    'Abrir WTerminal y WTerminal Projects',
);
assert.equal(
    localization.platformBrandText('Abrir WTerminal en WTerminal Projects', 'linux', 'LTerminal'),
    'Abrir LTerminal en LTerminal Projects',
);
assert(!localization.platformBrandText('WTerminal Projects', 'linux', 'LTerminal').includes('LTerminals'));
assert.equal(localization.platformBrandText('LTerminal', 'unknown', 'Otro'), 'LTerminal');

const defaults = await readFile('src-tauri/default_settings.toml', 'utf8');
const terminalPane = await readFile('src/components/TerminalPane.svelte', 'utf8');
const app = await readFile('src/App.svelte', 'utf8');
const aliases = await readFile('src-tauri/src/terminal/aliases.rs', 'utf8');
assert(terminalPane.includes('function isDirectCreditAlias(line: string): boolean'),
    'TerminalPane debe preseleccionar los easter-eggs sin `:`');
assert(terminalPane.includes("candidate.trimStart().startsWith(':') || isDirectCreditAlias(candidate)"),
    'Las líneas de crédito deben interceptarse antes de enviarse a la shell');
assert(terminalPane.includes("command.action === 'darkeiser003'")
    && terminalPane.includes('ayuda ${command.action}')
    && terminalPane.includes("command.action === 'christianlg97'")
    && terminalPane.includes("app.appInfo?.platform === 'windows'")
    && aliases.includes('HelpTopic::Credits')
    && aliases.includes('terminal.creditDarkeiser')
    && aliases.includes('terminal.creditChristian'),
    'Los créditos por comando deben reservar Christian a WTerminal y conservar el crédito del desarrollador');
const fitAndReportStart = terminalPane.indexOf('function fitAndReport()');
const paneResizeBlock = terminalPane.slice(fitAndReportStart);
assert(terminalPane.includes('term.open(terminalHost)')
    && terminalPane.includes('data-testid="terminal-host"')
    && terminalPane.includes('function requestBannerPrint'),
    'El banner y el código deben compartir el mismo xterm');
assert(terminalPane.includes('cursorInactiveStyle')
    && terminalPane.includes('xterm-cursor-layer'),
    'Cada panel debe conservar una capa de cursor visible aunque no tenga el foco');
assert(terminalPane.includes("white-space: pre !important")
    && terminalPane.includes("term.onData(handleInput)")
    && !terminalPane.includes('lastExplicitSpaceKeydownAt')
    && !terminalPane.includes('window.addEventListener(\'keydown\', terminalSpaceHandler'),
    'Space debe viajar por la misma cola onData que el resto de la línea, sin duplicar ni perder separadores');
// ConPTY coloca el eco con `ESC[fila;colH` relativo a su viewport: las filas
// de la PTY deben seguir siempre a las de xterm, aunque se protejan columnas.
assert(terminalPane.includes('let lastPtySize = { cols: 0, rows: 0 }')
    && terminalPane.includes('function protectedPtyColumns(cols: number): number')
    && terminalPane.includes('ptySyncPendingAfterOutput = true')
    && terminalPane.includes('function syncPtyToTerminalAfterOutput(): void')
    && !terminalPane.includes('retryPtySyncAfterOutput')
    && terminalPane.includes('await resizePty(targetCols, rows)')
    && terminalPane.includes('await resizePty(targetColumns, targetRows)'),
    'un resize protegido o aplazado no debe dejar a ConPTY con filas distintas de xterm');
// Un único sitio cambia el tamaño de la consola y apunta el que quedó; el
// segundo `api.resize` es la columna de menos del repintado a pantalla completa.
assert.equal((terminalPane.match(/await api\.resize\(/g) ?? []).length, 2,
    'los cambios de tamaño de la consola pasan por resizePty');
// Salida que llega entre que xterm crece y ConPTY se entera: el cursor de ConPTY
// no pasa de su última fila, así que las líneas de más suben al historial.
{
    const body = /async function resizePty\([\s\S]*?\n {4}\}/u.exec(terminalPane)?.[0] ?? '';
    assert(body.includes("term!.write('', resolve)")
        && body.indexOf('scrollLikeConpty();') > 0
        && body.indexOf('scrollLikeConpty();') < body.indexOf('await api.resize('),
        'las filas se igualan antes de que ConPTY crezca, en el único sitio que cambia su tamaño');
    assert(terminalPane.includes('buffer.cursorY < lastPtySize.rows) return;'),
        'solo se suben líneas si el cursor de xterm pasa de la última fila de ConPTY');
}
// Un tamaño transitorio (1 fila al dividir) que xterm aplica y el debounce del
// PTY no envía debe reproducirse en ConPTY antes de la geometría final.
assert(terminalPane.includes('function noteXtermGeometry(): void')
    && terminalPane.includes('async function replayTransientShrink(finalRows: number): Promise<void>')
    && (terminalPane.match(/await replayTransientShrink\(/g) ?? []).length >= 3
    && terminalPane.includes('term.buffer.active.cursorY < term.rows - 1')
    && terminalPane.includes('xtermTransientShrink === null'),
    'la reducción transitoria de filas de xterm debe replicarse en ConPTY');
// Las teclas no adelantan al resize de ConPTY: esperan la medida de una
// casilla recién activada y envían antes el resize que aún esperaba debounce.
// Entre paso y paso va `markInputStage` (diagnóstico de `__wtInputState`): el
// orden es el mismo.
assert(/return activationGeometryReady;[\s\S]{0,400}?flushPendingPtyResize\(\);\s*return resizeQueue;[\s\S]{0,400}?api\.sendInput\(tabId, data\)/u.test(terminalPane),
    'la entrada debe esperar la geometría de activación y adelantar el resize pendiente');
assert(terminalPane.includes('pendingPtyResizeRun = runPtyResize;')
    && terminalPane.includes('resizeTimer = setTimeout(runPtyResize,'),
    'el resize con debounce debe poder adelantarse');
// Una casilla que vuelve a mostrarse recupera su posición de scroll (el
// `display: none` la dejaba en la cima del historial sin seguir la salida).
assert(terminalPane.includes('let hiddenScrollState: { atBottom: boolean; viewportY: number } | null = null;')
    && /fitAndReport\(\);\s*restoreScrollAfterActivation\(\);/u.test(terminalPane)
    && terminalPane.includes('activationScrollPinUntil = performance.now() + ACTIVATION_SCROLL_PIN_MS;')
    && terminalPane.includes("host.addEventListener('wheel', releaseScrollPinOnUserScroll")
    && terminalPane.includes('term.onRender(() => restoreScrollAfterRender());')
    && /term\.onScroll\(\(\) => \{[\s\S]{0,160}?if \(!active\) return;/u.test(terminalPane),
    'la casilla reactivada debe restaurar su scroll');
assert(terminalPane.includes('if (awaitingTerminalVisibility) return;')
    && terminalPane.includes('if (hiddenScrollState) openVisibilityGate();')
    && terminalPane.includes('window.setTimeout(closeVisibilityGate, 0)'),
    'el reajuste de una casilla reactivada debe esperar a que xterm la vea');
// Si el aviso de xterm llega tarde (plazo de reserva de 200 ms), su renderer
// sigue en pausa al medir: se reanuda antes, o el Viewport recorta el scroll
// con el alto viejo y la vista deja de seguir la salida.
assert(/if \(awaitingTerminalVisibility\) return;\s*resumeRendererIfVisible\(\);/u.test(terminalPane)
    && terminalPane.includes("renderService._handleIntersectionChange({ isIntersecting: true, intersectionRatio: 1 });")
    && terminalPane.includes("if (!rect || rect.width <= 0 || rect.height <= 0) return;"),
    'el ajuste de una casilla visible debe reanudar antes el renderer de xterm');
// Ese arreglo y `__wtTerminalState` usan internos de xterm 6. Si una
// actualización los cambia, el arreglo dejaría de actuar sin avisar: que falle
// aquí y no en un E2E intermitente.
const xtermBundle = await readFile('node_modules/@xterm/xterm/lib/xterm.mjs', 'utf8');
assert(/_handleIntersectionChange\(\w+\)\{this\._isPaused=/u.test(xtermBundle)
    && xtermBundle.includes('this._pausedResizeTask.flush()')
    && xtermBundle.includes('getScrollDimensions()')
    && xtermBundle.includes('this._latestYDisp'),
    'los internos de xterm que usa TerminalPane (pausa del renderer y scroll del Viewport) deben seguir existiendo');
// El eje X es solo del host: el navegador desplaza `.xterm-scrollable-element`
// para enseñar el textarea al cruzar las 1024 columnas y el prompt siguiente
// quedaba fuera de la vista (build 25). `scroll` no burbujea: va en captura.
assert(terminalPane.includes("terminalHost.addEventListener('scroll', onInnerHorizontalScroll, { capture: true, passive: true });")
    && terminalPane.includes("terminalHost?.removeEventListener('scroll', onInnerHorizontalScroll, { capture: true });")
    && /function onInnerHorizontalScroll\(event: Event\): void \{[\s\S]{0,400}?target instanceof HTMLTextAreaElement\) return;[\s\S]{0,320}?target\.scrollLeft = 0;\s*if \(vertical\) target\.scrollTop = 0;/u.test(terminalPane),
    'un desplazamiento interior debe volver a 0 (salvo el del textarea)');
// Si el cursor cabe en la primera pantalla, la línea se ve desde el principio:
// al borrar una línea que rozaba el borde, el resto de scroll cortaba el prompt.
assert(/if \(cursorRight \+ margin <= viewport\.clientWidth\) \{\s*if \(viewport\.scrollLeft > 0\) setHorizontalScrollLeft\(viewport, 0\);/u.test(terminalPane),
    'con el cursor en la primera pantalla, la vista debe volver al principio de la línea');
// Cada pestaña emite `winslim:first-ready` con el tiempo desde que se abrió la
// app: solo vale el de la primera, o una pestaña abierta tarde decía que «la
// primera tardó 1504,8 s» (vídeo de la auditoría de la build 25).
assert(app.includes('firstReadyMs ??= (event as CustomEvent<{ ms?: number }>).detail?.ms ?? null;')
    && app.includes('considerLowPower(firstReadyMs);'),
    'la sugerencia de bajo consumo solo debe usar la medida de la primera pestaña');
// Restaurar el scroll tras un reajuste no debe dejar fuera el eco de una tecla
// escrita durante el reajuste.
assert(/const restoreHorizontalPosition = \(\) => \{[\s\S]{0,1300}?if \(userEditing\) keepCursorHorizontallyVisible\(\);/u.test(terminalPane),
    'tras restaurar el scroll horizontal de un reajuste, el cursor de la línea en edición debe seguir a la vista');
// La reserva del primer eco se libera al enviar la entrada encolada; si no,
// cada resize posterior sale antes de ajustar las filas.
assert(/\.then\(\(\) => api\.sendInput\(tabId, pending\)\)\s*\.finally\(\(\) => \{[\s\S]{0,700}?if \(!queuedInput\) localInputGridPinned = false;/u.test(terminalPane),
    'la entrada encolada debe liberar la reserva de columnas tras enviarse');
assert(terminalPane.includes("exposeFitSkip('input-warmup');") && terminalPane.includes("exposeFitSkip('horizontal-read');"),
    'los ajustes aplazados deben publicar su motivo');
// La salida interna solo existe en xterm: al terminar cada bloque, xterm debe
// desplazar esas filas y devolver el cursor a la fila que conserva ConPTY.
assert(terminalPane.includes('let internalBatchStart: { row: number; col: number } | null = null;')
    && terminalPane.includes("`\\x1b[${term.rows};1H${'\\n'.repeat(shift)}\\x1b[${start.row + 1};${start.col + 1}H`"),
    'la salida interna no debe desalinear el cursor de ConPTY');
// La rejilla de xterm nunca es más estrecha que ConPTY: si lo fuera, xterm
// refluiría en varias filas líneas que ConPTY mantiene en una.
{
    const tabsSource = await readFile('src-tauri/src/terminal/tabs.rs', 'utf8');
    const commandsSource = await readFile('src-tauri/src/app/commands.rs', 'utf8');
    const backendMin = Number(tabsSource.match(/const MIN_INTERACTIVE_COLS: u16 = ([\d_]+);/u)?.[1]?.replace(/_/gu, ''));
    const frontendMin = Number(terminalPane.match(/const CONPTY_MIN_COLS = (\d+);/u)?.[1]);
    assert(backendMin > 0 && backendMin === frontendMin,
        `CONPTY_MIN_COLS (${frontendMin}) debe coincidir con MIN_INTERACTIVE_COLS (${backendMin})`);
    assert(terminalPane.includes(': Math.max(CONPTY_MIN_COLS, displayCols);')
        && terminalPane.includes('host.dataset.displayCols = String(displayCols)')
        && terminalPane.includes('function currentDisplayCols(): number'),
        'xterm debe compartir la rejilla de ConPTY y publicar aparte el ancho visible');
    assert(tabsSource.includes('tab.viewport_confirmed.then_some(tab.viewport)')
        && tabsSource.includes('pub fn resize_from_frontend(')
        && commandsSource.includes('state.tabs.resize_from_frontend(')
        && commandsSource.includes('exact.unwrap_or(false),')
        && terminalPane.includes('if (lastSize.rows <= 0 && lastPtySize.rows === 0) return commandPtyWarmupQueue;'),
        'una pestaña nueva no arranca la shell hasta recibir la geometría medida del xterm');
}
assert(terminalPane.includes('function onTerminalWheel(event: WheelEvent): void')
    && terminalPane.includes('if (!event.shiftKey')
    && terminalPane.includes('normalizeWheelDelta('),
    'la rueda horizontal conserva la compatibilidad del viewport sin desplazar la salida por una barra secundaria');
assert(terminalPane.includes('dims.cols = requiredTerminalColumns(')
    && terminalPane.includes('terminalHost.dataset.horizontalTail = String(')
    && terminalPane.includes('renderContentColumns > visibleCols')
    && terminalPane.includes("overflow-x', 'hidden'")
    && terminalPane.includes('.xterm .xterm-screen')
    && terminalPane.includes(':global(.terminal-host[data-horizontal-tail="true"] .xterm .xterm-screen)')
    && terminalPane.includes('previousScrollLeft')
    && terminalPane.includes('terminal-host')
    && /overflow-x:\s*auto/.test(terminalPane),
    'las líneas largas conservan el scroll horizontal único sin recortar texto ni cursor');
assert(terminalPane.includes('let wideReleaseTimer: number | undefined')
    && terminalPane.includes('wideReleaseTimer = window.setTimeout(releaseWideReservation, settleDelay)')
    && terminalPane.includes('fitQuietTimer = window.setTimeout(() => {')
    && !terminalPane.includes('fitQuietTimer = window.setTimeout(releaseWideReservation'),
    'el fit tardío no debe cancelar la liberación del ancho horizontal tras una orden corta');
assert(/if \(layoutRowsFit\s*&& !outputBurstWide\s*&& inputWideReservationColumns === 0\s*&& !userEditing\s*&& !inputLineSubmitted/u.test(terminalPane),
    'un resize no debe reducir la rejilla al viewport mientras una orden larga sigue en edición');
assert(/if \(logicalDomColumns < currentDisplayCols\(\)\s*&& inputWideReservationColumns === 0\s*&& !userEditing\s*&& !inputLineSubmitted/u.test(terminalPane),
    'una medida DOM de salida antigua no debe reducir la reserva de la orden que se está editando');
assert(terminalPane.includes('if (event.type === \'focusin\' && focusingFromApp) return;')
    && terminalPane.includes('cancelAnimationFrame(frame)')
    && terminalPane.includes('esLaActiva && app.activeTabId === tabId'),
    'un frame pendiente no debe reactivar una pestaña antigua al mover el foco');
assert(terminalPane.includes('const accumulatedInputLength = Math.max(')
    && (terminalPane.includes('const inputLookahead = Math.max(64, Math.ceil((lineLength + 2) / 64) * 64)')
        || terminalPane.includes('const inputLookahead = lineLength > visibleColumns'))
    && terminalPane.includes('function queueInputPtyResize(requiredColumns: number): Promise<void>')
    && terminalPane.includes('let terminalInputQueue: Promise<void> = Promise.resolve()')
    && terminalPane.includes('const TERMINAL_INPUT_BATCH_MS = 12')
    && terminalPane.includes('function flushTerminalInputBatch(): void')
    && terminalPane.includes('function enqueueTerminalInput(data: string, inputBarrier: Promise<void>): void')
    && terminalPane.includes('enqueueTerminalInput(data, inputResizeBarrier ?? resizeQueue)')
    && terminalPane.includes('function queueOutputPtyResize(requiredColumns: number): void')
    && terminalPane.includes('pendingOutputPtyColumns')
    && terminalPane.includes('let outputLineCarry: OutputLineCarry = EMPTY_OUTPUT_LINE')
    && terminalPane.includes('outputLineCarry = measured.carry')
    && terminalPane.includes('queueOutputPtyResize(requiredColumns)')
    && terminalPane.includes('inputResizeBarrier = reserveCurrentInputColumns(accumulatedInputLength)')
    && terminalPane.includes('const submittedInputColumns = inputWideReservationColumns')
    && terminalPane.includes('const startsNewInputLine = candidate.length <= printableInput.length')
    && terminalPane.includes('if (startsNewInputLine && !terminalOutputBusy)')
    && terminalPane.includes('let horizontalScrollLockUntil = 0')
    && terminalPane.includes('let horizontalUserScrolled = false')
    && terminalPane.includes('horizontalScrollLockUntil = Number.POSITIVE_INFINITY')
    && terminalPane.includes('if (horizontalUserScrolled || Date.now() < horizontalScrollLockUntil) return;')
    && terminalPane.includes('const commandLooksLikeInput = (text: string, row: number): boolean')
    && terminalPane.includes('Una salida como `echo """...`')
    && terminalPane.includes('let userScrolledBack = false')
    && terminalPane.includes('function updateVerticalScrollIntent()'),
    'la entrada larga conserva una reserva anticipada, el scroll manual no salta al inicio y la salida repetitiva se mide');
assert(app.includes('scheduleTerminalRefresh(settled')
    && app.includes("'winslim:terminal-output-refreshed'")
    && !app.includes('settled.clearTextureAtlas()')
    && app.includes("window.dispatchEvent(new CustomEvent('winslim:terminal-output-idle'")
    && !app.includes('current.scrollToBottom()'),
    'la salida PTY debe solicitar un repintado explícito al vaciarse la cola sin mover el scrollback');
assert(terminalPane.includes('function refreshAfterWindowResume()')
    && terminalPane.includes("window.addEventListener('focus', onWindowFocus)")
    && terminalPane.includes("document.addEventListener('visibilitychange', onDocumentVisibilityChange)")
    && terminalPane.includes('term.refresh(0, Math.max(0, term.rows - 1))'),
    'al reactivar la ventana, la terminal activa debe recuperarse sin redimensionar');
const configuredShortcuts = [...defaults.matchAll(/^shortcut\w+\s*=\s*"([^"]*)"/gm)].map((match) => match[1]);
assert.equal(configuredShortcuts.length, shortcuts.SHORTCUT_PREFERENCE_KEYS.length);
const normalizedDefaults = configuredShortcuts.map(shortcuts.normalizeShortcut);
assert(normalizedDefaults.every((value, index) => value || configuredShortcuts[index] === ''), 'Todos los atajos de fábrica deben ser válidos o estar vacíos');
const assignedDefaults = normalizedDefaults.filter(Boolean);
assert.equal(new Set(assignedDefaults).size, assignedDefaults.length, 'Los atajos de fábrica no se pueden repetir');
assert.deepEqual(
    Object.fromEntries([
        ['shortcutPaneLeft', defaults.match(/^shortcutPaneLeft\s*=\s*"([^"]*)"$/m)?.[1]],
        ['shortcutPaneRight', defaults.match(/^shortcutPaneRight\s*=\s*"([^"]*)"$/m)?.[1]],
        ['shortcutPaneUp', defaults.match(/^shortcutPaneUp\s*=\s*"([^"]*)"$/m)?.[1]],
        ['shortcutPaneDown', defaults.match(/^shortcutPaneDown\s*=\s*"([^"]*)"$/m)?.[1]],
    ]),
    {
        shortcutPaneLeft: 'Ctrl+Alt+ArrowLeft',
        shortcutPaneRight: 'Ctrl+Alt+ArrowRight',
        shortcutPaneUp: 'Ctrl+Alt+ArrowUp',
        shortcutPaneDown: 'Ctrl+Alt+ArrowDown',
    },
    'El foco entre paneles de fábrica es Ctrl+Alt + flechas (22-11)',
);
// Solo con la pantalla partida: con una sola terminal, la tecla va a la shell.
{
    const appShellForPanes = app;
    assert(appShellForPanes.includes('if (app.visibleTabs.length >= 2) {'),
        'los atajos de foco entre paneles solo actúan con la pantalla partida');
}
assert(shortcuts.matchesPaneShortcut({ code: 'ArrowLeft', key: 'ArrowLeft', ctrlKey: true, altKey: true, shiftKey: false, metaKey: false }, 'Ctrl+Alt+ArrowLeft', false),
    'Ctrl+Alt + flechas vale con cualquiera de los dos Ctrl');

const event = (overrides = {}) => ({
    code: 'KeyT',
    key: 't',
    ctrlKey: true,
    altKey: false,
    shiftKey: true,
    metaKey: false,
    ...overrides,
});
assert(shortcuts.matchesShortcut(event(), 'Ctrl+Shift+T'));
assert(shortcuts.matchesShortcut(event({ code: 'Backslash', key: '|'}), 'Ctrl+Shift+Backslash'));
assert(!shortcuts.matchesShortcut(event({ altKey: true }), 'Ctrl+Shift+T'));
assert(shortcuts.matchesShortcut(event({ code: 'ArrowLeft', key: 'ArrowLeft', ctrlKey: false, shiftKey: false, altKey: true }), 'Alt+ArrowLeft'));
assert(shortcuts.matchesPaneShortcut(event({ code: 'KeyA', key: 'a', shiftKey: false }), 'Ctrl+A', true));
assert(!shortcuts.matchesPaneShortcut(event({ code: 'KeyA', key: 'a', shiftKey: false }), 'Ctrl+A', false));
assert(shortcuts.matchesPaneShortcut(event({ code: 'ArrowLeft', key: 'ArrowLeft', ctrlKey: false, shiftKey: false, altKey: true }), 'Alt+ArrowLeft', false));
assert.equal(shortcuts.shortcutFromEvent(event({ code: 'KeyH', key: 'h', ctrlKey: true, altKey: true, shiftKey: false })), 'ctrl+alt+h');
assert.equal(shortcuts.shortcutFromEvent(event({ code: 'ArrowLeft', key: 'ArrowLeft', ctrlKey: true, altKey: false, shiftKey: false })), 'ctrl+arrowleft');
assert.equal(shortcuts.normalizeShortcut('Ctrl+Ctrl+T'), '');
assert.equal(shortcuts.normalizeShortcut('Ctrl+Shift+TeclaInventada'), '');
// Un atajo vacío (botón «×» de Ajustes) está desasignado: el backend lo
// conserva y ninguna pulsación debe dispararlo ni sustituirlo por el de fábrica.
assert.equal(shortcuts.normalizeShortcut(''), '');
assert.equal(shortcuts.normalizeShortcut('   '), '');
assert(!shortcuts.matchesShortcut(event(), ''), 'un atajo vacío no coincide con ninguna pulsación');
assert(!shortcuts.matchesPaneShortcut(event({ code: 'KeyA', key: 'a', shiftKey: false }), '', true));
assert(!/shortcut\w+\s*\|\|/.test(terminalPane) && !/shortcut\w+\s*\|\|/.test(app),
    'un atajo vacío no debe reemplazarse por el de fábrica con `||`; usa `??` para las preferencias sin cargar');
assert(app.includes('"terminal.terminalOnlyGuideNoShortcut"'),
    'sin atajo para salir del modo limpio, la guía debe indicar :settings en vez de un atajo que ya no existe');

// Paleta de comandos: registro, filtrado y navegación (src/lib/command-palette.ts).
{
    const palette = await importTypeScript('src/lib/command-palette.ts');
    const es = JSON.parse(await readFile('src-tauri/locales/es.json', 'utf8'));
    const internalParser = await readFile('src-tauri/src/terminal/internal_commands.rs', 'utf8');
    const scriptsSource = await readFile('src/components/ScriptsPanel.svelte', 'utf8');
    const paletteComponent = await readFile('src/components/CommandPalette.svelte', 'utf8');
    const t = (key, fallback) => es[key] ?? fallback;
    const fold = (value) => localization.foldLocalized(value, 'es');
    const preferences = {
        ...Object.fromEntries([...defaults.matchAll(/^(shortcut\w+)\s*=\s*"([^"]*)"/gm)].map((match) => [match[1], match[2]])),
        showExplorerPanel: true,
        showProjectsPanel: false,
        showScriptsPanel: true,
        showDependenciesPanel: true,
        terminalOnlyMode: false,
        themeId: 'cyan',
        terminalFontFamily: 'cascadia',
        language: 'es',
        customThemes: [{ id: 'custom-mio', label: 'Mío' }],
    };
    const environments = [
        { id: 'cmd', label: 'Símbolo del sistema', group: 'Shells del sistema', available: true, kind: 'cmd', shell: 'cmd' },
        { id: 'pwsh', label: 'PowerShell 7', group: 'Shells del sistema', available: true, kind: 'powershell', shell: 'pwsh' },
        { id: 'wsl:Ubuntu', label: 'WSL: Ubuntu · bash (sin comprobar)', group: 'WSL · distribuciones Linux', available: true, kind: 'bash', distro: 'Ubuntu' },
        { id: 'lang:python', label: 'Python · REPL', group: 'Lenguajes · intérprete interactivo', available: true, repl: true, kind: 'repl', language: 'python' },
        { id: 'docker:off', label: 'Docker', group: 'Docker · contenedores e imágenes', available: false, note: 'El demonio no responde', kind: 'sh' },
    ];

    // Lista abierta: lo ya pintado no se mueve cuando llega otra tanda del
    // inventario (build 106: el clic en NSudo abrió «WSL: Ubuntu · fish»).
    {
        const ids = (items) => items.map((item) => item.id);
        const shown = ['cmd', 'pwsh', 'nsudo:powershell', 'lang:python'];
        const arrived = [
            { id: 'cmd' }, { id: 'pwsh' }, { id: 'wsl:Ubuntu' }, { id: 'wsl:Ubuntu:fish' },
            { id: 'nsudo:powershell' }, { id: 'lang:python' }, { id: 'lang:ruby' },
        ];
        assert.deepEqual(ids(palette.keepShownOrder(arrived, (item) => item.id, shown)),
            ['cmd', 'pwsh', 'nsudo:powershell', 'lang:python', 'wsl:Ubuntu', 'wsl:Ubuntu:fish', 'lang:ruby'],
            'lo que llega con la lista abierta va al final, sin mover lo que ya se veía');
        assert.deepEqual(ids(palette.keepShownOrder([{ id: 'pwsh' }, { id: 'cmd' }, { id: 'lang:python' }], (item) => item.id, shown)),
            ['cmd', 'pwsh', 'lang:python'],
            'lo ya pintado conserva su orden aunque el backend lo reordene, y lo que desaparece se quita');
        assert.deepEqual(ids(palette.keepShownOrder(arrived, (item) => item.id, null)), ids(arrived),
            'con la lista cerrada (sin orden guardado) manda el orden del backend');
        const toolbar = await readFile('src/components/Toolbar.svelte', 'utf8');
        assert.match(toolbar, /keepShownOrder\(app\.environments/u, 'el selector de la barra conserva el orden de lo ya pintado');
        assert.match(toolbar, /shownIds = envMenuOpen \? app\.environments\.map/u, 'el selector guarda el orden al abrirse');
        assert.match(paletteComponent, /keepShownOrder\(ranked,/u, 'la paleta conserva el orden de lo ya pintado para la búsqueda actual');
    }
    const context = {
        t,
        preferences,
        environments,
        activeEnvId: 'cmd',
        hasActiveTab: true,
        activeIsRepl: false,
        tabCount: 1,
        paneCount: 1,
        themes: [{ id: 'cyan', label: 'Cian técnico' }, { id: 'ocean', label: 'Océano' }],
        skins: [{ id: 'mi-tema', label: 'Mi tema' }],
        skinStyles: [{ id: '', label: 'Original' }, { id: 'ambar', label: 'Ámbar' }],
        fonts: [{ id: 'cascadia', label: 'Cascadia Code' }],
        languages: [{ id: 'es', label: 'Español' }, { id: 'en', label: 'English' }],
        ltoolsActions: [{ id: 'disk.status', description: 'Estado de los discos', displayLabel: 'Estado', meta: 'disk · status', needsConfirmation: false }],
    };
    const entries = palette.buildPaletteEntries(context);
    const byId = new Map(entries.map((entry) => [entry.id, entry]));
    assert.equal(byId.size, entries.length, 'cada entrada de la paleta tiene un id único');
    for (const group of palette.PALETTE_GROUPS) {
        assert(group.labelKey in es, `falta ${group.labelKey}`);
        assert(entries.some((entry) => entry.group === group.id), `el grupo ${group.id} tiene entradas`);
    }
    for (const definition of palette.PALETTE_APP_ACTIONS) {
        assert(definition.labelKey in es, `falta ${definition.labelKey}`);
        // La paleta no inventa acciones: cada una tiene su caso en el
        // manejador que comparten los atajos.
        assert(app.includes(`case '${definition.action}':`), `App.svelte no atiende ${definition.action}`);
        if (definition.shortcut) assert(shortcuts.SHORTCUT_PREFERENCE_KEYS.includes(definition.shortcut), `${definition.shortcut} no es un atajo`);
    }
    const coveredShortcuts = new Set(palette.PALETTE_APP_ACTIONS.map((definition) => definition.shortcut).filter(Boolean));
    assert.deepEqual(
        shortcuts.SHORTCUT_PREFERENCE_KEYS.filter((key) => !coveredShortcuts.has(key)),
        ['shortcutCommandPalette', 'shortcutPaneLeft', 'shortcutPaneRight', 'shortcutPaneUp', 'shortcutPaneDown', 'shortcutGoToTab'],
        'todo atajo que dispara una acción tiene su entrada en la paleta (la navegación espacial, ir a la pestaña N y la propia paleta no)',
    );
    // La pista de cada acción (`:ui-scale +`, `:panel deps`…) es una orden que
    // el usuario puede teclear: el parser Rust tiene que conocerla. La de
    // `:ui-scale` no existía hasta el 12-12 y la shell la recibía como suya.
    for (const definition of palette.PALETTE_APP_ACTIONS.filter((item) => item.command?.startsWith(':'))) {
        const verb = definition.command.slice(1).split(' ')[0];
        assert(internalParser.includes(`"${verb}"`), `la paleta enseña ${definition.command}, pero el parser Rust no reconoce :${verb}`);
    }
    for (const command of palette.PALETTE_INTERNAL_COMMANDS) {
        assert(command.descriptionKey in es, `falta ${command.descriptionKey}`);
        const verb = command.line.slice(1).split(' ')[0];
        assert(internalParser.includes(`"${verb}"`), `el parser Rust no reconoce :${verb}`);
        assert(palette.isTypableInternalLine(command.line), `${command.line} se puede teclear`);
    }
    assert.equal(byId.get('app:newTab').shortcut, 'Ctrl+Shift+T', 'muestra el atajo vigente');
    assert.equal(byId.get('app:openSettings').shortcut, 'Ctrl+,', 'Ajustes con Ctrl+, de fábrica (22-11)');
    assert.equal(byId.get('app:openProjects').shortcut, '', 'un atajo sin asignar no se muestra');
    assert.equal(byId.get('app:openSettings').command, ':config');
    assert.match(byId.get('app:openProjects').disabledReason, /Ajustes/u, 'un panel oculto se ve deshabilitado con el motivo');
    assert(byId.get('app:nextTab').disabledReason, 'con una sola pestaña no se navega');
    assert.equal(byId.get('env:cmd').current, true);
    assert(byId.get('env:cmd').disabledReason, 'el entorno actual no se vuelve a abrir');
    assert.equal(byId.get('env:docker:off').disabledReason, 'El demonio no responde', 'un entorno no disponible explica por qué');
    assert.deepEqual(byId.get('env:pwsh').action, { kind: 'environment', envId: 'pwsh' });
    assert.equal(byId.get('env:pwsh').command, ':shell pwsh');
    assert.equal(byId.get('env:wsl:Ubuntu').detail, es['group.wsl']);
    assert.deepEqual(byId.get('repl:lang:python').action, { kind: 'newTabIn', envId: 'lang:python' });
    assert.equal(byId.get('repl:lang:python').command, ':repl python');
    assert(!byId.has('repl:pwsh'), 'solo los REPL se ofrecen en pestaña nueva');
    assert(byId.has('theme:custom-mio') && byId.get('theme:cyan').current, 'temas de fábrica y propios, con el actual marcado');
    assert.equal(byId.get('theme:ocean').command, ':style ocean');
    assert.equal(byId.get('skin:mi-tema').command, ':theme mi-tema');
    assert.equal(byId.get('skin-style:ambar').command, ':theme style ambar');
    assert.deepEqual(byId.get('skin-style:original').action, { kind: 'skinStyle', style: '' });
    assert.equal(byId.get('skin:default').action.skinId, '', 'siempre hay una entrada que quita el tema instalable');
    assert.equal(byId.get('panes:1').current, true);
    assert.equal(byId.get('panes:3').label, es['palette.action.panes'].replace('{count}', '3'));
    assert.deepEqual(byId.get('ltools:disk.status').action, { kind: 'ltools', actionId: 'disk.status', needsConfirmation: false });
    assert.equal(byId.get('internal::terminal list').disabledReason, '');

    const inRepl = new Map(palette.buildPaletteEntries({ ...context, activeIsRepl: true }).map((entry) => [entry.id, entry]));
    assert(inRepl.get('app:clearTerminal').disabledReason && inRepl.get('internal::help').disabledReason,
        'en un REPL o asistente no se teclean órdenes de shell');
    assert.equal(inRepl.get('app:openSettings').disabledReason, '', 'los paneles siguen disponibles desde un REPL');
    const withoutTab = new Map(palette.buildPaletteEntries({ ...context, hasActiveTab: false }).map((entry) => [entry.id, entry]));
    assert(withoutTab.get('app:searchTerminal').disabledReason && withoutTab.get('ltools:disk.status').disabledReason);

    const filtered = (query) => palette.filterPaletteEntries(entries, query, fold).map((entry) => entry.id);
    assert.deepEqual(filtered('  '), entries.map((entry) => entry.id), 'sin búsqueda se conserva el orden del registro');
    assert.equal(filtered('nueva pestana')[0], 'app:newTab', 'la búsqueda ignora tildes y eñes');
    assert.equal(filtered('AJUSTES')[0], 'app:openSettings');
    assert.equal(filtered(':config')[0], 'app:openSettings', 'el comando `:` equivalente también encuentra la acción');
    assert.equal(filtered(':style ocean')[0], 'theme:ocean');
    assert.equal(filtered('dividir')[0], 'app:cyclePanes');
    assert(filtered('ltools').includes('ltools:disk.status'), 'el nombre del grupo también filtra');
    assert.equal(filtered('nvpst')[0], 'app:newTab', 'sin coincidencias por palabras se admite la subsecuencia');
    assert.deepEqual(filtered('zzzz-no-existe'), []);
    const pestana = palette.filterPaletteEntries(entries, 'pestana', fold);
    const firstDisabled = pestana.findIndex((entry) => entry.disabledReason);
    assert(firstDisabled > 0 && pestana.slice(firstDisabled).every((entry) => entry.disabledReason), 'las deshabilitadas van detrás');

    const raw = palette.paletteResults(entries, ' :terminal   font-size 14 ', context, fold);
    assert.equal(raw[0].id, 'internal:raw', 'una línea `:` nueva se ofrece tal cual');
    assert.deepEqual(raw[0].action, { kind: 'internal', line: ':terminal font-size 14' });
    assert(!palette.paletteResults(entries, ':terminal list', context, fold).some((entry) => entry.id === 'internal:raw'),
        'si ya hay una entrada con ese comando no se duplica');
    assert(!palette.paletteResults(entries, 'echo hola', context, fold).some((entry) => entry.id === 'internal:raw'),
        'solo las líneas `:` se teclean');
    assert(palette.paletteResults(entries, ':help paquetes', { ...context, activeIsRepl: true }, fold)[0].disabledReason);
    assert(palette.isTypableInternalLine(':help internos'));
    assert(!palette.isTypableInternalLine(': help'));
    assert(!palette.isTypableInternalLine(':help\nrm -rf /'), 'nunca varias líneas');
    assert(!palette.isTypableInternalLine(':tema ñ'), 'solo ASCII, como el espejo de entrada');
    assert(!palette.isTypableInternalLine(`:${'x'.repeat(250)}`));

    assert.equal(palette.nextPaletteIndex(0, 'ArrowDown', 3), 1);
    assert.equal(palette.nextPaletteIndex(2, 'ArrowDown', 3), 0, 'da la vuelta abajo');
    assert.equal(palette.nextPaletteIndex(0, 'ArrowUp', 3), 2, 'da la vuelta arriba');
    assert.equal(palette.nextPaletteIndex(1, 'PageDown', 20), 9);
    assert.equal(palette.nextPaletteIndex(3, 'PageUp', 20), 0);
    assert.equal(palette.nextPaletteIndex(0, 'End', 5), 4);
    assert.equal(palette.nextPaletteIndex(0, 'Enter', 3), null);
    assert.equal(palette.nextPaletteIndex(0, 'ArrowDown', 0), -1);
    assert.equal(palette.formatShortcut('ctrl+shift+backslash'), 'Ctrl+Shift+\\');
    assert.equal(palette.formatShortcut('Ctrl+Shift+P'), 'Ctrl+Shift+P');
    assert.equal(palette.formatShortcut('alt+f5'), 'Alt+F5');
    assert.equal(palette.formatShortcut(''), '');
    assert.equal(palette.foldPaletteText('Pestaña Más', fold), 'pestana mas');
    assert.equal(palette.environmentGroupLabel('Docker · algo', t), es['group.docker']);

    assert.match(defaults, /^shortcutCommandPalette = "Ctrl\+Shift\+P"$/mu, 'la paleta se abre con Ctrl+Shift+P de fábrica');
    assert(shortcuts.SHORTCUT_DEFINITIONS.some((definition) => definition.key === 'shortcutCommandPalette'), 'el atajo se graba en Ajustes');
    // Ningún camino de la paleta escribe solo en xterm: los comandos `:` y
    // `clear` se teclean por `onData`, el parser Rust valida antes, y el
    // antiguo `terminal.clear()` (que separaba xterm de ConPTY) ya no existe.
    assert(app.includes("return submitToActiveTerminal('clear');") && !app.includes('terminal?.clear()'),
        'limpiar usa el alias real de la shell');
    assert(app.includes('const command = await api.parseInternalCommand(action.line);'));
    assert(app.includes('paletteOpen = !paletteOpen;') && app.includes('<CommandPalette onRun={runPaletteEntry}'));
    assert(terminalPane.includes('term.input(line, true);')
        && terminalPane.includes("term.input('\\r', true);")
        && terminalPane.includes("if (term.buffer.active.type === 'alternate') return 'busy';")
        && /if \(draft\.trim\(\)\) return 'draft';\s*if \(!terminalPromptVisible\(\)\) return 'busy';/u.test(terminalPane)
        && terminalPane.includes('registerTerminalControls(tabId, { openSearch, saveOutput, copyLastOutput, jumpToCommand, submitLine: submitLineFromApp, insertLine: insertLineFromApp, lastCommandContext });')
        && terminalPane.includes('unregisterTerminalControls(tabId);'),
        'TerminalPane teclea por la ruta del teclado y solo sobre un prompt vacío');
    assert(paletteComponent.includes('role="combobox"') && paletteComponent.includes('aria-activedescendant')
        && paletteComponent.includes('role="listbox"') && paletteComponent.includes('role="option"')
        && paletteComponent.includes("event.key === 'Escape'") && paletteComponent.includes('event.stopPropagation();'),
        'la paleta es accesible con teclado y Escape no cierra el panel de detrás');
    assert(scriptsSource.includes('ltoolsActionNeedsConfirmation(action)') && scriptsSource.includes('ltoolsSelectionStorageKey(')
        && paletteComponent.includes('pinnedLToolsActions(') && paletteComponent.includes('ltoolsActionNeedsConfirmation(action)'),
        'Biblioteca y paleta comparten selección, nombres y confirmación de LTools');

    assert.equal(ltoolsSelection.ltoolsSelectionStorageKey('windows'), 'lterminal.ltools.quick-actions.v1.windows');
    assert.deepEqual(ltoolsSelection.pinnedLToolsActions(ltoolsActions, null).map((action) => action.id), firstSelection.selectedIds,
        'las fijadas son la selección reconciliada, en su orden');
    assert.equal(ltoolsSelection.ltoolsActionNeedsConfirmation({ mutating: false, confirmation: 'none' }), false);
    assert.equal(ltoolsSelection.ltoolsActionNeedsConfirmation({ mutating: false, confirmation: 'required' }), true);
    const twins = [
        { ...ltoolsActions[0], id: 'disk.status', shortLabel: 'Status', scope: 'disk' },
        { ...ltoolsActions[1], id: 'net.status', shortLabel: 'Status', scope: 'net' },
    ];
    assert.equal(ltoolsSelection.ltoolsActionLabel(twins[0], twins), 'Status · disk', 'un nombre repetido se desambigua por ámbito');
    assert.equal(ltoolsSelection.ltoolsActionLabel(ltoolsActions[5], ltoolsActions), 'Action 5');
}

// La fuente y el tamaño de las filas se repiten en CSS estático desde las
// mismas preferencias que recibe xterm: si su hoja dinámica dejara de
// aplicarse, la celda medida y la pintada no coincidirían.
assert(terminalPane.includes('style:--wt-xterm-font-size={`${app.preferences?.terminalFontSize ?? 14}px`}')
    && terminalPane.includes('font-size: var(--wt-xterm-font-size, 14px) !important;')
    && terminalPane.includes('font-family: var(--wt-xterm-font-family, monospace) !important;'),
    'las filas de xterm deben pintarse con la fuente y el tamaño que mide xterm');
// Tauri no debe añadir nonces a style-src: con ellos se ignora 'unsafe-inline'
// y las hojas que xterm crea al arrancar (colores ANSI, negrita, cursiva) no
// se aplican.
const tauriConfig = JSON.parse(await readFile('src-tauri/tauri.conf.json', 'utf8'));
assert(tauriConfig.app.security.csp.includes("style-src 'self' 'unsafe-inline'")
    && JSON.stringify(tauriConfig.app.security.dangerousDisableAssetCspModification) === JSON.stringify(['style-src'])
    && /script-src 'self' 'wasm-unsafe-eval';/u.test(tauriConfig.app.security.csp)
    && !/script-src[^;]*'unsafe-(inline|eval)'/u.test(tauriConfig.app.security.csp),
    'la CSP debe permitir los estilos de xterm y el WebAssembly de las imágenes sin relajar los scripts');
// Imágenes en línea y anchos Unicode modernos, alineados con ConPTY.
assert(terminalPane.includes('term.loadAddon(new Unicode11Addon());') && terminalPane.includes("term.unicode.activeVersion = '11';")
    && terminalPane.includes('sixelSupport: true') && terminalPane.includes('iipSupport: false')
    && terminalPane.includes("if (app.appInfo?.platform === 'windows') alignSixelWithConpty(term, imageAddon);"),
    'la terminal debe cargar los anchos Unicode 11 y las imágenes Sixel alineadas con ConPTY');
// Caja de celdas de un Sixel según ConPTY (VT340: celda 10×20, píxel 2:1 por defecto).
const sixelConpty = await importTypeScript('src/lib/sixel-conpty.ts');
assert.equal(sixelConpty.sixelPixelAspect(undefined, '#0~~'), 2);
assert.equal(sixelConpty.sixelPixelAspect(0, '"1;1;8;60#0~~'), 1, 'los atributos de trama mandan sobre P1');
assert.equal(sixelConpty.sixelPixelAspect(2, '#0'), 5);
assert.equal(sixelConpty.sixelPixelAspect(9, '#0'), 1);
// Con atributos de trama ConPTY deja el cursor en la fila del último píxel
// (23-11, medido en la app): 60 px a 1:1 → 2 filas, 36 px a 1:1 → 1.
assert.equal(sixelConpty.sixelHasRaster('"1;1;8;60#0~~'), true);
assert.equal(sixelConpty.sixelHasRaster('#0~~'), false);
for (const [height, conptyRows] of [[60, 2], [36, 1], [120, 5]]) {
    const box = sixelConpty.conptySixelBox(8, height, 1, { width: 8.4, height: 21 }, true);
    assert.equal(Math.ceil(box.boxHeight / 21) - 1, conptyRows, `Sixel con trama de ${height} px: xterm debe bajar ${conptyRows} filas como ConPTY`);
}
// Filas que baja ConPTY medidas en Windows: 6→0, 18→1, 24→2, 42→4, 60→6, 120→12.
for (const [height, conptyRows] of [[6, 0], [18, 1], [24, 2], [42, 4], [60, 6], [120, 12]]) {
    const box = sixelConpty.conptySixelBox(8, height, 2, { width: 8.4, height: 21 });
    assert.equal(Math.ceil(box.boxHeight / 21) - 1, conptyRows, `Sixel de ${height} px: xterm debe bajar ${conptyRows} filas como ConPTY`);
    assert(box.drawWidth <= box.boxWidth && box.drawHeight <= box.boxHeight, 'la imagen cabe en su caja');
    assert(Math.abs(box.drawWidth / box.drawHeight - 8 / (height * 2)) < 0.02, 'la imagen conserva sus proporciones');
}
const fractional = sixelConpty.conptySixelBox(400, 400, 1, { width: 7.83, height: 19.6 });
assert.equal(Math.ceil(fractional.boxWidth / 7.83), fractional.cols, 'una celda fraccionaria no añade una columna de más');
assert.equal(Math.ceil(fractional.boxHeight / 19.6), fractional.rows, 'una celda fraccionaria no añade una fila de más');
// Seguimiento horizontal del cursor: margen de celdas, ampliación del ancho
// desplazable cuando el cursor no cabe y la línea medida con el prompt.
assert(terminalPane.includes('const margin = Math.min(viewport.clientWidth / 4, cellWidth * 3);')
    && terminalPane.includes('ensureHorizontalRoom(cursorRight + margin + cellWidth * 64, cellWidth);')
    && terminalPane.includes('lineLength += Math.max(0, inputStartColumn);')
    && terminalPane.includes('inputStartColumn = term?.buffer.active.cursorX ?? 0;'),
    'el scroll horizontal debe seguir al cursor con margen y contar el prompt');
// Solo un gesto real bloquea el seguimiento; el desplazamiento nativo del
// textarea de xterm no, y teclear cierra la ventana del gesto.
assert(/const userGesture = horizontalPointerDown\s*\|\| performance\.now\(\) - lastHorizontalGestureAt < HORIZONTAL_GESTURE_WINDOW_MS;/u.test(terminalPane)
    && terminalPane.includes("host.addEventListener('wheel', markGesture, { capture: true, passive: true });")
    && /horizontalScrollLockUntil = 0;\s*\/\/[^\n]*\n[^\n]*\n\s*lastHorizontalGestureAt = 0;/u.test(terminalPane),
    'el scroll nativo del textarea no debe contar como scroll del usuario');

// El Enter de recuperación del primer prompt solo se envía cuando la shell ya
// produjo salida: durante un inicializador lento quedaba en cola y duplicaba
// el prompt, desalineando ConPTY y xterm en casillas diminutas.
assert(/initialPromptRecoveryAttempts >= 6[\s\S]{0,900}?&& firstShellOutputAt > 0\s*&& performance\.now\(\) - firstShellOutputAt >= 2000/u.test(terminalPane)
    && terminalPane.includes('if (firstShellOutputAt === 0) firstShellOutputAt = performance.now();'),
    'el Enter de recuperación no debe enviarse mientras la shell sigue inicializando');

// Entornos y descargas: la carpeta se aplica al confirmar el campo (no en cada
// tecla, que crearía carpetas a medio escribir), los tamaños se miden al entrar
// en Comportamiento y vaciar pide una segunda pulsación.
const settingsPanel = await readFile('src/components/SettingsPanel.svelte', 'utf8');
// La casilla del PATH se bloquea mientras el backend escribe el registro: un
// segundo clic en ese intervalo cruzaba dos escrituras y dejaba entradas
// sueltas en el PATH del usuario.
assert(settingsPanel.includes('if (!pathIntegration || pathIntegrationBusy) return;')
    && settingsPanel.includes('disabled={pathIntegrationBusy} onchange={togglePathIntegration}'),
    'la casilla del PATH debe bloquearse mientras se aplica el cambio');
assert(/data-testid="settings-toolchain-store-dir"[\s\S]{0,400}?oninput=\{\(event\) => event\.stopPropagation\(\)\}[\s\S]{0,200}?commitToolchainStoreDir\(event\.currentTarget\.value\)/u.test(settingsPanel),
    'la carpeta de cachés solo debe guardarse al confirmar el campo');
assert(/if \(section !== "environments" \|\| !toolchainStorePreferenceKey\) return;[\s\S]{0,120}?void refreshToolchainStore\(\);/u.test(settingsPanel),
    'el espacio de las cachés se mide al abrir Entornos y tras guardar la carpeta');
assert(/void refreshToolchainExternal\(remeasureExternal\);\s*try \{\s*const next = await api\.getToolchainStore\(\);/u.test(settingsPanel),
    'las ubicaciones externas se miden aparte y no retrasan las cachés propias');
assert(/if \(!toolchainStoreConfirmClear\) \{\s*toolchainStoreConfirmClear = true;\s*return;\s*\}/u.test(settingsPanel),
    'vaciar las cachés debe pedir confirmación');

// Biblioteca: un `<details open={expr}>` comparte efecto con el resto de
// textos dinámicos del elemento y Svelte vuelve a escribir `open` cada vez
// que cambia uno de ellos. Con el contador de tipos en el resumen, cada casilla
// marcada cerraba la lista. Los desplegables siguen el estado con `bind:open`.
const scriptsPanel = await readFile('src/components/ScriptsPanel.svelte', 'utf8');
assert(!/<details\b[^>]*\sopen=\{/u.test(scriptsPanel)
    && scriptsPanel.includes('data-testid="scripts-types" bind:open={typesOpen}'),
    'la lista de tipos de la Biblioteca debe seguir abierta al marcar casillas');

// Los tipos de archivo del panel son los de la tabla común (26-12): llegan del
// backend y la ventana solo lleva cuáles están marcados.
{
    const types = await importTypeScript('src/lib/script-types.ts');
    const type = (id, byDefault = false) => ({ id, label: id, extensions: [`.${id}`], default: byDefault });
    const shells = { id: 'shells', label: 'Shells', types: [type('bat', true), type('ps1', true), type('sh')] };
    const compiled = { id: 'compiled', label: 'Compilados', types: [type('rs'), type('go')] };
    assert.deepEqual(types.defaultTypes([shells, compiled]), ['bat', 'ps1']);
    assert.deepEqual(types.defaultTypes([]), []);
    assert.deepEqual(types.toggleType(['bat'], 'rs', true), ['bat', 'rs']);
    assert.deepEqual(types.toggleType(['bat', 'rs'], 'rs', true), ['bat', 'rs'], 'marcar dos veces no repite el tipo');
    assert.deepEqual(types.toggleType(['bat', 'rs'], 'bat', false), ['rs']);
    assert.deepEqual(types.toggleType(['bat'], 'rs', false), ['bat']);
    assert.deepEqual(types.toggleGroup(['bat'], shells), ['bat', 'ps1', 'sh'], 'a medias, se completa');
    assert.deepEqual(types.toggleGroup(['bat', 'rs', 'ps1', 'sh'], shells), ['rs'], 'entero, se quita sin tocar los demás');
    assert.deepEqual(types.toggleGroup([], compiled), ['rs', 'go']);
    assert.equal(types.typesToScan(null, [], true), undefined, 'la primera vez deciden los de fábrica del backend');
    assert.deepEqual(types.typesToScan(['rs'], ['bat', 'rs'], true), ['bat', 'rs']);
    assert.deepEqual(types.typesToScan(['rs'], ['bat', 'rs'], false), ['rs'], 'un escaneo corto solo pide lo marcado');
    assert.deepEqual(types.typesToScan([], ['bat'], false), []);
    assert.equal(types.needsScan(['bat'], ['bat', 'ps1'], true), false, 'desmarcar no vuelve al disco');
    assert.equal(types.needsScan(['bat', 'rs'], ['bat'], true), true);
    assert.equal(types.needsScan(['bat'], ['bat', 'ps1'], false), true, 'si se quedó corto, desmarcar deja sitio a lo demás');

    // Ninguna lista propia: ni extensiones ni tipos con su nombre.
    assert(scriptsPanel.includes('data?.filters') && !/['"]\.(?:py|js|rs|sh|ps1|bat|sql|jar)['"]/u.test(scriptsPanel)
        && !/FILTER_GROUPS|FileCategory/u.test(scriptsPanel), 'la Biblioteca no lleva su propia lista de tipos');
    const sharedTypes = await readFile('src/lib/types.ts', 'utf8');
    assert(!/FileCategory|FilterOption/u.test(sharedTypes), 'los tipos de archivo no se enumeran en la ventana');

    // Los grupos se llaman igual en la tabla, en Ajustes y en el catálogo.
    const runners = await readFile('src-tauri/src/scripts/runners.rs', 'utf8');
    const spanishTexts = JSON.parse(await readFile('src-tauri/locales/es.json', 'utf8'));
    const groupsSource = await readFile('src/lib/windows-integration.ts', 'utf8');
    const rows = (pattern) => Object.fromEntries([...runners.matchAll(pattern)].map((match) => [match[1], match[2]]));
    const ids = rows(/Group::(\w+) => "([a-z]+)"/gu);
    const labels = rows(/Group::(\w+) => "([A-ZÁÉÍÓÚ][^"]*)"/gu);
    assert(Object.keys(ids).length >= 10, 'no se leen los grupos de runners.rs');
    assert.deepEqual(Object.keys(labels).sort(), Object.keys(ids).sort(), 'cada grupo de la tabla tiene su nombre');
    for (const [group, id] of Object.entries(ids)) {
        assert.equal(spanishTexts[`settings.assocGroup.${id}`], labels[group], `${id}: el nombre de la tabla es el del catálogo`);
        assert(groupsSource.includes(`${id}: '${labels[group]}'`), `${id}: Ajustes usa el mismo nombre`);
    }
}

// Temas: sin recolorear solo cambian el acento sobre la base de «Negro y
// plata», que es lo de fábrica (27-12); un tema propio trae sus
// colores y su ANSI. Las reglas tienen que coincidir con `effective_palette`
// de preferences.rs.
const themeModule = await importTypeScript('src/lib/theme.ts');
const palette = (background, accent, text = '#cccccc') => ({
    background, surface: background, surfaceAlt: background, border: background, text, muted: text,
    accent, accentSoft: accent, terminalBackground: background, terminalForeground: text, selection: accent,
});
const presets = [
    { id: 'silver', label: 'Plata', description: '', palette: palette('#080808', '#b8bec6') },
    { id: 'winslim', label: 'Cian', description: '', palette: palette('#071016', '#0078d4', '#d4e4ec') },
    { id: 'crimson', label: 'Carmesí', description: '', palette: palette('#120b0c', '#e05561') },
    { id: 'gold', label: 'Amarillo', description: '', palette: palette('#12100a', '#e6c229', '#f1ead0') },
];
const neutral = themeModule.effectivePalette('crimson', { customThemes: [], themeRecolorAll: false }, presets);
assert.equal(neutral.background, '#080808', 'sin recolorear, un tema de fábrica conserva el fondo neutro');
assert.equal(neutral.accent, '#e05561', 'y aporta su acento');
assert.equal(themeModule.effectivePalette('crimson', { customThemes: [], themeRecolorAll: true }, presets).background, '#120b0c');
// 20-12, Romen: «el tema cian técnico, aun con la opción de recolorear toda
// la interfaz con el tema, no la recolorea».
assert.equal(themeModule.effectivePalette('winslim', { customThemes: [], themeRecolorAll: true }, presets).background, '#071016',
    'Cian técnico recolorea la interfaz');
assert.equal(themeModule.effectivePalette('winslim', { customThemes: [], themeRecolorAll: false }, presets).background, '#080808',
    'y sin recolorear usa la base neutra como los demás');
// Los de fábrica se leen: el texto y el gris sobre los paneles, y el acento
// sobre el fondo de lo activo (29-12: ocho de los quince no llegaban).
{
    const source = await readFile('src-tauri/src/config/preferences.rs', 'utf8');
    const all = [...source.matchAll(/theme!\(\s*"(\w+)",\s*"[^"]+",\s*"[^"]+",\s*((?:"#[0-9a-f]{6}",?\s*)+)\)/gu)];
    assert.equal(all.length, 15, 'los quince estilos de fábrica');
    for (const [, id, list] of all) {
        const [, surface, surfaceAlt, , text, muted, accent, soft] = list.match(/#[0-9a-f]{6}/gu);
        for (const [what, ink, under] of [['el texto', text, surface], ['el gris', muted, surface], ['el gris', muted, surfaceAlt], ['el texto', text, soft], ['el acento', themeModule.accentOnSoft(accent, soft), soft]]) {
            assert(themeModule.contrastRatio(ink, under) >= 4.5, `${id}: ${what} no se lee sobre ${under}`);
        }
    }
    assert.equal(themeModule.accentOnSoft('#b8bec6', '#34383d'), '#b8bec6', 'un acento que ya se lee no cambia');
}
// Alto contraste (20-12): una casilla para cualquier tema que se aplica al
// pintar; lo guardado no cambia.
{
    const saved = {
        themeHighContrast: true, uiBackgroundColor: '#12100a', uiSurfaceColor: '#232012', uiSurfaceAltColor: '#1a170d',
        uiBorderColor: '#4a4326', uiTextColor: '#f1ead0', uiMutedColor: '#a39a74', accentColor: '#3a2f00', accentSoftColor: '#4a3f0f',
        terminalBackground: '#100e08', terminalForeground: '#f1ead0', terminalCursorColor: '#e6c229', terminalSelectionColor: '#5c4f16',
        terminalAnsiColors: [],
    };
    const frozen = JSON.stringify(saved);
    const painted = themeModule.highContrastPreferences(saved);
    assert.equal(JSON.stringify(saved), frozen, 'el alto contraste no toca las preferencias guardadas');
    assert.equal(painted.uiTextColor, '#ffffff');
    assert.equal(painted.terminalBackground, '#000000');
    assert.equal(painted.terminalForeground, '#ffffff');
    assert(themeModule.contrastRatio(painted.accentColor, painted.uiSurfaceColor) >= 7, `el acento se lee a 7:1 (${painted.accentColor})`);
    assert(themeModule.contrastRatio(painted.uiMutedColor, painted.uiSurfaceColor) >= 7, 'el texto secundario también');
    assert.equal(painted.terminalAnsiColors.length, 16, 'la paleta ANSI se aclara aunque el tema no traiga una propia');
    for (const color of painted.terminalAnsiColors.slice(1)) {
        assert(themeModule.contrastRatio(color, '#000000') >= 4.5, `ANSI ${color} legible sobre negro`);
    }
    const off = themeModule.highContrastPreferences({ ...saved, themeHighContrast: false });
    assert.equal(off.uiTextColor, '#f1ead0', 'apagado no cambia nada');
    assert.equal(themeModule.terminalTheme({ ...saved, terminalAnsiColors: [] }, presets).foreground, '#ffffff',
        'xterm también pinta en alto contraste');
}
const mine = { id: 'custom-mio', label: 'Mío', palette: palette('#101010', '#ff0000'), ansi: themeModule.DEFAULT_ANSI_COLORS };
const patch = themeModule.themePreferencePatch('custom-mio', { customThemes: [mine], themeRecolorAll: false }, presets);
assert.equal(patch.uiBackgroundColor, '#101010');
assert.equal(patch.terminalAnsiColors.length, 16);
assert.deepEqual([patch.themeParts, patch.themeShells], [{}, {}], 'un estilo sin colores por pieza quita los del anterior');
{
    const parts = { tab: { background: '#112233' } }; const shells = { cmd: { colors: { terminalBackground: '#001122' } } };
    const own = themeModule.themePreferencePatch('custom-mio', { customThemes: [{ ...mine, parts, shells }], themeRecolorAll: false }, presets);
    assert.deepEqual([own.themeParts, own.themeShells], [parts, shells], 'un estilo propio trae los suyos');
    assert.notEqual(own.themeParts, parts, 'copiados: tocar uno no cambia el guardado');
}
assert.notEqual(patch.terminalAnsiColors, mine.ansi, 'la paleta ANSI se copia, no se comparte');
// Los colores que no son de la paleta (estado, cursor) también son del tema.
assert.equal(themeModule.themePreferencePatch('custom-mio', { customThemes: [{ ...mine, colors: { uiDangerColor: '#aa00ff' } }], themeRecolorAll: false }, presets).uiDangerColor,
    '#aa00ff', 'un tema propio devuelve sus colores de estado');
assert(!('uiDangerColor' in patch), 'y uno guardado antes, sin ellos, deja los que haya');
{
    const preferencesRust = await readFile('src-tauri/src/config/preferences.rs', 'utf8');
    const rustExtra = [...preferencesRust.match(/const THEME_EXTRA_COLORS: \[&str; \d+\] = \[([\s\S]*?)\];/u)[1].matchAll(/"(\w+)"/gu)].map((match) => match[1]);
    assert.deepEqual([...themeModule.THEME_EXTRA_COLORS].sort(), rustExtra.sort(), 'theme.ts y preferences.rs guardan los mismos colores en un tema propio');
    const palettes = themeModule.ANSI_PALETTES;
    assert.equal(new Set(palettes.map((entry) => entry.id)).size, palettes.length, 'cada paleta ANSI tiene su id');
    for (const { id, colors } of palettes) {
        assert(colors.length === 16 && colors.every((color) => /^#[0-9a-f]{6}$/u.test(color)), `paleta ${id}: 16 colores #rrggbb en minúsculas`);
    }
}
const ansiTheme = themeModule.terminalTheme({ ...patch, terminalAnsiColors: themeModule.DEFAULT_ANSI_COLORS }, presets);
assert.equal(ansiTheme.brightWhite, '#eeeeec');
assert.equal(themeModule.terminalTheme({ ...patch, terminalAnsiColors: [] }, presets).brightBlack, '#808080', 'sin paleta propia, la de fábrica con un gris que se lee');
// Una variable que pone `applyTheme` y no usa ninguna regla es un ajuste que no
// hace nada: le pasaba al margen interior de la terminal.
{
    const files = (await readdir('src', { recursive: true })).filter((name) => /\.(?:svelte|css|ts)$/u.test(name));
    const used = (await Promise.all(files.map((name) => readFile(`src/${name}`, 'utf8')))).join('\n');
    const painted = [...(await readFile('src/lib/theme.ts', 'utf8')).matchAll(/setProperty\('(--[a-z-]+)'/gu)].map(([, name]) => name);
    assert(painted.length > 20);
    assert.deepEqual(painted.filter((name) => !used.includes(`var(${name}`)), [], 'variables que no usa nadie');
}
// Un tema instalable solo pinta: lo guardado por el usuario no cambia, y el
// alto contraste sigue mandando por encima.
{
    const { skinPreferences, usesOwnColors, USER_STYLE } = await importTypeScript('src/lib/skin.ts');
    const skinParts = await importTypeScript('src/lib/skin-parts.ts');
    const saved = { accentColor: '#111111', terminalBackground: '#000000', terminalAnsiColors: ['x'], themeHighContrast: false };
    const skin = { colors: { accentColor: '#33ff88' }, ansi: [] };
    assert.equal(skinPreferences(saved, null), saved, 'sin tema instalable no se toca nada');
    assert.deepEqual(skinPreferences(saved, skin), { ...saved, accentColor: '#33ff88' }, 'lo que el tema no dice se queda como estaba');
    assert.equal(saved.accentColor, '#111111');
    assert.equal(skinPreferences(saved, { ...skin, ansi: Array(16).fill('#010203') }).terminalAnsiColors.length, 16);
    assert.equal(themeModule.highContrastPreferences(skinPreferences({ ...saved, themeHighContrast: true }, skin)).uiTextColor, '#ffffff');
    // Una combinación: solo su acento sobre los colores del tema, o todos los
    // suyos con «Recolorear toda la interfaz».
    const presets = [{ id: themeModule.NEUTRAL_THEME_ID, palette: { background: '#080808', surface: '#191919', surfaceAlt: '#111111', border: '#3b3d40', text: '#e6e6e6',
        muted: '#a2a4a7', accent: '#b8bec6', accentSoft: '#34383d', terminalBackground: '#0d0d0d', terminalForeground: '#e0e0e0', selection: '#4b5056' } }];
    const styled = { colors: { accentColor: '#33ff88', uiSurfaceColor: '#001100', uiTextColor: '#aaffaa' }, ansi: [],
        styles: [{ id: 'ambar', name: 'Ámbar', colors: { accentColor: '#ffb000', uiSurfaceColor: '#221100' }, ansi: Array(16).fill('#aa5500') }] };
    const paint = (extra, style) => skinPreferences({ ...saved, ...extra }, styled, style, presets);
    assert.equal(paint({}, '').uiSurfaceColor, '#001100', 'el original, tal como lo hizo su autor, sin mirar la casilla');
    assert.equal(paint({ themeRecolorAll: false }, 'ambar').accentColor, '#ffb000');
    assert.equal(paint({ themeRecolorAll: false }, 'ambar').uiSurfaceColor, '#001100', 'sin la casilla, la base del propio tema');
    assert.equal(paint({ themeRecolorAll: false }, 'ambar').uiBackgroundColor, '#080808', 'y la de «Negro y plata» en lo que el tema no dice');
    assert.deepEqual(paint({ themeRecolorAll: false }, 'ambar').terminalAnsiColors, ['x'], 'y los ANSI del usuario');
    const full = paint({ themeRecolorAll: true }, 'ambar');
    assert.deepEqual([full.uiSurfaceColor, full.uiTextColor, full.terminalCursorColor, full.terminalAnsiColors[1]], ['#221100', '#aaffaa', '#ffb000', '#aa5500'],
        'con ella, todo; lo que el estilo no dice sale del tema, y el cursor de su acento');
    assert.notEqual(full.accentSoftColor, undefined);
    assert.equal(paint({}, 'borrado').uiSurfaceColor, '#001100', 'un estilo que ya no existe es el original');
    assert.equal(paint({}, USER_STYLE).accentColor, '#111111', '«Tus colores» no toca ninguno');
    assert.deepEqual([['', false], ['ambar', false], [USER_STYLE, false], ['', true]].map(([style, themeHighContrast]) => usesOwnColors({ themeHighContrast }, styled, style)),
        [true, false, false, false], 'los colores fijos de una pieza, solo en el original y sin alto contraste');
    assert.equal(themeModule.highContrastPreferences(paint({ themeRecolorAll: true, themeHighContrast: true }, 'ambar')).uiTextColor, '#ffffff', 'el alto contraste, encima de cualquier estilo');
    // En los de fábrica se lee todo, con cada combinación, con la casilla y sin ella.
    const factory = await Promise.all((await readdir('src-tauri/resources/themes')).map(async (name) => JSON.parse(await readFile(`src-tauri/resources/themes/${name}`, 'utf8'))));
    const light = (hex) => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16) / 255).map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)).reduce((sum, v, i) => sum + v * [0.2126, 0.7152, 0.0722][i], 0);
    const contrast = (one, other) => { const [high, low] = [light(one), light(other)].sort((a, b) => b - a); return (high + 0.05) / (low + 0.05); };
    const dim = [];
    assert(factory.length >= 10);
    for (const theme of factory) {
        assert(theme.styles.length >= 2 && theme.ansi.length === 16, `${theme.id}: sin combinaciones o sin colores de terminal`);
        for (const style of ['', ...theme.styles.map(({ id }) => id)]) for (const themeRecolorAll of [false, true]) {
            const shown = skinPreferences({ themeRecolorAll }, theme, style, presets);
            const need = (front, back, min) => { const got = contrast(shown[front], shown[back]); if (got < min) dim.push(`${theme.id}/${style || 'original'}${themeRecolorAll ? '' : ' sin recolorear'}: ${front} sobre ${back} ${got.toFixed(2)} < ${min}`); };
            for (const back of ['uiBackgroundColor', 'uiSurfaceColor', 'uiSurfaceAltColor', 'accentSoftColor']) {
                need('uiTextColor', back, 7); need('uiMutedColor', back, back === 'accentSoftColor' ? 4.5 : 6.9); need('accentColor', back, 4.5);
            }
            need('terminalForeground', 'terminalBackground', 9); need('terminalForeground', 'terminalSelectionColor', 4.5);
            shown.terminalAnsiColors.forEach((color, index) => { if (index && contrast(color, shown.terminalBackground) < 4.5) dim.push(`${theme.id}/${style}: ANSI ${index}`); });
        }
    }
    assert.deepEqual(dim, [], 'colores de los temas de fábrica que no se leen');
    // Ni con letra diminuta: en la ventana y en los temas, nada baja de 11 px.
    const sheets = (await readdir('src/components')).filter((name) => name.endsWith('.svelte')).map((name) => `src/components/${name}`).concat('src/App.svelte', 'src/styles/app.css');
    const tiny = (await Promise.all(sheets.map(async (file) => [...(await readFile(file, 'utf8')).matchAll(/font-size: (?:calc\()?([\d.]+)px/gu)].filter(([, size]) => size < 11).map(([rule]) => `${file}: ${rule}`)))).flat()
        .concat(factory.flatMap((theme) => Object.entries(theme.parts).filter(([, { fontSize }]) => fontSize < 11).map(([part, { fontSize }]) => `${theme.id}: ${part} a ${fontSize} px`)));
    assert.deepEqual(tiny, [], 'letra por debajo de 11 px');
    // Los de ejemplo sirven de plantilla: solo usan las anclas documentadas.
    const es = JSON.parse(await readFile('src-tauri/locales/es.json', 'utf8'));
    const parts = new Set(['toolbar', 'tabs', 'tab', 'workspace', 'explorer', 'terminals', 'terminal', 'chat', 'panel', 'panel-header', 'menu', 'notice', 'dialog', 'menu-separator', 'explorer-path', 'explorer-item', 'chat-question', 'chat-answer', 'chat-field', 'search']);
    const markup = (await Promise.all(['src/App.svelte', ...['Toolbar', 'TabBar', 'ExplorerSidebar', 'AgentChats', 'Panel', 'CommandPalette', 'MenuItems', 'AgentChat', 'TerminalPane'].map((name) => `src/components/${name}.svelte`)]
        .map((file) => readFile(file, 'utf8')))).join('\n');
    const guide = await readFile('documentacion/uso/configuracion/temas-instalables.md', 'utf8');
    for (const part of parts) {
        assert(markup.includes(`data-part="${part}"`), `ninguna parte de la ventana es data-part="${part}"`);
        assert(guide.includes(`\`${part}\``), `la guía de temas no explica data-part=${part}`);
    }
    // Y no se deja nada de lo que admite el archivo: botones, zonas, números,
    // iconos y colores.
    const vocabulary = JSON.parse(await readFile('src-tauri/resources/theme-parts.json', 'utf8'));
    const known = [...Object.values(vocabulary.bars).flatMap(({ start, center, end }) => [...start, ...center, ...end]), ...Object.keys(vocabulary.bars),
        ...vocabulary.areas, ...vocabulary.shells, ...Object.keys(vocabulary.numbers), ...Object.keys(vocabulary.icons), ...Object.keys(skinParts.COLOR_VARS)];
    assert.deepEqual(known.filter((name) => !guide.includes(`\`${name}\``)), [], 'la guía de temas no explica todo lo que admite el archivo');
    for (const id of (await readdir('src-tauri/resources/themes')).map((name) => name.replace('.wterminal-theme', ''))) {
        const theme = JSON.parse(await readFile(`src-tauri/resources/themes/${id}.wterminal-theme`, 'utf8'));
        for (const [, part] of theme.css.matchAll(/data-part='([^']+)'/gu)) assert(parts.has(part), `${id}: ${part} no es un ancla`);
        assert(!/\.[a-z]/iu.test(theme.css.replace(/\d\.\d/gu, '')), `${id}: usa clases internas, que pueden cambiar`);
        assert.deepEqual([theme.name, theme.description], [es[`skin.${id}`], es[`skin.${id}Hint`]], `${id}: el archivo y los idiomas dicen lo mismo`);
        for (const [menu, { label }] of Object.entries(theme.menus)) assert.equal(label, es[`skin.menu.${menu}`], `${id}: el menú ${menu} no está traducido`);
    }
    // Mover, agrupar y cambiar piezas, como lo hace el editor.
    {
        const { arrangeBar, barControls, barOf, barSizes, BAR_IDS, FACTORY_ICONS, ICONS, locate, moveItem, partColors, partDeclarations, partKeys, partsCss, putInMenu, setPart, skinDraft, AREAS, canGroup, isContextMenu, menuGroups, SHELLS, shellFamily, stepItem } = skinParts;
        const layout = { toolbar: 'top', tabs: 'top', explorer: 'left', chat: 'right', buttons: 'auto' };
        const all = (skin, bar) => { const { start, center, end } = arrangeBar(bar, skin); return [...start, ...center, ...end].flatMap((item) => (item.startsWith('menu:') ? skin.menus[item.slice(5)].items : [item])).sort(); };
        // Pase lo que pase, cada barra conserva todos sus botones, una vez cada uno.
        const complete = (skin, what) => { for (const bar of BAR_IDS) assert.deepEqual(all(skin, bar), barControls(bar).sort(), `${what}: ${bar}`); };
        const draft = skinDraft('Mi tema ñandú', ['mi-tema-nandu']);
        assert.equal(draft.id, 'mi-tema-nandu-2', 'un id válido y libre');
        assert(/^tema-/u.test(skinDraft('テーマ', []).id), 'un nombre sin letras latinas también tiene id');
        assert.deepEqual([draft.styles, draft.parts, draft.css], [[], {}, ''], 'los estilos son opcionales');
        complete(draft, 'recién creado');
        assert.deepEqual(arrangeBar('toolbar', { bars: { toolbar: { start: ['settings', 'inventado', 'settings'] } }, menus: {} }).start, ['settings', 'environment', 'refresh', 'favorites'],
            'lo desconocido y lo repetido no entran; lo que no se nombra sigue en su sitio');
        const order = arrangeBar('toolbar', draft);
        assert.deepEqual(moveItem(order, 'projects', 'center', 99).center, ['projects']);
        assert.deepEqual(moveItem(order, 'projects', 'end', 1).end, ['library', 'projects', 'dependencies', 'settings', 'language']);
        assert.equal(order.end[0], 'projects', 'mover no toca el orden de partida');
        // Menús: uno nuevo ocupa el sitio del botón; el que se queda vacío se va, con su ficha.
        assert.equal(putInMenu(draft, 'toolbar', 'library', 'new', 'Cosas'), 'menu-1');
        assert.deepEqual(arrangeBar('toolbar', draft).end, ['projects', 'menu:menu-1', 'dependencies', 'settings', 'language']);
        assert.equal(putInMenu(draft, 'toolbar', 'projects', 'menu-1'), 'menu-1');
        assert.deepEqual(draft.menus['menu-1'], { label: 'Cosas', items: ['library', 'projects'] });
        assert.deepEqual([barOf(draft, 'projects'), barOf(draft, 'menu:menu-1'), barOf(draft, 'chat-new'), barOf(draft, 'nada')], ['toolbar', 'toolbar', 'chat', undefined]);
        assert.deepEqual(locate(arrangeBar('toolbar', draft), 'projects', draft.menus), { side: 'end', index: 0, menu: 'menu-1' });
        complete(draft, 'con un menú');
        assert.equal(putInMenu(draft, 'toolbar', 'environment', 'new'), null, 'el selector de entorno no cabe en un menú');
        assert.equal(putInMenu(draft, 'toolbar', 'settings', 'new'), 'menu-2', 'cada menú, con su id');
        assert.equal(putInMenu(draft, 'toolbar', 'settings', 'menu-1'), 'menu-1');
        assert.deepEqual(Object.keys(draft.menus), ['menu-1']);
        setPart(draft, 'menu:menu-1', 'radius', 9);
        for (const control of ['library', 'projects', 'settings']) putInMenu(draft, 'toolbar', control, null);
        assert.deepEqual([draft.menus, draft.parts], [{}, {}], 'el último que sale se lleva el menú y su ficha');
        complete(draft, 'tras deshacer los menús');
        const copy = skinDraft('Copia', [], draft);
        copy.bars.toolbar.start.push('x');
        assert(!draft.bars.toolbar.start.includes('x'), 'la copia no comparte nada con el original');
        // Vaciar la última propiedad quita la ficha: el archivo no acumula restos.
        setPart(draft, 'tab', 'radius', 4); setPart(draft, 'tab', 'bold', false);
        assert.deepEqual(draft.parts.tab, { radius: 4, bold: false });
        setPart(draft, 'tab', 'radius', undefined); setPart(draft, 'tab', 'bold', undefined);
        assert.deepEqual(draft.parts, {});
        // Todo lo que ofrece el editor en una pieza cambia su CSS.
        const samples = { content: 'icon', icon: 'star', label: 'Hola', hidden: true, font: 'Arial', bold: true, italic: true, uppercase: true, textAlign: 'right',
            color: 'accentColor', background: '#112233', borderColor: 'transparent', hoverColor: 'uiTextColor', hoverBackground: 'uiBorderColor', activeColor: 'uiTextColor', activeBackground: 'uiBorderColor',
            borderStyle: 'dashed', iconSide: 'top', gradient: 'uiTextColor', iconColor: 'accentColor', shadowColor: 'accentColor', hoverBorderColor: 'accentColor', activeBorderColor: 'accentColor' };
        for (const part of [...AREAS, ...BAR_IDS.flatMap(barControls), 'menu:uno', ...SHELLS.flatMap((shell) => [`tab@${shell}`, `terminal@${shell}`])]) {
            for (const toolbar of ['top', 'left']) {
                const where = { ...layout, toolbar, tabs: toolbar };
                for (const key of partKeys(part, where)) {
                    if (key === 'icon' || key === 'label') continue; // Los pinta el componente, no el CSS.
                    assert.notEqual(partsCss({ layout: where, parts: { [part]: { [key]: samples[key] ?? 20 } } }), '', `${part}.${key} se ofrece y no hace nada`);
                }
            }
        }
        // El alto de un botón que puede llevar dos líneas es el mínimo: fijo, el texto se salía por abajo.
        assert(/height: auto; min-height: 36px/u.test(partsCss({ layout, parts: { 'panel-button': { size: 36 } } })));
        assert(/height: 30px; min-height: 30px/u.test(partsCss({ layout, parts: { tab: { size: 30 } } })), 'una pestaña es de una línea: su alto es fijo');
        // Bordes: un lado suelto no saca los otros, y elegir solo el trazo enseña el de siempre.
        assert.deepEqual(partDeclarations({ borderBottom: 3 }), { 'border-bottom-width': '3px', 'border-bottom-style': 'solid' });
        assert.deepEqual(partDeclarations({ borderStyle: 'dashed' }), { 'border-width': '1px', 'border-style': 'dashed' });
        assert.deepEqual(partDeclarations({ borderTop: 2, borderStyle: 'dotted' }), { 'border-top-width': '2px', 'border-top-style': 'dotted' });
        assert.deepEqual(partDeclarations({ radius: 4, radiusTopLeft: 0, opacity: 50 }), { 'border-radius': '4px', 'border-top-left-radius': '0px', opacity: '0.5' });
        // Los colores fijos de lo nuevo tampoco salen fuera del «Original».
        for (const key of ['gradient', 'iconColor', 'hoverBorderColor', 'activeBorderColor']) assert.equal(partsCss({ layout, parts: { tab: { [key]: '#123456' } } }, false), '', `${key} fijo fuera del original`);
        assert(!partsCss({ layout, parts: { tab: { shadowColor: '#123456', shadow: 4 } } }, false).includes('#123456'));
        assert(partsCss({ layout, parts: { 'chat-toggle': { content: 'both' } } }).includes('padding-inline'), 'un icono al que se le pone texto lleva margen');
        for (const own of [{ projects: { content: 'both' } }, { 'chat-toggle': { content: 'both', paddingX: 3 } }]) assert(!partsCss({ layout, parts: own }).includes('padding-inline'));
        assert(partsCss({ layout, parts: { tab: { shadow: 4 } } }).includes(':not(.drop-before, .drop-after)'), 'la sombra no tapa dónde cae una pestaña');
        assert(!partKeys('terminal', layout).has('font') && !partKeys('terminal@cmd', layout).has('fontSize'), 'la letra de la terminal es del usuario');
        for (const control of BAR_IDS.flatMap(barControls).filter(canGroup).filter((id) => id !== 'running')) assert(ICONS[FACTORY_ICONS[control]], `${control} no tiene icono de fábrica`);
        // De uno en uno se llega del primer puesto al último de cualquier barra o
        // menú, pasando por todos y sin perder nada; y de vuelta.
        for (const bar of BAR_IDS) {
            let walk = arrangeBar(bar, null);
            const count = barControls(bar).length;
            const item = [...walk.start, ...walk.center, ...walk.end][0];
            const at = () => [...walk.start, ...walk.center, ...walk.end].indexOf(item);
            const visited = new Set([at()]);
            for (let step = 0; step < count + 3; step += 1) { walk = stepItem(walk, item, 1); visited.add(at()); }
            assert.deepEqual([visited.size, at(), walk.end.at(-1)], [count, count - 1, item], `${bar}: no se llega al final`);
            for (let step = 0; step < count + 3; step += 1) walk = stepItem(walk, item, -1);
            assert.deepEqual([at(), walk.start[0]], [0, item], `${bar}: no se vuelve al principio`);
            assert.deepEqual([...walk.start, ...walk.center, ...walk.end].sort(), barControls(bar).sort());
        }
        // Los menús del botón derecho: sus opciones son las de verdad, en grupos,
        // y ninguna se puede meter en un menú de barra.
        const { TERMINAL_MENU_CONTROLS, TERMINAL_MENU_ITEMS } = await importTypeScript('src/lib/terminal-menu.ts');
        assert.deepEqual(Object.values(TERMINAL_MENU_CONTROLS).sort(), [...TERMINAL_MENU_ITEMS].sort());
        assert.deepEqual(Object.keys(TERMINAL_MENU_CONTROLS).sort(), barControls('terminal-menu').sort());
        const contextMenus = BAR_IDS.filter(isContextMenu);
        assert.equal(contextMenus.length, 3);
        for (const menu of contextMenus) for (const option of barControls(menu)) assert(!canGroup(option), `${option} no va en un menú de barra`);
        const ordered = skinDraft('Menús', []);
        ordered.bars['tab-menu'] = { start: ['tab-close'], center: [], end: ['tab-colors'] };
        ordered.parts['tab-split'] = { hidden: true };
        assert.deepEqual(menuGroups('tab-menu', ordered, () => true), [['tab-close', 'tab-rename'], ['tab-colors']], 'orden y grupos del tema, sin lo oculto');
        assert.deepEqual(menuGroups('tab-menu', ordered, () => false), [], 'sin nada que enseñar no quedan grupos vacíos');
        // Cada clase de terminal, con lo suyo; lo que no diga, como en todas.
        const { shellPreferences, showsUserColors, windowCss } = await importTypeScript('src/lib/skin.ts');
        assert.deepEqual([['cmd'], ['powershell'], ['bash'], ['fish'], ['repl'], ['android'], [undefined, 'lang:python'], [undefined, 'pwsh'], [undefined, 'cmd'], [undefined, 'wsl:Ubuntu']].map((args) => shellFamily(...args)),
            ['cmd', 'powershell', 'bash', 'bash', 'repl', 'bash', 'repl', 'powershell', 'cmd', 'bash']);
        const base = { terminalBackground: '#000000', terminalForeground: '#ffffff', terminalAnsiColors: ['x'] };
        const perShell = { shells: { cmd: { colors: { terminalBackground: '#101010' } }, repl: { colors: {}, ansi: Array(16).fill('#aabbcc') } } };
        const mine = { themeHighContrast: false, themeShells: { cmd: { colors: { terminalBackground: '#202020', terminalCursorColor: '#ff0000' } } }, themeParts: { 'chat-question': { background: '#123456', color: 'accentColor' } } };
        const themed = { ...skinDraft('Con colores', []), ...perShell, colors: { accentColor: '#33ff88' } };
        const shaped = { ...themed, colors: {} };
        const shell = (skin, style, name, saved = mine) => shellPreferences(base, saved, skin, style, name);
        assert.deepEqual(shell(themed, '', 'cmd'), { ...base, terminalBackground: '#101010' }, 'un tema con sus colores: los suyos, no los del estilo del usuario');
        assert.equal(shell(themed, '', 'repl').terminalAnsiColors[3], '#aabbcc');
        assert.equal(shell(themed, '', 'bash'), base);
        for (const [skin, style] of [[null, ''], [themed, 'user'], [shaped, '']]) assert.deepEqual([shell(skin, style, 'cmd').terminalBackground, shell(skin, style, 'cmd').terminalCursorColor], ['#202020', '#ff0000'], 'sin tema, con «Tus colores» o con uno que solo da la forma: los del usuario');
        // Lo mismo con los colores de cada pieza, que van después de los del tema.
        assert.deepEqual([showsUserColors(null, ''), showsUserColors(themed, ''), showsUserColors(themed, 'user'), showsUserColors(shaped, '')], [true, false, true, true]);
        shaped.parts['chat-question'] = { background: '#654321' };
        shaped.css = '.x { color: red; }';
        const painted = windowCss(shaped, '', mine);
        assert(painted.indexOf('#123456') > painted.indexOf('color: red') && painted.indexOf('color: red') > painted.indexOf('#654321'), 'el tema, su CSS y al final el estilo del usuario');
        assert(!windowCss(themed, '', mine).includes('#123456'), 'un tema con sus colores no los mezcla con los del usuario');
        assert.equal(windowCss(null, '', { ...mine, themeParts: {} }).trim(), '', 'sin tema ni piezas, nada que poner');
        const edged = (part, colors, skin = null) => windowCss(skin, '', { ...mine, themeParts: { [part]: colors } });
        assert(edged('explorer-item', { borderColor: '#abcdef' }).includes('border-width: 1px'), 'el color de borde de una pieza sin borde lo saca');
        assert(/border-color: transparent/u.test(edged('menu-copy', { hoverBorderColor: '#abcdef' })), 'solo con el ratón encima: en reposo, su sitio y nada más');
        assert(!edged('panel', { borderColor: '#abcdef' }).includes('border-width'), 'la que ya tiene borde sigue con su grosor');
        assert(!edged('explorer-item', { borderColor: '#abcdef' }, { ...shaped, css: '', parts: { 'explorer-item': { borderWidth: 3 } } }).includes('border-width: 1px'), 'y la que lo tiene por el tema, con el del tema');
        const contrast = windowCss(null, '', { ...mine, themeHighContrast: true });
        assert(!contrast.includes('#123456') && contrast.includes('var(--accent)'), 'en alto contraste, los fijos no; los que nombran un color general, sí');
        assert(partsCss({ layout, parts: { 'tab@cmd': { radius: 1 }, tab: { radius: 2 } } }).indexOf('data-shell') > partsCss({ layout, parts: { 'tab@cmd': { radius: 1 }, tab: { radius: 2 } } }).indexOf('2px'), 'lo de una shell, después de lo de todas');
        // El editor nombra todas las piezas y todas sus partes.
        const { partLabel, SKIN_VIEWS, viewLabel } = await importTypeScript('src/lib/skin-labels.ts');
        const translate = (key, fallback) => { assert(key in es, `falta el texto ${key}`); return fallback; };
        for (const part of [...AREAS, ...BAR_IDS.flatMap(barControls), ...BAR_IDS.filter((bar) => bar !== 'explorer-actions')]) assert(partLabel(translate, part) !== part, `${part} no tiene nombre en el editor`);
        for (const view of SKIN_VIEWS) assert(viewLabel(translate, view) !== view || view === 'cmd', `${view} no tiene nombre en la barra del editor`);
        for (const shell of SHELLS) assert(SKIN_VIEWS.includes(shell), `${shell} no sale en la barra del editor`);
        // Un aviso nuevo, o se puede cambiar con un tema o está protegido de él.
        for (const [tag] of (await readFile('src/App.svelte', 'utf8')).matchAll(/<div\s+class="(?:update|suggestion|terminal-only-guide)(?: [^"]*)?"[^>]*>/gu)) {
            assert(/data-part="notice"|data-protected/u.test(tag), `aviso fuera de los temas: ${tag.slice(0, 120)}`);
        }
        assert.equal(partDeclarations({ width: 90 })['max-width'], '90px');
        assert.deepEqual(partDeclarations({ width: 90 }, 'horizontal'), {}, 'el ancho de una barra tumbada es el de la ventana');
        assert.deepEqual(partColors({ color: '#112233', background: 'accentColor' }, 'rest', false), { background: 'var(--accent)' }, 'con un estilo, los colores fijos no valen');
        assert.deepEqual(barSizes({ layout: { ...layout, toolbar: 'left' }, parts: { toolbar: { width: 120 }, tabs: { size: 30 } } }), { '--toolbar-size': '120px', '--tabs-size': '30px' });
        assert.deepEqual(barSizes(null), { '--toolbar-size': '40px', '--tabs-size': '40px' });
    }
    // Lo que pide permiso o confirma algo queda fuera del alcance del tema.
    for (const [file, anchor] of [['src/App.svelte', 'agent-control-request'], ['src/App.svelte', 'admin-needed'], ['src/App.svelte', 'skin-trial'], ['src/App.svelte', 'skin-live'],
        ['src/components/TerminalPane.svelte', 'terminal-link-dialog'], ['src/components/SettingsResetDialog.svelte', 'settings-reset-dialog'],
        ['src/components/MissingToolDialog.svelte', 'missing-tool-title']]) {
        const source = await readFile(file, 'utf8');
        const tag = source.slice(source.lastIndexOf('<div', source.search(new RegExp(`(data-testid|aria-labelledby)="${anchor}"`, 'u'))));
        assert(tag.slice(0, tag.indexOf('>')).includes('data-protected'), `${anchor} no está protegido de los temas`);
    }
}
const fonts = [{ id: 'mono', label: 'Mono', css: 'Consolas, monospace' }];
assert.equal(themeModule.terminalFont({ terminalFontFamily: 'mono', terminalFontCustom: 'Mi Fuente' }, fonts), "'Mi Fuente', Consolas, monospace");
// 04-12 (Romen: «todos los temas deben ser 100 % personalizables»): elegir
// un tema rellena también el fondo de lo activo, que antes salía fijo del
// tema; el resaltado de búsqueda sale del acento y del fondo de la terminal.
{
    const goldPatch = themeModule.themePreferencePatch('gold', { customThemes: [], themeRecolorAll: false }, presets);
    assert.equal(goldPatch.accentSoftColor, '#e6c229', 'el tema rellena el fondo de lo activo, que luego se edita');
    const search = themeModule.searchDecorations({ accentColor: '#ff0000', terminalBackground: '#000000' });
    assert.equal(search.activeMatchBorder, '#ff0000', 'la búsqueda resalta con el acento del usuario');
    assert(/^#[0-9a-f]{6}$/u.test(search.matchBackground) && search.matchBackground !== '#665c1e',
        'el fondo del resultado es un #rrggbb sacado del acento, no el amarillo fijo');
    assert.equal(themeModule.searchDecorations({ accentColor: 'roto', terminalBackground: '' }).activeMatchBorder, '#b8bec6',
        'un color roto cae al de fábrica');
    const themeSource = await readFile('src/lib/theme.ts', 'utf8');
    for (const name of ['--accent-soft', '--danger', '--warning', '--success', '--favorite', '--online']) {
        assert(new RegExp(`setProperty\\('${name}', hexOr\\(preferences\\.`, 'u').test(themeSource), `${name} lo manda una preferencia`);
    }
    // Ningún componente pinta con un color fijo: todo pasa por las variables
    // del tema. Se admiten las sombras y velos negros (no dependen del tema)
    // y los valores de respaldo de `var(--x, #…)`.
    const styled = ['src/App.svelte', ...(await readdir('src/components')).filter((name) => name.endsWith('.svelte')).map((name) => `src/components/${name}`)];
    const fixed = [];
    for (const file of styled) {
        const source = await readFile(file, 'utf8');
        const style = source.slice(source.indexOf('<style'));
        if (!source.includes('<style')) continue;
        for (const line of style.split('\n')) {
            const clean = line.replace(/var\(--[\w-]+,\s*#[0-9a-fA-F]{3,8}\)/gu, '');
            const blackShade = /rgba?\(\s*0\s*,\s*0\s*,\s*0\s*[,)]|rgb\(0 0 0 \/ \d+%\)/u;
            if (/#[0-9a-fA-F]{3,8}\b/u.test(clean) || (/rgba?\(/u.test(clean) && !blackShade.test(clean))) fixed.push(`${file}: ${line.trim()}`);
        }
    }
    assert.deepEqual(fixed, [], `colores fijos en los estilos (usa las variables del tema):\n${fixed.join('\n')}`);
}
const preferencesRs = await readFile('src-tauri/src/config/preferences.rs', 'utf8');
const themeSourceForNeutral = await readFile('src/lib/theme.ts', 'utf8');
assert(preferencesRs.includes('pub const NEUTRAL_THEME_ID: &str = "silver";')
    && themeSourceForNeutral.includes("export const NEUTRAL_THEME_ID = 'silver';"),
    'theme.ts y preferences.rs deben compartir la base neutra y las excepciones');
// Tamaño de la interfaz: se escribe a mano entre 80 y 500 %, y por encima
// del 200 % nunca deja la interfaz más estrecha que la ventana mínima (480 px).
assert.equal(themeModule.clampUiScale(137.4), 137);
assert.equal(themeModule.clampUiScale(20), 80);
assert.equal(themeModule.clampUiScale(900), 500);
assert.equal(themeModule.clampUiScale(Number.NaN), 100);
assert.equal(themeModule.effectiveUiScale(150, 600), 150, 'hasta el 200 % se aplica lo pedido');
assert.equal(themeModule.effectiveUiScale(500, 1918), 399, '1918 / 480 cabe al 399 %');
assert.equal(themeModule.effectiveUiScale(500, 3840), 500, 'una pantalla 4K admite el 500 %');
assert.equal(themeModule.effectiveUiScale(300, 1100), 229);
assert.equal(themeModule.effectiveUiScale(300, 700), 200, 'nunca baja de lo que se aplicaba antes');
assert.equal(themeModule.shortViewport(640, 100), false, 'la ventana de fábrica reparte cabecera, lista y pie');
assert.equal(themeModule.shortViewport(600, 200), true, 'al 200 % en 600 px de alto, el panel se desplaza entero');
assert.equal(themeModule.shortViewport(270, 100), true, 'y en la ventana mínima, también al 100 %');
assert(preferencesRs.includes('integer_in_range(get("uiScale"), 80, 500, defaults.ui_scale)'),
    'theme.ts y preferences.rs deben compartir los límites del tamaño de la interfaz');
// `:style <id>` debe aplicar los colores del estilo, no solo su identificador.
assert(terminalPane.includes('themePreferencePatch(theme.id, app.preferences, app.themes)'),
    ':style tiene que aplicar la paleta del estilo');

// Tarjeta de «Entornos y descargas»: `position: fixed` se resuelve respecto
// a la ventana (el `container-type` del panel no es su bloque contenedor), así
// que la posición se calcula en coordenadas de ventana y se corrige midiendo.
const floatingTip = await importTypeScript('src/lib/floating-tip.ts');
const tipPanel = { left: 333, top: 45, right: 1092, bottom: 685 };
const tipRow = { left: 346, top: 402, right: 1080, bottom: 426 };
const tipPlacement = floatingTip.placeFloatingTip(tipRow, tipPanel);
assert.deepEqual(tipPlacement, { left: 346, top: 430, width: 360, above: false },
    'la tarjeta empieza en la fila, en coordenadas de la ventana y no relativas al panel');
const lowRow = { left: 346, top: 600, right: 1080, bottom: 624 };
assert.deepEqual(floatingTip.placeFloatingTip(lowRow, tipPanel), { left: 346, top: 596, width: 360, above: true },
    'sin sitio debajo se abre encima de la fila');
assert.equal(floatingTip.placeFloatingTip({ ...tipRow, left: 1000 }, tipPanel).left, 1092 - 360 - 8,
    'una fila pegada al borde derecho no saca la tarjeta del panel');
assert.equal(floatingTip.placeFloatingTip({ ...tipRow, left: 100 }, tipPanel).left, 333 + 8,
    'ni por la izquierda');
assert.equal(floatingTip.placeFloatingTip(tipRow, { left: 0, top: 0, right: 150, bottom: 400 }).width, 200,
    'en un panel estrecho conserva un ancho legible');
// La medida real manda: si un antecesor sí fuera bloque contenedor, la
// tarjeta saldría desplazada por su origen y la corrección la devuelve.
assert.deepEqual(floatingTip.fitFloatingTip({ left: 15, top: 387, right: 375, bottom: 585 }, tipPanel), { dx: 326, dy: 0 },
    'la tarjeta pintada a la izquierda del panel vuelve dentro');
assert.deepEqual(floatingTip.fitFloatingTip({ left: 400, top: 600, right: 760, bottom: 760 }, tipPanel), { dx: 0, dy: -83 },
    'si se sale por abajo sube lo justo');
assert.deepEqual(floatingTip.fitFloatingTip({ left: 400, top: 20, right: 760, bottom: 200 }, tipPanel), { dx: 0, dy: 33 },
    'si se sale por arriba baja lo justo');
assert.deepEqual(floatingTip.fitFloatingTip({ left: 400, top: 60, right: 760, bottom: 900 }, tipPanel), { dx: 0, dy: -7 },
    'más alta que el panel: sube solo hasta el margen superior');
const tallFit = floatingTip.fitFloatingTip({ left: 400, top: 53, right: 760, bottom: 893 }, tipPanel);
assert.equal(tallFit.dy, 0, 'y la vuelta siguiente ya no la mueve (sin bucle de efectos)');
assert(settingsPanel.includes('placeFloatingTip(row.getBoundingClientRect(), bounds)')
    && settingsPanel.includes('fitFloatingTip(tip.getBoundingClientRect(), panel)')
    && !settingsPanel.includes('rowRect.left - box.left'),
    'SettingsPanel coloca la tarjeta con floating-tip y no con coordenadas relativas al panel');

// Enlaces clicables: qué se subraya, qué gesto abre y qué se rechaza antes de
// llegar al backend. `terminal/links.rs` repite la validación y manda.
const terminalLinks = await importTypeScript('src/lib/terminal-links.ts');
const linkMatches = (line) => [...line.matchAll(new RegExp(terminalLinks.TERMINAL_LINK_REGEX.source, `${terminalLinks.TERMINAL_LINK_REGEX.flags}g`))]
    .map((match) => match[0]);
assert.deepEqual(linkMatches('Visita https://example.com/docs?x=1.'), ['https://example.com/docs?x=1'],
    'la puntuación final no forma parte del enlace');
assert.deepEqual(linkMatches('(ver https://github.com/Darkeiser003/Terminal)'), ['https://github.com/Darkeiser003/Terminal'],
    'un paréntesis que envuelve la URL queda fuera');
assert.deepEqual(linkMatches('"HTTP://Example.com/a" y file:///C:/Users/Romen/informe.txt'), ['HTTP://Example.com/a', 'file:///C:/Users/Romen/informe.txt'],
    'http en mayúsculas y file:// explícito se detectan; las comillas no');
for (const line of ['C:\\Users\\Romen> dir', 'romen@pc:~/proyecto$ ls', 'ftp://example.com/x', 'javascript:alert(1)', 'mailto:a@example.com']) {
    assert.deepEqual(linkMatches(line), [], `no se subraya: ${line}`);
}
assert.equal(terminalLinks.isLinkActivation({ ctrlKey: true, button: 0 }), true, 'Ctrl+clic abre');
assert.equal(terminalLinks.isLinkActivation({ ctrlKey: false, button: 0 }), false, 'un clic normal no abre');
assert.equal(terminalLinks.isLinkActivation({ ctrlKey: true, button: 2 }), false, 'Ctrl+clic derecho no abre');
const linkOk = terminalLinks.checkTerminalLink('  HTTPS://Example.COM/Ruta?q=1  ');
assert.deepEqual(linkOk, { ok: true, url: 'https://example.com/Ruta?q=1', scheme: 'https:', host: 'example.com' },
    'la URL se normaliza y el host se enseña aparte');
const homograph = terminalLinks.checkTerminalLink('https://ex\u0430mple.com/');
assert(homograph.ok && homograph.host.startsWith('xn--'), 'un dominio con letras de otro alfabeto se enseña en punycode');
assert.deepEqual(terminalLinks.checkTerminalLink('https://google.com@evil.example/').host, 'evil.example',
    'el truco usuario@host muestra el host real');
for (const [text, reason] of [
    ['', 'empty'],
    ['javascript:alert(1)', 'scheme'],
    ['data:text/html,x', 'scheme'],
    ['ms-settings:privacy', 'scheme'],
    ['https://usuario:clave@example.com/', 'credentials'],
    ['https://exa\nmple.com', 'hidden-characters'],
    ['https://example.com/\u202Egpj.exe', 'hidden-characters'],
    ['https://exam\u200Bple.com', 'hidden-characters'],
    ['example.com', 'malformed'],
    [`https://example.com/${'a'.repeat(terminalLinks.MAX_TERMINAL_LINK_LENGTH)}`, 'too-long'],
]) {
    assert.deepEqual(terminalLinks.checkTerminalLink(text), { ok: false, reason }, `rechazo «${reason}»`);
}
assert.deepEqual(terminalLinks.checkTerminalLink('file:///C:/Users/Romen/'), { ok: true, url: 'file:///C:/Users/Romen/', scheme: 'file:', host: '' },
    'file: local pasa al backend, que comprueba la ruta en el disco');
assert.equal(terminalLinks.linkRejectionMessageKey('scheme'), 'terminal.linkBlockedScheme');
assert.equal(terminalLinks.linkRejectionMessageKey('not-found'), 'terminal.linkBlockedFile');
assert.equal(terminalLinks.linkRejectionMessageKey('remote-file'), 'terminal.linkBlockedFile');
assert.equal(terminalLinks.linkRejectionMessageKey('open-failed'), 'terminal.linkOpenFailed');
assert.equal(terminalLinks.linkRejectionMessageKey('credentials'), 'terminal.linkBlockedUnsafe');
assert.equal(terminalLinks.linkRejectionMessageKey('disabled'), null, 'con los enlaces desactivados no hay aviso');
{
    const linksRs = await readFile('src-tauri/src/terminal/links.rs', 'utf8');
    const rustSchemes = linksRs.match(/pub const ALLOWED_SCHEMES: \[&str; \d+\] = \[([^\]]*)\];/u)?.[1]
        ?.split(',').map((item) => item.trim().replace(/"/gu, '')) ?? [];
    assert.deepEqual(rustSchemes, terminalLinks.TERMINAL_LINK_SCHEMES.map((scheme) => scheme.replace(':', '')),
        'frontend y backend deben admitir los mismos esquemas');
    assert.equal(Number(linksRs.match(/pub const MAX_LINK_LENGTH: usize = (\d+);/u)?.[1]), terminalLinks.MAX_TERMINAL_LINK_LENGTH,
        'frontend y backend deben limitar igual la longitud');
    assert(linksRs.includes('pub fn terminal_open_link(app: AppHandle, url: String) -> LinkOpenResult')
        && linksRs.includes('if !crate::preferences::current().terminal_links {')
        && /record_path_from\(\s*e2e_testing\(\),\s*std::env::var_os\("LTERMINAL_E2E_OPENED_LINKS"\),?\s*\)/u.test(linksRs)
        && /if e2e_testing\(\) \{\s*record_e2e_open\(&target\);/u.test(linksRs)
        && linksRs.includes('.reveal_item_in_dir(path)'),
        'el backend valida, respeta el ajuste, no abre nada en E2E y nunca ejecuta un archivo');
    const apiSource = await readFile('src/lib/api.ts', 'utf8');
    const capabilities = JSON.parse(await readFile('src-tauri/capabilities/default.json', 'utf8'));
    assert(apiSource.includes("invokeLogged<TerminalLinkResult>('terminal_open_link', { url })")
        && !/\bopenUrl\b/u.test(apiSource)
        && !capabilities.permissions.includes('opener:allow-open-url'),
        'el WebView no puede abrir URL por su cuenta: solo a través de terminal_open_link');
    assert(terminalPane.includes("import { WebLinksAddon } from '@xterm/addon-web-links';")
        && terminalPane.includes('urlRegex: TERMINAL_LINK_REGEX,')
        && terminalPane.includes('linkHandler: terminalLinkHandler(preferences?.terminalLinks !== false),')
        && terminalPane.includes('allowNonHttpProtocols: true,')
        && terminalPane.includes('const disabledLinkHandler: ILinkHandler = { activate: () => undefined };')
        && terminalPane.includes('if (!isLinkActivation(event) || app.preferences?.terminalLinks === false) return;')
        && terminalPane.includes("if (app.preferences?.terminalLinksConfirm !== false) {")
        && terminalPane.includes('const result = await api.openTerminalLink(url);')
        && terminalPane.includes('syncTerminalLinks(preferences.terminalLinks !== false);')
        && terminalPane.includes('data-testid="terminal-link-dialog"')
        && !terminalPane.includes('window.open('),
        'TerminalPane subraya con addon-web-links y OSC 8, abre solo con Ctrl+clic, confirma y delega en el backend');
    assert(settingsPanel.includes('data-testid="settings-terminal-links"\n                            bind:checked={draft.terminalLinks}')
        && settingsPanel.includes('data-testid="settings-terminal-links-confirm"\n                            disabled={!draft.terminalLinks}\n                            bind:checked={draft.terminalLinksConfirm}'),
        'Ajustes → Terminal activa los enlaces y su confirmación');
    assert(/^terminalLinks = true$/mu.test(defaults) && /^terminalLinksConfirm = true$/mu.test(defaults),
        'los enlaces vienen activados y con confirmación de fábrica');
    // Escribir de una vez las órdenes de las acciones: su fila y, de fábrica
    // desde el 15-11, encendida.
    assert(settingsPanel.includes('data-testid="settings-action-commands-at-once"\n                            bind:checked={draft.actionCommandsAtOnce}')
        && /^actionCommandsAtOnce = true$/mu.test(defaults),
        'Ajustes tiene «Escribir de una vez las órdenes de las acciones», encendida de fábrica');
    // Una IA que acaba pidiendo su clave: la pestaña la ofrece, el campo la
    // oculta y la oferta se puede apagar en Ajustes (encendida de fábrica).
    assert(settingsPanel.includes('data-testid="settings-ai-key-offer"\n                                bind:checked={draft.aiKeyOffer}')
        && /^aiKeyOffer = true$/mu.test(defaults)
        && terminalPane.includes('data-testid="ai-key-offer"')
        && terminalPane.includes('type="password"\n                    class="ai-key-input"')
        && terminalPane.includes("if (app.preferences?.aiKeyOffer === false) return;")
        && terminalPane.includes("aiKeyValue = '';"),
        'la oferta de clave de IA tiene su fila en Ajustes, oculta la clave y vacía el campo');
}

// Imagen a la izquierda del banner (src/lib/banner-image.ts): el banner se
// reconoce por su título tras el margen exacto que deja el backend, y la
// separación es la misma constante en Rust y en TypeScript.
{
    // Caché de enlaces bajo el ratón (src/lib/link-cache.ts): se invalida
    // tocando dos campos internos del Linkifier de xterm. Si una versión nueva
    // los renombra, este test falla en vez de volver el fallo en silencio
    // (un enlace escrito bajo el ratón no se detectaba).
    {
        const linkCache = await importTypeScript('src/lib/link-cache.ts');
        const fake = { _core: { linkifier: { _activeLine: 4, _lastBufferCell: { x: 3, y: 4 } } } };
        assert.equal(linkCache.invalidateLinkCache(fake), true);
        assert.equal(fake._core.linkifier._activeLine, -1);
        assert.equal(fake._core.linkifier._lastBufferCell, undefined);
        assert.equal(linkCache.invalidateLinkCache({}), false, 'sin linkifier no hace nada');
        const xtermLib = await readFile('node_modules/@xterm/xterm/lib/xterm.js', 'utf8');
        assert.match(xtermLib, /get linkifier\(\)\{return this\._linkifier\.value\}/u, 'xterm sigue exponiendo _core.linkifier');
        assert.match(xtermLib, /this\._activeLine=-1/u, 'el Linkifier de xterm sigue usando _activeLine');
        assert.match(xtermLib, /this\._lastBufferCell=t\)/u, 'el Linkifier de xterm sigue usando _lastBufferCell');
    }
    // Una base de datos sin servidor se cierra diciendo cómo abrirla con tus datos.
    const { serverReplExample } = await importTypeScript('src/lib/server-repls.ts');
    for (const id of ['lang:mysql', 'plugin:lang:mysql', 'wsl:Ubuntu:lang:mysql']) assert.match(serverReplExample(id), /^mysql -h/u, id);
    for (const id of ['lang:python', 'cmd', 'lang:mysql-otra', '', null, undefined]) assert.equal(serverReplExample(id), undefined, String(id));
    const servers = [...(await readFile('src-tauri/src/environments/languages.rs', 'utf8')).matchAll(/id: "([^"]+)"[^\n]*Requiere un servidor/gu)].map((match) => match[1]);
    assert.equal(servers.length, 5);
    for (const id of servers) assert(serverReplExample(`lang:${id}`), `${id} necesita servidor y no lo explica al cerrarse`);

    // Programas a pantalla completa (src/lib/full-screen-app.ts): Claude Code,
    // Amp o vim reciben el ancho visible y no la reserva de 1024 columnas.
    {
        const fullScreen = await importTypeScript('src/lib/full-screen-app.ts');
        const step = (current, params, set) => fullScreen.fullScreenTransition(current, params, set);
        assert.equal(fullScreen.isAiEnvironmentId('ai:claude'), true);
        assert.equal(fullScreen.isAiEnvironmentId('pwsh'), false);
        assert.deepEqual(fullScreen.flattenCsiParams([1049, [2026, 25]]), [1049, 2026, 25]);
        assert.equal(step(null, [1049], true), 'alternate-screen', 'Amp/vim entran en la pantalla alternativa');
        assert.equal(step('alternate-screen', [1049], false), null, 'y al salir vuelve la shell');
        assert.equal(step(null, [2026], true), undefined, 'ConPTY envuelve sus repintados en ?2026: no es señal');
        assert.equal(step(null, [25], true), undefined, 'una shell que enseña el cursor sigue siendo shell');
        assert.equal(step(null, [2004], true), undefined, 'el pegado entre corchetes no es pantalla completa');
        assert.equal(step('ai-environment', [1049], false), undefined, 'una pestaña de IA no sale nunca');
        assert.equal(step('ai-command', [1049], false), undefined, 'una IA tecleada sale al volver el prompt, no por su pantalla');
        for (const line of ['claude', '  amp --help', 'codex.exe', '& \'C:\\npm\\gemini.cmd\'', '"C:\\Program Files\\x\\opencode.exe" run', '.\\qwen.ps1']) {
            assert.equal(fullScreen.isAiCommandLine(line), true, line);
        }
        assert.equal(fullScreen.aiCommandName('  AMP.cmd --help'), 'amp', 'el nombre coincide con el id de su entorno ai:amp');
        assert.equal(fullScreen.aiCommandName('vim'), null);
        for (const line of ['echo claude', 'dir', 'claudette', ':theme', '', null]) {
            assert.equal(fullScreen.isAiCommandLine(line), false, String(line));
        }
        // Python en Windows: con pyreadline3 repinta toda la ventana a cada
        // tecla (84 KB con 1024 columnas), así que va con el ancho visible.
        const windowsPython = { windows: true, pythonVisibleWidth: true };
        assert.equal(fullScreen.environmentFullScreenReason('ai:amp', windowsPython), 'ai-environment');
        assert.equal(fullScreen.environmentFullScreenReason('kubernetes:k9s', windowsPython), 'k9s-environment');
        assert.equal(step('k9s-environment', [1049], false), undefined, 'k9s ocupa su pestaña entera');
        assert.equal(fullScreen.environmentFullScreenReason('lang:python', windowsPython), 'python-environment');
        assert.equal(fullScreen.environmentFullScreenReason('lang:python', { windows: true, pythonVisibleWidth: false }), null,
            'la opción de Ajustes lo apaga');
        assert.equal(fullScreen.environmentFullScreenReason('lang:python', { windows: false, pythonVisibleWidth: true }), null,
            'en Linux el readline de Python dibuja con VT y no lo necesita');
        for (const id of ['cmd', 'lang:node', 'lang:ipython', 'wsl:Ubuntu:lang:python', '', null]) {
            assert.equal(fullScreen.environmentFullScreenReason(id, windowsPython), null, String(id));
        }
        assert.equal(step('python-environment', [1049], true), undefined, 'la pestaña de Python manda sobre su pantalla alternativa');
        assert.equal(step('python-command', [1049], false), undefined, 'el Python tecleado sale al volver el prompt');
        assert.equal(fullScreen.endsWithShellPrompt('python-command'), true);
        assert.equal(fullScreen.endsWithShellPrompt('ai-command'), true);
        assert.equal(fullScreen.endsWithShellPrompt('python-environment'), false);
        for (const line of ['python', 'py', 'PY -3.12', 'python3 -q', 'python3.12', '"C:\\Python312\\python.exe"', '& python.exe -X utf8', 'python -i script.py']) {
            assert.equal(fullScreen.isInteractivePythonCommandLine(line), true, line);
        }
        for (const line of ['python script.py', 'python -m pip install x', 'py -c "print(1)"', 'python -', 'pythonw', 'pip', 'echo python', '', null]) {
            assert.equal(fullScreen.isInteractivePythonCommandLine(line), false, String(line));
        }
        const pane = await readFile('src/components/TerminalPane.svelte', 'utf8');
        // Al cambiar de entorno, lo tecleado para el programa anterior no se
        // entrega al nuevo (build 51: el final de una orden de Python en Node).
        // Lo encolado con otra época no se envía (y cuenta como descartado en
        // el diagnóstico de `__wtInputState`).
        assert(/if \(epoch !== terminalInputEpoch\) \{[\s\S]{0,120}?return undefined;\s*\}\s*return api\.sendInput\(tabId, data\)/u.test(pane)
            && /queuedInput = '';\n(?:\s*\/\/[^\n]*\n)*\s*terminalInputEpoch \+= 1;\n\s*if \(terminalInputBatchTimer !== undefined\) window\.clearTimeout\(terminalInputBatchTimer\);\n\s*terminalInputBatchTimer = undefined;\n\s*pendingTerminalInputData = '';/u.test(pane),
            'el cambio de entorno abre una época nueva en la cola de entrada');
        assert(pane.includes('if (fullScreenApp) {\n            fitFullScreen();\n            return;\n        }')
            && pane.includes('const cols = Math.max(FULL_SCREEN_MIN_COLS, measuredVisibleColumns());')
            && pane.includes('if (fullScreenApp) return Math.max(FULL_SCREEN_MIN_COLS, currentDisplayCols());')
            && pane.includes('if (fullScreenApp && displayCols !== previousDisplayCols) syncPtyWidthForFullScreen();')
            && pane.includes('await api.resize(tabId, cols, rows, fullScreenApp);'),
            'TerminalPane da a la PTY el ancho visible exacto en modo pantalla completa');
        assert(pane.includes('? Math.max(FULL_SCREEN_MIN_COLS, displayCols)')
            && pane.includes('&& shellPromptAtCursor()'),
            'xterm y ConPTY encogen juntas en pantalla completa y la IA tecleada termina con el prompt vacío en la fila del cursor');
        const appSource = await readFile('src/App.svelte', 'utf8');
        assert(appSource.includes("if (term.buffer.active.type === 'alternate') term.write('\\x1b[?1049l');")
            && appSource.includes('\\x1b[?25h\\x1b[?1000l'),
            'una sesión nueva sale de la pantalla alternativa y de los modos que dejó una TUI');
    }
    const bannerImage = await importTypeScript('src/lib/banner-image.ts');
    const systemInfo = await readFile('src-tauri/src/platform/system_info.rs', 'utf8');
    const gap = Number(/pub const BANNER_IMAGE_GAP: usize = (\d+);/u.exec(systemInfo)?.[1]);
    assert.equal(bannerImage.BANNER_IMAGE_GAP, gap, 'la separación de la imagen del banner coincide con el backend');
    assert.equal(bannerImage.bannerImagePadding(20), 22);
    // Bajo la imagen, el mismo hueco que a los lados (BANNER_IMAGE_GAP
    // columnas): el prompt de PowerShell 7, bash de WSL o NSudo, que va en la
    // fila siguiente sin línea en blanco, ya no queda pegado.
    assert.equal(bannerImage.bannerImageHeight(8.4), `calc(100% - ${(bannerImage.BANNER_IMAGE_GAP * 8.4).toFixed(2)}px)`);
    assert.equal(bannerImage.bannerImageHeight(0), 'calc(100% - 0.00px)', 'sin medida no recorta');
    assert.equal(bannerImage.bannerImageHeight(Number.NaN), 'calc(100% - 0.00px)');
    // La imagen va centrada en el margen: el mismo hueco contra el borde de la
    // ventana que contra el texto, en todos los anchos (en el banner grande la
    // limita el ancho y antes quedaba pegada al borde izquierdo).
    assert.deepEqual(bannerImage.bannerImageBox(22), { x: 2, width: 18 });
    for (let columns = bannerImage.BANNER_IMAGE_MIN_COLUMNS; columns <= bannerImage.BANNER_IMAGE_MAX_COLUMNS; columns += 1) {
        const padding = bannerImage.bannerImagePadding(columns);
        const box = bannerImage.bannerImageBox(padding);
        assert.equal(box.x, gap, `hueco izquierdo con ${columns} columnas`);
        assert.equal(padding - box.x - box.width, gap, `hueco derecho con ${columns} columnas`);
    }
    const margin = ' '.repeat(22);
    const title = 'WTerminal 1.0.0';
    const lines = [
        'C:\\> sysinfo',
        '',
        `${margin}${title}`,
        `${margin}Sistema  Windows 11`,
        `${margin}CPU      Ryzen (16T)`,
        `${margin}Memoria  8 GB / 32 GB (25%)`,
        'C:\\>',
        `${margin}${title}`,
        `${margin}Sistema  Windows 11`,
    ];
    assert.deepEqual(bannerImage.findBannerBlocks(lines, title), [{ index: 2, rows: 4, padding: 22 }, { index: 7, rows: 2, padding: 22 }],
        'cada banner es un bloque desde su título mientras dure el margen');
    const narrow = ' '.repeat(14);
    assert.deepEqual(bannerImage.findBannerBlocks([`${narrow}${title}`, `${narrow}CPU  x`, `${margin}${title}`, `${margin}CPU  y`], title),
        [{ index: 0, rows: 2, padding: 14 }, { index: 2, rows: 2, padding: 22 }],
        'cada banner conserva el margen con el que se imprimió (12 y 20 columnas)');
    assert.deepEqual(bannerImage.findBannerBlocks([`${margin}${title}`, 'C:>'], title), [],
        'un título suelto sin datos debajo no es un banner');
    assert.deepEqual(bannerImage.findBannerBlocks([`${margin}${title}`, `${margin}  sangrado`], title), [],
        'las líneas del banner empiezan justo tras el margen');
    assert.deepEqual(bannerImage.findBannerBlocks([`  ${title}`, '  Sistema  x'], title), [],
        'un margen menor que el de 8 columnas no es el de la imagen');
    assert.deepEqual(bannerImage.findBannerBlocks([`${' '.repeat(43)}${title}`, `${' '.repeat(43)}Sistema  x`], title), [],
        'ni uno mayor que el de 40 columnas');
    assert.deepEqual(bannerImage.findBannerBlocks([`${title}`, 'Sistema  x'], title), [],
        'el banner sin margen no recibe imagen');
    const terminalPane = await readFile('src/components/TerminalPane.svelte', 'utf8');
    const appState = await readFile('src/lib/appState.svelte.ts', 'utf8');
    assert(terminalPane.includes('bannerImages = attachBannerImages(term, () => {')
        && terminalPane.includes('enabled: prefs.bannerImage && prefs.showSystemBanner,')
        && (await readFile('src/lib/banner-image.ts', 'utf8')).includes('const box = bannerImageBox(block.padding);')
        && terminalPane.includes('bannerImages?.dispose();')
        && terminalPane.includes(':global(.banner-image-decoration)'),
        'cada terminal coloca y retira la imagen del banner');
    assert(appState.includes("import defaultBannerLogo from '../assets/banner/logo.png';")
        && appState.includes('const url = await api.readBannerImage(path);')
        && appState.includes('|| before.bannerImageColumns !== after.bannerImageColumns;'),
        'el estado lee la imagen propia y recompone el banner al cambiar su margen');
}

// Cortar o borrar una parte de lo escrito (src/lib/input-selection.ts): la
// selección dentro de la línea, tras el prompt, se convierte en flechas hasta
// su final y un retroceso por carácter (no por celda).
{
    const selection = await importTypeScript('src/lib/input-selection.ts');
    const ESC = String.fromCharCode(27);
    const DEL = String.fromCharCode(127);
    const left = (count) => `${ESC}[D`.repeat(count);
    const right = (count) => `${ESC}[C`.repeat(count);
    const backslash = String.fromCharCode(92);
    const cmdPrompt = `C:${backslash}Users${backslash}romen>`;
    assert.equal(selection.promptInputStart(`${cmdPrompt}echo hola`), cmdPrompt.length, 'prompt de cmd');
    assert.equal(selection.promptInputStart(`PS C:${backslash}x> echo`), `PS C:${backslash}x> `.length, 'prompt de PowerShell');
    assert.equal(selection.promptInputStart('romen@pc:~$ ls'), 'romen@pc:~$ '.length, 'prompt de bash');
    assert.equal(selection.promptInputStart('$ ls'), 2);
    assert.equal(selection.promptInputStart('❯ ls'), 2, 'prompt de starship');
    assert.equal(selection.promptInputStart('salida cualquiera'), null);

    // Celdas falsas: un carácter ancho ocupa dos y la segunda va vacía.
    const fakeLine = (cells) => ({
        length: cells.length,
        getCell: (x) => cells[x] && { getChars: () => cells[x][0], getWidth: () => cells[x][1] },
    });
    const wide = fakeLine([['❯', 1], [' ', 1], ['中', 2], ['', 0], ['a', 1], [' ', 1], ['', 1]]);
    assert.equal(selection.columnAtTextIndex(wide, 2), 2, 'el tercer carácter empieza en la columna 2');
    assert.equal(selection.columnAtTextIndex(wide, 3), 4, 'tras un carácter ancho se salta su segunda celda');
    assert.equal(selection.contentEndColumn(wide), 5, 'el texto acaba tras la «a»');

    // Una fila: `C:\Users\romen>echo "Hola, soy Romen" TAG` con el cursor al final.
    const line = `${cmdPrompt}echo "Hola, soy Romen" TAG`;
    const row = 7;
    const textBetween = (from, to) => (from.y === to.y ? line.slice(from.x, to.x) : '');
    const phraseStart = line.indexOf('Hola');
    const phraseEnd = phraseStart + 'Hola, soy Romen'.length;
    const context = (overrides = {}) => ({
        start: { x: phraseStart, y: row },
        end: { x: phraseEnd, y: row },
        cursor: { x: line.length, y: row },
        cursorCellBlank: true,
        inputStart: { x: cmdPrompt.length, y: row },
        inputEnd: { x: line.length, y: row },
        textBetween,
        ...overrides,
    });
    assert.deepEqual(selection.inputSelectionEdit(context()), {
        text: 'Hola, soy Romen',
        input: left(line.length - phraseEnd) + DEL.repeat(15),
    }, 'una parte interior de lo escrito se corta llevando el cursor a su final');
    assert.deepEqual(selection.inputSelectionEdit(context({ start: { x: phraseEnd, y: row }, end: { x: phraseStart, y: row } })),
        selection.inputSelectionEdit(context()), 'da igual el sentido del arrastre');
    assert.equal(selection.inputSelectionEdit(context({ start: { x: 2, y: row } })), null, 'el prompt no se puede borrar');
    assert.equal(selection.inputSelectionEdit(context({ start: { x: 0, y: row - 1 }, end: { x: 4, y: row - 1 } })), null,
        'una selección del historial no se convierte en retrocesos');
    // El cursor a la izquierda (se movió con las flechas): se avanza hasta el final.
    assert.equal(selection.inputSelectionEdit(context({ cursor: { x: cmdPrompt.length + 2, y: row } })).input,
        right(phraseEnd - cmdPrompt.length - 2) + DEL.repeat(15));
    // Seleccionar hasta la celda en blanco del cursor es seleccionar hasta el cursor.
    const tail = line.indexOf('TAG');
    assert.equal(selection.inputSelectionEdit(context({ start: { x: tail, y: row }, end: { x: line.length + 1, y: row } })).input,
        DEL.repeat(3));
    // Sin prompt reconocible (nano, un REPL): solo si toca el cursor.
    assert.equal(selection.inputSelectionEdit(context({ inputStart: null })), null);
    assert.equal(selection.inputSelectionEdit(context({ inputStart: null, start: { x: tail, y: row }, end: { x: line.length, y: row } })).input,
        DEL.repeat(3));
    // Se cuentan caracteres, no celdas: «中» ocupa dos celdas y es una tecla.
    const wideText = (from, to) => (to.x - from.x === 3 ? '中a' : 'x');
    assert.equal(selection.inputSelectionEdit({
        start: { x: 2, y: 0 }, end: { x: 5, y: 0 }, cursor: { x: 5, y: 0 }, cursorCellBlank: true,
        inputStart: { x: 2, y: 0 }, inputEnd: { x: 5, y: 0 }, textBetween: wideText,
    }).input, DEL.repeat(2));
    assert.equal(selection.selectionSearchText('   \n  hola mundo  \notra'), 'hola mundo', 'se busca la primera línea con texto');
    assert.equal(selection.selectionSearchText('x'.repeat(300)).length, 200);
    assert.equal(selection.selectionSearchText(''), '');
    const terminalPane = await readFile('src/components/TerminalPane.svelte', 'utf8');
    assert(terminalPane.includes("action === 'search' ? menuSearchLabel(menuState.searchText)")
        && terminalPane.includes('onclick={() => runMenu(action)}')
        && terminalPane.includes("(event.key === 'Backspace' || event.key === 'Delete')")
        && terminalPane.includes('return inputSelectionEdit({'),
        'el menú busca la selección y Retroceso/Supr borran una selección editable');
}

// Buscador de Ajustes (src/lib/settings-search.ts): filas que coinciden, su
// encabezado, las notas que van con su fila y el título de la sección.
{
    const search = await importTypeScript('src/lib/settings-search.ts');
    assert.equal(search.foldSearchText('Menú ÁRBOL'), 'menu arbol', 'sin tildes ni mayúsculas');
    const blocks = [
        { kind: 'section', text: 'Comportamiento' },
        { kind: 'heading', text: 'Inicio y paneles' },
        { kind: 'row', text: 'Idioma' },
        { kind: 'hint', text: 'Se aplica a toda la interfaz.' },
        { kind: 'row', text: 'Iniciar maximizada Abre la ventana ocupando todo el espacio' },
        { kind: 'heading', text: 'Atajos de teclado' },
        { kind: 'row', text: 'Nueva pestaña' },
        { kind: 'row', text: 'Cerrar panel' },
        { kind: 'section', text: 'Terminal' },
        { kind: 'heading', text: 'Cursor' },
        { kind: 'row', text: 'Parpadeo' },
    ];
    const visible = (query) => search.settingsSearchVisibility(blocks, query);
    assert.deepEqual(visible(''), blocks.map(() => true), 'sin búsqueda se ve todo');
    assert.deepEqual(visible('maximizada'), [true, true, false, false, true, false, false, false, false, false, false],
        'una fila, su encabezado y el título de su sección');
    assert.deepEqual(visible('atajos'), [true, false, false, false, false, true, true, true, false, false, false],
        'buscar un encabezado enseña todo su grupo');
    assert.deepEqual(visible('toda la interfaz'), [true, true, true, true, false, false, false, false, false, false, false],
        'una nota que coincide trae su fila');
    assert.deepEqual(visible('idioma'), [true, true, true, true, false, false, false, false, false, false, false],
        'la nota va con su fila');
    assert.deepEqual(visible('pestana'), [true, false, false, false, false, true, true, false, false, false, false],
        '«pestana» encuentra «pestaña»');
    assert.deepEqual(visible('no existe'), blocks.map(() => false));
    assert.equal(search.visibleSettingsRows(blocks, visible('a')), blocks.filter((block) => block.kind === 'row'
        && search.foldSearchText(block.text).includes('a')).length + 0);
    const settingsPanel = await readFile('src/components/SettingsPanel.svelte', 'utf8');
    assert(settingsPanel.includes('data-testid="settings-search"')
        && settingsPanel.includes('settingsSearchVisibility(')
        && settingsPanel.includes('data-testid="settings-index"')
        && settingsPanel.includes('{#if showSettingsIndex(sectionHeadings.length, searchingSettings, side, '),
        'Ajustes tiene buscador e índice de secciones');
    // La tabla de atajos los enseña todos, una vez y con nombre de grupo.
    const { SHORTCUT_GROUPS } = await importTypeScript('src/lib/command-palette.ts');
    assert.deepEqual(SHORTCUT_GROUPS.flatMap((group) => group.shortcuts.map(({ key }) => key)).sort(),
        shortcuts.SHORTCUT_DEFINITIONS.map(({ key }) => key).sort());
    // En una fila sobre la lista, índice solo en las pestañas largas; en
    // columna, al lado de la lista, en cuanto hay dos apartados.
    assert.equal(search.showSettingsIndex(12, false, false, 600), true, 'una pestaña larga lleva índice');
    assert.equal(search.showSettingsIndex(12, false, false, 438), false, 'en una ventana baja no le quita el sitio a los ajustes');
    assert.deepEqual([1, 2, 12].map((headings) => search.showSettingsIndex(headings, false, true, 438)), [false, true, true]);
    assert.equal(search.showSettingsIndex(12, true, true, 600), false, 'mientras se busca, tampoco en columna');
    for (const headings of [1, 2, 4, 5]) {
        assert.equal(search.showSettingsIndex(headings, false, false, 600), false, `${headings} apartados no llevan índice`);
    }
    assert.equal(search.showSettingsIndex(12, true, false, 600), false, 'mientras se busca no hay índice');
}

// Choques de atajos (12-11): con la edición de línea de la shell o con otro
// atajo de la app. Solo se avisa.
{
    const conflicts = shortcuts.shortcutConflicts;
    assert.deepEqual(conflicts('shortcutCloseTab', { shortcutCloseTab: 'Ctrl+R' }), { shell: true, duplicateOf: null }, 'Ctrl+R es la búsqueda de la shell');
    assert.deepEqual(conflicts('shortcutCloseTab', { shortcutCloseTab: 'Ctrl+Shift+W', shortcutNewTab: 'ctrl+shift+w' }), { shell: false, duplicateOf: 'shortcutNewTab' }, 'dos acciones con la misma tecla');
    assert.deepEqual(conflicts('shortcutCloseTab', { shortcutCloseTab: 'Ctrl+Shift+W' }), { shell: false, duplicateOf: null });
    assert.deepEqual(conflicts('shortcutCloseTab', { shortcutCloseTab: '' }), { shell: false, duplicateOf: null }, 'sin asignar no choca');
}

// Historial de los chats (23-11, Romen: «si cierro la pestaña, aunque sea un
// segundo, se borra»): título, lo que se guarda, búsqueda, grupos por fecha
// y sesión; y el panel que los guarda, los reabre y deja borrarlos.
{
    const history = await importTypeScript('src/lib/agent-chat-history.ts');
    const id = history.newChatId(1_795_000_000_000, () => 0.5);
    assert.match(id, /^c-[a-z0-9]+-[a-z0-9]{6}$/u, 'id corto y válido como nombre de archivo');
    assert.notEqual(history.newChatId(), history.newChatId(), 'dos ids seguidos no coinciden');
    assert.equal(history.autoTitle('\n  ¿Por qué   falla bcdedit?\nmás texto'), '¿Por qué falla bcdedit?', 'título: primera línea sin espacios de más');
    assert.equal(history.autoTitle('x'.repeat(80), 20), `${'x'.repeat(19)}…`, 'título largo cortado con «…»');
    const live = [
        { role: 'user', agent: 'Codex CLI', text: 'hola', error: null, pending: false, context: null, attachments: [{ name: 'a.txt', bytes: 3, truncated: false }] },
        { role: 'agent', agent: 'Codex CLI', text: 'respuesta a medi', error: null, pending: true, startedAt: 10, keyDraft: 'sk-secreta', help: { apiKey: 'X' } },
    ];
    const stored = history.toStoredMessages(live, 'Cortado', 99);
    assert.equal(stored[1].error, 'Cortado', 'una respuesta a medias se guarda como cortada');
    assert.equal(stored[1].finishedAt, 99, 'con la hora del corte');
    assert.equal(stored[1].text, 'respuesta a medi', 'y con lo que había llegado');
    assert.ok(!('keyDraft' in stored[1]) && !('help' in stored[1]) && !('pending' in stored[1]), 'no se guardan borradores de clave, ayudas ni el estado');
    assert.deepEqual(stored[0].attachments, [{ name: 'a.txt', bytes: 3, truncated: false }], 'los adjuntos, solo nombre y tamaño');
    const summaries = [
        { title: 'Arranque de Windows', agent: 'Codex CLI', updatedAt: 3 },
        { title: 'Código de Python', agent: 'Claude Code', updatedAt: 2 },
    ];
    assert.deepEqual(history.searchChats(summaries, 'codigo').map((item) => item.title), ['Código de Python'], 'buscar sin tildes');
    assert.deepEqual(history.searchChats(summaries, 'codex windows').map((item) => item.title), ['Arranque de Windows'], 'todas las palabras, también el agente');
    assert.equal(history.searchChats(summaries, '  ').length, 2, 'sin búsqueda, todos');
    const now = new Date(2026, 10, 23, 12, 0).getTime();
    const day = 24 * 60 * 60 * 1000;
    assert.equal(history.dateGroup(now - 60_000, now), 'today');
    assert.equal(history.dateGroup(now - day, now), 'yesterday');
    assert.equal(history.dateGroup(now - 4 * day, now), 'week');
    assert.equal(history.dateGroup(now - 20 * day, now), 'month');
    assert.equal(history.dateGroup(now - 90 * day, now), 'older');
    assert.deepEqual(history.groupChatsByDate([{ updatedAt: now - 90 * day }, { updatedAt: now - 1 }], now).map((entry) => entry.group), ['today', 'older'], 'grupos en orden y sin vacíos');
    assert.deepEqual(history.sanitizeSession({ open: ['a', 'a', '../x', 'session', 5, 'b', 'c'], active: 'zz' }, 2), { open: ['a', 'b'], active: 'a' }, 'sesión limpia: ids válidos, sin repetidos, tope y activo de los abiertos');
    assert.deepEqual(history.sanitizeSession(null, 6), { open: [], active: null }, 'sin sesión, vacía');

    const chats = await readFile('src/components/AgentChats.svelte', 'utf8');
    const single = await readFile('src/components/AgentChat.svelte', 'utf8');
    assert.ok(chats.includes('api.agentChatSessionLoad()') && chats.includes('api.agentChatSessionSave(pendingSession)'), 'el panel reabre y guarda los chats abiertos');
    assert.ok(chats.includes('data-testid="agent-chat-history"') && chats.includes('data-testid="agent-chat-history-search"')
        && chats.includes('data-testid="agent-chat-history-rename"') && chats.includes('data-testid="agent-chat-history-delete-confirm"')
        && chats.includes('data-testid="agent-chat-history-clear-confirm"'), 'historial con búsqueda, renombrar y borrar con confirmación');
    assert.ok(/persistNow\(\);\r?\n\s+destroyed = true;/u.test(single), 'al cerrar un chat se guarda lo último');
    assert.ok(/function newConversation\(\): void \{\r?\n\s+if \(pending\) return;\r?\n\s+persistNow\(\);/u.test(single), '«Nueva conversación» guarda la anterior antes de empezar');
    assert.ok(single.includes("app.preferences?.agentChatHistory !== false") && chats.includes("app.preferences?.agentChatRestore !== false"), 'los dos comportamientos siguen su ajuste');
    const defaults = await readFile('src-tauri/default_settings.toml', 'utf8');
    assert.ok(/^agentChatHistory = true$/mu.test(defaults) && /^agentChatRestore = true$/mu.test(defaults), 'historial y reapertura encendidos de fábrica');
    // Sesiones propias de Claude Code y Codex (24-11).
    assert.equal(history.canResumeNative({ agentId: 'ai:claude', id: 's1', covers: 4 }, 'ai:claude', 4), true, 'mismo agente y nada añadido: se retoma');
    assert.equal(history.canResumeNative({ agentId: 'ai:claude', id: 's1', covers: 4 }, 'ai:codex', 4), false, 'otro agente: no');
    assert.equal(history.canResumeNative({ agentId: 'ai:claude', id: 's1', covers: 4 }, 'ai:claude', 6), false, 'algo añadido después (un fallo): no');
    assert.equal(history.canResumeNative(null, 'ai:claude', 0), false, 'sin sesión: no');
    assert.deepEqual(history.nativeAfterAnswer({ id: 'u1', resume: false }, null, 'ai:claude', 2), { agentId: 'ai:claude', id: 'u1', covers: 2 }, 'Claude Code: la que se le dio');
    assert.deepEqual(history.nativeAfterAnswer({ id: 'u1', resume: false }, 'c9', 'ai:codex', 2), { agentId: 'ai:codex', id: 'c9', covers: 2 }, 'Codex: la que dijo');
    assert.equal(history.nativeAfterAnswer({ id: 'u1', resume: false }, null, 'ai:codex', 2), null, 'Codex sin decirla: ninguna');
    assert.deepEqual(history.nativeAfterAnswer({ id: 's1', resume: true }, null, 'ai:codex', 6), { agentId: 'ai:codex', id: 's1', covers: 6 }, 'retomada: la misma, más lejos');
    {
        const [saved] = history.toStoredMessages([{ role: 'agent', agent: 'Claude', text: 'x', error: null, pending: false,
            ask: { agentId: 'ai:claude', prompt: 'solo lo nuevo', fullPrompt: 'todo', question: 'q', model: '', effort: '', mode: '', fast: false, session: { id: 's1', resume: true } } }], 'Cortado');
        assert.equal(saved.ask.prompt, 'todo', 'lo guardado repite la pregunta entera');
        assert.ok(!('session' in saved.ask) && !('fullPrompt' in saved.ask), 'sin la sesión ni el duplicado');
    }
    // Mejoras del 24-11: fijados, caducidad del chat de ayuda, título y Markdown.
    {
        const now = new Date(2026, 10, 24, 12).getTime();
        const day = 24 * 60 * 60 * 1000;
        const grouped = history.groupChatsByDate([{ id: 'a', updatedAt: now - 1 }, { id: 'b', updatedAt: now - 90 * day, pinned: true }], now);
        assert.deepEqual(grouped.map((entry) => entry.group), ['pinned', 'today'], 'los fijados primero, en su grupo');
        assert.equal(history.helpChatExpired({ createdAt: now - 400 * day, messages: 900 }, now, 0, 0), false, 'de fábrica nunca caduca');
        assert.equal(history.helpChatExpired({ createdAt: now - 31 * day, messages: 2 }, now, 30, 0), true, 'por días');
        assert.equal(history.helpChatExpired({ createdAt: now, messages: 50 }, now, 0, 50), true, 'por mensajes');
        assert.equal(history.cleanAgentTitle('Título: "Arreglar el PATH de Node".\nOtra línea'), 'Arreglar el PATH de Node', 'título limpio');
        assert.equal(history.cleanAgentTitle('## **Error de git push**'), 'Error de git push');
        assert.equal(history.exportFileName('a/b: c?'), 'a b c.md', 'nombre de archivo válido en Windows');
        assert.equal(history.exportFileName(''), 'chat.md');
        const markdown = history.chatToMarkdown({ title: 'Mi chat', agentLabel: 'Claude Code', createdAt: 1, updatedAt: 2, messages: [
            { role: 'user', agent: 'Claude Code', text: 'hola', error: null },
            { role: 'agent', agent: 'Claude Code', text: '```\necho hi\n```', error: null },
            { role: 'agent', agent: 'Codex', text: '', error: 'Cortado' },
        ] }, { you: 'Tú', agent: 'Agente', created: 'Empezado', updated: 'Último mensaje', error: 'Falló', untitled: 'Sin título' }, (time) => `t${time}`);
        assert.ok(markdown.startsWith('# Mi chat\n') && markdown.includes('## Tú\n\nhola') && markdown.includes('## Claude Code\n\n```\necho hi\n```')
            && markdown.includes('> Falló: Cortado') && markdown.includes('- Empezado: t1') && markdown.endsWith('\n'), 'Markdown con título, quién habla y código tal cual');
        const [saved] = history.toStoredMessages([{ role: 'agent', agent: 'Claude', text: 'x', error: null, pending: false, resumed: true }], 'Cortado');
        assert.equal(saved.resumed, true, 'la marca de sesión retomada se guarda');
        const settingsPanel = await readFile('src/components/SettingsPanel.svelte', 'utf8');
        for (const id of ['settings-agent-chat-auto-title', 'settings-agent-chat-pin-help', 'settings-agent-chat-forget-native', 'settings-agent-chat-cleanup', 'settings-agent-chat-help-max-days', 'settings-agent-chat-show-resumed', 'settings-regenerable-clean', 'settings-regenerable-auto']) {
            assert.ok(settingsPanel.includes(`data-testid="${id}"`), `ajuste en Ajustes: ${id}`);
        }
        assert.ok(/^agentChatAutoTitle = false$/mu.test(defaults) && /^agentChatPinHelp = true$/mu.test(defaults) && /^agentChatForgetNative = false$/mu.test(defaults)
            && /^agentChatCleanup = false$/mu.test(defaults) && /^agentChatHelpMaxDays = 0$/mu.test(defaults) && /^regenerableAutoClean = false$/mu.test(defaults),
            'valores de fábrica pedidos por Romen el 24-11');
        assert.ok(chats.includes("app.preferences?.agentChatForgetNative === true") && chats.includes('api.agentChatHistoryPin('), 'borrar la sesión solo con su ajuste; fijar desde el historial');
    }
    // La respuesta tardía de las comprobaciones de arranque respeta «No volver a mostrar» (24-11).
    {
        const appSource = await readFile('src/App.svelte', 'utf8');
        assert.ok(appSource.includes('&& app.preferences?.checkPackageUpdatesOnStartup !== false') && appSource.includes('&& app.preferences?.checkUpdatesOnStartup !== false')
            && appSource.includes('&& app.preferences?.checkProjectUpdatesOnStartup !== false'),
            'los avisos de actualizaciones miran el ajuste al llegar la respuesta');
    }
    // Chat de ayuda (24-11): el guardado más reciente.
    assert.equal(history.latestHelpChat([{ id: 'a' }, { id: 'b', help: true }, { id: 'c', help: true }])?.id, 'b', 'el chat de ayuda más reciente');
    assert.equal(history.latestHelpChat([{ id: 'a' }]), null, 'sin chat de ayuda: se crea');
    assert.ok(chats.includes('async function showHelpChat()') && chats.includes("app.agentChatDraft?.help !== true"), 'la pregunta de ayuda va al chat de ayuda');
    assert.ok(single.includes("prepared.help === true && !help") && single.includes("app.preferences?.agentChatAdvisorSend === true"), 'solo el chat de ayuda la recoge y se manda sola solo con su ajuste');
    assert.ok(/^agentChatAdvisorSend = false$/mu.test(defaults) && /^agentChatNativeSessions = true$/mu.test(defaults), 'de fábrica: la ayuda se deja escrita y las sesiones propias encendidas');
    // Insertar lo que ya está escrito no es un fallo (23-11, Christian).
    const pane = await readFile('src/components/TerminalPane.svelte', 'utf8');
    assert.ok(pane.includes('if (!enter && draft.trim() && draft.trim() === line.trim()) return null;'), 'insertar dos veces la misma orden no avisa de error');
    assert.ok(single.includes("'agentChat.insertRejectedDraft'") && single.includes("'agentChat.insertRejectedBusy'"), 'cada motivo de rechazo con su aviso');
}

// Chat lateral con los agentes (12-11): la respuesta se parte en texto y
// bloques de código (también uno sin cerrar mientras llega) y sin colores.
{
    const chat = await importTypeScript('src/lib/agent-chat.ts');
    const fence = '```';
    assert.deepEqual(chat.splitAgentAnswer(`Usa esto:\n${fence}bat\ndir /s\n${fence}\nY ya.`), [
        { kind: 'text', text: 'Usa esto:' },
        { kind: 'code', text: 'dir /s', lang: 'bat' },
        { kind: 'text', text: 'Y ya.' },
    ], 'texto, código (con su lenguaje) y texto');
    assert.deepEqual(chat.splitAgentAnswer(`Mira:\n${fence}\nls -la`), [
        { kind: 'text', text: 'Mira:' },
        { kind: 'code', text: 'ls -la' },
    ], 'un bloque aún sin cerrar ya cuenta como código');
    assert.deepEqual(chat.splitAgentAnswer('Solo texto'), [{ kind: 'text', text: 'Solo texto' }]);
    assert.equal(chat.stripAnsi('\u001b[1;32mverde\u001b[0m y \u001b]8;;https://x\u0007enlace\u001b]8;;\u0007'), 'verde y enlace',
        'sin colores ni hipervínculos OSC 8');
    // Los secretos de la terminal no llegan al agente.
    const secrets = chat.redactSecrets([
        'export OPENAI_API_KEY=sk-proj-abcdefghijklmnop1234',
        'xai-0123456789abcdefABCDEF y ghp_0123456789abcdefghij0123456789abcd',
        'curl -H "Authorization: Bearer abcdefghijklmnopqrstuvwx.yz"',
        'password: "hunter2 largo"',
        '-----BEGIN OPENSSH PRIVATE KEY-----\nb3BlbnNzaC1rZXktdjE\n-----END OPENSSH PRIVATE KEY-----',
        'nada secreto aquí: ls -la',
    ].join('\n'));
    for (const leaked of ['sk-proj-abcdef', 'xai-0123', 'ghp_0123', 'abcdefghijklmnopqrstuvwx', 'hunter2', 'b3BlbnNzaC1rZXktdjE']) {
        assert(!secrets.text.includes(leaked), `el contexto no lleva «${leaked}»: ${secrets.text}`);
    }
    assert(secrets.text.includes('nada secreto aquí: ls -la') && secrets.count >= 6, `se ocultan ${secrets.count} secretos y el resto queda`);
    assert.deepEqual(chat.redactSecrets('git status'), { text: 'git status', count: 0 }, 'sin secretos no cambia nada');
    const agentChat = await readFile('src/components/AgentChat.svelte', 'utf8');
    assert(agentChat.includes('const { text: context, count } = redactSecrets(raw);'), 'el chat filtra los secretos del contexto');
    // 16-11: qué modelo contestó. El que dice la CLI gana al elegido; sin
    // elegir, «por defecto»; Ollama ya lo lleva en su nombre.
    assert.deepEqual(chat.answerModel('gpt-5.1-codex', { agentId: 'ai:codex', model: 'o4-mini' }), { kind: 'reported', name: 'gpt-5.1-codex' });
    assert.deepEqual(chat.answerModel(null, { agentId: 'ai:claude', model: ' opus ' }), { kind: 'chosen', name: 'opus' });
    assert.deepEqual(chat.answerModel('', { agentId: 'ai:gemini', model: '' }), { kind: 'default', name: '' });
    assert.equal(chat.answerModel(null, { agentId: 'ai:ollama:qwen3:8b', model: '' }), null);
    assert.equal(chat.answerModel(null, null), null);
    assert(agentChat.includes('{@const shownModel = answerModel(message.reportedModel, message.ask)}'), 'cada respuesta dice su modelo');
    // Los reintentos por saturación se ven según pasan, no solo al cortarse,
    // y el texto de ayuda de la caja cabe en una fila (las teclas, en `title`).
    assert(agentChat.includes('api.onAgentChatStatus(') && agentChat.includes('retryText(message.retry)'), 'el chat enseña cada reintento');
    assert(agentChat.includes("title={app.t('agentChat.inputHint'"), 'las teclas de la caja van en su ayuda');
    assert(agentChat.includes('.composer textarea:placeholder-shown'), 'el texto de ayuda acaba en «…» si no cabe');
    // Markdown de las respuestas (13-11): sin HTML, cada trozo con su tipo.
    assert.deepEqual(chat.parseInlines('Usa **dir** o `ls`, *no* _rm_.'), [
        { kind: 'text', text: 'Usa ' }, { kind: 'bold', text: 'dir' }, { kind: 'text', text: ' o ' },
        { kind: 'code', text: 'ls' }, { kind: 'text', text: ', ' }, { kind: 'italic', text: 'no' },
        { kind: 'text', text: ' ' }, { kind: 'italic', text: 'rm' }, { kind: 'text', text: '.' },
    ], 'negrita, código y cursiva en línea');
    assert.deepEqual(chat.parseInlines('mi_archivo_nuevo.txt <b>x</b>'), [{ kind: 'text', text: 'mi_archivo_nuevo.txt <b>x</b>' }],
        'los guiones bajos de un nombre no son cursiva y el HTML queda como texto');
    const blocks = chat.parseTextBlocks('## Pasos\n1. Uno\n2. Dos\n- suelto\n\n> ojo\nLínea a\nLínea b');
    assert.deepEqual(blocks.map((block) => block.kind), ['heading', 'list', 'list', 'quote', 'paragraph'], 'título, dos listas, cita y párrafo');
    assert.equal(blocks[0].level, 2);
    assert.equal(blocks[1].ordered, true);
    assert.equal(blocks[1].items.length, 2);
    assert.equal(blocks[2].ordered, false);
    assert.deepEqual(blocks[4].inlines, [{ kind: 'text', text: 'Línea a\nLínea b' }], 'las líneas seguidas forman un párrafo');
    // Memoria de la conversación: las últimas vueltas con respuesta y con tope.
    const labels = { you: 'Tú', agent: 'Agente' };
    const history = [
        { question: 'uno', answer: 'r1' },
        { question: 'dos', answer: '' },
        { question: 'tres', answer: 'r3' },
    ];
    assert.equal(chat.conversationTranscript(history, labels), 'Tú: uno\nAgente: r1\n\nTú: tres\nAgente: r3', 'sin las vueltas que no tuvieron respuesta');
    assert.equal(chat.conversationTranscript(history, labels, { maxTurns: 1 }), 'Tú: tres\nAgente: r3', 'solo las últimas');
    assert.equal(chat.conversationTranscript([{ question: 'q', answer: 'x'.repeat(50) }, { question: 'q2', answer: 'y' }], labels, { maxChars: 30 }),
        'Tú: q2\nAgente: y', 'si no cabe, se quitan primero las viejas');
    // La pregunta montada: conversación, adjuntos con una valla que no se corta,
    // la pregunta y el contexto al final.
    const promptLabels = { conversation: 'Conversación:', attachment: 'Adjunto «{name}»:', truncated: 'solo el principio', question: 'Pregunta:' };
    assert.equal(chat.buildChatPrompt({ question: ' hola ', labels: promptLabels }), 'hola', 'sin nada más, la pregunta tal cual');
    const prompt = chat.buildChatPrompt({
        question: '¿Qué hace?',
        transcript: 'Tú: a\nAgente: b',
        attachments: [{ name: 'LEEME.md', text: `Ejemplo:\n${fence}bash\nls\n${fence}\n`, truncated: true }],
        context: 'Orden: dir',
        labels: promptLabels,
    });
    assert(prompt.startsWith('Conversación:\nTú: a\nAgente: b\n\nAdjunto «LEEME.md»: (solo el principio)\n````\n'), prompt);
    assert(prompt.includes(`${fence}\n\`\`\`\`\n\nPregunta:\n¿Qué hace?\n\n---\nOrden: dir`), prompt);
    // 14-11: la línea que explica el fallo, con las salidas reales de las
    // capturas de Romen.
    assert.equal(chat.errorHeadline("ERROR\n\n  No providers configured - please run 'crush' to set up a provider interactively."),
        "No providers configured - please run 'crush' to set up a provider interactively.");
    assert.equal(chat.errorHeadline('Error: No authentication information found.\n\nCopilot can be authenticated with GitHub'),
        'No authentication information found.');
    assert.equal(chat.errorHeadline('No auth type is selected. Please configure an auth type (e.g. via settings or `--auth-type`) before running in non-interactive mode.'),
        'No auth type is selected. Please configure an auth type (e.g. via settings or `--auth-type`) before running in non-interactive mode.');
    assert.equal(chat.errorHeadline('warning: Falling back from WebSockets to HTTPS transport.\nERROR: unexpected status 401 Unauthorized: Missing bearer'),
        'unexpected status 401 Unauthorized: Missing bearer');
    assert.equal(chat.errorHeadline('    at foo (node:internal/x:1:1)\n}\n'), '', 'sin texto útil, nada');
    // 15-11: Continue escribe un JSON y Gemini un error con nombre detrás de
    // la ruta de su informe; vale su mensaje.
    assert.equal(chat.errorHeadline('{"status":"error","message":"The request failed and the interceptors did not return an alternative response"}'),
        'The request failed and the interceptors did not return an alternative response');
    assert.equal(chat.errorHeadline('Error when talking to Gemini API Full report available at: C:\\T\\gemini-client-error.json ModelNotFoundError: This model models/gemini-2.5-flash is no longer available to new users.\n  code: 404\n}\nAn unexpected critical error occurred:[object Object]'),
        'This model models/gemini-2.5-flash is no longer available to new users.');
    assert(chat.errorHeadline(`Error: ${'x'.repeat(400)}`).length === 200, 'cortada a 200');
    assert.equal(chat.formatBytes(812), '812 B');
    assert.equal(chat.formatBytes(3482, 'es-ES'), '3,4 KB');
    assert.equal(chat.formatBytes(1.2 * 1024 * 1024, 'en-US'), '1.2 MB');
    // El panel manda el modelo y la intensidad elegidos, y la memoria se apaga.
    assert(agentChat.includes('agentChatAsk(') && /agentChatAsk\([^)]*model[^)]*effort/su.test(agentChat), 'el chat pasa modelo e intensidad');
    assert(agentChat.includes('agentChatRemember'), 'la memoria del chat sigue su ajuste');
    // Modo consejero: encendido de fábrica (13-11) y solo prepara la pregunta, sin mandarla.
    assert(/^agentChatAdvisor = true$/mu.test(defaults) && /^agentChatRemember = true$/mu.test(defaults) && terminalPane.includes('if (app.preferences?.agentChatAdvisor === true && app.preferences.agentChat !== false && !queued && !wasCancelled(record.exitCode)) {')
        && !terminalPane.includes('agentChatAsk(') && agentChat.includes('app.agentChatDraft = null;'),
        'el modo consejero ofrece, rellena el campo y nunca pregunta solo');
    assert(agentChat.includes('controls?.insertLine(code.trim())') && !agentChat.includes('submitLine('),
        'el chat inserta en la terminal SIN Intro y nunca ejecuta');
    assert(agentChat.includes("disabled={part.text.trim().includes('\\n')}"),
        'un bloque de varias líneas no se inserta (se ejecutaría al pegarse)');
    // 13-11: el modelo se elige de una lista (con el de fábrica real), y tras
    // un fallo se ofrece lo que lo arregla; editar archivos, apagado.
    assert(agentChat.includes('api.agentChatModels(') && agentChat.includes('api.agentChatFailureHelp(')
        && agentChat.includes('data-testid="agent-chat-open-tab"') && agentChat.includes('data-testid="agent-chat-key"'),
        'el chat pide los modelos y la ayuda tras un fallo');
    assert(/^agentChatCanEdit = false$/mu.test(defaults), 'los agentes del chat solo leen de fábrica');
    // 14-11 (Romen, con el menú de Claude: «los permisos tmb»): el panel manda
    // el modo y el modo rápido; lo que edita y «Acceso completo» siguen sus
    // ajustes, los dos apagados, y el de fábrica es el primero (solo lee).
    assert(/agentChatAsk\([^)]*request\.mode[^)]*request\.fast/su.test(agentChat), 'el chat pasa el modo y el modo rápido');
    assert(/^agentChatAllowBypass = false$/mu.test(defaults), '«Acceso completo», apagado de fábrica');
    assert(agentChat.includes("const allowBypass = $derived(canEdit && app.preferences?.agentChatAllowBypass === true);")
        && agentChat.includes("if (id === 'bypass') return allowBypass;")
        && agentChat.includes("const defaultMode = $derived(canEdit && modes.includes('acceptEdits') ? 'acceptEdits' : (modes[0] ?? ''));"),
        'los modos siguen los ajustes y el de fábrica solo lee');
    assert(agentChat.includes('data-testid="agent-chat-mode"') && agentChat.includes('data-testid="agent-chat-bypass-warning"')
        && agentChat.includes('data-testid="agent-chat-fast"'),
        'el panel enseña los modos, avisa de «Acceso completo» y ofrece el modo rápido');
    // 28-12 (Romen): los nombres de los permisos y su explicación al pasar el
    // ratón, en cada opción y no solo en la elegida.
    const chatTexts = JSON.parse(await readFile('src-tauri/locales/es.json', 'utf8'));
    const modeNames = ['manual', 'acceptEdits', 'auto', 'bypass'].map((id) => chatTexts[`agentChat.mode.${id}`]);
    assert(modeNames.join('|') === 'Solicitar aprobación|Aceptar ediciones|Aprobar automáticamente|Acceso completo',
        'los permisos del chat se llaman como se decidió');
    assert(agentChat.includes('<option value={id} disabled={!modeAllowed(id)} title={modeHint(id)}>'),
        'cada permiso del chat explica qué deja hacer');
    // 14-11 noche (Romen, probando la 62): la lista de agentes sigue a la
    // detección, el clip vuelve, las IA de pestaña van en el desplegable,
    // «Otro…» solo si la lista puede estar incompleta y ShellGPT sin clave
    // no se lanza.
    assert(/\$effect\(\(\) => \{\s*void app\.environments;\s*untrack\(\(\) => void loadAgents\(\)\);\s*\}\);/u.test(agentChat)
        && !/onMount\(\(\) => \{\s*void loadAgents\(\);/u.test(agentChat),
        'el chat vuelve a pedir los agentes al acabar la detección');
    assert(/class="icon clip" data-testid="agent-chat-attach"/u.test(agentChat) && !agentChat.includes("'agentChat.attachShort'"),
        'adjuntar es el clip');
    assert(agentChat.includes('<optgroup label={app.t(\'agentChat.openInTabGroup\'') && !agentChat.includes("'agentChat.tabOnly'")
        && agentChat.includes('if (value.startsWith(TAB_AGENT))'),
        'las IA de pestaña van al final del desplegable y se abren en la suya');
    assert(agentChat.includes('{#if models?.custom !== false}'), '«Otro…» solo si la lista puede estar incompleta');
    assert(agentChat.includes('/needs-key:([A-Z0-9_]+)/u.exec(reason)'), 'ShellGPT sin clave: se ofrece la clave sin lanzarlo');
    assert(agentChat.includes('errorHeadline(output)') && agentChat.includes('data-testid="agent-chat-error-detail"'),
        'el error en una línea y lo demás plegado');
    // 14-11 noche: varios chats en paralelo (AgentChats), el botón ✦ al final
    // de la fila de pestañas y, con varios chats, la pregunta preparada solo
    // para el que se ve.
    const agentChats = await readFile('src/components/AgentChats.svelte', 'utf8');
    const appShell = await readFile('src/App.svelte', 'utf8');
    const tabBar = await readFile('src/components/TabBar.svelte', 'utf8');
    const toolbar = await readFile('src/components/Toolbar.svelte', 'utf8');
    const notices = await readFile('src/lib/notices.ts', 'utf8');
    assert(appShell.includes('<AgentChats />') && !appShell.includes('<AgentChat />')
        && /<AgentChat\s+bind:this=\{handles\[chat\.id\]\}\s+embedded\s+active=\{chat\.id === activeId && !showHistory\}/u.test(agentChats)
        && agentChats.includes('app.preferences?.agentChatMaxOpen ?? 6'),
        'el panel lleva varios chats, cada uno entero');
    assert(agentChat.includes('if (!prepared || !active || (prepared.help === true && !help)) return;'), 'la pregunta va al chat que se ve; la de ayuda, solo al chat de ayuda');
    assert(tabBar.includes('data-testid="toolbar-agent-chat"') && tabBar.includes('agent-chat-toggle')
        && !toolbar.includes('data-testid="toolbar-agent-chat"'),
        'el botón del chat va al final de la fila de pestañas, con icono');
    // 14-11 noche: los avisos que ofrecen instalar (gsudo y el ayudante de
    // la shell) y el permiso del control de las IA.
    assert(appShell.includes('data-testid="gsudo-offer"') && appShell.includes("api.runInstallAction(app.activeTabId, 'winget-gsudo')")
        && appShell.includes('neverShowAgain({ offerGsudo: false })'),
        'el aviso de gsudo instala con la acción de WTerminal y se puede no volver a ofrecer');
    assert(appShell.includes('data-testid="shell-assist-offer"') && appShell.includes('app.appInfo?.e2eTesting')
        && appShell.includes('neverShowAgain({ offerShellAssist: false })'),
        'el aviso del autocompletado no sale en E2E y se puede no volver a ofrecer');
    // 17-11 (Romen): el aviso del ayudante de la shell y el de gsudo, con la
    // misma barra que el de WinGet; y todos los avisos con «No volver a
    // mostrar», recuperables en Ajustes > Avisos.
    for (const testId of ['gsudo-offer', 'shell-assist-offer', 'profile-offer', 'project-update']) {
        assert(appShell.includes(`<div class="update" data-part="notice" role="status" aria-live="polite" data-testid="${testId}"`),
            `el aviso ${testId} usa la barra de abajo, igual que el de WinGet`);
    }
    for (const [testId, key] of [
        ['gsudo-offer-never', 'offerGsudo'], ['shell-assist-offer-never', 'offerShellAssist'],
        ['missing-tool-never', 'suggestMissingTools'], ['low-power-dismiss', 'lowPowerSuggest'],
        ['profile-offer-never', 'offerPortableProfile'], ['profile-update-never', 'offerProfileUpdate'], ['import-suggestion-never', 'suggestRepositoryImport'],
        ['package-update-never', 'checkPackageUpdatesOnStartup'], ['update-never', 'checkUpdatesOnStartup'],
        ['project-update-never', 'checkProjectUpdatesOnStartup'],
        ['command-done-never', 'commandDoneOtherTab'],
    ]) {
        assert(appShell.includes(`data-testid="${testId}"`), `el aviso tiene «No volver a mostrar» (${testId})`);
        assert(notices.includes(`key: '${key}'`), `el ajuste ${key} se recupera en Ajustes > Avisos`);
    }
    assert(appShell.includes("api.onCommandNotFound((event) => {") && appShell.includes('suggestMissingTools === false) return;'),
        'el aviso de herramienta que falta respeta su «No volver a mostrar»');
    assert(terminalPane.includes('data-testid="agent-chat-advice-never"') && terminalPane.includes('savePreferences({ agentChatAdvisor: false })')
        && terminalPane.includes('data-testid="ai-key-never"') && terminalPane.includes('savePreferences({ aiKeyOffer: false })'),
        'los avisos de la pestaña (preguntar a la IA y la clave de API) también se pueden no volver a mostrar');
    assert(settingsPanel.includes('data-testid="settings-notices"') && settingsPanel.includes('restoreAllNotices()')
        && settingsPanel.includes('NOTICE_SETTINGS') && settingsPanel.includes('data-testid="settings-notices-hidden"')
        && settingsPanel.includes('onclick={() => goToNotice(notice)}'),
        'Ajustes > Avisos lista los apagados, lleva a su casilla y los vuelve a mostrar todos');
    // 17-11 (Romen, «ajustes duplicados»): cada aviso tiene UNA casilla, en su
    // sitio; el apartado Avisos no repite ninguna.
    assert(!settingsPanel.includes('bind:checked={draft[notice.key]}'),
        'el apartado Avisos no repite las casillas de los avisos');
    const noticeTargets = [...notices.matchAll(/target: '([^']+)'/gu)].map((match) => match[1]);
    assert(noticeTargets.length === [...notices.matchAll(/key: '/gu)].length,
        'cada aviso dice dónde está su casilla');
    for (const target of noticeTargets) {
        assert(settingsPanel.split(`data-testid="${target}"`).length === 2,
            `el aviso tiene una sola casilla en Ajustes (${target})`);
    }
    assert(!settingsPanel.includes('terminalOnlyGuideLockedHint') && !settingsPanel.includes('disabled={app.preferences?.showTerminalOnlyGuide === false}'),
        'la guía de pantalla limpia se vuelve a encender con su casilla, sin restablecer');
    assert(/^suggestMissingTools = true$/mu.test(defaults) && /^offerPortableProfile = true$/mu.test(defaults),
        'los dos avisos nuevos, encendidos de fábrica');
    assert(appShell.includes('if (app.appInfo?.e2eTesting) return;') && appShell.includes('status.customized && own.length === 0')
        && appShell.includes('status.profiles.filter((profile) => !profile.auto)')
        && appShell.includes('data-testid="profile-offer-auto"'),
        'el perfil portable se sugiere solo con ajustes propios y ninguno propio guardado (el automático no cuenta, 20-12), y nunca en E2E');
    assert(appShell.includes('data-testid="agent-control-request"') && appShell.includes('api.onAgentControl(')
        && appShell.includes("if (tab.id === agentTab) return false;")
        && appShell.includes("if (request.confirm && !controlAllowedForSession)"),
        'el control de las IA pide permiso y nunca escribe en la pestaña de la propia IA');
    assert(/^offerGsudo = true$/mu.test(defaults) && /^offerShellAssist = true$/mu.test(defaults)
        && /^agentTabGuide = true$/mu.test(defaults) && /^agentControl = true$/mu.test(defaults),
        'los ajustes nuevos, encendidos de fábrica');
    // 21-11: guardar los ajustes cambiados en el perfil y la guía de primeros pasos.
    {
        assert(/^offerProfileUpdate = true$/mu.test(defaults) && /^showFirstSteps = true$/mu.test(defaults),
            'el aviso de guardar en el perfil y la guía, encendidos de fábrica');
        const profileUpdate = await importTypeScript('src/lib/profile-update.ts');
        const before = profileUpdate.preferencesFingerprint({ themeId: 'cyan', viewportCols: 80 });
        assert(before === profileUpdate.preferencesFingerprint({ viewportCols: 200, themeId: 'cyan' }),
            'el tamaño de la terminal (lo escribe la app) no cuenta como cambio, ni el orden de las claves');
        const after = profileUpdate.preferencesFingerprint({ themeId: 'ocean', viewportCols: 80 });
        const profiles = [
            { name: 'viejo.ps1', path: 'C:/p/viejo.ps1', modifiedMs: 1 },
            { name: 'nuevo.ps1', path: 'C:/p/nuevo.ps1', modifiedMs: 5 },
        ];
        assert(profileUpdate.latestProfile(profiles)?.name === 'nuevo.ps1' && profileUpdate.latestProfile([]) === null,
            'se ofrece el perfil guardado más reciente');
        // Build 120 (intermitentes): Ajustes se cerró con un cambio aún
        // guardándose y se volvió a abrir; la foto «de antes» tiene que llevar
        // ese cambio, pero no el que se guarde después de abrir.
        {
            let saved = 'casilla-apagada';
            let finishPending;
            const pending = new Promise((resolve) => { finishPending = resolve; }).then(() => { saved = 'casilla-encendida'; });
            const settled = profileUpdate.fingerprintWhenSettled(pending, () => saved);
            const later = pending.then(() => { saved = 'cambio-de-la-sesion-nueva'; });
            finishPending();
            assert.equal(await settled, 'casilla-encendida', 'la foto al abrir espera al guardado en vuelo y no al de después');
            await later;
            assert.equal(await profileUpdate.fingerprintWhenSettled(Promise.reject(new Error('falló')), () => 'igual'), 'igual',
                'un guardado que falló no deja sin foto');
        }
        // Build 121: con Ajustes cargando (y un guardado en vuelo), la prueba
        // desmarcó una casilla a los 80 ms de abrir; al terminar la carga el
        // borrador se rehízo con lo leído y el clic se perdió.
        {
            const settingsDraft = await importTypeScript('src/lib/settings-draft.ts');
            const fresh = { suggestMissingTools: true, themeId: 'ocean', fontSize: 13 };
            const atStart = { suggestMissingTools: true, themeId: 'cyan', fontSize: 13 };
            const now = { suggestMissingTools: false, themeId: 'cyan', fontSize: 13 };
            const merged = settingsDraft.draftAfterLoad(fresh, atStart, now);
            assert.deepEqual(merged, { draft: { suggestMissingTools: false, themeId: 'ocean', fontSize: 13 }, edited: true },
                'lo tocado mientras carga se pone encima de lo recién leído, y lo demás viene de lo leído');
            assert.deepEqual(settingsDraft.draftAfterLoad(fresh, atStart, { ...atStart }), { draft: fresh, edited: false },
                'sin tocar nada, el borrador es lo recién leído');
            assert.deepEqual(settingsDraft.draftAfterLoad(fresh, null, null), { draft: fresh, edited: false },
                'la primera vez no hay borrador anterior');
            assert.deepEqual(settingsDraft.changedFields({ a: [1], b: 'x' }, { a: [1], b: 'y' }), { b: 'y' },
                'los campos con valores compuestos se comparan por contenido');
            // Build 122: la sesión anterior marcó la casilla y Ajustes se volvió
            // a abrir antes de que su guardado automático saliera; cargar lo
            // cancelaba y el cambio se perdía.
            const notSent = settingsDraft.draftAfterLoad({ suggestMissingTools: false, fontSize: 13 },
                { suggestMissingTools: true, fontSize: 13 }, { suggestMissingTools: true, fontSize: 13 }, { suggestMissingTools: true });
            assert.deepEqual(notSent, { draft: { suggestMissingTools: true, fontSize: 13 }, edited: true },
                'lo que la sesión anterior no llegó a guardar se vuelve a poner y se guarda');
            assert.deepEqual(settingsDraft.draftAfterLoad({ suggestMissingTools: true }, { suggestMissingTools: true },
                { suggestMissingTools: true }, { suggestMissingTools: true }).edited, false,
            'si ya llegó al backend, volver a ponerlo no pide otro guardado');
            assert.deepEqual(settingsDraft.draftAfterLoad({ suggestMissingTools: false }, { suggestMissingTools: true },
                { suggestMissingTools: false }, { suggestMissingTools: true }).draft, { suggestMissingTools: false },
            'lo tocado mientras carga manda sobre lo que quedó sin guardar');
        }
        // Build 24 (25-12): el panel esperaba al estado de la integración con
        // Windows y un clic de ese rato no hacía nada.
        {
            const { fillWhenReady } = await importTypeScript('src/lib/settings-fill.ts');
            const fill = async ({ before = null, during = () => {}, alive = true, fails = false }) => {
                const seen = { value: before, failure: null };
                await fillWhenReady({
                    ask: async () => {
                        during(seen);
                        if (fails) throw new Error('sin respuesta');
                        return 'del sistema';
                    },
                    current: () => seen.value,
                    set: (value) => { seen.value = value; },
                    alive: () => alive,
                    failed: (cause) => { seen.failure = cause.message; },
                });
                return seen;
            };
            assert.equal((await fill({})).value, 'del sistema', 'se rellena al llegar');
            assert.equal((await fill({ before: 'de antes' })).value, 'del sistema', 'al volver a abrir se pone al día');
            assert.equal((await fill({ during: (seen) => { seen.value = 'del interruptor'; } })).value, 'del interruptor',
                'lo que el usuario cambió mientras tanto manda sobre una respuesta de antes');
            assert.equal((await fill({ before: 'de antes', alive: false })).value, 'de antes', 'una carga anterior no escribe nada');
            assert.deepEqual(await fill({ before: 'de antes', fails: true }), { value: 'de antes', failure: 'sin respuesta' },
                'si falla se dice y se queda lo que había');
            assert.equal((await fill({ alive: false, fails: true })).failure, null, 'el fallo de una carga anterior no se enseña');
            const load = settingsPanel.slice(settingsPanel.indexOf('export async function load()'), settingsPanel.indexOf('function fillSystemState('));
            assert(load.includes('fillSystemState(serial);'), 'Ajustes pide lo del sistema al cargar');
            assert.deepEqual([...load.matchAll(/await (?:api|app)\.\w+/gu)].map(([call]) => call),
                ['await app.preferencesQueuedSoFar', 'await app.reloadPreferences'],
                'para enseñarse, Ajustes solo espera a sus preferencias');
        }
        assert.deepEqual(profileUpdate.fingerprintDiff(
            profileUpdate.preferencesFingerprint({ themeId: 'cyan', suggestMissingTools: true, viewportCols: 80 }),
            profileUpdate.preferencesFingerprint({ themeId: 'cyan', suggestMissingTools: false, viewportCols: 120 }),
        ), ['suggestMissingTools'], 'el registro dice qué ajustes cambiaron, sin lo que escribe la app sola');
        assert.deepEqual(profileUpdate.fingerprintDiff('', 'no es json'), [], 'una huella rota no rompe el registro');
        assert(profileUpdate.shouldOfferProfileUpdate(before, after, profiles, true)
            && !profileUpdate.shouldOfferProfileUpdate(before, before, profiles, true)
            && !profileUpdate.shouldOfferProfileUpdate(before, after, [], true)
            && !profileUpdate.shouldOfferProfileUpdate(before, after, profiles, false),
            'solo con cambios, algún perfil y el aviso encendido');
        assert(appShell.includes('data-testid="profile-update-current"') && appShell.includes('data-testid="profile-update-new"')
            && appShell.includes('api.updateProfile(') && appShell.includes("panels.open === 'settings'"),
            'el aviso ofrece guardar en el perfil actual o en otro al cerrar Ajustes');
        // Larga 81: guardar tardó 6,6 s y la comparación llegaba antes.
        assert(appShell.includes('await app.preferencesSettled();'),
            'el aviso del perfil espera a que acabe de guardarse el último cambio');
        const firstSteps = await importTypeScript('src/lib/first-steps.ts');
        assert(firstSteps.shouldAutoShowFirstSteps(true, false) && firstSteps.shouldAutoShowFirstSteps(undefined, false)
            && !firstSteps.shouldAutoShowFirstSteps(false, false) && !firstSteps.shouldAutoShowFirstSteps(true, true),
            'la guía sale sola hasta apagarla, y nunca en E2E');
        assert(firstSteps.shouldAutoShowFirstSteps(undefined, true, true) && !firstSteps.shouldAutoShowFirstSteps(false, true, true),
            'en la E2E del primer arranque sale sola, salvo que ya esté apagada');
        // 04-12: dos guías. El texto de fábrica de cada paso es el del
        // catálogo español, y cada atajo que nombran existe en los ajustes.
        {
            const spanishCatalog = JSON.parse(await readFile('src-tauri/locales/es.json', 'utf8'));
            const defaultSettings = await readFile('src-tauri/default_settings.toml', 'utf8');
            for (const guide of ['basic', 'advanced']) {
                for (const step of firstSteps.guideSteps(guide, true)) {
                    for (const field of ['title', 'text']) {
                        const key = firstSteps.stepKey(guide, step.id, field);
                        assert.equal(spanishCatalog[key], step[field], `${key}: el texto de fábrica es el del catálogo español`);
                    }
                    for (const name of firstSteps.shortcutPlaceholders(step.text)) {
                        assert(new RegExp(`^${name} = `, 'mu').test(defaultSettings), `${guide}/${step.id}: {${name}} no es un atajo de los ajustes`);
                    }
                    if (step.action) assert(step.action.labelKey in spanishCatalog, `${guide}/${step.id}: falta ${step.action.labelKey}`);
                }
            }
            assert(firstSteps.guideSteps('basic').length >= 10 && firstSteps.guideSteps('advanced').length >= 15,
                'la básica tiene al menos 10 pasos y la avanzada al menos 15');
            assert(firstSteps.guideSteps('advanced').some((step) => step.action?.panel === 'deps')
                && firstSteps.guideSteps('advanced').some((step) => step.action?.panel === 'scripts')
                && firstSteps.guideSteps('advanced').some((step) => step.commands?.includes(':set list')),
                'la avanzada ofrece abrir Dependencias y la Biblioteca y enseña :set list');
            const filled = firstSteps.fillShortcuts('{shortcutNewTab} · {shortcutRenameTab} · {otro}',
                { shortcutNewTab: 'ctrl+shift+t', shortcutRenameTab: '' }, (raw) => raw.toUpperCase(), 'sin atajo');
            assert.equal(filled, 'CTRL+SHIFT+T · sin atajo · {otro}', 'los atajos se rellenan con los del usuario y uno vacío dice «sin atajo»');
            assert.equal(firstSteps.fillShortcuts('Nueva ({shortcutNewTab}) · Otra ({shortcutRenameTab}) · \u200f({shortcutRenameTab})',
                { shortcutNewTab: 'ctrl+t', shortcutRenameTab: '' }, (raw) => raw.toUpperCase(), 'sin atajo'),
                'Nueva (CTRL+T) · Otra ·', 'sin atajo, su paréntesis no se enseña');
            assert(appShell.includes("case 'openAdvancedGuide':") && appShell.includes('settings?.showSection(section, heading)'),
                'la paleta abre la guía avanzada y sus botones abren Ajustes en la pestaña de la que hablan');
        }
        // 04-12: dentro del panel de Ajustes, la guía del primer arranque
        // no salía hasta abrir Ajustes. Va montada siempre.
        {
            const mount = appShell.indexOf('<FirstSteps bind:active={firstStepsActive} />');
            const settingsBlock = appShell.indexOf('{#if panelViews.settings}');
            const settingsEnd = appShell.indexOf('{/if}', settingsBlock);
            assert(mount > 0 && settingsBlock > 0 && !(mount > settingsBlock && mount < settingsEnd),
                'la guía de primeros pasos no depende de que se haya abierto Ajustes');
        }
        // El código de los paneles llega al abrirlos: importado arriba, volvería
        // entero al arranque (963 KB en vez de 514).
        for (const panel of ['Dependencies', 'Projects', 'Scripts', 'Store', 'Settings']) {
            assert(appShell.includes(`import("./components/${panel}Panel.svelte")`) && !new RegExp(`^\\s*import ${panel}Panel `, 'mu').test(appShell),
                `el panel ${panel} no se carga al arrancar`);
        }
        assert(new Set(firstSteps.FIRST_STEPS.map((step) => step.id)).size === firstSteps.FIRST_STEPS.length,
            'cada paso de la guía tiene un id propio');
        const es = JSON.parse(await readFile('src-tauri/locales/es.json', 'utf8'));
        for (const step of firstSteps.FIRST_STEPS) {
            assert(es[`firstSteps.${step.id}.title`] === step.title && es[`firstSteps.${step.id}.text`] === step.text,
                `el paso ${step.id} de la guía coincide con su traducción al español`);
        }
        assert(appShell.includes('main.first-steps-active .update') && appShell.includes('<FirstSteps bind:active={firstStepsActive} />'),
            'mientras se ve la guía, los avisos de abajo esperan');
        assert(appShell.includes('window.addEventListener(api.ADMIN_NEEDED_EVENT, onAdminNeeded)')
            && appShell.includes('data-testid="admin-needed-gsudo"') && appShell.includes('data-testid="admin-needed-restart"'),
            'una acción de administrador sin gsudo ofrece instalarlo o reiniciar como administrador');
        // Una copia sin instalar pregunta en el segundo paso qué activar en Windows, y
        // hasta que se contesta no se apunta nada; instalada, no lo pregunta.
        assert(!firstSteps.guideSteps('basic').some((step) => step.id === 'windows')
            && firstSteps.guideSteps('basic', true)[1].id === 'windows'
            && !firstSteps.guideSteps('advanced', true).some((step) => step.id === 'windows'),
            'la pregunta sobre Windows solo sale en la guía básica y si está pendiente');
        {
            const read = async (file) => (await readFile(`src-tauri/src/${file}`, 'utf8')).replaceAll('\r', '').replace(/\s+/gu, ' ');
            const [setup, startup, programs] = await Promise.all(['lib.rs', 'app/startup.rs', 'config/programs.rs'].map(read));
            assert(setup.includes('if platform::first_run::decided() { if let Err(error) = platform::path_integration::ensure_default_enabled()')
                && startup.includes('if first_run::decided() { step("Explorador", windows_integration::ensure_default_enabled); }')
                && programs.includes('|| !crate::platform::first_run::decided() { return;'),
                'sin contestar no se tocan el PATH, los menús, la terminal predeterminada ni otros programas');
            assert((setup.match(/ensure_default_enabled/gu) ?? []).length === 1 && (startup.match(/ensure_default_enabled/gu) ?? []).length === 1,
                'no hay otro camino que lo apunte al arrancar');
        }
        // Guía: solo Siguiente, Atrás y Saltar; terminarla o saltarla apaga la opción.
        const firstStepsView = await readFile('src/components/FirstSteps.svelte', 'utf8');
        assert(!firstStepsView.includes('first-steps-never')
            && firstStepsView.includes('data-testid="first-steps-skip" onclick={() => close()}')
            && firstStepsView.includes('savePreferences({ showFirstSteps: false })')
            && !firstStepsView.includes('close(false)'),
            'la guía no tiene «No volver a mostrar» y saltarla o terminarla apaga showFirstSteps');
        // Sin el menú del navegador salvo en campos de texto o sobre texto seleccionado.
        const browserMenu = await importTypeScript('src/lib/browser-context-menu.ts');
        const keeps = browserMenu.keepsBrowserContextMenu;
        assert(!keeps(null, '') && !keeps({ tagName: 'DIV' }, '') && !keeps({ tagName: 'BUTTON' }, '   '),
            'sin campo ni selección, el clic derecho no saca el menú del navegador');
        assert(keeps({ tagName: 'INPUT', type: 'text' }, '') && keeps({ tagName: 'input', type: '' }, '')
            && keeps({ tagName: 'TEXTAREA' }, '') && keeps({ tagName: 'DIV', isContentEditable: true }, '')
            && keeps({ tagName: 'DIV' }, 'texto copiado'),
            'en un campo de texto o con texto seleccionado se deja el menú (cortar, copiar, pegar)');
        assert(!keeps({ tagName: 'INPUT', type: 'checkbox' }, '') && !keeps({ tagName: 'INPUT', type: 'text', disabled: true }, ''),
            'una casilla o un campo desactivado no sacan el menú del navegador');
        const mainEntry = await readFile('src/main.ts', 'utf8');
        assert(mainEntry.includes('installBrowserContextMenuFilter();'), 'el filtro del menú del navegador se instala al arrancar');
    }
    // El menú de la pestaña lee su id ANTES de cerrarse (antes «Renombrar» y
    // «Cerrar pestaña» no hacían nada).
    assert(tabBar.includes("onclick={() => { const target = tab.id; menu = null; app.renamingTabId = target; }}")
        && tabBar.includes("onclick={() => { const target = tab.id; menu = null; void app.closeTab(target); }}")
        && !/menu = null; [^}]*tab\.id/u.test(tabBar),
        'el menú de la pestaña no lee la pestaña después de cerrarse');
    assert(settingsPanel.includes('data-testid="settings-agent-chat-allow-bypass"')
        && settingsPanel.includes('disabled={!draft.agentChat || !draft.agentChatCanEdit}'),
        '«Acceso completo» en Ajustes pide también editar');
}

// «Restablecer» (13-11): cada preferencia en exactamente un apartado, sin
// claves inventadas, y nada se restablece sin pasar por el diálogo.
{
    const reset = await importTypeScript('src/lib/settings-reset.ts');
    const factory = [...defaults.matchAll(/^([A-Za-z][A-Za-z0-9]*)\s*=/gmu)].map((match) => match[1]);
    const owners = new Map();
    for (const group of reset.RESET_GROUPS) {
        for (const key of group.keys) owners.set(key, [...(owners.get(key) ?? []), group.id]);
    }
    const missing = factory.filter((key) => !owners.has(key));
    const repeated = [...owners].filter(([, groups]) => groups.length > 1);
    const unknown = [...owners.keys()].filter((key) => !factory.includes(key));
    assert.deepEqual(missing, [], `preferencias sin apartado en «Restablecer»: ${missing.join(', ')}`);
    assert.deepEqual(repeated, [], 'cada preferencia, en un solo apartado');
    assert.deepEqual(unknown, [], `claves que no son preferencias: ${unknown.join(', ')}`);
    for (const tab of reset.RESET_TABS) {
        assert(reset.RESET_GROUPS.some((group) => group.tab === tab), `la pestaña ${tab} tiene apartados`);
    }
    assert.deepEqual(reset.keysForGroups(['aliases', 'aliases']), ['manualAliasesText']);
    assert(reset.keysForGroups(['store']).includes('toolchainStoreDir'), 'la carpeta propia va en su apartado');
    // «Ver solo lo que has cambiado»: también compara listas, no solo valores.
    const themeGroup = { keys: ['themeId', 'customThemes', 'accentColor'] };
    assert.equal(reset.changedCount(themeGroup, { themeId: 'a', customThemes: [], accentColor: '#1' }, { themeId: 'a', customThemes: [], accentColor: '#1' }), 0);
    assert.equal(reset.changedCount(themeGroup, { themeId: 'b', customThemes: [{ id: 'x' }], accentColor: '#1' }, { themeId: 'a', customThemes: [], accentColor: '#1' }), 2);
    assert.deepEqual(reset.dangerousGroups(['theme', 'store', 'aliases']).map((group) => group.id), ['aliases', 'store']);
    assert.equal(reset.tabState('appearance', new Set()), 'none');
    assert.equal(reset.tabState('appearance', new Set(['theme'])), 'some');
    assert.equal(reset.tabState('appearance', new Set(reset.RESET_GROUPS.filter((group) => group.tab === 'appearance').map((group) => group.id))), 'all');
    const settingsPanel = await readFile('src/components/SettingsPanel.svelte', 'utf8');
    // Cada ajuste se restablece, y cada aviso apagado se busca, en la pestaña
    // donde está su casilla: al moverla, «Restablecer» y Avisos van detrás.
    const { SETTINGS_TABS } = await importTypeScript('src/lib/settings-tabs.ts');
    const { NOTICE_SETTINGS } = await importTypeScript('src/lib/notices.ts');
    const pages = Object.fromEntries(settingsPanel.split('{#if section === "').slice(1).map((text) => [text.slice(0, text.indexOf('"')), text]));
    assert.deepEqual(Object.keys(pages).sort(), SETTINGS_TABS.map((tab) => tab.id).sort(), 'cada categoría de la lista tiene su página, y al revés');
    let placed = 0;
    for (const group of reset.RESET_GROUPS) {
        for (const key of group.keys) {
            const homes = Object.keys(pages).filter((id) => new RegExp(`bind:(?:checked|value)=\\{draft\\.${key}\\}`, 'u').test(pages[id]));
            if (homes.length) placed += 1;
            for (const home of homes) assert.equal(home, group.tab, `${key} está en ${home} y se restablece en ${group.tab}`);
        }
    }
    assert(placed > 100, `solo se reconocieron ${placed} ajustes`);
    for (const notice of NOTICE_SETTINGS) {
        for (const target of [notice.target, notice.fallbackTarget].filter(Boolean)) {
            const home = Object.keys(pages).find((id) => pages[id].includes(`data-testid="${target}"`));
            // La integración con Windows es un componente aparte, en su pestaña.
            if (home) assert.equal(notice.section, home, `el aviso ${notice.id} lleva a ${notice.section} y su casilla está en ${home}`);
        }
    }
    const { ADVANCED_STEPS, FIRST_STEPS } = await importTypeScript('src/lib/first-steps.ts');
    for (const { id, action } of [...FIRST_STEPS, ...ADVANCED_STEPS]) {
        if (action?.heading) assert(pages[action.section].includes(`data-testid="${action.heading}"`), `el paso ${id} lleva a un apartado que no está`);
    }
    const dialog = await readFile('src/components/SettingsResetDialog.svelte', 'utf8');
    assert(!settingsPanel.includes('onclick={reset}') && settingsPanel.includes('<SettingsResetDialog'),
        '«Restablecer» abre el diálogo en vez de restablecer de golpe');
    assert(dialog.includes('disabled={!selected.length || busy}') && dialog.includes('onMount(() => cancelButton?.focus())'),
        'sin nada marcado no se confirma, y lo enfocado es «Cancelar»');
}

console.log(`Lógica frontend verificada: idioma, identidad y ${configuredShortcuts.length} atajos.`);

// 22-11: ir a la pestaña N con el atajo de la 1 y el número; «+» y «-» por su
// carácter (teclado español: «+» es BracketRight y «-» Slash).
{
    const key = (code, extra = {}) => ({ code, key: '', ctrlKey: true, altKey: false, shiftKey: true, metaKey: false, ...extra });
    assert.equal(shortcuts.goToTabIndex(key('Digit1'), 'Ctrl+Shift+1'), 0);
    assert.equal(shortcuts.goToTabIndex(key('Digit9'), 'Ctrl+Shift+1'), 8);
    assert.equal(shortcuts.goToTabIndex(key('Digit0'), 'Ctrl+Shift+1'), 9);
    assert.equal(shortcuts.goToTabIndex(key('Digit2', { shiftKey: false }), 'Ctrl+Shift+1'), null);
    assert.equal(shortcuts.goToTabIndex(key('KeyA'), 'Ctrl+Shift+1'), null);
    assert.equal(shortcuts.goToTabIndex(key('Digit2'), ''), null);
    const plusEs = { code: 'BracketRight', key: '+', ctrlKey: true, altKey: false, shiftKey: false, metaKey: false };
    const minusEs = { code: 'Slash', key: '-', ctrlKey: true, altKey: false, shiftKey: false, metaKey: false };
    assert(shortcuts.matchesShortcut(plusEs, 'Ctrl+Equal'), 'Ctrl + «+» del teclado español agranda la letra');
    assert(shortcuts.matchesShortcut(minusEs, 'Ctrl+Minus'), 'Ctrl + «-» del teclado español achica la letra');
    assert(!shortcuts.matchesShortcut({ ...plusEs, shiftKey: true }, 'Ctrl+Equal'));
}

// Pestañas ocupadas (26-11): nombre, tipo, color, excepciones y vigilancia.
{
    const busy = await importTypeScript('src/lib/busy-tabs.ts');
    assert.equal(busy.commandLabel('journalctl -f -u nginx'), 'journalctl');
    assert.equal(busy.commandLabel('sudo journalctl -f'), 'journalctl');
    assert.equal(busy.commandLabel('npm run dev'), 'npm dev');
    assert.equal(busy.commandLabel(String.raw`C:\tools\Ping.EXE -t 8.8.8.8`), 'Ping');
    assert.equal(busy.commandLabel('docker logs -f web'), 'docker logs');
    assert.equal(busy.commandLabel('python -m http.server 8000'), 'python http.server');
    assert.equal(busy.commandLabel('python manage.py runserver'), 'python manage.py');
    assert.equal(busy.commandLabel('RUST_LOG=debug cargo build --release'), 'cargo build');
    assert.equal(busy.commandLabel('ping localhost | findstr TTL'), 'ping');
    assert.equal(busy.commandLabel('   '), '');
    assert(busy.commandLabel(`${'x'.repeat(50)}`).length <= 32);

    assert.equal(busy.classifyCommand('journalctl -f'), 'logs');
    assert.equal(busy.classifyCommand('tail -f /var/log/syslog'), 'logs');
    assert.equal(busy.classifyCommand('tail -n 5 a.log'), null);
    assert.equal(busy.classifyCommand('Get-Content app.log -Wait'), 'logs');
    assert.equal(busy.classifyCommand('kubectl logs -f pod'), 'logs');
    assert.equal(busy.classifyCommand('npm run dev'), 'server');
    assert.equal(busy.classifyCommand('npm start'), 'server');
    assert.equal(busy.classifyCommand('python -m http.server'), 'server');
    assert.equal(busy.classifyCommand('cargo build --release'), 'build');
    assert.equal(busy.classifyCommand('npm run build'), 'build');
    assert.equal(busy.classifyCommand('next build'), 'build');
    assert.equal(busy.classifyCommand('npm install'), 'install');
    assert.equal(busy.classifyCommand('winget upgrade --all'), 'install');
    assert.equal(busy.classifyCommand('pip install requests'), 'install');
    assert.equal(busy.classifyCommand('ping -t 1.1.1.1'), 'network');
    assert.equal(busy.classifyCommand('git clone https://x/y'), 'network');
    assert.equal(busy.classifyCommand('git status'), null);
    assert.equal(busy.classifyCommand('timeout 30'), null);

    const colors = busy.parseCategoryColors('logs=blue, server=GREEN, build=morado, nada=red');
    assert.deepEqual(colors, { logs: 'blue', server: 'green' });
    assert.equal(busy.formatCategoryColors(busy.parseCategoryColors(busy.DEFAULT_BUSY_TAB_COLORS)), busy.DEFAULT_BUSY_TAB_COLORS);
    assert.deepEqual(busy.parseBusyRules('kubectl logs=pink; ping = red;=blue;malo=morado'), [
        { prefix: 'kubectl logs', color: 'pink' }, { prefix: 'ping', color: 'red' },
    ]);

    const base = { categoryColors: busy.DEFAULT_BUSY_TAB_COLORS, rules: '', inUse: [], turn: 0 };
    assert.equal(busy.chooseBusyColor({ ...base, command: 'journalctl -f' }).color, 'blue');
    // La regla propia gana al tipo, y casa por palabras enteras.
    assert.equal(busy.chooseBusyColor({ ...base, rules: 'journalctl=pink', command: 'journalctl -f' }).color, 'pink');
    assert.equal(busy.chooseBusyColor({ ...base, rules: 'ping=pink', command: 'pingu' }).rotated, true);
    // Por turno, sin rojo y saltando los que ya se usan.
    const first = busy.chooseBusyColor({ ...base, command: 'timeout 30' });
    assert(first.rotated && first.color !== 'red');
    assert.notEqual(busy.chooseBusyColor({ ...base, command: 'timeout 30', inUse: [first.color] }).color, first.color);
    // Un tipo sin color propio va por turno.
    assert.equal(busy.chooseBusyColor({ ...base, categoryColors: 'server=green', command: 'journalctl' }).rotated, true);

    assert(busy.isExcludedCommand('vim notas.txt', busy.DEFAULT_BUSY_TAB_EXCLUDE));
    assert(busy.isExcludedCommand('sudo htop', busy.DEFAULT_BUSY_TAB_EXCLUDE));
    assert(!busy.isExcludedCommand('journalctl -f', busy.DEFAULT_BUSY_TAB_EXCLUDE));
    assert(!busy.isExcludedCommand('vim', ''));

    assert.equal(busy.busyDelayMs(5, 10, false, 5), 5000);
    assert.equal(busy.busyDelayMs(5, 10, true, 5), 10000);
    assert.equal(busy.busyDelayMs(undefined, undefined, false, 5), 5000);

    const running = [{ id: 'a', startedAt: 1 }, { id: 'b', startedAt: 3 }, { id: 'c', startedAt: 2 }];
    assert.deepEqual(busy.watchPanes(running, 'a', 4), ['a', 'b', 'c']);
    assert.deepEqual(busy.watchPanes(running, 'a', 2), ['a', 'b']);
    assert.deepEqual(busy.watchPanes(running, 'x', 4), ['b', 'c', 'a']);
}

// 05-12, tras la build 110: con Ant quitado desde el panel, su tarjeta pasaba
// a «Instalar» pero seguía ofreciendo «Ver versión instalada». La versión la
// ofrece el backend con `requires`: se va con la herramienta y vuelve con ella.
{
    const deps = await importTypeScript('src/lib/dependency-check.ts');
    const action = (id, verb, requiresCmd = null, extra = {}) => ({
        id, label: id, verb, requiresCmd, installed: null, detectionStatus: null, ...extra,
    });
    const install = action('choco-ant', null, null, { installed: true });
    const update = action('choco-ant-update', 'Actualizar', 'ant');
    const uninstall = action('choco-ant-uninstall', 'Desinstalar', 'ant');
    const version = action('choco-ant-version', 'Versión', 'ant');
    const other = action('choco-maven-version', 'Versión', 'mvn');
    const family = new Set([install.id, update.id, uninstall.id, version.id]);

    assert(deps.isInstallAction(install) && !deps.isInstallAction(update), 'Instalar es la acción sin verbo o con «Instalar»');
    // 27-12: por la clave y no por la palabra, que solo acertaba en español y en inglés.
    assert(deps.isInstallAction(action('ai-model-qwen', 'Installieren', null, { verbKey: 'verb.install' })), '«Instalar» se reconoce en cualquier idioma');
    assert(deps.isDiagnosticAction(action('docker-images', 'Anzeigen', null, { verbKey: 'verb.view' })), '«Ver» se reconoce en cualquier idioma');
    assert(deps.isDiagnosticAction(version), '«Ver versión» es un diagnóstico');
    assert(!deps.keepsWhenAbsent(version), 'la versión de Ant pide ant: no se queda si Ant falta');
    assert(deps.keepsWhenAbsent(action('wsl-list', 'Listar')), 'la lista de WSL no depende de nada y se queda');
    assert(deps.keepsWhenAbsent(action('compat-crossover-check', 'Comprobar')), 'la comprobación de CrossOver se queda');

    // Quitar Ant: el backend solo devuelve su «Instalar».
    const afterUninstall = deps.mergeConfirmedCheck(
        [install, update, uninstall, version, other], family, [{ ...install, installed: false }], true);
    assert.deepEqual(afterUninstall.map((item) => item.id), ['choco-ant', 'choco-maven-version'],
        'tras quitar Ant solo queda su «Instalar» (y lo de otras herramientas, sin tocar)');
    assert.equal(afterUninstall[0].installed, false);

    // Volver a ponerlo: la misma comprobación trae otra vez «Ver versión».
    const afterInstall = deps.mergeConfirmedCheck(afterUninstall, family, [install, update, uninstall, version], true);
    assert.deepEqual(afterInstall.map((item) => item.id).sort(),
        ['choco-ant', 'choco-ant-uninstall', 'choco-ant-update', 'choco-ant-version', 'choco-maven-version'],
        'al volver a poner Ant vuelven Actualizar, Desinstalar y Ver versión');

    // Un diagnóstico sin `requires` sigue aunque no vuelva, marcado como ausente.
    const list = action('wsl-list', 'Listar');
    const wslInstall = action('wsl-install', null);
    const kept = deps.mergeConfirmedCheck([wslInstall, list], new Set([wslInstall.id, list.id]), [wslInstall], false);
    assert.deepEqual(kept.map((item) => [item.id, item.installed]), [['wsl-install', null], ['wsl-list', false]],
        'la lista de WSL se conserva y queda como ausente');

    // Sin `addNew` no entra nada que no estuviera ya en la lista.
    const noNew = deps.mergeConfirmedCheck([{ ...install, installed: false }], family, [install, version], false);
    assert.deepEqual(noNew.map((item) => item.id), ['choco-ant']);
}

// Integración con Windows: las extensiones por grupos, quién abre cada una, la
// terminal predeterminada y las órdenes de «Ejecutar» y «Abrir con WTerminal».
{
    const integration = await importTypeScript('src/lib/windows-integration.ts');
    assert.equal(integration.associationItem('.PY', 'run'), 'assoc.py.run', 'el elemento es el de `wterminal integration set`');
    assert.equal(integration.associationItem('mysh', 'default'), 'assoc.mysh.default');
    assert.deepEqual([...integration.ASSOCIATION_VERBS], ['run', 'open', 'default']);
    assert.equal(integration.associationGroupItem('shells', 'open'), 'assoc-group.shells.open');
    const row = {
        ext: 'py', name: 'Python', group: 'scripting', missing: null, run: true, open: false,
        defaultRun: false, defaultAvailable: true, console: false, opener: 'ask', openerName: null,
    };
    assert.equal(integration.associationChecked(row, 'run'), true);
    assert.equal(integration.associationChecked(row, 'open'), false);
    assert.equal(integration.associationChecked({ ...row, defaultRun: true }, 'default'), true);
    assert.equal(integration.associationLocked(row, 'default'), false);
    const batch = { ...row, ext: 'bat', name: 'Batch', group: 'windows', defaultAvailable: false, console: true, opener: 'console' };
    assert.equal(integration.associationLocked(batch, 'default'), true, 'sin Windows 11 22H2, el doble clic de .bat no se puede cambiar');
    assert.equal(integration.associationLocked({ ...batch, defaultAvailable: true }, 'default'), false, 'con él, es el de la terminal predeterminada');
    assert.equal(integration.associationLocked(batch, 'run'), false, 'los verbos del menú siempre se pueden cambiar');

    // Quién la abre ahora.
    assert.equal(integration.associationOpener({ ...row, opener: 'wterminal' }), 'WTerminal');
    assert.equal(integration.associationOpener({ ...row, opener: 'other', openerName: 'Bloc de notas' }), 'Bloc de notas');
    assert.deepEqual(integration.associationOpener({ ...row, opener: 'other' }), ['settings.assocOpenerUnknown', 'otra aplicación']);
    assert.deepEqual(integration.associationOpener(row), ['settings.assocOpenerAsk', 'Windows pregunta']);
    assert.deepEqual(integration.associationOpener(batch), ['settings.assocOpenerConsole', 'Windows, en una consola']);

    // Los grupos salen en el orden de la tabla, con lo que tiene puesto cada uno.
    const rows = [
        { ...row, ext: 'sh', name: 'Shell POSIX', group: 'shells', defaultRun: true },
        batch,
        { ...row, ext: 'ps1', name: 'PowerShell', group: 'windows', run: false, defaultRun: true },
        row,
        { ...row, ext: 'cob', name: 'cobc', group: 'custom', run: false },
    ];
    const groups = integration.groupAssociations(rows);
    assert.deepEqual(groups.map((group) => group.id), ['shells', 'windows', 'scripting', 'custom']);
    assert.deepEqual(groups[1].rows.map((item) => item.ext), ['bat', 'ps1']);
    assert.deepEqual(groups[1].label, ['settings.assocGroup.windows', 'Windows']);
    assert.equal(groups[1].active, 1);
    assert.deepEqual(groups[1].state, { run: 'some', open: 'none', default: 'all' },
        'la que no se puede cambiar no cuenta para «todo el grupo»');
    assert.deepEqual(groups[0].state, { run: 'all', open: 'none', default: 'all' });
    assert.deepEqual(groups[3].state, { run: 'none', open: 'none', default: 'none' });

    // Se busca por extensión, por lenguaje y por el nombre del grupo.
    const found = (query, name) => integration.groupAssociations(rows, query, name)
        .flatMap((group) => group.rows.map((item) => item.ext));
    assert.deepEqual(found('.p'), ['ps1', 'py']);
    assert.deepEqual(found('PYTHON'), ['py']);
    assert.deepEqual(found('  windows  power '), ['ps1'], 'todas las palabras');
    assert.deepEqual(found('eigene', (id) => (id === 'custom' ? 'Eigene' : id)), ['cob'], 'con el nombre traducido');
    assert.deepEqual(found('nada'), []);

    // Los grupos de la interfaz son los de la tabla de Rust.
    const runners = await readFile('src-tauri/src/scripts/runners.rs', 'utf8');
    const ids = [...runners.matchAll(/Group::\w+ => "([a-z]+)"/gu)].map((match) => match[1]);
    assert(ids.length >= 10, 'runners.rs declara sus grupos');
    for (const id of [...ids, 'custom']) {
        assert.notEqual(integration.associationGroupLabel(id)[1], id, `el grupo «${id}» tiene nombre`);
    }
    assert.deepEqual(integration.defaultTerminalLabel('windows-terminal'), ['settings.defaultTerminalWt', 'Windows Terminal']);
    assert.deepEqual(integration.defaultTerminalLabel('desconocida'), ['settings.defaultTerminalOther', 'otra terminal']);
    const parsed = integration.parseRunCommands('mysh=mysh {file}\n# nota\n.PY = uv run {file}\nmal\n=x\nä=1\n\n');
    assert.deepEqual(parsed.valid, [{ ext: 'mysh', template: 'mysh {file}' }, { ext: 'py', template: 'uv run {file}' }],
        'las mismas reglas que open_contract::parse_run_overrides');
    assert.deepEqual(parsed.invalid, ['mal', '=x', 'ä=1']);
    assert.equal(integration.templatePreview('nvim {file}', "C:\\a b\\it's.py"), "nvim 'C:\\a b\\it''s.py'");
    assert.equal(integration.templatePreview('edit', 'C:\\x.py'), "edit 'C:\\x.py'");
    assert.equal(integration.templatePreview('   ', 'C:\\x.py'), '');

    const api = await readFile('src/lib/api.ts', 'utf8');
    const app = await readFile('src/App.svelte', 'utf8');
    const settings = await readFile('src/components/SettingsPanel.svelte', 'utf8');
    const component = await readFile('src/components/WindowsIntegrationSettings.svelte', 'utf8');
    const defaults = await readFile('src-tauri/default_settings.toml', 'utf8');
    assert(api.includes("listen<ExternalOpenEvent>('external-open'") && api.includes("'windows_integration_item_set'"),
        'el puente lleva el evento external-open y el IPC de cada elemento');
    assert(app.includes('api.onExternalOpen((event) => void app.adoptTab(event.tabId, true))'),
        'una pestaña abierta desde fuera entra en la lista y se activa');
    assert(settings.includes('<WindowsIntegrationSettings status={windowsIntegration} {draft}'),
        'Ajustes enseña la integración con Windows');
    for (const testid of ['settings-integration-menus', 'settings-integration-any-file', 'settings-integration-admin-menu', 'settings-integration-search', 'settings-integration-assoc-${', 'settings-integration-assoc-group-${']) {
        assert(component.includes(testid), `${testid}: lo que toca el registro lleva «integration» (la prueba de todas las casillas no lo toca)`);
    }
    assert(settings.includes('keys.includes("externalControl")') && settings.includes('api.resetWindowsIntegration()'),
        'restablecer la integración devuelve también el registro a lo de fábrica');
    assert(component.includes('data-testid="settings-external-control"') && !component.includes('bind:checked={extras'),
        'externalControl es una preferencia; el registro se cambia con su IPC y se lee de vuelta');
    assert(/^externalControl = true$/mu.test(defaults) && /^externalOpenTarget = "tab"$/mu.test(defaults)
        && /^associationEditor = ""$/mu.test(defaults) && /^scriptRunCommands = ""$/mu.test(defaults),
        'valores de fábrica de abrir desde fuera y de las asociaciones');
}

// El menú del clic derecho, modular (20-12): la misma lista en Rust y en el
// frontend, ajuste con las ocultas y qué hace el clic derecho.
{
    const menu = await importTypeScript('src/lib/terminal-menu.ts');
    const rust = (await readFile('src-tauri/src/config/preferences.rs', 'utf8'));
    const block = rust.match(/pub const TERMINAL_MENU_ITEMS: \[&str; \d+\] = \[([\s\S]*?)\];/u);
    assert(block, 'preferences.rs declara TERMINAL_MENU_ITEMS');
    const rustItems = [...block[1].matchAll(/"([A-Za-z]+)"/gu)].map((match) => match[1]);
    assert.deepEqual(rustItems, [...menu.TERMINAL_MENU_ITEMS], 'las opciones del menú coinciden en Rust y en el frontend');
    for (const item of menu.TERMINAL_MENU_ITEMS) {
        assert(menu.TERMINAL_MENU_LABELS[item]?.key, `${item} tiene su nombre en Ajustes`);
    }
    const settingsToml = (await readFile('src-tauri/default_settings.toml', 'utf8'));
    assert(settingsToml.includes(`terminalMenuHidden = "${menu.TERMINAL_MENU_HIDDEN_DEFAULT}"`), 'el valor de fábrica es el mismo en el TOML');
    assert.deepEqual([...menu.hiddenMenuItems(undefined)], ['selectAll', 'clear'], 'sin preferencias, las de fábrica');
    assert.deepEqual([...menu.hiddenMenuItems(' paste,nada ,copy')].sort(), ['copy', 'paste'], 'lo desconocido se ignora');
    assert.equal(menu.withMenuItem('selectAll,clear', 'clear', true), 'selectAll', 'mostrar una la quita de las ocultas');
    assert.equal(menu.withMenuItem('', 'paste', false), 'paste', 'ocultar una la añade');
    assert.equal(menu.withMenuItem('openDirectory', 'copy', false), 'copy,openDirectory', 'en el orden del menú');
    assert.equal(menu.rightClickAction('menu', true, false), 'menu');
    assert.equal(menu.rightClickAction('paste', true, false), 'paste');
    assert.equal(menu.rightClickAction('copyPaste', true, false), 'copy');
    assert.equal(menu.rightClickAction('copyPaste', false, false), 'paste');
    assert.equal(menu.rightClickAction('copyPaste', true, true), 'menu', 'con Mayús, siempre el menú');
    assert.equal(menu.rightClickAction('raro', false, false), 'menu', 'un valor desconocido abre el menú');
    const pane = (await readFile('src/components/TerminalPane.svelte', 'utf8'));
    const settingsPanelSource = (await readFile('src/components/SettingsPanel.svelte', 'utf8'));
    assert(pane.includes("host.addEventListener('mouseup', copySelectionOnRelease"), 'copiar al seleccionar tiene su manejador');
    assert(settingsPanelSource.includes('data-testid="settings-copy-on-select"'), 'copiar al seleccionar tiene su casilla');
    for (const item of menu.TERMINAL_MENU_ITEMS) {
        assert(Object.values(menu.TERMINAL_MENU_CONTROLS).includes(item), `la opción ${item} del menú se puede ocultar`);
    }
    // La letra de la interfaz.
    const themeSource = (await readFile('src/lib/theme.ts', 'utf8'));
    assert(themeSource.includes("root.setProperty('--ui-font'"), 'theme.ts aplica la letra de la interfaz');
    assert((await readFile('src/styles/app.css', 'utf8')).includes('font-family: var(--ui-font, var(--terminal-font));'));
}

// Perfiles por partes (20-12): la misma lista de partes que el backend, el
// ajuste nunca se queda sin ninguna, y los apartados de ajustes son los del
// diálogo de «Restablecer» (ida y vuelta sin perder ninguno).
{
    const parts = await importTypeScript('src/lib/profile-parts.ts');
    const reset = await importTypeScript('src/lib/settings-reset.ts');
    const rust = await readFile('src-tauri/src/app/profile_parts.rs', 'utf8');
    const rustParts = rust.match(/pub const PROFILE_PARTS: \[&str; \d+\] = \[([^\]]+)\]/u);
    assert(rustParts, 'profile_parts.rs declara PROFILE_PARTS');
    assert.deepEqual([...rustParts[1].matchAll(/"([a-z]+)"/gu)].map((match) => match[1]), [...parts.PROFILE_PARTS], 'las partes del perfil coinciden con el backend');
    assert.match(defaults, new RegExp(`^profileParts = "${parts.PROFILE_PARTS_DEFAULT}"`, 'mu'), 'el valor de fábrica guarda todas las partes');
    assert.match(defaults, /^profileSettingsKeys = ""/mu, 'de fábrica, todos los ajustes');
    assert.deepEqual(parts.profileParts(''), [...parts.PROFILE_PARTS], 'vacío = todas');
    assert.deepEqual(parts.profileParts('library, settings,raro'), ['settings', 'library'], 'en orden y sin inventadas');
    assert.equal(parts.withProfilePart('settings', 'settings', false), 'settings', 'la última parte no se quita');
    assert.equal(parts.withProfilePart('settings', 'programs', true), 'settings,programs');
    assert.equal(parts.withProfilePart('settings,programs', 'settings', false), 'programs');
    assert.equal(parts.settingsGroupsFromKeys('').size, 0, 'sin claves, ningún apartado: se guardan todos');
    for (const group of reset.RESET_GROUPS) {
        const keys = parts.settingsKeysForGroups([group.id]);
        assert(parts.settingsGroupsFromKeys(keys).has(group.id), `el apartado ${group.id} vuelve tras guardarlo`);
    }
    const two = ['theme', reset.RESET_GROUPS.at(-1).id].filter((id) => reset.RESET_GROUPS.some((group) => group.id === id));
    assert.deepEqual([...parts.settingsGroupsFromKeys(parts.settingsKeysForGroups(two))].filter((id) => two.includes(id)).sort(), [...two].sort());
    for (const part of parts.PROFILE_PARTS) assert(parts.PROFILE_PART_LABELS[part]?.label, `la parte ${part} tiene nombre`);
    assert.equal(parts.partCount({ pinned: 2, repositories: 3 }, 'projects'), 5);
    const settingsPanelSource = await readFile('src/components/SettingsPanel.svelte', 'utf8');
    assert(settingsPanelSource.includes('<ProfileImport bind:this={profileImport} onImported={profileImported} />'), 'Ajustes importa los perfiles por partes');
    assert(settingsPanelSource.includes('data-testid={`settings-profile-part-${part}`}'), 'cada parte tiene su casilla');
    const importSource = await readFile('src/components/ProfileImport.svelte', 'utf8');
    assert(importSource.includes('installQueue.start(missing)'), '«Instalar todos» usa la cola común');
    assert((await readFile('src/lib/appState.svelte.ts', 'utf8')).includes('new CustomEvent(api.INSTALL_FINISHED_EVENT'), 'appState avisa al terminar una instalación');
}

// La cola de instalaciones (27-12): la de un perfil y la de los programas
// marcados en el instalador. De una en una, sin adelantarse.
{
    const source = (await readFile('src/lib/install-queue.svelte.ts', 'utf8')).replace(/^import .*$/gmu, '');
    const compiled = ts.transpileModule(source, { compilerOptions: { module: ts.ModuleKind.ESNext, target: ts.ScriptTarget.ES2022 } }).outputText;
    const runs = [];
    const sent = [];
    let attention = 0;
    const behind = [];
    const released = [];
    const window = new EventTarget();
    const app = { t: (_key, fallback) => fallback, addTabBehind: async (id) => { behind.push(id); } };
    const outcomes = { malo: { ok: false, error: 'no se puede' }, ya: { ok: true, already: true }, 'wsl-distro-Debian': { ok: false, needsRestart: true } };
    const api = {
        INSTALL_FINISHED_EVENT: 'fin',
        runQueuedInstall: async (tabId, id) => {
            runs.push(`${tabId}:${id}`);
            if (id === 'roto') throw new Error('sin puente');
            return outcomes[id] ?? { ok: true, tabId: tabId ?? 'cola', created: !tabId };
        },
        releaseInstallQueue: async (id) => { released.push(id); },
        sendInput: async (id, data) => { sent.push([id, data]); },
        cutInstallQueue: async (id) => { sent.push([id, 'cortar']); },
        requestWindowAttention: async () => { attention += 1; },
    };
    const timers = [];
    globalThis.__wtQueue = { api, app, window, document: { hasFocus: () => false }, setTimeout: (run) => timers.push(run) };
    const module = `const $state = (value) => value; const { api, app, window, document, setTimeout } = globalThis.__wtQueue;\n${compiled}`;
    const { installQueue } = await import(`data:text/javascript;base64,${Buffer.from(module).toString('base64')}`);
    const settle = () => new Promise((resolve) => setTimeout(resolve, 0));
    const finish = (actionId, exitCode = 0, tabId = 'cola') => { window.dispatchEvent(Object.assign(new Event('fin'), { detail: { tabId, actionId, exitCode } })); return settle(); };
    const list = (...ids) => ids.map((id) => ({ id, label: id.toUpperCase() }));
    const ids = (programs) => programs.map(({ id }) => id);
    let left = null;
    installQueue.start(list('go', 'malo', 'ya', 'wsl-distro-Debian', 'jq', 'fd'), (pending) => { left = pending; });
    await settle();
    assert.deepEqual(runs, ['null:go'], 'solo se lanza el primero, y en una pestaña nueva');
    assert.deepEqual(behind, ['cola'], 'que no se pone delante');
    assert.equal(left.length, 6, 'el que está a medias sigue pendiente por si se cierra la ventana');
    installQueue.start(list('otro'));
    assert.equal(installQueue.total, 6, 'con la cola en marcha no se empieza otra');
    await finish('go', 0, 'otra');
    await finish('fd');
    assert.equal(installQueue.current.id, 'go', 'ni otra pestaña ni otra instalación adelantan la cola');
    await finish('go');
    assert.deepEqual(runs, ['null:go', 'cola:malo', 'cola:ya', 'cola:wsl-distro-Debian', 'cola:jq'], 'la que no se puede, la que ya está y la que espera a reiniciar no paran la cola');
    assert.deepEqual(ids(installQueue.installed), ['go', 'ya']);
    assert.deepEqual(ids(installQueue.afterRestart), ['wsl-distro-Debian']);
    assert.deepEqual(left, ['jq', 'fd', 'wsl-distro-Debian'], 'lo de WSL se guarda para después de reiniciar');
    await finish('jq', 5);
    assert.match(installQueue.failed.at(-1).error, /5/u, 'un error de la orden no cuenta como instalado');
    installQueue.skip();
    assert.equal(installQueue.skipping, true);
    timers.shift()();
    assert.deepEqual(sent, [['cola', '\x03'], ['cola', 'cortar']], 'saltar manda Ctrl+C y, si no basta, lo corta');
    await finish('fd', 0);
    assert.deepEqual(ids(installQueue.failed), ['malo', 'jq', 'fd'], 'lo saltado no se da por instalado');
    assert.deepEqual(released, ['cola'], 'al acabar, la pestaña se devuelve');
    assert.equal(attention, 1, 'y se avisa una vez, al final, a quien esté en otra ventana');
    assert.deepEqual(left, ['wsl-distro-Debian']);

    runs.length = 0;
    installQueue.retry();
    await settle();
    assert.deepEqual(runs, ['cola:malo', 'cola:jq'], 'reintentar repite solo lo que falló');
    installQueue.stop();
    assert.deepEqual(ids(installQueue.waiting), [], 'parada, no lanza lo que quedaba');
    assert.equal(installQueue.current.id, 'jq', 'y el que está a medias termina');
    await finish('jq');
    assert.equal(installQueue.current, null);
    assert.match(installQueue.failed.at(-1).error, /paraste/u);
    installQueue.dismiss();
    assert.equal(installQueue.total, 0);

    installQueue.start(list('roto', 'go', 'jq'), (pending) => { left = pending; });
    await settle();
    assert.equal(installQueue.current.id, 'go', 'un fallo del puente no deja la cola colgada');
    installQueue.tabGone('otra');
    assert.equal(installQueue.current.id, 'go');
    installQueue.tabGone('cola');
    assert.deepEqual([installQueue.current, installQueue.tabId], [null, null], 'cerrar su pestaña la para');
    assert.deepEqual(left, ['go', 'jq'], 'y lo que faltaba sigue pendiente');
    installQueue.dismiss();
    assert.deepEqual(left, [], 'hasta que se da por visto');

    // Uno de administrador no se deja cortar: la cola sigue en otra pestaña.
    timers.length = 0;
    runs.length = 0;
    released.length = 0;
    installQueue.start(list('go', 'jq'));
    await settle();
    installQueue.skip();
    timers.forEach((run) => run());
    await settle();
    assert.deepEqual(runs, ['null:go', 'null:jq'], 'el siguiente va en una pestaña nueva');
    assert.deepEqual(released, ['cola'], 'y la que se queda con el otro deja de estar reservada');
    await finish('jq');
    timers.forEach((run) => run());
    assert.deepEqual([ids(installQueue.installed), ids(installQueue.failed)], [['jq'], ['go']]);
    installQueue.dismiss();

    installQueue.start([]);
    assert.equal(installQueue.total, 0, 'sin nada que instalar no empieza');
    delete globalThis.__wtQueue;
}

// Pegar: qué se limpia, qué cuenta como otra línea y cuándo se pregunta.
{
    const { cleanPaste, pasteLines, asksBeforePaste } = await importTypeScript('src/lib/paste.ts');
    assert.equal(cleanPaste('ls\x1b[201~\nrm -rf x\x07\x9b\x7f'), 'ls[201~\nrm -rf x', 'nada cierra el pegado protegido');
    assert.equal(cleanPaste('a\tb\r\nñ 日本 👩‍💻\n'), 'a\tb\r\nñ 日本 👩‍💻\n', 'el texto normal, tal cual');
    for (const [text, lines] of [['', 1], ['una', 1], ['una\n', 1], ['una\r\n', 1], ['una\r', 1], ['una\ndos', 2], ['una\r\ndos\r\n', 2], ['una\rdos', 2], ['una\n\n', 2], ['\n', 1]]) {
        assert.equal(pasteLines(text).length, lines, JSON.stringify(text));
    }
    const [on, onlyRuns, off] = [[true, true], [true, false], [false, true]].map(([pasteWarning, pasteWarningHeld]) => ({ pasteWarning, pasteWarningHeld }));
    for (const [warn, lines, held, fullScreen, asks] of [
        [on, 1, false, false, false], [on, 2, false, false, true], [on, 2, true, false, true], [on, 2, true, true, false],
        [on, 2, false, true, true], [onlyRuns, 2, false, false, true], [onlyRuns, 2, true, false, false], [off, 9, false, false, false], [off, 9, true, false, false],
        [null, 2, false, false, true], [null, 2, true, false, true],
    ]) assert.equal(asksBeforePaste(warn, lines, held, fullScreen), asks, JSON.stringify({ warn, lines, held, fullScreen }));
}

// El tema de contraste de Windows pone todos los colores de la ventana.
{
    const system = { Canvas: '#ffffff', CanvasText: '#000000', Highlight: '#800080', LinkText: '#0000ff' };
    const colors = themeModule.contrastColors((name) => system[name]);
    assert(Object.values(colors).every((color) => /^#[0-9a-f]{6}$/u.test(color)), 'ningún color se queda sin poner');
    const { DEFAULT_ANSI_COLORS: _, ...fromTheme } = themeModule;
    const all = Object.keys(fromTheme.paletteColors(new Proxy({}, { get: () => '#123456' }))).concat(fromTheme.THEME_EXTRA_COLORS);
    assert.deepEqual(all.filter((key) => !(key in colors)), [], 'colores del estilo que se quedarían con los de antes');
    for (const [ink, under] of [['uiTextColor', 'uiSurfaceColor'], ['uiMutedColor', 'uiBackgroundColor'], ['terminalForeground', 'terminalBackground'], ['accentColor', 'accentSoftColor'], ['uiBorderColor', 'uiSurfaceAltColor']]) {
        assert(themeModule.contrastRatio(colors[ink], colors[under]) >= 4.5, `${ink} sobre ${under}`);
    }
    assert.deepEqual(themeModule.TERMINAL_CONTRAST, { off: 1, aa: 4.5, aaa: 7 });
}

// `scrollbar-width` anula en WebView2 la barra fina de app.css y sale la nativa, con flechas.
for (const name of await readdir('src/components')) {
    assert(!(await readFile(`src/components/${name}`, 'utf8')).includes('scrollbar-width'), `${name} no cambia el estilo de la barra`);
}
