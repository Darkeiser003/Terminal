# WTerminal · Pegar, cerrar y recuperar pestañas

[WTerminal](../../../README.md) › [Documentación](../../README.md) › [Guía de uso](../README.md) › [Pestañas y vista dividida](README.md)

## 10. Pegar, cerrar y recuperar pestañas

Cuatro ajustes de **Ajustes › Terminal › Pegar, cerrar y recuperar pestañas**,
todos encendidos de fábrica. También los ofrece el instalador, y
«Restablecer» los tiene en un apartado propio.

### 10.1 Pegar varias líneas

Antes de pegar más de una línea sale una ventana con el texto que se va a
pegar. Vale para todas las formas de pegar: `Ctrl+Shift+V`, `Ctrl+V`,
`Mayús+Insert`, el menú y el clic derecho.

| Shell | Qué hace con las líneas | Qué dice la ventana |
|---|---|---|
| cmd, y las que no piden el pegado entre corchetes | Ejecuta cada una nada más llegar | «Esta shell puede ejecutar cada línea nada más pegarla.» |
| bash, zsh, fish y las que lo piden (`DECSET 2004`) | Las recibe juntas y espera al Intro | «Esta shell las recibe juntas y no ejecuta nada hasta que pulses Intro.» |

- Un salto de línea al final no cuenta como otra línea: una sola orden copiada
  con su salto se pega sin preguntar.
- Dentro de un programa a pantalla completa (vim, una IA) no se pregunta.
- Lo pegado se limpia de caracteres de control: un texto copiado de una web no
  puede cerrar el pegado por su cuenta y ejecutar lo que venga detrás.

| Ajuste | Qué cambia |
|---|---|
| `pasteWarning` | Preguntar antes de pegar varias líneas |
| `pasteWarningHeld` | También cuando la shell espera al Intro |

### 10.2 Cerrar con algo en marcha

Al cerrar una pestaña, o la ventana, con órdenes en marcha se pregunta antes y
se dice cuáles se van a cortar. Una pestaña en su prompt se cierra sin más.

Hacen falta las [marcas de orden](../marcas-de-orden.md#marcas-de-orden)
(`terminalCommandMarks`): sin ellas no se sabe si una orden sigue. Se apaga con
`closeWarning`. La pregunta de la cola que instala programas es otra y no
depende de este ajuste, porque cortar una instalación puede dejarla a medias.

### 10.3 Recuperar las pestañas

Al abrir WTerminal vuelven las pestañas de la última vez: su entorno, su
carpeta, su nombre, su color, el orden, cuál estaba activa y la vista dividida.
**No se repite ninguna orden** ni vuelve lo que había escrito en pantalla.

- Se guardan en `pestanas.json`, junto a `settings.json`. Con
  `restoreTabs` apagado, ese archivo se borra.
- Si se abre WTerminal con una carpeta, una orden o una consola traspasada, se
  abre eso y no lo de la última vez.
- Con varias ventanas abiertas, solo la primera guarda y recupera.
- La carpeta de una pestaña de WSL vuelve con `wsl --cd`. Si una carpeta ya no
  existe, la pestaña se abre en la de siempre.
- Una pestaña cuyo entorno aún no se ha detectado se abre cuando aparece.

### 10.4 Volver a abrir la última cerrada

`Ctrl+Shift+Z` (`shortcutReopenTab`), o «Volver a abrir la última pestaña
cerrada» en la [paleta](../paleta-de-comandos.md), abre otra vez la última
pestaña que se cerró, con su entorno, su carpeta, su nombre y su color. Se
puede repetir para ir hacia atrás. Dura lo que la ventana.

```mermaid
flowchart TD
  Change["cambia una pestaña:<br/>entorno, carpeta, nombre, color, orden, división"] --> Remember["App.svelte: tabs_remember"]
  Remember --> File[("pestanas.json")]
  Close["cerrar pestaña o ventana"] --> Running{"¿hay una orden en marcha<br/>y closeWarning encendido?"}
  Running -->|"no"| Bye["se cierra"]
  Running -->|"sí"| Ask["ConfirmDialog: qué se va a cortar"]
  Ask -->|"cancelar"| Keep["todo sigue"]
  Ask -->|"cerrar"| Bye
  Bye -->|"una pestaña"| Closed["closedTabs: Ctrl+Shift+Z la devuelve"]
  Open["abrir WTerminal"] --> What{"¿con una carpeta,<br/>una orden o una consola?"}
  What -->|"sí"| That["se abre eso"]
  What -->|"no, y restoreTabs encendido"| Restore["saved_tabs.rs: vuelven las de pestanas.json"]
  File --> Restore
```

---

[← Sin el menú del navegador](sin-el-menu-del-navegador.md)
