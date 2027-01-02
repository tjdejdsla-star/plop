; plop 설치 파일. 관리자 없이 사용자 폴더에 깐다.
; 이 파일은 BOM 이 붙은 UTF-8 로 둔다. BOM 이 없으면 윈도우의 makensis 가 한글을 깨뜨린다.
;
;   makensis /DVERSION=1.22.3 /DEXE=..\target\release\plop.exe /DCLI=..\target\release\plop-cli.exe /DHWP=..\hwp\target\release\plop-hwp.exe /DOUT=plop-setup.exe plop.nsi
;
;   plop-setup.exe /S          묻지 않고 깐다(켜지는 않는다)
;   plop-setup.exe /S /BOOT    PC 를 켤 때 함께 켜기까지
;   plop-setup.exe /LANG=1042  윈도우의 언어와 상관없이 한국어로(1033 은 영어)
;   uninstall.exe /S           묻지 않고 지운다. 자료는 남긴다
;   uninstall.exe /S /PURGE    자료까지 지운다
Unicode true
SetCompressor /SOLID lzma
; Match the assets shared by the app and CLI across the intervening HWP helper.
SetCompressorDictSize 64
ManifestDPIAware true
RequestExecutionLevel user

!include MUI2.nsh
!include FileFunc.nsh
!include LogicLib.nsh

!define UNINST "Software\Microsoft\Windows\CurrentVersion\Uninstall\plop"
!define RUN "Software\Microsoft\Windows\CurrentVersion\Run"
!define APPROVED "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"
!define WEBVIEW "Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
!define WEBVIEW_URL "https://go.microsoft.com/fwlink/p/?LinkId=2124703"

Name "plop"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\plop"
InstallDirRegKey HKCU "${UNINST}" "InstallLocation"
BrandingText " "
ShowInstDetails nevershow
ShowUninstDetails nevershow

VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=0 "ProductName" "plop"
VIAddVersionKey /LANG=0 "FileDescription" "plop"
VIAddVersionKey /LANG=0 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=0 "ProductVersion" "${VERSION}"
VIAddVersionKey /LANG=0 "LegalCopyright" "MIT License"

!define MUI_ICON "..\app\resources\plop.ico"
!define MUI_UNICON "..\app\resources\plop.ico"
!define MUI_WELCOMEFINISHPAGE_BITMAP "side.bmp"
!define MUI_UNWELCOMEFINISHPAGE_BITMAP "side.bmp"

!define MUI_WELCOMEPAGE_TITLE "$(HELLO)"
!define MUI_WELCOMEPAGE_TEXT "$(HELLO_TEXT)"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_TITLE "$(DONE)"
!define MUI_FINISHPAGE_TEXT "$(DONE_TEXT)"
!define MUI_FINISHPAGE_RUN "$INSTDIR\plop.exe"
!define MUI_FINISHPAGE_RUN_TEXT "$(OPEN)"
; 두 번째 고르기 칸은 본디 '읽어 보기' 자리다. NSIS 에 칸이 둘뿐이라 이것을 쓴다
!define MUI_FINISHPAGE_SHOWREADME ""
!define MUI_FINISHPAGE_SHOWREADME_TEXT "$(BOOT)"
!define MUI_FINISHPAGE_SHOWREADME_FUNCTION BootOn
!define MUI_PAGE_CUSTOMFUNCTION_SHOW KeepBoot
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE BootOff
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Korean"
; 한국어의 기본값은 굴림이라 흐릿하다. 윈도우가 쓰는 글꼴로 바꾼다
SetFont /LANG=${LANG_KOREAN} "맑은 고딕" 9
SetFont /LANG=${LANG_ENGLISH} "Segoe UI" 9

