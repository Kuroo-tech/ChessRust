; The offline installer must never launch a network bootstrapper.
!macro NSIS_HOOK_PREINSTALL
  Push $0
  ReadRegStr $0 HKLM "SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  StrCmp $0 "" +2
  StrCmp $0 "0.0.0.0" 0 have_webview
  ReadRegStr $0 HKLM "SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  StrCmp $0 "" +2
  StrCmp $0 "0.0.0.0" 0 have_webview
  ReadRegStr $0 HKCU "Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  StrCmp $0 "" missing_webview
  StrCmp $0 "0.0.0.0" missing_webview have_webview
  missing_webview:
    MessageBox MB_OK|MB_ICONSTOP "Install Microsoft Edge WebView2 Runtime from Microsoft, then run ChessRust Setup again.$\r$\nVui lòng cài Microsoft Edge WebView2 Runtime từ Microsoft rồi chạy lại bộ cài ChessRust." /SD IDOK
    SetErrorLevel 2
    Abort
  have_webview:
  Pop $0
!macroend
