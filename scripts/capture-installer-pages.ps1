#requires -Version 5.0
<#
    Recorre el instalador NSIS de WTerminal página a página, de forma visible,
    y guarda una captura de cada una; después hace lo mismo con el
    desinstalador. Es la pasada visible que acompaña a la instalación
    silenciosa del E2E (`scripts/test-installer.mjs`): esa prueba comprueba
    archivos y registro, esta enseña cómo se ve cada página.

    Uso (necesita poder elevar: el instalador es por máquina):
      powershell -ExecutionPolicy Bypass -File scripts/capture-installer-pages.ps1 `
          -Installer release\WTerminal-1.0.0-x64-setup.exe -OutDir artifacts\installer-pages

    El script se relanza elevado si hace falta: Windows no deja que un proceso
    sin elevar pulse botones de una ventana elevada (UIPI). Avanza con «Intro»,
    que en cada página de NSIS es «Siguiente», «Instalar», «Desinstalar» o
    «Terminar». No marca nada al desinstalar.

    Entre las dos pasadas comprueba las páginas propias de punta a punta: que en
    la de integración cada casilla se explica, que sin terminal predeterminada no
    se ofrecen las consolas de administrador y que la que se quita no se aplica;
    que en las de ajustes y programas salen todos (una captura por grupo), que la
    fila señalada dice qué hace y cuántos programas van, que de un desplegable solo queda una opción y que lo marcado llega a
    `first-run.json`, junto al ejecutable, y a los ajustes; que el primer
    arranque lo aplica (la línea «Primer arranque: lo elegido,
    aplicado» en su registro; se abre con sus datos en `-OutDir\datos`, no con
    los del usuario), que el desinstalador
    enseña cada apartado y cada programa del informe
    (`--wterminal-uninstall-report`), sin marcar, y que al desinstalar se va
    `first-run.json` y se queda la carpeta propia. Lo que falle queda en
    `pages.json` y el script termina con error.
#>
param(
    [Parameter(Mandatory = $true)][string]$Installer,
    [Parameter(Mandatory = $true)][string]$OutDir,
    [int]$PageTimeoutSeconds = 120,
    [switch]$Elevated
)

$ErrorActionPreference = 'Stop'
$Installer = (Resolve-Path -LiteralPath $Installer).Path
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$OutDir = (Resolve-Path -LiteralPath $OutDir).Path

$principal = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())
if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    $arguments = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$PSCommandPath`"",
        '-Installer', "`"$Installer`"", '-OutDir', "`"$OutDir`"", '-PageTimeoutSeconds', $PageTimeoutSeconds, '-Elevated')
    $process = Start-Process -FilePath 'powershell.exe' -ArgumentList $arguments -Verb RunAs -WindowStyle Hidden -Wait -PassThru
    exit $process.ExitCode
}

