//! Lo que conecta el instalador modular con la app (diseño del 23-10, punto 7).
//!
//! - **Primer arranque** ([`pending`]): la página de componentes del instalador
//!   deja `first-run.json` junto al ejecutable (`hooks.nsh`) con lo elegido:
//!   WTerminal en el PATH, el menú del Explorador con el protocolo
//!   `wterminal://`, la terminal predeterminada, los ajustes de partida y los
//!   programas que instalar. Cada usuario lo aplica una vez, en su primer
//!   arranque; lo aplicado se apunta en sus datos (la carpeta del programa es
//!   de solo lectura para él). Sin el archivo (instalación silenciosa o copia sin
//!   instalar) lo pregunta la guía del primer arranque ([`choices`]) y hasta que
//!   se contesta no se apunta nada en Windows ([`decided`]).
//!   Desinstalar borra el archivo (`hooks.nsh`) y lo apuntado
//!   ([`forget_applied`]).
//! - **Desinstalar** ([`uninstall_report`]): el desinstalador pregunta cuánto
//!   ocupan los datos de la app y cada apartado de la carpeta propia, si esta
//!   es de WTerminal (la de fábrica o una con su marca y nada más) y qué
//!   programas hay en ella, para ofrecer quitar cada cosa con su tamaño. Nunca
//!   la raíz entera: solo las subcarpetas de lo que se recupera solo o desde
//!   WTerminal ([`store_plan`]).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::toolchain_store::{Category, STORE_MARKER};

/// Argumento con el que el desinstalador pide el informe (`installer.nsi`).
pub const UNINSTALL_REPORT_ARG: &str = "--wterminal-uninstall-report";

/// Con el id de una acción de desinstalar detrás: la hace y sale (`hooks.nsh`).
pub const UNINSTALL_PROGRAM_ARG: &str = "--wterminal-uninstall-program";

/// Nombre del archivo que deja la página de componentes.
pub const FIRST_RUN_FILE: &str = "first-run.json";

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct FirstRun {
    pub version: u32,
    pub path: bool,
    pub explorer: bool,
    /// WTerminal como terminal predeterminada de Windows (15-12): encendida de
    /// fábrica, como la casilla del instalador.
    #[serde(default = "on", rename = "defaultTerminal")]
    pub default_terminal: bool,
    /// Lo elegido en «Ajustes»: casillas y desplegables.
    #[serde(default)]
    pub settings: BTreeMap<String, serde_json::Value>,
    /// Las acciones «Instalar» de los programas marcados.
    #[serde(default)]
    pub install: Vec<String>,
}

fn on() -> bool {
    true
}

/// Si la página de componentes del instalador ya decidió lo de esta copia.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn has_installer_choice() -> bool {
    std::env::current_exe().is_ok_and(|exe| exe.with_file_name(FIRST_RUN_FILE).is_file())
}

/// Ya se dijo qué hacer con Windows: en el instalador o en la guía del primer
/// arranque. Hasta entonces no se toca el PATH, los menús, la terminal
/// predeterminada ni la configuración de otros programas.
pub fn decided() -> bool {
    !cfg!(windows) || has_installer_choice() || applied_marker().is_file()
}

/// Lo que ofrece marcado la guía de una copia sin instalar.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowsChoices {
    /// Sin marcar si la copia está en Descargas, el Escritorio…: lo que cayera
    /// en esa carpeta taparía a los programas de verdad.
    path: bool,
    /// Este Windows deja elegir la terminal predeterminada.
    default_terminal: bool,
}

/// `None` si ya está dicho.
pub fn choices() -> Option<WindowsChoices> {
    #[cfg(windows)]
    if !decided() {
        return Some(WindowsChoices {
            path: !super::path_integration::in_shared_folder(),
            default_terminal: super::default_terminal::supported(),
        });
    }
    None
}

/// Lo que se marcó en la guía del primer arranque.
#[tauri::command(async)]
pub fn windows_choices_apply(
    path: bool,
    explorer: bool,
    default_terminal: bool,
) -> Result<(), String> {
    let choice = FirstRun {
        version: 1,
        path,
        explorer,
        default_terminal,
        settings: BTreeMap::new(),
        install: Vec::new(),
    };
    if super::windows_integration::automated() {
        log_info!(
            "Guía del primer arranque: elegido, sin aplicar por ser una prueba",
            serde_json::json!({ "path": path, "explorer": explorer, "defaultTerminal": default_terminal })
        );
        return Ok(());
    }
    let pending = Pending {
        plan: plan(&choice, true),
        choice,
        fingerprint: "guia".into(),
    };
    pending.apply_path();
    pending.apply_integration();
    super::windows_integration::ensure_default_enabled()?;
    super::path_integration::sync_tool_bins()?;
    std::thread::spawn(crate::config::programs::apply_recommended);
    Ok(())
}

pub fn parse_first_run(text: &str) -> Option<FirstRun> {
    let parsed: FirstRun = serde_json::from_str(text.trim_start_matches('\u{feff}').trim()).ok()?;
    (parsed.version == 1).then_some(parsed)
}

/// Qué hay que cambiar de lo elegido: `Some(valor)` se aplica y `None` se deja
/// como está.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FirstRunPlan {
    pub path: Option<bool>,
    pub explorer: Option<bool>,
    pub default_terminal: Option<bool>,
}

/// La primera vez (`reapply = false`) basta con lo que no es de fábrica:
/// quitar del PATH o los menús del Explorador (los dos se activan solos si no
/// se dice lo contrario; los menús, desde el 04-12). Si ya se había
/// aplicado otro `first-run.json` (reinstalación con otras casillas), se
/// aplica en los dos sentidos: marcar el PATH tiene que volver a añadirlo
/// aunque la vez anterior se guardara «desactivado», y desmarcar el Explorador
/// tiene que quitar los menús.
pub fn plan(choice: &FirstRun, reapply: bool) -> FirstRunPlan {
    if reapply {
        FirstRunPlan {
            path: Some(choice.path),
            explorer: Some(choice.explorer),
            default_terminal: Some(choice.default_terminal),
        }
    } else {
        FirstRunPlan {
            path: (!choice.path).then_some(false),
            explorer: (!choice.explorer).then_some(false),
            // Con lo elegido en el instalador, lo de fábrica no la enciende.
            default_terminal: Some(choice.default_terminal),
        }
    }
}

/// De lo elegido en «Ajustes», lo que se guarda: solo lo que no quedó como de
/// fábrica. Un ajuste sin tocar no pisa lo que el usuario ya hubiera cambiado
/// en una instalación anterior. Un tema se guarda con sus colores.
fn settings_patch(
    chosen: &BTreeMap<String, serde_json::Value>,
    factory: &serde_json::Value,
) -> serde_json::Map<String, serde_json::Value> {
    let mut patch: serde_json::Map<String, serde_json::Value> = chosen
        .iter()
        .filter(|(key, value)| {
            factory.get(key.as_str()).is_some_and(|default| {
                default != *value
                    && ((default.is_boolean() && value.is_boolean())
                        || (default.is_string() && value.is_string()))
            })
        })
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    if let Some(theme) = patch.get("themeId").and_then(serde_json::Value::as_str) {
        let recolor_all = chosen
            .get("themeRecolorAll")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or_default();
        patch.extend(crate::preferences::theme_patch(theme, recolor_all));
    }
    patch
}

fn applied_marker() -> PathBuf {
    crate::paths::user_data_dir().join("first-run-applied.txt")
}

