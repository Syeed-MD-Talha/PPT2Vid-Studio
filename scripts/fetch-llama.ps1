$ErrorActionPreference = 'Stop'
# Stages the pinned llama.cpp CPU server used by the built-in local vision model.
# The model itself (LFM2-VL) is downloaded by the app on first use, not by this script.
$root = Split-Path -Parent $PSScriptRoot
$tag = 'b13171'
$name = "llama-$tag-bin-win-cpu-x64.zip"
$sha256 = '5d91f747a77f5418ba825ec7f6b7a51c31fdbada720a51ad6ba3c3982525fbef'
$uri = "https://github.com/ggml-org/llama.cpp/releases/download/$tag/$name"
$destination = Join-Path $root 'resources\runtime\llama'
$work = Join-Path ([System.IO.Path]::GetTempPath()) ("ppt2vid-llama-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $work -Force | Out-Null
try {
  $zip = Join-Path $work $name
  Invoke-WebRequest -Uri $uri -OutFile $zip -TimeoutSec 600
  $actual = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant()
  if ($actual -ne $sha256) { throw "Checksum mismatch for $name" }
  $extract = Join-Path $work 'x'
  Expand-Archive -LiteralPath $zip -DestinationPath $extract -Force
  if (Test-Path -LiteralPath $destination) { Remove-Item -LiteralPath $destination -Recurse -Force }
  New-Item -ItemType Directory -Path $destination -Force | Out-Null
  # Only the server and its libraries are needed; skip the other command-line tools.
  Get-ChildItem -LiteralPath $extract -Recurse -File | Where-Object {
    $_.Extension -eq '.dll' -or $_.Name -eq 'llama-server.exe' -or $_.Name -match '^LICENSE'
  } | ForEach-Object { Copy-Item -LiteralPath $_.FullName -Destination $destination -Force }
  if (-not (Test-Path -LiteralPath (Join-Path $destination 'llama-server.exe'))) { throw 'llama-server.exe not found in the release archive' }
  @{ tag = $tag; asset = $name; sha256 = $sha256; source = $uri } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $destination 'llama.json') -Encoding utf8
  Write-Output "llama.cpp $tag staged in resources\runtime\llama"
}
finally {
  Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
}
