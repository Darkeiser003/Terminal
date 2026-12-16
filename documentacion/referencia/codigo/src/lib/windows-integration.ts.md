# `src/lib/windows-integration.ts`

[Documentación](../../../../README.md) › [Referencia del código](../../README.md) › `src/lib/windows-integration.ts`

**Qué es** (del [mapa del código](../../../../arquitectura/mapa-del-codigo/README.md)): Integración con Windows en Ajustes (11-12): el elemento de cada asociación (`associationItem`), si el doble clic está bloqueado por «Abrir con › Siempre» (`associationLocked`), el nombre de la terminal predeterminada (`defaultTerminalLabel`), las líneas de `scriptRunCommands` que valen (`parseRunCommands`, las mismas reglas que Rust) y la vista previa de la orden de «Abrir con WTerminal». Probado en `scripts/test-frontend-logic.mjs`.

**Lo que dice el propio archivo:**

> Integración con Windows en Ajustes (11-12): las asociaciones de scripts,
> la terminal predeterminada y las órdenes de «Ejecutar» y «Abrir con
> WTerminal». Lógica pura, probada en `scripts/test-frontend-logic.mjs`; lo
> que toca el registro está en `platform/windows_shell_extras.rs`.

*TypeScript · 76 líneas*

## Lo que expone

| Nombre | Tipo | Qué hace |
|---|---|---|
| `AssociationVerb` | tipo | — |
| `ASSOCIATION_VERBS` | constante | — |
| `associationItem` | función | El elemento de `windows_integration_item_set` / `wterminal integration set`. |
| `associationChecked` | función | — |
| `associationLocked` | función | El doble clic no se puede encender si el usuario eligió otra aplicación en «Abrir con › Siempre» (Windows no deja cambiarlo por programa); sí apagarlo si ya estaba. |
| `defaultTerminalLabel` | función | Clave y texto de fábrica de la terminal predeterminada que hay ahora. |
| `RunCommand` | interfaz | — |
| `parseRunCommands` | función | `scriptRunCommands`: las líneas `ext=orden {file}` que valen y las que se ignorarán, con las mismas reglas que `open_contract::parse_run_overrides`. |
| `templatePreview` | función | Cómo quedará una plantilla con `{file}` (la ruta va citada; sin `{file}`, al final), con las comillas de PowerShell, para enseñarla en Ajustes. |

## Relaciones

**Usa:** [`src/lib/types.ts`](types.ts.md)

**Lo usan:** [`scripts/test-frontend-logic.mjs`](../../scripts/test-frontend-logic.mjs.md), [`src/components/TerminalPane.svelte`](../components/TerminalPane.svelte.md), [`src/components/WindowsIntegrationSettings.svelte`](../components/WindowsIntegrationSettings.svelte.md)
