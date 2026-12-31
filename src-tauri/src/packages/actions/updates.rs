//! «Actualizaciones» por origen, y todas juntas (15-12, Romen: «¿por qué esto
//! solo actualiza con winget? ¿Y los paquetes de Chocolatey, otros
//! repositorios, stores, releases de GitHub? Entiendo separarlo de git, pero lo
//! demás debería ir junto, o tener sus opciones y una conjunta»).
//!
//! Cada origen tiene su acción y «Actualizar todo (todos los orígenes)» los
//! encadena; los repositorios clonados (`git pull`) van aparte a propósito,
//! porque actualizan código del usuario, no programas. Cada parte mira primero
//! si su gestor está y, si no, lo dice y sigue: nada se instala para poder
//! actualizarlo.
//!
//! - Windows: WinGet (`WINGET_UPGRADE_ALL`), Microsoft Store (WinGet con la
//!   fuente `msstore`), Chocolatey (como administrador, como el resto de sus
//!   acciones), Scoop, lo que WTerminal descargó de GitHub y de webs oficiales
//!   (Kotlin, ADB, Composer, Racket) y las herramientas de los lenguajes
//!   (rustup, npm, pipx, .NET, Composer, cargo-install-update, GHCup, MSYS2).
//! - Linux: el gestor de la distro, AUR, Flatpak, Snap y los lenguajes.
//! - macOS: Homebrew, la Mac App Store (`mas`) y los lenguajes.

use once_cell::sync::Lazy;

use super::{
    msys2_toolchain_update_command, InstallAction, PkgCommands, ADB_INSTALL_PS, KOTLIN_INSTALL_PS,
    MSYS2_ROOTS, RACKET_OFFICIAL_INSTALL, UPDATES_GROUP, WINGET_UPGRADE_ALL,
};

/// Lo que WinGet sabe de la Microsoft Store. `upgrade --all` sin nada que
/// actualizar responde «no hay actualización aplicable» o «no se encontró
/// ningún paquete»: no es un fallo.
pub(super) const MSSTORE_UPGRADE_ALL: &str = r#"<# winget upgrade --all --source msstore --accept-source-agreements --accept-package-agreements --disable-interactivity #> winget upgrade --all --source msstore --accept-source-agreements --accept-package-agreements --disable-interactivity; if ($LASTEXITCODE -in @(-1978335189, -1978335212)) { Write-Host 'Microsoft Store: no hay nada que actualizar.'; $global:LASTEXITCODE = 0 }"#;

/// Todo lo de Chocolatey. 1641 y 3010 son «hecho, falta reiniciar».
pub(super) const CHOCO_UPGRADE_ALL: &str = r#"<# choco upgrade all -y --no-progress #> $wtChoco = (Get-Command choco.exe -ErrorAction SilentlyContinue).Source; if (-not $wtChoco) { Write-Host 'Chocolatey no está instalado: no hay nada que actualizar con él.'; $global:LASTEXITCODE = 0 } else { & $wtChoco upgrade all -y --no-progress; if ($LASTEXITCODE -in @(1641, 3010)) { Write-Host 'Actualizado; algún paquete pide reiniciar Windows para terminar.' -ForegroundColor Yellow; $global:LASTEXITCODE = 0 } }"#;

/// Todo lo de Scoop (21-12: el aviso de actualizaciones al arrancar también
/// mira Scoop y le hacía falta su acción). `scoop update` trae los buckets y
/// `scoop update *` actualiza cada app; no necesita administrador.
pub(super) const SCOOP_UPDATE_ALL: &str = r#"<# scoop update; scoop update * #> if (-not (Get-Command scoop -ErrorAction SilentlyContinue)) { Write-Host 'Scoop no está instalado: no hay nada que actualizar con él.'; $global:LASTEXITCODE = 0 } else { scoop update; scoop update *; if (-not $?) { $global:LASTEXITCODE = 1 } else { $global:LASTEXITCODE = 0 } }"#;

/// Lo que WTerminal instaló desde GitHub o desde la web de su proyecto, cada
/// uno donde lo deja su acción de instalar. Se compara la versión instalada
/// con la publicada y solo se descarga si cambió (ADB, si Google no dice cuál
/// es la última, se descarga igual: pesa poco). Racket instalado con WinGet
/// lo actualiza WinGet, no esto.
const OFFICIAL_UPGRADE_TEMPLATE: &str = r#"<# Kotlin (GitHub), ADB (Google), Composer y Racket (sus webs): lo que descargó WTerminal #> $wtBase = if ($env:WTERMINAL_PROGRAMS) { $env:WTERMINAL_PROGRAMS } else { Join-Path $env:LOCALAPPDATA 'Programs' }; $wtFound = 0; $wtFailed = @(); [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor 3072; $wtKotlin = Join-Path $wtBase 'kotlin\kotlinc\bin\kotlinc.bat'; if (Test-Path -LiteralPath $wtKotlin) { $wtFound++; Write-Host '== Kotlin (releases de JetBrains en GitHub)' -ForegroundColor Cyan; try { $wtLatest = ([string](Invoke-RestMethod -Uri 'https://api.github.com/repos/JetBrains/kotlin/releases/latest' -Headers @{ 'User-Agent' = 'WTerminal' }).tag_name).TrimStart('v'); $wtHave = [regex]::Match((& $wtKotlin -version 2>&1 | Out-String), 'kotlinc-jvm\s+([0-9][0-9.]*)').Groups[1].Value; if ($wtHave -and $wtHave -eq $wtLatest) { Write-Host ('Kotlin ' + $wtHave + ' ya es la última.') } else { & { __KOTLIN__ } } } catch { $wtFailed += ('Kotlin: ' + $_.Exception.Message) } }; $wtAdbDir = Join-Path $env:LOCALAPPDATA 'Android\platform-tools'; if (Test-Path -LiteralPath (Join-Path $wtAdbDir 'adb.exe')) { $wtFound++; Write-Host '== ADB / Android Platform Tools (Google)' -ForegroundColor Cyan; try { $wtHave = ''; $wtProps = Join-Path $wtAdbDir 'source.properties'; if (Test-Path -LiteralPath $wtProps) { $wtHave = [regex]::Match((Get-Content -LiteralPath $wtProps -Raw), 'Pkg\.Revision=([0-9.]+)').Groups[1].Value }; $wtLatest = ''; foreach ($wtRepo in @('https://dl.google.com/android/repository/repository2-3.xml', 'https://dl.google.com/android/repository/repository2-1.xml')) { if ($wtLatest) { break }; try { $wtXml = (Invoke-WebRequest $wtRepo -UseBasicParsing).Content; $wtStable = @([regex]::Matches($wtXml, '(?s)<remotePackage path=.platform-tools.>.*?</remotePackage>') | ForEach-Object { $_.Value } | Where-Object { $_ -match 'channel-0' })[0]; $wtM = [regex]::Match([string]$wtStable, '<major>(\d+)</major>\s*<minor>(\d+)</minor>\s*<micro>(\d+)</micro>'); if ($wtM.Success) { $wtLatest = $wtM.Groups[1].Value + '.' + $wtM.Groups[2].Value + '.' + $wtM.Groups[3].Value } } catch { } }; if ($wtHave -and $wtHave -eq $wtLatest) { Write-Host ('ADB ' + $wtHave + ' ya es la última.') } else { & { $ErrorActionPreference = 'Stop'; __ADB__ } } } catch { $wtFailed += ('ADB: ' + $_.Exception.Message) } }; $wtComposer = @(@($env:WTERMINAL_PROGRAMS | Where-Object { $_ } | ForEach-Object { Join-Path $_ 'Composer' }) + (Join-Path $env:LOCALAPPDATA 'Programs\Composer')) | Where-Object { Test-Path -LiteralPath (Join-Path $_ 'composer.bat') } | Select-Object -First 1; if ($wtComposer) { $wtFound++; Write-Host '== Composer (getcomposer.org)' -ForegroundColor Cyan; & (Join-Path $wtComposer 'composer.bat') self-update; if ($LASTEXITCODE -ne 0) { $wtFailed += ('Composer: composer self-update terminó con el código ' + $LASTEXITCODE) } }; $wtRacketDir = @((Join-Path $wtBase 'Racket.Racket'), (Join-Path $env:LOCALAPPDATA 'Programs\Racket')) | Where-Object { Test-Path -LiteralPath (Join-Path $_ 'Racket.exe') } | Select-Object -First 1; $wtRacketWinget = (Get-Command winget -ErrorAction SilentlyContinue) -and ((winget list --id Racket.Racket -e --source winget --accept-source-agreements --disable-interactivity | Out-String) -match 'Racket\.Racket'); if ($wtRacketDir -and -not $wtRacketWinget) { $wtFound++; Write-Host '== Racket (download.racket-lang.org)' -ForegroundColor Cyan; try { $wtLatest = [regex]::Match((Invoke-WebRequest 'https://download.racket-lang.org/version.txt' -UseBasicParsing).Content, '\(stable .([0-9.]+).\)').Groups[1].Value; $wtHave = [regex]::Match((& (Join-Path $wtRacketDir 'Racket.exe') --version | Out-String), 'v([0-9][0-9.]*)').Groups[1].Value; if ($wtHave -and $wtHave -eq $wtLatest) { Write-Host ('Racket ' + $wtHave + ' ya es la última.') } else { __RACKET__ } } catch { $wtFailed += ('Racket: ' + $_.Exception.Message) } }; if ($wtFound -eq 0) { Write-Host 'No hay nada que WTerminal haya descargado de GitHub o de webs oficiales (Kotlin, ADB, Composer, Racket).'; $global:wtNone = $true; $global:LASTEXITCODE = 0 } elseif ($wtFailed.Count -gt 0) { Write-Host ''; Write-Host 'No se pudo actualizar:' -ForegroundColor Yellow; $wtFailed | ForEach-Object { Write-Host ('  ' + $_) -ForegroundColor Yellow }; $global:LASTEXITCODE = 1 } else { Write-Host ''; Write-Host 'Lo descargado de GitHub y webs oficiales está al día.' -ForegroundColor Green; $global:LASTEXITCODE = 0 }"#;

