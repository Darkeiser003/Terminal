; Ganchos del instalador NSIS de WTerminal (bundle > windows > nsis >
; installerHooks). La plantilla propia (installer.nsi, la de Tauri con unos
; cambios) incluye este archivo dos veces: al principio, para los macros
; NSIS_HOOK_*, y después de cargar los idiomas con WTERMINAL_LATE definido,
; para las variables y las páginas de componentes (al instalar y al
; desinstalar), que necesitan las variables de la plantilla y los ${LANG_*}.
; Los textos salen del catálogo de la app: strings.nsh lo escribe
; `node scripts/installer-strings.mjs`.

!ifndef WTERMINAL_LATE

; La carpeta de este archivo: hooks.nsh se incluye desde la plantilla que Tauri
; copia a target\, y ${__FILEDIR__} dentro de un macro sería la de allí.
!ifndef WT_HOOKS_DIR
  !define WT_HOOKS_DIR "${__FILEDIR__}"
!endif

; Actualizar con WTerminal como terminal predeterminada (16-12): las consolas
; que Windows le pasa corren en el OpenConsole.exe de esta carpeta (y cargan el
; proxy), así que copiar encima fallaba con «Error abriendo archivo para
; escritura». Antes de copiar:
; - %%Startup se aparta (las consolas nuevas van a la ventana clásica mientras
;   dura la instalación) y POSTINSTALL lo devuelve tal cual;
; - lo que esté en uso se renombra (Windows deja renombrar un ejecutable en
;   marcha) y se borra al reiniciar; lo que no, se borra ya.
!macro WT_MOVE_IN_USE NAME
  ${If} ${FileExists} "$INSTDIR\${NAME}"
    ClearErrors
    FileOpen $8 "$INSTDIR\${NAME}" a
    ${If} ${Errors}
      ; En uso: el que está en marcha pasa a .old (se borra al reiniciar) y
      ; en su sitio queda una copia libre, que la instalación sobrescribe.
      ; Si se cancela, la WTerminal instalada sigue teniendo el suyo.
      System::Call 'kernel32::GetTickCount()i.r9'
      Rename "$INSTDIR\${NAME}" "$INSTDIR\${NAME}.$9.old"
      CopyFiles /SILENT "$INSTDIR\${NAME}.$9.old" "$INSTDIR\${NAME}"
      Delete /REBOOTOK "$INSTDIR\${NAME}.$9.old"
    ${Else}
      FileClose $8
    ${EndIf}
  ${EndIf}
!macroend
!macro NSIS_HOOK_PREINSTALL
  ; Reinstalar en silencio encima de otra versión respeta lo que ya se eligió.
  StrCpy $WtPreviousCopy 0
  ${If} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
    StrCpy $WtPreviousCopy 1
  ${EndIf}
  StrCpy $WtDelegationConsole ""
  StrCpy $WtDelegationTerminal ""
  ReadRegStr $0 HKCU "Console\%%Startup" "DelegationTerminal"
  ${If} $0 == "{FB6CF8B7-76B0-4848-84AC-E1F9FA8EF834}"
    StrCpy $WtDelegationTerminal $0
    ReadRegStr $WtDelegationConsole HKCU "Console\%%Startup" "DelegationConsole"
    ; Apuntado también en el registro: si la instalación se cancela o falla,
    ; WTerminal lo repone al arrancar (default_terminal::repair_at_startup).
    WriteRegStr HKCU "Software\WTerminal\Handoff" "InstallSuspendedTerminal" $WtDelegationTerminal
    WriteRegStr HKCU "Software\WTerminal\Handoff" "InstallSuspendedConsole" $WtDelegationConsole
    DeleteRegValue HKCU "Console\%%Startup" "DelegationTerminal"
    DeleteRegValue HKCU "Console\%%Startup" "DelegationConsole"
  ${EndIf}
  !insertmacro WT_MOVE_IN_USE "OpenConsole.exe"
  !insertmacro WT_MOVE_IN_USE "WTerminalHandoffProxy.dll"
  !insertmacro WT_MOVE_IN_USE "conpty.dll"
!macroend
; Lo que se puede elegir al instalar, generado desde la propia app para que no
; se quede atrás: los ajustes (WT_SETTINGS, WT_CHOICES, WT_OPTIONS_*) de
; default_settings.toml con `node scripts/installer-strings.mjs`, y los
; programas (WT_PROGRAMS) de las acciones «Instalar» del catálogo, con la prueba
; de first_run.rs que los comprueba. Cada macro recibe los que se insertan por
; grupo, por casilla y por desplegable: declaran la página (WT_*_SECTION) o
; escriben first-run.json (WT_WRITE_*).
!include "${WT_HOOKS_DIR}\settings.nsh"
!include "${WT_HOOKS_DIR}\programs.nsh"

!macro WT_WRITE_CHOICE NAME SECTION
  ${If} ${SectionIsSelected} ${SECTION}
    FileWrite $0 '${NAME}:true'
  ${Else}
    FileWrite $0 '${NAME}:false'
  ${EndIf}
!macroend
!macro WT_WRITE_SETTING STATE KEY NAME ABOUT
  !insertmacro WT_WRITE_CHOICE '$1"${KEY}"' ${WtSet_${KEY}}
  StrCpy $1 ","
!macroend
!macro WT_WRITE_OPTION STATE KEY VALUE NAME ABOUT
  ${If} ${SectionIsSelected} ${WtOpt_${KEY}_${VALUE}}
    FileWrite $0 '$1"${KEY}":"${VALUE}"'
    StrCpy $1 ","
  ${EndIf}
!macroend
!macro WT_WRITE_OPTIONS KEY NAME ABOUT
  !insertmacro WT_OPTIONS_${KEY} WT_WRITE_OPTION
!macroend
!macro WT_WRITE_PROGRAM ID NAME ABOUT
  ${If} ${SectionIsSelected} ${WtSec_${ID}}
    FileWrite $0 '$1"${ID}"'
    StrCpy $1 ","
  ${EndIf}
!macroend
!macro WT_SKIP_GROUP ID NAME ABOUT
!macroend
!macro WT_SKIP_GROUP_END
!macroend

