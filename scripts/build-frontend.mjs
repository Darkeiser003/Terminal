import { spawn } from 'node:child_process';
import { readdir, readFile } from 'node:fs/promises';
import process from 'node:process';
import { packageManager, packageManagerArgs } from './package-manager.mjs';

const controlVar = process.platform === 'win32' ? 'WTERMINAL_SKIP_CHECKS' : 'LTERMINAL_SKIP_CHECKS';
const skipChecks = /^(1|true|yes|si|sí)$/i.test(process.env[controlVar] ?? process.env.LTERMINAL_SKIP_CHECKS ?? '');
const manager = packageManager();
const managerBin = manager === 'pnpm'
    ? (process.platform === 'win32' ? 'pnpm.cmd' : 'pnpm')
    : (process.platform === 'win32' ? 'npm.cmd' : 'npm');

function run(args) {
    return new Promise((resolve, reject) => {
        // Los shims .cmd necesitan cmd.exe; no usamos shell:true y aceptamos
        // tanto npm como pnpm sin depender del terminal que lanzó Tauri.
        const quote = (value) => /[\s"&()^<>|]/.test(value) ? `"${value.replaceAll('"', '\\"')}"` : value;
        const commandArgs = packageManagerArgs(manager, args);
        const child = process.platform === 'win32'
            ? spawn(process.env.ComSpec ?? 'cmd.exe', ['/d', '/s', '/c', [managerBin, ...commandArgs].map(quote).join(' ')], { stdio: 'inherit' })
            : spawn(managerBin, commandArgs, { stdio: 'inherit' });
        child.on('error', reject);
        child.on('exit', (code, signal) => {
            if (code === 0) resolve();
            else reject(new Error(`${managerBin} ${commandArgs.join(' ')} terminó con ${signal ?? `código ${code}`}`));
        });
    });
}

if (skipChecks) {
    console.warn(`Build frontend: svelte-check omitido por ${controlVar}=1.`);
} else {
    await run(['exec', '--', 'svelte-check', '--tsconfig', './tsconfig.json']);
}
await run(['exec', '--', 'vite', 'build']);

// Vite quita los estilos de un componente del que solo se usan sus `{#snippet}`:
// se ve sin colocar y nada avisa. Cada clase de Svelte del código tiene que
// estar en alguna hoja.
const assets = `${process.env.VITE_OUT_DIR || 'dist'}/assets/`;
const names = await readdir(assets);
const textOf = async (kind) => (await Promise.all(names.filter((name) => name.endsWith(kind)).map((name) => readFile(assets + name, 'utf8')))).join('\n');
const [code, sheets] = await Promise.all([textOf('.js'), textOf('.css')]);
const unstyled = [...new Set(code.match(/(?<=class="[^"]*)\bsvelte-[a-z0-9]{5,8}(?=[ "])/gu) ?? [])].filter((name) => !sheets.includes(`.${name}`));
if (unstyled.length) throw new Error(`Componentes sin sus estilos en lo compilado: ${unstyled.join(', ')}`);
