# WTerminal · El menú de `build-tools/`

[WTerminal](../../../README.md) › [Documentación](../../README.md) › [Desarrollo](../README.md) › [Compilación y distribución](README.md)

## 1. El menú de `build-tools/`

Para no tener que recordar las combinaciones de argumentos, el punto de entrada
recomendado es el menú de `build-tools/`:

```bash
bash build-tools/build.sh
```

```powershell
powershell -ExecutionPolicy Bypass -File build-tools/build.ps1
```

Desde el 22-11 (Romen: «modularizar el script: builds de este sistema, del
otro, test y firma») el menú principal va por pasos:

| Opción | Qué hace |
|---|---|
| 1. Compilar para este sistema | Asistente: **tipo** (depuración, rápida, portable, completa, completa por etapas y reanudable, completa + «Latest»; en Linux, depuración, rápida y AppImage rápida, sin pruebas ampliadas o completa), **etiqueta**, **pruebas** (ninguna, básicas, completas, completas + suites de release, reducida, o elegir suites o escenarios para después), **firma** (sí/no y carpeta de claves, que recuerda), **copia adicional** (carpeta, que recuerda, y subcarpeta) y un resumen antes de empezar |
| 2. Compilar para el otro sistema | Linux desde Windows (WSL) o Windows desde Linux (MinGW, Wine) |
| 3. Probar una build ya compilada | Sin recompilar: elige la build (depuración, rápida, release desempaquetada u otra ruta, con su fecha) y las pruebas (focused, full, `intermitentes`, `nuevas`, escenarios concretos N veces, las de release, el instalador o la instalación real del catálogo) |
| 4. Firmar una build ya compilada | `scripts/sign-build.mjs`: `SHA256SUMS.txt` de release\, de otra carpeta o de archivos concretos, firmado con Ed25519 y SSH y verificado |
| 5–7 | Pruebas del código, desarrollo y preview, y limpieza, como antes |
| 8. Todas las opciones de compilar de antes | El submenú de siempre, por si se busca una combinación concreta |

Piezas nuevas que usa:

- `windows/build-stages.ps1`: la larga por etapas (comprobación previa
  opcional, compilar, una suite cada vez y veredicto). Cada etapa se apunta en
  `artifacts\build-stages\<etiqueta>\estado.txt`: relanzarla con la misma
  `-Label` repite solo lo que faltaba, y también la comprobación o la
  compilación si fallaron (las suites que fallaron no: quedan para el
  veredicto). Con `-ResumeAfterReboot` y
  `-InstallResumeAtLogon`, `windows/build-stages-resume.ps1` la relanza al
  iniciar sesión tras un reinicio (como mucho dos veces seguidas; para
  cancelarlo, borrar `artifacts\build-stages\pendiente.txt`). Al terminar,
  también con fallos, deja el informe de la versión en
  `artifacts\release-report\<etiqueta>` (página y zip): lo firma Darkeiser003
  (`-ReportCoauthor` añade coautores), cuenta qué trae respecto a lo publicado
  en GitHub, leído del código, y cómo se ha validado (tiempos, cada prueba,
  capturas, vídeos y registros); `-NoReport` lo salta (07-12 y 08-12). Las tildes de
  `build.log`: Windows PowerShell 5 lee la salida de node, cargo y npm (UTF-8)
  con la página de la consola (850) y salía «Versi├│n» (309 líneas por build
  hasta la 119). `Repair-ConsoleLine` arregla solo el texto del registro: una
  línea que, vuelta a la página de la consola, es UTF-8 válido se leyó mal; una
  bien leída no lo es y se deja. La página de la consola no se cambia, porque
  las suites la heredan.
- `scripts/dev-test.mjs --suite <suites>`: una suite entera con sus
  repeticiones; la suite `intermitentes` repite tres veces cada prueba que
  alguna vez falló (`INTERMITTENT_REPEAT` en `tests/e2e/suites.mjs`; eran
  cinco hasta el 05-12). No entra en la build larga: son 84 pasadas, cerca de
  55 min (con cinco eran 140 y 1 h 30, casi la mitad de una build). Solo se
  pasa en las builds de release que ya salieron verdes en todo lo demás:
  relanzar `build-stages.ps1` con la misma `-Label` y
  `-Suites ...,intermitentes` corre solo esa suite sobre la misma release, y
  el veredicto de la build pasa a contarla. En las builds de desarrollo no se
  pasan; para confirmar un arreglo concreto, `--only <escenario> --repeat N`.
- `scripts/sign-build.mjs`: firmar lo ya compilado.

El menú organiza las tareas por resultado: desarrollo y preview, compilación,
pruebas/smoke sin recompilar y limpieza. Permite compilar frontend, backend,
Linux y Windows de forma individual, combinar frontend/backend o las dos
plataformas, elegir release completa, rápida o sin pruebas ampliadas, ejecutar
la E2E sobre un ejecutable ya existente y levantar el preview web funcional sin
Tauri. Este último usa `dist-preview/`, muestra una terminal simulada con
pestañas y comandos de demostración (`help`, `update`, `upgrade`, `clear`) y no
debe confundirse con una validación del backend real. En Linux pregunta antes
de instalar dependencias del sistema; en Windows avisa antes de iniciar el
builder, que puede preparar Node.js, Rust o herramientas de Visual Studio si
faltan. `release/` se conserva al limpiar; `dist-preview/` es
salida temporal ignorada.

La opción **Scripts npm** enumera dinámicamente todas las acciones declaradas en
`package.json`, permite buscarlas y ejecutarlas con sus argumentos. Usa `npm`
cuando está disponible y `pnpm` como alternativa, por lo que también funciona
en instalaciones Windows sin `npm` global. El comando equivalente para una
terminal es `node scripts/package-scripts.mjs list` o
`node scripts/package-scripts.mjs run <script> [argumentos]`.

---

[Permisos de administrador al arrancar →](permisos-de-administrador-al-arrancar.md)
