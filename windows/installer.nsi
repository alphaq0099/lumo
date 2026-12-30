; lumo per-user Windows installer (NSIS / Modern UI 2)
; Build from the repository root:
;   makensis -DVERSION=0.3.13 -DFILEVERSION=0.3.13.0 windows/installer.nsi
; Produces dist/lumo-setup-x64.exe with an uninstaller in the install folder.

Unicode True
Target amd64-unicode

!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "FileFunc.nsh"

!ifndef VERSION
  !define VERSION "0.3.13"
!endif
!ifndef FILEVERSION
  !define FILEVERSION "0.3.13.0"
!endif
!ifndef EXE_PATH
  !define EXE_PATH "${__FILEDIR__}/../dist/lumo.exe"
!endif
!ifndef OUT_PATH
  !define OUT_PATH "${__FILEDIR__}/../dist/lumo-setup-x64.exe"
!endif
!ifndef ICON_PATH
  !define ICON_PATH "${__FILEDIR__}/../assets/logo.ico"
!endif

!define APP_NAME "lumo"
!define APP_PUBLISHER "alphaq0099"
!define APP_URL "https://github.com/alphaq0099/lumo"
!define APP_EXE "lumo.exe"
!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\lumo"

Name "${APP_NAME}"
OutFile "${OUT_PATH}"
Icon "${ICON_PATH}"
UninstallIcon "${ICON_PATH}"
InstallDir "$LOCALAPPDATA\Programs\lumo"
InstallDirRegKey HKCU "Software\lumo" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma
ShowInstDetails show
ShowUninstDetails show

VIProductVersion "${FILEVERSION}"
VIAddVersionKey "ProductName" "${APP_NAME}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "lumo image viewer installer"
VIAddVersionKey "CompanyName" "${APP_PUBLISHER}"
VIAddVersionKey "LegalCopyright" "Copyright (c) 2026 ${APP_PUBLISHER}"

!define MUI_ABORTWARNING
!define MUI_ICON "${ICON_PATH}"
!define MUI_UNICON "${ICON_PATH}"
!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP_EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "Start ${APP_NAME}"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_UNPAGE_FINISH

!insertmacro MUI_LANGUAGE "English"

; Register one supported extension as a candidate in Windows' Open-with /
; Default apps UI without touching the user's current default viewer.
!macro RegisterExtension EXT
  WriteRegStr HKCU "Software\Classes\${EXT}\OpenWithProgids" "lumo.Image" ""
  WriteRegStr HKCU "Software\Classes\Applications\lumo.exe\SupportedTypes" "${EXT}" ""
  WriteRegStr HKCU "Software\lumo\Capabilities\FileAssociations" "${EXT}" "lumo.Image"
!macroend

!macro UnregisterExtension EXT
  DeleteRegValue HKCU "Software\Classes\${EXT}\OpenWithProgids" "lumo.Image"
!macroend

!macro RegisterAllExtensions
  !insertmacro RegisterExtension ".png"
  !insertmacro RegisterExtension ".jpg"
  !insertmacro RegisterExtension ".jpeg"
  !insertmacro RegisterExtension ".jfif"
  !insertmacro RegisterExtension ".gif"
  !insertmacro RegisterExtension ".webp"
  !insertmacro RegisterExtension ".bmp"
  !insertmacro RegisterExtension ".dib"
  !insertmacro RegisterExtension ".tif"
  !insertmacro RegisterExtension ".tiff"
  !insertmacro RegisterExtension ".ico"
  !insertmacro RegisterExtension ".tga"
  !insertmacro RegisterExtension ".pnm"
  !insertmacro RegisterExtension ".ppm"
  !insertmacro RegisterExtension ".pgm"
  !insertmacro RegisterExtension ".pbm"
  !insertmacro RegisterExtension ".qoi"
  !insertmacro RegisterExtension ".dds"
  !insertmacro RegisterExtension ".exr"
  !insertmacro RegisterExtension ".hdr"
  !insertmacro RegisterExtension ".avif"
  !insertmacro RegisterExtension ".jxl"
  !insertmacro RegisterExtension ".svg"
  !insertmacro RegisterExtension ".svgz"
  !insertmacro RegisterExtension ".cbz"
  !insertmacro RegisterExtension ".cbr"
  !insertmacro RegisterExtension ".zip"
  !insertmacro RegisterExtension ".rar"
  !insertmacro RegisterExtension ".epub"
  !insertmacro RegisterExtension ".pdf"
