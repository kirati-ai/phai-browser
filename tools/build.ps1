# Builds Phai Browser's crates on Windows with the environment Servo's mach gives a build: LLVM
# (lld-link, libclang) and GStreamer's bin (pkg-config) on PATH; Servo's own target folder shared,
# so what Servo built is not built again. Run from the repository's root: .\tools\build.ps1
$servo = Join-Path $PSScriptRoot "..\servo"
$gst = Join-Path $servo "target\dependencies\gstreamer\1.0\msvc_x86_64"
$env:Path = "C:\Program Files\LLVM\bin;$gst\bin;C:\Users\$env:USERNAME\.local\bin;$env:Path"
# exactly as Cargo.toml's [workspace.metadata.phai.build] (Studio's Build): Servo's build scripts
# watch LIBCLANG_PATH and PYTHON3, and a different spelling builds much of Servo again
$env:LIBCLANG_PATH = "C:/Program Files/LLVM/lib"
$env:PYTHON3 = "python"
$env:CARGO_TARGET_DIR = Join-Path $servo "target"
Set-Location (Join-Path $PSScriptRoot "..")
cargo build --release -p phai-browser @args
