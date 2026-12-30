@echo off
setlocal EnableExtensions
title Brick Rigs Split Screen Installer

echo.
echo ============================================================
echo   Brick Rigs Split Screen 0.1.4 - Installer
echo ============================================================
echo.

set "SOURCE=%~dp0"
set "DEST=%SOURCE%"

if not exist "%DEST%BrickRigs\Binaries\Win64" (
    echo This package is not inside the Brick Rigs installation root.
    echo Enter the full game folder, for example:
    echo C:\Program Files (x86)\Steam\steamapps\common\Brick Rigs
    echo.
    set /p "DEST=Brick Rigs installation folder: "
    if not defined DEST (
        echo No destination entered.
        pause
        exit /b 1
    )
    if not "%DEST:~-1%"=="\" set "DEST=%DEST%\"
)

if not exist "%DEST%BrickRigs\Binaries\Win64" (
    echo ERROR: Cannot find BrickRigs\Binaries\Win64 under:
    echo %DEST%
    pause
    exit /b 1
)

if not exist "%SOURCE%brickworks\brickrigs_splitscreen.dll" (
    echo ERROR: Mod DLL missing from package:
    echo %SOURCE%brickworks\brickrigs_splitscreen.dll
    pause
    exit /b 1
)
if not exist "%SOURCE%BrickRigs\Binaries\Win64\brickworks.dll" (
    echo ERROR: Brickworks runtime missing from package.
    pause
    exit /b 1
)
if not exist "%SOURCE%BrickRigs\Binaries\Win64\xinput1_3.dll" (
    echo ERROR: XInput proxy missing from package.
    pause
    exit /b 1
)

for /f %%i in ('powershell -NoProfile -Command "Get-Date -Format yyyyMMdd-HHmmss"') do set "STAMP=%%i"
set "BACKUP=%DEST%SplitScreen-Backup-%STAMP%"
mkdir "%BACKUP%" >nul 2>&1

echo Backing up existing files to:
echo %BACKUP%
for %%F in (
    "%DEST%BrickRigs\Binaries\Win64\brickworks.dll"
    "%DEST%BrickRigs\Binaries\Win64\xinput1_3.dll"
    "%DEST%BrickRigs\Binaries\Win64\libgcc_s_seh-1.dll"
    "%DEST%BrickRigs\Binaries\Win64\libwinpthread-1.dll"
    "%DEST%brickworks\brickrigs_splitscreen.dll"
    "%DEST%libgcc_s_seh-1.dll"
    "%DEST%libwinpthread-1.dll"
) do (
    if exist "%%~F" (
        for %%P in ("%%~F") do (
            if not exist "%BACKUP%%%~dpP" mkdir "%BACKUP%%%~dpP" >nul 2>&1
        )
        copy /y "%%~F" "%BACKUP%\" >nul
    )
)

echo Installing mod and runtime files...
if not exist "%DEST%brickworks" mkdir "%DEST%brickworks"
copy /y "%SOURCE%brickworks\brickrigs_splitscreen.dll" "%DEST%brickworks\" >nul || goto :failed

if not exist "%DEST%BrickRigs\Binaries\Win64" mkdir "%DEST%BrickRigs\Binaries\Win64"
for %%F in (brickworks.dll xinput1_3.dll libgcc_s_seh-1.dll libwinpthread-1.dll) do (
    copy /y "%SOURCE%BrickRigs\Binaries\Win64\%%F" "%DEST%BrickRigs\Binaries\Win64\" >nul || goto :failed
)

copy /y "%SOURCE%libgcc_s_seh-1.dll" "%DEST%" >nul
copy /y "%SOURCE%libwinpthread-1.dll" "%DEST%" >nul

echo.
echo SUCCESS: Split Screen files installed.
echo Backup: %BACKUP%
echo.
echo Start Brick Rigs, then press F8.
echo Loader log: BrickRigs\Binaries\Win64\brickworks_loader.log
echo Mod log: brickworks.txt in the game root.
echo.
pause
exit /b 0

:failed
echo.
echo ERROR: A file copy failed. Check that Brick Rigs is closed
echo and that the destination folder is writable.
echo Backup folder: %BACKUP%
pause
exit /b 1
