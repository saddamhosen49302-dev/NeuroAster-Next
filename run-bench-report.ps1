$ErrorActionPreference = "SilentlyContinue"
Set-Location "C:\Users\hp\NeuroAster-Next"

# ── Build ──
Write-Host ""
Write-Host "╔══════════════════════════════════════════════════════════════════╗" -ForegroundColor Cyan
Write-Host "║         ASTER BENCHMARK REPORT  —  100 DIMENSIONS                ║" -ForegroundColor Cyan
Write-Host "╚══════════════════════════════════════════════════════════════════╝" -ForegroundColor Cyan
Write-Host ""
Write-Host "  Building asterc..." -ForegroundColor DarkGray
cargo build --release -p asterc 2>&1 | Out-Null
if (-not (Test-Path .\target\release\asterc.exe)) {
    Write-Host "  ✗ asterc build FAILED" -ForegroundColor Red
    return
}
Write-Host "  ✓ asterc ready" -ForegroundColor Green

# ── Category map ──
$categories = [ordered]@{
    "STARTUP OVERHEAD"      = @("empty")
    "ARITHMETIC & LOOPS"    = @("arith_mix","div_mod","mul_acc","squares","cubic","quad_sum","seq_sum","dot_product","mixed_arith","compound_assign","neg_ops","const_fold","modular","mod_pow","fact_iter","power","triangular","loop","empty_loop","range_sum","zero_init","nested_loop")
    "RECURSION"             = @("fib","fib35","fact","deep","mutual","collatz","gcd","isqrt","quad_root_iter")
    "FUNCTION CALLS"        = @("calls","func_chain","small_leaf","many_params","two_swap")
    "CONTROL FLOW & CMP"    = @("ifchain","cmp_chain","cmp_all","bool_shortcircuit","boollogic","complex_cond","nested_if","nested_cond_deep","ternary_simple","early_ret","multi_return","unary_not","alternating","abs_diff")
    "BIT OPERATIONS"        = @("bitops","bit_and_or","bit_shift_loop","xor_swap","popcount","reverse_bits")
    "STRUCTS"               = @("struct","struct_field","nested","method")
    "ENUMS"                 = @("enum_match","guard_match")
    "GENERICS & TRAITS"     = @("generic","generic_multi","trait_dispatch")
    "STRINGS & ARRAYS"      = @("string","strconcat","array")
    "ALGORITHMS & MISC"     = @("primes","binomial","binary_search","max_iter","count_digits","reverse_num","is_palindrome_num","sum_digits","digital_root","count_ones","smallest_divisor","perfect_check","lcm","pow2_check","next_pow2","pell","tribonacci","fibonacci_iter","manhattan","weighted_avg","is_even_test","sign_test","clamp","min3","max3","char_ops","floatops","nested_break")
}

$allBenches = @(Get-ChildItem .\bench -Filter "*.ast" | ForEach-Object { $_.BaseName } | Sort-Object)

# ── Measure ──
function Measure-Exe($exePath, $runs) {
    if (-not (Test-Path $exePath)) { return -1 }
    $times = @()
    for ($i = 0; $i -lt $runs; $i++) {
        $sw = [System.Diagnostics.Stopwatch]::StartNew()
        $proc = Start-Process -FilePath $exePath -NoNewWindow -PassThru `
            -RedirectStandardOutput "$env:TEMP\bench_so.txt" `
            -RedirectStandardError "$env:TEMP\bench_se.txt"
        $done = $proc.WaitForExit(5000)
        $sw.Stop()
        if (-not $done) { try { $proc.Kill() } catch {}; return -1 }
        $times += $sw.Elapsed.TotalMilliseconds
    }
    return ($times | Measure-Object -Average).Average
}

