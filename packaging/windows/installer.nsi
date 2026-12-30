; Installs for the current user, so no administrator is needed.
Unicode true
!include MUI2.nsh
Name "resinote"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\resinote"
RequestExecutionLevel user
SetCompressor /SOLID lzma
!define MUI_ICON "${FILES}/resinote.ico"
!define MUI_UNICON "${FILES}/resinote.ico"
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\resinote"
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\resinote.exe"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Korean"
!insertmacro MUI_LANGUAGE "Japanese"
!insertmacro MUI_LANGUAGE "SimpChinese"
!insertmacro MUI_LANGUAGE "TradChinese"

Section
  ; a running copy cannot be replaced
  nsExec::Exec 'taskkill /IM resinote.exe /F'
  Sleep 500
  SetOutPath "$INSTDIR"
  File "${FILES}/resinote.exe"
  File "${FILES}/resinote.ico"
  File "${FILES}/Pretendard-LICENSE.txt"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortcut "$SMPROGRAMS\resinote.lnk" "$INSTDIR\resinote.exe" "" "$INSTDIR\resinote.ico"
  WriteRegStr HKCU "${KEY}" "DisplayName" "resinote"
  WriteRegStr HKCU "${KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\resinote.ico"
  WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegDWORD HKCU "${KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${KEY}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  nsExec::Exec 'taskkill /IM resinote.exe /F'
  Sleep 500
  Delete "$INSTDIR\resinote.exe"
  Delete "$INSTDIR\resinote.ico"
  Delete "$INSTDIR\Pretendard-LICENSE.txt"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\resinote.lnk"
  DeleteRegKey HKCU "${KEY}"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "resinote"
SectionEnd
