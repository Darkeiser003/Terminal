//! Detección pasiva de actualizaciones de los programas del equipo, en TODOS
//! los orígenes que haya (21-12, Romen: «un popup indicando al usuario cuándo
//! instalar, como se hace con winget, para todos los repo o stores, pues solo
//! lo tiene winget por ahora» y «Chocolatey, pacman, apt, paru, yay, todo»).
//!
//! Cada origen es una consulta de solo lectura con su timeout, y todas van en
//! paralelo: un origen lento o roto no retrasa a los demás ni a la ventana.
//! Nunca instala nada ni pide refrescar índices; algunos gestores (Scoop,
//! Chocolatey) consultan su repositorio como parte de la propia consulta.
//! Cada origen con algo pendiente lleva la acción del catálogo que lo
//! actualiza («Actualizaciones» en Entorno y dependencias): el aviso no
//! inventa comandos, ejecuta los mismos que se ven en el panel.

use std::process::Output;
use std::time::Duration;

use serde::Serialize;

use super::language_sources;
use crate::platform::traits::HostPlatform;

/// La mayoría responde en un par de segundos; WinGet, Chocolatey y Scoop
/// consultan su repositorio y en una VM fría pasan de los 12 s de antes.
const CHECK_TIMEOUT: Duration = Duration::from_secs(45);
const C_LOCALE: &[(&str, &str)] = &[("LC_ALL", "C"), ("LANG", "C")];

/// Lo pendiente en un origen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceUpdates {
    /// Identificador estable (`winget`, `choco`, `aur`…); no procede de IPC.
    pub id: String,
    /// Nombre para el usuario («Chocolatey», «AUR · paru»…).
    pub label: String,
    /// Cuántos paquetes tienen versión nueva.
    pub count: u32,
    /// Acción del catálogo que actualiza este origen. `None` cuando no hay
    /// un «actualizar todo» seguro (pip: forzarlo rompe dependencias).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action_id: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageUpdateStatus {
    pub available: bool,
    /// Los orígenes con algo pendiente, unidos por comas (`winget,choco`).
    /// El aviso recuerda «Ahora no» con esta firma: si cambia lo pendiente,
    /// vuelve a salir.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manager: Option<String>,
    #[serde(default)]
    pub sources: Vec<SourceUpdates>,
    /// «Actualizar todo (todos los orígenes)», si este sistema la tiene.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub all_action_id: Option<String>,
}

/// Cómo se lee la salida de una consulta: `Some(n)` paquetes pendientes,
/// `None` si la salida no se reconoce (no se avisa de lo que no se sabe).
type Parser = fn(&Output) -> Option<u32>;

/// Un origen que se puede consultar. `gate` es el ejecutable que tiene que
/// existir para preguntarle.
#[derive(Clone, Copy)]
struct Source {
    id: &'static str,
    label: &'static str,
    gate: &'static str,
    program: &'static str,
    args: &'static [&'static str],
    parse: Parser,
    action: Option<&'static str>,
}

const WINGET_LIST: &[&str] = &[
    "list",
    "--upgrade-available",
    "--accept-source-agreements",
    "--disable-interactivity",
];

/// Orígenes de Windows. WinGet y la Microsoft Store salen de la misma
/// consulta (columna «Origen»), así que la Store no tiene entrada propia.
const WINDOWS_SOURCES: &[Source] = &[
    Source {
        id: "winget",
        label: "WinGet",
        gate: "winget",
        program: "winget",
        args: WINGET_LIST,
        parse: parse_winget_source_winget,
        action: Some("winget-upgrade"),
    },
    Source {
        id: "choco",
        label: "Chocolatey",
        gate: "choco",
        program: "choco",
        args: &[
            "outdated",
            "--limit-output",
            "--ignore-pinned",
            "--ignore-unfound",
        ],
        parse: parse_choco,
        action: Some("choco-upgrade-all"),
    },
    Source {
        id: "scoop",
        label: "Scoop",
        gate: "scoop",
        program: "scoop",
        args: &["status"],
        parse: parse_divided_table,
        action: Some("scoop-update-all"),
    },
    Source {
        id: "npm",
        label: "npm (Node.js)",
        gate: "npm",
        program: "npm",
        args: &["outdated", "--global", "--json"],
        parse: parse_npm,
        action: Some("npm-upgrade"),
    },
    Source {
        id: "pip",
        label: "pip (Python)",
        gate: "python",
        program: "python",
        args: &[
            "-m",
            "pip",
            "list",
            "--outdated",
            "--format=json",
            "--disable-pip-version-check",
        ],
        parse: parse_json_array,
        // 23-12: con su acción, como winget y Chocolatey (antes None).
        action: Some("pip-upgrade"),
    },
    Source {
        id: "rustup",
        label: "Rust (rustup)",
        gate: "rustup",
        program: "rustup",
        args: &["check"],
        parse: parse_rustup,
        action: Some("rustup-upgrade"),
    },
    Source {
        id: "cargo",
        label: "cargo install",
        gate: "cargo-install-update",
        program: "cargo-install-update",
        args: &["install-update", "--list"],
        parse: parse_cargo_install_update,
        action: Some("cargo-upgrade"),
    },
];

