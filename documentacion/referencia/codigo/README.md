# Referencia del código

[Documentación](../../README.md) › Referencia del código

Una página por archivo, **generada del código** con `npm run docs:reference` (y comprobada en `npm run check`: si alguien cambia el código y no la regenera, la comprobación falla). Cada página dice qué es el archivo, qué expone y qué explica cada función, sus comandos IPC y desde dónde los llama la ventana, los eventos, los ajustes que lee, qué usa y quién lo usa, y lo que garantizan sus pruebas.

Para entender cómo encajan las piezas, empieza por la [visión general](../../arquitectura/vision-general.md), el [mapa del código](../../arquitectura/mapa-del-codigo/README.md) y los [flujos](../../flujos/README.md).

**292 archivos, 189.798 líneas, 181 comandos IPC y 1260 pruebas de Rust.**

## `build-tools/`

| Archivo | Líneas | Qué es |
|---|---|---|
| [`build.ps1`](build-tools/build.ps1.md) | 793 | — |
| [`build.sh`](build-tools/build.sh.md) | 495 | — |
| [`configure-git-signing.sh`](build-tools/configure-git-signing.sh.md) | 162 | — |

## `linux/`

| Archivo | Líneas | Qué es |
|---|---|---|
| [`build-windows.sh`](linux/build-windows.sh.md) | 1028 | Compila la carpeta desempaquetada de Windows desde Linux. |
| [`build.sh`](linux/build.sh.md) | 2235 | Build de LTerminal (Tauri 2 + Rust) para Linux. |
| [`exercise-host.sh`](linux/exercise-host.sh.md) | 151 | — |
| [`validate-release.sh`](linux/validate-release.sh.md) | 63 | — |

## `scripts/`

