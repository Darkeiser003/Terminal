//! Con qué orden se ejecuta un archivo. Es la misma regla para `wterminal run`,
//! los menús del Explorador y los botones de la Biblioteca y la Ruta actual:
//!
//! 1. La que puso el usuario para esa extensión (`scriptRunCommands`).
//! 2. La de su fila de la tabla (`scripts/runners.rs`).
//! 3. El lanzador de scripts (`scripts/launch.rs`), según el tipo y el shebang.

use std::path::Path;

use super::open_contract::{fill_template, run_override_for, QuoteStyle};
use super::panel_commands::launch_context;
use crate::environments::{Environment, ShellKind, Transport};
use crate::scripts::launch::{elevated, elevated_from};
use crate::scripts::runners::{self, FileRunner, How};
use crate::scripts::{self, FileTypes, LaunchContext, ScriptEntry};

#[derive(Debug, Clone)]
pub enum RunRule {
    /// La orden del usuario, con `{file}`.
    Own(String),
    /// Una fila de la tabla.
    Table(&'static FileRunner),
    /// El lanzador de scripts.
    Launcher(Box<ScriptEntry>),
}

impl RunRule {
    /// `None` si WTerminal no sabe ejecutar ese archivo.
    pub fn of(file: &str) -> Option<RunRule> {
        RunRule::with(
            &crate::preferences::current().script_run_commands,
            file,
            &|| scripts::scan::describe_path(Path::new(file), &FileTypes::here()),
        )
    }

    fn with(own: &str, file: &str, describe: &dyn Fn() -> Option<ScriptEntry>) -> Option<RunRule> {
        if let Some(template) = run_override_for(own, file) {
            return Some(RunRule::Own(template));
        }
        if let Some(row) = runners::runner_for_path(file).filter(|row| row.how != How::Launcher) {
            return Some(RunRule::Table(row));
        }
        describe().map(|entry| RunRule::Launcher(Box::new(entry)))
    }

    /// Las shells que pide el archivo, por orden de preferencia; vacío si vale
    /// la que haya.
    pub fn shells(&self) -> Vec<ShellKind> {
        match self {
            RunRule::Launcher(entry) => scripts::environment_kinds_for_script(entry),
            _ => Vec::new(),
        }
    }

    /// Lo que se escribe en la pestaña, o `None` si no se puede ejecutar desde
    /// ese entorno. `args` va detrás tal cual.
    pub fn command(
        &self,
        file: &str,
        env: &Environment,
        args: &str,
        as_admin: bool,
    ) -> Option<String> {
        let line = self.line(file, env.kind, args, as_admin, &launch_context(env))?;
        Some(match self {
            RunRule::Own(_) => line,
            _ => scripts::with_active_language(env.kind, line),
        })
    }

    fn line(
        &self,
        file: &str,
        kind: ShellKind,
        args: &str,
        as_admin: bool,
        context: &LaunchContext,
    ) -> Option<String> {
        if let RunRule::Launcher(entry) = self {
            return scripts::build_launch_command(entry, kind, as_admin, args, context);
        }
        // Lo elevado se ejecuta en otra consola: la orden va escrita para ella.
        let (shell, inner) = if as_admin {
            elevated_from(kind, context)
        } else {
            (kind, context.clone())
        };
        let line = match self {
            RunRule::Own(template) => {
                let line = fill_template(template, file, QuoteStyle::for_kind(shell));
                match args.trim() {
                    "" => line,
                    args => format!("{line} {args}"),
                }
            }
            _ => runners::command_line_here(file, shell, args, &inner)?,
        };
        Some(if as_admin {
            elevated(&line, file, kind, context)
        } else {
            line
        })
    }

    /// El programa que falta en este equipo para ejecutarlo, si es de los que
    /// WTerminal elige. En una distro o un contenedor no se mira: sus programas
    /// son otros.
    pub fn missing_program(&self, file: &str, env: &Environment) -> Option<&'static str> {
        let RunRule::Table(_) = self else {
            return None;
        };
        matches!(env.transport, Transport::Native | Transport::Msys)
            .then(|| runners::missing_program(file))
            .flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scripts::runners::FILE_RUNNERS;
    use std::io::Write;

    const OWN: &str = "mio=mio {file}\npy=py -3.12 {file}\nrs=cargo-script";

