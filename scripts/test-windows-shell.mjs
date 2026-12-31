#!/usr/bin/env node
// WTerminal en el Explorador de verdad: los menús del botón derecho, «Abrir
// con», el doble clic, Win+R, las direcciones y los accesos directos.
//
//   npm run test:windows-shell
//
// Pasa las pruebas de `src-tauri/src/platform/shell_probe/tests.rs`, que se lo
// piden a Windows con la misma API que usa el Explorador. Registran WTerminal
// con otro nombre (`wtprueba`) y lo quitan al terminar: la que tenga puesta el
// usuario no se toca. En pantalla puede asomar un momento el «¿Cómo quieres
// abrir este archivo?» de Windows; lo cierran ellas.
//
// Deja `artifacts/windows-integration/windows-integration.json`, que
// `scripts/build-report.mjs` lleva al informe de la versión.
import { spawn } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const REPO = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const TESTS = 'src-tauri/src/platform/shell_probe/tests.rs';

/** Cada prueba, contada en el informe. Una sin título, o un título sin su
 *  prueba, es un fallo. */
export const TITLES = {
    cada_extension_tiene_su_entrada_y_sale_en_abrir_con: 'Cada extensión de la tabla tiene una sola entrada en su menú, WTerminal sale entre las dos primeras de «Abrir con» y lo de las demás aplicaciones no cambia',
    un_archivo_llega_entero_desde_el_menu_abrir_con_y_doble_clic: 'Un archivo con espacios, acentos, símbolos o emojis en el nombre llega entero desde el menú, «Abrir con» y el doble clic, con sus argumentos',
    varios_archivos_a_la_vez_se_abren_todos: 'Varios archivos seleccionados se abren todos',
    las_carpetas_y_los_discos_se_abren_en_su_sitio: '«Abrir WTerminal aquí», también como administrador, en carpetas, discos y su fondo, y en ningún archivo',
    cualquier_archivo_se_abre_con_wterminal_menos_los_programas: 'Con su casilla, «Abrir con WTerminal» sale en cualquier archivo menos en los programas, los accesos directos y las extensiones con su propia entrada',
    la_extension_de_otra_aplicacion_la_decide_el_usuario: 'Una extensión que ya abre otra aplicación conserva su icono, su tipo y su dueño, y Windows pregunta al usuario',
    sin_proponerse_no_abre_nada_con_doble_clic: 'Con el doble clic apagado, WTerminal no se queda con ninguna extensión',
    los_bat_y_cmd_se_siguen_ejecutando_sin_preguntar: 'Los .bat y .cmd se siguen ejecutando sin preguntar',
    se_abre_desde_win_r_una_direccion_y_un_acceso_directo: 'Se abre desde Win+R, una dirección wterminal:// y un acceso directo',
    sin_su_ejecutable_lo_de_los_demas_sigue_funcionando: 'Si falta el ejecutable de WTerminal, las demás aplicaciones siguen abriendo lo suyo',
    al_quitarla_el_explorador_queda_como_estaba: 'Al quitarla, los menús, «Abrir con» y el registro quedan como estaban',
    cada_tipo_de_archivo_tiene_un_icono_que_se_dibuja: 'Cada tipo de archivo tiene un icono que Windows dibuja',
    ajustes_lee_todas_las_extensiones_sin_hacer_esperar: 'Ajustes lee el estado de todas las extensiones en menos de 1,5 segundos',
    un_verbo_de_la_extension_tapa_al_del_mismo_nombre_de_cualquier_archivo: 'La entrada propia de una extensión sustituye a la general en su menú',
};

/** Los nombres de las pruebas que hay en el código. */
export function testNames(source) {
    return [...source.matchAll(/#\[test\]\s*#\[ignore[^\]]*\]\s*fn (\w+)\(/gu)].map((match) => match[1]);
}

/** El resultado de cada prueba en la salida de `cargo test -- --nocapture`. */
export function parseResults(output) {
    const results = new Map();
    for (const match of output.matchAll(/^test \S*?(\w+) \.\.\.[^\n]*?\b(ok|FAILED)\s*$/gmu)) {
        results.set(match[1], { ok: match[2] === 'ok', detail: '' });
    }
    // Con --nocapture, el «ok» puede ir en otra línea, detrás de lo que
    // escribe la prueba: los fallos los repite cargo al final.
    const failed = output.slice(output.lastIndexOf('\nfailures:'));
    if (output.includes('\nfailures:')) {
        for (const match of failed.matchAll(/^ {4}\S*?(\w+)\s*$/gmu)) results.set(match[1], { ok: false, detail: '' });
    }
    for (const match of output.matchAll(/^thread '\S*?(\w+)'[^\n]*panicked at [^\n]*\n([\s\S]*?)(?=\nnote:|\ntest |\nthread |\n\n)/gmu)) {
        const result = results.get(match[1]);
        if (result && !result.ok) result.detail = match[2].trim().replace(/\s+/gu, ' ').slice(0, 600);
    }
    return results;
}

/** El resumen que lee el informe. */
export function summarize(names, results, generatedAt) {
    const checks = names.map((name) => {
        const result = results.get(name);
        return {
            status: result?.ok ? 'ok' : 'fail',
            description: TITLES[name] ?? name,
            detail: result ? result.detail : 'no se ha ejecutado',
        };
    });
    const failed = checks.filter((check) => check.status === 'fail').length;
    return { generatedAt, passed: checks.length - failed, failed, checks };
}

async function main() {
    if (process.platform !== 'win32') {
        console.log('El Explorador solo existe en Windows: nada que probar.');
        return 0;
    }
    const names = testNames(readFileSync(join(REPO, TESTS), 'utf8'));
    const output = await new Promise((done) => {
        const child = spawn(process.execPath, [
            join(REPO, 'scripts', 'run-rust-tool.mjs'), 'cargo', 'test', '--manifest-path', 'src-tauri/Cargo.toml', '--lib',
            ...process.argv.slice(2), 'platform::shell_probe::', '--', '--ignored', '--nocapture',
        ], { cwd: REPO, windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'] });
        let text = '';
        for (const stream of [child.stdout, child.stderr]) {
            stream.setEncoding('utf8');
            stream.on('data', (chunk) => {
                text += chunk;
                process.stdout.write(chunk);
            });
        }
        child.on('error', (error) => done(`${text}\n${error.message}`));
        child.on('close', () => done(text));
    });
    const results = parseResults(output.replace(/\r\n/gu, '\n'));
    if (!results.size) {
        console.error('Las pruebas del Explorador no han llegado a ejecutarse.');
        return 1;
    }
    const report = summarize(names, results, new Date().toISOString());
    const file = join(REPO, 'artifacts', 'windows-integration', 'windows-integration.json');
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, `${JSON.stringify(report, null, 2)}\n`);
    console.log(`\nWTerminal en el Explorador: ${report.passed} bien, ${report.failed} mal.`);
    for (const check of report.checks.filter((item) => item.status === 'fail')) console.log(`  MAL  ${check.description} — ${check.detail}`);
    return report.failed ? 1 : 0;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) process.exitCode = await main();
