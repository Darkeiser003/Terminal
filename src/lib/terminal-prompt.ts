/**
 * Lenguaje de un entorno REPL: `lang:tcl`, `plugin:lang:tcl` y los de WSL
 * (`wsl:Ubuntu:lang:tcl`) dan `tcl`. Antes solo se quitaba un `lang:` inicial y
 * los REPL de WSL no reconocían su prompt (build 96: tcl, SBCL, Maxima y
 * SWI-Prolog dejaban la entrada bloqueada hasta el plazo de seguridad).
 */
export function replLanguageId(environmentId?: string | null): string {
    const id = String(environmentId ?? '');
    return /(?:^|:)lang:(.+)$/u.exec(id)?.[1] ?? id;
}

/**
 * Interactive REPLs may use prompts that do not end in the usual `>`, `$` or
 * `#`. Recognize their documented/default prompt shapes so startup readiness
 * does not keep input locked until the safety timeout.
 */
export function interactiveReplPromptIsVisible(text: string, environmentId?: string | null): boolean {
    const languageId = replLanguageId(environmentId);
    const clean = String(text ?? '')
        .replace(/\x1b\[[0-9;?]*[ -\/]*[@-~]/g, '')
        .replace(/\x1b[78]/g, '')
        .replace(/\r/g, '');
    const lines = clean.split('\n').map((line) => line.trim());

    const specialReplPrompts: Record<string, RegExp> = {
        // tclsh usa el prompt mínimo `%`, sin un terminador tipo `>`/`$`.
        tcl: /^%(?:\s.*)?$/u,
        // Maxima numera la entrada y SBCL usa `*` como prompt predeterminado.
        maxima: /^\(%[io]\d+\)\s?.*$/u,
        // La CLI de DuckDB termina el prompt predeterminado con ` D`.
        duckdb: /^.+\sD(?:\s.*)?$/u,
        'common-lisp-sbcl': /^\*{1,4}(?:\s.*)?$/u,
        // SML/NJ: `-`, y `=` mientras la expresión no ha acabado en `;`.
        'standard-ml': /^[-=](?:\s.*)?$/u,
        // IRB numera el prompt como `irb(main):001:0>` (la parte `:0` no
        // aparece en algunas versiones). Es un prompt interactivo válido,
        // aunque no empieza por una ruta ni por un marcador de shell.
        ruby: /^irb\([^)]*\):\d+(?::\d+)?[>]?\s?.*$/iu,
        // JShell muestra `jshell>` incluso cuando la detección de entornos
        // todavía no ha hidratado el registro de REPL de la pestaña.
        java: /^jshell>\s?.*$/iu,
        // Los prompts Prolog y gforth tampoco terminan en los marcadores de
        // shell habituales; restringirlos al REPL correspondiente evita falsos positivos.
        'swi-prolog': /^(?:\d+\s+)?(?:\?-|\|\s*\?-)(?:\s.*)?$/u,
        forth: /^ok(?:\s.*)?$/iu,
    };
    const specialPrompt = specialReplPrompts[languageId];
    if (specialPrompt) return lines.some((line) => specialPrompt.test(line));

    // zsh sin configurar (`%m%# `) termina en `%`: `equipo% ` o, con el tema
    // habitual, `usuario@equipo ~ % `. Sin esto, zsh de WSL tenía la entrada
    // bloqueada ~35 s hasta el plazo de seguridad (build 96). Exige empezar por
    // letra y que `%` vaya pegado al nombre o a una ruta: «Descargando 100%» no
    // es un prompt.
    if (languageId === 'zsh' || languageId.endsWith(':zsh')) {
        const prompt = /^(?:[^\s@]+@)?[A-Za-z][\w.-]*(?:\s+(?:~|\/)\S*)?\s*%(?:\s.*)?$/u;
        return lines.some((line) => prompt.test(line));
    }

    if (languageId !== 'nu' && languageId !== 'xonsh' && languageId !== 'elvish') return false;

    if (languageId === 'nu') {
        const prompt = /^(?:~|\/[^<>]*|[A-Za-z]:\\[^<>]*)>/u;
        return lines.some((line) => prompt.test(line));
    }

    if (languageId === 'elvish') {
        // Elvish shows the current directory with `>` and may render its
        // user/host right prompt at the far end of the same terminal row.
        const prompt = /^(?:~|\/[^<>]*|[A-Za-z]:\\[^<>]*)>(?:\s+.+)?$/u;
        return lines.some((line) => prompt.test(line));
    }

    // Without prompt_toolkit, xonsh's fallback prompt is `~ <random tagline> ~`.
    // Its normal prompt ends in `@` (or `@#` for root), with either a path or
    // user@host before it. Limit these shapes to xonsh; `@` is not a generic
    // shell prompt terminator.
    return lines.some((line) => (
        /^~\s+[^~<>]{1,100}\s+~$/u.test(line)
        || /^[^\s@]+@[^\s@]+(?:\s+.+)?\s+@#?$/u.test(line)
        || /^(?:~|\/\S+|[A-Za-z]:\\\S+)(?:\s+.+)?\s+@#?$/u.test(line)
    ));
}

/** Gforth intentionally shows no prompt before its first line; its boot banner means ready. */
export function interactiveReplBannerSignalsReady(text: string, environmentId?: string | null): boolean {
    const languageId = replLanguageId(environmentId);
    if (languageId !== 'forth') return false;
    return /\bType `bye` to exit\b/u.test(String(text ?? ''));
}

/** Return the editable input after a REPL-specific prompt, or null if unknown. */
export function interactiveReplInputLine(text: string, environmentId?: string | null): string | null {
    const languageId = replLanguageId(environmentId);
    const promptPrefixes: Record<string, RegExp> = {
        tcl: /^%\s?/u,
        maxima: /^\(%[io]\d+\)\s?/u,
        duckdb: /^.+?\sD\s?/u,
        'common-lisp-sbcl': /^\*{1,4}\s?/u,
        'standard-ml': /^[-=](?:\s+|$)/u,
        ruby: /^irb\([^)]*\):\d+(?::\d+)?[>]\s?/iu,
        java: /^jshell>\s?/iu,
        'swi-prolog': /^(?:\d+\s+)?(?:\?-|\|\s*\?-)\s?/u,
        forth: /^ok(?:\s+|$)/iu,
    };
    const prefix = promptPrefixes[languageId]?.exec(String(text ?? ''));
    return prefix ? String(text).slice(prefix[0].length).trimStart() : null;
}
