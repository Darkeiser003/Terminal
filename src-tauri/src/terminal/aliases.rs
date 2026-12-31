//! Inicialización de cada shell: alias "canónicos" heredados del `.hta`
//! original traducidos a la sintaxis nativa de cada familia, más los
//! dinámicos: NSudo (si está presente en esta máquina) y uno por cada script
//! detectado en la carpeta de scripts.
//!
//! Port de `electron/main/aliasProfiles.js`.
//!
//! En todas las shells reales se mantiene el mismo vocabulario (edit, ip, ll,
//! ls, pwd, clear). La sintaxis y el ejecutable subyacente se traducen por
//! familia; así `help`, los comandos de paquetes y los alias canónicos no
//! dependen del sistema que haya detrás.
//!
//! Todo esto NO se teclea en la shell: se escribe en un archivo temporal que la
//! shell carga con una sola línea corta (`call` / dot-source / `source`). Así
//! no se ve la parrafada de alias al abrir la pestaña, no queda un comando
//! gigante en el historial (flecha arriba), y no hay límite práctico de
//! longitud, con lo que todos los scripts detectados llegan a tener alias.

use crate::environments::{ShellKind, Transport};
use crate::i18n::Translator;
use crate::package_aliases::{self, PACKAGE_ALIAS_NAMES};
use crate::shell_paths::unix_path_for;
use crate::stream::CLEAR_MARKER;

/// Cabecera y final del archivo de inicialización por familia de shell.
/// `@echo off` (cmd) es lo que impide que cada línea del archivo se imprima.
struct ScriptFormat {
    ext: &'static str,
    eol: &'static str,
    header: &'static [&'static str],
}

fn script_format(kind: ShellKind) -> Option<ScriptFormat> {
    match kind {
        ShellKind::Cmd => Some(ScriptFormat {
            ext: "cmd",
            eol: "\r\n",
            // cmd.exe interpreta los archivos de inicio sin BOM con su página
            // OEM inicial. Cambiar la sesión a UTF-8 antes de leer banner y
            // ayuda permite mostrar «ñ», tildes y todos los idiomas Unicode.
            header: &["@echo off", "@chcp 65001>nul"],
        }),
        ShellKind::Powershell => Some(ScriptFormat {
            ext: "ps1",
            eol: "\r\n",
            header: &[
                "$utf8NoBom = New-Object System.Text.UTF8Encoding($false)",
                "[Console]::InputEncoding = $utf8NoBom",
                "[Console]::OutputEncoding = $utf8NoBom",
                "$OutputEncoding = $utf8NoBom",
            ],
        }),
        ShellKind::Bash | ShellKind::Zsh | ShellKind::Sh => Some(ScriptFormat {
            ext: "sh",
            eol: "\n",
            header: &[],
        }),
        ShellKind::Fish => Some(ScriptFormat {
            ext: "fish",
            eol: "\n",
            header: &[],
        }),
        // La shell de un dispositivo Android y los REPL no reciben nada.
        ShellKind::Android | ShellKind::Repl => None,
    }
}

/// "clear" y "cls" no están en la tabla de traducción: no son vocabulario sino
/// un comando con tratamiento especial, y no deben recibir los argumentos del
/// usuario (`$*` / `@args`).
#[rustfmt::skip]
pub const WINDOWS_ALIASES: [(&str, &str); 5] = [
    ("edit", "notepad"),
    ("ip",   "ipconfig"),
    ("ll",   "dir"),
    ("ls",   "dir"),
    ("pwd",  "cd"),
];

/// Archivo de la carpeta de sesión con el `ls` de cmd (ver [`CMD_LS_SCRIPT`]).
pub const CMD_LS_HELPER: &str = "wt-ls.cmd";

/// `ls` para cmd. Un `doskey ls=dir $*` pasaba las opciones Unix a `dir`, que
/// tomaba `-l` por un archivo: `ls -l .cargo` decía «No se encuentra el
/// archivo» antes de listar. Este script traduce las opciones habituales
/// (`-a` → `/a`, `-R` → `/s`, `-t`/`-S` → `/o:-d`/`/o:-s`, `-r` invierte el
/// orden, `-1` → `/b`; `-l` y `-h` no cambian nada porque `dir` ya da el
/// formato largo), deja pasar los modificadores de `dir` (`/w`, `/o:n`…) y
/// cambia `/` por `\` en las rutas. `findstr` distingue mayúsculas (`-r` no
/// es `-R`). Se escribe con CRLF: con LF, cmd puede perder las etiquetas.
pub const CMD_LS_SCRIPT: &[&str] = &[
    "@echo off",
    "setlocal EnableExtensions DisableDelayedExpansion",
    "set \"wt_sw=\"",
    "set \"wt_sort=\"",
    "set \"wt_rev=\"",
    "set \"wt_paths=\"",
    ":wt_next",
    "if \"%~1\"==\"\" goto wt_run",
    "set \"wt_arg=%~1\"",
    "if \"%wt_arg:~0,1%\"==\"/\" goto wt_switch",
    "if not \"%wt_arg:~0,1%\"==\"-\" goto wt_path",
    "echo(%wt_arg%| findstr /r /c:\"^-[a-zA-Z1]*$\" >nul || goto wt_path",
    "echo(%wt_arg%| findstr /c:\"a\" /c:\"A\" >nul && set \"wt_sw=%wt_sw% /a\"",
    "echo(%wt_arg%| findstr /c:\"R\" >nul && set \"wt_sw=%wt_sw% /s\"",
    "echo(%wt_arg%| findstr /c:\"t\" >nul && set \"wt_sort=d\"",
    "echo(%wt_arg%| findstr /c:\"S\" >nul && set \"wt_sort=s\"",
    "echo(%wt_arg%| findstr /c:\"r\" >nul && set \"wt_rev=1\"",
    "echo(%wt_arg%| findstr /c:\"1\" >nul && set \"wt_sw=%wt_sw% /b\"",
    "shift",
    "goto wt_next",
    ":wt_switch",
    "set \"wt_sw=%wt_sw% %wt_arg%\"",
    "shift",
    "goto wt_next",
    ":wt_path",
    "set \"wt_paths=%wt_paths% \"%wt_arg:/=\\%\"\"",
    "shift",
    "goto wt_next",
    ":wt_run",
    "if not defined wt_sort goto wt_dir",
    "if defined wt_rev (set \"wt_sw=%wt_sw% /o:%wt_sort%\") else (set \"wt_sw=%wt_sw% /o:-%wt_sort%\")",
    ":wt_dir",
    "dir%wt_sw%%wt_paths%",
];

/// Contenido de [`CMD_LS_HELPER`], listo para escribir (CRLF).
pub fn cmd_ls_script() -> String {
    CMD_LS_SCRIPT.join("\r\n") + "\r\n"
}

/// `ls` de PowerShell en Windows. Sin opciones Unix es `Get-ChildItem @args`
/// tal cual (sus parámetros, `-Force`, `-Name`…, siguen funcionando). Con
/// grupos como `-la`, `-ltr` o `-R`: `a` → `-Force`, `R` → `-Recurse`,
/// `1` → `-Name`, `t`/`S` ordenan por fecha/tamaño (`r` invierte), y `l`,
/// `h` y `d` no cambian nada. Antes `-l` era ambiguo y daba error.
pub const POWERSHELL_LS_BODY: &str = "$wtUnix = '^-[lahRtrS1d]+$'; $wtFlags = @($args | Where-Object { $_ -is [string] -and $_ -cmatch $wtUnix }); if ($wtFlags.Count -eq 0) { Get-ChildItem @args; return }; $wtRest = @($args | Where-Object { -not ($_ -is [string] -and $_ -cmatch $wtUnix) }); $wtAll = -join $wtFlags; $wtParams = @{}; if ($wtAll -cmatch 'a') { $wtParams.Force = $true }; if ($wtAll -cmatch 'R') { $wtParams.Recurse = $true }; if ($wtAll -cmatch '1') { $wtParams.Name = $true }; $wtSort = if ($wtAll -cmatch 'S') { 'Length' } elseif ($wtAll -cmatch 't') { 'LastWriteTime' } else { $null }; $wtItems = Get-ChildItem @wtParams @wtRest; if ($wtSort) { $wtItems | Sort-Object $wtSort -Descending:(-not ($wtAll -cmatch 'r')) } elseif ($wtAll -cmatch 'r') { $wtItems | Sort-Object Name -Descending } else { $wtItems }";

/// Quita el alias integrado `ls` (AllScope en Windows PowerShell, de ahí
/// `-Force`) para que se use la función `ls` de WTerminal.
pub const POWERSHELL_FREE_LS_ALIAS: &str =
    "if (Test-Path Alias:ls) { Remove-Item Alias:ls -Force -ErrorAction SilentlyContinue }";

/// Orden de cmd para un alias de [`WINDOWS_ALIASES`] (sin el `$*` final).
fn cmd_alias_command(name: &str, value: &str) -> String {
    let helper = format!(
        "call \"%{}%\\{CMD_LS_HELPER}\"",
        crate::console_ui::CMD_FRAME_DIR_VAR
    );
    match name {
        "ls" => helper,
        "ll" => format!("{helper} -la"),
        _ => value.to_string(),
    }
}

/// Vocabulario estable que debe existir en todas las shells que aceptan la
/// inicialización de la aplicación. El comando que hay detrás cambia cuando
/// corresponde (por ejemplo `dir` frente a `ls`), pero el nombre y la
/// intención no cambian entre Windows, Linux, Bash, Fish o PowerShell.
pub const CANONICAL_ALIAS_NAMES: [&str; 5] = ["edit", "ip", "ll", "ls", "pwd"];

pub fn unix_aliases(kind: ShellKind) -> Vec<(&'static str, String)> {
    let ip_fallback = if kind == ShellKind::Fish {
        "ip addr 2>/dev/null; or ifconfig"
    } else {
        "ip addr 2>/dev/null || ifconfig"
    };
    vec![
        ("edit", "nano".to_string()),
        ("ip", ip_fallback.to_string()),
        ("ll", "ls -alh".to_string()),
        ("ls", "command ls".to_string()),
        ("pwd", "command pwd".to_string()),
    ]
}

fn powershell_aliases(platform: &str) -> Vec<(&'static str, String)> {
    if platform == "windows" || platform == "win32" {
        return WINDOWS_ALIASES
            .iter()
            .map(|(name, value)| {
                let command = match *name {
                    "ls" => POWERSHELL_LS_BODY.to_string(),
                    "ll" => "ls -la @args".to_string(),
                    _ => (*value).to_string(),
                };
                (*name, command)
            })
            .collect();
    }
    // PowerShell Core en Linux/macOS no entiende la sintaxis POSIX de
    // `unix_aliases`, así que conserva los mismos nombres con comandos
    // nativos de PowerShell. No se usa `||`: así también funciona en hosts
    // con versiones antiguas de PowerShell.
    vec![
        ("edit", "nano".into()),
        (
            "ip",
            "if (Get-Command ip -ErrorAction SilentlyContinue) { ip addr @args } else { ifconfig @args }".into(),
        ),
        ("ll", "Get-ChildItem -Force @args".into()),
        ("ls", "Get-ChildItem @args".into()),
        ("pwd", "Get-Location @args".into()),
    ]
}

/// Comando de limpieza completo por familia de shell:
///   1. marcador: la app vacía pantalla e historial ANTES del repintado,
///   2. borrado nativo (deja limpio también el buffer interno de ConPTY, lo que
///      evita que un repintado posterior resucite lo borrado),
///   3. opcionalmente, imprime un archivo proporcionado por el llamador.
///
/// El banner automático se pasa a este comando para imprimirlo una sola vez;
/// el parámetro de archivo también se conserva para la ruta explícita de
/// `sysinfo` y para los tests de compatibilidad. El alias de `clear` añade la
/// misma lectura detrás de un indicador configurable por pestaña.
pub fn clear_command(
    kind: ShellKind,
    banner_path: Option<&str>,
    inside_doskey_macro: bool,
    transport: Transport,
    app_name: &str,
) -> String {
    clear_command_with_marker(
        kind,
        banner_path,
        inside_doskey_macro,
        transport,
        app_name,
        true,
    )
}

fn clear_command_with_marker(
    kind: ShellKind,
    banner_path: Option<&str>,
    inside_doskey_macro: bool,
    transport: Transport,
    app_name: &str,
    include_marker: bool,
) -> String {
    let title = if app_name.trim().is_empty() {
        "Terminal"
    } else {
        app_name.trim()
    };

    if kind == ShellKind::Cmd {
        // Dentro de la macro, las órdenes van unidas con `&` (escrito `^&`
        // en el `.cmd` para que no termine el `doskey`; `split_cmd_macros` lo
        // deja en `&` en el archivo de macros). Con `$T` cmd ejecutaba cada
        // trozo como una línea aparte y pintaba un prompt entre ellos: con la
        // pantalla ya vaciada por el marcador se veían uno o dos prompts un
        // instante antes del banner (larga 50, 08-11).
        let separator = if inside_doskey_macro { "^&" } else { "&" };
        // Dentro de una macro doskey el % hay que duplicarlo: si no, cmd
        // expande %RANDOM% al DEFINIR la macro y el título queda fijo. Un
        // título que no cambia no genera ningún evento, así que la segunda
        // limpieza seguida pasaría desapercibida.
        let random = if inside_doskey_macro {
            "%%RANDOM%%"
        } else {
            "%RANDOM%"
        };
        // El marcador debe llegar antes que el repintado de ConPTY. Cuando
        // llegaba al final, xterm ya había recibido el prompt antiguo y el
        // nuevo, de ahí las dos líneas observadas después de clear/cls.
        //
        // El título vuelve a su valor limpio en cuanto el borrado ya ocurrió.
        // Si el marcador se quedara puesto, ConPTY lo reemite cada vez que un
        // proceso hijo (powershell, winget, wsl...) termina y restaura el
        // título de la consola, y la app interpretaría cada una de esas
        // reemisiones como una limpieza nueva: la salida del comando
        // desaparecía sola y el banner no volvía a pintarse.
        let title_line = if include_marker {
            format!("@title {title} {CLEAR_MARKER}{random}")
        } else {
            format!("@title {title}")
        };
        let mut parts = vec![title_line, "@cls".to_string(), format!("@title {title}")];
        if let Some(banner) = banner_path {
            parts.push(format!("@type \"{banner}\""));
        }
        return parts.join(separator);
    }

    if kind == ShellKind::Powershell {
        let ps_title = title.replace('\'', "''");
        let title_line = if include_marker {
            format!("$Host.UI.RawUI.WindowTitle = '{ps_title} {CLEAR_MARKER}' + (Get-Random)")
        } else {
            format!("$Host.UI.RawUI.WindowTitle = '{ps_title}'")
        };
        let mut parts = vec![
            title_line,
            "Clear-Host".to_string(),
            format!("$Host.UI.RawUI.WindowTitle = '{ps_title}'"),
        ];
        if let Some(banner) = banner_path {
            parts.push(format!(
                "Write-Host (Get-Content -Raw -Encoding UTF8 '{banner}') -NoNewline"
            ));
        }
        return parts.join("; ");
    }

    // bash / zsh / sh / fish / wsl: "command clear" evita que la función se
    // llame a sí misma. El título se escribe a mano porque no todas las shells
    // traen un comando para ello.
    let random = if kind == ShellKind::Fish {
        "(random)"
    } else {
        "\"${RANDOM:-$$}\""
    };
    let safe_title = title.replace('\'', "");
    let title_line = if include_marker {
        format!("printf '\\033]0;{safe_title} {CLEAR_MARKER}%s\\007' {random}")
    } else {
        format!("printf '\\033]0;{safe_title}\\007'")
    };
    let mut parts = vec![
        title_line,
        "command clear".to_string(),
        format!("printf '\\033]0;{safe_title}\\007'"),
    ];
    if let Some(banner) = banner_path {
        parts.push(format!("cat '{}'", unix_path_for(banner, transport)));
    }
    parts.join("; ")
}

