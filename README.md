# WTerminal / LTerminal (1.0.0)

---

Terminal multipestaña de escritorio construida sobre Tauri 2, Rust y xterm.js.
Detecta las shells, distribuciones WSL, contenedores Docker y dispositivos
Android disponibles en la máquina y los ofrece como entornos intercambiables
dentro de la misma ventana. Instala y mantiene programas y lenguajes desde su
panel de Entorno y dependencias, funciona como hub de proyectos de GitHub y
lanzador de scripts, y trae un chat con agentes de IA que saben usarla.

La aplicación se llama **WTerminal** en Windows y **LTerminal** en Linux. No es
una marca distinta: es la misma base con identidad, identificador y rutas de
datos propias por plataforma (`src-tauri/src/config/identity.rs`).

| | |
|---|---|
| Versión | 1.0.0 |
| Plataformas | Windows 10/11 (x64), Linux (x64) |
| Runtime | Tauri 2 · Rust 1.77+ · Node.js ≥ 22.12.0 (solo para compilar) |
| Licencia | AGPL-3.0-only, y licencia comercial para empresas ([Licencia](documentacion/licencia.md)) |
| Idiomas | Español, inglés, francés, alemán, italiano, portugués, rumano, ruso, ucraniano, polaco, chino, japonés, coreano, hindi y árabe |

## Qué hace

Cada función tiene su página en la [guía de uso](documentacion/uso/README.md):

| Función | En una línea |
|---|---|
| [Pestañas y vista dividida](documentacion/uso/pestanas/README.md) | Una sesión por pestaña y hasta cuatro terminales a la vista; renombrar, color, buscar en lo escrito en todas. |
| [Entornos y shells](documentacion/uso/entornos-y-shells/README.md) | cmd, PowerShell, Git Bash, cada distro WSL, REPL, shells de administrador (gsudo, NSudo) y asistentes de IA, detectados solos; cambiar de entorno conserva la carpeta. |
| [Entorno y dependencias](documentacion/uso/entorno-y-dependencias/README.md) | Instalar, actualizar y desinstalar lenguajes, frameworks, WSL, contenedores, IA y más desde un panel; cada orden se ve en su pestaña. |
| [Proyectos y GitHub](documentacion/uso/proyectos-y-github/README.md) | Repositorios locales y de GitHub, commit, ramas, push, releases y tu cuenta con GitHub CLI. |
| [Biblioteca de scripts](documentacion/uso/biblioteca/README.md) | Tus scripts, encontrados y lanzados en la shell que les toca. |
| [Explorador de archivos](documentacion/uso/explorador.md) | La carpeta de la pestaña, que sigue al `cd`, con las operaciones de archivo de cada día. |
| [Terminal predeterminada de Windows](documentacion/sistema/integracion-con-windows/terminal-predeterminada-el-traspaso-de-consolas.md) | cmd, PowerShell y cualquier consola de Windows se abren en una pestaña de WTerminal, con su banner (Windows 11 22H2+; también las de administrador, con UAC). Se pone y se quita desde Ajustes. |
| [Inteligencia artificial](documentacion/uso/inteligencia-artificial/README.md) | Chat con los agentes instalados, modo consejero cuando falla una orden y una guía para que las IA usen WTerminal. |
| [Paleta de comandos](documentacion/uso/paleta-de-comandos.md) y [órdenes `:`](documentacion/uso/ordenes-y-alias/README.md) | Todo lo que la aplicación sabe hacer, buscando (`Ctrl+Shift+P`) o tecleando (`:style`, `:theme`, `:panel`, `:set`…). |
| [Marcas de orden](documentacion/uso/marcas-de-orden.md) | Saltar entre órdenes, ver las que fallan con su código y copiar la salida de la última. |
| [Atajos](documentacion/uso/atajos/README.md), [configuración](documentacion/uso/configuracion/README.md) e [idiomas](documentacion/uso/idiomas.md) | Todo se cambia desde Ajustes, sin reiniciar, con buscador; 15 idiomas, 15 [estilos](documentacion/uso/configuracion/estilos.md) de color y los que guardes, y diez [temas](documentacion/uso/configuracion/temas-instalables.md) que cambian qué botones hay, dónde van y qué forma tienen; se hacen más en un editor con vista previa de cada parte y se comparten en un archivo. |
| [Ajustes de tus programas](documentacion/uso/configuracion/programas-cmd-powershell-y-git.md) | 259 ajustes de 29 programas de la terminal (cmd, PowerShell, Git, WSL, Docker, npm, Python, Rust…) desde la misma ventana, con «Deshacer». |
| [Perfiles portables y plugins](documentacion/uso/perfiles-y-plugins/README.md) | Llevar tu configuración a otro equipo y ampliar lo que se detecta. |

## Descargar

