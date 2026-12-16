# WTerminal · Arquitectura

[WTerminal](../../README.md) › [Documentación](../README.md) › [Arquitectura](README.md)

## Arquitectura

Dos lados con una separación estricta: un backend en Rust que es el único que
toca el sistema, y un frontend en Svelte que solo pinta.

El banner se imprime una sola vez como salida normal del PTY dentro de
`terminal-host`, por lo que comparte scrollback, cursor y selección con la
shell sin superponerse a ellos. Este README concentra la documentación
mantenida del repositorio.

El recorrido operativo, con el orden de arranque, el ciclo de vida de una
pestaña, la frontera IPC, los procesos, el actualizador y los límites de
confianza está desarrollado en este README. El
[mapa de arquitectura](mapa-del-codigo/README.md#mapa-de-archivos-llamadas-y-mantenimiento) permite seguir esos recorridos
por archivos y funciones concretos.

```
src-tauri/src/
├── app/                     Arranque, estado y comandos Tauri
├── config/                  Identidad, rutas, preferencias, migración e i18n
├── environments/            Shells, WSL, Docker, Android y lenguajes
├── explorer/                Explorador y catálogo de visores
├── infrastructure/          Procesos y caché de PATH compartidos
├── packages/                Catálogo y acciones de instalación
├── platform/                Adaptadores compilados de Windows y Linux
├── projects/                GitHub y panel de proyectos
├── scripts/                 Escaneo, favoritos y lanzamiento de scripts
├── system/                  Modelos y políticas del sistema
├── terminal/                PTY, pestañas, flujo y sesiones
├── updater/                 Actualización de la aplicación
├── default_settings.toml    Valores de fábrica auditables
└── locales/                 Catálogos de traducción

src/
├── lib/api.ts               Único punto que conoce los nombres de los comandos
├── lib/appState.svelte.ts   Estado compartido de la interfaz
└── components/              Terminal, barra, y los cinco paneles
```

### Diagrama de flujo integral

Este diagrama es compatible con [mermaid.live](https://mermaid.live) y resume
el arranque, el ciclo PTY, el renderizado, las acciones, la detección de
dependencias y la verificación de una release.

```mermaid
flowchart TD
  A[Arranque Tauri] --> B[App.svelte onMount]
  B --> C[Cargar ajustes, pestañas y app_info]
  B --> D[Precalentar caché de detección]
  C --> E[Crear TerminalPane, xterm y FitAddon]
  E --> F[Registrar terminal y ajustar matriz inicial]
  F --> G[frontend_ready y tabs_ready]
  G --> H[Crear portable-pty]
  H --> I[Lector de salida PTY]
  I --> J[Utf8Decoder y ClearSplitter]
  J --> K{Data, clear o exit}
  K -->|Data| L[Cola de salida por tabId]
  L --> M[xterm.write con callback]
  M --> N[Medir, reflow, refresh y repaint]
  N --> O[Un scroll horizontal del host y viewport vertical de xterm]
  K -->|clear| P[Invalidar época y limpiar scrollback]
  K -->|exit| Q[pty-exit y estado de la pestaña]
  R[Teclado y ratón] --> S[Captura de atajos]
  S --> T[xterm.onData]
  T --> U[Cola de entrada por tabId]
  U --> V[pty_input]
  V --> H
  W[Acción de la interfaz] --> X[Validar alcance en backend]
  X --> Y[Escribir cabecera y comando visible]
  Y --> V
  D --> AA[Escaneo secuencial por sección]
  AA --> AB[Inventario WinGet y probes del ecosistema]
  AB --> AC[Caché instalado, ausente o desconocido]
  AC --> AD[Panel Entorno y dependencias]
  AD --> AE[Reintento explícito]
  AE --> AA
  AF[ResizeObserver, zoom o cambio de ventana] --> AG[Calcular columnas sin perder contenido]
  AG --> N
  AH[Checks y build] --> AI[Validar Rust, Svelte y contratos]
  AI --> AJ[Generar NSIS, ZIP y portable]
  AJ --> AK[SHA-256 y firmas]
  AK --> AL[E2E WebDriver]
  AL --> AM[Capturas, vídeo y revisión visual]
```


---

[Tecnologías →](tecnologias/README.md)
