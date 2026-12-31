//! Qué shells/entornos hay disponibles en el sistema del usuario, para poblar
//! el selector de entorno y decidir cómo traducir los alias.
//!
//! Port de `electron/main/shellDetect.js`. Las shells nativas se detectan aquí;
//! WSL, Docker, ADB y los intérpretes de lenguajes los aportan `wsl_env`,
//! `docker_env`, `android_env` y `language_env`, y `detect_environments` los
//! junta todos.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub mod agent_chat;
pub mod agent_chat_history;
pub mod agent_guide;
pub mod ai;
pub mod ai_cli_defaults;
pub mod ai_keys;
pub mod android;
pub mod docker;
pub mod languages;
pub mod wsl;

use self::wsl as wsl_env;
use crate::path_env::which;
use crate::platform::traits::HostPlatform;

/// Cómo se llega hasta la shell. Determina si las rutas del host valen dentro
/// de ella y si se le pueden pasar archivos de inicialización.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Transport {
    /// Se ejecuta en el propio sistema: las rutas del host valen tal cual.
    Native,
    /// Git Bash: el host se ve como `/c/...`.
    Msys,
    /// `wsl.exe`: el host se ve como `/mnt/c/...`.
    Wsl,
    /// Dentro de un contenedor: no comparte el sistema de archivos del host.
    Docker,
    /// `adb shell`: tampoco lo comparte.
    Android,
    /// `wine cmd`: las unidades se ven como `Z:\`.
    Wine,
}

impl Transport {
    /// Docker, ADB y Wine no llegan a los temporales del host: allí el backend
    /// entrega el banner como salida PTY y no carga aliases del host.
    pub fn loads_host_files(self) -> bool {
        matches!(self, Transport::Native | Transport::Msys | Transport::Wsl)
    }
}

/// La familia de sintaxis de la shell, que decide cómo se escriben sus alias.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ShellKind {
    Cmd,
    Powershell,
    Bash,
    Zsh,
    Fish,
    Sh,
    /// Un intérprete interactivo de lenguaje (Python, Node, irb...). No es una
    /// shell: no admite alias ni comandos, y quien quiera ejecutar algo tiene
    /// que buscarse una pestaña de verdad.
    Repl,
    /// La shell de un dispositivo Android. No es ninguna de las familias
    /// conocidas (allí la shell es mksh), así que tampoco recibe alias.
    Android,
}

impl ShellKind {
    pub fn from_name(name: &str) -> ShellKind {
        match name {
            "cmd" => ShellKind::Cmd,
            "powershell" | "pwsh" => ShellKind::Powershell,
            "zsh" => ShellKind::Zsh,
            "fish" => ShellKind::Fish,
            "sh" => ShellKind::Sh,
            _ => ShellKind::Bash,
        }
    }
}

pub const SYSTEM_SHELLS_GROUP: &str = "Shells del sistema";

/// LTerminal pinta su propio banner de bienvenida. Fish, sin embargo, puede
/// ejecutar `fish_greeting` desde la configuración del usuario antes de leer
/// el inicializador de la pestaña; en CachyOS ese saludo lanza `fastfetch` y
/// bajo un PTY puede tardar varios segundos. `-C` se ejecuta después de leer la
/// configuración, por lo que solo desactiva el saludo de esta sesión y no
/// modifica ningún archivo ni preferencia del usuario.
const FISH_ARGS: &[&str] = &["-i", "-C", "functions -e fish_greeting"];

/// Los alias de ejecución de aplicaciones de Microsoft Store viven dentro del
/// perfil interactivo. Funcionan para ese usuario, pero un proceso lanzado con
/// el token de TrustedInstaller no puede resolverlos ni acceder a su destino.
/// Para una shell NSudo hace falta un ejecutable real (MSI/ZIP o el PowerShell
/// incluido con Windows), no el `pwsh.exe` diminuto de `WindowsApps`.
fn usable_from_service_token(path: &Path) -> bool {
    let normalized = path.to_string_lossy().replace('/', "\\").to_lowercase();
    !normalized.contains("\\appdata\\local\\microsoft\\windowsapps\\")
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Environment {
    pub id: String,
    pub label: String,
    pub kind: ShellKind,
    pub transport: Transport,
    pub exe: String,
    #[serde(default)]
    pub args: Vec<String>,
    /// Apartado del desplegable. Las shells del sistema van todas al mismo,
    /// separadas de Docker y de ADB.
    pub group: String,
    /// Nombre del binario cuando no coincide con `kind` (`pwsh` -> powershell).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shell: Option<String>,
    /// Distribución WSL a la que pertenece, si viene de ahí.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub distro: Option<String>,
    /// La distro no ve los discos de Windows donde WTerminal los espera
    /// (`automount` apagado o con otra raíz en `wsl.conf`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub host_files_hidden: bool,
    /// Aviso que se pinta en amarillo bajo el banner de la pestaña.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Directorio propio del entorno, cuando no puede heredar el del host
    /// (Docker monta una carpeta fija).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub initial_host_cwd: Option<String>,
    /// A qué carpeta del host corresponde el `~` de esta shell. Sin esto, un
    /// prompt que enseñe `~` no se puede traducir a una ruta navegable.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host_home: Option<String>,
    /// Los dos extremos de la carpeta que Docker monta dentro del contenedor:
    /// qué se ve desde el host y en qué punto del contenedor aparece.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host_root: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub container_root: Option<String>,
    /// Aparece en el selector pero no se puede abrir todavía: un dispositivo
    /// Android sin autorizar, por ejemplo. Verlo con su estado es más útil que
    /// no verlo, y el motivo va en `note`.
    #[serde(default = "yes")]
    pub available: bool,
    /// No sirve como "la shell del sistema" para lanzar scripts del panel: se
    /// elige a mano desde el selector, nunca automáticamente.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_auto_select: bool,
    /// Es un intérprete de lenguaje, no una shell. Ver `ShellKind::Repl`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub repl: bool,
    /// Qué lenguaje, cuando `repl` es cierto.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
}

// Los entornos se construyen desde cinco módulos distintos y casi todos sus
// campos son opcionales. Con `Default` cada uno rellena solo lo suyo y
// `..Default::default()` cubre el resto, en vez de repetir una docena de
// `None` en cada sitio.
impl Default for Environment {
    fn default() -> Self {
        Environment {
            id: String::new(),
            label: String::new(),
            kind: ShellKind::Bash,
            transport: Transport::Native,
            exe: String::new(),
            args: Vec::new(),
            group: SYSTEM_SHELLS_GROUP.to_string(),
            shell: None,
            distro: None,
            host_files_hidden: false,
            note: None,
            initial_host_cwd: None,
            host_home: None,
            host_root: None,
            container_root: None,
            available: true,
            no_auto_select: false,
            repl: false,
            language: None,
        }
    }
}

fn yes() -> bool {
    true
}

impl Environment {
    /// Si esta shell puede leer los temporales que genera la app.
    pub fn loads_host_files(&self) -> bool {
        self.transport.loads_host_files() && !self.host_files_hidden
    }

    pub fn new(id: &str, label: &str, kind: ShellKind, exe: &str, args: &[&str]) -> Environment {
        Environment {
            id: id.to_string(),
            label: label.to_string(),
            kind,
            exe: exe.to_string(),
            args: args.iter().map(|arg| arg.to_string()).collect(),
            ..Default::default()
        }
    }
}

/// Windows incluye varios lanzadores llamados `bash.exe` (WSL antiguo,
/// utilidades de terceros, etc.). Solo una ruta que pertenezca a una
/// instalación real de Git for Windows debe usar el transporte MSYS (`/c/...`).
/// Confundir el lanzador de WSL con Git Bash producía rutas inválidas dentro de
/// Ubuntu, donde el mismo archivo vive bajo `/mnt/c/...`.
pub fn is_git_bash_path(candidate: &str) -> bool {
    if candidate.is_empty() {
        return false;
    }
    let normalized = candidate.replace('/', "\\").to_lowercase();
    normalized.ends_with("\\git\\bin\\bash.exe")
        || normalized.ends_with("\\git\\usr\\bin\\bash.exe")
}

/// El bash de Git, si escribir `bash` en cmd o PowerShell abre otro: con WSL
/// instalado, el de `System32`, que no entiende las rutas `/c/…`.
pub fn git_bash_behind_wsl() -> Option<String> {
    if !cfg!(windows) {
        return None;
    }
    let git_bash = find_git_bash()?;
    let typed = which("bash").and_then(|bash| bash.parent().map(Path::to_path_buf));
    (typed.as_deref() != git_bash.parent()).then(|| git_bash.to_string_lossy().into_owned())
}

pub fn find_git_bash() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    for key in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(root) = std::env::var_os(key) {
            let root = Path::new(&root);
            candidates.push(root.join("Git").join("bin").join("bash.exe"));
            candidates.push(root.join("Git").join("usr").join("bin").join("bash.exe"));
        }
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let programs = Path::new(&local).join("Programs").join("Git");
        candidates.push(programs.join("bin").join("bash.exe"));
        candidates.push(programs.join("usr").join("bin").join("bash.exe"));
    }
    candidates.extend(which("bash.exe"));
    candidates.extend(which("bash"));

    let known = candidates.into_iter().find(|candidate| {
        candidate.to_str().map(is_git_bash_path).unwrap_or(false) && candidate.exists()
    });
    if known.is_some() {
        return known;
    }
    // Git for Windows fuera de sus sitios de siempre (04-12): el catálogo lo
    // instala en la carpeta propia (`<programas>\Git.Git`), y sin esto la VM
    // con Git instalado así no ofrecía Git Bash. Se busca junto al `git.exe`
    // del PATH y en la carpeta de programas de WTerminal.
    let mut roots: Vec<PathBuf> = crate::process::extra_environment()
        .into_iter()
        .filter(|(key, _)| key == "WTERMINAL_PROGRAMS")
        .map(|(_, value)| PathBuf::from(value).join("Git.Git"))
        .collect();
    if let Some(programs) = std::env::var_os("WTERMINAL_PROGRAMS") {
        roots.push(PathBuf::from(programs).join("Git.Git"));
    }
    let exists = |path: &Path| path.exists();
    if let Some(git) = which("git.exe") {
        roots.extend(git_for_windows_root(&git, &exists));
    }
    roots
        .into_iter()
        .find_map(|root| git_bash_in_root(&root, &exists))
}

