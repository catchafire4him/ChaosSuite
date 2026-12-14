param(
    [Parameter(Mandatory = $true)]
    [string]$Version,
    [string]$Notes = "Chaos Suite v$Version release",
    [string]$Repo = "catchafire4him/ChaosSuite",
    [string]$KeyPath = "C:\Users\Catch\.tauri\chaos-suite.key"
)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root

if (-not (Test-Path $KeyPath)) {
    throw "Signing key not found at $KeyPath"
}

Write-Host "Bumping Chaos Suite to v$Version..." -ForegroundColor Cyan

$utf8NoBom = New-Object System.Text.UTF8Encoding $false

# 1. Update package.json
$pkgPath = Join-Path $Root "package.json"
$pkg = Get-Content $pkgPath -Raw | ConvertFrom-Json
$pkg.version = $Version
[System.IO.File]::WriteAllText($pkgPath, ($pkg | ConvertTo-Json -Depth 10), $utf8NoBom)

# 2. Update src-tauri/tauri.conf.json
$confPath = Join-Path $Root "src-tauri\tauri.conf.json"
$conf = Get-Content $confPath -Raw | ConvertFrom-Json
$conf.version = $Version
[System.IO.File]::WriteAllText($confPath, ($conf | ConvertTo-Json -Depth 10), $utf8NoBom)

# 3. Update src-tauri/Cargo.toml (first occurrence only, inside [package])
$cargoPath = Join-Path $Root "src-tauri\Cargo.toml"
$cargo = Get-Content $cargoPath -Raw
$cargo = ([regex]'(?m)^version = "[^"]+"').Replace($cargo, "version = `"$Version`"", 1)
[System.IO.File]::WriteAllText($cargoPath, $cargo, $utf8NoBom)

# 4. Build signed NSIS installer
$env:TAURI_SIGNING_PRIVATE_KEY = (Get-Content $KeyPath -Raw).Trim()
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = ""

Write-Host "Building signed release..." -ForegroundColor Cyan
npx tauri build
if ($LASTEXITCODE -ne 0) { throw "tauri build failed" }

$nsisDir = Join-Path $Root "src-tauri\target\release\bundle\nsis"
$installerName = "Chaos Suite_${Version}_x64-setup.exe"
$installerPath = Join-Path $nsisDir $installerName
$sigPath = "$installerPath.sig"

if (-not (Test-Path $installerPath)) { throw "Installer not found: $installerPath" }
if (-not (Test-Path $sigPath)) { throw "Signature not found: $sigPath" }

Write-Host "Publishing GitHub Release v$Version to $Repo..." -ForegroundColor Cyan
gh release create "v$Version" $installerPath $sigPath --repo $Repo --title "Chaos Suite v$Version" --notes $Notes
if ($LASTEXITCODE -ne 0) { throw "gh release create failed" }

# Query exact GitHub asset URL (GitHub normalizes spaces to dots in release filenames)
$assets = (gh release view "v$Version" --repo $Repo --json assets | ConvertFrom-Json).assets
$exeAsset = $assets | Where-Object { $_.name -like "*.exe" } | Select-Object -First 1
$downloadUrl = $exeAsset.url

$signature = (Get-Content $sigPath -Raw).Trim()
$latest = @{
    version = $Version
    notes = $Notes
    pub_date = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
    platforms = @{
        "windows-x86_64" = @{
            signature = $signature
            url = $downloadUrl
        }
    }
}

$latestPath = Join-Path $Root "latest.json"
[System.IO.File]::WriteAllText($latestPath, ($latest | ConvertTo-Json -Depth 5), $utf8NoBom)

gh release upload "v$Version" $latestPath --repo $Repo --clobber
if ($LASTEXITCODE -ne 0) { throw "gh release upload latest.json failed" }

Write-Host "Published Chaos Suite v$Version! All installed copies can now click Update." -ForegroundColor Green
