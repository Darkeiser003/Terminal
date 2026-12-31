//! Los comandos de la actualización de la propia aplicación.
//!
//! Módulo nuevo. La lógica delicada (comparar versiones, elegir el adjunto,
//! intercambiar los archivos) está en `self_update`; aquí está lo que hace
//! falta para atenderla desde el frontend y para consultar GitHub.
//!
//! Todo pasa por el repositorio que declara el catálogo de distribución
//! (`selfRepository`). La app no descarga de una URL que le llegue de fuera:
//! consulta la release de SU repositorio y elige el adjunto que corresponde a
//! esta plataforma, con las mismas comprobaciones de host que el panel de
//! Proyectos.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use super::{package_updates, security};
use crate::install_dir;
use crate::projects::github::{Asset, Release};
use crate::self_update::{self, UpdateStatus, Version};
use crate::state::AppState;

/// Cuánto se espera a que termine de extraerse el paquete. Un `.zip` de la app
/// son decenas de megas: con disco lento y un antivirus mirando, un minuto es
/// poco y diez son de sobra.
const EXTRACT_TIMEOUT: Duration = Duration::from_secs(300);
const RELEASE_METADATA_TIMEOUT: Duration = Duration::from_secs(15);
const RELEASE_MANIFEST_MAX_BYTES: u64 = 1024 * 1024;
const RELEASE_SIGNATURE_MAX_BYTES: u64 = 512;
static UPDATE_INSTALL_RUNNING: AtomicBool = AtomicBool::new(false);
static UPDATE_FILES_LOCK: Mutex<()> = Mutex::new(());

fn lock_update_files() -> MutexGuard<'static, ()> {
    UPDATE_FILES_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

struct UpdateInstallGuard;

impl UpdateInstallGuard {
    fn acquire() -> Option<Self> {
        UPDATE_INSTALL_RUNNING
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .ok()
            .map(|_| Self)
    }
}

impl Drop for UpdateInstallGuard {
    fn drop(&mut self) {
        UPDATE_INSTALL_RUNNING.store(false, Ordering::Release);
    }
}

fn client() -> &'static crate::github::GithubClient {
    crate::github::shared_client()
}

fn current_version(app: &AppHandle) -> String {
    app.package_info().version.to_string()
}

/// El estado sin consultar la red: qué versión corre y si esta copia puede
/// actualizarse sola.
fn local_status(app: &AppHandle) -> UpdateStatus {
    let install = install_dir::current();
    UpdateStatus {
        current_version: current_version(app),
        can_self_update: crate::github::default_catalog().self_repository.is_some()
            && install_dir::staging().is_some()
            && security::release_signing_configured(),
        install_path: install.map(|path| path.to_string_lossy().to_string()),
        ..Default::default()
    }
}

/// Los mensajes que ve la persona salen en el idioma de la interfaz (13-12:
/// salían en español en los 15). El detalle técnico de una comprobación honda
/// (firma, hash, contenido del paquete) va tal cual detrás de su frase.
fn tr() -> crate::i18n::Translator {
    crate::i18n::Translator::new(&crate::i18n::active_language())
}

