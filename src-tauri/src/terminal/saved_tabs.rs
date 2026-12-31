//! Las pestañas que se recuperan al volver a abrir la ventana
//! (`restoreTabs`): su entorno, su carpeta, su nombre, su color, la vista
//! dividida y cuál se usaba. Lo que corría en ellas no se repite.
//!
//! La interfaz dice qué pestañas hay y cómo se ven (`tabs_remember`); la
//! carpeta la pone [`TabManager`](super::tabs::TabManager), que es quien la
//! sigue. Se guarda con cada cambio, así que un corte de luz no las pierde.
//! Solo lo hace una ventana, la primera que se abre sin que nadie le pida nada
//! concreto: con dos, la última en cerrarse borraría las de la otra, y abrir
//! una carpeta desde el Explorador no debe traer detrás las de ayer.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

/// Más de estas no se recuperan: cada una es una shell.
const MAX_TABS: usize = 40;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SavedTab {
    /// Sin él, el entorno de fábrica.
    pub env_id: Option<String>,
    pub cwd: Option<String>,
    pub name: Option<String>,
    pub color: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SavedTabs {
    pub tabs: Vec<SavedTab>,
    /// Las de la vista dividida y la que se usaba, por su puesto en `tabs`.
    pub panes: Vec<usize>,
    pub active: usize,
}

/// Una pestaña tal como la ve la interfaz. Sin `id`, una recuperada que aún
/// espera a que se detecte su entorno: vuelve a guardarse igual.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ShownTab {
    pub id: Option<String>,
    #[serde(flatten)]
    pub saved: SavedTab,
    pub split: bool,
    pub active: bool,
}

/// Lo que la interfaz tiene que terminar de recuperar.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Restoring {
    #[serde(flatten)]
    pub saved: SavedTabs,
    /// La que ya abrió el arranque, y su puesto en `tabs`.
    pub opened_id: String,
    pub opened: usize,
    /// Su entorno todavía no se ha detectado: de momento lleva el de fábrica.
    pub stand_in: bool,
}

/// Esta ventana es la que las recuerda.
static OWNER: AtomicBool = AtomicBool::new(false);
static SHOWN: Mutex<Vec<ShownTab>> = Mutex::new(Vec::new());
static RESTORING: Mutex<Option<Restoring>> = Mutex::new(None);

fn file() -> PathBuf {
    crate::paths::USER_DATA_DIR.join("pestanas.json")
}

fn wanted() -> bool {
    crate::preferences::current().restore_tabs
}

/// Al arrancar: si a esta ventana le toca recordarlas, las de la última vez.
pub fn claim() -> Option<SavedTabs> {
    if !crate::app::startup::claim_tabs() {
        return None;
    }
    OWNER.store(true, Ordering::SeqCst);
    wanted().then(|| read(&file())).flatten()
}

/// Con cuál empezar: la que se usaba o, si su entorno aún no se conoce, la
/// primera que sí. `None`: ninguna se conoce todavía.
pub fn first_known(saved: &SavedTabs, known: impl Fn(&SavedTab) -> bool) -> Option<usize> {
    std::iter::once(saved.active)
        .chain(0..saved.tabs.len())
        .find(|index| saved.tabs.get(*index).is_some_and(&known))
}

pub fn begin(restoring: Restoring) {
    *RESTORING.lock() = Some(restoring);
}

/// Lo que queda por recuperar. Solo se entrega una vez.
pub fn take() -> Option<Restoring> {
    RESTORING.lock().take()
}

/// La interfaz ha cambiado algo de sus pestañas.
pub fn remember(tabs: Vec<ShownTab>, live: impl Fn(&str) -> Option<SavedTab>) {
    *SHOWN.lock() = tabs;
    save(live);
}

/// Se ha cerrado la última: la próxima vez se empieza de cero.
pub fn forget() {
    remember(Vec::new(), |_| None);
}

/// Guarda lo último que dijo la interfaz con la carpeta y el entorno que cada
/// una tiene ahora (`live`; `None` si no es de las que se recuperan).
pub fn save(live: impl Fn(&str) -> Option<SavedTab>) {
    if !OWNER.load(Ordering::SeqCst) {
        return;
    }
    // Hasta terminar de escribir: si no, un guardado más viejo puede acabar
    // encima de uno más nuevo.
    let shown = SHOWN.lock();
    let saved = if wanted() {
        merge(&shown, live)
    } else {
        SavedTabs::default()
    };
    if let Err(error) = write(&file(), &saved) {
        log_warn!(
            "No se pudieron guardar las pestañas abiertas",
            serde_json::json!({ "error": error.to_string() })
        );
    }
}

fn merge(shown: &[ShownTab], live: impl Fn(&str) -> Option<SavedTab>) -> SavedTabs {
    let mut saved = SavedTabs::default();
    for tab in shown {
        let kept = match &tab.id {
            None => Some(tab.saved.clone()),
            Some(id) => live(id).map(|now| SavedTab {
                name: tab.saved.name.clone(),
                color: tab.saved.color.clone(),
                ..now
            }),
        };
        let Some(kept) = kept else { continue };
        if tab.split {
            saved.panes.push(saved.tabs.len());
        }
        if tab.active {
            saved.active = saved.tabs.len();
        }
        saved.tabs.push(kept);
        if saved.tabs.len() == MAX_TABS {
            break;
        }
    }
    if saved.panes.len() < 2 {
        saved.panes.clear();
    }
    saved
}

