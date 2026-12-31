# WTerminal · Accesibilidad

[WTerminal](../../../README.md) › [Documentación](../../README.md) › [Guía de uso](../README.md) › [Configuración](README.md)

## 15. Accesibilidad

Tres ajustes de **Ajustes › Personalización › Accesibilidad**, que se suman al
[alto contraste](estilos.md) de los estilos y al tamaño de la interfaz.

### 15.1 Contraste mínimo del texto de la terminal

Un programa elige sus colores sin saber qué fondo tienes: un azul oscuro sobre
negro, o un gris claro sobre un fondo claro, no se leen. `terminalContrast`
aclara u oscurece **solo** ese texto, lo justo para llegar al contraste pedido;
el que ya se lee conserva su color exacto.

| Valor | Contraste (WCAG 2) |
|---|---|
| `off` | Sin cambios |
| `aa` (de fábrica) | 4,5:1 |
| `aaa` | 7:1 |

Lo hace xterm (`minimumContrastRatio`) al pintar: lo que se copia o se guarda
no cambia.

### 15.2 Lector de pantalla

Con `screenReader` en `auto` (de fábrica), si Windows dice que hay un lector de
pantalla en marcha (Narrador, NVDA, JAWS…), la terminal le va pasando lo que
sale y deja recorrer las líneas. Se mira al abrir y cada vez que se entra en la
ventana, así que se puede encender el lector con WTerminal abierto. `on` lo
deja siempre puesto, para un lector que no se anuncia, y `off` nunca.

### 15.3 Temas de contraste de Windows

Con un tema de contraste puesto en Windows (Configuración › Accesibilidad ›
Temas de contraste), toda la ventana usa sus colores: fondo, texto, bordes, lo
elegido y la terminal, con el texto de la terminal a 7:1 como mínimo. Cambia al
momento, sin reiniciar, y al quitarlo vuelven los tuyos: lo guardado no se toca.

`systemContrast` apagado deja los colores de WTerminal aunque Windows tenga uno
puesto.

---

[← Programas (cmd, PowerShell, Git y más)](programas-cmd-powershell-y-git.md)