; Al instalar con la interfaz, la página de componentes deja lo elegido en
; first-run.json, junto al ejecutable. WTerminal lo aplica en el primer
; arranque de cada usuario (`platform::first_run`): los ajustes, el PATH, el
; menú del Explorador con el protocolo wterminal:// y la terminal
; predeterminada; los programas se instalan entonces, a la vista. En modo
; silencioso (/S), pasivo (/P) o al actualizar (/UPDATE) no se escribe: queda
; lo de fábrica, igual que antes de existir la página (la suite del instalador
; no cambia).
!macro NSIS_HOOK_POSTINSTALL
  ; El proxy COM del traspaso de consolas (terminal predeterminada de
  ; Windows): no va en los recursos de Tauri porque la build cruzada desde
  ; Linux no lo puede compilar; si no está, la opción sale «no disponible».
  !if /FileExists "${WT_HOOKS_DIR}\..\..\vendor\handoff\WTerminalHandoffProxy.dll"
    SetOutPath "$INSTDIR"
    File "${WT_HOOKS_DIR}\..\..\vendor\handoff\WTerminalHandoffProxy.dll"
  !endif
  ${If} $WtComponentsShown = 1
    FileOpen $0 "$INSTDIR\first-run.json" w
    ${If} $0 != ""
      FileWrite $0 '{"version":1'
      !insertmacro WT_WRITE_CHOICE ',"path"' ${WtSecPath}
      !insertmacro WT_WRITE_CHOICE ',"explorer"' ${WtSecExplorer}
      !insertmacro WT_WRITE_CHOICE ',"defaultTerminal"' ${WtSecDefTerm}
      FileWrite $0 ',"settings":{'
      StrCpy $1 ""
      !insertmacro WT_SETTINGS WT_SKIP_GROUP WT_WRITE_SETTING WT_WRITE_OPTIONS WT_SKIP_GROUP_END
      FileWrite $0 '},"install":['
      StrCpy $1 ""
      !insertmacro WT_PROGRAMS WT_SKIP_GROUP WT_WRITE_PROGRAM WT_SKIP_GROUP_END
      StrCpy $WtQueued $1
      FileWrite $0 ']}$\r$\n'
      FileClose $0
    ${EndIf}
  ${EndIf}
  ; Las consolas de administrador (HKLM) solo se pueden registrar aquí, con el
  ; instalador elevado; lo del usuario (HKCU) lo aplica WTerminal en su primer
  ; arranque. Manda su casilla; en silencio, lo de fábrica (encendida), y solo
  ; la primera vez: encima de otra versión no se toca.
  ${If} $WtComponentsShown = 1
    ${If} ${SectionIsSelected} ${WtSecDefTerm}
    ${AndIf} ${SectionIsSelected} ${WtSecAdmin}
      ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" integration set default-terminal-admin on'
    ${Else}
      ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" integration set default-terminal-admin off'
    ${EndIf}
  ${ElseIf} $WtPreviousCopy = 0
    ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" integration set default-terminal-admin on'
  ${EndIf}
  ; La terminal predeterminada que se apartó en PREINSTALL, como estaba.
  ${If} $WtDelegationTerminal != ""
    WriteRegStr HKCU "Console\%%Startup" "DelegationTerminal" $WtDelegationTerminal
    ${If} $WtDelegationConsole != ""
      WriteRegStr HKCU "Console\%%Startup" "DelegationConsole" $WtDelegationConsole
    ${EndIf}
    DeleteRegValue HKCU "Software\WTerminal\Handoff" "InstallSuspendedTerminal"
    DeleteRegValue HKCU "Software\WTerminal\Handoff" "InstallSuspendedConsole"
  ${EndIf}
!macroend

; Antes de borrar el programa, el propio ejecutable deshace lo que registró en
; el perfil del usuario: su carpeta y las `bin` de herramientas en el PATH de
; HKCU (solo las que añadió él), los menús «Abrir con WTerminal», App Paths, el
; protocolo wterminal:// y la marca RUNASADMIN (`platform::uninstall_cleanup`).
; Lo que registró otra copia que sigue existiendo (un portable) no se toca.
; En una actualización (/UPDATE) no se deshace nada: la versión nueva lo usa.
; Las `bin` y variables de herramientas (CARGO_HOME, RUSTUP_HOME…) se quedan
; si su carpeta se queda: con lo marcado de la carpeta propia se pasa
; --wterminal-delete-store <nombres> y la app quita las de lo que se borra. Antes se
; quitaban siempre y Rust dejaba de funcionar fuera de WTerminal aunque la
; carpeta propia siguiera ahí (29-11).
;
; Los programas marcados se desinstalan primero, uno a uno y a la vista, con la
; misma acción de Entorno y dependencias (`first_run::uninstall_program`).
!macro WT_CHOOSE_STORE_DIR NAME
  ${If} ${SectionIsSelected} ${WtUn_${NAME}}
    StrCpy $WtStoreChosen "$WtStoreChosen${NAME},"
  ${EndIf}
!macroend
!macro NSIS_HOOK_PREUNINSTALL
  StrCpy $DeleteAppDataCheckboxState 0
  StrCpy $WtStoreChosen ""
  ${If} $UpdateMode <> 1
    ${If} ${SectionIsSelected} ${WtUnData}
      StrCpy $DeleteAppDataCheckboxState 1
    ${EndIf}
    !insertmacro WT_STORE_DIRS WT_CHOOSE_STORE_DIR
    ${If} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
      ${For} $3 0 ${WT_LAST_PROGRAM}
        IntOp $4 ${WtUnProgram0} + $3
        ${If} ${SectionIsSelected} $4
          ReadINIStr $0 "${WT_REPORT}" "programs" "id$3"
          ReadINIStr $1 "${WT_REPORT}" "programs" "label$3"
          DetailPrint "$(wtUninstall): $1"
          ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --wterminal-uninstall-program "$0"' $2
          ${If} $2 <> 0
            DetailPrint "$(wtProgramFailed): $1 ($2)"
          ${EndIf}
        ${EndIf}
      ${Next}
      ${If} $WtStoreChosen != ""
        ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --wterminal-uninstall-cleanup --wterminal-delete-store "$WtStoreChosen"'
      ${Else}
        ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --wterminal-uninstall-cleanup'
      ${EndIf}
    ${EndIf}
  ${EndIf}
!macroend

