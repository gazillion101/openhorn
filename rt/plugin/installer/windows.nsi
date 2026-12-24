; OpenHorn's installer for Windows (64-bit), one for everything: the application into Program Files with a Start
; menu entry, and the plug-in (OpenHorn.vst3, OpenHorn.clap) into the folders hosts look in. Each part can be left
; out. An uninstaller is listed under Windows' installed programs. Built on Linux by makensis:
;   makensis -DVERSION=0.7.0 -DSRC=<folder with OpenHorn.exe, OpenHorn.vst3 and OpenHorn.clap> -DOUT=<setup.exe> [-DSIGN=<command>] windows.nsi
; SIGN, when given, is run on the uninstaller before it is packed (the command gets the file as its last argument),
; so that the uninstaller carries a signature too; the installer itself is signed after it is built.
Unicode true
!include MUI2.nsh
!include x64.nsh

!define NAME "OpenHorn"
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\OpenHorn"

Name "${NAME} ${VERSION}"
OutFile "${OUT}"
RequestExecutionLevel admin
InstallDir "$PROGRAMFILES64\OpenHorn"
SetCompressor /SOLID lzma
!ifdef SIGN
  !uninstfinalize '${SIGN} "%1"'
!endif

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${NAME}"
VIAddVersionKey "FileDescription" "${NAME} installer"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Apache-2.0"

!define MUI_COMPONENTSPAGE_SMALLDESC
!define MUI_FINISHPAGE_TEXT "OpenHorn is installed. The application is in the Start menu. For the plug-in, start your DAW (or let it scan for new plug-ins) and add OpenHorn as an instrument on a MIDI track."
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "OpenHorn needs 64-bit Windows."
    Abort
  ${EndIf}
  SetRegView 64
FunctionEnd

Function un.onInit
  SetRegView 64
FunctionEnd

Section "OpenHorn, the application" SecApp
  SetShellVarContext all
  SetOutPath "$INSTDIR"
  File "${SRC}\OpenHorn.exe"
  CreateShortCut "$SMPROGRAMS\OpenHorn.lnk" "$INSTDIR\OpenHorn.exe"
SectionEnd

Section "Plug-in: VST3" SecVst3
  SetOutPath "$COMMONFILES64\VST3"
  File "${SRC}\OpenHorn.vst3"
SectionEnd

Section "Plug-in: CLAP" SecClap
  SetOutPath "$COMMONFILES64\CLAP"
  File "${SRC}\OpenHorn.clap"
SectionEnd

Section "-uninstaller"
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  WriteRegStr HKLM "${KEY}" "DisplayName" "${NAME}"
  WriteRegStr HKLM "${KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKLM "${KEY}" "Publisher" "Pixtorium"
  WriteRegStr HKLM "${KEY}" "URLInfoAbout" "https://github.com/gazillion101/openhorn"
  WriteRegStr HKLM "${KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKLM "${KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegDWORD HKLM "${KEY}" "NoModify" 1
  WriteRegDWORD HKLM "${KEY}" "NoRepair" 1
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecApp} "Play from a wind controller, a keyboard or the screen."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecVst3} "For most hosts: Ableton Live, Cubase, FL Studio, Reaper, Studio One, Bitwig, Ardour."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecClap} "For hosts that load CLAP: Bitwig, Reaper, FL Studio and others."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

; Whatever of the three was installed is taken away; the player's own settings and presets are left.
Section "Uninstall"
  SetShellVarContext all
  Delete "$SMPROGRAMS\OpenHorn.lnk"
  Delete "$INSTDIR\OpenHorn.exe"
  Delete "$COMMONFILES64\VST3\OpenHorn.vst3"
  Delete "$COMMONFILES64\CLAP\OpenHorn.clap"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKLM "${KEY}"
SectionEnd
