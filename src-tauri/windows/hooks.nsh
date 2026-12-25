; Installer même si un service de Windows ou un antivirus lit le programme.
;
; L'installeur de Tauri s'arrête dès qu'un processus qu'il n'a pas le droit de
; fermer tient l'exécutable, même quand l'application est fermée :
; https://github.com/tauri-apps/tauri/issues/16809
; Windows accepte pourtant de renommer un fichier ouvert de cette façon. On
; écarte donc l'ancien exécutable avant ce contrôle. Si l'application tourne,
; on ne touche à rien : l'installeur propose de la fermer.

!define ANCIEN_PROGRAMME "$INSTDIR\${MAINBINARYNAME}.exe.ancien"

!macro ECARTER_LE_PROGRAMME
  Push $R0
  Push $R1
  Delete "${ANCIEN_PROGRAMME}"
  ; Pendant une mise à jour, l'application est en train de se fermer.
  ${For} $R1 1 20
    nsis_tauri_utils::FindProcess "${MAINBINARYNAME}.exe"
    Pop $R0
    ${If} $R0 <> 0
      ClearErrors
      Rename "$INSTDIR\${MAINBINARYNAME}.exe" "${ANCIEN_PROGRAMME}"
      ${IfNot} ${Errors}
        ${ExitFor}
      ${EndIf}
      ${IfNot} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
        ${ExitFor}
      ${EndIf}
    ${ElseIf} $UpdateMode <> 1
      ${ExitFor}
    ${EndIf}
    Sleep 250
  ${Next}
  ClearErrors
  Pop $R1
  Pop $R0
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro ECARTER_LE_PROGRAMME
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ${If} ${FileExists} "$INSTDIR\${MAINBINARYNAME}.exe"
    Delete "${ANCIEN_PROGRAMME}"
  ${Else}
    ; La copie a échoué : l'ancienne version reprend sa place.
    Rename "${ANCIEN_PROGRAMME}" "$INSTDIR\${MAINBINARYNAME}.exe"
  ${EndIf}
  ClearErrors
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro ECARTER_LE_PROGRAMME
  Delete "${ANCIEN_PROGRAMME}"
  ClearErrors
!macroend
