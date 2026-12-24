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
    foreach($name in @('Liga-Raiz-Geral.ps1','Jogar-Malha-Bitset-AB.ps1','Jogar-Malha-AB.ps1')){Copy-Item -LiteralPath (Join-Path $PSScriptRoot $name) -Destination $package}
    $helper=Join-Path $package 'Jogar-Malha-Bitset-AB.ps1'
    $manifest=@{tipo='previa-geral-31';fonte='c3d78381aeb59c14f17620597380d288a19f51f8';qa_mesh_bitset_ab=$true;malha_helper_sha256=(Get-FileHash -LiteralPath (Join-Path $package 'Jogar-Malha-AB.ps1')).Hash.ToLowerInvariant();sha256=(Get-FileHash -LiteralPath $exe).Hash.ToLowerInvariant();sha256_qa=('a'*64);malha_bitset_helper_sha256=(Get-FileHash -LiteralPath $helper).Hash.ToLowerInvariant();malha_preparador_sha256=(Get-FileHash -LiteralPath $scene).Hash.ToLowerInvariant()}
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
    . (Join-Path $package 'Liga-Raiz-Geral.ps1')
    $enabled=@($roots|Where-Object {Test-Path -LiteralPath (Join-Path $_ 'qa-mesh-bitset-root.txt')})[0]
    $other=@($roots|Where-Object {$_ -cne $enabled})[0]
    $before=Geral-WorldSnapshot $enabled
    $env:TECHCRAFT_JAVA_REF=$jar
    $env:TECHCRAFT_UPDATE_URL='off'
    $env:TECHCRAFT_QA_MALHA_AB_ROOT=$enabled
    $env:TECHCRAFT_QA_MALHA_AB_MODE='B'
    foreach($f in @('TECHCRAFT_MALHA_PARCIAL','TECHCRAFT_ENTITY_FACE_ARRAY','TECHCRAFT_PERF_HUD_EXATO','TECHCRAFT_PERF_VISIBLE_QUEUE','TECHCRAFT_PERF_FRUSTUM_MASK')){Set-Item -Path ('Env:'+$f) -Value '1'}
    Set-GeralLaunchRoot $package $exe $enabled 'M-B'
    $mark=Join-Path $enabled 'qa-mesh-bitset-root.txt'
    $markerBytes=[IO.File]::ReadAllBytes($mark)
    function Reject-Bitset([string]$label){
        $p=Start-Process -FilePath $exe -WorkingDirectory $enabled -ArgumentList '--techcraft-launch-root-check' -Wait -PassThru -RedirectStandardOutput (Join-Path $base "$label-out") -RedirectStandardError (Join-Path $base "$label-err")
        if($p.ExitCode -eq 0){throw "Accepted invalid scope: $label"}
        if((Geral-WorldSnapshot $enabled) -cne $before -or (Test-Path -LiteralPath (Join-Path $enabled 'jogo.log'))){throw "Invalid scope wrote: $label"}
    }
    $env:TECHCRAFT_QA_MESH_BITSET='1'
    $env:TECHCRAFT_QA_MESH_BITSET_ROOT=$other
    Reject-Bitset 'foreign-root'
    $env:TECHCRAFT_QA_MESH_BITSET_ROOT=$enabled
    Remove-Item -LiteralPath $mark
    Reject-Bitset 'missing-marker'
    [IO.File]::WriteAllBytes($mark,$markerBytes)
    Remove-Item Env:TECHCRAFT_QA_MESH_BITSET_ROOT
    Reject-Bitset 'half-pair'
    $env:TECHCRAFT_QA_MESH_BITSET_ROOT=$enabled
    $manifestPath=Join-Path $package 'previa-manifesto.json'
    $originalManifest=[IO.File]::ReadAllBytes($manifestPath)
    $manifest.Remove('qa_mesh_bitset_ab');$manifest.Remove('malha_bitset_helper_sha256')
    $manifest|ConvertTo-Json|Set-Content -LiteralPath $manifestPath -Encoding utf8
    Reject-Bitset 'missing-capability'
    [IO.File]::WriteAllBytes($manifestPath,$originalManifest)
    Clear-GeralLaunchRoot
    Reject-Bitset 'no-binding'
    Write-Output 'MESH_BITSET_REAL_NEGATIVE_OK rejected=5 writes=0'
    $legacy=@(& pwsh -NoProfile -File (Join-Path $package 'Jogar-Malha-AB.ps1') -GameExe $exe -SceneExe $scene -JavaJar $jar -ProvarProcesso)
    $legacyStatus=$LASTEXITCODE;$legacy|Write-Output
    if($legacyStatus -ne 0 -or -not($legacy -cmatch 'GENERAL_LAUNCH_ENTRY_M_OK modes=2') -or ($legacy -cmatch 'MESH_BITSET_SCOPE_OK enabled=1') -or ([regex]::Matches(($legacy -join "`n"),'MESH_BITSET_SCOPE_OK enabled=0').Count -ne 2)){throw 'Legacy M-A/B changed.'}
    if((Geral-WorldSnapshot $enabled) -cne $before){throw 'Legacy pair touched bitset root.'}
    Write-Output 'GERAL31_BITSET_LEGACY_M_OK A=0 B=0 source_unchanged=1'

    Write-Output 'MESH_BITSET_REAL_PAIR_OK roots=2 saves_equal=1 marker=1'
}finally{
    Remove-Item Env:TECHCRAFT_GERAL_PROVA_ROOT -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $base -Force -Recurse
}
