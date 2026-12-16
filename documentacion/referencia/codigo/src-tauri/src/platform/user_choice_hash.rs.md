# `src-tauri/src/platform/user_choice_hash.rs`

[Documentación](../../../../../README.md) › [Referencia del código](../../../README.md) › `src-tauri/src/platform/user_choice_hash.rs`

**Qué es** (del [mapa del código](../../../../../arquitectura/mapa-del-codigo/README.md)): El `Hash` de `FileExts.<ext>UserChoice` (15-12): MD5 propio y el hash de Windows sobre extensión, SID, ProgID y minuto de escritura, para que el doble clic de los scripts no saque «¿Cómo quieres abrir este archivo?». Puro y probado con valores que Windows acepta.

**Lo que dice el propio archivo:**

> El `Hash` de `FileExts\.<ext>\UserChoice` (15-12, Romen: «si hago doble
> clic me pregunta qué quiero usar»). Cuando una extensión tiene otras apps
> en `OpenWithProgids` (VS Code, Cursor, Zed…) y nadie eligió en «Abrir con
> › Siempre», Windows la resuelve como `Unknown` y saca «¿Cómo quieres abrir
> este archivo?» aunque su tipo de archivo diga «Ejecutar en WTerminal». La
> elección solo vale si lleva este hash: Windows lo calcula sobre la
> extensión, el SID del usuario, el ProgID, el minuto en que se escribió la
> clave y un texto fijo de `shell32.dll`, y descarta la elección si no
> cuadra.
>
> Es puro (sin registro) para probarlo en cualquier sistema; las pruebas
> usan valores que Windows 11 24H2 dio por buenos en la VM.

*Rust · 260 líneas*

## Lo que expone

| Nombre | Tipo | Qué hace |
|---|---|---|
| `user_choice_hash` | función | El `Hash` para `ext` (con el punto, `.sh`), el SID en texto, el ProgID y la hora de escritura de la clave `UserChoice` (FILETIME en UTC). |
| `filetime_utc` | función | FILETIME (UTC, cientos de nanosegundos desde 1601) de una fecha y hora. |

## Relaciones

**Lo usan:** [`src-tauri/src/platform/windows_shell_extras.rs`](windows_shell_extras.rs.md)

## Lo que garantizan sus pruebas

4 pruebas de Rust en este archivo (`cargo test`). Cada nombre es la regla que comprueba:

- Md5 da los valores del rfc
- El filetime es el de windows
- El hash coincide con el que windows acepta
- Los segundos no cuentan y el minuto si