/// Selecciona el paquete de esta plataforma y autentica el manifiesto que lo
/// describe. La comprobación automática descarga solo los dos archivos pequeños
/// de metadatos; el paquete se baja únicamente cuando la persona pulsa
/// «Actualizar» y vuelve a pasar la verificación SHA-256 antes de instalarse.
fn verified_release_manifest(release: &Release) -> Result<(&Asset, Vec<u8>), String> {
    if release.prerelease || stable_release_core(&release.tag).is_none() {
        return Err(tr().t("update.err.prerelease", "La última publicación es una versión preliminar; no se ofrecerá como actualización estable."));
    }
    let names: Vec<&str> = release
        .assets
        .iter()
        .map(|asset| asset.name.as_str())
        .collect();
    let name = self_update::asset_for_platform(&names).ok_or_else(|| {
        tr().tp(
            "update.err.noPackage",
            &[("tag", release.tag.clone())],
            "La release {tag} no trae ningún paquete para esta plataforma.",
        )
    })?;
    let asset = release
        .assets
        .iter()
        .find(|asset| asset.name == name)
        .ok_or_else(|| {
            tr().t(
                "update.err.assetGone",
                "El adjunto elegido ya no está en la release.",
            )
        })?;
    if !safe_asset_file_name(&asset.name) {
        return Err(tr().t(
            "update.err.unsafeName",
            "El nombre del paquete publicado no es un nombre de archivo seguro.",
        ));
    }
    if !asset_matches_release_version(&asset.name, &release.tag) {
        return Err(tr().t("update.err.nameMismatch", "El nombre del paquete no coincide con la versión de la release; no se ofrecerá por seguridad."));
    }
    let manifest_asset = release
        .assets
        .iter()
        .find(|asset| asset.name == "SHA256SUMS.txt")
        .ok_or_else(|| {
            tr().t(
                "update.err.noSums",
                "La release no publica SHA256SUMS.txt; por seguridad no se ofrecerá.",
            )
        })?;
    let signature_asset = release
        .assets
        .iter()
        .find(|asset| asset.name == "SHA256SUMS.txt.sig")
        .ok_or_else(|| {
            tr().t(
                "update.err.noSumsSig",
                "La release no publica la firma de SHA256SUMS.txt; por seguridad no se ofrecerá.",
            )
        })?;
    let ssh_signature_asset = release
        .assets
        .iter()
        .find(|asset| asset.name == "SHA256SUMS.txt.sshsig")
        .ok_or_else(|| {
            tr().t("update.err.noSumsSshsig", "La release no publica la firma SSHSIG de SHA256SUMS.txt; por seguridad no se ofrecerá.")
        })?;

    let manifest = crate::commands_projects::download_asset_bytes_limited(
        &manifest_asset.download_url,
        RELEASE_MANIFEST_MAX_BYTES,
        RELEASE_METADATA_TIMEOUT,
    )
    .map_err(|error| {
        tr().tp(
            "update.err.sumsDownload",
            &[("error", error.to_string())],
            "No se pudo descargar el manifiesto de checksums: {error}",
        )
    })?;
    let signature = crate::commands_projects::download_asset_bytes_limited(
        &signature_asset.download_url,
        RELEASE_SIGNATURE_MAX_BYTES,
        RELEASE_METADATA_TIMEOUT,
    )
    .map_err(|error| {
        tr().tp(
            "update.err.sigDownload",
            &[("error", error.to_string())],
            "No se pudo descargar la firma de la release: {error}",
        )
    })?;
    let ssh_signature = crate::commands_projects::download_asset_bytes_limited(
        &ssh_signature_asset.download_url,
        16 * 1024,
        RELEASE_METADATA_TIMEOUT,
    )
    .map_err(|error| {
        tr().tp(
            "update.err.sshsigDownload",
            &[("error", error.to_string())],
            "No se pudo descargar la firma SSH de la release: {error}",
        )
    })?;

    // El detalle de estas tres es técnico (firma, formato del manifiesto):
    // va tal cual detrás de la frase traducida.
    let verification = |detail: String| {
        tr().tp(
            "update.err.verification",
            &[("detail", detail)],
            "La verificación de seguridad de la actualización falló: {detail}",
        )
    };
    security::verify_signature(&manifest, &signature).map_err(verification)?;
    security::verify_ssh_signature(&manifest, &ssh_signature).map_err(verification)?;
    security::manifest_checksum(&manifest, &asset.name).map_err(verification)?;
    Ok((asset, manifest))
}

/// Los nombres de adjuntos de la API de releases no se deben usar directamente
/// como rutas. Se guardan bajo staging y un separador, nombre reservado o ADS
/// de Windows podría escapar de esa carpeta o apuntar a otro flujo del archivo.
fn safe_asset_file_name(name: &str) -> bool {
    if name.is_empty()
        || name.len() > 240
        || name == "."
        || name == ".."
        || name.ends_with([' ', '.'])
        || name.chars().any(|ch| {
            ch.is_control() || matches!(ch, '/' | '\\' | ':' | '<' | '>' | '"' | '|' | '?' | '*')
        })
    {
        return false;
    }

    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end_matches([' ', '.'])
        .to_ascii_uppercase();
    let reserved = matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || ["COM", "LPT"].iter().any(|prefix| {
        stem.strip_prefix(prefix)
            .is_some_and(|suffix| suffix.len() == 1 && matches!(suffix.as_bytes()[0], b'1'..=b'9'))
    });
    !reserved
}

