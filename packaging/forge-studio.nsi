; Forge Studio per-user installer (NSIS). Builds on windows-latest, which
; ships makensis. Installs the whole forge suite into %LOCALAPPDATA% so
; Studio finds its preview hosts beside its own executable, then registers
; the .forge.yaml file association and an Add/Remove Programs entry.
; VERSION, DISTDIR and OUT come in via /D defines from the workflow.

Unicode true
RequestExecutionLevel user
SetCompressor /SOLID lzma

!include "MUI2.nsh"
!include "FileFunc.nsh"
!include "StrFunc.nsh"
${StrStr}
${UnStrRep}

Name "Forge Studio"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\Forge Studio"
Icon "${DISTDIR}\icon.ico"
UninstallIcon "${DISTDIR}\icon.ico"
BrandingText "gpui-forge ${VERSION}"

!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Section "Forge Studio" SEC01
  SetOutPath "$INSTDIR"
  ; The exes, the bundled GStreamer runtime DLLs and the plugin tree
  ; under lib\gstreamer-1.0 — playbin resolves them beside the app.
  File /r "${DISTDIR}\*.*"

  WriteUninstaller "$INSTDIR\uninstall.exe"

  ; Start Menu entry for the GUI app.
  CreateDirectory "$SMPROGRAMS\Forge Studio"
  CreateShortcut "$SMPROGRAMS\Forge Studio\Forge Studio.lnk" \
      "$INSTDIR\forge-studio.exe" "" "$INSTDIR\icon.ico"
  CreateShortcut "$SMPROGRAMS\Forge Studio\Uninstall.lnk" \
      "$INSTDIR\uninstall.exe"

  ; Add/Remove Programs registration.
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ForgeStudio" \
      "DisplayName" "Forge Studio"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ForgeStudio" \
      "DisplayIcon" "$INSTDIR\icon.ico"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ForgeStudio" \
      "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ForgeStudio" \
      "Publisher" "gpui-forge"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ForgeStudio" \
      "UninstallString" "$INSTDIR\uninstall.exe"
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ForgeStudio" \
      "EstimatedSize" $0

  ; The .forge.yaml document type. Files open in Forge Studio.
  WriteRegStr HKCU "Software\Classes\.forge.yaml" "" "ForgeStudio.Document"
  WriteRegStr HKCU "Software\Classes\ForgeStudio.Document" "" "Forge document"
  WriteRegStr HKCU "Software\Classes\ForgeStudio.Document\DefaultIcon" \
      "" "$INSTDIR\icon.ico"
  WriteRegStr HKCU "Software\Classes\ForgeStudio.Document\shell\open\command" \
      "" '"$INSTDIR\forge-studio.exe" "%1"'

  ; Put the suite on the user PATH so `forge` works in a terminal.
  ReadRegStr $0 HKCU "Environment" "Path"
  StrCmp $0 "" 0 path_exists
    WriteRegExpandStr HKCU "Environment" "Path" "$INSTDIR"
    Goto path_done
  path_exists:
    ${StrStr} $1 ";$0;" ";$INSTDIR;"
    StrCmp $1 "" 0 path_done
    WriteRegExpandStr HKCU "Environment" "Path" "$0;$INSTDIR"
  path_done:
SectionEnd

Section "Uninstall"
  ; The install dir is dedicated to Forge Studio — remove it whole,
  ; including the bundled GStreamer plugin tree under lib.
  RMDir /r "$INSTDIR"
  Delete "$SMPROGRAMS\Forge Studio\*.lnk"
  RMDir "$SMPROGRAMS\Forge Studio"

  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\ForgeStudio"
  DeleteRegKey HKCU "Software\Classes\ForgeStudio.Document"
  DeleteRegKey HKCU "Software\Classes\.forge.yaml"

  ; Remove the install dir from the user PATH when it sits there.
  ReadRegStr $0 HKCU "Environment" "Path"
  StrCmp $0 "$INSTDIR" 0 path_not_alone
    DeleteRegValue HKCU "Environment" "Path"
    Goto path_done
  path_not_alone:
    ${UnStrRep} $0 $0 "$INSTDIR;" ""
    ${UnStrRep} $0 $0 ";$INSTDIR" ""
    WriteRegExpandStr HKCU "Environment" "Path" "$0"
  path_done:
SectionEnd
