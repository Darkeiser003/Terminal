# `src/components/WindowsIntegrationSettings.svelte`

[Documentación](../../../../README.md) › [Referencia del código](../../README.md) › `src/components/WindowsIntegrationSettings.svelte`

**Qué es** (del [mapa del código](../../../../arquitectura/mapa-del-codigo/README.md)): La parte nueva de «Integración de Windows» en Ajustes (11-12): abrir desde otros programas (`externalControl`, `externalOpenTarget`), abrir aquí como administrador, «terminal» en el buscador, la tabla de asociaciones de scripts (Ejecutar / Abrir con / Doble clic por extensión), las órdenes `associationEditor` y `scriptRunCommands`, el sudo de Windows y la terminal predeterminada de Windows, esta solo cuando la parte del sistema registró WTerminal (`wterminalReceives`, 13-12; si no, `:default-terminal`). Lo del registro va por `windows_integration_item_set` y se pinta lo que devuelve; sus casillas llevan «integration» en el `data-testid`.

**Lo que dice el propio archivo:**

> Integración con Windows (11-12, Romen): WTerminal como terminal del
> sistema. Abrir desde otros programas (`wterminal open`), abrir aquí como
> administrador, «terminal» en el buscador, las asociaciones de scripts
> (ejecutar no es editar: cada verbo por separado) y el sudo de Windows.
> La terminal predeterminada (13-12, Romen: «no podemos incluir funciones
> que funcionaran en una pequeña parte de los equipos solo»): solo sale
> cuando la parte del sistema (WinSlim) registró su servidor de traspaso
> (`wterminalReceives`); si no, Windows no deja elegir WTerminal y el
> bloque solo confundiría. Siempre está la orden `:default-terminal`. Lo del registro se aplica al momento y se lee
> de vuelta (`platform/windows_shell_extras.rs`); lo demás son
> preferencias del borrador de Ajustes. Las casillas que tocan el
> registro llevan «integration» en su data-testid: la prueba de «todas
> las casillas» no las toca.

*Svelte 5 · 472 líneas*

## Ajustes que lee

Cada uno está explicado, con su valor de fábrica, en [todos los ajustes](../../../../uso/configuracion/todos-los-ajustes-con-su-tipo-y-su-valor-de-fabrica.md).

`associationEditor`, `externalControl`, `externalOpenTarget`, `handoffBanner`, `scriptRunCommands`, `showSystemBanner`

## Relaciones

**Usa:** [`src/lib/api.ts`](../lib/api.ts.md), [`src/lib/appState.svelte.ts`](../lib/appState.svelte.ts.md), [`src/lib/types.ts`](../lib/types.ts.md), [`src/lib/windows-integration.ts`](../lib/windows-integration.ts.md)

**Lo usan:** [`src/components/SettingsPanel.svelte`](SettingsPanel.svelte.md)

## Textos traducidos

Usa 50 claves del catálogo (`src-tauri/locales/*.json`).

<details><summary>Ver las claves</summary>

`integration.verbAdmin` · `integration.verbOpen` · `integration.verbRun` · `settings.adminMenuHint` · `settings.assocDefault` · `settings.assocLocked` · `settings.associationEditor` · `settings.defaultTerminal` · `settings.defaultTerminalAdmin` · `settings.defaultTerminalAdminHint` · `settings.defaultTerminalBanner` · `settings.defaultTerminalBannerHint` · `settings.defaultTerminalBannerShells` · `settings.defaultTerminalCurrent` · `settings.defaultTerminalCurrentHint` · `settings.defaultTerminalHandoff` · `settings.defaultTerminalHandoffHint` · `settings.defaultTerminalHint` · `settings.defaultTerminalMissing` · `settings.defaultTerminalNow` · `settings.defaultTerminalOpen` · `settings.defaultTerminalOtherCopy` · `settings.defaultTerminalUnsupportedOs` · `settings.defaultTerminalWindowsTerminal` · `settings.explorerExtras` · `settings.externalControl` · `settings.externalControlHint` · `settings.externalOpen` · `settings.externalOpenHint` · `settings.externalOpenTarget` · `settings.externalOpenTargetTab` · `settings.externalOpenTargetWindow` · `settings.scriptAssociations` · `settings.scriptAssociationsHint` · `settings.scriptRunCommands` · `settings.scriptRunCommandsInvalid` · `settings.searchIntegration` · `settings.searchIntegrationHint` · `settings.windowsIntegrationUpdated` · `settings.windowsSudo` · `settings.windowsSudoDisable` · `settings.windowsSudoDisabledDone` · `settings.windowsSudoDone` · `settings.windowsSudoEnable` · `settings.windowsSudoHint` · `settings.windowsSudoNoInput` · `settings.windowsSudoOff` · `settings.windowsSudoStateInline` · `settings.windowsSudoStateMissing` · `settings.windowsSudoStateNewWindow`

</details>
