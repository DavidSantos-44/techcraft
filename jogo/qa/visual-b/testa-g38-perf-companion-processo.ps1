param([Parameter(Mandatory=$true)][string]$NormalExe,[Parameter(Mandatory=$true)][string]$PerfExe,[Parameter(Mandatory=$true)][string]$SceneExe,[ValidateSet(38,39,40,41,42)][int]$Version=38)
$kind="previa-geral-$Version"
$ErrorActionPreference='Stop'
$base=Join-Path ([IO.Path]::GetTempPath()) ('tc-map-'+[guid]::NewGuid().ToString('N'))
$package=Join-Path $base 'package'
New-Item -ItemType Directory -Path $package -Force|Out-Null
try{
    $exe=Join-Path $package "TechCraft-G$Version.exe"
    $perf=Join-Path $package 'TechCraft-Perf.exe'
    $scene=Join-Path $package 'Preparar-Malha.exe'
    $jar=Join-Path $base 'fixture.jar'
    Copy-Item -LiteralPath $NormalExe -Destination $exe
    Copy-Item -LiteralPath $PerfExe -Destination $perf
    Copy-Item -LiteralPath $SceneExe -Destination $scene
    [IO.File]::WriteAllText($jar,'fixture path/hash only')
    foreach($name in @('Liga-Raiz-Geral.ps1','Jogar-Malha-Mapa-AB.ps1','Jogar-Malha-AB.ps1','Jogar-Malha-Bitset-AB.ps1')){Copy-Item -LiteralPath (Join-Path $PSScriptRoot $name) -Destination $package}
    $helper=Join-Path $package 'Jogar-Malha-Mapa-AB.ps1'
    $n=(Get-FileHash -LiteralPath $exe).Hash.ToLowerInvariant()
    $ph=(Get-FileHash -LiteralPath $perf).Hash.ToLowerInvariant()
    if($n -ceq $ph){throw 'Distinct companion identity required'}
    $manifest=@{tipo=$kind;fonte=$env:GITHUB_SHA;sha256=$n;sha256_perf=$ph;qa_connectivity_map_ab=$true;qa_mesh_bitset_ab=$true;malha_helper_sha256=(Get-FileHash -LiteralPath (Join-Path $package 'Jogar-Malha-AB.ps1')).Hash.ToLowerInvariant();malha_bitset_helper_sha256=(Get-FileHash -LiteralPath (Join-Path $package 'Jogar-Malha-Bitset-AB.ps1')).Hash.ToLowerInvariant();malha_map_helper_sha256=(Get-FileHash -LiteralPath $helper).Hash.ToLowerInvariant();malha_preparador_sha256=(Get-FileHash -LiteralPath $scene).Hash.ToLowerInvariant()}
    if($manifest.fonte -notmatch '^[0-9a-f]{40}$'){throw 'Exact QA commit identity required.'}
    $manifest|ConvertTo-Json|Set-Content -LiteralPath (Join-Path $package 'previa-manifesto.json') -Encoding utf8
    $env:TECHCRAFT_GERAL_PROVA_ROOT=$package
    . (Join-Path $package 'Liga-Raiz-Geral.ps1')
    function Clean-Profile {
        Clear-GeralLaunchRoot
        Get-ChildItem Env: | Where-Object {$_.Name -like 'TECHCRAFT_QA_*'}|ForEach-Object {Remove-Item -LiteralPath ('Env:'+$_.Name)}
        foreach($f in @('TECHCRAFT_MALHA_PARCIAL','TECHCRAFT_ENTITY_FACE_ARRAY','TECHCRAFT_PERF_HUD_EXATO','TECHCRAFT_PERF_VISIBLE_QUEUE','TECHCRAFT_PERF_FRUSTUM_MASK','TECHCRAFT_END_NAVIO_NOVOS_MUNDOS','TECHCRAFT_END_NAVIO_EXIGIR','TECHCRAFT_NASCENTES_NOVO_MUNDO')){Remove-Item -LiteralPath ('Env:'+$f) -ErrorAction SilentlyContinue}
        $env:TECHCRAFT_JAVA_REF=$jar;$env:TECHCRAFT_UPDATE_URL='off'
    }
    function Reject-Profiles([string]$wrong,[string]$root,[string]$label){
        $before=if(Test-Path -LiteralPath (Join-Path $root 'mundos')){Geral-WorldSnapshot $root}else{''}
        $proc=Start-Process -FilePath $wrong -WorkingDirectory $root -ArgumentList '--techcraft-launch-root-check' -Wait -PassThru -RedirectStandardOutput (Join-Path $base "$label-out") -RedirectStandardError (Join-Path $base "$label-err")
        if($proc.ExitCode -eq 0){throw "Wrong identity accepted: $label"}
        if((Test-Path -LiteralPath (Join-Path $root 'mundos')) -and (Geral-WorldSnapshot $root) -cne $before){throw 'Wrong identity wrote save'}
        if(Test-Path -LiteralPath (Join-Path $root 'jogo.log')){throw 'Wrong identity wrote log'}
    }
    foreach($mode in @('N','T','S','M-A','M-B')){
        $expected=if($mode -cin @('N','T')){$exe}else{$perf}
        if((Select-GeralExecutable $package $exe $mode) -ine $expected){throw "Wrong PowerShell selected profile: $mode"}
        $null=Geral-Manifest $package $expected $mode
    }
    # Invalid companion declaration and substituted binary fail before any root.
    $testManifest=Join-Path $package 'previa-manifesto.json';$original=[IO.File]::ReadAllBytes($testManifest)
    $manifest.sha256_perf=$n;$manifest|ConvertTo-Json|Set-Content -LiteralPath $testManifest -Encoding utf8
    $rejected=$false;try{$null=Geral-Manifest $package $exe}catch{$rejected=$true};if(-not $rejected){throw 'Duplicate SHA accepted'}
    [IO.File]::WriteAllBytes($testManifest,$original);$manifest.sha256_perf=$ph
    $backup=Join-Path $package 'TechCraft-Perf-backup.exe';Move-Item -LiteralPath $perf -Destination $backup;Copy-Item -LiteralPath $exe -Destination $perf
    $rejected=$false;try{$null=Select-GeralExecutable $package $exe 'M-B'}catch{$rejected=$true};if(-not $rejected){throw 'Substitute normal accepted'}
    Remove-Item -LiteralPath $perf;Move-Item -LiteralPath $backup -Destination $perf
    Clean-Profile
    Reject-Profiles $perf $package 'standalone-perf'
    $normalStandalone=Start-Process -FilePath $exe -WorkingDirectory $package -ArgumentList '--techcraft-launch-root-check' -Wait -PassThru -RedirectStandardOutput (Join-Path $base 'standalone-normal-out') -RedirectStandardError (Join-Path $base 'standalone-normal-err')
    if($normalStandalone.ExitCode -ne 0 -or (Get-Content -LiteralPath (Join-Path $base 'standalone-normal-out') -Raw) -cnotmatch 'TECHCRAFT_LAUNCH_ROOT_OK mode=normal root='){throw 'Promoted standalone changed'}
    foreach($mode in @('N','T','S')){
        Clean-Profile
        $leaf=switch -CaseSensitive($mode){'N'{'mundo-livre'};'T'{'qa-end-nativo'};'S'{'mundo-nascentes-piloto'}}
        $root=Join-Path $package $leaf
        New-Item -ItemType Directory -Path (Join-Path $root 'mundos/fixture') -Force|Out-Null
        [IO.File]::WriteAllText((Join-Path $root 'mundos/fixture/mundo.dvxl'),'disposable save identity')
        'off'|Set-Content -LiteralPath (Join-Path $root 'atualizador.txt') -Encoding ascii
        if($mode -ceq 'N'){$env:TECHCRAFT_END_NAVIO_NOVOS_MUNDOS='1';$env:TECHCRAFT_END_NAVIO_EXIGIR='1'}
        if($mode -ceq 'S'){$env:TECHCRAFT_NASCENTES_NOVO_MUNDO='1'}
        if($mode -ceq 'T'){
            foreach($slug in @('qa-camara-da-patina','qa-cidade-do-silencio','qa-end-procedural')){
                $dir=Join-Path $root ('mundos/'+$slug);New-Item -ItemType Directory -Path $dir -Force|Out-Null
                [IO.File]::WriteAllText((Join-Path $dir 'meta.cfg'),'fixture');[IO.File]::WriteAllText((Join-Path $dir 'mundo.dvxl'),'fixture')
            }
            [IO.File]::WriteAllText((Join-Path $root 'qa-astra-root.txt'),"TECHCRAFT QA ASTRA ROOT 1`n")
            [IO.File]::WriteAllText((Join-Path $root 'qa-end-procedural.txt'),"TECHCRAFT QA END PROCEDURAL 1`n")
            $env:TECHCRAFT_QA_END_NATIVO_ROOT=$root;$env:TECHCRAFT_QA_PHANTOM_ROOT=$root
            $env:TECHCRAFT_QA_PHANTOM_TIMING='1';$env:TECHCRAFT_QA_PHANTOM_NATURAL='1';$env:TECHCRAFT_QA_ICONES='1'
        }
        $proof=@(Invoke-GeralProcessProof $package $exe $root $mode);$proof|Write-Output
        if($mode -ceq 'S'){
            if(($proof -join "`n") -cnotmatch 'G38_PERF_COMPANION_SCOPE_OK mode=S' -or ($proof -join "`n") -cnotmatch 'CONNECTIVITY_MAP_SCOPE_OK enabled=0'){throw 'S profile not isolated'}
            Set-GeralLaunchRoot $package $exe $root $mode;Reject-Profiles $exe $root 'normal-in-S'
        }else{Set-GeralLaunchRoot $package $exe $root $mode;Reject-Profiles $perf $root ("perf-in-"+$mode)}
    }
    Clean-Profile
    Write-Output 'G38_PERF_REAL_IDENTITIES_OK N=1 T=1 S=1 standalone_normal=1 standalone_perf_refused=1 crossed_refused=3 selector_hash=1 manifest_invalid=2'
    $out=@(& pwsh -NoProfile -File $helper -GameExe $exe -SceneExe $scene -JavaJar $jar -ProvarProcesso)
    $status=$LASTEXITCODE;$out|Write-Output
    if($status -ne 0 -or -not ($out -cmatch 'CONNECTIVITY_MAP_PAIR_PROCESS_OK roots=2 enabled=1 disabled=1 writes=0')){throw 'Real comparator proof failed.'}
    if([regex]::Matches(($out -join "`n"),'G38_PERF_COMPANION_SCOPE_OK mode=M-B').Count -ne 2){throw 'K0/K1 must both be companion processes'}
    $roots=@(Get-ChildItem -LiteralPath $package -Directory|Where-Object Name -like 'malha-ab-*'|ForEach-Object {
        $id=Get-Content -LiteralPath (Join-Path $_.FullName 'identidade.txt') -Raw
        if($id -inotmatch ('exe_sha256='+$ph)){throw 'K identity did not use companion hash'}
        Join-Path $_.FullName 'B'
    })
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
        $p=Start-Process -FilePath $perf -WorkingDirectory $enabled -ArgumentList '--techcraft-launch-root-check' -Wait -PassThru -RedirectStandardOutput (Join-Path $base "$label-out") -RedirectStandardError (Join-Path $base "$label-err")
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
    # Same G38 manifest supports old M and bitset scopes on the companion.
    $legacy=@(& pwsh -NoProfile -File (Join-Path $package 'Jogar-Malha-AB.ps1') -GameExe $exe -SceneExe $scene -JavaJar $jar -ProvarProcesso)
    $legacyStatus=$LASTEXITCODE;$legacy|Write-Output
    if($legacyStatus -ne 0 -or -not($legacy -cmatch 'GENERAL_LAUNCH_ENTRY_M_OK modes=2') -or ($legacy -cmatch 'CONNECTIVITY_MAP_SCOPE_OK enabled=1') -or ([regex]::Matches(($legacy -join "`n"),'CONNECTIVITY_MAP_SCOPE_OK enabled=0').Count -ne 2)){throw 'Legacy M-A/B changed.'}
    if((Geral-WorldSnapshot $enabled) -cne $before){throw 'Legacy pair touched map root.'}
    Write-Output 'G38_CONNECTIVITY_MAP_LEGACY_M_OK A=0 B=0 source_unchanged=1'
    $bitset=@(& pwsh -NoProfile -File (Join-Path $package 'Jogar-Malha-Bitset-AB.ps1') -GameExe $exe -SceneExe $scene -JavaJar $jar -ProvarProcesso)
    $bitStatus=$LASTEXITCODE;$bitset|Write-Output
    if($bitStatus -ne 0 -or -not($bitset -cmatch 'MESH_BITSET_PAIR_PROCESS_OK roots=2 enabled=1 disabled=1 writes=0') -or ($bitset -cmatch 'CONNECTIVITY_MAP_SCOPE_OK enabled=1') -or ([regex]::Matches(($bitset -join "`n"),'CONNECTIVITY_MAP_SCOPE_OK enabled=0').Count -ne 2)){throw 'Existing B comparator changed.'}
    Write-Output 'G38_CONNECTIVITY_MAP_LEGACY_B_OK bitset_pair=1 map_off=2'

    Write-Output 'CONNECTIVITY_MAP_REAL_PAIR_OK roots=2 saves_equal=1 marker=1'
}finally{
    Remove-Item Env:TECHCRAFT_GERAL_PROVA_ROOT -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $base -Force -Recurse
}
