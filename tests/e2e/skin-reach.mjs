// Lo que el editor de temas ofrece, contra la ventana de verdad: cada pieza que
// se ve, con cada opción suya, tiene que cambiar algo que se vea. La vista previa
// es otra copia de la ventana: que allí se vea no dice nada de la de verdad.

/** Va entera dentro de la página (`execute/sync`): sin nada de fuera. */
export async function measureParts(parts, layout = {}) {
    const { show, keys, selector } = window.__wtE2eSkin;
    const still = document.createElement('style');
    still.textContent = '*, *::before, *::after { transition: none !important; animation: none !important; }';
    document.head.append(still);
    const ACTIVE = ".active, .on, [aria-selected='true']";
    const seen = (node) => !node.closest(':disabled') && node.getClientRects().length > 0 && getComputedStyle(node).visibility !== 'hidden' && !node.closest('[data-skin-preview], [data-protected]');
    const find = (part) => [...document.querySelectorAll(selector(part))].filter(seen);
    const canvas = document.createElement('canvas').getContext('2d', { willReadFrequently: true });
    const paint = (color) => { canvas.clearRect(0, 0, 1, 1); canvas.fillStyle = color; canvas.fillRect(0, 0, 1, 1); return [...canvas.getImageData(0, 0, 1, 1).data]; };
    const nameOf = (node) => node.dataset?.testid || `${node.tagName.toLowerCase()}${typeof node.className === 'string' && node.className ? `.${node.className.replace(/ ?svelte-\w+/gu, '').trim().replaceAll(' ', '.')}` : ''}`;
    const WRITES = 'input:not([type=checkbox], [type=radio], [type=color], [type=range]), textarea, select';
    // Un símbolo suelto (×, ›, ✓) no es texto: es un dibujo.
    const written = (node) => [...node.childNodes].filter((child) => child.nodeType === 3 && child.data.trim()).map((child) => child.data.trim()).join('');
    const texts = (root) => [root, ...root.querySelectorAll('*')].filter((node) => seen(node) && !node.closest('option, svg, style, .xterm, kbd')
        && (node.matches(WRITES) || written(node).length > 1 || /[\p{L}\p{N}]/u.test(written(node))));
    const SIGNS = new Set(['--accent', '--danger', '--warning', '--success', '--favorite', '--online'].map((name) => { still.style.color = `var(${name})`; return getComputedStyle(still).color; }));
    const RED = '#ff0000', BLUE = '#0000ff';
    // [con qué se compara, lo que se pone]: lo que solo se nota con otra cosa
    // (una esquina sin fondo ni borde) la lleva en los dos lados.
    const box = { background: '#303030' }, edge = { borderWidth: 3, borderStyle: 'solid' }, face = { content: 'both', icon: 'star' };
    const control = keys(parts[0], layout).includes('content');
    const room = { ...(control ? { ...face, label: 'A' } : {}), ...(keys(parts[0], layout).includes('width') && !['toolbar', 'tabs'].includes(parts[0]) ? { width: 220 } : {}) };
    const CASES = {
        background: [{ background: BLUE }, { background: RED }], gradient: [{ background: BLUE }, { background: BLUE, gradient: RED }],
        color: [{ color: BLUE }, { color: RED }], borderColor: [{ ...edge, borderColor: BLUE }, { ...edge, borderColor: RED }],
        activeColor: [{ activeColor: BLUE }, { activeColor: RED }], activeBackground: [{ activeBackground: BLUE }, { activeBackground: RED }],
        activeBorderColor: [{ ...edge, activeBorderColor: BLUE }, { ...edge, activeBorderColor: RED }],
        shadow: [{}, { shadow: 20 }], shadowColor: [{ shadow: 20, shadowColor: BLUE }, { shadow: 20, shadowColor: RED }],
        opacity: [{}, { opacity: 60 }], radius: [{ ...box, radius: 0 }, { ...box, radius: 9 }], borderWidth: [{ borderWidth: 0 }, { borderWidth: 4 }],
        borderStyle: [edge, { ...edge, borderStyle: 'dashed' }], hidden: [{}, { hidden: true }],
        font: [{ font: 'Consolas' }, { font: 'Georgia' }], fontSize: [{ fontSize: 10 }, { fontSize: 17 }], bold: [{ bold: false }, { bold: true }],
        italic: [{ italic: false }, { italic: true }], uppercase: [{ uppercase: false }, { uppercase: true }], letterSpacing: [{ letterSpacing: 0 }, { letterSpacing: 3 }],
        textAlign: [{ ...room, textAlign: 'left' }, { ...room, textAlign: 'right' }], content: [{ content: 'icon', icon: 'star' }, { content: 'text', icon: 'star' }], label: [{ content: 'both' }, { content: 'both', label: 'Otro nombre' }],
        icon: [{ content: 'both', icon: 'star' }, { content: 'both', icon: 'heart' }], iconSize: [{ ...face, iconSize: 12 }, { ...face, iconSize: 24 }],
        iconSide: [{ ...face, iconSide: 'left' }, { ...face, iconSide: 'right' }], iconColor: [{ ...face, iconColor: BLUE }, { ...face, iconColor: RED }],
        size: [{ size: 30 }, { size: 52 }], width: [{ width: 60 }, { width: 130 }], thickness: [{ thickness: 2 }, { thickness: 9 }],
        gap: control ? [{ ...face, gap: 0 }, { ...face, gap: 20 }] : [{ gap: 0 }, { gap: 20 }],
        ...Object.fromEntries(['TopLeft', 'TopRight', 'BottomLeft', 'BottomRight'].map((corner) => [`radius${corner}`, [{ ...box, radius: 0 }, { ...box, radius: 0, [`radius${corner}`]: 9 }]])),
        ...Object.fromEntries(['Top', 'Bottom', 'Left', 'Right'].map((side) => [`border${side}`, [{ borderWidth: 0 }, { borderWidth: 0, [`border${side}`]: 4 }]])),
        ...Object.fromEntries(['marginLeft', 'marginRight', 'marginTop', 'marginBottom', 'paddingX', 'paddingY'].map((key) => [key, [{ [key]: 0 }, { [key]: 14 }]])),
    };
    // La letra de un botón solo se ve si enseña su texto.
    if (control) for (const key of ['color', 'activeColor', 'font', 'fontSize', 'bold', 'italic', 'uppercase', 'letterSpacing']) CASES[key] = CASES[key].map((style) => ({ ...face, ...style }));
    const TEXT = {
        color: ['color', RED], activeColor: ['color', RED], font: ['fontFamily', 'Georgia'], fontSize: ['fontSize'], bold: ['fontWeight', '700'],
        italic: ['fontStyle', 'italic'], uppercase: ['textTransform', 'uppercase'], letterSpacing: ['letterSpacing', '3px'],
    };
    const OWN = { shadow: 'boxShadow', shadowColor: 'boxShadow', opacity: 'opacity', borderColor: 'borderTopColor', activeBorderColor: 'borderTopColor', borderStyle: 'borderTopStyle', radius: 'borderTopLeftRadius',
        borderWidth: 'borderTopWidth', borderTop: 'borderTopWidth', borderBottom: 'borderBottomWidth', borderLeft: 'borderLeftWidth', borderRight: 'borderRightWidth',
        // Un margen empuja aunque ahora no haya nada al lado que mover.
        marginLeft: 'marginLeft', marginRight: 'marginRight', marginTop: 'marginTop', marginBottom: 'marginBottom',
        radiusTopLeft: 'borderTopLeftRadius', radiusTopRight: 'borderTopRightRadius', radiusBottomLeft: 'borderBottomLeftRadius', radiusBottomRight: 'borderBottomRightRadius' };
    const FILL = { background: 1, gradient: 1, activeBackground: 1 };
    // Un margen no mueve la pieza: mueve lo de al lado.
    const rects = (node) => [node, ...[...node.querySelectorAll('*')].slice(0, 120), ...(node.parentElement?.children ?? []), ...(node.parentElement?.parentElement?.children ?? [])]
        .flatMap((each) => { const { left, top, width, height } = each.getBoundingClientRect(); return [left, top, width, height].map(Math.round); }).join();
    // Alinear no mueve la caja: mueve lo escrito.
    const lines = (node) => texts(node).slice(0, 60).flatMap((each) => { const range = document.createRange(); range.selectNodeContents(each); const { left, top } = range.getBoundingClientRect(); return [Math.round(left), Math.round(top), each.matches(WRITES) ? getComputedStyle(each).textAlign : '']; }).join();
    const ground = (node) => { const { backgroundColor, backgroundImage } = getComputedStyle(node); return `${backgroundColor} ${backgroundImage}`; };
    // De quién es el fondo que se ve en cada punto de la pieza.
    const backs = (node) => {
        const frame = node.getBoundingClientRect(); const found = [];
        for (let x = 0; x < 9; x += 1) for (let y = 0; y < 9; y += 1) {
            const hit = document.elementFromPoint(frame.left + frame.width * (x + 0.5) / 9, frame.top + frame.height * (y + 0.5) / 9);
            if (!hit || !node.contains(hit)) continue;
            let at = hit;
            while (at !== node && paint(getComputedStyle(at).backgroundColor)[3] < 128 && getComputedStyle(at).backgroundImage === 'none') at = at.parentElement;
            found.push(at);
        }
        return found;
    };
    const every = window.__wtE2eSkin.parts();
    const result = {};
    for (const part of parts) {
        const at = async (style) => { await show({ [part]: style }, layout); };
        await at({});
        if (!find(part).length) continue;
        // Lo que está en otra pieza de dentro se cambia allí, no aquí.
        const roots = find(part);
        const others = new Set(every.filter((other) => other !== part && other !== 'scrollbar').flatMap((other) => [...document.querySelectorAll(selector(other))]));
        const limits = new Set(roots);
        const mine = (node) => { for (let at = node; at && !limits.has(at); at = at.parentElement) if (others.has(at)) return false; return true; };
        const offered = keys(part, layout);
        const pressable = ['hoverColor', 'activeColor'].some((key) => offered.includes(key));
        const missing = {}; const skipped = []; const passed = [];
        let tried = 0;
        for (const key of offered) {
            if (key.startsWith('hover') || part === 'scrollbar') continue;
            const [from, to] = CASES[key];
            await at(from);
            // Los colores de reposo no pisan los de lo que está abierto.
            const active = key.startsWith('active');
            const nodes = find(part).filter((node) => !pressable || !(active || ['color', 'background', 'gradient', 'borderColor'].includes(key)) || node.matches(ACTIVE) === active).slice(0, 4);
            if (!nodes.length) { skipped.push(key); continue; }
            const inside = nodes.flatMap(texts).slice(0, 150);
            // Un título ya va en negrita, y lo que está abierto tiene su color.
            const titled = (each) => (['bold', 'letterSpacing'].includes(key) && each.closest('h1, h2, h3, strong, .env-group-title, .palette-group, .panel-title')) || (key === 'font' && each.closest('code'))
                // Lo que ya destaca y lo secundario a su lado; y un color que dice algo (aviso, error, acento).
                || (key === 'bold' && [each, each.parentElement].some((node) => Number(getComputedStyle(node).fontWeight) >= 500)) || (key === 'color' && SIGNS.has(getComputedStyle(each).color));
            const own = inside.filter((each) => mine(each) && !titled(each) && !(key === 'color' && !each.matches(selector(part)) && each.closest(`${ACTIVE}, .open, .selected`)));
            const letters = own.length ? own : inside.filter((each) => !titled(each));
            const [property, wanted] = TEXT[key] ?? [];
            const old = letters.map((each) => getComputedStyle(each)[property]);
            const before = nodes.map((node) => (OWN[key] ? getComputedStyle(node)[OWN[key]] : FILL[key] ? ground(node) : key === 'textAlign' ? lines(node) : rects(node) + (key.startsWith('padding') ? lines(node) : '')));
            const inner = nodes.map((node) => node.innerHTML);
            const icons = nodes.map((node) => { const icon = node.querySelector('.face-icon'); return icon && getComputedStyle(icon).color; });
            await at(to);
            tried += 1;
            if (property) {
                const stuck = letters.filter((each, index) => {
                    const now = getComputedStyle(each)[property];
                    if (!each.isConnected) return false;
                    // Lo atenuado mezcla el color de la pieza: basta con que cambie.
                    return property === 'color' || key === 'fontSize' ? now === old[index] : !now.includes(wanted);
                });
                // Sin letra suya vale con que cambie la de lo que tiene dentro.
                if (!letters.length || (own.length ? stuck.length : stuck.length === letters.length)) missing[key] = { of: letters.length, stuck: [...new Set(stuck.map(nameOf))], ...(letters.length ? {} : { nothing: ['sin texto'] }) };
            } else if (FILL[key]) {
                const all = nodes.flatMap((node) => backs(node).map((each) => (each === node || !mine(each) || each.matches('button, input, select, textarea, label, label *') ? '' : nameOf(each))));
                // Los botones y campos de dentro llevan su propio fondo.
                const covered = all.filter(Boolean);
                const still = nodes.filter((node, index) => ground(node) === before[index]);
                if (still.length) missing[key] = { of: nodes.length, stuck: [...new Set(still.map(nameOf))] };
                // Un dibujo suelto encima no tapa la pieza.
                if (covered.length > all.length * 0.12) missing[key] = { of: all.length, covered: covered.length, stuck: [...new Set(covered)] };
            } else {
                const changed = nodes.map((node, index) => {
                    if (key === 'hidden') return !seen(node);
                    if (!node.isConnected) return true;
                    if (OWN[key]) return getComputedStyle(node)[OWN[key]] !== before[index];
                    // Dentro de un campo no hay nada que medir.
                    if (key.startsWith('padding') && node.matches(WRITES)) return parseFloat(getComputedStyle(node)[key === 'paddingX' ? 'paddingLeft' : 'paddingTop']) === 14;
                    if (key === 'iconColor') { const icon = node.querySelector('.face-icon'); return icon && getComputedStyle(icon).color !== icons[index]; }
                    if (key === 'icon' || key === 'label') return node.innerHTML !== inner[index];
                    return (key === 'textAlign' ? lines(node) : rects(node) + (key.startsWith('padding') ? lines(node) : '')) !== before[index];
                });
                if (!changed.some(Boolean)) missing[key] = { nothing: nodes.map(nameOf) };
            }
            if (!missing[key]) passed.push(key);
        }
        result[part] = { tried, missing, skipped, passed };
    }
    still.remove();
    return result;
}

