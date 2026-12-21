; FlowZip's own look for its setup: the pages, in the app's colours and fonts, in place of the
; standard wizard. installer.nsi, Tauri's own template with its pages swapped for these, includes
; it. What the setup does is Tauri's: these pages only ask, and then call what Tauri's would have.
; /S shows no page at all, and /P (how the app updates itself) only the one with the progress bar.

!include nsDialogs.nsh
!include WinMessages.nsh

!define FLOW_ASSETS "${TAURIDIR}\windows\installer"

; ui/style.css
!define FLOW_GROUND 0f0f11
!define FLOW_PANEL 17171a
!define FLOW_RAISED 202024
!define FLOW_LINE 3b3b42
!define FLOW_LINESOFT 2a2a2f
!define FLOW_TEXT f1f1f3
!define FLOW_TEXT2 b4b4bc
!define FLOW_TEXT3 8f8f99
!define FLOW_ON 121215
!define FLOW_GREEN 8ccaa5
!define FLOW_ROSE cc9090
; The same, the way Windows wants a colour in a number: 0x00bbggrr
!define FLOW_GROUND_BGR 0x00110f0f
!define FLOW_LINE_BGR 0x00423b3b
!define FLOW_GREEN_BGR 0x00a5ca8c
!define FLOW_RAISED_BGR 0x00242020

; The window, and the strip along its bottom that holds the buttons, at 100 %
!define FLOW_W 560
!define FLOW_H 372
!define FLOW_FOOT 60
!define /math FLOW_FOOT_Y ${FLOW_H} - ${FLOW_FOOT}
!define /math FLOW_BUTTON_Y ${FLOW_H} - 46

!define FLOW_CHILD 0x54000000 ; WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS
!define FLOW_LABEL 0x54000100 ; and SS_NOTIFY

; The pixels of the screen per inch, 96 at 100 %
Var FlowDpi
Var FlowFontHead
Var FlowFontTitle
Var FlowFontText
Var FlowFontStrong
Var FlowFontSmall
; The page being made, the last thing put on it and where
Var FlowPage
Var FlowLast
Var FlowX
Var FlowY
Var FlowW
Var FlowH
Var FlowLogo
Var FlowLogoImage

; What is installed already: "" for nothing, nsis, or wix (FlowZip from the .msi)
Var FlowFound
Var FlowDirBox
Var FlowDirEditable
Var FlowLaunch
Var FlowDesktop
Var FlowLaunchState
Var FlowDesktopState
; Read by Section Uninstall: Tauri's confirmation page, which this one replaces, sets it
Var DeleteAppDataCheckbox
Var DeleteAppDataCheckboxState

!define MUI_CUSTOMFUNCTION_GUIINIT FlowWindow
!define MUI_CUSTOMFUNCTION_UNGUIINIT un.FlowWindow
!define MUI_INSTFILESPAGE_PROGRESSBAR smooth

; A length at 100 %, in pixels of this screen
!macro FlowScale out px
  IntOp ${out} ${px} * $FlowDpi
  IntOp ${out} ${out} / 96
!macroend

; Where the next control goes, given at 100 %
!macro FlowRect x y w h
  !insertmacro FlowScale $FlowX ${x}
  !insertmacro FlowScale $FlowY ${y}
  !insertmacro FlowScale $FlowW ${w}
  !insertmacro FlowScale $FlowH ${h}
!macroend

; That place made larger by n pixels of the screen on each side, or smaller for less than 0
!macro FlowGrow n
  IntOp $FlowX $FlowX - ${n}
  IntOp $FlowY $FlowY - ${n}
  IntOp $FlowW $FlowW + ${n}
  IntOp $FlowW $FlowW + ${n}
  IntOp $FlowH $FlowH + ${n}
  IntOp $FlowH $FlowH + ${n}
!macroend

!macro FlowMake class style text
  nsDialogs::CreateControl ${class} ${style} 0 $FlowX $FlowY $FlowW $FlowH `${text}`
  Pop $FlowLast