/// Marca el final del script inicial. El marcador de `clear_command` debe
/// llegar antes del borrado en una limpieza normal, pero durante el arranque
/// se necesita saber que ya terminaron todos los aliases y funciones.
fn initialization_done_command(kind: ShellKind, app_name: &str) -> String {
    let title = if app_name.trim().is_empty() {
        "Terminal"
    } else {
        app_name.trim()
    };
    match kind {
        ShellKind::Cmd => format!("@title {title} {CLEAR_MARKER}%RANDOM%&@title {title}"),
        ShellKind::Powershell => {
            let ps_title = title.replace('\'', "''");
            format!(
                "$Host.UI.RawUI.WindowTitle = '{ps_title} {CLEAR_MARKER}' + (Get-Random); $Host.UI.RawUI.WindowTitle = '{ps_title}'"
            )
        }
        ShellKind::Fish => {
            let safe_title = title.replace('\'', "");
            format!(
                "printf '\\033]0;{safe_title} {CLEAR_MARKER}%s\\007' (random); printf '\\033]0;{safe_title}\\007'"
            )
        }
        _ => {
            let safe_title = title.replace('\'', "");
            format!(
                "printf '\\033]0;{safe_title} {CLEAR_MARKER}%s\\007' \"${{RANDOM:-$$}}\"; printf '\\033]0;{safe_title}\\007'"
            )
        }
    }
}

/// Final de una macro de doskey cuya orden no lleva argumentos. Sin `$*`,
/// doskey tira lo que se escriba detrás: `cls & dir` solo limpiaba (27-12).
/// `break` no hace nada y pasa por alto sus argumentos, así que `cls algo`
/// tampoco da error.
pub const DOSKEY_REST: &str = " ^& @break $*";

/// Redefine clear/cls en la shell. En PowerShell hay que forzar los alias: la
/// resolución de comandos da prioridad a los alias integrados
/// (`clear` -> `Clear-Host`) sobre cualquier función que definamos.
fn clear_alias_lines(
    kind: ShellKind,
    banner_path: Option<&str>,
    clear_banner_flag_path: Option<&str>,
    transport: Transport,
    app_name: &str,
) -> Vec<String> {
    if kind == ShellKind::Cmd {
        let body = clear_command_with_toggle(
            kind,
            banner_path,
            clear_banner_flag_path,
            true,
            transport,
            app_name,
        );
        return ["cls", "clear"]
            .map(|name| format!("doskey {name}={body}{DOSKEY_REST}"))
            .to_vec();
    }
    let body = clear_command_with_toggle(
        kind,
        banner_path,
        clear_banner_flag_path,
        false,
        transport,
        app_name,
    );

    if kind == ShellKind::Powershell {
        // -Option AllScope es obligatorio: los alias integrados clear/cls ya lo
        // llevan, y PowerShell rechaza redefinirlos si al hacerlo se les
        // quitaría esa opción ("La opción AllScope no se puede quitar").
        return vec![
            format!("function Clear-TerminalHost {{ {body} }}"),
            "Set-Alias -Name clear -Value Clear-TerminalHost -Option AllScope -Force -Scope Global"
                .to_string(),
            "Set-Alias -Name cls -Value Clear-TerminalHost -Option AllScope -Force -Scope Global"
                .to_string(),
        ];
    }
    // "cls" también en shells unix: en Windows es el nombre que la gente teclea
    // por costumbre, y aquí Git Bash/WSL conviven con cmd en la misma ventana
    // (sin esto, "cls" solo responde "command not found").
    if kind == ShellKind::Fish {
        return vec![
            format!("function clear; {body}; end"),
            "function cls; clear; end".to_string(),
        ];
    }
    vec![
        format!("clear() {{ {body}; }}"),
        "cls() { clear; }".to_string(),
    ]
}

/// Construye el alias de limpieza y, cuando hay archivos de sesión, añade la
/// lectura condicional del fastfetch. El indicador se puede activar o quitar
/// mientras la shell sigue abierta, por lo que guardar Preferencias cambia el
/// comportamiento de `clear` sin redefinir aliases ni reiniciar pestañas.
fn clear_command_with_toggle(
    kind: ShellKind,
    banner_path: Option<&str>,
    clear_banner_flag_path: Option<&str>,
    inside_doskey_macro: bool,
    transport: Transport,
    app_name: &str,
) -> String {
    let body = clear_command(kind, None, inside_doskey_macro, transport, app_name);
    let (Some(banner), Some(flag)) = (banner_path, clear_banner_flag_path) else {
        return body;
    };
    // Tras el banner, el mismo hueco que en el arranque (`banner_gap_command`).
    let gap = banner_gap_command(kind).map_or(String::new(), |gap| format!("; {gap}"));
    let print_banner = match kind {
        // Entre paréntesis: lo que va detrás con `&` no depende del `if`.
        ShellKind::Cmd => format!("(if exist \"{flag}\" @type \"{banner}\")"),
        ShellKind::Powershell => format!(
            "if (Test-Path -LiteralPath '{flag}') {{ Write-Host (Get-Content -Raw -Encoding UTF8 '{banner}') -NoNewline{gap} }}"
        ),
        ShellKind::Fish => format!(
            "if test -f '{}'; cat '{}'{gap}; end",
            unix_path_for(flag, transport),
            unix_path_for(banner, transport)
        ),
        _ => format!(
            "if [ -f '{}' ]; then cat '{}'{gap}; fi",
            unix_path_for(flag, transport),
            unix_path_for(banner, transport)
        ),
    };
    // cmd: una sola línea con `&` (ver `clear_command_with_marker`).
    let separator = if kind == ShellKind::Cmd { " ^& " } else { "; " };
    format!("{body}{separator}{print_banner}")
}

/// Lo que deja una línea en blanco entre el banner y el prompt, igual en todas
/// las shells. cmd ya la deja él solo antes de cada prompt; PowerShell nunca;
/// en bash, zsh y sh depende del `PS1` de cada distro (Git Bash lo empieza con
/// un salto, Ubuntu no), así que lo decide `__wt_banner_gap` en la propia shell.
/// Va siempre DESPUÉS del marcador de arranque: así pasa por ConPTY como salida
/// normal y xterm la sigue sin descuadrar la fila del cursor.
fn banner_gap_command(kind: ShellKind) -> Option<&'static str> {
    match kind {
        ShellKind::Powershell => Some("Write-Host ''"),
        ShellKind::Fish => Some("echo"),
        ShellKind::Bash | ShellKind::Zsh | ShellKind::Sh => Some("__wt_banner_gap"),
        _ => None,
    }
}

/// `__wt_banner_gap`: quita del principio del prompt las secuencias que no se
/// ven (`\[…\]` de bash, `%{…%}` de zsh) y solo imprime el salto si el prompt
/// no empieza ya con uno (`\n` escrito o un salto de verdad). Kali
/// (`NEWLINE_BEFORE_PROMPT=yes`, en bash y en zsh) deja la línea en blanco
/// antes de cada prompt menos el primero, y este script se teclea después del
/// primero: con el salto quedaban dos líneas en blanco.
const BANNER_GAP_FUNCTION: &str = r#"__wt_banner_gap() { [ "${NEWLINE_BEFORE_PROMPT-}" = yes ] && return 0; __wt_p=${PS1-};__wt_nl=$(printf '\n_'); __wt_nl=${__wt_nl%_}; while :; do case "$__wt_p" in '\['*'\]'*) __wt_p=${__wt_p#*\\]} ;; '%{'*'%}'*) __wt_p=${__wt_p#*%\}} ;; *) break ;; esac; done; case "$__wt_p" in '\n'*|"$__wt_nl"*) ;; *) printf '\n' ;; esac; unset __wt_p __wt_nl; }"#;

fn quote_windows_double(path: &str) -> String {
    format!("\"{}\"", path.replace('"', "\"\""))
}

/// Escapa una comilla simple dentro de una cadena entrecomillada con comillas
/// simples. fish admite `\'`; el resto de shells POSIX necesitan cerrar,
/// escapar y volver a abrir.
fn escape_single_quotes(value: &str, kind: ShellKind) -> String {
    if kind == ShellKind::Fish {
        value.replace('\'', "\\'")
    } else {
        value.replace('\'', "'\\''")
    }
}

/// Comando NSudo (TrustedInstaller + todos los privilegios), la combinación más
/// alta disponible, tal como la documenta el propio `-?` de NSudoLC.exe.
fn nsudo_alias_line(
    kind: ShellKind,
    nsudo_path: Option<&str>,
    transport: Transport,
) -> Option<String> {
    let nsudo_path = nsudo_path?;
    if kind == ShellKind::Cmd {
        return Some(format!(
            "doskey nsudo={} -U:T -P:E $*",
            quote_windows_double(nsudo_path)
        ));
    }
    if kind == ShellKind::Powershell {
        return Some(format!(
            "function nsudo {{ & {} -U:T -P:E @args }}",
            quote_windows_double(nsudo_path)
        ));
    }
    // bash / zsh / sh / fish / WSL: NSudoLC.exe es un binario de Windows; se
    // llama por su ruta traducida al estilo de cada una (WSL: /mnt/c/...,
    // Git Bash/MSYS: /c/...).
    let translated = unix_path_for(nsudo_path, transport);
    Some(format!(
        "alias nsudo='{} -U:T -P:E'",
        escape_single_quotes(&translated, kind)
    ))
}

/// "sysinfo": imprime el banner del sistema que ya generó la app para esta
/// pestaña. Se evita fastfetch/neofetch: su salida es enorme y no escala cuando
/// hay varias pestañas a la vez (repite logo y ocupa más de lo que la casilla
/// admite). Si no hay banner (temporal no escribible), se cae a un comando
/// nativo mínimo.
fn sysinfo_alias_line(
    kind: ShellKind,
    banner_path: Option<&str>,
    banner_clear_path: Option<&str>,
    transport: Transport,
) -> String {
    // Sin archivo de banner (temporal no escribible) se cae al comando nativo
    // del sistema, que es lo que había antes de tener banner propio.
    // `bannerclear` comienza en HOME y borra pantalla e historial antes de
    // dibujar el bloque; así `sysinfo` no deja restos del fastfetch anterior.
    let display_path = banner_clear_path.or(banner_path);
    if kind == ShellKind::Cmd {
        return match display_path {
            Some(banner) => format!("doskey sysinfo=type \"{banner}\"{DOSKEY_REST}"),
            None => "doskey sysinfo=systeminfo $*".to_string(),
        };
    }
    if kind == ShellKind::Powershell {
        return match display_path {
            Some(banner) => format!(
                "function sysinfo {{ Write-Host (Get-Content -Raw -Encoding UTF8 '{banner}') -NoNewline }}"
            ),
            None => "function sysinfo { Get-ComputerInfo | Select-Object OsName, OsVersion, \
                     CsProcessors, CsTotalPhysicalMemory, OsUptime }"
                .to_string(),
        };
    }

    let fallback = match display_path {
        Some(banner) => format!("cat '{}'", unix_path_for(banner, transport)),
        None => "uname -a".to_string(),
    };
    if kind == ShellKind::Fish {
        return format!("function sysinfo; {fallback}; end");
    }
    format!("sysinfo() {{ {fallback}; }}")
}

// ---- Texto de "ayuda" ----
// Va a un archivo, igual que el banner, en vez de dentro del propio alias: así
// puede ocupar varias líneas, llevar color y traducirse sin pelearse con el
// entrecomillado de cinco familias de shell distintas.
//
// Lo importante que explica: que el vocabulario es el MISMO en todas las
// shells. `install` instala aquí llame el sistema a su gestor winget, apt o
// pacman, y quien abre la terminal no tiene que saber cuál le toca.

// Colores ANSI de alto contraste. Los códigos anteriores usaban cian/amarillo
// normales y un gris de 256 colores para los comandos; en algunas paletas de
// xterm ese gris se confundía con el texto normal y parecía que `help` no tenía
// formato. Los tonos brillantes pertenecen a la paleta básica y funcionan igual
// en CMD, PowerShell, bash, WSL y los REPL que entienden VT.
const HELP_TITLE_COLOR: &str = "\x1b[1;96m";
const HELP_SECTION_COLOR: &str = "\x1b[1;93m";
const HELP_CMD_COLOR: &str = "\x1b[1;92m";
const HELP_RESET: &str = "\x1b[0m";

// Las descripciones empiezan en el siguiente tabulador común después del
// comando más largo. Cada fila usa solo los tabuladores que necesita para
// llegar a esa columna; así no se mezclan espacios de relleno con el texto.
const HELP_INDENT_WIDTH: usize = 4;
const HELP_TAB_WIDTH: usize = 8;
const HELP_DESCRIPTION_COLUMN: usize = 64;

fn help_row(command: &str, description: &str) -> String {
    let width = command.chars().count();
    let command_end = HELP_INDENT_WIDTH + width;
    let tab_count = if command_end < HELP_DESCRIPTION_COLUMN {
        (HELP_DESCRIPTION_COLUMN - command_end).div_ceil(HELP_TAB_WIDTH)
    } else {
        1
    };
    let tabs = "\t".repeat(tab_count.max(1));
    format!(
        "    {HELP_CMD_COLOR}{command}{HELP_RESET}{tabs}{}",
        description.trim()
    )
}

pub struct HelpOptions<'a> {
    pub app_name: &'a str,
    pub env_label: &'a str,
    /// Solo se conoce en Windows: en Unix el gestor lo resuelve la propia shell
    /// al invocar el alias, así que ahí se dice eso mismo en vez de inventar un
    /// nombre.
    pub manager_label: Option<&'a str>,
    pub has_nsudo: bool,
    pub script_names: &'a [String],
}

/// Secciones de la ayuda que se pueden pedir desde `ayuda <seccion>`,
/// `help <seccion>` o `:help <seccion>`. Los nombres cortos son deliberados:
/// deben poder escribirse igual desde cualquier shell y no dependen del
/// idioma visible de la interfaz.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelpTopic {
    General,
    Packages,
    Session,
    Internal,
    Aliases,
    Library,
    Menus,
    Plugins,
    Support,
    Credits,
    DarkeiserCredit,
    ChristianCredit,
}

impl HelpTopic {
    pub const SECTIONS: [Self; 10] = [
        Self::Packages,
        Self::Session,
        Self::Internal,
        Self::Aliases,
        Self::Library,
        Self::Menus,
        Self::Plugins,
        Self::Support,
        Self::Credits,
        Self::DarkeiserCredit,
    ];

