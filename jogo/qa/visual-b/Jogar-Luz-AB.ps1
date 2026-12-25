# G42 optional H benchmark. No asset retrieval, updater, ordinary world or K flags.
param([string]$JavaJar,[switch]$CheckOnly,[switch]$PrimeiroB,[switch]$ProvarProcesso)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'Liga-Raiz-Geral.ps1')
. (Join-Path $PSScriptRoot 'Resolve-Java-Geral39.ps1')
$package=Geral-Real $PSScriptRoot $true
$normal=Geral-Real (Join-Path $package 'TechCraft.exe') $false
$m=Geral-Manifest $package $normal 'N'
if($m.tipo -cnotin @('previa-geral-42','previa-geral-43','previa-geral-44','previa-geral-45') -or $null -eq $m.PSObject.Properties['sha256_light_hybrid']){throw 'Bancada H exige manifesto Geral42 dedicado.'}
$exe=Select-GeralExecutable $package $normal 'H-B'
$prep=Geral-Real (Join-Path $package 'Preparar-Malha.exe') $false
Assert-GeralHelper $package $PSCommandPath 'light_hybrid_helper_sha256' $m
Assert-GeralHelper $package $prep 'light_hybrid_preparador_sha256' $m
if($ProvarProcesso){Assert-GeralProcessProof $package;if($CheckOnly){throw 'Prova exige entrada real.'}}
if($JavaJar){
    $jar=Geral-Real $JavaJar $false
    if([IO.Path]::GetExtension($jar) -ine '.jar'){throw 'Referencia Java invalida.'}
    if(-not $ProvarProcesso -and -not (Compatible-G39Jar $jar)){throw 'JAR local incompatível.'}
}else{$jar=Resolve-Geral39Java $package -CheckOnly:$CheckOnly}
if(-not $jar){throw 'Bancada H exige a referencia Java local.'}
if($CheckOnly){Write-Output 'G42_H_ENTRY_OK dedicated=1';return}
# Preserve CI proof marker only in CI. Everything else is cleared before
# preparer or game, including hidden experimental flags and asset overrides.
$proofRoot=if($ProvarProcesso){$env:TECHCRAFT_GERAL_PROVA_ROOT}else{$null}
Get-ChildItem Env: | Where-Object {$_.Name -like 'TECHCRAFT_*' -or $_.Name -in @('TEXTURAS_MINECRAFT','DADOS_MINECRAFT','SONS_MINECRAFT')} |
    ForEach-Object {Remove-Item -LiteralPath ('Env:'+$_.Name)}