!macroend

; Text. Make what lies on top first: a control made later is drawn under one made before it.
!macro FlowText x y w h text font fg bg
  !insertmacro FlowRect ${x} ${y} ${w} ${h}
  !insertmacro FlowMake STATIC ${FLOW_LABEL} `${text}`
  SetCtlColors $FlowLast ${fg} ${bg}
  SendMessage $FlowLast ${WM_SETFONT} ${font} 1
!macroend

!macro FlowBox x y w h colour
  !insertmacro FlowRect ${x} ${y} ${w} ${h}
  !insertmacro FlowMake STATIC ${FLOW_CHILD} ""
  SetCtlColors $FlowLast ${FLOW_TEXT} ${colour}
!macroend

; A button as the app draws one: flat, square, with a line round it, and green for the thing
; to do. 0x201 centres its words.
!macro FlowButton x y w h text fg bg edge onclick
  !insertmacro FlowRect ${x} ${y} ${w} ${h}
  !insertmacro FlowMake STATIC 0x54000301 `${text}`
  SetCtlColors $FlowLast ${fg} ${bg}
  SendMessage $FlowLast ${WM_SETFONT} $FlowFontStrong 1
  ${NSD_OnClick} $FlowLast ${onclick}
  !insertmacro FlowGrow 1
  !insertmacro FlowMake STATIC ${FLOW_CHILD} ""
  SetCtlColors $FlowLast ${FLOW_TEXT} ${edge}
!macroend

!macro FlowPrimary x y w h text onclick
  !insertmacro FlowButton ${x} ${y} ${w} ${h} `${text}` ${FLOW_ON} ${FLOW_GREEN} ${FLOW_GREEN} ${onclick}
!macroend

!macro FlowSecondary x y w h text onclick
  !insertmacro FlowButton ${x} ${y} ${w} ${h} `${text}` ${FLOW_TEXT} ${FLOW_PANEL} ${FLOW_LINE} ${onclick}
!macroend

; A box to tick, and its words, which tick it too.
!macro FlowCheck x y w text out ontext
  !define /redef /math FLOW_CY ${y} + 2
  !insertmacro FlowRect ${x} ${FLOW_CY} 16 16
  !insertmacro FlowMake BUTTON 0x54010003 ""
  StrCpy ${out} $FlowLast
  SetCtlColors $FlowLast ${FLOW_TEXT} ${FLOW_GROUND}
  System::Call 'uxtheme::SetWindowTheme(p $FlowLast, w "DarkMode_Explorer", p 0)'
  !define /redef /math FLOW_CX ${x} + 24
  !define /redef /math FLOW_CW ${w} - 24
  !insertmacro FlowText ${FLOW_CX} ${y} ${FLOW_CW} 20 `${text}` $FlowFontText ${FLOW_TEXT} ${FLOW_GROUND}
  ${NSD_OnClick} $FlowLast ${ontext}
!macroend

!macro FlowToggle hwnd
  ${NSD_GetState} ${hwnd} $0
  ${If} $0 == ${BST_CHECKED}
    ${NSD_Uncheck} ${hwnd}
  ${Else}
    ${NSD_Check} ${hwnd}
  ${EndIf}
!macroend