    pub const fn file_key(self) -> &'static str {
        match self {
            Self::General => "general",
            Self::Packages => "paquetes",
            Self::Session => "sesion",
            Self::Internal => "internos",
            Self::Aliases => "alias",
            Self::Library => "biblioteca",
            Self::Menus => "menus",
            Self::Plugins => "plugins",
            Self::Support => "soporte",
            Self::Credits => "creditos",
            Self::DarkeiserCredit => "darkeiser003",
            Self::ChristianCredit => "christianlg97",
        }
    }

    /// El nombre de la sección en inglés, para la cabecera en los demás
    /// idiomas: es también lo que acepta `from_argument`.
    pub const fn english_label(self) -> &'static str {
        match self {
            Self::General => "general",
            Self::Packages => "packages",
            Self::Session => "session",
            Self::Internal => "internal commands",
            Self::Aliases => "aliases",
            Self::Library => "library",
            Self::Menus => "menus",
            Self::Plugins => "plugins",
            Self::Support => "support",
            Self::Credits => "credits",
            Self::DarkeiserCredit => "Darkeiser003 credit",
            Self::ChristianCredit => "Christianlg97 credit",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::General => "general",
            Self::Packages => "paquetes",
            Self::Session => "sesion",
            Self::Internal => "comandos internos",
            Self::Aliases => "alias",
            Self::Library => "biblioteca",
            Self::Menus => "menus",
            Self::Plugins => "plugins",
            Self::Support => "soporte",
            Self::Credits => "creditos",
            Self::DarkeiserCredit => "credito de Darkeiser003",
            Self::ChristianCredit => "crédito de Christianlg97",
        }
    }

    /// Acepta español e inglés, con y sin tilde, pero no interpreta palabras
    /// arbitrarias. Así un error se puede explicar al usuario en vez de
    /// imprimir una sección que no pidió.
    pub fn from_argument(argument: Option<&str>) -> Option<Self> {
        let value = argument.unwrap_or("").trim().to_ascii_lowercase();
        match value.as_str() {
            "" | "general" | "inicio" | "todo" | "all" | "help" | "ayuda" => Some(Self::General),
            "paquete" | "paquetes" | "package" | "packages" | "pkg" => Some(Self::Packages),
            "sesion" | "session" | "terminal" => Some(Self::Session),
            "interno" | "internos" | "internal" | "internals" | "comando" | "comandos"
            | "commands" => Some(Self::Internal),
            "alias" | "aliases" => Some(Self::Aliases),
            "biblioteca" | "library" | "scripts" => Some(Self::Library),
            "menu" | "menus" | "panel" | "paneles" | "panels" | "interfaz" | "ui" => {
                Some(Self::Menus)
            }
            "plugin" | "plugins" | "complementos" => Some(Self::Plugins),
            "soporte" | "support" | "plataformas" | "platforms" | "shell" | "shells" => {
                Some(Self::Support)
            }
            "credito" | "creditos" | "credits" | "autor" | "autores" => Some(Self::Credits),
            "darkeiser003" => Some(Self::DarkeiserCredit),
            "christianlg97" if cfg!(windows) => Some(Self::ChristianCredit),
            _ => None,
        }
    }
}

pub fn help_topic_path(help_path: &str, topic: HelpTopic) -> String {
    let base = help_path.strip_suffix(".txt").unwrap_or(help_path);
    format!("{base}-{}.txt", topic.file_key())
}

fn sibling_path(help_path: &str, extension: &str) -> String {
    let base = help_path.strip_suffix(".txt").unwrap_or(help_path);
    format!("{base}.{extension}")
}

fn help_sections(windows: bool) -> Vec<HelpTopic> {
    let mut topics = HelpTopic::SECTIONS.to_vec();
    if windows {
        topics.push(HelpTopic::ChristianCredit);
    }
    topics
}

pub fn build_cmd_help_dispatcher(help_path: &str, windows: bool, t: &Translator) -> String {
    let mut lines = vec![
        "@echo off".to_string(),
        "set \"topic=%~1\"".to_string(),
        format!("if \"%topic%\"==\"\" type \"{help_path}\" & exit /b 0"),
    ];
    for name in help_topic_names(HelpTopic::General) {
        lines.push(format!(
            "if /I \"%topic%\"==\"{name}\" type \"{help_path}\" & exit /b 0"
        ));
    }
    for topic in help_sections(windows) {
        let path = help_topic_path(help_path, topic);
        for name in help_topic_names(topic) {
            lines.push(format!(
                "if /I \"%topic%\"==\"{name}\" type \"{path}\" & exit /b 0"
            ));
        }
    }
    let unknown = t.tp(
        "terminal.helpFallback",
        &[("topic", "%topic%".to_string())],
        "Ayuda{topic}: usa :help desde una terminal o consulta los comandos internos.",
    );
    lines.push(format!("echo {unknown}"));
    lines.push("exit /b 2".to_string());
    lines.join("\r\n") + "\r\n"
}

pub fn help_runner_path(help_path: &str, kind: ShellKind) -> String {
    let extension = match kind {
        ShellKind::Cmd => "cmd",
        ShellKind::Powershell => "ps1",
        ShellKind::Bash | ShellKind::Zsh | ShellKind::Sh | ShellKind::Fish => "sh",
        ShellKind::Android | ShellKind::Repl => "txt",
    };
    sibling_path(help_path, extension)
}

pub fn build_help_runner(
    kind: ShellKind,
    help_path: &str,
    transport: Transport,
    windows: bool,
    t: &Translator,
) -> String {
    match kind {
        ShellKind::Cmd => build_cmd_help_dispatcher(help_path, windows, t),
        ShellKind::Powershell => {
            let mut lines = vec![
                "param([string]$Topic)".to_string(),
                "$path = $null".to_string(),
                "if ([string]::IsNullOrWhiteSpace($Topic)) {".to_string(),
                format!("    $path = '{}'", help_path.replace('\'', "''")),
                "} else {".to_string(),
                "    $path = switch ($Topic.ToLowerInvariant()) {".to_string(),
            ];
            for name in help_topic_names(HelpTopic::General) {
                lines.push(format!(
                    "        '{name}' {{ '{}'; break }}",
                    help_path.replace('\'', "''")
                ));
            }
            for topic in help_sections(windows) {
                let path = help_topic_path(help_path, topic).replace('\'', "''");
                for name in help_topic_names(topic) {
                    lines.push(format!("        '{name}' {{ '{path}'; break }}"));
                }
            }
            lines.extend([
                "        default { $null }".to_string(),
                "    }".to_string(),
                "}".to_string(),
                "if ($null -eq $path) {".to_string(),
                format!(
                    "    Write-Host {} -ForegroundColor Yellow",
                    quote_windows_double(&t.tp(
                        "terminal.helpFallback",
                        &[("topic", "$Topic".to_string())],
                        "Ayuda{topic}: usa :help desde una terminal o consulta los comandos internos.",
                    ))
                ),
                "    exit 2".to_string(),
                "}".to_string(),
                "Write-Host (Get-Content -Raw -Encoding UTF8 -LiteralPath $path) -NoNewline".to_string(),
            ]);
            lines.join("\r\n") + "\r\n"
        }
        ShellKind::Bash | ShellKind::Zsh | ShellKind::Sh | ShellKind::Fish => {
            let shell_help_path = unix_path_for(help_path, transport);
            let mut lines = vec![
                "#!/bin/sh".to_string(),
                "topic=\"$1\"".to_string(),
                "case \"$topic\" in".to_string(),
                format!(
                    "\"\"|{}) cat \"{}\" ;;",
                    help_topic_names(HelpTopic::General).join("|"),
                    shell_help_path
                ),
            ];
            for topic in help_sections(windows) {
                lines.push(format!(
                    "{} ) cat \"{}\" ;;",
                    help_topic_names(topic).join("|"),
                    unix_path_for(&help_topic_path(help_path, topic), transport)
                ));
            }
            lines.extend([
                format!(
                    "*) printf '%s\\n' \"{}\"; exit 2 ;;",
                    t.tp(
                        "terminal.helpFallback",
                        &[("topic", "$topic".to_string())],
                        "Ayuda{topic}: usa :help desde una terminal o consulta los comandos internos.",
                    )
                ),
                "esac".to_string(),
            ]);
            lines.join("\n") + "\n"
        }
        ShellKind::Android | ShellKind::Repl => String::new(),
    }
}

fn help_topic_names(topic: HelpTopic) -> &'static [&'static str] {
    match topic {
        HelpTopic::Packages => &["paquete", "paquetes", "package", "packages", "pkg"],
        HelpTopic::Session => &["sesion", "session", "terminal"],
        HelpTopic::Internal => &[
            "interno",
            "internos",
            "internal",
            "internals",
            "comando",
            "comandos",
            "commands",
        ],
        HelpTopic::Aliases => &["alias", "aliases"],
        HelpTopic::Library => &["biblioteca", "library", "scripts"],
        HelpTopic::Menus => &[
            "menu", "menus", "panel", "paneles", "panels", "interfaz", "ui",
        ],
        HelpTopic::Plugins => &["plugin", "plugins", "complementos"],
        HelpTopic::Support => &[
            "soporte",
            "support",
            "plataformas",
            "platforms",
            "shell",
            "shells",
        ],
        HelpTopic::Credits => &["credito", "creditos", "credits", "autor", "autores"],
        HelpTopic::DarkeiserCredit => &["darkeiser003"],
        HelpTopic::ChristianCredit => &["christianlg97"],
        HelpTopic::General => &["general", "inicio", "todo", "all", "help", "ayuda"],
    }
}

pub fn build_help_text(t: &Translator, options: &HelpOptions<'_>) -> String {
    build_help_topic_text(t, options, HelpTopic::General)
}

pub fn build_help_topic_text(
    t: &Translator,
    options: &HelpOptions<'_>,
    topic: HelpTopic,
) -> String {
    let mut lines: Vec<String> = Vec::new();

    lines.push(String::new());
    lines.push(format!(
        "{HELP_TITLE_COLOR}{}{HELP_RESET} · {}",
        options.app_name,
        t.tp(
            "help.title",
            &[("shell", options.env_label.to_string())],
            "comandos añadidos a esta sesión ({shell})"
        )
    ));
    if topic != HelpTopic::General && (topic != HelpTopic::ChristianCredit || cfg!(windows)) {
        let name = if t.language == "es" {
            topic.label()
        } else {
            topic.english_label()
        };
        lines.push(format!(
            "{HELP_SECTION_COLOR}{}{HELP_RESET}",
            t.tp(
                "help.sectionLabel",
                &[("name", name.to_string())],
                "Sección: {name}"
            )
        ));
    }
    lines.push(String::new());

    if topic == HelpTopic::General || topic == HelpTopic::Packages {
        render_packages(&mut lines, t, options);
    }
    if topic == HelpTopic::General || topic == HelpTopic::Session {
        render_session(&mut lines, t, options);
    }
    if topic == HelpTopic::General || topic == HelpTopic::Internal {
        render_internal(&mut lines, t, options.app_name);
    }
    if topic == HelpTopic::General || topic == HelpTopic::Aliases {
        render_aliases(&mut lines, t, options);
    }
    if topic == HelpTopic::General || topic == HelpTopic::Library {
        render_library(&mut lines, t, options);
    }
    if topic == HelpTopic::General || topic == HelpTopic::Menus {
        render_menus(&mut lines, t);
    }
    if topic == HelpTopic::General || topic == HelpTopic::Plugins {
        render_plugins(&mut lines, t);
    }
    if topic == HelpTopic::General || topic == HelpTopic::Support {
        render_support(&mut lines, t, options);
    }
    if topic == HelpTopic::General || topic == HelpTopic::Credits {
        render_credits(&mut lines, t, cfg!(windows));
    }
    if topic == HelpTopic::DarkeiserCredit {
        render_credit(&mut lines, t, CreditKind::Darkeiser);
    }
    if topic == HelpTopic::ChristianCredit && cfg!(windows) {
        render_credit(&mut lines, t, CreditKind::Christian);
    }
    lines.push(format!(
        "{HELP_SECTION_COLOR}{}{HELP_RESET}",
        t.t("help.usage.title", "Uso de esta ayuda")
    ));
    lines.push(String::new());
    lines.push(help_row(
        syntax(t, "ayuda", "help"),
        &t.t("help.usage.full", "ayuda completa"),
    ));
    lines.push(help_row(
        syntax(t, "ayuda <seccion>", "help <section>"),
        &t.t("help.usage.only", "solo esa sección"),
    ));
    // Las secciones que entiende el argumento: valen en español y en inglés
    // (`HelpTopic::from_argument`).
    let sections = syntax(
        t,
        "paquetes, sesion, internos, alias, biblioteca, menus, plugins, soporte, creditos",
        "packages, session, internal, aliases, library, menus, plugins, support, credits",
    );
    lines.push(format!(
        "    {}",
        t.tp(
            "help.usage.sections",
            &[("list", sections.to_string())],
            "secciones: {list}"
        )
    ));

    // Ninguna fila se envuelve artificialmente: las descripciones conservan
    // su línea lógica completa y el terminal decide su desplazamiento
    // horizontal. Los saltos que quedan son solo separadores semánticos.
    let mut rendered = Vec::with_capacity(lines.len());
    for line in lines {
        rendered.push(line);
    }
    rendered.join("\r\n") + "\r\n"
}

fn section(lines: &mut Vec<String>, title: &str) {
    // Cada bloque empieza y termina separado del anterior. Así la ayuda sigue
    // siendo legible incluso cuando la consola tiene muchas columnas o una
    // fuente pequeña, sin depender del ajuste visual del terminal.
    if !matches!(lines.last(), Some(last) if last.is_empty()) {
        lines.push(String::new());
    }
    lines.push(format!("{HELP_SECTION_COLOR}> {title}{HELP_RESET}"));
    lines.push(String::new());
}

fn render_packages(lines: &mut Vec<String>, t: &Translator, options: &HelpOptions<'_>) {
    let packages_note = match options.manager_label {
        Some(manager) => t.tp(
            "help.packagesManager",
            &[("manager", manager.to_string())],
            "mismo vocabulario en todas las shells; aquí lo atiende {manager}",
        ),
        None => t.t(
            "help.packagesAuto",
            "mismo vocabulario en todas las shells; el gestor se elige al ejecutarlo",
        ),
    };
    lines.push(format!(
        "{HELP_SECTION_COLOR}> {}{HELP_RESET} — {packages_note}",
        t.t("help.packages", "Paquetes")
    ));
    lines.push(String::new());
    lines.push(help_row(
        "install <paquete>",
        &t.t("help.install", "Instala uno o varios paquetes."),
    ));
    lines.push(help_row(
        "update [paquete]",
        &t.t(
            "help.update",
            "Actualiza uno; sin argumentos actualiza todo.",
        ),
    ));
    lines.push(help_row(
        "upgrade",
        &t.t("help.upgrade", "Actualiza todo el sistema."),
    ));
    lines.push(help_row(
        "uninstall <paquete>",
        &t.t(
            "help.uninstall",
            "Desinstala. remove es un alias equivalente.",
        ),
    ));
    lines.push(help_row(
        "search <texto>",
        &t.t("help.search", "Busca paquetes sin pedir privilegios."),
    ));
    lines.push(format!(
        "    Gestor detectado: {}",
        options.manager_label.unwrap_or("automático en la shell")
    ));
    lines.push(
        "    Los comandos muestran la operación real y respetan la cancelación con Ctrl+C."
            .to_string(),
    );
    lines.push(
        "    En WSL, contenedores y PowerShell Unix se usa el gestor del entorno, no el del host."
            .to_string(),
    );
    lines.push(String::new());
}

fn render_session(lines: &mut Vec<String>, t: &Translator, options: &HelpOptions<'_>) {
    section(lines, &t.t("help.session", "Sesión"));
    lines.push(help_row(
        "clear / cls",
        &t.t("help.clear", "Limpia pantalla e historial."),
    ));
    lines.push(help_row(
        "sysinfo",
        &t.t(
            "help.sysinfo",
            "Vuelve a imprimir la información del sistema.",
        ),
    ));
    lines.push(help_row(
        "ayuda [sección]",
        &t.t("help.help", "Ayuda completa o solo una sección."),
    ));
    lines.push(help_row(
        "help [sección]",
        "Alias compatible de ayuda; acepta los mismos argumentos.",
    ));
    if options.has_nsudo {
        lines.push(help_row(
            "nsudo <comando>",
            &t.t(
                "help.nsudo",
                "Ejecuta como TrustedInstaller, con todos los privilegios.",
            ),
        ));
    }
    lines.push(
        "    Estos alias no llevan : y sí se envían a la shell actual; la aplicación solo los prepara al crear la pestaña."
            .to_string(),
    );
    lines.push(String::new());
}