/** Para «con el ratón encima», que solo se ve con el ratón encima: dónde ponerlo. */
export async function hoverTarget(part) {
    const { show, selector } = window.__wtE2eSkin;
    await show({ [part]: { borderWidth: 2, hoverColor: '#ff0000', hoverBackground: '#00ff00', hoverBorderColor: '#0000ff' } });
    for (const node of document.querySelectorAll(selector(part))) {
        if (node.matches(".active, .on, [aria-selected='true'], :disabled") || node.closest('[data-skin-preview], [data-protected]') || !node.getClientRects().length) continue;
        node.scrollIntoView({ block: 'nearest', inline: 'nearest' });
        const { left, top, width, height } = node.getBoundingClientRect();
        for (const [x, y] of [[0.5, 0.5], [0.1, 0.5], [0.5, 0.15], [0.9, 0.85]]) {
            const point = { x: Math.round(left + width * x), y: Math.round(top + height * y) };
            if (node.contains(document.elementFromPoint(point.x, point.y))) { window.__wtE2eHover = node; return point; }
        }
    }
    return null;
}

/** Lo que no ha cambiado con el ratón encima. */
export async function hoverMissing() {
    // Las que no acaban nunca (el cursor que parpadea) no cuentan.
    await Promise.all(document.getAnimations().filter((animation) => animation instanceof CSSTransition).map((animation) => animation.finished.catch(() => {})));
    const { color, backgroundColor, borderTopColor } = getComputedStyle(window.__wtE2eHover);
    return Object.entries({ hoverColor: color === 'rgb(255, 0, 0)', hoverBackground: backgroundColor === 'rgb(0, 255, 0)', hoverBorderColor: borderTopColor === 'rgb(0, 0, 255)' }).filter(([, ok]) => !ok).map(([key]) => key);
}