/// Desinstalar olvida lo aplicado (`platform::uninstall_cleanup`): la limpieza
/// quita el PATH y los menús, y una reinstalación con las mismas casillas
/// escribe un `first-run.json` idéntico, que con la marca vieja ya no se
/// aplicaba.
pub fn forget_applied() -> std::io::Result<()> {
    match std::fs::remove_file(applied_marker()) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

/// Huella del archivo: si se reinstala con otras elecciones, se aplican otra
/// vez.
fn fingerprint(text: &str) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in text.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

/// Lo elegido en el instalador que este usuario todavía no tiene aplicado.
pub struct Pending {
    choice: FirstRun,
    plan: FirstRunPlan,
    fingerprint: String,
}

/// Lee `first-run.json`. Nada si no está o si ya se aplicó.
pub fn pending() -> Option<Pending> {
    if cfg!(test) {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    let text = std::fs::read_to_string(exe.parent()?.join(FIRST_RUN_FILE)).ok()?;
    let applied = std::fs::read_to_string(applied_marker()).ok();
    unapplied(&text, applied.as_deref()).unwrap_or_else(|error| {
        log_warn!(error, serde_json::json!({}));
        None
    })
}

/// Lo que falta por aplicar de `text` a quien ya aplicó `applied`.
fn unapplied(text: &str, applied: Option<&str>) -> Result<Option<Pending>, &'static str> {
    let fingerprint = fingerprint(text);
    if applied.map(str::trim) == Some(fingerprint.as_str()) {
        return Ok(None);
    }
    let choice =
        parse_first_run(text).ok_or("first-run.json no se entiende; se deja lo de fábrica")?;
    Ok(Some(Pending {
        plan: plan(&choice, applied.is_some()),
        choice,
        fingerprint,
    }))
}

fn apply_choice<T>(what: &str, wanted: Option<bool>, set: impl Fn(bool) -> Result<T, String>) {
    let Some(enabled) = wanted else { return };
    if let Err(error) = set(enabled) {
        log_warn!(
            "No se pudo aplicar lo elegido en el primer arranque",
            serde_json::json!({ "what": what, "enabled": enabled, "error": error })
        );
    }
}

impl Pending {
    /// Los ajustes, antes de que nadie los lea, y los programas, que la ventana
    /// instala uno a uno y a la vista (`commands::profile_pending`).
    pub fn apply_settings(&self) {
        let factory = serde_json::to_value(crate::preferences::Preferences::default())
            .unwrap_or(serde_json::Value::Null);
        let patch = settings_patch(&self.choice.settings, &factory);
        if !patch.is_empty() && crate::settings::save_settings(&patch).is_none() {
            log_warn!(
                "No se pudieron guardar los ajustes elegidos en el instalador",
                serde_json::json!({ "settings": patch })
            );
        }
        crate::commands::save_pending_programs("", self.choice.install.clone());
    }

    /// El PATH, antes de la primera pestaña (y de lo de fábrica, para que «sin
    /// PATH» se respete).
    pub fn apply_path(&self) {
        apply_choice("PATH", self.plan.path, super::path_integration::set_enabled);
    }

    /// Los menús y la terminal predeterminada. Queda apuntado como aplicado.
    pub fn apply_integration(self) {
        let Pending {
            choice,
            plan,
            fingerprint,
        } = self;
        apply_choice(
            "Explorador",
            plan.explorer,
            super::windows_integration::set_enabled,
        );
        apply_choice(
            "terminal predeterminada",
            plan.default_terminal,
            super::default_terminal::set_enabled,
        );
        let marker = applied_marker();
        if let Some(parent) = marker.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(&marker, fingerprint);
        log_info!(
            "Primer arranque: lo elegido, aplicado",
            serde_json::json!({
                "path": choice.path,
                "explorer": choice.explorer,
                "defaultTerminal": choice.default_terminal,
                "settings": choice.settings,
                "install": choice.install,
            })
        );
    }
}

// ---- Informe para el desinstalador ----

/// La subcarpeta de cada categoría dentro de la raíz: la de `Category::dir`
/// en `toolchain_store` (la prueba lo comprueba). El desinstalador solo borra
/// estas, una a una y con los mismos nombres fijos en `hooks.nsh`
/// (`WT_STORE_DIRS`), nunca la raíz entera: lo demás se queda.
pub const STORE_SUBDIRS: [(Category, &str); 10] = [
    (Category::Caches, "cache"),
    (Category::Downloads, "descargas"),
    (Category::AiModels, "ia"),
    (Category::Tools, "herramientas"),
    (Category::ReplHistory, "historial"),
    (Category::Toolchains, "toolchains"),
    (Category::Programs, "programas"),
    (Category::Projects, "proyectos"),
    (Category::Config, "configuracion"),
    (Category::Plugins, "plugins"),
];

/// La carpeta propia de fábrica dentro de `%LOCALAPPDATA%\WTerminal`
/// (`toolchain_store::default_root`). «Borrar los datos» nunca la toca
/// (`hooks.nsh`), aunque la carpeta propia esté ahora en otro sitio: puede
/// seguir guardando toolchains, programas o proyectos.
const DEFAULT_STORE_DIR: &str = "entornos";

/// Cuántos nombres de lo que se queda caben en la casilla.
const KEPT_NAMES: usize = 6;

/// Se conserva siempre que tenga algo: lo que la app marca como «No la borres»
/// (toolchains, programas de WinGet y proyectos de GitHub) y la configuración
/// de los REPL (perfiles de IPython y Jupyter), que no se recupera sola.
fn always_kept(category: Category) -> bool {
    matches!(
        category,
        Category::Toolchains | Category::Programs | Category::Projects | Category::Config
    )
}

/// Lo traído con «Traer lo ya instalado» ya no tiene otra copia: su categoría
/// se conserva si tiene algo (modelos de Ollama, herramientas de `npm -g` o
/// `cargo install`, historial…). Las cachés (Cachés y Plugins) no: se vuelven
/// a generar solas.
fn adoption_keeps(category: Category) -> bool {
    !matches!(category, Category::Caches | Category::Plugins)
}

/// La ruta real, sin `..`, enlaces ni el prefijo `\\?\` de `canonicalize`; la
/// de partida si no existe.
fn real_path(path: &Path) -> PathBuf {
    let Ok(real) = std::fs::canonicalize(path) else {
        return path.to_path_buf();
    };
    let text = real.to_string_lossy().into_owned();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = text.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        real
    }
}

/// La ruta para comparar: real, sin separador final y, en Windows, sin
/// distinguir mayúsculas.
fn comparable(path: &Path) -> String {
    let text = real_path(path).to_string_lossy().into_owned();
    if cfg!(windows) {
        let text = text.replace('/', "\\");
        text.trim_end_matches('\\').to_lowercase()
    } else {
        text.trim_end_matches('/').to_string()
    }
}

/// `path` es `dir` o está dentro de ella.
fn within(path: &Path, dir: &Path) -> bool {
    let (path, dir) = (comparable(path), comparable(dir));
    path == dir || path.starts_with(&format!("{dir}{}", std::path::MAIN_SEPARATOR))
}

fn same_name(left: &str, right: &str) -> bool {
    if cfg!(windows) {
        left.to_lowercase() == right.to_lowercase()
    } else {
        left == right
    }
}

/// Hay algo que perder: un archivo o un enlace en algún sitio. Las carpetas
/// vacías que WTerminal crea de antemano (`refresh_environment`) no cuentan, y
/// lo que no se puede leer cuenta como algo.
fn holds_data(dir: &Path) -> bool {
    let mut pending = vec![dir.to_path_buf()];
    while let Some(dir) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            return true;
        };
        for entry in entries {
            let Ok(path) = entry.map(|entry| entry.path()) else {
                return true;
            };
            match path.symlink_metadata() {
                Ok(meta) if meta.is_dir() && !meta.file_type().is_symlink() => pending.push(path),
                _ => return true,
            }
        }
    }
    false
}

/// Una carpeta de la página del desinstalador, con lo que ocupa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Measured {
    pub bytes: u64,
    /// La medida se cortó en [`MEASURE_BUDGET`]: `bytes` es lo contado hasta
    /// entonces, un mínimo.
    pub partial: bool,
}

/// Lo que el desinstalador puede hacer con lo que hay en la raíz.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct StorePlan {
    /// Subcarpetas de [`STORE_SUBDIRS`] que se pueden borrar enteras: cada una
    /// es una casilla.
    pub delete: Vec<&'static str>,
    /// Las que no tienen nada: no salen en la página y se van con lo demás.
    pub empty: Vec<&'static str>,
    /// Subcarpetas de [`STORE_SUBDIRS`] que se quedan porque tienen algo que
    /// conservar (o porque no son una carpeta de verdad: un archivo o un
    /// enlace con ese nombre no lo creó WTerminal).
    pub kept: Vec<&'static str>,
    /// Lo que hay en la raíz y no es de WTerminal: nunca se toca.
    pub foreign: Vec<String>,
}