# La copia elevada no tiene una consola que vea quien la lanzó: deja su salida
# en la carpeta de capturas.
if ($Elevated) { Start-Transcript -LiteralPath (Join-Path $OutDir 'capture.log') -Force | Out-Null }

Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class InstallerWindows {
    public delegate bool EnumProc(IntPtr hwnd, IntPtr lParam);
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc callback, IntPtr lParam);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hwnd, out RECT rect);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hwnd, IntPtr hdc, uint flags);
    [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr dialog, int id);
    [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr hwnd, uint msg, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hwnd, uint msg, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern bool IsWindowEnabled(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern bool EnumChildWindows(IntPtr parent, EnumProc callback, IntPtr lParam);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr hwnd, StringBuilder name, int max);

    [DllImport("user32.dll")] public static extern int GetDlgCtrlID(IntPtr hwnd);
    public static IntPtr VisibleChild(IntPtr window, int id) {
        IntPtr found = IntPtr.Zero;
        EnumChildWindows(window, (hwnd, l) => {
            if (IsWindowVisible(hwnd) && GetDlgCtrlID(hwnd) == id) { found = hwnd; return false; }
            return true;
        }, IntPtr.Zero);
        return found;
    }

    // El árbol de componentes de NSIS de la página que se ve, si la hay.
    public static IntPtr ComponentTree(IntPtr window) {
        IntPtr found = IntPtr.Zero;
        EnumChildWindows(window, (hwnd, l) => {
            var cls = new StringBuilder(64); GetClassName(hwnd, cls, 64);
            if (IsWindowVisible(hwnd) && cls.ToString() == "SysTreeView32") { found = hwnd; return false; }
            return true;
        }, IntPtr.Zero);
        return found;
    }

    // Las filas del árbol, preguntadas al propio control: la automatización de
    // interfaz ve el árbol de NSIS (un proceso de 32 bits) como un panel vacío.
    // El texto se escribe en la memoria del asistente, con su TVITEMW de 32 bits.
    [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint access, bool inherit, uint pid);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);
    [DllImport("kernel32.dll")] static extern IntPtr VirtualAllocEx(IntPtr process, IntPtr address, UIntPtr size, uint type, uint protect);
    [DllImport("kernel32.dll")] static extern bool VirtualFreeEx(IntPtr process, IntPtr address, UIntPtr size, uint type);
    [DllImport("kernel32.dll")] static extern bool WriteProcessMemory(IntPtr process, IntPtr address, byte[] data, UIntPtr size, IntPtr written);
    [DllImport("kernel32.dll")] static extern bool ReadProcessMemory(IntPtr process, IntPtr address, byte[] data, UIntPtr size, IntPtr read);
    public class TreeRow { public IntPtr Handle; public string Text; public int Check; public int Depth; }
    public static TreeRow[] TreeRows(IntPtr tree) {
        var rows = new System.Collections.Generic.List<TreeRow>();
        uint pid; GetWindowThreadProcessId(tree, out pid);
        IntPtr process = OpenProcess(0x38, false, pid);
        if (process == IntPtr.Zero) return rows.ToArray();
        IntPtr memory = VirtualAllocEx(process, IntPtr.Zero, (UIntPtr)1064, 0x3000, 4);
        try { if (memory != IntPtr.Zero) Walk(tree, process, memory, SendMessage(tree, 0x110A, IntPtr.Zero, IntPtr.Zero), rows, 0); }
        finally { VirtualFreeEx(process, memory, UIntPtr.Zero, 0x8000); CloseHandle(process); }
        return rows.ToArray();
    }
    static void Walk(IntPtr tree, IntPtr process, IntPtr memory, IntPtr item, System.Collections.Generic.List<TreeRow> rows, int depth) {
        for (; item != IntPtr.Zero; item = SendMessage(tree, 0x110A, (IntPtr)1, item)) {
            var data = new byte[1064];
            BitConverter.GetBytes(9).CopyTo(data, 0);                    // TVIF_TEXT | TVIF_STATE
            BitConverter.GetBytes(item.ToInt32()).CopyTo(data, 4);
            BitConverter.GetBytes(0xF000).CopyTo(data, 12);              // TVIS_STATEIMAGEMASK
            BitConverter.GetBytes(memory.ToInt32() + 40).CopyTo(data, 16);
            BitConverter.GetBytes(512).CopyTo(data, 20);
            WriteProcessMemory(process, memory, data, (UIntPtr)1064, IntPtr.Zero);
            SendMessage(tree, 0x113E, IntPtr.Zero, memory);
            ReadProcessMemory(process, memory, data, (UIntPtr)1064, IntPtr.Zero);
            string text = Encoding.Unicode.GetString(data, 40, 1024);
            rows.Add(new TreeRow { Handle = item, Text = text.Substring(0, Math.Max(0, text.IndexOf('\0'))), Check = (BitConverter.ToInt32(data, 8) >> 12) & 15, Depth = depth });
            Walk(tree, process, memory, SendMessage(tree, 0x110A, (IntPtr)4, item), rows, depth + 1);
        }
    }

    public static IntPtr TopWindowOf(uint[] pids) {
        IntPtr found = IntPtr.Zero;
        EnumWindows((hwnd, l) => {
            uint pid; GetWindowThreadProcessId(hwnd, out pid);
            if (IsWindowVisible(hwnd) && Array.IndexOf(pids, pid) >= 0) { found = hwnd; return false; }
            return true;
        }, IntPtr.Zero);
        return found;
    }
    // WM_GETTEXT: GetWindowText no lee los controles de otro proceso.
    [DllImport("user32.dll", CharSet = CharSet.Unicode, EntryPoint = "SendMessageW")] static extern IntPtr GetText(IntPtr hwnd, uint msg, IntPtr max, StringBuilder text);
    public static string Title(IntPtr hwnd) { var b = new StringBuilder(1100); GetText(hwnd, 0x000D, (IntPtr)1100, b); return b.ToString(); }
    public static string ClassName(IntPtr hwnd) { var b = new StringBuilder(64); GetClassName(hwnd, b, 64); return b.ToString(); }
}
'@

