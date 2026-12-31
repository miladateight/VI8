@echo off
rem build.cmd MODMEE VISE_SDK OUT : Modmee's core (modmee_core.dll) as VI8 ships it, built the way its own CMakeLists.txt does.
rem MODMEE: a clone of github.com/Modmee/modmee-character-editor at v0.43.8 with vi8.patch in it (git apply --ignore-whitespace).
rem VISE_SDK: the include folder of VISE's SDK. Run it from an "x64 Native Tools" prompt of Visual Studio 2022.
if "%~3"=="" exit /b 1
if not exist "%~3" mkdir "%~3"
pushd "%~1\source" || exit /b 2
cl /nologo /c /std:c++20 /O2 /Ob2 /DNDEBUG /MT /W0 /EHa /utf-8 /bigobj /DLOOK_ONLY /DMODMEE_ANATOMY /D_CRT_SECURE_NO_WARNINGS /DWIN32 /D_WINDOWS /Dmodmee_core_EXPORTS /I"%~2" /Isrc /MP src\gtafits_net.cpp src\models\net_windows.cpp src\plugin.cpp src\thumbcap.cpp /Fo"%~3\\" || exit /b 3
link /nologo /DLL /OPT:REF /OPT:ICF /out:"%~3\modmee_core.dll" "%~3\gtafits_net.obj" "%~3\net_windows.obj" "%~3\plugin.obj" "%~3\thumbcap.obj" kernel32.lib user32.lib gdi32.lib winspool.lib shell32.lib ole32.lib oleaut32.lib uuid.lib comdlg32.lib advapi32.lib || exit /b 4
popd
