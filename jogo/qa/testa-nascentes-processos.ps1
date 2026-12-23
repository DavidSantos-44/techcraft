# Somente processos QA sem janela. Nenhum arquivo de instalação ou save pessoal.
param([Parameter(Mandatory=$true)][string]$S2Exe,[Parameter(Mandatory=$true)][string]$S3Exe,[Parameter(Mandatory=$true)][string]$GameExe)
$ErrorActionPreference='Stop'
$base=Join-Path ([IO.Path]::GetTempPath()) ('tc-s23-'+[guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $base|Out-Null
$recipe='79e9eabca0dd8a0c7d3c1b25a2aa095395b49376'
$env:TECHCRAFT_NASCENTES_NOVO_MUNDO='1'
$env:TECHCRAFT_NASCENTES_RUNTIME_SESSION='1'
$env:TECHCRAFT_UPDATE_URL='off'
$counter=0
function Run-Probe([string]$exe,[string]$cwd,[string[]]$probeArgs,[int]$code,[string]$marker){
    $script:counter++
    $stdout=Join-Path $base "out-$($script:counter).txt";$stderr=Join-Path $base "err-$($script:counter).txt"
    $p=Start-Process -FilePath $exe -WorkingDirectory $cwd -ArgumentList $probeArgs -RedirectStandardOutput $stdout -RedirectStandardError $stderr -Wait -PassThru
    $output=(Get-Content -LiteralPath $stdout -Raw)+(Get-Content -LiteralPath $stderr -Raw)
    Write-Output $output
    if($p.ExitCode -ne $code -or $output -cnotmatch ([regex]::Escape($marker))){throw "Processo não confirmou $marker exit=$($p.ExitCode)"}
}
function New-Scope([string]$inputExe,[string]$name){
    $pkg=Join-Path $base $name;$root=Join-Path $pkg 'mundo-nascentes-runtime-piloto'
    New-Item -ItemType Directory -Path (Join-Path $root 'mundos') -Force|Out-Null
    $exe=Join-Path $pkg $(if($IsWindows){'probe.exe'}else{'probe'});Copy-Item -LiteralPath $inputExe -Destination $exe
    if(-not $IsWindows){chmod +x $exe}
    $sha=(Get-FileHash -LiteralPath $exe).Hash.ToLowerInvariant()
    Set-Content -LiteralPath (Join-Path $root 'atualizador.txt') -Value 'off' -Encoding ascii -NoNewline
    Set-Content -LiteralPath (Join-Path $root 'runtime-nascentes.qa') -Value "TC_SPRING_RUNTIME_VOLATILE_V1`nrecipe=$recipe`nexe_sha256=$sha" -Encoding ascii -NoNewline
    return @{exe=$exe;root=$root;pkg=$pkg;sha=$sha}
}
function Set-Identity($scope,[string]$world){
    Set-Content -LiteralPath (Join-Path $scope.root 'runtime-world.id') -Value "TC_SPRING_RUNTIME_PERSIST_V1`nrecipe=$recipe`nexe_sha256=$($scope.sha)`nworld=$world`nseed=0`nepoch=1" -Encoding ascii -NoNewline
}
try{
    $s2=New-Scope $S2Exe 's2'
    Run-Probe $s2.exe $s2.pkg @('0') 1 'Scope(Path)'
    $env:TECHCRAFT_NASCENTES_RUNTIME_SESSION=$null
    Run-Probe $s2.exe $s2.root @('0') 1 'Scope(Flags)'
    $env:TECHCRAFT_NASCENTES_RUNTIME_SESSION='1'
    $control=Join-Path $s2.root 'mundos/controle.dvxl'
    Set-Content -LiteralPath $control 'intacto' -Encoding ascii -NoNewline
    Run-Probe $s2.exe $s2.root @('0') 1 'Scope(Occupied)'
    if((Get-Content -LiteralPath $control -Raw) -cne 'intacto'){throw 'Controle alterado'}
    Remove-Item -LiteralPath $control
    $tag=Join-Path $s2.root 'runtime-nascentes.qa';$original=Get-Content -LiteralPath $tag -Raw
    Set-Content -LiteralPath $tag 'errado' -Encoding ascii -NoNewline
    Run-Probe $s2.exe $s2.root @('0') 1 'Scope(Marker)'
    Set-Content -LiteralPath $tag $original -Encoding ascii -NoNewline
    $worlds=Join-Path $s2.root 'mundos';$outside=Join-Path $base 'outside'
    New-Item -ItemType Directory -Path $outside|Out-Null
    $outsideSave=Join-Path $outside 'sentinel';Set-Content -LiteralPath $outsideSave 'preservado' -Encoding ascii -NoNewline
    Remove-Item -LiteralPath $worlds
    if($IsWindows){New-Item -ItemType Junction -Path $worlds -Target $outside|Out-Null}
    else{New-Item -ItemType SymbolicLink -Path $worlds -Target $outside|Out-Null}
    Run-Probe $s2.exe $s2.root @('0') 1 'Scope(Links)'
    if($IsWindows){cmd /c rmdir "$worlds"|Out-Null}
    else{Remove-Item -LiteralPath $worlds}
    New-Item -ItemType Directory -Path $worlds|Out-Null
    if((Get-Content -LiteralPath $outsideSave -Raw) -cne 'preservado'){throw 'Atalho alterou controle externo'}
    Run-Probe $s2.exe $s2.root @('0','--abort') 0 'SPRING_S2_PROCESS_ABORT_OK'
    Run-Probe $s2.exe $s2.root @('0') 0 'SPRING_S2_PROCESS_OK ready=2 pending=1 veto=1 cold_exact=1 edit_wins=1'
    if(@(Get-ChildItem -LiteralPath (Join-Path $s2.root 'mundos') -Force).Count -ne 0){throw 'S2 criou save'}
    $game=New-Scope $GameExe 'game'
    Run-Probe $game.exe $game.root @('unused') 1 'SPRING_RUNTIME_SESSION_GAME_REFUSED'
    if(@(Get-ChildItem -LiteralPath $game.pkg -Recurse -Filter jogo.log).Count -ne 0){throw 'Game abriu log antes de recusar'}
    $s3=New-Scope $S3Exe 's3';$id=('0'*30)+'2a';$other=('0'*30)+'2b'
    Set-Identity $s3 $id
    Run-Probe $s3.exe $s3.root @('create','0',$id) 0 'SPRING_S3_CREATE_OK sources_removed=2'
    $slot=Join-Path $s3.root 'world.spr3';$data=[IO.File]::ReadAllBytes($slot);$hash=(Get-FileHash -LiteralPath $slot).Hash
    Run-Probe $s3.exe $s3.root @('create','0',$id) 1 'Occupied'
    Run-Probe $s3.exe $s3.root @('restore','0',$other) 1 'Identity'
    Set-Identity $s3 $other
    Run-Probe $s3.exe $s3.root @('restore','0',$other) 1 'WrongIdentity'
    Set-Identity $s3 $id
    $pending=Join-Path $s3.root 'world.spr3.pending';Set-Content -LiteralPath $pending 'interrompido' -NoNewline -Encoding ascii
    Run-Probe $s3.exe $s3.root @('restore','0',$id) 1 'Pending'
    if((Get-Content -LiteralPath $pending -Raw) -cne 'interrompido'){throw 'Pending alterado'}
    Remove-Item -LiteralPath $pending
    $bad=[byte[]]$data.Clone();$bad[$bad.Length-1]=$bad[$bad.Length-1] -bxor 1
    [IO.File]::WriteAllBytes($slot,$bad)
    Run-Probe $s3.exe $s3.root @('restore','0',$id) 1 'Checksum'
    [IO.File]::WriteAllBytes($slot,$data)
    for($i=0;$i -lt 2;$i++){
        Run-Probe $s3.exe $s3.root @('restore','0',$id) 0 'SPRING_S3_RESTORE_OK sources_removed=2 cold_exact=1 veto=1 slot_unchanged=1'
        if((Get-FileHash -LiteralPath $slot).Hash -cne $hash -or @(Get-ChildItem -LiteralPath (Join-Path $s3.root 'mundos') -Force).Count -ne 0){throw 'S3 alterou slot/mundos'}
    }
    Write-Output 'SPRING_S23_PROCESS_MATRIX_OK create=1 reopens=2 foreign=1 wrong_marker=1 interrupted=1 corrupt=1 overwrite=1 intact=1 worlds_empty=1 game_refused=1 link=1'
}finally{
    Remove-Item -LiteralPath $base -Recurse -Force
}
