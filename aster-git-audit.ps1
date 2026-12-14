param(
    [string]$ReportPath = ".\git-audit-report.txt"
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

if (-not (Test-Path ".git")) {
    Write-Error "No .git repository found in $(Get-Location)"
    exit 1
}

$lines = New-Object System.Collections.Generic.List[string]
function Add-Section {
    param([string]$Title, [string[]]$Body)
    $lines.Add("============================================================")
    $lines.Add($Title)
    $lines.Add("============================================================")
    foreach ($b in $Body) { $lines.Add($b) }
    $lines.Add("")
}

# 1. Branch, Remotes & Sync Status
$branch = git rev-parse --abbrev-ref HEAD
$headCommit = git log -1 --oneline
$statusShort = git status --short
Add-Section "1. REPO & WORKING TREE STATUS" @(
    "Active Branch : $branch",
    "Latest Commit : $headCommit",
    "--- Uncommitted / Untracked Changes ---",
    $(if ($statusShort) { $statusShort } else { "Clean working tree (no uncommitted changes)." })
)

# 2. Recent Commit History (Last 25)
$recentCommits = git log -n 25 --pretty=format:"%h | %ad | %s" --date=short
Add-Section "2. RECENT 25 COMMITS" $recentCommits

# 3. Module-wise Work & File Distribution
$trackedFiles = git ls-files
$topDirs = $trackedFiles | ForEach-Object {
    if ($_ -match "^([^/]+)/") { $matches[1] } else { "[root]" }
} | Group-Object | Sort-Object Count -Descending | ForEach-Object {
    "{0,-25} : {1} files" -f $_.Name, $_.Count
}
Add-Section "3. MODULE / DIRECTORY WORK DISTRIBUTION" $topDirs

# 4. Uncommitted Diff Summary
$diffStat = git diff --stat
Add-Section "4. UNCOMMITTED DIFF SUMMARY" $(if ($diffStat) { $diffStat } else { @("No unstaged diff.") })

# 5. Incomplete Markers / Potential Issues (TODO, FIXME, panic!, todo!, unimplemented!)
$markers = git grep -nE "TODO|FIXME|todo!|unimplemented!|panic!\(" -- ":!*.md" ":!*.txt" ":!*.json" 2>$null
if (-not $markers) { $markers = @("No TODO/FIXME/panic! markers found.") }
Add-Section "5. CODE MARKERS & POTENTIAL RISK SPOTS (First 80)" ($markers | Select-Object -First 80)

# 6. Branch & Stash Check
$branches = git branch -vv
$stashes = git stash list
Add-Section "6. BRANCHES & STASHES" @(
    "--- Branches ---",
    $branches,
    "--- Stashes ---",
    $(if ($stashes) { $stashes } else { "No stashes." })
)

$lines | Set-Content -Path $ReportPath -Encoding UTF8
Write-Host "Git audit complete -> $ReportPath" -ForegroundColor Green
Get-Content -Path $ReportPath -TotalCount 65
