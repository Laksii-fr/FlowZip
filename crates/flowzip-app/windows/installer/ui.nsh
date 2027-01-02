; FlowZip's own look for its setup: the pages, in the app's colours and fonts, in place of the
; standard wizard. installer.nsi, Tauri's own template with its pages swapped for these, includes
; it. What the setup does is Tauri's: these pages only ask, and then call what Tauri's would have.
; /S shows no page at all, and /P (how the app updates itself) only the one with the progress bar.

!include nsDialogs.nsh
!include WinMessages.nsh

!define FLOW_ASSETS "${TAURIDIR}\windows\installer"

; ui/style.css, as it is in the dark
!define FLOW_GROUND 1a1b1e
!define FLOW_PANEL 222327
!define FLOW_RAISED 35363b
!define FLOW_LINE 3a3b41
!define FLOW_LINESOFT 2a2b30
!define FLOW_TEXT ececee
!define FLOW_TEXT2 c9cacf
!define FLOW_TEXT3 a6a7ad
!define FLOW_ON ffffff
!define FLOW_ACCENT 3f74d1
!define FLOW_BAD f0a097
; The same, the way Windows wants a colour in a number: 0x00bbggrr
!define FLOW_GROUND_BGR 0x001e1b1a
!define FLOW_LINE_BGR 0x00413b3a
!define FLOW_BAR_BGR 0x00f09f6f
!define FLOW_RAISED_BGR 0x003b3635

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
; The progress page's own buttons, and the lines round them
Var FlowNextButton
Var FlowNextEdge
Var FlowCancelButton
Var FlowCancelEdge
; Whether the page's own button was pressed
Var FlowPressed
; When the page came up, in milliseconds since Windows started
Var FlowShownAt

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

; Round corners, `d` across at 100 %, for a control `w` by `h` pixels of the screen
!macro FlowRound hwnd w h d
  Push $R7
  Push $R8
  Push $R9
  IntOp $R7 ${w} + 1
  IntOp $R8 ${h} + 1
  !insertmacro FlowScale $R9 ${d}
  System::Call "gdi32::CreateRoundRectRgn(i 0, i 0, i R7, i R8, i R9, i R9) p .R9"
  System::Call "user32::SetWindowRgn(p ${hwnd}, p R9, i 1)"
  Pop $R9
  Pop $R8
  Pop $R7
!macroend

; A button as the app draws one: flat, with round corners and a line round it, and blue for the
; thing to do. 0x201 centres its words.
!macro FlowButton x y w h text fg bg edge onclick
  !insertmacro FlowRect ${x} ${y} ${w} ${h}
  !insertmacro FlowMake STATIC 0x54000301 `${text}`
  SetCtlColors $FlowLast ${fg} ${bg}
  SendMessage $FlowLast ${WM_SETFONT} $FlowFontStrong 1
  ${NSD_OnClick} $FlowLast ${onclick}
  !insertmacro FlowRound $FlowLast $FlowW $FlowH 32
  !insertmacro FlowGrow 1
  !insertmacro FlowMake STATIC ${FLOW_CHILD} ""
  SetCtlColors $FlowLast ${FLOW_TEXT} ${edge}
  !insertmacro FlowRound $FlowLast $FlowW $FlowH 34
!macroend