pub(super) static OFFICIAL_UPGRADE_ALL: Lazy<String> = Lazy::new(|| {
    OFFICIAL_UPGRADE_TEMPLATE
        .replace("__KOTLIN__", &KOTLIN_INSTALL_PS)
        .replace("__ADB__", &ADB_INSTALL_PS)
        .replace("__RACKET__", RACKET_OFFICIAL_INSTALL)
});

/// ¿Hay algo de lo anterior? Para no enseñar la acción sin nada que hacer.
pub(super) const OFFICIAL_PRESENT: &str = r#"powershell:$wtBase = if ($env:WTERMINAL_PROGRAMS) { $env:WTERMINAL_PROGRAMS } else { Join-Path $env:LOCALAPPDATA 'Programs' }; $wtPaths = @((Join-Path $wtBase 'kotlin\kotlinc\bin\kotlinc.bat'), (Join-Path $env:LOCALAPPDATA 'Android\platform-tools\adb.exe'), (Join-Path $env:LOCALAPPDATA 'Programs\Composer\composer.bat'), (Join-Path $wtBase 'Composer\composer.bat'), (Join-Path $env:LOCALAPPDATA 'Programs\Racket\Racket.exe')); if ($wtPaths | Where-Object { Test-Path -LiteralPath $_ }) { exit 0 } else { exit 1 }"#;

/// Los gestores de los lenguajes que saben actualizar todo lo suyo de una vez.
/// Cada paso mira antes si su gestor está (y si tiene algo: .NET sin
/// herramientas globales, Composer sin paquetes globales). pip no está: va
/// aparte (`pip_upgrade_base64`), con red para no romper dependencias.
const LANG_UPGRADE_TEMPLATE: &str = r#"<# rustup update · npm update --global · pipx upgrade-all · dotnet tool update --global --all · composer global update · cargo install-update -a · ghcup upgrade · pacman (MSYS2) #> $wtFailed = @(); $wtRan = 0; $wtComposerHome = if ($env:COMPOSER_HOME) { $env:COMPOSER_HOME } else { Join-Path $env:APPDATA 'Composer' }; $wtSteps = @(@{ Id = 'rustup'; Name = 'Rust (rustup update)'; Test = { Get-Command rustup -ErrorAction SilentlyContinue }; Run = { rustup update } }, @{ Id = 'npm'; Name = 'npm: paquetes globales (npm update --global)'; Test = { Get-Command npm -ErrorAction SilentlyContinue }; Run = { npm update --global } }, @{ Id = 'pipx'; Name = 'pipx (pipx upgrade-all)'; Test = { Get-Command pipx -ErrorAction SilentlyContinue }; Run = { pipx upgrade-all } }, @{ Id = 'dotnet'; Name = '.NET: herramientas globales (dotnet tool update --global --all)'; Test = { (Get-Command dotnet -ErrorAction SilentlyContinue) -and @(dotnet tool list --global 2>$null | Select-Object -Skip 2 | Where-Object { "$_".Trim() }).Count -gt 0 }; Run = { dotnet tool update --global --all } }, @{ Id = 'composer'; Name = 'Composer: paquetes globales (composer global update)'; Test = { (Get-Command composer -ErrorAction SilentlyContinue) -and (Test-Path -LiteralPath (Join-Path $wtComposerHome 'composer.json')) }; Run = { composer global update } }, @{ Id = 'cargo'; Name = 'Cargo: lo instalado con cargo install (cargo install-update -a)'; Test = { Get-Command cargo-install-update -ErrorAction SilentlyContinue }; Run = { cargo install-update -a } }, @{ Id = 'ghcup'; Name = 'GHCup (ghcup upgrade)'; Test = { Get-Command ghcup -ErrorAction SilentlyContinue }; Run = { ghcup upgrade } }, @{ Id = 'msys2'; Name = 'MSYS2 UCRT64 (pacman)'; Test = { __MSYS2_ROOTS__ [bool]($roots | Where-Object { Test-Path (Join-Path $_ 'ucrt64\bin\gcc.exe') }) }; Run = { __MSYS2_UPDATE__ } }); foreach ($wtStep in $wtSteps) { if ($wtSkip -contains $wtStep.Id) { Write-Host ($wtStep.Name + ': quitado de «Actualizar todo» en Ajustes, se salta.'); continue }; if (-not (& $wtStep.Test)) { continue }; $wtRan++; Write-Host ''; Write-Host ('== ' + $wtStep.Name) -ForegroundColor Cyan; $global:LASTEXITCODE = 0; try { & $wtStep.Run } catch { Write-Host $_.Exception.Message -ForegroundColor Red; $global:LASTEXITCODE = 1 }; if ($LASTEXITCODE -ne 0) { $wtFailed += $wtStep.Name } }; if ($wtRan -eq 0) { Write-Host 'No hay gestores de lenguajes con actualización conjunta (rustup, npm, pipx, .NET, Composer, cargo-install-update, GHCup, MSYS2).'; $global:wtNone = $true; $global:LASTEXITCODE = 0 } elseif ($wtFailed.Count -gt 0) { Write-Host ''; Write-Host ('No terminaron bien: ' + ($wtFailed -join '; ')) -ForegroundColor Yellow; $global:LASTEXITCODE = 1 } else { Write-Host ''; Write-Host 'Las herramientas de los lenguajes están al día.' -ForegroundColor Green; $global:LASTEXITCODE = 0 }"#;

