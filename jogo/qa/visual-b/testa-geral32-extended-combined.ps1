# Real prepared rooms + synthetic executable identity only, no package publication.
param([Parameter(Mandatory=$true)][string]$Examples,[Parameter(Mandatory=$true)][string]$TempRoot,[Parameter(Mandatory=$true)][string]$SourceCommit)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'prepare-astra-scenes.ps1')
. (Join-Path $PSScriptRoot 'junta-stage-astra.ps1')
. (Join-Path $PSScriptRoot 'Liga-Raiz-Geral.ps1')
$work=Join-Path $TempRoot ('tc-geral32-extended-combined-'+[guid]::NewGuid().ToString('N'))
[IO.Directory]::CreateDirectory($work)|Out-Null
function Require([bool]$ok,[string]$why){if(-not $ok){throw $why}}
function Snapshot([string]$root){return (@(Get-ChildItem -LiteralPath $root -Recurse -File -Force|Sort-Object FullName|ForEach-Object{[IO.Path]::GetRelativePath($root,$_.FullName)+' '+(Get-FileHash -LiteralPath $_.FullName).Hash}) -join "`n")}
function Refuse([scriptblock]$action,[string]$why){$refused=$false;try{& $action|Out-Null}catch{$refused=$true};Require $refused $why}
try {
    $stage=Join-Path $work 'stage'
    $res=New-AstraSceneStage $stage $Examples $work -Pearl -Mansion -Golem -Omen -Feather -Wolf -Rod -Snowball
    Require ($res.Worlds.Count -eq 11 -and $res.Hashes.Count -eq 40 -and $res.Worlds -ccontains 'qa-reparo-golem' -and $res.Worlds -ccontains 'qa-agouro-compartilhado' -and $res.Worlds -ccontains 'qa-feather-falling' -and $res.Worlds -ccontains 'qa-reparo-armadura-lobo' -and $res.Worlds -ccontains 'qa-rod-fishing' -and $res.Worlds -ccontains 'qa-bola-de-neve') 'Consolidated golem stage contract'
    $stageBefore=Snapshot $stage
    $base=Join-Path $work 'base';[IO.Directory]::CreateDirectory((Join-Path $base 'qa-end-nativo/mundos/qa-legacy'))|Out-Null
    [IO.File]::WriteAllText((Join-Path $base 'qa-end-nativo/atualizador.txt'),"off`n")
    [IO.File]::WriteAllText((Join-Path $base 'qa-end-nativo/mundos/qa-legacy/meta.cfg'),'control')
    [IO.File]::WriteAllText((Join-Path $base 'qa-end-nativo/mundos/qa-legacy/mundo.dvxl'),'control-save')
    $normal=Join-Path $base 'TechCraft-Visual-B.exe';$qa=Join-Path $work 'synthetic-QA.exe'
    [IO.File]::WriteAllBytes($normal,[byte[]](1,2,3,4));[IO.File]::WriteAllBytes($qa,[byte[]](5,6,7,8))
    foreach($n in @('Jogar-Geral.ps1','Liga-Raiz-Geral.ps1')){Copy-Item -LiteralPath (Join-Path $PSScriptRoot $n) -Destination (Join-Path $base $n)}
    [IO.File]::WriteAllText((Join-Path $base 'LEIA-TESTE.txt'),'control')
    @{tipo='previa-geral-25';status='candidata-qa';fonte=$SourceCommit;sha256=(Get-FileHash -LiteralPath $normal).Hash.ToLowerInvariant()}|ConvertTo-Json|Set-Content -Encoding utf8 -LiteralPath (Join-Path $base 'previa-manifesto.json')
    $beforeBase=Snapshot $base;$baseFiles=@(Get-ChildItem -LiteralPath $base -Recurse -File -Force).Count
    $out=Join-Path $work 'out'
    $assembly=Join-AstraPreviewStage $base $stage $qa $PSScriptRoot $out $SourceCommit -Version 32 -Golem -Omen -Feather -Wolf -Rod -Snowball -ExtendedRodLoot -WolfAbsorption
    $id=Get-Content -LiteralPath (Join-Path $out 'previa-manifesto.json') -Raw|ConvertFrom-Json
    Require ($id.tipo -ceq 'previa-geral-32' -and $id.qa_golem_repair -eq $true -and $id.qa_omen_app -eq $true -and $id.qa_feather_room -eq $true -and $id.qa_wolf_care -eq $true -and $id.qa_rod_room -eq $true -and $id.qa_snowball_room -eq $true -and $id.qa_rod_extended_loot -eq $true -and $id.qa_wolf_absorption -eq $true -and $assembly.Files -eq ($baseFiles+42)) 'Capability identity'
    foreach($rel in $res.Hashes.Keys){Require ((Get-FileHash -LiteralPath (Join-Path $out "qa-end-nativo/$rel")).Hash.ToLowerInvariant() -ceq $res.Hashes[$rel]) "Stage copy differs: $rel"}
    $wrong=Join-Path $work 'wrong';Refuse {Join-AstraPreviewStage $base $stage $qa $PSScriptRoot $wrong $SourceCommit -Version 32 -Golem -Omen -Feather -Wolf -Rod -ExtendedRodLoot -WolfAbsorption} 'Extra optional scenes accepted without capability';Require (-not(Test-Path -LiteralPath $wrong)) 'Refusal created output'
    $old=Join-Path $work 'old';Refuse {Join-AstraPreviewStage $base $stage $qa $PSScriptRoot $old $SourceCommit -Version 30 -Golem -Omen -Feather -Snowball} 'G30 incorrectly accepted G31 Snowball capability';Require (-not(Test-Path -LiteralPath $old)) 'Version refusal created output'
    $oldNew=Join-Path $work 'old-new';Refuse {Join-AstraPreviewStage $base $stage $qa $PSScriptRoot $oldNew $SourceCommit -Version 31 -Golem -Omen -Feather -Wolf -Rod -Snowball -ExtendedRodLoot -WolfAbsorption} 'G31 incorrectly accepted G32 extended capabilities';Require (-not(Test-Path -LiteralPath $oldNew)) 'Prior-version refusal created output'
    $noRod=Join-Path $work 'no-rod';Refuse {Join-AstraPreviewStage $base $stage $qa $PSScriptRoot $noRod $SourceCommit -Version 32 -Golem -Omen -Feather -Wolf -Snowball -ExtendedRodLoot} 'G32 extended fishing lacked Rod';Require (-not(Test-Path -LiteralPath $noRod)) 'Parent refusal wrote output'
    $noWolf=Join-Path $work 'no-wolf';Refuse {Join-AstraPreviewStage $base $stage $qa $PSScriptRoot $noWolf $SourceCommit -Version 32 -Golem -Omen -Feather -Rod -Snowball -WolfAbsorption} 'G32 wolf absorption lacked Wolf care';Require (-not(Test-Path -LiteralPath $noWolf)) 'Parent refusal wrote output'
    $bad=Join-Path $work 'bad';Copy-Item -LiteralPath $out -Destination $bad -Recurse
    $badRoot=Join-Path $bad 'qa-end-nativo';Remove-Item -LiteralPath (Join-Path $badRoot 'qa-golem-repair-root.txt')
    Refuse {Set-GeralLaunchRoot $bad (Join-Path $bad 'TechCraft-Visual-B.exe') $badRoot 'T'} 'Missing golem root marker accepted'
    Require (-not(Test-Path -LiteralPath (Join-Path $badRoot 'techcraft-geral-root.txt'))) 'Missing marker wrote binding'
    $badOmen=Join-Path $work 'bad-omen';Copy-Item -LiteralPath $out -Destination $badOmen -Recurse
    $badOmenRoot=Join-Path $badOmen 'qa-end-nativo';Remove-Item -LiteralPath (Join-Path $badOmenRoot 'mundos/qa-agouro-compartilhado/qa-omen-app-world.txt')
    Refuse {Set-GeralLaunchRoot $badOmen (Join-Path $badOmen 'TechCraft-Visual-B.exe') $badOmenRoot 'T'} 'Missing Omen world marker accepted'
    Require (-not(Test-Path -LiteralPath (Join-Path $badOmenRoot 'techcraft-geral-root.txt'))) 'Missing Omen marker wrote binding'
    $badF=Join-Path $work 'bad-feather';Copy-Item -LiteralPath $out -Destination $badF -Recurse
    $badFRoot=Join-Path $badF 'qa-end-nativo';Remove-Item -LiteralPath (Join-Path $badFRoot 'mundos/qa-feather-falling/qa-feather-room.txt')
    Refuse {Set-GeralLaunchRoot $badF (Join-Path $badF 'TechCraft-Visual-B.exe') $badFRoot 'T'} 'Missing Feather world marker accepted'
    Require (-not(Test-Path -LiteralPath (Join-Path $badFRoot 'techcraft-geral-root.txt'))) 'Missing Feather marker wrote binding'
    $badFRoot2=Join-Path $work 'bad-feather-root';Copy-Item -LiteralPath $out -Destination $badFRoot2 -Recurse
    $br=Join-Path $badFRoot2 'qa-end-nativo';Remove-Item -LiteralPath (Join-Path $br 'qa-feather-root.txt')
    Refuse {Set-GeralLaunchRoot $badFRoot2 (Join-Path $badFRoot2 'TechCraft-Visual-B.exe') $br 'T'} 'Missing Feather root marker accepted'
    Require (-not(Test-Path -LiteralPath (Join-Path $br 'techcraft-geral-root.txt'))) 'Missing root marker wrote binding'
    $badW=Join-Path $work 'bad-wolf';Copy-Item -LiteralPath $out -Destination $badW -Recurse
    $badWRoot=Join-Path $badW 'qa-end-nativo';Remove-Item -LiteralPath (Join-Path $badWRoot 'mundos/qa-reparo-armadura-lobo/qa-wolf-repair-world.txt')
    Refuse {Set-GeralLaunchRoot $badW (Join-Path $badW 'TechCraft-Visual-B.exe') $badWRoot 'T'} 'Missing Wolf world marker accepted'
    Require (-not(Test-Path -LiteralPath (Join-Path $badWRoot 'techcraft-geral-root.txt'))) 'Missing Wolf marker wrote binding'
    $badWR=Join-Path $work 'bad-wolf-root';Copy-Item -LiteralPath $out -Destination $badWR -Recurse
    $badWRRoot=Join-Path $badWR 'qa-end-nativo';Remove-Item -LiteralPath (Join-Path $badWRRoot 'qa-wolf-repair-root.txt')
    Refuse {Set-GeralLaunchRoot $badWR (Join-Path $badWR 'TechCraft-Visual-B.exe') $badWRRoot 'T'} 'Missing Wolf root marker accepted'
    Require (-not(Test-Path -LiteralPath (Join-Path $badWRRoot 'techcraft-geral-root.txt'))) 'Missing Wolf root wrote binding'
    $badRod=Join-Path $work 'bad-rod';Copy-Item -LiteralPath $out -Destination $badRod -Recurse
    $badRodRoot=Join-Path $badRod 'qa-end-nativo';Remove-Item -LiteralPath (Join-Path $badRodRoot 'mundos/qa-rod-fishing/qa-rod-room.txt')
    Refuse {Set-GeralLaunchRoot $badRod (Join-Path $badRod 'TechCraft-Visual-B.exe') $badRodRoot 'T'} 'Missing Rod world marker accepted'
    Require (-not(Test-Path -LiteralPath (Join-Path $badRodRoot 'techcraft-geral-root.txt'))) 'Missing Rod marker wrote binding'
    $badRodR=Join-Path $work 'bad-rod-root';Copy-Item -LiteralPath $out -Destination $badRodR -Recurse
    $badRodRRoot=Join-Path $badRodR 'qa-end-nativo';Remove-Item -LiteralPath (Join-Path $badRodRRoot 'qa-rod-root.txt')
    Refuse {Set-GeralLaunchRoot $badRodR (Join-Path $badRodR 'TechCraft-Visual-B.exe') $badRodRRoot 'T'} 'Missing Rod root marker accepted'
    Require (-not(Test-Path -LiteralPath (Join-Path $badRodRRoot 'techcraft-geral-root.txt'))) 'Missing Rod root wrote binding'
    $badSnow=Join-Path $work 'bad-snow';Copy-Item -LiteralPath $out -Destination $badSnow -Recurse
    $badSnowRoot=Join-Path $badSnow 'qa-end-nativo';Remove-Item -LiteralPath (Join-Path $badSnowRoot 'mundos/qa-bola-de-neve/qa-snowball-world.txt')
    Refuse {Set-GeralLaunchRoot $badSnow (Join-Path $badSnow 'TechCraft-Visual-B.exe') $badSnowRoot 'T'} 'Missing Snowball world marker accepted'
    Require (-not(Test-Path -LiteralPath (Join-Path $badSnowRoot 'techcraft-geral-root.txt'))) 'Missing Snowball marker wrote binding'
    $badSnowR=Join-Path $work 'bad-snow-root';Copy-Item -LiteralPath $out -Destination $badSnowR -Recurse
    $badSnowRRoot=Join-Path $badSnowR 'qa-end-nativo';Remove-Item -LiteralPath (Join-Path $badSnowRRoot 'qa-snowball-root.txt')
    Refuse {Set-GeralLaunchRoot $badSnowR (Join-Path $badSnowR 'TechCraft-Visual-B.exe') $badSnowRRoot 'T'} 'Missing Snowball root marker accepted'
    Require (-not(Test-Path -LiteralPath (Join-Path $badSnowRRoot 'techcraft-geral-root.txt'))) 'Missing Snowball root wrote binding'
    $root=Join-Path $out 'qa-end-nativo';Set-GeralLaunchRoot $out (Join-Path $out 'TechCraft-Visual-B.exe') $root 'T'
    Require ((Get-Content -LiteralPath (Join-Path $root 'techcraft-geral-root.txt') -Raw) -cmatch 'tipo=previa-geral-32') 'G32 extended binding'
    Require ((Snapshot $base) -ceq $beforeBase -and (Snapshot $stage) -ceq $stageBefore) 'Source mutated'
    Write-Output 'GERAL32_EXTENDED_COMBINED_STAGE_OK worlds=11 files=40 added=42 capabilities=8 refusals=15 source_unchanged=2 synthetic_binary=1 package=0'
}finally{Clear-GeralLaunchRoot;Remove-Item -LiteralPath $work -Recurse -Force}