if($ProvarProcesso){$env:TECHCRAFT_GERAL_PROVA_ROOT=$proofRoot}
$pair=Join-Path $package ('reluz-ab-'+[Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $pair|Out-Null
$a=Join-Path $pair 'A';$b=Join-Path $pair 'B'
& $prep $a
if($LASTEXITCODE -ne 0){throw 'Preparador H falhou.'}
Geral-Tree $a
Copy-Item -LiteralPath $a -Destination $b -Recurse
Geral-Tree $b
$filesA=@(Get-ChildItem -LiteralPath $a -Recurse -Force -File)
$filesB=@(Get-ChildItem -LiteralPath $b -Recurse -Force -File)
if($filesA.Count -ne $filesB.Count -or $filesA.Count -eq 0){throw 'Copia A/B incompleta.'}
foreach($file in $filesA){
    $copy=Join-Path $b ($file.FullName.Substring($a.Length+1))
    if((Geral-FileHash -LiteralPath $file.FullName).Hash -cne (Geral-FileHash -LiteralPath $copy).Hash){throw 'Copia A/B divergente.'}
}
$save=@($filesA|Where-Object Name -eq 'mundo.dvxl')
if($save.Count -ne 1){throw 'H exige um unico save.'}
$exeSha=(Geral-FileHash -LiteralPath $exe).Hash
$javaSha=(Geral-FileHash -LiteralPath $jar).Hash
$saveSha=(Geral-FileHash -LiteralPath $save[0].FullName).Hash
$order=if($PrimeiroB){@('B','A')}else{@('A','B')}
@("save_inicial_sha256=$saveSha","exe_sha256=$exeSha","java_sha256=$javaSha",('ordem='+($order -join '')))|
    Set-Content -LiteralPath (Join-Path $pair 'identidade.txt') -Encoding ascii
foreach($root in @($a,$b)){[IO.File]::WriteAllText((Join-Path $root 'qa-light-hybrid-root.txt'),"TECHCRAFT QA LIGHT HYBRID ROOT 1`n",[Text.UTF8Encoding]::new($false))}
Write-Output 'LIGHT_HYBRID_COPY_OK identical=1 roots=2 updater=off'
$env:TECHCRAFT_JAVA_REF=$jar;$env:TECHCRAFT_UPDATE_URL='off'
foreach($which in $order){
    if((Geral-FileHash -LiteralPath $exe).Hash -cne $exeSha -or (Geral-FileHash -LiteralPath $jar).Hash -cne $javaSha){throw 'Exe ou Java mudou entre A/B.'}
    $root=if($which -ceq 'A'){$a}else{$b}
    $env:TECHCRAFT_QA_LIGHT_HYBRID_ROOT=$root
    $mode='H-'+$which
    if($ProvarProcesso){
        $proof=@(Invoke-GeralProcessProof $package $normal $root $mode);$proof|Write-Output
        $expected=if($which -ceq 'B'){'enabled=1'}else{'enabled=0'}
        if(($proof -join "`n") -cnotmatch ('LIGHT_HYBRID_SCOPE_OK '+$expected+' mesh_bitset=0 connectivity_map=0')){throw 'Escopo H errado.'}
        continue
    }
    Write-Host "Luz ${which}: nao mova camera, janela, F3 ou controles. Aguarde 12 edicoes e feche quando o titulo indicar pronta."
    $game=Start-GeralGame $package $normal $root $mode
    if($game.ExitCode -ne 0){throw "Luz $which encerrou com erro."}
    $lines=@(Get-Content -LiteralPath (Geral-Real (Join-Path $root 'resultado-luz.txt') $false))
    if($lines -cnotcontains 'LIGHT_HYBRID_RUN_OK edits=12 synchronous=6 budgeted=6 final_air=1 backlog=0' -or
         @($lines|Where-Object {$_ -cmatch '^H_EDIT_WITNESS '}).Count -ne 12 -or
         @($lines|Where-Object {$_ -cmatch '^H_EDIT [0-9]+ '}).Count -ne 12 -or
         @($lines|Where-Object {$_ -cmatch '^H_STEADY samples=120 warmup=60 '}).Count -ne 1 -or
         $lines -cnotcontains ("H_MODE mode=$which hybrid="+$(if($which -ceq 'B'){1}else{0})+" mesh_flags=0")){throw 'Bancada incompleta; nao compare resultado parcial.'}
}
if($ProvarProcesso){Write-Output 'LIGHT_HYBRID_PAIR_PROCESS_OK roots=2 enabled=1 disabled=1 writes=0';return}
$la=@(Get-Content -LiteralPath (Join-Path $a 'resultado-luz.txt'))
$lb=@(Get-Content -LiteralPath (Join-Path $b 'resultado-luz.txt'))
# Exact identity, not matching labels only. Reject different light or notification order.
foreach($pattern in @('^H_SCENE ','^H_QUALITY ','^GPU_AB_IDENTITY ','^H_INITIAL_LIGHT_SHA256 ','^H_EDIT_WITNESS ')){
    $aa=@($la|Where-Object {$_ -cmatch $pattern});$bb=@($lb|Where-Object {$_ -cmatch $pattern})
    $n=if($pattern -ceq '^H_EDIT_WITNESS '){12}else{1}
    if($aa.Count -ne $n -or $bb.Count -ne $n -or ($aa -join "`n") -cne ($bb -join "`n")){throw "A/B divergente: $pattern. Nao compare tempos."}
}
Write-Host "H-A/H-B validos; arquivos resultado-luz.txt em $a e $b"
Write-Output 'LIGHT_HYBRID_PAIR_OK matched=2'
