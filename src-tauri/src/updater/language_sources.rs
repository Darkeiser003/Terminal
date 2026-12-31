//! Orígenes de actualizaciones que no tienen una sola orden que liste lo
//! pendiente (23-12, ESTANDARIZAR: todos los orígenes avisan y se actualizan
//! igual): pipx, las herramientas globales de .NET, Composer, GHCup, MSYS2 y
//! lo que WTerminal descarga de webs oficiales (Kotlin, ADB, Composer).
//!
//! Como en `package_updates`, todo es de solo lectura: se lee la versión
//! instalada y se compara con la publicada. Lo que no se puede saber no
//! avisa (`None`), y un origen roto no afecta a los demás.

use std::path::{Path, PathBuf};
use std::process::Output;
use std::time::Duration;

use once_cell::sync::Lazy;
use serde_json::Value;

use super::self_update::Version;
use crate::platform::traits::HostPlatform;

const COMMAND_TIMEOUT: Duration = Duration::from_secs(45);
/// MSYS2 baja sus índices a una carpeta temporal antes de comparar.
const MSYS2_TIMEOUT: Duration = Duration::from_secs(90);
const HTTP_TIMEOUT: Duration = Duration::from_secs(20);
/// Paquetes que se preguntan como mucho en un registro, y cuántos a la vez.
const MAX_LOOKUPS: usize = 60;
const PARALLEL_LOOKUPS: usize = 6;

/// Un origen que se consulta con código y no con una orden.
#[derive(Clone, Copy)]
pub(super) struct Probe {
    pub id: &'static str,
    pub label: &'static str,
    /// Acción del catálogo que lo actualiza.
    pub action: &'static str,
    /// ¿Está en este equipo? Solo mira archivos y el PATH.
    pub present: fn() -> bool,
    /// Cuántos tienen versión nueva; `None` si no se pudo saber.
    pub count: fn() -> Option<u32>,
}

const COMMON: &[Probe] = &[
    Probe {
        id: "pipx",
        label: "pipx (Python)",
        action: "pipx-upgrade",
        present: pipx_present,
        count: pipx_count,
    },
    Probe {
        id: "dotnet",
        label: ".NET (dotnet tool)",
        action: "dotnet-upgrade",
        present: dotnet_present,
        count: dotnet_count,
    },
    Probe {
        id: "composer",
        label: "Composer (PHP)",
        action: "composer-upgrade",
        present: composer_present,
        count: composer_count,
    },
    Probe {
        id: "ghcup",
        label: "GHCup (Haskell)",
        action: "ghcup-upgrade",
        present: ghcup_present,
        count: ghcup_count,
    },
];

const WINDOWS_ONLY: &[Probe] = &[
    Probe {
        id: "msys2",
        label: "MSYS2 (pacman)",
        action: "msys2-upgrade",
        present: msys2_present,
        count: msys2_count,
    },
    Probe {
        id: "official",
        label: "Kotlin · ADB · Composer",
        action: "official-upgrade",
        present: official_present,
        count: official_count,
    },
];

pub(super) fn probes() -> Vec<Probe> {
    let mut list = COMMON.to_vec();
    if crate::platform::host().is_windows() {
        list.extend_from_slice(WINDOWS_ONLY);
    }
    list
}

// ---- Utilidades ----

fn get(url: &str) -> Option<String> {
    static CLIENT: Lazy<Option<reqwest::blocking::Client>> = Lazy::new(|| {
        reqwest::blocking::Client::builder()
            .timeout(HTTP_TIMEOUT)
            .user_agent(crate::identity::current().user_agent)
            .build()
            .ok()
    });
    let response = CLIENT.as_ref()?.get(url).send().ok()?;
    response
        .status()
        .is_success()
        .then(|| response.text().ok())
        .flatten()
}

fn run(program: &str, args: &[&str]) -> Option<Output> {
    crate::process::run_with_timeout_env(program, args, COMMAND_TIMEOUT, &[("NO_COLOR", "1")])
}

