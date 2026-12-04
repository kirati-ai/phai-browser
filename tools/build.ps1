# Builds Phai Browser's crates on Windows with the environment Servo's mach gives a build: LLVM
# (lld-link, libclang) and GStreamer's bin (pkg-config) on PATH; Servo's own target folder shared,
# so what Servo built is not built again. Run from the repository's root: .\tools\build.ps1
$servo = Join-Path $PSScriptRoot "..\servo"
$gst = Join-Path $servo "target\dependencies\gstreamer\1.0\msvc_x86_64"
$env:Path = "C:\Program Files\LLVM\bin;$gst\bin;C:\Users\$env:USERNAME\.local\bin;$env:Path"
$env:LIBCLANG_PATH = "C:\Program Files\LLVM\lib"
$env:PYTHON3 = "python"
$env:CARGO_TARGET_DIR = Join-Path $servo "target"
cargo build --release -p phai-browser @args