LangString HELLO ${LANG_KOREAN} "plop"
LangString HELLO ${LANG_ENGLISH} "plop"
LangString HELLO_TEXT ${LANG_KOREAN} "한 줄로 맡기면 이 PC 의 AI 들이 나눠 처리해요.$\r$\n$\r$\n관리자 권한 없이 내 폴더에 깔아요."
LangString HELLO_TEXT ${LANG_ENGLISH} "Say it in one line and the AIs on this PC share the work.$\r$\n$\r$\nIt installs in your own folder. No administrator needed."
LangString DONE ${LANG_KOREAN} "다 깔았어요"
LangString DONE ${LANG_ENGLISH} "All set"
LangString DONE_TEXT ${LANG_KOREAN} "창을 닫아도 plop 은 작업 표시줄 오른쪽에 남아 일해요.$\r$\n어디서든 Ctrl+Shift+Space 를 누르면 한 줄을 보낼 수 있어요."
LangString DONE_TEXT ${LANG_ENGLISH} "When you close its window, plop keeps working from the notification area.$\r$\nPress Ctrl+Shift+Space anywhere to send it a line."
LangString OPEN ${LANG_KOREAN} "plop 켜기"
LangString OPEN ${LANG_ENGLISH} "Open plop"
LangString BOOT ${LANG_KOREAN} "PC 를 켤 때 함께 켜기"
LangString BOOT ${LANG_ENGLISH} "Start with Windows"
LangString OLD_WINDOWS ${LANG_KOREAN} "plop 은 Windows 11 이상에서 켜져요."
LangString OLD_WINDOWS ${LANG_ENGLISH} "plop needs Windows 11 or later."
LangString BUSY ${LANG_KOREAN} "plop 이 아직 켜져 있어 바꾸지 못했어요.$\r$\n작업 표시줄의 plop 을 끝낸 뒤 다시 시도하세요."
LangString BUSY ${LANG_ENGLISH} "plop is still running and could not be replaced.$\r$\nQuit it from the notification area, then retry."
LangString GET_WEBVIEW ${LANG_KOREAN} "화면을 띄우는 부품(Microsoft Edge WebView2)을 받는 중"
LangString GET_WEBVIEW ${LANG_ENGLISH} "Getting the part that draws the window (Microsoft Edge WebView2)"
LangString NO_WEBVIEW ${LANG_KOREAN} "화면을 띄우는 부품(Microsoft Edge WebView2)을 받지 못했어요.$\r$\nplop 은 깔렸고, 그 부품이 생길 때까지는 브라우저로 열려요."
LangString NO_WEBVIEW ${LANG_ENGLISH} "Microsoft Edge WebView2 could not be installed.$\r$\nplop is installed and opens in your browser until it is there."
LangString REPLACE ${LANG_KOREAN} "이 PC 에는 Mac 의 plop 을 보여 주던 예전 plop 이 있어요. 새 plop 으로 바꿀까요?$\r$\n$\r$\n새 plop 은 Mac 없이 이 PC 에서 혼자 일해요. Mac 에 맡긴 일은 보이지 않아요."
LangString REPLACE ${LANG_ENGLISH} "This PC has the older plop, the one that shows the plop on your Mac. Replace it with the new one?$\r$\n$\r$\nThe new plop works on this PC by itself. It does not show the work on your Mac."
LangString PURGE ${LANG_KOREAN} "맡긴 일, 메모, 설정도 지울까요?$\r$\n아니요를 누르면 남겨 두고, 다시 깔았을 때 이어서 써요."
LangString PURGE ${LANG_ENGLISH} "Also remove your tasks, notes and settings?$\r$\nChoose No to keep them for the next time you install plop."

Var Again   ; 이미 깔려 있던 것을 새로 까는가
Var Older   ; 그 자리에 있는 것이 예전 앱(0.x)인가. Mac 의 plop 을 보여 주기만 하던 창이고, --quit 을 모른다

Function .onInit
  ; 설치 파일은 32비트라 그대로 두면 레지스트리의 32비트 칸을 본다
  SetRegView 64
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/LANG=" $1
  ${IfNot} ${Errors}
    StrCpy $LANGUAGE $1
  ${EndIf}
  ReadRegStr $Again HKCU "${UNINST}" "InstallLocation"
  ReadRegStr $1 HKLM "Software\Microsoft\Windows NT\CurrentVersion" "CurrentBuildNumber"
  ${If} $1 < 22000
    MessageBox MB_OK|MB_ICONSTOP "$(OLD_WINDOWS)" /SD IDOK
    SetErrorLevel 2
    Quit
  ${EndIf}
  ${If} ${FileExists} "$INSTDIR\plop.exe"
    ${GetFileVersion} "$INSTDIR\plop.exe" $0
    StrCpy $0 $0 2
    ${If} $0 == "0."
      StrCpy $Older "yes"
      StrCpy $Again ""
      MessageBox MB_YESNO|MB_ICONQUESTION "$(REPLACE)" /SD IDYES IDYES replace
      SetErrorLevel 1
      Quit
      replace:
    ${EndIf}
  ${EndIf}
