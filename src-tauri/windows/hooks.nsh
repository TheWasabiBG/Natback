; The program file is locked while its service runs, so an update stops the service first.
!macro NSIS_HOOK_PREINSTALL
  IfFileExists "$INSTDIR\hairpin.exe" 0 +2
    ExecWait '"$INSTDIR\hairpin.exe" --stop-service'
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ExecWait '"$INSTDIR\hairpin.exe" --install-service' $0
  IntCmp $0 0 +2
    MessageBox MB_ICONEXCLAMATION "Hairpin's background part couldn't be installed. Run the installer again." /SD IDOK
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ExecWait '"$INSTDIR\hairpin.exe" --uninstall-service'
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Hairpin"
    ${If} $DeleteAppDataCheckboxState = 1
      DeleteRegKey HKCU "Software\Hairpin"
    ${EndIf}
  ${EndIf}
!macroend