!macro FlowFunctions UN
  ; Once, as the window comes up: dark, the size of FlowZip's pages, and with its fonts.
  Function ${UN}FlowWindow
    System::Call "user32::GetDpiForWindow(p $HWNDPARENT) i .r0"
    ${If} $0 < 96
      StrCpy $0 96
    ${EndIf}
    StrCpy $FlowDpi $0

    ; Windows 10 and 11 draw the title bar dark; 11 also in the app's own colours.
    System::Call "dwmapi::DwmSetWindowAttribute(p $HWNDPARENT, i 20, *i 1, i 4)"
    System::Call "dwmapi::DwmSetWindowAttribute(p $HWNDPARENT, i 35, *i ${FLOW_GROUND_BGR}, i 4)"
    System::Call "dwmapi::DwmSetWindowAttribute(p $HWNDPARENT, i 34, *i ${FLOW_LINE_BGR}, i 4)"
    SetCtlColors $HWNDPARENT ${FLOW_TEXT} ${FLOW_GROUND}

    InitPluginsDir
    File "/oname=$PLUGINSDIR\flow-head.ttf" "${FLOW_ASSETS}\head.ttf"
    File "/oname=$PLUGINSDIR\flow-text.ttf" "${FLOW_ASSETS}\text.ttf"
    File "/oname=$PLUGINSDIR\flow-text-strong.ttf" "${FLOW_ASSETS}\text-strong.ttf"
    File "/oname=$PLUGINSDIR\logo-4.bmp" "${FLOW_ASSETS}\logo-4.bmp"
    File "/oname=$PLUGINSDIR\logo-5.bmp" "${FLOW_ASSETS}\logo-5.bmp"
    File "/oname=$PLUGINSDIR\logo-6.bmp" "${FLOW_ASSETS}\logo-6.bmp"
    File "/oname=$PLUGINSDIR\logo-7.bmp" "${FLOW_ASSETS}\logo-7.bmp"
    File "/oname=$PLUGINSDIR\logo-8.bmp" "${FLOW_ASSETS}\logo-8.bmp"
    ; Only this setup sees them (FR_PRIVATE): nothing gets installed on the machine.
    System::Call "gdi32::AddFontResourceExW(w '$PLUGINSDIR\flow-head.ttf', i 0x10, p 0)"
    System::Call "gdi32::AddFontResourceExW(w '$PLUGINSDIR\flow-text.ttf', i 0x10, p 0)"
    System::Call "gdi32::AddFontResourceExW(w '$PLUGINSDIR\flow-text-strong.ttf', i 0x10, p 0)"
    CreateFont $FlowFontHead "FlowZip Head" 22 400
    CreateFont $FlowFontTitle "FlowZip Head" 15 400
    CreateFont $FlowFontText "FlowZip Text" 10 400
    CreateFont $FlowFontStrong "FlowZip Text Strong" 10 400
    CreateFont $FlowFontSmall "FlowZip Text Strong" 8 400

    ; The window's inside FLOW_W by FLOW_H, wherever it is centred now
    System::Call "*(i, i, i, i) p .r1"
    System::Call "*(i, i, i, i) p .r2"
    System::Call "user32::GetWindowRect(p $HWNDPARENT, p r1)"
    System::Call "user32::GetClientRect(p $HWNDPARENT, p r2)"
    System::Call "*$1(i .r3, i .r4, i .r5, i .r6)"
    System::Call "*$2(i, i, i .r7, i .r8)"
    IntOp $5 $5 - $3 ; window's width and height
    IntOp $6 $6 - $4
    IntOp $5 $5 - $7 ; less the inside's: the frame
    IntOp $6 $6 - $8
    !insertmacro FlowScale $7 ${FLOW_W}
    !insertmacro FlowScale $8 ${FLOW_H}
    IntOp $5 $5 + $7
    IntOp $6 $6 + $8
    System::Call "user32::GetSystemMetrics(i 0) i .r9"
    IntOp $9 $9 - $5
    IntOp $3 $9 / 2
    System::Call "user32::GetSystemMetrics(i 1) i .r9"
    IntOp $9 $9 - $6
    IntOp $4 $9 / 2
    System::Call "user32::SetWindowPos(p $HWNDPARENT, p 0, i r3, i r4, i r5, i r6, i 0x14)"
    System::Free $1
    System::Free $2
    ; The stock buttons: dark, and where the pages have theirs. Only the progress page shows
    ; one, Cancel, and Back comes back if something stops the setup.
    !insertmacro FlowNative 1 420
    !insertmacro FlowNative 2 420
    !insertmacro FlowNative 3 300
    ; Every page fills it: they are put where this one is.
    GetDlgItem $0 $HWNDPARENT 1018
    System::Call "user32::SetWindowPos(p r0, p 0, i 0, i 0, i r7, i r8, i 0x14)"
  FunctionEnd

  ; The standard wizard's buttons, header, lines and branding, hidden again on each page:
  ; the pages have their own. Enter and Esc still go to the hidden Next and Cancel.
  Function ${UN}FlowChrome
    !insertmacro FlowHide 1
    !insertmacro FlowHide 2
    !insertmacro FlowHide 3
    !insertmacro FlowHide 1028
    !insertmacro FlowHide 1256
    !insertmacro FlowHide 1034
    !insertmacro FlowHide 1035
    !insertmacro FlowHide 1036
    !insertmacro FlowHide 1037
    !insertmacro FlowHide 1038
    !insertmacro FlowHide 1039
    !insertmacro FlowHide 1045
    !insertmacro FlowHide 1046
  FunctionEnd

  ; A page of FlowZip's: the ground, the logo, a heading and the strip for the buttons.
  Function ${UN}FlowPage
    Pop $1 ; heading
    Pop $2 ; under it
    Call ${UN}FlowChrome
    nsDialogs::Create 1018
    Pop $FlowPage
    SetCtlColors $FlowPage ${FLOW_TEXT} ${FLOW_GROUND}

    ; The logo, drawn square by square in icons/icon.svg: a size of it for each scale
    IntOp $0 $FlowDpi * 4
    IntOp $0 $0 + 48
    IntOp $0 $0 / 96
    ${If} $0 < 4
      StrCpy $0 4
    ${ElseIf} $0 > 8
      StrCpy $0 8
    ${EndIf}
    IntOp $3 $0 * 16
    !insertmacro FlowScale $4 28
    nsDialogs::CreateControl STATIC 0x5400000E 0 $4 $4 $3 $3 ""
    Pop $FlowLogo
    ${NSD_SetImage} $FlowLogo "$PLUGINSDIR\logo-$0.bmp" $FlowLogoImage

    !insertmacro FlowText 112 36 400 44 $1 $FlowFontHead ${FLOW_TEXT} ${FLOW_GROUND}
    !insertmacro FlowText 113 80 400 20 $2 $FlowFontText ${FLOW_TEXT3} ${FLOW_GROUND}
  FunctionEnd

  ; Its buttons go on top of the strip, so they are made first and the strip last.
  Function ${UN}FlowFoot
    !insertmacro FlowBox 0 ${FLOW_FOOT_Y} ${FLOW_W} ${FLOW_FOOT} ${FLOW_PANEL}
    IntOp $FlowY $FlowY - 1
    StrCpy $FlowH 1
    !insertmacro FlowMake STATIC ${FLOW_CHILD} ""
    SetCtlColors $FlowLast ${FLOW_TEXT} ${FLOW_LINE}
  FunctionEnd

  Function ${UN}FlowNext
    SendMessage $HWNDPARENT 0x408 1 0
  FunctionEnd

  Function ${UN}FlowCancel
    SendMessage $HWNDPARENT ${WM_COMMAND} 2 0
  FunctionEnd

  Function ${UN}FlowFreeLogo
    ${NSD_FreeImage} $FlowLogoImage
  FunctionEnd

  ; The page with the progress bar: the stock one, its list hidden and the rest restyled.
  Function ${UN}FlowProgress
    Pop $1 ; heading
    Call ${UN}FlowChrome
    ; Cancel stays: greyed out while it works, and the way out if something stops it
    GetDlgItem $0 $HWNDPARENT 2
    ShowWindow $0 ${SW_SHOW}
    FindWindow $FlowPage "#32770" "" $HWNDPARENT
    SetCtlColors $FlowPage ${FLOW_TEXT} ${FLOW_GROUND}
    GetDlgItem $0 $FlowPage 1016
    ShowWindow $0 ${SW_HIDE}
    GetDlgItem $0 $FlowPage 1027
    ShowWindow $0 ${SW_HIDE}

    ; Logo and heading, as on the other pages
    IntOp $0 $FlowDpi * 4
    IntOp $0 $0 + 48
    IntOp $0 $0 / 96
    ${If} $0 < 4
      StrCpy $0 4
    ${ElseIf} $0 > 8
      StrCpy $0 8
    ${EndIf}
    IntOp $3 $0 * 16
    !insertmacro FlowScale $4 28
    System::Call 'user32::CreateWindowExW(i 0, w "STATIC", w "", i 0x5000000E, i r4, i r4, i r3, i r3, p $FlowPage, p 0, p 0, p 0) p .r5'
    System::Call 'user32::LoadImageW(p 0, w "$PLUGINSDIR\logo-$0.bmp", i 0, i 0, i 0, i 0x10) p .r6'
    SendMessage $5 0x172 0 $6 ; STM_SETIMAGE
    !insertmacro FlowScale $2 112
    !insertmacro FlowScale $3 36
    !insertmacro FlowScale $4 400
    !insertmacro FlowScale $5 44
    System::Call 'user32::CreateWindowExW(i 0, w "STATIC", w "$1", i 0x50000000, i r2, i r3, i r4, i r5, p $FlowPage, p 0, p 0, p 0) p .r6'
    SetCtlColors $6 ${FLOW_TEXT} ${FLOW_GROUND}
    SendMessage $6 ${WM_SETFONT} $FlowFontHead 1

    ; What it is doing, and how far it is
    GetDlgItem $0 $FlowPage 1006
    SetCtlColors $0 ${FLOW_TEXT3} ${FLOW_GROUND}
    SendMessage $0 ${WM_SETFONT} $FlowFontText 1
    !insertmacro FlowScale $2 28
    !insertmacro FlowScale $3 150
    !insertmacro FlowScale $4 504
    !insertmacro FlowScale $5 20
    System::Call "user32::SetWindowPos(p r0, p 0, i r2, i r3, i r4, i r5, i 0x14)"

    GetDlgItem $0 $FlowPage 1004
    ; Without the theme, so it takes FlowZip's colours; flat, without its sunken edge
    System::Call 'uxtheme::SetWindowTheme(p r0, w " ", w " ")'
    System::Call "user32::SetWindowLongW(p r0, i -20, i 0)"
    System::Call "user32::GetWindowLongW(p r0, i -16) i .r1"
    IntOp $1 $1 & 0xFF7FFFFF
    System::Call "user32::SetWindowLongW(p r0, i -16, i r1)"
    SendMessage $0 0x409 0 ${FLOW_GREEN_BGR}  ; PBM_SETBARCOLOR
    SendMessage $0 0x2001 0 ${FLOW_RAISED_BGR} ; PBM_SETBKCOLOR
    !insertmacro FlowScale $3 176
    !insertmacro FlowScale $5 6
    System::Call "user32::SetWindowPos(p r0, p 0, i r2, i r3, i r4, i r5, i 0x34)"
  FunctionEnd
