; Keep existing shortcuts (including their icon and AppUserModelID) on /UPDATE.
; Never rename a custom link to another installation or replace a new link.
!macro MigrateChumaLink folder
  ${If} ${FileExists} "${folder}\Chuma.lnk"
  ${AndIfNot} ${FileExists} "${folder}\${PRODUCTNAME}.lnk"
    !insertmacro IsShortcutTarget "${folder}\Chuma.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
    Pop $ShortcutTargetMatches
    ${If} $ShortcutTargetMatches = 1
      Rename "${folder}\Chuma.lnk" "${folder}\${PRODUCTNAME}.lnk"
    ${EndIf}
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro MigrateChumaLink "$SMPROGRAMS"
  !insertmacro MigrateChumaLink "$DESKTOP"
!macroend