!macro FlowPrimary x y w h text onclick
  !insertmacro FlowButton ${x} ${y} ${w} ${h} `${text}` ${FLOW_ON} ${FLOW_ACCENT} ${FLOW_ACCENT} ${onclick}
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
    File "/oname=$PLUGINSDIR\flow-text.ttf" "${FLOW_ASSETS}\text.ttf"
    File "/oname=$PLUGINSDIR\flow-text-strong.ttf" "${FLOW_ASSETS}\text-strong.ttf"
    File "/oname=$PLUGINSDIR\logo-4.bmp" "${FLOW_ASSETS}\logo-4.bmp"
    File "/oname=$PLUGINSDIR\logo-5.bmp" "${FLOW_ASSETS}\logo-5.bmp"
    File "/oname=$PLUGINSDIR\logo-6.bmp" "${FLOW_ASSETS}\logo-6.bmp"
    File "/oname=$PLUGINSDIR\logo-7.bmp" "${FLOW_ASSETS}\logo-7.bmp"
    File "/oname=$PLUGINSDIR\logo-8.bmp" "${FLOW_ASSETS}\logo-8.bmp"
    ; Only this setup sees them (FR_PRIVATE): nothing gets installed on the machine.
    System::Call "gdi32::AddFontResourceExW(w '$PLUGINSDIR\flow-text.ttf', i 0x10, p 0)"
    System::Call "gdi32::AddFontResourceExW(w '$PLUGINSDIR\flow-text-strong.ttf', i 0x10, p 0)"
    CreateFont $FlowFontHead "FlowZip Text Strong" 18 400
    CreateFont $FlowFontText "FlowZip Text" 10 400
    CreateFont $FlowFontStrong "FlowZip Text Strong" 10 400
    CreateFont $FlowFontSmall "FlowZip Text" 9 400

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
    ; The stock buttons, which can't take FlowZip's colours, out of sight: NSIS shows and hides
    ; them as it goes, but off the window it doesn't matter. Enter and Esc still go to them.
    !insertmacro FlowAway 1
    !insertmacro FlowAway 2
    !insertmacro FlowAway 3
    ; The progress page's own Next and Cancel, drawn like the app's, on the window itself and
    ; with the stock buttons' numbers: a click on one is a click on those, which NSIS only
    ; takes while they are on. Next is greyed out until it is done (FlowInstalled).
    !insertmacro FlowOwn $FlowNextButton $FlowNextEdge 1 "Next" 420 112
    !insertmacro FlowOwn $FlowCancelButton $FlowCancelEdge 2 "Cancel" 300 108
    Push 0
    Call ${UN}FlowButtonsDone
    ; Every page fills it: they are put where this one is.
    GetDlgItem $0 $HWNDPARENT 1018
    System::Call "user32::SetWindowPos(p r0, p 0, i 0, i 0, i r7, i r8, i 0x14)"
  FunctionEnd

  ; The standard wizard's header, lines and branding, hidden again on each page, and the
  ; progress page's buttons until that page shows them.
  Function ${UN}FlowChrome
    Push 0
    Call ${UN}FlowShowButtons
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

    ; The logo (icons/make.py): a size of it for each scale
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

    System::Call "kernel32::GetTickCount() i .s"
    Pop $FlowShownAt
    StrCpy $FlowPressed 0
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

  ; A click that began on the page before is not one for this page: a quick install puts
  ; Finish where Install was, under the mouse, and it would take that click too.
  Function ${UN}FlowSettled
    System::Call "kernel32::GetTickCount() i .r0"
    IntOp $0 $0 - $FlowShownAt
    ${If} $0 < 500
      Push 0
    ${Else}
      Push 1
    ${EndIf}
  FunctionEnd

  Function ${UN}FlowNext
    Call ${UN}FlowSettled
    Pop $0
    ${If} $0 = 1
      StrCpy $FlowPressed 1
      SendMessage $HWNDPARENT 0x408 1 0
    ${EndIf}
  FunctionEnd

  ; A page only goes on when its button was pressed, or Enter: something else sometimes tells
  ; the setup to go on by itself, and so went past the finish page with what was ticked.
  Function ${UN}FlowMeant
    ${If} $FlowPressed <> 1
      System::Call "user32::GetKeyState(i 0x0D) i .r0"
      IntOp $0 $0 & 0x8000
      ${IfThen} $0 = 0 ${|} Abort ${|}
    ${EndIf}
    StrCpy $FlowPressed 0
  FunctionEnd

  Function ${UN}FlowCancel
    Call ${UN}FlowSettled
    Pop $0
    ${IfThen} $0 = 1 ${|} SendMessage $HWNDPARENT ${WM_COMMAND} 2 0 ${|}
  FunctionEnd

  Function ${UN}FlowFreeLogo
    ${NSD_FreeImage} $FlowLogoImage
  FunctionEnd

  ; Shows the progress page's buttons (1) or hides them (0)
  Function ${UN}FlowShowButtons
    Pop $0
    ${If} $0 = 1
      StrCpy $0 ${SW_SHOW}
    ${Else}
      StrCpy $0 ${SW_HIDE}
    ${EndIf}
    ShowWindow $FlowNextButton $0
    ShowWindow $FlowNextEdge $0
    ShowWindow $FlowCancelButton $0
    ShowWindow $FlowCancelEdge $0
  FunctionEnd

  ; Next on and Cancel greyed out (1), as NSIS has its buttons once it is done, or the other
  ; way round (0) while it works
  Function ${UN}FlowButtonsDone
    Pop $0
    ${If} $0 = 1
      SetCtlColors $FlowNextButton ${FLOW_ON} ${FLOW_ACCENT}
      SetCtlColors $FlowNextEdge ${FLOW_TEXT} ${FLOW_ACCENT}
      SetCtlColors $FlowCancelButton ${FLOW_TEXT3} ${FLOW_GROUND}
      SetCtlColors $FlowCancelEdge ${FLOW_TEXT} ${FLOW_LINESOFT}
    ${Else}
      SetCtlColors $FlowNextButton ${FLOW_TEXT3} ${FLOW_RAISED}
      SetCtlColors $FlowNextEdge ${FLOW_TEXT} ${FLOW_RAISED}
      SetCtlColors $FlowCancelButton ${FLOW_TEXT} ${FLOW_PANEL}
      SetCtlColors $FlowCancelEdge ${FLOW_TEXT} ${FLOW_LINE}
    ${EndIf}
    System::Call "user32::InvalidateRect(p $FlowNextButton, p 0, i 1)"
    System::Call "user32::InvalidateRect(p $FlowNextEdge, p 0, i 1)"
    System::Call "user32::InvalidateRect(p $FlowCancelButton, p 0, i 1)"
    System::Call "user32::InvalidateRect(p $FlowCancelEdge, p 0, i 1)"
  FunctionEnd

  ; The page with the progress bar: the stock one, its list hidden and the rest restyled.
  Function ${UN}FlowProgress
    Pop $1 ; heading
    Call ${UN}FlowChrome
    ; Next, once it is done, goes on to the last page; Cancel is the way out if something
    ; stops it. (Moving on by itself raced a quick install: the last page could close as it
    ; came up.) Passive mode has no use for them: it closes by itself.
    ${If} $PassiveMode <> 1
      Push 1
      Call ${UN}FlowShowButtons
    ${EndIf}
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
    SendMessage $0 0x409 0 ${FLOW_BAR_BGR}  ; PBM_SETBARCOLOR
    SendMessage $0 0x2001 0 ${FLOW_RAISED_BGR} ; PBM_SETBKCOLOR
    !insertmacro FlowScale $3 176
    !insertmacro FlowScale $5 6
    System::Call "user32::SetWindowPos(p r0, p 0, i r2, i r3, i r4, i r5, i 0x34)"
  FunctionEnd