Cada [release](https://github.com/Darkeiser003/Terminal/releases) trae, para
Windows, el instalador (`WTerminal-<versión>-x64-setup.exe`) y la aplicación
sin instalar (`WTerminal-Unpacked-<versión>.zip`: se extrae y se abre); para
Linux, LTerminal. El instalador deja
elegir la integración con Windows, más de cien ajustes de partida y cualquiera
de los 513 programas del catálogo (shells, lenguajes, frameworks, herramientas,
IA y distribuciones de WSL); el desinstalador, qué quitar además de
WTerminal. Ver [Instalación](documentacion/uso/instalacion/README.md).

- **Comprobar lo descargado:** cada archivo está en `SHA256SUMS.txt`, firmado
  con Ed25519 y con OpenSSH; su cabecera dice qué sistemas cubre. La app solo
  se actualiza sola si las dos firmas son válidas.
- **El informe de la versión:** `WTerminal-<versión>-informe-windows-x64.zip`
  cuenta qué es la versión, cada función y cada ajuste explicados, cómo se ha
  probado, en cifras, y el resultado de cada prueba. Extráelo entero y abre `Informe.html`:
  los vídeos de las pruebas, con sus marcas de tiempo, se abren desde él
  porque van al lado, en `Adjuntos/`. Linux trae el suyo.

## Cómo se prueba cada versión

Cada build se valida entera antes de publicarse: las comprobaciones del código
(`npm run check`: tipos, formato, clippy, más de 1200 pruebas de Rust y los
contratos), y después la aplicación de verdad, abierta, tecleada y pulsada como
lo haría una persona: el recorrido completo, grabado en vídeo, y lo demás
en 9 suites: regresiones enfocadas, el catálogo de dependencias, el instalador y lo que
deja instalado, acciones de administrador reales, los entornos
opcionales y, con todo verde, las pruebas que alguna vez fallaron a ratos,
tres veces cada una. Antes de cada commit, `npm run ci:github` ensaya en el PC
las comprobaciones de GitHub. Ver [Probar](documentacion/desarrollo/pruebas/README.md)
y [Versiones](documentacion/versiones/README.md).

## Documentación

Toda la documentación está en [`documentacion/`](documentacion/README.md),
organizada por temas y con una página por función. Si es la primera vez,
empieza por [Empezar en cinco minutos](documentacion/uso/empezar.md).

| Carpeta | Para qué | Empieza por |
|---|---|---|
| [Guía de uso](documentacion/uso/README.md) | Todo lo que se puede hacer con WTerminal, función por función: pestañas, atajos, paleta, órdenes internas, entornos, Entorno y dependencias, Proyectos y GitHub, Biblioteca, explorador, IA, configuración, perfiles, idiomas y problemas conocidos. | [Empezar](documentacion/uso/empezar.md) · [Glosario](documentacion/uso/glosario.md) |
| [Flujos](documentacion/flujos/README.md) | Cada acción de principio a fin: lo que ve el usuario, cada paso por el código, qué puede fallar, qué mirar en los registros y qué lo prueba. | [Abrir una pestaña y escribir](documentacion/flujos/abrir-una-pestana-y-escribir.md) |
| [Sistema e integración](documentacion/sistema/README.md) | La línea de órdenes, la integración con Windows (pestañas desde fuera, tubería de control, traspaso de consolas, Explorador), los datos y registros, y la seguridad. | [Integración con Windows](documentacion/sistema/integracion-con-windows/README.md) |
| [Desarrollo](documentacion/desarrollo/README.md) | Preparar el entorno, la estructura del repositorio, las convenciones, los scripts npm, compilar, probar y publicar. | [Estructura del repositorio](documentacion/desarrollo/estructura-del-repositorio.md) · [Convenciones](documentacion/desarrollo/convenciones.md) |
| [Arquitectura](documentacion/arquitectura/README.md) | Cómo está hecho por dentro: capas, tecnologías, diagramas, flujos de ejecución, mapa del código y contrato IPC. | [Visión general](documentacion/arquitectura/vision-general.md) |
| [Referencia del código](documentacion/referencia/codigo/README.md) | Una página por archivo, generada del código: qué es, sus funciones, comandos IPC, eventos, ajustes, quién lo usa y lo que garantizan sus pruebas. | [`api.ts`](documentacion/referencia/codigo/src/lib/api.ts.md) |
| [Versiones](documentacion/versiones/README.md) | El contenido explicado del informe de cada versión y cómo se rellena antes de publicarla. | [1.0.0](documentacion/versiones/1.0.0.json) |

Para proponer cambios, consulta [CONTRIBUTING.md](CONTRIBUTING.md); los
reportes de seguridad se reciben por el canal privado de
[SECURITY.md](SECURITY.md).

## Créditos

Desarrollado por [Darkeiser003](https://github.com/Darkeiser003). Las acciones
operativas se publican y mantienen en
[LTools / WTools](https://github.com/Darkeiser003/Tools).

En colaboración con [Christianlg97](https://github.com/Christianlg97),
desarrollador del proyecto WinSlim, que ha aportado a WTerminal sus ideas, sus
conocimientos de Windows y su tiempo.
