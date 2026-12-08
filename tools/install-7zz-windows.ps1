$ErrorActionPreference = 'Stop'

$root = Split-Path -Parent $PSScriptRoot
$match = Select-String -Path (Join-Path $root 'Containerfile') -Pattern '^ARG SEVENZ_VERSION=(.+)$'
if (-not $match) { throw 'SEVENZ_VERSION not found in Containerfile' }
$version = $match.Matches[0].Groups[1].Value.Trim()
$asset = '7z' + ($version -replace '\.', '') + '-x64.exe'

$tmp = Join-Path $env:RUNNER_TEMP $asset
Invoke-WebRequest -Uri "https://github.com/ip7z/7zip/releases/download/$version/$asset" -OutFile $tmp

$queried = (& gh api "repos/ip7z/7zip/releases/tags/$version" --jq ".assets[] | select(.name == `"$asset`") | .digest") -join ''
$expected = ($queried -replace '^sha256:', '').Trim()
if ($expected -notmatch '^[0-9a-fA-F]{64}$') { throw "no valid digest published for $asset" }
$actual = (Get-FileHash -Algorithm SHA256 -LiteralPath $tmp).Hash.ToLowerInvariant()
if ($actual -ne $expected.ToLowerInvariant()) {
    throw "digest mismatch for ${asset}: expected $expected, got $actual"
}

$installer = Join-Path $env:RUNNER_TEMP '7zip-installer.exe'
Move-Item -LiteralPath $tmp -Destination $installer -Force
$process = Start-Process -FilePath $installer -ArgumentList '/S' -Wait -PassThru
if ($process.ExitCode -ne 0) { throw "7-Zip installer exited with $($process.ExitCode)" }

$installDir = Join-Path $env:ProgramFiles '7-Zip'
$binary = Join-Path $installDir '7z.exe'
if (-not (Test-Path -LiteralPath $binary)) { throw "7z.exe not found at $binary" }
if ($env:GITHUB_PATH) { Add-Content -LiteralPath $env:GITHUB_PATH -Value $installDir }
& $binary i | Select-String -SimpleMatch '7-Zip' | Select-Object -First 1