/// Orígenes comunes a Linux y macOS, además del gestor del sistema.
/// pip en Linux y macOS (23-12, ESTANDARIZAR: el mismo origen que en
/// Windows). Con un Python que gestiona el sistema (PEP 668,
/// `EXTERNALLY-MANAGED`, fuera de un venv) contesta `[]`: esos paquetes son
/// del gestor de la distro y «Actualizar todo con pip» tampoco los toca, así
/// que avisar de ellos sería un aviso que no se puede atender.
const POSIX_PIP_OUTDATED: &str = "import json,os,subprocess,sys,sysconfig\nm=os.path.join(sysconfig.get_path('stdlib'),'EXTERNALLY-MANAGED')\nif os.path.exists(m) and sys.prefix==sys.base_prefix:\n    print('[]'); sys.exit(0)\nsys.exit(subprocess.call([sys.executable,'-m','pip','list','--outdated','--format=json','--disable-pip-version-check']))";

const POSIX_LANGUAGE_SOURCES: &[Source] = &[
    Source {
        id: "pip",
        label: "pip (Python)",
        gate: "python3",
        program: "python3",
        args: &["-c", POSIX_PIP_OUTDATED],
        parse: parse_json_array,
        action: Some("pip-upgrade"),
    },
    Source {
        id: "npm",
        label: "npm (Node.js)",
        gate: "npm",
        program: "npm",
        args: &["outdated", "--global", "--json"],
        parse: parse_npm,
        action: Some("npm-upgrade"),
    },
    Source {
        id: "rustup",
        label: "Rust (rustup)",
        gate: "rustup",
        program: "rustup",
        args: &["check"],
        parse: parse_rustup,
        action: Some("rustup-upgrade"),
    },
    Source {
        id: "cargo",
        label: "cargo install",
        gate: "cargo-install-update",
        program: "cargo-install-update",
        args: &["install-update", "--list"],
        parse: parse_cargo_install_update,
        action: Some("cargo-upgrade"),
    },
];

const LINUX_EXTRA_SOURCES: &[Source] = &[
    Source {
        id: "aur",
        label: "AUR · paru",
        gate: "paru",
        program: "paru",
        args: &["-Qua"],
        parse: parse_arrow_lines,
        action: Some("aur-update"),
    },
    Source {
        id: "aur",
        label: "AUR · yay",
        gate: "yay",
        program: "yay",
        args: &["-Qua"],
        parse: parse_arrow_lines,
        action: Some("aur-update"),
    },
    Source {
        id: "flatpak",
        label: "Flatpak",
        gate: "flatpak",
        program: "flatpak",
        args: &["remote-ls", "--updates", "--columns=application"],
        parse: parse_nonempty_lines,
        action: Some("flatpak-update"),
    },
    Source {
        id: "snap",
        label: "Snap",
        gate: "snap",
        program: "snap",
        args: &["refresh", "--list"],
        parse: parse_snap,
        action: Some("snap-refresh"),
    },
    // Homebrew también en Linux: es el store de usuario de los sistemas de
    // solo lectura (Bazzite y otros lo traen de serie).
    Source {
        id: "brew",
        label: "Homebrew",
        gate: "brew",
        program: "brew",
        args: &["outdated", "--quiet"],
        parse: parse_nonempty_lines,
        action: Some("brew-update"),
    },
];

const MAC_SOURCES: &[Source] = &[
    Source {
        id: "brew",
        label: "Homebrew",
        gate: "brew",
        program: "brew",
        args: &["outdated", "--quiet"],
        parse: parse_nonempty_lines,
        action: Some("brew-update"),
    },
    Source {
        id: "mas",
        label: "Mac App Store",
        gate: "mas",
        program: "mas",
        args: &["outdated"],
        parse: parse_nonempty_lines,
        action: Some("mas-upgrade"),
    },
];

