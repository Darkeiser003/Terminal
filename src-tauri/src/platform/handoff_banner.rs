//! El banner de WTerminal en las consolas que Windows le traspasa (15-12).
//!
//! WTerminal no puede anteponerlo desde fuera: OpenConsole coloca parte de su
//! salida con posiciones absolutas y lo pisaría. Así que lo imprime la propia
//! shell, dentro de su consola, como en una pestaña normal:
//!
//! 1. Al adoptar una consola, WTerminal deja una marca de unos segundos
//!    (`%LOCALAPPDATA%\WTerminal\handoff\<pid>.pending`, [`mark_adopted`]).
//! 2. Cada shell lleva un paso al arrancar (AutoRun de cmd, `profile.ps1`,
//!    `.bashrc`, `.zshrc`, `config.fish`, `config.nu`, `.xonshrc`, `rc.elv`,
//!    también dentro de cada distro de WSL) que solo mira si hay marcas: sin
//!    marcas no hace nada más.
//! 3. Con marca, `wterminal banner --if-adopted` comprueba que esa consola es
//!    la adoptada (el PID de la marca está entre los procesos de la consola,
//!    `GetConsoleProcessList`), borra la marca, limpia la pantalla y escribe
//!    el banner en la consola con su tamaño ([`print_if_adopted`]).
//!
//! Los programas que no son shells (python, ping) no llevan banner, como las
//! pestañas de REPL. Cada paso va entre marcas y quitarlo deja el archivo como
//! estaba; un archivo que creó WTerminal y solo tenía el paso se borra.

use std::path::{Path, PathBuf};

/// Comienzo y fin del bloque en los archivos de arranque.
pub const BLOCK_START: &str = ">>> WTerminal: banner en consolas traspasadas (no editar) >>>";
pub const BLOCK_END: &str = "<<< WTerminal: banner <<<";
/// Lo que identifica el paso en el AutoRun de cmd (una sola línea, sin
/// comentarios).
pub const CMD_TAG: &str = "banner --if-adopted --label cmd.exe)";
/// Cuánto vale una marca: lo que tarda en arrancar una shell con su perfil.
pub const MARKER_SECONDS: u64 = 60;

/// La carpeta de las marcas.
pub fn marker_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("WTerminal")
        .join("handoff")
}

/// Al adoptar una consola con su proceso cliente.
pub fn mark_adopted(client_pid: u32) {
    let prefs = crate::preferences::current();
    if !(prefs.handoff_banner && prefs.show_system_banner) || client_pid == 0 {
        return;
    }
    let dir = marker_dir();
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join(format!("{client_pid}.pending")), "");
}

/// Una ruta de Windows vista desde otra shell. Puro, para probarlo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathStyle {
    /// `C:\x` (cmd, PowerShell, Nushell, xonsh, elvish).
    Windows,
    /// `/c/x` (Git Bash, MSYS2).
    Msys,
    /// `/cygdrive/c/x` (Cygwin).
    Cygwin,
    /// `/mnt/c/x` (WSL).
    Wsl,
}

pub fn convert_path(path: &str, style: PathStyle) -> String {
    if style == PathStyle::Windows {
        return path.to_string();
    }
    let path = path.replace('\\', "/");
    let (drive, rest) = match path.split_once(":/") {
        Some((drive, rest)) if drive.len() == 1 => (drive.to_ascii_lowercase(), rest.to_string()),
        _ => return path,
    };
    match style {
        PathStyle::Msys => format!("/{drive}/{rest}"),
        PathStyle::Cygwin => format!("/cygdrive/{drive}/{rest}"),
        PathStyle::Wsl => format!("/mnt/{drive}/{rest}"),
        PathStyle::Windows => unreachable!(),
    }
}

/// Comillas simples de sh/fish/elvish/nu (`'` dentro se parte).
fn sq(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// La familia de shell de un archivo de arranque.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    PowerShell,
    Posix,
    Fish,
    Nu,
    Xonsh,
    Elvish,
}

