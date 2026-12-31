import * as nodeModule from 'node:module';
import assert from 'node:assert/strict';

/** Cuántas comprobaciones ha pasado un script, para el total del informe
 *  (`parseCheckLog`). Cuenta como una lo que puede fallar por separado: un
 *  enlace, un diagrama, un programa de WinGet o un `assert`. */
export const reportChecks = (count) => console.log(`Comprobaciones: ${count}`);

/** Lo que `package-scripts.mjs` pone en `NODE_OPTIONS` para que los scripts que
 *  prueban con `assert` digan su cuenta sin tener que llevarla. */
export const COUNT_OPTION = `--import=${import.meta.url}`;

/** Envuelve `assert`: cada uno que se ejecuta cuenta una vez, aunque esté en un
 *  bucle; la misma función de ayuda llamada desde dos sitios son dos. */
export function countingAssert(real = assert) {
    const seen = new Set();
    const wrapped = new Map();
    const note = () => {
        const limit = Error.stackTraceLimit;
        Error.stackTraceLimit = 15;
        const stack = new Error().stack.split('\n').slice(1).filter((line) => line.includes('file:') && !line.includes(import.meta.url));
        Error.stackTraceLimit = limit;
        seen.add(stack.join('\n'));
    };
    const counted = (check) => (...args) => {
        note();
        return check(...args);
    };
    const proxy = new Proxy(real, {
        apply: (target, _self, args) => counted(target)(...args),
        get: (target, name) => {
            const value = target[name];
            if (typeof value !== 'function' || !/^[a-z]/u.test(String(name))) return value;
            if (!wrapped.has(name)) wrapped.set(name, counted(value));
            return wrapped.get(name);
        },
    });
    return { assert: proxy, count: () => seen.size };
}

// Solo en el script que se pasa, no en npm ni en los programas que este abra:
// su salida la leen las propias pruebas.
if (process.env.NODE_OPTIONS?.includes(COUNT_OPTION) && /[\\/]scripts[\\/](?:test|verify)-[\w-]+\.mjs$/u.test(process.argv[1] ?? '')) {
    process.env.NODE_OPTIONS = process.env.NODE_OPTIONS.replace(COUNT_OPTION, '').trim();
    if (!process.env.NODE_OPTIONS) delete process.env.NODE_OPTIONS;
    // Node 22.12 a 22.14 no lo traen: allí cada script cuenta como una.
    if (nodeModule.registerHooks) {
        const counter = countingAssert();
        globalThis[Symbol.for('wterminal.assert')] = counter.assert;
        nodeModule.registerHooks({
            resolve: (specifier, context, next) => specifier === 'node:assert/strict'
                ? { url: 'wterminal:assert', format: 'module', shortCircuit: true }
                : next(specifier, context),
            load: (url, context, next) => url === 'wterminal:assert'
                ? { format: 'module', shortCircuit: true, source: "export default globalThis[Symbol.for('wterminal.assert')];" }
                : next(url, context),
        });
        process.on('exit', (code) => {
            if (!code && counter.count()) reportChecks(counter.count());
        });
    }
}