!macroend

!macro FlowNative id x
  GetDlgItem $0 $HWNDPARENT ${id}
  System::Call 'uxtheme::SetWindowTheme(p r0, w "DarkMode_Explorer", p 0)'
  !insertmacro FlowScale $1 ${x}
  !insertmacro FlowScale $2 ${FLOW_BUTTON_Y}
  !insertmacro FlowScale $3 112
  !insertmacro FlowScale $4 32
  System::Call "user32::SetWindowPos(p r0, p 0, i r1, i r2, i r3, i r4, i 0x14)"
!macroend

!macro FlowHide id
  GetDlgItem $0 $HWNDPARENT ${id}
  ShowWindow $0 ${SW_HIDE}
!macroend

!insertmacro FlowFunctions ""
!insertmacro FlowFunctions "un."

; --- The setup ---


; What is there already, the way Tauri's page that asks whether to reinstall looks for it
Function FlowFindInstalled
  StrCpy $FlowFound ""
  StrCpy $WixUninstallKey ""
  StrCpy $ExistingVersion ""
  Call FindWixInstall
  ${If} $WixSearchResult != ""
    StrCpy $FlowFound wix
    StrCpy $WixUninstallKey $WixSearchResult
    ReadRegStr $ExistingVersion HKLM "$WixUninstallKey" "DisplayVersion"
  ${Else}
    ReadRegStr $0 SHCTX "${UNINSTKEY}" ""
    ReadRegStr $1 SHCTX "${UNINSTKEY}" "UninstallString"
    ${If} "$0$1" != ""
      StrCpy $FlowFound nsis
      ReadRegStr $ExistingVersion SHCTX "${UNINSTKEY}" "DisplayVersion"
    ${EndIf}
  ${EndIf}
  ${If} $FlowFound != ""
    nsis_tauri_utils::SemverCompare "${VERSION}" $ExistingVersion
    Pop $VersionCompareResult
  ${EndIf}
