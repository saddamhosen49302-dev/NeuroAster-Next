param(
    [string]$ProjectDir = ".\examples\iot_gateway_demo",
    [string]$EntryFile = "src\main.ast",
    [string[]]$Packages = @("aster-http", "aster-json", "aster-mqtt", "aster-sensors-bus"),
    [switch]$Run
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$RepoRoot     = (Resolve-Path ".").Path
$RegistryPath = Join-Path $RepoRoot "packages\registry.json"
$AstCompiler  = Join-Path $RepoRoot "target\release\asterc.exe"
$Cc           = if (Get-Command clang -ErrorAction SilentlyContinue) { "clang" } else { "C:\msys64\ucrt64\bin\gcc.exe" }
$utf8NoBom    = New-Object System.Text.UTF8Encoding($false)

$registry = Get-Content -Path $RegistryPath -Raw | ConvertFrom-Json
$linkedChunks = @()
$lockRecords = @()

foreach ($pkgName in $Packages) {
    $meta = $registry.packages | Where-Object { $_.name -eq $pkgName } | Select-Object -First 1
    if (-not $meta) { throw "Package '$pkgName' not found in packages/registry.json" }

    $entryAbs = Join-Path $RepoRoot ($meta.entry -replace "/", "\")
    $actualHash = (Get-FileHash -Path $entryAbs -Algorithm SHA256).Hash.ToLower()
    if ($actualHash -ne $meta.sha256.ToLower()) {
        throw "SHA-256 mismatch for '$pkgName'"
    }

    $pkgCode = ([System.IO.File]::ReadAllText($entryAbs).TrimEnd()) -replace "`r`n", "`n"
    $linkedChunks += "// --- [asterpm: $($meta.name) v$($meta.version) | sha256=$($actualHash.Substring(0,12))] ---`n$pkgCode"
    $lockRecords += [PSCustomObject]@{ name = $meta.name; version = $meta.version; sha256 = $actualHash; source = $meta.entry }
    Write-Host "[RESOLVED] $($meta.name) v$($meta.version) (SHA-256 verified)" -ForegroundColor Cyan
}

$projAbs = (Resolve-Path $ProjectDir).Path
$userCode = ([System.IO.File]::ReadAllText((Join-Path $projAbs $EntryFile)).TrimEnd()) -replace "`r`n", "`n"
$linkedChunks += "// --- [project entry: $EntryFile] ---`n$userCode"

$buildDir  = Join-Path $projAbs "build"
New-Item -ItemType Directory -Path $buildDir -Force | Out-Null
$linkedAst = Join-Path $buildDir "linked_app.ast"
$outC      = Join-Path $buildDir "linked_app.c"
$outExe    = Join-Path $buildDir "linked_app.exe"

[System.IO.File]::WriteAllText($linkedAst, ($linkedChunks -join "`n`n"), $utf8NoBom)
[System.IO.File]::WriteAllText((Join-Path $projAbs "aster.lock"), ($lockRecords | ConvertTo-Json -Depth 4), $utf8NoBom)

& $AstCompiler $linkedAst -o $outC | Out-Null
if ($LASTEXITCODE -ne 0) { throw "asterc failed with exit code $LASTEXITCODE" }

& $Cc -O2 $outC -lm -o $outExe | Out-Null
if ($LASTEXITCODE -ne 0) { throw "C compiler failed with exit code $LASTEXITCODE" }

Write-Host "[BUILT] $outExe" -ForegroundColor Green

if ($Run) {
    $env:PATH = "C:\msys64\ucrt64\bin;$env:PATH"
    & $outExe
    Write-Host "[RUN EXIT] $LASTEXITCODE" -ForegroundColor Green
}