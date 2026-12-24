param([Parameter(Mandatory=$true)][string]$GameExe,[Parameter(Mandatory=$true)][string]$SceneExe)
$ErrorActionPreference='Stop'
$base=Join-Path ([IO.Path]::GetTempPath()) ('tc-bitset-'+[guid]::NewGuid().ToString('N'))
$package=Join-Path $base 'package'
New-Item -ItemType Directory -Path $package -Force|Out-Null
try{
    $exe=Join-Path $package 'TechCraft-Visual-B.exe'
    $scene=Join-Path $package 'Preparar-Malha.exe'
    $jar=Join-Path $base 'fixture.jar'
    Copy-Item -LiteralPath $GameExe -Destination $exe
    Copy-Item -LiteralPath $SceneExe -Destination $scene
    [IO.File]::WriteAllText($jar,'fixture path/hash only')
    foreach($name in @('Liga-Raiz-Geral.ps1','Jogar-Malha-Bitset-AB.ps1')){Copy-Item -LiteralPath (Join-Path $PSScriptRoot $name) -Destination $package}
    $helper=Join-Path $package 'Jogar-Malha-Bitset-AB.ps1'
    $manifest=@{tipo='previa-geral-29';fonte='e895997412ba2dd98a3b696104aace19d912a416';sha256=(Get-FileHash -LiteralPath $exe).Hash.ToLowerInvariant();sha256_qa=('a'*64);malha_bitset_helper_sha256=(Get-FileHash -LiteralPath $helper).Hash.ToLowerInvariant();malha_preparador_sha256=(Get-FileHash -LiteralPath $scene).Hash.ToLowerInvariant()}
    $manifest|ConvertTo-Json|Set-Content -LiteralPath (Join-Path $package 'previa-manifesto.json') -Encoding utf8
    $env:TECHCRAFT_GERAL_PROVA_ROOT=$package
    $out=@(& pwsh -NoProfile -File $helper -GameExe $exe -SceneExe $scene -JavaJar $jar -ProvarProcesso)
    $status=$LASTEXITCODE;$out|Write-Output
    if($status -ne 0 -or -not ($out -cmatch 'MESH_BITSET_PAIR_PROCESS_OK roots=2 enabled=1 disabled=1 writes=0')){throw 'Real comparator proof failed.'}
    $roots=@(Get-ChildItem -LiteralPath $package -Directory|Where-Object Name -like 'malha-ab-*'|ForEach-Object {Join-Path $_.FullName 'B'})
    if($roots.Count -ne 2){throw 'Expected two independent roots.'}
    $saves=@($roots|ForEach-Object {Get-ChildItem -LiteralPath (Join-Path $_ 'mundos') -Recurse -File -Filter 'mundo.dvxl'})
    if($saves.Count -ne 2 -or (Get-FileHash $saves[0].FullName).Hash -cne (Get-FileHash $saves[1].FullName).Hash){throw 'Save diverged.'}
    if(@($roots|Where-Object {Test-Path -LiteralPath (Join-Path $_ 'qa-mesh-bitset-root.txt')}).Count -ne 1){throw 'Marker must distinguish exactly one root.'}
    Write-Output 'MESH_BITSET_REAL_PAIR_OK roots=2 saves_equal=1 marker=1'
}finally{
    Remove-Item Env:TECHCRAFT_GERAL_PROVA_ROOT -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $base -Force -Recurse
}
