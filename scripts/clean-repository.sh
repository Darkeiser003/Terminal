#!/usr/bin/env bash
# Vista previa por defecto; usa --apply para borrar las salidas conocidas y
# informes Markdown generados, sin tocar documentación mantenida.
set -euo pipefail

script_dir="${BASH_SOURCE[0]%/*}"
if [[ "$script_dir" == "${BASH_SOURCE[0]}" ]]; then
  script_dir='.'
fi
script_dir="$(cd -- "$script_dir" && pwd -P)"
project_root="$(cd -- "$script_dir/.." && pwd -P)"
release_root="$project_root/release"
temp_root="$(cd -- "${TMPDIR:-/tmp}" && pwd -P)"
config_root="${XDG_CONFIG_HOME:-$HOME/.config}"
cache_root="${XDG_CACHE_HOME:-$HOME/.cache}"
apply=false
# --light: solo restos (logs sueltos de la raíz, dist, releases anteriores
# apartadas, evidencias de artifacts/ con más de --keep-days días, temporales de
# pruebas y sesiones muertas). Conserva node_modules, target y los logs de la
# app para que el siguiente build siga siendo rápido.
light=false
keep_days=3

while (( $# > 0 )); do
  case "$1" in
    --apply) apply=true ;;
    --light) light=true ;;
    --keep-days)
      shift
      if [[ ! "${1:-}" =~ ^[0-9]+$ ]]; then
        printf 'Valor no válido para --keep-days: %s\n' "${1:-}" >&2
        exit 2
      fi
      keep_days="$1"
      ;;
    -h|--help)
      printf '%s\n' 'Uso: scripts/clean-repository.sh [--light [--keep-days N]] [--apply]'
      printf '%s\n' 'Sin --apply solo muestra las rutas; con --apply borra salidas y temporales de build/smoke/E2E con nombres propios, además de logs y cachés privadas.'
      printf '%s\n' 'Con --light solo quita restos (logs sueltos, dist, releases anteriores, evidencias de artifacts/ con más de --keep-days días y temporales) y conserva node_modules y target.'
      printf '%s\n' 'release/ y la configuración de usuario se conservan.'
      exit 0
      ;;
    *)
      printf 'Argumento no válido: %s\n' "$1" >&2
      exit 2
      ;;
  esac
  shift
done

if "$light"; then
  generated_directories=(dist dist-preview src-tauri/target/dist/release-anterior)
else
  generated_directories=(
    node_modules .pnpm-store dist dist-preview artifacts
    .cache .parcel-cache .turbo .svelte-kit .scala-build
    coverage .nyc_output test-results playwright-report allure-results
    AppDir target build tmp temp
    src-tauri/target src-tauri/gen
    src-tauri/crates/github-target/target fuzz/target
  )
fi

