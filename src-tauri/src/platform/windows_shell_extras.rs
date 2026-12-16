//! Lo que completa la integración con el Explorador (11-12, Romen): abrir
//! aquí como administrador, que «terminal» en el buscador de Windows abra
//! WTerminal, las asociaciones de scripts (.bat, .cmd, .ps1, .py, .sh, .mysh)
//! y el estado de la terminal predeterminada de Windows.
//!
//! Todo es por usuario (HKCU y el menú Inicio del usuario) y cada cosa se
//! enciende y se apaga por separado (Ajustes › General › Integración de
//! Windows, o `wterminal integration set <elemento> on|off`). El estado es
//! lo que hay en el registro: lo que se ve en Ajustes es lo que Windows usa.
//!
//! - **Ejecutar en WTerminal** (`WTerminal.Run`) y **Abrir con WTerminal**
//!   (`WTerminal.Open`): verbos de `SystemFileAssociations\.<ext>`, que se
//!   añaden al menú del archivo sin cambiar con qué se abre al hacer doble
//!   clic. Ejecutar no es editar: cada verbo va por separado.
//! - **Doble clic ejecuta en WTerminal**: el verbo predeterminado del tipo de
//!   archivo (su ProgID) pasa a ser `WTerminal.Run`; al apagarlo vuelve el
//!   que había. Si nadie eligió en «Abrir con › Siempre» (UserChoice), se
//!   escribe esa elección con el tipo de archivo de la extensión (15-12): si
//!   no, con otras apps en `OpenWithProgids` (VS Code, Cursor, Zed…)
//!   Windows pregunta con qué abrirlo y no hace caso del verbo. Si el
//!   usuario eligió una app suelta (`Applications\…`), se respeta y se dice.
//! - **Abrir aquí como administrador** (`WTerminal.Admin`): carpetas y
//!   fondo de carpeta, con el escudo; siempre pasa por el UAC.
//! - **«terminal» en el buscador**: un acceso directo «WTerminal»
//!   en el menú Inicio del usuario y `terminal.exe` en App Paths (Win+R).
//! - **Terminal predeterminada**: solo se lee (`HKCU\Console\%%Startup`). El
//!   traspaso lo conecta la parte del sistema (`terminal/handoff.rs`).

use serde::Serialize;

/// Las extensiones de script que WTerminal sabe asociar.
pub const SCRIPT_EXTENSIONS: &[&str] = &["bat", "cmd", "ps1", "py", "sh", "mysh"];
/// Las que se encienden de fábrica, con los dos verbos del menú y el doble
/// clic (13-12, Romen: «habilitar el doble clic para los scripts… ¿por qué no
/// lo ponemos de fábrica?»). `.mysh` también: su orden de ejecutar es
/// `scriptRunCommands` (`mysh {file}`), y mientras no exista el intérprete la
/// pestaña lo dice.
pub const DEFAULT_ON: &[&str] = &["bat", "cmd", "ps1", "py", "sh", "mysh"];
/// Los verbos que registra WTerminal.
pub const VERB_RUN: &str = "WTerminal.Run";
pub const VERB_OPEN: &str = "WTerminal.Open";
pub const VERB_ADMIN: &str = "WTerminal.Admin";
/// El nombre del acceso directo que encuentra el buscador: solo el nombre del
/// programa (13-12, Romen: «que salga WTerminal, no Terminal, no paréntesis»).
pub const SEARCH_SHORTCUT: &str = "WTerminal.lnk";
/// Los nombres que tuvo antes: se borran al ponerlo con el nombre nuevo.
pub const LEGACY_SEARCH_SHORTCUTS: &[&str] = &["Terminal (WTerminal).lnk"];
/// La versión de lo que se enciende de fábrica: 1, menús y buscador (11-12);
/// 2, además el doble clic y los nombres sin paréntesis (13-12); 3, la
/// elección de «Abrir con» donde no había ninguna, para que el doble clic no
/// pregunte (15-12); 4, `.mysh` en las configuraciones de antes de que
/// estuviera de fábrica y el buscador aunque los menús del Explorador estén
/// apagados: no es un menú (16-12, Romen: «habilitar estas por defecto»).
const EXTRAS_DEFAULTS_VERSION: u32 = 4;
/// Las extensiones que llegaron a [`DEFAULT_ON`] después de la versión 1 de lo
/// de fábrica: a quien ya la tenía se le encienden una vez, si nunca las tuvo.
const DEFAULT_ON_LATER: &[&str] = &["mysh"];
pub const SEARCH_APP_PATH: &str =
    r"Software\Microsoft\Windows\CurrentVersion\App Paths\terminal.exe";

/// Los CLSID que se conocen de `HKCU\Console\%%Startup`, comprobados en el
/// código de Windows Terminal (`src/propslib/DelegationConfig.hpp` y su
/// `Package.appxmanifest`). Cualquier otro sale como `other`.
pub const DELEGATION_LET_WINDOWS_DECIDE: &str = "{00000000-0000-0000-0000-000000000000}";
pub const DELEGATION_CONHOST: &str = "{B23D10C0-E52E-411E-9D5B-C09FDF709C7D}";
pub const DELEGATION_WT_CONSOLE: &str = "{2EACA947-7F5F-4CFA-BA87-8F7FBEEFBE69}";
pub const DELEGATION_WT_TERMINAL: &str = "{E12CFF52-A866-4C77-9A90-F570A7AA2C6B}";
/// Los de la build de desarrollo de Windows Terminal (`DelegationConfig.hpp`).
pub const DELEGATION_WT_DEV_CONSOLE: &str = "{1F9F2BF5-5BC3-4F17-B0E6-912413F1F451}";
pub const DELEGATION_WT_DEV_TERMINAL: &str = "{051F34EE-C1FD-4B19-AF75-9BA54648434C}";

