#!/usr/bin/env node
// Pasa la batería de un script encadenado de package.json (`check` si no se
// dice otro) en menos tiempo: sus comprobaciones de Node, de cuatro en cuatro,
// y lo demás (svelte-check y Cargo), después y en su orden. La lista es la del
// propio script. Encadenadas con &&, la primera que falla esconde las demás;
// aquí se ven todas las de Node antes de parar.
//
//   node scripts/run-checks.mjs [check]
import { spawn, spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { fileURLToPath, pathToFileURL } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));

// Cambia la versión de los manifiestos y la devuelve: a la vez que otra, esa
// leería una versión que no es. Va sola y la última.
const ALONE = ['test:version-restore'];

/** Las partes de un script encadenado: lo que va de cuatro en cuatro y lo que va detrás. */
export function splitChain(chain) {
    const parts = chain.split('&&').map((part) => part.trim()).filter(Boolean);
    const name = (part) => /^node scripts\/package-scripts\.mjs run ([\w:.-]+)$/u.exec(part)?.[1];
    return { names: parts.map(name).filter(Boolean), rest: parts.filter((part) => !name(part)) };
}

function runCaptured(command) {
    return new Promise((done) => {
        const child = spawn(command, { cwd: root, shell: true, windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'] });
        let output = '';
        for (const stream of [child.stdout, child.stderr]) stream.setEncoding('utf8').on('data', (part) => { output += part; });
        child.on('error', (error) => done({ code: 1, output: error.message }));
        child.on('close', (code) => done({ code, output }));
    });
}

/** Ejecuta cada script de npm, cuatro a la vez, y avisa de cada uno en el orden de la lista. */
export async function runScripts(names, { report = () => {}, silent = false, execute = runCaptured } = {}) {
    const results = new Map();
    let shown = 0;
    const work = async (queue) => {
        for (let name = queue.shift(); name; name = queue.shift()) {
            results.set(name, { name, ...await execute(`npm run ${silent ? '--silent ' : ''}${name}`) });
            while (shown < names.length && results.has(names[shown])) report(results.get(names[shown++]));
        }
    };
    const together = names.filter((name) => !ALONE.includes(name));
    await Promise.all(Array.from({ length: 4 }, () => work(together)));
    await work(names.filter((name) => ALONE.includes(name)));
    return names.map((name) => results.get(name)).filter(({ code }) => code !== 0);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
    const script = process.argv[2] ?? 'check';
    const { name, version, scripts } = JSON.parse(readFileSync(new URL('../package.json', import.meta.url), 'utf8'));
    const { names, rest } = splitChain(scripts[script] ?? '');
    if (!names.length) throw new Error(`«${script}» no es un script encadenado de package.json.`);
    // La misma cabecera que `npm run`: el informe de la versión lee las cifras de aquí.
    process.stdout.write(`\n> ${name}@${version} ${script}\n> ${scripts[script]}\n\n`);
    const failed = await runScripts(names, { report: ({ output }) => process.stdout.write(`${output.trimEnd()}\n\n`) });
    if (failed.length) {
        process.stderr.write(`Fallan ${failed.length} de ${names.length}: ${failed.map((item) => item.name).join(', ')}\n`);
        process.exit(1);
    }
    if (rest.length) {
        const bin = fileURLToPath(new URL('../node_modules/.bin', import.meta.url));
        const pathKey = Object.keys(process.env).find((key) => key.toUpperCase() === 'PATH') ?? 'PATH';
        const env = { ...process.env, [pathKey]: `${bin}${process.platform === 'win32' ? ';' : ':'}${process.env[pathKey] ?? ''}` };
        process.exit(spawnSync(rest.join(' && '), { cwd: root, env, shell: true, stdio: 'inherit' }).status ?? 1);
    }
}