fn is_newer_release(release_tag: &str, current_version: &str) -> bool {
    match (Version::parse(release_tag), Version::parse(current_version)) {
        (Some(latest), Some(current)) => latest.is_newer_than(&current),
        _ => false,
    }
}

/// Devuelve `MAJOR.MINOR.PATCH` únicamente para tags SemVer estables. El flag
/// `prerelease` de GitHub no basta por sí solo: una release mal etiquetada como
/// estable tampoco debe ofrecer `1.2.3-beta` automáticamente.
fn stable_release_core(tag: &str) -> Option<&str> {
    let trimmed = tag.trim();
    let tag = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);
    let (core, build) = tag.split_once('+').unwrap_or((tag, ""));
    let parts: Vec<&str> = core.split('.').collect();
    if parts.len() != 3
        || parts.iter().any(|part| {
            part.is_empty()
                || !part.bytes().all(|byte| byte.is_ascii_digit())
                || (part.len() > 1 && part.starts_with('0'))
        })
    {
        return None;
    }
    if tag.contains('+')
        && (build.is_empty()
            || build.split('.').any(|part| {
                part.is_empty()
                    || !part
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
            }))
    {
        return None;
    }
    Some(core)
}

/// Evita que un tag nuevo con un adjunto firmado de otra versión provoque una
/// oferta engañosa o una reinstalación/downgrade. Los nombres de nuestros
/// artefactos contienen la versión entre guiones y luego extensión/arquitectura.
fn asset_matches_release_version(asset_name: &str, release_tag: &str) -> bool {
    let Some(core) = stable_release_core(release_tag) else {
        return false;
    };
    if asset_name.to_ascii_lowercase().contains("-dev") {
        return false;
    }
    asset_name.match_indices(core).any(|(start, _)| {
        let before = asset_name.as_bytes().get(start.wrapping_sub(1)).copied();
        let end = start + core.len();
        let after = asset_name.as_bytes().get(end).copied();
        let left_boundary = start == 0 || matches!(before, Some(b'-' | b'_'));
        let right_boundary = after.is_none() || matches!(after, Some(b'.' | b'-' | b'_' | b'+'));
        left_boundary && right_boundary
    })
}

/// Consulta la última release, valida su firma y el SHA esperado para esta
/// plataforma, y solo entonces la ofrece como actualización.
///
/// Un fallo de red no es un error que merezca un aviso: se devuelve el estado
/// local con el motivo dentro, y el frontend simplemente no ofrece nada.
pub fn check(app: &AppHandle) -> UpdateStatus {
    let mut status = local_status(app);
    let Some(repo) = crate::github::default_catalog().self_repository else {
        return status;
    };
    if let Some(problem) = security::release_signing_problem() {
        status.error = Some(problem);
        return status;
    }
    let release = match client().latest_release(&repo) {
        Ok((Some(release), _)) => release,
        Ok((None, _)) => {
            status.error = Some(
                crate::i18n::Translator::new(&crate::i18n::active_language()).t(
                    "update.noReleases",
                    "El repositorio todavía no ha publicado releases.",
                ),
            );
            return status;
        }
        Err(error) => {
            status.error = Some(error.message);
            return status;
        }
    };

    status.latest_version = Some(release.tag.clone());
    if !is_newer_release(&release.tag, &status.current_version) {
        return status;
    }

    if let Err(error) = verified_release_manifest(&release) {
        log_warn!(
            "La actualización publicada no pasó la verificación previa",
            serde_json::json!({ "tag": &release.tag, "error": &error })
        );
        status.error = Some(error);
        return status;
    }
    status.available = true;
    status
}

/// `update:check`
#[tauri::command]
pub async fn update_check(app: AppHandle) -> UpdateStatus {
    let fallback_app = app.clone();
    tauri::async_runtime::spawn_blocking(move || check(&app))
        .await
        .unwrap_or_else(|_| local_status(&fallback_app))
}

/// Comprobación automática: las copias de desarrollo no consultan la red ni
/// muestran un aviso que no podrían instalar. El panel de Dependencias puede
/// seguir usando `update_check` para informar de una release manualmente.
#[tauri::command]
pub async fn update_check_on_startup(app: AppHandle) -> UpdateStatus {
    // Ajustes › Aplicación: sin la opción no se consulta GitHub.
    if install_dir::staging().is_none()
        || !security::release_signing_configured()
        || !crate::preferences::current().check_updates_on_startup
    {
        return local_status(&app);
    }
    update_check(app).await
}

