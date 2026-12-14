param(
    [Parameter(Mandatory = $false)]
    [string]$ProjectDir = ".",

    [Parameter(Mandatory = $false)]
    [string]$InputCFile = "",

    [Parameter(Mandatory = $false)]
    [string]$OutputFile = "",

    [Parameter(Mandatory = $false)]
    [ValidateSet("gcc", "clang", "auto")]
    [string]$Compiler = "auto",

    [Parameter(Mandatory = $false)]
    [switch]$DryRun,

    [Parameter(Mandatory = $false)]
    [switch]$AllPackages
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$pkgsRoot = Join-Path $repoRoot "packages"
$projRoot = (Resolve-Path $ProjectDir).Path
$tomlPath = Join-Path $projRoot "aster.toml"

function Resolve-Compiler {
    param([string]$Preferred)
    if ($Preferred -ne "auto") {
        $cmd = Get-Command $Preferred -ErrorAction SilentlyContinue
        if ($cmd) { return $cmd.Source }
        throw "Requested compiler '$Preferred' was not found in PATH."
    }
    foreach ($cand in @("gcc", "clang", "x86_64-w64-mingw32-gcc")) {
        $cmd = Get-Command $cand -ErrorAction SilentlyContinue
        if ($cmd) { return $cmd.Source }
    }
    return $null
}

function Get-ReferencedPackages {
    param(
        [string]$ManifestPath,
        [string]$PackagesDir,
        [bool]$IncludeAll
    )

    $allPkgDirs = Get-ChildItem -Path $PackagesDir -Directory -Filter "aster-*" | Sort-Object Name
    $map = @{}
    foreach ($d in $allPkgDirs) {
        $map[$d.Name] = $d.FullName
    }

    if ($IncludeAll) {
        return $allPkgDirs
    }

    $selectedNames = [System.Collections.Generic.List[string]]::new()

    if (Test-Path $ManifestPath) {
        $rawToml = Get-Content -Path $ManifestPath -Raw
        # Match package names like aster-lz4, aster-sqlite3, aster-raylib, etc.
        $matches = [regex]::Matches($rawToml, '\b(aster-[a-zA-Z0-9_-]+)\b')
        foreach ($m in $matches) {
            $name = $m.Groups[1].Value
            if ($map.ContainsKey($name) -and -not $selectedNames.Contains($name)) {
                $selectedNames.Add($name)
            }
        }
    }

    # Fallback: if no aster-* dependencies explicitly listed in aster.toml, include all available aster-* packages
    if ($selectedNames.Count -eq 0) {
        return $allPkgDirs
    }

    $result = @()
    foreach ($name in $selectedNames) {
        $result += Get-Item -Path $map[$name]
    }
    return $result
}

$targetPkgs = Get-ReferencedPackages -ManifestPath $tomlPath -PackagesDir $pkgsRoot -IncludeAll ([bool]$AllPackages)

$includeFlags = [System.Collections.Generic.List[string]]::new()
$nativeCFiles = [System.Collections.Generic.List[string]]::new()

foreach ($pkg in $targetPkgs) {
    $nativeDir = Join-Path $pkg.FullName "native"
    if (-not (Test-Path $nativeDir)) { continue }

    $includeFlags.Add("-I$nativeDir")

    $cFiles = Get-ChildItem -Path $nativeDir -File -Filter "*.c" | Sort-Object FullName
    foreach ($cf in $cFiles) {
        # Skip multi-file amalgamation/test drivers if any; keep standard C sources
        if (-not $nativeCFiles.Contains($cf.FullName)) {
            $nativeCFiles.Add($cf.FullName)
        }
    }
}

$ccExe = Resolve-Compiler -Preferred $Compiler

$ccArgs = [System.Collections.Generic.List[string]]::new()
$ccArgs.Add("-O2")
$ccArgs.Add("-std=c11")

foreach ($inc in $includeFlags) {
    $ccArgs.Add($inc)
}

if (-not [string]::IsNullOrWhiteSpace($InputCFile)) {
    $resolvedInput = (Resolve-Path $InputCFile).Path
    $ccArgs.Add($resolvedInput)
}

foreach ($cf in $nativeCFiles) {
    $ccArgs.Add($cf)
}

if (-not [string]::IsNullOrWhiteSpace($OutputFile)) {
    $outParent = Split-Path -Parent $OutputFile
    if (-not [string]::IsNullOrWhiteSpace($outParent)) {
        New-Item -ItemType Directory -Force -Path $outParent | Out-Null
    }
    $ccArgs.Add("-o")
    $ccArgs.Add($OutputFile)
}

Write-Host "AsterPM Native Linker Summary" -ForegroundColor Cyan
Write-Host "Packages Scanned : $($targetPkgs.Count)"
Write-Host "Include Paths    : $($includeFlags.Count)"
Write-Host "Native .c Files  : $($nativeCFiles.Count)"
Write-Host "Compiler         : $(if ($ccExe) { $ccExe } else { 'NOT FOUND IN PATH (DryRun/Args mode)' })"

if ($DryRun -or (-not $ccExe) -or [string]::IsNullOrWhiteSpace($InputCFile)) {
    $displayCc = if ($ccExe) { $ccExe } else { "gcc" }
    $quotedArgs = ($ccArgs | ForEach-Object { if ($_ -match '\s') { "`"$_`"" } else { $_ } }) -join " "
    Write-Host "`nResolved Link Command:" -ForegroundColor Yellow
    Write-Host "$displayCc $quotedArgs"
    exit 0
}

& $ccExe @ccArgs
if ($LASTEXITCODE -ne 0) {
    throw "Native link step failed with exit code $LASTEXITCODE"
}

Write-Host "Successfully built: $OutputFile" -ForegroundColor Green