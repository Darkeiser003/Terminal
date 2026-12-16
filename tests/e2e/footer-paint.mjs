// Dónde pinta de verdad la WebView el pie de Ajustes (07-12). En el equipo de
// Romen, la barra «Cambios guardados automáticamente / Restablecer» se quedó a
// media pantalla, encima de «Modo de permisos», tras abrir desplegables de
// Programas y moverse arriba y abajo. Si el DOM la coloca bien y aun así se ve
// en otro sitio, es la composición de la WebView, y eso solo se ve en los
// píxeles: el E2E le pone al pie una raya magenta arriba y aquí se busca en la
// captura.
import { inflateSync } from 'node:zlib';

/** PNG de 8 bits por canal (RGB o RGBA, sin entrelazar), el que devuelve
 *  WebDriver. Los CRC no se comprueban: la imagen viene del propio driver. */
export function decodePng(buffer) {
    const bytes = Buffer.from(buffer);
    const signature = [137, 80, 78, 71, 13, 10, 26, 10];
    if (!signature.every((value, index) => bytes[index] === value)) throw new Error('No es un PNG.');
    let offset = 8;
    let width = 0;
    let height = 0;
    let channels = 0;
    const data = [];
    while (offset + 8 <= bytes.length) {
        const length = bytes.readUInt32BE(offset);
        const type = bytes.toString('latin1', offset + 4, offset + 8);
        const body = bytes.subarray(offset + 8, offset + 8 + length);
        if (type === 'IHDR') {
            width = body.readUInt32BE(0);
            height = body.readUInt32BE(4);
            const depth = body[8];
            const color = body[9];
            const interlace = body[12];
            if (depth !== 8 || interlace !== 0 || ![2, 6].includes(color)) {
                throw new Error(`PNG no admitido (profundidad ${depth}, color ${color}, entrelazado ${interlace}).`);
            }
            channels = color === 6 ? 4 : 3;
        } else if (type === 'IDAT') {
            data.push(body);
        } else if (type === 'IEND') {
            break;
        }
        offset += 12 + length;
    }
    if (!width || !height) throw new Error('PNG sin cabecera.');
    const raw = inflateSync(Buffer.concat(data));
    const stride = width * channels;
    const pixels = new Uint8Array(height * stride);
    for (let y = 0; y < height; y += 1) {
        const filter = raw[y * (stride + 1)];
        const source = y * (stride + 1) + 1;
        const row = y * stride;
        for (let x = 0; x < stride; x += 1) {
            const value = raw[source + x];
            const left = x >= channels ? pixels[row + x - channels] : 0;
            const up = y > 0 ? pixels[row - stride + x] : 0;
            const upLeft = y > 0 && x >= channels ? pixels[row - stride + x - channels] : 0;
            let predicted = 0;
            if (filter === 1) predicted = left;
            else if (filter === 2) predicted = up;
            else if (filter === 3) predicted = (left + up) >> 1;
            else if (filter === 4) {
                const estimate = left + up - upLeft;
                const toLeft = Math.abs(estimate - left);
                const toUp = Math.abs(estimate - up);
                const toUpLeft = Math.abs(estimate - upLeft);
                predicted = toLeft <= toUp && toLeft <= toUpLeft ? left : (toUp <= toUpLeft ? up : upLeft);
            } else if (filter !== 0) {
                throw new Error(`Filtro PNG desconocido: ${filter}.`);
            }
            pixels[row + x] = (value + predicted) & 0xff;
        }
    }
    return { width, height, channels, pixels };
}

/** Magenta puro (el de la raya del E2E), con margen para el suavizado. */
export function isMark(r, g, b) {
    return r >= 220 && g <= 60 && b >= 220;
}

/** Filas de la imagen donde al menos `minPixels` píxeles entre `x0` y `x1`
 *  son la marca. */
export function markedRows(png, { x0 = 0, x1 = png.width, minPixels = 40 } = {}) {
    const rows = [];
    const from = Math.max(0, Math.floor(x0));
    const to = Math.min(png.width, Math.ceil(x1));
    for (let y = 0; y < png.height; y += 1) {
        let count = 0;
        const row = y * png.width * png.channels;
        for (let x = from; x < to; x += 1) {
            const at = row + x * png.channels;
            if (isMark(png.pixels[at], png.pixels[at + 1], png.pixels[at + 2])) count += 1;
        }
        if (count >= minPixels) rows.push(y);
    }
    return rows;
}

/** Compara dónde se ve la raya con dónde la pone el DOM (`expectedTop`, en
 *  píxeles CSS). `null` si cuadra; si no, qué pasa. `visible` dice si el DOM
 *  deja el borde superior del pie dentro de la zona que se ve del scroll. */
export function footerPaintProblem(rows, { expectedTop, dpr = 1, visible = true, tolerance = 4 }) {
    const top = Math.round(expectedTop * dpr);
    const near = rows.filter((row) => Math.abs(row - top) <= tolerance * dpr + 3 * dpr);
    const away = rows.filter((row) => !near.includes(row));
    if (away.length > 0) {
        const where = Math.round(away[0] / dpr);
        return `el pie se ve en y=${where} px y el DOM lo pone en y=${Math.round(expectedTop)} px`;
    }
    if (visible && near.length === 0) {
        return `el DOM pone el pie en y=${Math.round(expectedTop)} px pero no se ve en la captura`;
    }
    return null;
}
