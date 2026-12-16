; What FlowZip added to the right-click menu (src/menu.rs) goes with it. An update keeps it.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    DeleteRegKey HKCU "Software\Classes\*\shell\FlowZip.1"
    DeleteRegKey HKCU "Software\Classes\*\shell\FlowZip.2"
    DeleteRegKey HKCU "Software\Classes\*\shell\FlowZip.3"
    DeleteRegKey HKCU "Software\Classes\AllFilesystemObjects\shell\FlowZip.Zip"
  ${EndIf}
!macroend
