//! El turno para abrir la ventana ([`take_turn`]) y lo que se hace después de
//! enseñarla: apuntar WTerminal en Windows
//! (menús, extensiones, terminal predeterminada) y la limpieza. Nada de eso hace
//! falta para la primera pestaña, y en el primer arranque son cientos de valores
//! del registro. Va en un solo hilo y en orden: lo elegido en el instalador manda
//! sobre lo de fábrica.

use crate::platform::first_run;
use parking_lot::{Condvar, Mutex};
use std::time::Duration;

/// Lo que se espera a la ventana. Si no llega a verse, se hace igual.
const WINDOW_PATIENCE: Duration = Duration::from_secs(30);
/// Lo que espera el cierre a que no quede nada a medias.
const EXIT_PATIENCE: Duration = Duration::from_secs(10);

/// Un paso que se da una vez y que otros hilos esperan.
#[derive(Default)]
struct Milestone {
    reached: Mutex<bool>,
    changed: Condvar,
}

impl Milestone {
    const fn new() -> Milestone {
        Milestone {
            reached: Mutex::new(false),
            changed: Condvar::new(),
        }
    }

    fn reach(&self) {
        *self.reached.lock() = true;
        self.changed.notify_all();
    }

    /// Espera como mucho `patience`. Devuelve si llegó.
    fn wait(&self, patience: Duration) -> bool {
        let mut reached = self.reached.lock();
        self.changed
            .wait_while_for(&mut reached, |reached| !*reached, patience);
        *reached
    }
}

static WINDOW: Milestone = Milestone::new();
static REGISTERED: Milestone = Milestone::new();

/// La ventana ya se ve.
pub fn window_shown() {
    WINDOW.reach();
    release_turn();
}

/// Lo que espera una WTerminal a que otra termine de abrir su ventana.
const TURN_PATIENCE: Duration = Duration::from_secs(10);
/// El turno de esta copia: se suelta al verse la ventana o al terminar el proceso.
static TURN: Mutex<Option<std::fs::File>> = Mutex::new(None);

/// Las ventanas de WTerminal comparten el proceso de WebView2. Si dos lo
/// arrancan a la vez, a veces una no carga nunca la interfaz y se queda sin
/// enseñar la ventana: aquí se abren de una en una. Devuelve si hubo que esperar
/// a otra, que entonces ya puede atender la petición.
pub fn take_turn() -> bool {
    if !cfg!(windows) {
        return false;
    }
    let path =
        crate::paths::temp_dir().join(format!("{}-startup.lock", crate::identity::current().slug));
    let started = std::time::Instant::now();
    let (turn, waited) = turn_at(&path, TURN_PATIENCE);
    if waited {
        log_info!(
            "Se esperó a que se abriera otra ventana de WTerminal",
            serde_json::json!({ "ms": started.elapsed().as_millis(), "turn": turn.is_some() })
        );
    }
    *TURN.lock() = turn;
    waited
}

fn release_turn() {
    TURN.lock().take();
}

/// El archivo, abierto sin compartir, y si estaba ocupado. Sin él (pasó el plazo
/// o no se puede crear) se arranca igual.
fn turn_at(path: &std::path::Path, patience: Duration) -> (Option<std::fs::File>, bool) {
    let started = std::time::Instant::now();
    let mut waited = false;
    loop {
        match open_alone(path) {
            Ok(file) => return (Some(file), waited),
            // Abierto por otra (32) o borrándose al soltarlo (5).
            Err(error) if matches!(error.raw_os_error(), Some(32 | 5)) => {
                if started.elapsed() >= patience {
                    return (None, waited);
                }
                waited = true;
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(_) => return (None, waited),
        }
    }
}

fn open_alone(path: &std::path::Path) -> std::io::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(false);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // Sin compartir y FILE_FLAG_DELETE_ON_CLOSE: Windows lo suelta y lo borra
        // aunque el proceso termine a la fuerza.
        options.share_mode(0).custom_flags(0x0400_0000);
    }
    options.open(path)
}

/// Lo que se instala tras el instalador lo lleva una sola ventana: con dos,
/// cada programa se lanzaría dos veces a la vez.
static INSTALLS: parking_lot::Mutex<Option<std::fs::File>> = parking_lot::Mutex::new(None);

/// Si esta ventana es la que instala. Windows suelta el archivo al cerrarse,
/// aunque sea a la fuerza, y entonces puede seguir otra.
pub fn claim_installs() -> bool {
    claim(
        &mut INSTALLS.lock(),
        &crate::paths::USER_DATA_DIR.join("instalando.lock"),
    )
}

/// Las pestañas las recuerda una sola ventana (`terminal/saved_tabs.rs`).
static TABS: parking_lot::Mutex<Option<std::fs::File>> = parking_lot::Mutex::new(None);

pub fn claim_tabs() -> bool {
    claim(
        &mut TABS.lock(),
        &crate::paths::USER_DATA_DIR.join("pestanas.lock"),
    )
}