!macroend

!macro UnregisterAllExtensions
  !insertmacro UnregisterExtension ".png"
  !insertmacro UnregisterExtension ".jpg"
  !insertmacro UnregisterExtension ".jpeg"
  !insertmacro UnregisterExtension ".jfif"
  !insertmacro UnregisterExtension ".gif"
  !insertmacro UnregisterExtension ".webp"
  !insertmacro UnregisterExtension ".bmp"
  !insertmacro UnregisterExtension ".dib"
  !insertmacro UnregisterExtension ".tif"
  !insertmacro UnregisterExtension ".tiff"
  !insertmacro UnregisterExtension ".ico"
  !insertmacro UnregisterExtension ".tga"
  !insertmacro UnregisterExtension ".pnm"
  !insertmacro UnregisterExtension ".ppm"
  !insertmacro UnregisterExtension ".pgm"
  !insertmacro UnregisterExtension ".pbm"
  !insertmacro UnregisterExtension ".qoi"
  !insertmacro UnregisterExtension ".dds"
  !insertmacro UnregisterExtension ".exr"
  !insertmacro UnregisterExtension ".hdr"
  !insertmacro UnregisterExtension ".avif"
  !insertmacro UnregisterExtension ".jxl"
  !insertmacro UnregisterExtension ".svg"
  !insertmacro UnregisterExtension ".svgz"
  !insertmacro UnregisterExtension ".cbz"
  !insertmacro UnregisterExtension ".cbr"
  !insertmacro UnregisterExtension ".zip"
  !insertmacro UnregisterExtension ".rar"
  !insertmacro UnregisterExtension ".epub"
  !insertmacro UnregisterExtension ".pdf"
!macroend

