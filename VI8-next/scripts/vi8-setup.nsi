; VI8 per-user Windows installer (NSIS 3.x / MUI2)
; Built by vi8-pack.ps1 with:
;   /DVERSION=x.y.z /DPAYLOAD=<staged-folder> /DICON=<icon.ico> /DOUTFILE=<VI8-0.0.N-Setup.exe>
;
; Installs into %LOCALAPPDATA%\VI8 (no admin / UAC required), beside an installed VODKA and without touching it.

Unicode True

!include "MUI2.nsh"
!include "FileFunc.nsh"
!include "LogicLib.nsh"

!ifndef VERSION
  !error "VERSION must be defined (/DVERSION=x.y.z)"
!endif
!ifndef PAYLOAD
  !error "PAYLOAD must be defined (/DPAYLOAD=path)"
!endif
!ifndef ICON
  !error "ICON must be defined (/DICON=path)"
!endif
!ifndef OUTFILE
  !error "OUTFILE must be defined (/DOUTFILE=path)"
!endif

!define APP_NAME "VI8"
!define PUBLISHER "miladateight (fork of VODKA by skuza)"
!define WEBSITE "https://github.com/miladateight/VI8"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_NAME}"
!define APP_KEY "Software\${APP_NAME}"

!ifdef FULL
  !define TITLE "${APP_NAME} Full Mod"
!else
  !define TITLE "${APP_NAME}"
!endif
Name "${TITLE} ${VERSION}"
OutFile "${OUTFILE}"
InstallDir "$LOCALAPPDATA\${APP_NAME}"
InstallDirRegKey HKCU "${APP_KEY}" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma
ShowInstDetails show
ShowUnInstDetails show

; Modern UI configuration
!define MUI_ABORTWARNING
!define MUI_ICON "${ICON}"
!define MUI_UNICON "${ICON}"
!define MUI_WELCOMEPAGE_TITLE "Install ${TITLE} ${VERSION}"
!define MUI_WELCOMEPAGE_TEXT "This wizard installs ${APP_NAME} and its launcher into your user folder (no administrator rights needed).$\r$\n$\r$\nAfter installation, launch ${APP_NAME} from your Desktop or Start Menu shortcut to set up your files and start playing."
!define MUI_FINISHPAGE_RUN "$INSTDIR\VI8.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Launch ${APP_NAME}"
!define MUI_FINISHPAGE_NOAUTOCLOSE

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_UNPAGE_FINISH

!insertmacro MUI_LANGUAGE "English"

; The launcher updates itself with `/S /UPDATE /D=its folder` (own_update.rs): the files alone, in a folder that has them,
; no shortcuts, and the launcher is opened again.
Var Update

Function .onInit
  StrCpy $Update 0
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/UPDATE" $1
  ${IfNot} ${Errors}
    StrCpy $Update 1
    ${IfNot} ${FileExists} "$INSTDIR\VI8.exe"
      Abort
    ${EndIf}
    ; Both programs have to be closed before any file is changed: half a minute, then all stays as it is.
    StrCpy $2 0
    ${Do}
      ClearErrors
      FileOpen $3 "$INSTDIR\VI8.exe" a
      ${IfNot} ${Errors}
        FileClose $3
        StrCpy $4 "$INSTDIR\vi8-runtime.exe"
        ${If} ${FileExists} "$INSTDIR\vodka.exe"
          StrCpy $4 "$INSTDIR\vodka.exe"
        ${EndIf}
        FileOpen $3 "$4" a
        ${IfNot} ${Errors}
          FileClose $3
          ${ExitDo}
        ${EndIf}
      ${EndIf}
      IntOp $2 $2 + 1
      ${If} $2 > 60
        Exec '"$INSTDIR\VI8.exe"'
        Abort
      ${EndIf}
      Sleep 500
    ${Loop}
  ${EndIf}
FunctionEnd

Section "Install" SecInstall
  SetOutPath "$INSTDIR"

  ; The core's name up to 0.0.22, in a folder of VI8 alone.
  ${If} ${FileExists} "$INSTDIR\VI8.exe"
    Delete "$INSTDIR\vodka.exe"
  ${EndIf}

  ; Copy only the release payload; never delete user-downloaded runtimes
  ; (dlss, fsr, streamline, D3D12, xess, mfg, mods, bindings.ini, the keys in keyboard) on upgrade.
  File /r "${PAYLOAD}\*.*"

  ${If} $Update = 1
    ; An installed copy tells Windows its new version; a portable one has no entry and gets none.
    ReadRegStr $0 HKCU "${UNINSTALL_KEY}" "InstallLocation"
    ${If} $0 == $INSTDIR
      WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
      WriteUninstaller "$INSTDIR\Uninstall.exe"
    ${EndIf}
    Exec '"$INSTDIR\VI8.exe"'
    Return
  ${EndIf}

  ; Save install dir for future upgrades
  WriteRegStr HKCU "${APP_KEY}" "InstallDir" "$INSTDIR"

  ; Write uninstaller and HKCU Add/Remove Programs metadata
  WriteUninstaller "$INSTDIR\Uninstall.exe"

  ; Size of the files this installer ships, in KB. Measuring $INSTDIR instead
  ; would walk every runtime, mod and cache the user keeps there, which takes
  ; minutes on an upgrade and delays the shortcuts and registry entries below.
  SectionGetSize ${SecInstall} $0

  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "${PUBLISHER}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "URLInfoAbout" "${WEBSITE}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "HelpLink" "${WEBSITE}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\VI8.exe,0"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "EstimatedSize" $0

  ; Start Menu and Desktop shortcuts (WorkingDirectory = $INSTDIR)
  CreateDirectory "$SMPROGRAMS\${APP_NAME}"
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk" "$INSTDIR\VI8.exe" "" "$INSTDIR\VI8.exe" 0
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\Uninstall ${APP_NAME}.lnk" "$INSTDIR\Uninstall.exe"
  CreateShortCut "$DESKTOP\${APP_NAME}.lnk" "$INSTDIR\VI8.exe" "" "$INSTDIR\VI8.exe" 0
SectionEnd

Section "Uninstall"
  ; Remove shortcuts
  Delete "$DESKTOP\${APP_NAME}.lnk"
  Delete "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk"
  Delete "$SMPROGRAMS\${APP_NAME}\Uninstall ${APP_NAME}.lnk"
  RMDir "$SMPROGRAMS\${APP_NAME}"

  ; Remove only files/folders installed by VI8 (preserve user files if any)
  !include "${UNINSTALL_FILES}"
  Delete "$INSTDIR\Uninstall.exe"
  ; What the engine made here of the player's own copy of the game; saves, settings and caches stay.
  RMDir /r "$INSTDIR\native"
  RMDir "$INSTDIR\shader-replace"
  RMDir "$INSTDIR\scripts"
  RMDir "$INSTDIR\keyboard"
  RMDir "$INSTDIR\licenses"
  RMDir "$INSTDIR\fixes"
  RMDir "$INSTDIR\mods_downloads"
  RMDir "$INSTDIR"

  ; Clean registry entries
  DeleteRegKey HKCU "${UNINSTALL_KEY}"
  DeleteRegKey HKCU "${APP_KEY}"
SectionEnd
