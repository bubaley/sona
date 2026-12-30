Unicode true
!include "MUI2.nsh"
!include "x64.nsh"
!include "LogicLib.nsh"
!define webkey "Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
!define uninstallKey "Software\Microsoft\Windows\CurrentVersion\Uninstall\Sona"
Name "Sona"
OutFile "/out/Sona-0.1.1-windows-x64-setup.exe"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\Sona"
SetCompressor /SOLID lzma
!define MUI_ICON "icon.ico"
!define MUI_UNICON "icon.ico"
!define MUI_ABORTWARNING
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\Sona.exe"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Russian"
!insertmacro MUI_LANGUAGE "English"
Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_OK "Sona requires Windows x64"
    Abort
  ${EndIf}
FunctionEnd
Section
  SetShellVarContext current
  SetRegView 32
  ReadRegStr $0 HKLM "${webkey}" "pv"
  ${If} $0 == ""
  ${OrIf} $0 == "0.0.0.0"
    ReadRegStr $0 HKCU "${webkey}" "pv"
    ${If} $0 == ""
    ${OrIf} $0 == "0.0.0.0"
      InitPluginsDir
      SetOutPath "$PLUGINSDIR"
      File "MicrosoftEdgeWebview2Setup.exe"
      DetailPrint "Microsoft Edge WebView2 Runtime"
      ExecWait '"$PLUGINSDIR\MicrosoftEdgeWebview2Setup.exe" /silent /install' $1
      ${If} $1 != 0
        MessageBox MB_OK "WebView2 installation failed ($1). Check your internet connection and retry."
        Abort
      ${EndIf}
    ${EndIf}
  ${EndIf}
  SetOutPath "$INSTDIR"
  File "/oname=Sona.exe" "sona.exe"
  File "WebView2Loader.dll"
  File "TinyASR.txt"
  File "THIRD-PARTY-NOTICES.txt"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\Sona.lnk" "$INSTDIR\Sona.exe"
  CreateShortcut "$DESKTOP\Sona.lnk" "$INSTDIR\Sona.exe"
  WriteRegStr HKCU "${uninstallKey}" "DisplayName" "Sona"
  WriteRegStr HKCU "${uninstallKey}" "DisplayVersion" "0.1.1"
  WriteRegStr HKCU "${uninstallKey}" "DisplayIcon" "$INSTDIR\Sona.exe"
  WriteRegStr HKCU "${uninstallKey}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
SectionEnd
Section "Uninstall"
  SetShellVarContext current
  SetRegView 32
  Delete "$SMPROGRAMS\Sona.lnk"
  Delete "$DESKTOP\Sona.lnk"
  Delete "$INSTDIR\Sona.exe"
  Delete "$INSTDIR\WebView2Loader.dll"
  Delete "$INSTDIR\TinyASR.txt"
  Delete "$INSTDIR\THIRD-PARTY-NOTICES.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${uninstallKey}"
SectionEnd