FunctionEnd

Function FlowWelcome
  Call FlowFindInstalled
  ${If} $PassiveMode = 1
    ; As Tauri's page does when it is skipped
    ${If} $FlowFound != ""
      Call PageLeaveReinstall
    ${EndIf}
    Abort
  ${EndIf}

  Push "Version ${VERSION}"
  Push "${PRODUCTNAME}"
  Call FlowPage

  StrCpy $FlowDirEditable 1
  StrCpy $3 "Install"
  ${If} $FlowFound == wix
    StrCpy $2 "FlowZip $ExistingVersion is installed from its .msi. Setup removes that one first, then installs ${VERSION} in its place. Your settings and history stay."
  ${ElseIf} $FlowFound == nsis
    StrCpy $FlowDirEditable 0
    ${If} $VersionCompareResult = 1
      StrCpy $2 "FlowZip $ExistingVersion is installed. Setup updates it to ${VERSION}, and your settings, queues and history stay as they are."
      StrCpy $3 "Update"
    ${ElseIf} $VersionCompareResult = 0
      StrCpy $2 "This version of FlowZip is installed already. Setup installs it again over itself, and your settings stay as they are."
      StrCpy $3 "Reinstall"
    ${Else}
      StrCpy $2 "A newer FlowZip, $ExistingVersion, is installed. Setup puts ${VERSION} in its place, and your settings stay as they are."
    ${EndIf}
  ${Else}
    StrCpy $2 "Downloads files, and extracts ZIPs while they download: the archive itself is never saved, so only what is in it needs room on your disk."
  ${EndIf}
  !insertmacro FlowText 28 124 504 60 $2 $FlowFontText ${FLOW_TEXT2} ${FLOW_GROUND}

  ${If} $FlowDirEditable = 1
    !insertmacro FlowText 28 196 300 16 "INSTALL TO" $FlowFontSmall ${FLOW_TEXT3} ${FLOW_GROUND}
    ; The path in a box of the app's: the box is made after it, to lie under it
    !insertmacro FlowRect 38 224 382 18
    !insertmacro FlowMake EDIT 0x54010080 $INSTDIR
    StrCpy $FlowDirBox $FlowLast
    SetCtlColors $FlowLast ${FLOW_TEXT} ${FLOW_PANEL}
    SendMessage $FlowLast ${WM_SETFONT} $FlowFontText 1
    !insertmacro FlowBox 28 216 400 32 ${FLOW_PANEL}
    !insertmacro FlowGrow 1
    !insertmacro FlowMake STATIC ${FLOW_CHILD} ""
    SetCtlColors $FlowLast ${FLOW_TEXT} ${FLOW_LINE}
    !insertmacro FlowSecondary 440 216 92 32 "Change" FlowChangeDir
  ${Else}
    StrCpy $FlowDirBox ""
    !insertmacro FlowText 28 196 300 16 "INSTALLED IN" $FlowFontSmall ${FLOW_TEXT3} ${FLOW_GROUND}
    !insertmacro FlowText 28 218 504 20 $INSTDIR $FlowFontText ${FLOW_TEXT} ${FLOW_GROUND}
    System::Call "user32::GetWindowLongW(p $FlowLast, i -16) i .r0"
    IntOp $0 $0 | 0x8000 ; SS_PATHELLIPSIS
    System::Call "user32::SetWindowLongW(p $FlowLast, i -16, i r0)"
  ${EndIf}
  !insertmacro FlowText 28 256 504 20 "For you alone: no administrator needed." $FlowFontText ${FLOW_TEXT3} ${FLOW_GROUND}

  !insertmacro FlowPrimary 420 ${FLOW_BUTTON_Y} 112 32 $3 FlowNext
  !insertmacro FlowSecondary 300 ${FLOW_BUTTON_Y} 108 32 "Cancel" FlowCancel
  Call FlowFoot
  nsDialogs::Show
  Call FlowFreeLogo