; Las subcarpetas de la carpeta propia: los mismos nombres fijos que
; `first_run::STORE_SUBDIRS`. El informe nunca convierte en borrable otra ruta.
!macro WT_STORE_DIRS DO
  !insertmacro ${DO} "cache"
  !insertmacro ${DO} "descargas"
  !insertmacro ${DO} "ia"
  !insertmacro ${DO} "herramientas"
  !insertmacro ${DO} "historial"
  !insertmacro ${DO} "toolchains"
  !insertmacro ${DO} "programas"
  !insertmacro ${DO} "proyectos"
  !insertmacro ${DO} "configuracion"
  !insertmacro ${DO} "plugins"
!macroend

; Borra una si el informe de la app la da por borrable ([delete] <nombre>=1,
; `platform::first_run::store_plan`) y está marcada, o si no tiene nada
; (=empty). WT_REPORT lo define la plantilla (installer.nsi), que deja el informe
; en $PLUGINSDIR hasta la sección Uninstall: el macro solo se expande allí,
; cuando ya está definido.
!macro WT_DELETE_STORE_DIR NAME
  ReadINIStr $0 "${WT_REPORT}" "delete" "${NAME}"
  ${If} $0 == "1"
  ${AndIfNot} ${SectionIsSelected} ${WtUn_${NAME}}
    StrCpy $0 "0"
  ${EndIf}
  ${If} $0 == "1"
  ${OrIf} $0 == "empty"
    RmDir /r "$WtStorePath\${NAME}"
  ${EndIf}
!macroend
!macro WT_STORE_DIR_LEFT NAME
  ${If} ${FileExists} "$WtStorePath\${NAME}\*"
    StrCpy $1 "${NAME}"
  ${EndIf}
!macroend

; Con la casilla «Borrar los datos de la aplicación», Tauri borra las carpetas
; con el identificador del paquete, pero WTerminal guarda lo suyo por nombre:
; ajustes y registros en %APPDATA%\wterminal, y el perfil de Clink y la caché
; del portable en %LOCALAPPDATA%\WTerminal. La carpeta propia va aparte, con
; su propia casilla y su tamaño: borrar los datos nunca se la lleva, ni la de
; fábrica (%LOCALAPPDATA%\WTerminal\entornos) ni otra que cuelgue de ahí
; ($WtDataKeep, del informe; «*» si es la propia %LOCALAPPDATA%\WTerminal).
;
; Lo de la carpeta propia sale por apartados y solo si es de WTerminal
; (`--wterminal-uninstall-report`), y nunca se borra la raíz entera: solo las
; subcarpetas de lo que se recupera solo o desde WTerminal (cachés, descargas,
; modelos de IA, herramientas, historial y plugins) y las que no tienen nada.
; Toolchains, programas, proyectos, configuración, lo traído con «Traer lo ya
; instalado» y lo que no es de WTerminal se quedan, y la página lo dice
; ($WtStoreKept). La marca solo se va si no queda nada, y la raíz si quedó
; vacía. Las carpetas propias de cada categoría fuera de la raíz
; (toolchainStoreCategoryDirs) no se tocan: las eligió el usuario y no llevan
; marca.
;
; first-run.json lo escribe la página de componentes (POSTINSTALL) y la
; plantilla no lo conoce: sin borrarlo, la carpeta del programa se quedaba y
; una instalación posterior en silencio aplicaba las elecciones viejas.
;
; En silencio (/S) no hay página: todo sale sin marcar y no se borra ningún dato (la suite del instalador lo da por hecho).
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    Delete "$INSTDIR\first-run.json"
    ; Lo puso NSIS_HOOK_POSTINSTALL, no Tauri: tampoco lo quita él. Si un
    ; traspaso en curso lo tiene cargado, se borra al reiniciar.
    Delete /REBOOTOK "$INSTDIR\WTerminalHandoffProxy.dll"
    ; Lo que una consola traspasada aún tenga en uso: al reiniciar.
    Delete /REBOOTOK "$INSTDIR\OpenConsole.exe"
    Delete /REBOOTOK "$INSTDIR\conpty.dll"
    RMDir "$INSTDIR"
    SetShellVarContext current
    ${If} $DeleteAppDataCheckboxState = 1
      RmDir /r "$APPDATA\wterminal"
      ; Todo %LOCALAPPDATA%\WTerminal menos la carpeta propia.
      ${If} $WtDataKeep != "*"
        FindFirst $0 $1 "$LOCALAPPDATA\WTerminal\*"
        ${DoWhile} $1 != ""
          ${If} $1 != "."
          ${AndIf} $1 != ".."
          ${AndIf} $1 != "entornos"
          ${AndIf} $1 != $WtDataKeep
            ${If} ${FileExists} "$LOCALAPPDATA\WTerminal\$1\*"
              RmDir /r "$LOCALAPPDATA\WTerminal\$1"
            ${Else}
              Delete "$LOCALAPPDATA\WTerminal\$1"
            ${EndIf}
          ${EndIf}
          FindNext $0 $1
        ${Loop}
        FindClose $0
      ${EndIf}
    ${EndIf}
    StrCpy $2 "$WtStoreChosen"
    ${If} $DeleteAppDataCheckboxState = 1
      StrCpy $2 "$2datos"
    ${EndIf}
    ${If} $WtStorePath != ""
      ; Sin contenido, la de los programas que se acaban de desinstalar.
      RMDir "$WtStorePath\programas"
      ${If} $2 != ""
        !insertmacro WT_STORE_DIRS WT_DELETE_STORE_DIR
        ReadINIStr $1 "${WT_REPORT}" "store" "foreign"
        !insertmacro WT_STORE_DIRS WT_STORE_DIR_LEFT
        ${If} $1 == ""
          Delete "$WtStorePath\LEEME-carpeta-propia-WTerminal.txt"
        ${EndIf}
        RMDir "$WtStorePath"
      ${EndIf}
    ${EndIf}
    ; Si no queda nada, la carpeta vacía también sobra.
    RmDir "$LOCALAPPDATA\WTerminal"
  ${EndIf}
!macroend

!else ; WTERMINAL_LATE

Var WtComponentsShown
Var WtDelegationConsole
Var WtDelegationTerminal
Var WtDpi
Var WtGrowX
Var WtGrowY
Var WtImageX
; Cuánto ha crecido, en árabe, lo que contiene al control que se mueve.
Var WtShift
; La página de componentes que se ve: «settings» o «programs».
Var WtPage
Var WtBoxPath
Var WtBoxExplorer
Var WtBoxDefTerm
Var WtBoxAdmin
Var WtBoxAdminHint
Var WtFinishNote
Var WtQueueNote
; «,» si se marcó algún programa (lo deja POSTINSTALL).
Var WtQueued
Var WtPreviousCopy

