# WTerminal · Explorador, buscador y asociaciones

[WTerminal](../../../README.md) › [Documentación](../../README.md) › [Sistema e integración](../README.md) › [Integración con Windows](README.md)

## 6. Explorador, buscador y asociaciones

`platform/windows_shell_extras.rs` y, para los menús de siempre,
`platform/windows_integration.rs`:

| Elemento | Dónde se registra | Orden |
|---|---|---|
| «Abrir con WTerminal» (carpeta, fondo, archivo) | `HKCU\Software\Classes\Directory\shell\WTerminal`, `…\Directory\Background\shell\WTerminal`, `…\*\shell\WTerminal` | `"wterminal.exe" "--open-path" "%V"` (`%1` en archivos) |
| «Abrir WTerminal aquí como administrador» (`admin-menu`) | `…\Directory\shell\WTerminal.Admin`, `…\Directory\Background\shell\WTerminal.Admin`, con `HasLUAShield` | `"wterminal.exe" open --admin --cwd "%V"` |
| «Ejecutar en WTerminal» (`assoc.<ext>.run`) | `HKCU\Software\Classes\SystemFileAssociations\.<ext>\shell\WTerminal.Run` | `"wterminal.exe" run "%1"` |
| «Abrir con WTerminal» de un script (`assoc.<ext>.open`) | `…\SystemFileAssociations\.<ext>\shell\WTerminal.Open` | `"wterminal.exe" edit "%1"` |
| «Doble clic ejecuta en WTerminal» (`assoc.<ext>.default`) | El verbo predeterminado del tipo de archivo que manda (`HKCU\Software\Classes\<ProgID>\shell` = `WTerminal.Run`); lo que había se guarda en `HKCU\Software\WTerminal\WindowsIntegration` (`PreviousDefaultVerb.<ext>`) y se devuelve al apagarlo. Sin tipo de archivo (`.mysh`), uno propio: `WTerminal.Script.<ext>` | `"wterminal.exe" run "%1"` |
| «terminal» en el buscador (`search`) | `%APPDATA%\Microsoft\Windows\Start Menu\Programs\WTerminal.lnk` (si la versión instalada no tiene ya su `WTerminal.lnk` para todos en `%ProgramData%`, para que no salga dos veces) y `HKCU\…\App Paths\terminal.exe` (Win+R) | Abre WTerminal |

- Los nombres son solo el del programa (13-12, Romen: «que salga WTerminal,
  no Terminal, no paréntesis»): el menú dice «Abrir WTerminal aquí como
  administrador» y el acceso del menú Inicio se llama «WTerminal». Al
  actualizar, el acceso viejo «Terminal (WTerminal).lnk» se borra
  (`LEGACY_SEARCH_SHORTCUTS`) y el verbo se reescribe con el nombre nuevo.
  Escribir «terminal» en Win+R sigue abriendo WTerminal (`terminal.exe` en App
  Paths); el buscador de Inicio lo encuentra por «WTerminal».
- Las extensiones son `bat`, `cmd`, `ps1`, `py`, `sh` y `mysh`. De fábrica
  (una vez por usuario, `ExtrasDefaults`, y solo si no se apagaron los menús)
  se encienden «Abrir WTerminal aquí como administrador», el buscador y, en
  **todas, también `.mysh`**, los dos verbos del menú **y el doble clic**
  (13-12, Romen: «habilitar el doble clic para los scripts… ¿por qué no lo
  ponemos de fábrica?»). `.mysh` es la extensión reservada para la shell propia:
  su orden es `mysh {file}` (`scriptRunCommands`) y, mientras no exista el
  intérprete, la pestaña lo dice. Quien ya tenía la versión 1 de lo de fábrica
  (11-12) pasa a la 2 una sola vez: el doble clic se enciende solo en las
  extensiones que siguen con «Ejecutar en WTerminal» y donde Windows lo deja
  cambiar; lo que el usuario apagó se respeta.
- **Sin elección en «Abrir con › Siempre» Windows pregunta** (15-12, Romen:
  «si hago doble clic me pregunta qué quiero usar»): con otras apps en
  `HKCR.<ext>OpenWithProgids` (VS Code, Cursor, Zed…) y sin
  `FileExts.<ext>UserChoice`, Windows resuelve la extensión como `Unknown`
  y saca «¿Cómo quieres abrir este archivo?» sin mirar el verbo
  predeterminado (`.bat` no tiene esas apps y por eso funcionaba). Al
  encender el doble clic, si no hay elección, WTerminal la escribe como
  Windows: `ProgId` = el tipo de archivo de la extensión (`sh_auto_file`,
  `Microsoft.PowerShellScript.1`…) y su `Hash`
  (`platform/user_choice_hash.rs`: MD5 y el hash de Windows sobre la
  extensión, el SID, el ProgID, el minuto de escritura de la clave y un texto
  fijo de `shell32.dll`); lo apunta en `WrittenUserChoice.<ext>` y, al
  apagarlo, quita solo la que escribió. Avisa al Explorador
  (`SHChangeNotify(SHCNE_ASSOCCHANGED)`). La versión 3 de lo de fábrica la
  escribe una vez donde el doble clic ya estaba encendido. Probado en la VM
  (Windows 11 24H2): `.sh` y `.ps1` pasan de abrir el selector a
  `wterminal.exe run "<archivo>"`.
- Si el usuario eligió otra aplicación en «Abrir con › Siempre» para una
  extensión (UserChoice con una aplicación suelta), Windows no deja cambiar su
  doble clic por programa: Ajustes deja la casilla bloqueada y lo explica.
- «Nueva pestaña en la ventana abierta» es lo de fábrica para todo lo de
  fuera (`externalOpenTarget = "tab"`); con `window`, cada uno en su ventana.
- Desinstalar quita todo esto y devuelve los doble clic
  (`windows_shell_extras::uninstall_cleanup`, desde `uninstall_cleanup`),
  salvo que lo registrara otra copia de WTerminal que sigue existiendo. En
  ese caso se queda lo de la otra copia, pero se quita igual lo que apunta a
  la que se desinstala (menús, verbos, doble clic, `terminal.exe` y
  `wterminal://` cuya orden lanza ese ejecutable,
  `uninstall_cleanup_pointing_to` y `command_points_to`): cada copia enciende
  lo suyo, y antes quedaban verbos apuntando a un ejecutable borrado.

---

[← Terminal predeterminada: el traspaso de consolas](terminal-predeterminada-el-traspaso-de-consolas.md) · [Pruebas →](pruebas.md)
