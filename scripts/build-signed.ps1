param(
    [string]$KeyPath = (Join-Path $env:USERPROFILE '.tauri\siru-multi-launcher-keys\v3-siru.key'),
    [string]$PasswordPath = (Join-Path $env:USERPROFILE '.tauri\siru-multi-launcher-keys\v3-key-password.txt')
)

$ErrorActionPreference = 'Stop'

if (-not (Test-Path -LiteralPath $KeyPath)) {
    throw "Missing key file: $KeyPath"
}
if (-not (Test-Path -LiteralPath $PasswordPath)) {
    throw "Missing password file: $PasswordPath. Create it with the legacy key password (outside the repo)."
}

$env:TAURI_SIGNING_PRIVATE_KEY = (Get-Content -LiteralPath $KeyPath -Raw).Trim()
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = (Get-Content -LiteralPath $PasswordPath -Raw).Trim()

$projectRoot = Split-Path -Parent $PSScriptRoot
Push-Location $projectRoot
try {
    bun run build
}
finally {
    Pop-Location
}