assert_project_target() {
  local path="$1"
  case "$path" in
    "$project_root"/*) ;;
    *) printf 'Ruta fuera del repositorio: %s\n' "$path" >&2; return 1 ;;
  esac
  case "$path" in
    "$release_root"|"$release_root"/*)
      printf 'Ruta protegida (release/): %s\n' "$path" >&2
      return 1
      ;;
  esac
}

assert_external_target() {
  local path="$1"
  case "$path" in
    "$temp_root"/*|"$config_root"/*|"$cache_root"/*) ;;
    *) printf 'Ruta externa no permitida: %s\n' "$path" >&2; return 1 ;;
  esac
  [[ "$path" != "$temp_root" && "$path" != "$config_root" && "$path" != "$cache_root" ]]
}

external_target_has_symlink_parent() {
  local path="$1" root ancestor
  for root in "$temp_root" "$config_root" "$cache_root"; do
    case "$path" in
      "$root"/*)
        ancestor="${path%/*}"
        while [[ "$ancestor" != "$root" && "$ancestor" == "$root"/* ]]; do
          [[ -L "$ancestor" ]] && return 0
          ancestor="${ancestor%/*}"
        done
        return 1
        ;;
    esac
  done
  return 1
}

appimage_process_paths_loaded=false
appimage_process_paths_verifiable=true
appimage_process_paths=()
appimage_extraction_has_live_process() {
  local target="$1" process_link process_path
  # Leer /proc una sola vez: las extracciones pueden ser varias y el listado
  # completo de procesos se usa para comprobarlas todas.
  if [[ "$appimage_process_paths_loaded" != true ]]; then
    appimage_process_paths_loaded=true
    if [[ ! -d /proc ]] || ! command -v readlink >/dev/null 2>&1; then
      appimage_process_paths_verifiable=false
    else
      for process_link in /proc/[0-9]*/exe /proc/[0-9]*/cwd; do
        [[ -L "$process_link" ]] || continue
        process_path="$(readlink -- "$process_link" 2>/dev/null || true)"
        [[ -n "$process_path" ]] && appimage_process_paths+=("$process_path")
      done
    fi
  fi
  # Si no se puede inspeccionar la tabla de procesos, conservar es lo seguro.
  [[ "$appimage_process_paths_verifiable" == true ]] || return 0
  for process_path in "${appimage_process_paths[@]}"; do
    case "$process_path" in
      "$target"|"$target"/*) return 0 ;;
    esac
  done
  return 1
}

directory_targets=()
add_project_directory() {
  local candidate="$1" resolved existing
  [[ -d "$candidate" ]] || return 0
  local relative="${candidate#"$project_root/"}" ancestor="$project_root" part
  IFS='/' read -r -a path_parts <<< "$relative"
  for part in "${path_parts[@]}"; do
    ancestor="$ancestor/$part"
    if [[ -L "$ancestor" ]]; then
      printf '  Se conserva la salida bajo un enlace simbólico: %s\n' "$relative"
      return 0
    fi
  done
  # Canonicalizar antes de aceptar la ruta impide que un symlink de salida
  # conocido convierta --apply en un borrado fuera del repositorio.
  resolved="$(cd -- "$candidate" && pwd -P)"
  assert_project_target "$resolved" || exit 1
  for existing in "${directory_targets[@]}"; do
    [[ "$existing" == "$resolved" ]] && return 0
  done
  directory_targets+=("$resolved")
}

for relative in "${generated_directories[@]}"; do
  candidate="$project_root/$relative"
  # `cd … && pwd -P` también funciona en Bash mínimos sin depender de realpath.
  add_project_directory "$candidate"
done

# La build Linux aparta node_modules de Windows mientras restaura dependencias
# nativas. Son restos locales del checkout (no rutas de tmp) y pertenecen a la
# misma categoría de salidas generadas que node_modules.
shopt -s nullglob
for candidate in "$project_root"/.node_modules.windows.*; do
  add_project_directory "$candidate"
done
shopt -u nullglob

# Archivos sueltos: logs que algunas builds dejan en la raíz y, en modo ligero,
# las evidencias de artifacts/ más antiguas que --keep-days.
file_targets=()
shopt -s nullglob
for log_file in "$project_root"/*.log; do
  [[ -f "$log_file" && ! -L "$log_file" ]] && file_targets+=("$log_file")
done
shopt -u nullglob
if "$light" && [[ -d "$project_root/artifacts" && ! -L "$project_root/artifacts" ]]; then
  while IFS= read -r -d '' old_entry; do
    assert_project_target "$old_entry" || exit 1
    file_targets+=("$old_entry")
  done < <(find "$project_root/artifacts" -mindepth 1 -maxdepth 1 -mtime "+$keep_days" -print0)
fi

is_generated_directory() {
  local path="$1"
  [[ "$path" == "$release_root" ]] && return 0
  local target
  for target in "${directory_targets[@]}"; do
    [[ "$path" == "$target" ]] && return 0
  done
  return 1
}

markdown_targets=()
shopt -s globstar nullglob
for markdown in "$project_root"/**/*.md; do
  [[ -f "$markdown" ]] || continue
  case "${markdown##*/}" in
    AUDITORIA-WINDOWS-2026-09-23.md|AUDIT-*.md|audit-*.md|build-*.md|*-audit.md|*-report.md) ;;
    *) continue ;;
  esac
  # documentacion/ es documentación mantenida entera: su referencia generada
  # tiene páginas como build-report.mjs.md que no son informes de salida.
  [[ "$markdown" == "$project_root/documentacion/"* ]] && continue
  parent="$markdown"
  skip=false
  while [[ "$parent" != "$project_root" ]]; do
    parent="${parent%/*}"
    if is_generated_directory "$parent"; then
      skip=true
      break
    fi
  done
  "$skip" || markdown_targets+=("$markdown")