/// Decide qué subcarpetas se pueden borrar. `adopted`: categorías con algo traído
/// con «Traer lo ya instalado». `protected`: carpetas que no se pueden llevar
/// por delante aunque caigan dentro de una subcarpeta que se borra (la de cada
/// categoría que se conserva, que puede ser otra, y la de Proyectos de
/// Ajustes). Las carpetas propias de cada categoría fuera de la raíz
/// (`toolchainStoreCategoryDirs`) nunca se borran: las eligió el usuario, no
/// llevan marca y pueden ser una carpeta de siempre (`~\.cache`).
pub fn store_plan(root: &Path, adopted: &[Category], protected: &[PathBuf]) -> StorePlan {
    let mut plan = StorePlan::default();
    for (category, name) in STORE_SUBDIRS {
        let dir = root.join(name);
        let Ok(meta) = dir.symlink_metadata() else {
            continue;
        };
        if !meta.is_dir() || meta.file_type().is_symlink() {
            plan.kept.push(name);
            continue;
        }
        let guarded = always_kept(category)
            || (adopted.contains(&category) && adoption_keeps(category))
            || protected.iter().any(|path| within(path, &dir));
        if !holds_data(&dir) {
            plan.empty.push(name);
        } else if guarded {
            plan.kept.push(name);
        } else {
            plan.delete.push(name);
        }
    }
    plan.foreign = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| !known_entry(name))
        .collect();
    plan.foreign.sort();
    plan
}

/// Lo más que se mide cada parte (la carpeta propia y los programas) antes de
/// enseñar la página. Sin tope, una carpeta propia de 185 GB (imágenes de
/// Docker, discos de WSL, modelos) tardaba 7 min en frío sin que se viera nada;
/// pasado el tope la casilla dice «≥ lo contado» ([`Measured::partial`]).
const MEASURE_BUDGET: Duration = Duration::from_secs(10);

fn measured(path: &Path, deadline: Instant) -> Measured {
    let (bytes, complete) = directory_size_until(path, deadline);
    Measured {
        bytes,
        partial: !complete,
    }
}

/// «Cachés (3.0 GB)», «Cachés (≥ 3.0 GB)» o, si no dio tiempo a contar nada,
/// «Cachés». Sin palabras, para que valga en cualquier idioma del instalador.
fn item_label(name: &str, size: &Measured) -> String {
    match (size.partial, size.bytes) {
        (true, 0) => name.to_string(),
        (true, bytes) => format!("{name} (≥ {})", size_label(bytes)),
        (false, bytes) => format!("{name} ({})", size_label(bytes)),
    }
}

/// Como `toolchain_store::directory_size`, pero se para en `deadline`:
/// devuelve lo contado y si terminó.
fn directory_size_until(path: &Path, deadline: Instant) -> (u64, bool) {
    let mut total = 0;
    let mut pending = vec![path.to_path_buf()];
    while let Some(dir) = pending.pop() {
        if Instant::now() >= deadline {
            return (total, false);
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(meta) = entry.path().symlink_metadata() else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                pending.push(entry.path());
            } else {
                total += meta.len();
            }
        }
    }
    (total, true)
}

/// Lo que WTerminal deja en la raíz: la marca y las subcarpetas.
fn known_entry(name: &str) -> bool {
    same_name(name, STORE_MARKER) || STORE_SUBDIRS.iter().any(|(_, dir)| same_name(name, dir))
}

/// Una carpeta propia que nunca se ofrece borrar, aunque lleve la marca: una
/// raíz de disco, la carpeta personal o una carpeta del perfil que usa todo
/// el mundo (AppData, Documentos, Escritorio, Descargas), o cualquiera que las
/// contenga (`C:\Users`).
fn forbidden_root(root: &Path, profile: &[PathBuf]) -> bool {
    real_path(root).parent().is_none() || profile.iter().any(|dir| within(dir, root))
}

fn profile_dirs() -> Vec<PathBuf> {
    [
        dirs::home_dir(),
        dirs::data_local_dir(),
        dirs::config_dir(),
        dirs::document_dir(),
        dirs::desktop_dir(),
        dirs::download_dir(),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// La carpeta propia es de WTerminal: la de fábrica, o una con la marca y nada
/// que no sea de WTerminal. La marca se escribía en cualquier raíz elegida en
/// Ajustes, también en una carpeta que ya tenía otras cosas (`D:\Desarrollo`),
/// así que sola no basta. Nunca una de [`forbidden_root`].
fn store_is_ours(root: &Path, factory: &Path, profile: &[PathBuf], plan: &StorePlan) -> bool {
    if forbidden_root(root, profile) {
        return false;
    }
    comparable(root) == comparable(factory)
        || (root.join(STORE_MARKER).is_file() && plan.foreign.is_empty())
}

/// La subcarpeta de `%LOCALAPPDATA%\WTerminal` (`local`) que «Borrar los datos»
/// tiene que respetar porque es la carpeta propia o la contiene: su primer
/// componente bajo `local`. `*` si la carpeta propia es la propia `local`
/// (entonces no se toca nada de ella) y vacío si está fuera.
pub fn data_keep(local: &Path, root: &Path) -> String {
    let (local_real, root_real) = (real_path(local), real_path(root));
    let (local_text, root_text) = (comparable(&local_real), comparable(&root_real));
    if root_text == local_text {
        return "*".to_string();
    }
    if !root_text.starts_with(&format!("{local_text}{}", std::path::MAIN_SEPARATOR)) {
        return String::new();
    }
    root_real
        .components()
        .nth(local_real.components().count())
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Lo que borra «Borrar los datos»: `%APPDATA%\wterminal` entero y
/// `%LOCALAPPDATA%\WTerminal` menos la carpeta propia de fábrica y `keep`
/// (lo mismo que salta el bucle de `hooks.nsh`).
fn data_bytes(config: Option<&Path>, local: Option<&Path>, keep: &str) -> u64 {
    let mut total = config.map_or(0, crate::toolchain_store::directory_size);
    let Some(local) = local.filter(|_| keep != "*") else {
        return total;
    };
    for entry in std::fs::read_dir(local).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if same_name(&name, DEFAULT_STORE_DIR) || (!keep.is_empty() && same_name(&name, keep)) {
            continue;
        }
        let path = entry.path();
        let Ok(meta) = path.symlink_metadata() else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        total += if meta.is_dir() {
            crate::toolchain_store::directory_size(&path)
        } else {
            meta.len()
        };
    }
    total
}

fn size_label(bytes: u64) -> String {
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < units.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", units[unit])
    }
}

/// Lo que el informe dice de la carpeta propia.
#[derive(Debug, Clone)]
pub struct StoreReport<'a> {
    pub path: &'a Path,
    /// Se ofrece borrar: es de WTerminal.
    pub deletable: bool,
    pub plan: StorePlan,
    /// El texto de la casilla de cada una de `plan.delete`, en ese orden.
    pub labels: Vec<String>,
    /// Idioma de los nombres de lo que se queda.
    pub language: &'a str,
}

/// Lo que se queda, para la casilla: las subcarpetas conservadas y lo ajeno,
/// los primeros [`KEPT_NAMES`].
fn kept_text(plan: &StorePlan, language: &str) -> String {
    let names: Vec<String> = plan
        .kept
        .iter()
        .map(|name| category_title(name, language))
        .chain(plan.foreign.iter().cloned())
        .collect();
    if names.len() > KEPT_NAMES {
        format!("{}, …", names[..KEPT_NAMES].join(", "))
    } else {
        names.join(", ")
    }
}