!include "${WT_HOOKS_DIR}\strings.nsh"
!insertmacro WT_PROGRAM_STRINGS

; Lo que se elige va en tres pasos: la integración con Windows, con cada opción
; explicada a la vista; los ajustes con los que arranca, y los programas. Los
; dos últimos son la página de componentes de NSIS, que explica la fila señalada
; (con el ratón o el teclado). Los programas no se instalan aquí, sino en la
; propia WTerminal al abrirse, en una pestaña visible.
!macro WT_GROUP_SECTION ID NAME ABOUT
  SectionGroup "${NAME}" WtGrp_${ID}
!macroend
!macro WT_GROUP_SECTION_END
  SectionGroupEnd
!macroend
!macro WT_SETTING_SECTION STATE KEY NAME ABOUT
  Section ${STATE} "${NAME}" WtSet_${KEY}
  SectionEnd
!macroend
!macro WT_OPTION_SECTION STATE KEY VALUE NAME ABOUT
  Section ${STATE} "${NAME}" WtOpt_${KEY}_${VALUE}
  SectionEnd
!macroend
!macro WT_CHOICE_SECTION KEY NAME ABOUT
  SectionGroup "${NAME}" WtGrp_${KEY}
    !insertmacro WT_OPTIONS_${KEY} WT_OPTION_SECTION
  SectionGroupEnd
!macroend
!macro WT_PROGRAM_SECTION ID NAME ABOUT
  Section /o "${NAME}" WtSec_${ID}
  SectionEnd
!macroend

; Con «-» no salen en el árbol: las lleva la página de integración.
Section "-" WtSecPath
SectionEnd
Section "-" WtSecExplorer
SectionEnd
Section "-" WtSecDefTerm
SectionEnd
Section "-" WtSecAdmin
SectionEnd
!insertmacro WT_SETTINGS WT_GROUP_SECTION WT_SETTING_SECTION WT_CHOICE_SECTION WT_GROUP_SECTION_END
Section "-" WtSecSettingsEnd
SectionEnd
!insertmacro WT_PROGRAMS WT_GROUP_SECTION WT_PROGRAM_SECTION WT_GROUP_SECTION_END
Section "-" WtSecProgramsEnd
SectionEnd

; Un desplegable en la página son casillas de las que solo queda una: la recién
; marcada o, si se quitan todas, la que había.
!macro WT_PICK_VAR KEY
  Var WtPick_${KEY}
!macroend
!insertmacro WT_CHOICES WT_PICK_VAR
!macro WT_PICK_RESET KEY
  StrCpy $WtPick_${KEY} -1
!macroend
!macro WT_PICK_FIND STATE KEY VALUE NAME ABOUT
  ${If} ${SectionIsSelected} ${WtOpt_${KEY}_${VALUE}}
  ${AndIf} ${WtOpt_${KEY}_${VALUE}} <> $WtPick_${KEY}
    StrCpy $9 ${WtOpt_${KEY}_${VALUE}}
  ${EndIf}
!macroend
!macro WT_PICK_SHOW STATE KEY VALUE NAME ABOUT
  ${If} ${WtOpt_${KEY}_${VALUE}} = $9
    !insertmacro SelectSection ${WtOpt_${KEY}_${VALUE}}
  ${Else}
    !insertmacro UnselectSection ${WtOpt_${KEY}_${VALUE}}
  ${EndIf}
!macroend
!macro WT_PICK_ONE KEY
  StrCpy $9 $WtPick_${KEY}
  !insertmacro WT_OPTIONS_${KEY} WT_PICK_FIND
  !insertmacro WT_OPTIONS_${KEY} WT_PICK_SHOW
  StrCpy $WtPick_${KEY} $9
!macroend

; Las dos páginas de componentes comparten las secciones: cada una deja sin
; nombre, que es como NSIS las oculta, las de la otra.
!macro WT_NAME_GROUP ID NAME ABOUT
  SectionSetText ${WtGrp_${ID}} "${NAME}"
!macroend
!macro WT_NAME_SETTING STATE KEY NAME ABOUT
  SectionSetText ${WtSet_${KEY}} "${NAME}"
!macroend
!macro WT_NAME_OPTION STATE KEY VALUE NAME ABOUT
  SectionSetText ${WtOpt_${KEY}_${VALUE}} "${NAME}"
!macroend
!macro WT_NAME_CHOICE KEY NAME ABOUT
  SectionSetText ${WtGrp_${KEY}} "${NAME}"
  !insertmacro WT_OPTIONS_${KEY} WT_NAME_OPTION
!macroend
!macro WT_NAME_PROGRAM ID NAME ABOUT
  SectionSetText ${WtSec_${ID}} "${NAME}"
!macroend
!macro WT_HIDE_SECTIONS FROM TO
  ${For} $0 ${FROM} ${TO}
    SectionGetFlags $0 $1
    IntOp $1 $1 & 4 ; SF_SECGRPEND: sin nombre, NSIS no cerraría el grupo.
    ${IfThen} $1 = 0 ${|} SectionSetText $0 "" ${|}
  ${Next}
!macroend
!macro WT_ONLY_WITH_PAGES
  ${If} $PassiveMode = 1
  ${OrIf} $UpdateMode = 1
    Abort
  ${EndIf}
!macroend
Function WtSettingsPre
  !insertmacro WT_ONLY_WITH_PAGES
  StrCpy $WtPage "settings"
  !insertmacro WT_HIDE_SECTIONS ${WtSecSettingsEnd} ${WtSecProgramsEnd}
  !insertmacro WT_SETTINGS WT_NAME_GROUP WT_NAME_SETTING WT_NAME_CHOICE WT_SKIP_GROUP_END
  !insertmacro WT_CHOICES WT_PICK_RESET
  !insertmacro WT_CHOICES WT_PICK_ONE
FunctionEnd
Function WtProgramsPre
  !insertmacro WT_ONLY_WITH_PAGES
  StrCpy $WtPage "programs"
  !insertmacro WT_HIDE_SECTIONS ${WtSecPath} ${WtSecSettingsEnd}
  !insertmacro WT_PROGRAMS WT_NAME_GROUP WT_NAME_PROGRAM WT_SKIP_GROUP_END
FunctionEnd