/// Consulta en segundo plano todos los orígenes de programas del equipo
/// (WinGet, Microsoft Store, Chocolatey, Scoop, npm, pip, rustup, cargo; en
/// Linux el gestor de la distro, AUR, Flatpak y Snap; en macOS Homebrew y la
/// Mac App Store). Solo lista lo pendiente; el aviso ejecuta, si se pide, la
/// misma acción de «Actualizaciones» que se ve en Entorno y dependencias.
#[tauri::command(async)]
pub fn package_updates_check(
    state: State<'_, Arc<AppState>>,
) -> package_updates::PackageUpdateStatus {
    // En las pruebas el aviso depende de lo que WinGet tenga pendiente en el
    // equipo: con todo el catálogo instalado salía siempre y, en ventanas
    // pequeñas, tapaba las casillas que miden los E2E. Solo se consulta si la
    // prueba lo pide.
    if std::env::var("LTERMINAL_E2E_TESTING").as_deref() == Ok("1")
        && std::env::var("LTERMINAL_E2E_PACKAGE_UPDATES").as_deref() != Ok("1")
    {
        return package_updates::PackageUpdateStatus::default();
    }
    // Ajustes › Aplicación: sin la opción no se pregunta al gestor.
    if !crate::preferences::current().check_package_updates_on_startup {
        log_info!(
            "Búsqueda de actualizaciones de programas al arrancar desactivada en Ajustes",
            serde_json::json!({})
        );
        return package_updates::PackageUpdateStatus::default();
    }
    let linux_manager = state.inventory().pkg_manager;
    if !package_updates::has_sources(linux_manager.as_deref()) {
        return package_updates::PackageUpdateStatus::default();
    }
    let muted =
        package_updates::muted_ids(&crate::preferences::current().package_update_muted_sources);
    package_updates::check_all(linux_manager.as_deref(), &muted)
}

/// Los orígenes de programas de este equipo, para elegir en Ajustes de
/// cuáles avisa el aviso de actualizaciones (23-12). Solo mira qué
/// ejecutables hay: no pregunta a ninguno.
#[tauri::command(async)]
pub fn package_update_sources(state: State<'_, Arc<AppState>>) -> Vec<package_updates::SourceInfo> {
    let linux_manager = state.inventory().pkg_manager;
    package_updates::present_sources(linux_manager.as_deref())
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateResult {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// La versión que ha quedado instalada, para poder decirlo antes de morir.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct UpdateProgress {
    stage: &'static str,
    bytes: u64,
    total: Option<u64>,
    percent: Option<u8>,
}

fn failed(error: impl Into<String>) -> UpdateResult {
    UpdateResult {
        ok: false,
        error: Some(error.into()),
        ..Default::default()
    }
}

/// Extrae el paquete descargado. En Linux el AppImage es un archivo suelto y no
/// hay nada que extraer.
///
/// Se usa el `tar` del sistema (bsdtar en Windows desde la build 17063, que
/// abre `.zip`) en vez de una biblioteca dentro de la app: es el mismo criterio
/// que para desempaquetar releases de otros proyectos, y evita arrastrar una
/// dependencia de compresión solo para esto. Va oculto, sin ventana: esto no es
/// una acción del usuario en la terminal, es fontanería de la actualización.
fn extract(archive: &Path, into: &Path) -> Result<(), String> {
    if archive
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("appimage"))
    {
        return Ok(());
    }
    security::validate_tar_entries(archive)?;
    std::fs::create_dir_all(into).map_err(|error| error.to_string())?;
    let salida = crate::process::run_with_timeout(
        security::archive_tool(),
        &[
            "-xf",
            &archive.to_string_lossy(),
            "-C",
            &into.to_string_lossy(),
        ],
        EXTRACT_TIMEOUT,
    )
    .ok_or_else(|| {
        tr().t(
            "update.err.tarMissing",
            "No se pudo ejecutar tar para extraer la actualización.",
        )
    })?;
    if !salida.status.success() {
        return Err(tr().tp(
            "update.err.extractFailed",
            &[(
                "detail",
                String::from_utf8_lossy(&salida.stderr).trim().to_string(),
            )],
            "La extracción falló: {detail}",
        ));
    }
    Ok(())
}