pub(super) static LANG_UPGRADE_ALL: Lazy<String> = Lazy::new(|| {
    LANG_UPGRADE_TEMPLATE
        .replace("__MSYS2_ROOTS__", MSYS2_ROOTS)
        .replace("__MSYS2_UPDATE__", &msys2_toolchain_update_command())
});

/// Ids de los gestores del sistema en Linux (`package_updates`): los que
/// quita de «Actualizar todo» la casilla del gestor de la distro.
const SYSTEM_SOURCE_IDS: &[&str] = &["apt", "dnf", "yum", "xbps", "pacman", "zypper", "apk"];

/// Lo que el usuario ha quitado de «Actualizar todo»
/// (`packageUpdateAllSkip`), solo con ids que se pueden escribir en una orden.
pub(super) fn skipped_sources() -> Vec<String> {
    crate::updater::package_updates::muted_ids(
        &crate::preferences::current().package_update_all_skip,
    )
    .into_iter()
    .filter(|id| {
        !id.is_empty()
            && id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    })
    .collect()
}

/// `WINGET_UPGRADE_ALL` con lo elegido en Ajustes (`updateReinstall`): si
/// puede reinstalar lo que WinGet no sabe actualizar de otra forma. El
/// comentario del principio sigue siendo lo primero: es la cabecera.
pub(super) fn winget_upgrade_all(reinstall: bool) -> String {
    let value = if reinstall { "$true" } else { "$false" };
    WINGET_UPGRADE_ALL.replacen("#> ", &format!("#> $wtReinstall = {value}; "), 1)
}

fn windows_everything(skip: &[String], reinstall: bool) -> String {
    let list = skip
        .iter()
        .map(|id| format!("'{id}'"))
        .collect::<Vec<_>>()
        .join(", ");
    let value = if reinstall { "$true" } else { "$false" };
    UPGRADE_EVERYTHING.replacen(
        "__SKIP__",
        &format!("$wtSkip = @({list}); $wtReinstall = {value}; "),
        1,
    )
}

/// pip (23-12, Romen: «se ofrece actualizar todos los paquetes winget, todos
/// los de Chocolatey, pero no todos los de pip, pese a que los detecta»; y la
/// regla de ESTANDARIZAR: todos los orígenes ofrecen lo mismo). pip no tiene
/// «actualizar todo» y actualizarlos a ciegas rompe dependencias, así que va
/// con red: pip primero; luego cada paquete por separado, `pip check` antes
/// y después, y si aparece algo roto que no estaba, vuelve a su versión y
/// queda «retenido». Con un Python que gestiona el sistema (PEP 668,
/// EXTERNALLY-MANAGED, fuera de un venv) no toca nada y lo dice. Es Python
/// para que Windows, Linux y macOS hagan exactamente lo mismo; va en base64
/// para que no le afecten las comillas de PowerShell ni de `sh -c '…'`.
pub(super) const PIP_UPGRADE_PY: &str = r#"import json, os, subprocess, sys, sysconfig
pip = [sys.executable, "-m", "pip", "--disable-pip-version-check"]
marker = os.path.join(sysconfig.get_path("stdlib"), "EXTERNALLY-MANAGED")
if sys.prefix == sys.base_prefix and os.path.exists(marker):
    print("pip: este Python lo gestiona el sistema (externally-managed): sus paquetes se actualizan con el gestor de paquetes del sistema.")
    sys.exit(0)
def check():
    r = subprocess.run(pip + ["check"], capture_output=True, text=True)
    return {l.strip() for l in (r.stdout + r.stderr).splitlines() if l.strip() and "No broken requirements" not in l}
r = subprocess.run(pip + ["list", "--outdated", "--format=json"], capture_output=True, text=True)
try:
    pending = json.loads(r.stdout or "[]")
except ValueError:
    print(r.stdout + r.stderr)
    sys.exit(1)
if not pending:
    print("pip: todo al dia.")
    sys.exit(0)
done, kept, failed = [], [], []
for p in sorted(pending, key=lambda p: (p["name"].lower() != "pip", p["name"].lower())):
    name, old, new = p["name"], p["version"], p.get("latest_version", "?")
    print("\n== %s %s -> %s" % (name, old, new), flush=True)
    before = check()
    if subprocess.run(pip + ["install", "--upgrade", name]).returncode != 0:
        failed.append(name)
        continue
    broken = check() - before
    if broken and name.lower() != "pip":
        print("  Romperia: " + "; ".join(sorted(broken)), flush=True)
        print("  Vuelve a %s." % old, flush=True)
        subprocess.run(pip + ["install", "%s==%s" % (name, old)])
        kept.append("%s (se queda en %s)" % (name, old))
    else:
        done.append(name)
print("\n== Resumen de pip")
print("Actualizados: " + (", ".join(done) or "ninguno"))
if kept:
    print("Retenidos para no romper dependencias: " + ", ".join(kept))
if failed:
    print("No se pudieron actualizar: " + ", ".join(failed))
sys.exit(1 if failed else 0)
"#;

fn pip_upgrade_base64() -> String {
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD.encode(PIP_UPGRADE_PY)
}

/// En Windows: el primer `python` del PATH que responde. Sin Python, Windows
/// pone un `python.exe` que solo abre la Microsoft Store, y la acción lo tomaba
/// por bueno y acababa en error (como `path_env::is_tool_installed`).
pub(super) static PIP_UPGRADE_WINDOWS: Lazy<String> = Lazy::new(|| {
    format!(
        r#"<# python -m pip: pip primero y luego cada paquete, con pip check y vuelta atrás si rompe algo #> $wtPy = Get-Command python -All -CommandType Application -ErrorAction SilentlyContinue | Where-Object {{ (& $_.Source --version 2>&1 | Out-String) -match 'Python 3\.' }} | Select-Object -First 1 -ExpandProperty Source; if (-not $wtPy) {{ Write-Host 'Python no está: no hay nada que actualizar con pip.'; $global:wtNone = $true; $global:LASTEXITCODE = 0 }} else {{ & $wtPy -c "import base64;exec(base64.b64decode('{}'))" }}"#,
        pip_upgrade_base64()
    )
});

