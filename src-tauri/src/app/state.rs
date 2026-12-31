//! El estado compartido de la aplicación.
//!
//! En la versión Electron esto era el `windowState` de `main.js`: un objeto por
//! ventana con sus pestañas, su inventario de entornos y su último tamaño
//! medido. Aquí hay una sola ventana, así que es un único `State` que Tauri
//! inyecta en cada comando.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;

use parking_lot::{Mutex, MutexGuard};
use tauri::{AppHandle, Emitter};

use crate::environments::{self, Environment, Inventory};
use crate::platform::traits::HostPlatform;
use crate::preferences;
use crate::pty::Viewport;
use crate::tabs::TabManager;

pub struct AppState {
    pub tabs: Arc<TabManager>,
    /// Base monotónica para medir el camino hasta la primera terminal sin
    /// consultar relojes del sistema ni afectar al comportamiento.
    startup_started: Instant,
    inventory: Mutex<Option<Inventory>>,
    /// Indica si `inventory` ya contiene la pasada completa (incluye WSL,
    /// Docker y Android). El arranque primero guarda un inventario rápido;
    /// el panel de dependencias puede reutilizar la pasada completa que se
    /// ejecuta en segundo plano en vez de volver a arrancarla al abrirse.
    inventory_full: Mutex<bool>,
    /// Serializa las pasadas completas de entornos. El escaneo diferido del
    /// arranque y el botón de repetir detección podían entrar a WSL/Docker/
    /// ADB a la vez y dejar la segunda llamada esperando indefinidamente.
    environment_refresh_lock: Mutex<()>,
    /// Peticiones de refresco completo recibidas (cada una toma un número).
    environment_refresh_requested: std::sync::atomic::AtomicU64,
    /// Hasta qué petición cubre el último refresco terminado: el que empieza
    /// después de una petición ya la atiende.
    environment_refresh_covered: std::sync::atomic::AtomicU64,
    /// Ya se lanzó la detección completa. Solo hace falta una vez por arranque:
    /// las siguientes las pide el usuario con el botón de refrescar.
    full_detection_started: Mutex<bool>,
    /// Los archivos que el último escaneo visible dejó en el panel.
    ///
    /// Es la lista blanca de lo que se puede ejecutar o abrir: el frontend
    /// manda una ruta, y solo se atiende si salió de un escaneo que hizo el
    /// propio backend. Sin esto, una inyección en el frontend podría pedir que
    /// se lanzara cualquier archivo del disco.
    allowed_items: Mutex<HashMap<String, crate::scripts::ScriptEntry>>,
    /// Lo que el explorador tiene copiado o cortado. Lo recuerda el backend, no
    /// el frontend, para que la ruta de origen sea siempre una que se validó
    /// contra la carpeta abierta.
    clipboard: Mutex<Option<ClipboardItem>>,
    /// Lo que el panel de dependencias enseñó la última vez.
    ///
    /// El frontend manda solo el id de la acción, nunca su comando: lo que se
    /// ejecuta tiene que ser exactamente lo que el backend generó y filtró para
    /// este sistema.
    install_actions: Mutex<Option<Vec<crate::install_actions::InstallAction>>>,
    install_actions_complete: Mutex<bool>,
    /// Los ajustes con los que se escribieron (`packages::commands::action_inputs`).
    install_actions_inputs: Mutex<String>,
    /// El catálogo completo se está preparando desde el arranque. El panel
    /// espera este trabajo en vez de iniciar otra detección concurrente.
    install_prefetch_in_flight: Mutex<bool>,
    /// Los repositorios que el panel de Proyectos ha llegado a enseñar.
    ///
    /// Es la lista blanca de sobre qué se puede consultar o clonar: el frontend
    /// manda un `owner/repo`, y solo se atiende si salió de una consulta que
    /// hizo el propio backend.
    allowed_repositories: Mutex<HashMap<String, crate::github::Repository>>,
    /// La última release que se enseñó. La descarga solo acepta adjuntos de
    /// esta, nunca una URL que llegue del frontend.
    pending_release: Mutex<Option<(String, crate::github::Release)>>,
    /// Releases nuevas de proyectos vigilados, con la release entera: el
    /// aviso solo puede descargar adjuntos de estas, nunca una URL del
    /// frontend (21-12).
    project_release_updates: Mutex<Vec<(String, crate::github::Release, Vec<String>)>>,
    /// Impide que varios comandos que leen el mismo árbol compitan por el
    /// disco. El token permite cancelar el recorrido anterior cuando llega
    /// una petición más reciente (cambiar filtros, profundidad o carpeta).
    script_scan_lock: Mutex<()>,
    script_scan_generation: Arc<AtomicU64>,
}

