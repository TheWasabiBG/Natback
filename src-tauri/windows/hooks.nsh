; The program file is locked while its service runs, so an update stops the service first.
!macro NSIS_HOOK_PREINSTALL
  IfFileExists "$INSTDIR\natback.exe" 0 +2
    ExecWait '"$INSTDIR\natback.exe" --stop-service'
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ExecWait '"$INSTDIR\natback.exe" --install-service' $0
  IntCmp $0 0 +2
    MessageBox MB_ICONEXCLAMATION "Natback's background part couldn't be installed. Run the installer again." /SD IDOK
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ExecWait '"$INSTDIR\natback.exe" --uninstall-service'
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Natback"
    ${If} $DeleteAppDataCheckboxState = 1
      DeleteRegKey HKCU "Software\Natback"
    ${EndIf}
  ${EndIf}
!macroend