/// El bloque de un archivo de arranque. `dir` y `exe` ya en el estilo de esa
/// shell. Puro, para probarlo.
pub fn block(family: Family, dir: &str, exe: &str, label: &str) -> String {
    let body = match family {
        Family::PowerShell => format!(
            "if (Test-Path -Path {}) {{ & {} banner --if-adopted --label {} | Out-Host }}",
            ps_quote(&format!("{dir}\\*.pending")),
            ps_quote(exe),
            ps_quote(label)
        ),
        Family::Posix => format!(
            "for __wt in {}/*.pending; do [ -e \"$__wt\" ] && {} banner --if-adopted --label {}; break; done; unset __wt",
            sq(dir),
            sq(exe),
            label
        ),
        Family::Fish => format!(
            "for __wt in {}/*.pending; if test -e $__wt; {} banner --if-adopted --label {}; end; break; end",
            sq(dir),
            sq(exe),
            sq(label)
        ),
        Family::Nu => format!(
            "if (glob {} | is-not-empty) {{ ^{} banner --if-adopted --label {} }}",
            sq(&format!("{}/*.pending", dir.replace('\\', "/"))),
            sq(exe),
            sq(label)
        ),
        Family::Xonsh => format!(
            "import glob as __wt_glob\nif __wt_glob.glob(r'{dir}\\*.pending'):\n    ![r'{exe}' banner --if-adopted --label {label}]\ndel __wt_glob"
        ),
        Family::Elvish => format!(
            "try {{ var __wt = [(put {}/*.pending)]; {} banner --if-adopted --label {} }} catch {{ }}",
            sq(&dir.replace('\\', "/")),
            sq(exe),
            sq(label)
        ),
    };
    format!("# {BLOCK_START}\n{body}\n# {BLOCK_END}\n")
}

fn ps_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

/// El texto con el bloque (lo sustituye si ya estaba). Puro.
pub fn with_block(text: &str, block: &str) -> String {
    let base = without_block(text);
    let mut out = base.trim_end_matches(['\r', '\n']).to_string();
    if !out.is_empty() {
        out.push_str("\n\n");
    }
    out.push_str(block);
    out
}

/// El texto sin el bloque, como estaba. Puro.
pub fn without_block(text: &str) -> String {
    let start_marker = format!("# {BLOCK_START}");
    let end_marker = format!("# {BLOCK_END}");
    let Some(start) = text.find(&start_marker) else {
        return text.to_string();
    };
    let Some(end_rel) = text[start..].find(&end_marker) else {
        return text.to_string();
    };
    let mut end = start + end_rel + end_marker.len();
    while text[end..].starts_with(['\r', '\n']) {
        end += 1;
        if text[..end].ends_with('\n') {
            break;
        }
    }
    let before = text[..start].trim_end_matches(['\r', '\n', ' ']);
    let after = &text[end..];
    if before.is_empty() {
        return after.to_string();
    }
    if after.trim().is_empty() {
        return format!("{before}\n");
    }
    format!("{before}\n{after}")
}

/// El paso del AutoRun de cmd. `start /b /wait` porque cmd no espera a los
/// programas de ventana. Puro.
pub fn cmd_fragment(dir: &str, exe: &str) -> String {
    format!("(if exist \"{dir}\\*.pending\" start \"\" /b /wait \"{exe}\" {CMD_TAG}")
}

/// El AutoRun con el paso al final (después de Clink). Puro.
pub fn autorun_with(value: &str, fragment: &str) -> String {
    let base = autorun_without(value);
    if base.trim().is_empty() {
        fragment.to_string()
    } else {
        format!("{} & {fragment}", base.trim_end())
    }
}

