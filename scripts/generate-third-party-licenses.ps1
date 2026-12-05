$ErrorActionPreference = 'Stop'
$Root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
Push-Location $Root
try {
    Write-Host '=== Generate dependency lockfiles when missing ===' -ForegroundColor Cyan
    if (-not (Test-Path 'Cargo.lock')) {
        cargo generate-lockfile
        if ($LASTEXITCODE -ne 0) { throw 'cargo generate-lockfile failed for the core workspace.' }
    }
    if (-not (Test-Path 'src-tauri/Cargo.lock')) {
        Push-Location 'src-tauri'
        try {
            cargo generate-lockfile
            if ($LASTEXITCODE -ne 0) { throw 'cargo generate-lockfile failed for the Tauri crate.' }
        } finally { Pop-Location }
    }

    if (-not (Test-Path 'apps/web/package-lock.json')) {
        Push-Location 'apps/web'
        try {
            npm install --package-lock-only --ignore-scripts --no-audit --no-fund
            if ($LASTEXITCODE -ne 0) { throw 'npm failed to create package-lock.json.' }
        } finally { Pop-Location }
    }

    Write-Host '=== Install Node dependencies from the lockfile ===' -ForegroundColor Cyan
    Push-Location 'apps/web'
    try {
        npm ci --ignore-scripts --no-audit --no-fund
        if ($LASTEXITCODE -ne 0) { throw 'npm ci failed.' }
        if (Test-Path '../../THIRD_PARTY_NPM_LICENSE_FILES') {
            Remove-Item '../../THIRD_PARTY_NPM_LICENSE_FILES' -Recurse -Force
        }
        npx --yes license-checker-rseidelsohn@5.0.1 --json --out ../../THIRD_PARTY_LICENSES_NPM.json --files ../../THIRD_PARTY_NPM_LICENSE_FILES --unknown --excludePrivatePackages
        if ($LASTEXITCODE -ne 0) { throw 'npm dependency license scan failed.' }
    } finally { Pop-Location }

    Write-Host '=== Install cargo-about ===' -ForegroundColor Cyan
    if (-not (Get-Command cargo-about -ErrorAction SilentlyContinue)) {
        cargo install --locked --version 0.9.3 --features cli cargo-about
        if ($LASTEXITCODE -ne 0) { throw 'cargo-about installation failed.' }
    }

    Write-Host '=== Generate Rust license reports ===' -ForegroundColor Cyan
    cargo about generate --manifest-path Cargo.toml --workspace --fail --locked --config about.toml --output-file THIRD_PARTY_LICENSES_RUST_CORE.html about.hbs
    if ($LASTEXITCODE -ne 0) { throw 'cargo-about failed for the core workspace. Check about.toml and dependency licenses.' }
    cargo about generate --manifest-path src-tauri/Cargo.toml --fail --locked --config about.toml --output-file THIRD_PARTY_LICENSES_RUST_DESKTOP.html about.hbs
    if ($LASTEXITCODE -ne 0) { throw 'cargo-about failed for the Tauri desktop dependency graph.' }

    node scripts/render-npm-license-report.mjs
    if ($LASTEXITCODE -ne 0) { throw 'The npm license report contains unknown or unlicensed packages. Review it before release.' }
    node scripts/render-license-index.mjs
    if ($LASTEXITCODE -ne 0) { throw 'Failed to create the third-party license index.' }

    node scripts/check-license-reports.mjs
    if ($LASTEXITCODE -ne 0) { throw 'License report verification failed. See the listed packages above.' }

    Write-Host "`nLicense reports generated. Review all reports and commit lockfiles before release." -ForegroundColor Green
} finally {
    Pop-Location
}