function Get-ProcessTreeIds([int]$RootId) {
    $all = Get-CimInstance Win32_Process
    $ids = New-Object System.Collections.Generic.List[uint32]
    $ids.Add([uint32]$RootId)
    for ($i = 0; $i -lt 4; $i++) {
        foreach ($p in $all) { if ($ids.Contains([uint32]$p.ParentProcessId) -and -not $ids.Contains([uint32]$p.ProcessId)) { $ids.Add([uint32]$p.ProcessId) } }
    }
    return $ids.ToArray()
}

function Save-WindowCapture([IntPtr]$Window, [string]$Path) {
    $rect = New-Object InstallerWindows+RECT
    [void][InstallerWindows]::GetWindowRect($Window, [ref]$rect)
    $width = [Math]::Max(1, $rect.Right - $rect.Left)
    $height = [Math]::Max(1, $rect.Bottom - $rect.Top)
    $bitmap = New-Object System.Drawing.Bitmap($width, $height)
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    $hdc = $graphics.GetHdc()
    # PW_RENDERFULLCONTENT (2): también en sesiones sin compositor activo.
    $ok = [InstallerWindows]::PrintWindow($Window, $hdc, 2)
    $graphics.ReleaseHdc($hdc)
    if (-not $ok) { $graphics.CopyFromScreen($rect.Left, $rect.Top, 0, 0, $bitmap.Size) }
    $graphics.Dispose()
    $bitmap.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png)
    $bitmap.Dispose()
}

# Un control de la página, que NSIS mete en un diálogo dentro del asistente.
function Get-WizardControl([IntPtr]$Window, [int]$Id) {
    return [InstallerWindows]::VisibleChild($Window, $Id)
}

# Marca o desmarca una fila: elegirla y la barra espaciadora, como a mano.
function Switch-Component([IntPtr]$Tree, $Item) {
    [void][InstallerWindows]::SendMessage($Tree, 0x110B, [IntPtr]9, $Item.Handle)
    [void][InstallerWindows]::SendMessage($Tree, 0x0102, [IntPtr]32, [IntPtr]0)
}

# Pulsa el botón por defecto de la página (id 1 en NSIS: Siguiente, Instalar,
# Desinstalar, Terminar) en cuanto está activo.
function Push-NextButton([IntPtr]$Window) {
    $button = [InstallerWindows]::GetDlgItem($Window, 1)
    if ($button -eq [IntPtr]::Zero -or -not [InstallerWindows]::IsWindowEnabled($button)) { return $false }
    # WM_COMMAND (BN_CLICKED, id 1) a la ventana del asistente: es lo que NSIS
    # recibe al pulsar el botón. BM_CLICK no siempre llega en la página final
    # («Terminar»), donde el botón no tiene el foco.
    [void][InstallerWindows]::SetForegroundWindow($Window)
    # PostMessage y no SendMessage: al pasar a la página final NSIS no devuelve
    # el control hasta que esa página se cierra, y SendMessage dejaba el script
    # bloqueado (y el asistente en pantalla) sin llegar a medir el tiempo.
    [void][InstallerWindows]::PostMessage($Window, 0x0111, [IntPtr]1, $button)
    return $true
}