fn read(path: &Path) -> Option<SavedTabs> {
    let mut saved: SavedTabs = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    saved.tabs.truncate(MAX_TABS);
    let count = saved.tabs.len();
    saved.panes.retain(|index| *index < count);
    saved.active = saved.active.min(count.saturating_sub(1));
    (count > 0).then_some(saved)
}

fn write(path: &Path, saved: &SavedTabs) -> std::io::Result<()> {
    if saved.tabs.is_empty() {
        return match std::fs::remove_file(path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        };
    }
    crate::environments::agent_chat_history::write_atomic(path, &serde_json::to_vec_pretty(saved)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tab(env: &str, cwd: &str) -> SavedTab {
        SavedTab {
            env_id: Some(env.into()),
            cwd: Some(cwd.into()),
            ..SavedTab::default()
        }
    }

    fn shown(id: &str, split: bool, active: bool) -> ShownTab {
        ShownTab {
            id: Some(id.into()),
            split,
            active,
            ..ShownTab::default()
        }
    }

    #[test]
    fn se_guarda_lo_que_se_ve_con_la_carpeta_de_ahora() {
        let mut named = shown("tab-1", true, false);
        named.saved.name = Some("servidor".into());
        named.saved.color = Some("blue".into());
        // La interfaz aún cree que está en la carpeta de antes.
        named.saved.cwd = Some("C:\\vieja".into());
        let waiting = ShownTab {
            saved: tab("ai:claude", "C:\\ia"),
            split: true,
            ..ShownTab::default()
        };
        let saved = merge(
            &[
                named,
                shown("cola", true, false),
                waiting,
                shown("tab-3", false, true),
            ],
            |id| (id != "cola").then(|| tab("cmd", &format!("C:\\{id}"))),
        );
        assert_eq!(saved.tabs.len(), 3, "la de la cola no se recupera");
        assert_eq!(saved.tabs[0].cwd.as_deref(), Some("C:\\tab-1"));
        assert_eq!(saved.tabs[0].name.as_deref(), Some("servidor"));
        assert_eq!(saved.tabs[0].color.as_deref(), Some("blue"));
        // La que esperaba a su entorno no se pierde al cerrar antes de tiempo.
        assert_eq!(saved.tabs[1], tab("ai:claude", "C:\\ia"));
        // Los puestos cuentan sin la que se quitó.
        assert_eq!((saved.panes, saved.active), (vec![0, 1], 2));
    }

    #[test]
    fn una_sola_casilla_no_es_una_vista_dividida() {
        let saved = merge(&[shown("a", true, true), shown("b", false, false)], |_| {
            Some(tab("cmd", "C:\\"))
        });
        assert!(saved.panes.is_empty());
    }

    #[test]
    fn se_empieza_por_la_que_se_usaba_si_ya_se_conoce_su_entorno() {
        let saved = SavedTabs {
            tabs: vec![tab("cmd", ""), tab("ai:claude", ""), tab("powershell", "")],
            panes: vec![],
            active: 1,
        };
        assert_eq!(first_known(&saved, |_| true), Some(1));
        let native = |tab: &SavedTab| tab.env_id.as_deref() != Some("ai:claude");
        assert_eq!(first_known(&saved, native), Some(0));
        assert_eq!(first_known(&saved, |_| false), None);
    }

    #[test]
    fn el_archivo_va_y_vuelve_y_uno_roto_no_impide_abrir() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("datos").join("pestanas.json");
        assert_eq!(read(&path), None);
        let saved = SavedTabs {
            tabs: vec![tab("cmd", "C:\\ñandú"), tab("wsl:Ubuntu", "/home/yo")],
            panes: vec![0, 1],
            active: 1,
        };
        write(&path, &saved).unwrap();
        assert_eq!(read(&path), Some(saved));
        // Puestos que no existen: tocado a mano o de otra versión.
        std::fs::write(
            &path,
            r#"{"tabs":[{"envId":"cmd"}],"panes":[0,7],"active":9}"#,
        )
        .unwrap();
        let fixed = read(&path).unwrap();
        assert_eq!((fixed.panes, fixed.active), (vec![0], 0));
        for broken in ["", "{", "[]", r#"{"tabs":3}"#, r#"{"tabs":[]}"#] {
            std::fs::write(&path, broken).unwrap();
            assert_eq!(read(&path), None, "{broken}");
        }
        // Sin pestañas no queda archivo, y borrarlo dos veces no es un error.
        write(&path, &SavedTabs::default()).unwrap();
        assert!(!path.exists());
        write(&path, &SavedTabs::default()).unwrap();
    }

    #[test]
    fn no_se_guardan_mas_de_las_que_se_van_a_abrir() {
        let many: Vec<ShownTab> = (0..MAX_TABS + 5)
            .map(|index| shown(&index.to_string(), false, false))
            .collect();
        let saved = merge(&many, |_| Some(tab("cmd", "C:\\")));
        assert_eq!(saved.tabs.len(), MAX_TABS);
    }
}
