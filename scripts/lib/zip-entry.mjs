// Lee un archivo de dentro de un zip sin descomprimirlo entero (14-12: el
// informe de la versión se publica como un zip con `Informe.html` y
// `Adjuntos/`; la release y la publicación miran en `Informe.html` si quedan
// campos por rellenar). Lee solo el directorio central del final y la entrada
// pedida: el zip del informe pesa cientos de MB. Admite zip64 y las entradas
// guardadas (método 0) o comprimidas con deflate (método 8).

import { closeSync, fstatSync, openSync, readSync } from 'node:fs';
import { inflateRawSync } from 'node:zlib';

function readAt(fd, position, length) {
    const buffer = Buffer.alloc(length);
    let done = 0;
    while (done < length) {
        const read = readSync(fd, buffer, done, length - done, position + done);
        if (read === 0) break;
        done += read;
    }
    return buffer.subarray(0, done);
}

/** Los nombres de las entradas y dónde está cada una. */
function centralDirectory(fd) {
    const size = fstatSync(fd).size;
    const tailLength = Math.min(size, 65_557);
    const tail = readAt(fd, size - tailLength, tailLength);
    const end = tail.lastIndexOf(Buffer.from([0x50, 0x4b, 0x05, 0x06]));
    if (end < 0) throw new Error('no es un zip (no tiene directorio central)');
    let count = tail.readUInt16LE(end + 10);
    let dirSize = tail.readUInt32LE(end + 12);
    let dirOffset = tail.readUInt32LE(end + 16);
    // zip64: el localizador va justo antes del final normal.
    const locator = end - 20;
    if (locator >= 0 && tail.readUInt32LE(locator) === 0x07064b50) {
        const record = readAt(fd, Number(tail.readBigUInt64LE(locator + 8)), 56);
        if (record.readUInt32LE(0) !== 0x06064b50) throw new Error('zip64 dañado');
        count = Number(record.readBigUInt64LE(32));
        dirSize = Number(record.readBigUInt64LE(40));
        dirOffset = Number(record.readBigUInt64LE(48));
    }
    const dir = readAt(fd, dirOffset, dirSize);
    const entries = [];
    let at = 0;
    for (let index = 0; index < count && at + 46 <= dir.length; index += 1) {
        if (dir.readUInt32LE(at) !== 0x02014b50) throw new Error('directorio central dañado');
        const method = dir.readUInt16LE(at + 10);
        let compressed = dir.readUInt32LE(at + 20);
        let uncompressed = dir.readUInt32LE(at + 24);
        const nameLength = dir.readUInt16LE(at + 28);
        const extraLength = dir.readUInt16LE(at + 30);
        const commentLength = dir.readUInt16LE(at + 32);
        let local = dir.readUInt32LE(at + 42);
        const name = dir.subarray(at + 46, at + 46 + nameLength).toString('utf8');
        // Campo extra zip64 (0x0001): solo trae los valores que no cupieron.
        let extra = at + 46 + nameLength;
        const extraEnd = extra + extraLength;
        while (extra + 4 <= extraEnd) {
            const id = dir.readUInt16LE(extra);
            const length = dir.readUInt16LE(extra + 2);
            if (id === 0x0001) {
                let field = extra + 4;
                if (uncompressed === 0xffffffff) { uncompressed = Number(dir.readBigUInt64LE(field)); field += 8; }
                if (compressed === 0xffffffff) { compressed = Number(dir.readBigUInt64LE(field)); field += 8; }
                if (local === 0xffffffff) local = Number(dir.readBigUInt64LE(field));
            }
            extra += 4 + length;
        }
        entries.push({ name, method, compressed, uncompressed, local });
        at = extraEnd + commentLength;
    }
    return entries;
}

/** Un zip pequeño sin comprimir (método 0) con `{ nombre: contenido }`: para
 *  las pruebas, que necesitan un zip de informe sin tar ni zip. */
export function storedZip(files) {
    const crcTable = Array.from({ length: 256 }, (_, n) => {
        let c = n;
        for (let k = 0; k < 8; k += 1) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
        return c >>> 0;
    });
    const crc32 = (data) => {
        let c = 0xffffffff;
        for (const byte of data) c = crcTable[(c ^ byte) & 0xff] ^ (c >>> 8);
        return (c ^ 0xffffffff) >>> 0;
    };
    const locals = [];
    const centrals = [];
    let offset = 0;
    for (const [name, content] of Object.entries(files)) {
        const nameBytes = Buffer.from(name, 'utf8');
        const data = Buffer.from(content);
        const crc = crc32(data);
        const local = Buffer.alloc(30);
        local.writeUInt32LE(0x04034b50, 0);
        local.writeUInt16LE(20, 4);
        local.writeUInt16LE(0x0800, 6);
        local.writeUInt32LE(crc, 14);
        local.writeUInt32LE(data.length, 18);
        local.writeUInt32LE(data.length, 22);
        local.writeUInt16LE(nameBytes.length, 26);
        const central = Buffer.alloc(46);
        central.writeUInt32LE(0x02014b50, 0);
        central.writeUInt16LE(20, 4);
        central.writeUInt16LE(20, 6);
        central.writeUInt16LE(0x0800, 8);
        central.writeUInt32LE(crc, 16);
        central.writeUInt32LE(data.length, 20);
        central.writeUInt32LE(data.length, 24);
        central.writeUInt16LE(nameBytes.length, 28);
        central.writeUInt32LE(offset, 42);
        locals.push(local, nameBytes, data);
        centrals.push(central, nameBytes);
        offset += 30 + nameBytes.length + data.length;
    }
    const dir = Buffer.concat(centrals);
    const end = Buffer.alloc(22);
    end.writeUInt32LE(0x06054b50, 0);
    end.writeUInt16LE(Object.keys(files).length, 8);
    end.writeUInt16LE(Object.keys(files).length, 10);
    end.writeUInt32LE(dir.length, 12);
    end.writeUInt32LE(offset, 16);
    return Buffer.concat([...locals, dir, end]);
}

/** Los nombres de lo que hay dentro del zip. */
export function zipEntries(path) {
    const fd = openSync(path, 'r');
    try {
        return centralDirectory(fd).map((entry) => entry.name);
    } finally {
        closeSync(fd);
    }
}

/** El contenido de `name` dentro del zip, o null si no está. */
export function readZipEntry(path, name) {
    const fd = openSync(path, 'r');
    try {
        const entry = centralDirectory(fd).find((item) => item.name.replace(/^\.\//u, '') === name);
        if (!entry) return null;
        const header = readAt(fd, entry.local, 30);
        if (header.readUInt32LE(0) !== 0x04034b50) throw new Error(`cabecera local dañada en ${name}`);
        const start = entry.local + 30 + header.readUInt16LE(26) + header.readUInt16LE(28);
        const data = readAt(fd, start, entry.compressed);
        if (entry.method === 0) return data;
        if (entry.method === 8) return inflateRawSync(data);
        throw new Error(`${name} está comprimido con un método que no se lee (${entry.method})`);
    } finally {
        closeSync(fd);
    }
}