FunctionEnd

Function un.onInit
  SetRegView 64
FunctionEnd

Function BootOn
  DeleteRegValue HKCU "${APPROVED}" "plop"
  WriteRegStr HKCU "${RUN}" "plop" '"$INSTDIR\plop.exe" --tray'
FunctionEnd

; 새로 까는 사람이 함께 켜기를 꺼 두었으면(작업 관리자에서 끈 것도) 그대로 둔다
Function KeepBoot
  ReadRegStr $0 HKCU "${RUN}" "plop"
  ${If} $0 != ""
    Call BootBlocked
    Pop $1
  ${EndIf}
  ${If} $Again != ""
    ${If} $0 == ""
    ${OrIf} $1 == "yes"
      SendMessage $mui.FinishPage.ShowReadme ${BM_SETCHECK} ${BST_UNCHECKED} 0
    ${EndIf}
  ${EndIf}
FunctionEnd

; 작업 관리자에서 끈 것은 여기에 적힌다. 첫 바이트가 홀수면 꺼 둔 것(app/src/app/boot.rs 와 같게)
Function BootBlocked
  System::Call 'advapi32::RegGetValueW(p 0x80000001, w "${APPROVED}", w "plop", i 8, p 0, @r1, *i 1024) i.r2'
  StrCpy $R0 "no"
  ${If} $2 == 0
    System::Call '*$1(&i1.r2)'
    IntOp $2 $2 & 1
    ${If} $2 == 1
      StrCpy $R0 "yes"
    ${EndIf}
  ${EndIf}
  Push $R0
FunctionEnd

; 켜져 있던 것을 끄고 마치면 정말 끈다. 켜고 마친 것은 BootOn 이 한다
Function BootOff
  SendMessage $mui.FinishPage.ShowReadme ${BM_GETCHECK} 0 0 $0
  ${If} $0 != ${BST_CHECKED}
    DeleteRegValue HKCU "${RUN}" "plop"
    DeleteRegValue HKCU "${APPROVED}" "plop"
  ${EndIf}
FunctionEnd

; 켜져 있으면 끝낸 뒤 파일을 바꾼다. 끝난 뒤에도 백신이나 ARM PC 의 번역기(XtaCache)가 파일을 몇 초 잡고 있곤 해서
; 10초까지 기다려 보고, 그래도 놓지 않으면 옆으로 비켜 둔다(쓰는 중인 파일도 이름은 바뀐다)
!macro END_PLOP un
Function ${un}EndPlop
  IfFileExists "$INSTDIR\plop.exe" 0 done
  again:
  ${If} $Older == ""
    ExecWait '"$INSTDIR\plop.exe" --quit'
  ${Else}
    nsExec::Exec '"$SYSDIR\taskkill.exe" /IM plop.exe /T /F'
    Pop $0
  ${EndIf}
  ${For} $1 1 40
    ClearErrors
    FileOpen $0 "$INSTDIR\plop.exe" a
    ${IfNot} ${Errors}
      FileClose $0
      Goto done
    ${EndIf}
    Sleep 250
  ${Next}
  Delete "$INSTDIR\plop-old.exe"
  ClearErrors
  Rename "$INSTDIR\plop.exe" "$INSTDIR\plop-old.exe"
  ${If} ${Errors}
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(BUSY)" /SD IDCANCEL IDRETRY again
    SetErrorLevel 3
    Quit
  ${EndIf}
  done:
  Delete "$INSTDIR\plop-old.exe"
FunctionEnd
!macroend
!insertmacro END_PLOP ""
!insertmacro END_PLOP "un."