/// El contrato con la parte del sistema (WinSlim), 13-12: cuando registra su
/// servidor COM de `ITerminalHandoff`, escribe aquí su CLSID. Solo entonces
/// Ajustes enseña la terminal predeterminada (Romen: «no podemos incluir
/// funciones que funcionaran en una pequeña parte de los equipos solo»);
/// sin él, solo la orden `:default-terminal`.
pub const HANDOFF_KEY: &str = r"Software\WTerminal\Handoff";
pub const HANDOFF_CLSID_VALUE: &str = "TerminalClsid";

/// Un CLSID con llaves (`{8-4-4-4-12}` hexadecimal), en mayúsculas; si no lo
/// es, `None`. Lo que escribe otro programa nunca se usa sin pasar por aquí.
pub fn normalize_clsid(raw: &str) -> Option<String> {
    let inner = raw.trim().strip_prefix('{')?.strip_suffix('}')?;
    let groups: Vec<&str> = inner.split('-').collect();
    let lengths = [8, 4, 4, 4, 12];
    let valid = groups.len() == lengths.len()
        && groups
            .iter()
            .zip(lengths)
            .all(|(group, len)| group.len() == len && group.chars().all(|c| c.is_ascii_hexdigit()));
    (valid && inner != "00000000-0000-0000-0000-000000000000")
        .then(|| format!("{{{}}}", inner.to_ascii_uppercase()))
}

/// Como `classify_delegation`, y `wterminal` si `DelegationTerminal` es el
/// CLSID que registró la parte del sistema.
pub fn classify_delegation_with_own(
    console: &str,
    terminal: &str,
    own: Option<&str>,
) -> &'static str {
    match (own, normalize_clsid(terminal)) {
        (Some(own), Some(terminal)) if own == terminal => "wterminal",
        _ => classify_delegation(console, terminal),
    }
}

/// Una extensión de script y lo que tiene puesto.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ScriptAssociation {
    pub ext: String,
    /// «Ejecutar en WTerminal» en su menú.
    pub run: bool,
    /// «Abrir con WTerminal» en su menú.
    pub open: bool,
    /// El doble clic la ejecuta en WTerminal.
    pub default_run: bool,
    /// El tipo de archivo de Windows (ProgID) que manda en el doble clic.
    pub prog_id: Option<String>,
    /// Si el doble clic se puede cambiar (no lo impide una elección del
    /// usuario en «Abrir con»).
    pub default_available: bool,
}

/// La terminal predeterminada de Windows, tal como está.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DefaultTerminalStatus {
    /// `DelegationConsole`, tal cual (o vacío si no está).
    pub console: String,
    /// `DelegationTerminal`, tal cual.
    pub terminal: String,
    /// `windows` (que decida Windows), `conhost`, `windows-terminal`,
    /// `windows-terminal-dev`, `wterminal` (el CLSID de la parte del
    /// sistema), `other` o `unsupported`.
    pub choice: String,
    /// Si la parte del sistema registró su servidor de traspaso para
    /// WTerminal (`HANDOFF_KEY` con un CLSID válido y registrado por COM).
    /// Solo entonces Ajustes enseña la terminal predeterminada.
    pub wterminal_receives: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ShellExtrasStatus {
    pub admin_menu: bool,
    pub search: bool,
    pub associations: Vec<ScriptAssociation>,
    pub default_terminal: DefaultTerminalStatus,
    /// La tubería de control de esta copia (`app/external_open.rs`).
    pub control_pipe: Option<String>,
}

/// Si la orden de un verbo (o el valor de App Paths) lanza `exe`: su primer
/// argumento, con o sin comillas, es esa ruta (sin distinguir mayúsculas).
/// Al desinstalar una copia sirve para quitar lo que escribió ella aunque
/// App Paths sea de otra (15-12: el portable de `release\` tenía App Paths y
/// el desinstalador de la instalada dejaba sus verbos apuntando a nada).
pub fn command_points_to(command: &str, exe: &str) -> bool {
    let normalize = |path: &str| path.trim().replace('/', "\\").to_lowercase();
    let (command, exe) = (normalize(command), normalize(exe));
    if command.is_empty() || exe.is_empty() {
        return false;
    }
    match command.strip_prefix('"') {
        Some(rest) => rest.split('"').next() == Some(exe.as_str()),
        // Sin comillas (App Paths): la ruta entera, o la ruta y un espacio.
        None => command
            .strip_prefix(&exe)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace)),
    }
}

/// La clave del verbo de una extensión en `SystemFileAssociations`.
pub fn verb_key(ext: &str, verb: &str) -> String {
    format!(r"Software\Classes\SystemFileAssociations\.{ext}\shell\{verb}")
}

/// Las claves del verbo de administrador (carpeta y fondo de carpeta).
pub fn admin_keys() -> [String; 2] {
    [
        format!(r"Software\Classes\Directory\shell\{VERB_ADMIN}"),
        format!(r"Software\Classes\Directory\Background\shell\{VERB_ADMIN}"),
    ]
}

