param([Parameter(Mandatory=$true)][string]$Source,[Parameter(Mandatory=$true)][string]$GameExe,[Parameter(Mandatory=$true)][string]$Prep)
$ErrorActionPreference='Stop'
. (Join-Path $Source 'Liga-Raiz-Geral.ps1')
$package=Join-Path ([IO.Path]::GetTempPath()) ('tc-g42-h-process-'+[guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory $package|Out-Null
try{
    foreach($file in @('Liga-Raiz-Geral.ps1','Resolve-Java-Geral39.ps1','Jogar-Luz-AB.ps1')){Copy-Item -LiteralPath (Join-Path $Source $file) -Destination $package}
    Copy-Item -LiteralPath $GameExe -Destination (Join-Path $package 'TechCraft-LightHybrid.exe')
    Copy-Item -LiteralPath $Prep -Destination (Join-Path $package 'Preparar-Malha.exe')
    [IO.File]::WriteAllBytes((Join-Path $package 'TechCraft.exe'),[Text.Encoding]::ASCII.GetBytes('fixture normal identity only'))
    $jar=Join-Path $package 'synthetic-local.jar';[IO.File]::WriteAllBytes($jar,[Text.Encoding]::ASCII.GetBytes('no assets; process binding proof only'))
    $hash={param($n) (Geral-FileHash -LiteralPath (Join-Path $package $n)).Hash.ToLowerInvariant()}
    $manifest=[ordered]@{tipo='previa-geral-42';fonte=$env:GITHUB_SHA;sha256=(& $hash 'TechCraft.exe');sha256_light_hybrid=(& $hash 'TechCraft-LightHybrid.exe');
        light_hybrid_helper_sha256=(& $hash 'Jogar-Luz-AB.ps1');light_hybrid_preparador_sha256=(& $hash 'Preparar-Malha.exe')}
    [IO.File]::WriteAllText((Join-Path $package 'previa-manifesto.json'),($manifest|ConvertTo-Json),[Text.UTF8Encoding]::new($false))
    $env:GITHUB_ACTIONS='true';$env:TECHCRAFT_GERAL_PROVA_ROOT=$package
    # A malicious inherited mesh flag must be cleared by actual H launcher.
    $env:TECHCRAFT_QA_CONNECTIVITY_MAP='1';$env:TECHCRAFT_MALHA_PARCIAL='1'
    $rows=@(& powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $package 'Jogar-Luz-AB.ps1') -JavaJar $jar -ProvarProcesso 2>&1);$status=$LASTEXITCODE;$rows|Write-Output
    if($status -ne 0 -or -not($rows -cmatch 'LIGHT_HYBRID_PAIR_PROCESS_OK roots=2 enabled=1 disabled=1 writes=0')){throw 'H real process proof failed'}
    $pair=@(Get-ChildItem -LiteralPath $package -Directory -Filter 'reluz-ab-*');if($pair.Count -ne 1){throw 'Wrong H root'}
    $root=Join-Path $pair[0].FullName 'B';$before=Geral-WorldSnapshot $root
    Get-ChildItem Env:|Where-Object {$_.Name -like 'TECHCRAFT_*'}|ForEach-Object{Remove-Item -LiteralPath ('Env:'+$_.Name)}
    $env:TECHCRAFT_GERAL_LAUNCH_MODE='H-B';$env:TECHCRAFT_GERAL_LAUNCH_ROOT=$root;$env:TECHCRAFT_QA_LIGHT_HYBRID_ROOT=$root
    $env:TECHCRAFT_UPDATE_URL='off';$env:TECHCRAFT_JAVA_REF=$jar
    $exe=Join-Path $package 'TechCraft-LightHybrid.exe'
    foreach($key in @('TECHCRAFT_QA_MESH_BITSET','TECHCRAFT_QA_CONNECTIVITY_MAP','TECHCRAFT_MALHA_PARCIAL','TECHCRAFT_QA_LIGHT_CLOSURE','TECHCRAFT_SNAPSHOT_ANTIGO')){
        Set-Item -LiteralPath ('Env:'+$key) -Value '1'
        $p=Start-Process -FilePath $exe -WorkingDirectory $root -ArgumentList '--techcraft-launch-root-check' -PassThru -Wait -RedirectStandardOutput (Join-Path $package 'bad-out.txt') -RedirectStandardError (Join-Path $package 'bad-err.txt')
        if($p.ExitCode -eq 0){throw "H accepted $key"}
        Remove-Item -LiteralPath ('Env:'+$key)
    }
    foreach($mode in @('N','T','S','M-A','M-B','R','L','C')){
        $env:TECHCRAFT_GERAL_LAUNCH_MODE=$mode
        $p=Start-Process -FilePath $exe -WorkingDirectory $root -ArgumentList '--techcraft-launch-root-check' -PassThru -Wait -RedirectStandardOutput (Join-Path $package 'bad-out.txt') -RedirectStandardError (Join-Path $package 'bad-err.txt')
        if($p.ExitCode -eq 0){throw "H impersonated $mode"}
    }
    Clear-GeralLaunchRoot;Remove-Item Env:TECHCRAFT_QA_LIGHT_HYBRID_ROOT -ErrorAction SilentlyContinue
    $p=Start-Process -FilePath $exe -WorkingDirectory $package -ArgumentList '--techcraft-launch-root-check' -PassThru -Wait -RedirectStandardOutput (Join-Path $package 'bad-out.txt') -RedirectStandardError (Join-Path $package 'bad-err.txt')
    if($p.ExitCode -eq 0 -or (Geral-WorldSnapshot $root) -cne $before -or (Test-Path -LiteralPath (Join-Path $root 'jogo.log')) -or (Test-Path -LiteralPath (Join-Path $package 'jogo.log'))){throw 'H standalone or invalid process wrote data'}
    Write-Output 'LIGHT_HYBRID_REAL_ISOLATION_OK modes=2 mixed_refused=5 other_refused=8 standalone_refused=1 writes=0'
}finally{Remove-Item -LiteralPath $package -Recurse -Force}
