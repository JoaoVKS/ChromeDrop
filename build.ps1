# Builds the web version into dist/.
#
# Rust keeps source file paths inside the binary (for panic messages). Those would carry the
# local user folder into the published wasm, so the home folder is remapped to "~" here.
# CARGO_ENCODED_RUSTFLAGS (flags split by 0x1F) is used because the path may contain spaces.

$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

$sep = [char]0x1f
$env:CARGO_ENCODED_RUSTFLAGS = "--remap-path-prefix$sep$($env:USERPROFILE)=~"
try {
    cargo build --release --lib --target wasm32-unknown-unknown
    if ($LASTEXITCODE) { throw 'cargo build failed' }
} finally {
    Remove-Item Env:CARGO_ENCODED_RUSTFLAGS
}

wasm-bindgen --target web --out-dir dist --out-name app --remove-name-section target/wasm32-unknown-unknown/release/bolha.wasm
if ($LASTEXITCODE) { throw 'wasm-bindgen failed' }

Copy-Item web/index.html, web/camera.js, web/ui.js, web/audio.js, web/beat-worklet.js, web/shape.js, web/*.png dist/
Copy-Item THIRD_PARTY_NOTICES.md dist/

# Fail loudly if a local path slipped through anyway.
$name = Split-Path $env:USERPROFILE -Leaf
$bytes = [IO.File]::ReadAllBytes("$PSScriptRoot/dist/app_bg.wasm")
$text = [Text.Encoding]::UTF8.GetString($bytes)
if ($text.Contains($name)) { throw "dist/app_bg.wasm still contains the local user folder name" }
Write-Host 'dist/ is ready.'
