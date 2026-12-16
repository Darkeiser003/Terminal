# WTerminal · Terminal predeterminada: el traspaso de consolas

[WTerminal](../../../README.md) › [Documentación](../../README.md) › [Sistema e integración](../README.md) › [Integración con Windows](README.md)

## 5. Terminal predeterminada: el traspaso de consolas

**Qué hace (15-12).** WTerminal puede ser la terminal predeterminada de
Windows: las consolas nuevas (cmd desde Ejecutar, doble clic en un `.exe` de
consola, un `.bat`, PowerShell, python sin ventana) se abren en una pestaña de
WTerminal en vez de en la ventana clásica. Funciona en cualquier Windows 11
22H2 (build 22621) o posterior, no solo en WinSlim.

| Dónde | Qué |
|---|---|
| Ajustes › Sistema › Integración de Windows › Terminal predeterminada | «Abrir las consolas de Windows en WTerminal», «También las consolas de administrador» (UAC) y «Banner de WTerminal en las shells traspasadas» |
| `:default-terminal [on\|off \| admin on\|off \| banner on\|off \| open]` | lo mismo desde la pestaña; sin nada, el estado |
| `wterminal integration set default-terminal\|default-terminal-admin\|default-terminal-banner on\|off` | lo mismo desde fuera |
| Instalador | la casilla «WTerminal como terminal predeterminada de Windows», **marcada**: la aplica el primer arranque (`first-run.json`, `defaultTerminal`); las consolas de administrador las registra el propio instalador, que ya está elevado |
| Instalación silenciosa (`/S`), carpeta y portable | **apagada** hasta que se encienda en Ajustes (la build instala con `/S`: encendida, sus consolas acabarían en pestañas) |

**Pon y quita.** Al encenderlo se guarda lo que había en `%%Startup`
(`HKCU\Software\WTerminal\Handoff`, `PreviousDelegationConsole` y
`PreviousDelegationTerminal`) y al apagarlo vuelve exactamente eso. Lo que se
registra y no era de nadie se borra; un proxy que otro tenía en esas interfaces
se guarda y se devuelve. Desinstalar lo quita todo (`uninstall_cleanup`), salvo
que lo registrara otra copia de WTerminal que sigue existiendo.

**Actualizar con ella encendida (16-12).** Las consolas traspasadas corren en
el `OpenConsole.exe` de la carpeta de WTerminal y cargan su proxy, así que el
instalador no podía copiar encima («Error abriendo archivo para escritura»).
Ahora (`hooks.nsh`, `NSIS_HOOK_PREINSTALL`): si `%%Startup` apunta a WTerminal,
lo aparta mientras copia y lo devuelve al terminar (apuntado también en
`HKCU\Software\WTerminal\Handoff`, `InstallSuspended*`: si la instalación se
cancela o falla, WTerminal lo repone al arrancar); y lo que esté en uso
(`OpenConsole.exe`, el proxy, `conpty.dll`) pasa a `.old` (se borra al
reiniciar) dejando en su sitio una copia libre, así que cancelar nunca deja la
copia instalada sin él. Las **builds** hacen lo mismo:
`windows/default-terminal-suspend.ps1` la apaga al empezar (con `integration
set default-terminal off`, que devuelve lo que había) y la repone al terminar,
también las consolas de administrador; quien la aparta es quien la repone, y
lo apuntado sobrevive a un corte o un reinicio.

**Lo que no se traspasa.** Los programas lanzados ocultos (`SW_HIDE`,
`CreateNoWindow`: Windows ni llama al servidor). Las consolas de
administrador, salvo con «También las de administrador», y entonces solo a una
WTerminal elevada (nunca una consola elevada a una WTerminal sin elevar). Si
algo falla, el servidor devuelve un error y Windows sigue con su consola.

**Con Windows Terminal instalado** funciona igual, con dos diferencias que
Ajustes avisa: Windows usa el OpenConsole de Windows Terminal (su paquete
reclama el mismo CLSID y gana a HKCU), así que su versión la decide Windows
Terminal; y elegir otra terminal en Configuración › Sistema › Para
programadores › Terminal sobrescribe `%%Startup` y lo desactiva. Sin Windows
Terminal se usa el OpenConsole que lleva WTerminal.

**El banner en las consolas traspasadas.** WTerminal no puede anteponerlo
desde fuera: OpenConsole coloca parte de su salida con posiciones absolutas y
lo pisaría. Lo imprime la propia shell (`platform/handoff_banner.rs`):

1. Al adoptar una consola, WTerminal deja una marca de un minuto
   (`%LOCALAPPDATA%\WTerminal\handoff\<pid>.pending`).