!macroend

!macro FlowAway id
  GetDlgItem $0 $HWNDPARENT ${id}
  System::Call "user32::SetWindowPos(p r0, p 0, i -3000, i -3000, i 0, i 0, i 0x15)"
!macroend

; A button of the app's on the window itself, for the progress page: the words on top, then
; the line round them (made later, so under them). Hidden until that page shows it.
!macro FlowOwn button edge id text x w
  !insertmacro FlowScale $1 ${x}
  !insertmacro FlowScale $2 ${FLOW_BUTTON_Y}
  !insertmacro FlowScale $3 ${w}
  !insertmacro FlowScale $4 32
  System::Call 'user32::CreateWindowExW(i 0, w "STATIC", w "${text}", i 0x44000301, i r1, i r2, i r3, i r4, p $HWNDPARENT, p ${id}, p 0, p 0) p .r0'
  StrCpy ${button} $0
  SendMessage $0 ${WM_SETFONT} $FlowFontStrong 1
  !insertmacro FlowRound $0 $3 $4 32
  IntOp $1 $1 - 1
  IntOp $2 $2 - 1
  IntOp $3 $3 + 2
  IntOp $4 $4 + 2
  System::Call 'user32::CreateWindowExW(i 0, w "STATIC", w "", i 0x44000000, i r1, i r2, i r3, i r4, p $HWNDPARENT, p 0, p 0, p 0) p .r0'
  StrCpy ${edge} $0
  !insertmacro FlowRound $0 $3 $4 34
!macroend

!macro FlowHide id
  GetDlgItem $0 $HWNDPARENT ${id}
  ShowWindow $0 ${SW_HIDE}
!macroend

