# WTerminal · Referencia de los 182 comandos

[WTerminal](../../../../README.md) › [Documentación](../../../README.md) › [Arquitectura](../../README.md) › [Contrato IPC](../README.md) › Referencia de los 182 comandos

## Referencia de los 182 comandos


Son los «endpoints» de la aplicación: lo único que la ventana puede pedir a
Rust. Todos están en el bloque `generate_handler!` de `src-tauri/src/lib.rs`
y cada uno tiene su función en `src/lib/api.ts`. Las tablas salen del código:
el nombre del comando, el archivo donde está su `#[tauri::command]`, los
parámetros (sin `State`, `AppHandle` ni `Window`, que pone Tauri), lo que
devuelve, la función de `api.ts` que lo llama y qué hace.

- **Nombres:** en Rust van en `snake_case` (`tab_id`); desde JavaScript se
  pasan en `camelCase` (`{ tabId }`), que Tauri convierte solo.
- **Errores:** un `Result<T, String>` llega al frontend como promesa
  rechazada con el texto del error. `GhResult` y `ActionResult` no fallan:
  devuelven `{ ok, message }` para que el panel lo enseñe.
- **Hilos:** los marcados `async` o `#[tauri::command(async)]` corren fuera
  del hilo de la ventana. Los que esperan a procesos (`gh`, `git`, sondas)
  van además por `spawn_blocking`.
- **Registro:** `invokeLogged` apunta cada llamada en `main.log` como métrica
  `ipc.<comando>` con su duración y si falló; `__wtPendingIpc` enseña las que
  siguen en vuelo (ver «Datos, logs y diagnóstico»).
- **Seguridad:** ninguna ruta del frontend se usa tal cual. Las de scripts,
  explorador y proyectos tienen que estar en la lista que el propio backend
  enseñó (`allow_visible_items`), y los enlaces pasan por `validate_link`.

## Contenido

| Página | De qué trata |
|---|---|
| [`app` (49)](app-49.md) |  |
| [`config` (19)](config-19.md) |  |
| [`environments` (20)](environments-20.md) |  |
| [`packages` (8)](packages-8.md) |  |
| [`platform` (17)](platform-17.md) |  |
| [`projects` (61)](projects-61.md) |  |
| [`terminal` (4)](terminal-4.md) |  |
| [`updater` (4)](updater-4.md) |  |
