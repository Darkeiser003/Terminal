# WTerminal · Instalador modular

[WTerminal](../../../README.md) › [Documentación](../../README.md) › [Guía de uso](../README.md) › [Instalación](README.md)

## 3. Instalador modular

El asistente usa una plantilla propia,
`src-tauri/windows/installer/installer.nsi`: la de Tauri 2.11.5 con tres
cambios marcados con «WTerminal:» (al actualizar la CLI de Tauri hay que volver
a partir de la suya).

- Tras elegir la carpeta, una página de **componentes** deja elegir **WTerminal
  en el PATH** y **«Abrir con WTerminal» en el Explorador con los enlaces
  `wterminal://`**, las dos marcadas. Lo elegido queda en `first-run.json`
  junto al ejecutable (`hooks.nsh`), y cada usuario lo aplica una vez en su
  primer arranque (`platform::first_run::apply`, antes de añadirse al PATH de
  fábrica).
- Una tercera casilla, **WTerminal como terminal predeterminada de Windows**
  (15-12), también **marcada**: cmd, PowerShell y las demás consolas se abren
  en una pestaña de WTerminal ([el traspaso de
  consolas](../../sistema/integracion-con-windows/terminal-predeterminada-el-traspaso-de-consolas.md)).
  Lo del usuario lo aplica el primer arranque (`defaultTerminal` en
  `first-run.json`); las consolas de administrador las registra el propio
  instalador, que ya está elevado (`integration set default-terminal-admin
  on`). Al contrario que el PATH y los menús, **de fábrica está apagada**: en
  silencio, en el portable y en la carpeta no se enciende sola (las consolas
  de la build acabarían en pestañas). Se cambia en Ajustes y desinstalar la
  quita, devolviendo lo que había.
- El instalador lleva también `WTerminalHandoffProxy.dll`, el proxy COM del
  traspaso (`hooks.nsh`, fuera de los recursos de Tauri porque la build
  cruzada desde Linux no lo puede compilar), y el desinstalador lo borra.
- **Actualizar con la terminal predeterminada encendida** (16-12): antes de
  copiar, el instalador la aparta (y la devuelve al terminar) y lo que una
  consola tenga en uso (`OpenConsole.exe`, el proxy, `conpty.dll`) pasa a
  `.old`, que se borra al reiniciar, con una copia libre en su sitio. Antes
  salía «Error abriendo archivo para escritura» sobre `OpenConsole.exe`.
- Shells, sugerencias, paquetes y LTools no van en el instalador: se instalan
  desde la propia WTerminal, en una pestaña visible.
- En silencio (`/S`), en pasivo (`/P`) o al actualizar no hay página ni
  `first-run.json`: queda lo de fábrica, y la suite del instalador no cambia.
  De fábrica van **las dos cosas** (desde el 04-12; antes los menús del
  Explorador venían apagados y una instalación silenciosa los dejaba sin
  poner). Al arrancar, `windows_integration::ensure_default_enabled` registra
  los menús «Abrir con WTerminal», App Paths y `wterminal://` en HKCU si no
  hay nada registrado (tampoco de otra copia, que se queda como está) y nadie
  los ha apagado. Apagarlos en Ajustes o desmarcar su casilla del instalador
  se apunta en `HKCU\Software\WTerminal\WindowsIntegration` (`AutoEnable`) y ya
  no vuelven solos; desinstalar borra esa preferencia, como la del PATH. Las
  E2E y el smoke de la build nunca registran su ejecutable temporal.
- El **desinstalador** pregunta antes a `wterminal.exe
  --wterminal-uninstall-report` cuánto ocupan los datos y la carpeta propia.
  Ofrece dos casillas con su tamaño: **Borrar los datos de la aplicación** y
  **Borrar la carpeta propia** (cachés, herramientas y programas instalados
  desde WTerminal).
- La segunda casilla solo sale si la carpeta propia es la de fábrica o lleva
  la marca `LEEME-carpeta-propia-WTerminal.txt`, que WTerminal deja solo en
  una raíz que crea él (no existía o estaba vacía) y nunca en una raíz de
  disco (`toolchain_store::prepare_root`).
  Una carpeta elegida a mano que no sea suya (una raíz de disco, una carpeta
  con otras cosas) nunca se ofrece borrar.
- Lo que ocupa la carpeta propia solo se mide si sale su casilla
  (`first_run::measure_plan`): en la VM, una carpeta propia de 185 GB que no
  se podía borrar (llevaba `docker` y `wsl`) dejaba el desinstalador sin
  enseñar nada durante minutos mientras la medía. Aun saliendo, la medida se
  corta a los 15 s (`MEASURE_BUDGET`). Entonces la casilla dice lo contado
  como mínimo, «≥ 120.3 GB», sin palabras para que valga en cualquier idioma,
  y el informe lleva `partial=1`.
- `scripts/capture-installer-pages.ps1` recorre de forma visible el
  instalador y el desinstalador, y comprueba entre medias `first-run.json`,
  la línea del primer arranque en el registro, las casillas del
  desinstalador con los tamaños del informe y que al desinstalar se va
  `first-run.json`.

Al desinstalar, el propio `wterminal.exe`
(`--wterminal-uninstall-cleanup`, `platform::uninstall_cleanup`) deshace lo que
registró en el perfil del usuario: su carpeta del PATH de HKCU, los menús «Abrir
con WTerminal», App Paths, el protocolo `wterminal://` y la marca RUNASADMIN;
antes quedaban apuntando a un ejecutable borrado. Las `bin` de herramientas que
añadió al PATH y sus variables (`CARGO_HOME`, `RUSTUP_HOME`, `PYTHONUSERBASE`…)
se quitan solo si apuntan a algo que el desinstalador va a borrar o que ya no
existe (`path_integration::survives_uninstall`). Con **Borrar la carpeta propia**
marcada, el gancho pasa `--wterminal-delete-store` y se quitan las de las
subcarpetas que se borran (`first_run::store_deletions`, el mismo plan del
informe). Sin marcarla, o en silencio (`/S`), se quedan todas: las toolchains
siguen en la carpeta propia y Rust tiene que seguir funcionando fuera de
WTerminal. Antes se quitaban siempre y había que volver a abrir WTerminal
(29-11, VM nueva). Lo que se queda sigue apuntado como propio en
`HKCU\Software\WTerminal\PathIntegration`, para que una reinstalación lo
reconozca y una desinstalación que borre la carpeta propia lo quite. Lo que registró otra copia que sigue existiendo (un portable
junto a la instalada) se queda como está; lo que apunta a la copia que se
desinstala (sus menús, verbos y doble clic) se quita igual. La casilla **Borrar los datos de la aplicación** borra
además `%APPDATA%\wterminal` (ajustes y registros) y `%LOCALAPPDATA%\WTerminal`
(perfil de Clink y caché del portable) **menos** la carpeta propia de fábrica
(`entornos`), que solo se borra con su propia casilla. En una actualización (`/UPDATE`) no se
deshace nada (`src-tauri/windows/installer/hooks.nsh`).
`scripts/capture-installer-pages.ps1` recorre el asistente de forma visible y
captura cada página del instalador y del desinstalador.

---

[← Windows instalable](windows-instalable.md) · [Linux →](linux.md)
