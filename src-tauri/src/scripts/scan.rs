//! Búsqueda de scripts en una carpeta.
//!
//! Port de la parte de `electron/main/scriptLauncher.js` que recorre el disco:
//! `readShebang`, `walkScripts`, `listScripts` y `listAllScripts`.
//!
//! Dos ámbitos con reglas distintas:
//!   - **Biblioteca**: una carpeta que el usuario eligió a propósito. Se
//!     recorre entera hasta la profundidad pedida y no se descarta nada.
//!   - **Aquí**: el directorio de trabajo de la pestaña, que puede ser
//!     cualquier proyecto. Ahí se esquivan los árboles de dependencias, se
//!     exige que un script de runtime parezca ejecutable de verdad, y el
//!     recorrido tiene topes de tiempo, de carpetas y de resultados.

use std::collections::HashSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::Serialize;

use super::types::{interpreter_for_ext, FileTypes, ScriptType, BINARIES, EXT_INTERPRETERS};

pub const MAX_HERE_SCRIPTS: usize = 300;
pub const DEFAULT_HERE_DEPTH: u32 = 2;
pub const MIN_HERE_DEPTH: u32 = 0;
pub const MAX_HERE_DEPTH: u32 = 10;
const MAX_HERE_DIRECTORIES: usize = 1000;
const MAX_HERE_SCAN: Duration = Duration::from_millis(800);

/// Árboles que contienen código/dependencias o carpetas del sistema/metadatos, no scripts del proyecto.
#[rustfmt::skip]
const HERE_IGNORED_DIRS: &[&str] = &[
    "appdata", "programdata", "system volume information", "recovery", "config.msi",
    "windows", "temp", "tmp", "application data", "local settings",
    "node_modules", "bower_components", "vendor",
    ".git", ".hg", ".svn", ".yarn", ".pnpm-store",
    ".next", ".nuxt", ".svelte-kit", ".cache", ".parcel-cache",
    "coverage", "dist", "out", "build", "target",
    ".venv", "venv", "__pycache__", "site-packages",
    ".gemini", ".antigravity", ".vscode", ".idea", ".vs",
    ".cargo", ".rustup", ".docker", ".kube", ".m2", ".gradle", ".nuget",
    ".npm", ".pip", ".local", ".config",
];

/// Carpetas cuyo nombre ya dice que lo que hay dentro son herramientas.
#[rustfmt::skip]
const RUNTIME_SCRIPT_DIRS: &[&str] = &[
    "script", "scripts", "bin", "tool", "tools", "tooling",
    "task", "tasks", "command", "commands", "cli", "hooks",
];

pub fn nsudo_available() -> bool {
    crate::platform::nsudo_path().is_some()
}

/// Scripts VBS conocidos como sensibles: no se excluyen (el usuario decidió
/// importarlos), pero se marcan con una advertencia visible antes de usarlos.
#[rustfmt::skip]
const SENSITIVE_SCRIPT_HINTS: &[(&str, &str)] = &[
    ("winslim_defender_off.vbs", "⚠️ Desactiva Windows Defender de forma silenciosa."),
    ("winslim_disk_formatter.vbs", "⚠️ Herramienta de formateo de disco. Revisa qué unidad afecta antes de usarla."),
    ("winslim_takeownership.vbs", "⚠️ Cambia el propietario/permisos de archivos o carpetas."),
    ("winslim_unlocker.vbs", "⚠️ Fuerza el desbloqueo/borrado de archivos en uso."),
    ("winslim_lock_file.vbs", "Bloquea archivos para que no puedan borrarse ni modificarse."),
    ("winslim_ram_cleaner.vbs", "Libera RAM de forma agresiva; puede cerrar procesos en segundo plano."),
    ("winslim_ultra_cachecleaner.vbs", "Borra cachés del sistema de forma agresiva."),
    ("winslim_disk_formatter", "⚠️ Herramienta de formateo de disco."),
];

fn sensitive_hint(name: &str) -> Option<&'static str> {
    let lower = name.to_lowercase();
    SENSITIVE_SCRIPT_HINTS
        .iter()
        .find(|(candidate, _)| *candidate == lower)
        .map(|(_, hint)| *hint)
}