/// El AutoRun sin el paso, como estaba. Puro.
pub fn autorun_without(value: &str) -> String {
    let Some(tag) = value.find(CMD_TAG) else {
        return value.to_string();
    };
    let end = tag + CMD_TAG.len();
    let Some(start) = value[..tag].rfind("(if exist ") else {
        return value.to_string();
    };
    let before = value[..start].trim_end();
    let before = before.strip_suffix('&').unwrap_or(before).trim_end();
    let after = value[end..].trim_start();
    let after = after.strip_prefix('&').unwrap_or(after).trim_start();
    match (before.is_empty(), after.is_empty()) {
        (true, _) => after.to_string(),
        (false, true) => before.to_string(),
        (false, false) => format!("{before} & {after}"),
    }
}

/// La marca de un PID es de esta consola: está entre sus procesos y es
/// reciente. Puro.
pub fn adopted_pid(pending: &[(u32, u64)], console_pids: &[u32], max_age: u64) -> Option<u32> {
    pending
        .iter()
        .find(|(pid, age)| *age <= max_age && console_pids.contains(pid))
        .map(|(pid, _)| *pid)
}

#[cfg(windows)]
pub use system::*;

#[cfg(windows)]
mod system {
    use super::*;
    use std::time::{Duration, SystemTime};
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::RegKey;

    const AUTORUN_KEY: &str = r"Software\Microsoft\Command Processor";
    /// Lo que se puso, para quitarlo: archivo → "creado" o "existía".
    const STATE_KEY: &str = r"Software\WTerminal\Handoff\BannerFiles";

    /// Un archivo de arranque de una shell.
    struct Target {
        label: String,
        file: PathBuf,
        family: Family,
        style: PathStyle,
        /// Crear el archivo si no existe (la shell está instalada).
        create: bool,
    }

    fn exe_in_path(name: &str) -> bool {
        std::env::var_os("PATH")
            .is_some_and(|path| std::env::split_paths(&path).any(|dir| dir.join(name).is_file()))
    }

    fn reg_string(root: &RegKey, path: &str, name: &str) -> Option<String> {
        root.open_subkey(path)
            .and_then(|key| key.get_value::<String, _>(name))
            .ok()
            .filter(|value| !value.trim().is_empty())
    }

    /// PowerShell 5.1 solo carga perfiles con una política que lo permita
    /// (de fábrica es Restricted): sin ella, un profile.ps1 nuevo daría un
    /// error en rojo al abrir PowerShell.
    fn windows_powershell_loads_profiles() -> bool {
        let policy = |root: &RegKey, path: &str| reg_string(root, path, "ExecutionPolicy");
        let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let shell = r"SOFTWARE\Microsoft\PowerShell\1\ShellIds\Microsoft.PowerShell";
        let effective = policy(&hklm, r"SOFTWARE\Policies\Microsoft\Windows\PowerShell")
            .or_else(|| policy(&hkcu, r"Software\Policies\Microsoft\Windows\PowerShell"))
            .or_else(|| policy(&hkcu, shell))
            .or_else(|| policy(&hklm, shell))
            .unwrap_or_else(|| "Restricted".into());
        matches!(
            effective.to_ascii_lowercase().as_str(),
            "remotesigned" | "unrestricted" | "bypass"
        )
    }

    fn user_name() -> String {
        std::env::var("USERNAME").unwrap_or_default()
    }

