# Real prepared rooms + synthetic executable identity only, no package publication.
param([Parameter(Mandatory=$true)][string]$Examples,[Parameter(Mandatory=$true)][string]$TempRoot,[Parameter(Mandatory=$true)][string]$SourceCommit)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'prepare-astra-scenes.ps1')
. (Join-Path $PSScriptRoot 'junta-stage-astra.ps1')
. (Join-Path $PSScriptRoot 'Liga-Raiz-Geral.ps1')
$work=Join-Path $TempRoot ('tc-geral29-golem-combined-'+[guid]::NewGuid().ToString('N'))
[IO.Directory]::CreateDirectory($work)|Out-Null
function Require([bool]$ok,[string]$why){if(-not $ok){throw $why}}
function Snapshot([string]$root){return (@(Get-ChildItem -LiteralPath $root -Recurse -File -Force|Sort-Object FullName|ForEach-Object{[IO.Path]::GetRelativePath($root,$_.FullName)+' '+(Get-FileHash -LiteralPath $_.FullName).Hash}) -join "`n")}
function Refuse([scriptblock]$action,[string]$why){$refused=$false;try{& $action|Out-Null}catch{$refused=$true};Require $refused $why}
try {
    $stage=Join-Path $work 'stage'
    $res=New-AstraSceneStage $stage $Examples $work -Pearl -Mansion -Golem
    Require ($res.Worlds.Count -eq 6 -and $res.Hashes.Count -eq 18 -and $res.Worlds -ccontains 'qa-reparo-golem') 'Consolidated golem stage contract'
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
    $assembly=Join-AstraPreviewStage $base $stage $qa $PSScriptRoot $out $SourceCommit -Version 29 -Golem
    $id=Get-Content -LiteralPath (Join-Path $out 'previa-manifesto.json') -Raw|ConvertFrom-Json
    Require ($id.tipo -ceq 'previa-geral-29' -and $id.qa_golem_repair -eq $true -and $assembly.Files -eq ($baseFiles+20)) 'Capability identity'
    foreach($rel in $res.Hashes.Keys){Require ((Get-FileHash -LiteralPath (Join-Path $out "qa-end-nativo/$rel")).Hash.ToLowerInvariant() -ceq $res.Hashes[$rel]) "Stage copy differs: $rel"}
    $wrong=Join-Path $work 'wrong';Refuse {Join-AstraPreviewStage $base $stage $qa $PSScriptRoot $wrong $SourceCommit -Version 29} 'Extra golem scene accepted without capability';Require (-not(Test-Path -LiteralPath $wrong)) 'Refusal created output'
    $bad=Join-Path $work 'bad';Copy-Item -LiteralPath $out -Destination $bad -Recurse
    $badRoot=Join-Path $bad 'qa-end-nativo';Remove-Item -LiteralPath (Join-Path $badRoot 'qa-golem-repair-root.txt')
    Refuse {Set-GeralLaunchRoot $bad (Join-Path $bad 'TechCraft-Visual-B.exe') $badRoot 'T'} 'Missing golem root marker accepted'
    Require (-not(Test-Path -LiteralPath (Join-Path $badRoot 'techcraft-geral-root.txt'))) 'Missing marker wrote binding'
    $root=Join-Path $out 'qa-end-nativo';Set-GeralLaunchRoot $out (Join-Path $out 'TechCraft-Visual-B.exe') $root 'T'
    Require ((Get-Content -LiteralPath (Join-Path $root 'techcraft-geral-root.txt') -Raw) -cmatch 'tipo=previa-geral-29') 'G29 golem binding'
    Require ((Snapshot $base) -ceq $beforeBase -and (Snapshot $stage) -ceq $stageBefore) 'Source mutated'
    Write-Output 'GERAL29_GOLEM_STAGE_OK worlds=6 files=18 added=20 capability=1 refusals=2 source_unchanged=2 synthetic_binary=1 package=0'
}finally{Clear-GeralLaunchRoot;Remove-Item -LiteralPath $work -Recurse -Force}
