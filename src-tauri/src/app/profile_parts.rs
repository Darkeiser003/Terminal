//! Perfiles portables por partes (20-12, Romen: «modularizar los perfiles…
//! que guardara un perfil, y que el usuario elija qué guardará: ajustes
//! (global o de forma más concreta), programas (ofreciendo autoinstalar todos
//! los programas que ya tenías instalados), proyectos (GitHub), biblioteca
//! (scripts)»).
//!
//! Un perfil de la versión 2 dice qué partes lleva (`parts`) y solo trae
//! esas. Al importarlo se elige cuáles restaurar. Los de la versión 1 (solo
//! ajustes y plugins) se siguen leyendo igual.
//!
//! Aquí están las piezas sin efectos (qué entra en cada parte y cómo se
//! restaura), con sus tests; `commands.rs` las junta con el disco, el
//! catálogo y los ajustes.

use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// Las partes de un perfil, en el orden en que se enseñan.
pub const PROFILE_PARTS: [&str; 5] = ["settings", "plugins", "programs", "projects", "library"];

/// De fábrica se guardan todas.
pub const PROFILE_PARTS_DEFAULT: &str = "settings,plugins,programs,projects,library";

/// Versión del documento que se escribe ahora; se leen la 1 y la 2.
pub const SCHEMA_VERSION: u64 = 2;

/// Las partes válidas de un texto «a,b,c», sin repetir y en el orden de
/// [`PROFILE_PARTS`]. Sin ninguna válida, las de fábrica: un perfil vacío no
/// sirve para nada.
pub fn parts_text(value: &str) -> String {
    let wanted: HashSet<String> = value
        .split(',')
        .map(|part| part.trim().to_ascii_lowercase())
        .collect();
    let kept: Vec<&str> = PROFILE_PARTS
        .iter()
        .copied()
        .filter(|part| wanted.contains(*part))
        .collect();
    if kept.is_empty() {
        PROFILE_PARTS_DEFAULT.to_string()
    } else {
        kept.join(",")
    }
}

pub fn parts_list(value: &str) -> Vec<String> {
    parts_text(value).split(',').map(str::to_string).collect()
}

/// Las claves de ajustes elegidas (`profileSettingsKeys`): solo las que son
/// preferencias, sin repetir. Vacío = todas.
pub fn settings_keys_text(value: &str, known: &[String]) -> String {
    let mut seen = HashSet::new();
    value
        .split(',')
        .map(str::trim)
        .filter(|key| known.iter().any(|known| known == key))
        .filter(|key| seen.insert(key.to_string()))
        .take(400)
        .collect::<Vec<_>>()
        .join(",")
}

/// Las partes que trae un documento. Uno de la versión 1 trae ajustes y,
/// si los tiene, plugins.
pub fn parts_in(document: &Value) -> Vec<String> {
    if let Some(parts) = document.get("parts").and_then(Value::as_array) {
        let listed: Vec<&str> = parts.iter().filter_map(Value::as_str).collect();
        return PROFILE_PARTS
            .iter()
            .filter(|part| listed.contains(part))
            .filter(|part| document.get(part_field(part)).is_some())
            .map(|part| part.to_string())
            .collect();
    }
    let mut found = Vec::new();
    if document.get("preferences").is_some() {
        found.push("settings".to_string());
    }
    if document.get("plugins").is_some() {
        found.push("plugins".to_string());
    }
    found
}

/// El campo del documento donde va cada parte.
pub fn part_field(part: &str) -> &'static str {
    match part {
        "settings" => "preferences",
        "plugins" => "plugins",
        "programs" => "programs",
        "projects" => "projects",
        _ => "library",
    }
}

/// Los ajustes que se guardan: todos, o solo `keys` si se eligieron.
pub fn settings_subset(all: Value, keys: &[String]) -> Value {
    match all {
        Value::Object(map) if !keys.is_empty() => Value::Object(
            map.into_iter()
                .filter(|(key, _)| keys.iter().any(|wanted| wanted == key))
                .collect(),
        ),
        other => other,
    }
}

