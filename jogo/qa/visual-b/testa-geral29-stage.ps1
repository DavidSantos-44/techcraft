# Private packaging contract: real scenario preparers, synthetic binary identity.
# Never runs a fake executable and never publishes a preview.
param([Parameter(Mandatory=$true)][string]$Examples,[Parameter(Mandatory=$true)][string]$TempRoot,
      [Parameter(Mandatory=$true)][string]$SourceCommit)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'prepare-astra-scenes.ps1')
. (Join-Path $PSScriptRoot 'junta-stage-astra.ps1')
. (Join-Path $PSScriptRoot 'Liga-Raiz-Geral.ps1')
$work=Join-Path $TempRoot ('tc-geral29-stage-contract-'+[guid]::NewGuid().ToString('N'))
[IO.Directory]::CreateDirectory($work)|Out-Null
function Require([bool]$condition,[string]$because){if(-not $condition){throw $because}}
function Snapshot([string]$root){
    return (@(Get-ChildItem -LiteralPath $root -Recurse -File -Force|Sort-Object FullName|ForEach-Object{
        [IO.Path]::GetRelativePath($root,$_.FullName)+' '+(Get-FileHash -LiteralPath $_.FullName).Hash
    }) -join "`n")
}
function Refuse([scriptblock]$action,[string]$because){
    $refused=$false
    try{& $action|Out-Null}catch{$refused=$true}
    Require $refused $because
}
try {
    $stage27=Join-Path $work 'stage27'
    $old=New-AstraSceneStage $stage27 $Examples $work
    Require ($old.Worlds.Count -eq 3 -and $old.Hashes.Count -eq 8) 'Geral27 stage contract changed'
    $stage28=Join-Path $work 'stage28'
    $new=New-AstraSceneStage $stage28 $Examples $work -Pearl
    Require ($new.Worlds.Count -eq 4 -and $new.Hashes.Count -eq 12 -and $new.Worlds -ccontains 'qa-pearl-clock') 'Geral28 stage contract'
    Require (-not(Test-Path -LiteralPath (Join-Path $stage28 'atualizador.txt')) -and -not(Test-Path -LiteralPath (Join-Path $stage28 'techcraft-geral-root.txt'))) 'Temporary root proof leaked'
    $before27=Snapshot $stage27;$before28=Snapshot $stage28
    $stage29=Join-Path $work 'stage29'
    $mansion=New-AstraSceneStage $stage29 $Examples $work -Pearl -Mansion
    Require ($mansion.Worlds.Count -eq 5 -and $mansion.Hashes.Count -eq 14 -and $mansion.Worlds -ccontains 'qa-mansao-nativa') 'Geral29 stage contract'
    $before29=Snapshot $stage29
    foreach($rel in $new.Hashes.Keys){Require ($new.Hashes[$rel] -ceq $mansion.Hashes[$rel]) "Prior stage bytes changed: $rel"}
    Refuse {New-AstraSceneStage (Join-Path $work 'without-pearl') $Examples $work -Mansion} 'Geral29 accepted mansion without Pearl'
    foreach($rel in $old.Hashes.Keys){Require ($old.Hashes[$rel] -ceq $new.Hashes[$rel]) "Legacy stage bytes changed: $rel"}
    Refuse {New-AstraSceneStage $stage28 $Examples $work -Pearl} 'Stage overwrite accepted'

    $base=Join-Path $work 'base'
    [IO.Directory]::CreateDirectory((Join-Path $base 'qa-end-nativo/mundos/qa-legacy'))|Out-Null
    [IO.File]::WriteAllText((Join-Path $base 'qa-end-nativo/atualizador.txt'),"off`n")
    [IO.File]::WriteAllText((Join-Path $base 'qa-end-nativo/mundos/qa-legacy/meta.cfg'),'control')
    [IO.File]::WriteAllText((Join-Path $base 'qa-end-nativo/mundos/qa-legacy/mundo.dvxl'),'control-save')
    $normal=Join-Path $base 'TechCraft-Visual-B.exe'
    $qa=Join-Path $work 'synthetic-QA.exe'
    [IO.File]::WriteAllBytes($normal,[byte[]](1,2,3,4))
    [IO.File]::WriteAllBytes($qa,[byte[]](5,6,7,8))
    foreach($n in @('Jogar-Geral.ps1','Liga-Raiz-Geral.ps1')){
        Copy-Item -LiteralPath (Join-Path $PSScriptRoot $n) -Destination (Join-Path $base $n)
    }
    [IO.File]::WriteAllText((Join-Path $base 'LEIA-TESTE.txt'),'control')
    @{tipo='previa-geral-25';status='candidata-qa';fonte=$SourceCommit;sha256=(Get-FileHash -LiteralPath $normal).Hash.ToLowerInvariant()}|
        ConvertTo-Json|Set-Content -Encoding utf8 -LiteralPath (Join-Path $base 'previa-manifesto.json')
    $beforeBase=Snapshot $base
    $baseFiles=@(Get-ChildItem -LiteralPath $base -Recurse -File -Force).Count
    $out27=Join-Path $work 'out27'
    $r27=Join-AstraPreviewStage $base $stage27 $qa $PSScriptRoot $out27 $SourceCommit
    $id27=Get-Content -LiteralPath (Join-Path $out27 'previa-manifesto.json') -Raw|ConvertFrom-Json
    Require ($id27.tipo -ceq 'previa-geral-27' -and $r27.Files -eq ($baseFiles+10) -and -not(Test-Path -LiteralPath (Join-Path $out27 'qa-end-nativo/qa-pearl-root.txt'))) 'Legacy assembly contract changed'
    $out28=Join-Path $work 'out28'
    $r28=Join-AstraPreviewStage $base $stage28 $qa $PSScriptRoot $out28 $SourceCommit -Version 28
    $id28=Get-Content -LiteralPath (Join-Path $out28 'previa-manifesto.json') -Raw|ConvertFrom-Json
    Require ($id28.tipo -ceq 'previa-geral-28' -and $r28.Files -eq ($baseFiles+14) -and $id28.sha256 -cne $id28.sha256_qa) 'Geral28 identity'
    foreach($rel in $new.Hashes.Keys){Require ((Get-FileHash -LiteralPath (Join-Path $out28 "qa-end-nativo/$rel")).Hash.ToLowerInvariant() -ceq $new.Hashes[$rel]) "Copied source differs: $rel"}
    $out29=Join-Path $work 'out29'
    $r29=Join-AstraPreviewStage $base $stage29 $qa $PSScriptRoot $out29 $SourceCommit -Version 29
    $id29=Get-Content -LiteralPath (Join-Path $out29 'previa-manifesto.json') -Raw|ConvertFrom-Json
    Require ($id29.tipo -ceq 'previa-geral-29' -and $r29.Files -eq ($baseFiles+16) -and $id29.sha256 -cne $id29.sha256_qa) 'Geral29 identity'
    foreach($rel in $mansion.Hashes.Keys){Require ((Get-FileHash -LiteralPath (Join-Path $out29 "qa-end-nativo/$rel")).Hash.ToLowerInvariant() -ceq $mansion.Hashes[$rel]) "New copied source differs: $rel"}
    $missingMansion=Join-Path $work 'missing-mansion'
    Refuse {Join-AstraPreviewStage $base $stage28 $qa $PSScriptRoot $missingMansion $SourceCommit -Version 29} 'Version29 accepted stage without mansion'
    Require (-not(Test-Path -LiteralPath $missingMansion)) 'Rejected assembly created output'
    $oldVersion=Join-Path $work 'old-version'
    Refuse {Join-AstraPreviewStage $base $stage29 $qa $PSScriptRoot $oldVersion $SourceCommit -Version 28} 'Version28 accepted foreign scene'
    Require (-not(Test-Path -LiteralPath $oldVersion)) 'Rejected old version created output'
    $bad29=Join-Path $work 'bad29'
    Copy-Item -LiteralPath $out29 -Destination $bad29 -Recurse
    $badRoot29=Join-Path $bad29 'qa-end-nativo'
    Remove-Item -LiteralPath (Join-Path $badRoot29 'mundos/qa-mansao-nativa/mundo.dvxl')
    Refuse {Set-GeralLaunchRoot $bad29 (Join-Path $bad29 'TechCraft-Visual-B.exe') $badRoot29 'T'} 'Launcher accepted missing mansion save'
    Require (-not(Test-Path -LiteralPath (Join-Path $badRoot29 'techcraft-geral-root.txt'))) 'Rejected mansion launcher wrote binding'
    $root29=Join-Path $out29 'qa-end-nativo'
    Set-GeralLaunchRoot $out29 (Join-Path $out29 'TechCraft-Visual-B.exe') $root29 'T'
    Require ((Get-Content -LiteralPath (Join-Path $root29 'techcraft-geral-root.txt') -Raw) -cmatch 'tipo=previa-geral-29') 'Geral29 binding'
    $mismatch=Join-Path $work 'mismatch'
    Refuse {Join-AstraPreviewStage $base $stage27 $qa $PSScriptRoot $mismatch $SourceCommit -Version 28} 'Version28 accepted legacy stage'
    Require (-not(Test-Path -LiteralPath $mismatch)) 'Rejected assembly created output'
    $badStage=Join-Path $work 'bad-stage'
    Copy-Item -LiteralPath $stage28 -Destination $badStage -Recurse
    $marker=Join-Path $badStage 'qa-pearl-root.txt'
    [IO.File]::WriteAllText($marker,"TECHCRAFT QA PEARL ROOT 1",[Text.UTF8Encoding]::new($false))
    $manifest=Join-Path $badStage 'astra-manifest.sha256'
    $hash=(Get-FileHash -LiteralPath $marker).Hash.ToLowerInvariant()
    $rows=@(Get-Content -LiteralPath $manifest|ForEach-Object{if($_ -cmatch '  qa-pearl-root\.txt$'){"$hash  qa-pearl-root.txt"}else{$_}})
    [IO.File]::WriteAllText($manifest,(($rows -join "`n")+"`n"),[Text.UTF8Encoding]::new($false))
    $badOut=Join-Path $work 'bad-out'
    Refuse {Join-AstraPreviewStage $base $badStage $qa $PSScriptRoot $badOut $SourceCommit -Version 28} 'Valid SHA but invalid Pearl marker accepted'
    Require (-not(Test-Path -LiteralPath $badOut)) 'Rejected marker created output'
    $badPackage=Join-Path $work 'bad-package'
    Copy-Item -LiteralPath $out28 -Destination $badPackage -Recurse
    $badRoot=Join-Path $badPackage 'qa-end-nativo'
    Remove-Item -LiteralPath (Join-Path $badRoot 'qa-pearl-root.txt')
    Refuse {Set-GeralLaunchRoot $badPackage (Join-Path $badPackage 'TechCraft-Visual-B.exe') $badRoot 'T'} 'Launcher accepted missing Pearl marker'
    Require (-not(Test-Path -LiteralPath (Join-Path $badRoot 'techcraft-geral-root.txt'))) 'Rejected launcher wrote binding'
    $root=Join-Path $out28 'qa-end-nativo'
    Set-GeralLaunchRoot $out28 (Join-Path $out28 'TechCraft-Visual-B.exe') $root 'T'
    Require ((Get-Content -LiteralPath (Join-Path $root 'techcraft-geral-root.txt') -Raw) -cmatch 'tipo=previa-geral-28') 'Geral28 binding'
    Require ((Snapshot $base) -ceq $beforeBase -and (Snapshot $stage27) -ceq $before27 -and (Snapshot $stage28) -ceq $before28 -and (Snapshot $stage29) -ceq $before29) 'Source mutated'
    Write-Output 'GERAL29_STAGE_CONTRACT_OK old27=3:8 old28=4:12 new29=5:14 added=16 refusals=8 source_unchanged=4 synthetic_binary=1 package=0'
} finally {
    Clear-GeralLaunchRoot
    Remove-Item -LiteralPath $work -Recurse -Force
}
