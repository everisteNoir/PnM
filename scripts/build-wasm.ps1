$ErrorActionPreference = "Stop"

$RepoRoot = Split-Path -Parent $PSScriptRoot
if (-not (Get-Command wasm-pack -ErrorAction SilentlyContinue)) {
    throw "wasm-pack was not found. Install it with: cargo install wasm-pack --locked"
}

rustup target add wasm32-unknown-unknown
Set-Location (Join-Path $RepoRoot "apps\web")
wasm-pack build ../../crates/pnm-wasm --target web --out-dir ../../apps/web/public/wasm --out-name pnm_core --release
