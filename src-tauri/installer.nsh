; KeyGlass installer polish.
;
; Two rough edges this closes:
;   1. A running KeyGlass holds its own exe open, so an upgrade or uninstall silently
;      fails to replace/remove files, and the tray icon survives until reboot.
;   2. Uninstalling used to leave %APPDATA%\KeyGlass (settings, learned shortcuts,
;      discovery cache) behind with no mention of it — and, if "start with Windows"
;      was on, a Run entry pointing at a deleted exe.

!macro NSIS_HOOK_PREINSTALL
  ; Stop the tray app before overwriting it. Harmless when nothing is running.
  nsExec::Exec 'taskkill /F /IM ${MAINBINARYNAME}.exe'
  Pop $0
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  nsExec::Exec 'taskkill /F /IM ${MAINBINARYNAME}.exe'
  Pop $0
  ; A stale Run entry would launch a missing exe at every sign-in.
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "KeyGlass"
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ; Only ask when there is actually data to lose. /SD IDNO keeps it by default, so a
  ; silent uninstall (/S) never destroys a user's learning progress.
  IfFileExists "$APPDATA\KeyGlass\*.*" 0 kg_data_done
  MessageBox MB_YESNO|MB_ICONQUESTION \
    "Also delete your KeyGlass data?$\r$\n$\r$\nThis removes your learned shortcuts, settings and the discovery cache. Choose No to keep them for a future reinstall." \
    /SD IDNO IDNO kg_data_done
  RMDir /r "$APPDATA\KeyGlass"
  RMDir /r "$LOCALAPPDATA\com.def.keyglass"
  kg_data_done:
!macroend
