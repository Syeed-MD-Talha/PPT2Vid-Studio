$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$destination = Join-Path $root 'resources\models\mini'
New-Item -ItemType Directory -Path $destination -Force | Out-Null
$revision = 'c02725660cea441db4c383af69f1f26f5cd00947'
$expected = @{
  'config.json' = '6b160bc9b19e24ecb21e84bc14f8a7da21fdf47ec72d42450bc5cf514b61804a'
  'kitten_tts_mini_v0_8.onnx' = '0f5bbae4fc4800c98dbc544a87ecfa79510de2fb8222db30d12e5bfe9177df91'
  'voices.npz' = '40ad2638952b77b7b2f30127e2608e169fc69dd256b53bd8aaa3409a33193c42'
}
foreach ($name in @('config.json','kitten_tts_mini_v0_8.onnx','voices.npz')) {
  $path = Join-Path $destination $name
  if (-not (Test-Path -LiteralPath $path)) {
    Invoke-WebRequest -Uri "https://huggingface.co/KittenML/kitten-tts-mini-0.8/resolve/$revision/$name" -OutFile "$path.download" -TimeoutSec 300
    Move-Item -LiteralPath "$path.download" -Destination $path -Force
  }
  $actual = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
  if ($expected.ContainsKey($name) -and $actual -ne $expected[$name]) { throw "Checksum mismatch for $name" }
  $expected[$name] = $actual
}
@{ model='KittenML/kitten-tts-mini-0.8'; revision=$revision; sha256=$expected } | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $destination 'manifest.json') -Encoding utf8
Write-Output 'Mini model downloaded and SHA-256 verified.'
