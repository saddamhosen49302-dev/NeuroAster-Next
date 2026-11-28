$ErrorActionPreference = "SilentlyContinue"
Set-Location "C:\Users\hp\NeuroAster-Next"

Write-Host ""
Write-Host "╔══════════════════════════════════════════════════════════════════╗" -ForegroundColor Cyan
Write-Host "║    ASTER BENCHMARK v2 - 100 DIMENSIONS (5-run, min, baseline)   ║" -ForegroundColor Cyan
Write-Host "╚══════════════════════════════════════════════════════════════════╝" -ForegroundColor Cyan
Write-Host ""

# Build
Write-Host "  Building asterc..." -ForegroundColor DarkGray
cargo build --release -p asterc 2>&1 | Out-Null
if (-not (Test-Path .\target\release\asterc.exe)) {
    Write-Host "  X asterc build FAILED" -ForegroundColor Red
    return
}
Write-Host "  OK asterc ready" -ForegroundColor Green

$categories = [ordered]@{
    "STARTUP"              = @("empty")
    "ARITHMETIC & LOOPS"   = @("arith_mix","div_mod","mul_acc","squares","cubic","quad_sum","seq_sum","dot_product","mixed_arith","compound_assign","neg_ops","const_fold","modular","mod_pow","fact_iter","power","triangular","loop","empty_loop","range_sum","zero_init","nested_loop")
    "RECURSION"            = @("fib","fib35","fact","deep","mutual","collatz","gcd","isqrt","quad_root_iter")
    "FUNCTION CALLS"       = @("calls","func_chain","small_leaf","many_params","two_swap")
    "CONTROL FLOW"         = @("ifchain","cmp_chain","cmp_all","bool_shortcircuit","boollogic","complex_cond","nested_if","nested_cond_deep","ternary_simple","early_ret","multi_return","unary_not","alternating","abs_diff")
    "BIT OPERATIONS"       = @("bitops","bit_and_or","bit_shift_loop","xor_swap","popcount","reverse_bits")
    "STRUCTS"              = @("struct","struct_field","nested","method")
    "ENUMS"                = @("enum_match","guard_match")
    "GENERICS & TRAITS"    = @("generic","generic_multi","trait_dispatch")
    "STRINGS & ARRAYS"     = @("string","strconcat","array")
    "ALGORITHMS & MISC"    = @("primes","binomial","binary_search","max_iter","count_digits","reverse_num","is_palindrome_num","sum_digits","digital_root","count_ones","smallest_divisor","perfect_check","lcm","pow2_check","next_pow2","pell","tribonacci","fibonacci_iter","manhattan","weighted_avg","is_even_test","sign_test","clamp","min3","max3","char_ops","floatops","nested_break")
}

$allBenches = @(Get-ChildItem .\bench -Filter "*.ast" | ForEach-Object { $_.BaseName } | Sort-Object)

# Measure: 5 runs, discard first (cold), report MIN
function Measure-MinMs($exePath) {
    if (-not (Test-Path $exePath)) { return -1 }
    $times = @()
    for ($i = 0; $i -lt 5; $i++) {
        $sw = [System.Diagnostics.Stopwatch]::StartNew()
        $proc = Start-Process -FilePath $exePath -NoNewWindow -PassThru `
            -RedirectStandardOutput "$env:TEMP\b_so.txt" `
            -RedirectStandardError "$env:TEMP\b_se.txt"
        $done = $proc.WaitForExit(10000)
        $sw.Stop()
        if (-not $done) { try { $proc.Kill() } catch {}; return -1 }
        $times += $sw.Elapsed.TotalMilliseconds
    }
    # Drop index 0, take MIN of remaining 4
    $warm = $times[1..4]
    return ($warm | Measure-Object -Minimum).Minimum
}

Write-Host "  Compiling & measuring (5 runs each)..." -ForegroundColor DarkGray
$results = @{}
$failList = @()