; La integración con Windows: cada casilla con su explicación debajo.
!macro WT_INTEGRATION_BOX VAR SECTION TOP LEFT NAME ABOUT
  ${NSD_CreateCheckBox} ${LEFT}u ${TOP}u -12u 11u "${NAME}"
  Pop ${VAR}
  SendMessage ${VAR} ${WM_SETFONT} $1 0
  ${If} ${SectionIsSelected} ${SECTION}
    ${NSD_Check} ${VAR}
  ${EndIf}
  ${NSD_OnClick} ${VAR} WtIntegrationClick
  !define /redef /math WT_HINT_TOP ${TOP} + 12
  !define /redef /math WT_HINT_LEFT ${LEFT} + 12
  ${NSD_CreateLabel} ${WT_HINT_LEFT}u ${WT_HINT_TOP}u -24u 28u "${ABOUT}"
!macroend
Function WtIntegrationPage
  !insertmacro WT_ONLY_WITH_PAGES
  StrCpy $WtComponentsShown 1
  !insertmacro MUI_HEADER_TEXT "$(wtIntegrationTitle)" "$(wtIntegrationSubtitle)"
  nsDialogs::Create 1018
  Pop $0
  ${IfThen} $(^RTL) = 1 ${|} nsDialogs::SetRTL $(^RTL) ${|}
  CreateFont $1 "$(^Font)" "$(^FontSize)" "700"
  !insertmacro WT_INTEGRATION_BOX $WtBoxPath ${WtSecPath} 4 0 "$(wtPath)" "$(wtPathHint)"
  Pop $0
  !insertmacro WT_INTEGRATION_BOX $WtBoxExplorer ${WtSecExplorer} 48 0 "$(wtExplorer)" "$(wtExplorerHint)"
  Pop $0
  !insertmacro WT_INTEGRATION_BOX $WtBoxDefTerm ${WtSecDefTerm} 92 0 "$(wtDefTerm)" "$(wtDefTermHint)"
  Pop $0
  !insertmacro WT_INTEGRATION_BOX $WtBoxAdmin ${WtSecAdmin} 136 12 "$(wtAdminConsoles)" "$(wtAdminHint)"
  Pop $WtBoxAdminHint
  Call WtIntegrationState
  ${NSD_SetFocus} $WtBoxPath
  nsDialogs::Show
FunctionEnd
!macro WT_READ_BOX VAR SECTION
  ${NSD_GetState} ${VAR} $0
  ${If} $0 = ${BST_CHECKED}
    !insertmacro SelectSection ${SECTION}
  ${Else}
    !insertmacro UnselectSection ${SECTION}
  ${EndIf}
!macroend
; Las consolas de administrador, solo con la terminal predeterminada.
Function WtIntegrationState
  ${NSD_GetState} $WtBoxDefTerm $0
  EnableWindow $WtBoxAdmin $0
  EnableWindow $WtBoxAdminHint $0
FunctionEnd
Function WtIntegrationClick
  Pop $0
  !insertmacro WT_READ_BOX $WtBoxPath ${WtSecPath}
  !insertmacro WT_READ_BOX $WtBoxExplorer ${WtSecExplorer}
  !insertmacro WT_READ_BOX $WtBoxDefTerm ${WtSecDefTerm}
  !insertmacro WT_READ_BOX $WtBoxAdmin ${WtSecAdmin}
  Call WtIntegrationState
FunctionEnd

; La ventana de NSIS (500×390) dejaba diez filas del árbol a la vista y sin
; sitio para explicarlas: se agranda entera, con lo que hay en ella, antes de
; enseñarse. El tamaño va con la escala de la pantalla.
!macro WT_GROW CONTROL MOVEX MOVEY WIDEN HEIGHTEN
  Push ${CONTROL}
  Push "${MOVEX}"
  Push "${MOVEY}"
  Push "${WIDEN}"
  Push "${HEIGHTEN}"
  Call ${WT_UN}WtGrow
!macroend
!macro WT_GROW_FRAME ID MOVEX MOVEY WIDEN HEIGHTEN
  GetDlgItem $0 $HWNDPARENT ${ID}
  !insertmacro WT_GROW $0 ${MOVEX} ${MOVEY} ${WIDEN} ${HEIGHTEN}
!macroend
!macro WT_GROW_FUNCTIONS UN
  !define WT_UN "${UN}"
  ; Mueve y agranda un control en tantos píxeles.
  Function ${UN}WtGrow
    Pop $6
    Pop $5
    Pop $4
    Pop $3
    Pop $1
    System::Call '*(i, i, i, i) p .r2'
    System::Call 'user32::GetWindowRect(p r1, p r2)'
    System::Call 'user32::GetAncestor(p r1, i 1) p .r7'
    System::Call 'user32::MapWindowPoints(p 0, p r7, p r2, i 2)'
    System::Call '*$2(i .r7, i .r8, i .r9, i .R9)'
    System::Free $2
    IntOp $9 $9 - $7
    IntOp $R9 $R9 - $8
    ${If} $(^RTL) = 1
      ; NSIS reparte los controles desde la derecha: lo que en los demás
      ; idiomas se separa del borde izquierdo, aquí del derecho.
      IntOp $3 0 - $3
      IntOp $3 $3 - $5
      IntOp $3 $3 + $WtShift
    ${EndIf}
    IntOp $7 $7 + $3
    IntOp $8 $8 + $4
    IntOp $9 $9 + $5
    IntOp $R9 $R9 + $6
    System::Call 'user32::SetWindowPos(p r1, p 0, i r7, i r8, i r9, i R9, i 0x14)'
  FunctionEnd
  Function ${UN}WtGuiInit
    StrCpy $WtShift 0
    StrCpy $WtDpi 96
    System::Call 'user32::GetDpiForWindow(p $HWNDPARENT) i .r0'
    ${If} $0 > 96
      StrCpy $WtDpi $0
    ${EndIf}
    IntOp $WtGrowX 190 * $WtDpi
    IntOp $WtGrowX $WtGrowX / 96
    IntOp $WtGrowY 130 * $WtDpi
    IntOp $WtGrowY $WtGrowY / 96
    ; La imagen de la bienvenida (164×314) crece sin deformarse.
    IntOp $WtImageX $WtGrowY * 164
    IntOp $WtImageX $WtImageX / 314
    IntOp $0 $WtGrowX / -2
    IntOp $1 $WtGrowY / -2
    !insertmacro WT_GROW $HWNDPARENT $0 $1 $WtGrowX $WtGrowY
    StrCpy $WtShift $WtGrowX
    !insertmacro WT_GROW_FRAME 1 $WtGrowX $WtGrowY 0 0
    !insertmacro WT_GROW_FRAME 2 $WtGrowX $WtGrowY 0 0
    !insertmacro WT_GROW_FRAME 3 $WtGrowX $WtGrowY 0 0
    !insertmacro WT_GROW_FRAME 1028 0 $WtGrowY 0 0
    !insertmacro WT_GROW_FRAME 1256 0 $WtGrowY 0 0
    !insertmacro WT_GROW_FRAME 1035 0 $WtGrowY $WtGrowX 0
    !insertmacro WT_GROW_FRAME 1045 0 $WtGrowY $WtGrowX 0
    !insertmacro WT_GROW_FRAME 1034 0 0 $WtGrowX 0
    !insertmacro WT_GROW_FRAME 1036 0 0 $WtGrowX 0
    !insertmacro WT_GROW_FRAME 1037 0 0 $WtGrowX 0
    !insertmacro WT_GROW_FRAME 1038 0 0 $WtGrowX 0
    !insertmacro WT_GROW_FRAME 1046 0 0 0 0
    !insertmacro WT_GROW_FRAME 1018 0 0 $WtGrowX $WtGrowY
    !insertmacro WT_GROW_FRAME 1044 0 0 $WtGrowX $WtGrowY
  FunctionEnd
  Function ${UN}WtInstFilesShow
    StrCpy $WtShift $WtGrowX
    !insertmacro WT_GROW $mui.InstFilesPage 0 0 $WtGrowX $WtGrowY
    !insertmacro WT_GROW $mui.InstFilesPage.Text 0 0 $WtGrowX 0
    !insertmacro WT_GROW $mui.InstFilesPage.ProgressBar 0 0 $WtGrowX 0
    !insertmacro WT_GROW $mui.InstFilesPage.Log 0 0 $WtGrowX $WtGrowY
  FunctionEnd
  !undef WT_UN