/// El gestor de la distro: lo que ya dijo el inventario rápido (no se inicia
/// otra detección de shells, WSL, Docker ni ADB).
fn linux_system_source(linux_manager: Option<&str>) -> Option<Source> {
    let (id, label, program, args, parse): (_, _, _, &'static [&'static str], Parser) =
        match linux_manager? {
            // `-s` simula la transacción: no refresca apt ni instala nada.
            "apt" => ("apt", "APT", "apt-get", &["-s", "upgrade"], parse_apt),
            // dnf devuelve 100 cuando hay actualizaciones y 0 cuando está al día.
            "dnf" => ("dnf", "DNF", "dnf", &["check-update", "--quiet"], parse_dnf),
            // Misma salida que dnf, que salió de él.
            "yum" => ("yum", "YUM", "yum", &["check-update", "--quiet"], parse_dnf),
            // `-M` sincroniza los índices en memoria: no necesita root ni
            // toca el sistema. Una línea por paquete con actualización.
            "xbps" => (
                "xbps",
                "XBPS",
                "xbps-install",
                &["-Mun"],
                parse_nonempty_lines,
            ),
            "pacman" => ("pacman", "pacman", "pacman", &["-Qu"], parse_arrow_lines),
            "zypper" => (
                "zypper",
                "zypper",
                "zypper",
                &["--non-interactive", "list-updates"],
                parse_zypper,
            ),
            "apk" => ("apk", "apk", "apk", &["version", "-l", "<"], parse_apk),
            _ => return None,
        };
    Some(Source {
        id,
        label,
        gate: program,
        program,
        args,
        parse,
        action: Some("pkg-update"),
    })
}

/// Los orígenes que tiene sentido consultar en este sistema, sin mirar aún
/// si su ejecutable está.
fn candidate_sources(linux_manager: Option<&str>) -> Vec<Source> {
    if crate::platform::host().is_windows() {
        return WINDOWS_SOURCES.to_vec();
    }
    let mut sources = Vec::new();
    if cfg!(target_os = "macos") {
        sources.extend_from_slice(MAC_SOURCES);
    } else {
        sources.extend(linux_system_source(linux_manager));
        let mut aur_seen = false;
        for source in LINUX_EXTRA_SOURCES {
            // paru y yay leen el mismo AUR: con uno basta (paru primero,
            // como en «Actualizar los paquetes del AUR»).
            if source.id == "aur" {
                if aur_seen {
                    continue;
                }
                if !crate::path_env::is_tool_installed(source.gate) {
                    continue;
                }
                aur_seen = true;
            }
            sources.push(*source);
        }
    }
    sources.extend_from_slice(POSIX_LANGUAGE_SOURCES);
    sources
}

/// Un origen de este equipo, para elegir en Ajustes de cuáles avisar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceInfo {
    pub id: String,
    pub label: String,
}

/// Los orígenes que hay en este equipo (su ejecutable está), con la
/// Microsoft Store detrás de WinGet, que sale de la misma consulta (23-12,
/// Romen: «elegir qué herramientas te ofrecen actualizar y cuáles no, en vez
/// de no mostrar nunca más el popup»).
pub fn present_sources(linux_manager: Option<&str>) -> Vec<SourceInfo> {
    let mut list = Vec::new();
    for source in candidate_sources(linux_manager)
        .into_iter()
        .filter(|source| crate::path_env::is_tool_installed(source.gate))
    {
        list.push(SourceInfo {
            id: source.id.into(),
            label: source.label.into(),
        });
        if source.program == "winget" {
            list.push(SourceInfo {
                id: "msstore".into(),
                label: "Microsoft Store".into(),
            });
        }
    }
    list.extend(
        language_sources::probes()
            .into_iter()
            .filter(|probe| (probe.present)())
            .map(|probe| SourceInfo {
                id: probe.id.into(),
                label: probe.label.into(),
            }),
    );
    list
}

/// `packageUpdateMutedSources` y `packageUpdateAllSkip` (listas separadas por
/// comas) como ids.
pub fn muted_ids(text: &str) -> Vec<String> {
    text.split([',', '\n', ';'])
        .map(|id| id.trim().to_ascii_lowercase())
        .filter(|id| !id.is_empty())
        .collect()
}

/// ¿Hace falta preguntar a este origen? WinGet contesta también por la
/// Microsoft Store: se pregunta si alguno de los dos sigue avisando.
fn wanted(source: &Source, muted: &[String]) -> bool {
    let is_muted = |id: &str| muted.iter().any(|item| item == id);
    if source.program == "winget" {
        return !(is_muted(source.id) && is_muted("msstore"));
    }
    !is_muted(source.id)
}

