; Registers Spark as an HTTP/HTTPS web browser for the current user (HKCU)
; so it appears in Windows Settings -> Default apps immediately after installation.
; Only http and https URL protocols are registered (local file:// URLs remain disabled).

!macro NSIS_HOOK_POSTINSTALL
  WriteRegStr HKCU "Software\Classes\SparkURL" "" "Spark URL"
  WriteRegStr HKCU "Software\Classes\SparkURL" "URL Protocol" ""
  WriteRegStr HKCU "Software\Classes\SparkURL\DefaultIcon" "" "$INSTDIR\Spark.exe,0"
  WriteRegStr HKCU "Software\Classes\SparkURL\shell\open\command" "" '"$INSTDIR\Spark.exe" "%1"'

  WriteRegStr HKCU "Software\Clients\StartMenuInternet\Spark" "" "Spark"
  WriteRegStr HKCU "Software\Clients\StartMenuInternet\Spark\DefaultIcon" "" "$INSTDIR\Spark.exe,0"
  WriteRegStr HKCU "Software\Clients\StartMenuInternet\Spark\shell\open\command" "" '"$INSTDIR\Spark.exe"'
  WriteRegStr HKCU "Software\Clients\StartMenuInternet\Spark\Capabilities" "ApplicationName" "Spark"
  WriteRegStr HKCU "Software\Clients\StartMenuInternet\Spark\Capabilities" "ApplicationDescription" "Spark Web Browser"
  WriteRegStr HKCU "Software\Clients\StartMenuInternet\Spark\Capabilities\URLAssociations" "http" "SparkURL"
  WriteRegStr HKCU "Software\Clients\StartMenuInternet\Spark\Capabilities\URLAssociations" "https" "SparkURL"

  WriteRegStr HKCU "Software\RegisteredApplications" "Spark" "Software\Clients\StartMenuInternet\Spark\Capabilities"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, i 0, i 0)'
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  DeleteRegValue HKCU "Software\RegisteredApplications" "Spark"
  DeleteRegKey HKCU "Software\Clients\StartMenuInternet\Spark"
  DeleteRegKey HKCU "Software\Classes\SparkURL"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, i 0, i 0)'
!macroend
