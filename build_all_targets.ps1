param(
    [Parameter(Mandatory = $true)]
    [string]$InputFile,

    [string]$OutDir = ""
)

Set-Location "C:\Users\hp\NeuroAster-Next"

if (-not (Test-Path $InputFile)) {
    Write-Error "ইনপুট ফাইল পাওয়া যায়নি: $InputFile"
    exit 1
}

$resolvedInput = (Resolve-Path $InputFile).Path
$baseName = [System.IO.Path]::GetFileNameWithoutExtension($resolvedInput)

if ([string]::IsNullOrWhiteSpace($OutDir)) {
    $OutDir = Join-Path "C:\Users\hp\NeuroAster-Next\dist_targets" $baseName
}

New-Item -ItemType Directory -Path $OutDir -Force | Out-Null

$asterc = if (Test-Path "target\release\asterc.exe") {
    (Resolve-Path "target\release\asterc.exe").Path
} elseif (Test-Path "target\debug\asterc.exe") {
    (Resolve-Path "target\debug\asterc.exe").Path
} else {
    Write-Error "asterc.exe পাওয়া যায়নি। আগে 'cargo build' বা 'cargo build --release' দিয়ে বিল্ড করুন।"
    exit 1
}

$targets = @(
    @{ Name = "host";    Ext = ".c"   },
    @{ Name = "wasm";    Ext = ".wat" },
    @{ Name = "avr";     Ext = ".S"   },
    @{ Name = "plc-st";  Ext = ".st"  },
    @{ Name = "verilog"; Ext = ".v"   }
)

Write-Host "==========================================" -ForegroundColor Cyan
Write-Host "Input  : $resolvedInput"
Write-Host "OutDir : $OutDir"
Write-Host "asterc : $asterc"
Write-Host "==========================================" -ForegroundColor Cyan

$results = @()

foreach ($t in $targets) {
    $tName = $t.Name
    $outFile = Join-Path $OutDir ($baseName + $t.Ext)
    $errFile = Join-Path $OutDir ($baseName + "_" + $tName + ".err.txt")

    if (Test-Path $errFile) { Remove-Item $errFile -Force }

    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = $asterc
    $psi.Arguments = "`"$resolvedInput`" --target $tName -o `"$outFile`""
    $psi.WorkingDirectory = "C:\Users\hp\NeuroAster-Next"
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    $psi.UseShellExecute = $false
    $psi.CreateNoWindow = $true

    $proc = [System.Diagnostics.Process]::Start($psi)
    $stdout = $proc.StandardOutput.ReadToEnd()
    $stderr = $proc.StandardError.ReadToEnd()
    $proc.WaitForExit()

    if ($proc.ExitCode -eq 0 -and (Test-Path $outFile)) {
        Write-Host "[OK]   $tName -> $outFile" -ForegroundColor Green
        $results += [PSCustomObject]@{ Target = $tName; Status = "SUCCESS"; Output = $outFile }
    } else {
        $msg = ($stderr + "`n" + $stdout).Trim()
        if ([string]::IsNullOrWhiteSpace($msg)) { $msg = "Exit code: $($proc.ExitCode)" }
        Set-Content -Path $errFile -Value $msg -Encoding utf8
        Write-Host "[FAIL] $tName -> এরর সেভ করা হয়েছে: $errFile" -ForegroundColor Red
        $results += [PSCustomObject]@{ Target = $tName; Status = "FAILED"; Output = $errFile }
    }
}

$hostC = Join-Path $OutDir ($baseName + ".c")
$hostExe = Join-Path $OutDir ($baseName + ".exe")
if (Test-Path $hostC) {
    $cc = Get-Command clang, gcc -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($cc) {
        & $cc.Source $hostC -o $hostExe 2>$null
        if ($LASTEXITCODE -eq 0 -and (Test-Path $hostExe)) {
            Write-Host "[BIN]  host exe -> $hostExe" -ForegroundColor Yellow
        }
    }
}

Write-Host "`n--- সারসংক্ষেপ ---" -ForegroundColor Cyan
$results | Format-Table -AutoSize