/// La orden de cada verbo, con el contrato público.
pub fn verb_command(exe: &str, verb: &str) -> String {
    match verb {
        VERB_RUN => format!("\"{exe}\" run \"%1\""),
        VERB_OPEN => format!("\"{exe}\" edit \"%1\""),
        VERB_ADMIN => format!("\"{exe}\" open --admin --cwd \"%V\""),
        _ => format!("\"{exe}\" open --cwd \"%V\""),
    }
}

/// El ProgID propio para una extensión que no tiene ninguno (`.mysh`).
pub fn own_prog_id(ext: &str) -> String {
    format!("WTerminal.Script.{ext}")
}

/// Qué ProgID cambiar para el doble clic: el de UserChoice si el usuario
/// eligió uno normal, el de la extensión si no. `None` si una elección de
/// «Abrir con» lo impide (una aplicación suelta).
pub fn effective_prog_id(
    user_choice: Option<&str>,
    class_default: Option<&str>,
    ext: &str,
) -> (Option<String>, bool) {
    if let Some(choice) = user_choice
        .map(str::trim)
        .filter(|choice| !choice.is_empty())
    {
        if choice.to_ascii_lowercase().starts_with("applications\\") {
            return (Some(choice.to_string()), false);
        }
        return (Some(choice.to_string()), true);
    }
    match class_default
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(prog_id) => (Some(prog_id.to_string()), true),
        // Sin tipo de archivo: WTerminal le pone el suyo.
        None => (Some(own_prog_id(ext)), true),
    }
}

/// Lo que hay en `%%Startup`, con nombre.
pub fn classify_delegation(console: &str, terminal: &str) -> &'static str {
    let console = console.trim().to_ascii_uppercase();
    let terminal = terminal.trim().to_ascii_uppercase();
    if console.is_empty() && terminal.is_empty() {
        return "windows";
    }
    match (console.as_str(), terminal.as_str()) {
        (DELEGATION_LET_WINDOWS_DECIDE, _) | ("", DELEGATION_LET_WINDOWS_DECIDE) => "windows",
        (DELEGATION_CONHOST, _) => "conhost",
        (DELEGATION_WT_CONSOLE, _) | (_, DELEGATION_WT_TERMINAL) => "windows-terminal",
        (DELEGATION_WT_DEV_CONSOLE, _) | (_, DELEGATION_WT_DEV_TERMINAL) => "windows-terminal-dev",
        _ => "other",
    }
}

/// `assoc.<ext>.<run|open|default>`, o `None`.
pub fn parse_association_item(item: &str) -> Option<(String, &'static str)> {
    let rest = item.strip_prefix("assoc.")?;
    let (ext, verb) = rest.rsplit_once('.')?;
    let ext = ext.trim_start_matches('.').to_ascii_lowercase();
    if !SCRIPT_EXTENSIONS.contains(&ext.as_str()) {
        return None;
    }
    let verb = match verb {
        "run" => "run",
        "open" => "open",
        "default" => "default",
        _ => return None,
    };
    Some((ext, verb))
}

#[cfg(windows)]
pub use system::*;

#[cfg(not(windows))]
pub fn status() -> ShellExtrasStatus {
    ShellExtrasStatus {
        default_terminal: DefaultTerminalStatus {
            choice: "unsupported".into(),
            ..DefaultTerminalStatus::default()
        },
        ..ShellExtrasStatus::default()
    }
}

#[cfg(windows)]
mod system {
    use super::*;
    use winreg::enums::{HKEY_CLASSES_ROOT, HKEY_CURRENT_USER};
    use winreg::RegKey;

    /// Donde se guarda lo que había antes de cambiar un doble clic y si ya
    /// se aplicaron los valores de fábrica de esta parte.
    const STATE: &str = r"Software\WTerminal\WindowsIntegration";
    const EXTRAS_DEFAULTS: &str = "ExtrasDefaults";

    fn hkcu() -> RegKey {
        RegKey::predef(HKEY_CURRENT_USER)
    }

    fn exists(path: &str) -> bool {
        hkcu().open_subkey(path).is_ok()
    }

    fn exe() -> Result<String, String> {
        std::env::current_exe()
            .map(|exe| exe.to_string_lossy().into_owned())
            .map_err(|error| error.to_string())
    }

    fn t(key: &str, fallback: &str) -> String {
        crate::i18n::Translator::new(&crate::i18n::active_language()).t(key, fallback)
    }

    fn write_verb(path: &str, label: &str, command: &str, shield: bool) -> Result<(), String> {
        let exe = exe()?;
        let (key, _) = hkcu()
            .create_subkey(path)
            .map_err(|error| error.to_string())?;
        key.set_value("", &label)
            .map_err(|error| error.to_string())?;
        key.set_value("Icon", &exe)
            .map_err(|error| error.to_string())?;
        if shield {
            key.set_value("HasLUAShield", &"")
                .map_err(|error| error.to_string())?;
        }
        let (command_key, _) = key
            .create_subkey("command")
            .map_err(|error| error.to_string())?;
        command_key
            .set_value("", &command)
            .map_err(|error| error.to_string())
    }

    fn remove(path: &str) {
        let _ = hkcu().delete_subkey_all(path);
    }

    // ---- Abrir aquí como administrador ----

    pub fn admin_menu_registered() -> bool {
        admin_keys().iter().all(|path| exists(path))
    }