    fn rule(own: &str, file: &str) -> Option<RunRule> {
        RunRule::with(own, file, &|| None)
    }

    fn line(own: &str, file: &str, kind: ShellKind, args: &str, as_admin: bool) -> String {
        let context = LaunchContext {
            windows_host: Some(true),
            ..Default::default()
        };
        rule(own, file)
            .unwrap()
            .line(file, kind, args, as_admin, &context)
            .unwrap()
    }

    #[test]
    fn manda_la_orden_del_usuario_luego_la_tabla_y_luego_el_lanzador() {
        assert!(matches!(rule(OWN, "a.mio"), Some(RunRule::Own(_))));
        assert!(matches!(rule(OWN, "a.py"), Some(RunRule::Own(_))));
        assert!(matches!(rule(OWN, r"C:\s\a.RS"), Some(RunRule::Own(_))));
        assert!(matches!(rule("", "a.rs"), Some(RunRule::Table(_))));
        // Lo del lanzador depende del archivo, y aquí no lo hay.
        assert!(rule("", "a.py").is_none());
        assert!(rule("", "a.txt").is_none());
    }

    /// Lo que enseña el panel como ejecutable se puede ejecutar: las dos cosas
    /// salen de sitios distintos.
    #[test]
    fn todo_lo_que_el_panel_deja_ejecutar_tiene_su_orden() {
        let dir = tempfile::tempdir().unwrap();
        let types = FileTypes::new(cfg!(windows), OWN, &|_, text| text.to_string());
        let shells = [ShellKind::Powershell, ShellKind::Cmd, ShellKind::Bash];
        let extensions: Vec<String> = types
            .types()
            .flat_map(|file_type| file_type.extensions.clone())
            .collect();
        assert!(extensions.len() > FILE_RUNNERS.len());
        for ext in extensions {
            let known = types.known(&ext).unwrap().clone();
            let path = dir.path().join(format!("hola mundo{ext}"));
            std::fs::File::create(&path)
                .unwrap()
                .write_all(b"x")
                .unwrap();
            let file = path.to_string_lossy().to_string();
            let found = RunRule::with(OWN, &file, &|| scripts::scan::describe_path(&path, &types))
                .unwrap_or_else(|| panic!("{ext} no tiene regla"));
            for kind in shells {
                for as_admin in [false, true] {
                    let line = found.line(
                        &file,
                        kind,
                        "--uno",
                        as_admin,
                        &LaunchContext {
                            transport: (kind == ShellKind::Bash && cfg!(windows))
                                .then_some(Transport::Msys),
                            ..Default::default()
                        },
                    );
                    assert_eq!(
                        line.is_some(),
                        known.runnable,
                        "{ext} desde {kind:?} (admin: {as_admin}): {line:?}"
                    );
                    let Some(line) = line else { continue };
                    assert!(line.contains("--uno"), "{ext}: {line}");
                    assert!(line.contains("hola mundo"), "{ext}: {line}");
                }
            }
        }
    }

    #[test]
    fn los_argumentos_van_detras_de_la_orden_del_usuario() {
        let own = |args| line(OWN, r"C:\s\a.mio", ShellKind::Cmd, args, false);
        assert_eq!(own(""), r"mio C:\s\a.mio");
        assert_eq!(own("  --x 1 "), r"mio C:\s\a.mio --x 1");
        // Sin `{file}`, el archivo va al final y los argumentos, detrás.
        assert_eq!(
            line(OWN, r"C:\a b\x.rs", ShellKind::Powershell, "-v", false),
            r"cargo-script 'C:\a b\x.rs' -v"
        );
    }

    /// La consola elevada es un cmd: la orden va con sus comillas, sea cual sea
    /// la shell de la pestaña.
    #[test]
    fn como_administrador_la_orden_se_escribe_para_la_consola_elevada() {
        for kind in [ShellKind::Powershell, ShellKind::Cmd, ShellKind::Bash] {
            let line = line(OWN, r"C:\a b\x.mio", kind, "", true);
            assert!(line.contains("Start-Process cmd -Verb RunAs"), "{line}");
            assert!(line.contains("cd /d "), "{line}");
            assert!(!line.contains("/c/a b"), "{line}");
        }
        assert_eq!(
            line(OWN, r"C:\a b\x.mio", ShellKind::Powershell, "", true),
            r#"Start-Process cmd -Verb RunAs -ArgumentList '/d /s /k "cd /d "C:\a b" && mio "C:\a b\x.mio""'"#
        );
    }

