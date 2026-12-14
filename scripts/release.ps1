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

# 1. Update package.json
$pkgPath = Join-Path $Root "package.json"
$pkg = Get-Content $pkgPath -Raw | ConvertFrom-Json
$pkg.version = $Version
$pkg | ConvertTo-Json -Depth 10 | Set-Content -Path $pkgPath -Encoding UTF8

# 2. Update src-tauri/tauri.conf.json
$confPath = Join-Path $Root "src-tauri\tauri.conf.json"
$conf = Get-Content $confPath -Raw | ConvertFrom-Json
$conf.version = $Version
$conf | ConvertTo-Json -Depth 10 | Set-Content -Path $confPath -Encoding UTF8

# 3. Update src-tauri/Cargo.toml
$cargoPath = Join-Path $Root "src-tauri\Cargo.toml"
$cargo = Get-Content $cargoPath -Raw
$cargo = [regex]::Replace($cargo, '(?m)^version = "[^"]+"', "version = `"$Version`"", 1)
Set-Content -Path $cargoPath -Value $cargo -NoNewline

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

$signature = (Get-Content $sigPath -Raw).Trim()
$encodedName = [System.Uri]::EscapeDataString($installerName)
$downloadUrl = "https://github.com/$Repo/releases/download/v$Version/$encodedName"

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
$latest | ConvertTo-Json -Depth 5 | Set-Content -Path $latestPath -Encoding UTF8

Write-Host "Publishing GitHub Release v$Version to $Repo..." -ForegroundColor Cyan
gh release create "v$Version" $installerPath $sigPath $latestPath --repo $Repo --title "Chaos Suite v$Version" --notes $Notes
if ($LASTEXITCODE -ne 0) { throw "gh release create failed" }

Write-Host "Published Chaos Suite v$Version! All installed copies can now click Update." -ForegroundColor Green
