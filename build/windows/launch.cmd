@echo off
setlocal
rem Keep the bundle relocatable; never depend on the builder's GTK paths.
set "CTP_BUNDLE=%~dp0"
set "PATH=%CTP_BUNDLE%bin;%PATH%"
set "XDG_DATA_DIRS=%CTP_BUNDLE%share"
set "GSETTINGS_SCHEMA_DIR=%CTP_BUNDLE%share\glib-2.0\schemas"
set "GIO_MODULE_DIR=%CTP_BUNDLE%lib\gio\modules"
set "GDK_PIXBUF_MODULEDIR=%CTP_BUNDLE%lib\gdk-pixbuf-2.0\2.10.0\loaders"
rem Generate Windows paths at launch rather than shipping a Linux loader cache.
set "GDK_PIXBUF_MODULE_FILE=%TEMP%\ctp-pixbuf-%RANDOM%-%RANDOM%.cache"
"%CTP_BUNDLE%bin\gdk-pixbuf-query-loaders.exe" > "%GDK_PIXBUF_MODULE_FILE%"
if errorlevel 1 (
  del /q "%GDK_PIXBUF_MODULE_FILE%" >nul 2>&1
  exit /b 1
)
"%CTP_BUNDLE%bin\ctp-client.exe" %*
set "CTP_RESULT=%ERRORLEVEL%"
del /q "%GDK_PIXBUF_MODULE_FILE%" >nul 2>&1
exit /b %CTP_RESULT%