/// La descarga HTTP crea archivos con los permisos normales de datos; un
/// AppImage debe conservar el bit de ejecución para poder abrirse tras el
/// intercambio atómico. Se fija solo después de verificar su SHA firmado.
fn make_appimage_executable(path: &Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        let mut permissions = std::fs::metadata(path)
            .map_err(|error| {
                tr().tp(
                    "update.err.appimagePerms",
                    &[("error", error.to_string())],
                    "No se pudieron leer los permisos del AppImage: {error}",
                )
            })?
            .permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(path, permissions).map_err(|error| {
            tr().tp(
                "update.err.appimageExec",
                &[("error", error.to_string())],
                "No se pudo habilitar la ejecución del AppImage: {error}",
            )
        })?;
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

/// `update:install`
///
/// Descarga la release, la deja junto a la instalación, la aplica y reinicia.
/// Es una sola operación a propósito: partirla en pasos dejaría a la app en
/// estados intermedios que el usuario tendría que entender.
///
/// El reinicio es inevitable — el proceso en marcha tiene los archivos viejos
/// abiertos y hasta que muera no hay versión nueva corriendo — pero lo hace la
/// app, no el usuario.
#[tauri::command(async)]
pub fn update_install(app: AppHandle, state: State<'_, Arc<AppState>>) -> UpdateResult {
    let Some(_update_guard) = UpdateInstallGuard::acquire() else {
        return failed(tr().t("update.err.busy", "Ya hay una actualización en curso."));
    };
    // La limpieza de restos de un arranque anterior no puede retirar un `.old`
    // o un archivo de staging mientras se descarga, aplica o hace rollback.
    let _files_guard = lock_update_files();
    let kind = self_update::PackageKind::current();
    let staging = if kind.uses_system_installer() {
        self_update::installer_staging()
    } else {
        install_dir::staging()
    };
    let Some(staging) = staging else {
        return failed(tr().t(
            "update.err.devBuild",
            "Esta copia no se puede actualizar sola: es una compilación de desarrollo.",
        ));
    };
    let Some(install) = install_dir::current() else {
        return failed(tr().t(
            "update.err.installDirUnknown",
            "No se pudo determinar dónde está instalada la aplicación.",
        ));
    };
    let Some(repo) = crate::github::default_catalog().self_repository else {
        return failed(tr().t(
            "update.err.notConfigured",
            "La actualización automática no está configurada para esta compilación.",
        ));
    };
    if let Some(problem) = security::release_signing_problem() {
        return failed(problem);
    }

    let release = match client().latest_release(&repo) {
        Ok((Some(release), _)) => release,
        Ok((None, _)) => {
            return failed(
                crate::i18n::Translator::new(&crate::i18n::active_language()).t(
                    "update.noReleases",
                    "El repositorio todavía no ha publicado releases.",
                ),
            )
        }
        Err(error) => return failed(error.message),
    };
    if !is_newer_release(&release.tag, &current_version(&app)) {
        return failed(tr().t(
            "update.err.notNewer",
            "La release publicada no es más nueva que esta instalación.",
        ));
    }

    // Se parte de cero: restos de un intento anterior podrían mezclarse con
    // esta descarga y acabar instalando una mitad de cada versión.
    match std::fs::symlink_metadata(&staging) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
            return failed(tr().t(
                "update.err.stagingUnsafe",
                "La carpeta temporal de actualización no es un directorio seguro.",
            ));
        }
        Ok(_) => {
            if let Err(error) = std::fs::remove_dir_all(&staging) {
                return failed(tr().tp(
                    "update.err.stagingCleanup",
                    &[("error", error.to_string())],
                    "No se pudo limpiar la actualización anterior: {error}",
                ));
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            return failed(tr().tp(
                "update.err.stagingCheck",
                &[("error", error.to_string())],
                "No se pudo comprobar la carpeta temporal de actualización: {error}",
            ))
        }
    }
    let (asset, manifest) = match verified_release_manifest(&release) {
        Ok(verified) => verified,
        Err(error) => return failed(error),
    };
    let descarga = staging.join(&asset.name);
    // Lo extraído va en su propia carpeta y no junto al archivo descargado: si
    // compartieran sitio, el `.zip` contaría como un archivo más de la versión
    // nueva y acabaría copiado junto al ejecutable.
    let extraido = staging.join("payload");

    log_info!(
        "Descargando la actualización de la aplicación",
        serde_json::json!({
            "repo": repo, "tag": release.tag, "asset": asset.name,
            "destino": staging.to_string_lossy(),
        })
    );
    let progress_app = app.clone();
    if let Err(error) = crate::commands_projects::download_asset_to_with_progress(
        &asset.download_url,
        &descarga,
        move |bytes, total| {
            let percent = total
                .filter(|total| *total > 0)
                .map(|total| ((bytes.saturating_mul(100) / total).min(100)) as u8);
            let _ = progress_app.emit(
                "update-progress",
                UpdateProgress {
                    stage: "download",
                    bytes,
                    total,
                    percent,
                },
            );
        },
    ) {
        return failed(error);
    }
    if let Err(error) = security::verify_checksum(&manifest, &asset.name, &descarga) {
        return failed(tr().tp(
            "update.err.verification",
            &[("detail", error)],
            "La verificación de seguridad de la actualización falló: {detail}",
        ));
    }
    if kind.uses_system_installer() {
        return launch_installer(&app, &state, &descarga, &staging, &release.tag);
    }
    let _ = app.emit(
        "update-progress",
        UpdateProgress {
            stage: "extract",
            bytes: 0,
            total: None,
            percent: None,
        },
    );
    let binario = self_update::binary_name();
    // Un AppImage o el portable de un solo archivo no se extraen: el archivo
    // descargado ES la versión nueva, y se pone en la carpeta de payload con
    // el nombre que tiene instalado.
    let es_appimage = descarga
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("appimage"));
    let raiz = if es_appimage || self_update::PackageKind::current().is_single_file() {
        if let Err(error) = std::fs::create_dir_all(&extraido) {
            return failed(tr().tp(
                "update.err.prepareExe",
                &[("error", error.to_string())],
                "No se pudo preparar el ejecutable nuevo: {error}",
            ));
        }
        let ejecutable = extraido.join(&binario);
        if let Err(error) = std::fs::rename(&descarga, &ejecutable) {
            return failed(tr().tp(
                "update.err.prepareExe",
                &[("error", error.to_string())],
                "No se pudo preparar el ejecutable nuevo: {error}",
            ));
        }
        if es_appimage {
            if let Err(error) = make_appimage_executable(&ejecutable) {
                return failed(error);
            }
        }
        extraido
    } else {
        if let Err(error) = extract(&descarga, &extraido) {
            return failed(error);
        }
        self_update::payload_root(&extraido)
    };
    if let Err(error) = self_update::validate_payload_tree(&raiz) {
        return failed(tr().tp(
            "update.err.verification",
            &[("detail", error)],
            "La verificación de seguridad de la actualización falló: {detail}",
        ));
    }
    if let Err(error) = self_update::apply(&raiz, &install, &binario) {
        log_error!(
            "No se pudo aplicar la actualización",
            serde_json::json!({ "error": &error })
        );
        return failed(tr().tp(
            "update.err.installFailed",
            &[("detail", error)],
            "No se pudo instalar la actualización: {detail}",
        ));
    }
    let _ = app.emit(
        "update-progress",
        UpdateProgress {
            stage: "complete",
            bytes: 0,
            total: None,
            percent: Some(100),
        },
    );

    log_info!(
        "Actualización aplicada; reiniciando",
        serde_json::json!({ "version": release.tag })
    );
    // Las shells abiertas se cierran ordenadamente antes de morir: si no,
    // quedarían procesos huérfanos escribiendo en un pty que ya no lee nadie.
    state.tabs.shutdown();
    crate::session_files::cleanup();
    app.restart();
}

