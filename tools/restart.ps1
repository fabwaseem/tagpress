# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Waseem Anjum

# Rebuild and restart the development app with its own data folder and test port.
# Stops only the copy built in this folder. Printing is held to Microsoft Print to PDF, files and this computer.
param([switch]$Clean, [switch]$NoBuild)
$root = Split-Path $PSScriptRoot
$exe = Join-Path $root 'src-tauri\target\debug\tagpress.exe'
Get-CimInstance Win32_Process -Filter "Name='tagpress.exe'" | Where-Object ExecutablePath -eq $exe | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }
Start-Sleep -Milliseconds 500
if (-not $NoBuild) {
  Push-Location (Join-Path $root 'src-tauri')
  cargo build --no-default-features 2>&1 | Select-Object -Last 30 | Out-String -Width 200
  $ok = $LASTEXITCODE -eq 0
  Pop-Location
  if (-not $ok) { exit 1 }
}
if (-not $env:TAGPRESS_DATA_DIR) { $env:TAGPRESS_DATA_DIR = Join-Path $root '.fixtures\app' }
if ($Clean -and $env:TAGPRESS_DATA_DIR.StartsWith((Join-Path $root '.fixtures')) -and (Test-Path $env:TAGPRESS_DATA_DIR)) { Remove-Item -Recurse -Force $env:TAGPRESS_DATA_DIR }
$env:TAGPRESS_SAFE_PRINTING = '1'
$env:WEBVIEW2_USER_DATA_FOLDER = Join-Path $root '.fixtures\webview'
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-port=9349 --disable-features=CalculateNativeWinOcclusion'
Start-Process $exe
for ($i = 0; $i -lt 40; $i++) { try { Invoke-RestMethod http://127.0.0.1:9349/json/version | Out-Null; 'ready'; exit 0 } catch { Start-Sleep -Milliseconds 250 } }
'no answer on 9349'; exit 1
