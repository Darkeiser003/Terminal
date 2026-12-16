# WTerminal · Niveles de validación (Windows)

[WTerminal](../../../README.md) › [Documentación](../../README.md) › [Desarrollo](../README.md) › [Compilación y distribución](README.md)

## 10. Niveles de validación (Windows)

### 10.1 Los niveles

Todas las pruebas E2E salen de un catálogo único, `tests/e2e/suites.mjs`, y
pasan por el mismo ejecutor, `scripts/run-e2e-suite.mjs`, que deja un resumen
comparable (`summary.md`) con el resultado, la duración y el detalle de cada
escenario.

| Nivel | Qué ejecuta |
|---|---|
| `-NoExtendedTests` | Solo el smoke mínimo de arranque (iteración de desarrollo). |
| Por defecto o `-FullTests` | Checks, sondas de shells/herramientas, recorrido E2E completo sobre el ejecutable y sobre el portable de un solo archivo (copiado solo a una carpeta vacía), y la suite `focused` de regresiones (pie de Ajustes, Entornos y descargas, PATH, escribir tras redimensionar, entrada en cola, primera orden en pestañas nuevas ×3 y con la carrera forzada, casilla diminuta que crece, seguimiento del cursor en entradas largas, integridad horizontal, estilos ANSI, parpadeo del cursor, selección con el ratón, anchos Unicode, imágenes Sixel, sugerencias con el color elegido en Ajustes en cada shell, asistentes de IA con Claude Code de la app de escritorio y una acción de cmd en una sola línea, y apariencia: temas sobre la base neutra, recolorear todo, tema propio, paleta ANSI propia y Biblioteca abierta al marcar). |
| `-ReleaseValidation` | Todo lo anterior más el recorrido completo con vídeo, descargas reales con pip/npm/Deno/Bun/Go (necesita red), la auditoría completa del catálogo de dependencias y una instalación real del NSIS: un único aviso de UAC, comprobación de archivos, registro, accesos directos y binario, E2E sobre lo instalado y desinstalación verificada. Es el nivel que permite dar una release por buena. |
| `-QuickValidation` | Las mismas comprobaciones sin repetirlas: un solo recorrido completo, con vídeo y sobre la carpeta desempaquetada; la suite `distribution` (shells, un REPL, paneles y PATH) sobre el portable y sobre lo instalado, que llevan los mismos archivos comprobados por hash; `focused`, descargas e instalador igual; y la auditoría solo recorre acción por acción en su segunda pasada, con menos fotogramas por segundo y sin segmentos nativos. Tarda alrededor de un tercio menos. |

### 10.2 Piezas sueltas y suites sin recompilar

Las piezas de `-ReleaseValidation` también se pueden pedir sueltas con
`-VideoTest`, `-DownloadTests`, `-DependencyAudit` e `-InstallerTest`, y
`-NoFocusedTests` omite la suite de regresiones. Las suites se ejecutan al
final, contra los artefactos ya firmados, y su resumen queda en
`artifacts/release-validation/WTerminal-<versión>-<fecha>/summary.md`. La
prueba del instalador se niega a actuar si ya hay un WTerminal instalado (no
toca la instalación del usuario) y deja el equipo como estaba. Las suites
avisan si el procesador está cargado al empezar, porque los E2E dependen de
tiempos, y comprueban que el PATH del usuario queda idéntico.

Sin recompilar: `npm run e2e:suite -- --binary <wterminal.exe> --suite focused,video`
(`--list` muestra el catálogo, `--level release` lo selecciona todo y `--only appearance,shell-assist` repite solo esos escenarios) y
`npm run e2e:installer -- --installer release\WTerminal-<versión>-x64-setup.exe`.

### 10.3 La versión y los pasos de cada build

Al comenzar, los scripts de empaquetado preguntan la versión a generar y
proponen la actual; pulsar Enter la conserva. Se puede evitar el diálogo con
`-Version 1.0.0 -NonInteractive` en Windows o `--version 1.0.0` en Linux.

Cada script comprueba los requisitos, instala dependencias, pasa `npm run check`,
compila, monta el artefacto, hace una comprobación de humo (abre la app y mira
que no se cierre sola) y publica la release con su SHA-256 en `release/`.
Por defecto los builders publican ahí. `LTERMINAL_RELEASE_DIR` permite elegir
otra carpeta; las rutas relativas se resuelven desde la raíz del proyecto. Para
mantener la estructura estándar, usa `LTERMINAL_RELEASE_DIR="$PWD/release"`:
Linux y Windows cruzado publicarán en la única carpeta de artefactos del
proyecto.

