//! Avisos de versiones nuevas de los proyectos de GitHub que el usuario sigue
//! (21-12, Romen: «quiero que descargue las releases, ejemplo, que la terminal
//! me avisase de actualizaciones de otros proyectos y releases de github» y
//! «No quiero que haga las releases, eso lo hago yo»).
//!
//! Solo lee y avisa; publicar sigue siendo cosa del usuario. Dos fuentes:
//!
//! - **Releases descargadas** (`Proyectos/_releases/dueño/repo/etiqueta`): se
//!   pregunta a GitHub por la última release. Si es otra, se ofrece bajar
//!   los mismos adjuntos que ya había, en su versión nueva (el mismo nombre
//!   con los números cambiados).
//! - **Repositorios clonados**: `git ls-remote` (solo lectura, no toca el
//!   repositorio) dice qué commit tiene la rama remota. Si ese commit no está
//!   en el disco, hay commits nuevos y se ofrece el `git pull` de siempre.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;

use super::github::{self, Release};

/// GitHub sin sesión permite 60 consultas por hora: con 20 releases vigiladas
/// queda margen para el resto de la app.
const MAX_WATCHED_RELEASES: usize = 20;
const MAX_WATCHED_CLONES: usize = 30;
const GIT_TIMEOUT: Duration = Duration::from_secs(15);
/// `git ls-remote` de un repositorio privado sin credenciales no debe abrir
/// una ventana ni esperar una contraseña.
const GIT_ENV: &[(&str, &str)] = &[("GIT_TERMINAL_PROMPT", "0"), ("GCM_INTERACTIVE", "never")];

/// Una release descargada con versión nueva publicada.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseUpdate {
    pub full_name: String,
    /// La etiqueta más reciente que hay en el disco.
    pub current_tag: String,
    pub latest_tag: String,
    pub html_url: String,
    /// Los adjuntos de la release nueva que corresponden a lo ya descargado.
    /// Vacío si no se pudo emparejar ninguno: entonces solo se ofrece verla.
    pub assets: Vec<String>,
}

/// Un repositorio clonado con commits nuevos en su rama remota.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CloneUpdate {
    pub full_name: String,
    pub branch: String,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectUpdates {
    pub available: bool,
    pub releases: Vec<ReleaseUpdate>,
    pub clones: Vec<CloneUpdate>,
    /// Lo pendiente en una línea (`dueño/repo@v2,dueño/otro`). «Ahora no»
    /// la recuerda: si sale algo nuevo, el aviso vuelve.
    pub signature: String,
}

/// El nombre de carpeta de una etiqueta, igual que al descargarla
/// (`releases_folder_for`): un tag con «/» o espacios no puede ser carpeta.
pub fn safe_tag_folder(tag: &str) -> String {
    let safe: String = tag
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || ".-_".contains(c) {
                c
            } else {
                '-'
            }
        })
        .take(60)
        .collect();
    if safe.is_empty() {
        "latest".to_string()
    } else {
        safe
    }
}

/// Lo descargado de un repositorio: sus carpetas de etiqueta y, de la más
/// reciente, los archivos (sin la carpeta `extraido`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Watched {
    pub full_name: String,
    pub tags: Vec<String>,
    pub newest_tag: String,
    pub files: Vec<String>,
}

fn modified(path: &Path) -> u128 {
    std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |since| since.as_millis())
}

fn dirs(path: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(path)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .filter(|path| path.is_dir())
                .collect()
        })
        .unwrap_or_default()
}