function Invoke-WizardCapture([string]$Exe, [string]$Arguments, [string]$Prefix, [scriptblock]$Done) {
    $process = if ([string]::IsNullOrWhiteSpace($Arguments)) {
        Start-Process -FilePath $Exe -PassThru
    } else {
        Start-Process -FilePath $Exe -ArgumentList $Arguments -PassThru
    }
    $page = 0
    $lastSignature = ''
    $lastClick = Get-Date
    $deadline = (Get-Date).AddSeconds($PageTimeoutSeconds)
    # Trabajando tampoco puede estar para siempre: un asistente colgado con el
    # botón apagado se da por fallo.
    $limit = (Get-Date).AddSeconds(10 * $PageTimeoutSeconds)
    while (-not $process.HasExited -and (Get-Date) -lt $deadline -and (Get-Date) -lt $limit) {
        Start-Sleep -Milliseconds 700
        $window = [InstallerWindows]::TopWindowOf((Get-ProcessTreeIds $process.Id))
        if ($window -eq [IntPtr]::Zero) { continue }
        $title = [InstallerWindows]::Title($window)
        $button = [InstallerWindows]::GetDlgItem($window, 1)
        $enabled = $button -ne [IntPtr]::Zero -and [InstallerWindows]::IsWindowEnabled($button)
        # Todas las páginas comparten ventana y título: lo que cambia es el
        # texto del botón por defecto y el título de la cabecera de MUI (1037).
        $buttonText = if ($button -ne [IntPtr]::Zero) { [InstallerWindows]::Title($button) } else { '' }
        $header = [InstallerWindows]::GetDlgItem($window, 1037)
        $headerText = if ($header -ne [IntPtr]::Zero) { [InstallerWindows]::Title($header) } else { '' }
        $signature = "$window|$title|$enabled|$buttonText|$headerText"
        # Con el botón desactivado el asistente está trabajando (copiando archivos,
        # instalando WebView2): eso no cuenta como estar atascado.
        if (-not $enabled) { $deadline = (Get-Date).AddSeconds($PageTimeoutSeconds) }
        if ($signature -eq $lastSignature) {
            # Misma página y botón activo tras unos segundos: el clic anterior
            # no llegó (la página aún se estaba pintando); se repite sin capturar.
            if ($enabled -and ((Get-Date) - $lastClick).TotalSeconds -gt 4) {
                Write-Host "Reintento en la misma página: $signature"
                [void](Push-NextButton $window)
                $lastClick = Get-Date
            }
            continue
        }
        $lastSignature = $signature
        Write-Host "Página nueva: $signature"
        $page++
        $safe = ($title -replace '[^\w\- ]', '').Trim() -replace '\s+', '-'
        $file = Join-Path $OutDir ('{0}-{1:00}-{2}.png' -f $Prefix, $page, $safe)
        Start-Sleep -Milliseconds 400
        Save-WindowCapture $window $file
        Write-Host "Captura: $file"
        $tree = [InstallerWindows]::ComponentTree($window)
        if ($tree -ne [IntPtr]::Zero) {
            $items = [InstallerWindows]::TreeRows($tree)
            foreach ($item in $items) { [void]$script:components.Add([pscustomobject]@{ wizard = $Prefix; page = $page; text = $item.Text }) }
            Write-Host "Componentes: $(($items | ForEach-Object { $_.Text }) -join ' | ')"
            $picks = @($items | Where-Object { $Prefix -eq 'instalador' -and $_.Text -in $script:pickedProgram, $script:pickedOption })
            foreach ($pick in $picks) { Switch-Component $tree $pick }
            if ($picks) {
                # 1043 es la explicación de la fila señalada; 1042, el título del
                # recuadro, con la cuenta en la página de programas.
                Start-Sleep -Milliseconds 300
                $about = [InstallerWindows]::Title((Get-WizardControl $window 1043))
                $count = [InstallerWindows]::Title((Get-WizardControl $window 1042))
                Write-Host "Explicación de «$($picks[-1].Text)»: $about ($count)"
                [void]$script:explained.Add([pscustomobject]@{ item = $picks[-1].Text; about = $about; count = $count })
                if ($picks.Text -contains $script:pickedOption) { $script:afterPick = [InstallerWindows]::TreeRows($tree) }
            }
            if ($Prefix -eq 'instalador') {
                # Una captura de cada grupo, abierto y con los demás cerrados.
                $groups = @($items | Where-Object { $_.Depth -eq 0 })
                for ($i = 0; $i -lt $groups.Count; $i++) {
                    foreach ($group in $groups) { [void][InstallerWindows]::SendMessage($tree, 0x1102, [IntPtr]1, $group.Handle) }
                    [void][InstallerWindows]::SendMessage($tree, 0x1102, [IntPtr]2, $groups[$i].Handle)
                    [void][InstallerWindows]::SendMessage($tree, 0x110B, [IntPtr]5, $groups[$i].Handle)
                    Start-Sleep -Milliseconds 150
                    Save-WindowCapture $window ($file -replace '\.png$', ('-grupo-{0:00}.png' -f ($i + 1)))
                }
            }
        }
        # La integración: cuatro casillas con su texto (1200 a 1207). Se quita la
        # del Explorador, y sin la terminal predeterminada no hay consolas de
        # administrador.
        $admin = Get-WizardControl $window 1206
        $integration = $Prefix -eq 'instalador' -and $admin -ne [IntPtr]::Zero -and [InstallerWindows]::ClassName($admin) -eq 'Button'
        if ($integration) {
            $script:integration = @(1200..1207 | ForEach-Object { [InstallerWindows]::Title((Get-WizardControl $window $_)) })
            $press = { param($id) [void][InstallerWindows]::SendMessage((Get-WizardControl $window $id), 0x00F5, [IntPtr]0, [IntPtr]0); Start-Sleep -Milliseconds 200 }
            & $press 1204
            $script:adminWithoutDefault = [InstallerWindows]::IsWindowEnabled($admin)
            Save-WindowCapture $window ($file -replace '\.png$', '-sin-predeterminada.png')
            & $press 1204
            & $press 1202
        }
        # La página final (1203 es «Ejecutar WTerminal»): se desmarca, que además
        # enseña el aviso, y la app la abre después este script con sus datos
        # aparte.
        $run = Get-WizardControl $window 1203
        if ($Prefix -eq 'instalador' -and -not $integration -and $run -ne [IntPtr]::Zero) {
            [void][InstallerWindows]::SendMessage($run, 0x00F5, [IntPtr]0, [IntPtr]0)
            Start-Sleep -Milliseconds 300
            Save-WindowCapture $window ($file -replace '\.png$', '-sin-abrir.png')
        }
        $deadline = (Get-Date).AddSeconds($PageTimeoutSeconds)
        if ($enabled) {
            [void](Push-NextButton $window)
            # Un segundo Intro mientras el desinstalador mide las carpetas no
            # puede saltarse «Qué se borra» ni dejarlo colgado.
            if ($Prefix -eq 'desinstalador' -and $page -eq 1) { Start-Sleep -Milliseconds 100; [void](Push-NextButton $window) }
            $lastClick = Get-Date
        }
    }
    if (-not $process.HasExited) {
        # La última página («Terminar») no siempre acepta el clic simulado. Si el
        # trabajo ya está hecho (instalado o desinstalado), se captura como está
        # y se cierra el asistente; si no, es un fallo de verdad.
        $finished = $enabled -and $Done -and (& $Done)
        if ($finished) {
            $window = [InstallerWindows]::TopWindowOf((Get-ProcessTreeIds $process.Id))
            if ($window -ne [IntPtr]::Zero) {
                $page++
                Save-WindowCapture $window (Join-Path $OutDir ('{0}-{1:00}-final.png' -f $Prefix, $page))
            }
        }
        # No dejar un asistente abierto en pantalla esperando a alguien.
        foreach ($id in (Get-ProcessTreeIds $process.Id)) { Stop-Process -Id $id -Force -ErrorAction SilentlyContinue }
        if (-not $finished) { throw "$Prefix no terminó en $PageTimeoutSeconds s sin avanzar de página." }
    }
    return $page
}