fn stdout_of(output: &Output) -> Option<String> {
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

fn to_count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// ¿`latest` es más nueva que `have`? Sin poder leer alguna, no.
fn newer(latest: &str, have: &str) -> bool {
    match (Version::parse(latest), Version::parse(have)) {
        (Some(latest), Some(have)) => latest.is_newer_than(&have),
        _ => false,
    }
}

/// Un nombre que se puede poner en la ruta de una URL tal cual.
fn safe_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 200
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

/// Compara cada `(nombre, versión)` con la publicada, unos cuantos a la vez.
/// `None` si no contestó ninguno: sin red no se dice «al día».
fn count_outdated(
    installed: &[(String, String)],
    latest: fn(&str) -> Option<String>,
) -> Option<u32> {
    if installed.is_empty() {
        return Some(0);
    }
    let installed = &installed[..installed.len().min(MAX_LOOKUPS)];
    let mut answered = false;
    let mut outdated = 0;
    for chunk in installed.chunks(PARALLEL_LOOKUPS) {
        let results: Vec<Option<bool>> = std::thread::scope(|scope| {
            let handles: Vec<_> = chunk
                .iter()
                .map(|(name, have)| scope.spawn(move || latest(name).map(|v| newer(&v, have))))
                .collect();
            handles
                .into_iter()
                .map(|handle| handle.join().ok().flatten())
                .collect()
        });
        for result in results.into_iter().flatten() {
            answered = true;
            outdated += usize::from(result);
        }
    }
    answered.then(|| to_count(outdated))
}

/// Carpeta donde WTerminal deja los programas (`WTERMINAL_PROGRAMS`), que la
/// app publica para lo que lanza y no en su propio entorno.
fn store_programs() -> Option<PathBuf> {
    std::env::var_os("WTERMINAL_PROGRAMS")
        .map(PathBuf::from)
        .or_else(|| {
            crate::process::extra_environment()
                .into_iter()
                .find(|(name, _)| name == "WTERMINAL_PROGRAMS")
                .map(|(_, value)| PathBuf::from(value))
        })
}

fn env_dir(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

fn home() -> Option<PathBuf> {
    env_dir(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
}

// ---- pipx ----

fn pipx_present() -> bool {
    crate::path_env::is_tool_installed("pipx")
}

fn pipx_count() -> Option<u32> {
    let text = stdout_of(&run("pipx", &["list", "--json"])?)?;
    count_outdated(&pipx_installed(&text)?, pypi_latest)
}

/// Las aplicaciones de `pipx list --json`. Fuera las fijadas (`pipx pin`,
/// que `upgrade-all` respeta) y las que no salieron de PyPI.
fn pipx_installed(json: &str) -> Option<Vec<(String, String)>> {
    let value: Value = serde_json::from_str(json).ok()?;
    let venvs = value.get("venvs")?.as_object()?;
    Some(
        venvs
            .values()
            .filter_map(|venv| venv.pointer("/metadata/main_package"))
            .filter(|main| main.get("pinned").and_then(Value::as_bool) != Some(true))
            .filter(|main| {
                let origin = main
                    .get("package_or_url")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                !origin.contains(['/', '\\'])
            })
            .filter_map(|main| {
                let name = main.get("package")?.as_str()?;
                let version = main.get("package_version")?.as_str()?;
                safe_name(name).then(|| (name.to_string(), version.to_string()))
            })
            .collect(),
    )
}

fn pypi_latest(name: &str) -> Option<String> {
    let value: Value =
        serde_json::from_str(&get(&format!("https://pypi.org/pypi/{name}/json"))?).ok()?;
    Some(value.pointer("/info/version")?.as_str()?.to_string())
}

// ---- .NET ----

/// Hay `dotnet` y alguna herramienta global (`~/.dotnet/tools/.store`).
fn dotnet_present() -> bool {
    let has_tools = home()
        .map(|home| home.join(".dotnet").join("tools").join(".store"))
        .and_then(|dir| std::fs::read_dir(dir).ok())
        .is_some_and(|entries| {
            entries.flatten().any(|entry| {
                entry.path().is_dir() && !entry.file_name().to_string_lossy().starts_with('.')
            })
        });
    has_tools && crate::path_env::is_tool_installed("dotnet")
}

fn dotnet_count() -> Option<u32> {
    let text = stdout_of(&run("dotnet", &["tool", "list", "--global"])?)?;
    count_outdated(&dotnet_installed(&text), nuget_latest)
}

/// La tabla de `dotnet tool list`: las filas tras la línea de guiones, sin
/// depender del idioma de la cabecera.
fn dotnet_installed(table: &str) -> Vec<(String, String)> {
    table
        .lines()
        .skip_while(|line| !line.trim_start().starts_with("---"))
        .skip(1)
        .filter_map(|line| {
            let mut columns = line.split_whitespace();
            let name = columns.next()?;
            let version = columns.next()?;
            (safe_name(name) && Version::parse(version).is_some())
                .then(|| (name.to_string(), version.to_string()))
        })
        .collect()
}

fn nuget_latest(name: &str) -> Option<String> {
    nuget_newest_stable(&get(&format!(
        "https://api.nuget.org/v3-flatcontainer/{}/index.json",
        name.to_ascii_lowercase()
    ))?)
}

/// La mayor versión estable: `dotnet tool update` no pasa a una preliminar.
fn nuget_newest_stable(json: &str) -> Option<String> {
    let value: Value = serde_json::from_str(json).ok()?;
    value
        .get("versions")?
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .filter(|version| !version.contains('-'))
        .fold(None, |best: Option<&str>, version| match best {
            Some(best) if !newer(version, best) => Some(best),
            _ => Some(version),
        })
        .map(str::to_string)
}

// ---- Composer ----

fn composer_home() -> Option<PathBuf> {
    if let Some(dir) = env_dir("COMPOSER_HOME") {
        return Some(dir);
    }
    if cfg!(windows) {
        return env_dir("APPDATA").map(|dir| dir.join("Composer"));
    }
    let home = home()?;
    // Composer usa ~/.config/composer (XDG) y, si ya existía, ~/.composer.
    [
        home.join(".config").join("composer"),
        home.join(".composer"),
    ]
    .into_iter()
    .find(|dir| dir.join("composer.json").is_file())
}

fn composer_present() -> bool {
    composer_home().is_some_and(|dir| dir.join("composer.json").is_file())
        && crate::path_env::is_tool_installed("composer")
}

/// Lo que haría su botón, simulado. `composer outdated` no sirve: con una
/// versión mayor publicada da esa por «la última» y esconde la compatible
/// que `composer global update` sí instala.
fn composer_count() -> Option<u32> {
    let output = crate::process::run_with_timeout_capture(
        "composer",
        &[
            "global",
            "update",
            "--dry-run",
            "--no-interaction",
            "--no-ansi",
        ],
        COMMAND_TIMEOUT,
        &[],
    )?;
    // Composer cuenta lo que hace por stderr.
    output.status.success().then(|| {
        composer_upgrades(&format!(
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ))
    })
}

/// Los paquetes de «- Upgrading a/b (1.0 => 1.1)», sin repetir: sale una vez
/// por el archivo de bloqueo y otra por los paquetes.
fn composer_upgrades(text: &str) -> u32 {
    to_count(
        text.lines()
            .filter_map(|line| line.trim().strip_prefix("- Upgrading "))
            .filter_map(|rest| rest.split_whitespace().next())
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
    )
}

// ---- GHCup ----

fn ghcup_present() -> bool {
    crate::path_env::is_tool_installed("ghcup")
}

/// `ghcup upgrade` actualiza GHCup, no GHC ni Cabal: se mira solo eso.
fn ghcup_count() -> Option<u32> {
    let have = stdout_of(&run("ghcup", &["--numeric-version"])?)?;
    let list = stdout_of(&run("ghcup", &["list", "--raw-format", "-t", "ghcup"])?)?;
    ghcup_outdated(&have, &list)
}

fn ghcup_outdated(have: &str, list: &str) -> Option<u32> {
    let latest = list.lines().find_map(|line| {
        let mut columns = line.split_whitespace();
        (columns.next()? == "ghcup").then_some(())?;
        let version = columns.next()?;
        columns
            .next()?
            .split(',')
            .any(|tag| tag == "latest")
            .then(|| version.to_string())
    })?;
    Version::parse(have)?;
    Some(u32::from(newer(&latest, have)))
}

// ---- MSYS2 ----

/// La raíz de MSYS2 con la toolchain que pone WTerminal, en los sitios que
/// mira su acción (`MSYS2_ROOTS`).
fn msys2_root() -> Option<PathBuf> {
    let mut roots = vec![PathBuf::from(r"C:\msys64")];
    roots.extend(env_dir("ProgramFiles").map(|dir| dir.join("MSYS2")));
    roots.extend(env_dir("LOCALAPPDATA").map(|dir| dir.join("msys64")));
    roots.extend(store_programs().map(|dir| dir.join("MSYS2.MSYS2")));
    roots.into_iter().find(|root| {
        root.join(r"usr\bin\bash.exe").is_file() && root.join(r"ucrt64\bin\gcc.exe").is_file()
    })
}

fn msys2_present() -> bool {
    msys2_root().is_some()
}

/// Lo que hace `checkupdates` de Arch: los índices nuevos van a una base
/// temporal, así la de MSYS2 no se queda a medio sincronizar.
const MSYS2_CHECK: &str = "db=$(mktemp -d) && cp -r /var/lib/pacman/local \"$db/local\" && pacman -Sy --dbpath \"$db\" --logfile /dev/null >/dev/null 2>&1 && { pacman -Qu --dbpath \"$db\"; echo WT_OK; }; rm -rf \"$db\"";

fn msys2_count() -> Option<u32> {
    let bash = msys2_root()?.join(r"usr\bin\bash.exe");
    let output = crate::process::run_with_timeout_env(
        &bash.to_string_lossy(),
        &["-lc", MSYS2_CHECK],
        MSYS2_TIMEOUT,
        &[("LC_ALL", "C"), ("MSYSTEM", "UCRT64")],
    )?;
    msys2_outdated(&String::from_utf8_lossy(&output.stdout))
}

fn msys2_outdated(text: &str) -> Option<u32> {
    text.lines().any(|line| line.trim() == "WT_OK").then(|| {
        to_count(
            text.lines()
                .filter(|line| line.contains(" -> ") && !line.contains("[ignored]"))
                .count(),
        )
    })
}

// ---- Descargas oficiales ----

fn official_base() -> Option<PathBuf> {
    store_programs().or_else(|| env_dir("LOCALAPPDATA").map(|dir| dir.join("Programs")))
}

fn kotlin_dir() -> Option<PathBuf> {
    official_base()
        .map(|base| base.join("kotlin").join("kotlinc"))
        .filter(|dir| dir.join("bin").join("kotlinc.bat").is_file())
}

fn adb_dir() -> Option<PathBuf> {
    env_dir("LOCALAPPDATA")
        .map(|dir| dir.join("Android").join("platform-tools"))
        .filter(|dir| dir.join("adb.exe").is_file())
}

fn composer_program() -> Option<PathBuf> {
    [
        store_programs().map(|dir| dir.join("Composer")),
        env_dir("LOCALAPPDATA").map(|dir| dir.join("Programs").join("Composer")),
    ]
    .into_iter()
    .flatten()
    .map(|dir| dir.join("composer.bat"))
    .find(|path| path.is_file())
}

fn official_present() -> bool {
    kotlin_dir().is_some() || adb_dir().is_some() || composer_program().is_some()
}

/// Racket no se mira: su instalador lo registra y WinGet ya avisa de él.
fn official_count() -> Option<u32> {
    let checks: [Option<bool>; 3] = std::thread::scope(|scope| {
        let kotlin = scope.spawn(|| kotlin_dir().and_then(|dir| kotlin_outdated(&dir)));
        let adb = scope.spawn(|| adb_dir().and_then(|dir| adb_outdated(&dir)));
        let composer = scope.spawn(|| composer_program().and_then(|path| composer_self(&path)));
        [kotlin, adb, composer].map(|handle| handle.join().ok().flatten())
    });
    checks
        .iter()
        .any(Option::is_some)
        .then(|| to_count(checks.iter().filter(|check| **check == Some(true)).count()))
}

fn kotlin_outdated(dir: &Path) -> Option<bool> {
    let have = std::fs::read_to_string(dir.join("build.txt")).ok()?;
    let (release, _) = crate::github::shared_client()
        .latest_release("JetBrains/kotlin")
        .ok()?;
    Some(newer(&release?.tag, have.trim()))
}

fn adb_outdated(dir: &Path) -> Option<bool> {
    let properties = std::fs::read_to_string(dir.join("source.properties")).ok()?;
    let have = adb_installed(&properties)?;
    let latest = [
        "https://dl.google.com/android/repository/repository2-3.xml",
        "https://dl.google.com/android/repository/repository2-1.xml",
    ]
    .iter()
    .find_map(|url| adb_published(&get(url)?))?;
    Some(newer(&latest, &have))
}

fn adb_installed(properties: &str) -> Option<String> {
    properties.lines().find_map(|line| {
        line.trim()
            .strip_prefix("Pkg.Revision=")
            .map(|version| version.trim().to_string())
    })
}

fn adb_published(xml: &str) -> Option<String> {
    static REVISION: Lazy<regex::Regex> = Lazy::new(|| {
        regex::Regex::new(r#"<major>(\d+)</major>\s*<minor>(\d+)</minor>\s*<micro>(\d+)</micro>"#)
            .expect("expresión fija")
    });
    // El índice trae también las de prueba, y delante: la descarga es la estable.
    let stable = xml.split("<remotePackage ").find(|package| {
        package.starts_with("path=\"platform-tools\"") && package.contains("channel-0")
    })?;
    let found = REVISION.captures(stable)?;
    Some(format!("{}.{}.{}", &found[1], &found[2], &found[3]))
}

fn composer_self(program: &Path) -> Option<bool> {
    let output = run(
        &program.to_string_lossy(),
        &["--version", "--no-ansi", "--no-interaction"],
    )?;
    let have = composer_version(&stdout_of(&output)?)?;
    let value: Value = serde_json::from_str(&get("https://getcomposer.org/versions")?).ok()?;
    let latest = value.pointer("/stable/0/version")?.as_str()?;
    Some(newer(latest, &have))
}

fn composer_version(text: &str) -> Option<String> {
    text.lines()
        .find_map(|line| line.trim().strip_prefix("Composer version "))
        .and_then(|rest| rest.split_whitespace().next())
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pipx_deja_fuera_lo_fijado_y_lo_que_no_es_de_pypi() {
        let json = r#"{"pipx_spec_version":"0.1","venvs":{
            "black":{"metadata":{"main_package":{"package":"black","package_or_url":"black","package_version":"23.1.0"}}},
            "fijo":{"metadata":{"main_package":{"package":"fijo","package_or_url":"fijo","package_version":"1","pinned":true}}},
            "git":{"metadata":{"main_package":{"package":"git","package_or_url":"git+https://x/y","package_version":"1"}}}}}"#;
        assert_eq!(
            pipx_installed(json).unwrap(),
            vec![("black".to_string(), "23.1.0".to_string())]
        );
        assert_eq!(pipx_installed(r#"{"venvs":{}}"#).unwrap(), vec![]);
        assert!(pipx_installed("no es json").is_none());
    }

    #[test]
    fn dotnet_lee_la_tabla_en_cualquier_idioma_y_la_ultima_estable() {
        let table = "Id. del paquete      Versión      Comandos\n----------------------\ncsharpier            1.4.3        csharpier\ndotnet-ef            11.0.1       dotnet-ef\n";
        assert_eq!(
            dotnet_installed(table),
            vec![
                ("csharpier".to_string(), "1.4.3".to_string()),
                ("dotnet-ef".to_string(), "11.0.1".to_string())
            ]
        );
        assert!(dotnet_installed("sin tabla").is_empty());
        assert_eq!(
            nuget_newest_stable(r#"{"versions":["1.9.0","1.10.0","2.0.0-rc.1"]}"#).as_deref(),
            Some("1.10.0")
        );
    }

    #[test]
    fn composer_cuenta_solo_lo_que_su_boton_puede_subir() {
        let text = "Changed current directory to /x\nLock file operations: 0 installs, 1 update, 0 removals\n  - Upgrading psr/log (1.1.0 => 1.1.4)\nPackage operations: 0 installs, 1 update, 0 removals\n  - Upgrading psr/log (1.1.0 => 1.1.4)";
        assert_eq!(composer_upgrades(text), 1);
        assert_eq!(composer_upgrades("Nothing to modify in lock file"), 0);
        assert_eq!(
            composer_version("Composer version 2.8.4 2024-12-11 11:57:47\nPHP version 8.4")
                .as_deref(),
            Some("2.8.4")
        );
    }

    #[test]
    fn ghcup_msys2_y_adb_leen_sus_formatos() {
        assert_eq!(
            ghcup_outdated("0.1.50.2\n", "ghcup 0.2.7.1 latest,recommended \n"),
            Some(1)
        );
        assert_eq!(
            ghcup_outdated("0.2.7.1", "ghcup 0.2.7.1 latest,recommended"),
            Some(0)
        );
        assert_eq!(ghcup_outdated("0.2.7.1", ""), None);
        assert_eq!(
            msys2_outdated("bash 5.2-1 -> 5.2-2\ngcc 1 -> 2 [ignored]\nWT_OK\n"),
            Some(1)
        );
        assert_eq!(msys2_outdated("WT_OK"), Some(0));
        assert_eq!(msys2_outdated("sin red"), None);
        assert_eq!(
            adb_installed("Pkg.UserSrc=false\nPkg.Revision=35.0.2\n").as_deref(),
            Some("35.0.2")
        );
        assert_eq!(
            // La de pruebas va delante: con ella ADB salía siempre por actualizar.
            adb_published(
                r#"<remotePackage path="platform-tools"><revision><major>37</major><minor>0</minor><micro>4</micro></revision><channelRef ref="channel-2"/></remotePackage>
                <remotePackage path="platform-tools"><revision><major>37</major><minor>0</minor><micro>3</micro></revision><channelRef ref="channel-0"/></remotePackage>"#
            )
            .as_deref(),
            Some("37.0.3")
        );
    }

    #[test]
    fn los_nombres_raros_no_llegan_a_una_url() {
        assert!(safe_name("dotnet-ef"));
        assert!(!safe_name("../x"));
        assert!(!safe_name("a b"));
        assert!(!safe_name(""));
        assert!(newer("2.1.0", "2.0.21-release-482"));
        assert!(!newer("2.0.21", "2.0.21-release-482"));
    }

    #[test]
    fn sin_respuesta_de_nadie_no_se_dice_que_esta_al_dia() {
        let uno = [("a".to_string(), "1".to_string())];
        assert_eq!(count_outdated(&uno, |_| None), None);
        assert_eq!(count_outdated(&uno, |_| Some("2".into())), Some(1));
        assert_eq!(count_outdated(&uno, |_| Some("1".into())), Some(0));
        assert_eq!(count_outdated(&[], |_| None), Some(0));
    }

    /// Consulta de verdad lo que haya en este equipo; a mano:
    /// `cargo test los_origenes_de_este_equipo -- --ignored --nocapture`.
    #[test]
    #[ignore = "usa la red y lo instalado en el equipo"]
    fn los_origenes_de_este_equipo() {
        for probe in probes() {
            if (probe.present)() {
                println!("{}: {:?}", probe.id, (probe.count)());
            } else {
                println!("{}: no está", probe.id);
            }
        }
    }
}