!macroend
!insertmacro WT_GROW_FUNCTIONS ""
!insertmacro WT_GROW_FUNCTIONS "un."

!define WT_UN "un."
Function un.WtConfirmShow
  StrCpy $WtShift $WtGrowX
  !insertmacro WT_GROW $mui.UnConfirmPage 0 0 $WtGrowX $WtGrowY
  !insertmacro WT_GROW $mui.UnConfirmPage.Text 0 0 $WtGrowX 0
  !insertmacro WT_GROW $mui.UnConfirmPage.Directory 0 0 $WtGrowX 0
FunctionEnd
!undef WT_UN

!define WT_UN ""
!macro WT_GROW_IMAGE IMAGE
  !insertmacro WT_GROW ${IMAGE} 0 0 $WtImageX $WtGrowY
  ${NSD_SetStretchedImage} ${IMAGE} "$PLUGINSDIR\modern-wizard.bmp" $0
!macroend
Function WtWelcomeShow
  StrCpy $WtShift 0 ; se crea ya dentro de la ventana grande
  !insertmacro WT_GROW_IMAGE $mui.WelcomePage.Image
  IntOp $0 $WtGrowX - $WtImageX
  !insertmacro WT_GROW $mui.WelcomePage.Title $WtImageX 0 $0 0
  !insertmacro WT_GROW $mui.WelcomePage.Text $WtImageX 0 $0 $WtGrowY
FunctionEnd
Function WtDirectoryShow
  StrCpy $WtShift $WtGrowX
  !insertmacro WT_GROW $mui.DirectoryPage 0 0 $WtGrowX $WtGrowY
  !insertmacro WT_GROW $mui.DirectoryPage.Text 0 0 $WtGrowX 0
  !insertmacro WT_GROW $mui.DirectoryPage.DirectoryBox 0 0 $WtGrowX 0
  !insertmacro WT_GROW $mui.DirectoryPage.Directory 0 0 $WtGrowX 0
  !insertmacro WT_GROW $mui.DirectoryPage.BrowseButton $WtGrowX 0 0 0
  !insertmacro WT_GROW $mui.DirectoryPage.SpaceRequired 0 0 0 0
  !insertmacro WT_GROW $mui.DirectoryPage.SpaceAvailable 0 0 0 0
FunctionEnd

; Arriba, qué es esta página; en medio, el árbol; abajo, qué hace la fila
; señalada. Las medidas son para 96 ppp.
!macro WT_PX OUT PIXELS
  IntOp ${OUT} ${PIXELS} * $WtDpi
  IntOp ${OUT} ${OUT} / 96
!macroend
Function WtComponentsShow
  StrCpy $WtShift $WtGrowX
  ShowWindow $mui.ComponentsPage.InstTypesText ${SW_HIDE}
  ShowWindow $mui.ComponentsPage.ComponentsText ${SW_HIDE}
  ShowWindow $mui.ComponentsPage.SpaceRequired ${SW_HIDE}
  !insertmacro WT_GROW $mui.ComponentsPage 0 0 $WtGrowX $WtGrowY
  System::Call '*(i, i, i, i) p .r0'
  System::Call 'user32::GetClientRect(p $mui.ComponentsPage, p r0)'
  System::Call '*$0(i, i, i .r1, i .r2)'
  System::Free $0
  !insertmacro WT_PX $3 30
  System::Call 'user32::SetWindowPos(p $mui.ComponentsPage.Text, p 0, i 0, i 0, i r1, i r3, i 0x14)'
  !insertmacro WT_PX $4 90
  IntOp $5 $2 - $4
  IntOp $6 $5 - $3
  !insertmacro WT_PX $7 6
  IntOp $6 $6 - $7
  System::Call 'user32::SetWindowPos(p $mui.ComponentsPage.Components, p 0, i 0, i r3, i r1, i r6, i 0x14)'
  System::Call 'user32::SetWindowPos(p $mui.ComponentsPage.DescriptionTitle, p 0, i 0, i r5, i r1, i r4, i 0x14)'
  !insertmacro WT_PX $6 10
  !insertmacro WT_PX $7 18
  IntOp $5 $5 + $7
  IntOp $4 $4 - $7
  IntOp $4 $4 - $6
  IntOp $1 $1 - $6
  IntOp $1 $1 - $6
  System::Call 'user32::SetWindowPos(p $mui.ComponentsPage.DescriptionText, p 0, i r6, i r5, i r1, i r4, i 0x14)'
  EnableWindow $mui.ComponentsPage.DescriptionText 1
  Call WtCountPrograms