function Get-UninstallEntry {
    Get-ChildItem 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall', 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall' -ErrorAction SilentlyContinue |
        ForEach-Object { Get-ItemProperty $_.PSPath } | Where-Object { $_.DisplayName -eq 'WTerminal' } | Select-Object -First 1
}

# Lee el informe INI que da la app al desinstalador (UTF-16 con BOM).
function Read-UninstallReport([string]$Path) {
    $report = @{}
    $section = ''
    foreach ($line in (Get-Content -LiteralPath $Path -Encoding Unicode)) {
        if ($line -match '^\[(.+)\]$') { $section = $Matches[1]; $report[$section] = @{}; continue }
        if ($section -and $line -match '^([^=]+)=(.*)$') { $report[$section][$Matches[1]] = $Matches[2] }
    }
    return $report
}

$script:components = New-Object System.Collections.ArrayList
# Se marca un programa que ya está en este equipo: WTerminal ve que no falta y
# no instala nada. Sin ninguno de estos no se marca, y se dice.
$candidates = [ordered]@{ 'winget-git' = @('Git Bash', 'git'); 'winget-python' = @('Python', 'python'); 'winget-go' = @('Go', 'go') }
$pickedId = $candidates.Keys | Where-Object { Get-Command $candidates[$_][1] -CommandType Application -ErrorAction SilentlyContinue } | Select-Object -First 1
$script:pickedProgram = if ($pickedId) { $candidates[$pickedId][0] } else { '' }
# Y una letra de las del desplegable: su nombre es igual en todos los idiomas.
$script:pickedOption = 'JetBrains Mono'
$script:afterPick = @()
$script:integration = @()
$script:adminWithoutDefault = $true
$script:explained = New-Object System.Collections.ArrayList
$failures = New-Object System.Collections.Generic.List[string]

