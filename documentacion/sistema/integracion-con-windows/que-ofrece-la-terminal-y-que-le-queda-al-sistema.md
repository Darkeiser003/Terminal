# WTerminal · Qué ofrece la terminal y qué le queda al sistema

[WTerminal](../../../README.md) › [Documentación](../../README.md) › [Sistema e integración](../README.md) › [Integración con Windows](README.md)

## 1. Qué ofrece la terminal y qué le queda al sistema

| Pieza | La terminal (hecho, en este repositorio) | La parte de Windows (pendiente) |
|---|---|---|
| Perfil `.ps1` propio | `wterminal-profile.ps1` en la carpeta de datos, con `Open-WTerminal` e `Invoke-WTerminalScript`. El `profile.ps1` del usuario solo lleva, dentro del bloque «WTerminal», la línea que lo carga (protegida con `Test-Path`). Se activa una vez por usuario con los recomendados y se apaga en Ajustes › Programas › PowerShell («Perfil .ps1 de WTerminal»). `wterminal integration ps-profile --print` lo imprime | Opcional: cargarlo también en el perfil de todos los usuarios (`$PSHOME\profile.ps1`) de la imagen |
| Pestañas desde otros programas | La línea de órdenes estable (`wterminal open\|run\|edit\|ping`), la tubería de control de la ventana abierta y `wterminal://` | Usarlo: ningún cambio en la terminal |
| Terminal predeterminada (traspaso de consolas) | Recibe consolas ya creadas: `wterminal adopt` / acción `adopt` (las tuberías VT de entrada, salida y señales), las pinta en una pestaña, le manda el tamaño con el formato de conpty y la pestaña acaba con su programa. `wterminal handoff-launch` es el lado del sistema hecho en pequeño. Probado con una pseudoconsola de verdad (Rust y E2E) | Hacer que Windows le mande las consolas: un servidor COM de `ITerminalHandoff` que reenvía a `adopt`, o su propio host de consola (pasos en el punto 5) |
| Asociaciones de scripts | `.bat`, `.cmd`, `.ps1`, `.py`, `.sh` y `.mysh`: «Ejecutar en WTerminal», «Abrir con WTerminal» y «Doble clic ejecuta en WTerminal», cada uno por separado. `.mysh` usa `scriptRunCommands` (`mysh=mysh {file}`) | Instalar el intérprete de `.mysh` si existe; nada más |
| Explorador y buscador | «Abrir con WTerminal» (carpetas, fondo, archivos), «Abrir WTerminal aquí como administrador» con escudo y UAC, nueva pestaña en la ventana abierta (`externalOpenTarget`), «Terminal (WTerminal)» en el menú Inicio y `terminal.exe` en Win+R | Nada |

---

[La línea de órdenes →](la-linea-de-ordenes.md)