/// El contenido del INI:
/// - `[data]`: lo que ocupan ajustes, registros y datos locales sin la carpeta
///   propia, y en `keep` la subcarpeta de `%LOCALAPPDATA%\WTerminal` que
///   «Borrar los datos» respeta ([`data_keep`]).
/// - `[store]`: la carpeta propia y lo que se queda siempre (`kept`).
///   `deletable=1` solo si es de WTerminal ([`store_is_ours`]).
/// - `[delete]`: `<subcarpeta>=1` si se puede borrar, `=empty` si no tiene
///   nada y `=0` si se queda; el desinstalador lo lee en la sección Uninstall.
/// - `[items]`: el texto de la casilla de cada una que se puede borrar.
pub fn report_text(data_bytes: u64, data_keep: &str, store: Option<&StoreReport<'_>>) -> String {
    let mut lines = vec![
        "[data]".to_string(),
        format!("bytes={data_bytes}"),
        format!("label={}", size_label(data_bytes)),
        format!("keep={data_keep}"),
        String::new(),
        "[store]".to_string(),
    ];
    match store {
        Some(store) => {
            lines.push(format!("path={}", store.path.display()));
            lines.push(format!("deletable={}", u8::from(store.deletable)));
            lines.push(format!("kept={}", kept_text(&store.plan, store.language)));
            lines.push(String::new());
            lines.push("[delete]".to_string());
            for (_, name) in STORE_SUBDIRS {
                let state = if !store.deletable {
                    "0"
                } else if store.plan.delete.contains(&name) {
                    "1"
                } else if store.plan.empty.contains(&name) {
                    "empty"
                } else {
                    "0"
                };
                lines.push(format!("{name}={state}"));
            }
            if store.deletable {
                lines.push(String::new());
                lines.push("[items]".to_string());
                for (name, label) in store.plan.delete.iter().zip(&store.labels) {
                    lines.push(format!("{name}={label}"));
                }
            }
        }
        None => lines.push("deletable=0".to_string()),
    }
    lines.join("\r\n") + "\r\n"
}

/// `[profiles]`: dónde están los perfiles portables y cuántos hay
/// (`commands::profiles_dir`). El desinstalador lo dice debajo de las
/// casillas: se conservan siempre, porque viven en la configuración de la
/// carpeta propia, y con ellos se recupera todo al reinstalar (17-11).
pub fn profiles_report(dir: &Path, count: usize) -> String {
    format!("[profiles]\r\npath={}\r\ncount={count}\r\n", dir.display())
}

/// Los programas de la carpeta propia que el catálogo sabe desinstalar: la
/// acción, su nombre y su carpeta. WinGet los deja en una con su id y los que
/// baja WTerminal (Composer, Kotlin), en una con su nombre; la orden de
/// desinstalar lo lleva entre comillas simples. Las carpetas de Chocolatey son
/// de muchos programas a la vez y no salen.
fn installed_programs(
    dir: &Path,
    uninstallers: &[crate::install_actions::InstallAction],
) -> Vec<(String, String, PathBuf)> {
    let mut found: Vec<(String, String, PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with("chocolatey") || !holds_data(&entry.path()) {
                return None;
            }
            let quoted = format!("'{name}'");
            let action = uninstallers
                .iter()
                .find(|action| action.command.contains(&quoted))?;
            let label = action.subgroup.as_ref().unwrap_or(&action.label);
            Some((action.id.clone(), label.clone(), entry.path()))
        })
        .collect();
    found.sort_by_key(|(_, label, _)| label.to_lowercase());
    found
}

/// `[programs]`: `id<n>` y `label<n>` de cada programa que se puede
/// desinstalar, desde 0.
fn programs_report(programs: &[(String, String)]) -> String {
    let mut text = format!("[programs]\r\ncount={}\r\n", programs.len());
    for (index, (id, label)) in programs.iter().enumerate() {
        text += &format!("id{index}={id}\r\nlabel{index}={label}\r\n");
    }
    text
}

/// Categorías con algo traído con «Traer lo ya instalado». El perfil de Clink
/// (`clink-profile`) no tiene categoría: es de WTerminal y «Borrar los datos»
/// también se lleva el de siempre.
fn adopted_categories() -> Vec<Category> {
    crate::store_adopt::adopted_variable_ids()
        .iter()
        .filter_map(|id| crate::toolchain_store::entry_category(id.as_str()))
        .collect()
}

/// Ver `protected` en [`store_plan`].
fn protected_dirs(root: &Path) -> Vec<PathBuf> {
    let mut protected: Vec<PathBuf> = STORE_SUBDIRS
        .iter()
        .filter(|(category, _)| always_kept(*category))
        .map(|(category, _)| crate::toolchain_store::category_base(root, *category))
        .collect();
    let projects = PathBuf::from(crate::github::projects_folder());
    if projects.is_absolute() {
        protected.push(projects);
    }
    protected
}

/// La carpeta propia en uso, qué se puede borrar de ella y si se ofrece. Lo comparten el informe del desinstalador y la
/// limpieza previa (`store_deletions`), para que decidan lo mismo.
fn current_store_plan() -> (PathBuf, Option<(StorePlan, bool)>) {
    let preferences = crate::preferences::current();
    crate::toolchain_store::sync_layout(&preferences);
    let default_root = crate::toolchain_store::default_root();
    let root = crate::toolchain_store::effective_root(true, &preferences.toolchain_store_dir)
        .unwrap_or_else(|| default_root.clone());
    let plan = root.is_dir().then(|| {
        let plan = store_plan(&root, &adopted_categories(), &protected_dirs(&root));
        let deletable = store_is_ours(&root, &default_root, &profile_dirs(), &plan);
        (plan, deletable)
    });
    (root, plan)
}

/// Lo que el desinstalador se lleva de la carpeta propia: las subcarpetas
/// marcadas en su página (`chosen`, separadas por comas) que se pueden borrar y
/// las que no tienen nada. Con ellas decide la limpieza previa qué herramientas
/// quitar del entorno del usuario; lo demás se queda.
pub fn store_deletions(chosen: &str) -> Vec<PathBuf> {
    match current_store_plan() {
        (root, Some((plan, true))) => chosen_deletions(&plan, chosen)
            .iter()
            .map(|name| root.join(name))
            .collect(),
        _ => Vec::new(),
    }
}

fn chosen_deletions(plan: &StorePlan, chosen: &str) -> Vec<&'static str> {
    plan.delete
        .iter()
        .filter(|name| chosen.split(',').any(|one| one.trim() == **name))
        .chain(&plan.empty)
        .copied()
        .collect()
}

/// Desinstala un programa con su acción del catálogo, antes de borrar WTerminal.
/// Devuelve el código de su orden; 2 si el id no es de una acción de
/// desinstalar.
pub fn uninstall_program(id: &str) -> i32 {
    // La carpeta propia (`WTERMINAL_PROGRAMS`) va en el entorno de la orden.
    crate::toolchain_store::refresh_environment();
    let uninstallers = crate::commands_install::uninstallers();
    let Some(action) = uninstallers.iter().find(|action| action.id == id) else {
        return 2;
    };
    let root = current_store_plan().0;
    let dir = crate::toolchain_store::category_base(&root, Category::Programs);
    let folders = installed_programs(&dir, std::slice::from_ref(action));
    let code = crate::commands_install::run_to_end(action);
    for (_, _, folder) in folders {
        // Algunos desinstaladores dejan su carpeta sin nada dentro.
        if !holds_data(&folder) {
            let _ = std::fs::remove_dir_all(&folder);
        }
    }
    code
}

/// El nombre de una categoría en Ajustes, en el idioma de la app.
fn category_title(name: &str, language: &str) -> String {
    let Some((category, _)) = STORE_SUBDIRS.iter().find(|(_, dir)| *dir == name) else {
        return name.to_string();
    };
    let id = category.id();
    let key = format!(
        "settings.storeCategory{}{}",
        id[..1].to_uppercase(),
        &id[1..]
    );
    crate::i18n::translate(language, &key, &[], name)
}

