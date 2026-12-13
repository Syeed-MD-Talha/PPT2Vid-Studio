$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$runtime=Join-Path $root 'resources\runtime'
New-Item -ItemType Directory -Path $runtime -Force | Out-Null
Copy-Item -LiteralPath (Get-Command node.exe).Source -Destination (Join-Path $runtime 'node.exe') -Force
$poppler=Split-Path -Parent (Get-Command pdftoppm.exe).Source
Get-ChildItem -LiteralPath $poppler -File | Where-Object { $_.Extension -eq '.dll' -or $_.Name -in @('pdftoppm.exe','pdfinfo.exe','pdftotext.exe') } | ForEach-Object { Copy-Item -LiteralPath $_.FullName -Destination $runtime -Force }
$compositor=Join-Path $root 'node_modules\@remotion\compositor-win32-x64-msvc'
New-Item -ItemType Directory -Path (Join-Path $runtime 'compositor') -Force | Out-Null
Get-ChildItem -LiteralPath $compositor -File | ForEach-Object { Copy-Item -LiteralPath $_.FullName -Destination (Join-Path $runtime 'compositor') -Force }
if (-not (Test-Path -LiteralPath (Join-Path $runtime 'chrome\chrome-headless-shell.exe'))) { node (Join-Path $PSScriptRoot 'prepare-browser.mjs'); if($LASTEXITCODE -ne 0){throw 'Browser setup failed'} }
if (-not (Test-Path -LiteralPath (Join-Path $runtime 'llama\llama-server.exe'))) { & (Join-Path $PSScriptRoot 'fetch-llama.ps1'); if(-not (Test-Path -LiteralPath (Join-Path $runtime 'llama\llama-server.exe'))){throw 'Built-in local engine setup failed'} }
$nativeEncoder=(Get-Command ffmpeg.exe -ErrorAction Stop).Source
$encoderInfo=(& $nativeEncoder -version 2>&1 | Out-String)
if ($encoderInfo -notmatch '--enable-libass' -or $encoderInfo -notmatch '--enable-libx264') { throw 'A full FFmpeg build with libass and libx264 is required for native slide rendering.' }
Copy-Item -LiteralPath $nativeEncoder -Destination (Join-Path $runtime 'flat-ffmpeg.exe') -Force
$license=Join-Path (Split-Path -Parent (Split-Path -Parent $nativeEncoder)) 'LICENSE'
if (-not (Test-Path -LiteralPath $license)) { throw 'Full FFmpeg license is missing.' }
Copy-Item -LiteralPath $license -Destination (Join-Path $root 'resources\notices\native\ffmpeg-native-LICENSE.txt') -Force
@{ version=($encoderInfo -split "`r?`n")[0];sha256=(Get-FileHash -LiteralPath $nativeEncoder -Algorithm SHA256).Hash;source='https://www.gyan.dev/ffmpeg/builds/';purpose='Native slide rendering with libass subtitles; separate from the Remotion compositor build' } | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $runtime 'flat-ffmpeg.json') -Encoding utf8
Write-Output 'Private Node, native FFmpeg, Poppler, compositor and Chrome runtime staged.'
