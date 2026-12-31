import { createServer } from 'node:net';

/**
 * Si `fetch` acepta hablar con ese puerto. Tiene una lista fija de puertos que
 * rechaza sin intentar conectar («bad port»: 1719, 2049, 6000…), y no se puede
 * consultar: se le pregunta. Que no haya nadie escuchando da igual.
 */
export async function fetchAllowsPort(port) {
    try {
        await fetch(`http://127.0.0.1:${port}/`, { signal: AbortSignal.timeout(2_000) });
        return true;
    } catch (error) {
        return error?.cause?.message !== 'bad port';
    }
}

function reservePort() {
    return new Promise((resolvePort, reject) => {
        const server = createServer();
        server.once('error', reject);
        server.listen({ host: '127.0.0.1', port: 0 }, () => {
            const address = server.address();
            const port = typeof address === 'object' && address ? address.port : null;
            server.close((error) => error ? reject(error) : port ? resolvePort(port) : reject(new Error('No se pudo reservar un puerto E2E')));
        });
    });
}

/**
 * Un puerto libre al que `fetch` se puede conectar. Windows reparte desde el
 * 1024 donde el usuario ha ampliado su intervalo, y ahí están los que rechaza:
 * tauri-driver respondía en el 1719 y la prueba esperaba 45 s para nada.
 */
export async function findFreePort({ reserve = reservePort, attempts = 20 } = {}) {
    for (let attempt = 0; attempt < attempts; attempt += 1) {
        const port = await reserve();
        if (await fetchAllowsPort(port)) return port;
    }
    throw new Error(`Ninguno de los ${attempts} puertos libres sirve para fetch`);
}