FunctionEnd
!undef WT_UN

; Con el árbol cerrado se pierde de vista lo marcado: el título del recuadro
; dice cuántos van.
Function WtCountPrograms
  ${If} $WtPage != "programs"
    Return
  ${EndIf}
  StrCpy $1 0
  ${For} $2 ${WtSecSettingsEnd} ${WtSecProgramsEnd}
    SectionGetFlags $2 $3
    IntOp $3 $3 & 7 ; SF_SELECTED | SF_SECGRP | SF_SECGRPEND
    ${If} $3 = 1
      IntOp $1 $1 + 1
    ${EndIf}
  ${Next}
  ; Las dos de los extremos no son programas.
  IntOp $1 $1 - 2
  SendMessage $mui.ComponentsPage.DescriptionTitle ${WM_SETTEXT} 0 "STR:$(wtWhatItDoes)  ·  $(wtChosen): $1"
FunctionEnd

; La explicación de cada fila.
!macro WT_TELL_GROUP ID NAME ABOUT
  !insertmacro MUI_DESCRIPTION_TEXT ${WtGrp_${ID}} "${ABOUT}"
!macroend
!macro WT_TELL_SETTING STATE KEY NAME ABOUT
  !insertmacro MUI_DESCRIPTION_TEXT ${WtSet_${KEY}} "${ABOUT}"
!macroend
!macro WT_TELL_OPTION STATE KEY VALUE NAME ABOUT
  !insertmacro MUI_DESCRIPTION_TEXT ${WtOpt_${KEY}_${VALUE}} "${ABOUT}"
!macroend
!macro WT_TELL_CHOICE KEY NAME ABOUT
  !insertmacro MUI_DESCRIPTION_TEXT ${WtGrp_${KEY}} "${ABOUT}"
  !insertmacro WT_OPTIONS_${KEY} WT_TELL_OPTION
!macroend
!macro WT_TELL_PROGRAM ID NAME ABOUT
  !insertmacro MUI_DESCRIPTION_TEXT ${WtSec_${ID}} "${ABOUT}"
!macroend
!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro WT_SETTINGS WT_TELL_GROUP WT_TELL_SETTING WT_TELL_CHOICE WT_SKIP_GROUP_END
  !insertmacro WT_PROGRAMS WT_TELL_GROUP WT_TELL_PROGRAM WT_SKIP_GROUP_END
!insertmacro MUI_FUNCTION_DESCRIPTION_END

; En el desinstalador, el árbol ocupa toda la página y debajo va la nota.
!define WT_UN "un."
Function un.WtComponentsShow
    StrCpy $WtShift $WtGrowX
    !insertmacro WT_GROW $mui.ComponentsPage 0 0 $WtGrowX $WtGrowY
    ShowWindow $mui.ComponentsPage.Text ${SW_HIDE}
    ShowWindow $mui.ComponentsPage.InstTypesText ${SW_HIDE}
    ShowWindow $mui.ComponentsPage.ComponentsText ${SW_HIDE}
    ShowWindow $mui.ComponentsPage.SpaceRequired ${SW_HIDE}
    ShowWindow $mui.ComponentsPage.DescriptionTitle ${SW_HIDE}
    EnableWindow $mui.ComponentsPage.DescriptionText 1
    System::Call '*(i, i, i, i) p .r0'
    System::Call 'user32::GetClientRect(p $mui.ComponentsPage, p r0)'
    System::Call '*$0(i, i, i .r1, i .r2)'
    System::Free $0
    IntOp $3 $2 * 3
    IntOp $3 $3 / 4
    System::Call 'user32::SetWindowPos(p $mui.ComponentsPage.Components, p 0, i 0, i 0, i r1, i r3, i 0x14)'
    IntOp $3 $3 + 6
    IntOp $2 $2 - $3
    System::Call 'user32::SetWindowPos(p $mui.ComponentsPage.DescriptionText, p 0, i 0, i r3, i r1, i r2, i 0x14)'
FunctionEnd
!undef WT_UN

Function .onSelChange
  ${If} $WtPage == "settings"
    !insertmacro WT_CHOICES WT_PICK_ONE
  ${EndIf}
  Call WtCountPrograms
FunctionEnd

; La página del desinstalador: todo sale sin marcar. Los apartados de la
; carpeta propia y los programas los dice el informe de la app; lo que no trae
; texto no sale.
; shortcut: 120 programas, más huecos si el catálogo pasa de ahí.
!define WT_LAST_PROGRAM 119
!macro WT_UN_STORE_SECTION NAME
  Section /o "un.${NAME}" WtUn_${NAME}
  SectionEnd
!macroend
!macro WT_UN_PROGRAMS_10 TENS
  !insertmacro WT_UN_PROGRAM ${TENS}0
  !insertmacro WT_UN_PROGRAM ${TENS}1
  !insertmacro WT_UN_PROGRAM ${TENS}2
  !insertmacro WT_UN_PROGRAM ${TENS}3
  !insertmacro WT_UN_PROGRAM ${TENS}4
  !insertmacro WT_UN_PROGRAM ${TENS}5
  !insertmacro WT_UN_PROGRAM ${TENS}6
  !insertmacro WT_UN_PROGRAM ${TENS}7
  !insertmacro WT_UN_PROGRAM ${TENS}8
  !insertmacro WT_UN_PROGRAM ${TENS}9
!macroend
!macro WT_UN_PROGRAM NUMBER
  Section /o "un.programa ${NUMBER}" WtUnProgram${NUMBER}
  SectionEnd
!macroend
Section /o "un.$(deleteAppData)" WtUnData
SectionEnd
SectionGroup /e "un.$(wtStore)" WtUnStore
  !insertmacro WT_STORE_DIRS WT_UN_STORE_SECTION
SectionGroupEnd
SectionGroup /e "un.$(wtInstalledPrograms)" WtUnPrograms
  !insertmacro WT_UN_PROGRAMS_10 ""
  !insertmacro WT_UN_PROGRAMS_10 1
  !insertmacro WT_UN_PROGRAMS_10 2
  !insertmacro WT_UN_PROGRAMS_10 3
  !insertmacro WT_UN_PROGRAMS_10 4
  !insertmacro WT_UN_PROGRAMS_10 5
  !insertmacro WT_UN_PROGRAMS_10 6
  !insertmacro WT_UN_PROGRAMS_10 7
  !insertmacro WT_UN_PROGRAMS_10 8
  !insertmacro WT_UN_PROGRAMS_10 9
  !insertmacro WT_UN_PROGRAMS_10 10
  !insertmacro WT_UN_PROGRAMS_10 11
