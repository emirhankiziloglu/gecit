; TRustDPI's setup: extra steps around Tauri's NSIS installer.

; Before installing: close any TRustDPI that is running, including a portable
; copy saved under another name ("gecit (1).exe"), which would otherwise keep
; the port and the new one couldn't start. The installer itself is left alone.
!macro NSIS_HOOK_PREINSTALL
  nsExec::Exec `powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command "Get-Process | Where-Object { ($$_.ProcessName -like 'gecit*' -or $$_.ProcessName -like 'trustdpi*') -and $$_.ProcessName -notlike '*setup*' -and $$_.Id -ne $$PID } | Stop-Process -Force"`
  Pop $0
  Sleep 500
!macroend

; After installing: a TRustDPI closed above (a portable copy too) didn't put
; Windows' proxy setting back. The new gecit.exe does it, so the internet
; works even if TRustDPI isn't started after setup; started, it sets it again.
!macro NSIS_HOOK_POSTINSTALL
  nsExec::Exec `"$INSTDIR\gecit.exe" --restore-proxy`
  Pop $0
!macroend

; Before uninstalling: close TRustDPI, put Windows' proxy setting back as it was
; before TRustDPI, and forget "start with Windows".
!macro NSIS_HOOK_PREUNINSTALL
  nsExec::Exec `taskkill /F /IM gecit.exe`
  Pop $0
  Sleep 500
  IfFileExists "$INSTDIR\gecit.exe" 0 +3
    nsExec::Exec `"$INSTDIR\gecit.exe" --restore-proxy`
    Pop $0
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Gecit"
!macroend