foreach ($b in $allBenches) {
    $astFile = ".\bench\$b.ast"
    $aC = ".\bench\${b}_a.c"
    $aE = ".\bench\${b}_a.exe"
    $cE = ".\bench\${b}_c.exe"
    $rE = ".\bench\${b}_r.exe"

    if (-not (Test-Path $aE)) {
        & .\target\release\asterc.exe $astFile -o $aC 2>$null | Out-Null
        if ($LASTEXITCODE -ne 0) { $failList += $b; continue }
        cmd /c "gcc `"$aC`" -o `"$aE`" -O2 2>NUL"
        if ($LASTEXITCODE -ne 0) { $failList += $b; continue }
    }
    if (-not (Test-Path $cE)) { cmd /c "gcc .\bench\${b}_c.c -o `"$cE`" -O2 2>NUL" }
    $r = -1; if (Test-Path ".\bench\${b}_r.rs") { if (-not (Test-Path $rE)) { cmd /c "rustc -C opt-level=3 .\bench\${b}_r.rs -o `"$rE`" 2>NUL" }; if (Test-Path $rE) { $r = Measure-MinMs $rE } }

    $a = Measure-MinMs $aE
    $c = Measure-MinMs $cE
    # $r already measured above if available
    if ($a -lt 0 -or $c -lt 0) { $failList += $b; continue }; if ($r -lt 0) { $r = 0 }

    $results[$b] = @{ Aster = $a; C = $c; Rust = $r }
    Write-Host ("  [{0,3}/{1}] {2,-22} Aster={3:N1}ms | C={4:N1}ms | Rust={5:N1}ms" -f $results.Count, $allBenches.Count, $b, $a, $c, $r) -ForegroundColor DarkGray
}

if ($failList.Count -gt 0) {
    Write-Host "  Skipped: $($failList -join ', ')" -ForegroundColor Yellow
}

# Extract baselines
$baseA = if ($results.ContainsKey("empty")) { $results["empty"].Aster } else { 0 }
$baseC = if ($results.ContainsKey("empty")) { $results["empty"].C } else { 0 }
$baseR = if ($results.ContainsKey("empty")) { $results["empty"].Rust } else { 0 }
Write-Host ""
Write-Host ("  Baseline (empty): Aster {0:N1}ms | C {1:N1}ms | Rust {2:N1}ms" -f $baseA, $baseC, $baseR) -ForegroundColor DarkCyan
Write-Host ""

function Get-Bar($ratio, $width) {
    $clamped = [Math]::Max(0, [Math]::Min($ratio, 2.0))
    $blocks = [int][Math]::Round(($clamped / 2.0) * $width)
    if ($blocks -lt 1) { $blocks = 1 }
    return ("#" * $blocks)
}
function Get-Color($ratio) {
    if ($ratio -lt 0.95) { return "Green" }
    if ($ratio -lt 1.10) { return "Yellow" }
    return "Red"
}

# CSV for comparison
$csvRows = @()

$totA = 0.0; $totC = 0.0; $totR = 0.0
$adjA = 0.0; $adjC = 0.0; $adjR = 0.0
$cnt = 0; $faster = 0; $parity = 0; $slower = 0

$categorized = [System.Collections.Generic.HashSet[string]]::new()
foreach ($k in $categories.Keys) {
    foreach ($item in $categories[$k]) { [void]$categorized.Add($item) }
}
$uncategorized = @($results.Keys | Where-Object { -not $categorized.Contains($_) } | Sort-Object)
if ($uncategorized.Count -gt 0) {
    $neuralNames = @("nn_mlp_onnx", "cnn_conv2d_f32", "cnn_conv2d_int8", "snn_lif_sim")
    $categories["NEURAL & ONNX"] = @($uncategorized | Where-Object { $neuralNames -contains $_ })
    $uncategorized = @($uncategorized | Where-Object { $neuralNames -notcontains $_ })
    $categories["EXTENDED SUITE"] = $uncategorized
}
foreach ($cat in $categories.Keys) {
    if ($cat -eq "STARTUP") { continue }
    $catR = @()
    foreach ($b in $categories[$cat]) {
        if ($results.ContainsKey($b)) {
            $catR += [PSCustomObject]@{ Name = $b; Data = $results[$b] }
        }
    }
    if ($catR.Count -eq 0) { continue }

    Write-Host "--- $cat ---" -ForegroundColor Cyan
    Write-Host ("  {0,-20}  {1,8}  {2,8}  {3,8}  {4,6}  {5}" -f "Benchmark","Aster","C","Rust","A/C","Vis") -ForegroundColor White
    Write-Host ("  " + ("-" * 70)) -ForegroundColor DarkGray

    $catFaster = 0; $catParity = 0; $catSlower = 0
    $catSumA = 0.0; $catSumC = 0.0

    foreach ($row in $catR) {
        $d = $row.Data
        $ratio = [math]::Round($d.Aster / $d.C, 2)
        $color = Get-Color $ratio
        $bar = Get-Bar $ratio 12
        Write-Host ("  {0,-20}  {1,6:N1}ms  {2,6:N1}ms  {3,6:N1}ms  {4,5}x  " -f $row.Name, $d.Aster, $d.C, $d.Rust, $ratio) -ForegroundColor $color -NoNewline
        Write-Host $bar -ForegroundColor $color

        $csvRows += [PSCustomObject]@{
            Name = $row.Name; Category = $cat
            AsterMs = [math]::Round($d.Aster, 2)
            CMs = [math]::Round($d.C, 2)
            RustMs = [math]::Round($d.Rust, 2)
            AoC = [math]::Round($d.Aster / $d.C, 3)
            BaselineAdj = [math]::Round(($d.Aster - $baseA) / [Math]::Max(($d.C - $baseC), 0.1), 3)
        }

        $catSumA += $d.Aster; $catSumC += $d.C
        if ($ratio -lt 0.95) { $catFaster++; $faster++ }
        elseif ($ratio -lt 1.10) { $catParity++; $parity++ }
        else { $catSlower++; $slower++ }

        $totA += $d.Aster; $totC += $d.C; if ($d.Rust -gt 0) { $totR += $d.Rust }
        $adjA += ($d.Aster - $baseA)
        $adjC += [Math]::Max(($d.C - $baseC), 0.1)
        if ($d.Rust -gt 0) { $adjR += ($d.Rust - $baseR) }
        $cnt++
    }

    $catRatio = if ($catSumC -gt 0) { [math]::Round($catSumA / $catSumC, 2) } else { 0 }
    Write-Host ("  " + ("-" * 70)) -ForegroundColor DarkGray
    Write-Host ("  SUBTOTAL A/C = {0}x | faster {1} parity {2} slower {3}" -f $catRatio, $catFaster, $catParity, $catSlower) -ForegroundColor (Get-Color $catRatio)
    Write-Host ""
}

# Summary
Write-Host "╔══════════════════════════════════════════════════════════════╗" -ForegroundColor Magenta
Write-Host "║                  EXECUTIVE SUMMARY v2                       ║" -ForegroundColor Magenta
Write-Host "╚══════════════════════════════════════════════════════════════╝" -ForegroundColor Magenta
Write-Host ""
Write-Host ("  Benchmarks          : {0}" -f $cnt)
Write-Host ("  Baseline 'empty'    : Aster {0:N1}ms | C {1:N1}ms | Rust {2:N1}ms" -f $baseA, $baseC, $baseR) -ForegroundColor DarkCyan
Write-Host ""
Write-Host ("  RAW aggregate A/C   : {0:N2}x" -f ($totA / $totC)) -ForegroundColor (Get-Color ($totA / $totC))
Write-Host ("  RAW aggregate A/R   : {0:N2}x" -f ($totA / $totR)) -ForegroundColor (Get-Color ($totA / $totR))
Write-Host ("  ADJ aggregate A/C   : {0:N2}x  (baseline subtracted)" -f ($adjA / $adjC)) -ForegroundColor (Get-Color ($adjA / $adjC))
Write-Host ("  ADJ aggregate A/R   : {0:N2}x  (baseline subtracted)" -f ($adjA / $adjR)) -ForegroundColor (Get-Color ($adjA / $adjR))
Write-Host ""
Write-Host ("  Faster than C  (<0.95x)    : {0}" -f $faster) -ForegroundColor Green
Write-Host ("  Parity with C  (0.95-1.10x): {0}" -f $parity) -ForegroundColor Yellow
Write-Host ("  Slower than C  (>1.10x)    : {0}" -f $slower) -ForegroundColor Red
Write-Host ""

# Top 10 worst offenders (by baseline-adjusted A/C)
Write-Host "=== TOP 10 WORST (by A/C, excluding <60ms noise floor) ===" -ForegroundColor Red
$csvRows | Where-Object { $_.AsterMs -gt 60 } |
    Sort-Object AoC -Descending | Select-Object -First 10 |
    Format-Table Name, AsterMs, CMs, RustMs, AoC, BaselineAdj -AutoSize

# CSV save
$csvPath = ".\bench-results-v2-$(Get-Date -Format 'yyyyMMdd-HHmmss').csv"
$csvRows | Export-Csv -Path $csvPath -NoTypeInformation
Write-Host ""
Write-Host "  CSV saved: $csvPath" -ForegroundColor Green

# Cleanup
Get-ChildItem .\bench -Filter "*.exe" | Remove-Item -Force
Get-ChildItem .\bench -Filter "*_a.c" | Remove-Item -Force
Remove-Item "$env:TEMP\b_so.txt","$env:TEMP\b_se.txt" -EA SilentlyContinue

