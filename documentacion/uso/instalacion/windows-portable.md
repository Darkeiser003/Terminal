# WTerminal · Windows portable

[WTerminal](../../../README.md) › [Documentación](../../README.md) › [Guía de uso](../README.md) › [Instalación](README.md)

## 1. Windows portable

La release nativa publica la carpeta desempaquetada,
su ZIP y un único `WTerminal-<versión>-Portable.exe`. La carpeta y el ZIP
traen `wterminal.exe`, `conpty.dll`, `OpenConsole.exe` y
`WebView2Loader.dll`. El
`-Portable.exe` es la misma aplicación en un solo archivo: se abre con doble
clic, sin diálogo de extracción ni archivos a su lado. Lleva dentro
`conpty.dll`, `OpenConsole.exe` y los avisos de
terceros, añadidos al final del ejecutable y fuera de la imagen PE, así que
Windows no los carga al arrancar. La app coloca en silencio su ConPTY en
`%LOCALAPPDATA%\WTerminal\runtime\<huella>`, verificado por SHA-256 y
reutilizado mientras no cambie. El cargador de
WebView2 va enlazado en el ejecutable. Se actualiza solo descargando el
`-Portable.exe` nuevo, que reemplaza al que corre, como un AppImage. En
cualquiera de las tres formas, si falta el runtime de WebView2, el arranque lo
resuelve antes de crear la ventana (ver
[WebView2: si falta el runtime](webview2-si-falta-el-runtime.md#8-webview2-si-falta-el-runtime)). No crea accesos
directos. Las operaciones de sistema se descubren desde
LTools / WTools.

---

[← Compatibilidad](compatibilidad.md) · [Windows instalable →](windows-instalable.md)
