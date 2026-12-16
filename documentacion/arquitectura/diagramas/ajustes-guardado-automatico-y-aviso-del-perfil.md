# WTerminal · Ajustes: guardado automático y aviso del perfil

[WTerminal](../../../README.md) › [Documentación](../../README.md) › [Arquitectura](../README.md) › [Diagramas de flujo](README.md)

## Ajustes: guardado automático y aviso del perfil

El guardado automático y el aviso «Guardar en el perfil» al cerrar Ajustes
(la carrera que tumbó las builds 120 a 123, cerrada el 11-12). Están en
`SettingsPanel.svelte` (`enqueueSave`, `flushPendingSave`, `lastQueuedDraft`),
`App.svelte` (`considerProfileUpdate`, `fingerprintWhenSettled`) y
`appState.svelte.ts` (`preferencesQueuedSoFar`, `preferencesSettled`, la cola
`preferencesSaveQueue`); en Rust lo guarda `settings_save`.

```mermaid
sequenceDiagram
    autonumber
    actor U as Usuario
    participant SP as Ajustes
    participant App as App
    participant AS as appState
    App->>AS: al abrir, la huella
    U->>SP: cambia un ajuste
    SP->>SP: espera 360 ms
    SP->>AS: enqueueSave, solo lo cambiado
    AS->>AS: settings_save, en cola
    U->>App: cierra Ajustes
    App->>SP: flushPendingSave
    SP->>AS: envía ya lo pendiente
    App->>AS: preferencesSettled
    App->>App: huella antes y después
    alt cambios que no están en el perfil
        App-->>U: «Guardar en el perfil»
    end
```


---

[← Órdenes internas y su idioma](ordenes-internas-y-su-idioma.md) · [«Actualizar todo con winget» →](actualizar-todo-con-winget.md)