/// La copia instalada se actualiza con su instalador, ya verificado. El aviso
/// de UAC sale mientras la app sigue abierta: si se cancela, no se cierra nada
/// y se dice. Si se acepta, el proceso elevado espera a que la app termine,
/// abre el instalador en modo pasivo y este la vuelve a abrir al acabar.
#[cfg(windows)]
fn launch_installer(
    app: &AppHandle,
    state: &AppState,
    installer: &Path,
    staging: &Path,
    tag: &str,
) -> UpdateResult {
    let _ = app.emit(
        "update-progress",
        UpdateProgress {
            stage: "complete",
            bytes: 0,
            total: None,
            percent: Some(100),
        },
    );
    let powershell = std::env::var_os("SystemRoot")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(r"C:\Windows"))
        .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let arguments = [
        "-NoProfile",
        "-ExecutionPolicy",
        "Bypass",
        "-WindowStyle",
        "Hidden",
        "-Command",
    ]
    .iter()
    .map(|argument| argument.to_string())
    .chain(Some(self_update::installer_launch_script(
        std::process::id(),
        installer,
    )))
    .collect::<Vec<_>>();
    if let Err(error) = crate::platform::run_elevated(&powershell, &arguments, staging) {
        return failed(error);
    }
    log_info!(
        "Instalador de la actualización lanzado; cerrando para que pueda sustituir la app",
        serde_json::json!({ "version": tag, "instalador": installer.to_string_lossy() })
    );
    state.tabs.shutdown();
    crate::session_files::cleanup();
    app.exit(0);
    UpdateResult {
        ok: true,
        version: Some(tag.to_string()),
        ..Default::default()
    }
}

