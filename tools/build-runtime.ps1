# Builds Phai Web Runtime (Phai Studio's docs/webview.md) on Windows with the environment Servo's mach
# gives a build, as build.ps1 does for Phai Browser: LLVM and GStreamer's bin on PATH, Servo's own
# target folder shared. Run from the repository's root: .\tools\build-runtime.ps1
$servo = Join-Path $PSScriptRoot "..\servo"
$gst = Join-Path $servo "target\dependencies\gstreamer\1.0\msvc_x86_64"
$env:Path = "C:\Program Files\LLVM\bin;$gst\bin;C:\Users\$env:USERNAME\.local\bin;$env:Path"
$env:LIBCLANG_PATH = "C:/Program Files/LLVM/lib"
$env:PYTHON3 = "python"
$env:CARGO_TARGET_DIR = Join-Path $servo "target"
Set-Location (Join-Path $PSScriptRoot "..")
cargo build --release -p phai-web-runtime @args