done
shopt -u globstar nullglob

# Rastros con nombres propios de builds/smoke/E2E, logs de build y cachés
# privadas de LTerminal fuera del repositorio. No se toca la configuración de
# usuario ni la caché global de Tauri; release/ queda siempre fuera.
external_targets=()
add_external_target() {
  local target="$1"
  [[ -e "$target" ]] || return 0
  assert_external_target "$target" || exit 1
  if external_target_has_symlink_parent "$target"; then
    printf '  Se conserva la ruta bajo un enlace simbólico: %s\n' "$target"
    return 0
  fi
  local existing
  for existing in "${external_targets[@]}"; do
    [[ "$existing" == "$target" ]] && return 0
  done
  external_targets+=("$target")
}

shopt -s nullglob
for target in \
  "$temp_root"/winslim-terminal-e2e-*.json \
  "$temp_root"/winslim-terminal-e2e-captures-* \
  "$temp_root"/winslim-terminal-webview2-e2e-* \
  "$temp_root"/winslim-terminal-smoke-* \
  "$temp_root"/winslim-terminal-build-* \
  "$temp_root"/lterminal-smoke-* \
  "$temp_root"/lterminal-adb-audit.* \
  "$temp_root"/lterminal-release-audit-captures.* \
  "$temp_root"/lterminal-e2e-report.* \
  "$temp_root"/lterminal-e2e-* \
  "$temp_root"/lterminal-version-backup.* \
  "$temp_root"/winslim-terminal-version-* \
  "$temp_root"/lterminal-npm-audit.* \
  "$temp_root"/lterminal-fake-adb-* \
  "$temp_root"/lterminal-cleaner-test-* \
  "$temp_root"/lterminal-build-menu-test-* \
  "$temp_root"/lterminal-release-signature-* \
  "$temp_root"/lterminal-windows-cross-release-* \
  "$temp_root"/winslim-release-hash-* \
  "$temp_root"/lterminal-node-download.* \
  "$temp_root"/lterminal-rustup-installer.* \
  "$temp_root"/lterminal-build-smoke.* \
  "$temp_root"/lterminal-build-smoke-app.* \
  "$temp_root"/lterminal-release-validation.* \
  "$temp_root"/lterminal-wine-* \
  "$temp_root"/lterminal-appimage-* \
  "$temp_root"/wterminal-e2e-* \
  "$temp_root"/wterminal-elevated-e2e-* \
  "$temp_root"/wterminal-banner-image-* \
  "$temp_root"/wtools-path-repro*; do
  add_external_target "$target"
done
shopt -u nullglob

# El runtime AppImage usa un nombre genérico con hash. Solo se considera
# nuestro si incluye el binario y el desktop de LTerminal; además se conserva
# mientras algún proceso tenga cwd o ejecutable dentro de la extracción.
shopt -s nullglob
for target in "$temp_root"/appimage_extracted_*; do
  [[ -d "$target" && ! -L "$target" ]] || continue
  [[ -x "$target/usr/bin/lterminal" && -f "$target/usr/share/applications/LTerminal.desktop" ]] || continue
  if appimage_extraction_has_live_process "$target"; then
    printf '  Se conserva AppImage de LTerminal activo o no verificable: %s\n' "$target"
    continue
  fi
  add_external_target "$target"