/// En Linux y macOS, dentro de `sh -c '…'`: sin comillas simples.
pub(super) static PIP_UPGRADE_POSIX: Lazy<String> = Lazy::new(|| {
    format!(
        "pipup() {{ if command -v python3 >/dev/null 2>&1; then python3 -c \"import base64;exec(base64.b64decode(\\\"{}\\\"))\"; else echo \"Python no esta: no hay nada que actualizar con pip.\"; fi; }}",
        pip_upgrade_base64()
    )
});

/// Todos los orígenes, uno detrás de otro, con un resumen al final. Chocolatey
/// necesita administrador: si WTerminal no lo es, solo esa parte se eleva (con
/// gsudo, el sudo de Windows en línea o una ventana de administrador cuya
/// salida se copia aquí), como el reintento de `WINGET_UPGRADE_ALL`; el resto
/// sigue siendo del usuario.
const EVERYTHING_TEMPLATE: &str = r#"<# WinGet · Microsoft Store · Chocolatey · Scoop · GitHub y webs oficiales · herramientas de los lenguajes (los repositorios clonados van aparte) #> __SKIP__$wtSummary = [ordered]@{}; $global:wtLeft = @(); $global:wtNone = $false; $wtWinget = [bool](Get-Command winget -ErrorAction SilentlyContinue); Write-Host '=== WinGet ===' -ForegroundColor Cyan; if ($wtSkip -contains 'winget') { Write-Host 'Quitado de «Actualizar todo» en Ajustes: se salta.'; $wtSummary['WinGet'] = 'skip' } elseif ($wtWinget) { & { __WINGET__ }; $wtSummary['WinGet'] = $LASTEXITCODE } else { Write-Host 'WinGet no está: se salta.'; $wtSummary['WinGet'] = $null }; Write-Host ''; Write-Host '=== Microsoft Store ===' -ForegroundColor Cyan; if ($wtSkip -contains 'msstore') { Write-Host 'Quitado de «Actualizar todo» en Ajustes: se salta.'; $wtSummary['Microsoft Store'] = 'skip' } elseif ($wtWinget) { & { __MSSTORE__ }; $wtSummary['Microsoft Store'] = $LASTEXITCODE } else { Write-Host 'WinGet no está: se salta.'; $wtSummary['Microsoft Store'] = $null }; Write-Host ''; Write-Host '=== Chocolatey ===' -ForegroundColor Cyan; if ($wtSkip -contains 'choco') { Write-Host 'Quitado de «Actualizar todo» en Ajustes: se salta.'; $wtSummary['Chocolatey'] = 'skip' } elseif (Get-Command choco.exe -ErrorAction SilentlyContinue) { $wtChocoInner = __CHOCO_QUOTED__; $wtIsAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator); if ($wtIsAdmin) { & ([scriptblock]::Create($wtChocoInner)) } else { Write-Host 'Chocolatey actualiza como administrador: solo esta parte se eleva (Windows puede pedir confirmación).' -ForegroundColor Yellow; $wtGsudo = Get-Command gsudo -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty Source; $wtSudo = Join-Path $env:SystemRoot 'System32\sudo.exe'; $wtSudoInline = (Test-Path -LiteralPath $wtSudo) -and ((Get-ItemProperty -LiteralPath 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Sudo' -Name Enabled -ErrorAction SilentlyContinue).Enabled -eq 3); if ($wtGsudo -or $wtSudoInline) { $wtEnc = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($wtChocoInner + '; exit $LASTEXITCODE')); $wtVia = if ($wtGsudo) { $wtGsudo } else { $wtSudo }; & $wtVia powershell -NoProfile -ExecutionPolicy Bypass -EncodedCommand $wtEnc } else { $wtLog = Join-Path $env:TEMP ('wterminal-choco-' + [guid]::NewGuid().ToString() + '.log'); $wtEnc = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes('& { ' + $wtChocoInner + ' } *>&1 | ForEach-Object { $_; Add-Content -LiteralPath ''' + $wtLog.Replace("'", "''") + ''' -Value $_ }; exit $LASTEXITCODE')); try { $global:LASTEXITCODE = (Start-Process -FilePath powershell.exe -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-EncodedCommand', $wtEnc -Verb RunAs -Wait -PassThru).ExitCode } catch { Write-Host 'No se concedieron los permisos de administrador.' -ForegroundColor Red; $global:LASTEXITCODE = 1 }; if (Test-Path -LiteralPath $wtLog) { Get-Content -LiteralPath $wtLog | ForEach-Object { Write-Host $_ }; Remove-Item -LiteralPath $wtLog -ErrorAction SilentlyContinue } } }; $wtSummary['Chocolatey'] = $LASTEXITCODE } else { Write-Host 'Chocolatey no está: se salta.'; $wtSummary['Chocolatey'] = $null }; Write-Host ''; Write-Host '=== Scoop ===' -ForegroundColor Cyan; if ($wtSkip -contains 'scoop') { Write-Host 'Quitado de «Actualizar todo» en Ajustes: se salta.'; $wtSummary['Scoop'] = 'skip' } elseif (Get-Command scoop -ErrorAction SilentlyContinue) { & { __SCOOP__ }; $wtSummary['Scoop'] = $LASTEXITCODE } else { Write-Host 'Scoop no está: se salta.'; $wtSummary['Scoop'] = $null }; Write-Host ''; Write-Host '=== GitHub y webs oficiales ===' -ForegroundColor Cyan; if ($wtSkip -contains 'official') { Write-Host 'Quitado de «Actualizar todo» en Ajustes: se salta.'; $wtSummary['GitHub y webs oficiales'] = 'skip' } else { & { __OFFICIAL__ }; $wtSummary['GitHub y webs oficiales'] = if ($global:wtNone) { $null } else { $LASTEXITCODE } }; Write-Host ''; Write-Host '=== Herramientas de los lenguajes ===' -ForegroundColor Cyan; $global:wtNone = $false; & { __LANG__ }; $wtSummary['Herramientas de los lenguajes'] = if ($global:wtNone) { $null } else { $LASTEXITCODE }; Write-Host ''; Write-Host '=== pip ===' -ForegroundColor Cyan; if ($wtSkip -contains 'pip') { Write-Host 'Quitado de «Actualizar todo» en Ajustes: se salta.'; $wtSummary['pip'] = 'skip' } else { $global:wtNone = $false; & { __PIP__ }; $wtSummary['pip'] = if ($global:wtNone) { $null } else { $LASTEXITCODE } }; Write-Host ''; Write-Host '=== Resumen ===' -ForegroundColor Cyan; $wtAny = $false; foreach ($wtKey in $wtSummary.Keys) { $wtCode = $wtSummary[$wtKey]; if ($null -eq $wtCode) { Write-Host ('  ' + $wtKey + ': nada en este equipo, se saltó') } elseif ('skip' -eq $wtCode) { Write-Host ('  ' + $wtKey + ': quitado en Ajustes, se saltó') } elseif ($wtCode -eq 0 -and $wtKey -eq 'WinGet' -and $global:wtLeft) { Write-Host ('  WinGet: al día, menos ' + ($global:wtLeft -join ', ')) -ForegroundColor Yellow } elseif ($wtCode -eq 0) { Write-Host ('  ' + $wtKey + ': al día') -ForegroundColor Green } else { $wtAny = $true; Write-Host ('  ' + $wtKey + ': no terminó bien; su parte de arriba dice qué quedó y por qué') -ForegroundColor Yellow } }; Write-Host '  Los repositorios clonados se actualizan aparte, con «Actualizar repositorios clonados (git pull)».'; $global:LASTEXITCODE = if ($wtAny) { 1 } else { 0 }"#;

