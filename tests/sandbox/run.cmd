@echo off
rem Runs inside Windows Sandbox (see run_sandbox.py). Results go to the shared sandbox-out folder.
set OUT=C:\Users\epf20\AppData\Local\hermes\cache\scratch
set PY=%PYDIR%\python.exe
set KG_OUT=%OUT%
cd /d C:\Users\epf20\dev\keyglass\tests
echo started %date% %time% > "%OUT%\status.txt"
rem A fresh Sandbox has no WebView2 (the guide's web engine): install it silently first.
C:\kgtools\MicrosoftEdgeWebview2Setup.exe /silent /install
echo webview2 rc=%errorlevel% >> "%OUT%\status.txt"
for %%T in (%KG_TESTS%) do (
  echo === %%T >> "%OUT%\status.txt"
  "%PY%" %%T %KG_ARGS% > "%OUT%\%%~nT.log" 2>&1
  copy /y "%LOCALAPPDATA%\Temp\keyglass.log" "%OUT%\%%~nT.keyglass.log" >nul 2>&1
)
echo done >> "%OUT%\status.txt"
shutdown /s /t 5