/// La carpeta de Git for Windows a la que pertenece un `git.exe`
/// (`<raíz>\cmd`, `<raíz>\bin`, `<raíz>\mingw64\bin` o `<raíz>\ucrt64\bin`,
/// que es donde lo deja Git for Windows 2.56), solo si lo es de verdad: tiene
/// `git-bash.exe` o `cmd\git.exe`. El `git.exe` de MSYS2 (`msys64\usr\bin` o
/// `msys64\ucrt64\bin`) no cuenta: su bash no es Git Bash.
pub fn git_for_windows_root(git_exe: &Path, exists: &dyn Fn(&Path) -> bool) -> Option<PathBuf> {
    let dir = git_exe.parent()?;
    let dir_name = dir.file_name()?.to_string_lossy().to_lowercase();
    let parent = dir.parent()?;
    let parent_name = parent
        .file_name()
        .map(|name| name.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let root = match (dir_name.as_str(), parent_name.as_str()) {
        ("bin", "mingw64" | "mingw32" | "ucrt64" | "clang64" | "clangarm64") => parent.parent()?,
        ("cmd" | "bin", _) => parent,
        _ => return None,
    };
    (exists(&root.join("git-bash.exe")) || exists(&root.join("cmd").join("git.exe")))
        .then(|| root.to_path_buf())
}

/// El bash de una carpeta de Git for Windows, si está.
pub fn git_bash_in_root(root: &Path, exists: &dyn Fn(&Path) -> bool) -> Option<PathBuf> {
    [
        root.join("bin").join("bash.exe"),
        root.join("usr").join("bin").join("bash.exe"),
    ]
    .into_iter()
    .find(|candidate| exists(candidate))
}

pub(crate) fn detect_windows_shells() -> Vec<Environment> {
    let mut envs = Vec::new();
    // El inicializador de cada pestaña se escribe en un .ps1 temporal. Una
    // política local "Restricted" impediría cargarlo si PowerShell heredase
    // la política del usuario. Este argumento solo afecta al proceso de la
    // pestaña: no modifica la política del sistema ni la del perfil.
    const POWERSHELL_ARGS: &[&str] = &["-NoLogo", "-ExecutionPolicy", "Bypass"];

    let comspec = std::env::var("COMSPEC").unwrap_or_else(|_| "cmd.exe".to_string());
    envs.push(Environment::new(
        "cmd",
        "cmd.exe",
        ShellKind::Cmd,
        &comspec,
        // /d desactiva AutoRun. Una entrada de AutoRun rota o heredada de
        // otra terminal no debe poder impedir que nazca la primera pestaña.
        &["/d"],
    ));

    if let Some(ps5) = which("powershell.exe").or_else(|| which("powershell")) {
        envs.push(Environment::new(
            "powershell",
            "Windows PowerShell",
            ShellKind::Powershell,
            &ps5.to_string_lossy(),
            POWERSHELL_ARGS,
        ));
    }

    if let Some(ps7) = which("pwsh.exe").or_else(|| which("pwsh")) {
        envs.push(Environment::new(
            "pwsh",
            "PowerShell 7",
            ShellKind::Powershell,
            &ps7.to_string_lossy(),
            POWERSHELL_ARGS,
        ));
    }

    // NSudo conserva el ConPTY heredado con `-UseCurrentConsole`. `-Wait`
    // mantiene vivo el proceso raíz de la pestaña mientras la shell elevada
    // esté abierta, de modo que entrada, salida y redimensionado siguen dentro
    // del marco de WTerminal. NSudo exige un padre elevado: sin él termina
    // con -1, así que se abre directo, a través de gsudo o del sudo de
    // Windows «en línea», o se ofrece deshabilitado explicando qué hacer.
    if let Some(nsudo) = crate::platform::nsudo_path() {
        let t = crate::i18n::Translator::new(&crate::i18n::active_language());
        let launcher = current_nsudo_launcher();
        let base_note = t.t(
            "env.nsudoNote",
            "Sesión TrustedInstaller con todos los privilegios. Úsala solo para tareas administrativas concretas.",
        );
        let (exe, prefix, available, note) = nsudo_launch_parts(&launcher, &nsudo, &base_note, &t);
        let with_prefix = |rest: &[&str]| -> Vec<String> {
            prefix
                .iter()
                .cloned()
                .chain(rest.iter().map(|arg| (*arg).to_string()))
                .collect()
        };
        let mut cmd = Environment::new(
            "nsudo:cmd",
            "CMD · TrustedInstaller (NSudo)",
            ShellKind::Cmd,
            &exe,
            &[],
        );
        cmd.args = with_prefix(&[
            "-Wait",
            "-UseCurrentConsole",
            "-U:T",
            "-P:E",
            &comspec,
            "/d",
        ]);
        cmd.group = "Shells elevadas · NSudo".to_string();
        cmd.shell = Some("cmd".to_string());
        cmd.note = Some(note.clone());
        cmd.available = available;
        cmd.no_auto_select = true;
        envs.push(cmd);

        if let Some(ps_exe) = which("pwsh.exe")
            .or_else(|| which("pwsh"))
            .filter(|path| usable_from_service_token(path))
            .or_else(|| which("powershell.exe"))
            .or_else(|| which("powershell"))
            .filter(|path| usable_from_service_token(path))
        {
            let target = ps_exe.to_string_lossy().to_string();
            let shell = if target.to_lowercase().contains("pwsh") {
                "pwsh"
            } else {
                "powershell"
            };
            let mut ps = Environment::new(
                "nsudo:powershell",
                "PowerShell · TrustedInstaller (NSudo)",
                ShellKind::Powershell,
                &exe,
                &[],
            );
            ps.args = with_prefix(&[
                "-Wait",
                "-UseCurrentConsole",
                "-U:T",
                "-P:E",
                &target,
                "-NoLogo",
                "-ExecutionPolicy",
                "Bypass",
            ]);
            ps.group = "Shells elevadas · NSudo".to_string();
            ps.shell = Some(shell.to_string());
            ps.note = Some(note.clone());
            ps.available = available;
            ps.no_auto_select = true;
            envs.push(ps);
        }
    }

    // Shells de administrador con gsudo (21-11), como las de NSudo pero con la
    // cuenta del usuario: Windows pide permiso (UAC) al abrirlas y solo esa
    // pestaña es administrador. Si WTerminal ya lo es, sobran: cualquier
    // shell normal ya lo es.
    #[cfg(windows)]
    let gsudo_shells = !crate::platform::is_process_elevated();
    #[cfg(not(windows))]
    let gsudo_shells = false;
    if gsudo_shells {
        if let Some(gsudo) = crate::platform::gsudo_path() {
            let gsudo = gsudo.to_string_lossy().to_string();
            let t = crate::i18n::Translator::new(&crate::i18n::active_language());
            let note = t.t(
                "env.gsudoNote",
                "Shell de administrador con tu cuenta. Windows pedirá permiso (UAC) al abrirla y solo esta pestaña será administrador.",
            );
            let mut cmd = Environment::new(
                "gsudo:cmd",
                "CMD · administrador (gsudo)",
                ShellKind::Cmd,
                &gsudo,
                &[],
            );
            cmd.args = vec![comspec.clone(), "/d".to_string()];
            cmd.group = "Shells elevadas · gsudo".to_string();
            cmd.shell = Some("cmd".to_string());
            cmd.note = Some(note.clone());
            cmd.no_auto_select = true;
            envs.push(cmd);
            if let Some(ps_exe) = which("pwsh.exe")
                .or_else(|| which("pwsh"))
                .or_else(|| which("powershell.exe"))
                .or_else(|| which("powershell"))
            {
                let target = ps_exe.to_string_lossy().to_string();
                let shell = if target.to_lowercase().contains("pwsh") {
                    "pwsh"
                } else {
                    "powershell"
                };
                let mut ps = Environment::new(
                    "gsudo:powershell",
                    "PowerShell · administrador (gsudo)",
                    ShellKind::Powershell,
                    &gsudo,
                    &[],
                );
                ps.args = std::iter::once(target)
                    .chain(POWERSHELL_ARGS.iter().map(|arg| (*arg).to_string()))
                    .collect();
                ps.group = "Shells elevadas · gsudo".to_string();
                ps.shell = Some(shell.to_string());
                ps.note = Some(note);
                ps.no_auto_select = true;
                envs.push(ps);
            }
        }
    }

    if let Some(git_bash) = find_git_bash() {
        let mut env = Environment::new(
            "gitbash",
            "Git Bash · bash",
            ShellKind::Bash,
            &git_bash.to_string_lossy(),
            &["--login", "-i"],
        );
        env.transport = Transport::Msys;
        env.shell = Some("bash".to_string());
        envs.push(env);
    }

    // Las que instala el grupo «Shells» de Dependencias. Igual que en Linux, en
    // el modo seguro de REPL: su sintaxis es propia y no se les inyectan alias.
    for (id, label) in OWN_SYNTAX_SHELLS {
        if let Some(exe) = which(id) {
            envs.push(own_syntax_shell(id, label, &exe.to_string_lossy()));
        }
    }

    envs
}

/// Las shells con sintaxis propia que se ofrecen en Windows: su orden y su
/// nombre.
const OWN_SYNTAX_SHELLS: [(&str, &str); 3] =
    [("nu", "Nushell"), ("xonsh", "Xonsh"), ("elvish", "Elvish")];

/// El entorno de una shell con sintaxis propia en Windows: como en Linux
/// (`detect_unix_shells`), pero con su nombre completo en el selector.
fn own_syntax_shell(id: &str, label: &str, exe: &str) -> Environment {
    let mut env = Environment::new(id, label, ShellKind::Repl, exe, &[]);
    env.shell = Some(id.to_string());
    env.repl = true;
    env.no_auto_select = true;
    env.note =
        Some("Shell con sintaxis propia; no se inyectan alias POSIX automáticamente.".to_string());
    env
}

fn detect_unix_shells() -> Vec<Environment> {
    let mut envs = Vec::new();
    let defs: [(&str, ShellKind, &[&str]); 8] = [
        ("bash", ShellKind::Bash, &["-i"]),
        ("zsh", ShellKind::Zsh, &["-i"]),
        ("fish", ShellKind::Fish, FISH_ARGS),
        ("sh", ShellKind::Sh, &["-i"]),
        ("pwsh", ShellKind::Powershell, &["-NoLogo"]),
        // Estas shells tienen gramáticas propias. Se abren como sesiones
        // interactivas completas, pero usan el modo seguro de REPL para no
        // inyectarles alias POSIX que podrían romper su arranque.
        ("nu", ShellKind::Repl, &[]),
        ("xonsh", ShellKind::Repl, &[]),
        ("elvish", ShellKind::Repl, &[]),
    ];

    for (name, kind, args) in defs {
        let Some(exe) = which(name) else { continue };
        // Para bash/zsh/fish/sh el nombre y el tipo coinciden: "fish · fish" no
        // aporta nada, así que solo se desdobla cuando de verdad son cosas
        // distintas (pwsh -> PowerShell).
        let label = if name == "pwsh" {
            "PowerShell · pwsh".to_string()
        } else {
            name.to_string()
        };
        let mut env = Environment::new(name, &label, kind, &exe.to_string_lossy(), args);
        env.shell = Some(name.to_string());
        if kind == ShellKind::Repl {
            env.repl = true;
            env.no_auto_select = true;
            env.note = Some(
                "Shell con sintaxis propia; no se inyectan alias POSIX automáticamente."
                    .to_string(),
            );
        }
        envs.push(env);
    }

    // Wine trae su propio cmd.exe: es la única forma de abrir una sesión CMD
    // fuera de Windows, y el panel ya ofrece instalarlo desde "Compatibilidad
    // Windows". Si está, aparece como entorno igual que cualquier shell.
    if let Some(wine) = which("wine") {
        let mut env = Environment::new(
            "wine-cmd",
            "cmd.exe · Wine",
            ShellKind::Cmd,
            &wine.to_string_lossy(),
            &["cmd"],
        );
        env.transport = Transport::Wine;
        env.no_auto_select = true;
        env.note = Some(
            "CMD proporcionado por Wine. Sirve para .bat/.cmd sencillos, pero no es Windows: \
             las unidades se ven como Z:\\ (raíz del sistema) y lo que dependa del registro \
             o de servicios de Windows fallará."
                .to_string(),
        );
        envs.push(env);
    }

    envs
}

/// Las shells nativas del sistema. No habla con ningún servicio externo, así
/// que es lo bastante rápida para el arranque de la primera ventana.
/// Cómo se abre NSudo, que exige un proceso padre con permisos de
/// administrador.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NsudoLauncher {
    /// WTerminal ya es administrador.
    Direct,
    /// A través de gsudo o del sudo de Windows «en línea» (ruta del
    /// ejecutable): Windows pide el UAC y la shell elevada queda en la misma
    /// pestaña, sin elevar el resto de WTerminal.
    Through(String),
    /// No hay forma de elevar desde aquí: se ofrece deshabilitado con el
    /// motivo, en vez de terminar con -1 al abrirlo.
    NeedsAdmin,
}

