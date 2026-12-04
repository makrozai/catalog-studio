; Catalog Studio - Windows installer (NSIS)
; Built by .github/workflows/release.yml. The workflow stages
; catalog-studio.exe and README.md next to this script, then runs:
;   makensis /DVERSION=<tag> installer.nsi
; Paths are resolved relative to this script's directory.

Unicode true

!ifndef VERSION
  !define VERSION "dev"
!endif

Name "Catalog Studio ${VERSION}"
OutFile "Catalog-Studio-Setup-${VERSION}.x64.exe"
InstallDir "$PROGRAMFILES64\Catalog Studio"
InstallDirRegKey HKLM "Software\Catalog Studio" "InstallDir"
; Brand icon for the installer binary and the uninstaller entry.
Icon "catalog-studio.ico"
UninstallIcon "catalog-studio.ico"
RequestExecutionLevel admin

Page directory
Page instfiles

Section "Catalog Studio (required)"
  SectionIn RO
  SetOutPath $INSTDIR
  File "catalog-studio.exe"
  File "README.md"
  WriteUninstaller "$INSTDIR\Uninstall.exe"

  WriteRegStr HKLM "Software\Catalog Studio" "InstallDir" $INSTDIR
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Catalog Studio" \
    "DisplayName" "Catalog Studio ${VERSION}"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Catalog Studio" \
    "DisplayVersion" "${VERSION}"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Catalog Studio" \
    "Publisher" "makrozai"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Catalog Studio" \
    "DisplayIcon" "$INSTDIR\catalog-studio.exe"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Catalog Studio" \
    "UninstallString" "$INSTDIR\Uninstall.exe"

  CreateDirectory "$SMPROGRAMS\Catalog Studio"
  CreateShortCut "$SMPROGRAMS\Catalog Studio\Catalog Studio.lnk" "$INSTDIR\catalog-studio.exe"
  CreateShortCut "$DESKTOP\Catalog Studio.lnk" "$INSTDIR\catalog-studio.exe"
SectionEnd

Section "Uninstall"
  Delete "$INSTDIR\catalog-studio.exe"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"

  Delete "$SMPROGRAMS\Catalog Studio\Catalog Studio.lnk"
  RMDir "$SMPROGRAMS\Catalog Studio"
  Delete "$DESKTOP\Catalog Studio.lnk"

  DeleteRegKey HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Catalog Studio"
  DeleteRegKey HKLM "Software\Catalog Studio"
SectionEnd
