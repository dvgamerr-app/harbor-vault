; Per-user installer, unsigned. From the repository root:
;   powershell -ExecutionPolicy Bypass -File installer/build.ps1
Unicode true
!include MUI2.nsh
!include LogicLib.nsh
!include WordFunc.nsh
!include FileFunc.nsh
!include StrFunc.nsh
${Using:StrFunc} UnStrStr

!define NAME "Harbor Vault"
!searchparse /file "..\Cargo.toml" 'version = "' VERSION '"'
!define RELEASE "..\target\release"
!define SOURCE ".."

; A test build redirects these so it cannot touch a real installation.
!ifndef KEYS
  !define KEYS "Software"
  !define DATA "$LOCALAPPDATA\${NAME}"
  !define SHORTCUTS "$SMPROGRAMS"
  !define OUTPUT "${RELEASE}\harbor-vault-${VERSION}-setup.exe"
!endif
!define UNINSTALL "${KEYS}\Microsoft\Windows\CurrentVersion\Uninstall\${NAME}"
!define RUN "${KEYS}\Microsoft\Windows\CurrentVersion\Run"

Name "${NAME}"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\Programs\${NAME}"
RequestExecutionLevel user
SetCompressor /SOLID lzma
VIProductVersion "${VERSION}.0"
VIAddVersionKey ProductName "${NAME}"
VIAddVersionKey FileDescription "${NAME} Setup"
VIAddVersionKey FileVersion "${VERSION}"
VIAddVersionKey LegalCopyright ""

!define MUI_ICON "${SOURCE}\assets\app\app.ico"
!define MUI_UNICON "${SOURCE}\assets\app\app.ico"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "${SOURCE}\licenses\bitwarden-clients-GPL3.txt"
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\harbor-vault.exe"
!insertmacro MUI_PAGE_FINISH
!define MUI_UNCONFIRMPAGE_TEXT_TOP "Your vault files are kept. Only the application is removed."
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

; The app starts its own update with /S /UPDATE and is still exiting at that point.
Var Update
Function .onInit
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/UPDATE" $1
  ${IfNot} ${Errors}
    StrCpy $Update 1
  ${EndIf}
FunctionEnd

!macro WaitClosed FILE
  StrCpy $1 0
  ${Do}
    ClearErrors
    FileOpen $0 "$INSTDIR\${FILE}" a
    ${IfNot} ${Errors}
      FileClose $0
      ${ExitDo}
    ${EndIf}
    Sleep 500
    IntOp $1 $1 + 1
  ${LoopUntil} $1 >= 60
!macroend

; Windows refuses to open a running program for writing.
!macro RequireClosed FILE
  ${If} ${FileExists} "$INSTDIR\${FILE}"
    ClearErrors
    FileOpen $0 "$INSTDIR\${FILE}" a
    ${If} ${Errors}
      MessageBox MB_OK|MB_ICONSTOP "${NAME} is still running. Exit it (also from the tray) and close browsers connected to it, then try again." /SD IDOK
      SetErrorLevel 2
      Quit
    ${EndIf}
    FileClose $0
  ${EndIf}
!macroend

; A browser may keep its proxy running. Windows still lets a running program be renamed.
!macro SetAsideProxy
  Delete "$INSTDIR\harbor-vault-proxy.old"
  ${If} ${FileExists} "$INSTDIR\harbor-vault-proxy.exe"
  ${AndIfNot} ${FileExists} "$INSTDIR\harbor-vault-proxy.old"
    Rename "$INSTDIR\harbor-vault-proxy.exe" "$INSTDIR\harbor-vault-proxy.old"
  ${EndIf}
!macroend

