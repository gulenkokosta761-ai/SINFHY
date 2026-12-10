; SINFHY installer hooks — after install, ask which shortcuts to keep
!macro NSIS_HOOK_POSTINSTALL
  MessageBox MB_YESNO|MB_ICONQUESTION "Create a desktop shortcut for SINFHY?" IDYES lnk_desktop_keep IDNO lnk_desktop_del
  lnk_desktop_del:
    Delete "$DESKTOP\SINFHY.lnk"
  lnk_desktop_keep:
  MessageBox MB_YESNO|MB_ICONQUESTION "Create a Start Menu shortcut for SINFHY?" IDYES lnk_sm_keep IDNO lnk_sm_del
  lnk_sm_del:
    Delete "$SMPROGRAMS\SINFHY.lnk"
    Delete "$SMPROGRAMS\$AppStartMenuFolder\SINFHY.lnk"
    RMDir "$SMPROGRAMS\$AppStartMenuFolder"
  lnk_sm_keep:
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  Delete "$DESKTOP\SINFHY.lnk"
  Delete "$SMPROGRAMS\SINFHY.lnk"
  Delete "$SMPROGRAMS\$AppStartMenuFolder\SINFHY.lnk"
  RMDir "$SMPROGRAMS\$AppStartMenuFolder"
!macroend