/** Los textos de la ventana abierta que no se leen bien ni al pasar el ratón:
 *  cortados, partidos a media palabra o que se salen de su botón. Pone y busca
 *  también los suyos de control: si no salen, la búsqueda no mira nada. */
export function cutTexts() {
    const flat = (text) => (text ?? '').trim().replace(/\s+/gu, ' ');
    const dialog = document.querySelector('[role="dialog"]');
    const controls = [['CONTROL DE TEXTO CORTADO', 'overflow:hidden;white-space:nowrap'], ['CONTROLPARTIDO', 'overflow-wrap:anywhere'], ['CONTROL QUE SE SALE', 'height:12px;padding:0;white-space:normal']].map(([text, css], index) => {
        const control = document.createElement(index === 2 ? 'button' : 'p');
        control.textContent = text;
        control.style.cssText = `position:absolute;min-height:0;width:${index === 2 ? 90 : 20}px;${css}`;
        dialog.append(control);
        return control;
    });
    // Una palabra en dos renglones; las rutas y los códigos sí pueden partirse.
    const broken = (node) => {
        const style = getComputedStyle(node);
        if (node.matches('code')) return false;
        if (style.overflowWrap === 'normal' && style.wordBreak === 'normal') return false;
        return [...node.childNodes].filter((child) => child.nodeType === Node.TEXT_NODE).some((child) => [...child.data.matchAll(/(?<!\S)[«"(¿¡]?\p{L}{2,30}[»"),.:;?!…]*(?!\S)/gu)].some((word) => {
            const range = document.createRange();
            range.setStart(child, word.index); range.setEnd(child, word.index + word[0].length);
            const lines = [...range.getClientRects()].filter(({ width }) => width > 0);
            return lines.length > 1 && lines.at(-1).top - lines[0].top > 4;
        }));
    };
    const found = [...dialog.querySelectorAll('*')].filter((node) => {
        const own = [...node.childNodes].some((child) => child.nodeType === Node.TEXT_NODE && child.nodeValue.trim().length > 1);
        if (!own || node.clientWidth === 0 || node.closest('[data-user-content], [inert], .xterm, select, svg')) return false;
        if (broken(node)) return true;
        const button = node.tagName === 'BUTTON';
        if (button && node.scrollHeight > node.clientHeight + 3) return true;
        // Al pasar el ratón se lee entero.
        if (flat(node.closest('[title]')?.title).includes(flat(node.textContent))) return false;
        const style = getComputedStyle(node);
        const hides = style.overflowX !== 'visible' || (style.webkitLineClamp && style.webkitLineClamp !== 'none');
        const wide = node.scrollWidth > node.clientWidth + 1 && !['auto', 'scroll'].includes(style.overflowX);
        const tall = hides && node.scrollHeight > node.clientHeight + 3 && !['auto', 'scroll'].includes(style.overflowY);
        return (hides && wide) || tall || (button && wide);
    });
    const blind = controls.filter((control) => !found.includes(control)).map((control) => control.textContent);
    for (const control of controls) control.remove();
    return { blind, texts: found.filter((node) => !controls.includes(node)).map((node) => flat(node.textContent).slice(0, 120)) };
}
