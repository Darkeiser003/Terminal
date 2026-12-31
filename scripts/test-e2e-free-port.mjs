#!/usr/bin/env node

import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { fetchAllowsPort, findFreePort } from '../tests/e2e/free-port.mjs';

// Puertos que fetch rechaza siempre, haya o no alguien escuchando.
for (const port of [1719, 1720, 2049, 6000, 10080]) {
    assert.equal(await fetchAllowsPort(port), false, `fetch debería rechazar el ${port}`);
}

// Los que Windows ofrece primero no sirven: se sigue hasta uno que sí.
const offered = [1719, 6000, 1721];
const asked = [];
const chosen = await findFreePort({ reserve: async () => { asked.push(offered[asked.length]); return asked.at(-1); } });
assert.equal(chosen, 1721);
assert.deepEqual(asked, offered);

// Si no hay ninguno, lo dice; no se queda dando vueltas.
await assert.rejects(findFreePort({ reserve: async () => 1719, attempts: 3 }), /Ninguno de los 3/u);

// De verdad: el puerto está libre y se puede hablar con él.
const port = await findFreePort();
const server = createServer((_, response) => response.end('ok'));
await new Promise((ready, reject) => { server.once('error', reject); server.listen(port, '127.0.0.1', ready); });
try {
    assert.equal(await (await fetch(`http://127.0.0.1:${port}/`)).text(), 'ok');
} finally {
    server.close();
}

process.stdout.write('Puerto libre para el E2E OK: rechazados por fetch, reintento, límite y conexión real.\n');