    /// Las raíces de MSYS2 que hay: las habituales y la de la carpeta propia.
    fn msys2_roots() -> Vec<PathBuf> {
        let mut roots: Vec<PathBuf> = ["C:\\msys64", "C:\\msys32", "C:\\tools\\msys64"]
            .iter()
            .map(PathBuf::from)
            .collect();
        let prefs = crate::preferences::current();
        let store = crate::toolchain_store::effective_root(true, &prefs.toolchain_store_dir)
            .unwrap_or_else(crate::toolchain_store::default_root);
        if let Ok(entries) = std::fs::read_dir(store.join("programas")) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.join("usr").join("bin").join("bash.exe").is_file() {
                    roots.push(path.clone());
                }
                let nested = path.join("msys64");
                if nested.join("usr").join("bin").join("bash.exe").is_file() {
                    roots.push(nested);
                }
            }
        }
        roots.retain(|root| root.join("usr").join("bin").join("bash.exe").is_file());
        roots.dedup();
        roots
    }

    fn posix_targets(
        home: &Path,
        root_bin: Option<&Path>,
        label: &str,
        style: PathStyle,
    ) -> Vec<Target> {
        let has = |name: &str| root_bin.is_some_and(|bin| bin.join(name).is_file());
        let mut targets = vec![Target {
            label: label.to_string(),
            file: home.join(".bashrc"),
            family: Family::Posix,
            style,
            create: true,
        }];
        if has("zsh.exe") || home.join(".zshrc").is_file() {
            targets.push(Target {
                label: format!("{label} (zsh)"),
                file: home.join(".zshrc"),
                family: Family::Posix,
                style,
                create: true,
            });
        }
        if has("fish.exe")
            || home
                .join(".config")
                .join("fish")
                .join("config.fish")
                .is_file()
        {
            targets.push(Target {
                label: format!("{label} (fish)"),
                file: home.join(".config").join("fish").join("config.fish"),
                family: Family::Fish,
                style,
                create: true,
            });
        }
        targets
    }

    /// Las distros de WSL con su HOME, vistas por `\\wsl.localhost` (puede
    /// arrancar la distro: solo al encender, no en cada arranque).
    fn wsl_targets() -> Vec<Target> {
        let lxss = r"Software\Microsoft\Windows\CurrentVersion\Lxss";
        let Ok(root) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(lxss) else {
            return Vec::new();
        };
        let mut targets = Vec::new();
        for guid in root.enum_keys().flatten() {
            let Ok(key) = root.open_subkey(&guid) else {
                continue;
            };
            let Ok(name) = key.get_value::<String, _>("DistributionName") else {
                continue;
            };
            let uid: u32 = key.get_value("DefaultUid").unwrap_or(1000);
            // `\\wsl.localhost` arranca la distro; con tiempo máximo.
            let base = PathBuf::from(format!(r"\\wsl.localhost\{name}"));
            let passwd = base.join("etc").join("passwd");
            let (sender, receiver) = std::sync::mpsc::channel();
            let _ = std::thread::Builder::new()
                .name("wsl-passwd".into())
                .spawn(move || {
                    let _ = sender.send(std::fs::read_to_string(passwd).ok());
                });
            let Ok(Some(passwd)) = receiver.recv_timeout(Duration::from_secs(20)) else {
                continue;
            };
            let home = passwd.lines().find_map(|line| {
                let fields: Vec<&str> = line.split(':').collect();
                (fields.len() >= 6 && fields[2].parse::<u32>().ok() == Some(uid))
                    .then(|| fields[5].to_string())
            });
            let Some(home) = home.filter(|home| home.starts_with('/')) else {
                continue;
            };
            let home_win = base.join(home.trim_start_matches('/').replace('/', "\\"));
            let has = |path: &str| {
                base.join(path.trim_start_matches('/').replace('/', "\\"))
                    .is_file()
            };
            targets.push(Target {
                label: format!("WSL {name}"),
                file: home_win.join(".bashrc"),
                family: Family::Posix,
                style: PathStyle::Wsl,
                create: true,
            });
            if has("/usr/bin/zsh") || home_win.join(".zshrc").is_file() {
                targets.push(Target {
                    label: format!("WSL {name} (zsh)"),
                    file: home_win.join(".zshrc"),
                    family: Family::Posix,
                    style: PathStyle::Wsl,
                    create: true,
                });
            }
            if has("/usr/bin/fish") {
                targets.push(Target {
                    label: format!("WSL {name} (fish)"),
                    file: home_win.join(".config").join("fish").join("config.fish"),
                    family: Family::Fish,
                    style: PathStyle::Wsl,
                    create: true,
                });
            }
        }
        targets
    }

    /// Todos los archivos de arranque de las shells que hay. Con `wsl`, también
    /// los de dentro de cada distro.
    fn targets(wsl: bool) -> Vec<Target> {
        let mut targets = Vec::new();
        if let Some(documents) = dirs::document_dir() {
            if windows_powershell_loads_profiles() {
                targets.push(Target {
                    label: "Windows PowerShell".into(),
                    file: documents.join("WindowsPowerShell").join("profile.ps1"),
                    family: Family::PowerShell,
                    style: PathStyle::Windows,
                    create: true,
                });
            }
            if exe_in_path("pwsh.exe")
                || Path::new(r"C:\Program Files\PowerShell\7\pwsh.exe").is_file()
            {
                targets.push(Target {
                    label: "PowerShell 7".into(),
                    file: documents.join("PowerShell").join("profile.ps1"),
                    family: Family::PowerShell,
                    style: PathStyle::Windows,
                    create: true,
                });
            }
        }
        // Git Bash: el HOME es el del usuario (o HOME, si lo cambió).
        let git = reg_string(
            &RegKey::predef(HKEY_LOCAL_MACHINE),
            r"SOFTWARE\GitForWindows",
            "InstallPath",
        )
        .map(PathBuf::from)
        .filter(|path| path.join("bin").join("bash.exe").is_file());
        if let Some(git) = git {
            let home = std::env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|home| home.is_dir())
                .or_else(dirs::home_dir);
            if let Some(home) = home {
                targets.extend(posix_targets(
                    &home,
                    Some(&git.join("usr").join("bin")),
                    "Git Bash",
                    PathStyle::Msys,
                ));
            }
        }
        for root in msys2_roots() {
            let home = root.join("home").join(user_name());
            if home.is_dir() {
                targets.extend(posix_targets(
                    &home,
                    Some(&root.join("usr").join("bin")),
                    "MSYS2",
                    PathStyle::Msys,
                ));
            }
        }
        let cygwin = reg_string(
            &RegKey::predef(HKEY_LOCAL_MACHINE),
            r"SOFTWARE\Cygwin\setup",
            "rootdir",
        )
        .map(PathBuf::from)
        .filter(|path| path.join("bin").join("bash.exe").is_file());
        if let Some(root) = cygwin {
            let home = root.join("home").join(user_name());
            if home.is_dir() {
                targets.extend(posix_targets(
                    &home,
                    Some(&root.join("bin")),
                    "Cygwin",
                    PathStyle::Cygwin,
                ));
            }
        }
        if let Some(config) = dirs::config_dir() {
            if exe_in_path("nu.exe") || Path::new(r"C:\Program Files\nu\bin\nu.exe").is_file() {
                targets.push(Target {
                    label: "Nushell".into(),
                    file: config.join("nushell").join("config.nu"),
                    family: Family::Nu,
                    style: PathStyle::Windows,
                    create: true,
                });
            }
            if exe_in_path("elvish.exe") {
                targets.push(Target {
                    label: "Elvish".into(),
                    file: config.join("elvish").join("rc.elv"),
                    family: Family::Elvish,
                    style: PathStyle::Windows,
                    create: true,
                });
            }
        }
        if exe_in_path("xonsh.exe") {
            if let Some(home) = dirs::home_dir() {
                targets.push(Target {
                    label: "xonsh".into(),
                    file: home.join(".xonshrc"),
                    family: Family::Xonsh,
                    style: PathStyle::Windows,
                    create: true,
                });
            }
        }
        if wsl {
            targets.extend(wsl_targets());
        }
        targets
    }

    fn state() -> Option<RegKey> {
        RegKey::predef(HKEY_CURRENT_USER)
            .create_subkey(STATE_KEY)
            .ok()
            .map(|(key, _)| key)
    }

    fn write_target(target: &Target, exe: &str, dir: &str) -> Result<bool, String> {
        let exists = target.file.is_file();
        if !exists && !target.create {
            return Ok(false);
        }
        let text = if exists {
            std::fs::read_to_string(&target.file).map_err(|error| error.to_string())?
        } else {
            String::new()
        };
        let block = block(
            target.family,
            &convert_path(dir, target.style),
            &convert_path(exe, target.style),
            &target.label.replace(' ', "_"),
        );
        let windows_file =
            target.style == PathStyle::Windows && target.family == Family::PowerShell;
        let mut updated = with_block(&text, &block);
        if windows_file {
            updated = updated.replace("\r\n", "\n").replace('\n', "\r\n");
        }
        if updated == text {
            return Ok(true);
        }
        if let Some(parent) = target.file.parent() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        std::fs::write(&target.file, updated)
            .map_err(|error| format!("{}: {error}", target.file.display()))?;
        if let Some(state) = state() {
            let key = target.file.to_string_lossy().to_string();
            if state.get_value::<String, _>(&key).is_err() {
                let _ = state.set_value(
                    &key,
                    &format!(
                        "{}|{}",
                        if exists { "existia" } else { "creado" },
                        target.label
                    ),
                );
            }
        }
        Ok(true)
    }

    fn remove_file_block(file: &Path, created: bool) {
        let Ok(text) = std::fs::read_to_string(file) else {
            return;
        };
        let cleaned = without_block(&text);
        if cleaned == text {
            return;
        }
        if created && cleaned.trim().is_empty() {
            let _ = std::fs::remove_file(file);
        } else {
            let _ = std::fs::write(file, cleaned);
        }
    }

    fn set_autorun(enabled: bool, exe: &str, dir: &str) -> Result<(), String> {
        let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
            .create_subkey(AUTORUN_KEY)
            .map_err(|error| error.to_string())?;
        let current: String = key.get_value("AutoRun").unwrap_or_default();
        let updated = if enabled {
            autorun_with(&current, &cmd_fragment(dir, exe))
        } else {
            autorun_without(&current)
        };
        if updated == current {
            return Ok(());
        }
        if updated.trim().is_empty() {
            let _ = key.delete_value("AutoRun");
            Ok(())
        } else {
            key.set_value("AutoRun", &updated)
                .map_err(|error| error.to_string())
        }
    }

    /// Pone o quita el paso del banner en todas las shells. Al poner también
    /// mira dentro de las distros de WSL (puede arrancarlas); la reparación del
    /// arranque no.
    pub fn set_installed(enabled: bool) -> Result<(), String> {
        set_installed_with(enabled, enabled)
    }

    pub fn set_installed_with(enabled: bool, wsl: bool) -> Result<(), String> {
        let exe = std::env::current_exe()
            .map(|exe| exe.to_string_lossy().into_owned())
            .map_err(|error| error.to_string())?;
        let dir = marker_dir().to_string_lossy().into_owned();
        set_autorun(enabled, &exe, &dir)?;
        if enabled {
            let mut errors = Vec::new();
            for target in targets(wsl) {
                if let Err(error) = write_target(&target, &exe, &dir) {
                    errors.push(error);
                }
            }
            if !errors.is_empty() {
                log_warn!(
                    "Banner de las consolas traspasadas: no se pudo poner en todas las shells",
                    serde_json::json!({ "errors": errors })
                );
            }
        } else if let Some(state) = state() {
            for (file, value) in state.enum_values().flatten() {
                let created = value.to_string().starts_with("creado");
                remove_file_block(Path::new(&file), created);
            }
            let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(STATE_KEY);
            let _ = std::fs::remove_dir_all(marker_dir());
        }
        Ok(())
    }

    /// Las shells con el paso puesto (para Ajustes).
    pub fn installed_shells() -> Vec<String> {
        let mut shells = Vec::new();
        let autorun: Option<String> = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(AUTORUN_KEY)
            .and_then(|key| key.get_value("AutoRun"))
            .ok();
        if autorun.is_some_and(|value: String| value.contains(CMD_TAG)) {
            shells.push("cmd".to_string());
        }
        if let Ok(state) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(STATE_KEY) {
            for (_, value) in state.enum_values().flatten() {
                let value = value.to_string();
                if let Some((_, label)) = value.split_once('|') {
                    shells.push(label.to_string());
                }
            }
        }
        shells
    }

    /// `wterminal banner --if-adopted --label <shell>`: imprime el banner si
    /// esta consola es la que se acaba de traspasar. Devuelve el código.
    pub fn print_if_adopted(label: &str) -> i32 {
        use windows::Win32::Storage::FileSystem::{
            CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_GENERIC_READ, FILE_GENERIC_WRITE,
            FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
        };
        use windows::Win32::System::Console::{
            AttachConsole, GetConsoleMode, GetConsoleProcessList, GetConsoleScreenBufferInfo,
            SetConsoleMode, WriteConsoleW, ATTACH_PARENT_PROCESS, CONSOLE_MODE,
            CONSOLE_SCREEN_BUFFER_INFO, ENABLE_VIRTUAL_TERMINAL_PROCESSING,
        };
        let dir = marker_dir();
        let Ok(entries) = std::fs::read_dir(&dir) else {
            return 0;
        };
        let now = SystemTime::now();
        let mut pending = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(pid) = path
                .file_name()
                .and_then(|name| name.to_str())
                .and_then(|name| name.strip_suffix(".pending"))
                .and_then(|pid| pid.parse::<u32>().ok())
            else {
                continue;
            };
            let age = entry
                .metadata()
                .and_then(|meta| meta.modified())
                .ok()
                .and_then(|modified| now.duration_since(modified).ok())
                .map_or(u64::MAX, |age| age.as_secs());
            if age > MARKER_SECONDS {
                let _ = std::fs::remove_file(&path);
                continue;
            }
            pending.push((pid, age));
        }
        if pending.is_empty() {
            return 0;
        }
        let prefs = crate::preferences::current();
        if !(prefs.handoff_banner && prefs.show_system_banner) {
            return 0;
        }
        // SAFETY: llamadas de consola con búferes propios.
        unsafe {
            let _ = AttachConsole(ATTACH_PARENT_PROCESS);
            let mut pids = vec![0u32; 64];
            let count = GetConsoleProcessList(&mut pids) as usize;
            pids.truncate(count.min(pids.len()));
            let Some(pid) = adopted_pid(&pending, &pids, MARKER_SECONDS) else {
                return 0;
            };
            let _ = std::fs::remove_file(dir.join(format!("{pid}.pending")));
            let name: Vec<u16> = "CONOUT$".encode_utf16().chain(Some(0)).collect();
            let Ok(out) = CreateFileW(
                windows::core::PCWSTR(name.as_ptr()),
                (FILE_GENERIC_READ | FILE_GENERIC_WRITE).0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_FLAGS_AND_ATTRIBUTES(0),
                None,
            ) else {
                return 1;
            };
            let mut mode = CONSOLE_MODE::default();
            if GetConsoleMode(out, &mut mode).is_ok() {
                let _ = SetConsoleMode(out, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING);
            }
            let mut info = CONSOLE_SCREEN_BUFFER_INFO::default();
            let (cols, rows) = if GetConsoleScreenBufferInfo(out, &mut info).is_ok() {
                (
                    (info.srWindow.Right - info.srWindow.Left + 1).max(20) as u16,
                    (info.srWindow.Bottom - info.srWindow.Top + 1).max(5) as u16,
                )
            } else {
                (120, 30)
            };
            let t = crate::i18n::Translator::new(&crate::i18n::active_language());
            let banner = crate::system_info::build_banner(
                &label.replace('_', " "),
                crate::identity::current().name,
                cols,
                rows,
                1,
                &t,
            );
            // El mismo salto inicial que el banner de una pestaña normal
            // (`session_files`): el margen de arriba (16-12, Romen: «no respeta
            // el margen superior»).
            let text = format!("\x1b[H\x1b[2J\x1b[3J\r\n{banner}");
            let wide: Vec<u16> = text.encode_utf16().collect();
            let mut written = 0u32;
            let _ = WriteConsoleW(out, &wide, Some(&mut written), None);
            let _ = SetConsoleMode(out, mode);
            let _ = windows::Win32::Foundation::CloseHandle(out);
        }
        0
    }
}