Section "lumo (required)" SecMain
  SectionIn RO
  SetShellVarContext current
  SetOutPath "$INSTDIR"

  ; Close a running lumo gracefully (post WM_CLOSE, not /F) so the exe is not
  ; locked while being replaced. If it wasn't running this is a no-op.
  nsExec::ExecToStack 'taskkill /IM ${APP_EXE}'
  Pop $0
  Pop $1
  Sleep 350

  File "${EXE_PATH}"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  ; Start Menu shortcuts
  CreateDirectory "$SMPROGRAMS\lumo"
  CreateShortcut "$SMPROGRAMS\lumo\lumo.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0
  CreateShortcut "$SMPROGRAMS\lumo\Uninstall lumo.lnk" "$INSTDIR\uninstall.exe"

  ; ProgID / Open command
  WriteRegStr HKCU "Software\Classes\lumo.Image" "" "lumo image"
  WriteRegStr HKCU "Software\Classes\lumo.Image\DefaultIcon" "" "$INSTDIR\${APP_EXE},0"
  WriteRegStr HKCU "Software\Classes\lumo.Image\shell\open\command" "" '"$INSTDIR\${APP_EXE}" "%1"'

  ; Applications entry helps the classic Open With picker too
  WriteRegStr HKCU "Software\Classes\Applications\lumo.exe" "FriendlyAppName" "lumo"
  WriteRegStr HKCU "Software\Classes\Applications\lumo.exe\shell\open\command" "" '"$INSTDIR\${APP_EXE}" "%1"'

  ; Right-click "Open with lumo" for one or many selected files
  WriteRegStr HKCU "Software\Classes\*\shell\Open with lumo" "MUIVerb" "Open with lumo"
  WriteRegStr HKCU "Software\Classes\*\shell\Open with lumo" "Icon" "$INSTDIR\${APP_EXE},0"
  WriteRegStr HKCU "Software\Classes\*\shell\Open with lumo" "MultiSelectModel" "Player"
  WriteRegStr HKCU "Software\Classes\*\shell\Open with lumo\command" "" '"$INSTDIR\${APP_EXE}" "%1"'

  ; Default Apps capabilities (registered, never forced as default)
  WriteRegStr HKCU "Software\lumo\Capabilities" "ApplicationName" "lumo"
  WriteRegStr HKCU "Software\lumo\Capabilities" "ApplicationDescription" "Fast, lightweight image viewer, comic album reader and basic editor"
  WriteRegStr HKCU "Software\lumo\Capabilities" "ApplicationIcon" "$INSTDIR\${APP_EXE},0"
  WriteRegStr HKCU "Software\RegisteredApplications" "lumo" "Software\lumo\Capabilities"
  !insertmacro RegisterAllExtensions

  ; App Paths: Win+R -> lumo
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\App Paths\lumo.exe" "" "$INSTDIR\${APP_EXE}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\App Paths\lumo.exe" "Path" "$INSTDIR"

  ; Install metadata and Add/Remove Programs entry
  WriteRegStr HKCU "Software\lumo" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\lumo" "Version" "${VERSION}"

  WriteRegStr HKCU "${UNINST_KEY}" "DisplayName" "lumo"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINST_KEY}" "Publisher" "${APP_PUBLISHER}"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayIcon" "$INSTDIR\${APP_EXE},0"
  WriteRegStr HKCU "${UNINST_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINST_KEY}" "URLInfoAbout" "${APP_URL}"
  WriteRegStr HKCU "${UNINST_KEY}" "URLUpdateInfo" "${APP_URL}/releases/latest"
  WriteRegStr HKCU "${UNINST_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINST_KEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${UNINST_KEY}" "EstimatedSize" $0

  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd

Section /o "Desktop shortcut" SecDesktop
  SetShellVarContext current
  CreateShortcut "$DESKTOP\lumo.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0
SectionEnd

LangString DESC_SecMain ${LANG_ENGLISH} "Install lumo (image viewer, comic reader and editor) for the current user. No administrator rights required."
LangString DESC_SecDesktop ${LANG_ENGLISH} "Create a shortcut on the Desktop."
!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecMain} $(DESC_SecMain)
  !insertmacro MUI_DESCRIPTION_TEXT ${SecDesktop} $(DESC_SecDesktop)
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  SetShellVarContext current

  ; Try to close a running lumo gracefully before deleting files.
  nsExec::ExecToStack 'taskkill /IM ${APP_EXE}'
  Pop $0
  Pop $1
  Sleep 350

  Delete "$DESKTOP\lumo.lnk"
  Delete "$SMPROGRAMS\lumo\lumo.lnk"
  Delete "$SMPROGRAMS\lumo\Uninstall lumo.lnk"
  RMDir "$SMPROGRAMS\lumo"

  DeleteRegKey HKCU "Software\Classes\lumo.Image"
  DeleteRegKey HKCU "Software\Classes\Applications\lumo.exe"
  DeleteRegKey HKCU "Software\Classes\*\shell\Open with lumo"
  DeleteRegValue HKCU "Software\RegisteredApplications" "lumo"
  !insertmacro UnregisterAllExtensions
  DeleteRegKey HKCU "Software\lumo\Capabilities"
  DeleteRegKey HKCU "Software\lumo"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\App Paths\lumo.exe"
  DeleteRegKey HKCU "${UNINST_KEY}"

  Delete "$INSTDIR\lumo.exe.old"
  Delete "$INSTDIR\${APP_EXE}"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"

  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd
