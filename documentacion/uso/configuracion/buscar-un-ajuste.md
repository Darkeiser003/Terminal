# WTerminal · Buscar un ajuste

[WTerminal](../../../README.md) › [Documentación](../../README.md) › [Guía de uso](../README.md) › [Configuración](README.md)

## 3. Buscar un ajuste

Para encontrar un ajuste sin recorrer las pestañas:

- **Buscar un ajuste…** (bajo las pestañas de Ajustes) enseña a la vez las
  pestañas (Apariencia, Terminal, IA, General, Atajos y Sistema), cada una con su título, y
  solo lo que contiene el texto, sin distinguir mayúsculas ni tildes
  («maximizada», «cursiva», «gsudo»…): la fila que coincide, su encabezado y la
  nota que la acompaña; si coincide un encabezado, todo su grupo. Dice cuántos
  ajustes hay o que no hay ninguno, y `Esc` lo vacía sin cerrar Ajustes
  (`src/lib/settings-search.ts`, `settingsSearchVisibility`).
- Las pestañas largas tienen un **índice** de chips con sus apartados que
  lleva a cada uno: desde 6 apartados (`showSettingsIndex`), que hoy solo
  cumple Comportamiento. Información (4 apartados cortos) lo enseñaba y
  Apariencia y Terminal no, sin un criterio claro.
- Cada ajuste lleva una explicación breve debajo, y al pasar el ratón por la
  fila se ve entera (también cuando el panel estrecho la recorta).
- El pie con «Guardar» va fijo abajo, y los controles llevan un margen de
  desplazamiento (`scroll-margin-bottom`): uno al que se llega con `Tab` queda
  por encima del pie y no debajo. En el E2E, si un clic lo intercepta el pie
  (el control está en la ventana pero tapado), `click` centra el control en su
  scroll y pulsa una vez más; el evento `driver-click-scrolled` lo registra.

---

[← Restablecer](restablecer.md) · [El orden de Comportamiento →](el-orden-de-comportamiento.md)
