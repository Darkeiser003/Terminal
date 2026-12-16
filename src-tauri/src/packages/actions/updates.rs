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
//!   acciones), lo que WTerminal descargó de GitHub y de webs oficiales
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

/// Lo que WTerminal instaló desde GitHub o desde la web de su proyecto, cada
/// uno donde lo deja su acción de instalar. Se compara la versión instalada
/// con la publicada y solo se descarga si cambió (ADB, si Google no dice cuál
/// es la última, se descarga igual: pesa poco). Racket instalado con WinGet
/// lo actualiza WinGet, no esto.
const OFFICIAL_UPGRADE_TEMPLATE: &str = r#"<# Kotlin (GitHub), ADB (Google), Composer y Racket (sus webs): lo que descargó WTerminal #> $wtBase = if ($env:WTERMINAL_PROGRAMS) { $env:WTERMINAL_PROGRAMS } else { Join-Path $env:LOCALAPPDATA 'Programs' }; $wtFound = 0; $wtFailed = @(); [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor 3072; $wtKotlin = Join-Path $wtBase 'kotlin\kotlinc\bin\kotlinc.bat'; if (Test-Path -LiteralPath $wtKotlin) { $wtFound++; Write-Host '== Kotlin (releases de JetBrains en GitHub)' -ForegroundColor Cyan; try { $wtLatest = ([string](Invoke-RestMethod -Uri 'https://api.github.com/repos/JetBrains/kotlin/releases/latest' -Headers @{ 'User-Agent' = 'WTerminal' }).tag_name).TrimStart('v'); $wtHave = [regex]::Match((& $wtKotlin -version 2>&1 | Out-String), 'kotlinc-jvm\s+([0-9][0-9.]*)').Groups[1].Value; if ($wtHave -and $wtHave -eq $wtLatest) { Write-Host ('Kotlin ' + $wtHave + ' ya es la última.') } else { & { __KOTLIN__ } } } catch { $wtFailed += ('Kotlin: ' + $_.Exception.Message) } }; $wtAdbDir = Join-Path $env:LOCALAPPDATA 'Android\platform-tools'; if (Test-Path -LiteralPath (Join-Path $wtAdbDir 'adb.exe')) { $wtFound++; Write-Host '== ADB / Android Platform Tools (Google)' -ForegroundColor Cyan; try { $wtHave = ''; $wtProps = Join-Path $wtAdbDir 'source.properties'; if (Test-Path -LiteralPath $wtProps) { $wtHave = [regex]::Match((Get-Content -LiteralPath $wtProps -Raw), 'Pkg\.Revision=([0-9.]+)').Groups[1].Value }; $wtLatest = ''; foreach ($wtRepo in @('https://dl.google.com/android/repository/repository2-3.xml', 'https://dl.google.com/android/repository/repository2-1.xml')) { if ($wtLatest) { break }; try { $wtXml = (Invoke-WebRequest $wtRepo -UseBasicParsing).Content; $wtM = [regex]::Match($wtXml, '(?s)<remotePackage path=.platform-tools.>.*?<major>(\d+)</major>\s*<minor>(\d+)</minor>\s*<micro>(\d+)</micro>'); if ($wtM.Success) { $wtLatest = $wtM.Groups[1].Value + '.' + $wtM.Groups[2].Value + '.' + $wtM.Groups[3].Value } } catch { } }; if ($wtHave -and $wtHave -eq $wtLatest) { Write-Host ('ADB ' + $wtHave + ' ya es la última.') } else { & { $ErrorActionPreference = 'Stop'; __ADB__ } } } catch { $wtFailed += ('ADB: ' + $_.Exception.Message) } }; $wtComposer = @(@($env:WTERMINAL_PROGRAMS | Where-Object { $_ } | ForEach-Object { Join-Path $_ 'Composer' }) + (Join-Path $env:LOCALAPPDATA 'Programs\Composer')) | Where-Object { Test-Path -LiteralPath (Join-Path $_ 'composer.bat') } | Select-Object -First 1; if ($wtComposer) { $wtFound++; Write-Host '== Composer (getcomposer.org)' -ForegroundColor Cyan; & (Join-Path $wtComposer 'composer.bat') self-update; if ($LASTEXITCODE -ne 0) { $wtFailed += ('Composer: composer self-update terminó con el código ' + $LASTEXITCODE) } }; $wtRacketDir = @((Join-Path $wtBase 'Racket.Racket'), (Join-Path $env:LOCALAPPDATA 'Programs\Racket')) | Where-Object { Test-Path -LiteralPath (Join-Path $_ 'Racket.exe') } | Select-Object -First 1; $wtRacketWinget = (Get-Command winget -ErrorAction SilentlyContinue) -and ((winget list --id Racket.Racket -e --source winget --accept-source-agreements --disable-interactivity | Out-String) -match 'Racket\.Racket'); if ($wtRacketDir -and -not $wtRacketWinget) { $wtFound++; Write-Host '== Racket (download.racket-lang.org)' -ForegroundColor Cyan; try { $wtLatest = [regex]::Match((Invoke-WebRequest 'https://download.racket-lang.org/version.txt' -UseBasicParsing).Content, '\(stable .([0-9.]+).\)').Groups[1].Value; $wtHave = [regex]::Match((& (Join-Path $wtRacketDir 'Racket.exe') --version | Out-String), 'v([0-9][0-9.]*)').Groups[1].Value; if ($wtHave -and $wtHave -eq $wtLatest) { Write-Host ('Racket ' + $wtHave + ' ya es la última.') } else { __RACKET__ } } catch { $wtFailed += ('Racket: ' + $_.Exception.Message) } }; if ($wtFound -eq 0) { Write-Host 'No hay nada que WTerminal haya descargado de GitHub o de webs oficiales (Kotlin, ADB, Composer, Racket).'; $global:LASTEXITCODE = 0 } elseif ($wtFailed.Count -gt 0) { Write-Host ''; Write-Host 'No se pudo actualizar:' -ForegroundColor Yellow; $wtFailed | ForEach-Object { Write-Host ('  ' + $_) -ForegroundColor Yellow }; $global:LASTEXITCODE = 1 } else { Write-Host ''; Write-Host 'Lo descargado de GitHub y webs oficiales está al día.' -ForegroundColor Green; $global:LASTEXITCODE = 0 }"#;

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
/// herramientas globales, Composer sin paquetes globales). pip no está: no
/// tiene «actualizar todo» y forzarlo rompe dependencias entre paquetes.
const LANG_UPGRADE_TEMPLATE: &str = r#"<# rustup update · npm update --global · pipx upgrade-all · dotnet tool update --global --all · composer global update · cargo install-update -a · ghcup upgrade · pacman (MSYS2) #> $wtFailed = @(); $wtRan = 0; $wtComposerHome = if ($env:COMPOSER_HOME) { $env:COMPOSER_HOME } else { Join-Path $env:APPDATA 'Composer' }; $wtSteps = @(@{ Name = 'Rust (rustup update)'; Test = { Get-Command rustup -ErrorAction SilentlyContinue }; Run = { rustup update } }, @{ Name = 'npm: paquetes globales (npm update --global)'; Test = { Get-Command npm -ErrorAction SilentlyContinue }; Run = { npm update --global } }, @{ Name = 'pipx (pipx upgrade-all)'; Test = { Get-Command pipx -ErrorAction SilentlyContinue }; Run = { pipx upgrade-all } }, @{ Name = '.NET: herramientas globales (dotnet tool update --global --all)'; Test = { (Get-Command dotnet -ErrorAction SilentlyContinue) -and @(dotnet tool list --global 2>$null | Select-Object -Skip 2 | Where-Object { "$_".Trim() }).Count -gt 0 }; Run = { dotnet tool update --global --all } }, @{ Name = 'Composer: paquetes globales (composer global update)'; Test = { (Get-Command composer -ErrorAction SilentlyContinue) -and (Test-Path -LiteralPath (Join-Path $wtComposerHome 'composer.json')) }; Run = { composer global update } }, @{ Name = 'Cargo: lo instalado con cargo install (cargo install-update -a)'; Test = { Get-Command cargo-install-update -ErrorAction SilentlyContinue }; Run = { cargo install-update -a } }, @{ Name = 'GHCup (ghcup upgrade)'; Test = { Get-Command ghcup -ErrorAction SilentlyContinue }; Run = { ghcup upgrade } }, @{ Name = 'MSYS2 UCRT64 (pacman)'; Test = { __MSYS2_ROOTS__ [bool]($roots | Where-Object { Test-Path (Join-Path $_ 'ucrt64\bin\gcc.exe') }) }; Run = { __MSYS2_UPDATE__ } }); foreach ($wtStep in $wtSteps) { if (-not (& $wtStep.Test)) { continue }; $wtRan++; Write-Host ''; Write-Host ('== ' + $wtStep.Name) -ForegroundColor Cyan; $global:LASTEXITCODE = 0; try { & $wtStep.Run } catch { Write-Host $_.Exception.Message -ForegroundColor Red; $global:LASTEXITCODE = 1 }; if ($LASTEXITCODE -ne 0) { $wtFailed += $wtStep.Name } }; if ($wtRan -eq 0) { Write-Host 'No hay gestores de lenguajes con actualización conjunta (rustup, npm, pipx, .NET, Composer, cargo-install-update, GHCup, MSYS2).'; $global:LASTEXITCODE = 0 } elseif ($wtFailed.Count -gt 0) { Write-Host ''; Write-Host ('No terminaron bien: ' + ($wtFailed -join '; ')) -ForegroundColor Yellow; $global:LASTEXITCODE = 1 } else { Write-Host ''; Write-Host 'Las herramientas de los lenguajes están al día.' -ForegroundColor Green; $global:LASTEXITCODE = 0 }"#;