FunctionEnd

Function FlowChangeDir
  ${NSD_GetText} $FlowDirBox $0
  nsDialogs::SelectFolderDialog "Install FlowZip in" $0
  Pop $0
  ${If} $0 == error
  ${OrIf} $0 == ""
    Return
  ${EndIf}
  ; In a folder of its own, as the stock page does it
  StrLen $1 "${PRODUCTNAME}"
  IntOp $1 0 - $1
  StrCpy $2 $0 "" $1
  ${If} $2 != "${PRODUCTNAME}"
    StrCpy $2 $0 "" -1
    ${If} $2 == "\"
      StrCpy $0 $0 -1
    ${EndIf}
    StrCpy $0 "$0\${PRODUCTNAME}"
  ${EndIf}
  ${NSD_SetText} $FlowDirBox $0
FunctionEnd

Function FlowWelcomeLeave
  ${If} $FlowDirBox != ""
    ${NSD_GetText} $FlowDirBox $INSTDIR
  ${EndIf}
  ${If} $INSTDIR == ""
    MessageBox MB_ICONEXCLAMATION "Choose a folder to install FlowZip in."
    Abort
  ${EndIf}
  ${If} $FlowFound == ""
    Return
  ${EndIf}
  ; Tauri's page, which this one replaces, decides with the first of its two choices; the
  ; choice made here is to install over it, unless the installed one is newer and that is off.
  ${NSD_CreateCheckbox} 0 0 0 0 ""
  Pop $ReinstallFirstOption
  ShowWindow $ReinstallFirstOption ${SW_HIDE}
  ${If} $VersionCompareResult = 0
    ${NSD_Check} $ReinstallFirstOption
  ${EndIf}
  !if "${ALLOWDOWNGRADES}" == "false"
    ${If} $VersionCompareResult = -1
      ${NSD_Check} $ReinstallFirstOption
    ${EndIf}
  !endif
  Call PageLeaveReinstall