    /// De verdad, con la consola de administrador de Windows: el nombre de la
    /// carpeta, el del archivo y un argumento llevan espacios. Cada archivo deja
    /// escrito con qué argumentos, permisos y carpeta se ejecutó.
    #[cfg(windows)]
    #[test]
    #[ignore = "pide permisos de administrador: npm run test:elevation"]
    fn como_administrador_se_ejecuta_de_verdad() {
        use std::os::windows::process::CommandExt;
        use std::process::{Command, Stdio};
        use std::time::{Duration, Instant};

        crate::packages::program_paths::refresh();
        // La consola se queda abierta para leer el resultado: aquí la cierra el
        // propio archivo, subiendo hasta la suya.
        const CLOSE: &str = r#"$process = Get-CimInstance Win32_Process -Filter "ProcessId=$PID"
while ($process) {
    $process = Get-CimInstance Win32_Process -Filter "ProcessId=$($process.ParentProcessId)"
    if ($process.Name -eq 'cmd.exe' -and $process.CommandLine -like '*wterminal elevado*') { Stop-Process -Id $process.ProcessId -Force; break }
}
"#;
        const PYTHON: &str = r#"import ctypes, os, subprocess, sys
here = os.path.dirname(os.path.abspath(__file__))
admin = ctypes.windll.shell32.IsUserAnAdmin()
same = os.path.samefile(os.getcwd(), here)
with open(os.path.join(here, 'marca.tmp'), 'w', encoding='utf-8') as f:
    f.write('|'.join(sys.argv[1:] + [str(admin), str(same)]))
os.replace(os.path.join(here, 'marca.tmp'), os.path.join(here, 'marca.txt'))
subprocess.run(['powershell', '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', os.path.join(here, 'cerrar.ps1')])
"#;
        const POWERSHELL: &str = r#"$user = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
$admin = [int]$user.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
$same = (Get-Location).Path -eq $PSScriptRoot
Set-Content -LiteralPath "$PSScriptRoot\marca.tmp" -Value (($args + $admin + $same) -join '|') -NoNewline
Move-Item -LiteralPath "$PSScriptRoot\marca.tmp" "$PSScriptRoot\marca.txt"
& "$PSScriptRoot\cerrar.ps1"
"#;
        const BATCH: &str = "@set admin=0\r\n@net session >nul 2>&1 && set admin=1\r\n\
            @set same=False\r\n@if /i \"%cd%\\\"==\"%~dp0\" set same=True\r\n\
            @>\"%~dp0marca.tmp\" echo %~1^|%~2^|%admin%^|%same%\r\n\
            @move /y \"%~dp0marca.tmp\" \"%~dp0marca.txt\" >nul\r\n@exit\r\n";
        const BASH: &str = r#"here=$(cd "$(dirname "$0")" && pwd)
admin=0; net session >/dev/null 2>&1 && admin=1
same=False; [ "$PWD" -ef "$here" ] && same=True
printf '%s' "$1|$2|$admin|$same" > "$here/marca.tmp"
mv "$here/marca.tmp" "$here/marca.txt"
powershell -NoProfile -ExecutionPolicy Bypass -File "$(cygpath -w "$here/cerrar.ps1")"
"#;
        const VBS: &str = "Set files = CreateObject(\"Scripting.FileSystemObject\")\r\n\
            here = files.GetParentFolderName(WScript.ScriptFullName)\r\n\
            admin = 0\r\n\
            If CreateObject(\"WScript.Shell\").Run(\"net session\", 0, True) = 0 Then admin = 1\r\n\
            Set mark = files.CreateTextFile(here & \"\\marca.tmp\", True)\r\n\
            mark.Write WScript.Arguments(0) & \"|\" & WScript.Arguments(1) & \"|\" & admin\r\n\
            mark.Close\r\n\
            files.MoveFile here & \"\\marca.tmp\", here & \"\\marca.txt\"\r\n";
        let mut samples = vec![
            ("mio", PYTHON, "uno dos|tres|1|True"),
            ("py", PYTHON, "uno dos|tres|1|True"),
            ("ps1", POWERSHELL, "uno dos|tres|1|True"),
            ("bat", BATCH, "uno dos|tres|1|True"),
            ("vbs", VBS, "uno dos|tres|1"),
        ];
        let bash = crate::environments::find_git_bash();
        if bash.is_some() {
            samples.push(("sh", BASH, "uno dos|tres|1|True"));
        }
        let root = tempfile::Builder::new()
            .prefix("wterminal elevado ")
            .tempdir()
            .unwrap();
        let mut shells = vec![
            (
                "cmd",
                ShellKind::Cmd,
                Transport::Native,
                std::path::PathBuf::from("cmd.exe"),
            ),
            (
                "PowerShell",
                ShellKind::Powershell,
                Transport::Native,
                "powershell.exe".into(),
            ),
        ];
        if let Some(bash) = bash {
            shells.push(("Git Bash", ShellKind::Bash, Transport::Msys, bash));
        }
        let run = |name: &str, kind, transport, exe: &Path, sample: &(&str, &str, &str)| {
            let (ext, source, expected) = *sample;
            let dir = root.path().join(format!("{name} {ext}"));
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("cerrar.ps1"), CLOSE).unwrap();
            let path = dir.join(format!("hola mundo.{ext}"));
            std::fs::write(&path, source).unwrap();
            let file = path.to_string_lossy().to_string();
            let mut env = Environment::new("prueba", name, kind, "", &[]);
            env.transport = transport;
            let context = launch_context(&env);
            let line = RunRule::with("mio=python {file}", &file, &|| {
                scripts::scan::describe_path(&path, &FileTypes::here())
            })
            .unwrap()
            .line(&file, kind, r#""uno dos" tres"#, true, &context)
            .unwrap();
            let mut command = Command::new(exe);
            match kind {
                ShellKind::Cmd => command.raw_arg(format!("/d /s /c \"{line}\"")),
                ShellKind::Powershell => {
                    command.args(["-NoProfile", "-NonInteractive", "-Command", &line])
                }
                _ => command.args(["-lc", &line]),
            };
            let path = std::env::var("PATH").unwrap_or_default();
            let output = command
                .env("PATH", crate::process::path_with_extra(&path))
                .stdin(Stdio::null())
                .output()
                .unwrap();
            let start = Instant::now();
            let mark = loop {
                let text = std::fs::read_to_string(dir.join("marca.txt")).ok();
                if text.is_some() || start.elapsed() > Duration::from_secs(15) {
                    break text.unwrap_or_default();
                }
                std::thread::sleep(Duration::from_millis(50));
            };
            let mark = mark.trim();
            if mark == expected {
                println!("OK    .{ext} desde {name}");
                return None;
            }
            let error = String::from_utf8_lossy(&output.stderr);
            println!(
                "FALLO .{ext} desde {name}: «{mark}»\n      {line}\n      {}",
                error.trim()
            );
            Some(format!(".{ext} desde {name}"))
        };
        // Cada shell por su lado: la elevación tarda más de un segundo.
        let failed: Vec<String> = std::thread::scope(|scope| {
            let threads: Vec<_> = shells
                .iter()
                .map(|(name, kind, transport, exe)| {
                    let (run, samples) = (&run, &samples);
                    scope.spawn(move || {
                        samples
                            .iter()
                            .filter_map(|sample| run(name, *kind, *transport, exe, sample))
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            threads
                .into_iter()
                .flat_map(|thread| thread.join().unwrap())
                .collect()
        });
        // La consola elevada suelta la carpeta un poco después.
        std::thread::sleep(Duration::from_millis(500));
        assert!(failed.is_empty(), "no se ejecutan: {}", failed.join(", "));
    }

    #[test]
    fn solo_se_ofrece_instalar_lo_que_elige_wterminal() {
        let native = Environment::new("cmd", "CMD", ShellKind::Cmd, "cmd", &[]);
        let own = rule(OWN, "a.mio").unwrap();
        assert_eq!(own.missing_program("a.mio", &native), None);
        let mut wsl = Environment::new("wsl:x", "WSL", ShellKind::Bash, "wsl", &[]);
        wsl.transport = Transport::Wsl;
        let table = rule("", "a.idr").unwrap();
        assert_eq!(table.missing_program("a.idr", &wsl), None);
        assert_eq!(
            table.missing_program("a.idr", &native),
            runners::missing_program("a.idr")
        );
    }
}