#[derive(Debug, Clone)]
pub struct ClipboardItem {
    pub path: String,
    /// `true` = cortar (mover), `false` = copiar.
    pub cut: bool,
}

impl AppState {
    pub fn new() -> AppState {
        // El tamaño de la última sesión: la primera pestaña nace ya con él en
        // vez de escribir su banner a 80x24 y tener que reflujarlo al medir.
        let prefs = preferences::current();
        let viewport = Viewport {
            cols: prefs.viewport_cols.clamp(1, 1000) as u16,
            rows: prefs.viewport_rows.clamp(1, 500) as u16,
        };
        AppState {
            tabs: Arc::new(TabManager::new(viewport)),
            startup_started: Instant::now(),
            inventory: Mutex::new(None),
            inventory_full: Mutex::new(false),
            environment_refresh_lock: Mutex::new(()),
            environment_refresh_requested: std::sync::atomic::AtomicU64::new(0),
            environment_refresh_covered: std::sync::atomic::AtomicU64::new(0),
            full_detection_started: Mutex::new(false),
            allowed_items: Mutex::new(HashMap::new()),
            clipboard: Mutex::new(None),
            install_actions: Mutex::new(None),
            install_actions_complete: Mutex::new(false),
            install_actions_inputs: Mutex::new(String::new()),
            install_prefetch_in_flight: Mutex::new(false),
            allowed_repositories: Mutex::new(HashMap::new()),
            pending_release: Mutex::new(None),
            project_release_updates: Mutex::new(Vec::new()),
            script_scan_lock: Mutex::new(()),
            script_scan_generation: Arc::new(AtomicU64::new(0)),
        }
    }

    /// Marca el comienzo de una petición de escaneo. Solo la petición con el
    /// token más nuevo puede seguir recorriendo el disco.
    pub fn begin_script_scan(&self) -> u64 {
        self.script_scan_generation.fetch_add(1, Ordering::Relaxed) + 1
    }

