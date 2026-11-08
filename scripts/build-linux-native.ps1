# Cross-compile Aster -> Linux ELF from Windows using WSL
# Usage: .\build-linux-native.ps1 -AstFile <path> [-OutName <name>]
param(
    [Parameter(Mandatory=$true)] [string]$AstFile,
    [string]$OutName = $null
)
$AstFile = (Resolve-Path -LiteralPath $AstFile -EA Stop).Path
$astrc = '.\target\release\asterc.exe'

if (-not (Test-Path $astrc)) { Write-Error "astrc not found"; exit 1 }

$base = [IO.Path]::GetFileNameWithoutExtension($AstFile)
if (-not $OutName) { $OutName = "${base}_linux" }

$c_file = [IO.Path]::ChangeExtension($AstFile, '.c')
$out_file = Join-Path ([IO.Path]::GetDirectoryName($AstFile)) $OutName

# Convert Windows paths to WSL paths (/mnt/c/...)
function To-WslPath($win_path) {
    $p = $win_path -replace '\\', '/'
    if ($p -match '^([A-Z]):(.*)$') {
        $drive = $Matches[1].ToLower()
        return "/mnt/$drive$($Matches[2])"
    }
    return $p
}

# [1/4] Aster -> C (Windows asterc)
Write-Host "[1/4] Aster -> C: $AstFile"
& $astrc $AstFile --target host -o $c_file
if ($LASTEXITCODE -ne 0) { Write-Error "asterc failed"; exit 1 }

# [2/4] C -> Linux ELF (WSL gcc)
$c_wsl = To-WslPath $c_file
$out_wsl = To-WslPath $out_file
Write-Host "[2/4] C -> Linux ELF (via WSL): $c_file"
Write-Host "      WSL paths: $c_wsl -> $out_wsl"

$cmd = "gcc -O2 '$c_wsl' -o '$out_wsl'"
wsl bash -lc $cmd
if ($LASTEXITCODE -ne 0) { Write-Error "WSL gcc failed"; exit 1 }

# [3/4] Verify ELF header
Write-Host "[3/4] Verify ELF header"
$header = [IO.File]::ReadAllBytes($out_file)[0..19]
$magic = [Text.Encoding]::ASCII.GetString($header[1..3])  # should be "ELF"
$class = $header[4]  # 2 = 64-bit
$machine_lo = "{0:X2}" -f $header[18]
$machine_hi = "{0:X2}" -f $header[19]

Write-Host "      Format:  $magic  (expect ELF)"
Write-Host "      Class:   $class  (2 = 64-bit)"
Write-Host "      Machine: $machine_hi$machine_lo  (3E = x86-64)"

# [4/4] Run inside WSL to prove it works
Write-Host "[4/4] Run Linux binary inside WSL"
wsl bash -lc "chmod +x '$out_wsl' && '$out_wsl'"
$run_exit = $LASTEXITCODE

Write-Host ""
if ($magic -eq "ELF" -and $class -eq 2 -and $run_exit -eq 0) {
    Write-Host "SUCCESS: Linux binary built and ran" -ForegroundColor Green
    Write-Host "  File:   $out_file"
    Write-Host "  Size:   $((Get-Item $out_file).Length) bytes"
    Write-Host "  Format: ELF 64-bit x86-64 (Linux native)"
} else {
    Write-Host "PARTIAL: check output above" -ForegroundColor Yellow
    Write-Host "  Format: $magic, Class: $class, Run exit: $run_exit"
}