pub(super) static LANG_UPGRADE_ALL: Lazy<String> = Lazy::new(|| {
    LANG_UPGRADE_TEMPLATE
        .replace("__MSYS2_ROOTS__", MSYS2_ROOTS)
        .replace("__MSYS2_UPDATE__", &msys2_toolchain_update_command())
});

/// Todos los orígenes, uno detrás de otro, con un resumen al final. Chocolatey
/// necesita administrador: si WTerminal no lo es, solo esa parte se eleva (con
/// gsudo, el sudo de Windows en línea o una ventana de administrador cuya
/// salida se copia aquí), como el reintento de `WINGET_UPGRADE_ALL`; el resto
/// sigue siendo del usuario.
const EVERYTHING_TEMPLATE: &str = r#"<# WinGet · Microsoft Store · Chocolatey · GitHub y webs oficiales · herramientas de los lenguajes (los repositorios clonados van aparte) #> $wtSummary = [ordered]@{}; $wtWinget = [bool](Get-Command winget -ErrorAction SilentlyContinue); Write-Host '=== WinGet ===' -ForegroundColor Cyan; if ($wtWinget) { & { __WINGET__ }; $wtSummary['WinGet'] = $LASTEXITCODE } else { Write-Host 'WinGet no está: se salta.'; $wtSummary['WinGet'] = $null }; Write-Host ''; Write-Host '=== Microsoft Store ===' -ForegroundColor Cyan; if ($wtWinget) { & { __MSSTORE__ }; $wtSummary['Microsoft Store'] = $LASTEXITCODE } else { Write-Host 'WinGet no está: se salta.'; $wtSummary['Microsoft Store'] = $null }; Write-Host ''; Write-Host '=== Chocolatey ===' -ForegroundColor Cyan; if (Get-Command choco.exe -ErrorAction SilentlyContinue) { $wtChocoInner = __CHOCO_QUOTED__; $wtIsAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator); if ($wtIsAdmin) { & ([scriptblock]::Create($wtChocoInner)) } else { Write-Host 'Chocolatey actualiza como administrador: solo esta parte se eleva (Windows puede pedir confirmación).' -ForegroundColor Yellow; $wtGsudo = Get-Command gsudo -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty Source; $wtSudo = Join-Path $env:SystemRoot 'System32\sudo.exe'; $wtSudoInline = (Test-Path -LiteralPath $wtSudo) -and ((Get-ItemProperty -LiteralPath 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Sudo' -Name Enabled -ErrorAction SilentlyContinue).Enabled -eq 3); if ($wtGsudo -or $wtSudoInline) { $wtEnc = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($wtChocoInner + '; exit $LASTEXITCODE')); $wtVia = if ($wtGsudo) { $wtGsudo } else { $wtSudo }; & $wtVia powershell -NoProfile -ExecutionPolicy Bypass -EncodedCommand $wtEnc } else { $wtLog = Join-Path $env:TEMP ('wterminal-choco-' + [guid]::NewGuid().ToString() + '.log'); $wtEnc = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes('& { ' + $wtChocoInner + ' } *>&1 | ForEach-Object { $_; Add-Content -LiteralPath ''' + $wtLog.Replace("'", "''") + ''' -Value $_ }; exit $LASTEXITCODE')); try { $global:LASTEXITCODE = (Start-Process -FilePath powershell.exe -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-EncodedCommand', $wtEnc -Verb RunAs -Wait -PassThru).ExitCode } catch { Write-Host 'No se concedieron los permisos de administrador.' -ForegroundColor Red; $global:LASTEXITCODE = 1 }; if (Test-Path -LiteralPath $wtLog) { Get-Content -LiteralPath $wtLog | ForEach-Object { Write-Host $_ }; Remove-Item -LiteralPath $wtLog -ErrorAction SilentlyContinue } } }; $wtSummary['Chocolatey'] = $LASTEXITCODE } else { Write-Host 'Chocolatey no está: se salta.'; $wtSummary['Chocolatey'] = $null }; Write-Host ''; Write-Host '=== GitHub y webs oficiales ===' -ForegroundColor Cyan; & { __OFFICIAL__ }; $wtSummary['GitHub y webs oficiales'] = $LASTEXITCODE; Write-Host ''; Write-Host '=== Herramientas de los lenguajes ===' -ForegroundColor Cyan; & { __LANG__ }; $wtSummary['Herramientas de los lenguajes'] = $LASTEXITCODE; Write-Host ''; Write-Host '=== Resumen ===' -ForegroundColor Cyan; $wtAny = $false; foreach ($wtKey in $wtSummary.Keys) { $wtCode = $wtSummary[$wtKey]; if ($null -eq $wtCode) { Write-Host ('  ' + $wtKey + ': no está en este equipo, se saltó') } elseif ($wtCode -eq 0) { Write-Host ('  ' + $wtKey + ': al día') -ForegroundColor Green } else { $wtAny = $true; Write-Host ('  ' + $wtKey + ': no terminó bien; su parte de arriba dice qué quedó y por qué') -ForegroundColor Yellow } }; Write-Host '  Los repositorios clonados se actualizan aparte, con «Actualizar repositorios clonados (git pull)».'; $global:LASTEXITCODE = if ($wtAny) { 1 } else { 0 }"#;

