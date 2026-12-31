// Qué tipos de archivo están marcados en la Biblioteca y cuáles hay que pedir
// al backend. Los tipos llegan de allí, a partir de la tabla común con la
// integración con Windows: aquí no hay ninguna lista.
import type { FileGroup } from './types';

export function defaultTypes(groups: FileGroup[]): string[] {
    return groups.flatMap((group) => group.types).filter((type) => type.default).map((type) => type.id);
}

export function toggleType(selected: string[], id: string, on: boolean): string[] {
    const others = selected.filter((value) => value !== id);
    return on ? [...others, id] : others;
}

/** Pulsar el nombre de un grupo: si falta alguno los marca todos, y si están
 *  todos los desmarca. */
export function toggleGroup(selected: string[], group: FileGroup): string[] {
    const types = group.types.map((type) => type.id);
    return types.every((type) => selected.includes(type))
        ? selected.filter((id) => !types.includes(id))
        : [...new Set([...selected, ...types])];
}

/** Lo ya escaneado se vuelve a pedir con lo nuevo, para que marcar y desmarcar
 *  no toque el disco. Si el escaneo se quedó corto no: lo que ya no se pide se
 *  comería el tope de lo que sí. */
export function typesToScan(selected: string[] | null, loaded: string[], complete: boolean): string[] | undefined {
    if (selected === null) return undefined;
    return complete ? [...new Set([...loaded, ...selected])] : [...selected];
}

export function needsScan(selected: string[], loaded: string[], complete: boolean): boolean {
    return !complete || selected.some((type) => !loaded.includes(type));
}
