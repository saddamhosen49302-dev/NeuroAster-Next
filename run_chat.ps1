Set-Location "C:\Users\hp\NeuroAster-Next"
$env:OLLAMA_ORIGINS = "*"

$ollamaProc = Get-Process -Name "ollama" -ErrorAction SilentlyContinue
if (-not $ollamaProc) {
    Start-Process "ollama" -ArgumentList "serve" -WindowStyle Hidden
    Start-Sleep -Seconds 2
}

$py = Join-Path $PSScriptRoot ".venv-rag\Scripts\python.exe"
if (-not (Test-Path $py)) { $py = "python" }

Start-Process $py -ArgumentList "aster_server.py" -WindowStyle Minimized
Start-Sleep -Seconds 1
Start-Process (Join-Path $PSScriptRoot "chat.html")