FunctionEnd

Function FlowInstalling
  Push "Installing FlowZip"
  Call FlowProgress
FunctionEnd

Function FlowFinish
  ${IfThen} $PassiveMode = 1 ${|} Abort ${|}
  Push "Version ${VERSION}"
  Push "FlowZip is ready"
  Call FlowPage
  !insertmacro FlowText 28 124 504 60 "Find it in the Start menu. Paste a link in it, or open a ZIP with it from the right-click menu, and it unpacks the files as they come in." $FlowFontText ${FLOW_TEXT2} ${FLOW_GROUND}
  !insertmacro FlowCheck 28 196 400 "Start FlowZip now" $FlowLaunch FlowToggleLaunch
  ${NSD_Check} $FlowLaunch
  !insertmacro FlowCheck 28 226 400 "Put it on the desktop too" $FlowDesktop FlowToggleDesktop
  ${If} $FlowFound == ""
    ${NSD_Check} $FlowDesktop
  ${EndIf}
  !insertmacro FlowPrimary 420 ${FLOW_BUTTON_Y} 112 32 "Finish" FlowNext
  Call FlowFoot
  nsDialogs::Show
  Call FlowFreeLogo
FunctionEnd

Function FlowToggleLaunch
  !insertmacro FlowToggle $FlowLaunch