Write-Host "  Compiling & measuring..." -ForegroundColor DarkGray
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
    if (-not (Test-Path $rE)) { cmd /c "rustc -C opt-level=3 .\bench\${b}_r.rs -o `"$rE`" 2>NUL" }

    $a = Measure-Exe $aE 2
    $c = Measure-Exe $cE 2
    $r = Measure-Exe $rE 2
    if ($a -lt 0 -or $c -lt 0 -or $r -lt 0) { $failList += $b; continue }

    $results[$b] = @{
        Aster = $a; C = $c; Rust = $r
        AoC = ($(if ($c -gt 0) { $a / $c } else { 0 }))
        AoR = ($(if ($r -gt 0) { $a / $r } else { 0 }))
    }
}

if ($failList.Count -gt 0) {
    Write-Host "  ⚠ Skipped: $($failList -join ', ')" -ForegroundColor Yellow
}

# ── Report ──
function Get-Bar($ratio, $width) {
    $clamped = [Math]::Max(0, [Math]::Min($ratio, 2.0))
    $blocks = [int][Math]::Round(($clamped / 2.0) * $width)
    if ($blocks -lt 1) { $blocks = 1 }
    return ("█" * $blocks)
}
function Get-Color($ratio) {
    if ($ratio -lt 0.95) { return "Green" }
    if ($ratio -lt 1.10) { return "Yellow" }
    return "Red"
}

$totA = 0.0; $totC = 0.0; $totR = 0.0
$cnt = 0; $faster = 0; $parity = 0; $slower = 0

Write-Host ""
foreach ($cat in $categories.Keys) {
    $catR = @()
    foreach ($b in $categories[$cat]) {
        if ($results.ContainsKey($b)) {
            $catR += [PSCustomObject]@{ Name = $b; Data = $results[$b] }
        }
    }
    if ($catR.Count -eq 0) { continue }

    Write-Host "┌──────────────────────────────────────────────────────────────────────┐" -ForegroundColor Cyan
    Write-Host ("│  {0,-68}│" -f $cat) -ForegroundColor Cyan
    Write-Host "└──────────────────────────────────────────────────────────────────────┘" -ForegroundColor Cyan
    Write-Host ("  {0,-20}  {1,8}  {2,8}  {3,8}  {4,6}  {5}" -f "Benchmark", "Aster", "C", "Rust", "A/C", "Visual") -ForegroundColor White
    Write-Host "  " + ("─" * 74) -ForegroundColor DarkGray

    $catFaster = 0; $catParity = 0; $catSlower = 0
    $catSumA = 0.0; $catSumC = 0.0

    foreach ($row in $catR) {
        $d = $row.Data
        $ratio = [math]::Round($d.AoC, 2)
        $color = Get-Color $d.AoC
        $bar = Get-Bar $d.AoC 12
        Write-Host ("  {0,-20}  {1,6:N1}ms  {2,6:N1}ms  {3,6:N1}ms  {4,5}x  " -f $row.Name, $d.Aster, $d.C, $d.Rust, $ratio) -ForegroundColor $color -NoNewline
        Write-Host $bar -ForegroundColor $color

        $catSumA += $d.Aster; $catSumC += $d.C
        if ($d.AoC -lt 0.95) { $catFaster++; $faster++ }
        elseif ($d.AoC -lt 1.10) { $catParity++; $parity++ }
        else { $catSlower++; $slower++ }
        $totA += $d.Aster; $totC += $d.C; $totR += $d.Rust; $cnt++
    }

    $catRatio = if ($catSumC -gt 0) { [math]::Round($catSumA / $catSumC, 2) } else { 0 }
    $catColor = Get-Color $catRatio
    Write-Host "  " + ("─" * 74) -ForegroundColor DarkGray
    Write-Host ("  {0,-20}  Subtotal A/C = {1}x  |  faster {2} · parity {3} · slower {4}" -f "CATEGORY", $catRatio, $catFaster, $catParity, $catSlower) -ForegroundColor $catColor
    Write-Host ""
}

Write-Host "╔══════════════════════════════════════════════════════════════════════╗" -ForegroundColor Magenta
Write-Host "║                        EXECUTIVE SUMMARY                            ║" -ForegroundColor Magenta
Write-Host "╚══════════════════════════════════════════════════════════════════════╝" -ForegroundColor Magenta
Write-Host ""
Write-Host ("  Benchmarks measured        : {0}" -f $cnt) -ForegroundColor White
Write-Host ("  Total Aster time           : {0,10:N1} ms" -f $totA) -ForegroundColor White
Write-Host ("  Total C time               : {0,10:N1} ms" -f $totC) -ForegroundColor White
Write-Host ("  Total Rust time            : {0,10:N1} ms" -f $totR) -ForegroundColor White
Write-Host ""
$overallAC = if ($totC -gt 0) { $totA / $totC } else { 0 }
$overallAR = if ($totR -gt 0) { $totA / $totR } else { 0 }
Write-Host ("  Aster vs C (aggregate)     : {0:N2}x" -f $overallAC) -ForegroundColor (Get-Color $overallAC)
Write-Host ("  Aster vs Rust (aggregate)  : {0:N2}x" -f $overallAR) -ForegroundColor (Get-Color $overallAR)
Write-Host ""
Write-Host ("  Faster than C  (<0.95x)    : ") -NoNewline -ForegroundColor White
Write-Host "$faster" -ForegroundColor Green
Write-Host ("  Parity with C  (0.95–1.10x): ") -NoNewline -ForegroundColor White
Write-Host "$parity" -ForegroundColor Yellow
Write-Host ("  Slower than C  (>1.10x)    : ") -NoNewline -ForegroundColor White
Write-Host "$slower" -ForegroundColor Red
Write-Host ""

# Cleanup
Get-ChildItem .\bench -Filter "*.exe" | Remove-Item -Force
Get-ChildItem .\bench -Filter "*.log" | Remove-Item -Force
Get-ChildItem .\bench -Filter "*_a.c" | Remove-Item -Force
Get-ChildItem .\bench -Filter "*.pdb" | Remove-Item -Force
Remove-Item "$env:TEMP\bench_so.txt" -EA SilentlyContinue
Remove-Item "$env:TEMP\bench_se.txt" -EA SilentlyContinue