/// ¿Hay al menos un origen que preguntar? Lo usa el comando para no lanzar
/// hilos en un sistema sin gestores.
pub fn has_sources(linux_manager: Option<&str>) -> bool {
    candidate_sources(linux_manager)
        .iter()
        .any(|source| crate::path_env::is_tool_installed(source.gate))
        || language_sources::probes()
            .iter()
            .any(|probe| (probe.present)())
}

/// Pregunta a todos los orígenes presentes, en paralelo, menos los que el
/// usuario no quiere que avisen (`muted`): a esos ni se les pregunta.
pub fn check_all(linux_manager: Option<&str>, muted: &[String]) -> PackageUpdateStatus {
    let present: Vec<Source> = candidate_sources(linux_manager)
        .into_iter()
        .filter(|source| crate::path_env::is_tool_installed(source.gate))
        .filter(|source| wanted(source, muted))
        .collect();
    let probes: Vec<language_sources::Probe> = language_sources::probes()
        .into_iter()
        .filter(|probe| !muted.iter().any(|id| id == probe.id))
        .filter(|probe| (probe.present)())
        .collect();
    let mut found: Vec<SourceUpdates> = std::thread::scope(|scope| {
        let mut handles: Vec<_> = present
            .iter()
            .map(|source| (source.id, scope.spawn(|| query(source))))
            .collect();
        handles.extend(
            probes
                .iter()
                .map(|probe| (probe.id, scope.spawn(|| query_probe(probe)))),
        );
        handles
            .into_iter()
            .flat_map(|(id, handle)| {
                let result = handle.join().ok().flatten();
                if result.is_none() {
                    log_warn!(
                        "No se pudo consultar el estado de actualizaciones de un origen",
                        serde_json::json!({ "source": id })
                    );
                }
                result.unwrap_or_default()
            })
            .collect()
    });
    found.retain(|source| source.count > 0 && !muted.contains(&source.id));
    summarize(found)
}

fn summarize(sources: Vec<SourceUpdates>) -> PackageUpdateStatus {
    if sources.is_empty() {
        return PackageUpdateStatus::default();
    }
    let signature = sources
        .iter()
        .map(|source| source.id.as_str())
        .collect::<Vec<_>>()
        .join(",");
    PackageUpdateStatus {
        available: true,
        manager: Some(signature),
        sources,
        all_action_id: Some("upgrade-everything".to_string()),
    }
}

/// Ejecuta la consulta de un origen. WinGet devuelve dos entradas (WinGet y
/// la Microsoft Store), los demás una.
fn query(source: &Source) -> Option<Vec<SourceUpdates>> {
    let output = if source.program == "winget" {
        // WinGet comparte el cerrojo con la precarga de Dependencias: lanzados
        // a la vez, uno de los dos fallaba al arrancar la app.
        crate::process::winget_run_env(source.args, CHECK_TIMEOUT, C_LOCALE)?
    } else {
        crate::process::run_with_timeout_env(source.program, source.args, CHECK_TIMEOUT, C_LOCALE)?
    };
    if source.program == "winget" {
        let (winget, store) = winget_counts(&output)?;
        return Some(vec![
            entry(source, winget),
            SourceUpdates {
                id: "msstore".into(),
                label: "Microsoft Store".into(),
                count: store,
                action_id: Some("msstore-upgrade".into()),
            },
        ]);
    }
    Some(vec![entry(source, (source.parse)(&output)?)])
}

/// Los orígenes que se miran con código (`language_sources`).
fn query_probe(probe: &language_sources::Probe) -> Option<Vec<SourceUpdates>> {
    Some(vec![SourceUpdates {
        id: probe.id.into(),
        label: probe.label.into(),
        count: (probe.count)()?,
        action_id: Some(probe.action.into()),
    }])
}

fn entry(source: &Source, count: u32) -> SourceUpdates {
    SourceUpdates {
        id: source.id.into(),
        label: source.label.into(),
        count,
        action_id: source.action.map(Into::into),
    }
}