impl NsudoLauncher {
    pub fn as_str(&self) -> &'static str {
        match self {
            NsudoLauncher::Direct => "direct",
            NsudoLauncher::Through(helper) if helper.to_ascii_lowercase().contains("gsudo") => {
                "gsudo"
            }
            NsudoLauncher::Through(_) => "windows-sudo",
            NsudoLauncher::NeedsAdmin => "needs-admin",
        }
    }
}

/// Elige el lanzador: elevado → directo; si no, gsudo (si está instalado) y
/// después el sudo de Windows solo en modo «en línea» (los otros modos abren
/// otra ventana o no aceptan entrada).
pub fn nsudo_launcher(
    elevated: bool,
    gsudo: Option<String>,
    inline_windows_sudo: Option<String>,
) -> NsudoLauncher {
    if elevated {
        return NsudoLauncher::Direct;
    }
    gsudo
        .or(inline_windows_sudo)
        .map(NsudoLauncher::Through)
        .unwrap_or(NsudoLauncher::NeedsAdmin)
}

/// Si se ofrece instalar gsudo (14-11, Romen): NSudo está instalado y esta
/// copia no puede abrir sus pestañas (no es administrador, ni hay gsudo ni el
/// sudo de Windows en línea). Nunca en las pruebas E2E: un aviso que no
/// esperan movería la terminal.
pub fn offer_gsudo(nsudo_installed: bool, launcher: &NsudoLauncher, e2e: bool) -> bool {
    nsudo_installed && *launcher == NsudoLauncher::NeedsAdmin && !e2e
}