pub(super) static UPGRADE_EVERYTHING: Lazy<String> = Lazy::new(|| {
    EVERYTHING_TEMPLATE
        .replace("__WINGET__", WINGET_UPGRADE_ALL)
        .replace("__MSSTORE__", MSSTORE_UPGRADE_ALL)
        .replace("__CHOCO_QUOTED__", &super::ps_single(CHOCO_UPGRADE_ALL))
        .replace("__SCOOP__", SCOOP_UPDATE_ALL)
        .replace("__OFFICIAL__", &OFFICIAL_UPGRADE_ALL)
        .replace("__LANG__", &LANG_UPGRADE_ALL)
        .replace("__PIP__", &PIP_UPGRADE_WINDOWS)
});

const SEPARATE_GIT: &str =
    "Los repositorios clonados (git pull) van aparte: actualizan tu código, no programas.";

fn update_action(id: &str, label: &str, command: impl Into<String>, hint: &str) -> InstallAction {
    InstallAction::new(id, label, command)
        .short(label)
        .group(UPDATES_GROUP)
        .verb("Actualizar")
        .hint(hint)
}

/// Las de Windows; «Actualizar todo con winget» ya está en el catálogo.
pub(super) fn windows_update_actions(skip: &[String], reinstall: bool) -> Vec<InstallAction> {
    vec![
        update_action(
            super::UPGRADE_EVERYTHING_ID,
            "Actualizar todo (todos los orígenes)",
            windows_everything(skip, reinstall),
            &format!("WinGet, Microsoft Store, Chocolatey, Scoop, lo descargado de webs oficiales y las herramientas de los lenguajes, uno detrás de otro. Qué se incluye se elige en Ajustes › Aplicación. {SEPARATE_GIT}"),
        )
        .powershell(),
        update_action(
            "msstore-upgrade",
            "Actualizar las apps de Microsoft Store",
            MSSTORE_UPGRADE_ALL,
            "Las apps de la Microsoft Store que WinGet reconoce. La Store también las actualiza sola si lo tienes activado.",
        )
        .powershell()
        .requires(Some("winget")),
        update_action(
            "choco-upgrade-all",
            "Actualizar todo con Chocolatey",
            CHOCO_UPGRADE_ALL,
            "Todos los paquetes de Chocolatey (choco upgrade all). Necesita administrador, como el resto de acciones de Chocolatey.",
        )
        .powershell()
        .needs_admin()
        .requires(Some("choco")),
        update_action(
            "scoop-update-all",
            "Actualizar todo con Scoop",
            SCOOP_UPDATE_ALL,
            "Los buckets y todas las apps de Scoop (scoop update y scoop update *). No necesita administrador.",
        )
        .powershell()
        .requires(Some("scoop")),
        update_action(
            "official-upgrade",
            "Actualizar lo descargado de GitHub y webs oficiales",
            OFFICIAL_UPGRADE_ALL.as_str(),
            "Kotlin (releases de JetBrains en GitHub), ADB (Google), Composer y Racket (sus webs), si los instaló WTerminal. Solo descarga lo que tenga versión nueva.",
        )
        .powershell()
        .requires(Some(OFFICIAL_PRESENT)),
        update_action(
            "pip-upgrade",
            "Actualizar todo con pip",
            PIP_UPGRADE_WINDOWS.as_str(),
            "pip primero y luego cada paquete de Python por separado: si después de actualizar uno pip check encuentra algo roto que antes no estaba, vuelve a su versión y lo dice (retenido). No necesita administrador.",
        )
        .powershell()
        .requires(Some("python")),
        // Cada origen actualiza solo lo suyo, como WinGet, Chocolatey, Scoop o
        // pip. El botón de «todos los lenguajes» repetía estos y se quitó
        // (27-12, Romen: «¿redundante, no?»); «Actualizar todo» los encadena.
        update_action(
            "npm-upgrade",
            "Actualizar los paquetes globales de npm",
            "npm update --global",
            "Solo los paquetes globales de npm (npm update --global). No necesita administrador.",
        )
        .powershell()
        .requires(Some("npm")),
        update_action(
            "rustup-upgrade",
            "Actualizar Rust (rustup)",
            "rustup update",
            "Las toolchains de Rust y rustup (rustup update).",
        )
        .powershell()
        .requires(Some("rustup")),
        update_action(
            "cargo-upgrade",
            "Actualizar lo instalado con cargo install",
            "cargo install-update -a",
            "Los programas instalados con cargo install, con cargo-install-update (cargo install-update -a).",
        )
        .powershell()
        .requires(Some("cargo-install-update")),
        update_action(
            "pipx-upgrade",
            "Actualizar las aplicaciones de pipx",
            "pipx upgrade-all",
            "Cada aplicación de Python instalada con pipx, en su propio entorno (pipx upgrade-all).",
        )
        .powershell()
        .requires(Some("pipx")),
        update_action(
            "dotnet-upgrade",
            "Actualizar las herramientas globales de .NET",
            "dotnet tool update --global --all",
            "Las herramientas instaladas con dotnet tool install --global. El SDK de .NET va con WinGet.",
        )
        .powershell()
        .requires(Some("dotnet")),
        update_action(
            "composer-upgrade",
            "Actualizar los paquetes globales de Composer",
            "composer global update",
            "Los paquetes de PHP instalados con composer global require, dentro de las versiones que admite su composer.json.",
        )
        .powershell()
        .requires(Some("composer")),
        update_action(
            "ghcup-upgrade",
            "Actualizar GHCup",
            "ghcup upgrade",
            "Solo GHCup. Las versiones de GHC, Cabal y Stack se eligen con ghcup tui.",
        )
        .powershell()
        .requires(Some("ghcup")),
        update_action(
            "msys2-upgrade",
            "Actualizar MSYS2 (pacman)",
            msys2_toolchain_update_command(),
            "Todos los paquetes de MSYS2 (pacman -Syu) y la toolchain UCRT64 de GCC, Fortran y GDB.",
        )
        .powershell()
        .requires(Some(MSYS2_PRESENT.as_str())),
    ]
}