fn claim(held: &mut Option<std::fs::File>, path: &std::path::Path) -> bool {
    if held.is_none() {
        match open_alone(path) {
            Ok(file) => *held = Some(file),
            Err(error) => return !matches!(error.raw_os_error(), Some(32 | 5)),
        }
    }
    true
}

/// Al cerrar: lo de Windows se termina de apuntar, para no dejarlo a medias.
pub fn finish() {
    WINDOW.reach();
    REGISTERED.wait(EXIT_PATIENCE);
}

/// Deja programado lo que va después de la ventana, con lo que se eligió en el
/// instalador si todavía no se ha aplicado.
pub fn schedule(chosen: Option<first_run::Pending>) {
    let started = std::thread::Builder::new()
        .name("startup-registration".into())
        .spawn(|| {
            WINDOW.wait(WINDOW_PATIENCE);
            release_turn();
            register(chosen);
            REGISTERED.reach();
            clean_up();
        });
    if let Err(error) = started {
        REGISTERED.reach();
        log_warn!(
            "No se pudo preparar la integración con el sistema",
            serde_json::json!({ "error": error.to_string() })
        );
    }
}

fn step(name: &str, action: impl FnOnce() -> Result<(), String>) {
    let started = std::time::Instant::now();
    let result = action();
    let details = serde_json::json!({
        "step": name,
        "ms": started.elapsed().as_millis(),
        "error": result.as_ref().err(),
    });
    if result.is_ok() {
        log_debug!("Integración con el sistema al arrancar", details);
    } else {
        log_warn!(
            "Integración con el sistema al arrancar: falló un paso",
            details
        );
    }
}

fn register(chosen: Option<first_run::Pending>) {
    use crate::platform::{path_integration, windows_integration};
    if let Some(chosen) = chosen {
        step("instalador", || {
            chosen.apply_integration();
            Ok(())
        });
    }
    // Los menús, las extensiones, App Paths y wterminal://, salvo que se hayan
    // apagado o que nadie haya dicho todavía qué hacer con Windows.
    if first_run::decided() {
        step("Explorador", windows_integration::ensure_default_enabled);
    }
    // Si Windows tiene elegida WTerminal y lo registrado no funciona, se repara
    // con esta copia.
    #[cfg(windows)]
    step("terminal predeterminada", || {
        if !windows_integration::automated() {
            crate::platform::default_terminal::repair_at_startup();
        }
        Ok(())
    });
    // Las carpetas bin de las herramientas centralizadas, también en el PATH
    // del usuario mientras la integración esté activa.
    step("herramientas", path_integration::sync_tool_bins);
}

/// Lo que se puede cortar en cualquier momento sin que quede nada a medias.
fn clean_up() {
    crate::scripts::runners::clean_old_builds();
    #[cfg(windows)]
    if !crate::platform::windows_integration::automated() {
        crate::platform::shell_startup_legacy::undo_at_startup();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quien_espera_un_paso_sigue_en_cuanto_llega() {
        let step = Milestone::new();
        assert!(!step.wait(Duration::from_millis(1)));
        std::thread::scope(|scope| {
            let waiting = scope.spawn(|| step.wait(Duration::from_secs(20)));
            step.reach();
            assert!(waiting.join().unwrap());
        });
        // Quien llega después no espera.
        assert!(step.wait(Duration::ZERO));
    }

    #[cfg(windows)]
    #[test]
    fn dos_ventanas_se_abren_por_turnos() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("turno.lock");
        let (first, waited) = turn_at(&path, Duration::ZERO);
        assert!(first.is_some() && !waited);
        std::thread::scope(|scope| {
            let second = scope.spawn(|| turn_at(&path, Duration::from_secs(20)));
            std::thread::sleep(Duration::from_millis(100));
            assert!(!second.is_finished());
            drop(first);
            let (second, waited) = second.join().unwrap();
            assert!(second.is_some() && waited);
        });
        // Al soltarlo no queda nada en la carpeta temporal.
        assert!(!path.exists());
    }

    #[cfg(windows)]
    #[test]
    fn solo_una_ventana_instala_lo_elegido() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("instalando.lock");
        let (mut one, mut other) = (None, None);
        assert!(claim(&mut one, &path));
        assert!(
            claim(&mut one, &path),
            "la misma ventana puede volver a preguntar"
        );
        assert!(!claim(&mut other, &path));
        drop(one);
        assert!(
            claim(&mut other, &path),
            "cerrada la primera, sigue la otra"
        );
        // Sin poder crear el archivo se instala igual.
        assert!(claim(&mut None, &dir.path().join("no").join("x")));
    }

    #[cfg(windows)]
    #[test]
    fn el_turno_nunca_impide_arrancar() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("turno.lock");
        let (_held, _) = turn_at(&path, Duration::ZERO);
        // La otra no termina de abrirse: pasado el plazo, se sigue.
        let (turn, waited) = turn_at(&path, Duration::from_millis(60));
        assert!(turn.is_none() && waited);
        // Sin la carpeta tampoco se espera.
        let (turn, waited) = turn_at(&dir.path().join("no").join("x"), Duration::from_secs(20));
        assert!(turn.is_none() && !waited);
    }
}