/// La sintaxis de una orden lleva palabras (`<nombre>`, `[sección]`): en
/// español como siempre y en inglés en el resto, que es lo que entienden los
/// argumentos (`help packages`, `:keys tab`). No va al catálogo: en muchos
/// idiomas sería una copia del inglés.
fn syntax<'a>(t: &Translator, spanish: &'a str, english: &'a str) -> &'a str {
    if t.language == "es" {
        spanish
    } else {
        english
    }
}

fn render_internal(lines: &mut Vec<String>, t: &Translator, app_name: &str) {
    section(
        lines,
        &t.tp(
            "help.int.title",
            &[("app", app_name.to_string())],
            "Comandos internos de {app}",
        ),
    );
    lines.push(format!(
        "    {}",
        t.t(
            "help.int.intro1",
            "Empiezan por :; los procesa la aplicación y no se envían a cmd, PowerShell, bash ni a un REPL."
        )
    ));
    lines.push(format!(
        "    {}",
        t.t(
            "help.int.intro2",
            "Sirven para consultar o cambiar la interfaz, preferencias, paneles, entorno y rejilla."
        )
    ));
    let rows: Vec<(&str, String)> = vec![
        (
            syntax(t, ":help [sección]", ":help [section]"),
            t.t("help.int.help", "Muestra la ayuda completa o una sección concreta."),
        ),
        (
            ":config / :settings",
            t.t("help.int.config", "Abre Ajustes de la aplicación."),
        ),
        (
            ":reload",
            t.t(
                "help.int.reload",
                "Actualiza el inventario de entornos, shells y herramientas.",
            ),
        ),
        (
            syntax(t, ":shell [list|current|<nombre>]", ":shell [list|current|<name>]"),
            t.t(
                "help.int.shell",
                "Enumera, muestra o cambia la shell/entorno de la pestaña actual sin tocar las demás.",
            ),
        ),
        (
            syntax(t, ":repl <nombre>", ":repl <name>"),
            t.t("help.int.repl", "Abre una pestaña con el REPL detectado indicado."),
        ),
        (
            ":alias",
            t.t("help.int.alias", "Muestra la sección de alias y su vocabulario estable."),
        ),
        (
            syntax(
                t,
                ":banner hide|show|toggle <elemento>",
                ":banner hide|show|toggle <item>",
            ),
            t.t(
                "help.int.banner",
                "Activa u oculta información del banner; también admite preset compact, full y list.",
            ),
        ),
        (
            ":quick-actions on|off|toggle|list",
            t.t(
                "help.int.quickActions",
                "Orden heredada: las acciones fijadas se gestionan ahora desde el catálogo de LTools.",
            ),
        ),
        (
            ":ltools",
            t.t(
                "help.int.ltools",
                "Abre la Biblioteca para descubrir y configurar acciones de LTools.",
            ),
        ),
        (
            ":panel <settings|deps|projects|scripts|explorer|close>",
            t.t(
                "help.int.panel",
                "Abre, cierra o enumera los paneles principales sin usar el ratón.",
            ),
        ),
        (
            ":style [list|<id>]",
            t.t("help.int.theme", "Enumera o aplica un tema de interfaz."),
        ),
        (
            ":theme [list|<id>|default|style <id>]",
            t.t(
                "help.int.skin",
                "Enumera, prueba o quita (default) un tema instalable, que cambia la interfaz entera, o elige su estilo (recolor).",
            ),
        ),
        (
            ":font [list|<id>]",
            t.t("help.int.font", "Enumera o aplica una fuente de terminal."),
        ),
        (
            ":language [list|<id>]",
            t.t("help.int.language", "Enumera o cambia el idioma de la interfaz."),
        ),
        (
            syntax(
                t,
                ":terminal [list|<parámetro> <valor>]",
                ":terminal [list|<parameter> <value>]",
            ),
            t.t(
                "help.int.terminal",
                "Muestra o cambia fuente, tamaño, cursor, colores, scrollback, densidad y otros parámetros de xterm.",
            ),
        ),
        (
            syntax(
                t,
                ":set [list [texto]|<ajuste> [valor]]",
                ":set [list [text]|<setting> [value]]",
            ),
            t.t(
                "help.int.set",
                "Lista, muestra o cambia cualquier ajuste por su nombre (on/off, números, textos), con la misma validación que Ajustes.",
            ),
        ),
        (
            ":ui-scale [+|-|<80-500>|reset]",
            t.t(
                "help.int.uiScale",
                "Muestra o cambia el tamaño de toda la interfaz, lo mismo que sus atajos.",
            ),
        ),
        (
            syntax(t, ":keys [texto]", ":keys [text]"),
            t.t(
                "help.int.keys",
                "Lista los atajos de teclado con su tecla actual; con un texto, solo los que coinciden.",
            ),
        ),
        (
            ":chat",
            t.t(
                "help.int.chat",
                "Muestra u oculta el chat lateral con los agentes de IA (preguntar sin entrar en su CLI).",
            ),
        ),
        (
            ":chat pin|unpin <help|id>",
            t.t(
                "help.int.chatPin",
                "Fija o desfija un chat arriba del historial del chat; help es el chat de ayuda.",
            ),
        ),
        (
            ":panes [1|2|3|4|cycle]",
            t.t(
                "help.int.panes",
                "Muestra o cambia directamente el número de terminales visibles en la rejilla.",
            ),
        ),
        (
            ":explorer-here",
            t.t(
                "help.int.explorerHere",
                "Abre el gestor de archivos del sistema en la ruta actual de esta terminal (Windows y Linux).",
            ),
        ),
    ];
    for (command, description) in &rows {
        lines.push(help_row(command, description));
    }
    lines.push(format!(
        "    {}",
        t.tp(
            "help.int.equivalents",
            &[(
                "list",
                ":open → :panel; :env → :shell; :term → :terminal; :ajuste/:pref → :set; :layout/:grid → :panes; :zoom/:scale → :ui-scale; :shortcuts/:atajos → :keys; :open-here/:explorerhere → :explorer-here"
                    .to_string()
            )],
            "Alias equivalentes: {list}."
        )
    ));
    lines.push(format!(
        "    {}",
        t.tp(
            "help.int.examples",
            &[(
                "list",
                ":shell powershell · :panel settings · :style ocean · :terminal font-size 14 · :set actionCommandsAtOnce on · :panes 2 · :ui-scale 125 · :keys"
                    .to_string()
            )],
            "Ejemplos: {list}"
        )
    ));
    lines.push(format!(
        "    {}",
        t.t(
            "help.int.passthrough",
            "Si una línea no empieza por : (y no es un crédito reconocido), se deja intacta para que la interprete la shell."
        )
    ));
    lines.push(String::new());
}

fn render_aliases(lines: &mut Vec<String>, t: &Translator, options: &HelpOptions<'_>) {
    section(
        lines,
        &t.t("help.alias.title", "Alias y comandos compartidos"),
    );
    lines.push(format!(
        "    {}",
        t.t(
            "help.alias.intro",
            "Estos nombres se conservan entre Linux, Windows, Git Bash, WSL, PowerShell y Fish; cambia solo el comando real."
        )
    ));
    lines.push(help_row(
        &CANONICAL_ALIAS_NAMES.join(", "),
        &t.t(
            "help.alias.canonical",
            "vocabulario canónico disponible en esta shell",
        ),
    ));
    lines.push(help_row(
        "edit",
        &t.t(
            "help.alias.edit",
            "Abre el editor configurado o nano como alternativa.",
        ),
    ));
    lines.push(help_row(
        "ip",
        &t.t(
            "help.alias.ip",
            "Muestra la configuración de red del entorno.",
        ),
    ));
    lines.push(help_row(
        "ll / ls",
        &t.t(
            "help.alias.ls",
            "Lista archivos; ll incluye ocultos y detalles.",
        ),
    ));
    lines.push(help_row(
        "pwd",
        &t.t("help.alias.pwd", "Muestra la carpeta de trabajo actual."),
    ));
    lines.push(help_row(
        "install ...",
        &t.t(
            "help.alias.install",
            "Alias de paquetes; usa help paquetes.",
        ),
    ));
    if options.script_names.is_empty() {
        lines.push(help_row(
            &t.t("help.alias.scriptsLabel", "scripts Biblioteca"),
            &t.t(
                "help.alias.noScripts",
                "No hay scripts ejecutables registrados en esta sesión.",
            ),
        ));
    } else {
        lines.push(help_row(
            &options.script_names.join(", "),
            &t.t(
                "help.alias.scripts",
                "Scripts de la Biblioteca registrados en esta sesión.",
            ),
        ));
    }
    lines.push(format!(
        "    {}",
        t.t(
            "help.alias.reserved",
            "clear, cls, sysinfo, ayuda y help son comandos reservados de la aplicación."
        )
    ));
    lines.push(String::new());
}

fn render_library(lines: &mut Vec<String>, t: &Translator, options: &HelpOptions<'_>) {
    section(lines, &t.t("toolbar.scripts", "Biblioteca"));
    for line in [
        t.t(
            "help.lib.scan",
            "Escanea scripts y archivos según los filtros activos, profundidad y carpeta seleccionada.",
        ),
        t.t(
            "help.lib.favorites",
            "Favoritos conserva accesos; Ruta actual muestra el contenido del directorio de la pestaña.",
        ),
        t.t(
            "help.lib.run",
            "Un script se puede ejecutar sin argumentos para abrir su propio menú, o con parámetros extra.",
        ),
        t.t(
            "help.lib.quick",
            "Las acciones rápidas incluyen SSH, red, servicios, Docker, Kubernetes y ADB cuando la herramienta existe.",
        ),
    ] {
        lines.push(format!("    {line}"));
    }
    let names = if options.script_names.is_empty() {
        t.t("help.lib.none", "(ninguno detectado).")
    } else {
        options.script_names.join(", ")
    };
    lines.push(format!(
        "    {}",
        t.tp(
            "help.lib.registered",
            &[("names", names)],
            "Scripts registrados en esta sesión: {names}"
        )
    ));
    lines.push(String::new());
}

fn render_menus(lines: &mut Vec<String>, t: &Translator) {
    section(
        lines,
        &t.t("help.menus.title", "Menús y funciones de la aplicación"),
    );
    for line in [
        t.t(
            "help.menus.projects",
            "Proyectos: repositorios locales, GitHub y herramientas del proyecto.",
        ),
        t.t(
            "help.menus.library",
            "Biblioteca: filtros de archivos, favoritos, ejecución de scripts y acciones de LTools.",
        ),
        t.t(
            "help.menus.deps",
            "Entorno y dependencias: shells, intérpretes, lenguajes, frameworks, paquetes, editores y visores.",
        ),
        t.t(
            "help.menus.settings",
            "Ajustes: apariencia, terminal, comportamiento, exportación/importación, plugins e integración del sistema.",
        ),
        t.t(
            "help.menus.palette",
            "Paleta de comandos: todas las acciones, entornos, temas y órdenes internas, con búsqueda (:keys enseña su atajo).",
        ),
        t.t(
            "help.menus.logs",
            "Registros: tiempos de arranque, procesos, llamadas, operaciones y errores, en logs/main.log de la carpeta de datos.",
        ),
        t.t(
            "help.menus.mode",
            "Las secciones respetan la preferencia de apertura y el modo de un menú abierto a la vez.",
        ),
    ] {
        lines.push(format!("    {line}"));
    }
    lines.push(String::new());
}

fn render_plugins(lines: &mut Vec<String>, t: &Translator) {
    section(lines, "Plugins");
    for line in [
        t.t(
            "help.plugins.install",
            "Se instalan desde Ajustes -> Plugins -> Instalar plugin.json.",
        ),
        t.t(
            "help.plugins.declarative",
            "Son declarativos: añaden REPLs y tecnologías detectables, no cargan DLL, JavaScript nativo, Rust ni comandos arbitrarios.",
        ),
        t.t(
            "help.plugins.manifest",
            "El manifest usa schemaVersion, id, name, version, description y technologies con windowsExe/unixExe.",
        ),
        t.t(
            "help.plugins.lifecycle",
            "Se pueden activar, desactivar y retirar; los retirados quedan respaldados y los manifests inválidos se conservan para corregirlos.",
        ),
        t.t(
            "help.plugins.validate",
            "El formato se valida al instalar plugin.json; los límites están en la sección Plugins de la documentación del proyecto.",
        ),
    ] {
        lines.push(format!("    {line}"));
    }
    lines.push(String::new());
}

fn render_support(lines: &mut Vec<String>, t: &Translator, options: &HelpOptions<'_>) {
    section(lines, &t.t("help.support.title", "Soporte y límites"));
    for line in [
        t.t(
            "help.support.platforms",
            "Plataformas principales: Linux/LTerminal y Windows/WTerminal.",
        ),
        t.t(
            "help.support.shells",
            "Shells: Bash, Zsh, Fish, PowerShell y CMD; además WSL, Git Bash, contenedores, Android y REPLs detectados.",
        ),
        t.t(
            "help.support.managers",
            "Gestores: pacman, apt, dnf, zypper, apk, Homebrew, winget, Chocolatey y Scoop según disponibilidad.",
        ),
        t.t(
            "help.support.installable",
            "Los intérpretes, frameworks y herramientas solo aparecen como instalables si su plataforma y gestor los soportan.",
        ),
        t.tp(
            "help.support.active",
            &[("env", options.env_label.to_string())],
            "Entorno activo: {env}.",
        ),
    ] {
        lines.push(format!("    {line}"));
    }
    lines.push(String::new());
}

#[derive(Clone, Copy)]
enum CreditKind {
    Darkeiser,
    Christian,
}

fn render_credits(lines: &mut Vec<String>, t: &Translator, windows: bool) {
    render_credit(lines, t, CreditKind::Darkeiser);
    if windows {
        render_credit(lines, t, CreditKind::Christian);
    }
    lines.push(format!(
        "    {}",
        t.t(
            "help.credits.names",
            "Linux se presenta como LTerminal; Windows se presenta como WTerminal."
        )
    ));
    lines.push(String::new());
}

fn render_credit(lines: &mut Vec<String>, t: &Translator, kind: CreditKind) {
    section(lines, "Créditos");
    const DARK: &[(&str, &str)] = &[
        ("darkeiserProfile", "https://github.com/Darkeiser003"),
        (
            "terminalProject",
            "https://github.com/Darkeiser003/Terminal",
        ),
        (
            "cloudProject",
            "https://github.com/Darkeiser003/Infraestructura-Web",
        ),
    ];
    let dark_params: Vec<(&str, String)> = DARK
        .iter()
        .map(|(name, value)| (*name, (*value).to_string()))
        .collect();
    const CHRISTIAN: &[(&str, &str)] = &[
        ("christianProfile", "https://github.com/Christianlg97"),
        ("winslimStore", ""),
        ("winslimUpdate", ""),
    ];
    let christian_params: Vec<(&str, String)> = CHRISTIAN
        .iter()
        .map(|(name, value)| (*name, (*value).to_string()))
        .collect();
    let text = match kind {
        CreditKind::Darkeiser => t.tp(
            "terminal.creditDarkeiser",
            &dark_params,
            "Darkeiser003 · desarrollador de WTerminal\nGracias por visitar este proyecto. Puedes seguir el desarrollo, abrir incidencias y conocer las novedades en:\nPerfil: {darkeiserProfile}\nWTerminal: {terminalProject}\nInfraestructura-Web: {cloudProject}",
        ),
        CreditKind::Christian => {
            let translated = t.tp(
                "terminal.creditChristian",
                &christian_params,
                "Christianlg97 · WTerminal contributor\nThanks for sharing your knowledge, time and resources, especially about Windows.\nProfile: {christianProfile}",
            );
            let mut include_line = true;
            translated
                .lines()
                .take_while(|line| {
                    let include = include_line;
                    if line.contains("https://github.com/Christianlg97") {
                        include_line = false;
                    }
                    include
                })
                .collect::<Vec<_>>()
                .join("\n")
        }
    };
    for line in text.lines() {
        lines.push(format!("    {line}"));
    }
    if matches!(kind, CreditKind::Darkeiser) {
        lines.push("    LTools / WTools: https://github.com/Darkeiser003/Tools".to_string());
    }
    lines.push(String::new());
}