/// MSYS2 con la toolchain que pone WTerminal, como mira el aviso.
static MSYS2_PRESENT: Lazy<String> = Lazy::new(|| {
    format!("powershell:{MSYS2_ROOTS} if ($roots | Where-Object {{ Test-Path (Join-Path $_ 'ucrt64\\bin\\gcc.exe') }}) {{ exit 0 }} else {{ exit 1 }}")
});

/// Los pasos de los lenguajes en sh, como función (`langs`) que devuelve 1 si
/// alguno falla: la usan la acción propia y la conjunta. Sin comillas simples,
/// porque va dentro de `sh -c '…'` (la pestaña puede ser fish).
const POSIX_LANGS: &str = "sk() { case \"$skip\" in *\" $1 \"*) return 0;; esac; return 1; }; has() { if sk \"$2\"; then echo \"$2: quitado de Actualizar todo en Ajustes, se salta.\"; return 1; fi; command -v \"$1\" >/dev/null 2>&1; }; langs() { lfailed=; lran=0; lstep() { lname=$1; shift; lran=$((lran+1)); printf \"\\n== %s\\n\" \"$lname\"; \"$@\" || lfailed=\"$lfailed; $lname\"; }; npmup() { if [ -w \"$(npm prefix -g)/lib\" ]; then npm update --global; else sudo npm update --global; fi; }; has rustup rustup && lstep \"Rust (rustup update)\" rustup update; has npm npm && lstep \"npm: paquetes globales\" npmup; has pipx pipx && lstep \"pipx (pipx upgrade-all)\" pipx upgrade-all; has dotnet dotnet && [ -n \"$(dotnet tool list --global 2>/dev/null | tail -n +3)\" ] && lstep \".NET: herramientas globales\" dotnet tool update --global --all; has composer composer && [ -f \"${COMPOSER_HOME:-$HOME/.config/composer}/composer.json\" ] && lstep \"Composer: paquetes globales\" composer global update; has cargo-install-update cargo && lstep \"Cargo (cargo install-update -a)\" cargo install-update -a; has ghcup ghcup && lstep \"GHCup (ghcup upgrade)\" ghcup upgrade; if [ \"$lran\" -eq 0 ]; then echo \"No hay gestores de lenguajes con actualizacion conjunta (rustup, npm, pipx, .NET, Composer, cargo-install-update, GHCup).\"; elif [ -n \"$lfailed\" ]; then echo; echo \"No terminaron bien:$lfailed\"; return 1; else echo; echo \"Las herramientas de los lenguajes estan al dia.\"; fi; return 0; }";

/// Linux o macOS. `system` es la orden de actualizar del gestor del sistema
/// (`None` si no se conoce) y `aur_helper`, paru o yay en Arch.
pub(super) fn posix_update_actions(
    platform: &str,
    system: Option<&PkgCommands>,
    aur_helper: Option<&str>,
    skip: &[String],
) -> Vec<InstallAction> {
    let mac = platform == "macos";
    let mut actions = Vec::new();
    actions.push(
        update_action(
            "pip-upgrade",
            "Actualizar todo con pip",
            format!("sh -c '{}; pipup'", PIP_UPGRADE_POSIX.as_str()),
            "pip primero y luego cada paquete de Python por separado, con pip check y vuelta atrás si rompe algo. Con el Python del sistema (externally-managed) no toca nada: eso va con el gestor de paquetes.",
        )
        .requires(Some("python3")),
    );
    // 23-12 (ESTANDARIZAR): una acción por origen, como en Windows.
    actions.push(
        update_action(
            "npm-upgrade",
            "Actualizar los paquetes globales de npm",
            "sh -c 'if [ -w \"$(npm prefix -g)/lib\" ]; then npm update --global; else sudo npm update --global; fi'",
            "Solo los paquetes globales de npm; con sudo si su carpeta no es tuya.",
        )
        .requires(Some("npm")),
    );
    actions.push(
        update_action(
            "rustup-upgrade",
            "Actualizar Rust (rustup)",
            "rustup update",
            "Las toolchains de Rust y rustup (rustup update).",
        )
        .requires(Some("rustup")),
    );
    actions.push(
        update_action(
            "cargo-upgrade",
            "Actualizar lo instalado con cargo install",
            "cargo install-update -a",
            "Los programas instalados con cargo install, con cargo-install-update.",
        )
        .requires(Some("cargo-install-update")),
    );
    actions.push(
        update_action(
            "pipx-upgrade",
            "Actualizar las aplicaciones de pipx",
            "pipx upgrade-all",
            "Cada aplicación de Python instalada con pipx, en su propio entorno.",
        )
        .requires(Some("pipx")),
    );
    actions.push(
        update_action(
            "dotnet-upgrade",
            "Actualizar las herramientas globales de .NET",
            "dotnet tool update --global --all",
            "Las herramientas instaladas con dotnet tool install --global.",
        )
        .requires(Some("dotnet")),
    );
    actions.push(
        update_action(
            "composer-upgrade",
            "Actualizar los paquetes globales de Composer",
            "composer global update",
            "Los paquetes de PHP instalados con composer global require.",
        )
        .requires(Some("composer")),
    );
    actions.push(
        update_action(
            "ghcup-upgrade",
            "Actualizar GHCup",
            "ghcup upgrade",
            "Solo GHCup. Las versiones de GHC, Cabal y Stack se eligen con ghcup tui.",
        )
        .requires(Some("ghcup")),
    );
    if !mac {
        actions.push(
            update_action(
                "flatpak-update",
                "Actualizar las apps de Flatpak",
                "flatpak update -y",
                "Todas las apps y runtimes de Flatpak (las del sistema y las de tu usuario).",
            )
            .requires(Some("flatpak")),
        );
        actions.push(
            update_action(
                "snap-refresh",
                "Actualizar los snaps",
                "sudo snap refresh",
                "Todos los snaps. snapd también los actualiza solo, varias veces al día.",
            )
            .requires(Some("snap")),
        );
        if let Some(helper) = aur_helper {
            actions.push(
                update_action(
                    "aur-update",
                    "Actualizar los paquetes del AUR",
                    format!("{helper} -Sua --noconfirm"),
                    "Solo los paquetes del AUR, con paru o yay; los de los repositorios oficiales van con «Actualizar paquetes del sistema».",
                )
                .requires(Some(helper)),
            );
        }
    } else {
        actions.push(
            update_action(
                "mas-upgrade",
                "Actualizar las apps de la Mac App Store",
                "mas upgrade",
                "Las apps de la Mac App Store, con mas (brew install mas).",
            )
            .requires(Some("mas")),
        );
    }

    // La conjunta: cada parte, si su gestor está, y el resumen.
    let mut steps = String::from("failed=; part() { printf \"\\n=== %s ===\\n\" \"$1\"; }; ");
    let mut add = |name: &str, id: &str, guard: &str, command: &str| {
        steps.push_str(&format!(
            "part \"{name}\"; if sk {id}; then echo \"Quitado de Actualizar todo en Ajustes: se salta.\"; elif {guard}; then {{ {command}; }} || failed=\"$failed; {name}\"; else echo \"No esta en este equipo: se salta.\"; fi; "
        ));
    };
    if mac {
        add(
            "Homebrew",
            "brew",
            "command -v brew >/dev/null 2>&1",
            "brew update && brew upgrade",
        );
        add(
            "Mac App Store",
            "mas",
            "command -v mas >/dev/null 2>&1",
            "mas upgrade",
        );
    } else {
        if let Some(commands) = system {
            add("Paquetes del sistema", "system", "true", commands.update);
        }
        add(
            "AUR",
            "aur",
            "command -v paru >/dev/null 2>&1 || command -v yay >/dev/null 2>&1",
            "if command -v paru >/dev/null 2>&1; then paru -Sua --noconfirm; else yay -Sua --noconfirm; fi",
        );
        add(
            "Flatpak",
            "flatpak",
            "command -v flatpak >/dev/null 2>&1",
            "flatpak update -y",
        );
        add(
            "Snap",
            "snap",
            "command -v snap >/dev/null 2>&1",
            "sudo snap refresh",
        );
    }
    add("Herramientas de los lenguajes", "langs", "true", "langs");
    add("pip", "pip", "command -v python3 >/dev/null 2>&1", "pipup");
    let mut skipped = skip.join(" ");
    if skip
        .iter()
        .any(|id| SYSTEM_SOURCE_IDS.contains(&id.as_str()))
    {
        skipped.push_str(" system");
    }
    steps.push_str("echo; if [ -n \"$failed\" ]; then echo \"=== Resumen: no terminaron bien:$failed (su parte de arriba dice por que)\"; echo \"Los repositorios clonados se actualizan aparte (git pull).\"; exit 1; else echo \"=== Resumen: todo al dia.\"; echo \"Los repositorios clonados se actualizan aparte (git pull).\"; fi");
    actions.insert(
        0,
        update_action(
            super::UPGRADE_EVERYTHING_ID,
            "Actualizar todo (todos los orígenes)",
            format!("sh -c 'skip=\" {skipped} \"; {POSIX_LANGS}; {}; {steps}'", PIP_UPGRADE_POSIX.as_str()),
            &format!(
                "Encadena {} y las herramientas de los lenguajes; lo que no está en este equipo o quitas en Ajustes › Aplicación se salta. Al final dice qué quedó. {SEPARATE_GIT}",
                if mac {
                    "Homebrew, la Mac App Store"
                } else {
                    "los paquetes del sistema, AUR, Flatpak, Snap"
                }
            ),
        ),
    );
    actions
}

