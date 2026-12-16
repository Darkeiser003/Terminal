# WTerminal · Errores, rendimiento y correlación

[WTerminal](../../../README.md) › [Documentación](../../README.md) › [Arquitectura](../README.md) › [Flujos de ejecución y diagnóstico](README.md)

## 9. Errores, rendimiento y correlación

Los errores de JavaScript y las promesas rechazadas se envían mediante
`log_frontend_error` al mismo `main.log` que el backend. Cada registro útil debe
permitir responder: qué pestaña, qué entorno, qué generación, qué viewport y
qué operación estaban activos. Nunca basta con “falló el terminal” sin esos
campos.

Las métricas de rendimiento no significan lo mismo:

| Métrica | Qué mide | Frontera que ayuda a localizar |
|---|---|---|
| `app.initial-load` | carga completa de estado inicial | app/configuración/IPC |
| `app.ui-shell-visible` | primera UI visible | ventana/WebView/UI |
| `app.ready-for-input` | terminal apta para escribir | xterm/PTY/handshake |
| `terminal.xterm-mount` | montaje del componente | DOM/xterm |
| `terminal.ready-handshake` | tabs_ready/frontend_ready | barrera frontend/backend |
| `terminal.initial-fit` | primer tamaño real | viewport/FitAddon/resize |
| `terminal.environment-switch-first-output` | cambio hasta primer output nuevo | generación/spawn/shell |
| `fastfetch.banner-visible` | banner realmente pintado | PTY/cola/xterm |
| `terminal.resize` | ajuste de una terminal | layout/PTY resize |
| `ipc.*` | llamada individual | contrato y backend |
| `ui.panel.visible` | panel abierto y visible | estado/render |

`sinceStartMs` responde “cuánto desde que empezó la interfaz” y `durationMs`
responde “cuánto duró esta operación”; mezclarlos hace parecer lento un panel
que solo se abrió después de un arranque largo. Para comparar pestañas hay que
agrupar por `tabId` y no por el orden de líneas del log.

---

[← Flujo de instaladores, inventario y dependencias](flujo-de-instaladores-inventario-y-dependencias.md) · [Máquina de estados y reglas de validez →](maquina-de-estados-y-reglas-de-validez.md)