/// El cambio que se guarda al restaurar los ajustes: solo las claves que
/// trae el perfil (y, si se piden, solo esas), validadas junto a las de
/// ahora. Antes un perfil sustituía todo: una clave que no traía volvía a
/// la de fábrica.
pub fn settings_patch(
    current: &Map<String, Value>,
    from_profile: &Value,
    only: &[String],
    sanitize: impl Fn(&Value) -> Value,
) -> Map<String, Value> {
    let Value::Object(incoming) = from_profile else {
        return Map::new();
    };
    let chosen: Map<String, Value> = incoming
        .iter()
        .filter(|(key, _)| only.is_empty() || only.iter().any(|wanted| wanted == *key))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    let mut merged = current.clone();
    merged.extend(chosen.clone());
    let Value::Object(sanitized) = sanitize(&Value::Object(merged)) else {
        return Map::new();
    };
    sanitized
        .into_iter()
        .filter(|(key, _)| chosen.contains_key(key))
        .collect()
}

// ---- Programas ----

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgramsPart {
    /// Acciones «Instalar» del catálogo que estaban instaladas.
    pub installed: Vec<String>,
}

/// Ids de acción válidos (los del catálogo: letras, cifras, `-`, `_`, `.`).
pub fn clean_action_ids(ids: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut kept: Vec<String> = ids
        .into_iter()
        .filter(|id| {
            !id.is_empty()
                && id.len() <= 120
                && id
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        })
        .filter(|id| seen.insert(id.clone()))
        .take(2000)
        .collect();
    kept.sort();
    kept
}

