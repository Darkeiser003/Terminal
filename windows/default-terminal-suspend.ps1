<#
.SYNOPSIS
    Apaga durante una build la terminal predeterminada de WTerminal y la vuelve
    a encender al terminar (16-12).

.DESCRIPTION
    Con WTerminal como terminal predeterminada de Windows, cada consola nueva
    (las que abren la build, las pruebas E2E, el instalador) acabaría en una
    pestaña de WTerminal. Antes de la build:

      -Action Suspend   Si la terminal predeterminada es WTerminal, apunta qué
                        ejecutable la tenía y si también estaban las consolas de
                        administrador, y la apaga (`integration set
                        default-terminal off`, que devuelve lo que había).
                        Código 10 si la apagó ahora (quien la apagó es quien la
                        repone), 0 si no había nada que hacer o ya estaba
                        suspendida por otra build.
      -Action Resume    Si hay algo apuntado, la vuelve a encender con la
                        WTerminal que haya (la apuntada o la instalada) y repone
                        lo de administrador. Si no hay ninguna WTerminal, deja
                        lo apuntado para la próxima vez.
      -Action Status    Dice cómo está.

    Lo apuntado vive en un archivo (por defecto
    %LOCALAPPDATA%\WTerminal\build-default-terminal.json): si una build se corta
    o la máquina se reinicia a mitad, la siguiente lo repone al terminar.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][ValidateSet('Suspend', 'Resume', 'Status')][string]$Action,
    [string]$StateFile = (Join-Path $env:LOCALAPPDATA 'WTerminal\build-default-terminal.json')
)

$ErrorActionPreference = 'Stop'
# El servidor de traspaso de WTerminal (platform/default_terminal.rs).
$ServerClsid = '{FB6CF8B7-76B0-4848-84AC-E1F9FA8EF834}'
$StartupKey = 'HKCU:\Console\%%Startup'
$HandoffKey = 'HKCU:\Software\WTerminal\Handoff'

function Write-Note([string]$Text) { Write-Host "[terminal predeterminada] $Text" }

function Get-Value([string]$Key, [string]$Name) {
    $item = Get-ItemProperty -LiteralPath $Key -ErrorAction SilentlyContinue
    if ($item -and ($item.PSObject.Properties.Name -contains $Name)) { return [string]$item.$Name }
    return $null
}

function Test-Active {
    $terminal = Get-Value $StartupKey 'DelegationTerminal'
    return [bool]($terminal -and $terminal.Equals($ServerClsid, [StringComparison]::OrdinalIgnoreCase))
}

# El wterminal.exe del servidor registrado (`"C:\…\wterminal.exe" handoff-server`).
function Get-RegisteredExe {
    $command = Get-Value "HKCU:\Software\Classes\CLSID\$ServerClsid\LocalServer32" '(default)'
    if (-not $command) { return $null }
    $command = $command.Trim()
    if ($command.StartsWith('"')) { return $command.Substring(1).Split('"')[0] }
    return $command.Split(' ')[0]
}

function Test-Admin {
    return Test-Path -LiteralPath "HKLM:\SOFTWARE\Classes\CLSID\$ServerClsid\LocalServer32"
}

function Invoke-WTerminal([string]$Exe, [string[]]$Arguments) {
    $process = Start-Process -FilePath $Exe -ArgumentList $Arguments -PassThru -Wait -WindowStyle Hidden
    return $process.ExitCode
}

# Sin ningún wterminal.exe que lo apague: %%Startup vuelve a lo de antes a mano
# (lo que guardó WTerminal al encenderlo; «-» es que no había nada).
function Clear-Delegation {
    foreach ($pair in @(@('DelegationConsole', 'PreviousDelegationConsole'), @('DelegationTerminal', 'PreviousDelegationTerminal'))) {
        $previous = Get-Value $HandoffKey $pair[1]
        if ($previous -and $previous -ne '-') {
            Set-ItemProperty -LiteralPath $StartupKey -Name $pair[0] -Value $previous
        } else {
            Remove-ItemProperty -LiteralPath $StartupKey -Name $pair[0] -ErrorAction SilentlyContinue
        }
    }
}

switch ($Action) {
    'Status' {
        Write-Note ("activa: {0}; servidor: {1}; administrador: {2}; suspendida por una build: {3}" -f (Test-Active), (Get-RegisteredExe), (Test-Admin), (Test-Path -LiteralPath $StateFile))
        exit 0
    }
    'Suspend' {
        if (Test-Path -LiteralPath $StateFile) {
            Write-Note "ya está suspendida por otra build ($StateFile): no se toca."
            exit 0
        }
        if (-not (Test-Active)) {
            Write-Note 'no es WTerminal: nada que suspender.'
            exit 0
        }
        $exe = Get-RegisteredExe
        $state = [ordered]@{
            exe = $exe
            admin = (Test-Admin)
            suspendedAt = (Get-Date -Format s)
        }
        New-Item -ItemType Directory -Force -Path (Split-Path -Parent $StateFile) | Out-Null
        $state | ConvertTo-Json | Set-Content -LiteralPath $StateFile -Encoding UTF8
        $code = 1
        if ($exe -and (Test-Path -LiteralPath $exe -PathType Leaf)) {
            $code = Invoke-WTerminal $exe @('integration', 'set', 'default-terminal', 'off')
        }
        if ($code -ne 0 -or (Test-Active)) {
            Clear-Delegation
        }
        if (Test-Active) {
            Write-Note 'no se pudo apagar: las consolas de la build pueden acabar en pestañas.'
            exit 1
        }
        Write-Note "suspendida durante la build (se repone al terminar; administrador: $($state.admin))."
        exit 10
    }
    'Resume' {
        if (-not (Test-Path -LiteralPath $StateFile)) {
            Write-Note 'nada suspendido.'
            exit 0
        }
        $state = Get-Content -LiteralPath $StateFile -Raw -Encoding UTF8 | ConvertFrom-Json
        $candidates = @($state.exe, (Join-Path $env:ProgramFiles 'WTerminal\wterminal.exe')) |
            Where-Object { $_ -and (Test-Path -LiteralPath $_ -PathType Leaf) }
        $exe = $candidates | Select-Object -First 1
        if (-not $exe) {
            Write-Note "no hay ningún wterminal.exe para reponerla; se queda apuntada en $StateFile."
            exit 0
        }
        $code = Invoke-WTerminal $exe @('integration', 'set', 'default-terminal', 'on')
        if ($code -ne 0) {
            Write-Note "no se pudo volver a encender con $exe (código $code); se queda apuntada en $StateFile."
            exit 1
        }
        if ($state.admin) {
            $adminCode = Invoke-WTerminal $exe @('integration', 'set', 'default-terminal-admin', 'on')
            if ($adminCode -ne 0) { Write-Note "las consolas de administrador no se repusieron (código $adminCode): actívalas en Ajustes." }
        }
        Remove-Item -LiteralPath $StateFile -Force
        Write-Note "repuesta con $exe (administrador: $($state.admin))."
        exit 0
    }
}