fn text(output: &[u8]) -> String {
    String::from_utf8_lossy(output).into_owned()
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

fn ok(output: &Output) -> bool {
    output.status.success()
}

fn parse_apt(output: &Output) -> Option<u32> {
    ok(output).then(|| apt_updates(&output.stdout))
}

fn apt_updates(stdout: &[u8]) -> u32 {
    count(
        text(stdout)
            .lines()
            .filter(|line| line.starts_with("Inst "))
            .count(),
    )
}

fn parse_dnf(output: &Output) -> Option<u32> {
    match output.status.code()? {
        0 => Some(0),
        // `check-update --quiet` lista una fila por paquete; si no se puede
        // contar, al menos hay uno.
        100 => Some(count(nonempty_lines(&output.stdout)).max(1)),
        _ => None,
    }
}

/// pacman `-Qu`, paru y yay `-Qua`: «paquete 1.0 -> 1.1».
fn parse_arrow_lines(output: &Output) -> Option<u32> {
    // pacman -Qu sale con 1 cuando no hay nada: no es un fallo.
    Some(arrow_lines(&output.stdout))
}

fn arrow_lines(stdout: &[u8]) -> u32 {
    count(
        text(stdout)
            .lines()
            .filter(|line| line.split_once(" -> ").is_some())
            .count(),
    )
}

fn parse_zypper(output: &Output) -> Option<u32> {
    ok(output).then(|| zypper_updates(&output.stdout))
}

fn zypper_updates(stdout: &[u8]) -> u32 {
    count(
        text(stdout)
            .lines()
            .filter(|line| {
                let line = line.trim();
                line.starts_with("v |")
                    && !line.contains("Repository")
                    && line.split('|').count() >= 6
                    && line
                        .split('|')
                        .skip(1)
                        .any(|column| !column.trim().is_empty())
            })
            .count(),
    )
}

fn parse_apk(output: &Output) -> Option<u32> {
    ok(output).then(|| apk_updates(&output.stdout))
}

fn apk_updates(stdout: &[u8]) -> u32 {
    count(
        text(stdout)
            .lines()
            .filter(|line| line.contains(" < "))
            .count(),
    )
}

fn nonempty_lines(stdout: &[u8]) -> usize {
    text(stdout)
        .lines()
        .filter(|line| !line.trim().is_empty())
        .count()
}

/// Homebrew `outdated --quiet`, `mas outdated`, flatpak: una fila por paquete.
fn parse_nonempty_lines(output: &Output) -> Option<u32> {
    ok(output).then(|| count(nonempty_lines(&output.stdout)))
}

/// `snap refresh --list`: cabecera «Name Version…» y una fila por snap. Al
/// día, solo escribe en la salida de errores.
fn parse_snap(output: &Output) -> Option<u32> {
    ok(output).then(|| snap_updates(&output.stdout))
}

fn snap_updates(stdout: &[u8]) -> u32 {
    count(
        text(stdout)
            .lines()
            .filter(|line| !line.trim().is_empty() && !line.starts_with("Name "))
            .count(),
    )
}

/// `choco outdated --limit-output`: «nombre|instalada|disponible|anclado».
fn parse_choco(output: &Output) -> Option<u32> {
    // choco sale con 2 cuando hay paquetes desactualizados (su código de
    // «hay algo»), con 0 si no. Otro código es un fallo de verdad.
    match output.status.code()? {
        0 | 2 => Some(choco_updates(&output.stdout)),
        _ => None,
    }
}

fn choco_updates(stdout: &[u8]) -> u32 {
    count(
        text(stdout)
            .lines()
            .filter(|line| {
                let columns: Vec<&str> = line.trim().split('|').collect();
                columns.len() == 4
                    && !columns[0].is_empty()
                    && matches!(columns[3], "true" | "false")
                    && columns[1] != columns[2]
            })
            .count(),
    )
}

/// Tabla con una línea de guiones bajo la cabecera (`scoop status`). Sin
/// tabla («Everything is ok!») es que no hay nada.
fn parse_divided_table(output: &Output) -> Option<u32> {
    ok(output).then(|| divided_table_rows(&output.stdout))
}

fn divided_table_rows(stdout: &[u8]) -> u32 {
    let stdout = text(stdout);
    let lines: Vec<&str> = stdout.lines().collect();
    let Some(divider) = lines.iter().position(|line| {
        let trimmed = line.trim();
        trimmed.len() >= 3 && trimmed.bytes().all(|byte| matches!(byte, b'-' | b' '))
    }) else {
        return 0;
    };
    count(
        lines[divider + 1..]
            .iter()
            .take_while(|line| !line.trim().is_empty())
            .count(),
    )
}

/// `npm outdated --global --json`: un objeto con un paquete por clave. Sale
/// con 1 cuando hay algo, así que no se mira el código.
fn parse_npm(output: &Output) -> Option<u32> {
    let stdout = text(&output.stdout);
    let trimmed = stdout.trim();
    if trimmed.is_empty() {
        return Some(0);
    }
    let value: serde_json::Value = serde_json::from_str(trimmed).ok()?;
    value.as_object().map(|object| count(object.len()))
}

/// `pip list --outdated --format=json`: una lista de paquetes.
fn parse_json_array(output: &Output) -> Option<u32> {
    if !ok(output) {
        return None;
    }
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).ok()?;
    value.as_array().map(|array| count(array.len()))
}

