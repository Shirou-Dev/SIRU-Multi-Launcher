param(
    [string]$KeyPath = (Join-Path $env:USERPROFILE '.tauri\siru-multi-launcher-keys\v3-siru.key'),
    [string]$PasswordPath = (Join-Path $env:USERPROFILE '.tauri\siru-multi-launcher-keys\v3-key-password.txt'),
    [string]$Version = '3.0.0',
    [string]$Repo = 'Shirou-Dev/SIRU-Multi-Launcher'
)

$ErrorActionPreference = 'Stop'

if (-not (Test-Path -LiteralPath $KeyPath)) {
    throw "Missing key file: $KeyPath"
}
if (-not (Test-Path -LiteralPath $PasswordPath)) {
    throw "Missing password file: $PasswordPath. Create it with the legacy key password (outside the repo)."
}

$projectRoot = Split-Path -Parent $PSScriptRoot
$bundleRoot = Join-Path $projectRoot 'src-tauri\target\release\bundle'

$nsis = Get-ChildItem -LiteralPath (Join-Path $bundleRoot 'nsis') -File -ErrorAction SilentlyContinue |
    Where-Object { $_.Name -like "*_${Version}_*-setup.exe" } |
    Select-Object -First 1
$msi = Get-ChildItem -LiteralPath (Join-Path $bundleRoot 'msi') -File -ErrorAction SilentlyContinue |
    Where-Object { $_.Name -like "*_${Version}_*.msi" } |
    Select-Object -First 1

if (-not $nsis) {
    throw "NSIS installer not found for version $Version"
}

$env:TAURI_SIGNING_PRIVATE_KEY = (Get-Content -LiteralPath $KeyPath -Raw).Trim()
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = (Get-Content -LiteralPath $PasswordPath -Raw).Trim()

Push-Location $projectRoot
try {
    foreach ($file in @($nsis, $msi)) {
        if (-not $file) { continue }
        & bun run tauri signer sign $file.FullName
        if ($LASTEXITCODE -ne 0) {
            throw "Failed to sign: $($file.Name)"
        }
    }

    $signature = (Get-Content -LiteralPath "$($nsis.FullName).sig" -Raw).Trim()
    $latest = @{
        version = $Version
        notes = "SIRU Multi-Launcher v$Version"
        pub_date = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
        platforms = @{
            'windows-x86_64' = @{
                signature = $signature
                url = "https://github.com/$Repo/releases/download/v$Version/$($nsis.Name)"
            }
        }
    }

    $latestPath = Join-Path $bundleRoot 'latest.json'
    [IO.File]::WriteAllText(
        $latestPath,
        ($latest | ConvertTo-Json -Depth 10),
        [Text.UTF8Encoding]::new($false)
    )

    Write-Host "Signed installers:"
    Write-Host "  $($nsis.FullName)"
    if ($msi) { Write-Host "  $($msi.FullName)" }
    Write-Host "latest.json: $latestPath"
}
finally {
    Pop-Location
}
