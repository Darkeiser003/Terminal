/** Hasta dónde llega lo que no tapan los avisos de abajo. */
export const frameBottom = (): number => Math.min(window.innerHeight, document.querySelector('.frame')?.getBoundingClientRect().bottom ?? window.innerHeight);

/** Un menú que se abre junto al ratón: si no cabe, se aparta del borde. */
export function keepInside(node: HTMLElement): void {
    const bounds = node.getBoundingClientRect();
    if (bounds.right > window.innerWidth - 4) node.style.left = `${Math.max(4, window.innerWidth - bounds.width - 4)}px`;
    const bottom = frameBottom();
    if (bounds.bottom > bottom - 4) node.style.top = `${Math.max(4, bottom - bounds.height - 4)}px`;
}
