; LJ Buddy installer for Windows (NSIS 3). The release workflow builds the three programs into installer\stage
; and runs:  makensis -DVERSION=0.1.40 installer/lj-buddy.nsi
; LJ Buddy, the Art-Net Translator and the Fixture Converter all live in the same LJ Buddy folder.

Unicode true
ManifestDPIAware true
!include "MUI2.nsh"

!ifndef VERSION
  !define VERSION "0.1.0"
!endif
!define APP "LJ Buddy"
!define EXE "lj-buddy.exe"
!define TRANSLATOR "LJ Buddy ArtNet Translator"
!define TRANSLATOR_EXE "lj-buddy-artnet-translator.exe"
!define CONVERTER "LJ Buddy Fixture Converter"
!define CONVERTER_EXE "lj-buddy-fixture-converter.exe"
!define DISCORD "https://discord.gg/CZxsaywpTy"
!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\LJBuddy"

Name "${APP} ${VERSION}"
OutFile "..\dist\LJ-Buddy-Setup-${VERSION}.exe"
InstallDir "$PROGRAMFILES64\${APP}"
InstallDirRegKey HKLM "Software\LJBuddy" "InstallDir"
RequestExecutionLevel admin
SetCompressor /SOLID lzma
BrandingText "LJ Buddy ${VERSION} - part of JayBuddies"

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${APP}"
VIAddVersionKey "FileDescription" "${APP} installer"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "MIT"

