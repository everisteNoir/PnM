$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot
$TauriCli = Join-Path $RepoRoot "apps\web\node_modules\.bin\tauri.cmd"
if (-not (Test-Path $TauriCli)) {
    throw "Tauri CLI not found. Run npm install in apps/web first."
}
Set-Location (Join-Path $RepoRoot "src-tauri")
& $TauriCli build