Function WebView
  ReadRegStr $0 HKLM "Software\WOW6432Node\${WEBVIEW}" "pv"
  ${If} $0 == ""
    ReadRegStr $0 HKCU "Software\${WEBVIEW}" "pv"
  ${EndIf}
  ${If} $0 != ""
  ${AndIf} $0 != "0.0.0.0"
    Return
  ${EndIf}
  DetailPrint "$(GET_WEBVIEW)"
  nsExec::Exec '"$SYSDIR\curl.exe" --fail --location --silent --retry 3 --output "$PLUGINSDIR\webview2.exe" "${WEBVIEW_URL}"'
  Pop $0
  ${If} $0 == 0
    ExecWait '"$PLUGINSDIR\webview2.exe" /silent /install' $0
  ${EndIf}
  ${If} $0 != 0
    MessageBox MB_OK|MB_ICONINFORMATION "$(NO_WEBVIEW)" /SD IDOK
  ${EndIf}
FunctionEnd

Section
  SetShellVarContext current
  InitPluginsDir
  Call EndPlop
  SetOutPath "$INSTDIR"
  File "/oname=plop.exe" "${EXE}"
  ; 한글 문서를 그려 주는 것과 그 저작권 알림. 마침 그리는 중이면 그대로 두고 다음 판에서 바꾼다
  SetOverwrite try
  File "/oname=plop-hwp.exe" "${HWP}"
  File "/oname=plop-hwp.txt" "..\hwp\NOTICE.txt"
  SetOverwrite on
  ; 터미널에서 쓰는 plop. 지금 쓰고 있으면(plop wait) 그대로 두고 다음 판에서 바꾼다
  SetOutPath "$INSTDIR\bin"
  SetOverwrite try
  File "/oname=plop.exe" "${CLI}"
  SetOverwrite on
  SetOutPath "$INSTDIR"
  ${If} $Older != ""
    DeleteRegValue HKCU "${RUN}" "Hub" ; 예전 앱이 함께 켜지려고 적어 둔 이름
    DeleteRegValue HKCU "${APPROVED}" "Hub"
  ${EndIf}
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortcut "$SMPROGRAMS\plop.lnk" "$INSTDIR\plop.exe"

  WriteRegStr HKCU "${UNINST}" "DisplayName" "plop"
  WriteRegStr HKCU "${UNINST}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINST}" "DisplayIcon" "$INSTDIR\plop.exe"
  WriteRegStr HKCU "${UNINST}" "Publisher" "plop"
  WriteRegStr HKCU "${UNINST}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINST}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINST}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINST}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${UNINST}" "EstimatedSize" $0

  Call WebView
  ; 화면 부품은 처음 한 번 자리를 차리느라 몇 초가 걸린다. '마침'을 누르기 앞에 미리 해 둔다
  Exec '"$INSTDIR\plop.exe" --warm'
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/BOOT" $1
  ${IfNot} ${Errors}
    Call BootOn
  ${EndIf}
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  Call un.EndPlop
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/PURGE" $1
  ${If} ${Errors}
    MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "$(PURGE)" /SD IDNO IDNO keep
  ${EndIf}
  ExecWait '"$INSTDIR\plop.exe" --forget'
  RMDir /r "$LOCALAPPDATA\plop\data"
  keep:

  ; 터미널의 AI 에 걸어 둔 것을 푼다. 남으면 그 AI 가 없는 plop 을 거듭 부른다
  ExecWait '"$INSTDIR\plop.exe" hook off'
  Delete "$SMPROGRAMS\plop.lnk"
  nsExec::Exec '"$INSTDIR\bin\plop.exe" --unlink'
  Pop $0
  Delete "$INSTDIR\bin\plop.exe"
  RMDir "$INSTDIR\bin"
  Delete "$INSTDIR\plop-hwp.exe"
  Delete "$INSTDIR\plop-hwp.txt"
  Delete "$INSTDIR\plop.exe"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegValue HKCU "${RUN}" "plop"
  DeleteRegValue HKCU "${APPROVED}" "plop"
  DeleteRegKey HKCU "${UNINST}"
  ; plop 이 켜질 때 알림을 위해 적는 것(app/src/app/toast.rs)
  DeleteRegKey HKCU "Software\Classes\AppUserModelId\plop.app"
  DeleteRegKey HKCU "Software\Classes\CLSID\{5D0F6C3A-7E0B-4A58-9B63-2F1C8A47E911}"
  ; 화면이 받아 둔 것은 자료가 아니라 늘 지운다
  RMDir /r "$LOCALAPPDATA\plop\webview"
  Delete "$LOCALAPPDATA\plop\plop.png"
  RMDir "$LOCALAPPDATA\plop"
SectionEnd
