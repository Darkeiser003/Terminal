# WTerminal · Configuración

[WTerminal](../../../README.md) › [Documentación](../../README.md) › [Guía de uso](../README.md) › Configuración

> Ajustes: dónde se guardan, cada ajuste, temas, avisos, pestañas de Ajustes y programas.

## Configuración

## Contenido

| Página | De qué trata |
|---|---|
| [Dónde se guarda](donde-se-guarda.md) | Todo se edita desde **Ajustes** y persiste validado en `settings.json`; el propio panel muestra su ruta. |
| [Restablecer](restablecer.md) | «Restablecer», al pie de Ajustes, abre un diálogo; antes, un clic lo devolvía todo a fábrica sin preguntar. |
| [Buscar un ajuste](buscar-un-ajuste.md) | Para encontrar un ajuste sin recorrer las pestañas: |
| [El orden de Comportamiento](el-orden-de-comportamiento.md) | secciones visibles e interfaz, atajos de teclado, alias, entornos habilitados, entornos y descargas, PATH, integración de Windows y permisos de… |
| [Valores de fábrica](valores-de-fabrica.md) | Los valores de fábrica viven en `src-tauri/default_settings.toml`; Cargo los incluye en el binario y los valida al iniciar. |
| [Metadatos del paquete](metadatos-del-paquete.md) | Los metadatos editables del paquete viven en `src-tauri/config/package-metadata.json`: |
| [Todos los ajustes, con su tipo y su valor de fábrica](todos-los-ajustes-con-su-tipo-y-su-valor-de-fabrica.md) |  |
| [Temas](temas.md) | Hay 15, agrupados por color y con al menos dos variantes cada uno (`THEME_FAMILIES` en `config/preferences.rs`, que un test mantiene: |
| [Ajustes que no se editan desde la interfaz](ajustes-que-no-se-editan-desde-la-interfaz.md) | `fileManagerId`, `viewportCols` y `viewportRows` no se editan desde la interfaz: |
| [Si el entorno inicial ya no existe](si-el-entorno-inicial-ya-no-existe.md) | Si el entorno inicial guardado deja de existir, se usa el entorno automático del sistema. |
| [Privacidad y red](privacidad-y-red.md) | WTerminal no envía telemetría. |
| [Avisos](avisos.md) | Los avisos son las barras que WTerminal saca por su cuenta para ofrecer algo: |
| [Las pestañas de Ajustes](las-pestanas-de-ajustes.md) | Romen, 22-11: |
| [Programas (cmd, PowerShell y Git)](programas-cmd-powershell-y-git.md) | Desde el 22-11 Ajustes tiene la pestaña **Programas**: |
