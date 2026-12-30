# Builds Wanderer for the browser.
#
#   .\build.ps1            builds into pkg\ and copies the assets
#   .\serve.ps1            serves it on http://localhost:8000
#
# Needs: rustup (with the wasm32 target) and wasm-bindgen-cli.

$ErrorActionPreference = "Stop"
$web = $PSScriptRoot
$root = Split-Path -Parent $web
Set-Location $root

Write-Host "1/4  wasm32 target"
rustup target add wasm32-unknown-unknown

Write-Host "2/4  cargo build --profile wasm-release  (slow the first time)"
cargo build -p wanderer --profile wasm-release --target wasm32-unknown-unknown --features gltf-model

Write-Host "3/4  wasm-bindgen"
$wasm = Join-Path $root "target\wasm32-unknown-unknown\wasm-release\wanderer.wasm"
if (-not (Test-Path $wasm)) { throw "no wasm at $wasm - did the cargo build fail?" }

# The CLI has to be the same version as the wasm-bindgen crate the build
# resolved, or it refuses the .wasm. Read the version out of cargo metadata.
if (-not (Get-Command wasm-bindgen -ErrorAction SilentlyContinue)) {
    $version = (cargo metadata --format-version 1 | ConvertFrom-Json).packages |
        Where-Object { $_.name -eq "wasm-bindgen" } |
        Select-Object -First 1 -ExpandProperty version
    Write-Host "  wasm-bindgen-cli not found, installing $version"
    cargo install wasm-bindgen-cli --version $version --locked
}

wasm-bindgen --target web --out-dir "$web\pkg" --out-name wanderer $wasm

Write-Host "4/4  assets"
if (Test-Path "$web\assets") { Remove-Item -Recurse -Force "$web\assets" }
Copy-Item -Recurse "$root\wanderer\assets" "$web\assets"

Write-Host ""
Write-Host "Done. Now run:  python serve.py"
