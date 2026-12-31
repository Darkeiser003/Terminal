<#
.SYNOPSIS
    Abre cada paquete de la release como si se acabara de descargar de Internet.

.DESCRIPTION
    Defender trata distinto un archivo con la marca de Internet
    (Zone.Identifier): al abrirlo consulta la nube, y ahí bloqueó el portable de
    un solo .exe de la build 38 como «Wacatac.B!ml». Analizar ese mismo archivo
    con MpCmdRun daba cero amenazas, así que no basta con analizar: hay que
    abrirlo. No cambia nada de Defender ni restaura nada de la cuarentena.

    Del ZIP, extraído con todos sus archivos marcados, y del portable de un solo
    .exe se ejecuta «--help». El instalador se intenta abrir sin permisos: Windows
    contesta que hace falta el administrador después de que Defender lo haya
    dejado pasar, y no se instala nada.

    Sale con 0 si todos se abren, 1 si alguno no, y 2 si se abren pero Defender
    no estaba en condiciones de opinar.

.EXAMPLE
    windows\test-downloaded-packages.ps1 -Package release\WTerminal-Unpacked-1.0.0.zip, release\WTerminal-1.0.0-x64-setup.exe
#>
param([Parameter(Mandatory = $true)][string[]]$Package)

$ErrorActionPreference = 'Stop'
$work = Join-Path ([IO.Path]::GetTempPath()) ('wterminal-descargado-' + [Guid]::NewGuid().ToString('N'))
$startedAt = Get-Date
$failed = @()
$unknown = @()

function Set-InternetMark([string]$Path) {
    Set-Content -LiteralPath $Path -Stream Zone.Identifier -Value "[ZoneTransfer]`r`nZoneId=3"
}

# «opened», «admin» o el motivo por el que no se abre.
function Open-Package([string]$Path) {
    $info = New-Object Diagnostics.ProcessStartInfo $Path, '--help'
    $info.UseShellExecute = $false
    $info.CreateNoWindow = $true
    $info.WorkingDirectory = Split-Path -Parent $Path
    try {
        $process = [Diagnostics.Process]::Start($info)
    } catch {
        $native = $_.Exception.GetBaseException()
        switch ($native.NativeErrorCode) {
            225 { return 'el antivirus lo bloquea (ERROR_VIRUS_INFECTED)' }
            226 { return 'el antivirus lo ha borrado (ERROR_VIRUS_DELETED)' }
            740 { return 'admin' }
        }
        return $native.Message
    }
    if (-not $process.WaitForExit(30000)) {
        $process.Kill()
        return 'no responde a --help en 30 s'
    }
    if ($process.ExitCode -ne 0) { return "--help sale con el código $($process.ExitCode)" }
    return 'opened'
}

$defender = Get-MpComputerStatus -ErrorAction SilentlyContinue
$cloud = (Get-MpPreference -ErrorAction SilentlyContinue).MAPSReporting
if (-not $defender -or -not $defender.RealTimeProtectionEnabled) { $unknown += 'la protección en tiempo real de Defender está apagada' }
elseif (-not $cloud) { $unknown += 'la protección en la nube de Defender está apagada' }
$elevated = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)

try {
    foreach ($source in $Package) {
        $name = Split-Path -Leaf $source
        $folder = Join-Path $work ([IO.Path]::GetFileNameWithoutExtension($name))
        New-Item -ItemType Directory -Force -Path $folder | Out-Null
        if ($name -like '*.zip') {
            Expand-Archive -LiteralPath $source -DestinationPath $folder
            $program = Get-ChildItem -LiteralPath $folder -Recurse -Filter 'wterminal.exe' | Select-Object -First 1 -ExpandProperty FullName
        } else {
            $program = Join-Path $folder $name
            Copy-Item -LiteralPath $source -Destination $program
        }
        if (-not $program) { $failed += "$name no trae wterminal.exe"; continue }
        # curl.exe hace de programa en la prueba de este script.
        $version = (Get-Item -LiteralPath $program).VersionInfo
        if ($version.ProductName -like 'WTerminal*' -and $version.CompanyName -ne 'Darkeiser003') { $failed += "${name}: el ejecutable dice que su autor es «$($version.CompanyName)»" }
        $files = @(Get-ChildItem -LiteralPath $folder -Recurse -File | ForEach-Object FullName)
        $files | ForEach-Object { Set-InternetMark $_ }

        $installer = $name -like '*-setup.exe'
        if ($installer -and $elevated) {
            # Con permisos de administrador se abriría de verdad.
            $unknown += "$name no se abre desde una consola de administrador"
            continue
        }
        $result = Open-Package $program
        $lost = @($files | Where-Object { -not (Test-Path -LiteralPath $_ -PathType Leaf) } | Split-Path -Leaf)
        if ($lost.Count) { $failed += "${name}: han desaparecido $($lost -join ', ')" }
        elseif ($result -eq 'opened' -or ($installer -and $result -eq 'admin')) { Write-Host "    [OK] $name se abre recién descargado" -ForegroundColor Green }
        else { $failed += "${name}: $result" }
    }
    # Lo que Defender apunte aunque dejara abrir el archivo.
    Get-MpThreatDetection -ErrorAction SilentlyContinue |
        Where-Object { $_.InitialDetectionTime -ge $startedAt -and ($_.Resources -join ' ') -like "*$(Split-Path -Leaf $work)*" } |
        ForEach-Object { $failed += "Defender: $((Get-MpThreat -ThreatID $_.ThreatID -ErrorAction SilentlyContinue).ThreatName) en $(@($_.Resources | Split-Path -Leaf) -join ', ')" }
} finally {
    Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
}

$failed | ForEach-Object { Write-Host "    [X] $_" -ForegroundColor Red }
$unknown | ForEach-Object { Write-Host "    [!] Sin comprobar: $_" -ForegroundColor Yellow }
if ($failed.Count) { exit 1 }
if ($unknown.Count) { exit 2 }
exit 0
