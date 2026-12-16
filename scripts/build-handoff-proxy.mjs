#!/usr/bin/env node
// Compila el proxy COM del traspaso de consolas (WTerminalHandoffProxy.dll),
// lo que necesita WTerminal para ser la terminal predeterminada de Windows
// (`src-tauri/src/platform/default_terminal.rs`). Las interfaces están en
// `src-tauri/handoff/handoff.idl` (las de microsoft/terminal, MIT): MIDL genera
// el código del proxy y MSVC lo enlaza con `proxy.def`.
//
// Deja `src-tauri/vendor/handoff/WTerminalHandoffProxy.dll` y una huella de lo
// que lo generó: si no cambió nada, no se recompila. `build.rs` lo copia junto
// al ejecutable, el instalador lo lleva (hooks.nsh) y el portable de un solo
// archivo, dentro.
//
// Fuera de Windows no hay MIDL ni MSVC (y MinGW no tiene los tipos NDR64 que
// genera MIDL): termina bien sin hacer nada y la opción sale «no disponible»
// en esa build.

import { createHash } from 'node:crypto';
import { execFileSync, spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync, copyFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const sources = resolve(root, 'src-tauri', 'handoff');
const output = resolve(root, 'src-tauri', 'vendor', 'handoff');
export const PROXY_DLL = 'WTerminalHandoffProxy.dll';
/** El CLSID del proxy: el mismo que `default_terminal::PROXY_CLSID`. */
export const PROXY_CLSID = 'A0492297-23F5-48F3-B042-6575BECF34E2';

/** `{0x…,0x…,0x…,{0x…×8}}` para PROXY_CLSID_IS. */
export function clsidInitializer(clsid) {
    const hex = clsid.replace(/[{}-]/g, '');
    if (!/^[0-9a-fA-F]{32}$/.test(hex)) throw new Error(`CLSID no válido: ${clsid}`);
    const bytes = hex.slice(16).match(/../g).map((b) => `0x${b.toUpperCase()}`);
    return `{0x${hex.slice(0, 8).toUpperCase()},0x${hex.slice(8, 12).toUpperCase()},0x${hex.slice(12, 16).toUpperCase()},{${bytes.join(',')}}}`;
}

function fingerprint() {
    const hash = createHash('sha256');
    for (const name of ['handoff.idl', 'proxy.def']) hash.update(readFileSync(join(sources, name)));
    hash.update(PROXY_CLSID);
    return hash.digest('hex');
}

function vcvars() {
    const programFiles = process.env['ProgramFiles(x86)'] ?? 'C:\\Program Files (x86)';
    const vswhere = join(programFiles, 'Microsoft Visual Studio', 'Installer', 'vswhere.exe');
    if (existsSync(vswhere)) {
        const path = execFileSync(vswhere, ['-latest', '-products', '*', '-requires', 'Microsoft.VisualStudio.Component.VC.Tools.x86.x64', '-property', 'installationPath'], { encoding: 'utf8' }).trim().split(/\r?\n/)[0];
        const bat = path && join(path, 'VC', 'Auxiliary', 'Build', 'vcvars64.bat');
        if (bat && existsSync(bat)) return bat;
    }
    throw new Error('No se encuentra Visual Studio Build Tools (vcvars64.bat): hacen falta MSVC y el Windows SDK (MIDL).');
}

function main() {
    if (process.platform !== 'win32') {
        console.log(`${PROXY_DLL}: fuera de Windows no se compila (sin MIDL); la terminal predeterminada no estará disponible en esta build.`);
        return 0;
    }
    const target = join(output, PROXY_DLL);
    const stamp = join(output, '.handoff-proxy.json');
    const print = fingerprint();
    const force = process.argv.includes('--force');
    if (!force && existsSync(target) && existsSync(stamp)) {
        try {
            if (JSON.parse(readFileSync(stamp, 'utf8')).fingerprint === print) {
                console.log(`${PROXY_DLL} al día.`);
                return 0;
            }
        } catch { /* se recompila */ }
    }
    const work = join(tmpdir(), `wterminal-handoff-proxy-${process.pid}`);
    rmSync(work, { recursive: true, force: true });
    mkdirSync(work, { recursive: true });
    try {
        copyFileSync(join(sources, 'handoff.idl'), join(work, 'handoff.idl'));
        const def = join(sources, 'proxy.def');
        const script = [
            `call "${vcvars()}" >nul`,
            `cd /d "${work}"`,
            'midl /nologo /env x64 /target NT100 /h handoff.h /iid handoff_i.c /proxy handoff_p.c /dlldata dlldata.c handoff.idl',
            `cl /nologo /c /O2 /W3 /MT /DREGISTER_PROXY_DLL /DWIN32 /D_WIN32_WINNT=0x0A00 "/DPROXY_CLSID_IS=${clsidInitializer(PROXY_CLSID)}" handoff_i.c handoff_p.c dlldata.c`,
            `link /nologo /DLL "/DEF:${def}" "/OUT:${PROXY_DLL}" handoff_i.obj handoff_p.obj dlldata.obj rpcrt4.lib ole32.lib oleaut32.lib uuid.lib`,
        ].join(' && ');
        const batch = join(work, 'build.cmd');
        writeFileSync(batch, `@echo off\r\n${script}\r\nexit /b %errorlevel%\r\n`);
        const run = spawnSync('cmd.exe', ['/d', '/c', batch], { encoding: 'utf8' });
        if (run.status !== 0) {
            process.stderr.write(run.stdout ?? '');
            process.stderr.write(run.stderr ?? '');
            throw new Error(`No se pudo compilar ${PROXY_DLL} (código ${run.status}).`);
        }
        mkdirSync(output, { recursive: true });
        copyFileSync(join(work, PROXY_DLL), target);
        writeFileSync(stamp, `${JSON.stringify({ fingerprint: print, clsid: PROXY_CLSID }, null, 2)}\n`);
        console.log(`${PROXY_DLL} compilado en ${target}`);
        return 0;
    } finally {
        rmSync(work, { recursive: true, force: true });
    }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
    try {
        process.exitCode = main();
    } catch (error) {
        console.error(error.message);
        process.exitCode = 1;
    }
}
