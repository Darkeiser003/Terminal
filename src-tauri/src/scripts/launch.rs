//! Construye el comando que lanza un script desde el entorno activo.
//!
//! Port de `buildLaunchCommand`, `buildCdCommand`, `environmentKindsForScript`
//! y `resolveScriptAliases` de `electron/main/scriptLauncher.js`.
//!
//! El comando resultante SIEMPRE se escribe en la terminal visible (igual que
//! el resto de acciones de la app): nunca se ejecuta nada oculto ni con
//! permisos elevados a espaldas del usuario.

use std::collections::HashMap;
use std::path::PathBuf;

use crate::environments::{ShellKind, Transport};
use crate::platform::traits::HostPlatform;
use crate::shell_paths::{to_msys_path, unix_path_for};

use super::scan::ScriptEntry;
use super::types::ScriptType;

/// Contexto de la pestaña desde la que se lanza.
#[derive(Debug, Clone, Default)]
pub struct LaunchContext {
    pub transport: Option<Transport>,
    /// Los dos extremos de la carpeta que Docker monta: qué se ve desde el host
    /// y en qué punto del contenedor aparece.
    pub host_root: Option<String>,
    pub container_root: Option<String>,
    /// El sistema donde corre la APLICACIÓN. `None` es el de la compilación,
    /// que es lo que quiere producción.
    ///
    /// Se puede fijar porque el host se selecciona al compilar: sin esto,
    /// el comportamiento de LTerminal solo se puede comprobar compilando en
    /// Linux, y justamente los casos que se equivocaban —un `.vbs` o un `.exe`
    /// ofrecidos donde no existe con qué abrirlos— son los del otro sistema.
    pub windows_host: Option<bool>,
    /// El bash de Git cuando `bash` a secas es el de WSL
    /// (`environments::git_bash_behind_wsl`).
    pub git_bash: Option<String>,
}

impl LaunchContext {
    fn transport(&self) -> Transport {
        self.transport.unwrap_or(Transport::Native)
    }

    fn is_docker(&self) -> bool {
        self.transport() == Transport::Docker
    }

    fn is_wsl(&self) -> bool {
        self.transport() == Transport::Wsl
    }

    pub(super) fn on_windows_host(&self) -> bool {
        self.windows_host
            .unwrap_or_else(|| crate::platform::host().is_windows())
    }
}

fn is_windows_family(kind: ShellKind) -> bool {
    matches!(kind, ShellKind::Cmd | ShellKind::Powershell)
}

/// Hace que el idioma elegido en WinSlim llegue también al script que se va a
/// ejecutar. Los comandos y nombres de alias siguen siendo estables; solo se
/// añade una variable de entorno que un script puede leer para traducir su
/// salida. Los identificadores válidos salen del catálogo (`es`, `en`, etc.),
/// pero se sanea aquí de todos modos porque `LaunchContext` también se usa en
/// pruebas y desde código de integración.
fn with_script_language(kind: ShellKind, command: String, language: Option<&str>) -> String {
    let Some(language) = language.map(str::trim).filter(|value| !value.is_empty()) else {
        return command;
    };
    let safe: String = language
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_'))
        .collect();
    if safe.is_empty() {
        return command;
    }
    match kind {
        ShellKind::Powershell => {
            format!(
                "$env:LTERMINAL_LANGUAGE='{}'; {}",
                safe.replace('\'', "''"),
                command
            )
        }
        ShellKind::Cmd => format!("set \"LTERMINAL_LANGUAGE={}\" && {}", safe, command),
        ShellKind::Fish => format!(
            "set -lx LTERMINAL_LANGUAGE '{}'; {}",
            safe.replace('\'', "\\'").replace('\\', "\\\\"),
            command
        ),
        _ => format!(
            "export LTERMINAL_LANGUAGE='{}'; {}",
            safe.replace('\'', "'\\''"),
            command
        ),
    }
}

/// Añade el idioma activo de WinSlim al comando que se escribe en la shell.
/// El ejecutable y sus argumentos no se traducen: los scripts reciben
/// `LTERMINAL_LANGUAGE` para que puedan escoger sus textos.
pub fn with_active_language(kind: ShellKind, command: String) -> String {
    let language = crate::i18n::active_language();
    with_script_language(kind, command, Some(&language))
}

/// Comillas al estilo Windows (cmd/PowerShell): dobles. El carácter `"` no
/// puede aparecer en un nombre de archivo de Windows, así que este escapado es
/// solo defensa en profundidad, nunca debería activarse en la práctica.
pub(super) fn q_win(path: &str) -> String {
    format!("\"{}\"", path.replace('"', "\"\""))
}

/// Las comillas simples de PowerShell: también las tipográficas, que en un
/// nombre de archivo cerrarían el texto.
const PS_SINGLE_QUOTES: [char; 5] = ['\'', '\u{2018}', '\u{2019}', '\u{201a}', '\u{201b}'];

/// Cadena literal de PowerShell entre comillas simples (sin expansión de
/// variables ni subexpresiones): la forma más segura de pasar una ruta como
/// argumento de un cmdlet como `Start-Process`.
pub(super) fn q_ps(path: &str) -> String {
    let mut quoted = String::from("'");
    for c in path.chars() {
        quoted.push(c);
        if PS_SINGLE_QUOTES.contains(&c) {
            quoted.push(c);
        }
    }
    quoted.push('\'');
    quoted
}

/// Una ruta de Windows para la shell `kind`: entre comillas dobles, como se
/// escribe a mano, salvo que lleve algo que ahí dentro se ejecuta o cambia:
/// `$(…)`, un acento grave, `!`, las comillas tipográficas de PowerShell o la
/// doble barra de una ruta de red.
fn q_windows_path(path: &str, kind: ShellKind) -> String {
    let changes = |c| matches!(c, '$' | '`' | '!' | '\u{201c}'..='\u{201e}');
    let as_typed = !path.contains(changes) && !path.starts_with(r"\\");
    match kind {
        ShellKind::Cmd => q_win(path),
        _ if as_typed => q_win(path),
        ShellKind::Powershell => q_ps(path),
        _ => q_unix(path),
    }
}

/// Una orden de cmd desde Git Bash. Va entera en una variable: Git Bash solo
/// pone comillas a lo que lleva espacios (el `&` de un nombre separaría
/// órdenes) y, si hay varias, cmd quita las de fuera.
pub(super) fn through_cmd(line: &str) -> String {
    format!("WTERMINAL_RUN={} cmd.exe //c %WTERMINAL_RUN%", q_unix(line))
}

/// Comillas al estilo POSIX (bash/zsh/sh/fish/WSL): simples, que neutralizan
/// cualquier metacaracter de shell salvo una comilla simple literal (rara en
/// nombres de archivo reales). Es componible: escapar dos veces (para anidar
/// dentro de otra cadena de comillas simples) sigue produciendo algo válido.
pub(super) fn q_unix(path: &str) -> String {
    format!("'{}'", path.replace('\'', "'\\''"))
}

fn is_windows_path(value: &str) -> bool {
    if value.starts_with("\\\\") {
        return true;
    }
    let mut chars = value.chars();
    matches!(
        (chars.next(), chars.next(), chars.next()),
        (Some(letter), Some(':'), Some('\\' | '/')) if letter.is_ascii_alphabetic()
    )
}