    pub fn script_scan_guard(&self) -> MutexGuard<'_, ()> {
        self.script_scan_lock.lock()
    }

    pub fn script_scan_generation(&self) -> Arc<AtomicU64> {
        Arc::clone(&self.script_scan_generation)
    }

    pub fn script_scan_is_current(&self, request: u64) -> bool {
        self.script_scan_generation.load(Ordering::Relaxed) == request
    }

    /// Añade a la lista blanca sin borrar lo anterior: el panel alterna entre
    /// los anclados y el resultado de una búsqueda, y las dos vistas siguen
    /// siendo válidas.
    ///
    /// Una búsqueda pública puede devolver hasta 100 repositorios: el tope evita
    /// conservar indefinidamente perfiles consultados hace mucho.
    pub fn remember_repositories<'a>(
        &self,
        repositories: impl Iterator<Item = &'a crate::github::Repository>,
    ) {
        let mut allowed = self.allowed_repositories.lock();
        for repository in repositories {
            allowed.insert(repository.full_name.to_lowercase(), repository.clone());
        }
        if allowed.len() > 500 {
            allowed.clear();
        }
    }

    pub fn visible_repository(&self, full_name: &str) -> Option<crate::github::Repository> {
        self.allowed_repositories
            .lock()
            .get(&full_name.to_lowercase())
            .cloned()
    }

    pub fn remember_release(&self, full_name: &str, release: &crate::github::Release) {
        *self.pending_release.lock() = Some((full_name.to_string(), release.clone()));
    }

    pub fn pending_release(&self) -> Option<(String, crate::github::Release)> {
        self.pending_release.lock().clone()
    }

    /// Guarda lo que encontró la comprobación de releases de proyectos.
    pub fn remember_project_release_updates(
        &self,
        updates: Vec<(String, crate::github::Release, Vec<String>)>,
    ) {
        *self.project_release_updates.lock() = updates;
    }

    /// La release nueva de un proyecto vigilado y los adjuntos emparejados.
    pub fn project_release_update(
        &self,
        full_name: &str,
    ) -> Option<(crate::github::Release, Vec<String>)> {
        self.project_release_updates
            .lock()
            .iter()
            .find(|(name, _, _)| name.eq_ignore_ascii_case(full_name))
            .map(|(_, release, assets)| (release.clone(), assets.clone()))
    }

    pub fn remember_install_actions(
        &self,
        actions: &[crate::install_actions::InstallAction],
        complete: bool,
        inputs: &str,
    ) {
        *self.install_actions.lock() = Some(actions.to_vec());
        *self.install_actions_inputs.lock() = inputs.to_string();
        *self.install_actions_complete.lock() = complete;
    }

    pub fn install_actions_inputs(&self) -> String {
        self.install_actions_inputs.lock().clone()
    }

    pub fn install_actions(&self) -> Option<Vec<crate::install_actions::InstallAction>> {
        self.install_actions.lock().clone()
    }

    pub fn install_actions_complete(&self) -> bool {
        *self.install_actions_complete.lock()
    }

    pub fn begin_install_prefetch(&self) -> bool {
        let mut in_flight = self.install_prefetch_in_flight.lock();
        // `install_catalog` puede haber pintado ya la estructura rápida y
        // guardado sus acciones desconocidas. Eso no significa que la
        // precarga completa haya terminado: debe seguir arrancando y sustituir
        // esa instantánea en memoria y en el caché persistente.
        if *in_flight {
            return false;
        }
        *in_flight = true;
        true
    }

    pub fn finish_install_prefetch(&self) {
        *self.install_prefetch_in_flight.lock() = false;
    }

    /// Espera una precarga que ya empezó durante el arranque. No inicia
    /// trabajo nuevo: si el catálogo no estaba en vuelo, devuelve de inmediato.
    pub fn wait_for_install_prefetch(
        &self,
        timeout: std::time::Duration,
    ) -> Option<Vec<crate::install_actions::InstallAction>> {
        if !*self.install_prefetch_in_flight.lock() {
            return self
                .install_actions_complete()
                .then(|| self.install_actions())
                .flatten();
        }
        let deadline = Instant::now() + timeout;
        loop {
            if self.install_actions_complete() {
                if let Some(actions) = self.install_actions() {
                    return Some(actions);
                }
            }
            if Instant::now() >= deadline {
                return None;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }

    /// Espera a que la precarga llegue a ponerse en vuelo y, una vez iniciada,
    /// espera su resultado. Esto evita que la apertura del panel lance una
    /// segunda detección completa en paralelo durante los primeros milisegundos
    /// del arranque, cuando el hilo de inventario aún no ha creado el hilo de
    /// precarga.
    /// Espera solo una precarga que siga en vuelo. «Repetir detección» debe
    /// detectar de nuevo: si la precarga ya terminó, su resultado es lo que
    /// el usuario quiere sustituir (por ejemplo, tras instalar algo).
    pub fn wait_for_running_install_prefetch(
        &self,
        timeout: std::time::Duration,
    ) -> Option<Vec<crate::install_actions::InstallAction>> {
        if !*self.install_prefetch_in_flight.lock() {
            return None;
        }
        self.wait_for_install_prefetch(timeout)
    }

    pub fn wait_for_install_prefetch_start(
        &self,
        timeout: std::time::Duration,
    ) -> Option<Vec<crate::install_actions::InstallAction>> {
        let deadline = Instant::now() + timeout;
        loop {
            if self.install_actions_complete() {
                return self.install_actions();
            }
            if *self.install_prefetch_in_flight.lock() {
                let remaining = deadline.saturating_duration_since(Instant::now());
                return self.wait_for_install_prefetch(remaining);
            }
            if Instant::now() >= deadline {
                return None;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }

    /// Invalida el catálogo que se mostró antes de ejecutar una acción.
    ///
    /// La acción se escribe en una shell visible y puede tardar en terminar.
    /// Mantener la lista anterior después de eso hace que una instalación ya
    /// completada siga mostrando «Instalar» hasta que expire la caché.
    pub fn forget_install_actions(&self) {
        *self.install_actions.lock() = None;
        *self.install_actions_complete.lock() = false;
    }

    /// Registra lo que el panel acaba de enseñar. Reemplaza la lista anterior:
    /// lo que ya no se ve, ya no se puede lanzar.
    pub fn remember_visible_items(&self, items: &[crate::scripts::ScriptEntry]) {
        let mut allowed = self.allowed_items.lock();
        allowed.clear();
        for item in items {
            allowed.insert(item.path.clone(), item.clone());
        }
    }

    /// Añade a la lista blanca sin borrar lo anterior: la Biblioteca y «Aquí»
    /// son dos vistas del mismo panel y el usuario puede alternar entre ellas.
    pub fn allow_visible_items(&self, items: &[crate::scripts::ScriptEntry]) {
        let mut allowed = self.allowed_items.lock();
        for item in items {
            allowed.insert(item.path.clone(), item.clone());
        }
    }

    /// Recupera un archivo de la lista blanca, comprobando además que sigue
    /// existiendo como archivo.
    pub fn visible_item(&self, path: &str) -> Option<crate::scripts::ScriptEntry> {
        // Un tope de longitud antes de tocar el disco: una ruta más larga que
        // el máximo de Windows no puede ser una entrada real del panel.
        if path.is_empty() || path.len() > 32_767 {
            return None;
        }
        let item = self.allowed_items.lock().get(path)?.clone();
        std::path::Path::new(&item.path).is_file().then_some(item)
    }

    pub fn set_clipboard(&self, path: &str, cut: bool) {
        *self.clipboard.lock() = Some(ClipboardItem {
            path: path.to_string(),
            cut,
        });
    }

    pub fn take_clipboard(&self) -> Option<ClipboardItem> {
        self.clipboard.lock().clone()
    }

    pub fn clear_clipboard(&self) {
        *self.clipboard.lock() = None;
    }

    /// El inventario de entornos. La primera vez detecta solo las shells
    /// nativas: la ventana inicial no espera a que arranquen distros WSL en
    /// frío ni el daemon de Docker.
    pub fn inventory(&self) -> Inventory {
        let mut cache = self.inventory.lock();
        if cache.is_none() {
            *cache = Some(environments::detect_environments(true));
            *self.inventory_full.lock() = false;
        }
        cache.clone().unwrap_or_default()
    }

    /// Devuelve la detección completa ya confirmada, si el hilo de arranque
    /// terminó antes de que el usuario abriera el panel de dependencias.
    pub fn full_inventory(&self) -> Option<Inventory> {
        if !*self.inventory_full.lock() {
            return None;
        }
        self.inventory.lock().clone()
    }

    /// Si la detección completa del arranque ya está en vuelo, espera un
    /// margen corto para reutilizarla. Esto evita que abrir Dependencias justo
    /// después de la primera terminal lance una segunda tanda concurrente de
    /// WSL/Docker/ADB y multiplique el tiempo del panel.
    pub fn wait_for_full_inventory(&self, timeout: std::time::Duration) -> Option<Inventory> {
        if !*self.full_detection_started.lock() {
            return None;
        }
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(inventory) = self.full_inventory() {
                return Some(inventory);
            }
            if Instant::now() >= deadline {
                return None;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }

    /// Los que se pueden abrir: todos menos los ocultos en Ajustes. La interfaz
    /// recibe la lista entera, porque ahí se vuelven a activar.
    pub fn environments(&self) -> Vec<Environment> {
        let hidden = preferences::current().hidden_environment_ids;
        let hidden: std::collections::HashSet<&str> =
            hidden.split(',').filter(|id| !id.is_empty()).collect();
        self.inventory()
            .envs
            .into_iter()
            .filter(|env| !hidden.contains(env.id.as_str()))
            .collect()
    }

    /// Vuelve a detectar los entornos desde cero, esta vez con todo: WSL,
    /// Docker, ADB e intérpretes de lenguajes.
    ///
    /// Peticiones simultáneas se unen: quien espera al cerrojo y encuentra
    /// que ya terminó un refresco que empezó después de su petición usa ese
    /// resultado. Antes cada una repetía la detección entera en serie; con
    /// siete distros WSL eso eran varios minutos de VM al máximo y el E2E de
    /// «acciones concurrentes» se agotaba.
    pub fn refresh_environments(&self) -> Inventory {
        coalesced_refresh(
            &self.environment_refresh_requested,
            &self.environment_refresh_covered,
            &self.environment_refresh_lock,
            || self.inventory.lock().clone(),
            || {
                crate::path_env::clear_which_cache();
                let detected = environments::detect_environments(false);
                *self.inventory.lock() = Some(detected.clone());
                *self.inventory_full.lock() = true;
                detected
            },
        )
    }

    /// Primera tanda del inventario de arranque: todo, sin entrar en WSL.
    /// Conserva las distros que ya hubiera en el inventario o, en el arranque
    /// en frío, las que se recuerdan de la sesión anterior y siguen
    /// instaladas. No marca el inventario como completo.
    fn publish_without_wsl(&self) -> Inventory {
        let _refresh_guard = self.environment_refresh_lock.lock();
        crate::path_env::clear_which_cache();
        let mut detected = environments::detect_environments_without_wsl();
        let mut wsl: Vec<Environment> = self
            .inventory
            .lock()
            .iter()
            .flat_map(|previous| &previous.envs)
            .filter(|env| env.transport == environments::Transport::Wsl)
            .cloned()
            .collect();
        if wsl.is_empty() {
            wsl = environments::remembered_wsl_environments();
        }
        detected.envs.extend(wsl);
        *self.inventory.lock() = Some(detected.clone());
        detected
    }

    /// Lanza la detección completa en segundo plano y avisa al frontend cuando
    /// termina. La lista de entornos puede crecer sola después del arranque
    /// (p. ej. cuando Docker termina de arrancar y aparecen sus imágenes).
    pub fn start_full_detection(self: &Arc<Self>, app: &AppHandle) {
        {
            let mut started = self.full_detection_started.lock();
            if *started {
                return;
            }
            *started = true;
        }
        let defer = startup_detection_defer();
        log_info!(
            "Primera terminal preparada; se programa el inventario completo",
            serde_json::json!({
                "afterStateMs": self.startup_started.elapsed().as_millis(),
                "deferredMs": defer,
            })
        );
        let state = Arc::clone(self);
        let app = app.clone();
        let spawn = std::thread::Builder::new()
            .name("env-detect".into())
            .spawn(move || {
                // Dar un pequeño margen al WebView para montar el xterm y a
                // la primera shell para mostrar su prompt. Las sondas de WSL,
                // Docker y ADB pueden consumir CPU/IO durante varios segundos
                // y no deben competir con abrir una segunda pestaña.
                std::thread::sleep(std::time::Duration::from_millis(defer));
                let started = Instant::now();
                maybe_start_docker_on_windows();
                // Primero todo menos WSL (segundos) y después la pasada con
                // WSL, que con varias distros en frío tarda cerca de un minuto:
                // el selector no se queda sin lenguajes ni IA mientras tanto.
                if crate::platform::host().is_windows() {
                    let partial = state.publish_without_wsl();
                    log_info!(
                        "Inventario sin WSL publicado; WSL sigue en segundo plano",
                        serde_json::json!({
                            "envs": partial.envs.len(),
                            "durationMs": started.elapsed().as_millis(),
                        })
                    );
                    let _ = app.emit("envs-updated", partial);
                }
                let inventory = state.refresh_environments();
                log_info!(
                    "Inventario de entornos completo",
                    serde_json::json!({
                        "envs": inventory.envs.len(),
                        "dockerReady": inventory.docker_daemon_ready,
                        "androidDevices": inventory.android_device_count,
                        "durationMs": started.elapsed().as_millis(),
                    })
                );
                // Publica los entornos en cuanto están confirmados. La
                // precarga del catálogo se ejecuta en otro hilo para que no
                // retrase la interfaz ni el primer uso del panel.
                let _ = app.emit("envs-updated", inventory.clone());
                if crate::preferences::current().low_power_mode {
                    log_info!(
                        "Modo de bajo consumo: la precarga de Dependencias espera a que se abra el panel",
                        serde_json::json!({})
                    );
                } else if state.begin_install_prefetch() {
                    let prefetch_state = Arc::clone(&state);
                    let prefetch_inventory = inventory;
                    let _ = std::thread::Builder::new()
                        .name("install-prefetch".into())
                        .spawn(move || {
                            crate::packages::commands::prefetch_install_catalog(
                                &prefetch_state,
                                prefetch_inventory,
                            );
                        });
                }
                // Sin otro intento, el selector se quedaba sin distros hasta
                // pulsar «Actualizar» si `wsl.exe` no contestó al arrancar.
                retry_while_wsl_unanswered(
                    crate::wsl_env::listing_unanswered,
                    std::thread::sleep,
                    || {
                        let inventory = state.refresh_environments();
                        log_info!(
                            "Inventario repetido porque WSL no contestó",
                            serde_json::json!({
                                "envs": inventory.envs.len(),
                                "wslAnswered": !crate::wsl_env::listing_unanswered(),
                            })
                        );
                        let _ = app.emit("envs-updated", inventory);
                    },
                );
            });
        let _ = spawn;
    }

    pub fn environment_by_id(&self, env_id: &str) -> Option<Environment> {
        self.environments().into_iter().find(|env| env.id == env_id)
    }

    /// Abre la primera pestaña de las que se recuperan y deja las demás a la
    /// interfaz. Si el entorno de ninguna se conoce todavía (las IA y Docker se
    /// detectan después), abre la de fábrica en su sitio y en su carpeta.
    pub fn restore_first_tab(
        &self,
        app: &AppHandle,
        saved: crate::terminal::saved_tabs::SavedTabs,
    ) -> bool {
        use crate::terminal::saved_tabs::{begin, first_known, Restoring};
        // Las distribuciones que se recuerdan de la última vez y siguen ahí.
        let wsl = environments::remembered_wsl_environments();
        let environment = |id: Option<&str>| match id {
            None => self.default_environment(),
            Some(id) => self
                .environment_by_id(id)
                .or_else(|| wsl.iter().find(|env| env.id == id).cloned()),
        };
        let known = first_known(&saved, |tab| environment(tab.env_id.as_deref()).is_some());
        let opened = known.unwrap_or(saved.active);
        let Some(tab) = saved.tabs.get(opened) else {
            return false;
        };
        let Some(env) = known
            .and_then(|_| environment(tab.env_id.as_deref()))
            .or_else(|| self.default_environment())
        else {
            return false;
        };
        let panes = if saved.panes.contains(&opened) {
            saved.panes.len()
        } else {
            1
        };
        let cwd = tab.cwd.as_deref().map(std::path::Path::new);
        let first = self.tabs.create_tab_with_panes(app, &env, cwd, panes);
        begin(Restoring {
            opened_id: first.id,
            opened,
            stand_in: known.is_none(),
            saved,
        });
        true
    }

    /// El entorno con el que nace una pestaña sin elección explícita: el
    /// preferido por el usuario si sigue existiendo, si no el de la plataforma.
    pub fn default_environment(&self) -> Option<Environment> {
        let envs = self.environments();
        let preferred = preferences::current().default_environment_id;
        if !preferred.is_empty() {
            if let Some(found) = envs.iter().find(|env| env.id == preferred && env.available) {
                return Some(found.clone());
            }
        }
        let default_id = environments::default_env_id(&envs)?;
        envs.into_iter().find(|env| env.id == default_id)
    }
}

const FULL_DETECTION_DEFER: u64 = 750;

/// El margen antes del inventario completo. Solo en E2E puede alargarse
/// (`LTERMINAL_E2E_DETECTION_DELAY_MS`, hasta un minuto) para probar lo que
/// pasa antes de que lleguen las IA: en la build 99 el aviso del consejero
/// dependía de si la orden fallaba antes o después de ese momento.
fn full_detection_defer(testing: bool, value: Option<&str>) -> u64 {
    if !testing {
        return FULL_DETECTION_DEFER;
    }
    value
        .and_then(|value| value.trim().parse::<u64>().ok())
        .map_or(FULL_DETECTION_DEFER, |ms| {
            ms.clamp(FULL_DETECTION_DEFER, 60_000)
        })
}

fn startup_detection_defer() -> u64 {
    full_detection_defer(
        std::env::var("LTERMINAL_E2E_TESTING").as_deref() == Ok("1"),
        std::env::var("LTERMINAL_E2E_DETECTION_DELAY_MS")
            .ok()
            .as_deref(),
    )
}

/// Pausas antes de volver a pedir las distros a un WSL que no contestó en el
/// inventario de arranque. En una build, `wsl.exe` pasó ~22 s sin contestar
/// justo al abrir la app; entre pausas e intentos se cubren unos 4 minutos.
const WSL_LISTING_RETRY_DELAYS: [std::time::Duration; 4] = [
    std::time::Duration::from_secs(10),
    std::time::Duration::from_secs(20),
    std::time::Duration::from_secs(40),
    std::time::Duration::from_secs(80),
];

/// Repite `refresh` tras cada pausa mientras WSL siga sin contestar.
fn retry_while_wsl_unanswered(
    unanswered: impl Fn() -> bool,
    mut sleep: impl FnMut(std::time::Duration),
    mut refresh: impl FnMut(),
) -> usize {
    let mut attempts = 0;
    for delay in WSL_LISTING_RETRY_DELAYS {
        if !unanswered() {
            break;
        }
        sleep(delay);
        refresh();
        attempts += 1;
    }
    attempts
}

/// La preferencia de arranque automático solo puede actuar de forma segura en
/// Windows: allí Docker Desktop es una aplicación de usuario que se puede
/// lanzar sin pedir privilegios. En Linux Docker es un daemon del sistema y
/// `systemctl` requiere autorización explícita del usuario; nunca se intenta
/// ejecutar Docker Desktop ni elevar privilegios desde el arranque.
fn maybe_start_docker_on_windows() {
    let preferences = preferences::current();
    if !preferences.auto_start_docker
        || !crate::platform::host().is_windows()
        || !crate::path_env::is_tool_installed("docker")
    {
        return;
    }

    if crate::docker_env::is_daemon_ready(crate::docker_env::DEFAULT_TIMEOUT) {
        return;
    }

    let start = Instant::now();
    log_info!(
        "Docker no responde; se intentará iniciar Docker Desktop en Windows",
        serde_json::json!({ "platform": "windows" })
    );
    match crate::docker_env::start_docker_daemon() {
        crate::docker_env::StartResult::Started { via } => {
            let ready = crate::docker_env::wait_for_daemon(
                std::time::Duration::from_secs(60),
                std::time::Duration::from_millis(750),
            );
            log_info!(
                "Arranque de Docker Desktop finalizado",
                serde_json::json!({
                    "via": via,
                    "ready": ready,
                    "durationMs": start.elapsed().as_millis(),
                })
            );
        }
        crate::docker_env::StartResult::NotStarted { reason } => {
            log_warn!(
                "No se pudo iniciar Docker Desktop automáticamente",
                serde_json::json!({
                    "reason": reason,
                    "durationMs": start.elapsed().as_millis(),
                })
            );
        }
    }
}

impl Default for AppState {
    fn default() -> Self {
        AppState::new()
    }
}

/// Une peticiones simultáneas de una operación cara. Cada llamada toma un
/// número; con el cerrojo ya en la mano, si un resultado terminado empezó
/// después de su petición (`covered >= ticket`) se reutiliza (`cached`); si
/// no, se calcula (`fresh`) y queda cubierto todo lo pedido hasta empezar.
fn coalesced_refresh<T>(
    requested: &std::sync::atomic::AtomicU64,
    covered: &std::sync::atomic::AtomicU64,
    lock: &Mutex<()>,
    cached: impl FnOnce() -> Option<T>,
    fresh: impl FnOnce() -> T,
) -> T {
    use std::sync::atomic::Ordering;
    let ticket = requested.fetch_add(1, Ordering::SeqCst) + 1;
    let _guard = lock.lock();
    if covered.load(Ordering::SeqCst) >= ticket {
        if let Some(value) = cached() {
            return value;
        }
    }
    let covers = requested.load(Ordering::SeqCst);
    let value = fresh();
    covered.fetch_max(covers, Ordering::SeqCst);
    value
}

#[cfg(test)]
mod tests {
    use super::AppState;
    use std::time::Duration;

    #[test]
    fn el_retraso_del_inventario_solo_se_alarga_en_e2e() {
        use super::{full_detection_defer, FULL_DETECTION_DEFER};
        // Fuera de las pruebas la variable no cambia nada.
        assert_eq!(
            full_detection_defer(false, Some("20000")),
            FULL_DETECTION_DEFER
        );
        assert_eq!(full_detection_defer(true, None), FULL_DETECTION_DEFER);
        assert_eq!(full_detection_defer(true, Some("20000")), 20_000);
        // Ni más corto que el de fábrica, ni más de un minuto, ni basura.
        assert_eq!(full_detection_defer(true, Some("10")), FULL_DETECTION_DEFER);
        assert_eq!(full_detection_defer(true, Some("999999")), 60_000);
        assert_eq!(
            full_detection_defer(true, Some("mucho")),
            FULL_DETECTION_DEFER
        );
    }

    #[test]
    fn un_wsl_que_no_contesto_se_vuelve_a_preguntar_hasta_que_contesta() {
        use std::cell::Cell;
        let silent_answers = Cell::new(2);
        let refreshes = Cell::new(0);
        let mut slept = Vec::new();
        let attempts = super::retry_while_wsl_unanswered(
            || silent_answers.get() > 0,
            |delay| slept.push(delay),
            || {
                refreshes.set(refreshes.get() + 1);
                silent_answers.set(silent_answers.get() - 1);
            },
        );
        assert_eq!(attempts, 2);
        assert_eq!(refreshes.get(), 2);
        assert_eq!(slept, super::WSL_LISTING_RETRY_DELAYS[..2]);

        let always = super::retry_while_wsl_unanswered(|| true, |_| {}, || {});
        assert_eq!(
            always,
            super::WSL_LISTING_RETRY_DELAYS.len(),
            "los intentos tienen tope"
        );
        let never = super::retry_while_wsl_unanswered(
            || false,
            |_| panic!("no espera"),
            || panic!("no repite"),
        );
        assert_eq!(never, 0, "si WSL contestó no se repite nada");
    }

    #[test]
    fn refrescos_simultaneos_se_unen_en_como_mucho_dos_detecciones() {
        use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
        let requested = AtomicU64::new(0);
        let covered = AtomicU64::new(0);
        let lock = parking_lot::Mutex::new(());
        let result = parking_lot::Mutex::new(None::<usize>);
        let runs = AtomicUsize::new(0);
        let refresh = || {
            super::coalesced_refresh(
                &requested,
                &covered,
                &lock,
                || *result.lock(),
                || {
                    let run = runs.fetch_add(1, Ordering::SeqCst) + 1;
                    std::thread::sleep(Duration::from_millis(150));
                    *result.lock() = Some(run);
                    run
                },
            )
        };
        let seen: Vec<usize> = std::thread::scope(|scope| {
            let first = scope.spawn(refresh);
            std::thread::sleep(Duration::from_millis(30));
            let rest: Vec<_> = (0..3).map(|_| scope.spawn(refresh)).collect();
            std::iter::once(first)
                .chain(rest)
                .map(|handle| handle.join().unwrap())
                .collect()
        });
        // Cuatro clics: la que estaba en marcha y una sola más para las tres
        // que llegaron durante ella (antes eran cuatro detecciones en serie).
        assert_eq!(runs.load(Ordering::SeqCst), 2);
        assert_eq!(seen[0], 1);
        assert!(seen[1..].iter().all(|run| *run == 2));
        // Una petición nueva, después, vuelve a detectar.
        assert_eq!(refresh(), 3);
    }

    #[test]
    fn la_precarga_del_catalogo_se_deduplica_y_se_puede_esperar() {
        let state = AppState::new();
        assert!(state
            .wait_for_install_prefetch(Duration::from_millis(1))
            .is_none());
        assert!(state.begin_install_prefetch());
        assert!(!state.begin_install_prefetch());
        state.finish_install_prefetch();
        assert!(state
            .wait_for_install_prefetch(Duration::from_millis(1))
            .is_none());
    }

    #[test]
    fn repetir_deteccion_no_reutiliza_una_precarga_terminada() {
        let state = AppState::new();
        assert!(state.begin_install_prefetch());
        state.remember_install_actions(&[], true, "");
        state.finish_install_prefetch();
        // La espera general sigue devolviendo la lista recordada…
        assert!(state
            .wait_for_install_prefetch(Duration::from_millis(1))
            .is_some());
        // …pero «Repetir detección» solo se une a una precarga en vuelo.
        assert!(state
            .wait_for_running_install_prefetch(Duration::from_millis(1))
            .is_none());
        assert!(state.begin_install_prefetch());
        assert!(state
            .wait_for_running_install_prefetch(Duration::from_millis(1))
            .is_some());
    }
}
