# WTerminal · Resumen al final de la build

[WTerminal](../../../README.md) › [Documentación](../../README.md) › [Desarrollo](../README.md) › [Compilación y distribución](README.md)

## 11. Resumen al final de la build

`windows/build.ps1` termina con **Resumen de la build** (`Write-BuildSummary`):
los archivos de `release/` con su tamaño, la carpeta desempaquetada, cada
prueba ejecutada con su resultado y su duración (comprobaciones, smoke, E2E del
desempaquetado y del portable y cada escenario de las suites) y las evidencias:
informes E2E, vídeos, carpetas de capturas y logs. Las evidencias de la build
quedan en `artifacts/builds/WTerminal-<versión>-<fecha>/` (`e2e-desempaquetado`,
`e2e-portable` y `wterminal-main.log`, que antes se borraba con el temporal de
la build) y las de las suites en `artifacts/release-validation/…`, cada
escenario con su carpeta `<id>-captures`. Con `-VideoTest` las tres formas de
distribución dejan vídeo: el desempaquetado en la suite `video`, el portable en
su E2E y lo instalado en la suite `installer`.

Si la compilación falla («La compilacion del binario fallo»), la build escribe
antes las últimas 80 líneas de lo que dijo Tauri o Cargo
(`Write-NativeOutputTail`). Esa salida se enseña con `Out-Host`, que va a la
consola y no a los flujos de PowerShell. La build larga por etapas, que
redirige `*>&1` a su registro con la consola oculta, la perdía: la 59 (13-11)
cayó ahí sin una sola línea del compilador y, repetida a mano, compiló.

---

[← Niveles de validación (Windows)](niveles-de-validacion-windows.md) · [Qué produce cada build →](que-produce-cada-build.md)
