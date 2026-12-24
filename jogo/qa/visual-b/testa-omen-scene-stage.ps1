param([string]$Examples,[string]$TestExe,[string]$TempRoot,[string]$SourceCommit,[switch]$Golem,[switch]$Feather)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'prepare-omen-scene.ps1')
if($SourceCommit -cnotmatch '^[0-9a-f]{40}$'){throw 'Invalid source identity'}
$base=Join-Path (Assert-OmenReal $TempRoot $true).FullName ('tc-omen-proof-'+[guid]::NewGuid().ToString('N'))
[IO.Directory]::CreateDirectory($base)|Out-Null
$stage=Join-Path $base 'stage';$staged=New-OmenSceneStage $stage $Examples $base
$package=Join-Path $base 'process';$root=Join-Path $package 'qa-end-nativo'
[IO.Directory]::CreateDirectory((Join-Path $root 'mundos'))|Out-Null
[IO.File]::WriteAllText((Join-Path $root 'atualizador.txt'),"off`n",[Text.UTF8Encoding]::new($false))
# Negative copy roots must fail before creating any Omen files.
foreach($leaf in @('mundo-livre','mundo-nascentes-piloto','A','B')){
    $bad=Join-Path $base $leaf;[IO.Directory]::CreateDirectory((Join-Path $bad 'mundos'))|Out-Null
    [IO.File]::WriteAllText((Join-Path $bad 'atualizador.txt'),"off`n",[Text.UTF8Encoding]::new($false));$refused=$false
    try{$null=Copy-OmenSceneToT $stage $bad}catch{$refused=$true}
    if(-not $refused -or (Test-Path -LiteralPath (Join-Path $bad 'qa-omen-app-root.txt'))){throw "Non-T copy accepted $leaf"}
}
$copied=Copy-OmenSceneToT $stage $root
$refused=$false;try{$null=Copy-OmenSceneToT $stage $root}catch{$refused=$true};if(-not $refused){throw 'Duplicate Omen copy accepted'}
$corrupt=Join-Path $base 'corrupt-stage';Copy-Item -LiteralPath $stage -Destination $corrupt -Recurse
[IO.File]::WriteAllText((Join-Path $corrupt 'qa-omen-app-root.txt'),"wrong`n",[Text.UTF8Encoding]::new($false))
$other=Join-Path $base 'other/qa-end-nativo';[IO.Directory]::CreateDirectory((Join-Path $other 'mundos'))|Out-Null;[IO.File]::WriteAllText((Join-Path $other 'atualizador.txt'),"off`n",[Text.UTF8Encoding]::new($false))
$refused=$false;try{$null=Copy-OmenSceneToT $corrupt $other}catch{$refused=$true};if(-not $refused -or (Test-Path -LiteralPath (Join-Path $other 'qa-omen-app-root.txt'))){throw 'Corrupt stage copied'}
# Actual test-harness process uses production launcher selector with a hash
# bound executable. Synthetic .jar only tests path/ext; assets disabled.
$exe=Join-Path $package 'techcraft-omen-test.exe';[IO.File]::Copy((Assert-OmenReal $TestExe $false).FullName,$exe,$false)
# G29 production binding verifies all prior scene presence; fixture-only sentinels satisfy the selector, not world decoding.
foreach($slug in @('qa-camara-da-patina','qa-cidade-do-silencio','qa-end-procedural','qa-pearl-clock','qa-mansao-nativa')){
    $f=Join-Path $root ('mundos/'+$slug);[IO.Directory]::CreateDirectory($f)|Out-Null
    foreach($n in @('meta.cfg','mundo.dvxl')){[IO.File]::WriteAllText((Join-Path $f $n),'selector fixture only',[Text.UTF8Encoding]::new($false))}
}
foreach($pair in @(('qa-astra-root.txt','TECHCRAFT QA ASTRA ROOT 1'),('qa-end-procedural.txt','TECHCRAFT QA END PROCEDURAL 1'),('qa-pearl-root.txt','TECHCRAFT QA PEARL ROOT 1'),('mundos/qa-pearl-clock/qa-pearl-world.txt','TECHCRAFT QA PEARL ROOM 1'))){
    [IO.File]::WriteAllText((Join-Path $root $pair[0]),($pair[1]+"`n"),[Text.UTF8Encoding]::new($false))
}
$exeHash=(Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLowerInvariant();$tipo='previa-geral-30'
$identity=@{tipo=$tipo;fonte=$SourceCommit;sha256=('a'*64);sha256_qa=$exeHash;qa_omen_app=$true}
if($Golem){
    $identity.qa_golem_repair=$true
    $golemDir=Join-Path $root 'mundos/qa-reparo-golem';[IO.Directory]::CreateDirectory($golemDir)|Out-Null
    [IO.File]::WriteAllText((Join-Path $golemDir 'meta.cfg'),'selector fixture only',[Text.UTF8Encoding]::new($false))
    [IO.File]::WriteAllText((Join-Path $golemDir 'mundo.dvxl'),'selector fixture only',[Text.UTF8Encoding]::new($false))
    [IO.File]::WriteAllText((Join-Path $golemDir 'qa-golem-repair-world.txt'),"TECHCRAFT QA GOLEM REPAIR WORLD 1`n",[Text.UTF8Encoding]::new($false))
    [IO.File]::WriteAllText((Join-Path $root 'qa-golem-repair-root.txt'),"TECHCRAFT QA GOLEM REPAIR ROOT 1`n",[Text.UTF8Encoding]::new($false))
}
if($Feather){
    $identity.qa_feather_room=$true
    $f=Join-Path $root 'mundos/qa-feather-falling';[IO.Directory]::CreateDirectory($f)|Out-Null
    foreach($n in @('meta.cfg','mundo.dvxl','LEIA-TESTE.txt')){[IO.File]::WriteAllText((Join-Path $f $n),'selector fixture only',[Text.UTF8Encoding]::new($false))}
    [IO.File]::WriteAllText((Join-Path $f 'qa-feather-room.txt'),"TECHCRAFT QA FEATHER ROOM 1`nseed=291211`n",[Text.UTF8Encoding]::new($false))
    [IO.File]::WriteAllText((Join-Path $root 'qa-feather-root.txt'),"TECHCRAFT QA FEATHER ROOT 1`n",[Text.UTF8Encoding]::new($false))
}
[IO.File]::WriteAllText((Join-Path $package 'previa-manifesto.json'),($identity|ConvertTo-Json -Compress),[Text.UTF8Encoding]::new($false))
[IO.File]::WriteAllText((Join-Path $root 'techcraft-geral-root.txt'),"TECHCRAFT GERAL ROOT 1`nmode=T`ntipo=$tipo`nsource=$SourceCommit`nexe_sha256=$exeHash`nrelative=qa-end-nativo`n",[Text.UTF8Encoding]::new($false))
[IO.File]::WriteAllText((Join-Path $root 'omen-stage-process-only.txt'),"TECHCRAFT OMEN PROCESS QA 1`n",[Text.UTF8Encoding]::new($false))
$jar=Join-Path $package 'fixture.jar';[IO.File]::WriteAllText($jar,'synthetic path only',[Text.UTF8Encoding]::new($false))
Get-ChildItem Env:TECHCRAFT_QA_* -ErrorAction SilentlyContinue|ForEach-Object{Remove-Item -LiteralPath ('Env:'+$_.Name)}
$env:TECHCRAFT_GERAL_LAUNCH_MODE='T';$env:TECHCRAFT_GERAL_LAUNCH_ROOT=$root;$env:TECHCRAFT_UPDATE_URL='off';$env:TECHCRAFT_JAVA_REF=$jar
$env:TECHCRAFT_QA_END_NATIVO_ROOT=$root;$env:TECHCRAFT_QA_PHANTOM_ROOT=$root;$env:TECHCRAFT_QA_PHANTOM_TIMING='1';$env:TECHCRAFT_QA_PHANTOM_NATURAL='1';$env:TECHCRAFT_QA_ICONES='1'
$env:TECHCRAFT_TEST_OMEN_STAGE_PROCESS='1';$env:TEXTURAS_MINECRAFT='off';$env:DADOS_MINECRAFT='off'
Push-Location $root
try{$out=@(& $exe --exact render::omen_app_qa::tests::omen_prepared_stage_real_process --nocapture --test-threads=1);$status=$LASTEXITCODE;$out|Out-Host}finally{Pop-Location}
if($status -ne 0 -or -not($out -cmatch '^(test .* \.\.\. )?OMEN_PREPARED_PROCESS_OK production_T=1 path_refused=1 marker_refused=1 safe_route=1 bad120000=1 raid600=1 trial18000=1 drink32=2 milk32=2 active_reopens=2 control_unchanged=1$')){throw 'Real process Omen proof failed'}
foreach($rel in $staged.Hashes.Keys){if((Get-FileHash -LiteralPath (Join-Path $stage $rel) -Algorithm SHA256).Hash.ToLowerInvariant() -cne $staged.Hashes[$rel]){throw 'Omen stage changed by App'}}
if((Get-FileHash -LiteralPath (Join-Path $stage 'omen-manifest.sha256') -Algorithm SHA256).Hash.ToLowerInvariant() -cne $copied.ManifestSha256){throw 'Omen stage manifest changed'}
Write-Host 'OMEN_STAGE_CONTRACT_OK T_only=1 nonT_refused=4 duplicate_refused=1 corrupt_refused=1 process=1 source_unchanged=1'
# Feature-off reader uses the original untouched stage, not the mutated process copy.
if($env:GITHUB_ENV){"TECHCRAFT_TEST_OMEN_STAGE_NATIVE=$(Join-Path $stage 'mundos/qa-agouro-compartilhado/mundo.dvxl')"|Out-File -LiteralPath $env:GITHUB_ENV -Append -Encoding utf8}
