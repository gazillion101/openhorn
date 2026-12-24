; The plug-in's installer for Windows (64-bit): OpenHorn.vst3 and OpenHorn.clap into the folders hosts look in,
; and an uninstaller listed under Windows' installed programs. Built on Linux by makensis:
;   makensis -DVERSION=0.7.0 -DSRC=<folder with OpenHorn.vst3 and OpenHorn.clap> -DOUT=<setup.exe> [-DSIGN=<command>] windows.nsi
; SIGN, when given, is run on the uninstaller before it is packed (the command gets the file as its last argument),
; so that the uninstaller carries a signature too; the installer itself is signed after it is built.
Unicode true
!include MUI2.nsh
!include x64.nsh

!define NAME "OpenHorn plug-in"
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\OpenHornPlugin"

Name "${NAME} ${VERSION}"
OutFile "${OUT}"
RequestExecutionLevel admin
InstallDir "$PROGRAMFILES64\OpenHorn plug-in"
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
!define MUI_FINISHPAGE_TEXT "OpenHorn is installed. Start your DAW (or let it scan for new plug-ins) and add OpenHorn as an instrument on a MIDI track."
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
FunctionEnd

Section "VST3" SecVst3
  SetOutPath "$COMMONFILES64\VST3"
  File "${SRC}\OpenHorn.vst3"
SectionEnd

Section "CLAP" SecClap
  SetOutPath "$COMMONFILES64\CLAP"
  File "${SRC}\OpenHorn.clap"
SectionEnd

Section "-uninstaller"
  SetRegView 64
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  WriteRegStr HKLM "${KEY}" "DisplayName" "${NAME}"
  WriteRegStr HKLM "${KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKLM "${KEY}" "Publisher" "Pixtorium"
  WriteRegStr HKLM "${KEY}" "URLInfoAbout" "https://github.com/gazillion101/openhorn"
  WriteRegStr HKLM "${KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegDWORD HKLM "${KEY}" "NoModify" 1
  WriteRegDWORD HKLM "${KEY}" "NoRepair" 1
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecVst3} "For most hosts: Ableton Live, Cubase, FL Studio, Reaper, Studio One, Bitwig, Ardour."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecClap} "For hosts that load CLAP: Bitwig, Reaper, FL Studio and others."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  SetRegView 64
  Delete "$COMMONFILES64\VST3\OpenHorn.vst3"
  Delete "$COMMONFILES64\CLAP\OpenHorn.clap"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKLM "${KEY}"
SectionEnd
