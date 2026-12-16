# WTerminal · La batería ampliada, y los fallos que no paran la release

[WTerminal](../../../README.md) › [Documentación](../../README.md) › [Desarrollo](../README.md) › [Compilación y distribución](README.md)

## 9. La batería ampliada, y los fallos que no paran la release

En Windows, la batería ampliada se ejecuta automáticamente tanto en modo
interactivo como no interactivo; solo `-NoExtendedTests` la omite. Las sondas de shells y herramientas se
acumulan aunque alguna falle, de modo que el E2E no se pierde por un único
runtime averiado. Un fallo de sonda, WebDriver, E2E o WSL cruzado ya no impide
comprimir ni publicar la release: se muestra junto al resumen final y el
proceso termina con código 1 para que CI lo detecte. `-StrictTests` sigue
convirtiendo también las ausencias opcionales en ese diagnóstico final. El
informe E2E se conserva en `%TEMP%\wterminal-e2e-<id>.json` cuando falla.

---

[← Argumentos y combinaciones](argumentos-y-combinaciones.md) · [Niveles de validación (Windows) →](niveles-de-validacion-windows.md)