!insertmacro FlowFunctions ""
!insertmacro FlowFunctions "un."

; --- The setup ---

; The last thing the install and uninstall sections do (installer.nsi): Next comes on
!macro FlowInstalled UN
  ${If} $FlowNextButton != ""
    Push 1
    Call ${UN}FlowButtonsDone
  ${EndIf}
!macroend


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
    StrCpy $2 "Watch videos and open ZIPs while they are still downloading. A ZIP itself is never saved, so only what is in it needs room on your disk."
  ${EndIf}
  !insertmacro FlowText 28 124 504 60 $2 $FlowFontText ${FLOW_TEXT2} ${FLOW_GROUND}

  ${If} $FlowDirEditable = 1
    !insertmacro FlowText 28 196 300 16 "Install to" $FlowFontSmall ${FLOW_TEXT3} ${FLOW_GROUND}
    ; The path in a box of the app's: the box is made after it, to lie under it
    !insertmacro FlowRect 38 224 382 18
    !insertmacro FlowMake EDIT 0x54010080 $INSTDIR
    StrCpy $FlowDirBox $FlowLast
    SetCtlColors $FlowLast ${FLOW_TEXT} ${FLOW_PANEL}
    SendMessage $FlowLast ${WM_SETFONT} $FlowFontText 1
    !insertmacro FlowBox 28 216 400 32 ${FLOW_PANEL}
    !insertmacro FlowRound $FlowLast $FlowW $FlowH 14
    !insertmacro FlowGrow 1
    !insertmacro FlowMake STATIC ${FLOW_CHILD} ""
    SetCtlColors $FlowLast ${FLOW_TEXT} ${FLOW_LINE}
    !insertmacro FlowRound $FlowLast $FlowW $FlowH 16
    !insertmacro FlowSecondary 440 216 92 32 "Change" FlowChangeDir
  ${Else}
    StrCpy $FlowDirBox ""
    !insertmacro FlowText 28 196 300 16 "Installed in" $FlowFontSmall ${FLOW_TEXT3} ${FLOW_GROUND}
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
  Call FlowMeant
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
  !insertmacro FlowText 28 124 504 60 "Find it in the Start menu. Paste a link in it to start, or open a ZIP with it from the right-click menu." $FlowFontText ${FLOW_TEXT2} ${FLOW_GROUND}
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
  Call FlowMeant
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
  !insertmacro FlowText 28 196 300 16 "Installed in" $FlowFontSmall ${FLOW_TEXT3} ${FLOW_GROUND}
  !insertmacro FlowText 28 218 504 20 $INSTDIR $FlowFontText ${FLOW_TEXT} ${FLOW_GROUND}
  System::Call "user32::GetWindowLongW(p $FlowLast, i -16) i .r0"
  IntOp $0 $0 | 0x8000 ; SS_PATHELLIPSIS
  System::Call "user32::SetWindowLongW(p $FlowLast, i -16, i r0)"
  !insertmacro FlowCheck 28 256 480 "Delete my settings, queues and download history too" $DeleteAppDataCheckbox un.FlowToggleAppData
  ${If} $DeleteAppDataCheckboxState = 1 ; ticked by /DELETEAPPDATA
    ${NSD_Check} $DeleteAppDataCheckbox
  ${EndIf}
  !insertmacro FlowButton 420 ${FLOW_BUTTON_Y} 112 32 "Uninstall" ${FLOW_GROUND} ${FLOW_BAD} ${FLOW_BAD} un.FlowNext
  !insertmacro FlowSecondary 300 ${FLOW_BUTTON_Y} 108 32 "Cancel" un.FlowCancel
  Call un.FlowFoot
  nsDialogs::Show
  Call un.FlowFreeLogo
FunctionEnd

Function un.FlowToggleAppData
  !insertmacro FlowToggle $DeleteAppDataCheckbox
FunctionEnd

Function un.FlowConfirmLeave
  Call un.FlowMeant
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

