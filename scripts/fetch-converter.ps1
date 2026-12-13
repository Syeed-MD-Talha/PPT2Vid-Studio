$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$vendor = Join-Path $root 'vendor'
New-Item -ItemType Directory -Path $vendor -Force | Out-Null
$msi = Join-Path $vendor 'LibreOffice_26.2.7_Win_x86-64.msi'
$uri = 'https://download.documentfoundation.org/libreoffice/stable/26.2.7/win/x86_64/LibreOffice_26.2.7_Win_x86-64.msi'
if (-not (Test-Path -LiteralPath $msi)) { Invoke-WebRequest -Uri $uri -OutFile "$msi.download" -TimeoutSec 900; Move-Item -LiteralPath "$msi.download" -Destination $msi }
if ((Get-AuthenticodeSignature -LiteralPath $msi).Status -ne 'Valid') { throw 'LibreOffice installer signature failed validation' }
$destination = Join-Path $vendor 'libreoffice'
# Administrative extraction to project-local files. This does not install Office globally.
$process = Start-Process -FilePath msiexec.exe -ArgumentList @('/a', ('"' + $msi + '"'), '/qn', ('TARGETDIR="' + $destination + '"'), '/l*v', ('"' + (Join-Path $vendor 'libreoffice-extract.log') + '"')) -WindowStyle Hidden -Wait -PassThru
if ($process.ExitCode -ne 0) { throw "LibreOffice extraction failed: $($process.ExitCode)" }
Get-ChildItem -LiteralPath $destination -Filter soffice.exe -Recurse | Select-Object -ExpandProperty FullName