// ---- Proyectos ----

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectsPart {
    pub pinned_owners: Vec<String>,
    pub pinned_repos: Vec<String>,
    /// Los repositorios que estaban descargados o importados (`propietario/
    /// nombre`). Las rutas no viajan: en otro equipo no existen.
    pub repositories: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectsRestore {
    pub owners_added: usize,
    pub repos_added: usize,
    /// Repositorios del perfil que aquí no están descargados: se anclan para
    /// clonarlos desde Proyectos con un clic.
    pub to_clone: Vec<String>,
}

fn add_missing(list: &mut Vec<String>, value: &str) -> bool {
    if list.iter().any(|item| item.eq_ignore_ascii_case(value)) {
        return false;
    }
    list.push(value.to_string());
    true
}

/// Los anclados de después: los de ahora más los del perfil (sin quitar
/// ninguno) y, anclados también, los repositorios que estaban descargados y
/// aquí no lo están. `valid_owner` y `valid_repo` validan como Proyectos.
pub fn merge_projects(
    owners: &[String],
    repos: &[String],
    part: &ProjectsPart,
    local: &[String],
    valid_owner: impl Fn(&str) -> bool,
    valid_repo: impl Fn(&str) -> Option<String>,
) -> (Vec<String>, Vec<String>, ProjectsRestore) {
    let mut owners = owners.to_vec();
    let mut repos = repos.to_vec();
    let mut restore = ProjectsRestore::default();
    for owner in part.pinned_owners.iter().filter(|owner| valid_owner(owner)) {
        if add_missing(&mut owners, owner) {
            restore.owners_added += 1;
        }
    }
    for repo in part.pinned_repos.iter().filter_map(|repo| valid_repo(repo)) {
        if add_missing(&mut repos, &repo) {
            restore.repos_added += 1;
        }
    }
    for repo in part.repositories.iter().filter_map(|repo| valid_repo(repo)) {
        if local.iter().any(|item| item.eq_ignore_ascii_case(&repo)) {
            continue;
        }
        if add_missing(&mut repos, &repo) {
            restore.repos_added += 1;
        }
        if !restore
            .to_clone
            .iter()
            .any(|item| item.eq_ignore_ascii_case(&repo))
        {
            restore.to_clone.push(repo);
        }
    }
    (owners, repos, restore)
}

// ---- Biblioteca ----

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryFile {
    /// Ruta dentro de la Biblioteca, con `/`.
    pub path: String,
    pub content: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryPart {
    pub files: Vec<LibraryFile>,
    /// Lo que no se guardó: binarios, demasiado grandes o por encima del total.
    #[serde(default)]
    pub skipped: Vec<String>,
}

pub const LIBRARY_FILE_MAX: u64 = 512 * 1024;
pub const LIBRARY_TOTAL_MAX: usize = 8 * 1024 * 1024;
const LIBRARY_FILES_MAX: usize = 2000;
const LIBRARY_DEPTH_MAX: usize = 12;
/// Carpetas que no son scripts del usuario.
const LIBRARY_SKIP_DIRS: [&str; 5] = [".git", "node_modules", "__pycache__", ".venv", "target"];

/// Una ruta relativa segura dentro de la Biblioteca: sin raíz, sin `..`, sin
/// unidades ni nombres vacíos.
pub fn safe_library_path(path: &str) -> Option<PathBuf> {
    if path.is_empty() || path.len() > 400 || path.contains(':') || path.contains('\\') {
        return None;
    }
    let candidate = Path::new(path);
    let mut clean = PathBuf::new();
    for component in candidate.components() {
        match component {
            Component::Normal(part) => clean.push(part),
            _ => return None,
        }
    }
    (!clean.as_os_str().is_empty()).then_some(clean)
}

/// Los scripts de la Biblioteca que se pueden guardar en un perfil: texto
/// UTF-8 sin bytes nulos, de hasta 512 KiB cada uno y 8 MiB en total.
pub fn collect_library(root: &Path) -> LibraryPart {
    let mut part = LibraryPart::default();
    let mut total = 0usize;
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    let mut found: Vec<PathBuf> = Vec::new();
    while let Some((dir, depth)) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_symlink() {
                continue;
            }
            if kind.is_dir() {
                let name = entry.file_name().to_string_lossy().to_string();
                if depth < LIBRARY_DEPTH_MAX && !LIBRARY_SKIP_DIRS.contains(&name.as_str()) {
                    stack.push((path, depth + 1));
                }
            } else if kind.is_file() {
                found.push(path);
            }
        }
    }
    found.sort();
    for path in found {
        let Ok(relative) = path.strip_prefix(root) else {
            continue;
        };
        let name = relative
            .components()
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/");
        if part.files.len() >= LIBRARY_FILES_MAX {
            part.skipped.push(name);
            continue;
        }
        let size = std::fs::metadata(&path)
            .map(|meta| meta.len())
            .unwrap_or(u64::MAX);
        if size > LIBRARY_FILE_MAX || total + size as usize > LIBRARY_TOTAL_MAX {
            part.skipped.push(name);
            continue;
        }
        match std::fs::read(&path)
            .ok()
            .and_then(|bytes| String::from_utf8(bytes).ok())
        {
            Some(content) if !content.contains('\0') => {
                total += content.len();
                part.files.push(LibraryFile {
                    path: name,
                    content,
                });
            }
            _ => part.skipped.push(name),
        }
    }
    part
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryRestore {
    pub written: usize,
    /// Ya estaban, iguales.
    pub unchanged: usize,
    /// Había otro distinto con ese nombre: el del perfil se guarda al lado,
    /// como `<nombre>.perfil.<ext>`; no se pisa nada.
    pub renamed: Vec<String>,
    pub rejected: Vec<String>,
}

/// Los nombres de al lado de `target` para un script del perfil cuyo nombre
/// ya está ocupado: `<nombre>.perfil.<ext>`, `<nombre>.perfil-2.<ext>`…
fn beside_names(target: &Path) -> Vec<PathBuf> {
    let stem = target
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    let extension = target
        .extension()
        .map(|ext| format!(".{}", ext.to_string_lossy()))
        .unwrap_or_default();
    let parent = target.parent().map(Path::to_path_buf).unwrap_or_default();
    std::iter::once(parent.join(format!("{stem}.perfil{extension}")))
        .chain((2..1000).map(|index| parent.join(format!("{stem}.perfil-{index}{extension}"))))
        .collect()
}

/// Escribe los scripts del perfil en la Biblioteca sin pisar ninguno.
pub fn restore_library(root: &Path, part: &LibraryPart) -> LibraryRestore {
    let mut restore = LibraryRestore::default();
    for file in part.files.iter().take(LIBRARY_FILES_MAX) {
        let Some(relative) = safe_library_path(&file.path) else {
            restore.rejected.push(file.path.clone());
            continue;
        };
        if file.content.len() as u64 > LIBRARY_FILE_MAX {
            restore.rejected.push(file.path.clone());
            continue;
        }
        let target = root.join(&relative);
        // Ya está, en su sitio o al lado de una importación anterior: no se
        // vuelve a escribir (importar dos veces no deja copias de más).
        let same = |path: &Path| {
            std::fs::read(path).is_ok_and(|existing| existing == file.content.as_bytes())
        };
        if same(&target)
            || beside_names(&target)
                .iter()
                .take_while(|path| path.exists())
                .any(|path| same(path))
        {
            restore.unchanged += 1;
            continue;
        }
        let destination = if target.exists() {
            match beside_names(&target)
                .into_iter()
                .find(|path| !path.exists())
            {
                Some(free) => free,
                None => {
                    restore.rejected.push(file.path.clone());
                    continue;
                }
            }
        } else {
            target
        };
        let written = destination
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|_| std::fs::write(&destination, &file.content));
        match written {
            Ok(()) if destination == root.join(&relative) => restore.written += 1,
            Ok(()) => {
                restore.written += 1;
                restore.renamed.push(file.path.clone());
            }
            Err(_) => restore.rejected.push(file.path.clone()),
        }
    }
    restore
}