/// El lanzador de este equipo y este proceso.
pub fn current_nsudo_launcher() -> NsudoLauncher {
    #[cfg(windows)]
    {
        let inline = (crate::platform::windows_sudo() == crate::platform::WindowsSudo::Inline)
            .then(|| {
                crate::platform::windows_sudo_path()
                    .to_string_lossy()
                    .into_owned()
            });
        nsudo_launcher(
            crate::platform::is_process_elevated(),
            crate::platform::gsudo_path().map(|path| path.to_string_lossy().into_owned()),
            inline,
        )
    }
    #[cfg(not(windows))]
    {
        NsudoLauncher::Direct
    }
}

/// Ejecutable, argumentos previos, disponibilidad y nota de un entorno NSudo.
fn nsudo_launch_parts(
    launcher: &NsudoLauncher,
    nsudo: &str,
    base_note: &str,
    t: &crate::i18n::Translator,
) -> (String, Vec<String>, bool, String) {
    match launcher {
        NsudoLauncher::Direct => (nsudo.to_string(), Vec::new(), true, base_note.to_string()),
        NsudoLauncher::Through(helper) => (
            helper.clone(),
            vec![nsudo.to_string()],
            true,
            format!(
                "{base_note} {}",
                t.t(
                    "env.nsudoThroughHelper",
                    "Se pedirá permiso de administrador (UAC) al abrirla: solo esta pestaña será administrador.",
                )
            ),
        ),
        NsudoLauncher::NeedsAdmin => (
            nsudo.to_string(),
            Vec::new(),
            false,
            t.t(
                "env.nsudoNeedsAdmin",
                "NSudo necesita que WTerminal sea administrador. Reinícialo como administrador desde Ajustes → Sistema → Permisos de administrador, instala gsudo desde Entorno y dependencias o activa el sudo de Windows en modo «En línea» (Configuración → Sistema → Para programadores).",
            ),
        ),
    }
}

pub fn detect_system_shells() -> Vec<Environment> {
    if crate::platform::host().is_windows() {
        detect_windows_shells()
    } else {
        detect_unix_shells()
    }
}

/// Sufijo de una distro que no respondió durante la detección.
pub const WSL_UNVERIFIED_SUFFIX: &str = " (sin comprobar)";

/// Las distros WSL instaladas, cada una como un entorno.
/// Las distros instaladas tal como se vieron la última vez, sin entrar en
/// ellas: es lo que enseña el selector mientras llega la detección de verdad.
pub fn remembered_wsl_environments() -> Vec<Environment> {
    wsl_environments(wsl_env::remembered_installed())
}

fn detect_wsl_environments(options: wsl_env::ContextOptions) -> Vec<Environment> {
    wsl_environments(wsl_env::get_wsl_context(options).installed)
}

fn wsl_environments(installed: Vec<wsl_env::InstalledDistro>) -> Vec<Environment> {
    let mut envs = Vec::new();
    for distro in installed {
        let note = distro.probe_error.then(|| {
            "La distribución está instalada, pero WSL no respondió durante la detección. \
             Refresca el selector o revisa wsl --status."
                .to_string()
        });
        envs.push(Environment {
            id: format!("wsl:{}", distro.name),
            label: format!(
                "WSL: {} · {}{}",
                distro.name,
                distro.shell,
                if distro.probe_error {
                    WSL_UNVERIFIED_SUFFIX
                } else {
                    ""
                }
            ),
            kind: ShellKind::from_name(&distro.shell),
            shell: Some(distro.shell.clone()),
            transport: Transport::Wsl,
            distro: Some(distro.name.clone()),
            host_files_hidden: distro.host_files_hidden,
            exe: "wsl.exe".into(),
            // Ejecutar la login shell detectada explícitamente en modo
            // interactivo evita que WSL1 deje la terminal vacía cuando el
            // host le conecta una ConPTY (el lanzamiento implícito de `wsl
            // -d <distro>` no siempre adjunta el prompt/init al PTY).
            args: vec![
                "-d".into(),
                distro.name.clone(),
                "--".into(),
                distro.shell.clone(),
                "-i".into(),
            ],
            note,
            ..Default::default()
        });

        // Si el inventario detallado ya está en caché (se obtiene al abrir
        // Entorno y dependencias), cada shell instalada se ofrece también como
        // entorno explícito sin obligarla a ser la login shell.
        for shell in distro.shells.iter().filter(|shell| **shell != distro.shell) {
            envs.push(Environment {
                id: format!("wsl:{}:{shell}", distro.name),
                label: format!("WSL: {} · {shell}", distro.name),
                kind: ShellKind::from_name(shell),
                shell: Some(shell.clone()),
                transport: Transport::Wsl,
                distro: Some(distro.name.clone()),
                host_files_hidden: distro.host_files_hidden,
                exe: "wsl.exe".into(),
                args: vec![
                    "-d".into(),
                    distro.name.clone(),
                    "--".into(),
                    shell.clone(),
                    "-i".into(),
                ],
                ..Default::default()
            });
        }

        // Los runtimes que solo están dentro de WSL deben aparecer como REPL
        // igual que aparecen en Linux. La lista procede de una única sonda de
        // la distro y reutiliza el catálogo común de lenguajes; los que el
        // kernel no puede ejecutar (`unrunnable`) no se ofrecen.
        envs.extend(crate::language_env::detect_wsl_language_environments(
            &distro.name,
            &distro.runnable_tools(),
        ));
    }
    envs
}

