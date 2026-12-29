@echo off
rem Datum Calc on the command line: dcalc check sheet.dcalc, dcalc export sheet.dcalc out.docx, dcalc help.
rem Runs the program beside this file, waits for it, and passes its exit code on.
setlocal
set "APP="
for %%f in ("%~dp0*.exe") do (echo %%~nxf| findstr /i /b "uninstall" >nul || set "APP=%%~f")
if not defined APP (echo dcalc: Datum Calc is not installed beside this file.& exit /b 2)
start "" /b /wait "%APP%" %*
exit /b %errorlevel%
