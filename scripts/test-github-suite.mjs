// La suite «github» sin ejecutar sus trabajos: opciones, que un fallo no tape
// los demás, y que un paso imprescindible sí pare lo que depende de él.
import assert from 'node:assert/strict';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { JOBS, parseGithubArgs, runJobs, summary, TOOLS } from './github-suite.mjs';
import { runScripts, splitChain } from './run-checks.mjs';

const all = Object.keys(JOBS);
assert.deepEqual(parseGithubArgs([], 'win32').native, all.filter((id) => JOBS[id].os.includes('win32')));
assert.deepEqual(parseGithubArgs([], 'win32').linux, all.filter((id) => JOBS[id].os.includes('linux')));
assert.deepEqual(parseGithubArgs([], 'linux').linux, [], 'en Linux no hace falta WSL');
assert.deepEqual(parseGithubArgs(['--here', '--job', 'shell-policy'], 'win32').linux, [], 'en GitHub nunca se usa WSL');
assert.deepEqual(parseGithubArgs(['--no-linux'], 'win32').linux, [], 'los builders de Windows no necesitan WSL');
assert.deepEqual(parseGithubArgs(['--no-linux'], 'win32').native, parseGithubArgs([], 'win32').native);
assert.deepEqual(parseGithubArgs(['--job', 'quality,windows-rust'], 'win32').native, ['windows-rust']);
for (const wrong of [['--job', 'inventado'], ['--job'], ['--otra']]) assert.throws(() => parseGithubArgs(wrong), /desconocid/);

for (const [name, tool] of Object.entries(TOOLS)) {
    for (const [url, sha] of Object.values(tool)) assert(/^https:\/\/(?:github\.com|nodejs\.org)\/.*\d+\.\d+/.test(url) && /^[0-9a-f]{64}$/.test(sha), `${name}: versión fija y huella SHA-256`);
}
for (const [id, job] of Object.entries(JOBS)) {
    for (const tool of job.tools ?? []) for (const os of job.os) assert(TOOLS[tool]?.[os], `${id}: falta ${tool} para ${os}`);
}

const logs = mkdtempSync(join(tmpdir(), 'suite-github-'));
const quiet = console.log;
const inGithub = process.env.GITHUB_ACTIONS;
try {
    delete process.env.GITHUB_ACTIONS;
    const printed = [];
    console.log = (line) => printed.push(line);
    const fail = (what) => async (command) => ({ code: command.includes(what) ? 1 : 0, tail: 'línea\n100 %' });
    const states = (rows) => rows.map((row) => row.state);
    const audit = await runJobs(['quality'], { logs, execute: fail('npm audit') });
    assert.equal(states(audit).filter((state) => state === 'FALLO').length, 1);
    assert.equal(states(audit).filter((state) => state === 'bien').length, JOBS.quality.steps.length - 1, 'un fallo no tapa los demás pasos');
    process.env.GITHUB_ACTIONS = 'true';
    const install = await runJobs(['quality'], { logs, execute: fail('npm ci') });
    assert.deepEqual(new Set(states(install).slice(1)), new Set(['sin hacer']), 'sin dependencias no se ejecuta nada más');
    assert(printed.includes('::error title=Dependencias npm desde el lockfile::línea%0A100 %25'), 'el error sale como anotación de una línea');
    assert(summary(install).includes('| Calidad, tests y dependencias | Dependencias npm desde el lockfile | FALLO |'));
} finally {
    console.log = quiet;
    if (inGithub === undefined) delete process.env.GITHUB_ACTIONS; else process.env.GITHUB_ACTIONS = inGithub;
    rmSync(logs, { recursive: true, force: true });
}
// La batería de cuatro en cuatro: se ve en su orden, un fallo no tapa los demás
// y la que cambia la versión del proyecto no coincide con ninguna.
{
    const run = (name) => `node scripts/package-scripts.mjs run ${name}`;
    assert.deepEqual(splitChain([run('check:a'), 'svelte-check --x', run('test:b'), 'cargo test'].join(' && ')), { names: ['check:a', 'test:b'], rest: ['svelte-check --x', 'cargo test'] });
    const names = ['a', 'test:version-restore', 'b', 'c', 'd', 'e'];
    const seen = [];
    let running = 0;
    let most = 0;
    const failed = await runScripts(names, {
        report: ({ name }) => seen.push(name),
        execute: async (command) => {
            most = Math.max(most, running += 1);
            if (command.endsWith('test:version-restore')) assert.equal(running, 1, 'va sola');
            await new Promise((done) => setTimeout(done, command.endsWith(' a') ? 30 : 5));
            running -= 1;
            return { code: / [ad]$/u.test(command) ? 1 : 0, output: '' };
        },
    });
    assert.deepEqual(seen, names, 'cada una sale en el orden de la lista');
    assert.deepEqual(failed.map(({ name }) => name), ['a', 'd'], 'se ven todos los fallos');
    assert.equal(most, 4);
}
console.log(`Suite github verificada: ${all.length} trabajos, ${all.reduce((sum, id) => sum + JOBS[id].steps.length, 0)} pasos y ${Object.keys(TOOLS).length} herramientas con versión y huella fijas.`);
