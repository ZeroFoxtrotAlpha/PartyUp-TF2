@echo off
rem PartyUp: Finish Installing
rem
rem Mod managers like r2modman only put a package's "mods" folder in your game, and leave its plugin out. Northstar
rem looks for plugins in its "packages" folder. So this makes a folder there, with two links in it that lead to the
rem "finish" folder next to this file: "plugins" and "bin".
rem
rem It downloads nothing, copies nothing and needs no admin rights. When your mod manager updates PartyUp, turns it
rem off or removes it, the links follow: they only ever lead to what's in here.
setlocal DisableDelayedExpansion
title PartyUp: Finish Installing
set "from=%~dp0finish"
for %%F in ("%~dp0..\..") do set "top=%%~fF"
set "to=%top%\packages\zerofoxtrotalpha-PartyUp-@version@"

echo.
if not exist "%from%\plugins\PartyUp.dll" goto :missing
if not exist "%from%\bin\PartyUpSteam.exe" goto :missing
if exist "%top%\plugins\PartyUp.dll" goto :there

rem The whole package is here, unpacked by hand or by the PartyUp Manager.
if exist "%top%\manifest.json" set "to=%top%"
if exist "%top%\manifest.json" goto :link

rem A folder this made before only has the two links. This takes them out, and not what they lead to.
set "whole="
for /d %%P in ("%top%\packages\zerofoxtrotalpha-PartyUp-*") do (
    if exist "%%~fP\mods\" (
        set "whole=%%~fP"
    ) else (
        rmdir "%%~fP\plugins" 2>nul
        rmdir "%%~fP\bin" 2>nul
        rmdir "%%~fP" 2>nul
    )
)
if defined whole goto :another

:link
if not exist "%to%\" mkdir "%to%" 2>nul
rmdir "%to%\plugins" 2>nul
rmdir "%to%\bin" 2>nul
mklink /J "%to%\plugins" "%from%\plugins" >nul 2>nul
mklink /J "%to%\bin" "%from%\bin" >nul 2>nul
if not exist "%to%\plugins\PartyUp.dll" goto :nolinks
if not exist "%to%\bin\PartyUpSteam.exe" goto :nolinks
echo   PartyUp is complete now. Start the game again, and it's all there.
goto :end

:there
fc /b "%top%\plugins\PartyUp.dll" "%from%\plugins\PartyUp.dll" >nul 2>nul
if errorlevel 1 goto :older
echo   PartyUp is complete already. If the game is open, start it again.
goto :end

:older
echo   Another version of PartyUp's plugin is here:
echo     "%top%\plugins\PartyUp.dll"
echo   Delete that file, and open this again.
goto :problem

:another
echo   There's a complete PartyUp here already, put in by hand or by the PartyUp Manager:
echo     "%whole%"
echo   That's the one you play with. To use the one from your mod manager, delete that
echo   folder, and open this again.
goto :problem

:missing
echo   Some of PartyUp's files aren't next to this one. If you opened it inside a zip,
echo   unpack the whole zip first. Otherwise, install PartyUp again in your mod manager.
goto :problem

:nolinks
rmdir "%to%\plugins" 2>nul
rmdir "%to%\bin" 2>nul
if not "%to%"=="%top%" rmdir "%to%" 2>nul
echo   Windows can't make links on this drive. Put PartyUp in by hand instead. The steps
echo   are at https://github.com/ZeroFoxtrotAlpha/PartyUp-TF2#install

:problem
echo.
pause
exit /b 1

:end
echo.
pause
exit /b 0