/// La copia del `.deb` o del `.rpm` se actualiza con su gestor de paquetes y
/// `pkexec`, que pide la contraseña con el diálogo del escritorio. En Linux el
/// binario en marcha se puede sustituir, así que se espera a que termine y se
/// reinicia; si se cancela el diálogo, no se cierra nada y se dice.
#[cfg(not(windows))]
fn launch_installer(
    app: &AppHandle,
    state: &AppState,
    package: &Path,
    _staging: &Path,
    tag: &str,
) -> UpdateResult {
    let Some(orden) = self_update::linux_package_command(
        self_update::PackageKind::current(),
        package,
        crate::path_env::which,
    ) else {
        return failed(tr().tp("update.err.noPkexec", &[("path", package.display().to_string())], "No se encontró pkexec o el gestor de paquetes. El paquete verificado está en {path}: instálalo con apt, dnf o zypper y reinicia la app."));
    };
    let _ = app.emit(
        "update-progress",
        UpdateProgress {
            stage: "complete",
            bytes: 0,
            total: None,
            percent: Some(100),
        },
    );
    log_info!(
        "Instalando la actualización con el gestor de paquetes",
        serde_json::json!({ "version": tag, "orden": &orden })
    );
    let args: Vec<&str> = orden[1..].iter().map(String::as_str).collect();
    let Some(salida) =
        crate::process::run_with_timeout(&orden[0], &args, std::time::Duration::from_secs(15 * 60))
    else {
        return failed(tr().t(
            "update.err.pmTimeout",
            "El gestor de paquetes no respondió a tiempo; la versión instalada no cambió.",
        ));
    };
    if !salida.status.success() {
        // 126 y 127: `pkexec` sin autorización (diálogo cancelado o denegado).
        if matches!(salida.status.code(), Some(126 | 127)) {
            return failed(tr().t(
                "update.err.authCancelled",
                "Se canceló la autorización; la versión instalada no cambió.",
            ));
        }
        // Las últimas líneas de error son las que dicen qué pasó.
        let detalle = String::from_utf8_lossy(&salida.stderr);
        let lineas: Vec<&str> = detalle.trim().lines().collect();
        return failed(tr().tp(
            "update.err.pmFailed",
            &[("detail", lineas[lineas.len().saturating_sub(4)..].join(" "))],
            "El gestor de paquetes no pudo instalar la actualización: {detail}",
        ));
    }
    log_info!(
        "Actualización instalada con el gestor de paquetes; reiniciando",
        serde_json::json!({ "version": tag })
    );
    let _ = std::fs::remove_file(package);
    state.tabs.shutdown();
    crate::session_files::cleanup();
    app.restart();
}

