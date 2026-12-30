; What FlowZip added to the right-click menu (src/menu.rs) goes with it. An update keeps it.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    DeleteRegKey HKCU "Software\Classes\*\shell\FlowZip.1"
    DeleteRegKey HKCU "Software\Classes\*\shell\FlowZip.2"
    DeleteRegKey HKCU "Software\Classes\*\shell\FlowZip.3"
    DeleteRegKey HKCU "Software\Classes\AllFilesystemObjects\shell\FlowZip.Zip"
    ; And the types of files (src/filetypes.rs).
    DeleteRegKey HKCU "Software\Classes\FlowZip.Archive"
    DeleteRegKey HKCU "Software\Classes\FlowZip.zip"
    DeleteRegKey HKCU "Software\Classes\FlowZip.rar"
    DeleteRegKey HKCU "Software\Classes\FlowZip.7z"
    DeleteRegKey HKCU "Software\Classes\FlowZip.tar"
    DeleteRegKey HKCU "Software\Classes\FlowZip.gz"
    DeleteRegKey HKCU "Software\Classes\FlowZip.xz"
    DeleteRegKey HKCU "Software\Classes\FlowZip.bz2"
    DeleteRegKey HKCU "Software\Classes\FlowZip.zst"
    DeleteRegKey HKCU "Software\Classes\FlowZip.Torrent"
    DeleteRegKey HKCU "Software\Classes\FlowZip.Video"
    DeleteRegKey HKCU "Software\Classes\FlowZip.Music"
  ${EndIf}
!macroend