/// Recorre `Proyectos/_releases`. No consulta la red.
pub(crate) fn watched_releases(projects_folder: &Path) -> Vec<Watched> {
    let root = projects_folder.join("_releases");
    let mut watched = Vec::new();
    for owner in dirs(&root) {
        for repository in dirs(&owner) {
            let mut tags: Vec<PathBuf> = dirs(&repository);
            if tags.is_empty() {
                continue;
            }
            tags.sort_by_key(|tag| std::cmp::Reverse(modified(tag)));
            let newest = &tags[0];
            let files: Vec<String> = std::fs::read_dir(newest)
                .map(|entries| {
                    entries
                        .filter_map(Result::ok)
                        .filter(|entry| entry.path().is_file())
                        .map(|entry| entry.file_name().to_string_lossy().into_owned())
                        .collect()
                })
                .unwrap_or_default();
            let name = |path: &Path| {
                path.file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default()
            };
            let full_name = format!("{}/{}", name(&owner), name(&repository));
            if github::repository_from_full_name(&full_name).is_none() {
                continue;
            }
            watched.push(Watched {
                full_name,
                newest_tag: name(newest),
                tags: tags.iter().map(|tag| name(tag)).collect(),
                files,
            });
        }
    }
    watched.truncate(MAX_WATCHED_RELEASES);
    watched
}

/// La forma de un nombre de adjunto sin sus números: `tool-1.2.3-x64.zip` y
/// `tool-1.3.0-x64.zip` comparten forma (`tool-#-x#.zip`).
pub(crate) fn version_shape(name: &str) -> String {
    let mut shape = String::with_capacity(name.len());
    let mut in_number = false;
    let chars: Vec<char> = name.to_ascii_lowercase().chars().collect();
    for (index, c) in chars.iter().enumerate() {
        let joins_number =
            *c == '.' && in_number && chars.get(index + 1).is_some_and(char::is_ascii_digit);
        if c.is_ascii_digit() || joins_number {
            if !in_number {
                shape.push('#');
                in_number = true;
            }
        } else {
            in_number = false;
            shape.push(*c);
        }
    }
    shape
}

/// Los adjuntos de `release` que corresponden a lo descargado: por cada
/// archivo, el único adjunto con su misma forma.
pub(crate) fn matching_assets(files: &[String], release: &Release) -> Vec<String> {
    let mut matched = Vec::new();
    for file in files {
        let shape = version_shape(file);
        let candidates: Vec<&str> = release
            .assets
            .iter()
            .filter(|asset| version_shape(&asset.name) == shape)
            .map(|asset| asset.name.as_str())
            .collect();
        if let [only] = candidates.as_slice() {
            if !matched.iter().any(|name: &String| name == only) {
                matched.push((*only).to_string());
            }
        }
    }
    matched
}

/// ¿La release publicada es otra que las del disco? Las prereleases no
/// cuentan: `releases/latest` ya las excluye, pero se comprueba igual.
pub(crate) fn is_newer(watched: &Watched, latest: &Release) -> bool {
    !latest.prerelease
        && !watched
            .tags
            .iter()
            .any(|tag| *tag == safe_tag_folder(&latest.tag))
}

/// Pregunta a GitHub por cada release vigilada. Se para en el primer error de
/// cuota: el resto de la app necesita sus consultas.
pub fn check_releases(projects_folder: &Path) -> Vec<(ReleaseUpdate, Release)> {
    let client = github::shared_client();
    let mut updates = Vec::new();
    for watched in watched_releases(projects_folder) {
        if crate::install_dir::is_self_repository(&watched.full_name) {
            // La propia app tiene su aviso de versión nueva.
            continue;
        }
        match client.latest_release(&watched.full_name) {
            Ok((Some(release), _)) if is_newer(&watched, &release) => {
                let assets = matching_assets(&watched.files, &release);
                updates.push((
                    ReleaseUpdate {
                        full_name: watched.full_name.clone(),
                        current_tag: watched.newest_tag.clone(),
                        latest_tag: release.tag.clone(),
                        html_url: release.html_url.clone(),
                        assets,
                    },
                    release,
                ));
            }
            Ok(_) => {}
            Err(error) => {
                log_warn!(
                    "No se pudo consultar la última release de un proyecto vigilado",
                    serde_json::json!({ "repo": watched.full_name, "error": error.message })
                );
                if error.status == 403 || error.status == 429 {
                    break;
                }
            }
        }
    }
    updates
}