# La app se abre con sus datos en una carpeta aparte: ni usa los ajustes de quien
# la prueba ni depende de si su primer arranque ya se aplicó.
$dataDir = Join-Path $OutDir 'datos'
Remove-Item -LiteralPath $dataDir -Recurse -Force -ErrorAction SilentlyContinue
$mainLog = Join-Path $dataDir 'wterminal\logs\main.log'

$installPages = Invoke-WizardCapture $Installer '' 'instalador' {
    $entry = Get-UninstallEntry
    $entry -and (Test-Path -LiteralPath (Join-Path ([string]$entry.InstallLocation).Trim('"') 'wterminal.exe'))
}
$uninstallKey = Get-UninstallEntry

if (-not $uninstallKey) { throw 'Tras la instalación visible no aparece WTerminal en Programas.' }
$uninstaller = ([string]$uninstallKey.UninstallString).Trim('"')
$installDir = Split-Path -Parent $uninstaller
$exe = Join-Path $installDir 'wterminal.exe'

# La página de componentes deja lo elegido junto al ejecutable.
$firstRunFile = Join-Path $installDir 'first-run.json'
$firstRun = $null
if (Test-Path -LiteralPath $firstRunFile) {
    try {
        $firstRun = Get-Content -LiteralPath $firstRunFile -Raw | ConvertFrom-Json
        Write-Host "first-run.json: version=$($firstRun.version) path=$($firstRun.path) explorer=$($firstRun.explorer)"
        if ($firstRun.version -ne 1 -or $firstRun.path -isnot [bool] -or $firstRun.explorer -isnot [bool] -or $firstRun.settings.agentChat -isnot [bool]) {
            $failures.Add("first-run.json no tiene version 1, la integración y los ajustes: $(Get-Content -LiteralPath $firstRunFile -Raw)")
        }
        if (-not $firstRun.path -or $firstRun.explorer -or -not $firstRun.defaultTerminal) {
            $failures.Add("Se quitó solo la casilla del Explorador y first-run.json dice: $(Get-Content -LiteralPath $firstRunFile -Raw)")
        }
        if ((@($firstRun.install) -join ',') -ne "$pickedId") {
            $failures.Add("Se marcó «$($script:pickedProgram)» y first-run.json dice «$(@($firstRun.install) -join ',')» y no «$pickedId».")
        }
        if ($firstRun.settings.terminalFontFamily -ne 'jetbrains' -or $firstRun.settings.themeId -ne 'silver') {
            $failures.Add("Se eligió «$($script:pickedOption)» y first-run.json dice letra «$($firstRun.settings.terminalFontFamily)» y tema «$($firstRun.settings.themeId)».")
        }
    } catch {
        $failures.Add("first-run.json no es JSON: $($_.Exception.Message)")
    }
} else {
    $failures.Add("No está $firstRunFile tras instalar con la interfaz.")
}