/// Al arrancar, borrar restos de una actualización anterior. La consulta de
/// red se inicia desde la interfaz una vez montada, y su resultado vuelve por
/// la promesa IPC; así no se pierde un evento emitido antes de que exista el
/// listener del frontend.
pub fn on_startup() {
    let _files_guard = lock_update_files();
    // El instalador o paquete descargado ya hizo su trabajo: si esta copia
    // arranca, o se instaló o se canceló, y en ambos casos sobra.
    if self_update::PackageKind::current().uses_system_installer() {
        if let Some(staging) = self_update::installer_staging() {
            let _ = std::fs::remove_dir_all(staging);
        }
    }
    if let Some(install) = install_dir::current() {
        let borrados = self_update::cleanup(&install);
        if borrados > 0 {
            log_info!(
                "Restos de la actualización anterior eliminados",
                serde_json::json!({ "archivos": borrados })
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn el_appimage_descargado_recibe_permisos_de_ejecucion_antes_de_instalarse() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let appimage = dir.path().join("terminal.AppImage");
        std::fs::write(&appimage, b"ELF fixture").unwrap();
        std::fs::set_permissions(&appimage, std::fs::Permissions::from_mode(0o644)).unwrap();

        make_appimage_executable(&appimage).unwrap();

        assert_eq!(
            std::fs::metadata(appimage).unwrap().permissions().mode() & 0o777,
            0o755
        );
    }

    #[test]
    fn un_appimage_no_se_extrae_porque_es_un_archivo_suelto() {
        let dir = tempfile::tempdir().unwrap();
        let appimage = dir.path().join("LTerminal-1.4.3-x86_64.AppImage");
        std::fs::write(&appimage, "binario").unwrap();
        // No se llama a tar ni se crea nada: devuelve bien sin tocar el disco.
        assert!(extract(&appimage, &dir.path().join("salida")).is_ok());
        assert!(!dir.path().join("salida").exists());
    }

    #[test]
    fn solo_considera_versiones_numericamente_mas_nuevas() {
        assert!(is_newer_release("v1.10.0", "1.9.9"));
        assert!(!is_newer_release("1.4.3", "1.4.3"));
        assert!(!is_newer_release("1.4", "1.4.0"));
        assert!(!is_newer_release("release", "1.4.0"));
    }

    #[test]
    fn solo_ofrece_tags_estables_cuyo_adjunto_nombra_esa_version() {
        assert_eq!(stable_release_core("v1.2.3"), Some("1.2.3"));
        assert_eq!(stable_release_core("1.2.3+build.4"), Some("1.2.3"));
        for invalid in ["1.2", "1.2.3-beta.1", "01.2.3", "1.2.3+", "release-1.2.3"] {
            assert_eq!(
                stable_release_core(invalid),
                None,
                "tag inesperado: {invalid}"
            );
        }
        assert!(asset_matches_release_version(
            "LTerminal-1.2.3-x86_64.AppImage",
            "v1.2.3"
        ));
        assert!(asset_matches_release_version(
            "WTerminal-Unpacked-1.2.3.zip",
            "1.2.3"
        ));
        assert!(!asset_matches_release_version(
            "WTerminal-Unpacked-1.2.2.zip",
            "1.2.3"
        ));
        assert!(!asset_matches_release_version(
            "LTerminal-1.2.30-x86_64.AppImage",
            "1.2.3"
        ));
        assert!(!asset_matches_release_version(
            "LTerminal-1.2.3-dev-x86_64.AppImage",
            "1.2.3"
        ));
    }

    #[test]
    fn los_nombres_de_adjuntos_no_pueden_convertirse_en_rutas_o_flujos() {
        for unsafe_name in [
            "../LTerminal-1.2.3.AppImage",
            "folder/LTerminal-1.2.3.AppImage",
            r"folder\LTerminal-1.2.3.AppImage",
            "LTerminal-1.2.3.AppImage:payload",
            "CON.zip",
            "lpt1.txt",
            "LTerminal-1.2.3.AppImage.",
            "LTerminal-1.2.3.AppImage ",
        ] {
            assert!(
                !safe_asset_file_name(unsafe_name),
                "nombre: {unsafe_name:?}"
            );
        }
        assert!(safe_asset_file_name("LTerminal-1.2.3-x86_64.AppImage"));
        assert!(safe_asset_file_name("WTerminal-Unpacked-1.2.3.zip"));
        assert!(!safe_asset_file_name(&"a".repeat(241)));
    }

    #[test]
    fn impide_dos_aplicaciones_concurrentes_sobre_la_misma_carpeta_temporal() {
        let first = UpdateInstallGuard::acquire().expect("primera actualización");
        assert!(UpdateInstallGuard::acquire().is_none());
        drop(first);
        assert!(UpdateInstallGuard::acquire().is_some());
    }
}
