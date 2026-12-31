//! Frontera entre el backend compartido y las operaciones del sistema host.
//!
//! Los módulos de negocio no deben decidir cómo se comporta Windows o Linux:
//! llaman a esta fachada y la selección se resuelve una sola vez al compilar.

pub mod default_terminal;
pub mod desktop_entry;
#[cfg(windows)]
pub mod explorer_menus;
pub mod first_run;
pub mod handoff_banner;
#[cfg(target_os = "linux")]
mod linux;
pub mod path_integration;
pub mod recycle;
pub mod registry_hive;
pub mod script_associations;
#[cfg(all(test, windows))]
pub mod shell_probe;
pub mod shell_startup_legacy;
pub mod system_info;
pub mod traits;
#[cfg(windows)]
mod windows;
pub mod windows_integration;
pub mod windows_shell_extras;
#[cfg(windows)]
pub mod windows_shell_legacy;

#[cfg(target_os = "linux")]
use linux::LinuxPlatform;
#[cfg(windows)]
use windows::WindowsPlatform;

use traits::HostPlatform;

#[cfg(target_os = "linux")]
pub use linux::{gsudo_path, nsudo_path};
#[cfg(target_os = "linux")]
pub use linux::{open_directory, open_path};
#[cfg(target_os = "linux")]
pub use linux::{probe_virtualization, run_wsl};
#[cfg(windows)]
pub use windows::control_pipe;
#[cfg(windows)]
pub use windows::elevation::is_process_elevated;
#[cfg(windows)]
pub use windows::elevation::run_elevated_wait;
#[cfg(windows)]
pub use windows::elevation::{
    gsudo_known_location, gsudo_path, quote_windows_arg, run_elevated, run_unelevated,
    windows_sudo, windows_sudo_path, WindowsSudo,
};
#[cfg(windows)]
pub(crate) use windows::expand_env_vars;
#[cfg(windows)]
pub use windows::handoff_server;
#[cfg(windows)]
pub use windows::nsudo_path;
#[cfg(windows)]
pub use windows::webview2;
#[cfg(windows)]
pub use windows::{open_directory, open_path};
#[cfg(windows)]
pub use windows::{probe_virtualization, run_wsl};

#[cfg(not(any(target_os = "linux", windows)))]
compile_error!("WTerminal/LTerminal solo admite actualmente Windows y Linux");

#[cfg(target_os = "linux")]
static HOST: LinuxPlatform = LinuxPlatform;
#[cfg(windows)]
static HOST: WindowsPlatform = WindowsPlatform;

pub fn host() -> &'static impl HostPlatform {
    &HOST
}

/// Argumento con el que el desinstalador NSIS llama a `wterminal.exe` antes de
/// borrar el programa (`windows/installer-hooks.nsh`).
pub const UNINSTALL_CLEANUP_ARG: &str = "--wterminal-uninstall-cleanup";

/// Lo añade el desinstalador con lo marcado de la carpeta propia detrás
/// (`cache,ia,`): solo entonces se quitan del entorno las herramientas de lo
/// que se borra.
pub const UNINSTALL_DELETE_STORE_ARG: &str = "--wterminal-delete-store";

/// Deshace lo que WTerminal registró por su cuenta en el perfil del usuario y
/// que el desinstalador de Tauri no conoce: su carpeta y las `bin` de las
/// herramientas en el PATH de HKCU (solo las que añadió él), los menús «Abrir
/// con WTerminal», App Paths y el protocolo `wterminal://`, y la marca
/// RUNASADMIN. Sin esto, tras desinstalar quedaban entradas apuntando a un
/// ejecutable que ya no existe. Lo que registró otra copia que sigue existiendo
/// (un portable) se queda como está. Olvida también lo aplicado de la página
/// de componentes del instalador (`first_run::forget_applied`). No toca
/// ajustes ni la carpeta propia: eso lo deciden las casillas del
/// desinstalador. Devuelve el código de salida (0 si todo fue bien).
#[cfg(windows)]
pub fn uninstall_cleanup() -> i32 {
    let mut failures = 0;
    // Quita lo añadido y olvida el estado: sin la preferencia «desactivada»
    // que dejaría `path_integration_set(false)`, una reinstalación vuelve a
    // añadirse sola al PATH. Las herramientas de la carpeta propia se quitan
    // solo si el desinstalador va a borrar su carpeta (29-11).
    let going_away = first_run::argument(UNINSTALL_DELETE_STORE_ARG)
        .map(|chosen| first_run::store_deletions(&chosen))
        .unwrap_or_default();
    if let Err(error) = path_integration::uninstall_cleanup(&going_away) {
        eprintln!("PATH: {error}");
        failures += 1;
    }
    if let Err(error) = windows_integration::uninstall_cleanup() {
        eprintln!("Integración de Windows: {error}");
        failures += 1;
    }
    if let Err(error) = windows_integration::set_run_as_admin_flag(false) {
        eprintln!("RUNASADMIN: {error}");
        failures += 1;
    }
    // La terminal predeterminada: %%Startup como estaba, y el servidor, el proxy
    // y OpenConsole desregistrados (HKLM también, si el desinstalador está
    // elevado).
    if let Err(error) = default_terminal::uninstall_cleanup() {
        eprintln!("Terminal predeterminada: {error}");
        failures += 1;
    }
    shell_startup_legacy::undo_at_startup();
    // Siempre, también si el PATH es de otra copia: lo de arriba deshace lo
    // aplicado en el primer arranque, y una reinstalación con las mismas
    // casillas (el mismo `first-run.json`) lo tiene que volver a aplicar.
    if let Err(error) = first_run::forget_applied() {
        eprintln!("first-run-applied.txt: {error}");
        failures += 1;
    }
    i32::from(failures > 0)
}