SectionGroupEnd

!macro WT_NAME_STORE_SECTION NAME
  ReadINIStr $0 "${WT_REPORT}" "items" "${NAME}"
  SectionSetText ${WtUn_${NAME}} "$0"
  ${If} $0 != ""
    StrCpy $5 1
  ${EndIf}
!macroend
; Siguiente (1), Cancelar (2) y Atrás (3).
!macro WT_ENABLE_BUTTONS ON
  ${For} $3 1 3
    GetDlgItem $4 $HWNDPARENT $3
    EnableWindow $4 ${ON}
  ${Next}
!macroend
Function un.WtComponentsPre
  ${If} $PassiveMode = 1
  ${OrIf} $UpdateMode = 1
    Abort
  ${EndIf}
  InitPluginsDir
  ; Al volver atrás no se mide otra vez.
  ${IfNot} ${FileExists} "${WT_REPORT}"
  ${AndIf} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
    ; Una carpeta propia grande tarda unos segundos en medirse.
    ; ExecWait sigue atendiendo a la ventana: sin apagar los botones, un segundo
    ; Intro se saltaba esta página y dejaba colgado el desinstalador (28-12).
    !insertmacro WT_ENABLE_BUTTONS 0
    Banner::show "$(wtMeasuring)"
    ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --wterminal-uninstall-report "${WT_REPORT}"'
    Banner::destroy
    !insertmacro WT_ENABLE_BUTTONS 1
  ${EndIf}
  ReadINIStr $0 "${WT_REPORT}" "data" "label"
  ${If} $0 != ""
    SectionSetText ${WtUnData} "$(deleteAppData) ($0)"
  ${EndIf}
  ReadINIStr $WtDataKeep "${WT_REPORT}" "data" "keep"
  StrCpy $WtStorePath ""
  StrCpy $WtUnNote ""
  StrCpy $5 0
  !insertmacro WT_STORE_DIRS WT_NAME_STORE_SECTION
  ReadINIStr $0 "${WT_REPORT}" "store" "deletable"
  ${If} $0 == "1"
    ReadINIStr $WtStorePath "${WT_REPORT}" "store" "path"
    ReadINIStr $0 "${WT_REPORT}" "store" "kept"
    ${If} $0 != ""
      StrCpy $WtUnNote "$(wtStoreKept): $0. "
    ${EndIf}
  ${EndIf}
  ${If} $5 = 1
    SectionSetText ${WtUnStore} "$(wtStore): $WtStorePath"
  ${Else}
    SectionSetText ${WtUnStore} ""
  ${EndIf}
  ReadINIStr $0 "${WT_REPORT}" "profiles" "count"
  ${If} $0 <> 0
    ReadINIStr $0 "${WT_REPORT}" "profiles" "path"
    StrCpy $WtUnNote "$WtUnNote$(wtProfilesKept): $0"
  ${EndIf}
  ${For} $3 0 ${WT_LAST_PROGRAM}
    ReadINIStr $0 "${WT_REPORT}" "programs" "label$3"
    IntOp $4 ${WtUnProgram0} + $3
    SectionSetText $4 "$0"
    ${If} $3 = 0
    ${AndIf} $0 == ""
      SectionSetText ${WtUnPrograms} ""
    ${EndIf}
  ${Next}
FunctionEnd

; Página final (25-12): los ajustes y la integración con Windows los pone la
; propia WTerminal al abrirse. Si se desmarca «Ejecutar WTerminal», sale aquí
; mismo un aviso; al volver a marcarla se va. Si toca reiniciar no hay casilla
; (WTerminal no se abre) y el aviso sale siempre.
!define WT_UN ""
Function WtFinishShow
  StrCpy $WtShift 0
  !insertmacro WT_GROW_IMAGE $mui.FinishPage.Image
  IntOp $0 $WtGrowX - $WtImageX
  !insertmacro WT_GROW $mui.FinishPage.Title $WtImageX 0 $0 0
  !insertmacro WT_GROW $mui.FinishPage.Text $WtImageX 0 $0 0
  ${NSD_CreateLabel} 120u 130u 195u 60u "$(wtFinishNote)"
  Pop $WtFinishNote
  !insertmacro WT_GROW $WtFinishNote $WtImageX 0 $0 0
  SetCtlColors $WtFinishNote "9A3412" "${MUI_BGCOLOR}"
  ${NSD_CreateLabel} 120u 130u 195u 60u "$(wtQueueNote)"
  Pop $WtQueueNote
  !insertmacro WT_GROW $WtQueueNote $WtImageX 0 $0 0
  SetCtlColors $WtQueueNote "" "${MUI_BGCOLOR}"
  ${If} $WtQueued == ""
  ${OrIf} ${RebootFlag}
    ShowWindow $WtQueueNote ${SW_HIDE}
  ${EndIf}
  ${If} ${RebootFlag}
    !insertmacro WT_GROW $mui.FinishPage.RebootNow $WtImageX 0 $0 0
    !insertmacro WT_GROW $mui.FinishPage.RebootLater $WtImageX 0 $0 0
  ${Else}
    !insertmacro WT_GROW $mui.FinishPage.Run $WtImageX 0 $0 0
    !insertmacro WT_GROW $mui.FinishPage.ShowReadme $WtImageX 0 $0 0
    ShowWindow $WtFinishNote ${SW_HIDE}
    ${NSD_OnClick} $mui.FinishPage.Run WtFinishRunClick
  ${EndIf}
FunctionEnd

Function WtFinishRunClick
  Pop $0
  ${NSD_GetState} $0 $1
  ${If} $1 = ${BST_CHECKED}
    ShowWindow $WtFinishNote ${SW_HIDE}
    ${If} $WtQueued != ""
      ShowWindow $WtQueueNote ${SW_SHOW}
    ${EndIf}
  ${Else}
    ShowWindow $WtQueueNote ${SW_HIDE}
    ShowWindow $WtFinishNote ${SW_SHOW}
  ${EndIf}
FunctionEnd
!undef WT_UN

!endif ; WTERMINAL_LATE