#[cfg(not(windows))]
pub fn set_installed(_enabled: bool) -> Result<(), String> {
    Ok(())
}

#[cfg(not(windows))]
pub fn installed_shells() -> Vec<String> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn las_rutas_se_ven_desde_cada_shell() {
        let path = r"C:\Users\Ana\AppData\Local\WTerminal\handoff";
        assert_eq!(convert_path(path, PathStyle::Windows), path);
        assert_eq!(
            convert_path(path, PathStyle::Msys),
            "/c/Users/Ana/AppData/Local/WTerminal/handoff"
        );
        assert_eq!(
            convert_path(path, PathStyle::Cygwin),
            "/cygdrive/c/Users/Ana/AppData/Local/WTerminal/handoff"
        );
        assert_eq!(
            convert_path(path, PathStyle::Wsl),
            "/mnt/c/Users/Ana/AppData/Local/WTerminal/handoff"
        );
    }

    #[test]
    fn el_bloque_se_pone_y_se_quita_dejando_el_archivo_igual() {
        let original = "alias ll='ls -l'\nexport X=1\n";
        let block = block(Family::Posix, "/c/x", "/c/w/wterminal.exe", "Git_Bash");
        let with = with_block(original, &block);
        assert!(with.contains(BLOCK_START) && with.contains("banner --if-adopted"));
        assert_eq!(
            with_block(&with, &block),
            with,
            "poner dos veces no duplica"
        );
        assert_eq!(without_block(&with), original);
        // Un archivo que solo tenía el bloque queda vacío.
        assert!(without_block(&with_block("", &block)).trim().is_empty());
        // Sin bloque, no cambia.
        assert_eq!(without_block(original), original);
    }

    #[test]
    fn cada_familia_tiene_su_paso() {
        for family in [
            Family::PowerShell,
            Family::Posix,
            Family::Fish,
            Family::Nu,
            Family::Xonsh,
            Family::Elvish,
        ] {
            let text = block(family, r"C:\d", r"C:\w\wterminal.exe", "x");
            assert!(text.contains("banner --if-adopted"), "{family:?}");
            assert!(text.contains(".pending"), "{family:?}");
            assert_eq!(without_block(&text).trim(), "", "{family:?}");
        }
        // Las comillas de sh no se rompen con un apóstrofo en la ruta.
        assert!(block(Family::Posix, "/c/O'Neil", "/c/w.exe", "x").contains(r"'/c/O'\''Neil'"));
    }

    #[test]
    fn el_autorun_de_cmd_conserva_lo_de_clink() {
        let clink = r#""C:\clink\clink.bat" inject --autorun --profile ~\clink"#;
        let fragment = cmd_fragment(r"C:\d", r"C:\w\wterminal.exe");
        let with = autorun_with(clink, &fragment);
        assert!(with.starts_with(clink) && with.ends_with(CMD_TAG));
        assert_eq!(
            autorun_with(&with, &fragment),
            with,
            "poner dos veces no duplica"
        );
        assert_eq!(autorun_without(&with), clink);
        assert_eq!(autorun_with("", &fragment), fragment);
        assert_eq!(autorun_without(&fragment), "");
        // Si Clink se reinstala detrás de nosotros, lo suyo sigue.
        let after = format!("{fragment} & {clink}");
        assert_eq!(autorun_without(&after), clink);
    }

    #[test]
    fn solo_la_consola_adoptada_y_reciente_lleva_banner() {
        let pending = [(10, 3), (20, 120)];
        assert_eq!(adopted_pid(&pending, &[5, 10], 60), Some(10));
        assert_eq!(adopted_pid(&pending, &[20], 60), None, "marca caducada");
        assert_eq!(adopted_pid(&pending, &[7, 8], 60), None, "otra consola");
    }
}
