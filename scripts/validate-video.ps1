param([Parameter(Mandatory=$true)][string]$Path,[double]$ExpectedSeconds=0)
$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$probe=Join-Path $root 'resources\runtime\compositor\ffprobe.exe'
$metadata=(& $probe -v error -show_streams -show_format -of json $Path | ConvertFrom-Json)
if($LASTEXITCODE -ne 0){throw 'ffprobe failed'}
$video=@($metadata.streams | Where-Object codec_type -eq 'video')[0]
$audio=@($metadata.streams | Where-Object codec_type -eq 'audio')[0]
if($video.codec_name -ne 'h264' -or $video.width -ne 1920 -or $video.height -ne 1080 -or $video.r_frame_rate -ne '30/1' -or $video.pix_fmt -ne 'yuv420p'){throw 'Video format failed acceptance'}
if($audio.codec_name -ne 'aac' -or $audio.sample_rate -ne '48000'){throw 'Audio format failed acceptance'}
if($ExpectedSeconds -gt 0 -and [Math]::Abs([double]$metadata.format.duration-$ExpectedSeconds) -gt .2){throw 'Duration exceeded 200ms tolerance'}
& (Join-Path $root 'resources\runtime\compositor\ffmpeg.exe') -v error -i $Path -c:v rawvideo -c:a pcm_s16le -f null -
if($LASTEXITCODE -ne 0){throw 'Full decode failed'}
Write-Output "PASS: H.264 yuv420p 1920x1080 30fps, AAC 48kHz, $($metadata.format.duration)s, full decode."