#[cfg(test)]
mod tests {
    use super::*;

    fn buscar<'a>(actions: &'a [InstallAction], id: &str) -> &'a InstallAction {
        actions
            .iter()
            .find(|action| action.id == id)
            .unwrap_or_else(|| panic!("falta {id}"))
    }

    #[test]
    fn windows_tiene_un_actualizar_por_origen_y_uno_conjunto_sin_git() {
        let actions = windows_update_actions(&[], true);
        let todo = buscar(&actions, "upgrade-everything");
        for parte in [
            "winget upgrade --all --include-unknown --source winget",
            "winget upgrade --all --source msstore",
            "choco upgrade all -y --no-progress",
            "scoop update *",
            "api.github.com/repos/JetBrains/kotlin/releases/latest",
            "platform-tools-latest-windows.zip",
            "self-update",
            "download.racket-lang.org",
            "rustup update",
            "pipx upgrade-all",
            "pacman -Syu",
            "=== pip ===",
            "import base64;exec(base64.b64decode(",
        ] {
            assert!(todo.command.contains(parte), "falta {parte}");
        }
        let pip = buscar(&actions, "pip-upgrade");
        assert_eq!(pip.requires_cmd.as_deref(), Some("python"));
        assert!(!pip.admin);
        // 23-12: cada origen del aviso, su acción (no la de todos los lenguajes).
        for (id, cmd, requires) in [
            ("npm-upgrade", "npm update --global", "npm"),
            ("rustup-upgrade", "rustup update", "rustup"),
            (
                "cargo-upgrade",
                "cargo install-update -a",
                "cargo-install-update",
            ),
            ("pipx-upgrade", "pipx upgrade-all", "pipx"),
            (
                "dotnet-upgrade",
                "dotnet tool update --global --all",
                "dotnet",
            ),
            ("composer-upgrade", "composer global update", "composer"),
            ("ghcup-upgrade", "ghcup upgrade", "ghcup"),
        ] {
            let action = buscar(&actions, id);
            assert_eq!(action.command, cmd);
            assert_eq!(action.requires_cmd.as_deref(), Some(requires));
            assert!(!action.admin);
        }
        assert!(!todo.command.contains("pull --ff-only"), "git va aparte");
        // Solo Chocolatey se eleva: la conjunta no pide administrador entera.
        assert!(!todo.admin);
        assert!(buscar(&actions, "choco-upgrade-all").admin);
        assert_eq!(
            buscar(&actions, "choco-upgrade-all")
                .requires_cmd
                .as_deref(),
            Some("choco")
        );
        for action in &actions {
            assert_eq!(action.group, UPDATES_GROUP, "{}", action.id);
            assert_eq!(action.shell.as_deref(), Some("powershell"), "{}", action.id);
            // `__TEE__` es de WINGET_UPGRADE_ALL, que lo sustituye al correr.
            for marcador in [
                "__WINGET__",
                "__MSSTORE__",
                "__CHOCO_QUOTED__",
                "__SCOOP__",
                "__OFFICIAL__",
                "__LANG__",
                "__KOTLIN__",
                "__ADB__",
                "__RACKET__",
                "__MSYS2_ROOTS__",
                "__MSYS2_UPDATE__",
                "__SKIP__",
            ] {
                assert!(
                    !action.command.contains(marcador),
                    "{}: {marcador} sin sustituir",
                    action.id
                );
            }
        }
    }

    #[test]
    fn actualizar_todo_salta_lo_quitado_en_ajustes() {
        let skip = vec!["choco".to_string(), "pip".to_string()];
        let windows = windows_update_actions(&skip, true);
        let todo = &buscar(&windows, "upgrade-everything").command;
        assert!(todo.contains("$wtSkip = @('choco', 'pip'); "));
        for id in ["winget", "msstore", "choco", "scoop", "official", "pip"] {
            assert!(todo.contains(&format!("$wtSkip -contains '{id}'")), "{id}");
        }
        for id in [
            "rustup", "npm", "pipx", "dotnet", "composer", "cargo", "ghcup", "msys2",
        ] {
            assert!(todo.contains(&format!("Id = '{id}'")), "{id}");
        }
        let commands = super::super::linux_pkg_commands("apt");
        let linux = posix_update_actions("linux", commands, None, &["apt".into(), "npm".into()]);
        assert!(buscar(&linux, "upgrade-everything")
            .command
            .starts_with("sh -c 'skip=\" apt npm system \"; "));
        // 27-12: ningún botón repite lo que ya hacen los de cada lenguaje.
        for actions in [&windows, &linux] {
            assert!(!actions.iter().any(|action| action.id == "lang-upgrade"));
        }
    }

    /// La acción entera, con órdenes de mentira en el PATH: en un equipo sin
    /// casi nada, lo que falta se salta y lo que WinGet deja atrás se dice.
    #[cfg(windows)]
    #[test]
    fn actualizar_todo_en_un_equipo_casi_vacio_dice_la_verdad() {
        let root = std::env::temp_dir().join(format!("wterminal-todo-{}", std::process::id()));
        let store = root.join("Microsoft").join("WindowsApps");
        std::fs::create_dir_all(&store).unwrap();
        let windows = std::env::var("SystemRoot").unwrap();
        let table = "OP Auto Clicker OPAutoClicker.OPAutoClicker V4.0 4.1\r\necho QuickLook QL-Win.QuickLook 4.5.0.0 4.6.0";
        std::fs::write(
            store.join("winget.cmd"),
            format!("@echo off\r\nif not \"%1\"==\"upgrade\" exit /b 0\r\necho %* | findstr msstore >nul && exit /b 0\r\nif \"%3\"==\"QL-Win.QuickLook\" exit /b -1978335189\r\nif \"%2\"==\"--id\" exit /b -1978335090\r\necho Nombre Id Version Disponible\r\necho ------------------------------\r\necho {table}\r\necho 2 actualizaciones disponibles.\r\n"),
        )
        .unwrap();
        // MSYS2 se busca en rutas fijas: fuera, que esta prueba no actualice nada.
        let script = root.join("todo.ps1");
        let command = windows_everything(&["msys2".to_string()], true);
        std::fs::write(
            &script,
            format!("\u{feff}[Console]::OutputEncoding = [Text.Encoding]::UTF8; {command}; exit $LASTEXITCODE"),
        )
        .unwrap();
        let run = |python: &str| {
            std::fs::write(store.join("python.cmd"), python).unwrap();
            let output = std::process::Command::new("powershell.exe")
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-File",
                ])
                .arg(&script)
                .env(
                    "Path",
                    format!(
                        "{};{windows}\\System32;{windows}\\System32\\WindowsPowerShell\\v1.0",
                        store.display()
                    ),
                )
                .env("LOCALAPPDATA", &root)
                .env("APPDATA", &root)
                .env_remove("WTERMINAL_PROGRAMS")
                .output()
                .unwrap();
            (
                output.status.code(),
                String::from_utf8_lossy(&output.stdout).into_owned(),
            )
        };
        let store_link = "@echo no se encontro Python; ejecutar sin argumentos para instalar desde el Microsoft Store 1>&2\r\n@exit /b 9009\r\n";
        let without = run(store_link);
        let with = run("@if \"%1\"==\"--version\" echo Python 3.12.1\r\n@exit /b 0\r\n");
        std::fs::remove_dir_all(&root).unwrap();
        let (code, text) = without;
        assert_eq!(code, Some(0), "{text}");
        for line in [
            "WinGet: al día, menos QL-Win.QuickLook",
            "OPAutoClicker.OPAutoClicker: de V4.0 a 4.1 (reinstalado)",
            "no sirve para este equipo",
            "Microsoft Store: al día",
            "Chocolatey: nada en este equipo, se saltó",
            "GitHub y webs oficiales: nada en este equipo, se saltó",
            "Herramientas de los lenguajes: nada en este equipo, se saltó",
            "pip: nada en este equipo, se saltó",
        ] {
            assert!(text.contains(line), "falta «{line}» en:\n{text}");
        }
        assert!(!text.contains("no se encontro Python"), "{text}");
        assert_eq!(with.0, Some(0), "{}", with.1);
        assert!(with.1.contains("pip: al día"), "{}", with.1);
    }

    #[test]
    fn las_partes_de_windows_son_powershell_valido() {
        // Sin PowerShell (Linux/macOS de CI) no se comprueba nada.
        let Ok(output) = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", "exit 0"])
            .output()
        else {
            return;
        };
        if !output.status.success() {
            return;
        }
        for action in windows_update_actions(&["choco".into(), "pip".into()], true) {
            let script = "$errors = $null; [void][System.Management.Automation.Language.Parser]::ParseInput([Console]::In.ReadToEnd(), [ref]$null, [ref]$errors); if ($errors) { $errors | ForEach-Object { $_.Message }; exit 1 }";
            let mut child = std::process::Command::new("powershell.exe")
                .args(["-NoProfile", "-NonInteractive", "-Command", script])
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .spawn()
                .unwrap();
            use std::io::Write as _;
            child
                .stdin
                .take()
                .unwrap()
                .write_all(action.command.as_bytes())
                .unwrap();
            let result = child.wait_with_output().unwrap();
            assert!(
                result.status.success(),
                "{}: {}",
                action.id,
                String::from_utf8_lossy(&result.stdout)
            );
        }
    }

    #[test]
    fn las_partes_posix_van_en_sh_sin_comillas_simples_dentro() {
        for platform in ["linux", "macos"] {
            let commands = super::super::linux_pkg_commands("apt");
            let actions = posix_update_actions(platform, commands, Some("paru"), &[]);
            for action in &actions {
                assert_eq!(action.group, UPDATES_GROUP, "{}", action.id);
                if let Some(body) = action
                    .command
                    .strip_prefix("sh -c '")
                    .and_then(|rest| rest.strip_suffix('\''))
                {
                    assert!(!body.contains('\''), "{}: comilla simple dentro", action.id);
                }
            }
            let todo = buscar(&actions, "upgrade-everything");
            assert!(todo.command.contains("langs"));
            if platform == "linux" {
                assert!(todo
                    .command
                    .contains("sudo apt update && sudo apt upgrade -y"));
                assert!(todo.command.contains("flatpak update -y"));
                assert!(buscar(&actions, "aur-update")
                    .command
                    .starts_with("paru -Sua"));
            } else {
                assert!(todo.command.contains("brew update && brew upgrade"));
                assert!(todo.command.contains("mas upgrade"));
            }
        }
    }

    #[test]
    fn las_partes_posix_son_sh_valido() {
        let Ok(probe) = std::process::Command::new("sh")
            .arg("-c")
            .arg("exit 0")
            .output()
        else {
            return;
        };
        if !probe.status.success() {
            return;
        }
        for platform in ["linux", "macos"] {
            let commands = super::super::linux_pkg_commands("apt");
            for action in posix_update_actions(
                platform,
                commands,
                Some("paru"),
                &["apt".into(), "npm".into()],
            ) {
                let Some(body) = action
                    .command
                    .strip_prefix("sh -c '")
                    .and_then(|rest| rest.strip_suffix('\''))
                else {
                    continue;
                };
                let output = std::process::Command::new("sh")
                    .args(["-n", "-c", body])
                    .output()
                    .unwrap();
                assert!(
                    output.status.success(),
                    "{platform}/{}: {}",
                    action.id,
                    String::from_utf8_lossy(&output.stderr)
                );
            }
        }
    }
}