/// Lo que se sabe del sistema además de la lista de entornos. La UI lo usa para
/// el panel de dependencias y para decidir si merece la pena ofrecer arrancar
/// el daemon de Docker.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Inventory {
    pub envs: Vec<Environment>,
    pub language_count: usize,
    pub docker_installed: bool,
    pub docker_daemon_ready: bool,
    pub docker_container_count: usize,
    pub docker_image_count: usize,
    pub android_installed: bool,
    pub android_device_count: usize,
    /// El gestor de paquetes de este sistema, si es de los que el catálogo de
    /// dependencias sabe manejar. En Windows no hay ninguno que detectar: allí
    /// las acciones van todas por winget.
    pub pkg_manager: Option<String>,
}

/// El gestor de paquetes del sistema. Una distribución puede tener varios
/// instalados (un Fedora con `apt` de algún contenedor): manda el de la
/// familia que declara os-release, y en un sistema de imagen (ostree,
/// MicroOS) el suyo. La tabla y las reglas están en `system_profile`.
pub fn detect_pkg_manager() -> Option<String> {
    if crate::platform::host().is_windows() {
        return None;
    }
    crate::packages::system_profile::detect_local(|cmd| which(cmd).is_some())
        .manager
        .map(str::to_string)
}

/// Inventario completo.
///
/// `quick` es lo que pide el arranque de la ventana: solo las shells nativas,
/// sin esperar a que WSL, Docker o adb respondan. El inventario completo llega
/// después y se le manda al frontend por `envs-updated`.
///
/// Ni los entornos Docker ni los de ADB son una lista fija: se consultan al
/// sistema en cada detección (imágenes/contenedores de ESTA máquina,
/// dispositivos Android conectados). Si la herramienta no está instalada, o no
/// hay nada conectado, esa parte de la lista queda vacía y el resto de entornos
/// funciona con normalidad.
pub fn detect_environments(quick: bool) -> Inventory {
    detect_environments_with(quick, true)
}

/// Inventario completo salvo WSL. Con varias distros en frío, su sonda
/// detallada tarda cerca de un minuto (medido con siete); publicarla junto al
/// resto dejaba el selector sin lenguajes ni IA todo ese tiempo. El arranque
/// publica primero esto y después la pasada con WSL.
pub fn detect_environments_without_wsl() -> Inventory {
    detect_environments_with(false, false)
}

fn detect_environments_with(quick: bool, include_wsl: bool) -> Inventory {
    let detection_started = std::time::Instant::now();
    // Antes de detectar nada se re-sincroniza el PATH del proceso: si el
    // usuario acaba de instalar algo desde la propia terminal, la herramienta
    // ya está en el PATH persistente pero no en el que la app heredó al
    // arrancar.
    if !quick {
        crate::path_env::refresh_system_path();
        crate::android_env::ensure_adb_on_path();
        crate::virtualization::reset_cache();
        // Una actualización explícita debe volver a consultar WSL aunque la
        // caché de arranque siga dentro de su TTL. Después de instalar una
        // distro, habilitar la plataforma o cambiar sus paquetes, conservar
        // esa instantánea hacía que el panel siguiera mostrando acciones y
        // versiones de una pasada anterior.
        // Salvo que la última sonda detallada sea de hace unos segundos
        // (`wsl_env::reset_cache_unless_fresh`): repetirla al abrir
        // Dependencias justo tras el arranque costaba otro minuto y medio.
        if include_wsl {
            crate::wsl_env::reset_cache_unless_fresh();
        }
    }

    let shells_started = std::time::Instant::now();
    let mut envs = detect_system_shells();
    let shells_ms = shells_started.elapsed().as_millis() as u64;

    if quick {
        log_info!(
            "Inventario rápido de entornos completado",
            serde_json::json!({
                "shells": envs.len(),
                "shellsMs": shells_ms,
                "durationMs": detection_started.elapsed().as_millis() as u64,
            })
        );
        return Inventory {
            envs,
            ..Default::default()
        };
    }

    let docker_installed = which("docker").is_some();

    // Todos estos proveedores son independientes. Mantenerlos en una única
    // tanda paralela hace que la detección completa tarde lo que el proveedor
    // más lento, no la suma de WSL + lenguajes + Docker + ADB. Los resultados
    // se unen después en el mismo orden histórico para que la interfaz no
    // cambie visualmente.
    let providers_started = std::time::Instant::now();
    let (wsl, languages, docker, android, pkg_manager) = std::thread::scope(|scope| {
        let wsl = scope.spawn(|| {
            if include_wsl && crate::platform::host().is_windows() {
                detect_wsl_environments(wsl_env::ContextOptions {
                    online: false,
                    // Esta fase ya ocurre después del primer pintado. Una
                    // enumeración detallada permite exponer también los REPL
                    // Linux presentes dentro de WSL.
                    details: true,
                    probe: true,
                })
            } else {
                Vec::new()
            }
        });
        // Intérpretes interactivos de los lenguajes presentes en el sistema.
        let languages = scope.spawn(|| {
            let mut detected = crate::language_env::detect_language_environments(
                std::env::consts::OS,
                &crate::language_env::Probe {
                    is_installed: &crate::path_env::is_tool_installed,
                    resolve_path: &|exe| which(exe).map(|path| path.to_string_lossy().to_string()),
                },
            );
            // dotnet también está presente cuando solo se instaló el runtime.
            // dotnet fsi necesita el SDK; sin él solo abre una pestaña con error.
            if detected
                .iter()
                .any(|environment| environment.language.as_deref() == Some("fsharp"))
                && !dotnet_sdk_available()
            {
                detected.retain(|environment| environment.language.as_deref() != Some("fsharp"));
            }
            // IPython, Jupyter y demás REPL instalados con pip son lanzadores:
            // pueden estar en el PATH sin que su Python encuentre el módulo
            // (p. ej. con `pip --user` y sin `PYTHONUSERBASE`). Solo se
            // ofrecen si de verdad arrancan. Se prueban en paralelo.
            let broken = broken_python_launchers(&detected);
            if !broken.is_empty() {
                log_info!(
                    "REPL de Python sin su módulo; no se ofrecen",
                    serde_json::json!({ "exes": broken })
                );
                detected.retain(|environment| !broken.contains(&environment.exe));
            }
            detected
        });
        let docker = scope.spawn(move || {
            if docker_installed {
                crate::docker_env::detect_docker_environments(crate::docker_env::DEFAULT_TIMEOUT)
            } else {
                crate::docker_env::DockerInventory::default()
            }
        });
        let android = scope.spawn(crate::android_env::detect_android_environments);
        let pkg_manager = scope.spawn(detect_pkg_manager);
        (
            wsl.join().unwrap_or_default(),
            languages.join().unwrap_or_default(),
            docker.join().unwrap_or_default(),
            android.join().unwrap_or_default(),
            pkg_manager.join().unwrap_or_default(),
        )
    });
    let providers_ms = providers_started.elapsed().as_millis() as u64;
    let wsl_count = wsl.len();
    let docker_count = docker.envs.len();
    let android_count = android.envs.len();

    let wsl_language_count = wsl.iter().filter(|env| env.repl).count();
    let language_count = languages.len() + wsl_language_count;
    envs.extend(wsl);
    envs.extend(languages);
    // Asistentes de IA (CLIs) y un chat por cada modelo local de Ollama. Solo
    // consulta el PATH y los manifiestos en disco: no arranca nada.
    let mut ai_envs = ai::detect_ai_environments(
        std::env::consts::OS,
        &crate::language_env::Probe {
            is_installed: &crate::path_env::is_tool_installed,
            resolve_path: &|exe| which(exe).map(|path| path.to_string_lossy().to_string()),
        },
        &ai::installed_ollama_models(&ai::ollama_models_dir()),
    );
    // Las IA que instala pip (aider, llm, ShellGPT) son lanzadores como
    // IPython: sin `PYTHONUSERBASE` su `.exe` sigue en el PATH y la pestaña se
    // cerraba al abrirse con «ModuleNotFoundError» (13-11, larga 60, tras
    // devolver la carpeta propia a la de fábrica). Solo se ofrecen si arrancan.
    let broken_ai = broken_python_launchers(&ai_envs);
    if !broken_ai.is_empty() {
        log_info!(
            "IA instaladas con pip sin su módulo; no se ofrecen",
            serde_json::json!({ "exes": broken_ai })
        );
        ai_envs.retain(|environment| !broken_ai.contains(&environment.exe));
    }
    let ai_count = ai_envs.len();
    envs.extend(ai_envs);
    // k9s sí es una interfaz interactiva persistente para Kubernetes (kubectl
    // sin argumentos solo imprime ayuda y termina). Se ofrece como entorno
    // cuando está instalado y, como un REPL, no recibe alias de la shell.
    if let Some(k9s) = which("k9s") {
        let mut env = Environment::new(
            "kubernetes:k9s",
            "Kubernetes · k9s",
            ShellKind::Repl,
            &k9s.to_string_lossy(),
            &[],
        );
        env.group = "Contenedores y Kubernetes".to_string();
        env.no_auto_select = true;
        env.repl = true;
        env.note = Some("Interfaz interactiva sobre el contexto activo de kubeconfig.".to_string());
        envs.push(env);
    }
    envs.extend(docker.envs);
    envs.extend(android.envs);
    // El selector pinta los entornos con `{#each}` por id: un id repetido
    // tumba el componente entero y deja el menú sin ninguna shell. Se queda
    // el primero y se avisa en el registro.
    let duplicates = dedup_environment_ids(&mut envs);
    if !duplicates.is_empty() {
        log_warn!(
            "Entornos con id repetido; se conserva el primero",
            serde_json::json!({ "ids": duplicates })
        );
    }

    log_info!(
        "Sondas de entornos completadas",
        serde_json::json!({
            "shellsMs": shells_ms,
            "providersMs": providers_ms,
            "durationMs": detection_started.elapsed().as_millis() as u64,
            "wsl": wsl_count,
            "languages": language_count,
            "ai": ai_count,
            "docker": docker_count,
            "android": android_count,
            "packageManager": &pkg_manager,
        })
    );

    Inventory {
        envs,
        language_count,
        docker_installed,
        docker_daemon_ready: docker.ready,
        docker_container_count: docker.container_count,
        docker_image_count: docker.image_count,
        android_installed: android.installed,
        android_device_count: android.device_count,
        pkg_manager,
    }
}