| Archivo | Líneas | Qué es |
|---|---|---|
| [`assemble-release.mjs`](scripts/assemble-release.mjs.md) | 163 | Prepara la carpeta que se sube a GitHub a partir de builds ya validadas: comprueba hashes y firmas de cada origen, rechaza `NO-PUBLICAR.txt`, copia a una carpeta vacía, crea el… |
| [`build-fast.mjs`](scripts/build-fast.mjs.md) | 22 | Ruta de compilación rápida. |
| [`build-frontend.mjs`](scripts/build-frontend.mjs.md) | 35 | Bundle Vite de la interfaz. |
| [`build-handoff-proxy.mjs`](scripts/build-handoff-proxy.mjs.md) | 113 | Compila `WTerminalHandoffProxy.dll`, el proxy COM del traspaso de consolas (MIDL + MSVC desde `src-tauri/handoff/handoff.idl`); fuera de Windows no hace nada. |
| [`build-preview.mjs`](scripts/build-preview.mjs.md) | 22 | Construcción de la vista previa sin backend. |
| [`build-report-page.html`](scripts/build-report-page.html.md) | 562 | La plantilla de esa página: qué es la versión y qué cubre, las funciones, los ajustes y cada suite explicados (de la plantilla rellenada), aviso de plantilla sin terminar,… |
| [`build-report.mjs`](scripts/build-report.mjs.md) | 572 | Informe de la versión (`npm run report:build -- --label <etiqueta>`): un solo zip con nombre por sistema (`WTerminal-<v>-informe-windows-x64.zip`) con dentro `Informe.html`… |
| [`capture-installer-pages.ps1`](scripts/capture-installer-pages.ps1.md) | 364 | Pasada visible del instalador y del desinstalador NSIS: se eleva si hace falta, avanza cada página con su botón por defecto (id 1) y guarda una captura PNG por página en la… |
| [`clean-repository.ps1`](scripts/clean-repository.ps1.md) | 540 | — |
| [`clean-repository.sh`](scripts/clean-repository.sh.md) | 369 | Vista previa por defecto; usa --apply para borrar las salidas conocidas y informes Markdown generados, sin tocar documentación mantenida. |
| [`create-release-manifest.mjs`](scripts/create-release-manifest.mjs.md) | 115 | Inventario de artefactos y hashes de release. `--platforms windows,linux` (de serie los dos) decide qué es obligatorio: zip, setup y Portable de Windows y el AppImage de Linux;… |
| [`create-single-file-portable.mjs`](scripts/create-single-file-portable.mjs.md) | 193 | Crea el portable de un solo `.exe` (`wterminal.exe` + `conpty.dll`, `OpenConsole.exe`, los avisos y, solo en la variante `-WebView2 Offline`, el instalador de WebView2, tras la… |
| [`dev-test.mjs`](scripts/dev-test.mjs.md) | 404 | `npm run dev:test`: compila con el perfil `fast` (release sin LTO e incremental) y ejecuta solo los escenarios, la matriz limitada, los tests de Rust o los scripts pedidos, con… |
| [`e2e-environment-probes.mjs`](scripts/e2e-environment-probes.mjs.md) | 392 | Clasifica entornos/acciones que pueden probarse sin efectos reales. |
| [`e2e-native-driver.mjs`](scripts/e2e-native-driver.mjs.md) | 85 | Descubre/conecta WebDriver a WebView2 y coordina control nativo. |
| [`finalize-offline-webview2.ps1`](scripts/finalize-offline-webview2.ps1.md) | 87 | Completa recursos offline WebView2 en un artefacto Windows. |
| [`generate-docs-reference.mjs`](scripts/generate-docs-reference.mjs.md) | 515 | La referencia del código, generada del propio código: una página por archivo de src/, src-tauri/src/, scripts/, tests/, windows/, linux/ y build-tools/, con lo que es (el mapa… |
| [`generate-installer-art.ps1`](scripts/generate-installer-art.ps1.md) | 78 | Genera `src-tauri/windows/installer/*.bmp` (barra lateral y cabeceras del asistente NSIS) a partir del icono y los colores del tema de fábrica. Se ejecuta a mano si cambian. |
| [`package-manager.mjs`](scripts/package-manager.mjs.md) | 27 | Selección del gestor de paquetes disponible. |
| [`package-scripts.mjs`](scripts/package-scripts.mjs.md) | 73 | Lanzamiento portátil de los scripts de `package.json`. |
| [`package-windows-cross.mjs`](scripts/package-windows-cross.mjs.md) | 220 | Empaqueta una build Windows hecha desde otro host. |
| [`patch-appimage-gtk-hook.mjs`](scripts/patch-appimage-gtk-hook.mjs.md) | 71 | Ajusta integración GTK del AppImage. |
| [`prebuild.mjs`](scripts/prebuild.mjs.md) | 40 | Precondiciones antes del bundle frontend. |
| [`prepare-conpty.mjs`](scripts/prepare-conpty.mjs.md) | 320 | Preparación y verificación del recurso ConPTY. |
| [`prepare-e2e-shell-tools.mjs`](scripts/prepare-e2e-shell-tools.mjs.md) | 235 | Solo para `E2E_SHELL_ASSIST_ONLY`: descarga a `artifacts/e2e-tools` (ignorado por git) Clink portable y el PSReadLine actual con versión y SHA-256 fijados, comprueba la firma… |
| [`preview.mjs`](scripts/preview.mjs.md) | 48 | Arranque de la vista previa ya construida. |
| [`probe-windows-tools.ps1`](scripts/probe-windows-tools.ps1.md) | 143 | Disponibilidad de herramientas Windows para build y prueba. |
| [`publish-github-release.mjs`](scripts/publish-github-release.mjs.md) | 228 | Sube a GitHub una release ya ensamblada por `assemble-release.mjs`. No compila ni cambia ningún archivo: 1. comprueba la carpeta: sin `NO-PUBLICAR.txt`, con `SHA256SUMS.txt` y… |
| [`publish-release-artifact.mjs`](scripts/publish-release-artifact.mjs.md) | 62 | Coloca un artefacto verificado en el destino de publicación. |
| [`release-changes.mjs`](scripts/release-changes.mjs.md) | 356 | Qué trae una versión respecto a lo publicado en GitHub, leído del código: la publicación más reciente, su commit y el diff hasta lo que se compila, por clases de cambio. |
| [`report-content.mjs`](scripts/report-content.mjs.md) | 179 | La plantilla del informe: saca de la guía de uso las funciones, las pestañas de Ajustes y todos los ajustes, y de la build las suites; deja como `RELLENAR: …` lo que solo puede… |
| [`run-dependency-audit.mjs`](scripts/run-dependency-audit.mjs.md) | 35 | Lanza la auditoría E2E de dependencias. |
| [`run-e2e-suite.mjs`](scripts/run-e2e-suite.mjs.md) | 243 | Ejecuta suites contra un binario y escribe `summary.json`/`summary.md`. |
| [`run-rust-tool.mjs`](scripts/run-rust-tool.mjs.md) | 60 | Invocación de Cargo/herramientas Rust con entorno del proyecto. |
| [`set-package-version.mjs`](scripts/set-package-version.mjs.md) | 55 | Cambia la versión declarada de los paquetes. |
| [`sign-build.mjs`](scripts/sign-build.mjs.md) | 108 | Firma una build ya compilada: `SHA256SUMS.txt` de una carpeta o de archivos concretos (paquetes y el zip del informe), con su cabecera `#` de cobertura, firmado con Ed25519 y… |
| [`sign-release-manifest.mjs`](scripts/sign-release-manifest.mjs.md) | 50 | Firma Ed25519 del manifiesto. |
| [`sign-release-ssh.mjs`](scripts/sign-release-ssh.mjs.md) | 25 | Firma OpenSSH del manifiesto. |
| [`sync-package-metadata.mjs`](scripts/sync-package-metadata.mjs.md) | 172 | Sincroniza metadatos entre manifiestos. |
| [`test-assemble-release.mjs`](scripts/test-assemble-release.mjs.md) | 135 | Ensamblado de la release conjunta con builds de prueba: carpeta limpia, hashes de origen, salida no vacía, `NO-PUBLICAR.txt` y sistemas obligatorios. |
| [`test-build-menu.mjs`](scripts/test-build-menu.mjs.md) | 191 | Opciones del menú de build. |
| [`test-build-report.mjs`](scripts/test-build-report.mjs.md) | 227 | Firma del informe (autor y coautores), cuál es la publicación más reciente de GitHub y qué se lee del diff: funciones, pruebas, escenarios, contratos, ajustes, acciones, textos… |
| [`test-clean-repository.mjs`](scripts/test-clean-repository.mjs.md) | 249 | Guardas de la limpieza de salidas. |
| [`test-dev-test.mjs`](scripts/test-dev-test.mjs.md) | 149 | Prueba sin compilar los argumentos de `dev:test`, la búsqueda de escenarios, el binario de cada perfil, que `fast` hereda de release y la firma. |
| [`test-e2e-environment-probes.mjs`](scripts/test-e2e-environment-probes.mjs.md) | 239 | Sondas y clasificación de entornos E2E. |
| [`test-e2e-footer-paint.mjs`](scripts/test-e2e-footer-paint.mjs.md) | 90 | Lectura de PNG con sus cinco filtros y pie en su sitio, pintado en otro sitio o sin pintar. |
| [`test-e2e-native-driver.mjs`](scripts/test-e2e-native-driver.mjs.md) | 27 | Conexión y control del driver nativo. |
| [`test-e2e-report.mjs`](scripts/test-e2e-report.mjs.md) | 937 | Fixtures válidos e inválidos de informe. |
| [`test-e2e-shell-tools.mjs`](scripts/test-e2e-shell-tools.mjs.md) | 102 | Prueba sin WSL la elección de distro del E2E de bash: orden de preferencia, reintentos, distros sin las órdenes de ble.sh y fallos de instalación. |
| [`test-e2e-suite.mjs`](scripts/test-e2e-suite.mjs.md) | 127 | Prueba sin app del catálogo de suites, el ejecutor y la comparación de binarios del instalador. |
| [`test-e2e-url-matcher.mjs`](scripts/test-e2e-url-matcher.mjs.md) | 30 | Resolución de URL/puerto de WebView2. |
| [`test-frontend-logic.mjs`](scripts/test-frontend-logic.mjs.md) | 2466 | Idioma, identidad y atajos. |
| [`test-install-actions-preventive.mjs`](scripts/test-install-actions-preventive.mjs.md) | 245 | Acciones y sondeos de catálogo. |
| [`test-installer.mjs`](scripts/test-installer.mjs.md) | 293 | Prueba real del instalador NSIS de Windows (cambia el equipo y lo deja como estaba). Uso: node scripts/test-installer.mjs --installer release/WTerminal-X-x64-setup.exe… |
| [`test-ltools-contract.mjs`](scripts/test-ltools-contract.mjs.md) | 144 | Contrato de acciones LTools. |
| [`test-ltools-e2e.mjs`](scripts/test-ltools-e2e.mjs.md) | 91 | Ejercicio E2E de LTools. |
| [`test-prepare-conpty.mjs`](scripts/test-prepare-conpty.mjs.md) | 133 | Integridad del recurso ConPTY preparado. |
| [`test-preventive.mjs`](scripts/test-preventive.mjs.md) | 220 | Guardas de UI/layout y rutas históricas. |
| [`test-preview.mjs`](scripts/test-preview.mjs.md) | 56 | Generación y arranque de preview. |
| [`test-publish-github-release.mjs`](scripts/test-publish-github-release.mjs.md) | 179 | Subida a GitHub con un `gh` falso (estado en un JSON, sin red): `--dry-run` sin llamadas, borrador con los 7 adjuntos comprobados, release con adjuntos intacta, `--publish`,… |
| [`test-release-hash.mjs`](scripts/test-release-hash.mjs.md) | 70 | Hashes de artefactos. |
| [`test-release-manifest.mjs`](scripts/test-release-manifest.mjs.md) | 106 | Construcción de manifiesto: los dos sistemas, los paquetes Linux opcionales y los obligatorios que faltan. |
| [`test-release-publish.mjs`](scripts/test-release-publish.mjs.md) | 89 | Publicación local de artefactos. |
| [`test-release-signature.mjs`](scripts/test-release-signature.mjs.md) | 49 | Firma Ed25519. |
| [`test-release-ssh-signature.mjs`](scripts/test-release-ssh-signature.mjs.md) | 53 | Firma OpenSSH. |
| [`test-single-file-portable.mjs`](scripts/test-single-file-portable.mjs.md) | 89 | Prueba sin app del empaquetador del portable de un solo `.exe`: formato, contenido, alteraciones y contrato con `single_file.rs`. |
| [`test-toolbar-layout.mjs`](scripts/test-toolbar-layout.mjs.md) | 124 | Geometría de barra y pestañas. |
| [`test-version-restore.mjs`](scripts/test-version-restore.mjs.md) | 135 | Restauración de metadatos de versión. |
| [`test-windows-cross-release.mjs`](scripts/test-windows-cross-release.mjs.md) | 88 | Estructura de la build Windows cruzada. |
| [`update-release-hash.mjs`](scripts/update-release-hash.mjs.md) | 61 | Actualiza suma publicada tras empaquetado. |
| [`verify-architecture.mjs`](scripts/verify-architecture.mjs.md) | 69 | Comprueba módulos, recursos y adaptadores de plataforma. |
| [`verify-build-scripts.mjs`](scripts/verify-build-scripts.mjs.md) | 387 | Contratos de los scripts de empaquetado. |
| [`verify-contracts.mjs`](scripts/verify-contracts.mjs.md) | 84 | Fronteras y nombres de comandos entre capas. |
| [`verify-docs.mjs`](scripts/verify-docs.mjs.md) | 118 | Existencia de enlaces y rutas locales documentadas. |
| [`verify-e2e-report.mjs`](scripts/verify-e2e-report.mjs.md) | 1040 | Estructura y coherencia del informe E2E. |
| [`verify-encoding.mjs`](scripts/verify-encoding.mjs.md) | 87 | Codificación uniforme de archivos de texto. |
| [`verify-flow-documentation.mjs`](scripts/verify-flow-documentation.mjs.md) | 274 | Anclas de flujos y cobertura individual de archivos fuente en este mapa. |
| [`verify-fuzzing.mjs`](scripts/verify-fuzzing.mjs.md) | 60 | Configuración de fuzzing. |
| [`verify-github-security.mjs`](scripts/verify-github-security.mjs.md) | 300 | Seguridad de workflows y referencias fijadas. |
| [`verify-i18n.mjs`](scripts/verify-i18n.mjs.md) | 291 | Claves y catálogos traducidos, textos que siguen en español y textos copiados del inglés. |
| [`verify-install-sources.mjs`](scripts/verify-install-sources.mjs.md) | 96 | Fuentes permitidas de instalación. |
| [`verify-links.mjs`](scripts/verify-links.mjs.md) | 295 | Destinos HTTP/Git citados por código y docs. |
| [`verify-logic-surface.mjs`](scripts/verify-logic-surface.mjs.md) | 138 | Presencia de guardas de lógica de frontend/backend. |
| [`verify-mermaid.mjs`](scripts/verify-mermaid.mjs.md) | 178 | Los diagramas de la documentación se escriben a mano, pero que se dibujen se comprueba solo (13-12): cada bloque ```mermaid de README.md y de documentacion/ se renderiza con… |
| [`verify-release-artifacts.mjs`](scripts/verify-release-artifacts.mjs.md) | 129 | Estructura, contenido y arquitectura de distribución. |
| [`verify-runtime-assets.mjs`](scripts/verify-runtime-assets.mjs.md) | 147 | Recursos que necesita una app compilada. |
| [`verify-test-surface.mjs`](scripts/verify-test-surface.mjs.md) | 1633 | Contratos y escenarios que no deben desaparecer del E2E. |
| [`verify-version.mjs`](scripts/verify-version.mjs.md) | 39 | Consistencia de versión entre paquetes. |
| [`verify-winget-catalog.mjs`](scripts/verify-winget-catalog.mjs.md) | 119 | IDs WinGet del catálogo. |
| [`verify-workspace.mjs`](scripts/verify-workspace.mjs.md) | 88 | Rutas y estado mínimo del workspace. |
| [`wine-gui-smoke.sh`](scripts/wine-gui-smoke.sh.md) | 102 | Prueba de ventana Windows bajo Wine. |

## `scripts/lib/`

| Archivo | Líneas | Qué es |
|---|---|---|
| [`docs.mjs`](scripts/lib/docs.mjs.md) | 40 | Dónde está la documentación para los verificadores: `docsFiles`, `docsFolder` y `docsCorpus` (README raíz más `documentacion/`, sin la referencia generada). |
| [`release-coverage.mjs`](scripts/lib/release-coverage.mjs.md) | 92 | Qué cubre una carpeta de release: los nombres de informe por sistema, de qué sistema es cada archivo y la cabecera `#` de `SHA256SUMS.txt` (Windows, Linux o los dos; con… |
| [`ssh-signing.mjs`](scripts/lib/ssh-signing.mjs.md) | 156 | Funciones compartidas del formato de firma SSH. |
| [`zip-entry.mjs`](scripts/lib/zip-entry.mjs.md) | 153 | Lee un archivo de dentro de un zip sin extraerlo (directorio central, zip64, deflate): con él el ensamblado y la publicación miran si el `Informe.html` del zip del informe… |

## `src/`

| Archivo | Líneas | Qué es |
|---|---|---|
| [`App.svelte`](src/App.svelte.md) | 2323 | Raíz y composición; registra una vez listeners PTY, colas de salida, atajos, avisos de actualización y carga inicial. Monta los paneles bajo demanda. `runAppAction` es el único… |
| [`PreviewApp.svelte`](src/PreviewApp.svelte.md) | 200 | Vista aislada para la comprobación de estilos sin arrancar Tauri. |
| [`main.ts`](src/main.ts.md) | 20 | Decide entre interfaz normal y preview; monta Svelte sobre `#app` e instala el filtro del menú del navegador. |

## `src-tauri/src/`

| Archivo | Líneas | Qué es |
|---|---|---|
| [`lib.rs`](src-tauri/src/lib.rs.md) | 1044 | Migra datos, prepara PATH/estado, construye Tauri, registra IPC y crea la primera pestaña en `setup`. Antes de todo instala un runtime asíncrono propio… |
| [`main.rs`](src-tauri/src/main.rs.md) | 8 | Llama a `lib::run()`. |

## `src-tauri/src/app/`

| Archivo | Líneas | Qué es |
|---|---|---|
| [`agent_control.rs`](src-tauri/src/app/agent_control.rs.md) | 448 | `wterminal --ctl <orden>` (14-11): las IA que lanza WTerminal lo manejan. **`start`:** servidor en 127.0.0.1 con una llave aleatoria por arranque, solo con `agentControl`.… |
| [`commands.rs`](src-tauri/src/app/commands.rs.md) | 1203 | IPC de pestañas, PTY, entorno, ajustes, perfil, información y telemetría. |
| [`external_open.rs`](src-tauri/src/app/external_open.rs.md) | 935 | Quién atiende el contrato (11-12). **Cliente** (`dispatch`, en `run` antes de la ventana): manda la petición a la WTerminal abierta y sale, o abre la ventana con ella;… |
| [`mod.rs`](src-tauri/src/app/mod.rs.md) | 9 | Declara módulos de aplicación. |
| [`open_contract.rs`](src-tauri/src/app/open_contract.rs.md) | 1593 | El contrato público, puro (11-12): `OpenRequest`, `AdoptRequest`, las líneas JSON de la tubería (`ControlRequest`, `ControlResponse` con `v`, `code`, `tabId`, `window`, `pid`,… |
| [`panel_commands.rs`](src-tauri/src/app/panel_commands.rs.md) | 1317 | IPC de Biblioteca y Explorador; valida rutas visibles y escribe comandos en la pestaña. |
| [`state.rs`](src-tauri/src/app/state.rs.md) | 814 | `AppState`, `TabManager`, inventario de entornos y caché de catálogo; arranca detección completa en segundo plano. |

## `src-tauri/src/config/`

| Archivo | Líneas | Qué es |
|---|---|---|
| [`i18n.rs`](src-tauri/src/config/i18n.rs.md) | 462 | Catálogos y traductor backend. |
| [`identity.rs`](src-tauri/src/config/identity.rs.md) | 81 | Nombre WTerminal/LTerminal y metadatos por plataforma. |
| [`install_dir.rs`](src-tauri/src/config/install_dir.rs.md) | 127 | Determina ubicación instalada y portable. |
| [`migration.rs`](src-tauri/src/config/migration.rs.md) | 227 | Traslada datos de ubicaciones anteriores al slug estable. |
| [`mod.rs`](src-tauri/src/config/mod.rs.md) | 17 | Reexporta módulos de configuración. |
| [`paths.rs`](src-tauri/src/config/paths.rs.md) | 198 | Directorios de datos, caché, logs y perfiles. |
| [`plugins.rs`](src-tauri/src/config/plugins.rs.md) | 350 | Inventario y operaciones del sistema de plugins. |
| [`preferences.rs`](src-tauri/src/config/preferences.rs.md) | 2887 | Esquema, defaults, validación y persistencia de preferencias. Temas: `effective_palette` y `NEUTRAL_THEME_ID`, temas propios (`CustomTheme`, como mucho 24, ids `custom-…`),… |
| [`programs.rs`](src-tauri/src/config/programs.rs.md) | 1276 | Pestaña Programas (22-11): cmd (`PROMPT`, `Command Processor`), PowerShell 5 y 7 (bloque «WTerminal» en `profile.ps1`) y Git (`git config --global`);… |
| [`programs_more.rs`](src-tauri/src/config/programs_more.rs.md) | 836 | Más programas de esa pestaña: Git Bash (`.bashrc`/`.inputrc`), npm, pip, WinGet (`settings.json` con copia), Python y Node (variables de usuario), Claude Code (`settings.json`)… |
| [`regenerable.rs`](src-tauri/src/config/regenerable.rs.md) | 255 | Limpieza de lo que se puede volver a generar (24-11): cachés de la carpeta propia (`clearable_cache_paths`), descargas del panel (`clearable_category_dir`, solo si la carpeta… |
| [`settings.rs`](src-tauri/src/config/settings.rs.md) | 331 | Lectura/escritura de configuración de aplicación. |
| [`single_file.rs`](src-tauri/src/config/single_file.rs.md) | 705 | Portable de un solo `.exe`: lee los archivos añadidos tras la imagen PE (respetando una firma Authenticode posterior), coloca `conpty.dll`/`OpenConsole.exe` en… |
| [`store_adopt.rs`](src-tauri/src/config/store_adopt.rs.md) | 1776 | «Traer lo ya instalado» a la carpeta propia: vista previa con el espacio de cada cosa, copia sin tocar el original (`copy_tree` + `verify_copy`), diario en `store-journal.json`… |
| [`toolchain_store.rs`](src-tauri/src/config/toolchain_store.rs.md) | 3132 | Carpeta propia (`%LOCALAPPDATA%\WTerminal\entornos`) por categorías (`Category`: cachés, descargas del panel, modelos de IA, herramientas nuevas, historial de los REPL;… |

## `src-tauri/src/environments/`

| Archivo | Líneas | Qué es |
|---|---|---|
| [`agent_chat.rs`](src-tauri/src/environments/agent_chat.rs.md) | 3328 | Backend del chat lateral con los agentes. **Sesiones propias (24-11):** `with_native_session` añade a Claude Code `--session-id`/`--resume` y pasa Codex a `exec resume <id> -`… |
| [`agent_chat_history.rs`](src-tauri/src/environments/agent_chat_history.rs.md) | 621 | Historial de los chats (23-11). Un archivo por conversación en `agent-chats/<id>.json` dentro de la carpeta de datos, y `agent-chats/session.json` con los chats abiertos y el… |
| [`agent_guide.rs`](src-tauri/src/environments/agent_guide.rs.md) | 1692 | La guía de WTerminal para los agentes de IA (14-11), solo en el código: los principios («primero WTerminal», con su porqué), cómo proponer desde el chat, la tabla de tareas y… |
| [`ai.rs`](src-tauri/src/environments/ai.rs.md) | 484 | Entornos de IA: CLIs de asistentes detectadas en el PATH (y Claude Code fuera de él, ver `path_env`), con `cli_args` para abrir en modo chat las que lo necesitan (`llm chat`,… |
| [`ai_cli_defaults.rs`](src-tauri/src/environments/ai_cli_defaults.rs.md) | 71 | (Llegan también a lo que lanza el chat: `hidden_command` añade el entorno base desde el 13-11.) Valores por defecto de sistema para Gemini CLI y Qwen Code… |
| [`ai_keys.rs`](src-tauri/src/environments/ai_keys.rs.md) | 669 | Clave de API de las IA que leen su clave de una variable de entorno: Grok (`GROK_API_KEY`), Codex, mods, ShellGPT, llm y aider (`OPENAI_API_KEY`), Gemini (`GEMINI_API_KEY`) y… |
| [`android.rs`](src-tauri/src/environments/android.rs.md) | 366 | Dispositivos y transporte ADB. |
| [`docker.rs`](src-tauri/src/environments/docker.rs.md) | 366 | Contenedores y disponibilidad de Docker. |
| [`languages.rs`](src-tauri/src/environments/languages.rs.md) | 730 | REPL y herramientas de lenguajes. Los de WSL (`detect_wsl_language_environments`) se lanzan con `wsl::repl_launch_args` y solo con las herramientas que se pueden ejecutar… |
| [`mod.rs`](src-tauri/src/environments/mod.rs.md) | 1477 | Modelo `Environment`/inventario; detección rápida y completa; selección por defecto. **Lanzadores de pip** (`broken_python_launchers`): IPython, Jupyter y cualquier REPL o IA… |
| [`wsl.rs`](src-tauri/src/environments/wsl.rs.md) | 1445 | Estado de WSL y distribuciones: sonda rápida (`printenv SHELL`, 15 s y un reintento para la VM en frío) y, al abrir Dependencias, inventario detallado con `LISTING_SCRIPT` (sin… |

## `src-tauri/src/explorer/`

| Archivo | Líneas | Qué es |
|---|---|---|
| [`files.rs`](src-tauri/src/explorer/files.rs.md) | 1038 | Listado y operaciones de archivo con validación. |
| [`mod.rs`](src-tauri/src/explorer/mod.rs.md) | 7 | Declara explorador y reexporta papelera. |
| [`viewers.rs`](src-tauri/src/explorer/viewers.rs.md) | 589 | Selección de visores para abrir un archivo. |

## `src-tauri/src/infrastructure/`

| Archivo | Líneas | Qué es |
|---|---|---|
| [`logger.rs`](src-tauri/src/infrastructure/logger.rs.md) | 282 | Eventos y métricas estructurados en `main.log`. |
| [`mod.rs`](src-tauri/src/infrastructure/mod.rs.md) | 7 | Módulos de infraestructura compartida. |
| [`path_env.rs`](src-tauri/src/infrastructure/path_env.rs.md) | 595 | PATH combinado y refresco desde el sistema. `is_tool_installed` descarta los lanzadores `.bat`/`.cmd` sencillos cuyo intérprete ya no existe (p. ej. los de RubyGems tras… |
| [`process.rs`](src-tauri/src/infrastructure/process.rs.md) | 1278 | Lanzamiento, captura y timeout de procesos externos. `run_with_timeout_env` vacía stdout/stderr en hilos aparte (`drain_in_background`) mientras espera: leer solo al terminar… |

## `src-tauri/src/packages/`

| Archivo | Líneas | Qué es |
|---|---|---|
| [`actions.rs`](src-tauri/src/packages/actions.rs.md) | 10438 | Construye el catálogo de acciones por plataforma, familia, gestor y comando. |
| [`aliases.rs`](src-tauri/src/packages/aliases.rs.md) | 539 | Nombres equivalentes de herramientas/paquetes. |
| [`command_not_found.rs`](src-tauri/src/packages/command_not_found.rs.md) | 340 | Sugiere herramienta al fallar un comando. |
| [`commands.rs`](src-tauri/src/packages/commands.rs.md) | 4667 | IPC de catálogo/sondas/refresco/ejecución, instantáneas y caché de estados. `install_run` ejecuta la acción de la última lista del panel y, si una comprobación posterior la… |
| [`descriptions.rs`](src-tauri/src/packages/descriptions.rs.md) | 409 | Descripciones legibles de acciones. |
| [`ltools.rs`](src-tauri/src/packages/ltools.rs.md) | 1327 | Catálogo y ejecución de acciones LTools (`ltools-actions-v1` de `wtools-cli.exe actions list --format json`). Tolerante a versiones nuevas de Tools: ignora campos desconocidos,… |
| [`mod.rs`](src-tauri/src/packages/mod.rs.md) | 10 | Declara módulos de paquetes. |
| [`program_paths.rs`](src-tauri/src/packages/program_paths.rs.md) | 356 | Programas que su instalador deja fuera del PATH (MariaDB, PostgreSQL, R, OpenVPN, QEMU, MySQL, Make, Maxima, SWI-Prolog, 7-Zip): los busca por la carpeta que registró su… |

## `src-tauri/src/packages/actions/`

| Archivo | Líneas | Qué es |
|---|---|---|
| [`updates.rs`](src-tauri/src/packages/actions/updates.rs.md) | 425 | «Actualizaciones» por origen (WinGet, Microsoft Store, Chocolatey, GitHub y webs oficiales, lenguajes; en Linux y macOS el sistema, AUR, Flatpak, Snap, Mac App Store) y… |

## `src-tauri/src/platform/`

| Archivo | Líneas | Qué es |
|---|---|---|
| [`default_terminal.rs`](src-tauri/src/platform/default_terminal.rs.md) | 712 | WTerminal como terminal predeterminada de Windows (15-12): registra en HKCU (y en HKLM para las consolas de administrador, con UAC) el servidor de traspaso, su proxy COM y… |
| [`desktop_entry.rs`](src-tauri/src/platform/desktop_entry.rs.md) | 177 | Linux (17-11): «Abrir con LTerminal» en el gestor de archivos, una entrada de escritorio del usuario con `MimeType=inode/directory` en `~/.local/share/applications` que lanza… |
| [`first_run.rs`](src-tauri/src/platform/first_run.rs.md) | 993 | Une el instalador modular con la app: aplica una vez por usuario lo elegido en la página de componentes (`first-run.json`: PATH y menú del Explorador con `wterminal://`) y… |
| [`handoff_banner.rs`](src-tauri/src/platform/handoff_banner.rs.md) | 886 | El banner en las consolas traspasadas: marca de un minuto al adoptar, el paso de arranque de cada shell (AutoRun de cmd, `profile.ps1`, `.bashrc`/`.zshrc`/`config.fish` de Git… |
| [`mod.rs`](src-tauri/src/platform/mod.rs.md) | 127 | Selección de implementación de host por sistema. |
| [`path_integration.rs`](src-tauri/src/platform/path_integration.rs.md) | 1269 | Integración del ejecutable en PATH (HKCU). Ajustes bloquea la casilla mientras se aplica: dos escrituras cruzadas dejaban entradas sueltas. El E2E guarda y repone una copia… |
| [`recycle.rs`](src-tauri/src/platform/recycle.rs.md) | 191 | Envío a papelera del sistema. |
| [`system_info.rs`](src-tauri/src/platform/system_info.rs.md) | 2493 | Datos de sistema y hardware para banner e información. `build_banner`/`build_banner_with` componen el banner; con la imagen activada lo hacen en lo que queda tras el margen de… |
| [`traits.rs`](src-tauri/src/platform/traits.rs.md) | 29 | Contratos de operaciones dependientes de plataforma. |
| [`user_choice_hash.rs`](src-tauri/src/platform/user_choice_hash.rs.md) | 260 | El `Hash` de `FileExts.<ext>UserChoice` (15-12): MD5 propio y el hash de Windows sobre extensión, SID, ProgID y minuto de escritura, para que el doble clic de los scripts no… |
| [`windows_integration.rs`](src-tauri/src/platform/windows_integration.rs.md) | 920 | Estado y activación de integración Windows (menús, App Paths, `wterminal://`) y de los permisos de administrador: `WindowsIntegrationStatus` lleva `elevated`, `nsudoLauncher`,… |
| [`windows_shell_extras.rs`](src-tauri/src/platform/windows_shell_extras.rs.md) | 1074 | Lo que completa la integración con el Explorador (11-12): verbos `WTerminal.Run` («Ejecutar en WTerminal») y `WTerminal.Open` («Abrir con WTerminal») en… |

## `src-tauri/src/platform/linux/`

| Archivo | Líneas | Qué es |
|---|---|---|
| [`mod.rs`](src-tauri/src/platform/linux/mod.rs.md) | 95 | Adaptador Linux. |
| [`path.rs`](src-tauri/src/platform/linux/path.rs.md) | 46 | Rutas y herramientas en Linux. |

## `src-tauri/src/platform/windows/`

| Archivo | Líneas | Qué es |
|---|---|---|
| [`control_pipe.rs`](src-tauri/src/platform/windows/control_pipe.rs.md) | 599 | La tubería de control (11-12): `\\.\pipe\WTerminal.<SID>.<sesión>` (`.admin` la elevada, `WTERMINAL_PIPE` la cambia), DACL solo del usuario y SYSTEM, etiqueta de integridad… |
| [`elevation.rs`](src-tauri/src/platform/windows/elevation.rs.md) | 661 | Token efectivo (`is_process_elevated`), modo del sudo de Windows leído del registro (`WindowsSudo`), ruta de gsudo, citado de argumentos con las reglas de `CommandLineToArgvW`… |
| [`handoff_server.rs`](src-tauri/src/platform/windows/handoff_server.rs.md) | 504 | El servidor de traspaso de consolas (`wterminal.exe handoff-server`, COM `ITerminalHandoff3`): un proceso por consola; no traspasa las ocultas ni mezcla niveles de elevación;… |
| [`mod.rs`](src-tauri/src/platform/windows/mod.rs.md) | 227 | Adaptador Windows. |
| [`path.rs`](src-tauri/src/platform/windows/path.rs.md) | 243 | Rutas y localización de herramientas en Windows. Al releer el PATH del registro, una `%VAR%` que no está en el entorno del proceso se toma del registro (usuario y luego equipo,… |
| [`webview2.rs`](src-tauri/src/platform/windows/webview2.rs.md) | 773 | Preflight de WebView2 antes de la ventana: instalador local, embebido (variante Offline) o descargado de Microsoft, siempre tras comprobar con `WinVerifyTrust` que lo firma… |

## `src-tauri/src/projects/`

| Archivo | Líneas | Qué es |
|---|---|---|
| [`commands.rs`](src-tauri/src/projects/commands.rs.md) | 1523 | IPC de proyectos, favoritos, descarga, CD y ejecución. |
| [`gh_admin.rs`](src-tauri/src/projects/gh_admin.rs.md) | 1871 | «Gestionar…» de «Mi GitHub», áreas de administración: artefactos, workflows con entradas, secretos (valor por la entrada estándar de `gh secret set`), variables, entornos,… |
| [`gh_cli.rs`](src-tauri/src/projects/gh_cli.rs.md) | 744 | «Mi GitHub»: sesión y repositorios de la cuenta con GitHub CLI (`gh api user`, `gh repo list/create/edit/archive/unarchive/rename/delete`) con argumentos fijos y validados… |
| [`gh_code.rs`](src-tauri/src/projects/gh_code.rs.md) | 594 | «Gestionar…» → Código de «Mi GitHub» con `gh api`: archivos y carpetas por rama (`contents`), commits con sus cambios, comparar ramas o etiquetas, y listar, crear y borrar… |
| [`gh_manage.rs`](src-tauri/src/projects/gh_manage.rs.md) | 1490 | «Gestionar…» de «Mi GitHub» con `gh`: detalles (`gh repo view/edit`), releases (`gh release list/view/create/upload/edit/delete/delete-asset`), pull requests (`gh pr… |
| [`gh_work.rs`](src-tauri/src/projects/gh_work.rs.md) | 646 | «Gestionar…» de «Mi GitHub», fase de trabajo diario: ver una issue o PR con descripción, etiquetas, comentarios y archivos (`gh issue\|pr view --json`), comentar, cerrar y… |
| [`git_local.rs`](src-tauri/src/projects/git_local.rs.md) | 473 | Git en la copia local de un repositorio de la cuenta (`local_clone`: la carpeta la calcula el backend): estado (`parse_status`), commit de todo y ramas (`branch_args`: `switch… |
| [`github.rs`](src-tauri/src/projects/github.rs.md) | 2273 | Cliente HTTP, catálogos y metadatos GitHub. |
| [`mod.rs`](src-tauri/src/projects/mod.rs.md) | 11 | Declara proyectos y GitHub. |

## `src-tauri/src/scripts/`

| Archivo | Líneas | Qué es |
|---|---|---|
| [`launch.rs`](src-tauri/src/scripts/launch.rs.md) | 1343 | Planificación de comando de ejecución y elevación. |
| [`mod.rs`](src-tauri/src/scripts/mod.rs.md) | 25 | API interna de Biblioteca. |
| [`pins.rs`](src-tauri/src/scripts/pins.rs.md) | 233 | Favoritos persistentes de scripts. |
| [`scan.rs`](src-tauri/src/scripts/scan.rs.md) | 977 | Descubrimiento de scripts desde carpetas permitidas. |
| [`types.rs`](src-tauri/src/scripts/types.rs.md) | 540 | Tipos de scripts, filtros y contexto de ejecución. |

## `src-tauri/src/system/`

| Archivo | Líneas | Qué es |
|---|---|---|
| [`mod.rs`](src-tauri/src/system/mod.rs.md) | 6 | Reexporta información y virtualización. |
| [`virtualization.rs`](src-tauri/src/system/virtualization.rs.md) | 241 | Sondas de capacidades de virtualización. |

## `src-tauri/src/terminal/`

| Archivo | Líneas | Qué es |
|---|---|---|
| [`aliases.rs`](src-tauri/src/terminal/aliases.rs.md) | 3321 | Alias de shell configurados y de scripts. En Windows, `ls`/`ll` entienden opciones de Unix: en cmd con `wt-ls.cmd` (`CMD_LS_SCRIPT`, `CMD_LS_HELPER`), en PowerShell con la… |
| [`banner_image.rs`](src-tauri/src/terminal/banner_image.rs.md) | 128 | Imagen propia del banner: `banner_image_read` la valida por su firma (`image_mime`: PNG, JPEG, GIF, WebP, BMP, ICO, SVG con `<svg`) y tamaño (`MAX_BANNER_IMAGE_BYTES`, 8 MB) y… |
| [`cmd_failure.rs`](src-tauri/src/terminal/cmd_failure.rs.md) | 161 | Órdenes fallidas en cmd, que no da código en su marca `D`: `cmd_not_found_text` lee una vez de `cmd.exe` (como datos, `FormatMessageW`) el mensaje 9009, «… no se reconoce como… |
| [`console_ui.rs`](src-tauri/src/terminal/console_ui.rs.md) | 1589 | Texto, cabeceras y avisos de acciones imprimibles en terminal. En cmd cada acción es una sola línea (`cmd_framed`/`cmd_one_line`): la cabecera y el cierre se escriben en… |
| [`current_dir.rs`](src-tauri/src/terminal/current_dir.rs.md) | 680 | Extrae cwd de OSC 7 y prompts de respaldo. |
| [`handoff.rs`](src-tauri/src/terminal/handoff.rs.md) | 672 | El traspaso de consolas (11-12): abrir las tuberías VT que manda el sistema (`open_console`, por nombre o handles duplicados), la señal de tamaño de conpty… |
| [`internal_commands.rs`](src-tauri/src/terminal/internal_commands.rs.md) | 276 | Analiza comandos internos de la aplicación. |
| [`links.rs`](src-tauri/src/terminal/links.rs.md) | 596 | Enlaces de la salida (Ctrl+clic). IPC `terminal_open_link`: comprueba que `terminalLinks` sigue activo y vuelve a validar el texto con `validate_link` (`ALLOWED_SCHEMES` =… |
| [`mod.rs`](src-tauri/src/terminal/mod.rs.md) | 20 | Declara los submódulos de terminal. |
| [`powershell.rs`](src-tauri/src/terminal/powershell.rs.md) | 140 | Adaptación de comandos a PowerShell. |
| [`pty.rs`](src-tauri/src/terminal/pty.rs.md) | 1596 | Crea `portable-pty`, reader/waiter, fallback de pipes y tamaño físico. **Orden de la salida y el fin:** el hilo que espera al proceso no avisa del fin hasta que el lector ha… |
| [`semantic_zones.rs`](src-tauri/src/terminal/semantic_zones.rs.md) | 174 | Separa marcadores semánticos de acciones/progreso de los bytes visibles. |
| [`session_files.rs`](src-tauri/src/terminal/session_files.rs.md) | 619 | Archivos temporales de inicialización, ayuda y banner, y el `wt-ls.cmd` de las pestañas de cmd (se reescribe solo si cambió). |
| [`shell_assist.rs`](src-tauri/src/terminal/shell_assist.rs.md) | 1273 | Sugerencias del historial y colores en la línea de órdenes con la herramienta de cada shell: inyecta Clink en cmd con un perfil propio (`default_settings` con sugerencias en… |
| [`shell_paths.rs`](src-tauri/src/terminal/shell_paths.rs.md) | 123 | Ubicación de ejecutables de shells. |
| [`spawn_cwd.rs`](src-tauri/src/terminal/spawn_cwd.rs.md) | 115 | Selección segura del cwd de una sesión nueva. |
| [`stream.rs`](src-tauri/src/terminal/stream.rs.md) | 271 | Decodificación UTF-8 incremental, separación de clear y eventos PTY. |
| [`tabs.rs`](src-tauri/src/terminal/tabs.rs.md) | 3658 | `TabManager`: ciclo de vida, generación de sesión, orden de eventos, comandos pendientes, banner y resize. `write_command_shown` escribe la orden de un panel y, antes, avisa a… |

## `src-tauri/src/updater/`

| Archivo | Líneas | Qué es |
|---|---|---|
| [`commands.rs`](src-tauri/src/updater/commands.rs.md) | 983 | Consulta release, manifiesto, estado y aplicación. |
| [`mod.rs`](src-tauri/src/updater/mod.rs.md) | 7 | Declara actualizador. |
| [`package_updates.rs`](src-tauri/src/updater/package_updates.rs.md) | 275 | Sondeos de actualizaciones de gestores, solo lectura. |
| [`security.rs`](src-tauri/src/updater/security.rs.md) | 615 | Verificación de firma Ed25519/OpenSSH y checksum. |
| [`self_update.rs`](src-tauri/src/updater/self_update.rs.md) | 1657 | Validación del árbol y sustitución del binario. |

## `src/components/`

| Archivo | Líneas | Qué es |
|---|---|---|
| [`AgentChat.svelte`](src/components/AgentChat.svelte.md) | 2093 | Un chat con los agentes de IA (`:chat`, paleta, atajo `shortcutToggleAgentChat`, botón ✦ de la fila de pestañas). Va dentro de `AgentChats.svelte`, uno por pestaña de chat… |
| [`AgentChats.svelte`](src/components/AgentChats.svelte.md) | 946 | El panel lateral del chat con varios chats a la vez (14-11): las pestañas de chat (cada una con su agente y un punto que late si trabaja), «+» para otro chat en paralelo (hasta… |
| [`CommandPalette.svelte`](src/components/CommandPalette.svelte.md) | 540 | Paleta de comandos (`Ctrl+Shift+P`): diálogo modal con un `combobox` que controla un `listbox` agrupado (`role="group"` por sección) y anuncia la opción activa con… |
| [`DependenciesPanel.svelte`](src/components/DependenciesPanel.svelte.md) | 1877 | Muestra secciones y acciones, combina catálogo con estado cacheado, consulta acciones pendientes y solicita refresco o ejecución. |
| [`ExplorerSidebar.svelte`](src/components/ExplorerSidebar.svelte.md) | 817 | Lista y manipula archivos; sigue el cwd del tab activo y descarta respuestas antiguas. |
| [`FirstSteps.svelte`](src/components/FirstSteps.svelte.md) | 417 | Las guías de primeros pasos (21-11; avanzada desde el 04-12): diálogo con los pasos de `first-steps.ts`, el resaltado del botón del que habla cada uno… |
| [`GithubAdmin.svelte`](src/components/GithubAdmin.svelte.md) | 480 | Las áreas de `gh_admin.rs` dentro de «Gestionar…» (Actions: más, Configuración, Seguridad, Comunidad y Cuenta): lista de cada área con sus acciones, formularios, borrar con dos… |
| [`GithubRepoManager.svelte`](src/components/GithubRepoManager.svelte.md) | 1045 | «Gestionar…» de un repositorio de «Mi GitHub»: detalles, releases (crear con adjuntos, subir, publicar, borrar), git local (commit, ramas, push/pull en la terminal), pull… |
| [`HistorySearch.svelte`](src/components/HistorySearch.svelte.md) | 264 | Búsqueda en las órdenes escritas (`Ctrl+Shift+R`): diálogo como la paleta (`combobox` + `listbox`) sobre `app.commandHistory`; Intro deja la orden escrita sin ejecutarla con… |
| [`Panel.svelte`](src/components/Panel.svelte.md) | 558 | Contenedor común de los paneles, cabecera y cierre. |
| [`ProgramsSettings.svelte`](src/components/ProgramsSettings.svelte.md) | 357 | La pestaña Programas de Ajustes: una tarjeta por programa instalado, el control de cada ajuste, «Deshacer el último cambio» y los no instalados. |
| [`ProjectsPanel.svelte`](src/components/ProjectsPanel.svelte.md) | 1291 | Busca repositorios, gestiona favoritos, releases y acciones de proyecto. |
| [`ScriptsPanel.svelte`](src/components/ScriptsPanel.svelte.md) | 1697 | Biblioteca de scripts, filtros, LTools, argumentos y ejecución opcional elevada. La selección, el nombre y la confirmación de las acciones de LTools salen de… |
| [`SettingsPanel.svelte`](src/components/SettingsPanel.svelte.md) | 4939 | Edita tema, terminal, atajos, idioma, integración, perfiles y plugins; guarda el borrador por `app.savePreferences`. |
| [`SettingsResetDialog.svelte`](src/components/SettingsResetDialog.svelte.md) | 401 | Diálogo de «Restablecer» (13-11): casillas por pestaña y por apartado, cada una con lo que hace y su riesgo; nada marcado de entrada, el foco en «Cancelar» y un resumen en rojo… |
| [`StorePanel.svelte`](src/components/StorePanel.svelte.md) | 549 | Vista propia de la carpeta propia (panel `store`, se abre desde Ajustes con «Gestionar la carpeta propia…»): carpeta de cada categoría, interruptor por elemento, «Traer lo ya… |
| [`TabBar.svelte`](src/components/TabBar.svelte.md) | 845 | Activación, creación, cierre y orden de pestañas. |
| [`TerminalPane.svelte`](src/components/TerminalPane.svelte.md) | 7595 | Crea xterm/FitAddon/SearchAddon, enruta entrada, mide y redimensiona rejilla, conserva scrollback, foco y cursor. La liberación del ancho horizontal usa `wideReleaseTimer`; el… |
| [`Toolbar.svelte`](src/components/Toolbar.svelte.md) | 904 | Selector de entorno y navegación principal. Nombra grupos y entornos con `environmentGroupLabel`/`environmentLabel` de `command-palette.ts`, igual que la paleta. Al abrir el… |
| [`WindowsIntegrationSettings.svelte`](src/components/WindowsIntegrationSettings.svelte.md) | 472 | La parte nueva de «Integración de Windows» en Ajustes (11-12): abrir desde otros programas (`externalControl`, `externalOpenTarget`), abrir aquí como administrador, «terminal»… |

## `src/lib/`

| Archivo | Líneas | Qué es |
|---|---|---|
| [`agent-chat-history.ts`](src/lib/agent-chat-history.ts.md) | 238 | Lógica pura del historial de los chats (23-11): `newChatId`, el título automático (`autoTitle`), lo que se guarda de cada mensaje (`toStoredMessages`: una respuesta a medias… |
| [`agent-chat.ts`](src/lib/agent-chat.ts.md) | 257 | Lógica pura del chat de agentes: `splitAgentAnswer` (texto y bloques ```código```, también un bloque sin cerrar mientras llega) y `stripAnsi`. La prueba… |
| [`api.ts`](src/lib/api.ts.md) | 1012 | Envoltorios tipados de todos los comandos y eventos; cola y época de entrada por pestaña; APIs de ventana, diálogos y portapapeles. |
| [`appState.svelte.ts`](src/lib/appState.svelte.ts.md) | 927 | `AppStore`: pestañas, paneles, inventario, preferencias y serialización de operaciones de ciclo de vida. |
| [`banner-image.ts`](src/lib/banner-image.ts.md) | 268 | Imagen a la izquierda del banner: `findBannerBlocks` reconoce cada banner por su título tras un margen de 10 a 42 espacios, el que dejó el backend al imprimirlo… |
| [`browser-context-menu.ts`](src/lib/browser-context-menu.ts.md) | 55 | Quita el menú del clic derecho del navegador interno («Atrás», «Actualizar», «Imprimir») donde la app no pone uno suyo; lo deja en campos de texto y sobre texto seleccionado… |
| [`busy-tabs.ts`](src/lib/busy-tabs.ts.md) | 281 | Pestañas ocupadas (26-11), puro para probarlo en Node: `commandLabel` (el nombre de la orden para la pestaña), `classifyCommand` (registros, servidores, compilaciones,… |
| [`command-history.ts`](src/lib/command-history.ts.md) | 36 | Órdenes escritas, puro para probarlo en Node: `rememberCommand` (sin vacías, sin duplicados, sin pegados de varias líneas, hasta 1000) y `searchCommands` (palabras en cualquier… |
| [`command-marks.ts`](src/lib/command-marks.ts.md) | 258 | Marcas OSC 133, puro para probarlo en Node: `CommandTracker` (qué es una orden, cómo acabó y cuánto tardó; `appCommand` apunta la orden que escribe un botón, que la pestaña no… |
| [`command-palette.ts`](src/lib/command-palette.ts.md) | 577 | Registro y filtrado de la paleta, puro para probarlo en Node: `PALETTE_APP_ACTIONS` (acciones de `runAppAction` con su atajo y su comando `:` equivalente),… |
| [`dependency-check.ts`](src/lib/dependency-check.ts.md) | 72 | Lo que hace el panel de «Entorno y dependencias» con la respuesta de `install_check`, puro para probarlo en Node: `isInstallAction`, `isDiagnosticAction`, `keepsWhenAbsent`… |
| [`first-steps.ts`](src/lib/first-steps.ts.md) | 258 | Los pasos de las dos guías: la básica (`FIRST_STEPS`, 10) y la avanzada (`ADVANCED_STEPS`, 16), con el selector del botón que resalta cada paso, las órdenes que enseña para… |
| [`floating-tip.ts`](src/lib/floating-tip.ts.md) | 65 | Posición de tarjetas flotantes (`position: fixed`) dentro de un panel: `placeFloatingTip` calcula en coordenadas de la ventana junto a la fila (debajo, o encima si no caben… |
| [`full-screen-app.ts`](src/lib/full-screen-app.ts.md) | 147 | Modo pantalla completa de una pestaña: `fullScreenTransition` decide, a partir de los DECSET/DECRST que pasan por xterm, cuándo un programa usa la pantalla alternativa… |
| [`input-selection.ts`](src/lib/input-selection.ts.md) | 127 | Cortar o borrar una selección de la línea que se escribe: `promptInputStart` (dónde acaba el prompt), `columnAtTextIndex`/`contentEndColumn` (texto a celdas, caracteres… |
| [`keyed-serial-queue.ts`](src/lib/keyed-serial-queue.ts.md) | 18 | Cola serial por clave para operaciones concurrentes. |
| [`link-cache.ts`](src/lib/link-cache.ts.md) | 34 | `invalidateLinkCache`: xterm guarda por fila los enlaces bajo el ratón y no los vuelve a pedir mientras el ratón siga en esa fila; tras cada escritura se olvida esa fila para… |
| [`localization.ts`](src/lib/localization.ts.md) | 56 | Comparación y búsqueda localizada; texto de marca por plataforma. |
| [`ltools-selection.ts`](src/lib/ltools-selection.ts.md) | 104 | Reconciliación de selección de acciones LTools guardada, y lo que comparten la Biblioteca y la paleta de comandos: clave de almacenamiento por sistema… |
| [`notices.ts`](src/lib/notices.ts.md) | 167 | Los avisos que la app saca por su cuenta (`NOTICE_SETTINGS`, 17-11): cada uno con el ajuste que apaga su «No volver a mostrar» y dónde está su única casilla en Ajustes… |
| [`panels.svelte.ts`](src/lib/panels.svelte.ts.md) | 45 | Panel activo y navegación entre superficies. |
| [`performance.ts`](src/lib/performance.ts.md) | 103 | Marcas de tiempo y métricas `frontend.performance`. |
| [`profile-update.ts`](src/lib/profile-update.ts.md) | 63 | El aviso de guardar en el perfil los ajustes cambiados (21-11): `preferencesFingerprint` (huella sin lo que la app escribe sola), `latestProfile` y `shouldOfferProfileUpdate`.… |
| [`settings-draft.ts`](src/lib/settings-draft.ts.md) | 35 | El borrador de Ajustes mientras carga (09-12): `draftAfterLoad` pone lo que el usuario tocó mientras se leían los valores encima de lo recién leído, en vez de perderlo. |
| [`settings-reset.ts`](src/lib/settings-reset.ts.md) | 205 | Reparto de las preferencias en los apartados de «Restablecer» (`RESET_GROUPS`, con su riesgo: `safe`, `caution` o `danger`), `keysForGroups`, `dangerousGroups` y `tabState`.… |
| [`settings-search.ts`](src/lib/settings-search.ts.md) | 86 | Buscador de Ajustes: `foldSearchText` (sin mayúsculas ni tildes), `settingsSearchVisibility` (qué títulos de sección, encabezados, filas y notas se ven para una búsqueda) y… |
| [`shortcuts.ts`](src/lib/shortcuts.ts.md) | 265 | Normalización, comparación y defaults de atajos, incluido `shortcutCommandPalette` (`Ctrl+Shift+P`). |
| [`sixel-conpty.ts`](src/lib/sixel-conpty.ts.md) | 161 | Imágenes Sixel alineadas con ConPTY: ConPTY las mide como un VT340 (celda virtual de 10×20 y píxel 2:1 salvo atributos de trama) y baja `floor(alto·aspecto/20)` filas; antes de… |
| [`terminal-columns.ts`](src/lib/terminal-columns.ts.md) | 243 | Cálculo de columnas de reserva, entrada y salida visible. |
| [`terminal-links.ts`](src/lib/terminal-links.ts.md) | 86 | Enlaces de la salida: `TERMINAL_LINK_REGEX` (la expresión estricta de `@xterm/addon-web-links` ampliada a `file://`; las rutas sueltas no se detectan para no subrayar cada… |
| [`terminal-prompt.ts`](src/lib/terminal-prompt.ts.md) | 106 | Reconocimiento de prompt y señales de disponibilidad de REPL. |
| [`terminal-ready.ts`](src/lib/terminal-ready.ts.md) | 29 | Reintento acotado del handshake de disponibilidad. |
| [`terminal-render.ts`](src/lib/terminal-render.ts.md) | 68 | Planificación y refresco final del renderer xterm. |
| [`terminal-scroll.ts`](src/lib/terminal-scroll.ts.md) | 46 | Normalización de delta de rueda y desplazamiento. |
| [`terminalRegistry.ts`](src/lib/terminalRegistry.ts.md) | 156 | Relación `tabId → Terminal` que usa el listener único de `App.svelte`, y `tabId → TerminalControls` (`openSearch`, `saveOutput`, `copyLastOutput`, `jumpToCommand`,… |
| [`theme.ts`](src/lib/theme.ts.md) | 289 | Conversión de preferencias a tema, fuente y cursor xterm. `effectivePalette` (base neutra de «Cian técnico» salvo `themeRecolorAll`, mismas reglas que `effective_palette` en… |
| [`types.ts`](src/lib/types.ts.md) | 1494 | Tipos compartidos de respuestas IPC, acciones, preferencias, inventarios y eventos. |
| [`windows-integration.ts`](src/lib/windows-integration.ts.md) | 76 | Integración con Windows en Ajustes (11-12): el elemento de cada asociación (`associationItem`), si el doble clic está bloqueado por «Abrir con › Siempre» (`associationLocked`),… |

## `src/styles/`

| Archivo | Líneas | Qué es |
|---|---|---|
| [`app.css`](src/styles/app.css.md) | 237 | Layout global, superficies, paneles, scrollbar y variables de tema. |

## `tests/e2e/`

| Archivo | Líneas | Qué es |
|---|---|---|
| [`fake-ai-tui.mjs`](tests/e2e/fake-ai-tui.mjs.md) | 163 | Simulador de una IA de terminal (como `gh.cmd` para GitHub): caja del ancho que anuncia la PTY, spinner redibujado unas 20 veces por segundo con salida sincronizada, modo en… |
| [`footer-paint.mjs`](tests/e2e/footer-paint.mjs.md) | 113 | Lee la captura de WebDriver (PNG) y comprueba que el pie de Ajustes se pinta donde lo pone el DOM (raya magenta del escenario `settings-nav`, 07-12). |
| [`powershell-env.mjs`](tests/e2e/powershell-env.mjs.md) | 32 | Quita el `PSModulePath` heredado de PowerShell 7 (`dropPowerShell7ModulePath`, `windowsPowerShellEnvironment`) para que los `powershell.exe` 5.1 que lanzan las pruebas carguen… |
| [`run-scenario.mjs`](tests/e2e/run-scenario.mjs.md) | 106 | Lanza un escenario del smoke con informe, log y límite de tiempo; sus capturas y vídeo van a `<id>-captures` junto al informe (`E2E_CAPTURE_DIR`). |
| [`smoke.mjs`](tests/e2e/smoke.mjs.md) | 21903 | Orquestador WebDriver sobre el binario indicado por `E2E_BINARY`; produce JSON, capturas y vídeo. |
| [`suites.mjs`](tests/e2e/suites.mjs.md) | 314 | Catálogo único de suites E2E y niveles de validación (`-FullTests`, `-ReleaseValidation`). |
| [`terminal-url-matcher.mjs`](tests/e2e/terminal-url-matcher.mjs.md) | 22 | — |
| [`toolbar-layout.mjs`](tests/e2e/toolbar-layout.mjs.md) | 49 | Se ejecuta tanto en WebView2 como en WebKit: no usa referencias WebDriver ni el ancho del contenedor como sustituto del ancho de sus botones. |
| [`windows-path-guard.mjs`](tests/e2e/windows-path-guard.mjs.md) | 110 | Copia y restauración exacta del PATH del usuario y del estado de la integración (HKCU). |

## `tests/ui/`

| Archivo | Líneas | Qué es |
|---|---|---|
| [`toolbar.html`](tests/ui/toolbar.html.md) | 6 | — |
| [`toolbar.js`](tests/ui/toolbar.js.md) | 35 | — |

## `windows/`

| Archivo | Líneas | Qué es |
|---|---|---|
| [`build-stages-resume.ps1`](windows/build-stages-resume.ps1.md) | 38 | Al iniciar sesión, relanza la build por etapas que un reinicio dejó a medias (`pendiente.txt`), como mucho dos veces seguidas. |
| [`build-stages.ps1`](windows/build-stages.ps1.md) | 315 | Larga por etapas y reanudable (22-11): comprobación previa opcional, `build.ps1 -FullTests -NoFocusedTests`, una suite cada vez con `run-e2e-suite.mjs` y veredicto; estado en… |
| [`build.ps1`](windows/build.ps1.md) | 3201 | — |
| [`default-terminal-suspend.ps1`](windows/default-terminal-suspend.ps1.md) | 147 | Aparta durante una build la terminal predeterminada de WTerminal y la repone al terminar (lo llaman `windows/build.ps1` y el orquestador de la VM; quien la aparta es quien la… |
| [`e2e-elevated.ps1`](windows/e2e-elevated.ps1.md) | 145 | E2E elevado con UAC en host Windows. |
| [`make-latest.ps1`](windows/make-latest.ps1.md) | 215 | La versión «Latest» (21-11): copia una release ya hecha con «Latest» en lugar del número, comprueba antes sus sumas, calcula `SHA256SUMS.txt`, lo firma como la build y deja… |
| [`test-installer-elevated.ps1`](windows/test-installer-elevated.ps1.md) | 82 | — |
