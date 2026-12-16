# WTerminal · NSIS y el portable: cómo se entrega

[WTerminal](../../../README.md) › [Documentación](../../README.md) › [Arquitectura](../README.md) › [Tecnologías](README.md)

## 6. NSIS y el portable: cómo se entrega

### 6.1 ¿Qué es?

- **NSIS** es el sistema de instaladores para Windows que usa Tauri.
- **El portable** es la app en un solo `.exe` que no se instala.

### 6.2 ¿Por qué la usamos?

Para que cada cual elija: instalarla (accesos directos, PATH, desinstalador) o
llevarla en una carpeta o un USB sin tocar el sistema.

### 6.3 ¿Para qué sirve en WTerminal?

- **El instalador:** `windows/installer/installer.nsi` y `hooks.nsh`, con sus
  traducciones.
- **Tres formas de distribución:** el portable de un solo archivo
  (`create-single-file-portable.mjs`, con su índice y la marca `WTPORT01` al
  final), la carpeta desempaquetada y su ZIP ([Instalación para usar la
  aplicación](../../uso/instalacion/README.md#instalación-para-usar-la-aplicación)).

### 6.4 Alternativas, y por qué esta

MSI o MSIX son más corporativos y más rígidos para una app que también se usa
portable. NSIS es el que trae Tauri y permite ganchos propios.

### 6.5 Ventajas, futuro y curiosidades

- **El portable se actualiza solo,** reemplazando el `.exe` que corre, como un
  AppImage de Linux.
- **La build larga lo prueba todo:** instala con un solo UAC, recorre lo
  instalado y desinstala comprobando que no queda nada.

---

[← Rust: el backend](rust-el-backend.md) · [Doble firma: Ed25519 y OpenSSH →](doble-firma-ed25519-y-openssh.md)