/// Alias "ayuda": imprime el archivo anterior. Sin archivo (temporal no
/// escribible) se cae a una línea suelta, que es mejor que nada.
fn help_alias_line(
    kind: ShellKind,
    help_path: Option<&str>,
    has_nsudo: bool,
    script_names: &[String],
    transport: Transport,
) -> String {
    let Some(help_path) = help_path else {
        let fixed = format!(
            "edit, ip, ll, ls, pwd, clear, sysinfo, ayuda, {}{}",
            PACKAGE_ALIAS_NAMES.join(", "),
            if has_nsudo { ", nsudo" } else { "" }
        );
        let scripts = if script_names.is_empty() {
            "(ninguno detectado)".to_string()
        } else {
            script_names.join(", ")
        };
        let message = format!("Alias fijos: {fixed} -- Scripts de Biblioteca: {scripts}");
        return match kind {
            ShellKind::Cmd => format!("doskey ayuda=echo {message}{DOSKEY_REST}"),
            ShellKind::Powershell => format!(
                "function ayuda {{ Write-Host {} -ForegroundColor Cyan }}",
                quote_windows_double(&message)
            ),
            ShellKind::Fish => format!(
                "function ayuda; echo '{}'; end",
                escape_single_quotes(&message, kind)
            ),
            _ => format!(
                "ayuda() {{ echo '{}'; }}",
                escape_single_quotes(&message, kind)
            ),
        };
    };

    let runner = help_runner_path(help_path, kind);
    let runner_for_shell = match kind {
        ShellKind::Cmd | ShellKind::Powershell => runner.clone(),
        _ => unix_path_for(&runner, transport),
    };

    match kind {
        ShellKind::Cmd => format!("doskey ayuda=call \"{runner_for_shell}\" $*"),
        ShellKind::Powershell => format!(
            "function ayuda {{ & '{}' @args }}",
            runner_for_shell.replace('\'', "''")
        ),
        ShellKind::Fish => format!("function ayuda; sh '{}' $argv; end", runner_for_shell),
        _ => format!("ayuda() {{ sh '{}' \"$@\"; }}", runner_for_shell),
    }
}

/// `help` es un alias de compatibilidad. La ayuda canónica se llama `ayuda`,
/// pero reservar ambos nombres sin implementar el segundo hacía que el usuario
/// recibiera «comando no encontrado» después de verlo en :help.
fn help_compat_line(kind: ShellKind, help_path: Option<&str>) -> String {
    match kind {
        ShellKind::Cmd => help_path
            .map(|path| format!("doskey help=call \"{}\" $*", help_runner_path(path, kind)))
            .unwrap_or_else(|| "doskey help=ayuda $*".to_string()),
        ShellKind::Powershell => {
            // `help` es un alias integrado de Get-Help. Set-Alias -Force es
            // necesario para que la ayuda de la aplicación gane en todas las
            // versiones de Windows PowerShell y PowerShell Core. El nombre
            // auxiliar es neutro: la marca visible ya la pone `app_name`.
            "function Show-TerminalHelp { ayuda @args }; Set-Alias -Name help -Value Show-TerminalHelp -Option AllScope -Force -Scope Global".to_string()
        }
        ShellKind::Fish => "function help; ayuda $argv; end".to_string(),
        _ => "help() { ayuda \"$@\"; }".to_string(),
    }
}

/// Un alias por script detectado. El comando de lanzamiento ya viene construido
/// por el lanzador de scripts, que es quien sabe cómo se ejecuta cada
/// extensión.
#[derive(Clone)]
pub struct ScriptAlias {
    pub alias_name: String,
    /// El comando tal y como lo escribiría el usuario, sin argumentos.
    pub launch_command: String,
}

fn script_alias_line(kind: ShellKind, alias: &ScriptAlias) -> String {
    let name = &alias.alias_name;
    let command = &alias.launch_command;
    match kind {
        ShellKind::Cmd => format!("doskey {name}={command} $*"),
        ShellKind::Powershell => format!("function {name} {{ {command} @args }}"),
        // Una función Fish conserva argumentos (`$argv`) también para comandos
        // compuestos. `alias` genera internamente una función, pero su escape
        // cambia entre versiones y distribuciones; escribirla explícita es
        // estable en Fish 3/4 y Arch/CachyOS.
        ShellKind::Fish => format!(
            "function {name}; eval '{} $argv'; end",
            escape_single_quotes(command, kind)
        ),
        _ => format!("alias {name}='{}'", escape_single_quotes(command, kind)),
    }
}

/// Nombres reservados: un script del usuario nunca puede pisarlos (perdería
/// acceso a funcionalidad básica de la terminal sin saber por qué).
fn is_reserved(name: &str) -> bool {
    const FIXED: [&str; 6] = ["nsudo", "sysinfo", "ayuda", "help", "clear", "cls"];
    FIXED.contains(&name)
        || PACKAGE_ALIAS_NAMES.contains(&name)
        || WINDOWS_ALIASES.iter().any(|(alias, _)| *alias == name)
}

/// Comprueba nombres reservados con la semántica de la shell que los va a
/// recibir. CMD y PowerShell ignoran mayúsculas al resolver comandos; permitir
/// `Clear.ps1` o `INSTALL.bat` dejaría que un script del usuario ocultase
/// `clear`/`install` en Windows. En shells POSIX se mantiene la distinción.
fn is_reserved_for(kind: ShellKind, name: &str) -> bool {
    if matches!(kind, ShellKind::Cmd | ShellKind::Powershell) {
        let normalized = name.to_ascii_lowercase();
        return is_reserved(&normalized);
    }
    is_reserved(name)
}

pub struct InitOptions<'a> {
    pub nsudo_path: Option<&'a str>,
    pub script_aliases: &'a [ScriptAlias],
    pub banner_path: Option<&'a str>,
    pub banner_clear_path: Option<&'a str>,
    pub clear_banner_flag_path: Option<&'a str>,
    pub help_path: Option<&'a str>,
    pub transport: Transport,
    pub app_name: &'a str,
    pub env_label: &'a str,
    pub manager_label: Option<&'a str>,
    pub platform: &'a str,
    pub windows_manager: Option<&'a str>,
    /// La inicialización imprime el banner una sola vez cuando es posible.
    pub initial_banner: bool,
    /// Líneas que cargan las sugerencias y colores de la línea de órdenes
    /// (`shell_assist`). Van antes del borrado y el banner iniciales: lo que
    /// impriman al cargarse queda borrado (ble.sh avisa cuando regenera su
    /// caché de `tput`) y no deja a ConPTY filas por debajo de xterm.
    pub assist_lines: &'a [String],
    /// Añade al prompt las marcas OSC 133 (`command_mark_lines`).
    pub command_marks: bool,
}

/// Hace que la shell marque con OSC 133 dónde empieza y acaba cada orden. Las
/// marcas no ocupan columnas, así que no mueven el cursor de ConPTY ni el de
/// xterm; `D` va antes de `A` porque la shell solo sabe cómo acabó una orden al
/// volver a pintar el prompt. cmd no puede dar el código de salida en su prompt.
fn command_mark_lines(kind: ShellKind) -> Vec<String> {
    let lines: &[&str] = match kind {
        ShellKind::Powershell => &[
            "if (-not $global:wtOriginalPrompt) {",
            "    $global:wtOriginalPrompt = $function:prompt",
            "    function global:prompt {",
            // `$?` lo primero, antes de que otra línea lo cambie. Tras una
            // acción de la app manda el código que dejó su marco
            // (`console_ui::PS_ACTION_CODE_VAR`): su pie y su pausa lo taparían.
            "        $wtOk = $?",
            "        $wtCode = if ($null -ne $global:wtActionCode) { $global:wtActionCode } elseif ($wtOk) { 0 } elseif ($global:LASTEXITCODE) { $global:LASTEXITCODE } else { 1 }",
            "        $global:wtActionCode = $null",
            "        $wtText = (& $global:wtOriginalPrompt) -join ''",
            "        $wtOsc = [char]27 + ']133;'",
            "        $wtEnd = [char]7",
            "        \"${wtOsc}D;${wtCode}${wtEnd}${wtOsc}A${wtEnd}${wtText}${wtOsc}B${wtEnd}\"",
            "    }",
            "}",
        ],
        ShellKind::Cmd => &[
            "if not defined PROMPT set \"PROMPT=$P$G\"",
            "set \"PROMPT=$e]133;D$e\\$e]133;A$e\\%PROMPT%$e]133;B$e\\\"",
        ],
        ShellKind::Bash => &[
            "if [ -z \"${__wt_command_marks:-}\" ]; then",
            "    __wt_command_marks=1",
            "    __wt_command_mark() { local code=$?; printf '\\033]133;D;%s\\007\\033]133;A\\007' \"$code\"; return \"$code\"; }",
            "    if [[ \"$(declare -p PROMPT_COMMAND 2>/dev/null)\" == \"declare -a\"* ]]; then",
            "        PROMPT_COMMAND=(__wt_command_mark \"${PROMPT_COMMAND[@]}\")",
            "    else",
            "        PROMPT_COMMAND=\"__wt_command_mark${PROMPT_COMMAND:+;$PROMPT_COMMAND}\"",
            "    fi",
            "    PS1=\"${PS1}\\[\\033]133;B\\007\\]\"",
            "    PS0=\"${PS0:-}\\033]133;C\\007\"",
            "fi",
        ],
        _ => &[],
    };
    lines.iter().map(|line| line.to_string()).collect()
}

pub struct InitScript {
    pub ext: &'static str,
    pub content: String,
    /// El texto de la ayuda se devuelve junto al script: quien llama ya sabe en
    /// qué ruta lo va a escribir (se la pasó como `help_path`), pero solo aquí
    /// se sabe qué scripts han llegado a registrarse de verdad.
    pub help_text: Option<String>,
    pub help_topics: Option<Vec<(String, String)>>,
    pub help_runner: Option<String>,
}

/// Deja el carácter ESC en una variable de la sesión, para que las cabeceras
/// que escribe la app puedan llevar color en cmd. El byte va escrito en el
/// propio `.cmd`: capturarlo con `echo prompt $E | cmd` costaba dos procesos
/// por pestaña, y con la CPU ocupada cada uno tardaba segundos en arrancar.
fn escape_capture_line() -> String {
    format!("set \"{}=\x1b\"", crate::console_ui::CMD_ESC_VAR)
}

/// Extensión del archivo de macros de cmd que acompaña a `init-<tab>.cmd`.
pub const CMD_MACRO_EXT: &str = "mac";

/// Saca los `doskey nombre=valor` de un init de cmd a un archivo de macros y
/// los sustituye por un único `doskey /macrofile=`. Cada `doskey` era un
/// proceso: unos 20 por pestaña, que en un equipo con la CPU ocupada (la
/// precarga de Dependencias en un portátil de 2 núcleos) retrasaban el primer
/// prompt hasta 20 s.
///
/// Dentro de un `.cmd` el `%%` llega a doskey como `%` y el `^&` como `&`; en
/// el archivo de macros no hay esa pasada, así que se escriben ya sin
/// duplicar ni escapar (`clear` une sus órdenes con `&`). Si alguna
/// macro lleva caracteres no ASCII (rutas con «ñ», por ejemplo) se devuelve
/// `None` y el init conserva sus líneas: doskey lee el archivo con la página
/// de códigos de la consola y podría estropear la ruta.
pub fn split_cmd_macros(content: &str, eol: &str, macro_path: &str) -> Option<(String, String)> {
    let mut init = Vec::new();
    let mut macros = Vec::new();
    for line in content.split(eol) {
        match line.strip_prefix("doskey ") {
            Some(definition) if !definition.starts_with('/') && definition.contains('=') => {
                if macros.is_empty() {
                    init.push(format!("doskey /macrofile=\"{macro_path}\""));
                }
                macros.push(
                    definition
                        .trim_start()
                        .replace("%%", "%")
                        .replace("^&", "&"),
                );
            }
            _ => init.push(line.to_string()),
        }
    }
    if macros.is_empty() || macros.iter().any(|line| !line.is_ascii()) {
        return None;
    }
    Some((init.join(eol), macros.join(eol) + eol))
}

/// El archivo de inicialización de una pestaña, o `None` si la shell no es de
/// ninguna familia conocida.
pub fn build_init_script(
    kind: ShellKind,
    t: &Translator,
    options: &InitOptions<'_>,
) -> Option<InitScript> {
    let format = script_format(kind)?;
    let banner_clear_path = options.banner_clear_path.or(options.banner_path);
    let initial_banner_path = options
        .initial_banner
        .then_some(banner_clear_path)
        .flatten();
    let mut lines: Vec<String> = format.header.iter().map(|line| line.to_string()).collect();

    // Las sugerencias se cargan antes de limpiar: xterm no ve la salida del
    // inicializador y recibe el banner sustituto tras el marcador, así que
    // cualquier aviso impreso después del banner movería el cursor de ConPTY
    // sin que xterm lo sepa. ble.sh, por ejemplo, escribe «updating tput
    // cache» la primera vez que se carga con un TERM nuevo, y no se puede
    // silenciar redirigiendo: guarda los descriptores que tenga al cargarse
    // para pintar la línea de órdenes. Clink, PSReadLine y ble.sh leen los
    // alias en cada orden, así que no necesitan que existan antes.
    lines.extend(options.assist_lines.iter().cloned());

    // Salvo esas sugerencias, la primera salida visible debe ser realmente la
    // primera instrucción del inicializador. Antes se registraban los alias base (y, en cmd, se
    // ejecutaba además un `cmd /d` auxiliar para capturar ESC) antes de limpiar
    // y leer el banner. En equipos con Windows Defender o perfiles de shell
    // lentos eso hacía que el cambio de shell pareciera congelado aunque el
    // PTY ya estuviese listo. La limpieza usa comandos nativos y no depende de
    // ningún alias que todavía se vaya a declarar.
    // El banner inicial se imprime aquí una sola vez, después de limpiar la
    // pantalla. `sysinfo` conserva la misma ruta para una solicitud explícita;
    // el alias de `clear` decide después si vuelve a mostrarlo consultando su
    // indicador de preferencias.
    lines.push(clear_command_with_marker(
        kind,
        initial_banner_path,
        false,
        options.transport,
        options.app_name,
        false,
    ));

    match kind {
        ShellKind::Cmd => {
            lines.push(escape_capture_line());
            for (name, value) in WINDOWS_ALIASES {
                lines.push(format!(
                    "doskey {name}={} $*",
                    cmd_alias_command(name, value)
                ));
            }
        }
        ShellKind::Powershell => {
            // En PowerShell un alias gana a una función con el mismo nombre,
            // y `ls` es un alias integrado de `Get-ChildItem`: sin quitarlo,
            // la función `ls` de WTerminal no llegaba a ejecutarse nunca.
            lines.push(POWERSHELL_FREE_LS_ALIAS.to_string());
            for (name, value) in powershell_aliases(options.platform) {
                let body = if value.contains("@args") {
                    value
                } else {
                    format!("{value} @args")
                };
                lines.push(format!("function {name} {{ {body} }}"));
            }
        }
        ShellKind::Fish => {
            for (name, value) in unix_aliases(kind) {
                lines.push(format!("alias {name} '{value}'"));
            }
        }
        _ => {
            for (name, value) in unix_aliases(kind) {
                lines.push(format!("alias {name}='{value}'"));
            }
        }
    }

    // Zsh expande alias al leer el nombre de una función. Si el perfil del
    // usuario, por ejemplo, define `update='sudo pacman -Syu'`, la declaración
    // siguiente `update() { ... }` se convierte en sintaxis inválida y deja un
    // error visible al abrir la shell. Estos nombres los administra LTerminal
    // a continuación, así que solo en Zsh quitamos sus alias previos antes de
    // declarar las funciones propias.
    if kind == ShellKind::Zsh {
        lines.push(
            "unalias clear cls sysinfo ayuda help install update upgrade uninstall remove search 2>/dev/null || true"
                .to_string(),
        );
    }

    lines.extend(clear_alias_lines(
        kind,
        options.banner_clear_path,
        options.clear_banner_flag_path,
        options.transport,
        options.app_name,
    ));

    // install / update / upgrade / uninstall / remove sobre el gestor de
    // paquetes real de este entorno.
    let language = crate::i18n::active_language();
    lines.extend(
        package_aliases::build_package_alias_lines(
            kind,
            options.platform,
            options.windows_manager,
            options.transport,
        )
        .iter()
        .map(|line| crate::packages::actions::command_in(&language, line)),
    );

    if let Some(line) = nsudo_alias_line(kind, options.nsudo_path, options.transport) {
        lines.push(line);
    }

    lines.push(sysinfo_alias_line(
        kind,
        options.banner_path,
        options.banner_clear_path,
        options.transport,
    ));

    let mut registered: Vec<String> = Vec::new();
    for alias in options.script_aliases {
        if is_reserved_for(kind, &alias.alias_name) || alias.launch_command.is_empty() {
            continue;
        }
        lines.push(script_alias_line(kind, alias));
        registered.push(alias.alias_name.clone());
    }

    lines.push(help_alias_line(
        kind,
        options.help_path,
        options.nsudo_path.is_some(),
        &registered,
        options.transport,
    ));
    lines.push(help_compat_line(kind, options.help_path));
    if options.command_marks {
        lines.extend(command_mark_lines(kind));
    }
    if matches!(kind, ShellKind::Bash | ShellKind::Zsh | ShellKind::Sh) {
        lines.push(BANNER_GAP_FUNCTION.to_string());
    }
    // El marcador de arranque va al final: hasta aquí la shell ha terminado
    // de registrar aliases y el siguiente prompt ya puede liberarse sin
    // quedar en una línea vacía durante una transición de paneles.
    lines.push(initialization_done_command(kind, options.app_name));
    // El hueco tras el banner, después del marcador (ver `banner_gap_command`).
    if initial_banner_path.is_some() {
        lines.extend(banner_gap_command(kind).map(str::to_string));
    }

    let help_options = HelpOptions {
        app_name: options.app_name,
        env_label: options.env_label,
        manager_label: options.manager_label,
        has_nsudo: options.nsudo_path.is_some(),
        script_names: &registered,
    };
    Some(InitScript {
        ext: format.ext,
        content: lines.join(format.eol) + format.eol,
        help_text: options
            .help_path
            .map(|_| build_help_topic_text(t, &help_options, HelpTopic::General)),
        help_topics: options.help_path.map(|_| {
            help_sections(cfg!(windows))
                .into_iter()
                .map(|topic| {
                    (
                        topic.file_key().to_string(),
                        build_help_topic_text(t, &help_options, topic),
                    )
                })
                .collect()
        }),
        help_runner: options
            .help_path
            .map(|path| build_help_runner(kind, path, options.transport, cfg!(windows), t)),
    })
}

