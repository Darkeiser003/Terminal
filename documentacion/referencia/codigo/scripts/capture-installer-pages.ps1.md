# `scripts/capture-installer-pages.ps1`

[Documentación](../../../README.md) › [Referencia del código](../README.md) › `scripts/capture-installer-pages.ps1`

**Qué es** (del [mapa del código](../../../arquitectura/mapa-del-codigo/README.md)): Pasada visible del instalador y del desinstalador NSIS: se eleva si hace falta, avanza cada página con su botón por defecto (id 1) y guarda una captura PNG por página en la carpeta indicada, más `pages.json`. Complementa la instalación silenciosa de `test-installer.mjs`.

*PowerShell · 364 líneas*

## Funciones

| Nombre | Tipo | Qué hace |
|---|---|---|
| `Get-ProcessTreeIds` | función | — |
| `Save-WindowCapture` | función | — |
| `Push-NextButton` | función | Pulsa el botón por defecto de la página (id 1 en NSIS: Siguiente, Instalar, Desinstalar, Terminar) en cuanto está activo. |
| `Invoke-WizardCapture` | función | — |
| `Get-UninstallEntry` | función | — |
| `Read-UninstallReport` | función | Lee el informe INI que da la app al desinstalador (UTF-16 con BOM). |