pub fn normalize_here_depth(value: Option<i64>, fallback: u32) -> u32 {
    match value {
        None => fallback,
        Some(value) => (value.max(MIN_HERE_DEPTH as i64) as u32).min(MAX_HERE_DEPTH),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScriptEntry {
    pub name: String,
    pub ext: String,
    #[serde(rename = "type")]
    pub kind: ScriptType,
    /// La casilla de «Tipos de archivo» a la que pertenece.
    pub category: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interpreter: Option<String>,
    pub runnable: bool,
    /// Se abre con la aplicación del sistema; hay archivos que hacen las dos
    /// cosas.
    pub openable: bool,
    pub path: String,
    /// Subcarpeta relativa a la raíz escaneada: es lo que permite agrupar el
    /// panel por carpetas en vez de volcar una lista plana enorme.
    pub rel_dir: String,
    /// De dónde viene: la carpeta del usuario o una fuente importada.
    pub source: String,
    /// Aviso para los scripts sensibles conocidos.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum StopReason {
    /// Se alcanzó el tope de carpetas visitadas.
    Directories,
    /// Se agotó el plazo de escaneo.
    Time,
    /// Se alcanzó el tope de resultados.
    Results,
    /// Llegó una petición más reciente para la misma vista; se abandona el
    /// recorrido actual para no competir por el disco con el resultado útil.
    Cancelled,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanInfo {
    pub depth: u32,
    pub visited_directories: usize,
    /// Carpetas que no se pudieron leer (permisos, unidad desconectada).
    pub skipped_directories: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stop_reason: Option<StopReason>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanResult {
    pub scripts: Vec<ScriptEntry>,
    pub info: ScanInfo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Library,
    Here,
}

struct Walk<'a> {
    scope: Scope,
    types: &'a FileTypes,
    wanted: &'a [String],
    max_results: usize,
    max_directories: usize,
    deadline: Option<Instant>,
    visited: usize,
    skipped: usize,
    stop: Option<StopReason>,
    declared_bins: HashSet<String>,
    root: PathBuf,
    source: String,
    cancel_generation: Option<(Arc<AtomicU64>, u64)>,
}

fn is_cancelled(walk: &Walk<'_>) -> bool {
    walk.cancel_generation
        .as_ref()
        .is_some_and(|(generation, request)| generation.load(Ordering::Relaxed) != *request)
}

/// Lee el shebang de un archivo para saber con qué se ejecuta. Solo se miran
/// los primeros 256 bytes: la primera línea siempre cabe.
fn read_shebang(full_path: &Path) -> Option<(ScriptType, &'static str)> {
    let mut file = std::fs::File::open(full_path).ok()?;
    let mut buffer = [0u8; 256];
    let read = file.read(&mut buffer).ok()?;
    let text = String::from_utf8_lossy(&buffer[..read]);
    let first_line = text.lines().next()?;
    if !first_line.starts_with("#!") {
        return None;
    }
    let lower = first_line.to_lowercase();

    // El orden importa: "bash" contiene "sh", así que las variantes largas van
    // antes que las cortas.
    // `versioned` marca los intérpretes que admiten un número de versión
    // pegado al nombre: `python3` es python, pero `sh2` no sería sh.
    #[rustfmt::skip]
    const CANDIDATES: &[(&str, ScriptType, &str, bool)] = &[
        ("pwsh", ScriptType::Powershell, "powershell", false),
        ("powershell", ScriptType::Powershell, "powershell", false),
        ("fish", ScriptType::Fish, "fish", false),
        ("zsh", ScriptType::Shell, "zsh", false),
        ("ksh", ScriptType::Shell, "ksh", false),
        ("bash", ScriptType::Shell, "bash", false),
        ("sh", ScriptType::Shell, "sh", false),
        ("python", ScriptType::Python, "python", true),
        ("node", ScriptType::Node, "node", false),
        ("ruby", ScriptType::Ruby, "ruby", false),
        ("php", ScriptType::Php, "php", false),
        ("perl", ScriptType::Perl, "perl", false),
        ("lua", ScriptType::Lua, "lua", false),
        ("rscript", ScriptType::Rscript, "Rscript", false),
        ("groovy", ScriptType::Groovy, "groovy", false),
    ];

    for (needle, kind, interpreter, versioned) in CANDIDATES {
        if contains_word(&lower, needle, *versioned) {
            return Some((*kind, interpreter));
        }
    }
    None
}

/// `\bpalabra(?:\s|$)` del original: la palabra tiene que empezar en un límite
/// y terminar en espacio o final de línea, para que `/usr/bin/bash` cuente y
/// `bashful` no.
///
/// Con `versioned`, se admite además un número pegado detrás
/// (`\bpython(?:2|3)?(?:\s|$)`), que es como se escribe casi siempre el shebang
/// de Python.
fn contains_word(haystack: &str, needle: &str, versioned: bool) -> bool {
    let mut from = 0;
    while let Some(found) = haystack[from..].find(needle) {
        let start = from + found;
        let mut end = start + needle.len();
        let before_ok = start == 0
            || !haystack[..start]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric() || c == '_');
        if versioned {
            while haystack[end..]
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_digit())
            {
                end += 1;
            }
        }
        // Sin `is_none_or`, que exige una versión de Rust más alta que la
        // declarada como mínima en Cargo.toml.
        let after_ok = match haystack[end..].chars().next() {
            None => true,
            Some(c) => c.is_whitespace(),
        };
        if before_ok && after_ok {
            return true;
        }
        from = start + needle.len();
    }
    false
}

/// Los binarios que un `package.json` declara: en «Aquí», un `.js` listado en
/// `bin` es una herramienta aunque no tenga shebang ni bit de ejecución.
fn declared_bin_paths(root: &Path) -> HashSet<String> {
    let mut result = HashSet::new();
    let Ok(text) = std::fs::read_to_string(root.join("package.json")) else {
        return result;
    };
    let Ok(package) = serde_json::from_str::<serde_json::Value>(&text) else {
        return result;
    };
    let values: Vec<String> = match package.get("bin") {
        Some(serde_json::Value::String(single)) => vec![single.clone()],
        Some(serde_json::Value::Object(map)) => map
            .values()
            .filter_map(|value| value.as_str().map(str::to_string))
            .collect(),
        _ => Vec::new(),
    };
    for value in values {
        result.insert(normalized_key(&root.join(value)));
    }
    result
}

fn normalized_key(path: &Path) -> String {
    path.to_string_lossy().replace('/', "\\").to_lowercase()
}

fn is_ignored_here_directory(name: &str) -> bool {
    let lower = name.to_lowercase();
    if lower.starts_with('.') || lower.starts_with('$') {
        return true;
    }
    HERE_IGNORED_DIRS.contains(&lower.as_str())
        || lower.starts_with("dist-")
        || lower.starts_with("build-")
}

#[cfg(unix)]
fn is_executable_file(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path)
        .map(|meta| meta.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn is_executable_file(_path: &Path) -> bool {
    // Windows no tiene bit de ejecución: lo que decide es la extensión, que ya
    // se ha mirado antes de llegar aquí.
    false
}

/// En «Aquí», el código fuente solo se ofrece si parece pensado para lanzarse:
/// trae shebang, tiene el bit de ejecución, está declarado en `package.json` o
/// vive en una carpeta de herramientas.
fn has_run_intent(
    full: &Path,
    root: &Path,
    has_shebang: bool,
    declared_bins: &HashSet<String>,
) -> bool {
    if has_shebang || is_executable_file(full) {
        return true;
    }
    if declared_bins.contains(&normalized_key(full)) {
        return true;
    }
    let Some(parent) = full.parent() else {
        return false;
    };
    relative_segments(root, parent)
        .iter()
        .any(|segment| RUNTIME_SCRIPT_DIRS.contains(&segment.as_str()))
}

fn relative_segments(root: &Path, dir: &Path) -> Vec<String> {
    dir.strip_prefix(root)
        .unwrap_or(dir)
        .components()
        .map(|part| part.as_os_str().to_string_lossy().to_lowercase())
        .collect()
}

fn extension_of(name: &str) -> String {
    let lower = name.to_lowercase();
    for compound in [".pkg.tar.zst", ".pkg.tar.xz"] {
        if lower.ends_with(compound) {
            return compound.to_string();
        }
    }
    match name.rfind('.') {
        // Un archivo que empieza por punto (.gitignore) no tiene extensión.
        Some(0) | None => String::new(),
        Some(index) => name[index..].to_lowercase(),
    }
}

/// Si el archivo empieza por `#!`, sea cual sea su intérprete.
fn starts_with_shebang(full: &Path) -> bool {
    let mut start = [0u8; 2];
    std::fs::File::open(full)
        .and_then(|mut file| file.read_exact(&mut start))
        .is_ok_and(|()| &start == b"#!")
}

/// Lo que es un archivo, sin saber aún de qué carpeta sale.
struct Descriptor {
    entry: ScriptEntry,
    is_source: bool,
    has_shebang: bool,
}

/// `None` si el panel no conoce ese archivo o su casilla no está en `wanted`
/// (sin `wanted`, valen todas).
fn describe(
    full: &Path,
    name: String,
    types: &FileTypes,
    wanted: Option<&[String]>,
) -> Option<Descriptor> {
    let is_wanted = |id: &str| wanted.map_or(true, |wanted| wanted.iter().any(|one| one == id));
    let ext = extension_of(&name);
    let entry = |category: &str, kind, interpreter: Option<&str>, runnable, openable| ScriptEntry {
        hint: sensitive_hint(&name),
        name: name.clone(),
        ext: ext.clone(),
        kind,
        category: category.to_string(),
        interpreter: interpreter.map(str::to_string),
        runnable,
        openable,
        path: full.to_string_lossy().to_string(),
        rel_dir: String::new(),
        source: String::new(),
    };
    if ext.is_empty() {
        // Sin extensión manda el shebang: es de la casilla de su intérprete.
        if let Some((kind, interpreter)) = read_shebang(full) {
            let (of, _) = EXT_INTERPRETERS
                .iter()
                .find(|(_, candidate)| *candidate == interpreter)?;
            let known = types.known(of).filter(|known| is_wanted(&known.type_id))?;
            return Some(Descriptor {
                entry: entry(&known.type_id, kind, Some(interpreter), true, false),
                is_source: known.is_source,
                has_shebang: true,
            });
        }
        // Un archivo sin extensión y con el bit de ejecución es un programa,
        // pero solo se mira si se piden: en una carpeta Unix cualquiera habría
        // cientos.
        return (is_wanted(BINARIES) && is_executable_file(full)).then(|| Descriptor {
            entry: entry(BINARIES, ScriptType::Program, None, true, false),
            is_source: false,
            has_shebang: false,
        });
    }
    let known = types
        .known(&ext)
        .filter(|known| is_wanted(&known.type_id))?;
    // El shebang puede corregir el intérprete de la extensión, y en el código
    // fuente dice que se lanza. Abrir también cada imagen o cada base de datos
    // sería leer disco para nada en carpetas grandes.
    let default_interpreter = interpreter_for_ext(&ext);
    let shebang = default_interpreter
        .filter(|_| known.kind != ScriptType::Java)
        .and_then(|_| read_shebang(full));
    let interpreter = shebang.map(|(_, bin)| bin).or(default_interpreter);
    Some(Descriptor {
        entry: entry(
            &known.type_id,
            known.kind,
            interpreter,
            known.runnable,
            known.openable,
        ),
        is_source: known.is_source,
        has_shebang: shebang.is_some() || (known.is_source && starts_with_shebang(full)),
    })
}

fn walk(
    dir: &Path,
    depth: u32,
    max_depth: u32,
    results: &mut Vec<ScriptEntry>,
    walk: &mut Walk<'_>,
) {
    if depth > max_depth || results.len() >= walk.max_results || walk.stop.is_some() {
        return;
    }
    if is_cancelled(walk) {
        walk.stop = Some(StopReason::Cancelled);
        return;
    }
    if walk.scope == Scope::Here {
        if walk.visited >= walk.max_directories {
            walk.stop = Some(StopReason::Directories);
            return;
        }
        if walk
            .deadline
            .is_some_and(|deadline| Instant::now() > deadline)
        {
            walk.stop = Some(StopReason::Time);
            return;
        }
        walk.visited += 1;
    }

    let Ok(entries) = std::fs::read_dir(dir) else {
        if walk.scope == Scope::Here {
            walk.skipped += 1;
        }
        return;
    };

    let mut children: Vec<PathBuf> = Vec::new();
    for entry in entries.filter_map(Result::ok) {
        if is_cancelled(walk) {
            walk.stop = Some(StopReason::Cancelled);
            break;
        }
        // El límite de tiempo no debe depender de que la carpeta actual tenga
        // pocas entradas. Una carpeta como ~/Descargas puede contener miles
        // de archivos y, si solo comprobamos el reloj al cambiar de carpeta,
        // un escaneo "rápido" acaba bloqueado varios segundos.
        if walk.scope == Scope::Here
            && walk
                .deadline
                .is_some_and(|deadline| Instant::now() > deadline)
        {
            walk.stop = Some(StopReason::Time);
            break;
        }
        if results.len() >= walk.max_results {
            break;
        }
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        // No se siguen enlaces simbólicos ni junctions: evita bucles infinitos.
        if file_type.is_symlink() {
            continue;
        }
        let full = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();

        if file_type.is_dir() {
            if walk.scope == Scope::Here && is_ignored_here_directory(&name) {
                continue;
            }
            children.push(full);
            continue;
        }
        if !file_type.is_file() {
            continue;
        }

        let Some(found) = describe(&full, name, walk.types, Some(walk.wanted)) else {
            continue;
        };
        // «Aquí» es el lugar de acciones ejecutables del proyecto. Los
        // recursos (HTML, JSON, imágenes, etc.) sí pertenecen a la Biblioteca
        // cuando se marca su casilla, pero no deben convertir cada archivo de
        // configuración del proyecto en una acción rápida.
        if walk.scope == Scope::Here && !found.entry.runnable {
            continue;
        }
        if walk.scope == Scope::Here
            && found.is_source
            && !has_run_intent(&full, &walk.root, found.has_shebang, &walk.declared_bins)
        {
            continue;
        }

        let rel_dir = dir
            .strip_prefix(&walk.root)
            .unwrap_or(Path::new(""))
            .to_string_lossy()
            .replace('\\', "/");
        results.push(ScriptEntry {
            rel_dir,
            source: walk.source.clone(),
            ..found.entry
        });
    }

    for child in children {
        walk_recurse(&child, depth + 1, max_depth, results, walk);
    }
}

fn walk_recurse(
    dir: &Path,
    depth: u32,
    max_depth: u32,
    results: &mut Vec<ScriptEntry>,
    state: &mut Walk<'_>,
) {
    walk(dir, depth, max_depth, results, state);
}

pub struct ScanOptions<'a> {
    pub scope: Scope,
    pub types: &'a FileTypes,
    /// Las casillas marcadas.
    pub wanted: &'a [String],
    pub max_depth: u32,
    pub source: String,
    /// Token compartido por el coordinador de escaneos. Si cambia mientras se
    /// recorre el árbol, esta petición deja paso a la más reciente.
    pub cancel_generation: Option<(Arc<AtomicU64>, u64)>,
}

/// Lista los scripts reconocibles de una carpeta.
pub fn list_scripts(dir: &Path, options: &ScanOptions<'_>) -> ScanResult {
    let here = options.scope == Scope::Here;
    let mut state = Walk {
        scope: options.scope,
        types: options.types,
        wanted: options.wanted,
        max_results: if here { MAX_HERE_SCRIPTS } else { usize::MAX },
        max_directories: if here {
            MAX_HERE_DIRECTORIES
        } else {
            usize::MAX
        },
        deadline: here.then(|| Instant::now() + MAX_HERE_SCAN),
        visited: 0,
        skipped: 0,
        stop: None,
        declared_bins: if here {
            declared_bin_paths(dir)
        } else {
            HashSet::new()
        },
        root: dir.to_path_buf(),
        source: options.source.clone(),
        cancel_generation: options.cancel_generation.clone(),
    };

    let mut results = Vec::new();
    walk(dir, 0, options.max_depth, &mut results, &mut state);
    results.sort_by_key(|script| script.name.to_lowercase());

    let stop_reason = state.stop.or_else(|| {
        (results.len() >= state.max_results && state.max_results != usize::MAX)
            .then_some(StopReason::Results)
    });
    ScanResult {
        scripts: results,
        info: ScanInfo {
            depth: options.max_depth,
            visited_directories: state.visited,
            skipped_directories: state.skipped,
            stop_reason,
        },
    }
}

/// Describe UN archivo suelto, sin escanear su carpeta.
///
/// Es lo que necesitan los scripts anclados: se guardan por ruta, y al abrir el
/// panel hay que reconstruir su entrada sin recorrer la biblioteca entera.
/// `None` si el archivo ya no está o no es algo que la app sepa lanzar.
///
/// `rel_dir` sale del nombre de su carpeta y no de una raíz escaneada, que aquí
/// no existe: es lo que permite seguir agrupando los anclados por carpeta.
pub fn describe_path(path: &Path, types: &FileTypes) -> Option<ScriptEntry> {
    if !path.is_file() {
        return None;
    }
    let name = path.file_name()?.to_string_lossy().to_string();
    // Todas las casillas: un anclado no debe desaparecer porque el filtro
    // activo del panel no incluya su tipo.
    let found = describe(path, name, types, None)?;
    Some(ScriptEntry {
        rel_dir: path
            .parent()
            .and_then(|dir| dir.file_name())
            .map(|nombre| nombre.to_string_lossy().to_string())
            .unwrap_or_default(),
        source: "Scripts".to_string(),
        ..found.entry
    })
}

/// Enumera exclusivamente la carpeta de Biblioteca elegida por el usuario. Las
/// utilidades no se importan ni se etiquetan como contenido de fábrica: cada
/// persona construye su biblioteca desde una carpeta que haya elegido.
pub fn list_all_scripts(
    user_scripts_dir: &Path,
    types: &FileTypes,
    wanted: &[String],
) -> Vec<ScriptEntry> {
    list_scripts(
        user_scripts_dir,
        &ScanOptions {
            scope: Scope::Library,
            types,
            wanted,
            max_depth: DEFAULT_HERE_DEPTH,
            source: "scripts".to_string(),
            cancel_generation: None,
        },
    )
    .scripts
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn write(dir: &Path, name: &str, body: &str) -> PathBuf {
        std::fs::create_dir_all(dir).unwrap();
        let file = dir.join(name);
        std::fs::File::create(&file)
            .unwrap()
            .write_all(body.as_bytes())
            .unwrap();
        file
    }

    fn types() -> FileTypes {
        FileTypes::new(cfg!(windows), "mio=mio {file}", &|_, text| text.to_string())
    }

    fn scan(dir: &Path, scope: Scope, wanted: &[&str], max_depth: u32) -> ScanResult {
        let types = types();
        let wanted: Vec<String> = match wanted {
            ["*"] => types.all_ids(),
            ids => ids.iter().map(|id| id.to_string()).collect(),
        };
        list_scripts(
            dir,
            &ScanOptions {
                scope,
                types: &types,
                wanted: &wanted,
                max_depth,
                source: "scripts".into(),
                cancel_generation: None,
            },
        )
    }

    fn library(dir: &Path) -> Vec<ScriptEntry> {
        let wanted = ["sh", "bash", "zsh", "ps1", "js"];
        scan(dir, Scope::Library, &wanted, DEFAULT_HERE_DEPTH).scripts
    }

    /// Los nombres de lo que ofrece «Aquí» con todo marcado.
    fn here(dir: &Path, max_depth: u32) -> Vec<String> {
        names(&scan(dir, Scope::Here, &["*"], max_depth).scripts)
    }

    fn names(found: &[ScriptEntry]) -> Vec<String> {
        found.iter().map(|script| script.name.clone()).collect()
    }

    #[test]
    fn se_reconocen_los_scripts_por_extension() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "uno.ps1", "");
        write(dir.path(), "dos.sh", "");
        write(dir.path(), "notas.txt", "");

        let found = library(dir.path());
        let nombres: Vec<&str> = found.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(nombres, vec!["dos.sh", "uno.ps1"]);
        assert_eq!(found[1].kind, ScriptType::Powershell);
        assert_eq!(found[0].interpreter.as_deref(), Some("sh"));
    }

    #[test]
    fn un_archivo_sin_extension_depende_de_su_shebang() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "desplegar", "#!/usr/bin/env bash\necho hola\n");
        write(dir.path(), "datos", "solo texto\n");

        let found = library(dir.path());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "desplegar");
        assert_eq!(found[0].kind, ScriptType::Shell);
        assert_eq!(found[0].interpreter.as_deref(), Some("bash"));
    }

    #[test]
    fn el_shebang_manda_sobre_el_interprete_por_defecto_de_la_extension() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "raro.sh", "#!/usr/bin/zsh\n");
        let found = library(dir.path());
        assert_eq!(found[0].interpreter.as_deref(), Some("zsh"));
    }

    #[test]
    fn una_palabra_del_shebang_no_coincide_a_medias() {
        assert!(contains_word("#!/bin/bash", "bash", false));
        assert!(!contains_word("#!/bin/bashful", "bash", false));
        assert!(!contains_word("#!/bin/shell", "sh", false));
    }

    #[test]
    fn el_shebang_de_python_admite_su_numero_de_version() {
        assert!(contains_word("#!/usr/bin/env python3 -u", "python", true));
        assert!(contains_word("#!/usr/bin/python", "python", true));
        // Sin permiso de versión, el número lo invalida.
        assert!(!contains_word("#!/usr/bin/python3", "python", false));
        // Y el permiso no llega hasta convertir cualquier sufijo en válido.
        assert!(!contains_word("#!/usr/bin/pythonista", "python", true));
    }

    #[test]
    fn se_baja_por_las_subcarpetas_hasta_la_profundidad_pedida() {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("a"), "hondo.sh", "");
        write(
            &dir.path().join("a").join("b").join("c").join("d"),
            "muy-hondo.sh",
            "",
        );

        let found = library(dir.path());
        let nombres: Vec<&str> = found.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(nombres, vec!["hondo.sh"]);
        assert_eq!(found[0].rel_dir, "a");
    }

    #[test]
    fn los_recursos_solo_salen_si_se_piden() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "foto.png", "");
        write(dir.path(), "guion.sh", "");

        assert_eq!(library(dir.path()).len(), 1);

        let con_imagenes = scan(dir.path(), Scope::Library, &["sh", "media-images"], 1);
        assert_eq!(con_imagenes.scripts.len(), 2);
        let foto = con_imagenes
            .scripts
            .iter()
            .find(|s| s.name == "foto.png")
            .unwrap();
        assert!(foto.openable);
        assert!(!foto.runnable);
    }

    #[test]
    fn aqui_esquiva_los_arboles_de_dependencias() {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("node_modules").join("x"), "malo.sh", "");
        write(&dir.path().join("target"), "tambien-malo.sh", "");
        write(dir.path(), "bueno.sh", "");

        assert_eq!(here(dir.path(), 5), ["bueno.sh"]);
    }

    #[test]
    fn en_aqui_un_js_suelto_no_se_ofrece_pero_uno_de_scripts_si() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "indice.js", "module.exports = {}\n");
        write(&dir.path().join("scripts"), "build.js", "console.log(1)\n");

        assert_eq!(here(dir.path(), 3), ["build.js"]);
    }

    #[test]
    fn en_aqui_un_js_con_shebang_si_se_ofrece() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "cli.js", "#!/usr/bin/env node\n");
        assert_eq!(here(dir.path(), 1), ["cli.js"]);
    }

    #[test]
    fn en_aqui_manda_lo_declarado_en_package_json() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "package.json",
            r#"{"bin":{"mitool":"herramienta.js"}}"#,
        );
        write(dir.path(), "herramienta.js", "console.log(1)\n");
        write(dir.path(), "otro.js", "console.log(2)\n");

        assert_eq!(here(dir.path(), 1), ["herramienta.js"]);
    }

    /// En un proyecto de Rust, Go o Java todo son fuentes: solo se ofrece lo que
    /// está en una carpeta de herramientas o trae shebang.
    #[test]
    fn en_aqui_las_fuentes_de_un_proyecto_no_se_ofrecen_y_sus_herramientas_si() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for name in ["main.rs", "main.go", "App.java", "app.db", "reglas.mk"] {
            write(&root.join("src"), name, "");
        }
        write(&root.join("tools"), "generar.rs", "fn main() {}\n");
        write(&root.join("scripts"), "informe.sql", "select 1;\n");
        write(root, "calculo.jl", "#!/usr/bin/env julia\nprintln(1)\n");
        assert_eq!(here(root, 3), ["calculo.jl", "generar.rs", "informe.sql"]);
        // En la Biblioteca salen todas: es una carpeta elegida a propósito.
        let all = scan(root, Scope::Library, &["*"], 3).scripts;
        assert_eq!(all.len(), 8, "{:?}", names(&all));
    }

    /// Lo que no es código fuente se ofrece donde esté, como un `.sh`.
    #[test]
    fn en_aqui_las_otras_shells_las_maquinas_y_las_del_usuario_salen_siempre() {
        let dir = tempfile::tempdir().unwrap();
        for name in [
            "a.nu", "b.xsh", "c.elv", "d.mysh", "e.vbox", "f.mio", "g.jar",
        ] {
            write(dir.path(), name, "");
        }
        // Un recurso no es una acción: se queda en la Biblioteca.
        write(dir.path(), "h.png", "");
        write(dir.path(), "i.mysql", "");
        assert_eq!(
            here(dir.path(), 0),
            ["a.nu", "b.xsh", "c.elv", "d.mysh", "e.vbox", "f.mio", "g.jar"]
        );
    }

    #[test]
    fn solo_sale_lo_de_las_casillas_marcadas() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["a.rs", "b.go", "c.pyw", "d.phar", "e.mts", "f.psd1"] {
            write(dir.path(), name, "");
        }
        let with = |ids: &[&str]| names(&scan(dir.path(), Scope::Library, ids, 0).scripts);
        assert_eq!(with(&["rs"]), ["a.rs"]);
        assert_eq!(with(&["py", "php", "ts"]), ["c.pyw", "d.phar", "e.mts"]);
        assert_eq!(with(&["ps1", "go"]), ["b.go", "f.psd1"]);
        assert!(with(&[]).is_empty());
    }

    #[test]
    fn un_archivo_sin_extension_es_de_la_casilla_de_su_interprete() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "desplegar", "#!/usr/bin/env bash\n");
        write(dir.path(), "limpiar", "#!/usr/bin/env python3\n");
        let found = scan(dir.path(), Scope::Here, &["py"], 0).scripts;
        assert_eq!(names(&found), ["limpiar"]);
        assert_eq!(found[0].category, "py");
        assert_eq!(found[0].kind, ScriptType::Python);
        assert_eq!(
            names(&scan(dir.path(), Scope::Here, &["bash"], 0).scripts),
            ["desplegar"]
        );
    }

    #[test]
    fn un_archivo_suelto_se_describe_como_en_el_escaneo() {
        let dir = tempfile::tempdir().unwrap();
        let types = types();
        for name in ["a.rs", "b.PS1", "c.pkg.tar.zst", "d.mio", "e.db"] {
            let path = write(dir.path(), name, "");
            let alone = describe_path(&path, &types).unwrap_or_else(|| panic!("{name}"));
            let found = scan(dir.path(), Scope::Library, &["*"], 0).scripts;
            let scanned = found.iter().find(|script| script.name == name).unwrap();
            assert_eq!(
                (&alone.ext, alone.kind),
                (&scanned.ext, scanned.kind),
                "{name}"
            );
            assert_eq!(alone.category, scanned.category, "{name}");
            assert_eq!(
                (alone.runnable, alone.openable),
                (scanned.runnable, scanned.openable),
                "{name}"
            );
        }
        assert_eq!(describe_path(&write(dir.path(), "x.txt", ""), &types), None);
        assert_eq!(describe_path(&dir.path().join("no-esta.rs"), &types), None);
    }

    #[test]
    fn la_biblioteca_no_aplica_las_exclusiones_de_aqui() {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("dist"), "empaquetar.sh", "");
        write(dir.path(), "suelto.js", "");

        let nombres: Vec<String> = library(dir.path()).iter().map(|s| s.name.clone()).collect();
        assert!(nombres.contains(&"empaquetar.sh".to_string()));
        assert!(nombres.contains(&"suelto.js".to_string()));
    }

    #[test]
    fn la_biblioteca_total_solo_enumera_la_carpeta_elegida() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "personal.cmd", "@echo off\r\n");

        let types = types();
        let found = list_all_scripts(dir.path(), &types, &types.all_ids());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "personal.cmd");
        assert_eq!(found[0].source, "scripts");
    }

    #[test]
    fn la_profundidad_de_aqui_se_recorta_al_rango_valido() {
        assert_eq!(normalize_here_depth(None, 3), 3);
        assert_eq!(normalize_here_depth(Some(-2), 3), MIN_HERE_DEPTH);
        assert_eq!(normalize_here_depth(Some(99), 3), MAX_HERE_DEPTH);
        assert_eq!(normalize_here_depth(Some(4), 3), 4);
    }

    #[test]
    fn una_carpeta_que_no_existe_no_da_error() {
        let found = library(Path::new("/carpeta/que/no/existe/lterminal"));
        assert!(found.is_empty());
    }

    #[test]
    fn el_escaneo_informa_de_lo_que_ha_recorrido() {
        let dir = tempfile::tempdir().unwrap();
        write(&dir.path().join("a"), "x.sh", "");
        let result = scan(dir.path(), Scope::Here, &["*"], 2);
        assert_eq!(result.info.depth, 2);
        assert!(result.info.visited_directories >= 2);
        assert_eq!(result.info.stop_reason, None);
    }

    #[test]
    fn una_peticion_antigua_se_cancela_antes_de_devolver_resultados() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "script.sh", "#!/bin/sh\n");
        let generation = Arc::new(AtomicU64::new(2));
        let types = types();
        let result = list_scripts(
            dir.path(),
            &ScanOptions {
                scope: Scope::Here,
                types: &types,
                wanted: &types.all_ids(),
                max_depth: 2,
                source: "here".into(),
                cancel_generation: Some((generation, 1)),
            },
        );
        assert_eq!(result.info.stop_reason, Some(StopReason::Cancelled));
        assert!(result.scripts.is_empty());
    }

    #[test]
    fn un_script_sensible_conocido_llega_con_su_aviso() {
        assert!(sensitive_hint("WinSlim_Defender_Off.vbs")
            .unwrap()
            .contains("Defender"));
        assert_eq!(sensitive_hint("cualquiera.vbs"), None);
    }

    #[test]
    fn los_archivos_ocultos_no_se_toman_por_extension() {
        assert_eq!(extension_of(".gitignore"), "");
        assert_eq!(extension_of("script.SH"), ".sh");
        assert_eq!(extension_of("editor.pkg.tar.zst"), ".pkg.tar.zst");
        assert_eq!(extension_of("sin_punto"), "");
    }
}