2. Cada shell lleva un paso al arrancar que solo mira si hay marcas: el AutoRun
   de cmd (al final, después de Clink, con `start /b /wait`), `profile.ps1` de
   Windows PowerShell (solo si su política deja cargar perfiles; de fábrica es
   Restricted) y de PowerShell 7, `.bashrc`/`.zshrc`/`config.fish` de Git
   Bash, MSYS2 y Cygwin y de cada distro de WSL, `config.nu`, `.xonshrc` y
   `rc.elv`. Cada paso va entre marcas y quitarlo deja el archivo como estaba
   (un archivo que creó WTerminal y solo tenía el paso se borra).
3. Con marca, `wterminal banner --if-adopted --label <shell>` comprueba que
   esa consola es la adoptada (el PID de la marca está entre los procesos de la
   consola, `GetConsoleProcessList`), borra la marca, limpia la pantalla y
   escribe el banner con el tamaño de la consola.

Los programas que no son shells no llevan banner, como las pestañas de REPL.
La preferencia es `handoffBanner` (de fábrica encendida) y además manda
`showSystemBanner`. Al arrancar, WTerminal repone el paso si alguien lo quitó
(Clink puede reescribir el AutoRun).

### Cómo funciona por dentro

**Cómo lo hace Windows 11.** Cuando un programa de consola arranca sin
terminal, Windows arranca el host de consola de la bandeja (`conhost.exe`).
Este mira `HKCU\Console\%%Startup`, valores `DelegationConsole` y
`DelegationTerminal` (texto, un CLSID cada uno):

| Valores | Qué es |
|---|---|
| `{00000000-0000-0000-0000-000000000000}` | Que decida Windows |
| `{B23D10C0-E52E-411E-9D5B-C09FDF709C7D}` | La consola de Windows (conhost), sin traspaso |
| `{2EACA947-7F5F-4CFA-BA87-8F7FBEEFBE69}` / `{E12CFF52-A866-4C77-9A90-F570A7AA2C6B}` | Windows Terminal: su OpenConsole y su ventana |
| `{1F9F2BF5-5BC3-4F17-B0E6-912413F1F451}` / `{051F34EE-C1FD-4B19-AF75-9BA54648434C}` | La build de desarrollo de Windows Terminal |
| `{2EACA947-…}` / `{FB6CF8B7-76B0-4848-84AC-E1F9FA8EF834}` | WTerminal: un OpenConsole y su servidor de traspaso |

Con otro valor, conhost crea por COM el `DelegationConsole` y le pasa la
consola (`IConsoleHandoff::EstablishHandoff`, IID
`E686C757-9A35-4A1C-B3CE-0BCC8B5C69F4`). Ese host (OpenConsole) crea por COM
el `DelegationTerminal` y le pasa las tuberías VT con
`ITerminalHandoff3::EstablishPtyHandoff` (IID
`6F23DA90-15C5-4203-9DB0-64E73F1B1B00`): devuelve `in` y `out` (la terminal
crea las tuberías) y recibe `signal`, `reference`, `server` y `client`, y un
`TERMINAL_STARTUP_INFO` (título, icono, posición, tamaño, `wShowWindow`). Los
valores salen del código de Windows Terminal (`src/host/proxy/*.idl`,
`src/propslib/DelegationConfig.hpp`, MIT).

**Las tres piezas de WTerminal:**

| Pieza | Qué es | Dónde |
|---|---|---|
| OpenConsole (`DelegationConsole`) | El de Microsoft que ya lleva WTerminal (paquete ConPTY 1.24, CLSID `{2EACA947-…}`) | junto a `wterminal.exe` (el portable de un solo archivo lo saca a su caché) |
| Proxy COM | `WTerminalHandoffProxy.dll` (CLSID `{A0492297-23F5-48F3-B042-6575BECF34E2}`): las interfaces pasan handles entre procesos (`system_handle`) y sin su proxy la llamada falla. Lo compila `scripts/build-handoff-proxy.mjs` (MIDL + MSVC) desde `src-tauri/handoff/handoff.idl` | junto a `wterminal.exe`; en la build cruzada desde Linux no hay MIDL (y MinGW no tiene los tipos NDR64): la opción sale «no disponible» |
| Servidor de traspaso (`DelegationTerminal`) | `wterminal.exe handoff-server` (COM añade `-Embedding`), CLSID `{FB6CF8B7-76B0-4848-84AC-E1F9FA8EF834}`, `platform/windows/handoff_server.rs` | el propio ejecutable |