    pub fn set_admin_menu(enabled: bool) -> Result<(), String> {
        for path in admin_keys() {
            if enabled {
                write_verb(
                    &path,
                    &t(
                        "integration.verbAdmin",
                        "Abrir WTerminal aquí como administrador",
                    ),
                    &verb_command(&exe()?, VERB_ADMIN),
                    true,
                )?;
            } else {
                remove(&path);
            }
        }
        Ok(())
    }

    // ---- «terminal» en el buscador ----

    fn shortcut_path() -> Option<std::path::PathBuf> {
        Some(
            dirs::data_dir()?
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs")
                .join(SEARCH_SHORTCUT),
        )
    }

    /// El acceso «WTerminal» que pone el instalador para todos los usuarios
    /// (`$SMPROGRAMS\WTerminal.lnk`): si existe, el buscador ya lo encuentra
    /// y no se crea otro igual en el menú del usuario (saldría dos veces).
    fn machine_shortcut_path() -> Option<std::path::PathBuf> {
        let program_data = std::env::var_os("ProgramData")?;
        Some(
            std::path::PathBuf::from(program_data)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs")
                .join(SEARCH_SHORTCUT),
        )
    }

    pub fn search_registered() -> bool {
        let shortcut = shortcut_path().is_some_and(|path| path.is_file())
            || machine_shortcut_path().is_some_and(|path| path.is_file());
        shortcut && exists(SEARCH_APP_PATH)
    }

    /// Borra los accesos con los nombres de antes («Terminal (WTerminal)»).
    fn remove_legacy_shortcuts() {
        let Some(folder) = shortcut_path().and_then(|path| path.parent().map(|p| p.to_path_buf()))
        else {
            return;
        };
        for name in LEGACY_SEARCH_SHORTCUTS {
            let _ = std::fs::remove_file(folder.join(name));
        }
    }

    /// Crea el acceso directo con `IShellLinkW` en un hilo con su propio
    /// apartamento COM, para no interferir con el de quien llama.
    fn create_shortcut(
        path: std::path::PathBuf,
        target: String,
        description: String,
    ) -> Result<(), String> {
        std::thread::spawn(move || -> Result<(), String> {
            use windows::core::{Interface, HSTRING};
            use windows::Win32::System::Com::{
                CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile,
                CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
            };
            use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
            // SAFETY: COM se inicia y se cierra en este mismo hilo; las
            // cadenas viven durante cada llamada.
            unsafe {
                let initialized = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
                let result = (|| -> windows::core::Result<()> {
                    let link: IShellLinkW =
                        CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
                    link.SetPath(&HSTRING::from(target.as_str()))?;
                    link.SetDescription(&HSTRING::from(description.as_str()))?;
                    link.SetIconLocation(&HSTRING::from(target.as_str()), 0)?;
                    let file: IPersistFile = link.cast()?;
                    file.Save(&HSTRING::from(path.to_string_lossy().as_ref()), true)
                })();
                if initialized {
                    CoUninitialize();
                }
                result.map_err(|error| error.to_string())
            }
        })
        .join()
        .map_err(|_| "El hilo del acceso directo terminó mal".to_string())?
    }

