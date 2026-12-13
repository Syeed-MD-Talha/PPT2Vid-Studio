$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$output=Join-Path $root 'resources\notices\native'
New-Item -ItemType Directory -Path $output -Force | Out-Null
$sources=@{
 'kitten-apache-LICENSE.txt'='https://raw.githubusercontent.com/KittenML/KittenTTS/main/LICENSE'
 'espeak-ng-COPYING.txt'='https://raw.githubusercontent.com/espeak-ng/espeak-ng/master/COPYING'
 'node-LICENSE.txt'='https://raw.githubusercontent.com/nodejs/node/v24.20.0/LICENSE'
 'chromium-LICENSE.txt'='https://raw.githubusercontent.com/chromium/chromium/main/LICENSE'
 'ffmpeg-GPLv2.txt'='https://raw.githubusercontent.com/FFmpeg/FFmpeg/n7.1/COPYING.GPLv2'
 'ffmpeg-LGPLv2.1.txt'='https://raw.githubusercontent.com/FFmpeg/FFmpeg/n7.1/COPYING.LGPLv2.1'
}
foreach($entry in $sources.GetEnumerator()){
 $path=Join-Path $output $entry.Key
 try{Invoke-WebRequest -Uri $entry.Value -OutFile $path -TimeoutSec 30;Write-Output "Collected $($entry.Key)"}catch{Write-Warning "Missing notice: $($entry.Key). Resolve before distribution."}
}
Copy-Item -LiteralPath (Join-Path $root 'LICENSES-THIRD-PARTY.md') -Destination (Join-Path $root 'resources\notices\DEPENDENCY_INVENTORY.md') -Force