done
shopt -u nullglob

# El modo ligero conserva los logs y las cachés de la app.
if ! "$light"; then
  for data_root in "$config_root/wterminal" "$config_root/winslim-terminal" "$config_root/WinSlim Terminal" "$config_root/lterminal"; do
    [[ -d "$data_root/logs" ]] && add_external_target "$data_root/logs"
  done
  for cache_path in "$cache_root/lterminal/cache" "$cache_root/lterminal/e2e" "$cache_root/lterminal/appimage"; do
    [[ -e "$cache_path" ]] && add_external_target "$cache_path"
  done
fi

# La app crea sesiones temporales por PID. Se limpian las antiguas, pero se
# conservan las que pertenecen a un proceso lterminal vivo.
for session_root in "$temp_root/wterminal" "$temp_root/lterminal" "$temp_root/winslim-terminal"; do
  [[ -d "$session_root" ]] || continue
  for session_dir in "$session_root"/*; do
    [[ -d "$session_dir" && "${session_dir##*/}" =~ ^[0-9]+$ ]] || continue
    if kill -0 "${session_dir##*/}" 2>/dev/null; then
      printf '  Se conserva sesión activa: %s\n' "$session_dir"
    else
      add_external_target "$session_dir"
    fi
  done
done

targets=("${directory_targets[@]}" "${file_targets[@]}" "${markdown_targets[@]}" "${external_targets[@]}")
if (( ${#targets[@]} == 0 )); then
  printf '%s\n' 'Repositorio ya limpio: no hay salidas generadas ni informes Markdown.'
  exit 0
fi

mode='LIMPIEZA'
"$apply" || mode='VISTA PREVIA'
"$light" && mode="$mode LIGERA (conserva node_modules y target; artifacts/ de más de $keep_days días)"
printf '%s — %d ruta(s) bajo %s\n' "$mode" "${#targets[@]}" "$project_root"
for target in "${targets[@]}"; do
  if [[ "$target" == "$project_root"/* ]]; then
    printf '  %s\n' "${target#"$project_root/"}"
  else
    printf '  %s\n' "$target"
  fi
done

if ! "$apply"; then
  # La orden sugerida repite el modo de la vista previa: en modo ligero,
  # sugerir solo --apply llevaba a la limpieza completa (node_modules y target).
  if "$light"; then
    printf '%s\n' "No se ha borrado nada. Ejecuta: scripts/clean-repository.sh --light --keep-days $keep_days --apply"
  else
    printf '%s\n' 'No se ha borrado nada. Ejecuta: scripts/clean-repository.sh --apply'
  fi
  exit 0
fi

failed_targets=()
for target in "${directory_targets[@]}"; do
  assert_project_target "$target"
  rm -rf -- "$target" || failed_targets+=("$target")
done
for target in "${file_targets[@]}"; do
  assert_project_target "$target"
  rm -rf -- "$target" || failed_targets+=("$target")
done
for target in "${markdown_targets[@]}"; do
  assert_project_target "$target"
  rm -f -- "$target" || failed_targets+=("$target")
done
for target in "${external_targets[@]}"; do
  assert_external_target "$target"
  if external_target_has_symlink_parent "$target"; then
    failed_targets+=("$target")
    continue
  fi
  rm -rf -- "$target" || failed_targets+=("$target")
done
if (( ${#failed_targets[@]} > 0 )); then
  printf 'Limpieza incompleta: %d ruta(s) sigue(n) bloqueada(s).\n' "${#failed_targets[@]}" >&2
  exit 1
fi
printf 'Limpieza terminada: %d directorio(s), %d archivo(s) sueltos, %d Markdown y %d rastro(s) externo(s) eliminados. release/ se conservó.\n' "${#directory_targets[@]}" "${#file_targets[@]}" "${#markdown_targets[@]}" "${#external_targets[@]}"