Se registran en `HKCU\Software\Classes` (sin administrador; los procesos
elevados lo ignoran, así que una consola de administrador nunca llega) y, con
«También las de administrador», en `HKLM\SOFTWARE\Classes`
(`platform/default_terminal.rs`).

**El servidor, paso a paso.** Un proceso por consola (`REGCLS_SINGLEUSE`):

1. Si el programa se lanzó oculto, o el cliente y el servidor no tienen el
   mismo nivel (elevado o no), no traspasa.
2. Crea las tuberías `in`/`out` de un solo uso, solo del usuario y locales
   (`control_pipe::create_handoff_pipe`).
3. Lanza `wterminal adopt --start` con `signal` y `reference` heredados: con
   una WTerminal abierta, los copia dentro de ella (`ping` da su PID) y le
   manda la consola; sin ninguna, esa copia abre la ventana con la consola
   como **única** pestaña (`Dispatch::StartWindowAdopt`, sin la shell de
   siempre al lado). Elevado, todo esto va a la WTerminal elevada (tubería
   `.admin`) o abre una, sin otro UAC.
4. Espera a que WTerminal conecte las tuberías y se las devuelve a
   OpenConsole. No se queda en medio: en cuanto COM suelta el objeto, termina.

**Lo que hace WTerminal al recibirla (`terminal/handoff.rs`, `pty::adopt`,
`TabManager::create_adopted_tab`):** abre una pestaña cuya sesión son esas
tuberías, sin shell de WTerminal detrás (ni alias ni script de inicio), con el
ancho exacto:

| Campo de `adopt` | Qué es |
|---|---|
| `input` | Donde WTerminal escribe lo que se teclea (entrada VT de la consola). `\\.\pipe\…` (WTerminal la abre para escribir) o `handle:<n>` |
| `output` | De donde WTerminal lee lo que pinta la consola (salida VT). Igual |
| `signal` | Opcional. La tubería de señales de conpty: WTerminal escribe ahí el tamaño de la pestaña al abrirla y cada vez que cambia |
| `reference` | Opcional. Un handle que mantiene viva la sesión; se cierra al cerrar la pestaña |
| `clientPid` | Opcional. El proceso cliente: la pestaña termina cuando él termina (y con su código). Sin él, cuando la consola cierra la salida |
| `title`, `cwd` | Nombre y carpeta de la pestaña (conhost manda la ruta del `.exe`: se usa su nombre) |

- **Tuberías o handles.** `\\.\pipe\…` es lo más fácil desde otro proceso:
  WTerminal las abre como cliente con `SECURITY_IDENTIFICATION` **antes de
  contestar**. `handle:<n>` es un handle ya duplicado dentro del proceso de
  WTerminal (o, con `--start`, del que llama, y entonces `adopt` lo copia):
  pasa a ser de WTerminal, que le quita la herencia para que no se cuele en
  sus shells y la consola se cierre al cerrar la pestaña.
- **Señal de tamaño.** El formato de `ResizePseudoConsole`: tres `unsigned
  short` en little-endian, `PTY_SIGNAL_RESIZE_WINDOW` (8), columnas y filas.
- **Al empezar.** OpenConsole pregunta los atributos del terminal (`ESC[c`) y
  no pinta hasta que se le contesta; la pestaña lo contesta
  (`take_startup_probes`). No pregunta por el cursor y coloca parte de su
  salida con posiciones absolutas (`ESC[8;1H`): por eso el banner lo imprime
  la shell.
- **Al cerrar la pestaña** se sueltan las tuberías y la consola cierra a sus
  clientes.

**Probarlo sin tocar el sistema:** con WTerminal abierta,
`wterminal handoff-launch -- cmd.exe /k` abre una pestaña «cmd.exe» que es una
pseudoconsola creada fuera de WTerminal (`PseudoConsoleHost`): el lado de la
terminal, sin COM ni `%%Startup`.

**Y aparte, siempre:** los scripts (doble clic en `.bat`, `.cmd`, `.ps1`,
`.py`, `.sh`) y las carpetas se abren en WTerminal con los verbos y el doble
clic del punto 6, y cualquier programa puede usar `wterminal open|run`. El
**sudo de Windows** está en el mismo bloque de Ajustes: su estado
(`windows_sudo_status`), «Activar sudo en línea» (`windows_sudo_enable`) y
«Desactivar sudo de Windows» (`windows_sudo_disable`).

---

[← Elevación: siempre con el UAC](elevacion-siempre-con-el-uac.md) · [Explorador, buscador y asociaciones →](explorador-buscador-y-asociaciones.md)