    pub fn set_search(enabled: bool) -> Result<(), String> {
        let path = shortcut_path().ok_or("No se encontró la carpeta del menú Inicio.")?;
        remove_legacy_shortcuts();
        if enabled {
            let exe = exe()?;
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
            }
            // La copia instalada ya tiene su «WTerminal» para todos: otro en
            // el menú del usuario saldría repetido en el buscador.
            if !machine_shortcut_path().is_some_and(|machine| machine.is_file()) {
                create_shortcut(
                    path,
                    exe.clone(),
                    t(
                        "integration.searchDescription",
                        "Terminal: abre WTerminal (shells, WSL, Python y más en pestañas).",
                    ),
                )?;
            }
            let (key, _) = hkcu()
                .create_subkey(SEARCH_APP_PATH)
                .map_err(|error| error.to_string())?;
            key.set_value("", &exe).map_err(|error| error.to_string())?;
            if let Some(parent) = std::path::Path::new(&exe).parent() {
                key.set_value("Path", &parent.to_string_lossy().as_ref())
                    .map_err(|error| error.to_string())?;
            }
        } else {
            if path.is_file() {
                std::fs::remove_file(&path).map_err(|error| error.to_string())?;
            }
            // Solo si es nuestro: `terminal.exe` podría ser de otro programa.
            let ours = hkcu()
                .open_subkey(SEARCH_APP_PATH)
                .and_then(|key| key.get_value::<String, _>(""))
                .ok()
                .is_some_and(|value| exe().is_ok_and(|exe| exe.eq_ignore_ascii_case(&value)));
            if ours {
                remove(SEARCH_APP_PATH);
            }
        }
        Ok(())
    }

    // ---- Asociaciones de scripts ----

    fn user_choice_key(ext: &str) -> String {
        format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\.{ext}\UserChoice")
    }

    fn user_choice(ext: &str) -> Option<String> {
        hkcu()
            .open_subkey(user_choice_key(ext))
            .and_then(|key| key.get_value::<String, _>("ProgId"))
            .ok()
            .filter(|value| !value.trim().is_empty())
    }

    /// Escribe la elección de «Abrir con › Siempre» como la escribe Windows:
    /// el ProgID y el hash del minuto en que quedó escrita la clave. Si el
    /// minuto cambia entre escribir y leer la hora, se repite.
    fn write_user_choice(ext: &str, prog_id: &str) -> Result<(), String> {
        let sid = crate::platform::control_pipe::current_user_sid()
            .ok_or("No se pudo leer el SID del usuario")?;
        let path = user_choice_key(ext);
        let written_minute = |key: &RegKey| -> Option<u64> {
            let time = key.query_info().ok()?.get_last_write_time_system();
            crate::platform::user_choice_hash::filetime_utc(
                i32::from(time.wYear),
                u32::from(time.wMonth),
                u32::from(time.wDay),
                u32::from(time.wHour),
                u32::from(time.wMinute),
                0,
            )
        };
        for _ in 0..3 {
            remove(&path);
            let (key, _) = hkcu()
                .create_subkey(&path)
                .map_err(|error| error.to_string())?;
            key.set_value("ProgId", &prog_id)
                .map_err(|error| error.to_string())?;
            let minute = written_minute(&key).ok_or("No se pudo leer la hora de la elección")?;
            let hash = crate::platform::user_choice_hash::user_choice_hash(
                &format!(".{ext}"),
                &sid,
                prog_id,
                minute,
            );
            key.set_value("Hash", &hash)
                .map_err(|error| error.to_string())?;
            if written_minute(&key) == Some(minute) {
                return Ok(());
            }
        }
        Err(format!(
            "No se pudo fijar la elección de .{ext}: el reloj cambió de minuto al escribirla"
        ))
    }

    /// Que el Explorador vuelva a leer las asociaciones.
    fn notify_association_change() {
        use windows::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
        // SAFETY: sin punteros: el aviso general de asociaciones cambiadas.
        unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    }

    fn prog_id_for(ext: &str) -> (Option<String>, bool) {
        let user_choice = user_choice(ext);
        let class_default: Option<String> = RegKey::predef(HKEY_CLASSES_ROOT)
            .open_subkey(format!(".{ext}"))
            .and_then(|key| key.get_value(""))
            .ok();
        effective_prog_id(user_choice.as_deref(), class_default.as_deref(), ext)
    }

    fn default_verb_of(prog_id: &str) -> Option<String> {
        RegKey::predef(HKEY_CLASSES_ROOT)
            .open_subkey(format!(r"{prog_id}\shell"))
            .and_then(|key| key.get_value::<String, _>(""))
            .ok()
    }

    fn association(ext: &str) -> ScriptAssociation {
        let (prog_id, default_available) = prog_id_for(ext);
        let default_run = prog_id
            .as_deref()
            .and_then(default_verb_of)
            .is_some_and(|verb| verb == VERB_RUN);
        ScriptAssociation {
            ext: ext.to_string(),
            run: exists(&verb_key(ext, VERB_RUN)),
            open: exists(&verb_key(ext, VERB_OPEN)),
            default_run,
            prog_id,
            default_available,
        }
    }

    pub fn associations() -> Vec<ScriptAssociation> {
        SCRIPT_EXTENSIONS
            .iter()
            .map(|ext| association(ext))
            .collect()
    }

    fn set_default_run(ext: &str, enabled: bool) -> Result<(), String> {
        let (prog_id, available) = prog_id_for(ext);
        let prog_id = prog_id.ok_or("Sin tipo de archivo")?;
        if enabled && !available {
            return Err(format!(
                "En .{ext} elegiste otra aplicación en «Abrir con › Siempre»: Windows no deja cambiarla por programa. Elige WTerminal ahí, o quita esa elección."
            ));
        }
        let own = prog_id == own_prog_id(ext);
        let shell = format!(r"Software\Classes\{prog_id}\shell");
        let previous_name = format!("PreviousDefaultVerb.{ext}");
        let choice_name = format!("WrittenUserChoice.{ext}");
        let (state, _) = hkcu()
            .create_subkey(STATE)
            .map_err(|error| error.to_string())?;
        if enabled {
            if own {
                let (class, _) = hkcu()
                    .create_subkey(format!(r"Software\Classes\.{ext}"))
                    .map_err(|error| error.to_string())?;
                class
                    .set_value("", &prog_id)
                    .map_err(|error| error.to_string())?;
            }
            write_verb(
                &format!(r"{shell}\{VERB_RUN}"),
                &t("integration.verbRun", "Ejecutar en WTerminal"),
                &verb_command(&exe()?, VERB_RUN),
                false,
            )?;
            let (shell_key, _) = hkcu()
                .create_subkey(&shell)
                .map_err(|error| error.to_string())?;
            // Lo que había en HKCU (casi siempre nada) para devolverlo.
            let previous: String = shell_key.get_value("").unwrap_or_default();
            if previous != VERB_RUN {
                state
                    .set_value(&previous_name, &previous)
                    .map_err(|error| error.to_string())?;
            }
            shell_key
                .set_value("", &VERB_RUN)
                .map_err(|error| error.to_string())?;
            // Sin elección de «Abrir con», Windows pregunta en cuanto otra app
            // se apunta a la extensión: se elige su propio tipo de archivo.
            if user_choice(ext).is_none() {
                write_user_choice(ext, &prog_id)?;
                state
                    .set_value(&choice_name, &prog_id)
                    .map_err(|error| error.to_string())?;
            }
        } else {
            // La elección que escribió WTerminal se quita; una del usuario, no.
            let written: String = state.get_value(&choice_name).unwrap_or_default();
            if !written.is_empty() && user_choice(ext).as_deref() == Some(written.as_str()) {
                remove(&user_choice_key(ext));
            }
            let _ = state.delete_value(&choice_name);
            if own {
                remove(&format!(r"Software\Classes\{prog_id}"));
                let ours = hkcu()
                    .open_subkey(format!(r"Software\Classes\.{ext}"))
                    .and_then(|key| key.get_value::<String, _>(""))
                    .is_ok_and(|value| value == prog_id);
                if ours {
                    remove(&format!(r"Software\Classes\.{ext}"));
                }
            } else {
                let previous: String = state.get_value(&previous_name).unwrap_or_default();
                if let Ok(shell_key) =
                    hkcu().open_subkey_with_flags(&shell, winreg::enums::KEY_ALL_ACCESS)
                {
                    if previous.is_empty() {
                        let _ = shell_key.delete_value("");
                    } else {
                        let _ = shell_key.set_value("", &previous);
                    }
                }
                remove(&format!(r"{shell}\{VERB_RUN}"));
            }
            let _ = state.delete_value(&previous_name);
        }
        notify_association_change();
        Ok(())
    }

    pub fn set_association(ext: &str, verb: &str, enabled: bool) -> Result<(), String> {
        match verb {
            "run" | "open" => {
                let name = if verb == "run" { VERB_RUN } else { VERB_OPEN };
                let path = verb_key(ext, name);
                if enabled {
                    let label = if verb == "run" {
                        t("integration.verbRun", "Ejecutar en WTerminal")
                    } else {
                        t("integration.verbOpen", "Abrir con WTerminal")
                    };
                    write_verb(&path, &label, &verb_command(&exe()?, name), false)
                } else {
                    remove(&path);
                    Ok(())
                }
            }
            "default" => set_default_run(ext, enabled),
            other => Err(format!("Verbo desconocido: {other}")),
        }
    }

    // ---- Terminal predeterminada ----

    pub fn default_terminal() -> DefaultTerminalStatus {
        let key = hkcu().open_subkey(r"Console\%%Startup").ok();
        let read = |name: &str| {
            key.as_ref()
                .and_then(|key| key.get_value::<String, _>(name).ok())
                .unwrap_or_default()
        };
        let console = read("DelegationConsole");
        let terminal = read("DelegationTerminal");
        let own = registered_handoff_clsid();
        DefaultTerminalStatus {
            choice: classify_delegation_with_own(&console, &terminal, own.as_deref()).to_string(),
            console,
            terminal,
            wterminal_receives: own.is_some(),
        }
    }

    /// El CLSID que dejó la parte del sistema, si es válido y está
    /// registrado de verdad (`HKCR\CLSID\{…}`, que junta HKCU y HKLM).
    fn registered_handoff_clsid() -> Option<String> {
        let raw = hkcu()
            .open_subkey(HANDOFF_KEY)
            .ok()?
            .get_value::<String, _>(HANDOFF_CLSID_VALUE)
            .ok()?;
        let clsid = normalize_clsid(&raw)?;
        RegKey::predef(HKEY_CLASSES_ROOT)
            .open_subkey(format!(r"CLSID\{clsid}"))
            .is_ok()
            .then_some(clsid)
    }

    pub fn status() -> ShellExtrasStatus {
        ShellExtrasStatus {
            admin_menu: admin_menu_registered(),
            search: search_registered(),
            associations: associations(),
            default_terminal: default_terminal(),
            control_pipe: crate::platform::control_pipe::pipe_name(
                crate::platform::is_process_elevated(),
            ),
        }
    }

    /// Una vez por usuario, con los demás menús de fábrica: abrir como
    /// administrador, el buscador y los verbos de los scripts de
    /// [`DEFAULT_ON`]. Si los menús se apagaron, nada.
    pub fn ensure_defaults_once(menus_turned_off: bool) -> Result<(), String> {
        let (state, _) = hkcu()
            .create_subkey(STATE)
            .map_err(|error| error.to_string())?;
        let applied = state.get_value::<u32, _>(EXTRAS_DEFAULTS).unwrap_or(0);
        if applied >= EXTRAS_DEFAULTS_VERSION {
            return Ok(());
        }
        if applied >= 1 {
            // Ya se aplicó la versión 1 (11-12): se respeta lo que el usuario
            // tocase y solo se pone lo nuevo de la 2. Los nombres sin
            // paréntesis, donde ya estaban; el doble clic, en las extensiones
            // que siguen con «Ejecutar en WTerminal».
            if admin_menu_registered() {
                set_admin_menu(true)?;
            }
            if search_registered()
                || LEGACY_SEARCH_SHORTCUTS.iter().any(|name| {
                    shortcut_path()
                        .and_then(|path| path.parent().map(|parent| parent.join(name)))
                        .is_some_and(|legacy| legacy.is_file())
                })
            {
                if let Err(error) = set_search(true) {
                    crate::log_warn!(
                        "No se pudo renombrar el acceso del buscador a «WTerminal»",
                        serde_json::json!({ "error": error })
                    );
                }
            }
            for association in associations() {
                if association.run && !association.default_run && association.default_available {
                    set_association(&association.ext, "default", true)?;
                } else if association.default_run && user_choice(&association.ext).is_none() {
                    // La 3 (15-12): el doble clic ya estaba, pero sin elección
                    // Windows preguntaba con qué abrirlo.
                    if let Err(error) = set_default_run(&association.ext, true) {
                        crate::log_warn!(
                            "No se pudo fijar la elección de «Abrir con» de un script",
                            serde_json::json!({ "ext": association.ext, "error": error })
                        );
                    }
                }
            }
            if applied < 4 {
                // La 4 (16-12): lo que llegó de fábrica después y nunca tuvo,
                // con sus tres verbos (si el usuario apagó alguno, ya tenía
                // otro y no se toca).
                if !menus_turned_off {
                    for association in associations() {
                        let never =
                            !association.run && !association.open && !association.default_run;
                        if never && DEFAULT_ON_LATER.contains(&association.ext.as_str()) {
                            set_association(&association.ext, "run", true)?;
                            set_association(&association.ext, "open", true)?;
                            if association.default_available {
                                set_association(&association.ext, "default", true)?;
                            }
                        }
                    }
                }
                // El buscador solo faltaba porque iba atado a los menús del
                // Explorador; con ellos encendidos, si no está, lo quitó el
                // usuario.
                if menus_turned_off && !search_registered() {
                    if let Err(error) = set_search(true) {
                        crate::log_warn!(
                            "No se pudo crear el acceso «WTerminal» del buscador",
                            serde_json::json!({ "error": error })
                        );
                    }
                }
            }
            crate::log_info!("Integración de Windows al día: doble clic y nombres sin paréntesis");
        } else {
            if !menus_turned_off {
                set_admin_menu(true)?;
                for ext in DEFAULT_ON {
                    set_association(ext, "run", true)?;
                    set_association(ext, "open", true)?;
                    set_association(ext, "default", true)?;
                }
            }
            // El buscador (y «terminal» en Win+R) no es un menú del
            // Explorador: de fábrica siempre (16-12).
            if let Err(error) = set_search(true) {
                crate::log_warn!(
                    "No se pudo crear el acceso «WTerminal» del buscador",
                    serde_json::json!({ "error": error })
                );
            }
            crate::log_info!("Asociaciones de scripts (con doble clic), «abrir como administrador» y buscador activados de fábrica");
        }
        state
            .set_value(EXTRAS_DEFAULTS, &EXTRAS_DEFAULTS_VERSION)
            .map_err(|error| error.to_string())
    }

    fn command_of(path: &str) -> Option<String> {
        hkcu()
            .open_subkey(format!(r"{path}\command"))
            .and_then(|key| key.get_value::<String, _>(""))
            .ok()
    }

    /// Desinstalación cuando App Paths es de otra copia que sigue existiendo:
    /// lo de esa copia se queda, pero lo que apunta a `exe` (lo escribió la
    /// copia que se va) se quita, y su doble clic se devuelve. El acceso del
    /// buscador del menú del usuario solo lo crea una copia sin acceso para
    /// todos (un portable), así que se deja.
    pub fn uninstall_cleanup_pointing_to(exe: &str) {
        let points =
            |path: &str| command_of(path).is_some_and(|command| command_points_to(&command, exe));
        for path in admin_keys() {
            if points(&path) {
                remove(&path);
            }
        }
        for ext in SCRIPT_EXTENSIONS {
            for verb in [VERB_RUN, VERB_OPEN] {
                let path = verb_key(ext, verb);
                if points(&path) {
                    remove(&path);
                }
            }
            if let (Some(prog_id), _) = prog_id_for(ext) {
                let run = format!(r"Software\Classes\{prog_id}\shell\{VERB_RUN}");
                if association(ext).default_run && points(&run) {
                    let _ = set_default_run(ext, false);
                }
            }
        }
        let terminal_is_ours = hkcu()
            .open_subkey(SEARCH_APP_PATH)
            .and_then(|key| key.get_value::<String, _>(""))
            .ok()
            .is_some_and(|value| command_points_to(&value, exe));
        if terminal_is_ours {
            remove(SEARCH_APP_PATH);
        }
    }

    /// Desinstalación: quita todo lo de este módulo y devuelve los doble
    /// clic que se cambiaron.
    pub fn uninstall_cleanup() {
        let _ = set_admin_menu(false);
        let _ = set_search(false);
        for ext in SCRIPT_EXTENSIONS {
            let _ = set_association(ext, "run", false);
            let _ = set_association(ext, "open", false);
            if association(ext).default_run {
                let _ = set_default_run(ext, false);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cada_verbo_tiene_su_clave_y_su_orden_del_contrato() {
        assert_eq!(
            verb_key("py", VERB_RUN),
            r"Software\Classes\SystemFileAssociations\.py\shell\WTerminal.Run"
        );
        let exe = r"C:\Program Files\WTerminal\wterminal.exe";
        assert_eq!(
            verb_command(exe, VERB_RUN),
            r#""C:\Program Files\WTerminal\wterminal.exe" run "%1""#
        );
        assert_eq!(
            verb_command(exe, VERB_OPEN),
            r#""C:\Program Files\WTerminal\wterminal.exe" edit "%1""#
        );
        assert_eq!(
            verb_command(exe, VERB_ADMIN),
            r#""C:\Program Files\WTerminal\wterminal.exe" open --admin --cwd "%V""#
        );
        assert!(admin_keys()[1].contains(r"Directory\Background\shell\WTerminal.Admin"));
        // Lo que escribe el registro lo entiende el contrato.
        let args: Vec<String> = ["run", r"C:\x\a.py"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert!(matches!(
            crate::app::open_contract::parse_cli(&args),
            Some(Ok(crate::app::open_contract::Cli::Open { .. }))
        ));
    }

    #[test]
    fn de_fabrica_todas_las_extensiones_con_doble_clic_y_nombres_sin_parentesis() {
        // 13-12: el doble clic y .mysh también, y el acceso del buscador se
        // llama como el programa.
        assert_eq!(SCRIPT_EXTENSIONS.len(), 6);
        assert_eq!(DEFAULT_ON, SCRIPT_EXTENSIONS);
        assert_eq!(SEARCH_SHORTCUT, "WTerminal.lnk");
        assert!(LEGACY_SEARCH_SHORTCUTS.contains(&"Terminal (WTerminal).lnk"));
        assert!(!SEARCH_SHORTCUT.contains('('));
        assert_eq!(EXTRAS_DEFAULTS_VERSION, 4);
    }

    #[test]
    fn el_doble_clic_se_cambia_en_el_tipo_de_archivo_que_manda() {
        assert_eq!(
            effective_prog_id(None, Some("batfile"), "bat"),
            (Some("batfile".into()), true)
        );
        assert_eq!(
            effective_prog_id(Some("Python.File"), Some("Python.File"), "py"),
            (Some("Python.File".into()), true)
        );
        // Una app suelta elegida en «Abrir con»: Windows no deja cambiarla.
        assert_eq!(
            effective_prog_id(Some(r"Applications\code.exe"), Some("Python.File"), "py"),
            (Some(r"Applications\code.exe".into()), false)
        );
        // Sin tipo de archivo, el de WTerminal.
        assert_eq!(
            effective_prog_id(None, None, "mysh"),
            (Some("WTerminal.Script.mysh".into()), true)
        );
    }

    #[test]
    fn la_terminal_predeterminada_se_reconoce_por_sus_clsid() {
        assert_eq!(classify_delegation("", ""), "windows");
        assert_eq!(
            classify_delegation(DELEGATION_LET_WINDOWS_DECIDE, DELEGATION_LET_WINDOWS_DECIDE),
            "windows"
        );
        assert_eq!(
            classify_delegation(DELEGATION_CONHOST, DELEGATION_CONHOST),
            "conhost"
        );
        assert_eq!(
            classify_delegation(
                &DELEGATION_WT_CONSOLE.to_ascii_lowercase(),
                DELEGATION_WT_TERMINAL
            ),
            "windows-terminal"
        );
        assert_eq!(
            classify_delegation(DELEGATION_WT_DEV_CONSOLE, DELEGATION_WT_DEV_TERMINAL),
            "windows-terminal-dev"
        );
        assert_eq!(
            classify_delegation("{11111111-2222-3333-4444-555555555555}", "{x}"),
            "other"
        );
    }

    #[test]
    fn la_terminal_de_la_parte_del_sistema_solo_cuenta_con_un_clsid_valido() {
        let own = "{12345678-ABCD-4ABC-8DEF-0123456789AB}";
        assert_eq!(
            normalize_clsid(&own.to_ascii_lowercase()).as_deref(),
            Some(own)
        );
        for bad in [
            "",
            "12345678-ABCD-4ABC-8DEF-0123456789AB",
            "{x}",
            "{12345678-ABCD-4ABC-8DEF-0123456789AZ}",
            DELEGATION_LET_WINDOWS_DECIDE,
            "{12345678-ABCD-4ABC-8DEF-0123456789AB}x",
        ] {
            assert_eq!(normalize_clsid(bad), None, "{bad}");
        }
        assert_eq!(
            classify_delegation_with_own("", &own.to_ascii_lowercase(), Some(own)),
            "wterminal"
        );
        assert_eq!(
            classify_delegation_with_own(DELEGATION_CONHOST, DELEGATION_CONHOST, Some(own)),
            "conhost"
        );
        assert_eq!(classify_delegation_with_own("", own, None), "other");
    }

    #[test]
    fn al_desinstalar_se_reconoce_lo_que_apunta_a_esta_copia() {
        let exe = r"C:\Program Files\WTerminal\wterminal.exe";
        // Las órdenes que escribe WTerminal: verbos, protocolo y App Paths.
        assert!(command_points_to(&verb_command(exe, VERB_ADMIN), exe));
        assert!(command_points_to(&verb_command(exe, VERB_RUN), exe));
        assert!(command_points_to(
            r#""C:\Program Files\WTerminal\wterminal.exe" "%1""#,
            exe
        ));
        assert!(command_points_to(exe, exe));
        // Mayúsculas y barras no cuentan.
        assert!(command_points_to(
            r#""c:/program files/wterminal/WTERMINAL.EXE" open --cwd "%V""#,
            exe
        ));
        // Otra copia (un portable) u otro programa: no.
        assert!(!command_points_to(
            r#""C:\Users\u\release\WTerminal-1.0.0-Portable.exe" run "%1""#,
            exe
        ));
        assert!(!command_points_to(
            r#""C:\Program Files\WTerminal\wterminal.exe.bak" run "%1""#,
            exe
        ));
        assert!(!command_points_to("", exe));
        assert!(!command_points_to(exe, ""));
    }

    #[test]
    fn los_elementos_de_asociacion_se_leen_y_se_validan() {
        assert_eq!(
            parse_association_item("assoc.py.run"),
            Some(("py".into(), "run"))
        );
        assert_eq!(
            parse_association_item("assoc..PS1.default"),
            Some(("ps1".into(), "default"))
        );
        assert_eq!(
            parse_association_item("assoc.mysh.open"),
            Some(("mysh".into(), "open"))
        );
        assert_eq!(parse_association_item("assoc.exe.run"), None);
        assert_eq!(parse_association_item("assoc.py.borrar"), None);
        assert_eq!(parse_association_item("menus"), None);
    }
}
