$ErrorActionPreference='Stop'
$root=Split-Path -Parent $PSScriptRoot
$output=Join-Path $root 'resources\notices\rust'
New-Item -ItemType Directory -Path $output -Force | Out-Null
$metadata=(& cargo metadata --offline --locked --format-version 1 --filter-platform x86_64-pc-windows-msvc | ConvertFrom-Json)
if($LASTEXITCODE -ne 0){throw 'Cargo metadata failed'}
$inventory=@()
foreach($package in $metadata.packages){
 $inventory+=@{name=$package.name;version=$package.version;license=$package.license;repository=$package.repository}
 $folder=Split-Path -Parent $package.manifest_path
 $destination=Join-Path $output ($package.name+'-'+$package.version)
 New-Item -ItemType Directory -Path $destination -Force | Out-Null
 Get-ChildItem -LiteralPath $folder -File | Where-Object {$_.Name -match '^(LICENSE|COPYING|NOTICE|COPYRIGHT)'} | ForEach-Object {Copy-Item -LiteralPath $_.FullName -Destination $destination -Force}
}
$inventory | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $root 'resources\notices\rust-dependencies.json') -Encoding utf8
Write-Output "Inventoried $($inventory.Count) Cargo packages. Audit remains required before distribution."
