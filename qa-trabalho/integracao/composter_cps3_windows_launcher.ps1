param([Parameter(Mandatory=$true)][string]$Exe,[Parameter(Mandatory=$true)][string]$Stage,[Parameter(Mandatory=$true)][string]$Workspace)
$ErrorActionPreference='Stop'
$package=Join-Path $env:RUNNER_TEMP ('tc-cps3-launch-'+[guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $package|Out-Null
try{
    $root=Join-Path $package 'qa-compoteira';New-Item -ItemType Directory -Path $root|Out-Null
    $binary=Join-Path $package 'TechCraft-Composter.exe';Copy-Item -LiteralPath $Exe $binary
    $normal=Join-Path $package 'TechCraft.exe';[IO.File]::WriteAllText($normal,'dummy normal identity; never execute')
    $visual=Join-Path $Workspace 'jogo/qa/visual-b'
    foreach($f in @('Liga-Raiz-Geral.ps1','Resolve-Java-Geral39.ps1','Liga-Compoteira-Funis.ps1','Jogar-Compoteira-Funis.ps1','Testar-Compoteira-Funis.cmd')){Copy-Item -LiteralPath (Join-Path $visual $f) $package}
    . (Join-Path $package 'Liga-Raiz-Geral.ps1')
    $digest=(Geral-FileHash -LiteralPath $binary).Hash.ToLowerInvariant();$n=(Geral-FileHash -LiteralPath $normal).Hash.ToLowerInvariant();$source='b'*40
    @{tipo='previa-geral-43';fonte=$source;sha256=$n;sha256_composter=$digest}|ConvertTo-Json|Set-Content -Encoding utf8 (Join-Path $package 'previa-manifesto.json')
    [IO.File]::WriteAllText((Join-Path $root 'atualizador.txt'),"off`n",[Text.UTF8Encoding]::new($false))
    [IO.File]::WriteAllText((Join-Path $root 'techcraft-geral-root.txt'),"TECHCRAFT GERAL ROOT 1`nmode=P`ntipo=previa-geral-43`nsource=$source`nexe_sha256=$digest`nrelative=qa-compoteira",[Text.UTF8Encoding]::new($false))
    & $Stage $root;if($LASTEXITCODE -ne 0){throw 'P stage falhou'}
    $jar=Join-Path $package 'qa-synthetic-local.jar'
    python (Join-Path $Workspace 'qa-trabalho/integracao/composter_synthetic_fixture.py') $jar '1.21.8';if($LASTEXITCODE -ne 0){throw 'P fixture falhou'}
    $env:TECHCRAFT_JAVA_REF=$jar;Remove-Item Env:TEXTURAS_MINECRAFT,Env:DADOS_MINECRAFT -ErrorAction SilentlyContinue;$env:SONS_MINECRAFT='off'
    $world=Join-Path $root 'mundos/qa-compoteira-funis/mundo.dvxl';$before=(Geral-FileHash -LiteralPath $world).Hash
    $launcher=Join-Path $package 'Jogar-Compoteira-Funis.ps1'
    $rows=@(& powershell.exe -NoProfile -ExecutionPolicy Bypass -File $launcher -CheckOnly 2>&1);$status=$LASTEXITCODE;$rows|Write-Output
    if($status -ne 0 -or -not($rows -cmatch 'COMPOSTER_CPS3_RUNTIME_ROOT_OK exclusive_room=1 two_native_hoppers=1 local_models=9') -or -not($rows -cmatch 'TECHCRAFT_LAUNCH_ROOT_OK mode=P')){throw 'P launcher PS5.1 check falhou'}
    if((Geral-FileHash -LiteralPath $world).Hash -cne $before){throw 'P check alterou mundo'}
    $pin=Join-Path $root 'qa-compoteira-java.sha256'
    if((Get-Content -LiteralPath $pin -Raw).Trim() -ine (Geral-FileHash -LiteralPath $jar).Hash){throw 'P JAR não fixado'}
    $out=Join-Path $package 'stdout.log';$err=Join-Path $package 'stderr.log'
    $proc=Start-Process powershell.exe -ArgumentList @('-NoProfile','-ExecutionPolicy','Bypass','-File',('"' + $launcher + '"')) -WorkingDirectory $package -RedirectStandardOutput $out -RedirectStandardError $err -PassThru
    $log=Join-Path $root 'jogo.log'
    try{
        $ok=$false
        for($i=0;$i -lt 90;$i++){
            Start-Sleep -Seconds 1
            if(Test-Path -LiteralPath $log){
                $content=Get-Content -LiteralPath $log -Raw
                if($content.Contains('primeiro frame apresentado')){
                    Start-Sleep -Seconds 2;$proc.Refresh();$live=Get-Content -LiteralPath $log -Raw
                    if(-not $proc.HasExited -and $live -notmatch 'gpu: erro nao capturado|gpu: device perdido'){$ok=$true};break
                }
            }
            $proc.Refresh();if($proc.HasExited){break}
        }
        if(Test-Path -LiteralPath $log){Get-Content -LiteralPath $log|Write-Output}
        if(-not $ok){foreach($f in @($out,$err)){if(Test-Path -LiteralPath $f){Get-Content -LiteralPath $f|Write-Output}};throw 'P primeiro frame falhou'}
        Write-Output 'COMPOSTER_CPS3_WINDOWS_LAUNCHER_OK mode=P powershell51=1 local_pin=1 check_world_exact=1 first_frame=1 synthetic_only=1'
    }finally{$proc.Refresh();if(-not $proc.HasExited){& taskkill.exe /PID $proc.Id /T /F|Out-Null}}
    if((Geral-FileHash -LiteralPath $world).Hash -cne $before){throw 'P janela inicial alterou mundo'}
}finally{Remove-Item -LiteralPath $package -Recurse -Force -ErrorAction SilentlyContinue}
