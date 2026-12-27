@echo off
rem Compila lo que haya cambiado y abre la app. La primera vez tarda unos minutos.
setlocal
cd /d "%~dp0"
set "PATH=%PATH%;%USERPROFILE%\.cargo\bin"
if not exist ui\node_modules call npm --prefix ui ci --no-fund --no-audit || goto fallo
call npm --prefix ui run build --silent || goto fallo
cargo build --release -p reproductor || goto fallo
if not exist herramientas\libmpv\libmpv-2.dll echo Falta libmpv: la app se abre, pero sin sonido. Se descarga con scripts\preparar.ps1
start "" target\release\reproductor.exe
exit /b 0
:fallo
echo No se ha podido compilar.
tasklist /fi "imagename eq reproductor.exe" | find "reproductor.exe" >nul && echo La app esta abierta y hay cambios: sal de ella desde su icono de la bandeja y vuelve a intentarlo.
pause
exit /b 1