; One of several answers, and its words, which choose it too. `first` is 0x20000 (WS_GROUP) for the
; first of them: choosing one lets go of the others.
!macro FlowChoice y first text out ontext
  !define /redef /math FLOW_CY ${y} + 2
  !insertmacro FlowRect 28 ${FLOW_CY} 16 16
  !define /redef /math FLOW_STYLE 0x54010009 + ${first}
  !insertmacro FlowMake BUTTON ${FLOW_STYLE} ""
  StrCpy ${out} $FlowLast
  SetCtlColors $FlowLast ${FLOW_TEXT} ${FLOW_GROUND}
  System::Call 'uxtheme::SetWindowTheme(p $FlowLast, w "DarkMode_Explorer", p 0)'
  !insertmacro FlowText 52 ${y} 456 20 `${text}` $FlowFontText ${FLOW_TEXT} ${FLOW_GROUND}
  ${NSD_OnClick} $FlowLast ${ontext}
!macroend

; Why FlowZip goes, for whoever wants to say: the answer is only put into the address of a page on
; the website, where more can be written and where it is sent, or not. Nothing leaves the computer
; before that.
Var FlowWhyBug
Var FlowWhyMissing
Var FlowWhyHard
Var FlowWhyOther
Var FlowWhyOnce

Function un.FlowDone
  ${If} $PassiveMode = 1
  ${OrIf} $UpdateMode = 1
    Abort
  ${EndIf}
  Push "It is no longer on this computer."
  Push "FlowZip is uninstalled"
  Call un.FlowPage
  !insertmacro FlowText 28 122 504 20 "Why are you leaving us?" $FlowFontStrong ${FLOW_TEXT} ${FLOW_GROUND}
  !insertmacro FlowChoice 150 0x20000 "Something didn't work" $FlowWhyBug un.FlowChoseBug
  !insertmacro FlowChoice 176 0 "It lacks something I need" $FlowWhyMissing un.FlowChoseMissing
  !insertmacro FlowChoice 202 0 "It was hard to use" $FlowWhyHard un.FlowChoseHard
  !insertmacro FlowChoice 228 0 "I use another program" $FlowWhyOther un.FlowChoseOther
  !insertmacro FlowChoice 254 0 "I only needed it once" $FlowWhyOnce un.FlowChoseOnce
  !insertmacro FlowPrimary 420 ${FLOW_BUTTON_Y} 112 32 "Tell us" un.FlowTell
  !insertmacro FlowSecondary 300 ${FLOW_BUTTON_Y} 108 32 "Close" un.FlowNext
  !define /redef /math FLOW_CY ${FLOW_BUTTON_Y} + 8
  !insertmacro FlowText 28 ${FLOW_CY} 260 16 "Opens a short form in your browser." $FlowFontSmall ${FLOW_TEXT3} ${FLOW_PANEL}
  Call un.FlowFoot
  nsDialogs::Show
  Call un.FlowFreeLogo
FunctionEnd

!macro FlowChose what hwnd
  Function un.FlowChose${what}
    ${NSD_Uncheck} $FlowWhyBug
    ${NSD_Uncheck} $FlowWhyMissing
    ${NSD_Uncheck} $FlowWhyHard
    ${NSD_Uncheck} $FlowWhyOther
    ${NSD_Uncheck} $FlowWhyOnce
    ${NSD_Check} ${hwnd}
  FunctionEnd
!macroend
!insertmacro FlowChose Bug $FlowWhyBug
!insertmacro FlowChose Missing $FlowWhyMissing
!insertmacro FlowChose Hard $FlowWhyHard
!insertmacro FlowChose Other $FlowWhyOther
!insertmacro FlowChose Once $FlowWhyOnce

!macro FlowWhy hwnd word
  ${NSD_GetState} ${hwnd} $0
  ${IfThen} $0 == ${BST_CHECKED} ${|} StrCpy $1 "${word}" ${|}
!macroend

; What each word stands for is in web/app/goodbye/why.ts.
Function un.FlowTell
  Call un.FlowSettled
  Pop $0
  ${IfThen} $0 <> 1 ${|} Return ${|}
  StrCpy $1 ""
  !insertmacro FlowWhy $FlowWhyBug "bug"
  !insertmacro FlowWhy $FlowWhyMissing "missing"
  !insertmacro FlowWhy $FlowWhyHard "hard"
  !insertmacro FlowWhy $FlowWhyOther "other"
  !insertmacro FlowWhy $FlowWhyOnce "once"
  ExecShell "open" "https://flowzip.site/goodbye?version=${VERSION}&why=$1"
  Call un.FlowNext
FunctionEnd