/// Trocea una cadena de argumentos respetando las comillas dobles, para poder
/// pasarlos uno a uno en `-ArgumentList` (donde una sola cadena con espacios
/// llegaría al script como un único argumento). Fuera de ahí los argumentos se
/// anexan tal cual: el comando se ve en la terminal antes de ejecutarse, así
/// que el usuario controla lo que se manda.
fn split_args(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    for ch in raw.chars() {
        match ch {
            '"' => {
                in_quotes = !in_quotes;
                current.push(ch);
                if !in_quotes {
                    out.push(std::mem::take(&mut current));
                }
            }
            c if c.is_whitespace() && !in_quotes => {
                if !current.is_empty() {
                    out.push(std::mem::take(&mut current));
                }
            }
            c => current.push(c),
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

/// Un texto de PowerShell que también vale dentro de `-Command "…"`: desde otra
/// shell no puede llevar comillas dobles, y las que tenga van como `[char]34`.
fn ps_text(text: &str, kind: ShellKind) -> String {
    if kind == ShellKind::Powershell || !text.contains('"') {
        return q_ps(text);
    }
    let mut parts = Vec::new();
    for (index, part) in text.split('"').enumerate() {
        if index > 0 {
            parts.push("[char]34".to_string());
        }
        if !part.is_empty() {
            parts.push(q_ps(part));
        }
    }
    format!("({})", parts.join("+"))
}

/// Un elemento de `-ArgumentList`. `Start-Process` los une con espacios sin
/// ponerles comillas: los que llevan alguno (casi cualquier carpeta de usuario)
/// las tienen que traer.
fn ps_argument(value: &str, kind: ShellKind) -> String {
    if !value.contains(char::is_whitespace) {
        return q_ps(value);
    }
    // Una barra al final se comería la comilla de cierre.
    let slash = if value.ends_with('\\') { "\\" } else { "" };
    ps_text(&format!("\"{value}{slash}\""), kind)
}

/// Los argumentos que escribe el usuario, listos para encadenarse detrás de la
/// ruta del script en `-ArgumentList`.
fn ps_arg_list(args: &str, kind: ShellKind) -> String {
    split_args(args)
        .into_iter()
        .map(|arg| format!(",{}", ps_argument(arg.trim_matches('"'), kind)))
        .collect()
}

/// Relativiza una ruta contra una raíz, con las convenciones del sistema al
/// que pertenezca la raíz. Devuelve `None` si la ruta se sale de la raíz.
fn relative_inside(root: &str, target: &str) -> Option<String> {
    let windows = is_windows_path(root) || is_windows_path(target);
    let normalize = |value: &str| {
        let replaced = if windows {
            value.replace('/', "\\")
        } else {
            value.to_string()
        };
        let trimmed = replaced.trim_end_matches(if windows { '\\' } else { '/' });
        if windows {
            trimmed.to_lowercase()
        } else {
            trimmed.to_string()
        }
    };
    let root_key = normalize(root);
    let target_key = normalize(target);
    if target_key == root_key {
        return Some(String::new());
    }
    let separator = if windows { '\\' } else { '/' };
    let prefix = format!("{root_key}{separator}");
    let rest_start = target_key.strip_prefix(&prefix)?.len();
    let original = if windows {
        target.replace('/', "\\")
    } else {
        target.to_string()
    };
    let trimmed = original.trim_end_matches(separator);
    Some(trimmed[trimmed.len() - rest_start..].to_string())
}

/// En los entornos Docker creados por la app, `/workspace` representa una
/// carpeta concreta del host. Los scripts se validan y se descubren desde el
/// host, pero dentro del contenedor deben ejecutarse con su ruta montada.
pub(super) fn path_for_execution(raw_path: &str, context: &LaunchContext) -> String {
    if !context.is_docker() {
        return raw_path.to_string();
    }
    let (Some(host_root), Some(container_root)) = (
        context.host_root.as_deref(),
        context.container_root.as_deref(),
    ) else {
        return raw_path.to_string();
    };
    match relative_inside(host_root, raw_path) {
        Some(relative) if relative.is_empty() => container_root.to_string(),
        Some(relative) => format!(
            "{}/{}",
            container_root.trim_end_matches('/'),
            relative.replace('\\', "/")
        ),
        None => raw_path.to_string(),
    }
}

struct Names {
    /// Cómo se invoca PowerShell desde esta shell.
    powershell: String,
    /// Cómo se invoca cmd.exe desde esta shell.
    cmd: String,
}

/// Shells unix corriendo SOBRE Windows (Git Bash/MSYS, o WSL con
/// interoperabilidad): pueden invocar binarios de Windows, pero WSL exige el
/// sufijo `.exe` explícito para distinguirlos de comandos Linux.
fn binary_names(kind: ShellKind, context: &LaunchContext, on_windows_host: bool) -> Names {
    let exe_suffix = if context.is_wsl() { ".exe" } else { "" };
    let powershell = if on_windows_host {
        if is_windows_family(kind) {
            "powershell".to_string()
        } else {
            format!("powershell{exe_suffix}")
        }
    } else {
        "pwsh".to_string()
    };
    let cmd = if kind == ShellKind::Cmd {
        "cmd".to_string()
    } else if exe_suffix.is_empty() {
        "cmd.exe".to_string()
    } else {
        format!("cmd{exe_suffix}")
    };
    Names { powershell, cmd }
}

/// Envuelve un comando de PowerShell (que solo debe usar comillas simples,
/// nunca dobles) para poder escribirlo desde cmd/bash/WSL vía
/// `powershell -Command "..."` sin que las comillas choquen entre sí.
fn elevate_via_powershell(kind: ShellKind, names: &Names, inner: &str) -> String {
    let changes = |c| matches!(c, '$' | '`' | '!');
    match kind {
        ShellKind::Powershell => inner.to_string(),
        // Entre comillas dobles, una shell de Unix cambia o ejecuta todo eso.
        _ if !is_windows_family(kind) && (inner.contains(changes) || inner.contains(r"\\")) => {
            format!("{} -Command {}", names.powershell, q_unix(inner))
        }
        _ => format!("{} -Command \"{inner}\"", names.powershell),
    }
}

/// Con qué shell y desde dónde se escribe la orden que recibe [`elevated`].
pub fn elevated_from(kind: ShellKind, context: &LaunchContext) -> (ShellKind, LaunchContext) {
    if !runs_on_windows(context) {
        return (kind, context.clone());
    }
    let console = LaunchContext {
        transport: Some(Transport::Native),
        ..context.clone()
    };
    (ShellKind::Cmd, console)
}

fn runs_on_windows(context: &LaunchContext) -> bool {
    context.on_windows_host() && !context.is_wsl() && !context.is_docker()
}

/// Una orden con permisos de administrador: en Windows, en su consola; en Unix,
/// con `sudo`. `line` está escrita para la shell de [`elevated_from`].
pub fn elevated(line: &str, file: &str, kind: ShellKind, context: &LaunchContext) -> String {
    if runs_on_windows(context) {
        elevated_console(line, file, kind, context)
    } else {
        format!("sudo sh -c {}", q_unix(line))
    }
}

/// La consola de administrador empieza en la carpeta del archivo (y no en
/// `System32`) y se queda abierta con el resultado.
fn elevated_console(line: &str, file: &str, kind: ShellKind, context: &LaunchContext) -> String {
    let folder = parent_of(file);
    // cmd no puede tener de carpeta una de red: `pushd` le da una letra.
    let enter = if folder.starts_with(r"\\") {
        "pushd"
    } else {
        "cd /d"
    };
    let line = with_full_program(line, &crate::path_env::outside_process_path);
    let arguments = format!("/d /s /k \"{enter} {} && {line}\"", q_win(&folder));
    elevate_via_powershell(
        kind,
        &binary_names(kind, context, true),
        &format!(
            "Start-Process cmd -Verb RunAs -ArgumentList {}",
            ps_text(&arguments, kind)
        ),
    )
}

/// Esa consola recibe el `PATH` de Windows y no el de la pestaña: el programa
/// que solo encuentra WTerminal (`packages::program_paths`) va con su ruta.
fn with_full_program(line: &str, outside: &dyn Fn(&str) -> Option<PathBuf>) -> String {
    let (call, rest) = match line.strip_prefix("call ") {
        Some(rest) => ("call ", rest),
        None => ("", line),
    };
    let end = rest.find(' ').unwrap_or(rest.len());
    let (program, args) = rest.split_at(end);
    if program.contains(['"', '\\', '/']) {
        return line.to_string();
    }
    match outside(program) {
        Some(path) => format!("{call}{}{args}", q_win(&path.to_string_lossy())),
        None => line.to_string(),
    }
}

/// El comando a escribir en la terminal para lanzar `script` desde una shell de
/// tipo `kind`, con la opción de pedir elevación a administrador.
///
/// Devuelve `None` cuando ese script no se puede lanzar desde ahí: un `.ps1` o
/// un `.exe` dentro de un contenedor Linux, por ejemplo.
pub fn build_launch_command(
    script: &ScriptEntry,
    kind: ShellKind,
    as_admin: bool,
    raw_args: &str,
    context: &LaunchContext,
) -> Option<String> {
    let on_windows_host = context.on_windows_host();
    // Todo lo que se ejecuta en una terminal comparte la consola de
    // administrador; un programa o un VBScript abre su propia ventana.
    let in_console = match script.kind {
        ScriptType::Vbscript | ScriptType::Program => false,
        // También desde una distro: los ejecuta Windows.
        ScriptType::Powershell | ScriptType::Batch => on_windows_host && !context.is_docker(),
        _ => runs_on_windows(context),
    };
    if as_admin && in_console {
        let native = LaunchContext {
            transport: Some(Transport::Native),
            ..context.clone()
        };
        let line = build_launch_command(script, ShellKind::Cmd, false, raw_args, &native)?;
        return Some(elevated_console(&line, &script.path, kind, context));
    }
    // Ojo: esto es la FAMILIA DE SINTAXIS de la shell (comillas dobles, `&`,
    // `Start-Process`), no el sistema. En Linux se puede abrir una pestaña de
    // pwsh, y ahí la sintaxis es de PowerShell pero los binarios son los de
    // Linux. Confundir las dos cosas es lo que hacía que en LTerminal, dentro
    // de pwsh, un `.py` se lanzara con `python` en vez de `python3`.
    let windows_side = is_windows_family(kind);
    let args = raw_args.trim();
    let suffix = if args.is_empty() {
        String::new()
    } else {
        format!(" {args}")
    };
    let ps_args = ps_arg_list(args, kind);
    let names = binary_names(kind, context, on_windows_host);
    let script_path = path_for_execution(&script.path, context);
    let transport = context.transport();

    match script.kind {
        ScriptType::Powershell => {
            if context.is_docker() {
                return None;
            }
            if as_admin {
                return Some(format!(
                    "sudo {} -NoProfile -File {}{suffix}",
                    names.powershell,
                    q_unix(&script_path)
                ));
            }
            Some(format!(
                "{} -NoProfile -ExecutionPolicy Bypass -File {}{suffix}",
                names.powershell,
                q_windows_path(&script_path, kind)
            ))
        }

        ScriptType::Batch => {
            if context.is_docker() {
                return None;
            }
            // Igual que el VBS: `cmd.exe` no existe en Linux ni en macOS, pero
            // el `cmd` de Wine sí, y es lo que el panel ofrece instalar.
            if !on_windows_host {
                let path = q_unix(&unix_path_for(&script_path, transport));
                return Some(format!("wine cmd /c \"$(winepath -w {path})\"{suffix}"));
            }
            match kind {
                ShellKind::Powershell => {
                    Some(format!("& {}{suffix}", q_windows_path(&script_path, kind)))
                }
                ShellKind::Cmd => Some(format!("call {}{suffix}", q_win(&script_path))),
                // bash/zsh/fish/WSL: "call" es un builtin de cmd.exe, ahí no
                // existe. Hay que delegar el .bat al propio cmd.exe (accesible
                // desde Git Bash y desde WSL vía interop), con la ruta en
                // formato Windows. Git Bash toma `/c` por la unidad C: y lo
                // cambia por `C:\`; `//c` le llega a cmd como `/c`.
                _ => {
                    let plain = |c: char| c.is_alphanumeric() || r"\/:._-".contains(c);
                    let run = if transport == Transport::Msys {
                        if !script_path.chars().all(plain) {
                            let line = through_cmd(&q_win(&script_path));
                            return Some(format!("{line}{suffix}"));
                        }
                        "//c"
                    } else {
                        "/c"
                    };
                    Some(format!(
                        "{} {run} {}{suffix}",
                        names.cmd,
                        q_windows_path(&script_path, kind)
                    ))
                }
            }
        }

        ScriptType::Vbscript => {
            if context.is_docker() {
                return None;
            }
            // Fuera de Windows no hay `wscript.exe`. Lo que sí puede haberlo es
            // Wine, que es justo lo que el panel de dependencias ofrece en
            // Linux bajo «Compatibilidad Windows · Wine · cmd.exe y VBS». La
            // ruta se convierte con `winepath`, que viene con Wine: su
            // `wscript` espera una ruta de Windows, no la de Linux.
            if !on_windows_host {
                let path = q_unix(&unix_path_for(&script_path, transport));
                return Some(format!("wine wscript \"$(winepath -w {path})\"{suffix}"));
            }
            // wscript.exe es el host de VBS sin consola (a diferencia de
            // cscript.exe). La ruta se mantiene en formato Windows aunque la
            // shell activa sea Git Bash/WSL: wscript.exe es un binario de
            // Windows y espera una ruta de Windows, no una traducida.
            if as_admin {
                return Some(elevate_via_powershell(
                    kind,
                    &names,
                    &format!(
                        "Start-Process wscript.exe -ArgumentList {}{ps_args} -Verb RunAs",
                        ps_argument(&script_path, kind)
                    ),
                ));
            }
            Some(format!(
                "wscript.exe {}{suffix}",
                q_windows_path(&script_path, kind)
            ))
        }

        ScriptType::Shell | ScriptType::Fish => {
            const ALLOWED: [&str; 5] = ["sh", "bash", "zsh", "ksh", "fish"];
            let interpreter = script.interpreter.as_deref().unwrap_or("");
            let bin = if ALLOWED.contains(&interpreter) {
                interpreter
            } else if script.kind == ScriptType::Fish {
                "fish"
            } else {
                "bash"
            };
            // Desde cmd/PowerShell se delega explícitamente al intérprete; no
            // se pueden usar chmod, comillas POSIX ni ejecutar el .sh
            // directamente.
            if windows_side {
                let translated = to_msys_path(&script_path);
                let git_bash = context.git_bash.as_deref().filter(|_| bin == "bash");
                let bin = match (git_bash, kind) {
                    (Some(path), ShellKind::Powershell) => {
                        format!("& {}", q_windows_path(path, kind))
                    }
                    (Some(path), _) => q_win(path),
                    (None, _) => bin.to_string(),
                };
                let sudo = if as_admin { "sudo " } else { "" };
                return Some(format!(
                    "{sudo}{bin} {}{suffix}",
                    q_windows_path(&translated, kind)
                ));
            }
            let run = format!(
                "{bin} {}{suffix}",
                q_unix(&unix_path_for(&script_path, transport))
            );
            Some(if as_admin { format!("sudo {run}") } else { run })
        }

        ScriptType::Java => {
            if windows_side {
                let sudo = if as_admin { "sudo " } else { "" };
                return Some(format!(
                    "{sudo}java -jar {}{suffix}",
                    q_windows_path(&script_path, kind)
                ));
            }
            let run = format!(
                "java -jar {}{suffix}",
                q_unix(&unix_path_for(&script_path, transport))
            );
            Some(if as_admin { format!("sudo {run}") } else { run })
        }

        ScriptType::Program => {
            let ext = script.ext.to_lowercase();
            let windows_program = ext == ".exe" || ext == ".com";
            if context.is_docker() && windows_program {
                return None;
            }
            if on_windows_host && ext == ".appimage" && !context.is_wsl() && !context.is_docker() {
                return None;
            }
            if windows_program && on_windows_host && as_admin {
                let arg_list = if ps_args.is_empty() {
                    String::new()
                } else {
                    format!(" -ArgumentList {}", &ps_args[1..])
                };
                return Some(elevate_via_powershell(
                    kind,
                    &names,
                    &format!(
                        "Start-Process -FilePath {}{arg_list} -Verb RunAs",
                        q_ps(&script_path)
                    ),
                ));
            }
            // Solo en una shell de Windows SOBRE Windows: una pestaña de pwsh
            // en Linux tiene sintaxis de PowerShell, pero ahí un `.exe` no se
            // lanza escribiendo su ruta.
            if windows_side && on_windows_host {
                return Some(if kind == ShellKind::Powershell {
                    format!("& {}{suffix}", q_windows_path(&script_path, kind))
                } else {
                    format!("{}{suffix}", q_win(&script_path))
                });
            }
            let path = q_unix(&unix_path_for(&script_path, transport));
            // Un `.exe` en un host que no es Windows no se ejecuta solo: sin
            // esto se escribía la ruta a pelo y la shell respondía «cannot
            // execute binary file».
            if windows_program {
                let run = format!("wine {path}{suffix}");
                return Some(if as_admin { format!("sudo {run}") } else { run });
            }
            if ext == ".appimage" {
                // Un AppImage recién descargado no suele traer permiso de
                // ejecución; darlo forma parte de lanzarlo.
                return Some(if as_admin {
                    format!("chmod +x -- {path} && sudo {path}{suffix}")
                } else {
                    format!("chmod +x -- {path} && {path}{suffix}")
                });
            }
            let run = format!("{path}{suffix}");
            Some(if as_admin { format!("sudo {run}") } else { run })
        }

        // Los intérpretes de runtime: python, node, ruby, php, perl, lua, R y
        // groovy.
        kind_of_runtime => {
            let bin = match kind_of_runtime {
                ScriptType::Python => "python",
                ScriptType::Node => "node",
                ScriptType::Ruby => "ruby",
                ScriptType::Php => "php",
                ScriptType::Perl => "perl",
                ScriptType::Lua => "lua",
                ScriptType::Rscript => "Rscript",
                ScriptType::Groovy => "groovy",
                // Lo que tiene su propia orden no pasa por aquí (`run_rule.rs`),
                // y los recursos (html, imagen, audio, vídeo) no se lanzan: se
                // abren con la aplicación del sistema.
                _ => return None,
            };
            // En Linux y macOS el binario es `python3`: `python` a secas no
            // existe en Debian ni en Fedora desde hace años. Se decide por el
            // SISTEMA, no por la shell, porque una pestaña de pwsh en LTerminal
            // caía por la rama de Windows y proponía `python`.
            let use_windows_python = on_windows_host && !context.is_wsl() && !context.is_docker();
            let bin = if bin == "python" && !use_windows_python {
                "python3"
            } else {
                bin
            };
            if windows_side && on_windows_host {
                return Some(format!(
                    "{bin} {}{suffix}",
                    q_windows_path(&script_path, kind)
                ));
            }
            let path = q_unix(&unix_path_for(&script_path, transport));
            Some(if as_admin {
                format!("sudo {bin} {path}{suffix}")
            } else {
                format!("{bin} {path}{suffix}")
            })
        }
    }
}

/// Cambia la pestaña activa a una carpeta. La ruta se traduce con las mismas
/// reglas que los scripts (WSL, Git Bash y Docker).
///
/// Con `is_directory` en falso, `target` es un ARCHIVO y se navega a la carpeta
/// que lo contiene.
pub fn build_cd_command(
    target: &str,
    kind: ShellKind,
    is_directory: bool,
    context: &LaunchContext,
) -> Option<String> {
    let mut dir = if is_directory {
        target.to_string()
    } else {
        parent_of(target)
    };

    if context.is_docker() {
        let (host_root, container_root) = (
            context.host_root.as_deref()?,
            context.container_root.as_deref()?,
        );
        let relative = relative_inside(host_root, &dir)?;
        dir = if relative.is_empty() {
            container_root.to_string()
        } else {
            format!(
                "{}/{}",
                container_root.trim_end_matches('/'),
                relative.replace('\\', "/")
            )
        };
    }

    match kind {
        ShellKind::Cmd => Some(format!("cd /d {}", q_win(&dir))),
        ShellKind::Powershell => Some(format!("Set-Location -LiteralPath {}", q_ps(&dir))),
        _ => Some(format!(
            "cd {}",
            q_unix(&unix_path_for(&dir, context.transport()))
        )),
    }
}

fn parent_of(target: &str) -> String {
    let separator = if is_windows_path(target) { '\\' } else { '/' };
    let trimmed = target.trim_end_matches(separator);
    match trimmed.rfind(separator) {
        Some(0) => separator.to_string(),
        Some(index) => trimmed[..index].to_string(),
        None => trimmed.to_string(),
    }
}

/// Con qué shells conviene abrir (o reutilizar una pestaña) para ejecutar este
/// script. Los runtimes como Python/Node se quedan en la terminal actual: no
/// son shells interactivas de la app.
pub fn environment_kinds_for_script(script: &ScriptEntry) -> Vec<ShellKind> {
    match script.kind {
        ScriptType::Powershell => vec![ShellKind::Powershell],
        ScriptType::Batch | ScriptType::Vbscript => vec![ShellKind::Cmd, ShellKind::Powershell],
        ScriptType::Fish => vec![ShellKind::Fish],
        ScriptType::Shell => match script.interpreter.as_deref().unwrap_or("bash") {
            // Fish puede invocar cualquier script POSIX; el intérprete que
            // ejecuta el archivo sigue siendo el de su extensión/shebang.
            "zsh" => vec![ShellKind::Zsh, ShellKind::Fish],
            // ksh no es una familia propia en el selector: cae a bash y sh.
            "ksh" => vec![ShellKind::Bash, ShellKind::Sh, ShellKind::Fish],
            "sh" => vec![
                ShellKind::Sh,
                ShellKind::Bash,
                ShellKind::Zsh,
                ShellKind::Fish,
            ],
            _ => vec![
                ShellKind::Bash,
                ShellKind::Sh,
                ShellKind::Zsh,
                ShellKind::Fish,
            ],
        },
        ScriptType::Program => match script.ext.to_lowercase().as_str() {
            ".exe" | ".com" => vec![ShellKind::Cmd, ShellKind::Powershell],
            ".appimage" => vec![ShellKind::Bash, ShellKind::Sh, ShellKind::Zsh],
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

fn sanitize_alias_name(raw: &str) -> String {
    let mut name: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if name.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        name.insert(0, '_');
    }
    name
}

/// Tipo de script "nativo" por familia de shell, usado para desempatar cuando
/// dos scripts distintos generarían el mismo nombre de alias (p. ej.
/// `deploy.ps1` y `deploy.sh`): gana el que coincide con la shell activa.
fn native_type_for(kind: ShellKind) -> Option<ScriptType> {
    match kind {
        ShellKind::Cmd => Some(ScriptType::Batch),
        ShellKind::Powershell => Some(ScriptType::Powershell),
        ShellKind::Bash | ShellKind::Zsh | ShellKind::Sh => Some(ScriptType::Shell),
        ShellKind::Fish => Some(ScriptType::Fish),
        ShellKind::Repl | ShellKind::Android => None,
    }
}

/// Agrupa los scripts por su nombre de alias (nombre de archivo sin ruta ni
/// extensión, saneado a caracteres válidos) y resuelve las colisiones
/// prefiriendo el tipo nativo de `kind`.
pub fn resolve_script_aliases(
    scripts: &[ScriptEntry],
    kind: ShellKind,
) -> Vec<(String, &ScriptEntry)> {
    let mut order: Vec<String> = Vec::new();
    let mut groups: HashMap<String, Vec<&ScriptEntry>> = HashMap::new();

    // CMD y PowerShell resuelven nombres sin distinguir mayúsculas. Si aquí
    // agrupamos de forma sensible a ellas, `Deploy.ps1` y `deploy.bat` llegan
    // como dos alias distintos y el segundo pisa al primero al cargar el
    // inicializador. Bash/Fish/Zsh sí conservan la distinción, por lo que solo
    // normalizamos en las dos familias de Windows.
    let windows_case_insensitive = matches!(kind, ShellKind::Cmd | ShellKind::Powershell);

    for script in scripts {
        let base = script
            .name
            .strip_suffix(&script.ext)
            .unwrap_or(&script.name);
        let alias = sanitize_alias_name(base);
        if alias.is_empty() {
            continue;
        }
        let group_key = if windows_case_insensitive {
            alias.to_ascii_lowercase()
        } else {
            alias.clone()
        };
        if !groups.contains_key(&group_key) {
            order.push(group_key.clone());
        }
        groups.entry(group_key).or_default().push(script);
    }

    let native = native_type_for(kind);
    order
        .into_iter()
        .filter_map(|group_key| {
            let candidates = groups.get(&group_key)?;
            let chosen = match native {
                Some(native) if candidates.len() > 1 => candidates
                    .iter()
                    .find(|script| script.kind == native)
                    .copied()
                    .unwrap_or(candidates[0]),
                _ => candidates[0],
            };
            // Conserva la grafía del primer archivo para no cambiar nombres
            // de alias en Unix. En Windows los nombres son insensibles a
            // mayúsculas, pero esta grafía sigue siendo válida en ambas
            // shells y hace determinista la salida.
            let alias = candidates
                .first()
                .map(|script| {
                    let base = script
                        .name
                        .strip_suffix(&script.ext)
                        .unwrap_or(&script.name);
                    sanitize_alias_name(base)
                })
                .unwrap_or(group_key);
            Some((alias, chosen))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn script(name: &str, kind: ScriptType, path: &str) -> ScriptEntry {
        let ext = name
            .rfind('.')
            .map(|i| name[i..].to_string())
            .unwrap_or_default();
        ScriptEntry {
            name: name.to_string(),
            ext,
            kind,
            category: String::new(),
            interpreter: None,
            runnable: kind.runnable(),
            openable: !kind.runnable(),
            path: path.to_string(),
            rel_dir: String::new(),
            source: "scripts".into(),
            hint: None,
        }
    }

    fn native() -> LaunchContext {
        LaunchContext::default()
    }

    /// LTerminal: la app corriendo en Linux o macOS. Fijar el host permite
    /// comprobar aquí lo que si no habría que compilar en Linux para ver.
    fn lterminal() -> LaunchContext {
        LaunchContext {
            windows_host: Some(false),
            ..Default::default()
        }
    }

    /// LTerminal: la app corriendo en Windows.
    fn winslim() -> LaunchContext {
        LaunchContext {
            windows_host: Some(true),
            ..Default::default()
        }
    }

    // ---- Cada sistema con lo suyo ----

    /// En LTerminal un `.vbs` o un `.bat` no se lanzan con `wscript.exe` ni con
    /// `cmd.exe`: ahí no existen. Se pasan por Wine, que es lo que el panel de
    /// dependencias ofrece instalar bajo «Compatibilidad Windows».
    #[test]
    fn en_lterminal_los_scripts_de_windows_van_por_wine() {
        let vbs = script("a.vbs", ScriptType::Vbscript, "/home/ana/a.vbs");
        let cmd = build_launch_command(&vbs, ShellKind::Bash, false, "", &lterminal()).unwrap();
        assert!(cmd.starts_with("wine wscript "), "{cmd}");
        assert!(!cmd.contains("wscript.exe"), "{cmd}");

        let bat = script("a.bat", ScriptType::Batch, "/home/ana/a.bat");
        let cmd = build_launch_command(&bat, ShellKind::Bash, false, "", &lterminal()).unwrap();
        assert!(cmd.starts_with("wine cmd /c "), "{cmd}");
        assert!(!cmd.contains("cmd.exe"), "{cmd}");

        let exe = script("app.exe", ScriptType::Program, "/home/ana/app.exe");
        let cmd = build_launch_command(&exe, ShellKind::Bash, false, "", &lterminal()).unwrap();
        assert_eq!(cmd, "wine '/home/ana/app.exe'");
    }

    /// Y en Windows siguen yendo con lo del sistema, sin rastro de Wine.
    #[test]
    fn en_winslim_los_scripts_de_windows_van_con_lo_del_sistema() {
        let vbs = script("a.vbs", ScriptType::Vbscript, "C:\\s\\a.vbs");
        let cmd = build_launch_command(&vbs, ShellKind::Cmd, false, "", &winslim()).unwrap();
        assert!(cmd.starts_with("wscript.exe "), "{cmd}");
        assert!(!cmd.contains("wine"), "{cmd}");

        let exe = script("app.exe", ScriptType::Program, "C:\\s\\app.exe");
        let cmd = build_launch_command(&exe, ShellKind::Cmd, false, "", &winslim()).unwrap();
        assert!(!cmd.contains("wine"), "{cmd}");
    }

    /// Una pestaña de pwsh en Linux tiene sintaxis de PowerShell pero binarios
    /// de Linux. Antes caía por la rama de Windows y proponía `python`, que en
    /// Debian y Fedora no existe desde hace años.
    #[test]
    fn en_lterminal_pwsh_usa_los_binarios_de_linux() {
        let py = script("a.py", ScriptType::Python, "/home/ana/a.py");
        let cmd =
            build_launch_command(&py, ShellKind::Powershell, false, "", &lterminal()).unwrap();
        assert!(cmd.starts_with("python3 "), "{cmd}");

        let exe = script("app.exe", ScriptType::Program, "/home/ana/app.exe");
        let cmd =
            build_launch_command(&exe, ShellKind::Powershell, false, "", &lterminal()).unwrap();
        assert!(cmd.starts_with("wine "), "{cmd}");
    }

    /// En Windows, Git Bash sigue usando el Python de Windows (`python`), que
    /// es el que instala el propio panel.
    #[test]
    fn en_winslim_git_bash_usa_el_python_de_windows() {
        let py = script("a.py", ScriptType::Python, "C:\\s\\a.py");
        let cmd = build_launch_command(&py, ShellKind::Bash, false, "", &winslim()).unwrap();
        assert!(cmd.starts_with("python "), "{cmd}");
        assert!(!cmd.starts_with("python3 "), "{cmd}");
    }

    // ---- Comillas ----

    #[test]
    fn cada_familia_entrecomilla_a_su_manera() {
        assert_eq!(
            q_win("C:\\Mis Scripts\\a.ps1"),
            "\"C:\\Mis Scripts\\a.ps1\""
        );
        assert_eq!(q_ps("no'obvio"), "'no''obvio'");
        assert_eq!(q_unix("no'obvio"), "'no'\\''obvio'");
    }

    // ---- PowerShell · solo Windows ----
    // Los .ps1 y la elevación con Start-Process son propios de Windows. En Linux
    // el equivalente es lanzar un .sh con bash y elevar con sudo.

    #[cfg(windows)]
    mod windows_only {
        use super::*;

        #[test]
        fn un_ps1_se_lanza_saltandose_la_politica_de_ejecucion() {
            let s = script("a.ps1", ScriptType::Powershell, "C:\\s\\a.ps1");
            let cmd =
                build_launch_command(&s, ShellKind::Powershell, false, "", &native()).unwrap();
            assert_eq!(
                cmd,
                "powershell -NoProfile -ExecutionPolicy Bypass -File \"C:\\s\\a.ps1\""
            );
        }

        #[test]
        fn como_administrador_se_usa_start_process_con_runas() {
            let s = script("a.ps1", ScriptType::Powershell, "C:\\s\\a.ps1");
            let cmd = build_launch_command(&s, ShellKind::Powershell, true, "", &native()).unwrap();
            assert_eq!(
                cmd,
                r#"Start-Process cmd -Verb RunAs -ArgumentList '/d /s /k "cd /d "C:\s" && powershell -NoProfile -ExecutionPolicy Bypass -File "C:\s\a.ps1""'"#
            );
        }

        #[test]
        fn desde_cmd_la_elevacion_se_envuelve_en_un_command() {
            let s = script("a.ps1", ScriptType::Powershell, "C:\\s\\a.ps1");
            let cmd = build_launch_command(&s, ShellKind::Cmd, true, "", &native()).unwrap();
            assert!(cmd.starts_with("powershell -Command \""));
            assert!(cmd.ends_with('"'));
        }

        #[test]
        fn un_bat_usa_call_en_cmd_y_el_operador_de_llamada_en_powershell() {
            let s = script("a.bat", ScriptType::Batch, "C:\\s\\a.bat");
            assert_eq!(
                build_launch_command(&s, ShellKind::Cmd, false, "", &native()).unwrap(),
                "call \"C:\\s\\a.bat\""
            );
            assert_eq!(
                build_launch_command(&s, ShellKind::Powershell, false, "", &native()).unwrap(),
                "& \"C:\\s\\a.bat\""
            );
        }

        /// 25-12: el nombre del archivo llegaba a ejecutarse.
        #[test]
        fn un_nombre_de_archivo_no_ejecuta_nada_en_ninguna_shell() {
            let git_bash = LaunchContext {
                transport: Some(Transport::Msys),
                ..Default::default()
            };
            let line = |path: &str, script_type, kind, context: &LaunchContext| {
                let entry = script("x", script_type, path);
                build_launch_command(&entry, kind, false, "", context).unwrap()
            };
            let (bash, powershell) = (ShellKind::Bash, ShellKind::Powershell);
            assert_eq!(
                line(r"C:\s\a&calc.bat", ScriptType::Batch, bash, &git_bash),
                r#"WTERMINAL_RUN='"C:\s\a&calc.bat"' cmd.exe //c %WTERMINAL_RUN%"#
            );
            assert_eq!(
                line(r"C:\s\$(calc).vbs", ScriptType::Vbscript, bash, &git_bash),
                r"wscript.exe 'C:\s\$(calc).vbs'"
            );
            assert_eq!(
                line(
                    r"C:\s\$(calc).bat",
                    ScriptType::Batch,
                    powershell,
                    &native()
                ),
                r"& 'C:\s\$(calc).bat'"
            );
            assert_eq!(
                line(
                    r"C:\s\$(calc).py",
                    ScriptType::Python,
                    powershell,
                    &native()
                ),
                r"python 'C:\s\$(calc).py'"
            );
            // PowerShell cierra también con las comillas tipográficas.
            assert_eq!(
                line(
                    "C:\\s\\\u{201d};calc;\u{2019}.py",
                    ScriptType::Python,
                    powershell,
                    &native()
                ),
                "python 'C:\\s\\\u{201d};calc;\u{2019}\u{2019}.py'"
            );
            // En una ruta de red, bash se comía una barra.
            assert_eq!(
                line(r"\\srv\c\a.vbs", ScriptType::Vbscript, bash, &git_bash),
                r"wscript.exe '\\srv\c\a.vbs'"
            );
        }

        #[test]
        fn desde_una_shell_unix_un_bat_se_delega_a_cmd_exe() {
            let s = script("a.bat", ScriptType::Batch, "C:\\s\\a.bat");
            let cmd = build_launch_command(&s, ShellKind::Bash, false, "", &native()).unwrap();
            assert_eq!(cmd, "cmd.exe /c \"C:\\s\\a.bat\"");
            let git_bash = LaunchContext {
                transport: Some(Transport::Msys),
                ..Default::default()
            };
            let cmd = build_launch_command(&s, ShellKind::Bash, false, "", &git_bash).unwrap();
            assert_eq!(cmd, "cmd.exe //c \"C:\\s\\a.bat\"");
        }

        #[test]
        fn dentro_de_wsl_los_binarios_de_windows_llevan_exe() {
            let s = script("a.bat", ScriptType::Batch, "C:\\s\\a.bat");
            let context = LaunchContext {
                transport: Some(Transport::Wsl),
                ..Default::default()
            };
            let cmd = build_launch_command(&s, ShellKind::Bash, false, "", &context).unwrap();
            assert!(cmd.starts_with("cmd.exe /c "));
        }
    }

    // ---- Equivalentes Linux ----
    // Las mismas responsabilidades (lanzar script, elevar, wrapper de shell)
    // pero con las herramientas de Linux: bash, sudo y rutas POSIX.

    #[cfg(not(windows))]
    mod linux_equivalent {
        use super::*;

        #[test]
        fn un_sh_se_lanza_con_bash() {
            let s = script("a.sh", ScriptType::Shell, "/home/ana/a.sh");
            let cmd = build_launch_command(&s, ShellKind::Bash, false, "", &native()).unwrap();
            assert_eq!(cmd, "bash '/home/ana/a.sh'");
        }

        #[test]
        fn como_administrador_se_usa_sudo() {
            let s = script("a.sh", ScriptType::Shell, "/home/ana/a.sh");
            let cmd = build_launch_command(&s, ShellKind::Bash, true, "", &native()).unwrap();
            assert_eq!(cmd, "sudo bash '/home/ana/a.sh'");
        }

        #[test]
        fn como_administrador_en_fish_se_usa_sudo() {
            let s = script("a.fish", ScriptType::Fish, "/home/ana/a.fish");
            let cmd = build_launch_command(&s, ShellKind::Fish, true, "", &native()).unwrap();
            assert_eq!(cmd, "sudo fish '/home/ana/a.fish'");
        }

        #[test]
        fn un_sh_desde_bash_y_desde_fish_usa_bash() {
            // Un .sh se lanza con bash tanto desde bash como desde fish: el
            // intérpreto lo marca el tipo de script, no la shell que lo invoca.
            let s = script("a.sh", ScriptType::Shell, "/home/ana/a.sh");
            assert_eq!(
                build_launch_command(&s, ShellKind::Bash, false, "", &native()).unwrap(),
                "bash '/home/ana/a.sh'"
            );
            assert_eq!(
                build_launch_command(&s, ShellKind::Fish, false, "", &native()).unwrap(),
                "bash '/home/ana/a.sh'"
            );
        }

        #[test]
        fn en_ruta_unix_no_hay_exe_de_windows() {
            let s = script("a.sh", ScriptType::Shell, "/home/ana/a.sh");
            let cmd = build_launch_command(&s, ShellKind::Bash, false, "", &native()).unwrap();
            assert!(!cmd.contains("cmd.exe"), "{cmd}");
            assert!(cmd.contains("/home/ana/a.sh"), "{cmd}");
        }
    }

    // ---- Shell ----

    #[test]
    fn un_sh_usa_el_interprete_de_su_shebang() {
        let mut s = script("a.sh", ScriptType::Shell, "/home/ana/a.sh");
        s.interpreter = Some("zsh".into());
        let cmd = build_launch_command(&s, ShellKind::Bash, false, "", &native()).unwrap();
        assert!(cmd.starts_with("zsh '"));
    }

    #[test]
    fn un_interprete_desconocido_cae_a_bash() {
        let mut s = script("a.sh", ScriptType::Shell, "/home/ana/a.sh");
        s.interpreter = Some("intruso; rm -rf /".into());
        let cmd = build_launch_command(&s, ShellKind::Bash, false, "", &native()).unwrap();
        assert!(cmd.starts_with("bash '"), "{cmd}");
    }

    /// 25-12: con WSL instalado, `bash` es el suyo y no encuentra `/c/…`.
    #[cfg(windows)]
    #[test]
    fn con_wsl_instalado_un_bash_se_ejecuta_con_el_de_git() {
        let context = LaunchContext {
            git_bash: Some(r"C:\Program Files\Git\bin\bash.exe".into()),
            ..native()
        };
        let mut entry = script("a.bash", ScriptType::Shell, r"C:\s\a.bash");
        entry.interpreter = Some("bash".into());
        let line = |entry: &ScriptEntry, kind, as_admin| {
            build_launch_command(entry, kind, as_admin, "", &context).unwrap()
        };
        assert_eq!(
            line(&entry, ShellKind::Cmd, false),
            r#""C:\Program Files\Git\bin\bash.exe" "/c/s/a.bash""#
        );
        assert_eq!(
            line(&entry, ShellKind::Powershell, false),
            r#"& "C:\Program Files\Git\bin\bash.exe" "/c/s/a.bash""#
        );
        // En la consola de administrador, que es un cmd, el mismo.
        assert!(line(&entry, ShellKind::Powershell, true)
            .contains(r#"&& "C:\Program Files\Git\bin\bash.exe" "/c/s/a.bash""#));
        entry.interpreter = Some("zsh".into());
        assert_eq!(line(&entry, ShellKind::Cmd, false), r#"zsh "/c/s/a.bash""#);
    }

    #[test]
    fn desde_cmd_un_sh_se_delega_al_interprete_con_ruta_msys() {
        let s = script("a.sh", ScriptType::Shell, "C:\\s\\a.sh");
        let cmd = build_launch_command(&s, ShellKind::Cmd, false, "", &native()).unwrap();
        assert_eq!(cmd, "bash \"/c/s/a.sh\"");
    }

    #[test]
    fn en_unix_la_elevacion_es_sudo() {
        let s = script("a.sh", ScriptType::Shell, "/home/ana/a.sh");
        let cmd = build_launch_command(&s, ShellKind::Bash, true, "", &lterminal()).unwrap();
        assert!(cmd.starts_with("sudo bash '"));
    }

    // ---- Runtimes ----

    #[test]
    fn python_es_python3_en_wsl_y_python_en_git_bash() {
        let s = script("a.py", ScriptType::Python, "C:\\s\\a.py");
        let wsl = LaunchContext {
            transport: Some(Transport::Wsl),
            ..Default::default()
        };
        assert!(build_launch_command(&s, ShellKind::Bash, false, "", &wsl)
            .unwrap()
            .starts_with("python3 "));

        let msys = LaunchContext {
            transport: Some(Transport::Msys),
            ..Default::default()
        };
        let cmd = build_launch_command(&s, ShellKind::Bash, false, "", &msys).unwrap();
        if cfg!(windows) {
            assert!(cmd.starts_with("python "), "{cmd}");
        } else {
            assert!(cmd.starts_with("python3 "), "{cmd}");
        }
    }

    #[test]
    fn el_idioma_se_expone_a_los_scripts_sin_traducir_el_comando() {
        assert_eq!(
            with_script_language(ShellKind::Powershell, "& script.ps1".into(), Some("en")),
            "$env:LTERMINAL_LANGUAGE='en'; & script.ps1"
        );
        assert_eq!(
            with_script_language(ShellKind::Cmd, "call script.cmd".into(), Some("es")),
            "set \"LTERMINAL_LANGUAGE=es\" && call script.cmd"
        );
        assert_eq!(
            with_script_language(ShellKind::Bash, "bash script.sh".into(), Some("fr")),
            "export LTERMINAL_LANGUAGE='fr'; bash script.sh"
        );
        assert_eq!(
            with_script_language(ShellKind::Fish, "fish script.fish".into(), Some("de")),
            "set -lx LTERMINAL_LANGUAGE 'de'; fish script.fish"
        );
    }

    #[test]
    fn el_identificador_de_idioma_no_permite_inyeccion_de_shell() {
        assert_eq!(
            with_script_language(
                ShellKind::Bash,
                "bash script.sh".into(),
                Some("en; rm -rf /"),
            ),
            "export LTERMINAL_LANGUAGE='enrm-rf'; bash script.sh"
        );
    }

    #[test]
    fn los_argumentos_se_anexan_tal_cual() {
        let s = script("a.py", ScriptType::Python, "/s/a.py");
        let cmd =
            build_launch_command(&s, ShellKind::Bash, false, "  --verbose x  ", &native()).unwrap();
        assert!(cmd.ends_with(" --verbose x"));
    }

    #[test]
    fn en_argumentlist_cada_argumento_va_por_separado() {
        let list = |args: &str| ps_arg_list(args, ShellKind::Powershell);
        assert_eq!(list("uno dos"), ",'uno','dos'");
        // Lo entrecomillado es un solo argumento y le llega así al programa:
        // `Start-Process` no pone las comillas.
        assert_eq!(list("\"con espacios\" otro"), ",'\"con espacios\"','otro'");
        assert_eq!(list(r#""C:\mi carpeta\""#), r#",'"C:\mi carpeta\\"'"#);
        assert_eq!(list(""), "");
        // Dentro de `-Command "…"` no puede haber comillas dobles.
        assert_eq!(
            ps_arg_list("\"con espacios\" otro", ShellKind::Cmd),
            ",([char]34+'con espacios'+[char]34),'otro'"
        );
    }

    #[test]
    fn un_texto_con_comillas_se_puede_escribir_dentro_de_otras() {
        let cmd = |text: &str| ps_text(text, ShellKind::Cmd);
        assert_eq!(cmd("sin comillas"), "'sin comillas'");
        assert_eq!(cmd("\"a\""), "([char]34+'a'+[char]34)");
        assert_eq!(cmd("a \"b\" c"), "('a '+[char]34+'b'+[char]34+' c')");
        assert_eq!(
            cmd("\"a \"b\"\""),
            "([char]34+'a '+[char]34+'b'+[char]34+[char]34)"
        );
        assert_eq!(cmd("g++ \"b\""), "('g++ '+[char]34+'b'+[char]34)");
        assert_eq!(ps_text("\"a\"", ShellKind::Powershell), "'\"a\"'");
    }

    // ---- Docker ----

    #[test]
    fn en_un_contenedor_no_se_lanzan_scripts_de_windows() {
        let context = LaunchContext {
            transport: Some(Transport::Docker),
            windows_host: None,
            host_root: Some("C:\\Users\\Ana".into()),
            container_root: Some("/workspace".into()),
            git_bash: None,
        };
        for kind in [
            ScriptType::Powershell,
            ScriptType::Batch,
            ScriptType::Vbscript,
        ] {
            let s = script("a.x", kind, "C:\\Users\\Ana\\a.x");
            assert_eq!(
                build_launch_command(&s, ShellKind::Bash, false, "", &context),
                None
            );
        }
    }

    #[test]
    fn en_un_contenedor_la_ruta_se_traduce_a_la_carpeta_montada() {
        let context = LaunchContext {
            transport: Some(Transport::Docker),
            windows_host: None,
            host_root: Some("C:\\Users\\Ana".into()),
            container_root: Some("/workspace".into()),
            git_bash: None,
        };
        let s = script("a.sh", ScriptType::Shell, "C:\\Users\\Ana\\proyecto\\a.sh");
        let cmd = build_launch_command(&s, ShellKind::Bash, false, "", &context).unwrap();
        assert_eq!(cmd, "bash '/workspace/proyecto/a.sh'");
    }

    #[test]
    fn una_ruta_fuera_de_la_carpeta_montada_no_se_traduce() {
        let context = LaunchContext {
            transport: Some(Transport::Docker),
            windows_host: None,
            host_root: Some("C:\\Users\\Ana".into()),
            container_root: Some("/workspace".into()),
            git_bash: None,
        };
        assert_eq!(
            path_for_execution("C:\\Otra\\a.sh", &context),
            "C:\\Otra\\a.sh"
        );
    }

    // ---- Programas ----

    #[test]
    fn un_appimage_se_hace_ejecutable_antes_de_lanzarlo() {
        let s = script(
            "app.AppImage",
            ScriptType::Program,
            "/home/ana/app.AppImage",
        );
        // Dentro de WSL tiene sentido también desde un host Windows; en una
        // shell del propio Windows no, y ahí no se ofrece (ver el test
        // siguiente).
        let context = LaunchContext {
            transport: Some(Transport::Wsl),
            ..Default::default()
        };
        let cmd = build_launch_command(&s, ShellKind::Bash, false, "", &context).unwrap();
        assert!(cmd.starts_with("chmod +x -- '/home/ana/app.AppImage' && "));
    }

    #[test]
    fn un_appimage_no_se_ofrece_en_una_shell_del_propio_windows() {
        if !cfg!(windows) {
            return;
        }
        let s = script("app.AppImage", ScriptType::Program, "C:\\x\\app.AppImage");
        assert_eq!(
            build_launch_command(&s, ShellKind::Bash, false, "", &native()),
            None
        );
    }

    #[test]
    fn un_exe_no_se_ofrece_dentro_de_un_contenedor() {
        let context = LaunchContext {
            transport: Some(Transport::Docker),
            windows_host: None,
            host_root: Some("C:\\x".into()),
            container_root: Some("/workspace".into()),
            git_bash: None,
        };
        let s = script("app.exe", ScriptType::Program, "C:\\x\\app.exe");
        assert_eq!(
            build_launch_command(&s, ShellKind::Bash, false, "", &context),
            None
        );
    }

    #[test]
    fn un_recurso_no_tiene_comando_de_lanzamiento() {
        let s = script("foto.png", ScriptType::Image, "/x/foto.png");
        assert_eq!(
            build_launch_command(&s, ShellKind::Bash, false, "", &native()),
            None
        );
    }

    // ---- cd ----

    #[test]
    fn cd_sobre_un_archivo_va_a_su_carpeta() {
        assert_eq!(
            build_cd_command("C:\\s\\a.ps1", ShellKind::Cmd, false, &native()).unwrap(),
            "cd /d \"C:\\s\""
        );
    }

    #[test]
    fn cd_sobre_una_carpeta_no_sube_un_nivel() {
        assert_eq!(
            build_cd_command("C:\\s\\sub", ShellKind::Cmd, true, &native()).unwrap(),
            "cd /d \"C:\\s\\sub\""
        );
    }

    #[test]
    fn cada_shell_tiene_su_forma_de_cambiar_de_carpeta() {
        assert!(
            build_cd_command("/home/ana/x.sh", ShellKind::Bash, false, &native())
                .unwrap()
                .starts_with("cd '")
        );
        assert!(
            build_cd_command("C:\\s\\a.ps1", ShellKind::Powershell, false, &native())
                .unwrap()
                .starts_with("Set-Location -LiteralPath ")
        );
    }

    // ---- Alias ----

    #[test]
    fn el_nombre_del_alias_se_sanea() {
        assert_eq!(sanitize_alias_name("mi script"), "mi_script");
        assert_eq!(sanitize_alias_name("2fast"), "_2fast");
        assert_eq!(sanitize_alias_name("ok-nombre_1"), "ok-nombre_1");
    }

    #[test]
    fn ante_una_colision_gana_el_tipo_nativo_de_la_shell() {
        let scripts = vec![
            script("deploy.sh", ScriptType::Shell, "/s/deploy.sh"),
            script("deploy.ps1", ScriptType::Powershell, "/s/deploy.ps1"),
        ];
        let en_powershell = resolve_script_aliases(&scripts, ShellKind::Powershell);
        assert_eq!(en_powershell.len(), 1);
        assert_eq!(en_powershell[0].0, "deploy");
        assert_eq!(en_powershell[0].1.kind, ScriptType::Powershell);

        let en_bash = resolve_script_aliases(&scripts, ShellKind::Bash);
        assert_eq!(en_bash[0].1.kind, ScriptType::Shell);
    }

    #[test]
    fn cmd_y_powershell_tratan_los_aliases_sin_distinguir_mayusculas() {
        let scripts = vec![
            script("Deploy.ps1", ScriptType::Powershell, "C:\\s\\Deploy.ps1"),
            script("deploy.bat", ScriptType::Batch, "C:\\s\\deploy.bat"),
        ];
        let powershell = resolve_script_aliases(&scripts, ShellKind::Powershell);
        assert_eq!(powershell.len(), 1);
        assert_eq!(powershell[0].0, "Deploy");
        assert_eq!(powershell[0].1.kind, ScriptType::Powershell);

        let cmd = resolve_script_aliases(&scripts, ShellKind::Cmd);
        assert_eq!(cmd.len(), 1);
        assert_eq!(cmd[0].1.kind, ScriptType::Batch);
    }

    #[test]
    fn bash_y_fish_conservan_aliases_con_mayusculas_distintas() {
        let scripts = vec![
            script("Deploy.sh", ScriptType::Shell, "/s/Deploy.sh"),
            script("deploy.sh", ScriptType::Shell, "/s/deploy.sh"),
        ];
        assert_eq!(resolve_script_aliases(&scripts, ShellKind::Bash).len(), 2);
        assert_eq!(resolve_script_aliases(&scripts, ShellKind::Fish).len(), 2);
    }

    #[test]
    fn sin_colision_cada_script_conserva_su_nombre() {
        let scripts = vec![
            script("uno.sh", ScriptType::Shell, "/s/uno.sh"),
            script("dos.py", ScriptType::Python, "/s/dos.py"),
        ];
        let alias: Vec<String> = resolve_script_aliases(&scripts, ShellKind::Bash)
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        assert_eq!(alias, vec!["uno".to_string(), "dos".to_string()]);
    }

    // ---- Entornos preferidos ----

    #[test]
    fn cada_script_prefiere_las_shells_que_lo_entienden() {
        assert_eq!(
            environment_kinds_for_script(&script("a.ps1", ScriptType::Powershell, "/a.ps1")),
            vec![ShellKind::Powershell]
        );
        assert_eq!(
            environment_kinds_for_script(&script("a.bat", ScriptType::Batch, "/a.bat")),
            vec![ShellKind::Cmd, ShellKind::Powershell]
        );
        // Un runtime se queda donde esté: no necesita una shell concreta.
        assert!(
            environment_kinds_for_script(&script("a.py", ScriptType::Python, "/a.py")).is_empty()
        );
    }

    #[test]
    fn un_sh_prefiere_su_interprete_y_luego_los_compatibles() {
        let mut s = script("a.sh", ScriptType::Shell, "/a.sh");
        s.interpreter = Some("sh".into());
        assert_eq!(
            environment_kinds_for_script(&s),
            vec![
                ShellKind::Sh,
                ShellKind::Bash,
                ShellKind::Zsh,
                ShellKind::Fish
            ]
        );
    }

    // ---- Permisos de administrador ----

    /// 26-12: con un espacio en la ruta, el programa elevado recibía dos
    /// argumentos y no encontraba el archivo; un `.bat` con argumentos no
    /// llegaba a ejecutarse y desde Git Bash se usaba `sudo`.
    #[test]
    fn como_administrador_todo_script_va_a_la_misma_consola_con_sus_comillas() {
        let git_bash = LaunchContext {
            transport: Some(Transport::Msys),
            ..winslim()
        };
        for (script_type, name, line) in [
            (
                ScriptType::Powershell,
                "a.ps1",
                "powershell -NoProfile -ExecutionPolicy Bypass -File ",
            ),
            (ScriptType::Batch, "a.bat", "call "),
            (ScriptType::Python, "a.py", ""),
            (ScriptType::Node, "a.js", ""),
            (ScriptType::Java, "a.jar", " -jar "),
        ] {
            let entry = script(name, script_type, &format!(r"C:\mis cosas\{name}"));
            let run = |kind, context: &LaunchContext| {
                build_launch_command(&entry, kind, true, r#""uno dos" tres"#, context).unwrap()
            };
            let from_powershell = run(ShellKind::Powershell, &winslim());
            assert!(
                from_powershell.starts_with(
                    r#"Start-Process cmd -Verb RunAs -ArgumentList '/d /s /k "cd /d "C:\mis cosas" && "#
                ),
                "{from_powershell}"
            );
            let end = format!(r#"{line}"C:\mis cosas\{name}" "uno dos" tres"'"#);
            assert!(from_powershell.ends_with(&end), "{from_powershell}");
            // Desde otra shell, solo las dos comillas de `-Command "…"`.
            for (kind, context) in [(ShellKind::Cmd, &winslim()), (ShellKind::Bash, &git_bash)] {
                let from_other = run(kind, context);
                assert!(
                    from_other.starts_with("powershell -Command \"Start-Process cmd -Verb RunAs"),
                    "{from_other}"
                );
                assert_eq!(from_other.matches('"').count(), 2, "{from_other}");
                assert!(!from_other.contains("sudo"), "{from_other}");
                assert!(!from_other.contains("/c/mis"), "{from_other}");
            }
        }
    }

    /// Desde una distro, lo de Windows lo ejecuta Windows y lo demás, ella.
    #[test]
    fn como_administrador_desde_wsl_cada_cosa_va_a_su_sistema() {
        let wsl = LaunchContext {
            transport: Some(Transport::Wsl),
            ..winslim()
        };
        let line = |name: &str, script_type| {
            let entry = script(name, script_type, &format!(r"C:\s\{name}"));
            build_launch_command(&entry, ShellKind::Bash, true, "", &wsl).unwrap()
        };
        for (name, script_type) in [
            ("a.ps1", ScriptType::Powershell),
            ("a.bat", ScriptType::Batch),
        ] {
            let line = line(name, script_type);
            assert!(
                line.starts_with("powershell.exe -Command \"Start-Process cmd -Verb RunAs"),
                "{line}"
            );
            assert!(line.contains(&format!(r"C:\s\{name}")), "{line}");
        }
        assert_eq!(
            line("a.py", ScriptType::Python),
            "sudo python3 '/mnt/c/s/a.py'"
        );
        assert_eq!(line("a.sh", ScriptType::Shell), "sudo bash '/mnt/c/s/a.sh'");
    }

    /// Los que abren su propia ventana no dejan una consola detrás.
    #[test]
    fn como_administrador_un_programa_o_un_vbs_se_abre_sin_consola() {
        let line = |kind, script_type, name: &str| {
            let entry = script(name, script_type, &format!(r"C:\mis cosas\{name}"));
            build_launch_command(&entry, kind, true, r#""uno dos""#, &winslim()).unwrap()
        };
        assert_eq!(
            line(ShellKind::Powershell, ScriptType::Vbscript, "a.vbs"),
            r#"Start-Process wscript.exe -ArgumentList '"C:\mis cosas\a.vbs"','"uno dos"' -Verb RunAs"#
        );
        assert_eq!(
            line(ShellKind::Powershell, ScriptType::Program, "a.exe"),
            r#"Start-Process -FilePath 'C:\mis cosas\a.exe' -ArgumentList '"uno dos"' -Verb RunAs"#
        );
        let from_cmd = line(ShellKind::Cmd, ScriptType::Vbscript, "a.vbs");
        assert!(
            from_cmd.contains(r"([char]34+'C:\mis cosas\a.vbs'+[char]34)"),
            "{from_cmd}"
        );
        assert_eq!(from_cmd.matches('"').count(), 2, "{from_cmd}");
    }

    #[test]
    fn la_consola_de_administrador_recibe_la_ruta_de_lo_que_solo_encuentra_wterminal() {
        let full = |line: &str| {
            with_full_program(line, &|program| {
                (program == "qemu").then(|| PathBuf::from(r"C:\Program Files\qemu\qemu.exe"))
            })
        };
        assert_eq!(
            full(r#"qemu -hda "C:\a b\x.qcow2""#),
            r#""C:\Program Files\qemu\qemu.exe" -hda "C:\a b\x.qcow2""#
        );
        assert_eq!(
            full("call qemu x"),
            r#"call "C:\Program Files\qemu\qemu.exe" x"#
        );
        assert_eq!(full("qemu"), r#""C:\Program Files\qemu\qemu.exe""#);
        for line in [
            "python x.py",
            r#""C:\a b\qemu" x"#,
            r"C:\qemu x",
            "",
            "call ",
        ] {
            assert_eq!(full(line), line);
        }
    }

    #[test]
    fn una_carpeta_de_red_no_deja_sin_ejecutar_lo_elevado() {
        let entry = script("a.ps1", ScriptType::Powershell, r"\\srv\datos\a.ps1");
        let line =
            build_launch_command(&entry, ShellKind::Powershell, true, "", &winslim()).unwrap();
        assert!(
            line.contains(r#""pushd "\\srv\datos" && powershell "#),
            "{line}"
        );
    }

    #[test]
    fn una_orden_elevada_empieza_en_la_carpeta_del_archivo_y_deja_ver_el_resultado() {
        let run = |kind, context: &LaunchContext| {
            elevated(r#"julia "C:\a b\x.jl""#, r"C:\a b\x.jl", kind, context)
        };
        assert_eq!(
            run(ShellKind::Powershell, &winslim()),
            r#"Start-Process cmd -Verb RunAs -ArgumentList '/d /s /k "cd /d "C:\a b" && julia "C:\a b\x.jl""'"#
        );
        let cmd = run(ShellKind::Cmd, &winslim());
        assert!(
            cmd.starts_with("powershell -Command \"Start-Process cmd -Verb RunAs"),
            "{cmd}"
        );
        assert_eq!(cmd.matches('"').count(), 2, "{cmd}");
        assert_eq!(elevated_from(ShellKind::Bash, &winslim()).0, ShellKind::Cmd);

        let wsl = LaunchContext {
            transport: Some(Transport::Wsl),
            ..winslim()
        };
        for context in [&wsl, &lterminal()] {
            assert_eq!(elevated_from(ShellKind::Bash, context).0, ShellKind::Bash);
            assert_eq!(
                elevated("julia '/a b/x.jl'", "/a b/x.jl", ShellKind::Bash, context),
                r"sudo sh -c 'julia '\''/a b/x.jl'\'''"
            );
        }
    }

    #[test]
    fn como_administrador_desde_git_bash_no_se_ejecuta_nada_del_nombre() {
        let git_bash = LaunchContext {
            transport: Some(Transport::Msys),
            ..winslim()
        };
        let line = |path: &str| {
            let entry = script("a.vbs", ScriptType::Vbscript, path);
            build_launch_command(&entry, ShellKind::Bash, true, "", &git_bash).unwrap()
        };
        assert!(line(r"C:\s\a.vbs").starts_with("powershell -Command \"Start-Process"));
        for path in [r"C:\s\$(calc).vbs", r"\\srv\c\a.vbs", "C:\\s\\`calc`.vbs"] {
            let line = line(path);
            assert!(
                line.starts_with("powershell -Command 'Start-Process"),
                "{line}"
            );
        }
    }
}