fn git(path: &str, args: &[&str]) -> Option<String> {
    let mut full = vec!["-C", path];
    full.extend_from_slice(args);
    let output = crate::process::run_with_timeout_env("git", &full, GIT_TIMEOUT, GIT_ENV)?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// `origin/main` → (`origin`, `main`).
pub(crate) fn split_upstream(upstream: &str) -> Option<(&str, &str)> {
    let (remote, branch) = upstream.split_once('/')?;
    (!remote.is_empty() && !branch.is_empty()).then_some((remote, branch))
}

/// El commit de la primera línea de `git ls-remote`.
pub(crate) fn ls_remote_sha(output: &str) -> Option<&str> {
    let sha = output.lines().next()?.split_whitespace().next()?;
    (sha.len() >= 40 && sha.bytes().all(|byte| byte.is_ascii_hexdigit())).then_some(sha)
}

/// ¿Tiene la rama remota de este clon commits que no están en el disco?
fn clone_update(repository: &github::LocalRepository) -> Option<CloneUpdate> {
    let upstream = git(
        &repository.path,
        &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"],
    )?;
    let (remote, branch) = split_upstream(&upstream)?;
    let listing = git(
        &repository.path,
        &["ls-remote", remote, &format!("refs/heads/{branch}")],
    )?;
    let sha = ls_remote_sha(&listing)?;
    // Si el commit ya está (traído o incluso por delante), no hay nada nuevo.
    let known = git(
        &repository.path,
        &["cat-file", "-e", &format!("{sha}^{{commit}}")],
    )
    .is_some();
    (!known).then(|| CloneUpdate {
        full_name: repository.full_name.clone(),
        branch: branch.to_string(),
    })
}

/// Los clones con commits nuevos, de seis en seis para no lanzar treinta
/// procesos de git a la vez.
pub fn check_clones() -> Vec<CloneUpdate> {
    if !crate::path_env::is_tool_installed("git") {
        return Vec::new();
    }
    let repositories: Vec<github::LocalRepository> =
        github::list_local_repositories(&github::projects_folder())
            .into_iter()
            .take(MAX_WATCHED_CLONES)
            .collect();
    let mut updates = Vec::new();
    for chunk in repositories.chunks(6) {
        let found: Vec<CloneUpdate> = std::thread::scope(|scope| {
            let handles: Vec<_> = chunk
                .iter()
                .map(|repository| scope.spawn(move || clone_update(repository)))
                .collect();
            handles
                .into_iter()
                .filter_map(|handle| handle.join().ok().flatten())
                .collect()
        });
        updates.extend(found);
    }
    updates
}

/// Junta las dos fuentes en lo que recibe la interfaz.
pub fn summarize(releases: Vec<ReleaseUpdate>, clones: Vec<CloneUpdate>) -> ProjectUpdates {
    let mut parts: Vec<String> = releases
        .iter()
        .map(|update| format!("{}@{}", update.full_name, update.latest_tag))
        .collect();
    parts.extend(clones.iter().map(|update| update.full_name.clone()));
    ProjectUpdates {
        available: !parts.is_empty(),
        signature: parts.join(","),
        releases,
        clones,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str, assets: &[&str]) -> Release {
        Release {
            tag: tag.into(),
            name: tag.into(),
            published_at: String::new(),
            html_url: format!("https://github.com/o/r/releases/tag/{tag}"),
            prerelease: false,
            source_zip: String::new(),
            assets: assets
                .iter()
                .map(|name| github::Asset {
                    name: (*name).into(),
                    download_url: String::new(),
                    size: 0,
                    downloads: 0,
                    archive: None,
                })
                .collect(),
        }
    }

    #[test]
    fn la_forma_quita_los_numeros_y_conserva_lo_demas() {
        assert_eq!(
            version_shape("tool-1.2.3-x86_64-windows.zip"),
            "tool-#-x#_#-windows.zip"
        );
        assert_eq!(
            version_shape("tool-1.2.3-x86_64-windows.zip"),
            version_shape("tool-1.10.0-x86_64-windows.zip")
        );
        assert_ne!(
            version_shape("tool-1.2.3-linux.tar.gz"),
            version_shape("tool-1.2.3-windows.zip")
        );
        // El punto de la extensión no se come: «v2.zip» no es «v2zip».
        assert_eq!(version_shape("app-v2.zip"), "app-v#.zip");
    }

    #[test]
    fn se_emparejan_los_mismos_adjuntos_en_su_version_nueva() {
        let nueva = release(
            "v1.3.0",
            &[
                "tool-1.3.0-x86_64-windows.zip",
                "tool-1.3.0-x86_64-linux.tar.gz",
                "SHA256SUMS",
            ],
        );
        let files = vec!["tool-1.2.0-x86_64-windows.zip".to_string()];
        assert_eq!(
            matching_assets(&files, &nueva),
            vec!["tool-1.3.0-x86_64-windows.zip"]
        );
        // Dos candidatos con la misma forma: no se adivina.
        let ambigua = release("v2", &["a-1.zip", "a-2.zip"]);
        assert!(matching_assets(&["a-0.zip".to_string()], &ambigua).is_empty());
    }

    #[test]
    fn solo_es_nueva_si_su_etiqueta_no_esta_en_el_disco() {
        let watched = Watched {
            full_name: "o/r".into(),
            tags: vec!["v1.2.0".into(), "v1.1.0".into()],
            newest_tag: "v1.2.0".into(),
            files: Vec::new(),
        };
        assert!(is_newer(&watched, &release("v1.3.0", &[])));
        assert!(!is_newer(&watched, &release("v1.2.0", &[])));
        let mut pre = release("v2.0.0-rc1", &[]);
        pre.prerelease = true;
        assert!(!is_newer(&watched, &pre));
        // Una etiqueta con «/» se guarda con «-» en el disco.
        let slash = Watched {
            tags: vec!["release-1".into()],
            ..watched
        };
        assert!(!is_newer(&slash, &release("release/1", &[])));
    }

    #[test]
    fn se_leen_las_carpetas_de_releases_sin_red() {
        let base =
            std::env::temp_dir().join(format!("wterminal-release-watch-{}", std::process::id()));
        let tag = base
            .join("_releases")
            .join("dueno")
            .join("repo")
            .join("v1.0.0");
        std::fs::create_dir_all(tag.join("extraido")).unwrap();
        std::fs::write(tag.join("repo-1.0.0-windows.zip"), b"x").unwrap();
        let watched = watched_releases(&base);
        let _ = std::fs::remove_dir_all(&base);
        assert_eq!(watched.len(), 1);
        assert_eq!(watched[0].full_name, "dueno/repo");
        assert_eq!(watched[0].newest_tag, "v1.0.0");
        assert_eq!(watched[0].files, vec!["repo-1.0.0-windows.zip"]);
    }

    #[test]
    fn git_se_lee_sin_tocar_el_repositorio() {
        assert_eq!(split_upstream("origin/main"), Some(("origin", "main")));
        assert_eq!(
            split_upstream("origin/feature/x"),
            Some(("origin", "feature/x"))
        );
        assert_eq!(split_upstream("main"), None);
        let sha = "0123456789abcdef0123456789abcdef01234567";
        assert_eq!(
            ls_remote_sha(&format!("{sha}\trefs/heads/main\n")),
            Some(sha)
        );
        assert_eq!(ls_remote_sha("fatal: could not read Username"), None);
        // Nada de fetch ni pull en la comprobación.
        let source = include_str!("release_watch.rs");
        let body = source.split("#[cfg(test)]").next().unwrap();
        assert!(!body.contains("\"fetch\"") && !body.contains("\"pull\""));
    }

    #[test]
    fn la_firma_junta_releases_y_clones() {
        let status = summarize(
            vec![ReleaseUpdate {
                full_name: "o/r".into(),
                current_tag: "v1".into(),
                latest_tag: "v2".into(),
                html_url: String::new(),
                assets: Vec::new(),
            }],
            vec![CloneUpdate {
                full_name: "o/c".into(),
                branch: "main".into(),
            }],
        );
        assert!(status.available);
        assert_eq!(status.signature, "o/r@v2,o/c");
        assert!(!summarize(Vec::new(), Vec::new()).available);
    }
}
