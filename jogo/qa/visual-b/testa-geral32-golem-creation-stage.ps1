param([Parameter(Mandatory=$true)][string]$Examples,[Parameter(Mandatory=$true)][string]$TempRoot,[Parameter(Mandatory=$true)][string]$SourceCommit)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'Add-Geral32GolemCreation.ps1')
$work=Join-Path $TempRoot ('tc-g32-created-stage-'+[guid]::NewGuid().ToString('N'))
[IO.Directory]::CreateDirectory($work)|Out-Null
function Snap([string]$p){(@(Get-ChildItem -LiteralPath $p -Recurse -File -Force|Sort-Object FullName|ForEach-Object{[IO.Path]::GetRelativePath($p,$_.FullName)+' '+(Get-FileHash -LiteralPath $_.FullName).Hash}) -join "`n")}
function Require([bool]$ok,[string]$why){if(-not $ok){throw $why}}
function Refuse([scriptblock]$action,[string]$why){$no=$false;try{& $action|Out-Null}catch{$no=$true};Require $no $why}
try{
 $stage=Join-Path $work 'stage';$prep=New-GolemCreationSceneStage $stage $Examples
 Require ($prep.Worlds.Count -eq 1 -and $prep.Hashes.Count -eq 4) 'Native stage inventory'
 $before=Snap $stage
 Refuse {New-GolemCreationSceneStage $stage $Examples} 'Existing creation stage reused'
 Require ((Snap $stage) -ceq $before) 'Stage repeat changed files'
 $package=Join-Path $work 'package';$root=Join-Path $package 'qa-end-nativo'
 [IO.Directory]::CreateDirectory((Join-Path $root 'mundos/qa-reparo-golem'))|Out-Null
 [IO.File]::WriteAllText((Join-Path $root 'atualizador.txt'),"off`n")
 [IO.File]::WriteAllText((Join-Path $root 'mundos/qa-reparo-golem/mundo.dvxl'),'selector control only')
 $control=Get-FileHash -LiteralPath (Join-Path $root 'mundos/qa-reparo-golem/mundo.dvxl')
 $normal=Join-Path $package 'TechCraft-Visual-B.exe';[IO.File]::WriteAllBytes($normal,[byte[]](1,2,3,4))
 $id=@{tipo='previa-geral-32';fonte=$SourceCommit;sha256=(Get-FileHash -LiteralPath $normal).Hash.ToLowerInvariant();sha256_qa=('b'*64);qa_golem_repair=$true}
 $mf=Join-Path $package 'previa-manifesto.json';$id|ConvertTo-Json|Set-Content -LiteralPath $mf -Encoding utf8
 $count=@(Get-ChildItem -LiteralPath $package -Recurse -File).Count
 $add=Add-Geral32GolemCreation $package $stage
 Require ($add.Files.Count -eq 5 -and @(Get-ChildItem -LiteralPath $package -Recurse -File).Count -eq ($count+5)) 'Exact five files'
 foreach($rel in $add.Files){Require ((Get-FileHash -LiteralPath (Join-Path $package $rel)).Hash.ToLowerInvariant() -ceq $add.Hashes[$rel]) "File SHA $rel"}
 $m=Geral-Manifest $package $normal
 Require ($m.qa_golem_creation -eq $true -and $m.golem_creation_manifest_sha256 -ceq $add.Hashes['qa-end-nativo/golem-creation-manifest.sha256']) 'Explicit bound static hash'
 $after=Snap $package;Refuse {Add-Geral32GolemCreation $package $stage} 'Duplicate assembly accepted'
 Require ((Snap $package) -ceq $after -and (Snap $stage) -ceq $before) 'Duplicate/source changed'
 Require ((Get-FileHash -LiteralPath $control.Path).Hash -ceq $control.Hash) 'Previous repair room changed'
 Write-Output 'GERAL32_GOLEM_CREATION_ASSEMBLY_OK added5=1 cap_hash=1 stage_repeat_refused=1 source_unchanged=1 neighbor_unchanged=1 duplicate_refused=1 synthetic_binary=1 package=0'
}finally{Remove-Item -LiteralPath $work -Recurse -Force}
