#!/usr/bin/env node
// Prueba de tests/e2e/footer-paint.mjs con PNG hechos aquí: que lea las
// filas de la raya magenta con los cinco filtros de PNG y que distinga el pie
// en su sitio, pintado en otro sitio o sin pintar.
import assert from 'node:assert/strict';
import { crc32, deflateSync } from 'node:zlib';
import { decodePng, footerPaintProblem, markedRows } from '../tests/e2e/footer-paint.mjs';

function chunk(type, body) {
    const length = Buffer.alloc(4);
    length.writeUInt32BE(body.length);
    const typed = Buffer.concat([Buffer.from(type, 'latin1'), body]);
    const crc = Buffer.alloc(4);
    crc.writeUInt32BE(crc32(typed) >>> 0);
    return Buffer.concat([length, typed, crc]);
}

/** RGBA `width`×`height`, gris oscuro con la raya magenta en `markRows`,
 *  cada fila con su filtro (0 a 4, en turno). */
function png(width, height, markRows) {
    const channels = 4;
    const stride = width * channels;
    const plain = Buffer.alloc(height * stride);
    for (let y = 0; y < height; y += 1) {
        for (let x = 0; x < width; x += 1) {
            const at = y * stride + x * channels;
            const mark = markRows.includes(y) && x >= 10 && x < width - 10;
            plain[at] = mark ? 255 : 30 + (x % 7);
            plain[at + 1] = mark ? 0 : 30 + (y % 5);
            plain[at + 2] = mark ? 255 : 34;
            plain[at + 3] = 255;
        }
    }
    const raw = Buffer.alloc(height * (stride + 1));
    for (let y = 0; y < height; y += 1) {
        const filter = y % 5;
        raw[y * (stride + 1)] = filter;
        for (let x = 0; x < stride; x += 1) {
            const value = plain[y * stride + x];
            const left = x >= channels ? plain[y * stride + x - channels] : 0;
            const up = y > 0 ? plain[(y - 1) * stride + x] : 0;
            const upLeft = y > 0 && x >= channels ? plain[(y - 1) * stride + x - channels] : 0;
            let predicted = 0;
            if (filter === 1) predicted = left;
            else if (filter === 2) predicted = up;
            else if (filter === 3) predicted = (left + up) >> 1;
            else if (filter === 4) {
                const estimate = left + up - upLeft;
                const a = Math.abs(estimate - left);
                const b = Math.abs(estimate - up);
                const c = Math.abs(estimate - upLeft);
                predicted = a <= b && a <= c ? left : (b <= c ? up : upLeft);
            }
            raw[y * (stride + 1) + 1 + x] = (value - predicted) & 0xff;
        }
    }
    const header = Buffer.alloc(13);
    header.writeUInt32BE(width, 0);
    header.writeUInt32BE(height, 4);
    header[8] = 8;
    header[9] = 6;
    return Buffer.concat([
        Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
        chunk('IHDR', header),
        chunk('IDAT', deflateSync(raw)),
        chunk('IEND', Buffer.alloc(0)),
    ]);
}

const image = decodePng(png(120, 90, [70, 71, 72]));
assert.equal(image.width, 120);
assert.equal(image.height, 90);
assert.deepEqual(markedRows(image, { minPixels: 60 }), [70, 71, 72], 'las filas de la raya, con los cinco filtros');

// El pie donde lo pone el DOM: nada que decir.
assert.equal(footerPaintProblem([70, 71, 72], { expectedTop: 70 }), null);
// Con escala 2 (125 %, 200 %…) el DOM habla en píxeles CSS.
assert.equal(footerPaintProblem([140, 141, 142, 143], { expectedTop: 70, dpr: 2 }), null);
// La captura del 07-12: el pie a media pantalla y el DOM abajo del todo.
assert.match(footerPaintProblem([30, 31, 32], { expectedTop: 70 }), /se ve en y=30 px y el DOM lo pone en y=70 px/u);
// Dos pies: el de su sitio y otro sin borrar más arriba.
assert.match(footerPaintProblem([30, 31, 70, 71], { expectedTop: 70 }), /se ve en y=30/u);
// En su sitio según el DOM, pero sin pintar.
assert.match(footerPaintProblem([], { expectedTop: 70 }), /no se ve en la captura/u);
// Fuera de la vista según el DOM: que no se vea es lo correcto.
assert.equal(footerPaintProblem([], { expectedTop: 70, visible: false }), null);
assert.throws(() => decodePng(Buffer.from('no es un png')), /No es un PNG/u);

process.stdout.write('Pie de Ajustes en la captura: lectura de PNG y comparación con el DOM verificadas.\n');
