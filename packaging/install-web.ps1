# One-line install: irm https://raw.githubusercontent.com/farrashaykar/AnywhereMCP/main/packaging/install-web.ps1 | iex
# rollback: set AMCP_ACTION=rollback before invoking
$ErrorActionPreference = "Stop"
$Action = "install"
if ($env:AMCP_ACTION) { $Action = $env:AMCP_ACTION }
$repo = "farrashaykar/AnywhereMCP"
$dest = Join-Path $env:LOCALAPPDATA "anywheremcp\bin"
$target = Join-Path $dest "anywheremcp.exe"
$previous = Join-Path $dest "anywheremcp.previous.exe"

if ($Action -eq "rollback") {
  if (-not (Test-Path $previous)) { throw "Nothing to roll back." }
  Copy-Item $previous $target -Force
  & $target --version
  exit 0
}

$base = $env:AMCP_RELEASE_BASE
if (-not $base) { $base = "https://github.com/$repo/releases/latest/download" }
$version = $env:AMCP_VERSION
if (-not $version) {
  $version = (Invoke-RestMethod "https://api.github.com/repos/$repo/releases/latest").tag_name -replace '^v', ''
}
$asset = "AnywhereMCP-$version-windows-x86_64.exe"
$tmp = Join-Path ([System.IO.Path]::GetTempPath()) ([System.Guid]::NewGuid().ToString())
New-Item -ItemType Directory -Path $tmp | Out-Null
Invoke-WebRequest "$base/$asset" -OutFile (Join-Path $tmp $asset)
Invoke-WebRequest "$base/AnywhereMCP-$version-SHA256SUMS.txt" -OutFile (Join-Path $tmp "SHA256SUMS.txt")
$line = Get-Content (Join-Path $tmp "SHA256SUMS.txt") | Where-Object { $_ -match ("  " + [regex]::Escape($asset) + "$") }
if (-not $line) { throw "Asset missing from SHA256SUMS." }
$hash = (Get-FileHash (Join-Path $tmp $asset) -Algorithm SHA256).Hash.ToLower()
if ($line.Split(" ")[0] -ne $hash) { throw "Checksum verification failed." }
New-Item -ItemType Directory -Force -Path $dest | Out-Null
if (Test-Path $target) { Copy-Item $target $previous -Force }
Copy-Item (Join-Path $tmp $asset) $target -Force
& $target --version
$userPath = [Environment]::GetEnvironmentVariable("Path", "User")
if ($userPath -notlike "*$dest*") {
  [Environment]::SetEnvironmentVariable("Path", "$userPath;$dest", "User")
}
Write-Host "Installed $target and added it to the user PATH. Open a new terminal to use anywheremcp."
Remove-Item $tmp -Recurse -Force