Section
  ${If} $Update == 1
    !insertmacro WaitClosed harbor-vault.exe
  ${EndIf}
  !insertmacro RequireClosed harbor-vault.exe
  !insertmacro SetAsideProxy
  !insertmacro RequireClosed harbor-vault-proxy.exe
  SetOutPath "$INSTDIR"
  File "${RELEASE}\harbor-vault.exe"
  File "${RELEASE}\harbor-vault-proxy.exe"
  SetOutPath "$INSTDIR\licenses"
  File "${SOURCE}\licenses\*.*"
  File "/oname=fonts-OFL.txt" "${SOURCE}\assets\fonts\OFL.txt"
  File "/oname=tldts.txt" "${SOURCE}\assets\licenses\tldts.txt"
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortcut "${SHORTCUTS}\${NAME}.lnk" "$INSTDIR\harbor-vault.exe"
  WriteRegStr HKCU "${UNINSTALL}" DisplayName "${NAME}"
  WriteRegStr HKCU "${UNINSTALL}" DisplayVersion "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL}" DisplayIcon "$INSTDIR\harbor-vault.exe"
  WriteRegStr HKCU "${UNINSTALL}" InstallLocation "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL}" UninstallString '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL}" QuietUninstallString '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTALL}" NoModify 1
  WriteRegDWORD HKCU "${UNINSTALL}" NoRepair 1
  Delete "$INSTDIR\harbor-vault-proxy.old"
  ${If} $Update == 1
    Exec '"$INSTDIR\harbor-vault.exe"'
  ${EndIf}
SectionEnd

; Another copy of the app may own the shared manifest; then its registration stays.
!macro RemoveBrowser BROWSER FILE
  !insertmacro RemoveBrowserView 32 "${BROWSER}" "${FILE}"
  !insertmacro RemoveBrowserView 64 "${BROWSER}" "${FILE}"
!macroend
!macro RemoveBrowserView BITS BROWSER FILE
  SetRegView ${BITS}
  ReadRegStr $0 HKCU "${KEYS}\${BROWSER}\NativeMessagingHosts\com.8bit.bitwarden" ""
  ${If} $0 == "${DATA}\browsers\${FILE}"
    DeleteRegKey HKCU "${KEYS}\${BROWSER}\NativeMessagingHosts\com.8bit.bitwarden"
  ${EndIf}
!macroend

Function un.OwnsManifest
  ; Stack: manifest path -> 1 when it starts this installation's proxy.
  Exch $0
  Push $1
  Push $2
  Push $3
  StrCpy $3 0
  ${WordReplace} "$INSTDIR\harbor-vault-proxy.exe" "\" "\\" "+" $1
  ClearErrors
  FileOpen $0 $0 r
  ${IfNot} ${Errors}
    ${Do}
      ClearErrors
      FileRead $0 $2
      ${If} ${Errors}
        ${ExitDo}
      ${EndIf}
      ${UnStrStr} $2 $2 '"$1"'
      ${If} $2 != ""
        StrCpy $3 1
      ${EndIf}
    ${Loop}
    FileClose $0
  ${EndIf}
  StrCpy $0 $3
  Pop $3
  Pop $2
  Pop $1
  Exch $0
FunctionEnd

Section Uninstall
  !insertmacro RequireClosed harbor-vault.exe
  !insertmacro RequireClosed harbor-vault-proxy.exe
  Push "${DATA}\browsers\chrome.json"
  Call un.OwnsManifest
  Pop $1
  ${If} $1 == 1
    !insertmacro RemoveBrowser "Microsoft\Edge" chrome.json
    !insertmacro RemoveBrowser "Google\Chrome" chrome.json
    !insertmacro RemoveBrowser "BraveSoftware\Brave-Browser" chrome.json
    !insertmacro RemoveBrowser "Chromium" chrome.json
    !insertmacro RemoveBrowser "Vivaldi" chrome.json
    !insertmacro RemoveBrowser "Mozilla" firefox.json
    SetRegView default
    Delete "${DATA}\browsers\chrome.json"
    Delete "${DATA}\browsers\firefox.json"
  ${EndIf}
  ReadRegStr $0 HKCU "${RUN}" "${NAME}"
  ${If} $0 == '"$INSTDIR\harbor-vault.exe"'
    DeleteRegValue HKCU "${RUN}" "${NAME}"
  ${EndIf}
  DeleteRegKey HKCU "${UNINSTALL}"
  Delete "${SHORTCUTS}\${NAME}.lnk"
  Delete "$INSTDIR\harbor-vault.exe"
  Delete "$INSTDIR\harbor-vault-proxy.exe"
  Delete "$INSTDIR\harbor-vault-proxy.old"
  Delete "$INSTDIR\uninstall.exe"
  RMDir /r "$INSTDIR\licenses"
  ; The vault and account caches live beside the program, so the folder goes only when empty.
  RMDir "$INSTDIR"
SectionEnd