/// Escribe el informe en `path` en UTF-16 con BOM (lo que lee bien
/// `ReadINIStr` con rutas que no son ASCII) y devuelve el código de salida.
pub fn uninstall_report(path: &Path) -> i32 {
    let (root, plan) = current_store_plan();
    let local = dirs::data_local_dir().map(|dir| dir.join("WTerminal"));
    let keep = local
        .as_deref()
        .map(|local| data_keep(local, &root))
        .unwrap_or_default();
    let language = crate::i18n::active_language();
    let store = plan.map(|(plan, deletable)| {
        let deadline = Instant::now() + MEASURE_BUDGET;
        let names = if deletable { &plan.delete[..] } else { &[] };
        let labels = names
            .iter()
            .map(|name| {
                let title = category_title(name, &language);
                item_label(&title, &measured(&root.join(name), deadline))
            })
            .collect();
        StoreReport {
            path: root.as_path(),
            deletable,
            plan,
            labels,
            language: &language,
        }
    });
    let programs_dir = crate::toolchain_store::category_base(&root, Category::Programs);
    let deadline = Instant::now() + MEASURE_BUDGET;
    let programs: Vec<(String, String)> =
        installed_programs(&programs_dir, &crate::commands_install::uninstallers())
            .into_iter()
            .map(|(id, label, folder)| (id, item_label(&label, &measured(&folder, deadline))))
            .collect();
    let config = dirs::config_dir().map(|dir| dir.join("wterminal"));
    let data = data_bytes(config.as_deref(), local.as_deref(), &keep);
    let profiles = crate::commands::profiles_dir();
    // Los mismos que cuenta Ajustes: solo perfiles, no cualquier archivo.
    let profile_count = crate::commands::profiles_in(&profiles).len();
    let text = [
        report_text(data, &keep, store.as_ref()),
        programs_report(&programs),
        profiles_report(&profiles, profile_count),
    ]
    .join("\r\n");
    let mut bytes = vec![0xFF, 0xFE];
    for unit in text.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    match std::fs::write(path, bytes) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("{}: {error}", path.display());
            1
        }
    }
}