# El primer arranque aplica lo elegido y lo apunta en el registro.
$firstRunLine = 'Primer arranque: lo elegido, aplicado'
$firstRunSeen = $false
$env:LTERMINAL_E2E_TESTING = '1'
$env:LTERMINAL_E2E_APP_DATA_DIR = $dataDir
# Sin esto cambiaba el PATH y CARGO_HOME del usuario por los de `datos` (27-12).
$env:LTERMINAL_E2E_DISABLE_PATH_AUTO = '1'
$app = Start-Process -FilePath $exe -PassThru
Remove-Item Env:LTERMINAL_E2E_TESTING, Env:LTERMINAL_E2E_APP_DATA_DIR, Env:LTERMINAL_E2E_DISABLE_PATH_AUTO
$deadline = (Get-Date).AddSeconds(90)
while (-not $firstRunSeen -and (Get-Date) -lt $deadline) {
    Start-Sleep -Milliseconds 500
    if (-not (Test-Path -LiteralPath $mainLog)) { continue }
    $stream = [System.IO.File]::Open($mainLog, 'Open', 'Read', 'ReadWrite')
    try { $text = (New-Object System.IO.StreamReader($stream, [System.Text.Encoding]::UTF8)).ReadToEnd() } finally { $stream.Dispose() }
    $firstRunSeen = $text.Contains($firstRunLine)
}
if ($firstRunSeen) { Write-Host "Registro: «$firstRunLine»." }
else { $failures.Add("En 90 s no apareció «$firstRunLine» en $mainLog.") }
$savedFont = try { (Get-Content -LiteralPath (Join-Path $dataDir 'wterminal\settings.json') -Raw -Encoding UTF8 | ConvertFrom-Json).terminalFontFamily } catch { "$_" }
if ($savedFont -ne 'jetbrains') { $failures.Add("La letra elegida en el instalador no llegó a los ajustes: «$savedFont».") }

# Cerrar la app antes de desinstalar.
foreach ($id in (Get-ProcessTreeIds $app.Id)) { Stop-Process -Id $id -Force -ErrorAction SilentlyContinue }
Start-Sleep -Seconds 1