### 10.4 El manifiesto y el volcado a disco

El manifiesto `SHA256SUMS.txt` se actualiza por artefacto y de forma atómica:
conserva los hashes de las demás arquitecturas, plataformas y perfiles de la
misma versión, y solo sustituye la entrada del archivo que se acaba de generar.
Las builds tampoco eliminan AppImage/ZIP anteriores del directorio de release.
En Windows, tras firmar, `Sync-PublishedFiles` vuelca a disco cada archivo de
`release\` (`FlushFileBuffers`): un apagado brusco a los pocos minutos de un
build dejó el instalador con su final a ceros y `SHA256SUMS.txt`, `.sig` y
`.sshsig` llenos de ceros porque Windows aún no los había escrito.

### 10.5 La comprobación de enlaces

La comprobación estricta de enlaces distingue HTTP de repositorios Git: las
URLs normales usan el timeout corto configurado y `git ls-remote` dispone de
hasta 30 segundos y reintentos propios, para no rechazar una build porque la
negociación de un repositorio grande tarde más que una petición web.
`git ls-remote` se lanza sin ayudantes de credenciales ni preguntas
(`credential.helper=`, `GIT_TERMINAL_PROMPT=0`, `GCM_INTERACTIVE=never`): un
repositorio inexistente o privado falla al instante como enlace roto en vez de
abrir Git Credential Manager y su inicio de sesión en el navegador en mitad del
build. Los tests de «Mi GitHub» usan la cuenta fixture `owner`.
También respeta la plataforma: las fuentes AUR no bloquean una build nativa de
Windows y sí se comprueban en Linux o dentro de WSL; las URLs fijas de fixtures
de tests y el esquema remoto de Tauri no se consideran dependencias de red del
build.
Los enlaces que solo son destinos informativos de una acción de usuario se
comprueban igualmente, pero están marcados como no bloqueantes: por ejemplo,
`www.codeweavers.com` se abre en el navegador y no aporta ningún archivo al
binario, y `ffmpeg.org` solo aparece en el mensaje que pide instalar ffmpeg a
mano (el builder lo instala con WinGet). Si ese tercero responde con timeout/5xx, el informe muestra un aviso y
la build estricta continúa; una URL que sí sea fuente o dependencia de build
sigue siendo un fallo estricto.

No se descargan las URL que no pueden ser destinos reales: hosts locales, los
dominios reservados para ejemplos y pruebas (`example.com`, `example.net`,
`example.org`, `.example`, `.test` e `.invalid`, RFC 2606 y 6761) y los
fragmentos sin dominio completo (`https://ex`, `https://xn--`) con los que los
tests de enlaces clicables trocean una URL. `scripts/verify-links.mjs`
comprueba esas reglas al arrancar.

Cada URL HTTP se prueba con HEAD y GET en dos intentos de 8 s
(`LTERMINAL_LINK_CHECK_TIMEOUT_MS`, `LTERMINAL_LINK_CHECK_RETRIES`). Si todos
agotan el plazo, un último GET con el triple de plazo decide antes de dar la
URL por caída: un servidor lento (ffmpeg.org tardó más de 8 s una vez y paró
una build de release en la VM) ya no detiene la build, y una URL caída de
verdad sigue fallando.

Si el equipo está temporalmente sin DNS o sin acceso a Internet, se puede
comprobar y compilar con `LTERMINAL_LINK_CHECK=warn npm run check` o anteponer
`LTERMINAL_LINK_CHECK=warn` a `npm run build`, `npm run dist:linux` o
`npm run dist:win:linux`. En ese modo las URLs y los registros externos quedan
marcados como avisos y no se consideran validados; para publicar una release
conviene repetir después el ciclo estricto con red disponible. En Windows
nativo, `windows\build.ps1 -AllowOfflineChecks` aplica este modo a toda la
build, incluidas las comprobaciones que lanza `prebuild`.

---

[← La batería ampliada, y los fallos que no paran la release](la-bateria-ampliada-y-los-fallos-que-no-paran-la-release.md) · [Resumen al final de la build →](resumen-al-final-de-la-build.md)