/// REPL que es un lanzador de pip: los conocidos y, en general, cualquier
/// ejecutable dentro de una carpeta `Scripts` (donde pip deja los suyos en
/// Windows).
fn is_python_launcher(environment: &Environment) -> bool {
    const KNOWN: [&str; 4] = ["ipython", "jupyter", "ptpython", "bpython"];
    if !environment.repl {
        return false;
    }
    let known = environment
        .language
        .as_deref()
        .is_some_and(|language| KNOWN.contains(&language));
    let in_scripts = std::path::Path::new(&environment.exe)
        .parent()
        .and_then(|dir| dir.file_name())
        .is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case("Scripts"));
    known || in_scripts
}

/// Los lanzadores de pip de `environments` que no arrancan (su Python no
/// encuentra el módulo). Se prueban en paralelo.
fn broken_python_launchers(environments: &[Environment]) -> Vec<String> {
    let launchers: Vec<String> = environments
        .iter()
        .filter(|environment| is_python_launcher(environment))
        .map(|environment| environment.exe.clone())
        .collect();
    std::thread::scope(|scope| {
        let probes: Vec<_> = launchers
            .iter()
            .map(|exe| {
                scope.spawn(move || {
                    (!python_launcher_keeps(&python_launcher_probe(exe))).then(|| exe.clone())
                })
            })
            .collect();
        probes
            .into_iter()
            .filter_map(|probe| probe.join().ok().flatten())
            .collect()
    })
}

/// `--version` importa el módulo del lanzador: falla con
/// «ModuleNotFoundError» si su Python no lo encuentra. Usa el mismo entorno
/// que las pestañas (cachés y `PYTHONUSERBASE` de la carpeta propia).
fn python_launcher_probe(exe: &str) -> crate::infrastructure::process::ProbeOutput {
    crate::infrastructure::process::output_text_probe(
        exe,
        &["--version"],
        std::time::Duration::from_secs(8),
    )
}

/// Un lanzador lento (antivirus, disco en frío) sigue ofreciéndose: solo se
/// descarta el que termina con error o ya no existe.
fn python_launcher_keeps(outcome: &crate::infrastructure::process::ProbeOutput) -> bool {
    use crate::infrastructure::process::ProbeOutput;
    matches!(outcome, ProbeOutput::Success(_) | ProbeOutput::TimedOut)
}

fn dotnet_sdk_available() -> bool {
    let Some(dotnet) = which("dotnet") else {
        return false;
    };
    let Some(output) = crate::infrastructure::process::run_with_timeout(
        &dotnet.to_string_lossy(),
        &["--list-sdks"],
        std::time::Duration::from_secs(3),
    ) else {
        return false;
    };
    output.status.success() && dotnet_sdk_list_has_entries(&output.stdout)
}

fn dotnet_sdk_list_has_entries(output: &[u8]) -> bool {
    String::from_utf8_lossy(output)
        .lines()
        .any(|line| !line.trim().is_empty())
}

/// Quita los entornos cuyo id ya apareció antes (se queda el primero, que es
/// el de la fuente más específica) y devuelve los ids repetidos.
fn dedup_environment_ids(envs: &mut Vec<Environment>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut duplicates = Vec::new();
    envs.retain(|env| {
        if seen.insert(env.id.clone()) {
            true
        } else {
            duplicates.push(env.id.clone());
            false
        }
    });
    duplicates
}

