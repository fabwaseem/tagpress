# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Waseem Anjum

# Drives the real development app through the main jobs. Start `pnpm dev` first. Everything lands in .fixtures.
param([string]$Only = '', [switch]$NoBuild)
$root = Split-Path $PSScriptRoot
Set-Location $root
& "$PSScriptRoot\restart.ps1" -Clean -NoBuild:$NoBuild
if ($LASTEXITCODE) { exit 1 }
pnpm playwright test $Only
exit $LASTEXITCODE