# Lo que el desinstalador va a enseñar: el mismo informe que pide él.
$reportFile = Join-Path $OutDir 'uninstall-report.ini'
Remove-Item -LiteralPath $reportFile -Force -ErrorAction SilentlyContinue
$reportRun = Start-Process -FilePath $exe -ArgumentList @('--wterminal-uninstall-report', "`"$reportFile`"") -Wait -PassThru
$report = $null
if ($reportRun.ExitCode -eq 0 -and (Test-Path -LiteralPath $reportFile)) {
    $report = Read-UninstallReport $reportFile
    Write-Host "Informe: datos=$($report.data.label) carpeta propia=$($report.store.path) borrable=$($report.store.deletable) programas=$($report.programs.count)"
} else {
    $failures.Add("--wterminal-uninstall-report terminó con $($reportRun.ExitCode) y sin informe.")
}

# _?= hace que el desinstalador corra en su sitio y no se copie a %TEMP%:
# así su proceso es el que se sigue y no termina antes de tiempo.
$uninstallPages = Invoke-WizardCapture $uninstaller "_?=$installDir" 'desinstalador' {
    -not (Test-Path -LiteralPath (Join-Path $installDir 'wterminal.exe'))
}

# Lo que ofrece cada asistente: en el instalador, los grupos y sus programas; en
# el desinstalador, los datos con su tamaño y lo que diga el informe.
$shown = @{}
foreach ($wizard in 'instalador', 'desinstalador') {
    $shown[$wizard] = @($script:components | Where-Object { $_.wizard -eq $wizard } | ForEach-Object { $_.text })
}
# Cada línea de las listas generadas es una fila; los nombres que no se traducen
# se buscan uno a uno.
$lists = Join-Path $PSScriptRoot '..\src-tauri\windows\installer'
$declared = @(Get-Content -LiteralPath (Join-Path $lists 'settings.nsh'), (Join-Path $lists 'programs.nsh') -Encoding UTF8 | Where-Object { $_ -match '^\s+!insertmacro \$\{(DO|CHOICE|OPEN)\} .*"$' })
if ($shown.instalador.Count -lt $declared.Count) { $failures.Add("La página de componentes enseña $($shown.instalador.Count) filas y las listas traen $($declared.Count).") }
foreach ($line in $declared) {
    # Nombre y explicación, las dos últimas cadenas.
    $name = $line -replace '^.*? "([^"]+)" "(?:[^"]|\$\\")*"$', '$1'
    if ($name -notmatch '\$\(' -and $shown.instalador -notcontains $name) { $failures.Add("La página de componentes no ofrece «$name».") }
}
if ($script:integration.Count -ne 8 -or $script:integration -contains '') { $failures.Add("La página de integración no explica sus cuatro casillas: $($script:integration -join ' | ')") }
if ($script:adminWithoutDefault) { $failures.Add('Sin la terminal predeterminada se siguen ofreciendo las consolas de administrador.') }
foreach ($told in $script:explained) {
    if (-not $told.about -or $told.about -eq $told.item) { $failures.Add("«$($told.item)» no dice qué hace.") }
    if ($told.item -eq $script:pickedProgram -and $told.count -notmatch ': 1$') { $failures.Add("Con un programa marcado, el recuadro dice «$($told.count)».") }
}
# De un desplegable solo queda marcada la opción elegida (casilla: 2 es marcada).
$at = [Array]::FindIndex([object[]]$script:afterPick, [Predicate[object]] { param($row) $row.Text -eq $script:pickedOption })
if ($at -lt 0) { $failures.Add("La página de componentes no ofrece «$($script:pickedOption)».") }
else {
    $first = $at; while ($first -gt 0 -and $script:afterPick[$first - 1].Depth -eq $script:afterPick[$at].Depth) { $first-- }
    $last = $at; while ($last + 1 -lt $script:afterPick.Count -and $script:afterPick[$last + 1].Depth -eq $script:afterPick[$at].Depth) { $last++ }
    $ticked = @($script:afterPick[$first..$last] | Where-Object { $_.Check -eq 2 } | ForEach-Object { $_.Text })
    if (($ticked -join ',') -ne $script:pickedOption) { $failures.Add("Al elegir «$($script:pickedOption)» quedaron marcadas: $($ticked -join ', ').") }
}
foreach ($internal in 'EarlyChecks', 'WebView2', 'Install', '-Install') {
    if ($shown.instalador -contains $internal) { $failures.Add("La página de componentes enseña la sección interna «$internal».") }
}
foreach ($internal in 'Uninstall', 'un.WTerminal', 'WTerminal') {
    if ($shown.desinstalador -contains $internal) { $failures.Add("El desinstalador enseña la sección interna «$internal».") }
}
if ($report) {
    $expected = @("($($report.data.label))") + @(if ($report.items) { $report.items.Values })
    for ($i = 0; $i -lt [int]$report.programs.count; $i++) { $expected += $report.programs["label$i"] }
    foreach ($text in $expected) {
        # El tamaño puede cambiar entre los dos informes: se compara el nombre.
        $name = if ($text.StartsWith('(')) { $text } else { $text -replace ' \([^()]*\)$', '' }
        if (-not ($shown.desinstalador | Where-Object { $_.Contains($name) })) { $failures.Add("El desinstalador no ofrece «$text»: $($shown.desinstalador -join ' | ')") }
    }
    if ($report.store.deletable -ne '1') {
        Write-Host "La carpeta propia ($($report.store.path)) no es borrable en este equipo: el desinstalador no la ofrece."
    } elseif (-not (Test-Path -LiteralPath $report.store.path)) {
        $failures.Add("Sin marcar nada, desinstalar se llevó la carpeta propia: $($report.store.path).")
    }
}

# Con _?= el desinstalador no se borra a sí mismo: se quita la carpeta vacía.
# first-run.json ya lo tiene que haber quitado el desinstalador.
if (Test-Path -LiteralPath $firstRunFile) { $failures.Add("El desinstalador dejó $firstRunFile.") }
# Nada del usuario puede apuntar a la carpeta borrada, tampoco con otra copia de
# WTerminal registrada (el PATH, los menús, «Abrir con» y su ficha). MuiCache es
# la lista de nombres que se guarda Windows.
foreach ($key in 'HKCU\Environment', 'HKCU\Software\WTerminal', 'HKCU\Software\Classes') {
    $place = ''
    foreach ($line in (& reg.exe query $key /s /d /f $installDir 2>$null)) {
        if ($line -match '^HKEY_') { $place = $line }
        elseif ($line -match '^\s+\S' -and $place -notmatch 'MuiCache') { $failures.Add("El desinstalador dejó algo que apunta a $installDir en ${place}: $($line.Trim())") }
    }
}
Remove-Item -LiteralPath $installDir -Recurse -Force -ErrorAction SilentlyContinue
@{
    installer = $Installer
    installPages = $installPages
    uninstallPages = $uninstallPages
    firstRun = $firstRun
    firstRunLogSeen = $firstRunSeen
    report = $report
    components = $script:components
    failures = $failures
} | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $OutDir 'pages.json') -Encoding UTF8
Write-Host "Instalador: $installPages páginas; desinstalador: $uninstallPages páginas."
if ($failures.Count) {
    $failures | ForEach-Object { Write-Host "FALLO: $_" }
    throw "La pasada visible del instalador tiene $($failures.Count) fallos."
}