/// La única línea que se teclea de verdad en la shell: cargar el archivo
/// anterior en la sesión actual (no en un proceso hijo, o los alias no
/// existirían al volver).
pub fn build_init_invocation(
    kind: ShellKind,
    init_path: &str,
    transport: Transport,
) -> Option<String> {
    script_format(kind)?;
    match kind {
        ShellKind::Cmd => Some(format!("call \"{init_path}\"")),
        ShellKind::Powershell => Some(format!(". \"{init_path}\"")),
        // fish eliminó "." en la versión 3.0: allí el comando es "source". En
        // bash/zsh/sh/WSL se usa "." porque es POSIX y existe en todas (a
        // diferencia de "source", que no está en algunas sh).
        ShellKind::Fish => Some(format!("source '{}'", unix_path_for(init_path, transport))),
        _ => Some(format!(". '{}'", unix_path_for(init_path, transport))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Carpeta con dos archivos (uno oculto) para probar `ls` de verdad.
    #[cfg(windows)]
    fn carpeta_de_prueba() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("visible.txt"), "a").unwrap();
        let oculto = dir.path().join("oculto.txt");
        std::fs::write(&oculto, "b").unwrap();
        std::process::Command::new("attrib")
            .arg("+h")
            .arg(&oculto)
            .status()
            .unwrap();
        dir
    }

    /// El `ls` de cmd con un cmd real: `-l` ya no se toma por un archivo,
    /// `-a` enseña los ocultos, `-1` da solo nombres y `/` vale en rutas.
    #[cfg(windows)]
    #[test]
    fn ls_de_cmd_entiende_las_opciones_unix_de_verdad() {
        let carpeta = carpeta_de_prueba();
        let scripts = tempfile::tempdir().unwrap();
        let helper = scripts.path().join(CMD_LS_HELPER);
        std::fs::write(&helper, cmd_ls_script()).unwrap();
        assert!(cmd_ls_script().contains("\r\n"), "cmd necesita CRLF");
        let ls = |args: &[&str]| {
            let line = format!("call \"{}\" {}", helper.display(), args.join(" "));
            use std::os::windows::process::CommandExt;
            let output = std::process::Command::new("cmd.exe")
                .args(["/d", "/c"])
                .raw_arg(&line)
                .current_dir(carpeta.path().parent().unwrap())
                .output()
                .unwrap();
            String::from_utf8_lossy(&output.stdout).to_string()
                + &String::from_utf8_lossy(&output.stderr)
        };
        let nombre = carpeta
            .path()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .to_string();
        let largo = ls(&["-l", &nombre]);
        assert!(largo.contains("visible.txt"), "{largo}");
        assert!(!largo.contains("oculto.txt"), "{largo}");
        assert!(!largo.to_lowercase().contains("no se encuentra"), "{largo}");
        assert!(!largo.to_lowercase().contains("file not found"), "{largo}");
        let todo = ls(&["-la", &nombre]);
        assert!(todo.contains("oculto.txt"), "{todo}");
        let nombres = ls(&["-1a", &format!("./{nombre}")]);
        let lineas: Vec<&str> = nombres
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        assert_eq!(lineas.len(), 2, "{nombres}");
        assert!(lineas.iter().all(|l| l.ends_with(".txt")), "{nombres}");
        // Un modificador de `dir` sigue funcionando.
        assert!(ls(&["/b", &nombre]).contains("visible.txt"));
    }

    /// La función `ls` de PowerShell en Windows PowerShell 5.1 real.
    #[cfg(windows)]
    #[test]
    fn ls_de_powershell_entiende_las_opciones_unix_y_las_propias() {
        let carpeta = carpeta_de_prueba();
        let ruta = carpeta.path().display().to_string().replace('\'', "''");
        let ls = |args: &str| {
            let script = format!(
                "{POWERSHELL_FREE_LS_ALIAS}; function ls {{ {POWERSHELL_LS_BODY} }}; ls {args} '{ruta}' | ForEach-Object {{ $_.ToString() }}"
            );
            let output = std::process::Command::new("powershell.exe")
                .args(["-NoProfile", "-NonInteractive", "-Command", &script])
                .output()
                .unwrap();
            (
                String::from_utf8_lossy(&output.stdout).to_string(),
                String::from_utf8_lossy(&output.stderr).to_string(),
            )
        };
        let (largo, error) = ls("-l");
        assert!(error.trim().is_empty(), "{error}");
        assert!(
            largo.contains("visible.txt") && !largo.contains("oculto.txt"),
            "{largo}"
        );
        let (todo, error) = ls("-la");
        assert!(error.trim().is_empty(), "{error}");
        assert!(todo.contains("oculto.txt"), "{todo}");
        // Los parámetros de PowerShell siguen intactos.
        let (propio, error) = ls("-Force");
        assert!(error.trim().is_empty(), "{error}");
        assert!(propio.contains("oculto.txt"), "{propio}");
    }

    fn options<'a>(transport: Transport) -> InitOptions<'a> {
        InitOptions {
            nsudo_path: None,
            script_aliases: &[],
            banner_path: None,
            banner_clear_path: None,
            clear_banner_flag_path: None,
            help_path: None,
            transport,
            app_name: "WTerminal",
            env_label: "cmd.exe",
            manager_label: None,
            platform: "windows",
            windows_manager: Some("winget"),
            initial_banner: true,
            assist_lines: &[],
            command_marks: false,
        }
    }

    #[test]
    fn las_marcas_de_orden_solo_van_si_estan_activadas() {
        for (kind, mark) in [
            (ShellKind::Cmd, "]133;D$e"),
            (ShellKind::Powershell, "]133;"),
            (ShellKind::Bash, "]133;D;%s"),
        ] {
            let mut opts = options(Transport::Native);
            assert!(!build(kind, &opts).content.contains(mark));
            opts.command_marks = true;
            assert!(build(kind, &opts).content.contains(mark));
        }
        let mut opts = options(Transport::Native);
        opts.command_marks = true;
        assert!(!build(ShellKind::Fish, &opts).content.contains("]133;"));
        // El prompt de PowerShell lee el código que deja el marco de una acción.
        let powershell = build(ShellKind::Powershell, &opts).content;
        assert!(powershell.contains(&format!(
            "$global:{} = $null",
            crate::console_ui::PS_ACTION_CODE_VAR
        )));
    }

    fn build(kind: ShellKind, options: &InitOptions<'_>) -> InitScript {
        build_init_script(kind, &Translator::default(), options).expect("familia conocida")
    }

    #[test]
    fn el_asistente_de_la_linea_de_ordenes_se_carga_antes_del_borrado_y_el_banner() {
        let assist = vec!["call \"C:\\clink\\clink.bat\" inject --quiet".to_string()];
        let mut opts = options(Transport::Native);
        opts.assist_lines = &assist;
        opts.banner_path = Some("C:\\tmp\\banner.txt");
        let script = build(ShellKind::Cmd, &opts);
        let lines: Vec<&str> = script.content.lines().collect();
        let inject = lines
            .iter()
            .position(|line| line.contains("inject --quiet"))
            .expect("Clink se inyecta");
        let clear = lines
            .iter()
            .position(|line| line.contains("@cls") && line.contains("banner.txt"))
            .expect("borrado y banner iniciales");
        // Lo que imprima al cargarse queda debajo del borrado: el cursor de
        // ConPTY termina donde xterm, tras el banner sustituto.
        assert!(inject < clear, "{lines:#?}");
        // El marcador de arranque sigue siendo lo último.
        assert!(lines.last().is_some_and(|line| line.contains(CLEAR_MARKER)));
        // Sin asistente no se añade nada.
        let plain = build(ShellKind::Cmd, &options(Transport::Native));
        assert!(!plain.content.contains("inject"));
    }

    #[test]
    fn ble_sh_psreadline_y_los_plugins_de_zsh_se_cargan_antes_del_banner() {
        for (kind, line) in [
            (
                ShellKind::Bash,
                "if [[ $- == *i* ]]; then source /tmp/ble.sh; fi",
            ),
            (ShellKind::Zsh, "source /tmp/zsh-autosuggestions.zsh"),
            (
                ShellKind::Powershell,
                "try { Set-PSReadLineOption -PredictionSource History } catch {}",
            ),
        ] {
            let assist = vec![line.to_string()];
            let mut opts = options(Transport::Native);
            opts.assist_lines = &assist;
            opts.banner_path = Some("/tmp/banner.txt");
            let script = build(kind, &opts);
            let assist_at = script.content.find(line).expect("línea de sugerencias");
            let banner_at = script.content.find("banner.txt").expect("banner inicial");
            assert!(assist_at < banner_at, "{kind:?}: {}", script.content);
            // Tras el marcador solo puede ir el hueco del banner.
            let mut tail = script.content.trim_end().lines().rev();
            let last = tail.next().unwrap_or_default();
            let marker = if Some(last) == banner_gap_command(kind) {
                tail.next().unwrap_or_default()
            } else {
                last
            };
            assert!(
                marker.contains(CLEAR_MARKER),
                "{kind:?}: {}",
                script.content
            );
        }
    }

    #[test]
    fn el_hueco_tras_el_banner_va_despues_del_marcador_salvo_en_cmd() {
        for kind in [
            ShellKind::Powershell,
            ShellKind::Bash,
            ShellKind::Zsh,
            ShellKind::Sh,
            ShellKind::Fish,
        ] {
            let mut opts = options(Transport::Native);
            opts.banner_path = Some("/tmp/banner.txt");
            let script = build(kind, &opts);
            let lines: Vec<&str> = script.content.trim_end().lines().collect();
            let gap = banner_gap_command(kind).unwrap();
            assert_eq!(
                lines.last().copied(),
                Some(gap),
                "{kind:?}: {}",
                script.content
            );
            assert!(lines[lines.len() - 2].contains(CLEAR_MARKER), "{kind:?}");
            // Al limpiar con el banner activado, el mismo hueco tras el banner.
            let clear = clear_command_with_toggle(
                kind,
                Some("/tmp/banner.txt"),
                Some("/tmp/flag"),
                false,
                Transport::Native,
                "App",
            );
            assert!(clear.contains(gap), "{kind:?}: {clear}");
        }
        // cmd ya deja la línea en blanco antes de cada prompt.
        let mut opts = options(Transport::Native);
        opts.banner_path = Some("C:\\tmp\\banner.txt");
        let cmd = build(ShellKind::Cmd, &opts);
        assert!(cmd
            .content
            .trim_end()
            .lines()
            .last()
            .is_some_and(|last| last.contains(CLEAR_MARKER)));
        assert_eq!(banner_gap_command(ShellKind::Cmd), None);
        // Sin banner no hay hueco que dejar.
        let plain = build(ShellKind::Powershell, &options(Transport::Native));
        assert!(
            !plain.content.trim_end().ends_with("Write-Host ''"),
            "{}",
            plain.content
        );
    }

    // ---- clear ----

    #[test]
    fn el_marcador_va_antes_del_borrado_nativo() {
        let body = clear_command(ShellKind::Cmd, None, false, Transport::Native, "App");
        let marcador = body.find(CLEAR_MARKER).unwrap();
        let cls = body.find("cls").unwrap();
        assert!(
            marcador < cls,
            "el marcador tiene que llegar primero: {body}"
        );
    }

    #[test]
    fn el_titulo_vuelve_a_su_valor_limpio_tras_borrar() {
        let body = clear_command(ShellKind::Cmd, None, false, Transport::Native, "App");
        assert!(body.ends_with("title App"));
    }

    #[test]
    fn dentro_de_una_macro_doskey_el_porcentaje_se_duplica() {
        let dentro = clear_command(ShellKind::Cmd, None, true, Transport::Native, "App");
        let fuera = clear_command(ShellKind::Cmd, None, false, Transport::Native, "App");
        assert!(dentro.contains("%%RANDOM%%"));
        assert!(fuera.contains("%RANDOM%") && !fuera.contains("%%RANDOM%%"));
        // Dentro de la macro el `&` va escapado: sin `^`, terminaría el
        // `doskey` del `.cmd`. Y nunca `$T`, que pintaba un prompt entre cada
        // orden.
        assert!(dentro.contains("^&") && !dentro.contains("$T"), "{dentro}");
        assert!(fuera.contains('&') && !fuera.contains("^&"), "{fuera}");
    }

    #[test]
    fn cmd_carga_todos_sus_alias_con_un_solo_doskey() {
        let script = build(ShellKind::Cmd, &options(Transport::Native));
        let (init, macros) =
            split_cmd_macros(&script.content, "\r\n", "C:\\temp\\macros-tab-1.mac").unwrap();
        assert_eq!(init.matches("doskey").count(), 1);
        assert!(init.contains("doskey /macrofile=\"C:\\temp\\macros-tab-1.mac\""));
        // El orden se conserva: las macros se cargan donde estaba el primer alias
        // y el marcador de arranque sigue siendo lo último.
        assert!(init.find("doskey /macrofile").unwrap() > init.find("@cls").unwrap());
        assert!(macros.lines().any(|line| line.starts_with("cls=")));
        assert!(macros.lines().any(|line| line.starts_with("ls=")));
        // Una macro sin `$*` se come el resto de la línea (`cls & dir`).
        for line in macros.lines() {
            assert!(line.contains("$*"), "{line}");
        }
        // En el archivo de macros no hay pasada de `%%` -> `%` ni de `^&` -> `&`
        // como en un .cmd.
        assert!(macros.contains("%RANDOM%") && !macros.contains("%%"));
        assert!(!init.contains("for /f"));
        let clear = macros
            .lines()
            .find(|line| line.starts_with("clear="))
            .unwrap();
        assert!(
            clear.contains('&') && !clear.contains("^&") && !clear.contains("$T"),
            "clear en una sola línea, sin prompts intermedios: {clear}"
        );
    }

    #[test]
    fn las_macros_con_rutas_no_ascii_se_quedan_en_el_init() {
        let content = "@echo off\r\ndoskey ayuda=call \"C:\\Users\\Año\\help.cmd\" $*\r\n";
        assert!(split_cmd_macros(content, "\r\n", "C:\\temp\\m.mac").is_none());
    }

    #[test]
    fn cada_limpieza_lleva_un_sufijo_distinto() {
        for (kind, marca) in [
            (ShellKind::Cmd, "%RANDOM%"),
            (ShellKind::Powershell, "(Get-Random)"),
            (ShellKind::Bash, "${RANDOM:-$$}"),
            (ShellKind::Fish, "(random)"),
        ] {
            let body = clear_command(kind, None, false, Transport::Native, "App");
            assert!(
                body.contains(marca),
                "{kind:?} sin sufijo aleatorio: {body}"
            );
        }
    }

    #[test]
    fn la_comilla_del_nombre_de_la_app_no_rompe_powershell() {
        let body = clear_command(
            ShellKind::Powershell,
            None,
            false,
            Transport::Native,
            "L'App",
        );
        assert!(body.contains("L''App"));
    }

    #[test]
    fn el_banner_de_unix_usa_la_ruta_traducida() {
        let body = clear_command(
            ShellKind::Bash,
            Some("C:\\temp\\banner.txt"),
            false,
            Transport::Wsl,
            "App",
        );
        assert!(body.contains("cat '/mnt/c/temp/banner.txt'"));
    }

    #[test]
    fn el_banner_de_windows_usa_la_ruta_tal_cual() {
        let body = clear_command(
            ShellKind::Cmd,
            Some("C:\\temp\\banner.txt"),
            false,
            Transport::Native,
            "App",
        );
        assert!(body.contains("type \"C:\\temp\\banner.txt\""));
    }

    // ---- Alias ----

    #[test]
    fn powershell_fuerza_los_alias_integrados_de_clear() {
        let script = build(ShellKind::Powershell, &options(Transport::Native));
        assert!(script
            .content
            .contains("-Option AllScope -Force -Scope Global"));
    }

    #[test]
    fn cls_existe_tambien_en_las_shells_unix() {
        let bash = build(ShellKind::Bash, &options(Transport::Native));
        assert!(bash.content.contains("cls() { clear; }"));
        let fish = build(ShellKind::Fish, &options(Transport::Native));
        assert!(fish.content.contains("function cls; clear; end"));
    }

    #[test]
    fn zsh_limpia_aliases_de_usuario_antes_de_declarar_las_funciones_de_la_app() {
        let zsh = build(ShellKind::Zsh, &options(Transport::Native));
        let unalias = zsh
            .content
            .find("unalias clear cls sysinfo ayuda help install update upgrade uninstall remove search")
            .expect("Zsh debe desactivar los alias que colisionan con funciones de la app");
        for function in [
            "clear() {",
            "cls() {",
            "sysinfo() {",
            "ayuda() {",
            "help() {",
            "install() {",
            "update() {",
            "upgrade() {",
            "uninstall() {",
            "remove() {",
            "search() {",
        ] {
            let declaration = zsh
                .content
                .find(function)
                .unwrap_or_else(|| panic!("Zsh no declara la función {function}"));
            assert!(
                unalias < declaration,
                "Zsh debe eliminar posibles alias antes de {function}"
            );
        }

        let bash = build(ShellKind::Bash, &options(Transport::Native));
        assert!(!bash.content.contains("unalias clear cls sysinfo"));
    }

    #[test]
    fn clear_reimprime_el_banner_a_traves_de_un_indicador() {
        let mut opts = options(Transport::Native);
        opts.banner_path = Some("C:\\temp\\banner.txt");
        opts.banner_clear_path = Some("C:\\temp\\bannerclear.txt");
        opts.clear_banner_flag_path = Some("C:\\temp\\clear-banner.flag");
        opts.initial_banner = false;
        let script = build(ShellKind::Cmd, &opts);
        assert!(script.content.contains("doskey clear=") && script.content.contains("doskey cls="));
        assert!(script
            .content
            .contains("if exist \"C:\\temp\\clear-banner.flag\""));
        assert!(script
            .content
            .contains("type \"C:\\temp\\bannerclear.txt\""));
        assert!(script
            .content
            .contains("doskey sysinfo=type \"C:\\temp\\bannerclear.txt\""));
    }

    #[test]
    fn todas_las_shells_reciben_el_mismo_vocabulario_canonico() {
        let cmd = build(ShellKind::Cmd, &options(Transport::Native));
        assert!(cmd
            .content
            .contains("doskey ls=call \"%WSTERM_UI%\\wt-ls.cmd\" $*"));
        assert!(cmd
            .content
            .contains("doskey ll=call \"%WSTERM_UI%\\wt-ls.cmd\" -la $*"));
        assert!(cmd.content.contains("doskey pwd=cd $*"));
        // ESC va escrito en el propio archivo: sin un cmd auxiliar por pestaña.
        assert!(cmd.content.contains("set \"WSTERM_ESC=\x1b\""));
        assert!(!cmd.content.contains("%ComSpec%"));

        let bash = build(ShellKind::Bash, &options(Transport::Native));
        assert!(bash.content.contains("alias ls='command ls'"));
        assert!(bash.content.contains("alias pwd='command pwd'"));
        assert!(bash.content.contains("alias ll='ls -alh'"));

        for name in CANONICAL_ALIAS_NAMES {
            assert!(cmd.content.contains(name), "falta {name} en cmd");
            assert!(bash.content.contains(name), "falta {name} en bash");
        }
    }

    #[test]
    fn powershell_core_en_linux_no_recibe_comandos_de_windows() {
        let mut opts = options(Transport::Native);
        opts.platform = "linux";
        let script = build(ShellKind::Powershell, &opts);
        assert!(script
            .content
            .contains("function ls { Get-ChildItem @args }"));
        assert!(script
            .content
            .contains("function pwd { Get-Location @args }"));
        assert!(!script.content.contains("function ls { dir @args }"));
    }

    #[test]
    fn powershell_sobrescribe_help_integrado() {
        let script = build(ShellKind::Powershell, &options(Transport::Native));
        assert!(script.content.contains("Set-Alias -Name help"));
        assert!(script.content.contains("-Option AllScope -Force"));
    }

    #[test]
    fn fish_usa_su_propia_sintaxis_de_alias() {
        let fish = build(ShellKind::Fish, &options(Transport::Native));
        assert!(fish.content.contains("alias edit 'nano'"));
        assert!(fish.content.contains("alias ls 'command ls'"));
        assert!(fish.content.contains("alias pwd 'command pwd'"));
        assert!(fish.content.contains("; or ifconfig"));
    }

    #[test]
    fn nsudo_solo_aparece_si_esta_en_la_maquina() {
        let mut opts = options(Transport::Native);
        assert!(!build(ShellKind::Cmd, &opts).content.contains("nsudo"));

        opts.nsudo_path = Some("C:\\Tools\\NSudoLC.exe");
        let script = build(ShellKind::Cmd, &opts);
        assert!(script
            .content
            .contains("doskey nsudo=\"C:\\Tools\\NSudoLC.exe\" -U:T -P:E $*"));
    }

    #[test]
    fn nsudo_se_llama_por_su_ruta_traducida_en_unix() {
        let mut opts = options(Transport::Wsl);
        opts.nsudo_path = Some("C:\\Tools\\NSudoLC.exe");
        let script = build(ShellKind::Bash, &opts);
        assert!(script
            .content
            .contains("alias nsudo='/mnt/c/Tools/NSudoLC.exe -U:T -P:E'"));
    }

    #[test]
    fn sin_banner_sysinfo_cae_al_comando_del_sistema() {
        assert!(
            sysinfo_alias_line(ShellKind::Cmd, None, None, Transport::Native)
                .contains("systeminfo")
        );
        assert!(
            sysinfo_alias_line(ShellKind::Bash, None, None, Transport::Native).contains("uname -a")
        );
        assert!(
            sysinfo_alias_line(ShellKind::Powershell, None, None, Transport::Native)
                .contains("Get-ComputerInfo")
        );
    }

    #[test]
    fn sysinfo_no_usa_fastfetch_ni_neofetch() {
        let line = sysinfo_alias_line(ShellKind::Bash, None, None, Transport::Native);
        assert!(!line.contains("fastfetch"), "{line}");
        assert!(!line.contains("neofetch"), "{line}");
        assert!(line.contains("uname -a"), "{line}");
    }

    #[test]
    fn sysinfo_prefiere_el_banner_que_limpia_toda_la_vista() {
        let line = sysinfo_alias_line(
            ShellKind::Bash,
            Some("C:\\temp\\banner.txt"),
            Some("C:\\temp\\bannerclear.txt"),
            Transport::Wsl,
        );
        assert!(line.contains("/mnt/c/temp/bannerclear.txt"), "{line}");
        assert!(!line.contains("/mnt/c/temp/banner.txt"), "{line}");
    }

    // ---- Scripts ----

    #[test]
    fn un_script_del_usuario_no_puede_pisar_un_nombre_reservado() {
        for reservado in ["clear", "install", "ayuda", "nsudo", "ls"] {
            assert!(
                is_reserved(reservado),
                "{reservado} debería estar reservado"
            );
        }
        assert!(!is_reserved("copiar-logs"));
    }

    #[test]
    fn los_alias_de_script_se_escriben_en_la_sintaxis_de_cada_shell() {
        let aliases = [ScriptAlias {
            alias_name: "backup".into(),
            launch_command: "powershell -NoProfile -File \"C:\\s\\backup.ps1\"".into(),
        }];
        let mut opts = options(Transport::Native);
        opts.script_aliases = &aliases;

        assert!(build(ShellKind::Cmd, &opts)
            .content
            .contains("doskey backup=powershell -NoProfile -File \"C:\\s\\backup.ps1\" $*"));
        assert!(build(ShellKind::Powershell, &opts).content.contains(
            "function backup { powershell -NoProfile -File \"C:\\s\\backup.ps1\" @args }"
        ));
        assert!(build(ShellKind::Bash, &opts)
            .content
            .contains("alias backup='"));
    }

    #[test]
    fn un_script_con_nombre_reservado_no_llega_al_archivo() {
        let aliases = [
            ScriptAlias {
                alias_name: "install".into(),
                launch_command: "cosa".into(),
            },
            ScriptAlias {
                alias_name: "propio".into(),
                launch_command: "cosa".into(),
            },
        ];
        let mut opts = options(Transport::Native);
        opts.script_aliases = &aliases;
        let script = build(ShellKind::Cmd, &opts);
        assert!(!script.content.contains("doskey install=cosa"));
        assert!(script.content.contains("doskey propio=cosa $*"));
    }

    #[test]
    fn los_alias_reservados_de_windows_no_se_pueden_saltar_con_mayusculas() {
        let aliases = [
            ScriptAlias {
                alias_name: "Clear".into(),
                launch_command: "cosa".into(),
            },
            ScriptAlias {
                alias_name: "INSTALL".into(),
                launch_command: "cosa".into(),
            },
            ScriptAlias {
                alias_name: "MiScript".into(),
                launch_command: "cosa".into(),
            },
        ];
        let mut opts = options(Transport::Native);
        opts.script_aliases = &aliases;

        let cmd = build(ShellKind::Cmd, &opts);
        assert!(!cmd.content.contains("doskey Clear=cosa"));
        assert!(!cmd.content.contains("doskey INSTALL=cosa"));
        assert!(cmd.content.contains("doskey MiScript=cosa $*"));

        let powershell = build(ShellKind::Powershell, &opts);
        assert!(!powershell.content.contains("function Clear {"));
        assert!(!powershell.content.contains("function INSTALL {"));
        assert!(powershell.content.contains("function MiScript {"));

        let bash = build(ShellKind::Bash, &opts);
        assert!(bash.content.contains("alias Clear='"));
        assert!(bash.content.contains("alias INSTALL='"));
    }

    // ---- Archivo e invocación ----

    #[test]
    fn cmd_silencia_la_ejecucion_del_archivo() {
        let script = build(ShellKind::Cmd, &options(Transport::Native));
        assert!(script.content.starts_with("@echo off\r\n"));
        assert_eq!(script.ext, "cmd");
    }

    #[test]
    fn cada_familia_tiene_su_extension_y_su_salto_de_linea() {
        assert_eq!(
            build(ShellKind::Powershell, &options(Transport::Native)).ext,
            "ps1"
        );
        assert_eq!(
            build(ShellKind::Bash, &options(Transport::Native)).ext,
            "sh"
        );
        assert_eq!(
            build(ShellKind::Fish, &options(Transport::Native)).ext,
            "fish"
        );

        assert!(build(ShellKind::Cmd, &options(Transport::Native))
            .content
            .contains("\r\n"));
        assert!(!build(ShellKind::Bash, &options(Transport::Native))
            .content
            .contains('\r'));
    }

    #[test]
    fn una_shell_sin_familia_conocida_no_recibe_inicializacion() {
        assert!(build_init_script(
            ShellKind::Android,
            &Translator::default(),
            &options(Transport::Android)
        )
        .is_none());
        assert!(build_init_script(
            ShellKind::Repl,
            &Translator::default(),
            &options(Transport::Native)
        )
        .is_none());
        assert!(build_init_invocation(ShellKind::Android, "/tmp/x", Transport::Android).is_none());
    }

    #[test]
    fn el_archivo_se_carga_en_la_sesion_actual_no_en_un_hijo() {
        assert_eq!(
            build_init_invocation(ShellKind::Cmd, "C:\\t\\init.cmd", Transport::Native),
            Some("call \"C:\\t\\init.cmd\"".to_string())
        );
        assert_eq!(
            build_init_invocation(ShellKind::Powershell, "C:\\t\\init.ps1", Transport::Native),
            Some(". \"C:\\t\\init.ps1\"".to_string())
        );
        assert_eq!(
            build_init_invocation(ShellKind::Bash, "C:\\t\\init.sh", Transport::Wsl),
            Some(". '/mnt/c/t/init.sh'".to_string())
        );
    }

    #[test]
    fn fish_usa_source_porque_ya_no_tiene_punto() {
        let invocation =
            build_init_invocation(ShellKind::Fish, "C:\\t\\init.fish", Transport::Msys).unwrap();
        assert!(invocation.starts_with("source "));
    }

    #[test]
    fn el_archivo_limpia_la_pantalla_antes_de_los_aliases_y_marca_al_final() {
        let script = build(ShellKind::Cmd, &options(Transport::Native));
        let limpieza = script
            .content
            .lines()
            .position(|line| line.contains("@cls"))
            .expect("el inicializador debe limpiar la pantalla");
        let primer_alias = script
            .content
            .lines()
            .position(|line| line.starts_with("doskey clear="))
            .expect("el inicializador debe registrar alias");
        assert!(
            limpieza < primer_alias,
            "el banner debe mostrarse antes de cargar la biblioteca"
        );
        let marcador = script
            .content
            .lines()
            .enumerate()
            .filter(|(_, line)| line.contains(CLEAR_MARKER))
            .map(|(index, _)| index)
            .last()
            .expect("el inicializador debe emitir el marcador");
        assert!(
            marcador > primer_alias,
            "el marcador confirma el final del script"
        );
    }

    #[test]
    fn el_banner_se_emite_antes_de_las_sondas_auxiliares_y_el_marcador_cierra() {
        let script = build(ShellKind::Cmd, &options(Transport::Native));
        let limpieza = script
            .content
            .find("@cls")
            .expect("el inicializador debe limpiar la pantalla");
        let captura_escape = script
            .content
            .find("set \"WSTERM_ESC=")
            .expect("cmd debe preparar la variable ESC");
        assert!(
            limpieza < captura_escape,
            "el primer banner no debe esperar al cmd auxiliar: {0}",
            script.content
        );
        let marcador = script
            .content
            .rfind(CLEAR_MARKER)
            .expect("el inicializador debe emitir el marcador");
        assert!(
            marcador > captura_escape,
            "el marcador se emite al terminar los aliases"
        );
    }

    #[test]
    fn todas_las_shells_muestran_el_banner_antes_de_los_aliases_de_scripts() {
        let aliases = [ScriptAlias {
            alias_name: "backup".into(),
            launch_command: "echo backup".into(),
        }];
        for kind in [
            ShellKind::Cmd,
            ShellKind::Powershell,
            ShellKind::Bash,
            ShellKind::Fish,
        ] {
            let mut opts = options(Transport::Native);
            opts.script_aliases = &aliases;
            let script = build(kind, &opts);
            let marker = script
                .content
                .rfind(CLEAR_MARKER)
                .expect("cada shell debe emitir el marcador");
            let alias = script
                .content
                .find("backup")
                .expect("el alias de prueba debe llegar al inicializador");
            assert!(
                marker > alias,
                "{kind:?} marca el final tras cargar el alias"
            );
        }
    }

    // ---- Ayuda ----

    #[test]
    fn sin_ruta_de_ayuda_no_se_genera_el_texto() {
        let script = build(ShellKind::Cmd, &options(Transport::Native));
        assert!(script.help_text.is_none());
        // Y el alias cae a una línea suelta en vez de leer un archivo.
        assert!(script.content.contains("doskey ayuda=echo Alias fijos:"));
    }

    #[test]
    fn con_ruta_de_ayuda_el_alias_imprime_el_archivo() {
        let mut opts = options(Transport::Native);
        opts.help_path = Some("C:\\t\\help.txt");
        let script = build(ShellKind::Cmd, &opts);
        assert!(script.help_text.is_some());
        assert!(script
            .content
            .contains("doskey ayuda=call \"C:\\t\\help.cmd\" $*"));
        assert!(script
            .help_topics
            .as_ref()
            .is_some_and(|topics| topics.len() == help_sections(cfg!(windows)).len()));
        assert!(script
            .help_runner
            .as_ref()
            .is_some_and(|runner| runner.contains("paquetes")));
    }

    #[test]
    fn la_ayuda_admite_secciones_y_no_mezcla_su_contenido() {
        let opciones = HelpOptions {
            app_name: "App",
            env_label: "bash",
            manager_label: None,
            has_nsudo: false,
            script_names: &[],
        };
        let paquetes =
            build_help_topic_text(&Translator::default(), &opciones, HelpTopic::Packages);
        assert!(paquetes.contains("install <paquete>"));
        assert!(!paquetes.contains("Desarrollador principal"));
        let internos =
            build_help_topic_text(&Translator::default(), &opciones, HelpTopic::Internal);
        assert!(internos.contains("Comandos internos de App"));
        assert!(internos.contains(":quick-actions on|off|toggle|list"));
        assert!(internos.contains(":shell [list|current|<nombre>]"));
        let internos_sin_saltos = internos
            .replace(HELP_CMD_COLOR, "")
            .replace(HELP_RESET, "")
            .chars()
            .filter(|character| !character.is_whitespace())
            .collect::<String>();
        assert!(internos_sin_saltos.contains(":terminal[list|<parámetro><valor>]"));
        assert!(
            internos_sin_saltos.contains(":panel<settings|deps|projects|scripts|explorer|close>")
        );
        let sesion = build_help_topic_text(&Translator::default(), &opciones, HelpTopic::Session);
        assert!(!sesion.contains(":banner"));
        assert!(internos.contains(":banner hide|show|toggle <elemento>"));
        assert_eq!(
            HelpTopic::from_argument(Some("help")),
            Some(HelpTopic::General)
        );
        assert_eq!(
            HelpTopic::from_argument(Some("darkeiser003")),
            Some(HelpTopic::DarkeiserCredit)
        );
        assert_eq!(
            HelpTopic::from_argument(Some("christianlg97")),
            cfg!(windows).then_some(HelpTopic::ChristianCredit)
        );
        assert_eq!(HelpTopic::from_argument(Some("frameworks")), None);
    }

    #[test]
    fn los_creditos_directos_no_mezclan_las_personas() {
        let opciones = HelpOptions {
            app_name: "App",
            env_label: "bash",
            manager_label: None,
            has_nsudo: false,
            script_names: &[],
        };
        let dark = build_help_topic_text(
            &Translator::default(),
            &opciones,
            HelpTopic::DarkeiserCredit,
        );
        assert!(dark.contains("Darkeiser003"));
        assert!(!dark.contains("Christianlg97"));
        let all = build_help_topic_text(&Translator::default(), &opciones, HelpTopic::Credits);
        assert!(all.contains("Darkeiser003"));
        assert_eq!(all.contains("Christianlg97"), cfg!(windows));
        let christian = build_help_topic_text(
            &Translator::default(),
            &opciones,
            HelpTopic::ChristianCredit,
        );
        assert_eq!(christian.contains("Christianlg97"), cfg!(windows));
        if cfg!(windows) {
            assert!(christian.contains("https://github.com/Christianlg97"));
            assert!(!christian.contains("WinSlim Center Store:"));
        }
        assert!(!christian.contains("github.com/Darkeiser003/Tools"));
        assert!(dark.contains("github.com/Darkeiser003/Tools"));
    }

    #[test]
    fn los_runners_de_ayuda_aceptan_argumentos_en_cada_shell() {
        let cmd = build_help_runner(
            ShellKind::Cmd,
            "C:\\t\\help.txt",
            Transport::Native,
            cfg!(windows),
            &Translator::default(),
        );
        assert!(cmd.contains("%topic%"));
        let powershell = build_help_runner(
            ShellKind::Powershell,
            "C:\\t\\help.txt",
            Transport::Native,
            cfg!(windows),
            &Translator::default(),
        );
        assert!(powershell.contains("param([string]$Topic)"));
        let unix = build_help_runner(
            ShellKind::Bash,
            "/tmp/help.txt",
            Transport::Native,
            cfg!(windows),
            &Translator::default(),
        );
        assert!(unix.contains("paquete|paquetes"));
    }

    #[test]
    fn el_error_del_runner_de_ayuda_respeta_el_idioma_activo() {
        let en = build_help_runner(
            ShellKind::Cmd,
            "C:\\t\\help.txt",
            Transport::Native,
            cfg!(windows),
            &Translator::new("en"),
        );
        assert!(en.contains("Help%topic%"));
        assert!(!en.contains("Ayuda"));

        let es = build_help_runner(
            ShellKind::Bash,
            "/tmp/help.txt",
            Transport::Native,
            cfg!(windows),
            &Translator::new("es"),
        );
        assert!(es.contains("Ayuda$topic"));
    }

    #[test]
    fn la_ayuda_nombra_el_gestor_concreto_cuando_se_conoce() {
        let t = Translator::default();
        let con_gestor = build_help_text(
            &t,
            &HelpOptions {
                app_name: "App",
                env_label: "cmd.exe",
                manager_label: Some("winget"),
                has_nsudo: false,
                script_names: &[],
            },
        );
        assert!(con_gestor.contains("aquí lo atiende winget"));

        let sin_gestor = build_help_text(
            &t,
            &HelpOptions {
                app_name: "App",
                env_label: "bash",
                manager_label: None,
                has_nsudo: false,
                script_names: &[],
            },
        );
        assert!(sin_gestor.contains("el gestor se elige solo al ejecutarlo"));
    }

    #[test]
    fn la_ayuda_documenta_scripts_con_nombres_concretos() {
        let nombres = vec!["uno".to_string(), "dos".to_string()];
        let texto = build_help_text(
            &Translator::default(),
            &HelpOptions {
                app_name: "App",
                env_label: "cmd.exe",
                manager_label: None,
                has_nsudo: false,
                script_names: &nombres,
            },
        );
        let etiqueta_antigua = ["(uno por ", "script)"].concat();
        assert!(!texto.contains(&etiqueta_antigua));
        assert!(texto.contains("uno, dos"));
        let texto_sin_saltos = texto.replace("\r", "").replace("\n", "").replace(" ", "");
        assert!(texto_sin_saltos.contains("ScriptsdelaBibliotecaregistradosenestasesión."));
    }

    #[test]
    fn la_ayuda_sin_scripts_dice_donde_elegirlos() {
        let texto = build_help_text(
            &Translator::default(),
            &HelpOptions {
                app_name: "App",
                env_label: "cmd.exe",
                manager_label: None,
                has_nsudo: false,
                script_names: &[],
            },
        );
        assert!(texto.contains("Biblioteca"));
    }

    #[test]
    fn la_ayuda_mantiene_comando_y_descripcion_en_una_fila_tabular() {
        let row = help_row(
            ":panel <settings|deps|projects|scripts|explorer|close>",
            "Abre, cierra o enumera los paneles principales.",
        );
        assert!(!row.contains('\n'));
        assert!(row.contains('\t'));
        assert!(row.contains(":panel <settings|deps|projects|scripts|explorer|close>"));
        assert!(row.ends_with("Abre, cierra o enumera los paneles principales."));
    }

    #[test]
    fn nsudo_solo_se_documenta_si_esta_disponible() {
        let con = build_help_text(
            &Translator::default(),
            &HelpOptions {
                app_name: "App",
                env_label: "cmd.exe",
                manager_label: None,
                has_nsudo: true,
                script_names: &[],
            },
        );
        assert!(con.contains("nsudo <comando>"));

        let sin = build_help_text(
            &Translator::default(),
            &HelpOptions {
                app_name: "App",
                env_label: "cmd.exe",
                manager_label: None,
                has_nsudo: false,
                script_names: &[],
            },
        );
        assert!(!sin.contains("nsudo <comando>"));
    }

    #[test]
    fn la_ayuda_lista_el_vocabulario_de_esta_shell() {
        let t = Translator::default();
        let windows = build_help_text(
            &t,
            &HelpOptions {
                app_name: "A",
                env_label: "cmd",
                manager_label: None,
                has_nsudo: false,
                script_names: &[],
            },
        );
        assert!(windows.contains("edit, ip, ll, ls, pwd"));

        let unix = build_help_text(
            &t,
            &HelpOptions {
                app_name: "A",
                env_label: "bash",
                manager_label: None,
                has_nsudo: false,
                script_names: &[],
            },
        );
        assert!(unix.contains("edit, ip, ll, ls, pwd"));
    }

    #[test]
    fn las_columnas_de_la_ayuda_quedan_alineadas() {
        let corta = help_row("ayuda", "Esta ayuda.");
        let larga = help_row("uninstall <paquete>", "Desinstala.");
        let visible_column = |text: &str, marker: &str| {
            let without_color = text.replace(HELP_CMD_COLOR, "").replace(HELP_RESET, "");
            without_color[..without_color.find(marker).unwrap()]
                .chars()
                .fold(0, |column, character| {
                    if character == '\t' {
                        ((column / HELP_TAB_WIDTH) + 1) * HELP_TAB_WIDTH
                    } else {
                        column + 1
                    }
                })
        };
        // Las dos descripciones empiezan en la misma columna y el separador
        // ya no depende de espacios de relleno.
        assert_eq!(
            visible_column(&corta, "Esta"),
            visible_column(&larga, "Desinstala.")
        );
        assert!(corta.contains('\t'));
        assert!(larga.contains('\t'));
    }

    #[test]
    fn la_ayuda_interna_conserva_filas_largas_para_el_scroll_horizontal() {
        let texto = build_help_topic_text(
            &Translator::default(),
            &HelpOptions {
                app_name: "App",
                env_label: "cmd.exe",
                manager_label: Some("winget"),
                has_nsudo: false,
                script_names: &[],
            },
            HelpTopic::Internal,
        );
        let sin_ansi = texto
            .replace("\x1b[1;96m", "")
            .replace("\x1b[1;93m", "")
            .replace("\x1b[1;92m", "")
            .replace(HELP_RESET, "");
        let filas_tabulares = sin_ansi
            .lines()
            .filter(|fila| fila.contains('\t'))
            .collect::<Vec<_>>();
        assert!(!filas_tabulares.is_empty());
        assert!(filas_tabulares
            .iter()
            .any(|fila| fila.contains(":panel <settings|deps|projects|scripts|explorer|close>")));
        assert!(filas_tabulares.iter().any(|fila| fila.chars().count() > 72));
    }

    #[test]
    fn la_ayuda_conserva_color_y_separacion_de_bloques() {
        let texto = build_help_text(
            &Translator::default(),
            &HelpOptions {
                app_name: "App",
                env_label: "cmd.exe",
                manager_label: Some("winget"),
                has_nsudo: false,
                script_names: &[],
            },
        );
        assert!(texto.contains("\x1b[1;96mApp\x1b[0m"));
        assert!(texto.contains("\x1b[1;93m> Paquetes\x1b[0m"));
        assert!(texto.contains("\x1b[1;92minstall <paquete>"));
        assert!(texto.contains("\r\n\r\n"));
    }

    #[test]
    fn la_ayuda_sale_en_el_idioma_de_la_interfaz_con_las_ordenes_nuevas() {
        // Hasta el 12-12 las secciones de órdenes internas, alias, Biblioteca,
        // menús, plugins y soporte salían en español en cualquier idioma.
        let opciones = HelpOptions {
            app_name: "App",
            env_label: "bash",
            manager_label: None,
            has_nsudo: false,
            script_names: &[],
        };
        let ingles = build_help_text(&Translator::new("en"), &opciones);
        for needed in [
            "App internal commands",
            ":ui-scale [+|-|<80-500>|reset]",
            ":keys [text]",
            ":shell [list|current|<name>]",
            "Using this help",
            "help <section>",
            "packages, session, internal",
            "Shared aliases and commands",
            "Support and limits",
        ] {
            assert!(ingles.contains(needed), "falta «{needed}»");
        }
        for spanish in [
            "Comandos internos",
            "Muestra la ayuda completa",
            "Uso de esta ayuda",
            "secciones:",
            "Alias equivalentes",
            "Soporte y límites",
            "Linux se presenta",
        ] {
            assert!(!ingles.contains(spanish), "sigue en español: «{spanish}»");
        }
        let espanol = build_help_text(&Translator::default(), &opciones);
        assert!(espanol.contains(":keys [texto]") && espanol.contains("Uso de esta ayuda"));
        assert!(espanol.contains(":zoom/:scale → :ui-scale"));
        let seccion = build_help_topic_text(&Translator::new("de"), &opciones, HelpTopic::Internal);
        assert!(seccion.contains("Abschnitt: internal commands"));
    }
}
