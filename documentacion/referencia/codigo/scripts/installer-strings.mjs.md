# `scripts/installer-strings.mjs`

[Documentación](../../../README.md) › [Referencia del código](../README.md) › `scripts/installer-strings.mjs`

**Qué es** (del [mapa del código](../../../arquitectura/mapa-del-codigo/README.md)): Escribe `src-tauri/windows/installer/strings.nsh`, los textos del instalador en 15 idiomas, desde `src-tauri/locales`, y `settings.nsh`, los ajustes que ofrece, desde `default_settings.toml`. `verify-i18n.mjs` falla si no están al día.

**Lo que dice el propio archivo:**

> Los textos del instalador NSIS salen del catálogo de idiomas de la app
> (src-tauri/locales): `node scripts/installer-strings.mjs` escribe
> src-tauri/windows/installer/strings.nsh, y verify-i18n comprueba que está al día.
> Y con ellos los ajustes de la página de componentes (settings.nsh): cada
> casilla sale con el valor de fábrica de default_settings.toml.

*JavaScript (Node) · 263 líneas*

## Funciones

| Nombre | Tipo | Qué hace |
|---|---|---|
| `INSTALLER_STRINGS_FILE` | constante | — |
| `INSTALLER_SETTINGS_FILE` | constante | — |
| `installerSettings` | función | settings.nsh: `WT_SETTINGS` recorre pestañas y ajustes, `WT_CHOICES` los desplegables y `WT_OPTIONS_<ajuste>` sus valores. |
| `installerStrings` | función | — |

## Relaciones

**Lo usan:** [`scripts/verify-i18n.mjs`](verify-i18n.mjs.md)
