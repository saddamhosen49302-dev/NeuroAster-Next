param(
    [ValidateSet("snn", "orbit", "all")]
    [string]$Demo = "snn",
    [switch]$Release,
    [switch]$KeepArtifacts
)

$ErrorActionPreference = "Stop"
$RepoRoot = Resolve-Path (Join-Path $PSScriptRoot "..")
Set-Location $RepoRoot

$ProfileDir = if ($Release) { "release" } else { "debug" }
$AstercBin = Join-Path $RepoRoot "target\$ProfileDir\asterc.exe"

if (-not (Test-Path $AstercBin)) {
    Write-Host "Building asterc ($ProfileDir)..." -ForegroundColor Cyan
    if ($Release) {
        cargo build --release --bin asterc
    } else {
        cargo build --bin asterc
    }
}

function Invoke-Aster3DDemo {
    param(
        [string]$Name,
        [string]$AstRelPath
    )

    $AstFullPath = Join-Path $RepoRoot $AstRelPath
    if (-not (Test-Path $AstFullPath)) {
        Write-Host "File not found: $AstRelPath" -ForegroundColor Red
        return
    }

    $TempDir = Join-Path $RepoRoot "target\tmp_3d"
    New-Item -ItemType Directory -Force -Path $TempDir | Out-Null

    $BaseName = [System.IO.Path]::GetFileNameWithoutExtension($AstFullPath)
    $OutExe = Join-Path $TempDir "$BaseName.exe"
    $GeneratedC = Join-Path (Split-Path $AstFullPath -Parent) "$BaseName.c"

    Write-Host "`n=== Compiling $Name ($AstRelPath) ===" -ForegroundColor Cyan
    & $AstercBin $AstFullPath --link -o $OutExe

    if (Test-Path $OutExe) {
        Write-Host "=== Running $Name ===" -ForegroundColor Green
        & $OutExe
    } else {
        Write-Host "Compilation failed for $Name" -ForegroundColor Red
    }

    if (-not $KeepArtifacts) {
        Remove-Item -Path $OutExe, $GeneratedC -ErrorAction SilentlyContinue
    }
}

switch ($Demo) {
    "snn"   { Invoke-Aster3DDemo -Name "3D SNN Visualizer" -AstRelPath "examples\snn_3d_visualizer.ast" }
    "orbit" { Invoke-Aster3DDemo -Name "3D Orbit Camera"   -AstRelPath "examples\orbit_camera_3d.ast" }
    "all"   {
        Invoke-Aster3DDemo -Name "3D SNN Visualizer" -AstRelPath "examples\snn_3d_visualizer.ast"
        Invoke-Aster3DDemo -Name "3D Orbit Camera"   -AstRelPath "examples\orbit_camera_3d.ast"
    }
}
