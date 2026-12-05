$ErrorActionPreference = "Stop"
$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path

if (-not (Get-Command dx -ErrorAction SilentlyContinue)) {
    throw "Dioxus CLI was not found. Install it with: cargo install dioxus-cli --version 0.7.11 --locked"
}

Push-Location $repoRoot
try {
    dx serve --web
    if ($LASTEXITCODE -ne 0) {
        throw "Dioxus dev server exited with code $LASTEXITCODE"
    }
}
finally {
    Pop-Location
}