FunctionEnd

Function FlowToggleDesktop
  !insertmacro FlowToggle $FlowDesktop
FunctionEnd

Function FlowFinishLeave
  ${NSD_GetState} $FlowLaunch $FlowLaunchState
  ${NSD_GetState} $FlowDesktop $FlowDesktopState
  ${If} $FlowDesktopState == ${BST_CHECKED}
    Call CreateOrUpdateDesktopShortcut
  ${EndIf}
  ${If} $FlowLaunchState == ${BST_CHECKED}
    Call RunMainBinary
  ${EndIf}
FunctionEnd

; --- The uninstaller ---

Function un.FlowConfirm
  ${IfThen} $PassiveMode = 1 ${|} Abort ${|}
  Push "Version ${VERSION}"
  Push "Uninstall FlowZip"
  Call un.FlowPage
  !insertmacro FlowText 28 124 504 60 "Removes FlowZip, its shortcuts, and what it added to the right-click menu. The files you downloaded stay where they are." $FlowFontText ${FLOW_TEXT2} ${FLOW_GROUND}
  !insertmacro FlowText 28 196 300 16 "INSTALLED IN" $FlowFontSmall ${FLOW_TEXT3} ${FLOW_GROUND}
  !insertmacro FlowText 28 218 504 20 $INSTDIR $FlowFontText ${FLOW_TEXT} ${FLOW_GROUND}
  System::Call "user32::GetWindowLongW(p $FlowLast, i -16) i .r0"
  IntOp $0 $0 | 0x8000 ; SS_PATHELLIPSIS
  System::Call "user32::SetWindowLongW(p $FlowLast, i -16, i r0)"
  !insertmacro FlowCheck 28 256 480 "Delete my settings, queues and download history too" $DeleteAppDataCheckbox un.FlowToggleAppData
  ${If} $DeleteAppDataCheckboxState = 1 ; ticked by /DELETEAPPDATA
    ${NSD_Check} $DeleteAppDataCheckbox
  ${EndIf}
  !insertmacro FlowButton 420 ${FLOW_BUTTON_Y} 112 32 "Uninstall" ${FLOW_ON} ${FLOW_ROSE} ${FLOW_ROSE} un.FlowNext
  !insertmacro FlowSecondary 300 ${FLOW_BUTTON_Y} 108 32 "Cancel" un.FlowCancel
  Call un.FlowFoot
  nsDialogs::Show
  Call un.FlowFreeLogo
FunctionEnd

Function un.FlowToggleAppData
  !insertmacro FlowToggle $DeleteAppDataCheckbox
FunctionEnd

Function un.FlowConfirmLeave
  ${NSD_GetState} $DeleteAppDataCheckbox $0
  ${If} $0 == ${BST_CHECKED}
    StrCpy $DeleteAppDataCheckboxState 1
  ${Else}
    StrCpy $DeleteAppDataCheckboxState 0
  ${EndIf}
FunctionEnd

Function un.FlowRemoving
  Push "Uninstalling FlowZip"
  Call un.FlowProgress
FunctionEnd

Function un.FlowDone
  ${If} $PassiveMode = 1
  ${OrIf} $UpdateMode = 1
    Abort
  ${EndIf}
  Push "It is no longer on this computer."
  Push "FlowZip is uninstalled"
  Call un.FlowPage
  !insertmacro FlowPrimary 420 ${FLOW_BUTTON_Y} 112 32 "Close" un.FlowNext
  Call un.FlowFoot
  nsDialogs::Show
  Call un.FlowFreeLogo
FunctionEnd