!define MUI_ICON "..\assets\lj-buddy.ico"
!define MUI_UNICON "..\assets\lj-buddy.ico"
!define MUI_ABORTWARNING
!define MUI_BGCOLOR "111111"
!define MUI_TEXTCOLOR "F2F2F2"
!define MUI_WELCOMEFINISHPAGE_BITMAP "welcome.bmp"
!define MUI_UNWELCOMEFINISHPAGE_BITMAP "welcome.bmp"
!define MUI_HEADERIMAGE
!define MUI_HEADERIMAGE_RIGHT
!define MUI_HEADERIMAGE_BITMAP "header.bmp"
!define MUI_HEADERIMAGE_UNBITMAP "header.bmp"
!define MUI_COMPONENTSPAGE_SMALLDESC
!define MUI_WELCOMEPAGE_TITLE "Welcome to LJ Buddy ${VERSION}"
!define MUI_WELCOMEPAGE_TEXT "LJ Buddy is a lighting console made to be easy to understand: patch your fixtures, build looks and cues, and send them out over Art-Net, sACN or a USB-DMX interface.$\r$\n$\r$\nOn the next page you can also install its two companions, the Art-Net Translator and the Fixture Converter. Everything goes into one LJ Buddy folder.$\r$\n$\r$\nClick Next to continue."
!define MUI_FINISHPAGE_TITLE "LJ Buddy is ready"
!define MUI_FINISHPAGE_TEXT "LJ Buddy ${VERSION} is installed. It opens where you left it every time, with the show still playing."
!define MUI_FINISHPAGE_RUN "$INSTDIR\${EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "Open LJ Buddy now"
!define MUI_FINISHPAGE_LINK "Join the JayBuddies community on Discord"
!define MUI_FINISHPAGE_LINK_LOCATION "${DISCORD}"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Section "LJ Buddy (lighting console)" SecMain
  SectionIn RO
  nsExec::Exec 'taskkill /F /IM ${EXE}'
  Sleep 500
  SetOutPath "$INSTDIR"
  File "stage\${EXE}"
  File "..\assets\lj-buddy.ico"
  File /oname=README.txt "..\README.md"
  File /oname=LICENSE.txt "..\LICENSE"
  WriteUninstaller "$INSTDIR\Uninstall.exe"

  CreateDirectory "$SMPROGRAMS\${APP}"
  CreateShortcut "$SMPROGRAMS\${APP}\${APP}.lnk" "$INSTDIR\${EXE}" "" "$INSTDIR\lj-buddy.ico"
  CreateShortcut "$SMPROGRAMS\${APP}\Uninstall ${APP}.lnk" "$INSTDIR\Uninstall.exe"

  ; The remote control of phones and tablets comes in over the network.
  nsExec::Exec 'netsh advfirewall firewall delete rule name="${APP}"'
  nsExec::Exec 'netsh advfirewall firewall add rule name="${APP}" dir=in action=allow program="$INSTDIR\${EXE}" enable=yes'

  WriteRegStr HKLM "Software\LJBuddy" "InstallDir" "$INSTDIR"
  WriteRegStr HKLM "${UNINST_KEY}" "DisplayName" "${APP}"
  WriteRegStr HKLM "${UNINST_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKLM "${UNINST_KEY}" "DisplayIcon" "$INSTDIR\lj-buddy.ico"
  WriteRegStr HKLM "${UNINST_KEY}" "Publisher" "JayBuddies"
  WriteRegStr HKLM "${UNINST_KEY}" "URLInfoAbout" "https://github.com/mariance95/lj-buddy"
  WriteRegStr HKLM "${UNINST_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKLM "${UNINST_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKLM "${UNINST_KEY}" "NoModify" 1
  WriteRegDWORD HKLM "${UNINST_KEY}" "NoRepair" 1
SectionEnd

Section "Art-Net Translator" SecTranslator
  nsExec::Exec 'taskkill /F /IM ${TRANSLATOR_EXE}'
  Sleep 300
  SetOutPath "$INSTDIR"
  File "stage\${TRANSLATOR_EXE}"
  CreateShortcut "$SMPROGRAMS\${APP}\${TRANSLATOR}.lnk" "$INSTDIR\${TRANSLATOR_EXE}"
  nsExec::Exec 'netsh advfirewall firewall delete rule name="${TRANSLATOR}"'
  nsExec::Exec 'netsh advfirewall firewall add rule name="${TRANSLATOR}" dir=in action=allow protocol=UDP localport=6454 program="$INSTDIR\${TRANSLATOR_EXE}" enable=yes'
SectionEnd

Section "Fixture Converter" SecConverter
  SetOutPath "$INSTDIR"
  File "stage\${CONVERTER_EXE}"
  CreateShortcut "$SMPROGRAMS\${APP}\${CONVERTER}.lnk" "$INSTDIR\${CONVERTER_EXE}"
SectionEnd

Section "Desktop shortcut" SecDesktop
  CreateShortcut "$DESKTOP\${APP}.lnk" "$INSTDIR\${EXE}" "" "$INSTDIR\lj-buddy.ico"
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecMain} "The lighting console: patch, programmer, cues, effects and DMX output."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecTranslator} "Turns Art-Net from any console into DMX on USB interfaces (Enttec Open DMX, DMX USB Pro and clones)."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecConverter} "Converts fixtures between FreeStyler, grandMA2, dot2, Avolites and LJ Buddy, and creates new ones."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecDesktop} "Puts an LJ Buddy icon on the desktop."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  nsExec::Exec 'taskkill /F /IM ${EXE}'
  nsExec::Exec 'taskkill /F /IM ${TRANSLATOR_EXE}'
  nsExec::Exec 'taskkill /F /IM ${CONVERTER_EXE}'
  Sleep 500
  nsExec::Exec 'netsh advfirewall firewall delete rule name="${APP}"'
  nsExec::Exec 'netsh advfirewall firewall delete rule name="${TRANSLATOR}"'
  Delete "$INSTDIR\${EXE}"
  Delete "$INSTDIR\${TRANSLATOR_EXE}"
  Delete "$INSTDIR\${CONVERTER_EXE}"
  Delete "$INSTDIR\lj-buddy.ico"
  Delete "$INSTDIR\README.txt"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${APP}\*.lnk"
  RMDir "$SMPROGRAMS\${APP}"
  Delete "$DESKTOP\${APP}.lnk"
  DeleteRegKey HKLM "${UNINST_KEY}"
  DeleteRegKey HKLM "Software\LJBuddy"
SectionEnd