/// `rustup check`: una línea por toolchain, «Update available» si hay nueva.
fn parse_rustup(output: &Output) -> Option<u32> {
    ok(output).then(|| {
        count(
            text(&output.stdout)
                .lines()
                .filter(|line| line.contains("Update available"))
                .count(),
        )
    })
}

/// `cargo install-update --list`: tabla con «Yes» en la columna «Needs update».
fn parse_cargo_install_update(output: &Output) -> Option<u32> {
    ok(output).then(|| {
        count(
            text(&output.stdout)
                .lines()
                .filter(|line| line.split_whitespace().any(|word| word == "Yes"))
                .count(),
        )
    })
}

fn parse_winget_source_winget(output: &Output) -> Option<u32> {
    winget_counts(output).map(|(winget, _)| winget)
}

/// Filas de `winget list --upgrade-available`, separadas por origen: las de
/// la Microsoft Store (`msstore`) y el resto. Una salida que no se reconoce
/// (sin cabecera) es `None`, para no crear avisos falsos.
fn winget_counts(output: &Output) -> Option<(u32, u32)> {
    if !ok(output) {
        return None;
    }
    winget_rows(&output.stdout)
}

fn winget_rows(stdout: &[u8]) -> Option<(u32, u32)> {
    let output = text(stdout);
    let lines: Vec<&str> = output.lines().collect();
    let divider = lines.iter().position(|line| {
        let trimmed = line.trim();
        trimmed.len() >= 5 && trimmed.bytes().all(|byte| byte == b'-')
    })?;
    let has_header = lines[..divider]
        .iter()
        .any(|line| line.split_whitespace().count() >= 3);
    if !has_header {
        return None;
    }
    let (mut winget, mut store) = (0u32, 0u32);
    for line in &lines[divider + 1..] {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.bytes().all(|byte| byte == b'-') {
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        if lower.contains("upgrade available") || lower.contains("upgrades available") {
            continue;
        }
        let columns: Vec<&str> = trimmed.split_whitespace().collect();
        // WinGet's Name column may contain spaces, so the package ID is not
        // reliably column 2 when split on whitespace. Its ID and the three
        // trailing Version/Available/Source fields are single tokens; inspect
        // that stable suffix instead of dropping updates for names like
        // "Visual Studio Code".
        // Los identificadores de la Microsoft Store (`9NCBCSZSJRSB`) no
        // llevan punto ni guion: en esas filas basta con que sean
        // alfanuméricos y largos.
        let from_store = columns
            .last()
            .is_some_and(|source| source.eq_ignore_ascii_case("msstore"));
        let is_package = columns.len() >= 4
            && columns.get(columns.len() - 4).is_some_and(|id| {
                id.bytes().any(|byte| byte.is_ascii_alphanumeric())
                    && (id.bytes().any(|byte| matches!(byte, b'.' | b'-' | b'_'))
                        || (from_store && id.len() >= 10))
                    && id.bytes().all(|byte| {
                        byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_' | b'+')
                    })
            });
        if !is_package {
            continue;
        }
        if from_store {
            store += 1;
        } else {
            winget += 1;
        }
    }
    Some((winget, store))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 23-12: elegir de qué orígenes avisa; WinGet se sigue preguntando
    /// mientras la Microsoft Store (que sale de su misma consulta) avise.
    #[test]
    fn los_origenes_silenciados_ni_se_preguntan() {
        assert_eq!(
            muted_ids(" Choco, pip ;\n"),
            vec!["choco".to_string(), "pip".to_string()]
        );
        let winget = WINDOWS_SOURCES
            .iter()
            .find(|source| source.id == "winget")
            .unwrap();
        let choco = WINDOWS_SOURCES
            .iter()
            .find(|source| source.id == "choco")
            .unwrap();
        assert!(wanted(winget, &muted_ids("winget")), "la Store aún avisa");
        assert!(!wanted(winget, &muted_ids("winget,msstore")));
        assert!(!wanted(choco, &muted_ids("choco")));
        assert!(wanted(choco, &[]));
        // ESTANDARIZAR: todos los orígenes tienen su acción (pip también).
        for source in WINDOWS_SOURCES.iter().chain(POSIX_LANGUAGE_SOURCES) {
            assert!(source.action.is_some(), "{} sin acción", source.id);
        }
        // pip también en Linux y macOS.
        assert!(POSIX_LANGUAGE_SOURCES
            .iter()
            .any(|source| source.id == "pip"
                && source.action == Some("pip-upgrade")
                && source.args[1].contains("EXTERNALLY-MANAGED")));
    }

    #[cfg(windows)]
    fn output(code: i32, stdout: &[u8]) -> Output {
        use std::os::windows::process::ExitStatusExt;
        Output {
            status: std::process::ExitStatus::from_raw(code as u32),
            stdout: stdout.to_vec(),
            stderr: Vec::new(),
        }
    }

    #[cfg(unix)]
    fn output(code: i32, stdout: &[u8]) -> Output {
        use std::os::unix::process::ExitStatusExt;
        Output {
            status: std::process::ExitStatus::from_raw(code << 8),
            stdout: stdout.to_vec(),
            stderr: Vec::new(),
        }
    }

    #[test]
    fn apt_cuenta_solo_lineas_de_instalacion_simulada() {
        assert_eq!(
            apt_updates(b"Reading package lists... Done\nInst curl [8.0] (8.1 repo)\nInst git [1] (2 repo)\n"),
            2
        );
        assert_eq!(
            apt_updates(b"Reading package lists... Done\n0 upgraded, 0 newly installed\n"),
            0
        );
    }

    #[test]
    fn winget_separa_la_store_y_no_confunde_el_pie_de_tabla() {
        let rows = b"Name Id Version Available Source\n------------------------------------------------------------\nTerminal.Example  Example.Terminal  1.2  1.3  winget\nMicrosoft Visual Studio Code Microsoft.VisualStudioCode 1.2.0 1.3.0 winget\nSpotify Music  9NCBCSZSJRSB  1.2  1.3  msstore\n3 upgrades available.\n";
        assert_eq!(winget_rows(rows), Some((2, 1)));
        let current = b"Name Id Version Available Source\n------------------------------------------------------------\nNo applicable upgrade found.\n";
        assert_eq!(winget_rows(current), Some((0, 0)));
        assert_eq!(winget_rows(b"source unavailable"), None);
    }

    #[test]
    fn pacman_paru_y_yay_cuentan_las_flechas() {
        assert_eq!(arrow_lines(b"bash 5.2 -> 5.3\nzsh 5.9 -> 5.9.1\n"), 2);
        assert_eq!(arrow_lines(b"warning: database is out of date\n"), 0);
        // pacman -Qu sale con 1 sin nada pendiente: no es un fallo.
        assert_eq!(parse_arrow_lines(&output(1, b"")), Some(0));
    }

    #[test]
    fn apk_zypper_y_dnf_leen_su_formato() {
        assert_eq!(apk_updates(b"bash-5.2 < 5.3\n"), 1);
        assert_eq!(apk_updates(b"bash-5.3\n"), 0);
        let listing = b"Repository | Name | Current Version | Available Version | Arch\n---+---+---+---+---\nv | repo | package | 1.0 | 1.1 | x86_64\n";
        assert_eq!(zypper_updates(listing), 1);
        assert_eq!(
            zypper_updates(b"Repository | Name | Current Version | Available Version | Arch\n"),
            0
        );
        assert_eq!(
            parse_dnf(&output(
                100,
                b"bash.x86_64 5.3 updates\ngit.x86_64 2.47 updates\n"
            )),
            Some(2)
        );
        assert_eq!(parse_dnf(&output(0, b"")), Some(0));
        assert_eq!(parse_dnf(&output(1, b"")), None);
    }

    #[test]
    fn chocolatey_cuenta_las_filas_y_acepta_su_codigo_2() {
        let rows = b"Chocolatey v2.4.0\ngit|2.46.0|2.47.1|false\nnodejs|22.1.0|22.12.0|false\n";
        assert_eq!(choco_updates(rows), 2);
        assert_eq!(parse_choco(&output(2, rows)), Some(2));
        assert_eq!(parse_choco(&output(0, b"Chocolatey v2.4.0\n")), Some(0));
        assert_eq!(parse_choco(&output(1, rows)), None);
        // Una fila con la misma versión (anclada a mano) no cuenta.
        assert_eq!(choco_updates(b"git|2.47.1|2.47.1|true\n"), 0);
    }

    #[test]
    fn scoop_lee_su_tabla_y_al_dia_no_hay_filas() {
        let rows = b"Scoop is up to date.\n\nName    Installed Version Latest Version Missing Dependencies Info\n----    ----------------- -------------- -------------------- ----\ngit     2.46.0            2.47.1\n7zip    23.01             24.09\n\n";
        assert_eq!(divided_table_rows(rows), 2);
        assert_eq!(
            divided_table_rows(b"Scoop is up to date.\nEverything is ok!\n"),
            0
        );
    }

    #[test]
    fn npm_pip_rustup_cargo_snap_y_brew_cuentan_lo_suyo() {
        assert_eq!(
            parse_npm(&output(
                1,
                br#"{"npm":{"current":"10.1.0","latest":"11.0.0"},"pnpm":{}}"#
            )),
            Some(2)
        );
        assert_eq!(parse_npm(&output(0, b"")), Some(0));
        assert_eq!(parse_npm(&output(1, b"npm ERR! something")), None);
        assert_eq!(
            parse_json_array(&output(
                0,
                br#"[{"name":"pip","version":"24.0","latest_version":"24.3"}]"#
            )),
            Some(1)
        );
        assert_eq!(
            parse_rustup(&output(0, b"stable-x86_64-pc-windows-msvc - Update available : 1.83.0 -> 1.84.0\nrustup - Up to date : 1.27.1\n")),
            Some(1)
        );
        assert_eq!(
            parse_cargo_install_update(&output(0, b"Package  Installed  Latest   Needs update\nripgrep  v14.0.0    v14.1.1  Yes\nbat      v0.24.0    v0.24.0  No\n")),
            Some(1)
        );
        assert_eq!(snap_updates(b"Name  Version  Rev  Size  Publisher  Notes\nfirefox  133.0  5000  280MB  mozilla  -\n"), 1);
        assert_eq!(parse_nonempty_lines(&output(0, b"git\nnode\n\n")), Some(2));
    }

    #[test]
    fn el_resumen_firma_los_origenes_y_ofrece_actualizar_todo() {
        assert!(!summarize(Vec::new()).available);
        let status = summarize(vec![
            SourceUpdates {
                id: "winget".into(),
                label: "WinGet".into(),
                count: 3,
                action_id: Some("winget-upgrade".into()),
            },
            SourceUpdates {
                id: "choco".into(),
                label: "Chocolatey".into(),
                count: 1,
                action_id: Some("choco-upgrade-all".into()),
            },
        ]);
        assert!(status.available);
        assert_eq!(status.manager.as_deref(), Some("winget,choco"));
        assert_eq!(status.all_action_id.as_deref(), Some("upgrade-everything"));
    }

    #[test]
    fn cada_consulta_es_de_solo_lectura() {
        // Ninguna consulta puede instalar ni actualizar: se comparan los
        // argumentos completos (`apt-get -s upgrade` contiene «upgrade», pero
        // -s lo convierte en una simulación).
        let mut all: Vec<Source> = WINDOWS_SOURCES.to_vec();
        all.extend_from_slice(POSIX_LANGUAGE_SOURCES);
        all.extend_from_slice(LINUX_EXTRA_SOURCES);
        all.extend_from_slice(MAC_SOURCES);
        for manager in ["apt", "dnf", "pacman", "zypper", "apk"] {
            all.push(linux_system_source(Some(manager)).unwrap());
        }
        assert!(linux_system_source(Some("arbitrary-command")).is_none());
        for source in &all {
            let line = format!("{} {}", source.program, source.args.join(" "));
            // pip en Linux/macOS: un script fijo que solo lista (o contesta
            // `[]` con el Python del sistema).
            let posix_pip = format!("python3 -c {POSIX_PIP_OUTDATED}");
            assert!(POSIX_PIP_OUTDATED.contains("'list','--outdated'"));
            assert!(!POSIX_PIP_OUTDATED.contains("install"));
            if line == posix_pip {
                continue;
            }
            let allowed = [
                "winget list --upgrade-available --accept-source-agreements --disable-interactivity",
                "choco outdated --limit-output --ignore-pinned --ignore-unfound",
                "scoop status",
                "npm outdated --global --json",
                "python -m pip list --outdated --format=json --disable-pip-version-check",
                "rustup check",
                "cargo-install-update install-update --list",
                "paru -Qua",
                "yay -Qua",
                "flatpak remote-ls --updates --columns=application",
                "snap refresh --list",
                "brew outdated --quiet",
                "mas outdated",
                "apt-get -s upgrade",
                "dnf check-update --quiet",
                "pacman -Qu",
                "zypper --non-interactive list-updates",
                "apk version -l <",
            ];
            assert!(
                allowed.contains(&line.as_str()),
                "consulta no permitida: {line}"
            );
        }
    }
}
