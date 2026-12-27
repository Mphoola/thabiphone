; Prepares Windows for Android at the end of the installation. ThabiPhone knows
; what is missing: `platform/virtualization_windows.rs` has these numbers.

!macro NSIS_HOOK_POSTINSTALL
  ; Nobody could answer in an installation without windows.
  ${IfNot} ${Silent}
  ${AndIf} $PassiveMode <> 1
    ClearErrors
    ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --virtualization' $0

    ; Switching it on again does no harm when only the restart is missing.
    ${If} $0 = 10
    ${OrIf} $0 = 11
      ${If} ${Cmd} `MessageBox MB_YESNO|MB_ICONQUESTION "Android needs a part of Windows that is not switched on yet: Windows Hypervisor Platform.$\r$\n$\r$\nSwitch it on now? Windows asks for your permission, and the computer has to restart once.$\r$\n$\r$\nBlueStacks before version 5.20 can have trouble with it, so update it first." IDYES`
        DetailPrint "Switching on Windows Hypervisor Platform. This can take a minute."
        ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --switch-on-virtualization' $0
        ${If} $0 = 3010
          ; The last page then offers the restart in place of the desktop icon.
          SetRebootFlag true
          Call CreateOrUpdateDesktopShortcut
        ${ElseIf} $0 <> 0
          DetailPrint "Windows did not switch it on ($0)."
          MessageBox MB_OK|MB_ICONINFORMATION "Windows Hypervisor Platform is still off. ThabiPhone will offer to switch it on when you open it."
        ${EndIf}
      ${EndIf}
    ${ElseIf} $0 = 12
      MessageBox MB_OK|MB_ICONINFORMATION "ThabiPhone is installed, but virtualization is switched off in this computer's BIOS or UEFI settings. Open ThabiPhone next: it prepares Windows and restarts into these settings, so one restart is enough."
    ${EndIf}
  ${EndIf}
!macroend