/// Cuánto trae cada parte, para enseñarlo antes de importar.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileSummary {
    pub schema_version: u64,
    pub parts: Vec<String>,
    pub settings: usize,
    pub plugins: usize,
    pub programs: usize,
    pub pinned: usize,
    pub repositories: usize,
    pub library: usize,
}

pub fn summarize(document: &Value) -> ProfileSummary {
    let count = |value: Option<&Value>| match value {
        Some(Value::Array(items)) => items.len(),
        Some(Value::Object(map)) => map.len(),
        _ => 0,
    };
    let projects: ProjectsPart = document
        .get("projects")
        .and_then(|value| serde_json::from_value(value.clone()).ok())
        .unwrap_or_default();
    ProfileSummary {
        schema_version: document
            .get("schemaVersion")
            .and_then(Value::as_u64)
            .unwrap_or(1),
        parts: parts_in(document),
        settings: count(document.get("preferences")),
        plugins: count(document.get("plugins")),
        programs: count(document.pointer("/programs/installed")),
        pinned: projects.pinned_owners.len() + projects.pinned_repos.len(),
        repositories: projects.repositories.len(),
        library: count(document.pointer("/library/files")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn las_partes_se_ordenan_y_sin_ninguna_valida_son_todas() {
        assert_eq!(
            parts_text("library, settings,library,nada"),
            "settings,library"
        );
        assert_eq!(parts_text(""), PROFILE_PARTS_DEFAULT);
        assert_eq!(parts_text("nada"), PROFILE_PARTS_DEFAULT);
        assert_eq!(parts_list("PROJECTS"), vec!["projects".to_string()]);
    }

    #[test]
    fn las_claves_de_ajustes_elegidas_solo_valen_si_son_ajustes() {
        let known = vec!["themeId".to_string(), "copyOnSelect".to_string()];
        assert_eq!(
            settings_keys_text("copyOnSelect, nada,themeId,copyOnSelect", &known),
            "copyOnSelect,themeId"
        );
        assert_eq!(settings_keys_text("", &known), "");
    }

    #[test]
    fn un_perfil_de_la_version_1_trae_ajustes_y_plugins() {
        let v1 = serde_json::json!({ "schemaVersion": 1, "preferences": {}, "plugins": [] });
        assert_eq!(parts_in(&v1), vec!["settings", "plugins"]);
        let v2 = serde_json::json!({ "schemaVersion": 2, "parts": ["library", "settings", "programs"], "preferences": {}, "library": { "files": [] } });
        assert_eq!(
            parts_in(&v2),
            vec!["settings", "library"],
            "una parte anunciada sin su campo no cuenta"
        );
    }

    #[test]
    fn los_ajustes_elegidos_son_solo_esos_y_al_restaurar_no_tocan_los_demas() {
        let all =
            serde_json::json!({ "themeId": "gold", "copyOnSelect": false, "uiDensity": "compact" });
        assert_eq!(
            settings_subset(all.clone(), &["themeId".into()]),
            serde_json::json!({ "themeId": "gold" })
        );
        assert_eq!(settings_subset(all.clone(), &[]), all);
        let current: Map<String, Value> = serde_json::from_value(
            serde_json::json!({ "themeId": "silver", "uiDensity": "comfortable" }),
        )
        .unwrap();
        // El saneado de ejemplo pone en mayúsculas el tema: se ve que pasa por él.
        let sanitize = |value: &Value| {
            let mut value = value.clone();
            if let Some(theme) = value
                .get("themeId")
                .and_then(Value::as_str)
                .map(str::to_uppercase)
            {
                value["themeId"] = Value::String(theme);
            }
            value
        };
        let patch = settings_patch(
            &current,
            &serde_json::json!({ "themeId": "gold", "copyOnSelect": false }),
            &[],
            sanitize,
        );
        assert_eq!(
            Value::Object(patch),
            serde_json::json!({ "themeId": "GOLD", "copyOnSelect": false }),
            "uiDensity no viene y no se toca"
        );
        let only = settings_patch(
            &current,
            &serde_json::json!({ "themeId": "gold", "copyOnSelect": false }),
            &["copyOnSelect".into()],
            sanitize,
        );
        assert_eq!(
            Value::Object(only),
            serde_json::json!({ "copyOnSelect": false })
        );
        assert!(settings_patch(&current, &Value::Null, &[], sanitize).is_empty());
    }

    #[test]
    fn los_ids_de_programas_se_limpian() {
        let ids = clean_action_ids([
            "winget-git".into(),
            "winget-git".into(),
            "mal id".into(),
            "".into(),
            "ai-model-qwen3-5-2b".into(),
        ]);
        assert_eq!(
            ids,
            vec!["ai-model-qwen3-5-2b".to_string(), "winget-git".to_string()]
        );
    }

    #[test]
    fn los_proyectos_se_suman_y_lo_que_no_esta_aqui_queda_anclado_para_clonar() {
        let part = ProjectsPart {
            pinned_owners: vec!["Darkeiser003".into(), "mal perfil".into(), "otro".into()],
            pinned_repos: vec!["a/uno".into()],
            repositories: vec![
                "a/uno".into(),
                "b/dos".into(),
                "c/tres".into(),
                "no-vale".into(),
            ],
        };
        let owners = vec!["darkeiser003".to_string()];
        let repos = vec![];
        let local = vec!["C/TRES".to_string()];
        let valid_owner = |owner: &str| !owner.contains(' ');
        let valid_repo = |repo: &str| repo.contains('/').then(|| repo.to_string());
        let (owners, repos, restore) =
            merge_projects(&owners, &repos, &part, &local, valid_owner, valid_repo);
        assert_eq!(
            owners,
            vec!["darkeiser003", "otro"],
            "sin repetir ni importar mayúsculas"
        );
        assert_eq!(repos, vec!["a/uno", "b/dos"]);
        assert_eq!(restore.owners_added, 1);
        assert_eq!(restore.repos_added, 2);
        assert_eq!(
            restore.to_clone,
            vec!["a/uno", "b/dos"],
            "c/tres ya está descargado aquí"
        );
    }

    #[test]
    fn una_ruta_de_la_biblioteca_no_sale_de_su_carpeta() {
        assert_eq!(
            safe_library_path("utiles/limpiar.ps1"),
            Some(PathBuf::from("utiles").join("limpiar.ps1"))
        );
        for bad in [
            "",
            "../fuera.ps1",
            "a/../../b",
            "/abs.sh",
            "C:/x.ps1",
            "a\\b.ps1",
            "./",
        ] {
            assert_eq!(safe_library_path(bad), None, "{bad}");
        }
    }

    #[test]
    fn la_biblioteca_se_guarda_y_se_restaura_sin_pisar_nada() {
        let source = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(source.path().join("utiles")).unwrap();
        std::fs::create_dir_all(source.path().join(".git")).unwrap();
        std::fs::write(source.path().join("hola.ps1"), "Write-Host hola").unwrap();
        std::fs::write(source.path().join("utiles").join("x.sh"), "echo x").unwrap();
        std::fs::write(source.path().join(".git").join("HEAD"), "ref").unwrap();
        std::fs::write(source.path().join("binario.exe"), [0u8, 1, 2]).unwrap();
        let part = collect_library(source.path());
        let names: Vec<&str> = part.files.iter().map(|file| file.path.as_str()).collect();
        assert_eq!(names, vec!["hola.ps1", "utiles/x.sh"]);
        assert_eq!(part.skipped, vec!["binario.exe"]);

        let target = tempfile::tempdir().unwrap();
        std::fs::write(target.path().join("hola.ps1"), "otro contenido").unwrap();
        let mut with_bad = part.clone();
        with_bad.files.push(LibraryFile {
            path: "../fuera.sh".into(),
            content: "x".into(),
        });
        let restore = restore_library(target.path(), &with_bad);
        assert_eq!(restore.written, 2);
        assert_eq!(restore.renamed, vec!["hola.ps1"]);
        assert_eq!(restore.rejected, vec!["../fuera.sh"]);
        assert_eq!(
            std::fs::read_to_string(target.path().join("hola.ps1")).unwrap(),
            "otro contenido",
            "no se pisa"
        );
        assert_eq!(
            std::fs::read_to_string(target.path().join("hola.perfil.ps1")).unwrap(),
            "Write-Host hola"
        );
        assert_eq!(
            std::fs::read_to_string(target.path().join("utiles").join("x.sh")).unwrap(),
            "echo x"
        );
        // Restaurar otra vez no duplica lo que ya es igual.
        let again = restore_library(target.path(), &part);
        assert_eq!(again.unchanged, 2);
        assert_eq!(again.written, 0);
    }

    #[test]
    fn el_resumen_cuenta_cada_parte() {
        let document = serde_json::json!({
            "schemaVersion": 2,
            "parts": ["settings", "programs", "projects", "library"],
            "preferences": { "a": 1, "b": 2 },
            "programs": { "installed": ["winget-git", "winget-gh"] },
            "projects": { "pinnedOwners": ["x"], "pinnedRepos": ["x/y"], "repositories": ["x/y", "x/z"] },
            "library": { "files": [{ "path": "a.sh", "content": "" }] },
        });
        let summary = summarize(&document);
        assert_eq!(
            summary.parts,
            vec!["settings", "programs", "projects", "library"]
        );
        assert_eq!(
            (
                summary.settings,
                summary.programs,
                summary.pinned,
                summary.repositories,
                summary.library
            ),
            (2, 2, 2, 2, 1)
        );
    }
}
