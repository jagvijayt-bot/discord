@echo off
rem Runs Melon Discord with its data beside this file. Security software can deny an unsigned
rem build any write inside the user profile (ERROR_ACCESS_DENIED), and then the cache, saved
rem logins and the diagnostic log all stay read-only. Put this file next to
rem "Melon Discord.exe" and start the app with it.
setlocal
set "ROOT=%~dp0"
if not exist "%ROOT%Melon Discord.exe" (
	echo Put this file next to Melon Discord.exe.
	exit /b 1
)
if not exist "%ROOT%data" mkdir "%ROOT%data"
set "MELON_DISCORD_DATA_DIR=%ROOT%data"
start "" "%ROOT%Melon Discord.exe" %*
endlocal