/// Lo que sigue a `name` en la línea de órdenes.
pub fn argument(name: &str) -> Option<String> {
    std::env::args()
        .skip_while(|argument| argument != name)
        .nth(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_informe_dice_donde_se_quedan_los_perfiles() {
        let text = profiles_report(Path::new("C:/WT/entornos/configuracion/perfiles"), 2);
        assert!(text.starts_with("[profiles]\r\n"));
        assert!(text.contains("path=C:/WT/entornos/configuracion/perfiles\r\n"));
        assert!(text.ends_with("count=2\r\n"));
    }

    #[test]
    fn el_archivo_del_instalador_se_lee_y_dice_que_cambiar() {
        let choice =
            parse_first_run("\u{feff}{\"version\":1,\"path\":false,\"explorer\":true}\r\n")
                .unwrap();
        assert_eq!(
            plan(&choice, false),
            FirstRunPlan {
                path: Some(false),
                explorer: None,
                default_terminal: Some(true)
            }
        );
        // 04-12: los menús del Explorador vienen encendidos de fábrica, como
        // el PATH; lo único que cambia la primera vez es desmarcar algo.
        let defaults = parse_first_run("{\"version\":1,\"path\":true,\"explorer\":true}").unwrap();
        assert_eq!(
            plan(&defaults, false),
            FirstRunPlan {
                path: None,
                explorer: None,
                default_terminal: Some(true)
            }
        );
        let no_menus = parse_first_run("{\"version\":1,\"path\":true,\"explorer\":false}").unwrap();
        assert_eq!(
            plan(&no_menus, false),
            FirstRunPlan {
                path: None,
                explorer: Some(false),
                default_terminal: Some(true)
            }
        );
        assert!(parse_first_run("{\"version\":2,\"path\":true,\"explorer\":true}").is_none());
        assert!(parse_first_run("basura").is_none());
    }

    #[test]
    fn lo_elegido_se_aplica_una_vez_y_otra_si_cambia() {
        let text = "{\"version\":1,\"path\":false,\"explorer\":true}";
        let first = unapplied(text, None).unwrap().expect("sin aplicar");
        assert_eq!(first.plan.path, Some(false));
        assert_eq!(first.plan.explorer, None);
        // Lo que queda apuntado es lo que se mira la próxima vez.
        assert!(unapplied(text, Some(&format!("{}\n", first.fingerprint)))
            .unwrap()
            .is_none());
        let other = "{\"version\":1,\"path\":true,\"explorer\":true}";
        let again = unapplied(other, Some(&first.fingerprint)).unwrap().unwrap();
        assert_eq!(again.plan.path, Some(true));
        assert!(unapplied("basura", None).is_err());
    }

    #[test]
    fn con_otra_huella_anterior_se_aplica_en_los_dos_sentidos() {
        // La primera vez se desmarcó el PATH (AutoAdd=0) y se marcó el
        // Explorador; ahora se reinstala al revés.
        let again = parse_first_run("{\"version\":1,\"path\":true,\"explorer\":false}").unwrap();
        assert_eq!(
            plan(&again, true),
            FirstRunPlan {
                path: Some(true),
                explorer: Some(false),
                default_terminal: Some(true)
            }
        );
        let first = parse_first_run("{\"version\":1,\"path\":false,\"explorer\":true}").unwrap();
        assert_eq!(
            plan(&first, true),
            FirstRunPlan {
                path: Some(false),
                explorer: Some(true),
                default_terminal: Some(true)
            }
        );
    }

    #[test]
    fn la_terminal_predeterminada_es_la_de_la_casilla_del_instalador() {
        let choose = |extra: &str| {
            parse_first_run(&format!(
                "{{\"version\":1,\"path\":true,\"explorer\":true{extra}}}"
            ))
            .unwrap()
        };
        // Encendida de fábrica, también con un first-run.json sin el campo.
        for (extra, expected) in [
            ("", true),
            (",\"defaultTerminal\":true", true),
            (",\"defaultTerminal\":false", false),
        ] {
            for reapply in [false, true] {
                let plan = plan(&choose(extra), reapply);
                assert_eq!(plan.default_terminal, Some(expected), "{extra} {reapply}");
            }
        }
    }

    /// Lo que declara un macro de `hooks.nsh`: lo que sigue a `${DO}` en cada
    /// línea.
    fn hook_items(name: &str) -> Vec<String> {
        let hooks = include_str!("../../windows/installer/hooks.nsh").replace("\r\n", "\n");
        let start = format!("!macro {name} DO\n");
        let body = &hooks[hooks.find(&start).expect(name) + start.len()..];
        let items: Vec<String> = body[..body.find("!macroend").unwrap()]
            .lines()
            .map(|line| line.trim().replacen("!insertmacro ${DO} ", "", 1))
            .collect();
        assert!(!items.is_empty(), "{name}");
        items
    }

    fn windows_catalog() -> Vec<crate::install_actions::InstallAction> {
        crate::install_actions::get_install_actions(
            &crate::install_actions::InstallContext {
                platform: "windows".to_string(),
                pkg_manager: Some("winget".to_string()),
                ..Default::default()
            },
            &crate::i18n::Translator::new("es"),
        )
    }

    /// Lo que se puede instalar pero no se ofrece en el instalador.
    const NOT_IN_INSTALLER: [&str; 2] = [
        "ai-ollama-pull-any",     // Pregunta el nombre del modelo.
        "editor-antigravity-win", // Solo abre la página de descarga.
    ];

    /// Los idiomas del instalador, con su nombre en NSIS.
    const NSIS_LANGUAGES: [(&str, &str); 15] = [
        ("es", "SPANISH"),
        ("en", "ENGLISH"),
        ("fr", "FRENCH"),
        ("de", "GERMAN"),
        ("it", "ITALIAN"),
        ("pt", "PORTUGUESE"),
        ("ru", "RUSSIAN"),
        ("uk", "UKRAINIAN"),
        ("pl", "POLISH"),
        ("ro", "ROMANIAN"),
        ("ar", "ARABIC"),
        ("ja", "JAPANESE"),
        ("ko", "KOREAN"),
        ("zh", "SIMPCHINESE"),
        ("hi", "HINDI"),
    ];

    /// Para qué sirve, lo que ocupa un modelo y lo que se instala antes.
    fn program_about(
        program: &crate::install_actions::InstallAction,
        programs: &[crate::install_actions::InstallAction],
        code: &str,
    ) -> String {
        use crate::environments::ai;
        let t = crate::i18n::Translator::new(code);
        let own = program.translated(code);
        let mut about = own
            .description
            .or(own.hint)
            .unwrap_or_else(|| panic!("{} no explica qué hace", program.id));
        let model = ai::OLLAMA_MODELS
            .iter()
            .find(|model| Some(ai::model_description(model)) == program.description);
        if let Some(model) = model {
            about = format!("{about} {}", ai::requirements_hint(model, None, &t));
        }
        let needed = program
            .requires_cmd
            .as_deref()
            .and_then(|command| crate::commands_install::requirement_provider(command, programs));
        if let Some(needed) = needed {
            let name = needed.translated(code).subgroup.unwrap_or_default();
            let needs = t.tp(
                "installer.needs",
                &[("name", name)],
                "Necesita {name}: si falta, se instala antes.",
            );
            about = format!("{about} {needs}");
        }
        about
    }

    /// `programs.nsh`: un grupo por apartado del catálogo, con las familias
    /// grandes (frameworks de Python, modelos, editores…) en el suyo.
    fn installer_programs() -> String {
        use crate::install_actions::InstallAction;
        let programs: Vec<InstallAction> = windows_catalog()
            .into_iter()
            .chain(crate::install_actions::wsl_installer_actions(
                &crate::i18n::Translator::new("es"),
            ))
            .filter(crate::commands_install::is_install_action)
            .filter(|action| !NOT_IN_INSTALLER.contains(&action.id.as_str()))
            .collect();
        let family = |action: &InstallAction| {
            let same = |other: &&InstallAction| {
                other.group == action.group && other.subgroup == action.subgroup
            };
            let name = action.subgroup.clone()?;
            (programs.iter().filter(same).count() > 3).then_some(name)
        };
        let mut strings: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        let mut count = 0;
        // El texto tal cual si no cambia de un idioma a otro.
        let mut text = |of: &dyn Fn(&str) -> String| {
            let escape = |text: String| text.replace('$', "$$").replace('"', "$\\\"");
            let all = NSIS_LANGUAGES.map(|(code, nsis)| (nsis, escape(of(code))));
            if all.iter().all(|(_, name)| *name == all[0].1) {
                return all[0].1.clone();
            }
            count += 1;
            for (nsis, name) in all {
                let line = format!("  LangString wtProgram{count} ${{LANG_{nsis}}} \"{name}\"");
                strings.entry(nsis).or_default().push(line);
            }
            format!("$(wtProgram{count})")
        };
        let mut lines = vec![
            "; Generado por la prueba el_instalador_ofrece_todo_el_catalogo (first_run.rs). No editar."
                .to_string(),
            "!macro WT_PROGRAMS OPEN DO CLOSE".to_string(),
        ];
        let (mut done, mut opened) = (std::collections::HashSet::new(), 0);
        for first in &programs {
            if !done.insert((first.group.clone(), None)) {
                continue;
            }
            let key = crate::i18n::group_key_for(&first.group).expect("apartado sin traducción");
            let title = text(&|code| crate::i18n::translate(code, key, &[], &first.group));
            let about = key.replace("group.", "deps.group.");
            let group_about = text(&|code| crate::i18n::translate(code, &about, &[], ""));
            opened += 1;
            lines.push(format!(
                "  !insertmacro ${{OPEN}} {opened} \"{title}\" \"{group_about}\""
            ));
            let group: Vec<_> = programs.iter().filter(|a| a.group == first.group).collect();
            for action in &group {
                let family_name = family(action);
                let members: Vec<_> = if family_name.is_some() {
                    if !done.insert((first.group.clone(), family_name.clone())) {
                        continue;
                    }
                    let title = text(&|code| action.translated(code).subgroup.unwrap_or_default());
                    let family_about = text(&|code| {
                        let own = action.translated(code);
                        own.subgroup_description
                            .unwrap_or_else(|| crate::i18n::translate(code, &about, &[], ""))
                    });
                    opened += 1;
                    lines.push(format!(
                        "  !insertmacro ${{OPEN}} {opened} \"{title}\" \"{family_about}\""
                    ));
                    group.iter().filter(|a| family(a) == family_name).collect()
                } else {
                    vec![action]
                };
                for program in members {
                    let name = text(&|code| program.name(code));
                    let what = text(&|code| program_about(program, &programs, code));
                    lines.push(format!(
                        "  !insertmacro ${{DO}} {} \"{name}\" \"{what}\"",
                        program.id
                    ));
                }
                if family_name.is_some() {
                    lines.push("  !insertmacro ${CLOSE}".to_string());
                }
            }
            lines.push("  !insertmacro ${CLOSE}".to_string());
        }
        lines.push("!macroend\n!macro WT_PROGRAM_STRINGS".to_string());
        for (nsis, texts) in strings {
            lines.push(format!("!ifdef LANG_{nsis}\n{}\n!endif", texts.join("\n")));
        }
        lines.push("!macroend\n".to_string());
        format!("\u{feff}{}", lines.join("\n"))
    }

    /// La página de componentes trae todo lo que se instala desde Entorno y
    /// dependencias. Para ponerla al día: `WTERMINAL_WRITE_INSTALLER=1` y esta
    /// prueba.
    #[test]
    fn el_instalador_ofrece_todo_el_catalogo() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("windows/installer/programs.nsh");
        let expected = installer_programs();
        if std::env::var_os("WTERMINAL_WRITE_INSTALLER").is_some() {
            std::fs::write(&path, &expected).unwrap();
        }
        let written = std::fs::read_to_string(&path).unwrap_or_default();
        assert!(
            written.replace("\r\n", "\n") == expected,
            "programs.nsh no está al día: WTERMINAL_WRITE_INSTALLER=1 cargo test el_instalador_ofrece"
        );
    }

    /// «Go», y no «Instalar Go (winget)»: ni el verbo ni dos iguales seguidos,
    /// que no se sabría cuál es cuál.
    #[test]
    fn cada_programa_del_instalador_sale_con_su_nombre() {
        let mut seen = std::collections::HashMap::new();
        for program in windows_catalog()
            .iter()
            .filter(|action| crate::commands_install::is_install_action(action))
            .filter(|action| !NOT_IN_INSTALLER.contains(&action.id.as_str()))
        {
            for (code, _) in NSIS_LANGUAGES {
                let name = program.name(code);
                assert!(
                    !["Instal", "Install", "Descarg", "Download"]
                        .iter()
                        .any(|verb| name.starts_with(verb)),
                    "{} se llama «{name}» en {code}",
                    program.id
                );
                let place = (
                    code,
                    program.group.clone(),
                    program.subgroup.clone(),
                    name.clone(),
                );
                if let Some(other) = seen.insert(place, program.id.clone()) {
                    panic!("{} y {other} se llaman «{name}» en {code}", program.id);
                }
            }
        }
    }

    /// `settings.nsh` lo escribe `scripts/installer-strings.mjs`: aquí se
    /// comprueba contra las preferencias de verdad.
    #[test]
    fn los_ajustes_del_instalador_existen_y_salen_como_de_fabrica() {
        let factory = serde_json::to_value(crate::preferences::Preferences::default()).unwrap();
        let settings = include_str!("../../windows/installer/settings.nsh");
        let (mut ticks, mut options) = (0, 0);
        for line in settings.lines() {
            let Some(rest) = line.trim().strip_prefix("!insertmacro ${DO} \"") else {
                continue;
            };
            let (state, rest) = rest.split_once("\" ").unwrap();
            let words: Vec<&str> = rest.split(" \"").next().unwrap().split(' ').collect();
            let key = words[0];
            let value = match words.get(1) {
                None => {
                    ticks += 1;
                    assert_eq!(factory[key].as_bool(), Some(state.is_empty()), "{key}");
                    continue;
                }
                Some(value) => serde_json::Value::from(*value),
            };
            options += 1;
            assert_eq!(factory[key] == value, state.is_empty(), "{key} {value}");
            // La app acepta el valor tal cual: no lo cambia por otro.
            let chosen = BTreeMap::from([(key.to_string(), value.clone())]);
            let patch = serde_json::Value::Object(settings_patch(&chosen, &factory));
            let saved = crate::preferences::sanitize_preferences(&patch);
            assert_eq!(serde_json::to_value(saved).unwrap()[key], value, "{key}");
        }
        assert!(ticks > 80 && options > 50, "{ticks} {options}");
    }

    #[test]
    fn los_apartados_de_la_carpeta_propia_son_los_del_desinstalador() {
        let dirs: Vec<String> = STORE_SUBDIRS
            .iter()
            .map(|(_, dir)| format!("\"{dir}\""))
            .collect();
        assert_eq!(hook_items("WT_STORE_DIRS"), dirs);
    }

    #[test]
    fn de_los_ajustes_del_instalador_solo_se_guarda_lo_que_cambia() {
        let choice = parse_first_run(
            "{\"version\":1,\"path\":true,\"explorer\":true,\"defaultTerminal\":true,\"settings\":{\"agentChat\":false,\"shellAssist\":true,\"startMaximized\":true,\"inventado\":true},\"install\":[\"winget-go\",\"winget-jq\"]}",
        )
        .unwrap();
        assert_eq!(choice.install, vec!["winget-go", "winget-jq"]);
        let factory = serde_json::to_value(crate::preferences::Preferences::default()).unwrap();
        let patch = settings_patch(&choice.settings, &factory);
        // Ni la casilla sin tocar ni una clave que no es un ajuste.
        assert_eq!(
            serde_json::Value::Object(patch),
            serde_json::json!({ "agentChat": false, "startMaximized": true })
        );
        // Un tema va con sus colores, como al elegirlo en Ajustes; ni un tipo
        // que no es el del ajuste ni el valor de fábrica se guardan.
        let choose = |json: serde_json::Value| {
            settings_patch(&serde_json::from_value(json).unwrap(), &factory)
        };
        let theme = choose(
            serde_json::json!({ "themeId": "ocean", "uiDensity": "comfortable", "agentChat": "no" }),
        );
        assert_eq!(theme["themeId"], "ocean");
        assert_eq!(theme["uiBackgroundColor"], factory["uiBackgroundColor"]);
        assert_ne!(theme["accentColor"], factory["accentColor"]);
        assert!(!theme.contains_key("uiDensity") && !theme.contains_key("agentChat"));
        let recolored = choose(serde_json::json!({ "themeId": "ocean", "themeRecolorAll": true }));
        assert_ne!(recolored["uiBackgroundColor"], factory["uiBackgroundColor"]);
        // Un first-run.json de antes, sin esas partes.
        let old = parse_first_run("{\"version\":1,\"path\":true,\"explorer\":true}").unwrap();
        assert!(old.settings.is_empty() && old.install.is_empty());
    }

    #[test]
    fn el_desinstalador_ofrece_los_programas_de_la_carpeta_propia_que_sabe_quitar() {
        let uninstallers: Vec<_> = windows_catalog()
            .into_iter()
            .filter(|action| action.id.ends_with("-uninstall"))
            .collect();
        let dir = tempfile::tempdir().unwrap();
        for name in [
            "GoLang.Go",
            "jqlang.jq",
            "kotlin",
            "Composer",
            "chocolatey",
            "mi-programa",
        ] {
            std::fs::create_dir_all(dir.path().join(name)).unwrap();
            std::fs::write(dir.path().join(name).join("a.exe"), b"1").unwrap();
        }
        // Ya desinstalado: solo queda su carpeta.
        std::fs::create_dir_all(dir.path().join("sharkdp.fd").join("bin")).unwrap();
        let found = installed_programs(dir.path(), &uninstallers);
        let ids: Vec<&str> = found.iter().map(|(id, _, _)| id.as_str()).collect();
        assert_eq!(ids.len(), 4, "{ids:?}");
        for part in ["composer", "winget-go", "winget-jq", "kotlin"] {
            assert!(ids.iter().any(|id| id.contains(part)), "{part}: {ids:?}");
        }
        assert!(found
            .iter()
            .all(|(_, label, _)| !label.contains("Desinstalar")));
        let report = programs_report(&[("winget-go-uninstall".into(), "Go (5 B)".into())]);
        assert_eq!(
            report,
            "[programs]\r\ncount=1\r\nid0=winget-go-uninstall\r\nlabel0=Go (5 B)\r\n"
        );
        // Los huecos de la página (`WT_LAST_PROGRAM`) alcanzan para todos.
        let winget = uninstallers
            .iter()
            .filter(|action| action.command.contains("winget uninstall"));
        let slots = include_str!("../../windows/installer/hooks.nsh")
            .split_once("!define WT_LAST_PROGRAM ")
            .and_then(|(_, rest)| rest.split_whitespace().next()?.parse::<usize>().ok())
            .unwrap()
            + 1;
        let needed = winget.count() + 2;
        assert!(needed <= slots, "{needed} programas y {slots} huecos");
    }

    #[test]
    fn la_huella_cambia_si_cambian_las_elecciones() {
        assert_ne!(
            fingerprint("{\"version\":1,\"path\":true,\"explorer\":false}"),
            fingerprint("{\"version\":1,\"path\":true,\"explorer\":true}")
        );
    }

    #[test]
    fn las_subcarpetas_son_las_de_cada_categoria() {
        let source = include_str!("../config/toolchain_store.rs");
        assert_eq!(STORE_SUBDIRS.len(), Category::ALL.len());
        for category in Category::ALL {
            let (_, name) = STORE_SUBDIRS
                .iter()
                .find(|(known, _)| *known == category)
                .unwrap_or_else(|| panic!("{category:?} sin subcarpeta"));
            assert!(
                source.contains(&format!("Category::{category:?} => \"{name}\",")),
                "{category:?} ya no usa «{name}» en Category::dir"
            );
        }
        let factory = crate::toolchain_store::default_root();
        assert!(factory.ends_with(DEFAULT_STORE_DIR));
    }

    #[test]
    fn el_informe_solo_ofrece_borrar_una_carpeta_propia_de_wterminal() {
        let plan = StorePlan {
            delete: vec!["cache", "ia"],
            empty: vec!["historial"],
            kept: vec!["toolchains", "proyectos"],
            foreign: Vec::new(),
        };
        let labels = vec!["Cachés (3.0 GB)".to_string(), "Modelos de IA".to_string()];
        let ours = report_text(
            5 * 1024 * 1024,
            "entornos",
            Some(&StoreReport {
                path: Path::new(r"E:\WTerminal\entornos"),
                deletable: true,
                plan: plan.clone(),
                labels: labels.clone(),
                language: "es",
            }),
        );
        let data = "[data]\r\nbytes=5242880\r\nlabel=5.0 MB\r\nkeep=entornos\r\n";
        assert!(ours.starts_with(data));
        assert!(ours.contains(r"path=E:\WTerminal\entornos"));
        let items = "[items]\r\ncache=Cachés (3.0 GB)\r\nia=Modelos de IA\r\n";
        assert!(ours.ends_with(items));
        assert!(ours.contains("deletable=1"));
        // Con el nombre que tienen en Ajustes, no el de su carpeta.
        let kept = ["toolchains", "proyectos"].map(|name| category_title(name, "es"));
        assert!(
            ours.contains(&format!("kept={}\r\n", kept.join(", "))),
            "{ours}"
        );
        assert!(
            kept.iter().all(|name| name.starts_with(char::is_uppercase)),
            "{kept:?}"
        );
        let delete =
            "[delete]\r\ncache=1\r\ndescargas=0\r\nia=1\r\nherramientas=0\r\nhistorial=empty\r\n";
        assert!(ours.contains(delete));
        assert!(ours.contains("proyectos=0"));
        let foreign = report_text(
            0,
            "",
            Some(&StoreReport {
                path: Path::new(r"D:\"),
                deletable: false,
                plan,
                labels,
                language: "es",
            }),
        );
        // Lo que no es de WTerminal no ofrece nada, tampoco lo que no tiene
        // nada dentro.
        assert!(!foreign.contains("[items]") && !foreign.contains("=empty"));
        assert!(foreign.contains("deletable=0"));
        assert!(foreign.contains("keep=\r\n"));
        assert!(foreign.contains("cache=0") && foreign.contains("ia=0"));
        let none = report_text(0, "", None);
        assert!(none.contains("[store]\r\ndeletable=0"));
        let many = StorePlan {
            foreign: (1..=8).map(|n| format!("cosa{n}")).collect(),
            ..StorePlan::default()
        };
        assert_eq!(
            kept_text(&many, "es"),
            "cosa1, cosa2, cosa3, cosa4, cosa5, cosa6, …"
        );
    }

    #[test]
    fn solo_se_borra_lo_que_se_recupera_y_nunca_lo_que_hay_que_conservar() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("entornos");
        let write = |relative: &str| {
            let path = root.join(relative);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, b"12345").unwrap();
        };
        write("cache/npm/a");
        write("descargas/panel/b");
        write("ia/ollama/models/c");
        write("herramientas/npm/d");
        write("proyectos/ana/repo/.git/HEAD");
        write("configuracion/ipython/profile_default/e");
        write("plugins/clink/f");
        // Las carpetas vacías que crea WTerminal de antemano no se conservan.
        std::fs::create_dir_all(root.join("toolchains/rustup")).unwrap();
        std::fs::create_dir_all(root.join("historial")).unwrap();
        std::fs::write(root.join(STORE_MARKER), b"marca").unwrap();

        let plan = store_plan(&root, &[], &[]);
        let deleted = "cache descargas ia herramientas plugins";
        assert_eq!(plan.delete.join(" "), deleted);
        assert_eq!(plan.empty, vec!["historial", "toolchains"]);
        assert_eq!(plan.kept, vec!["proyectos", "configuracion"]);
        assert!(plan.foreign.is_empty());
        // Lo marcado en la página, y nada que no se pudiera borrar.
        assert_eq!(
            chosen_deletions(&plan, "ia,proyectos,").join(" "),
            "ia historial toolchains"
        );
        let later = Instant::now() + MEASURE_BUDGET;
        let size = measured(&root.join("cache"), later);
        assert_eq!(size.bytes, 5);
        assert_eq!(item_label("Cachés", &size), "Cachés (5 B)");
        // Con el tope agotado (185 GB tardaban 7 min) la medida se corta y lo
        // contado es un mínimo: la casilla dice «≥ …», o nada si no contó nada.
        let mut cut = measured(&root.join("cache"), Instant::now());
        assert!(cut.partial);
        assert_eq!(item_label("Cachés", &cut), "Cachés");
        cut.bytes = 3 * 1024 * 1024 * 1024;
        assert_eq!(item_label("Cachés", &cut), "Cachés (≥ 3.0 GB)");

        // Lo traído de antes se conserva, menos las cachés.
        let adopted = store_plan(
            &root,
            &[Category::AiModels, Category::Caches, Category::Plugins],
            &[],
        );
        assert_eq!(adopted.kept, vec!["ia", "proyectos", "configuracion"]);
        assert!(adopted.delete.contains(&"cache"));
        assert!(adopted.delete.contains(&"plugins"));

        // Una carpeta que se conserva (la de Proyectos de Ajustes) dentro de
        // una que se borra la salva entera.
        let protected = store_plan(&root, &[], &[root.join("herramientas").join("npm")]);
        assert!(protected.kept.contains(&"herramientas"));
        assert!(!protected.delete.contains(&"herramientas"));
        // Al revés no: que la carpeta propia caiga dentro de Proyectos no
        // conserva sus cachés.
        let inside = store_plan(&root, &[], &[dir.path().to_path_buf()]);
        assert!(inside.delete.contains(&"cache"));
    }

    #[test]
    fn la_marca_no_basta_en_una_carpeta_con_otras_cosas_ni_en_una_raiz() {
        let dir = tempfile::tempdir().unwrap();
        let factory = dir.path().join("fabrica");
        let chosen = dir.path().join("elegida");
        std::fs::create_dir_all(chosen.join("cache")).unwrap();
        let profile = vec![dir.path().join("perfil").join("ana")];

        // Sin marca, no.
        let plan = store_plan(&chosen, &[], &[]);
        assert!(!store_is_ours(&chosen, &factory, &profile, &plan));
        // Con marca y solo lo de WTerminal, sí.
        std::fs::write(chosen.join(STORE_MARKER), b"marca").unwrap();
        let plan = store_plan(&chosen, &[], &[]);
        assert!(store_is_ours(&chosen, &factory, &profile, &plan));
        // Con marca y otras cosas (D:\Desarrollo con sus proyectos), no.
        std::fs::create_dir_all(chosen.join("mi-proyecto")).unwrap();
        let plan = store_plan(&chosen, &[], &[]);
        assert_eq!(plan.foreign, vec!["mi-proyecto".to_string()]);
        assert!(!store_is_ours(&chosen, &factory, &profile, &plan));
        // La de fábrica sí, aunque tenga otras cosas: lo ajeno se queda.
        assert!(store_is_ours(&chosen, &chosen, &profile, &plan));

        // Nunca la carpeta personal ni sus antecesoras, aunque lleven la marca.
        let home = dir.path().join("perfil");
        std::fs::create_dir_all(profile[0].join("cache")).unwrap();
        std::fs::write(home.join(STORE_MARKER), b"marca").unwrap();
        std::fs::write(profile[0].join(STORE_MARKER), b"marca").unwrap();
        for root in [&home, &profile[0]] {
            let plan = StorePlan::default();
            let ours = store_is_ours(root, root, &profile, &plan);
            assert!(!ours, "{}", root.display());
        }
        // Ni una raíz de disco.
        let disk = Path::new(if cfg!(windows) { "C:\\" } else { "/" });
        assert!(forbidden_root(disk, &[]));
        assert!(!store_is_ours(disk, disk, &[], &StorePlan::default()));
        assert!(!forbidden_root(&chosen, &profile));
    }

    #[test]
    fn borrar_los_datos_respeta_la_carpeta_propia_que_cuelga_de_ellos() {
        let dir = tempfile::tempdir().unwrap();
        let local = dir.path().join("WTerminal");
        let tools = local.join("herramientas");
        for sub in ["entornos", "herramientas/dentro", "clink"] {
            std::fs::create_dir_all(local.join(sub)).unwrap();
        }
        let elsewhere = dir.path().join("otra");
        std::fs::create_dir_all(&elsewhere).unwrap();
        assert_eq!(data_keep(&local, &local.join("entornos")), "entornos");
        assert_eq!(data_keep(&local, &tools), "herramientas");
        assert_eq!(data_keep(&local, &tools.join("dentro")), "herramientas");
        assert_eq!(data_keep(&local, &local), "*");
        assert_eq!(data_keep(&local, &elsewhere), "");

        std::fs::write(local.join("entornos").join("a"), vec![0u8; 100]).unwrap();
        std::fs::write(tools.join("dentro").join("b"), vec![0u8; 10]).unwrap();
        std::fs::write(local.join("clink").join("c"), vec![0u8; 1]).unwrap();
        std::fs::write(local.join("registro.txt"), vec![0u8; 2]).unwrap();
        let config = dir.path().join("config");
        std::fs::create_dir_all(&config).unwrap();
        std::fs::write(config.join("ajustes.json"), vec![0u8; 1000]).unwrap();
        let (config, local) = (Some(config.as_path()), Some(local.as_path()));
        assert_eq!(data_bytes(config, local, "herramientas"), 1003);
        assert_eq!(data_bytes(config, local, ""), 1013);
        assert_eq!(data_bytes(config, local, "*"), 1000);
    }
}
