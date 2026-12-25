param([Parameter(Mandatory=$true)][string]$GameExe,[Parameter(Mandatory=$true)][string]$SceneExe)
$ErrorActionPreference='Stop'
$base=Join-Path ([IO.Path]::GetTempPath()) ('tc-map-'+[guid]::NewGuid().ToString('N'))
$package=Join-Path $base 'package'
New-Item -ItemType Directory -Path $package -Force|Out-Null
try{
    $exe=Join-Path $package 'TechCraft-Visual-B.exe'
    $scene=Join-Path $package 'Preparar-Malha.exe'
    $jar=Join-Path $base 'fixture.jar'
    Copy-Item -LiteralPath $GameExe -Destination $exe
    Copy-Item -LiteralPath $SceneExe -Destination $scene
    [IO.File]::WriteAllText($jar,'fixture path/hash only')
    foreach($name in @('Liga-Raiz-Geral.ps1','Jogar-Malha-Mapa-AB.ps1','Jogar-Malha-AB.ps1','Jogar-Malha-Bitset-AB.ps1')){Copy-Item -LiteralPath (Join-Path $PSScriptRoot $name) -Destination $package}
    $helper=Join-Path $package 'Jogar-Malha-Mapa-AB.ps1'
    $manifest=@{tipo='previa-geral-37';fonte=$env:GITHUB_SHA;qa_connectivity_map_ab=$true;malha_helper_sha256=(Get-FileHash -LiteralPath (Join-Path $package 'Jogar-Malha-AB.ps1')).Hash.ToLowerInvariant();sha256=(Get-FileHash -LiteralPath $exe).Hash.ToLowerInvariant();malha_map_helper_sha256=(Get-FileHash -LiteralPath $helper).Hash.ToLowerInvariant();malha_preparador_sha256=(Get-FileHash -LiteralPath $scene).Hash.ToLowerInvariant()}
    if($manifest.fonte -notmatch '^[0-9a-f]{40}
    $manifest|ConvertTo-Json|Set-Content -LiteralPath (Join-Path $package 'previa-manifesto.json') -Encoding utf8
    $env:TECHCRAFT_GERAL_PROVA_ROOT=$package
    $out=@(& pwsh -NoProfile -File $helper -GameExe $exe -SceneExe $scene -JavaJar $jar -ProvarProcesso)
    $status=$LASTEXITCODE;$out|Write-Output
    if($status -ne 0 -or -not ($out -cmatch 'CONNECTIVITY_MAP_PAIR_PROCESS_OK roots=2 enabled=1 disabled=1 writes=0')){throw 'Real comparator proof failed.'}
    $roots=@(Get-ChildItem -LiteralPath $package -Directory|Where-Object Name -like 'malha-ab-*'|ForEach-Object {Join-Path $_.FullName 'B'})
    if($roots.Count -ne 2){throw 'Expected two independent roots.'}
    $saves=@($roots|ForEach-Object {Get-ChildItem -LiteralPath (Join-Path $_ 'mundos') -Recurse -File -Filter 'mundo.dvxl'})
    if($saves.Count -ne 2 -or (Get-FileHash $saves[0].FullName).Hash -cne (Get-FileHash $saves[1].FullName).Hash){throw 'Save diverged.'}
    if(@($roots|Where-Object {Test-Path -LiteralPath (Join-Path $_ 'qa-connectivity-map-root.txt')}).Count -ne 1){throw 'Marker must distinguish exactly one root.'}
    . (Join-Path $package 'Liga-Raiz-Geral.ps1')
    $enabled=@($roots|Where-Object {Test-Path -LiteralPath (Join-Path $_ 'qa-connectivity-map-root.txt')})[0]
    $other=@($roots|Where-Object {$_ -cne $enabled})[0]
    $before=Geral-WorldSnapshot $enabled
    $env:TECHCRAFT_JAVA_REF=$jar
    $env:TECHCRAFT_UPDATE_URL='off'
    $env:TECHCRAFT_QA_MALHA_AB_ROOT=$enabled
    $env:TECHCRAFT_QA_MALHA_AB_MODE='B'
    foreach($f in @('TECHCRAFT_MALHA_PARCIAL','TECHCRAFT_ENTITY_FACE_ARRAY','TECHCRAFT_PERF_HUD_EXATO','TECHCRAFT_PERF_VISIBLE_QUEUE','TECHCRAFT_PERF_FRUSTUM_MASK')){Set-Item -Path ('Env:'+$f) -Value '1'}
    Set-GeralLaunchRoot $package $exe $enabled 'M-B'
    $mark=Join-Path $enabled 'qa-connectivity-map-root.txt'
    $markerBytes=[IO.File]::ReadAllBytes($mark)
    function Reject-Map([string]$label){
        $p=Start-Process -FilePath $exe -WorkingDirectory $enabled -ArgumentList '--techcraft-launch-root-check' -Wait -PassThru -RedirectStandardOutput (Join-Path $base "$label-out") -RedirectStandardError (Join-Path $base "$label-err")
        if($p.ExitCode -eq 0){throw "Accepted invalid scope: $label"}
        if((Geral-WorldSnapshot $enabled) -cne $before -or (Test-Path -LiteralPath (Join-Path $enabled 'jogo.log'))){throw "Invalid scope wrote: $label"}
    }
    $env:TECHCRAFT_QA_CONNECTIVITY_MAP='1'
    $env:TECHCRAFT_QA_CONNECTIVITY_MAP_ROOT=$other
    Reject-Map 'foreign-root'
    $env:TECHCRAFT_QA_CONNECTIVITY_MAP_ROOT=$enabled
    Remove-Item -LiteralPath $mark
    Reject-Map 'missing-marker'
    [IO.File]::WriteAllBytes($mark,$markerBytes)
    Remove-Item Env:TECHCRAFT_QA_CONNECTIVITY_MAP_ROOT
    Reject-Map 'half-pair'
    $env:TECHCRAFT_QA_CONNECTIVITY_MAP_ROOT=$enabled
    $env:TECHCRAFT_QA_MESH_BITSET='1'
    $env:TECHCRAFT_QA_MESH_BITSET_ROOT=$enabled
    $bitsetMarker=Join-Path $enabled 'qa-mesh-bitset-root.txt'
    [IO.File]::WriteAllText($bitsetMarker,"TECHCRAFT QA MESH BITSET ROOT 1`n",[Text.UTF8Encoding]::new($false))
    Reject-Map 'mutual-active'
    Remove-Item -LiteralPath $bitsetMarker
    Remove-Item Env:TECHCRAFT_QA_MESH_BITSET,Env:TECHCRAFT_QA_MESH_BITSET_ROOT
    $manifestPath=Join-Path $package 'previa-manifesto.json'
    $originalManifest=[IO.File]::ReadAllBytes($manifestPath)
    $manifest.Remove('qa_connectivity_map_ab');$manifest.Remove('malha_map_helper_sha256')
    $manifest|ConvertTo-Json|Set-Content -LiteralPath $manifestPath -Encoding utf8
    Reject-Map 'missing-capability'
    [IO.File]::WriteAllBytes($manifestPath,$originalManifest)
    Clear-GeralLaunchRoot
    Reject-Map 'no-binding'
    Write-Output 'CONNECTIVITY_MAP_REAL_NEGATIVE_OK rejected=6 writes=0'
    # The legacy extra profile retains its prior dual G31 identity,
    # rather than adding that capability to a G37 dedicated manifest.
    $legacyManifest=@{tipo='previa-geral-31';fonte=$env:GITHUB_SHA;qa_mesh_bitset_ab=$true;malha_bitset_helper_sha256=(Get-FileHash -LiteralPath (Join-Path $package 'Jogar-Malha-Bitset-AB.ps1')).Hash.ToLowerInvariant();malha_helper_sha256=(Get-FileHash -LiteralPath (Join-Path $package 'Jogar-Malha-AB.ps1')).Hash.ToLowerInvariant();sha256=(Get-FileHash -LiteralPath $exe).Hash.ToLowerInvariant();sha256_qa=('a'*64);malha_preparador_sha256=(Get-FileHash -LiteralPath $scene).Hash.ToLowerInvariant()}
    $legacyManifest|ConvertTo-Json|Set-Content -LiteralPath (Join-Path $package 'previa-manifesto.json') -Encoding utf8
    $legacy=@(& pwsh -NoProfile -File (Join-Path $package 'Jogar-Malha-AB.ps1') -GameExe $exe -SceneExe $scene -JavaJar $jar -ProvarProcesso)
    $legacyStatus=$LASTEXITCODE;$legacy|Write-Output
    if($legacyStatus -ne 0 -or -not($legacy -cmatch 'GENERAL_LAUNCH_ENTRY_M_OK modes=2') -or ($legacy -cmatch 'CONNECTIVITY_MAP_SCOPE_OK enabled=1') -or ([regex]::Matches(($legacy -join "`n"),'CONNECTIVITY_MAP_SCOPE_OK enabled=0').Count -ne 2)){throw 'Legacy M-A/B changed.'}
    if((Geral-WorldSnapshot $enabled) -cne $before){throw 'Legacy pair touched map root.'}
    Write-Output 'GERAL31_CONNECTIVITY_MAP_LEGACY_M_OK A=0 B=0 source_unchanged=1'
    $bitset=@(& pwsh -NoProfile -File (Join-Path $package 'Jogar-Malha-Bitset-AB.ps1') -GameExe $exe -SceneExe $scene -JavaJar $jar -ProvarProcesso)
    $bitStatus=$LASTEXITCODE;$bitset|Write-Output
    if($bitStatus -ne 0 -or -not($bitset -cmatch 'MESH_BITSET_PAIR_PROCESS_OK roots=2 enabled=1 disabled=1 writes=0') -or ($bitset -cmatch 'CONNECTIVITY_MAP_SCOPE_OK enabled=1') -or ([regex]::Matches(($bitset -join "`n"),'CONNECTIVITY_MAP_SCOPE_OK enabled=0').Count -ne 2)){throw 'Existing B comparator changed.'}
    Write-Output 'GERAL31_CONNECTIVITY_MAP_LEGACY_B_OK bitset_pair=1 map_off=2'

    Write-Output 'CONNECTIVITY_MAP_REAL_PAIR_OK roots=2 saves_equal=1 marker=1'
}finally{
    Remove-Item Env:TECHCRAFT_GERAL_PROVA_ROOT -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $base -Force -Recurse
}
){throw 'Exact QA commit identity required.'}
    $manifest|ConvertTo-Json|Set-Content -LiteralPath (Join-Path $package 'previa-manifesto.json') -Encoding utf8
    $env:TECHCRAFT_GERAL_PROVA_ROOT=$package
    $out=@(& pwsh -NoProfile -File $helper -GameExe $exe -SceneExe $scene -JavaJar $jar -ProvarProcesso)
    $status=$LASTEXITCODE;$out|Write-Output
    if($status -ne 0 -or -not ($out -cmatch 'CONNECTIVITY_MAP_PAIR_PROCESS_OK roots=2 enabled=1 disabled=1 writes=0')){throw 'Real comparator proof failed.'}
    $roots=@(Get-ChildItem -LiteralPath $package -Directory|Where-Object Name -like 'malha-ab-*'|ForEach-Object {Join-Path $_.FullName 'B'})
    if($roots.Count -ne 2){throw 'Expected two independent roots.'}
    $saves=@($roots|ForEach-Object {Get-ChildItem -LiteralPath (Join-Path $_ 'mundos') -Recurse -File -Filter 'mundo.dvxl'})
    if($saves.Count -ne 2 -or (Get-FileHash $saves[0].FullName).Hash -cne (Get-FileHash $saves[1].FullName).Hash){throw 'Save diverged.'}
    if(@($roots|Where-Object {Test-Path -LiteralPath (Join-Path $_ 'qa-connectivity-map-root.txt')}).Count -ne 1){throw 'Marker must distinguish exactly one root.'}
    . (Join-Path $package 'Liga-Raiz-Geral.ps1')
    $enabled=@($roots|Where-Object {Test-Path -LiteralPath (Join-Path $_ 'qa-connectivity-map-root.txt')})[0]
    $other=@($roots|Where-Object {$_ -cne $enabled})[0]
    $before=Geral-WorldSnapshot $enabled
    $env:TECHCRAFT_JAVA_REF=$jar
    $env:TECHCRAFT_UPDATE_URL='off'
    $env:TECHCRAFT_QA_MALHA_AB_ROOT=$enabled
    $env:TECHCRAFT_QA_MALHA_AB_MODE='B'
    foreach($f in @('TECHCRAFT_MALHA_PARCIAL','TECHCRAFT_ENTITY_FACE_ARRAY','TECHCRAFT_PERF_HUD_EXATO','TECHCRAFT_PERF_VISIBLE_QUEUE','TECHCRAFT_PERF_FRUSTUM_MASK')){Set-Item -Path ('Env:'+$f) -Value '1'}
    Set-GeralLaunchRoot $package $exe $enabled 'M-B'
    $mark=Join-Path $enabled 'qa-connectivity-map-root.txt'
    $markerBytes=[IO.File]::ReadAllBytes($mark)
    function Reject-Map([string]$label){
        $p=Start-Process -FilePath $exe -WorkingDirectory $enabled -ArgumentList '--techcraft-launch-root-check' -Wait -PassThru -RedirectStandardOutput (Join-Path $base "$label-out") -RedirectStandardError (Join-Path $base "$label-err")
        if($p.ExitCode -eq 0){throw "Accepted invalid scope: $label"}
        if((Geral-WorldSnapshot $enabled) -cne $before -or (Test-Path -LiteralPath (Join-Path $enabled 'jogo.log'))){throw "Invalid scope wrote: $label"}
    }
    $env:TECHCRAFT_QA_CONNECTIVITY_MAP='1'
    $env:TECHCRAFT_QA_CONNECTIVITY_MAP_ROOT=$other
    Reject-Map 'foreign-root'
    $env:TECHCRAFT_QA_CONNECTIVITY_MAP_ROOT=$enabled
    Remove-Item -LiteralPath $mark
    Reject-Map 'missing-marker'
    [IO.File]::WriteAllBytes($mark,$markerBytes)
    Remove-Item Env:TECHCRAFT_QA_CONNECTIVITY_MAP_ROOT
    Reject-Map 'half-pair'
    $env:TECHCRAFT_QA_CONNECTIVITY_MAP_ROOT=$enabled
    $env:TECHCRAFT_QA_MESH_BITSET='1'
    $env:TECHCRAFT_QA_MESH_BITSET_ROOT=$enabled
    $bitsetMarker=Join-Path $enabled 'qa-mesh-bitset-root.txt'
    [IO.File]::WriteAllText($bitsetMarker,"TECHCRAFT QA MESH BITSET ROOT 1`n",[Text.UTF8Encoding]::new($false))
    Reject-Map 'mutual-active'
    Remove-Item -LiteralPath $bitsetMarker
    Remove-Item Env:TECHCRAFT_QA_MESH_BITSET,Env:TECHCRAFT_QA_MESH_BITSET_ROOT
    $manifestPath=Join-Path $package 'previa-manifesto.json'
    $originalManifest=[IO.File]::ReadAllBytes($manifestPath)
    $manifest.Remove('qa_connectivity_map_ab');$manifest.Remove('malha_map_helper_sha256')
    $manifest|ConvertTo-Json|Set-Content -LiteralPath $manifestPath -Encoding utf8
    Reject-Map 'missing-capability'
    [IO.File]::WriteAllBytes($manifestPath,$originalManifest)
    Clear-GeralLaunchRoot
    Reject-Map 'no-binding'
    Write-Output 'CONNECTIVITY_MAP_REAL_NEGATIVE_OK rejected=6 writes=0'
    $legacy=@(& pwsh -NoProfile -File (Join-Path $package 'Jogar-Malha-AB.ps1') -GameExe $exe -SceneExe $scene -JavaJar $jar -ProvarProcesso)
    $legacyStatus=$LASTEXITCODE;$legacy|Write-Output
    if($legacyStatus -ne 0 -or -not($legacy -cmatch 'GENERAL_LAUNCH_ENTRY_M_OK modes=2') -or ($legacy -cmatch 'CONNECTIVITY_MAP_SCOPE_OK enabled=1') -or ([regex]::Matches(($legacy -join "`n"),'CONNECTIVITY_MAP_SCOPE_OK enabled=0').Count -ne 2)){throw 'Legacy M-A/B changed.'}
    if((Geral-WorldSnapshot $enabled) -cne $before){throw 'Legacy pair touched map root.'}
    Write-Output 'GERAL31_CONNECTIVITY_MAP_LEGACY_M_OK A=0 B=0 source_unchanged=1'
    $bitset=@(& pwsh -NoProfile -File (Join-Path $package 'Jogar-Malha-Bitset-AB.ps1') -GameExe $exe -SceneExe $scene -JavaJar $jar -ProvarProcesso)
    $bitStatus=$LASTEXITCODE;$bitset|Write-Output
    if($bitStatus -ne 0 -or -not($bitset -cmatch 'MESH_BITSET_PAIR_PROCESS_OK roots=2 enabled=1 disabled=1 writes=0') -or ($bitset -cmatch 'CONNECTIVITY_MAP_SCOPE_OK enabled=1') -or ([regex]::Matches(($bitset -join "`n"),'CONNECTIVITY_MAP_SCOPE_OK enabled=0').Count -ne 2)){throw 'Existing B comparator changed.'}
    Write-Output 'GERAL31_CONNECTIVITY_MAP_LEGACY_B_OK bitset_pair=1 map_off=2'

    Write-Output 'CONNECTIVITY_MAP_REAL_PAIR_OK roots=2 saves_equal=1 marker=1'
}finally{
    Remove-Item Env:TECHCRAFT_GERAL_PROVA_ROOT -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $base -Force -Recurse
}