/// Entorno por defecto al arrancar: cmd.exe en Windows (igual que el .hta
/// original), o la shell activa del usuario (`$SHELL`) en Linux/Mac.
pub fn default_env_id(envs: &[Environment]) -> Option<String> {
    if envs.is_empty() {
        return None;
    }
    if crate::platform::host().is_windows() {
        return Some(
            envs.iter()
                .find(|env| env.id == "cmd")
                .unwrap_or(&envs[0])
                .id
                .clone(),
        );
    }
    let shell_path = std::env::var("SHELL").unwrap_or_default();
    let shell_name = shell_path.rsplit('/').next().unwrap_or("");
    let chosen = envs
        .iter()
        .find(|env| env.id == shell_name)
        .or_else(|| envs.iter().find(|env| env.id == "bash"))
        .unwrap_or(&envs[0]);
    Some(chosen.id.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake(id: &str) -> Environment {
        Environment::new(id, id, ShellKind::Bash, "/bin/sh", &[])
    }

    #[test]
    fn un_id_repetido_se_quita_y_se_conserva_el_primero() {
        let mut envs = vec![
            fake("cmd"),
            fake("wsl:Ubuntu:lang:clisp"),
            fake("wsl:Ubuntu:lang:clisp"),
        ];
        envs[1].label = "primero".into();
        let duplicates = dedup_environment_ids(&mut envs);
        assert_eq!(duplicates, vec!["wsl:Ubuntu:lang:clisp".to_string()]);
        assert_eq!(envs.len(), 2);
        assert_eq!(envs[1].label, "primero");
    }

    #[test]
    fn ipython_solo_se_ofrece_si_su_lanzador_arranca() {
        use crate::infrastructure::process::ProbeOutput;
        assert!(python_launcher_keeps(&ProbeOutput::Success("9.5.0".into())));
        assert!(python_launcher_keeps(&ProbeOutput::TimedOut));
        // «ModuleNotFoundError: No module named 'IPython'» sale con error.
        assert!(!python_launcher_keeps(&ProbeOutput::Failed));
        assert!(!python_launcher_keeps(&ProbeOutput::NotFound));
    }

    #[cfg(windows)]
    #[test]
    fn los_lanzadores_de_pip_se_reconocen_por_nombre_o_por_su_carpeta_scripts() {
        let repl = |language: &str, exe: &str| Environment {
            id: format!("lang:{language}"),
            exe: exe.to_string(),
            repl: true,
            language: Some(language.to_string()),
            ..Default::default()
        };
        assert!(is_python_launcher(&repl("ipython", "ipython")));
        assert!(is_python_launcher(&repl(
            "jupyter",
            r"E:\WTerminal\entornos\herramientas\python\Python312\Scripts\jupyter.EXE"
        )));
        assert!(is_python_launcher(&repl(
            "otro",
            r"C:\Python312\Scripts\otro.exe"
        )));
        assert!(!is_python_launcher(&repl(
            "python",
            r"C:\Python312\python.exe"
        )));
        assert!(!is_python_launcher(&repl(
            "node",
            r"C:\Program Files\nodejs\node.exe"
        )));
        let shell = Environment {
            exe: r"C:\Python312\Scripts\x.exe".into(),
            ..Default::default()
        };
        assert!(!is_python_launcher(&shell), "solo REPL");
        // Las IA de pip también (13-11: aider y llm se cerraban al abrirse
        // sin `PYTHONUSERBASE`); las de npm, no.
        let ai = |id: &str, exe: &str| Environment {
            id: format!("ai:{id}"),
            exe: exe.to_string(),
            repl: true,
            language: Some(format!("ai:{id}")),
            ..Default::default()
        };
        assert!(is_python_launcher(&ai(
            "aider",
            r"E:\WTerminal\entornos\herramientas\python\Python312\Scripts\aider.EXE"
        )));
        assert!(!is_python_launcher(&ai(
            "claude",
            r"E:\WTerminal\entornos\herramientas\npm\claude.cmd"
        )));
    }

    #[test]
    fn solo_una_ruta_de_git_for_windows_es_git_bash() {
        assert!(is_git_bash_path("C:\\Program Files\\Git\\bin\\bash.exe"));
        assert!(is_git_bash_path("C:/Program Files/Git/usr/bin/bash.exe"));
        assert!(!is_git_bash_path("C:\\Windows\\System32\\bash.exe"));
        assert!(!is_git_bash_path("C:\\Tools\\bash.exe"));
        assert!(!is_git_bash_path(""));
    }

    /// 25-12: Xonsh y Elvish entraron en el catálogo de Windows sin salir en el
    /// selector.
    #[test]
    fn las_shells_que_instala_el_catalogo_estan_en_el_selector() {
        for (id, _) in OWN_SYNTAX_SHELLS {
            assert!(
                crate::packages::actions::installer_of(id, true).is_some(),
                "{id}"
            );
        }
        for runner in crate::scripts::runners::FILE_RUNNERS {
            let own = runner.group == crate::scripts::runners::Group::Shells;
            for program in runner.programs.iter().filter(|_| own) {
                let offered = OWN_SYNTAX_SHELLS.iter().any(|(id, _)| id == program);
                let installable = crate::packages::actions::installer_of(program, true).is_some();
                assert_eq!(offered, installable, "{program}");
            }
        }
    }

    #[test]
    fn nushell_en_windows_se_abre_en_modo_seguro_de_repl() {
        let env = own_syntax_shell(
            "nu",
            "Nushell",
            r"C:\Users\U\AppData\Local\Programs\nu\bin\nu.exe",
        );
        assert_eq!(env.id, "nu");
        assert_eq!(env.kind, ShellKind::Repl);
        assert!(env.repl && env.no_auto_select);
        assert_eq!(env.shell.as_deref(), Some("nu"));
        assert!(env.args.is_empty());
    }

    #[test]
    fn git_bash_tambien_en_la_carpeta_propia_o_junto_al_git_del_path() {
        // Lo que instala el catálogo en la carpeta propia (la VM del 04-12:
        // Git instalado, sin Git Bash en el selector).
        let store = PathBuf::from(r"C:\U\AppData\Local\WTerminal\entornos\programas\Git.Git");
        let files = [
            store.join("cmd").join("git.exe"),
            store.join("bin").join("bash.exe"),
            store.join("git-bash.exe"),
        ];
        let exists = |path: &Path| files.iter().any(|file| file == path);
        for git in [
            store.join("cmd").join("git.exe"),
            store.join("bin").join("git.exe"),
            store.join("mingw64").join("bin").join("git.exe"),
            // Git for Windows 2.56 (el de la VM) pone el PATH en `ucrt64\bin`.
            store.join("ucrt64").join("bin").join("git.exe"),
        ] {
            assert_eq!(
                git_for_windows_root(&git, &exists),
                Some(store.clone()),
                "{git:?}"
            );
        }
        assert_eq!(
            git_bash_in_root(&store, &exists),
            Some(store.join("bin").join("bash.exe"))
        );
        // El git de MSYS2 no es Git for Windows: su bash no se ofrece como Git Bash.
        for msys_git in [
            r"C:\msys64\usr\bin\git.exe",
            r"C:\msys64\ucrt64\bin\git.exe",
        ] {
            assert_eq!(
                git_for_windows_root(Path::new(msys_git), &|_: &Path| false),
                None
            );
        }
        // Una carpeta sin bash no da nada.
        assert_eq!(git_bash_in_root(Path::new(r"C:\Vacia"), &exists), None);
    }

    #[test]
    fn nsudo_se_eleva_con_gsudo_o_sudo_en_linea_o_se_ofrece_deshabilitado() {
        let gsudo_path = r"C:\Tools\gsudo.exe".to_string();
        let sudo_path = r"C:\Windows\System32\sudo.exe".to_string();
        let gsudo = Some(gsudo_path.clone());
        let sudo = Some(sudo_path.clone());
        assert_eq!(
            nsudo_launcher(true, gsudo.clone(), sudo.clone()),
            NsudoLauncher::Direct
        );
        assert_eq!(
            nsudo_launcher(false, gsudo.clone(), sudo.clone()),
            NsudoLauncher::Through(gsudo_path.clone())
        );
        assert_eq!(
            nsudo_launcher(false, None, sudo),
            NsudoLauncher::Through(sudo_path)
        );
        assert_eq!(nsudo_launcher(false, None, None), NsudoLauncher::NeedsAdmin);

        let t = crate::i18n::Translator::default();
        let nsudo = r"C:\WSCore\Components\Hooks\NSudo\NSudoLC.exe";
        let (exe, prefix, available, note) =
            nsudo_launch_parts(&NsudoLauncher::Through(gsudo_path), nsudo, "Base.", &t);
        assert!(exe.ends_with("gsudo.exe") && available);
        assert_eq!(prefix, vec![nsudo.to_string()]);
        assert!(note.starts_with("Base.") && note.contains("UAC"));
        let (exe, prefix, available, note) =
            nsudo_launch_parts(&NsudoLauncher::NeedsAdmin, nsudo, "Base.", &t);
        assert_eq!(exe, nsudo);
        assert!(prefix.is_empty() && !available);
        assert!(note.contains("gsudo") && note.contains("administrador"));
        assert_eq!(NsudoLauncher::NeedsAdmin.as_str(), "needs-admin");
        assert_eq!(
            NsudoLauncher::Through(r"C:\x\sudo.exe".into()).as_str(),
            "windows-sudo"
        );
    }

    #[test]
    fn solo_se_ofrece_gsudo_si_hay_nsudo_y_no_hay_forma_de_abrirlo() {
        let needs = NsudoLauncher::NeedsAdmin;
        assert!(offer_gsudo(true, &needs, false));
        assert!(
            !offer_gsudo(false, &needs, false),
            "sin NSudo no hace falta"
        );
        assert!(
            !offer_gsudo(true, &NsudoLauncher::Direct, false),
            "ya es administrador"
        );
        assert!(
            !offer_gsudo(true, &NsudoLauncher::Through("C:/gsudo.exe".into()), false),
            "ya hay gsudo o sudo en línea"
        );
        assert!(!offer_gsudo(true, &needs, true), "nunca en E2E");
    }

    #[test]
    fn nsudo_descarta_alias_de_windowsapps_del_usuario() {
        assert!(!usable_from_service_token(Path::new(
            r"C:\Users\Administrador\AppData\Local\Microsoft\WindowsApps\pwsh.exe"
        )));
        assert!(usable_from_service_token(Path::new(
            r"C:\Program Files\PowerShell\7\pwsh.exe"
        )));
        assert!(usable_from_service_token(Path::new(
            r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe"
        )));
    }

    #[test]
    fn fsharp_requiere_una_lista_de_sdks_dotnet_no_vacia() {
        assert!(dotnet_sdk_list_has_entries(
            b"8.0.408 [C:\\Program Files\\dotnet\\sdk]\n"
        ));
        assert!(!dotnet_sdk_list_has_entries(b""));
        assert!(!dotnet_sdk_list_has_entries(b"\n  \r\n"));
    }

    #[test]
    fn los_transportes_que_no_ven_el_host_no_cargan_archivos() {
        assert!(Transport::Native.loads_host_files());
        assert!(Transport::Msys.loads_host_files());
        assert!(Transport::Wsl.loads_host_files());
        assert!(!Transport::Docker.loads_host_files());
        assert!(!Transport::Android.loads_host_files());
        assert!(!Transport::Wine.loads_host_files());
    }

    #[test]
    fn sin_entornos_no_hay_entorno_por_defecto() {
        assert_eq!(default_env_id(&[]), None);
    }

    #[test]
    fn el_entorno_por_defecto_cae_al_primero_si_no_encuentra_el_suyo() {
        // IDs que no coinciden con ningún $SHELL razonable ni con "bash": así
        // default_env_id no encuentra su shell y cae al primero de la lista.
        // Usar los ids reales ("zsh", "fish") haría depender el test del SHELL
        // del sistema y del orden de ejecución de otros tests que lo cambian.
        let envs = vec![fake("entorno-a"), fake("entorno-b")];
        assert_eq!(default_env_id(&envs), Some("entorno-a".to_string()));
    }

    #[cfg(not(windows))]
    #[test]
    fn en_unix_manda_la_shell_del_usuario() {
        let original = std::env::var("SHELL").ok();
        std::env::set_var("SHELL", "/usr/bin/fish");
        let envs = vec![fake("bash"), fake("fish")];
        assert_eq!(default_env_id(&envs), Some("fish".to_string()));
        match original {
            Some(value) => std::env::set_var("SHELL", value),
            None => std::env::remove_var("SHELL"),
        }
    }

    #[test]
    fn fish_carga_la_configuracion_pero_no_ejecuta_el_saludo_lento() {
        assert_eq!(FISH_ARGS, &["-i", "-C", "functions -e fish_greeting"]);
    }

    #[cfg(windows)]
    #[test]
    fn en_windows_manda_cmd() {
        let envs = vec![fake("pwsh"), fake("cmd"), fake("gitbash")];
        assert_eq!(default_env_id(&envs), Some("cmd".to_string()));
    }

    #[cfg(windows)]
    #[test]
    fn powershell_permita_el_inicializador_solo_en_su_proceso() {
        let envs = detect_windows_shells();
        for id in ["powershell", "pwsh"] {
            let Some(env) = envs.iter().find(|env| env.id == id) else {
                continue;
            };
            assert_eq!(
                env.args,
                vec!["-NoLogo", "-ExecutionPolicy", "Bypass"],
                "{id} debe poder cargar el inicializador temporal sin cambiar la política global"
            );
        }
    }

    #[cfg(windows)]
    #[test]
    fn cmd_desactiva_autorun_al_abrir_la_terminal() {
        let envs = detect_windows_shells();
        let cmd = envs
            .iter()
            .find(|env| env.id == "cmd")
            .expect("cmd detectado");
        assert_eq!(cmd.args, vec!["/d"]);
    }

    #[test]
    fn el_json_del_entorno_usa_los_nombres_de_la_version_electron() {
        let env = fake("bash");
        let value = serde_json::to_value(&env).unwrap();
        assert_eq!(value["transport"], serde_json::json!("native"));
        assert_eq!(value["kind"], serde_json::json!("bash"));
        assert_eq!(value["group"], serde_json::json!(SYSTEM_SHELLS_GROUP));
        // Los opcionales sin valor no viajan.
        assert!(value.get("distro").is_none());
        assert!(value.get("note").is_none());
        assert!(value.get("noAutoSelect").is_none());
    }

    #[test]
    fn la_deteccion_real_devuelve_al_menos_una_shell() {
        let envs = detect_system_shells();
        assert!(!envs.is_empty(), "ningún sistema se queda sin shell");
        assert!(default_env_id(&envs).is_some());
    }
}