pub(super) static UPGRADE_EVERYTHING: Lazy<String> = Lazy::new(|| {
    EVERYTHING_TEMPLATE
        .replace("__WINGET__", WINGET_UPGRADE_ALL)
        .replace("__MSSTORE__", MSSTORE_UPGRADE_ALL)
        .replace("__CHOCO_QUOTED__", &super::ps_single(CHOCO_UPGRADE_ALL))
        .replace("__OFFICIAL__", &OFFICIAL_UPGRADE_ALL)
        .replace("__LANG__", &LANG_UPGRADE_ALL)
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
pub(super) fn windows_update_actions() -> Vec<InstallAction> {
    vec![
        update_action(
            "upgrade-everything",
            "Actualizar todo (todos los orígenes)",
            UPGRADE_EVERYTHING.as_str(),
            &format!("Encadena WinGet, Microsoft Store, Chocolatey, lo descargado de GitHub y webs oficiales y las herramientas de los lenguajes; lo que no está en este equipo se salta. Al final dice qué quedó en cada uno. Solo Chocolatey se eleva. {SEPARATE_GIT}"),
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
            "official-upgrade",
            "Actualizar lo descargado de GitHub y webs oficiales",
            OFFICIAL_UPGRADE_ALL.as_str(),
            "Kotlin (releases de JetBrains en GitHub), ADB (Google), Composer y Racket (sus webs), si los instaló WTerminal. Solo descarga lo que tenga versión nueva.",
        )
        .powershell()
        .requires(Some(OFFICIAL_PRESENT)),
        update_action(
            "lang-upgrade",
            "Actualizar las herramientas de los lenguajes",
            LANG_UPGRADE_ALL.as_str(),
            "rustup, npm (globales), pipx, .NET (herramientas globales), Composer (globales), cargo-install-update, GHCup y MSYS2: cada uno si está. pip no tiene «actualizar todo»: sus paquetes se actualizan uno a uno desde Frameworks.",
        )
        .powershell(),
    ]
}

/// Los pasos de los lenguajes en sh, como función (`langs`) que devuelve 1 si
/// alguno falla: la usan la acción propia y la conjunta. Sin comillas simples,
/// porque va dentro de `sh -c '…'` (la pestaña puede ser fish).
const POSIX_LANGS: &str = "langs() { lfailed=; lran=0; lstep() { lname=$1; shift; lran=$((lran+1)); printf \"\\n== %s\\n\" \"$lname\"; \"$@\" || lfailed=\"$lfailed; $lname\"; }; npmup() { if [ -w \"$(npm prefix -g)/lib\" ]; then npm update --global; else sudo npm update --global; fi; }; command -v rustup >/dev/null 2>&1 && lstep \"Rust (rustup update)\" rustup update; command -v npm >/dev/null 2>&1 && lstep \"npm: paquetes globales\" npmup; command -v pipx >/dev/null 2>&1 && lstep \"pipx (pipx upgrade-all)\" pipx upgrade-all; command -v dotnet >/dev/null 2>&1 && [ -n \"$(dotnet tool list --global 2>/dev/null | tail -n +3)\" ] && lstep \".NET: herramientas globales\" dotnet tool update --global --all; command -v composer >/dev/null 2>&1 && [ -f \"${COMPOSER_HOME:-$HOME/.config/composer}/composer.json\" ] && lstep \"Composer: paquetes globales\" composer global update; command -v cargo-install-update >/dev/null 2>&1 && lstep \"Cargo (cargo install-update -a)\" cargo install-update -a; command -v ghcup >/dev/null 2>&1 && lstep \"GHCup (ghcup upgrade)\" ghcup upgrade; if [ \"$lran\" -eq 0 ]; then echo \"No hay gestores de lenguajes con actualizacion conjunta (rustup, npm, pipx, .NET, Composer, cargo-install-update, GHCup).\"; elif [ -n \"$lfailed\" ]; then echo; echo \"No terminaron bien:$lfailed\"; return 1; else echo; echo \"Las herramientas de los lenguajes estan al dia.\"; fi; return 0; }";

/// Linux o macOS. `system` es la orden de actualizar del gestor del sistema
/// (`None` si no se conoce) y `aur_helper`, paru o yay en Arch.
pub(super) fn posix_update_actions(
    platform: &str,
    system: Option<&PkgCommands>,
    aur_helper: Option<&str>,
) -> Vec<InstallAction> {
    let mac = platform == "macos";
    let mut actions = vec![update_action(
        "lang-upgrade",
        "Actualizar las herramientas de los lenguajes",
        format!("sh -c '{POSIX_LANGS}; langs'"),
        "rustup, npm (globales), pipx, .NET (herramientas globales), Composer (globales), cargo-install-update y GHCup: cada uno si está. pip no tiene «actualizar todo»: sus paquetes se actualizan uno a uno desde Frameworks.",
    )];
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
    let mut add = |name: &str, guard: &str, command: &str| {
        steps.push_str(&format!(
            "part \"{name}\"; if {guard}; then {{ {command}; }} || failed=\"$failed; {name}\"; else echo \"No esta en este equipo: se salta.\"; fi; "
        ));
    };
    if mac {
        add(
            "Homebrew",
            "command -v brew >/dev/null 2>&1",
            "brew update && brew upgrade",
        );
        add(
            "Mac App Store",
            "command -v mas >/dev/null 2>&1",
            "mas upgrade",
        );
    } else {
        if let Some(commands) = system {
            add("Paquetes del sistema", "true", commands.update);
        }
        add(
            "AUR",
            "command -v paru >/dev/null 2>&1 || command -v yay >/dev/null 2>&1",
            "if command -v paru >/dev/null 2>&1; then paru -Sua --noconfirm; else yay -Sua --noconfirm; fi",
        );
        add(
            "Flatpak",
            "command -v flatpak >/dev/null 2>&1",
            "flatpak update -y",
        );
        add(
            "Snap",
            "command -v snap >/dev/null 2>&1",
            "sudo snap refresh",
        );
    }
    add("Herramientas de los lenguajes", "true", "langs");
    steps.push_str("echo; if [ -n \"$failed\" ]; then echo \"=== Resumen: no terminaron bien:$failed (su parte de arriba dice por que)\"; echo \"Los repositorios clonados se actualizan aparte (git pull).\"; exit 1; else echo \"=== Resumen: todo al dia.\"; echo \"Los repositorios clonados se actualizan aparte (git pull).\"; fi");
    actions.insert(
        0,
        update_action(
            "upgrade-everything",
            "Actualizar todo (todos los orígenes)",
            format!("sh -c '{POSIX_LANGS}; {steps}'"),
            &format!(
                "Encadena {} y las herramientas de los lenguajes; lo que no está en este equipo se salta. Al final dice qué quedó. {SEPARATE_GIT}",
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
        let actions = windows_update_actions();
        let todo = buscar(&actions, "upgrade-everything");
        for parte in [
            "winget upgrade --all --include-unknown --source winget",
            "winget upgrade --all --source msstore",
            "choco upgrade all -y --no-progress",
            "api.github.com/repos/JetBrains/kotlin/releases/latest",
            "platform-tools-latest-windows.zip",
            "self-update",
            "download.racket-lang.org",
            "rustup update",
            "pipx upgrade-all",
            "pacman -Syu",
        ] {
            assert!(todo.command.contains(parte), "falta {parte}");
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
                "__OFFICIAL__",
                "__LANG__",
                "__KOTLIN__",
                "__ADB__",
                "__RACKET__",
                "__MSYS2_ROOTS__",
                "__MSYS2_UPDATE__",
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
        for action in windows_update_actions() {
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
            let actions = posix_update_actions(platform, commands, Some("paru"));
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
            for action in posix_update_actions(platform, commands, Some("paru")) {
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
